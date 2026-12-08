use std::{collections::BTreeMap, mem};

use arc_shared::ginkgo::{BuiltinType, Package, Symbol, instructions::InstructionType};
use dynasm::dynasm;
use dynasmrt::{AssemblyOffset, DynamicLabel, DynasmApi, DynasmLabelApi, aarch64::Assembler};
use log::{error, info};

use crate::context::{CompiledFunctionCtx, FuncRegisterAllocCtx};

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
            ; epilogue:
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
    pub fn compile(&mut self, pkg: &Package) -> Result<(), String> {
        compile_func(self, pkg)
    }

    pub fn invalidate(&mut self) {
        invalidate_func(self)
    }
}

#[allow(unused)]
fn compile_func(ctx: &mut CompiledFunctionCtx, pkg: &Package) -> Result<(), String> {
    let Symbol::Function(func) = pkg
        .symbols
        .get(&ctx.func_id)
        .ok_or("Failed to retrieve function symbol")?
    else {
        return Err("Failed to retrieve function symbol".into());
    };

    let instructions = pkg
        .instructions
        .iter()
        .skip_while(|&instr| instr.offset < func.code_offset)
        .take_while(|&instr| instr.offset < func.code_length + func.code_offset)
        .collect::<Vec<_>>();

    let mut ops = Assembler::new().map_err(|e| format!("Failed to initialize assembler: {}", e))?;

    let mut labels = BTreeMap::<usize, usize>::new();
    let mut dyn_labels = BTreeMap::<usize, DynamicLabel>::new();
    for (idx, &instr) in instructions.iter().enumerate() {
        // Offset is relative to the next instruction
        let target_offset = match instr.instruction_type().map_err(|err| {
            format!(
                "Failed to convert instruction at offset {}: {}",
                instr.offset, err
            )
        })? {
            InstructionType::ConditionalJump(x) => Some(x.target),
            InstructionType::UnconditionalJump(x) => Some(x.target),
            _ => None,
        };
        let Some(target_offset) = target_offset else {
            continue;
        };

        let target = idx
            .checked_add_signed(1 + isize::from(target_offset))
            .filter(|&target| target < instructions.len())
            .ok_or_else(|| format!("Invalid jump target at instruction index {}", idx))?;
        labels.insert(idx, target);
        dyn_labels.insert(idx, ops.new_dynamic_label());
    }

    let entry = prologue_save_all!(ops);

    let mut reg_alloc = FuncRegisterAllocCtx::init(func);

    for (idx, &instr) in instructions.iter().enumerate() {
        let instr = match instr.instruction_type() {
            Ok(instr) => instr,
            Err(err) => {
                error!(
                    "Failed to convert instruction at offset {}: {}",
                    instr.offset, err
                );
                return Err("Failed to convert instruction".to_string());
            }
        };

        for (s, d) in labels.iter().filter(|&(s, d)| *d == idx) {
            aarch64!(ops ; => dyn_labels[s]);
        }

        use arc_shared::ginkgo::instructions::InstructionType::*;
        match instr {
            NoOperation(_) => aarch64!(ops ; nop),
            Add(x) => {
                let a = reg_alloc.ensure(x.src_a)?;
                let b = reg_alloc.ensure(x.src_b)?;
                let d = reg_alloc.ensure(x.dest)?;

                // d = a + b
                aarch64!(ops ; add X(d), X(a), X(b));
            }
            Subtract(x) => {
                let a = reg_alloc.ensure(x.src_a)?;
                let b = reg_alloc.ensure(x.src_b)?;
                let d = reg_alloc.ensure(x.dest)?;

                // d = a - b
                aarch64!(ops ; sub X(d), X(a), X(b));
            }
            Multiply(x) => {
                let a = reg_alloc.ensure(x.src_a)?;
                let b = reg_alloc.ensure(x.src_b)?;
                let d = reg_alloc.ensure(x.dest)?;

                // d = a * b
                aarch64!(ops ; mul X(d), X(a), X(b));
            }
            Divide(x) => {
                let a = reg_alloc.ensure(x.src_a)?;
                let b = reg_alloc.ensure(x.src_b)?;
                let d = reg_alloc.ensure(x.dest)?;

                // d = a / b
                aarch64!(ops ; sdiv X(d), X(a), X(b));
            }
            Modulo(x) => {
                let a = reg_alloc.ensure(x.src_a)?;
                let b = reg_alloc.ensure(x.src_b)?;
                let t = reg_alloc.temp()?;
                let d = reg_alloc.ensure(x.dest)?;

                // t = a / b
                // d = a - (b * t)
                aarch64!(ops ; udiv X(t), X(a), X(b) ; msub X(d), X(t), X(b), X(a));
            }
            Inverse(x) => {
                let s = reg_alloc.ensure(x.src)?;
                let d = reg_alloc.ensure(x.dest)?;

                // d = -s
                aarch64!(ops ; neg X(d), X(s));
            }
            LeftShiftArithmetic(x) => {
                let s = reg_alloc.ensure(x.src)?;
                let a = reg_alloc.ensure(x.amount)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops ; lslv X(d), X(a), X(s));
            }
            RightShiftArithmetic(x) => {
                let s = reg_alloc.ensure(x.src)?;
                let a = reg_alloc.ensure(x.amount)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops ; asrv X(d), X(a), X(s));
            }
            RightShiftLogical(x) => {
                let s = reg_alloc.ensure(x.src)?;
                let a = reg_alloc.ensure(x.amount)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops ; lsrv X(d), X(a), X(s));
            }
            BitwiseAnd(x) => {
                let a = reg_alloc.ensure(x.src_a)?;
                let b = reg_alloc.ensure(x.src_b)?;
                let d = reg_alloc.ensure(x.dest)?;

                // d = a & b
                aarch64!(ops ; and X(d), X(a), X(b));
            }
            BitwiseOr(x) => {
                let a = reg_alloc.ensure(x.src_a)?;
                let b = reg_alloc.ensure(x.src_b)?;
                let d = reg_alloc.ensure(x.dest)?;

                // d = a | b
                aarch64!(ops ; orr X(d), X(a), X(b));
            }
            BitwiseXor(x) => {
                let a = reg_alloc.ensure(x.src_a)?;
                let b = reg_alloc.ensure(x.src_b)?;
                let d = reg_alloc.ensure(x.dest)?;

                // d = a ^ b
                aarch64!(ops ; eor X(d), X(a), X(b));
            }
            BitwiseNot(x) => {
                let a = reg_alloc.ensure(x.src)?;
                let d = reg_alloc.ensure(x.dest)?;

                // d = ~a
                aarch64!(ops ; mvn X(d), X(a));
            }
            Equal(x) => {
                let l = reg_alloc.ensure(x.src_l)?;
                let r = reg_alloc.ensure(x.src_r)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops
                    ; cmp X(l), X(r)
                    ; cset X(d), eq
                );
            }
            NotEqual(x) => {
                let l = reg_alloc.ensure(x.src_l)?;
                let r = reg_alloc.ensure(x.src_r)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops
                    ; cmp X(l), X(r)
                    ; cset X(d), ne
                );
            }
            LessThan(x) => {
                let l = reg_alloc.ensure(x.src_l)?;
                let r = reg_alloc.ensure(x.src_r)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops
                    ; cmp X(l), X(r)
                    ; cset X(d), lt
                );
            }
            LessThanOrEqual(x) => {
                let l = reg_alloc.ensure(x.src_l)?;
                let r = reg_alloc.ensure(x.src_r)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops
                    ; cmp X(l), X(r)
                    ; cset X(d), le
                );
            }
            GreaterThan(x) => {
                let l = reg_alloc.ensure(x.src_l)?;
                let r = reg_alloc.ensure(x.src_r)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops
                    ; cmp X(l), X(r)
                    ; cset X(d), gt
                );
            }
            GreaterThanOrEqual(x) => {
                let l = reg_alloc.ensure(x.src_l)?;
                let r = reg_alloc.ensure(x.src_r)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops
                    ; cmp X(l), X(r)
                    ; cset X(d), ge
                );
            }
            Label(_) => {}
            UnconditionalJump(x) => {
                aarch64!(ops ; b => dyn_labels[&idx]);
            }
            ConditionalJump(x) => {
                let c = reg_alloc.ensure(x.condition)?;

                if x.condition_true {
                    aarch64!(ops ; cbz X(c), => dyn_labels[&idx]);
                } else if x.condition_false {
                    aarch64!(ops ; cbz X(c), => dyn_labels[&idx]);
                } else {
                    unimplemented!();
                }
            },
            PrepareFunctionCall(x) => todo!(),
            Argument(x) => todo!(),
            Invoke(x) => todo!(),
            ReturnWithValue(x) => {
                let s = reg_alloc.ensure(x.src)?;
                aarch64!(ops ; mov x0, X(s));

                // Skip branching for the tail function
                if instructions.len() - 1 < idx {
                    aarch64!(ops ; b >epilogue);
                }
            }
            ReturnWithoutValue(x) => {
                aarch64!(ops ; b >epilogue);
            }
            Load(x) => {
                let constant = pkg
                    .constant_pools
                    .get(func.constant_pool as usize)
                    .ok_or("Invalid constant pool for function")?
                    .get(&x.constant_index)
                    .ok_or("Invalid constant index for function")?;

                if !matches!(
                    BuiltinType::from_repr(constant.type_id),
                    Some(BuiltinType::Integer)
                ) {
                    return Err("Unsupported data type".into());
                }

                let value = i64::from_le_bytes(
                    (*constant.raw_value)
                        .try_into()
                        .map_err(|_| "Invalid constant value")?,
                );

                let d = reg_alloc.ensure(x.dest)?;
                aarch64!(ops ; mov X(d), value as u64);
            }
            Copy(x) => {
                let s = reg_alloc.ensure(x.src)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops ; mov X(d), X(s));
            }
            Clone(x) => todo!(),
            LoadReference(x) => todo!(),
            InitializeObject(x) => todo!(),
            LogicalAnd(x) => {
                let a = reg_alloc.ensure(x.src_a)?;
                let b = reg_alloc.ensure(x.src_b)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops
                    ; cmp X(a), xzr
                    ; ccmp X(b), xzr, 0b100, ne
                    ; cset X(d), ne
                );
            }
            LogicalOr(x) => {
                let a = reg_alloc.ensure(x.src_a)?;
                let b = reg_alloc.ensure(x.src_b)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops
                    ; cmp X(a), xzr
                    ; ccmp X(b), xzr, 0b100, eq
                    ; cset X(d), ne
                );
            }
            LogicalXor(x) => {
                let a = reg_alloc.ensure(x.src_a)?;
                let b = reg_alloc.ensure(x.src_b)?;
                let t = reg_alloc.temp()?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops
                    ; cmp X(a), xzr
                    ; cset X(d), ne
                    ; cmp X(b), xzr
                    ; cset X(t), ne
                    ; eor X(d), X(d), X(t)
                );
            }
            LogicalNot(x) => {
                let s = reg_alloc.ensure(x.src)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops
                    ; cmp X(s), xzr
                    ; cset X(d), eq);
            }
            LoadField(x) => todo!(),
            StoreField(x) => todo!(),
            LoadArray(x) => todo!(),
            StoreArray(x) => todo!(),
        }
    }

    epilogue_restore_all!(ops);

    ops.commit()
        .map_err(|e| format!("Failed to commit compilation: {}", e))?;

    let buf = ops
        .finalize()
        .map_err(|_| "Failed to finalize compilation".to_string())?;

    let mut addr = buf.ptr(AssemblyOffset(0)) as u64;
    for chunk in buf.chunks_exact(4) {
        let word = u32::from_le_bytes(chunk.try_into().unwrap());
        if let Ok(inst) = exarmo_aarch64::decode_word(word) {
            info!("{:#x}: {}", addr, inst.at(addr));
        }
        addr += 4;
    }

    let exec: fn() -> u64 = unsafe { mem::transmute(buf.ptr(entry)) };

    info!("Excution result: {}", exec());

    Ok(())
}

fn invalidate_func(ctx: &mut CompiledFunctionCtx) {
    ctx.warmed_up = false;
}
