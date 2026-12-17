use std::cell::RefCell;
use std::ops::Range;

use crate::{context::FuncRegisterUsage::Free, lifecycle::compile_func};
use arc_jit_shared::{
    FunctionArguments, FunctionContext, FunctionMetadata, FunctionResult, RuntimePackage,
    check_register_type, decode_register, encode_register,
};
use arc_shared::ginkgo::{BuiltinType, Function, Package};
use dynasmrt::{AssemblyOffset, aarch64::Assembler};
use log::info;

/// Owns committed native code and retains the assembler for future changes.
/// No assembler borrow is held while generated code executes.
pub struct JitFunctionContext {
    pub metadata: FunctionMetadata,
    pub assembler: RefCell<Assembler>,
    pub entry_offset: AssemblyOffset,
    pub body_range: Range<usize>,
}

impl JitFunctionContext {
    pub fn compile(package: &Package, id: u32) -> Result<Self, String> {
        let metadata = FunctionMetadata::new(package, id)?;
        if metadata.definition.code_length == 0 {
            return Err("Cannot JIT compile an external function".into());
        }
        for declaration in metadata
            .definition
            .parameters
            .iter()
            .chain(std::iter::once(&metadata.definition.return_declaration))
        {
            check_register_type(declaration)?;
        }
        let (assembler, entry_offset, body_range) = compile_func(package, &metadata)?;
        Ok(Self {
            metadata,
            assembler: RefCell::new(assembler),
            entry_offset,
            body_range,
        })
    }

    pub fn print_instructions(&self, core_only: bool) {
        info!(
            "=== Native instructions {}",
            if core_only {
                "(without stubs)"
            } else {
                "(full)"
            }
        );
        let reader = self.assembler.borrow().reader();
        let buffer = reader.lock();
        crate::lifecycle::print_native_instructions(&buffer, self.body_range.clone(), core_only);
    }
}

impl FunctionContext for JitFunctionContext {
    fn metadata(&self) -> &FunctionMetadata {
        &self.metadata
    }

    fn invoke(&self, runtime: &RuntimePackage, arguments: &FunctionArguments) -> FunctionResult {
        let definition = &self.metadata.definition;
        arguments.check_count(definition.parameters.len())?;
        let mut registers = [0u64; 8];
        for ((register, value), declaration) in registers
            .iter_mut()
            .zip(&arguments.values)
            .zip(&definition.parameters)
        {
            *register = encode_register(value, declaration)?;
        }
        let reader = self.assembler.borrow().reader();
        let buffer = reader.lock();
        // The generated host entry adapts the platform C ABI to Ginkgo's ABI.
        // Its executable allocation is guarded until the invocation returns.
        let entry: unsafe extern "C" fn(*const RuntimePackage, *const u64) -> u64 =
            unsafe { std::mem::transmute(buffer.ptr(self.entry_offset)) };
        let result = unsafe { entry(runtime, registers.as_ptr()) };
        if definition.return_declaration.type_id == BuiltinType::None as u32 {
            Ok(None)
        } else {
            decode_register(result, &definition.return_declaration).map(Some)
        }
    }
}

pub struct FuncRegisterAllocCtx {
    pub usages: [FuncRegisterUsage; 31],
}

pub enum FuncRegisterUsage {
    Reserved,
    Free,
    Argument(u16),
    Data(u16),
    Temp,
}

impl FuncRegisterAllocCtx {
    pub fn init(func: &Function) -> Self {
        use FuncRegisterUsage::*;

        let mut res = Self {
            usages: [const { Free }; 31],
        };

        res.usages[8] = Reserved;
        res.usages[9] = Temp;
        res.usages[16] = Reserved;
        res.usages[17] = Reserved;
        res.usages[18] = Reserved;
        res.usages[29] = Reserved;
        res.usages[30] = Reserved;

        for (index, usage) in res
            .usages
            .iter_mut()
            .take(func.parameters.len())
            .enumerate()
        {
            *usage = Argument(index as u16);
        }

        res
    }

    pub fn ensure(&mut self, implicit_register_id: u16) -> Result<u8, String> {
        let pos = self.usages.iter().position(|u| match u {
            FuncRegisterUsage::Data(x) | FuncRegisterUsage::Argument(x) => {
                *x == implicit_register_id
            }
            _ => false,
        });
        if let Some(i) = pos {
            return Ok(i as u8);
        }

        let pos = self.usages.iter().position(|u| matches!(u, Free));
        if let Some(i) = pos {
            self.usages[i] = FuncRegisterUsage::Data(implicit_register_id);
            Ok(i as u8)
        } else {
            Err("Allocation out of bound".into())
        }
    }

    pub fn temp(&self) -> Result<u8, String> {
        self.usages
            .iter()
            .position(|u| matches!(u, FuncRegisterUsage::Temp))
            .ok_or("No temp register available".into())
            .map(|p| p as u8)
    }
}
