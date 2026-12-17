use std::rc::Rc;

use arc_executor::ginkgo::runtime_package;
use arc_jit_shared::{FunctionArguments, RuntimePackage, decode_register};
use arc_shared::{
    common::execution::data::DataValueType,
    ginkgo::{
        BuiltinType, Constant, Declaration, Function, Instruction, Opcode, Operand, Package,
        PackageDescriptor, PackageType, Symbol,
    },
};

use crate::context::JitFunctionContext;

fn declaration(kind: BuiltinType) -> Declaration {
    Declaration {
        dimension: 0,
        mutable: false,
        type_id: kind as u32,
        allow_none: false,
    }
}

fn package() -> Package {
    Package {
        descriptor: PackageDescriptor {
            package_type: PackageType::Executable,
            name: "dispatch tests".into(),
            version: 1,
            entrypoint_function_id: 1,
            data_alignment_length: 0,
            root_function_table_entry_position: 0,
            root_constant_table_entry_position: 0,
            root_group_table_entry_position: 0,
            region_table_entry_position: 0,
        },
        symbols: Default::default(),
        instructions: vec![],
        constant_pools: vec![Default::default()],
    }
}

fn instruction(opcode: Opcode, operands: Vec<Operand>) -> Instruction {
    let flags = match opcode {
        Opcode::PrepareFunctionCall
        | Opcode::UnconditionalJump
        | Opcode::NoOperation
        | Opcode::Label => None,
        _ => Some(0),
    };
    Instruction {
        offset: 0,
        opcode,
        operands,
        flags,
        raw: vec![0; 8],
    }
}

fn binary(opcode: Opcode, a: u16, b: u16, dest: u16) -> Instruction {
    instruction(
        opcode,
        vec![
            Operand::Register(a),
            Operand::Register(b),
            Operand::Register(dest),
        ],
    )
}

fn load(index: u32, dest: u16) -> Instruction {
    instruction(
        Opcode::Load,
        vec![Operand::Constant(index), Operand::Register(dest)],
    )
}

fn ret(register: u16) -> Instruction {
    instruction(Opcode::ReturnWithValue, vec![Operand::Register(register)])
}

fn call(id: u32, arguments: &[u16], dest: u16) -> Vec<Instruction> {
    let mut code = vec![instruction(
        Opcode::PrepareFunctionCall,
        vec![Operand::Symbol(id)],
    )];
    code.extend(
        arguments
            .iter()
            .map(|&register| instruction(Opcode::Argument, vec![Operand::Register(register)])),
    );
    code.push(instruction(Opcode::Invoke, vec![Operand::Register(dest)]));
    code
}

fn add_function(
    package: &mut Package,
    id: u32,
    parameters: Vec<Declaration>,
    result: BuiltinType,
    mut code: Vec<Instruction>,
) {
    let start = package.instructions.len() * 8;
    for (index, instruction) in code.iter_mut().enumerate() {
        instruction.offset = start + index * 8;
    }
    package.symbols.insert(
        id,
        Symbol::Function(Function {
            code_offset: start,
            code_length: code.len() * 8,
            return_declaration: declaration(result),
            parameters,
            annotation_ids: vec![],
            generic_type_ids: vec![],
            register_count: 64,
            constant_pool: 0,
        }),
    );
    package.instructions.extend(code);
}

fn integer_constant(package: &mut Package, id: u32, value: i64) {
    package.constant_pools[0].insert(
        id,
        Constant {
            type_id: BuiltinType::Integer as u32,
            is_array: false,
            raw_value: value.to_le_bytes().to_vec(),
        },
    );
}

fn arguments(values: &[i64]) -> FunctionArguments {
    FunctionArguments::new(
        values
            .iter()
            .map(|&value| {
                decode_register(value as u64, &declaration(BuiltinType::Integer)).unwrap()
            })
            .collect(),
    )
}

fn compile(runtime: &RuntimePackage, id: u32) {
    runtime
        .register(Rc::new(
            JitFunctionContext::compile(&runtime.package, id).unwrap(),
        ))
        .unwrap();
}

fn invoke_integer(runtime: &RuntimePackage, id: u32, values: &[i64]) -> i64 {
    let value = runtime.invoke(id, &arguments(values)).unwrap().unwrap();
    let value = value.borrow();
    let DataValueType::Integer(value) = value.value else {
        panic!("Expected an integer")
    };
    value
}

