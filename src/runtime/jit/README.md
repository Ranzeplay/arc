# Ginkgo function dispatch

Ginkgo uses `FunctionContext` to invoke interpreted and JIT functions through a
shared `RuntimePackage`. The runtime owns the decoded package and a
registry of reference-counted function contexts. Registry borrows end before
execution, allowing nested and recursive calls.

`InterpretedFunctionContext` stores function metadata and its decoded instruction
range. `JitFunctionContext` stores function metadata, a committed AArch64
`Assembler` in a `RefCell`, and its host entry offset. Compilation finishes before
the context is registered. The assembler remains owned by the context throughout
execution. It also retains the native body range for disassembly. Compilation is
silent, and `print_instructions` explicitly displays the generated code. There is
no compilation-state enum or automatic compilation policy.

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
overlapping moves. Calls save and restore `x0` through `x15` around dispatch.
The returned `x0` value is held in reserved `x16` during restoration, then copied
to the `Invoke` destination. Other allocated value registers are preserved by
the platform ABI. General register spilling remains deferred. The function frame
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

## CLI

```sh
arc_cli exec package.arc
arc_cli exec package.arc --jit --repeat 2
arc_cli exec package.arc --function 0x2a
arc_cli exec package.arc --function 42 --jit --repeat 2
arc_cli decode global package.arc -c -s -f -i -d
arc_cli decode local package.arc 42 -c -s -f -i -d -r
arc_cli decode local package.arc 0x2a --jit
arc_cli decode local package.arc 0x2a --jit --core
```

`exec` runs the package. With `-j` or `--jit`, it initializes all package-defined
functions as interpreted contexts in the `BTreeMap` registry, eagerly compiles and
replaces every function with a body, then invokes the entry point. Compilation
finishes before execution and is reused for `--repeat`. A compilation failure in
any function stops execution, including a function that is never called. External
functions retain standard-library lookup. Execution does not print disassembly.
The existing scalar JIT signature and instruction restrictions still apply.

Use `-f` or `--function <id>` to execute a specific Ginkgo function with no
parameters. IDs accept decimal or hexadecimal (`0x`) notation. This works with
libraries and executables and bypasses the package entry point. Executing a
library function prints a warning to standard error once per command, including
with `--jit` or `--repeat`. The function must have a body. Functions requiring
parameters and extra command-line arguments are rejected. Each returned value is
printed to standard output on its own line.
Scalar values use their plain representation, and other values use debug
formatting. Functions returning no value print nothing. Successful execution exits
with code zero. `--repeat` repeats the selected function and prints each result.
`--jit` retains eager compilation of all functions with bodies before invoking
the selected function. Executing the package entry point without `--function`
keeps its existing output behavior.

`decode global` preserves the original whole-package views. `decode local`
requires a decimal or hexadecimal function ID and supports the same view flags.
Displayed function, constant, and constant-pool IDs use hexadecimal with a `0x`
prefix and eight digits, including references in instructions, metadata, and
diagnostics. Symbol names remain visible when source mappings are provided.
Constant values and register numbers retain their existing representation.

Symbols use single-line summaries. Function signatures show readable builtin type
names and retain code offsets, byte lengths, register counts, and pool IDs.
Declarations use `mut` for mutable values, `[]` for arrays, `[2D]` for higher-rank
arrays, and `?` for nullable values. Custom types keep their hexadecimal IDs.
Groups and enums show their nonempty reference lists. Empty annotations and
generic lists are omitted. The same compact formatting applies to `Symbol`,
`Function`, and `Declaration` debug output.

```text
#0x0000002A: Function (int) -> int | code 0x00000000+4 | registers 2 | pool 0x00000000
#0x0000002B: GroupField mut char[]?
#0x0000002E: Enum | members [0x0000002F]
```
Its instructions and raw bytes cover only the selected function. Its constants
cover that function's constant pool, retaining the original pool index. Its
function table and descriptor show the selected function's metadata. Its symbol
view includes the selected function, directly referenced symbols, declaration
types, annotations, generic parameters, and constant-pool types. Source mappings
continue to provide names and source paths. Local mode defaults to bytecode
instructions when no view flag is given.

With `decode local --jit`, the instruction view is the selected function's native
code. It compiles without registering or invoking the function, even when the
function requires arguments. Other requested views remain scoped to that function.
The disassembly includes the runtime reentry wrapper, function prologue and
epilogue, and dispatch bridge. Blank lines before and after the translated body
separate it from the surrounding code. Addresses remain those of the generated
code. Adding `--core` shows only the translated function body, excluding the
entry wrapper, prologue, epilogue, and dispatch bridge. Call setup inside the body
remains visible. Other selected views are unchanged. Bytecode decoding already
shows only the body, so `--core` does not change its output. `decode-jit` and
`execute` have been replaced by these commands.

Global decoding and interpreted execution retain Acorn support. Local decoding
and JIT execution use Ginkgo packages.

## Validation

Run `cargo test --workspace --offline` from `src/runtime`. AArch64 tests execute
mixed calls, recursion without live caller values, zero through eight arguments,
overlapping register moves, return values, standard-library calls, and
native dispatch failures in isolated subprocesses.
