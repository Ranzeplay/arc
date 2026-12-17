use std::{collections::BTreeMap, ops::Range};

use arc_jit_shared::{
    FunctionArguments, FunctionMetadata, RuntimePackage, check_register_type, decode_register,
    encode_register,
};

use arc_shared::ginkgo::{
    BuiltinType, Instruction, Package, Symbol, instructions::InstructionType,
};
use dynasm::dynasm;
use dynasmrt::{
    AssemblyOffset, DynamicLabel, DynasmApi, DynasmLabelApi, ExecutableBuffer, aarch64::Assembler,
};
use log::{error, info};

use crate::context::FuncRegisterAllocCtx;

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

macro_rules! save_callee_registers {
    ($ops:ident) => {{
        let entry = $ops.offset();
        aarch64!($ops
            ; stp x29, x30, [sp, #-176]!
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
            ; str x17, [sp, #160]
        );
        entry
    }};
}

macro_rules! restore_callee_registers {
    ($ops:ident) => {
        aarch64!($ops
            ; epilogue:
            ; ldr x17, [sp, #160]
            ; ldp d14, d15, [sp, #144]
            ; ldp d12, d13, [sp, #128]
            ; ldp d10, d11, [sp, #112]
            ; ldp d8,  d9,  [sp, #96]
            ; ldp x27, x28, [sp, #80]
            ; ldp x25, x26, [sp, #64]
            ; ldp x23, x24, [sp, #48]
            ; ldp x21, x22, [sp, #32]
            ; ldp x19, x20, [sp, #16]
            ; ldp x29, x30, [sp], #176
            ; ret
        );
    };
}

macro_rules! save_caller_registers {
    ($ops:ident) => {
        aarch64!($ops
            ; stp x0,  x1,  [sp, #-128]!
            ; stp x2,  x3,  [sp, #16]
            ; stp x4,  x5,  [sp, #32]
            ; stp x6,  x7,  [sp, #48]
            ; stp x8,  x9,  [sp, #64]
            ; stp x10, x11, [sp, #80]
            ; stp x12, x13, [sp, #96]
            ; stp x14, x15, [sp, #112]
        );
    };
}

macro_rules! restore_caller_registers {
    ($ops:ident) => {
        aarch64!($ops
            ; ldp x14, x15, [sp, #112]
            ; ldp x12, x13, [sp, #96]
            ; ldp x10, x11, [sp, #80]
            ; ldp x8,  x9,  [sp, #64]
            ; ldp x6,  x7,  [sp, #48]
            ; ldp x4,  x5,  [sp, #32]
            ; ldp x2,  x3,  [sp, #16]
            ; ldp x0,  x1,  [sp], #128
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

        aarch64!($ops ; $instruction X(d), X(s), X(a));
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

fn emit_argument_moves(ops: &mut Assembler, sources: &[u8]) {
    let mut moves = sources
        .iter()
        .enumerate()
        .map(|(destination, &source)| (destination as u8, source))
        .filter(|(destination, source)| destination != source)
        .collect::<Vec<_>>();
    while !moves.is_empty() {
        if let Some(index) = moves
            .iter()
            .position(|(destination, _)| !moves.iter().any(|(_, source)| source == destination))
        {
            let (destination, source) = moves.remove(index);
            aarch64!(ops ; mov X(destination), X(source));
        } else {
            // Break a register cycle using x8, which is reserved for call setup.
            let source = moves[0].1;
            aarch64!(ops ; mov x8, X(source));
            for (_, pending_source) in &mut moves {
                if *pending_source == source {
                    *pending_source = 8;
                }
            }
        }
    }
}

fn emit_function_call(
    ops: &mut Assembler,
    reg_alloc: &mut FuncRegisterAllocCtx,
    prep: &FuncCallPrepProps,
    destination: u16,
    dispatch_label: DynamicLabel,
) -> Result<(), String> {
    let sources = prep
        .ireg_ids
        .iter()
        .map(|&register| reg_alloc.ensure(register))
        .collect::<Result<Vec<_>, _>>()?;
    let destination = reg_alloc.ensure(destination)?;

    save_caller_registers!(ops);
    emit_argument_moves(ops, &sources);
    // Pass the target function ID to package function dispatch in x16.
    emit_load_u32(ops, 16, prep.func_id);

    // Reload the runtime pointer for package function dispatch in x17.
    aarch64!(ops ; ldr x17, [x29, #160]);

    // Call package function dispatch with arguments in x0 through x7.
    aarch64!(ops ; bl =>dispatch_label);

    // Move the return value from x0 to x16 temporarily since x16 does not restore in the caller's context.
    aarch64!(ops ; mov x16, x0);
    restore_caller_registers!(ops);
    // Move the return value from x16 to the destination register.
    aarch64!(ops ; mov X(destination), x16);
    Ok(())
}

/// Emits the entry used by Rust to call a JIT function.
/// Loads raw arguments from the array into x0 through x7 and moves the runtime to x17.
/// The C ABI passes the runtime pointer in x0 and the argument array pointer in x1.
fn emit_jit_function_entry(ops: &mut Assembler, native_entry: DynamicLabel) {
    aarch64!(ops
        ; stp x29, x30, [sp, #-16]!
        ; mov x29, sp
        ; mov x17, x0
        ; mov x8, x1
        ; ldp x0, x1, [x8]
        ; ldp x2, x3, [x8, #16]
        ; ldp x4, x5, [x8, #32]
        ; ldp x6, x7, [x8, #48]
        ; bl =>native_entry
        ; ldp x29, x30, [sp], #16
        ; ret
    );
}

/// Emits dispatch from JIT code to a function in the runtime package.
/// The Rust handler resolves the function ID to an interpreted or JIT target.
/// Leaves x0 through x7 in place for the Rust handler's first eight arguments.
/// The ninth argument is a u32 at sp, followed by the runtime pointer at sp + 8.
/// Both AAPCS64 and Apple's ABI use these offsets for this parameter sequence.
fn emit_package_function_dispatch(ops: &mut Assembler, dispatch_label: DynamicLabel) {
    aarch64!(ops
        ; =>dispatch_label
        ; stp x29, x30, [sp, #-16]!
        ; mov x29, sp
        ; sub sp, sp, #16
        ; str w16, [sp]
        ; str x17, [sp, #8]
    );
    emit_load_u64(ops, 8, func_call_handler as *const () as u64);
    aarch64!(ops
        ; blr x8
        ; add sp, sp, #16
        ; ldp x29, x30, [sp], #16
        ; ret
    );
}

pub(crate) fn compile_func(
    pkg: &Package,
    metadata: &FunctionMetadata,
) -> Result<(Assembler, AssemblyOffset, Range<usize>), String> {
    let func = &metadata.definition;
    let end = func
        .code_offset
        .checked_add(func.code_length)
        .ok_or("Function code range overflows")?;
    pkg.instructions
        .binary_search_by_key(&func.code_offset, |instruction| instruction.offset)
        .map_err(|_| "Function code offset not found in instructions")?;
    let instructions = pkg
        .instructions
        .iter()
        .skip_while(|&instr| instr.offset < func.code_offset)
        .take_while(|&instr| instr.offset < end)
        .collect::<Vec<_>>();

    let mut ops = Assembler::new().map_err(|e| format!("Failed to initialize assembler: {}", e))?;

    let (labels, dyn_labels) = init_labels(&instructions, &mut ops)?;

    let native_entry = ops.new_dynamic_label();
    let dispatch_label = ops.new_dynamic_label();
    let entrypoint = ops.offset();

    emit_jit_function_entry(&mut ops, native_entry);
    emit_package_function_dispatch(&mut ops, dispatch_label);

    aarch64!(ops ; =>native_entry);
    save_callee_registers!(ops);
    let body_start = ops.offset().0;

    let mut reg_alloc = FuncRegisterAllocCtx::init(func);
    let mut fcp = FuncCallPrepProps::new(0);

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

        for (s, _) in labels.iter().filter(|&(_, d)| *d == idx) {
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
                aarch64!(ops ; sdiv X(t), X(a), X(b) ; msub X(d), X(t), X(b), X(a));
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
            UnconditionalJump(_) => {
                aarch64!(ops ; b => dyn_labels[&idx]);
            }
            ConditionalJump(x) => {
                let c = reg_alloc.ensure(x.condition)?;

                if x.condition_true && x.condition_false {
                    aarch64!(ops ; b => dyn_labels[&idx]);
                } else if x.condition_true {
                    aarch64!(ops ; cbnz X(c), => dyn_labels[&idx]);
                } else if x.condition_false {
                    aarch64!(ops ; cbz X(c), => dyn_labels[&idx]);
                } else {
                    return Err("Conditional jump has no condition flag".into());
                }
            }
            PrepareFunctionCall(x) => {
                fcp = FuncCallPrepProps::new(x.function_id);
            }
            Argument(x) => {
                fcp.ireg_ids.push(x.src);
            }
            Invoke(x) => {
                if let Some(symbol) = pkg.symbols.get(&fcp.func_id) {
                    let Symbol::Function(target) = symbol else {
                        return Err("Call target is not a function".into());
                    };
                    if target.parameters.len() != fcp.ireg_ids.len() {
                        return Err(format!(
                            "Expected {} arguments, received {}",
                            target.parameters.len(),
                            fcp.ireg_ids.len()
                        ));
                    }
                    for declaration in target
                        .parameters
                        .iter()
                        .chain(std::iter::once(&target.return_declaration))
                    {
                        check_register_type(declaration)?;
                    }
                }
                emit_function_call(&mut ops, &mut reg_alloc, &fcp, x.dest, dispatch_label)?;
            }
            ReturnWithValue(x) => {
                let s = reg_alloc.ensure(x.src)?;
                aarch64!(ops
                    ; mov x0, X(s)
                    ; b >epilogue
                );
            }
            ReturnWithoutValue(_) => {
                aarch64!(ops
                    ; mov x0, 0
                    ; b >epilogue
                );
            }
            Load(x) => {
                let constant = pkg
                    .constant_pools
                    .get(func.constant_pool as usize)
                    .ok_or("Invalid constant pool for function")?
                    .get(&x.constant_index)
                    .ok_or("Invalid constant index for function")?;

                if constant.is_array {
                    return Err("JIT array constants are unsupported".into());
                }
                let value = match BuiltinType::from_repr(constant.type_id) {
                    Some(BuiltinType::Integer) => u64::from_le_bytes(
                        constant
                            .raw_value
                            .as_slice()
                            .try_into()
                            .map_err(|_| "Invalid integer constant")?,
                    ),
                    Some(BuiltinType::Boolean)
                        if matches!(constant.raw_value.as_slice(), [0] | [1]) =>
                    {
                        u64::from(constant.raw_value[0])
                    }
                    Some(BuiltinType::Byte) if constant.raw_value.len() == 1 => {
                        u64::from(constant.raw_value[0])
                    }
                    Some(BuiltinType::Char) => {
                        let value = u32::from_le_bytes(
                            constant
                                .raw_value
                                .as_slice()
                                .try_into()
                                .map_err(|_| "Invalid character constant")?,
                        );
                        char::from_u32(value).ok_or("Invalid character constant")?;
                        u64::from(value)
                    }
                    _ => return Err("Unsupported JIT constant type".into()),
                };

                let d = reg_alloc.ensure(x.dest)?;
                emit_load_u64(&mut ops, d, value);
            }
            Copy(x) => {
                let s = reg_alloc.ensure(x.src)?;
                let d = reg_alloc.ensure(x.dest)?;

                aarch64!(ops ; mov X(d), X(s));
            }
            Clone(_) => return Err("JIT clone instruction is unsupported".into()),
            LoadReference(_) => return Err("JIT reference instruction is unsupported".into()),
            InitializeObject(_) => return Err("JIT object instruction is unsupported".into()),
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
            LoadField(_) => return Err("JIT LoadField instruction is unsupported".into()),
            StoreField(_) => return Err("JIT StoreField instruction is unsupported".into()),
            LoadArray(_) => return Err("JIT LoadArray instruction is unsupported".into()),
            StoreArray(_) => return Err("JIT StoreArray instruction is unsupported".into()),
        }
    }

    let body_end = ops.offset().0;
    // aarch64!(ops ; mov x0, 0);
    restore_callee_registers!(ops);

    ops.commit()
        .map_err(|error| format!("Failed to commit compilation: {error}"))?;

    Ok((ops, entrypoint, body_start..body_end))
}

pub(crate) fn print_native_instructions(
    buf: &ExecutableBuffer,
    body: Range<usize>,
    core_only: bool,
) {
    if !log::log_enabled!(log::Level::Info) {
        return;
    }
    let start = if core_only { body.start } else { 0 };
    let end = if core_only { body.end } else { buf.len() };
    let mut addr = buf.ptr(AssemblyOffset(start)) as u64;
    for (index, chunk) in buf[start..end].chunks_exact(4).enumerate() {
        let offset = start + index * 4;
        if !core_only && offset == body.start {
            info!("");
        }
        if !core_only && offset == body.end {
            info!("");
        }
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

// The platform ABI passes the first eight parameters in x0 through x7.
#[allow(clippy::too_many_arguments)]
extern "C" fn func_call_handler(
    a0: u64,
    a1: u64,
    a2: u64,
    a3: u64,
    a4: u64,
    a5: u64,
    a6: u64,
    a7: u64,
    function_id: u32,
    runtime: &RuntimePackage,
) -> u64 {
    // Capture values in Rust before lookup or argument conversion. The compiler
    // preserves their values across any calls needed for dispatch setup.
    let registers = [a0, a1, a2, a3, a4, a5, a6, a7];
    // This non-unwinding C boundary aborts on panic. Dispatch failures therefore
    // fail fast without unwinding through generated instructions.
    let result = (|| -> Result<u64, String> {
        let metadata = FunctionMetadata::new(&runtime.package, function_id)?;
        let function = &metadata.definition;
        let arguments = registers
            .iter()
            .zip(&function.parameters)
            .map(|(&value, declaration)| decode_register(value, declaration))
            .collect::<Result<Vec<_>, _>>()?;
        let result = runtime.invoke(function_id, &FunctionArguments::new(arguments))?;
        if function.return_declaration.type_id == BuiltinType::None as u32 {
            Ok(0)
        } else {
            let result = result.ok_or("Function did not return its declared value")?;
            encode_register(&result, &function.return_declaration)
        }
    })();
    result.unwrap_or_else(|error| panic!("Function 0x{function_id:08x} dispatch failed: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argument_moves_use_only_registers_and_handle_overlaps() {
        let cases: &[&[u8]] = &[
            &[],
            &[0],
            &[1, 0],
            &[1, 2, 0],
            &[0, 1, 2, 3, 4, 5, 6, 7],
            &[7, 6, 5, 4, 3, 2, 1, 0],
            &[1, 2, 3, 4, 5, 6, 7, 0],
            &[0, 0, 0, 0, 0, 0, 0, 0],
            &[1, 0, 1, 0, 5, 4, 5, 4],
            &[10, 0, 11, 2, 12, 4, 15, 6],
        ];
        let values: [u64; 16] = std::array::from_fn(|index| 0x1234_5678_9abc_de00 + index as u64);
        for &sources in cases {
            let mut ops = Assembler::new().unwrap();
            // Test entry receives input and output arrays through the C ABI.
            aarch64!(ops
                ; mov x16, x0
                ; mov x17, x1
                ; ldp x0, x1, [x16]
                ; ldp x2, x3, [x16, #16]
                ; ldp x4, x5, [x16, #32]
                ; ldp x6, x7, [x16, #48]
                ; ldp x10, x11, [x16, #80]
                ; ldp x12, x13, [x16, #96]
                ; ldp x14, x15, [x16, #112]
            );
            let start = ops.offset().0;
            emit_argument_moves(&mut ops, sources);
            let end = ops.offset().0;
            aarch64!(ops
                ; stp x0, x1, [x17]
                ; stp x2, x3, [x17, #16]
                ; stp x4, x5, [x17, #32]
                ; stp x6, x7, [x17, #48]
                ; ret
            );
            let buffer = ops.finalize().unwrap();
            for chunk in buffer[start..end].chunks_exact(4) {
                let word = u32::from_le_bytes(chunk.try_into().unwrap());
                // Every argument instruction must be a register-to-register MOV.
                assert_eq!(word & 0xffe0_ffe0, 0xaa00_03e0);
            }
            let run: unsafe extern "C" fn(*const u64, *mut u64) =
                unsafe { std::mem::transmute(buffer.ptr(AssemblyOffset(0))) };
            let mut result = [0; 8];
            unsafe { run(values.as_ptr(), result.as_mut_ptr()) };
            let expected = std::array::from_fn(|index| {
                values[sources.get(index).copied().unwrap_or(index as u8) as usize]
            });
            assert_eq!(result, expected, "sources {sources:?}");
        }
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