#[test]
fn runtime_initializes_all_package_functions_before_jit_replacement() {
    let mut package = package();
    integer_constant(&mut package, 0, 42);
    let mut caller = call(2, &[], 0);
    caller.push(ret(0));
    add_function(&mut package, 1, vec![], BuiltinType::Integer, caller);
    for id in [2, 3] {
        add_function(
            &mut package,
            id,
            vec![],
            BuiltinType::Integer,
            vec![load(0, 0), ret(0)],
        );
    }
    package.symbols.insert(4, Symbol::Namespace);
    let runtime = runtime_package(package).unwrap();
    let original = (1..=3)
        .map(|id| runtime.function(id).unwrap())
        .collect::<Vec<_>>();
    for id in 1..=3 {
        assert_eq!(invoke_integer(&runtime, id, &[]), 42);
    }
    assert!(runtime.function(4).is_err());
    compile(&runtime, 1);
    assert!(!Rc::ptr_eq(&original[0], &runtime.function(1).unwrap()));
    for id in 2..=3 {
        assert!(Rc::ptr_eq(
            &original[id as usize - 1],
            &runtime.function(id).unwrap()
        ));
    }
    assert_eq!(invoke_integer(&runtime, 1, &[]), 42);
}

#[test]
fn runtime_reentry_calls_the_function_body() {
    use arc_jit_shared::FunctionContext;

    let mut package = package();
    add_function(
        &mut package,
        1,
        vec![declaration(BuiltinType::Integer)],
        BuiltinType::Integer,
        vec![binary(Opcode::Add, 0, 0, 1), ret(1)],
    );
    let context = JitFunctionContext::compile(&package, 1).unwrap();
    let runtime = runtime_package(package).unwrap();
    let result = context
        .invoke(&runtime, &arguments(&[21]))
        .unwrap()
        .unwrap();
    assert_eq!(
        arc_jit_shared::encode_register(&result, &declaration(BuiltinType::Integer)).unwrap(),
        42
    );
}

#[test]
fn mixed_calls_pass_eight_arguments_and_return_the_result() {
    let mut package = package();
    integer_constant(&mut package, 0, 10);
    let params = vec![declaration(BuiltinType::Integer); 8];
    let mut callee = vec![
        load(0, 8),
        instruction(
            Opcode::Copy,
            vec![Operand::Register(0), Operand::Register(9)],
        ),
    ];
    for source in 1..8 {
        callee.push(binary(Opcode::Multiply, 9, 8, 9));
        callee.push(binary(Opcode::Add, 9, source, 9));
    }
    callee.push(ret(9));
    add_function(
        &mut package,
        0xdead_beef,
        params.clone(),
        BuiltinType::Integer,
        callee,
    );
    let mut caller = call(0xdead_beef, &[7, 6, 5, 4, 3, 2, 1, 0], 8);
    caller.push(ret(8));
    add_function(&mut package, 1, params, BuiltinType::Integer, caller);

    for (caller_jit, callee_jit) in [(false, false), (false, true), (true, false), (true, true)] {
        let runtime = runtime_package(package.clone()).unwrap();
        if caller_jit {
            compile(&runtime, 1);
        }
        if callee_jit {
            compile(&runtime, 0xdead_beef);
        }
        for _ in 0..3 {
            assert_eq!(
                invoke_integer(&runtime, 1, &[1, 2, 3, 4, 5, 6, 7, 8]),
                87_654_321
            );
        }
    }
}

#[test]
fn recursive_calls_release_context_borrows_and_honor_early_returns() {
    let mut package = package();
    integer_constant(&mut package, 0, 1);
    // Count down to the base case without retaining values across the call.
    let mut branch = instruction(
        Opcode::ConditionalJump,
        vec![Operand::Register(2), Operand::Address(1)],
    );
    branch.flags = Some(2); // Jump when n <= 1 is false.
    let mut code = vec![
        load(0, 1),
        binary(Opcode::LessThanOrEqual, 0, 1, 2),
        branch,
        ret(1),
        binary(Opcode::Subtract, 0, 1, 3),
    ];
    code.extend(call(1, &[3], 4));
    code.push(ret(4));
    add_function(
        &mut package,
        1,
        vec![declaration(BuiltinType::Integer)],
        BuiltinType::Integer,
        code,
    );
    for jit in [false, true] {
        let runtime = runtime_package(package.clone()).unwrap();
        if jit {
            compile(&runtime, 1);
        }
        assert_eq!(invoke_integer(&runtime, 1, &[0]), 1);
        assert_eq!(invoke_integer(&runtime, 1, &[7]), 1);
    }
}

