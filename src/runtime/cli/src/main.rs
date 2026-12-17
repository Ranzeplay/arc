use crate::command_line_options::{Args, DecodeScope, DecodeViews, Subcommands};
use crate::dispatcher::instruction_set::DecodedPackage;
use arc_shared::common::options::cmdec_options::CmdecOptions;
use clap::Parser;
use log::error;
use mimalloc::MiMalloc;
use std::{path::PathBuf, process::exit};

mod command_line_options;
mod dispatcher;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn options(path: PathBuf, views: Option<&DecodeViews>, verbose: bool) -> CmdecOptions {
    CmdecOptions {
        path,
        print_constants: views.is_some_and(|views| views.constants),
        print_symbols: views.is_some_and(|views| views.symbols),
        print_functions: views.is_some_and(|views| views.functions),
        print_instructions: views.is_some_and(|views| views.instructions),
        print_package_descriptor: views.is_some_and(|views| views.descriptor),
        print_raw_bytes: views.is_some_and(|views| views.raw),
        verbose,
    }
}

fn run(args: Args) -> Result<i32, String> {
    if args.version {
        println!("Arc Runtime CLI v{}", env!("CARGO_PKG_VERSION"));
    }
    match args.subcommand {
        Some(Subcommands::Exec(command)) => {
            let opt = options(command.path, None, args.verbose);
            let bytes = std::fs::read(&opt.path)
                .map_err(|error| format!("Failed to read {}: {error}", opt.path.display()))?;
            let package = DecodedPackage::decode(&bytes, &opt, None)?;
            package.execute(
                command.repeat,
                command.args,
                args.verbose,
                command.jit,
                command.function_id,
            )
        }
        Some(Subcommands::Decode(DecodeScope::Global(command))) => {
            dispatcher::cmdec::decode(
                options(command.path, Some(&command.views), args.verbose),
                command.views.source_info.as_deref(),
            )?;
            Ok(0)
        }
        Some(Subcommands::Decode(DecodeScope::Local(command))) => {
            let mut opt = options(command.path, Some(&command.views), args.verbose);
            if !command.views.any_selected() && !command.jit {
                opt.print_instructions = true;
            }
            dispatcher::cmdec::decode_local(
                opt,
                command.views.source_info.as_deref(),
                command.function_id,
                command.jit,
                command.core,
            )?;
            Ok(0)
        }
        None => Ok(0),
    }
}

fn main() {
    let args = Args::parse();
    let mut log_builder = colog::default_builder();
    if args.verbose {
        log_builder.filter(None, log::LevelFilter::Debug);
    }
    log_builder.init();
    match run(args) {
        Ok(code) => exit(code),
        Err(error) => {
            error!("{error}");
            exit(1);
        }
    }
}
