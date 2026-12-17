# Ginkgo function dispatch

Ginkgo uses `FunctionContext` to invoke interpreted and JIT functions through a
shared `RuntimePackage`. The runtime owns the decoded package and a
registry of reference-counted function contexts. Registry borrows end before
execution, allowing nested and recursive calls.

`InterpretedFunctionContext` stores function metadata and its decoded instruction
range. `JitFunctionContext` stores function metadata, a committed AArch64
`Assembler` in a `RefCell`, and its host entry offset. Compilation finishes before
the context is registered. The assembler remains owned by the context throughout
execution. There is no compilation-state enum or automatic compilation policy.

## Creating a mixed runtime

```rust,ignore
let runtime = arc_executor::ginkgo::runtime_package(package)?;
let compiled = arc_jit_aarch64::context::JitFunctionContext::compile(&runtime.package, id)?;
runtime.register(std::rc::Rc::new(compiled))?;
let result = runtime.invoke(id, &arguments)?;
```

`runtime_package` takes ownership of the decoded `Package`, with no lifetime
parameter or package clone required. The existing borrowed `pipeline::entry` and
`pipeline::exec_func` convenience APIs clone their package when creating a runtime.
Reuse a `RuntimePackage` for repeated function invocations to avoid those copies.

All package functions initially use the interpreter. Registering a compiled
context replaces that function's entry. Active invocations retain their context,
so registry replacement cannot release code still in use. Every call continues
through runtime lookup. Direct native calls, code patching, and FFI are outside
the current implementation.

`FunctionArguments` retains managed argument references during setup and
execution. Interpreter calls preserve the existing managed-value representation.
JIT boundaries convert integer, boolean, byte, character, and none values using
the function declaration. Arrays, nullable values, decimal values, and other
reference-valued types are rejected at JIT boundaries. They remain available to
interpreted functions. A compiled function may call an interpreted function that
uses these types internally, provided its boundary uses supported scalar types.

## AArch64 convention

Calls are assumed to have at most eight user arguments. Argument counts beyond
eight are outside the implementation's scope and are not validated.

| Register | Meaning |
| --- | --- |
| `x0` through `x7` | Up to eight scalar arguments |
| `w16` on dispatch entry | Target function ID |
| `x17` on dispatch entry | Borrowed `RuntimePackage` pointer |
| `x8` | Reserved scratch register for entering the dispatch bridge |
| `x0` on return | Scalar result |

Generated code enters a dispatch bridge in its own allocation without an intervening
linker stub. The bridge passes `x0` through `x7` unchanged as the Rust
handler's first eight parameters. It puts the function ID at stack offset zero
and the runtime pointer at offset eight for parameters nine and ten, while
preserving 16-byte stack alignment. These offsets apply to both AAPCS64 and
Apple's AArch64 ABI for this parameter sequence. The Rust handler wraps the eight
values in an array before setup, and the compiler preserves their values across
calls. Argument moves use registers only, with `x8` as temporary storage for
overlapping moves. Calls discard caller-saved register values and put the returned
`x0` value directly in the `Invoke` destination. Preserving live caller values
across calls and spilling values to the stack are deferred. The function frame
still retains the runtime pointer and preserves the registers required by the
platform ABI. The dispatch bridge still stacks the function ID and runtime pointer
for the Rust handler.

A separate generated host entry adapts the platform C ABI to this convention.
Execution holds dynasmrt's executor read guard and releases the assembler's
`RefCell` borrow before entering generated code. The runtime pointer is used only
for the duration of the invocation and is never embedded in compiled code.

The runtime has no invocation stack or native error-status convention. Dispatch
returns its scalar value in `x0`. A dispatch error or interpreter panic encountered
inside the native bridge aborts the process at its non-unwinding C boundary.
Compilation and Rust-facing validation continue to return `Result`.

Existing standard-library callbacks use their current registry. Calls originating
in JIT code require a package function declaration for scalar argument and return
conversion. Interpreted standard-library calls continue to support lookup without
that declaration.

## Validation

`decode-jit <package> <function-id>` initializes every package function with an
interpreted context in the `BTreeMap` registry, compiles and replaces the selected
entry, and invokes it with no arguments. External functions continue to use the
standard-library registry. The disassembly shows all generated instructions, including the runtime reentry
wrapper, function prologue and epilogue, and dispatch bridge. Blank lines before
and after the translated body separate it from the surrounding code. Instruction
addresses remain those of the generated code.

Run `cargo test --workspace --offline` from `src/runtime`. AArch64 tests execute
mixed calls, recursion without live caller values, zero through eight arguments,
overlapping register moves, return values, standard-library calls, and
native dispatch failures in isolated subprocesses.