#[test]
fn call_results_survive_register_restoration_for_every_destination() {
    // The allocator can use x0-x7, x10-x15, and x19-x28 for values.
    for destination in 0..24 {
        let mut package = package();
        integer_constant(&mut package, 0, 7);
        integer_constant(&mut package, 1, -0x1234_5678_9abc_def);
        let mut caller = (0..24)
            .map(|register| load(0, register))
            .collect::<Vec<_>>();
        caller.extend(call(2, &[], destination));
        for register in 1..24 {
            caller.push(binary(Opcode::Add, 0, register, 0));
        }
        caller.push(ret(0));
        add_function(&mut package, 1, vec![], BuiltinType::Integer, caller);
        add_function(
            &mut package,
            2,
            vec![],
            BuiltinType::Integer,
            vec![load(1, 0), ret(0)],
        );
        for callee_jit in [false, true] {
            let runtime = runtime_package(package.clone()).unwrap();
            compile(&runtime, 1);
            if callee_jit {
                compile(&runtime, 2);
            }
            assert_eq!(
                invoke_integer(&runtime, 1, &[]),
                -0x1234_5678_9abc_def + 23 * 7,
                "destination r{destination}, callee JIT {callee_jit}"
            );
        }
    }
}

#[test]
fn fibonacci_preserves_arguments_and_results_across_recursive_calls() {
    let mut package = package();
    integer_constant(&mut package, 0, 1);
    integer_constant(&mut package, 1, 2);
    integer_constant(&mut package, 2, 10);
    let mut branch = instruction(
        Opcode::ConditionalJump,
        vec![Operand::Register(2), Operand::Address(1)],
    );
    branch.flags = Some(2);
    let mut code = vec![
        load(0, 1),
        binary(Opcode::LessThanOrEqual, 0, 1, 2),
        branch,
        ret(1),
        binary(Opcode::Subtract, 0, 1, 3),
    ];
    code.extend(call(1, &[3], 4));
    code.extend([load(1, 5), binary(Opcode::Subtract, 0, 5, 6)]);
    code.extend(call(1, &[6], 7));
    code.extend([binary(Opcode::Add, 4, 7, 8), ret(8)]);
    add_function(
        &mut package,
        1,
        vec![declaration(BuiltinType::Integer)],
        BuiltinType::Integer,
        code,
    );
    let mut wrapper = vec![load(2, 0)];
    wrapper.extend(call(1, &[0], 1));
    wrapper.push(ret(1));
    add_function(&mut package, 2, vec![], BuiltinType::Integer, wrapper);
    for (caller_jit, callee_jit) in [(false, false), (false, true), (true, false), (true, true)] {
        let runtime = runtime_package(package.clone()).unwrap();
        if caller_jit {
            compile(&runtime, 2);
        }
        if callee_jit {
            compile(&runtime, 1);
        }
        assert_eq!(invoke_integer(&runtime, 2, &[]), 89);
    }
}

#[test]
fn zero_argument_and_void_calls_use_the_same_dispatch_path() {
    let mut package = package();
    integer_constant(&mut package, 0, 42);
    add_function(
        &mut package,
        3,
        vec![],
        BuiltinType::None,
        vec![instruction(Opcode::ReturnWithoutValue, vec![])],
    );
    let mut value = call(3, &[], 0);
    value.extend([load(0, 0), ret(0)]);
    add_function(&mut package, 2, vec![], BuiltinType::Integer, value);
    let mut code = call(2, &[], 0);
    code.push(ret(0));
    add_function(&mut package, 1, vec![], BuiltinType::Integer, code);
    let runtime = runtime_package(package.clone()).unwrap();
    for id in [1, 2, 3] {
        compile(&runtime, id);
    }
    assert_eq!(invoke_integer(&runtime, 1, &[]), 42);
    assert!(
        runtime
            .invoke(3, &FunctionArguments::default())
            .unwrap()
            .is_none()
    );
}

