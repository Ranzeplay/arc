use arc_shared::acorn::Package as AcornPackage;
use arc_shared::common::options::cmdec_options::CmdecOptions;
use arc_shared::ginkgo::Package as GinkgoPackage;
use std::path::Path;
use crate::dispatcher::acorn::AcornInstructionSet;
use crate::dispatcher::ginkgo::GinkgoInstructionSet;

pub(super) trait InstructionSet {
    type Package;

    fn matches(bytes: &[u8]) -> bool;
    fn decode(
        bytes: &[u8],
        options: &CmdecOptions,
        source_info_path: Option<&Path>,
    ) -> Result<Self::Package, String>;
    fn execute(
        package: &Self::Package,
        repeat: u32,
        args: Vec<String>,
        verbose: bool,
    ) -> Result<i32, String>;
}

pub enum DecodedPackage {
    Acorn(AcornPackage),
    Ginkgo(GinkgoPackage),
}

impl DecodedPackage {
    pub fn decode(
        bytes: &[u8],
        options: &CmdecOptions,
        source_info_path: Option<&Path>,
    ) -> Result<Self, String> {
        if GinkgoInstructionSet::matches(bytes) {
            return GinkgoInstructionSet::decode(bytes, options, source_info_path)
                .map(Self::Ginkgo);
        }
        if AcornInstructionSet::matches(bytes) {
            return AcornInstructionSet::decode(bytes, options, source_info_path)
                .map(Self::Acorn);
        }
        Err("Unrecognized package format".to_string())
    }

    pub fn execute(
        self,
        repeat: u32,
        args: Vec<String>,
        verbose: bool,
        jit: bool,
        function_id: Option<u32>,
    ) -> Result<i32, String> {
        match self {
            Self::Acorn(package) => {
                if function_id.is_some() {
                    return Err("Executing a selected function requires a Ginkgo package".into());
                }
                if jit {
                    return Err("JIT execution requires a Ginkgo package".into());
                }
                AcornInstructionSet::execute(&package, repeat, args, verbose)
            }
            Self::Ginkgo(package) => {
                if jit || function_id.is_some() {
                    super::ginkgo::execute_function(package, repeat, jit, function_id)
                } else {
                    GinkgoInstructionSet::execute(&package, repeat, args, verbose)
                }
            }
        }
    }
}
