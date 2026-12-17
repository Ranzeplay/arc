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
            .arg(command)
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
    bytes.extend(1u32.to_le_bytes()); // One empty constant pool.
    bytes.extend(0u32.to_le_bytes());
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
fn decode_jit_displays_all_instructions_before_argument_validation() {
    // One integer parameter, compute twice its value, and return it.
    let code = [0x01, 0, 0, 0, 0, 1, 0, 0, 0x1a, 1, 0, 0];
    let fixture = Fixture::new(&function_package(&code));
    // The current CLI invokes with no arguments after displaying the code.
    let output = fixture.run("decode-jit", &["42"]);
    let text = stderr(&output);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("Expected 1 arguments, received 0"), "{text}");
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
fn decode_jit_calls_do_not_save_source_registers() {
    // Pass the parameter to another function and return only the call result.
    let code = [
        0x17, 0xef, 0xbe, 0xad, 0xde, 0x18, 0, 0, 0, 0x19, 1, 0, 0, 0x1a, 1, 0, 0,
    ];
    let fixture = Fixture::new(&function_package(&code));
    let output = fixture.run("decode-jit", &["42"]);
    let text = stderr(&output)
        .to_lowercase()
        .replace('\t', " ")
        .replace("[*] \n", "\n");
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("expected 1 arguments, received 0"), "{text}");
    let body = text.split("\n\n").nth(1).unwrap();
    assert!(body.contains("blr x8"), "{text}");
    assert!(body.contains("mov x1, x0"), "{text}");
    for removed in ["stp", "ldp", "[sp", "mov x17, x0", "mov x1, x17"] {
        assert!(!body.contains(removed), "{text}");
    }
}

#[test]
fn decode_jit_can_call_a_default_interpreted_function() {
    // The selected function is compiled. Its callee remains interpreted.
    let caller = [0x17, 2, 0, 0, 0, 0x19, 0, 0, 0, 0x1b, 0];
    let callee = [0x1b, 0];
    let caller_symbol = function_symbol(42, 0, caller.len(), 0, 0);
    let callee_symbol = function_symbol(2, caller.len(), callee.len(), 0, 0);
    let code = [caller.as_slice(), callee.as_slice()].concat();
    let fixture = Fixture::new(&package_with_symbols(
        &[&caller_symbol, &callee_symbol],
        &code,
    ));
    let output = fixture.run("decode-jit", &["42"]);
    assert!(output.status.success(), "{}", stderr(&output));
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn auto_detects_ginkgo_and_respects_display_options() {
    let fixture = Fixture::new(&package());
    let quiet = fixture.run("decode", &[]);
    assert!(quiet.status.success(), "{}", stderr(&quiet));
    assert!(!stderr(&quiet).contains("=== Symbols"));
    assert!(!stderr(&quiet).contains("Ginkgo format"));

    let output = fixture.run("decode", &["-d", "-s", "-c", "-i"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stderr(&output);
    for expected in [
        "Ginkgo package",
        "#42: Namespace",
        "=== Constant pool 0",
        "=== Instructions",
    ] {
        assert!(text.contains(expected), "{}", text);
    }
}

#[test]
fn prints_only_the_function_table_when_requested() {
    let fixture = Fixture::new(&package());
    let output = fixture.run("decode", &["--functions"]);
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
    let output = fixture.run("decode", &["-s", "-m", source.0.to_str().unwrap()]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stderr(&output).contains("#42 (Test): Namespace"));

    for bytes in [
        b"invalid".as_slice(),
        br#"{"instructionSet":"acorn","symbolMapping":{},"functionSources":{}}"#,
    ] {
        let source = Fixture::new(bytes);
        let output = fixture.run("decode", &["-m", source.0.to_str().unwrap()]);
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
        let output = Fixture::new(&bytes).run("decode", &[]);
        assert!(!output.status.success());
        assert!(!stderr(&output).contains("panicked"));
    }
    let output = Fixture::new(&package()).run("execute", &[]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("Library packages cannot be executed"));
}