// Abort behavior is tested in a subprocess so the suite can continue running.
fn assert_native_dispatch_aborts(test: &str, mode: &str, message: &str) {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env("ARC_GINKGO_FAILURE_MODE", mode)
        .env("RUST_BACKTRACE", "0")
        .current_dir(std::env::temp_dir())
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "Native dispatch unexpectedly succeeded"
    );
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(output.status.signal(), Some(libc::SIGABRT), "{stderr}");
    }
    assert!(stderr.contains(message), "{stderr}");
}

fn disable_core_dumps() {
    #[cfg(unix)]
    {
        let limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // Limit only the isolated test process that is expected to abort.
        assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_CORE, &limit) }, 0);
    }
}

#[test]
fn native_dispatch_errors_abort() {
    let Ok(mode) = std::env::var("ARC_GINKGO_FAILURE_MODE") else {
        for mode in ["interpreted", "jit"] {
            assert_native_dispatch_aborts("tests::native_dispatch_errors_abort", mode, "feedbeef");
        }
        return;
    };
    disable_core_dumps();
    let mut package = package();
    let mut code = call(2, &[], 0);
    code.push(ret(0));
    add_function(&mut package, 1, vec![], BuiltinType::Integer, code);
    let mut code = call(0xfeed_beef, &[], 0);
    code.push(ret(0));
    add_function(&mut package, 2, vec![], BuiltinType::Integer, code);
    let runtime = runtime_package(package).unwrap();
    compile(&runtime, 1);
    if mode == "jit" {
        compile(&runtime, 2);
    }
    let _ = runtime.invoke(1, &FunctionArguments::default());
    panic!("Native dispatch unexpectedly returned");
}

#[test]
fn interpreter_panics_abort_at_the_native_bridge() {
    if std::env::var_os("ARC_GINKGO_FAILURE_MODE").is_none() {
        assert_native_dispatch_aborts(
            "tests::interpreter_panics_abort_at_the_native_bridge",
            "panic",
            "divide by zero",
        );
        return;
    }
    disable_core_dumps();
    let mut package = package();
    let mut caller = call(2, &[0, 1], 2);
    caller.push(ret(2));
    let params = vec![declaration(BuiltinType::Integer); 2];
    add_function(
        &mut package,
        1,
        params.clone(),
        BuiltinType::Integer,
        caller,
    );
    add_function(
        &mut package,
        2,
        params,
        BuiltinType::Integer,
        vec![binary(Opcode::Divide, 0, 1, 2), ret(2)],
    );
    let runtime = runtime_package(package).unwrap();
    compile(&runtime, 1);
    let _ = runtime.invoke(1, &arguments(&[10, 0]));
    panic!("Native dispatch unexpectedly returned");
}

#[test]
fn compilation_is_separate_from_execution_and_replacement_preserves_active_owners() {
    let mut package = package();
    integer_constant(&mut package, 0, 42);
    add_function(
        &mut package,
        1,
        vec![],
        BuiltinType::Integer,
        vec![load(0, 0), ret(0)],
    );
    let runtime = runtime_package(package.clone()).unwrap();
    let context = Rc::new(JitFunctionContext::compile(&package, 1).unwrap());
    let reader = context.assembler.borrow().reader();
    assert!(!reader.lock().is_empty());
    runtime.register(context.clone()).unwrap();
    compile(&runtime, 1);
    assert_eq!(Rc::strong_count(&context), 1);
    assert_eq!(invoke_integer(&runtime, 1, &[]), 42);
    use arc_jit_shared::FunctionContext;
    assert!(
        context
            .invoke(&runtime, &FunctionArguments::default())
            .unwrap()
            .is_some()
    );
}

