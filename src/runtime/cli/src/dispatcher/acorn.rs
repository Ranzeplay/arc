use super::instruction_set::InstructionSet;
use arc_shared::acorn::Package as AcornPackage;
use arc_shared::acorn::options::launch_options::LaunchOptions;
use arc_shared::common::options::cmdec_options::CmdecOptions;
use std::path::Path;
use std::rc::Rc;

pub(super) struct AcornInstructionSet;

impl InstructionSet for AcornInstructionSet {
    type Package = AcornPackage;

    fn matches(bytes: &[u8]) -> bool {
        bytes.starts_with(&[0x20, 0x24])
    }

    fn decode(
        bytes: &[u8],
        options: &CmdecOptions,
        _source_info_path: Option<&Path>,
    ) -> Result<Self::Package, String> {
        arc_cmdec::acorn::decode(bytes, options.clone())
            .ok_or_else(|| "Failed to decode Acorn package".to_string())
    }

    fn execute(
        package: &Self::Package,
        repeat: u32,
        args: Vec<String>,
        verbose: bool,
    ) -> Result<i32, String> {
        let options = LaunchOptions {
            package: Rc::new(package.clone()),
            verbose,
            repeat,
            args,
        };
        Ok(super::execute::execute(options))
    }
}
