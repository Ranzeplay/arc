use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Fixture(PathBuf);

impl Fixture {
    fn new(bytes: &[u8]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "arc-cmdec-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&path, bytes).unwrap();
        Self(path)
    }

    fn run(&self, command: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_arc_cli"))
            .env("RUST_LOG", "info")
            .env("NO_COLOR", "1")
            .args(command.split_whitespace())
            .arg(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn package() -> Vec<u8> {
    package_with_symbol(&[42, 0, 0, 0, 1], &[])
}

fn package_with_symbol(symbol: &[u8], code: &[u8]) -> Vec<u8> {
    package_with_symbols(&[symbol], code)
}

fn package_with_symbols(symbols: &[&[u8]], code: &[u8]) -> Vec<u8> {
    package_with_pools(symbols, &[vec![]], code)
}

fn package_with_pools(symbols: &[&[u8]], pools: &[Vec<(u32, i64)>], code: &[u8]) -> Vec<u8> {
    let mut bytes = b"GINKGO\0\0".to_vec();
    bytes.extend(2u32.to_le_bytes());
    bytes.push(0); // Library.
    bytes.extend(0u64.to_le_bytes()); // Empty package name.
    bytes.extend(1i64.to_le_bytes());
    bytes.extend([0; 44]); // Entrypoint, alignment and reserved positions.
    bytes.extend((symbols.len() as u32).to_le_bytes());
    for symbol in symbols {
        bytes.extend(*symbol);
    }
    bytes.extend((pools.len() as u32).to_le_bytes());
    for pool in pools {
        bytes.extend((pool.len() as u32).to_le_bytes());
        for (id, value) in pool {
            bytes.extend(id.to_le_bytes());
            bytes.extend(2u32.to_le_bytes()); // Integer.
            bytes.push(0); // Scalar.
            bytes.extend(8u64.to_le_bytes());
            bytes.extend(value.to_le_bytes());
        }
    }
    bytes.extend(code);
    let payload = &bytes[12..];
    let mut envelope = b"GINKGO\0\0\x02\0\0\0\0".to_vec();
    envelope.extend((payload.len() as u64).to_le_bytes());
    envelope.extend((payload.len() as u64).to_le_bytes());
    envelope.extend(payload);
    envelope
}

fn function_package(code: &[u8]) -> Vec<u8> {
    let symbol = function_symbol(42, 0, code.len(), 1, 2);
    package_with_symbol(&symbol, code)
}

fn function_symbol(id: u32, offset: usize, length: usize, parameters: u32, type_id: u8) -> Vec<u8> {
    let declaration = [0, 0, 0, 0, 0, type_id, 0, 0, 0, 0];
    let mut symbol = id.to_le_bytes().to_vec();
    symbol.push(2); // Function.
    symbol.extend((offset as i64).to_le_bytes());
    symbol.extend((length as i64).to_le_bytes());
    symbol.extend(declaration);
    symbol.extend(parameters.to_le_bytes());
    for _ in 0..parameters {
        symbol.extend(declaration);
    }
    symbol.extend(0u32.to_le_bytes()); // Annotations.
    symbol.extend(0u32.to_le_bytes()); // Generics.
    symbol.extend(2i64.to_le_bytes()); // Register count.
    symbol.extend(0u32.to_le_bytes()); // Constant pool.
    symbol
}

#[test]
fn local_jit_displays_all_instructions_without_executing() {
    // One integer parameter, compute twice its value, and return it.
    let code = [0x01, 0, 0, 0, 0, 1, 0, 0, 0x1a, 1, 0, 0];
    let fixture = Fixture::new(&function_package(&code));
    // A parameter is required, so an attempt to execute would fail.
    let output = fixture.run("decode local", &["42", "--jit"]);
    let text = stderr(&output);
    assert!(output.status.success(), "{text}");
    assert!(!text.contains("Expected 1 arguments"), "{text}");
    let text = text
        .to_lowercase()
        .replace('\t', " ")
        .replace("[*] \n", "\n");
    assert!(text.contains("add x1, x0, x0"), "{text}");
    assert!(text.contains("mov x0, x1"), "{text}");
    let sections: Vec<_> = text.split("\n\n").collect();
    assert_eq!(sections.len(), 3, "{text}");
    let body: Vec<_> = sections[1].lines().collect();
    assert_eq!(body.len(), 3, "{text}");
    assert!(body[0].contains("add x1, x0, x0"), "{text}");
    assert!(body[1].contains("mov x0, x1"), "{text}");
    assert!(body[2].contains(": b "), "{text}");
    assert!(sections[0].contains("stp"), "{text}");
    for restored in ["ldp", "blr", "ret"] {
        assert!(sections[2].contains(restored), "{text}");
    }
    assert!(!text.contains("execution result"), "{text}");
}

#[test]
fn local_jit_calls_do_not_save_source_registers() {
    // Pass the parameter to another function and return only the call result.
    let code = [
        0x17, 0xef, 0xbe, 0xad, 0xde, 0x18, 0, 0, 0, 0x19, 1, 0, 0, 0x1a, 1, 0, 0,
    ];
    let fixture = Fixture::new(&function_package(&code));
    let output = fixture.run("decode local", &["42", "--jit"]);
    let text = stderr(&output)
        .to_lowercase()
        .replace('\t', " ")
        .replace("[*] \n", "\n");
    assert!(output.status.success(), "{text}");
    assert!(!text.contains("expected 1 arguments"), "{text}");
    let body = text.split("\n\n").nth(1).unwrap();
    assert!(body.contains("blr x8"), "{text}");
    assert!(body.contains("mov x1, x0"), "{text}");
    for removed in ["stp", "ldp", "[sp", "mov x17, x0", "mov x1, x17"] {
        assert!(!body.contains(removed), "{text}");
    }
}

#[test]
fn exec_jit_compiles_and_runs_all_package_functions() {
    // Both the entry and its callee are eagerly compiled before invocation.
    let caller = [0x17, 2, 0, 0, 0, 0x19, 0, 0, 0, 0x1b, 0];
    let callee = [0x1b, 0];
    let caller_symbol = function_symbol(42, 0, caller.len(), 0, 0);
    let callee_symbol = function_symbol(2, caller.len(), callee.len(), 0, 0);
    let code = [caller.as_slice(), callee.as_slice()].concat();
    let fixture = Fixture::new(&executable(
        package_with_symbols(&[&caller_symbol, &callee_symbol], &code),
        42,
    ));
    let output = fixture.run("exec", &["--jit", "--repeat", "2"]);
    assert!(output.status.success(), "{}", stderr(&output));
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn exec_selects_a_parameterless_function_in_libraries_and_executables() {
    let print_id = b"NArc+NStd+NConsole+FPrintInteger@Sint*Snone"
        .iter()
        .fold(5381u32, |hash, &byte| {
            hash.wrapping_mul(33).wrapping_add(u32::from(byte))
        });
    let entry_code = [0x1b, 0];
    let mut selected_code = vec![0x1c, 0, 0, 0, 0, 0, 0, 0, 0x17];
    selected_code.extend(print_id.to_le_bytes());
    selected_code.extend([0x18, 0, 0, 0, 0x19, 1, 0, 0, 0x1b, 0]);
    let entry = function_symbol(42, 0, entry_code.len(), 0, 0);
    let selected = function_symbol(99, entry_code.len(), selected_code.len(), 0, 0);
    let mut external = function_symbol(print_id, 0, 0, 1, 2);
    external[26..30].copy_from_slice(&0u32.to_le_bytes()); // Return none.
    let code = [entry_code.as_slice(), selected_code.as_slice()].concat();
    let library = package_with_pools(&[&entry, &selected, &external], &[vec![(0, 7)]], &code);
    for (is_library, bytes) in [(true, library.clone()), (false, executable(library, 42))] {
        let fixture = Fixture::new(&bytes);
        for selection in [["--function", "99"], ["-f", "0x63"]] {
            for jit in [false, true] {
                let mut arguments = selection.to_vec();
                arguments.extend(["--repeat", "2"]);
                if jit {
                    arguments.push("--jit");
                }
                let output = fixture.run("exec", &arguments);
                let text = stderr(&output);
                assert!(output.status.success(), "{arguments:?}\n{text}");
                assert_eq!(
                    text.matches("Executing function #0x00000063 from a library package")
                        .count(),
                    usize::from(is_library),
                    "{text}"
                );
                assert_eq!(
                    String::from_utf8_lossy(&output.stdout).matches('7').count(),
                    2
                );
                assert!(!text.contains("=== Instructions"), "{text}");
            }
        }
    }
}

#[test]
fn exec_selected_function_can_return_a_value() {
    let code = [0x1c, 0, 0, 0, 0, 0, 0, 0, 0x1a, 0, 0, 0];
    let symbol = function_symbol(42, 0, code.len(), 0, 2);
    for value in [-123, 0, 123] {
        let fixture = Fixture::new(&package_with_pools(&[&symbol], &[vec![(0, value)]], &code));
        for jit in [false, true] {
            for repeat in ["0", "1", "2"] {
                let mut flags = vec!["-f", "42", "--repeat", repeat];
                if jit {
                    flags.push("-j");
                }
                let output = fixture.run("exec", &flags);
                assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
                assert_eq!(
                    String::from_utf8_lossy(&output.stdout),
                    format!("{value}\n").repeat(repeat.parse().unwrap())
                );
            }
        }
        // Executing a package keeps its existing output behavior.
        let executable = Fixture::new(&executable(
            package_with_pools(&[&symbol], &[vec![(0, value)]], &code),
            42,
        ));
        for flags in [vec![], vec!["-j"]] {
            let output = executable.run("exec", &flags);
            assert!(output.status.success(), "{}", stderr(&output));
            assert!(output.stdout.is_empty());
        }
    }
}

#[test]
fn exec_selected_function_without_a_return_value_prints_nothing() {
    let code = [0x1b, 0];
    let symbol = function_symbol(42, 0, code.len(), 0, 0);
    let fixture = Fixture::new(&package_with_symbol(&symbol, &code));
    for flags in [vec!["-f", "42"], vec!["-f", "42", "-j"]] {
        let output = fixture.run("exec", &flags);
        assert!(output.status.success(), "{}", stderr(&output));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn exec_selected_function_reports_invalid_targets() {
    let code = [0x1a, 0, 0, 0];
    let parameterized = function_symbol(42, 0, code.len(), 1, 2);
    let external = function_symbol(99, 0, 0, 0, 0);
    let fixture = Fixture::new(&package_with_symbols(
        &[&parameterized, &external, &[100, 0, 0, 0, 1]],
        &code,
    ));
    for (id, message) in [
        ("42", "Function #0x0000002A must have no parameters"),
        ("99", "Function #0x00000063 is external"),
        ("100", "Symbol #0x00000064 is not a function"),
        ("1", "Function #0x00000001 not found"),
        ("bad", "Invalid function ID"),
        ("4294967296", "Invalid function ID"),
    ] {
        for jit in [false, true] {
            let mut arguments = vec!["--function", id];
            if jit {
                arguments.push("-j");
            }
            let output = fixture.run("exec", &arguments);
            let text = stderr(&output);
            assert!(!output.status.success(), "{arguments:?}\n{text}");
            assert!(text.contains(message), "{text}");
            assert!(!text.contains("panicked"), "{text}");
        }
    }
    let output = fixture.run("exec", &["--function", "42", "extra"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("cannot be used with"));
}

#[test]
fn exec_selected_function_retains_eager_jit_compilation() {
    let code = [0x1b, 0];
    let selected = function_symbol(42, 0, code.len(), 0, 0);
    let unsupported = function_symbol(99, code.len(), code.len(), 0, 5);
    let fixture = Fixture::new(&package_with_symbols(
        &[&selected, &unsupported],
        &code.repeat(2),
    ));
    let output = fixture.run("exec", &["-f", "42"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let output = fixture.run("exec", &["-f", "42", "-j"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("Failed to JIT compile function #0x00000063"));
}

#[test]
fn auto_detects_ginkgo_and_respects_display_options() {
    let fixture = Fixture::new(&package());
    let quiet = fixture.run("decode global", &[]);
    assert!(quiet.status.success(), "{}", stderr(&quiet));
    assert!(!stderr(&quiet).contains("=== Symbols"));
    assert!(!stderr(&quiet).contains("Ginkgo format"));

    let output = fixture.run("decode global", &["-d", "-s", "-c", "-i"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stderr(&output);
    for expected in [
        "Ginkgo package",
        "#0x0000002A: Namespace",
        "=== Constant pool 0x00000000",
        "=== Instructions",
    ] {
        assert!(text.contains(expected), "{}", text);
    }
}

#[test]
fn prints_only_the_function_table_when_requested() {
    let fixture = Fixture::new(&package());
    let output = fixture.run("decode global", &["--functions"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stderr(&output);
    assert!(text.contains("=== Function table"), "{}", text);
    assert!(!text.contains("=== Symbols"), "{}", text);
    assert!(!text.contains("=== Instructions"), "{}", text);
    assert!(!text.contains("Ginkgo package"), "{}", text);
}

#[test]
fn reads_optional_source_information_and_reports_invalid_metadata() {
    let fixture = Fixture::new(&package());
    let source = Fixture::new(
        br#"{"instructionSet":"arc-ginkgo","symbolMapping":{"42":"Test"},"functionSources":{}}"#,
    );
    let output = fixture.run("decode global", &["-s", "-m", source.0.to_str().unwrap()]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stderr(&output).contains("#0x0000002A (Test): Namespace"));

    for bytes in [
        b"invalid".as_slice(),
        br#"{"instructionSet":"acorn","symbolMapping":{},"functionSources":{}}"#,
    ] {
        let source = Fixture::new(bytes);
        let output = fixture.run("decode global", &["-m", source.0.to_str().unwrap()]);
        assert!(!output.status.success());
        assert!(stderr(&output).contains("Failed to read Ginkgo source information"));
    }
}

#[test]
fn reports_invalid_packages_and_rejects_library_execution_without_panicking() {
    for bytes in [
        vec![],
        b"GINKGO\0\0".to_vec(),
        b"GINKGO\0\0\x03\0\0\0".to_vec(),
    ] {
        let output = Fixture::new(&bytes).run("decode global", &[]);
        assert!(!output.status.success());
        assert!(!stderr(&output).contains("panicked"));
    }
    let output = Fixture::new(&package()).run("exec", &[]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("Library packages cannot be executed"));
}

fn executable(mut bytes: Vec<u8>, entry: u32) -> Vec<u8> {
    bytes[29] = 1; // Uncompressed payload starts after the envelope.
    bytes[46..50].copy_from_slice(&entry.to_le_bytes());
    bytes
}

#[test]
fn local_views_are_restricted_to_the_selected_function() {
    let first_code = [0x1c, 0, 0, 0, 0, 0, 0, 0, 0x1a, 0, 0, 0];
    let second_code = [0x1c, 1, 0, 0, 0, 1, 0, 0, 0x1a, 1, 0, 0];
    let first = function_symbol(42, 0, first_code.len(), 0, 2);
    let mut second = function_symbol(99, first_code.len(), second_code.len(), 0, 2);
    let end = second.len();
    second[end - 4..].copy_from_slice(&1u32.to_le_bytes());
    let code = [first_code.as_slice(), second_code.as_slice()].concat();
    let fixture = Fixture::new(&package_with_pools(
        &[&first, &second, &[100, 0, 0, 0, 1]],
        &[vec![(0, 111)], vec![(1, 222)]],
        &code,
    ));
    let source = Fixture::new(br#"{"instructionSet":"arc-ginkgo","symbolMapping":{"42":"First","99":"Second","100":"Unrelated"},"functionSources":{"42":"first.arc","99":"second.arc"}}"#);
    let output = fixture.run(
        "decode local",
        &[
            "0x63",
            "-c",
            "-s",
            "-f",
            "-i",
            "-d",
            "-r",
            "-m",
            source.0.to_str().unwrap(),
        ],
    );
    let text = stderr(&output);
    assert!(output.status.success(), "{text}");
    for expected in [
        "#0x00000063 (Second)",
        "Constant pool 0x00000001",
        "222",
        "second.arc",
        "0x0000000C",
        "const[0x00000001]",
        "Raw instructions for function #0x00000063",
    ] {
        assert!(text.contains(expected), "{text}");
    }
    for excluded in [
        "#0x0000002A",
        "First",
        "Unrelated",
        "Constant pool 0x00000000",
        "111",
        "first.arc",
        "0x00000000",
        "const[0x00000000]",
        "Ginkgo package",
    ] {
        assert!(!text.contains(excluded), "{text}");
    }
    let default = fixture.run("decode local", &["42"]);
    assert!(default.status.success(), "{}", stderr(&default));
    assert!(stderr(&default).contains("=== Instructions"));
    let constants = fixture.run("decode local", &["42", "-c"]);
    assert!(constants.status.success(), "{}", stderr(&constants));
    assert!(stderr(&constants).contains("111"));
    assert!(!stderr(&constants).contains("=== Instructions"));
}

#[test]
fn exec_jit_compiles_unused_functions_before_running() {
    let entry = [0x1b, 0];
    let first = function_symbol(42, 0, entry.len(), 0, 0);
    // The unused function has an unsupported string boundary.
    let other = function_symbol(99, entry.len(), entry.len(), 0, 5);
    let bytes = executable(
        package_with_symbols(&[&first, &other], &entry.repeat(2)),
        42,
    );
    let fixture = Fixture::new(&bytes);
    let interpreted = fixture.run("exec", &[]);
    assert!(interpreted.status.success(), "{}", stderr(&interpreted));
    for flag in ["-j", "--jit"] {
        let jit = fixture.run("exec", &[flag]);
        assert!(!jit.status.success());
        assert!(
            stderr(&jit).contains("Failed to JIT compile function #0x00000063"),
            "{}",
            stderr(&jit)
        );
    }
}

#[test]
fn exec_jit_compiles_but_does_not_run_unused_functions() {
    let entry = [0x1b, 0];
    // Compilable division with uninitialized sources would fail if executed.
    let unused = [0x04, 0, 0, 0, 0, 1, 0, 0, 0x1a, 1, 0, 0];
    let first = function_symbol(42, 0, entry.len(), 0, 0);
    let second = function_symbol(99, entry.len(), unused.len(), 0, 2);
    let code = [entry.as_slice(), unused.as_slice()].concat();
    let fixture = Fixture::new(&executable(
        package_with_symbols(&[&first, &second], &code),
        42,
    ));
    let output = fixture.run("exec", &["-j", "-r", "2"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!stderr(&output).contains("stp")); // Execution does not dump native code.
}

#[test]
fn local_reports_missing_invalid_and_external_function_ids() {
    let fixture = Fixture::new(&package());
    for (id, message) in [
        ("1", "Function #0x00000001 not found"),
        ("42", "Symbol #0x0000002A is not a function"),
        ("bad", "Invalid function ID"),
        ("4294967296", "Invalid function ID"),
    ] {
        let output = fixture.run("decode local", &[id]);
        assert!(!output.status.success());
        assert!(stderr(&output).contains(message), "{}", stderr(&output));
        assert!(!stderr(&output).contains("panicked"));
    }
    assert!(!fixture.run("decode local", &[]).status.success());
    assert!(!fixture.run("decode global", &["-j"]).status.success());
    let external = function_symbol(42, 0, 0, 0, 2);
    let fixture = Fixture::new(&package_with_symbol(&external, &[]));
    assert!(fixture.run("decode local", &["42", "-f"]).status.success());
    let output = fixture.run("decode local", &["42", "-j"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("Cannot JIT compile an external function"));
}

#[test]
fn exec_repeat_and_external_calls_work_in_both_modes() {
    let print_id = b"NArc+NStd+NConsole+FPrintInteger@Sint*Snone"
        .iter()
        .fold(5381u32, |hash, &byte| {
            hash.wrapping_mul(33).wrapping_add(u32::from(byte))
        });
    let mut code = vec![0x1c, 0, 0, 0, 0, 0, 0, 0, 0x17];
    code.extend(print_id.to_le_bytes());
    code.extend([0x18, 0, 0, 0, 0x19, 1, 0, 0, 0x1b, 0]);
    let entry = function_symbol(42, 0, code.len(), 0, 0);
    let mut external = function_symbol(print_id, 0, 0, 1, 2);
    // Return none, while retaining the integer parameter declaration.
    external[26..30].copy_from_slice(&0u32.to_le_bytes());
    let fixture = Fixture::new(&executable(
        package_with_pools(&[&entry, &external], &[vec![(0, 7)]], &code),
        42,
    ));
    for flags in [vec!["--repeat", "2"], vec!["-j", "--repeat", "2"]] {
        let output = fixture.run("exec", &flags);
        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).matches('7').count(),
            2
        );
        assert!(!stderr(&output).contains("stp"));
    }
}

#[test]
fn local_symbols_include_direct_references_but_function_table_is_local() {
    let code = [0x17, 99, 0, 0, 0, 0x19, 0, 0, 0, 0x1b, 0, 0x1b, 0];
    let entry = function_symbol(42, 0, 11, 0, 0);
    let other = function_symbol(99, 11, 2, 0, 0);
    let fixture = Fixture::new(&package_with_symbols(
        &[&entry, &other, &[100, 0, 0, 0, 1]],
        &code,
    ));
    let output = fixture.run("decode local", &["42", "-s"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stderr(&output);
    assert!(text.contains("#0x0000002A: Function"), "{text}");
    assert!(text.contains("#0x00000063: Function"), "{text}");
    assert!(!text.contains("#0x00000064"), "{text}");
    let output = fixture.run("decode local", &["42", "-f"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!stderr(&output).contains("#0x00000063"));
    let output = fixture.run("decode local", &["42", "-j", "-s", "-f", "-r", "-c", "-d"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stderr(&output);
    assert!(
        text.contains("Raw instructions for function #0x0000002A"),
        "{text}"
    );
    assert!(text.contains("=== Constant pool 0x00000000"), "{text}");
    assert!(!text.contains("=== Instructions ("), "{text}");
    assert!(!text.contains("#0x00000064"), "{text}");
}

#[test]
fn local_jit_core_displays_only_the_body_without_executing() {
    let code = [0x01, 0, 0, 0, 0, 1, 0, 0, 0x1a, 1, 0, 0];
    let fixture = Fixture::new(&function_package(&code));
    let output = fixture.run("decode local", &["42", "-j", "--core"]);
    let text = stderr(&output).to_lowercase().replace('\t', " ");
    assert!(output.status.success(), "{text}");
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].contains("add x1, x0, x0"), "{text}");
    assert!(lines[1].contains("mov x0, x1"), "{text}");
    assert!(lines[2].contains(": b "), "{text}");
    for hidden in ["stp", "ldp", "blr", "ret", "expected 1 arguments"] {
        assert!(!text.contains(hidden), "{text}");
    }
    // The first displayed address keeps its real offset within the allocation.
    let address = lines[0]
        .split_whitespace()
        .find(|word| word.starts_with("0x"))
        .unwrap();
    let address =
        u64::from_str_radix(address.trim_end_matches(':').trim_start_matches("0x"), 16).unwrap();
    assert_ne!(address % 4096, 0);
}

#[test]
fn local_core_keeps_other_views_and_bytecode_behavior() {
    let code = [0x1a, 0, 0, 0];
    let fixture = Fixture::new(&function_package(&code));
    let output = fixture.run("decode local", &["42", "--jit", "--core", "-c", "-f"]);
    let text = stderr(&output).to_lowercase().replace('\t', " ");
    assert!(output.status.success(), "{text}");
    assert!(text.contains("=== constant pool 0x00000000"), "{text}");
    assert!(text.contains("=== function table"), "{text}");
    assert!(text.contains("mov x0, x0"), "{text}");
    assert!(!text.contains("stp"), "{text}");
    let ordinary = fixture.run("decode local", &["42"]);
    let core = fixture.run("decode local", &["42", "--core"]);
    assert!(ordinary.status.success());
    assert!(core.status.success());
    assert_eq!(stderr(&ordinary), stderr(&core));
    assert!(!fixture.run("decode global", &["--core"]).status.success());
}

#[test]
fn all_decoded_function_and_constant_ids_use_hexadecimal() {
    let id = 0xdead_beefu32;
    let constant = 0xfedc_ba98u32;
    let mut code = vec![0x1c];
    code.extend(constant.to_le_bytes());
    code.extend([0, 0, 0, 0x1a, 0, 0, 0]);
    let function = function_symbol(id, 0, code.len(), 0, 2);
    let fixture = Fixture::new(&executable(
        package_with_pools(&[&function], &[vec![(constant, 12345)]], &code),
        id,
    ));
    for (command, arguments) in [
        ("decode global", vec!["-c", "-s", "-f", "-i", "-d"]),
        (
            "decode local",
            vec!["0xdeadbeef", "-c", "-s", "-f", "-i", "-d", "-r"],
        ),
        (
            "decode local",
            vec!["3735928559", "-j", "--core", "-c", "-f", "-d"],
        ),
    ] {
        let output = fixture.run(command, &arguments);
        let text = stderr(&output);
        assert!(output.status.success(), "{text}");
        for expected in [
            "#0xDEADBEEF",
            "0xFEDCBA98: type 2 = 12345",
            "Constant pool 0x00000000",
            "pool 0x00000000",
        ] {
            assert!(text.contains(expected), "{text}");
        }
        assert!(!text.contains("3735928559"), "{text}");
        assert!(!text.contains("4275878552"), "{text}");
        if !arguments.contains(&"-j") {
            assert!(text.contains("const[0xFEDCBA98]"), "{text}");
            assert!(text.contains("constant pool 0x00000000"), "{text}");
        }
        if command == "decode global" {
            assert!(
                text.contains("entrypoint_function_id: 0xDEADBEEF"),
                "{text}"
            );
        }
    }
}

#[test]
fn symbol_views_use_concise_signatures_and_summaries() {
    let code = [0x1a, 0, 0, 0];
    let function = function_symbol(42, 0, code.len(), 1, 2);
    let mut field = 43u32.to_le_bytes().to_vec();
    field.push(3);
    field.extend([1, 0, 0, 0, 1, 4, 0, 0, 0, 1]); // Mutable nullable character array.
    let mut builtin = 44u32.to_le_bytes().to_vec();
    builtin.extend([4, 0]);
    let mut group = 45u32.to_le_bytes().to_vec();
    group.push(6);
    group.extend(1u32.to_le_bytes());
    group.extend(43u32.to_le_bytes()); // Field.
    group.extend(1u32.to_le_bytes());
    group.push(1);
    group.extend(42u32.to_le_bytes()); // Constructor.
    group.extend(1u32.to_le_bytes());
    group.extend(42u32.to_le_bytes()); // Function.
    group.extend([0; 16]); // Subgroups, annotations, generics, bases.
    let mut enumeration = 46u32.to_le_bytes().to_vec();
    enumeration.push(8);
    enumeration.extend(0u32.to_le_bytes()); // Annotations.
    enumeration.extend(1u32.to_le_bytes());
    enumeration.extend(47u32.to_le_bytes()); // Member.
    let mut member = 47u32.to_le_bytes().to_vec();
    member.push(9);
    member.extend(0u32.to_le_bytes());
    let fixture = Fixture::new(&package_with_symbols(
        &[&function, &field, &builtin, &group, &enumeration, &member],
        &code,
    ));
    let output = fixture.run("decode global", &["-s"]);
    let text = stderr(&output);
    assert!(output.status.success(), "{text}");
    for expected in [
        "#0x0000002A: Function (int) -> int | code 0x00000000+4 | registers 2 | pool 0x00000000",
        "#0x0000002B: GroupField mut char[]?",
        "#0x0000002C: DataType builtin",
        "#0x0000002D: Group | fields [0x0000002B] | functions [0x0000002A] | lifecycle [constructor=0x0000002A]",
        "#0x0000002E: Enum | members [0x0000002F]",
        "#0x0000002F: EnumMember",
    ] {
        assert!(text.contains(expected), "{text}");
    }
    assert_eq!(text.lines().count(), 7, "{text}");
    for removed in [
        "Function(Function",
        "Declaration {",
        "annotation_ids",
        "field_ids",
        "member_ids",
        "None",
        "Some(",
    ] {
        assert!(!text.contains(removed), "{text}");
    }
    for view in ["-f", "-d"] {
        let output = fixture.run("decode local", &["42", view]);
        let text = stderr(&output);
        assert!(output.status.success(), "{text}");
        assert!(text.contains("Function (int) -> int | code"), "{text}");
        assert!(!text.contains("Declaration"), "{text}");
        assert!(text.lines().count() <= 2, "{text}");
    }
}