#[test]
fn scalar_parameters_and_returns_round_trip() {
    for (kind, bits) in [
        (BuiltinType::Integer, i64::MIN as u64),
        (BuiltinType::Boolean, 1),
        (BuiltinType::Byte, 255),
        (BuiltinType::Char, '你' as u64),
    ] {
        let mut package = package();
        add_function(&mut package, 2, vec![declaration(kind)], kind, vec![ret(0)]);
        let mut caller = call(2, &[0], 0);
        caller.push(ret(0));
        add_function(&mut package, 1, vec![declaration(kind)], kind, caller);
        let runtime = runtime_package(package.clone()).unwrap();
        compile(&runtime, 1);
        compile(&runtime, 2);
        let input = decode_register(bits, &declaration(kind)).unwrap();
        let result = runtime
            .invoke(1, &FunctionArguments::new(vec![input]))
            .unwrap()
            .unwrap();
        assert_eq!(
            arc_jit_shared::encode_register(&result, &declaration(kind)).unwrap(),
            bits
        );
    }
}

#[test]
fn invalid_signatures_instructions_and_argument_counts_are_errors() {
    let mut package = package();
    add_function(
        &mut package,
        2,
        vec![declaration(BuiltinType::String)],
        BuiltinType::String,
        vec![ret(0)],
    );
    assert!(JitFunctionContext::compile(&package, 2).is_err());
    add_function(
        &mut package,
        3,
        vec![declaration(BuiltinType::Integer)],
        BuiltinType::Integer,
        vec![
            instruction(
                Opcode::Clone,
                vec![Operand::Register(0), Operand::Register(1)],
            ),
            ret(1),
        ],
    );
    assert!(JitFunctionContext::compile(&package, 3).is_err());
    add_function(
        &mut package,
        4,
        vec![declaration(BuiltinType::Integer)],
        BuiltinType::Integer,
        vec![ret(0)],
    );
    let runtime = runtime_package(package.clone()).unwrap();
    compile(&runtime, 4);
    assert!(
        runtime
            .invoke(4, &FunctionArguments::default())
            .unwrap_err()
            .contains("Expected 1 arguments")
    );
    let input = decode_register(1, &declaration(BuiltinType::Boolean)).unwrap();
    assert!(
        runtime
            .invoke(4, &FunctionArguments::new(vec![input]))
            .is_err()
    );
}

#[test]
fn jit_calls_existing_standard_library_functions() {
    let mut package = package();
    integer_constant(&mut package, 0, 42);
    let id = b"NArc+NStd+NConsole+FPrintInteger@Sint*Snone"
        .iter()
        .fold(5381u32, |hash, &byte| {
            hash.wrapping_mul(33).wrapping_add(u32::from(byte))
        });
    add_function(
        &mut package,
        id,
        vec![declaration(BuiltinType::Integer)],
        BuiltinType::None,
        vec![],
    );
    let mut caller = call(id, &[0], 1);
    caller.extend([load(0, 2), ret(2)]);
    add_function(
        &mut package,
        1,
        vec![declaration(BuiltinType::Integer)],
        BuiltinType::Integer,
        caller,
    );
    let runtime = runtime_package(package.clone()).unwrap();
    compile(&runtime, 1);
    assert_eq!(invoke_integer(&runtime, 1, &[42]), 42);
}

#[test]
fn jump_flags_and_integer_operations_match_interpretation() {
    for (opcode, a, b, expected) in [
        (Opcode::Subtract, 12, 5, 7),
        (Opcode::Multiply, 12, 5, 60),
        (Opcode::Divide, 12, 5, 2),
        (Opcode::Modulo, -12, 5, -2),
        (Opcode::BitwiseOr, 12, 5, 13),
        (Opcode::BitwiseXor, 12, 5, 9),
        (Opcode::LeftShiftArithmetic, 12, 2, 48),
        (Opcode::RightShiftArithmetic, -12, 2, -3),
    ] {
        let mut package = package();
        add_function(
            &mut package,
            1,
            vec![declaration(BuiltinType::Integer); 2],
            BuiltinType::Integer,
            vec![binary(opcode, 0, 1, 2), ret(2)],
        );
        let runtime = runtime_package(package.clone()).unwrap();
        assert_eq!(invoke_integer(&runtime, 1, &[a, b]), expected, "{opcode:?}");
        compile(&runtime, 1);
        assert_eq!(invoke_integer(&runtime, 1, &[a, b]), expected, "{opcode:?}");
    }
    for flags in [1, 2, 3] {
        let mut package = package();
        integer_constant(&mut package, 0, 10);
        integer_constant(&mut package, 1, 20);
        let mut branch = instruction(
            Opcode::ConditionalJump,
            vec![Operand::Register(0), Operand::Address(2)],
        );
        branch.flags = Some(flags);
        add_function(
            &mut package,
            1,
            vec![declaration(BuiltinType::Boolean)],
            BuiltinType::Integer,
            vec![branch, load(0, 1), ret(1), load(1, 1), ret(1)],
        );
        let runtime = runtime_package(package.clone()).unwrap();
        for bits in [0, 1] {
            let args = FunctionArguments::new(vec![
                decode_register(bits, &declaration(BuiltinType::Boolean)).unwrap(),
            ]);
            let result = runtime.invoke(1, &args).unwrap().unwrap();
            let expected =
                arc_jit_shared::encode_register(&result, &declaration(BuiltinType::Integer))
                    .unwrap();
            compile(&runtime, 1);
            let result = runtime.invoke(1, &args).unwrap().unwrap();
            assert_eq!(
                arc_jit_shared::encode_register(&result, &declaration(BuiltinType::Integer))
                    .unwrap(),
                expected
            );
            runtime
                .register(Rc::new(
                    arc_executor::ginkgo::InterpretedFunctionContext::new(&package, 1).unwrap(),
                ))
                .unwrap();
        }
    }
}

