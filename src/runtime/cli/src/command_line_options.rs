use clap::{Args as ClapArgs, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(about = "Arc Runtime CLI", arg_required_else_help(true))]
pub struct Args {
    #[command(subcommand)]
    pub subcommand: Option<Subcommands>,
    #[arg(short, long, global = true, help = "Verbose output")]
    pub verbose: bool,
    #[arg(long, help = "Print version information")]
    pub version: bool,
}

#[derive(Debug, Subcommand)]
pub enum Subcommands {
    #[command(about = "Execute a package")]
    Exec(ExecuteCommand),
    #[command(subcommand, about = "Inspect package content without executing")]
    Decode(DecodeScope),
}

#[derive(Debug, Subcommand)]
pub enum DecodeScope {
    #[command(about = "Decode the complete package")]
    Global(DecodeCommand),
    #[command(about = "Decode one Ginkgo function and its associated views")]
    Local(LocalDecodeCommand),
}

#[derive(ClapArgs, Debug)]
pub struct DecodeViews {
    #[arg(short = 'm', long, help = "Source information for the package file")]
    pub source_info: Option<PathBuf>,
    #[arg(short, long, help = "Show constants")]
    pub constants: bool,
    #[arg(short, long, help = "Show symbols")]
    pub symbols: bool,
    #[arg(short, long, help = "Show function metadata")]
    pub functions: bool,
    #[arg(short, long, help = "Show instructions")]
    pub instructions: bool,
    #[arg(short, long, help = "Show descriptor")]
    pub descriptor: bool,
    #[arg(short, long, help = "Show raw bytes")]
    pub raw: bool,
}

impl DecodeViews {
    pub fn any_selected(&self) -> bool {
        self.constants
            || self.symbols
            || self.functions
            || self.instructions
            || self.descriptor
            || self.raw
    }
}

#[derive(ClapArgs, Debug)]
pub struct DecodeCommand {
    #[arg(help = "Path to the package file")]
    pub path: PathBuf,
    #[command(flatten)]
    pub views: DecodeViews,
}

#[derive(ClapArgs, Debug)]
pub struct LocalDecodeCommand {
    #[arg(help = "Path to the package file")]
    pub path: PathBuf,
    #[arg(value_parser = parse_function_id, help = "Function ID in decimal or hexadecimal (0x)")]
    pub function_id: u32,
    #[arg(
        short,
        long,
        help = "Compile and show native instructions without executing"
    )]
    pub jit: bool,
    #[arg(
        short = 'C',
        long,
        requires = "jit",
        help = "Show only the function body in native instruction output"
    )]
    pub core: bool,
    #[command(flatten)]
    pub views: DecodeViews,
}

fn parse_function_id(value: &str) -> Result<u32, String> {
    match value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => value.parse(),
    }
    .map_err(|_| format!("Invalid function ID '{value}'"))
}

#[derive(ClapArgs, Debug)]
pub struct ExecuteCommand {
    #[arg(help = "Path to the package file")]
    pub path: PathBuf,
    #[arg(
        short = 'f',
        long = "function",
        value_name = "ID",
        value_parser = parse_function_id,
        conflicts_with = "args",
        help = "Execute a Ginkgo function with no parameters by decimal or hexadecimal ID"
    )]
    pub function_id: Option<u32>,
    #[arg(
        short = 'j',
        long,
        help = "Eagerly JIT compile all package functions before executing"
    )]
    pub jit: bool,
    #[arg(short, long, default_value_t = 1, help = "Number of executions")]
    pub repeat: u32,
    #[arg(help = "Arguments to pass to the package")]
    pub args: Vec<String>,
}
