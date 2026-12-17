use crate::command_line_options::Args;
use crate::dispatcher::cmdec::decode;
use crate::dispatcher::instruction_set::DecodedPackage;
use arc_jit_aarch64::context::JitFunctionContext;
use arc_shared::common::options::cmdec_options::CmdecOptions;
use clap::Parser;
use log::{debug, error, info};
use mimalloc::MiMalloc;
use std::process::exit;
use std::rc::Rc;

mod command_line_options;
mod dispatcher;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn main() {
    let args = Args::parse();

    let mut log_builder = colog::default_builder();
    if args.verbose {
        log_builder.filter(None, log::LevelFilter::Debug);
    }
    log_builder.init();

    if args.version {
        println!("Arc Runtime CLI v{}", env!("CARGO_PKG_VERSION"));
    }

    match args.subcommand {
        Some(subcommand) => match subcommand {
            command_line_options::Subcommands::Decode(decode_command) => {
                info!("Decoding package content");
                let opt = CmdecOptions {
                    path: decode_command.path,
                    print_instructions: decode_command.instructions,
                    print_symbols: decode_command.symbols,
                    print_functions: decode_command.functions,
                    print_constants: decode_command.constants,
                    print_package_descriptor: decode_command.descriptor,
                    print_raw_bytes: decode_command.raw,
                    verbose: args.verbose,
                };
                if !decode(opt, decode_command.source_info.as_deref()) {
                    exit(1);
                }
            }
            command_line_options::Subcommands::Execute(execute_command) => {
                debug!("Executing package");
                let bytes = match std::fs::read(&execute_command.path) {
                    Ok(bytes) => bytes,
                    Err(err) => {
                        error!("Failed to read {}: {}", execute_command.path.display(), err);
                        exit(1);
                    }
                };
                let opt = CmdecOptions {
                    path: execute_command.path,
                    print_constants: false,
                    print_instructions: false,
                    print_symbols: false,
                    print_functions: false,
                    print_raw_bytes: false,
                    print_package_descriptor: false,
                    verbose: args.verbose,
                };
                let package = match DecodedPackage::decode(&bytes, &opt, None) {
                    Ok(package) => package,
                    Err(err) => {
                        error!("{}", err);
                        exit(1);
                    }
                };
                match package.execute(execute_command.repeat, execute_command.args, args.verbose) {
                    Ok(code) => exit(code),
                    Err(err) => {
                        error!("{}", err);
                        exit(1);
                    }
                }
            }
            command_line_options::Subcommands::DecodeJit(decode_jit_command) => {
                debug!("Decoding packages using JIT");
                let bytes = match std::fs::read(&decode_jit_command.path) {
                    Ok(bytes) => bytes,
                    Err(err) => {
                        error!(
                            "Failed to read {}: {}",
                            decode_jit_command.path.display(),
                            err
                        );
                        exit(1);
                    }
                };
                let opt = CmdecOptions {
                    path: decode_jit_command.path,
                    print_constants: false,
                    print_instructions: false,
                    print_symbols: false,
                    print_functions: false,
                    print_raw_bytes: false,
                    print_package_descriptor: false,
                    verbose: args.verbose,
                };
                let package = match DecodedPackage::decode(&bytes, &opt, None) {
                    Ok(package) => package,
                    Err(err) => {
                        error!("{}", err);
                        exit(1);
                    }
                };

                let DecodedPackage::Ginkgo(package) = package else {
                    error!("Incompatible package format");
                    exit(1);
                };

                let runtime =
                    arc_executor::ginkgo::runtime_package(package).unwrap_or_else(|error| {
                        error!("Error preparing runtime package: {}", error);
                        exit(1);
                    });
                match JitFunctionContext::compile(&runtime.package, decode_jit_command.func_id) {
                    Ok(context) => {
                        runtime
                            .register(Rc::new(context))
                            .expect("Failed to register function for runtime package");

                        runtime
                            .invoke(decode_jit_command.func_id, &Default::default())
                            .unwrap_or_else(|err| {
                                error!("Error invoking JIT function: {}", err);
                                exit(1);
                            });
                    }
                    Err(error) => {
                        error!("Error compiling JIT function: {}", error);
                        exit(1);
                    }
                }
            }
        },
        None => {}
    }
}
