use core::panic;
use std::{cell::RefCell, collections::BTreeMap, mem, rc::Rc};

use arc_shared::ginkgo::{
    BuiltinType, Instruction, Package, Symbol, instructions::InstructionType,
};
use dynasm::dynasm;
use dynasmrt::{
    AssemblyOffset, DynamicLabel, DynasmApi, DynasmLabelApi, ExecutableBuffer, aarch64::Assembler,
};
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

#[inline]
fn emit_load_u32(ops: &mut Assembler, register: u8, value: u32) {
    aarch64!(ops ; movz W(register), value & 0xffff);
    if value >> 16 != 0 {
        aarch64!(ops ; movk W(register), value >> 16, LSL #16);
    }
}

#[inline]
fn emit_load_u64(ops: &mut Assembler, register: u8, value: u64) {
    emit_load_u32(ops, register, value as u32);
    for shift in [32, 48] {
        let immediate = ((value >> shift) & 0xffff) as u32;
        if immediate != 0 {
            aarch64!(ops ; movk X(register), immediate, LSL shift);
        }
    }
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

#[allow(unused_macros)]
macro_rules! prologue_save_x0_x15 {
    ($ops:ident) => {
        aarch64!($ops
            ; stp x0, x1, [sp, #-128]!
            ; stp x2, x3, [sp, #16]
            ; stp x4, x5, [sp, #32]
            ; stp x6, x7, [sp, #48]
            ; stp x8, x9, [sp, #64]
            ; stp x10, x11, [sp, #80]
            ; stp x12, x13, [sp, #96]
            ; stp x14, x15, [sp, #112]
        );
    };
}

#[allow(unused_macros)]
macro_rules! epilogue_restore_x0_x15 {
    ($ops:ident) => {
        aarch64!($ops
            ; ldp x14, x15, [sp, #112]
            ; ldp x12, x13, [sp, #96]
            ; ldp x10, x11, [sp, #80]
            ; ldp x8, x9, [sp, #64]
            ; ldp x6, x7, [sp, #48]
            ; ldp x4, x5, [sp, #32]
            ; ldp x2, x3, [sp, #16]
            ; ldp x0, x1, [sp], #128
        );
    };
}

macro_rules! emit_binary_op {
    ($ops:ident, $reg_alloc:ident, $instruction:ident, $x:ident) => {{
        let a = $reg_alloc.ensure($x.src_a)?;
        let b = $reg_alloc.ensure($x.src_b)?;
        let d = $reg_alloc.ensure($x.dest)?;

        aarch64!($ops ; $instruction X(d), X(a), X(b));
    }};
}

macro_rules! emit_shift_op {
    ($ops:ident, $reg_alloc:ident, $instruction:ident, $x:ident) => {{
        let s = $reg_alloc.ensure($x.src)?;
        let a = $reg_alloc.ensure($x.amount)?;
        let d = $reg_alloc.ensure($x.dest)?;

        aarch64!($ops ; $instruction X(d), X(a), X(s));
    }};
}

macro_rules! emit_comparison {
    ($ops:ident, $reg_alloc:ident, $condition:ident, $x:ident) => {{
        let l = $reg_alloc.ensure($x.src_l)?;
        let r = $reg_alloc.ensure($x.src_r)?;
        let d = $reg_alloc.ensure($x.dest)?;

        aarch64!($ops
            ; cmp X(l), X(r)
            ; cset X(d), $condition
        );
    }};
}

struct FuncCallPrepProps {
    ireg_ids: Vec<u16>,
    func_id: u32,
}

impl FuncCallPrepProps {
    fn new(id: u32) -> Self {
        FuncCallPrepProps {
            ireg_ids: vec![],
            func_id: id,
        }
    }
}

impl CompiledFunctionCtx {
    pub fn compile(ctx: &Rc<RefCell<Self>>, pkg: &Package) -> Result<(), String> {
        compile_func(ctx, pkg).map(|_| ())
    }

    pub fn invalidate(&mut self) {
        invalidate_func(self)
    }
}

struct FuncCallIntermediate<'a> {
    pkg: &'a Package,
    ctx: Rc<RefCell<CompiledFunctionCtx>>,
    func_id: u32,
}

fn emit_function_call(
    ops: &mut Assembler,
    reg_alloc: &mut FuncRegisterAllocCtx,
    prep: &FuncCallPrepProps,
    intermediate: &FuncCallIntermediate<'_>,
) -> Result<(), String> {
    if prep.ireg_ids.len() > 7 {
        return Err("Function calls support at most 7 arguments".into());
    }

    prologue_save_x0_x15!(ops);

    for (index, &ir) in prep.ireg_ids.iter().enumerate() {
        let source = reg_alloc.ensure(ir)?;
        let argument = (index + 1) as u8;
        if source < 16 {
            // Read the saved value so argument moves can overlap source registers.
            aarch64!(ops ; ldr X(argument), [sp, u32::from(source) * 8]);
        } else {
            aarch64!(ops ; mov X(argument), X(source));
        }
    }

    emit_load_u64(
        ops,
        0,
        intermediate as *const FuncCallIntermediate<'_> as u64,
    );
    emit_load_u64(ops, 30, func_call_handler as *const () as u64);
    aarch64!(ops ; blr x30);

    epilogue_restore_x0_x15!(ops);
    Ok(())
}

#[allow(unused)]
fn compile_func(ctx: &Rc<RefCell<CompiledFunctionCtx>>, pkg: &Package) -> Result<u64, String> {
    let func_id = ctx.borrow().func_id;
    let Symbol::Function(func) = pkg
        .symbols
        .get(&func_id)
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

    let (labels, dyn_labels) = init_labels(&instructions, &mut ops)?;

    let entry = prologue_save_all!(ops);

    let mut reg_alloc = FuncRegisterAllocCtx::init(func);
    let mut fcp = FuncCallPrepProps::new(0);

    // Box each intermediate to keep embedded pointers stable as the vector grows.
    let mut fcis = Vec::<Box<FuncCallIntermediate>>::new();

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
            Add(x) => emit_binary_op!(ops, reg_alloc, add, x),
            Subtract(x) => emit_binary_op!(ops, reg_alloc, sub, x),
            Multiply(x) => emit_binary_op!(ops, reg_alloc, mul, x),
            Divide(x) => emit_binary_op!(ops, reg_alloc, sdiv, x),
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
            LeftShiftArithmetic(x) => emit_shift_op!(ops, reg_alloc, lslv, x),
            RightShiftArithmetic(x) => emit_shift_op!(ops, reg_alloc, asrv, x),
            RightShiftLogical(x) => emit_shift_op!(ops, reg_alloc, lsrv, x),
            BitwiseAnd(x) => emit_binary_op!(ops, reg_alloc, and, x),
            BitwiseOr(x) => emit_binary_op!(ops, reg_alloc, orr, x),
            BitwiseXor(x) => emit_binary_op!(ops, reg_alloc, eor, x),
            BitwiseNot(x) => {
                let a = reg_alloc.ensure(x.src)?;
                let d = reg_alloc.ensure(x.dest)?;

                // d = ~a
                aarch64!(ops ; mvn X(d), X(a));
            }
            Equal(x) => emit_comparison!(ops, reg_alloc, eq, x),
            NotEqual(x) => emit_comparison!(ops, reg_alloc, ne, x),
            LessThan(x) => emit_comparison!(ops, reg_alloc, lt, x),
            LessThanOrEqual(x) => emit_comparison!(ops, reg_alloc, le, x),
            GreaterThan(x) => emit_comparison!(ops, reg_alloc, gt, x),
            GreaterThanOrEqual(x) => emit_comparison!(ops, reg_alloc, ge, x),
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
            }
            PrepareFunctionCall(x) => {
                fcp = FuncCallPrepProps::new(x.function_id);
            }
            Argument(x) => {
                fcp.ireg_ids.push(x.src);
            }
            Invoke(x) => {
                let intermediate = Box::new(FuncCallIntermediate {
                    pkg,
                    ctx: Rc::clone(ctx),
                    func_id: fcp.func_id,
                });
                emit_function_call(&mut ops, &mut reg_alloc, &fcp, &intermediate)?;
                fcis.push(intermediate);
            }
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
                emit_load_u64(&mut ops, d, value as u64);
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

    // print_native_instructions(&buf);

    let result = exec(entry, buf);
    drop(fcis);

    Ok(result)
}

fn exec(entry: AssemblyOffset, buf: ExecutableBuffer) -> u64 {
    let exec: extern "C" fn() -> u64 = unsafe { mem::transmute(buf.ptr(entry)) };

    let result = exec();

    info!("Excution result: {}", result);

    return result
}

fn print_native_instructions(buf: &ExecutableBuffer) {
    let mut addr = buf.ptr(AssemblyOffset(0)) as u64;
    for chunk in buf.chunks_exact(4) {
        let word = u32::from_le_bytes(chunk.try_into().unwrap());
        if let Ok(inst) = exarmo_aarch64::decode_word(word) {
            info!("{:#x}: {}", addr, inst.at(addr));
        }
        addr += 4;
    }
}

fn init_labels(
    instructions: &Vec<&Instruction>,
    ops: &mut Assembler,
) -> Result<(BTreeMap<usize, usize>, BTreeMap<usize, DynamicLabel>), String> {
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
    Ok((labels, dyn_labels))
}

fn invalidate_func(ctx: &mut CompiledFunctionCtx) {
    ctx.warmed_up = false;
}

extern "C" fn func_call_handler(intermediate: &FuncCallIntermediate<'_>, x1: u64, x2: u64, x3: u64, x4: u64, x5: u64, x6: u64, x7: u64) -> u64 {
    info!(
        "Calling function {} from function {} in package {}",
        intermediate.func_id,
        intermediate.ctx.borrow().func_id,
        intermediate.pkg.descriptor.name
    );

    match compile_func(&intermediate.ctx, intermediate.pkg) {
        Ok(res) => return res,
        Err(err) => panic!("Error executing function: {}", err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn function_calls_keep_intermediates_alive_and_preserve_registers() {
        use arc_shared::ginkgo::{Declaration, Function, PackageDescriptor, PackageType};
        use std::sync::Mutex;

        struct CallLogger(Mutex<Vec<String>>);

        impl log::Log for CallLogger {
            fn enabled(&self, _: &log::Metadata<'_>) -> bool {
                true
            }

            fn log(&self, record: &log::Record<'_>) {
                self.0.lock().unwrap().push(record.args().to_string());
            }

            fn flush(&self) {}
        }

        static LOGGER: CallLogger = CallLogger(Mutex::new(Vec::new()));
        log::set_logger(&LOGGER).unwrap();
        log::set_max_level(log::LevelFilter::Info);

        let pkg = Package {
            descriptor: PackageDescriptor {
                package_type: PackageType::Executable,
                name: "JIT call regression".into(),
                version: 1,
                entrypoint_function_id: 4_215_669_112,
                data_alignment_length: 0,
                root_function_table_entry_position: 0,
                root_constant_table_entry_position: 0,
                root_group_table_entry_position: 0,
                region_table_entry_position: 0,
            },
            symbols: BTreeMap::new(),
            constant_pools: vec![],
            instructions: vec![],
        };
        let ctx = Rc::new(RefCell::new(CompiledFunctionCtx {
            func_id: pkg.descriptor.entrypoint_function_id,
            entry_point: 0,
            length: 0,
            warmed_up: false,
        }));
        let func = Function {
            code_offset: 0,
            code_length: 0,
            return_declaration: Declaration {
                dimension: 0,
                mutable: false,
                type_id: BuiltinType::Integer as u32,
                allow_none: false,
            },
            parameters: vec![],
            annotation_ids: vec![],
            generic_type_ids: vec![],
            register_count: 7,
            constant_pool: 0,
        };
        let mut reg_alloc = FuncRegisterAllocCtx::init(&func);
        let mut ops = Assembler::new().unwrap();
        let entry = prologue_save_all!(ops);
        for register in 0..16 {
            emit_load_u64(&mut ops, register, 100 + u64::from(register));
        }

        let mut intermediates = Vec::new();
        for index in 0..32 {
            let prep = FuncCallPrepProps {
                ireg_ids: vec![6, 5, 4, 3, 2, 1, 0],
                func_id: 3_727_227_955 + index,
            };
            let intermediate = Box::new(FuncCallIntermediate {
                pkg: &pkg,
                ctx: Rc::clone(&ctx),
                func_id: prep.func_id,
            });
            emit_function_call(&mut ops, &mut reg_alloc, &prep, &intermediate).unwrap();
            intermediates.push(intermediate);
        }

        // Return zero only if all caller-saved data registers survived every call.
        emit_load_u64(&mut ops, 16, 0);
        for register in 0..16 {
            aarch64!(ops
                ; sub x17, XSP(register), 100 + u32::from(register)
                ; orr x16, x16, x17
            );
        }
        aarch64!(ops ; mov x0, x16);
        epilogue_restore_all!(ops);
        let buf = ops.finalize().unwrap();
        let run: extern "C" fn() -> u64 = unsafe { mem::transmute(buf.ptr(entry)) };
        assert_eq!(run(), 0);

        let calls = LOGGER.0.lock().unwrap();
        for intermediate in &intermediates {
            let expected = format!(
                "Calling function {} from function {} in package {}",
                intermediate.func_id,
                ctx.borrow().func_id,
                pkg.descriptor.name
            );
            assert!(
                calls.contains(&expected),
                "Missing call information: {expected}"
            );
        }

        let prep = FuncCallPrepProps {
            ireg_ids: vec![0; 8],
            func_id: 0,
        };
        let mut ops = Assembler::new().unwrap();
        assert!(emit_function_call(&mut ops, &mut reg_alloc, &prep, &intermediates[0]).is_err());
        assert_eq!(ops.offset().0, 0);
    }

    #[test]
    fn load_u32_uses_word_registers() {
        for value in [0, 0xffff, 0x1_0000, 3_727_227_955, 4_215_669_112, u32::MAX] {
            for register in [0, 9, 30] {
                let mut ops = Assembler::new().unwrap();
                emit_load_u32(&mut ops, register, value);
                let buf = ops.finalize().unwrap();
                let mut expected =
                    vec![0x5280_0000 | ((value & 0xffff) << 5) | u32::from(register)];
                if value >> 16 != 0 {
                    expected.push(0x72a0_0000 | ((value >> 16) << 5) | u32::from(register));
                }
                let words: Vec<_> = buf
                    .chunks_exact(4)
                    .map(|chunk| u32::from_le_bytes(chunk.try_into().unwrap()))
                    .collect();
                assert_eq!(words, expected, "value {value:#x}, register {register}");
            }
        }
    }

    #[test]
    fn load_u64_preserves_all_bits_and_skips_zero_chunks() {
        let values = [
            0,
            0xffff,
            0x1_0000,
            3_727_227_955,
            4_215_669_112,
            u64::from(u32::MAX),
            0x1234_5678_9abc_def0,
            1 << 32,
            1 << 48,
            i64::MAX as u64,
            i64::MIN as u64,
            u64::MAX,
        ];

        for value in values {
            for register in [0, 9, 30] {
                let mut ops = Assembler::new().unwrap();
                emit_load_u64(&mut ops, register, value);
                let buf = ops.finalize().unwrap();
                let expected_count = 1 + [16, 32, 48]
                    .into_iter()
                    .filter(|shift| (value >> shift) & 0xffff != 0)
                    .count();
                assert_eq!(buf.len(), expected_count * 4);

                let mut loaded = 0u64;
                for (index, chunk) in buf.chunks_exact(4).enumerate() {
                    let word = u32::from_le_bytes(chunk.try_into().unwrap());
                    let shift = ((word >> 21) & 3) * 16;
                    let opcode = match (index, shift) {
                        (0, _) => 0x5280_0000,
                        (_, 16) => 0x7280_0000,
                        _ => 0xf280_0000,
                    };
                    assert_eq!(word & 0xff80_001f, opcode | u32::from(register));
                    loaded |= u64::from((word >> 5) & 0xffff) << shift;
                }
                assert_eq!(loaded, value, "register {register}");
            }
        }
    }
}
