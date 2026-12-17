//! Function contexts and package state shared by interpreted and JIT execution.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use arc_shared::{
    common::{
        encodings::data_type_enc::{DataTypeEncoding, Mutability},
        execution::data::{DataValue, DataValueType},
    },
    ginkgo::{BuiltinType, Declaration, Function, Package, Symbol},
};

pub type ValueRef = Rc<RefCell<DataValue>>;
pub type FunctionResult = Result<Option<ValueRef>, String>;

#[derive(Clone, Debug)]
pub struct FunctionMetadata {
    pub id: u32,
    pub definition: Function,
}

impl FunctionMetadata {
    pub fn new(package: &Package, id: u32) -> Result<Self, String> {
        match package.symbols.get(&id) {
            Some(Symbol::Function(definition)) => Ok(Self {
                id,
                definition: definition.clone(),
            }),
            Some(_) => Err(format!("Symbol 0x{id:08x} is not a function")),
            None => Err(format!("Function 0x{id:08x} not found")),
        }
    }
}

/// Owns argument references while dispatch performs lookup and execution setup.
#[derive(Clone, Debug, Default)]
pub struct FunctionArguments {
    pub values: Vec<ValueRef>,
}

impl FunctionArguments {
    pub fn new(values: Vec<ValueRef>) -> Self {
        Self { values }
    }

    pub fn check_count(&self, expected: usize) -> Result<(), String> {
        if self.values.len() == expected {
            Ok(())
        } else {
            Err(format!(
                "Expected {expected} arguments, received {}",
                self.values.len()
            ))
        }
    }
}

pub trait FunctionContext {
    fn metadata(&self) -> &FunctionMetadata;

    fn invoke(&self, runtime: &RuntimePackage, arguments: &FunctionArguments) -> FunctionResult;
}

/// Owns the decoded package and its execution contexts. Generated code borrows
/// the runtime only during invocation, so it can move between invocations.
pub struct RuntimePackage {
    pub package: Package,
    functions: RefCell<BTreeMap<u32, Rc<dyn FunctionContext>>>,
}

impl RuntimePackage {
    pub fn new(package: Package) -> Self {
        Self {
            package,
            functions: RefCell::new(BTreeMap::new()),
        }
    }

    pub fn register(&self, function: Rc<dyn FunctionContext>) -> Result<(), String> {
        let metadata = function.metadata();
        let definition = FunctionMetadata::new(&self.package, metadata.id)?;
        if definition.definition.code_length == 0 {
            return Err("Cannot register an external function as a package function".into());
        }
        self.functions.borrow_mut().insert(metadata.id, function);
        Ok(())
    }

    pub fn function(&self, id: u32) -> Result<Rc<dyn FunctionContext>, String> {
        self.functions
            .borrow()
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("Function 0x{id:08x} has no execution context"))
    }

    pub fn invoke(&self, id: u32, arguments: &FunctionArguments) -> FunctionResult {
        match self.package.symbols.get(&id) {
            Some(Symbol::Function(function)) if function.code_length > 0 => {
                arguments.check_count(function.parameters.len())?;
                let context = self.function(id)?;
                context.invoke(self, arguments)
            }
            Some(Symbol::Function(_)) | None => {
                let native = arc_stdlib::ginkgo::function_by_id(id)
                    .ok_or_else(|| format!("Function 0x{id:08x} not found"))?;
                (native.invoke)(&arguments.values)
            }
            Some(_) => Err(format!("Symbol 0x{id:08x} is not a function")),
        }
    }
}

/// Scalar values supported by the initial general-purpose-register JIT ABI.
pub fn check_register_type(declaration: &Declaration) -> Result<(), String> {
    if declaration.dimension != 0 || declaration.allow_none {
        return Err("JIT register ABI does not support arrays or nullable values".into());
    }
    match BuiltinType::from_repr(declaration.type_id) {
        Some(
            BuiltinType::Integer
            | BuiltinType::Boolean
            | BuiltinType::Byte
            | BuiltinType::Char
            | BuiltinType::None,
        ) => Ok(()),
        _ => Err(format!(
            "Unsupported JIT register type {}",
            declaration.type_id
        )),
    }
}

pub fn decode_register(value: u64, declaration: &Declaration) -> Result<ValueRef, String> {
    check_register_type(declaration)?;
    let value = match BuiltinType::from_repr(declaration.type_id) {
        Some(BuiltinType::Integer) => DataValueType::Integer(value as i64),
        Some(BuiltinType::Boolean) if value <= 1 => DataValueType::Bool(value != 0),
        Some(BuiltinType::Byte) if value <= u8::MAX as u64 => DataValueType::Byte(value as u8),
        Some(BuiltinType::Char) => DataValueType::Char(
            u32::try_from(value)
                .ok()
                .and_then(char::from_u32)
                .ok_or("Invalid JIT character value")?,
        ),
        Some(BuiltinType::None) => DataValueType::None,
        _ => return Err("Invalid JIT scalar value".into()),
    };
    Ok(Rc::new(RefCell::new(DataValue {
        data_type: DataTypeEncoding {
            type_id: declaration.type_id as usize,
            dimension: 0,
            mutability: if declaration.mutable {
                Mutability::Mutable
            } else {
                Mutability::Immutable
            },
        },
        value,
    })))
}

pub fn encode_register(value: &ValueRef, declaration: &Declaration) -> Result<u64, String> {
    check_register_type(declaration)?;
    let value = value
        .try_borrow()
        .map_err(|_| "Argument is already mutably borrowed")?;
    if value.data_type.dimension != 0 || value.data_type.type_id != declaration.type_id as usize {
        return Err("Value does not match the JIT function declaration".into());
    }
    match (&value.value, BuiltinType::from_repr(declaration.type_id)) {
        (DataValueType::Integer(value), Some(BuiltinType::Integer)) => Ok(*value as u64),
        (DataValueType::Bool(value), Some(BuiltinType::Boolean)) => Ok(u64::from(*value)),
        (DataValueType::Byte(value), Some(BuiltinType::Byte)) => Ok(u64::from(*value)),
        (DataValueType::Char(value), Some(BuiltinType::Char)) => Ok(u64::from(*value as u32)),
        (DataValueType::None, Some(BuiltinType::None)) => Ok(0),
        _ => Err("Value does not match the JIT function declaration".into()),
    }
}

#[cfg(test)]
mod tests;