#[test]
fn dispatch_accepts_each_register_argument_count() {
    for count in 0..=8 {
        let mut package = package();
        integer_constant(&mut package, 0, 100);
        let mut callee = vec![load(0, count)];
        for register in 0..count {
            callee.push(binary(Opcode::Add, count, register, count));
        }
        callee.push(ret(count));
        let params = vec![declaration(BuiltinType::Integer); count as usize];
        add_function(
            &mut package,
            2,
            params.clone(),
            BuiltinType::Integer,
            callee,
        );
        let mut caller = call(2, &(0..count).collect::<Vec<_>>(), count);
        caller.push(ret(count));
        add_function(&mut package, 1, params, BuiltinType::Integer, caller);
        let runtime = runtime_package(package.clone()).unwrap();
        compile(&runtime, 1);
        compile(&runtime, 2);
        let values = (1..=i64::from(count)).collect::<Vec<_>>();
        assert_eq!(
            invoke_integer(&runtime, 1, &values),
            100 + values.iter().sum::<i64>()
        );
    }
}

#[test]
fn owned_runtime_can_move_between_native_invocations() {
    let runtime = {
        let mut package = package();
        integer_constant(&mut package, 0, 42);
        let mut caller = call(2, &[], 0);
        caller.push(ret(0));
        add_function(&mut package, 1, vec![], BuiltinType::Integer, caller);
        add_function(
            &mut package,
            2,
            vec![],
            BuiltinType::Integer,
            vec![load(0, 0), ret(0)],
        );
        let runtime = runtime_package(package).unwrap();
        compile(&runtime, 1);
        compile(&runtime, 2);
        assert_eq!(invoke_integer(&runtime, 1, &[]), 42);
        runtime
    };
    let runtime = Box::new(runtime);
    assert_eq!(invoke_integer(&runtime, 1, &[]), 42);
}

#[test]
fn dispatch_passes_all_register_bits_through_the_rust_handler() {
    let values = [
        i64::MIN,
        i64::MAX,
        -1,
        0,
        0x1234_5678_9abc_def0,
        -0x1234_5678_9abc_def0,
        1 << 32,
        1 << 48,
    ];
    for returned_register in 0..8 {
        let mut package = package();
        let parameters = vec![declaration(BuiltinType::Integer); 8];
        let mut caller = call(0xdead_beef, &[0, 1, 2, 3, 4, 5, 6, 7], 8);
        caller.push(ret(8));
        add_function(
            &mut package,
            1,
            parameters.clone(),
            BuiltinType::Integer,
            caller,
        );
        add_function(
            &mut package,
            0xdead_beef,
            parameters,
            BuiltinType::Integer,
            vec![ret(returned_register)],
        );
        for compiled_callee in [false, true] {
            let runtime = runtime_package(package.clone()).unwrap();
            compile(&runtime, 1);
            if compiled_callee {
                compile(&runtime, 0xdead_beef);
            }
            assert_eq!(
                invoke_integer(&runtime, 1, &values),
                values[returned_register as usize]
            );
        }
    }
}
