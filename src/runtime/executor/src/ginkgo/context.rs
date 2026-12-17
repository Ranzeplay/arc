use std::rc::Rc;

use arc_jit_shared::{
    FunctionArguments, FunctionContext, FunctionMetadata, FunctionResult, RuntimePackage,
};
use arc_shared::ginkgo::{Package, Symbol};

use super::pipeline::exec_func_with_runtime;

pub struct InterpretedFunctionContext {
    pub metadata: FunctionMetadata,
    pub entry_instruction_index: usize,
    pub end_instruction_index: usize,
}

impl InterpretedFunctionContext {
    pub fn new(package: &Package, id: u32) -> Result<Self, String> {
        let metadata = FunctionMetadata::new(package, id)?;
        let function = &metadata.definition;
        if function.code_length == 0 {
            return Err("Cannot interpret an external function".into());
        }
        let range = instruction_range(package, function)?;
        let entry_instruction_index = range.start;
        let end_instruction_index = range.end;
        Ok(Self {
            metadata,
            entry_instruction_index,
            end_instruction_index,
        })
    }
}

impl FunctionContext for InterpretedFunctionContext {
    fn metadata(&self) -> &FunctionMetadata {
        &self.metadata
    }

    fn invoke(&self, runtime: &RuntimePackage, arguments: &FunctionArguments) -> FunctionResult {
        arguments.check_count(self.metadata.definition.parameters.len())?;
        let mut registers = arguments
            .values
            .iter()
            .enumerate()
            .map(|(index, value)| (index as u16, Rc::clone(value)))
            .collect();
        exec_func_with_runtime(
            runtime,
            &self.metadata.definition,
            self.metadata.id,
            &mut registers,
            self.entry_instruction_index..self.end_instruction_index,
        )
    }
}

/// Creates an interpreted runtime. Individual entries can then be replaced with
/// successfully compiled JIT contexts without changing the other functions.
pub fn runtime_package(package: Package) -> Result<RuntimePackage, String> {
    let runtime = RuntimePackage::new(package);
    for (&id, symbol) in &runtime.package.symbols {
        if matches!(symbol, Symbol::Function(function) if function.code_length > 0) {
            runtime.register(Rc::new(InterpretedFunctionContext::new(
                &runtime.package,
                id,
            )?))?;
        }
    }
    Ok(runtime)
}

pub(crate) fn instruction_range(
    package: &Package,
    function: &arc_shared::ginkgo::Function,
) -> Result<std::ops::Range<usize>, String> {
    let end = function
        .code_offset
        .checked_add(function.code_length)
        .ok_or("Function code range overflows")?;
    let start = package
        .instructions
        .binary_search_by_key(&function.code_offset, |instruction| instruction.offset)
        .map_err(|_| "Function code offset not found in instructions")?;
    Ok(start
        ..package
            .instructions
            .partition_point(|instruction| instruction.offset < end))
}
