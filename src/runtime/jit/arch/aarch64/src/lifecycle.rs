use std::mem;

use arc_shared::ginkgo::{Package, Symbol};
use dynasm::dynasm;
use dynasmrt::{DynasmApi, aarch64::Assembler};

use crate::context::CompiledFunctionCtx;

macro_rules! aarch64 {
    ($ops:ident $($t:tt)*) => {
        dynasm!($ops
            ; .arch aarch64
            $($t)*
        )
    };
}

macro_rules! prologue_save_all {
    ($ops:ident) => {{
        let entry = $ops.offset();
        aarch64!($ops
            ; stp x29, x30, [sp, #-160]!
            ; mov x29, sp
            ; stp x19, x20, [sp, #16]
            ; stp x21, x22, [sp, #32]
            ; stp x23, x24, [sp, #48]
            ; stp x25, x26, [sp, #64]
            ; stp x27, x28, [sp, #80]
            ; stp d8,  d9,  [sp, #96]
            ; stp d10, d11, [sp, #112]
            ; stp d12, d13, [sp, #128]
            ; stp d14, d15, [sp, #144]
        );
        entry
    }};
}

macro_rules! epilogue_restore_all {
    ($ops:ident) => {
        aarch64!($ops
            ; ldp d14, d15, [sp, #144]
            ; ldp d12, d13, [sp, #128]
            ; ldp d10, d11, [sp, #112]
            ; ldp d8,  d9,  [sp, #96]
            ; ldp x27, x28, [sp, #80]
            ; ldp x25, x26, [sp, #64]
            ; ldp x23, x24, [sp, #48]
            ; ldp x21, x22, [sp, #32]
            ; ldp x19, x20, [sp, #16]
            ; ldp x29, x30, [sp], #160
            ; ret
        );
    };
}

impl CompiledFunctionCtx {
    pub fn compile(&mut self, pkg: &Package) {
        compile_func(self, pkg);
    }

    pub fn invalidate(&mut self) {
        invalidate_func(self);
    }
}

fn compile_func(ctx: &mut CompiledFunctionCtx, pkg: &Package) -> Result<(), String> {
    let Symbol::Function(func) = pkg
        .symbols
        .get(&ctx.func_id)
        .ok_or("Failed to retrieve function symbol")?
    else {
        return Err("Failed to retrieve function symbol".into());
    };

    let instructions = pkg.instructions
        .iter()
        .skip_while(|&instr| instr.offset < func.code_offset)
        .take_while(|&instr| instr.offset < func.code_length + func.code_offset)
        .collect::<Vec<_>>();

    let mut ops = Assembler::new().map_err(|e| format!("Failed to initialize assembler: {}", e))?;

    let entry = prologue_save_all!(ops);

    for (idx, &instr) in instructions.iter().enumerate() {
        // Code here
    }

    epilogue_restore_all!(ops);

    let buf = ops
        .finalize()
        .map_err(|_| "Failed to finalize compilation".to_string())?;

    let func: extern "C" fn() = unsafe { mem::transmute(buf.ptr(entry)) };

    func();

    Ok(())
}

fn invalidate_func(ctx: &mut CompiledFunctionCtx) {
    ctx.warmed_up = false;
}
