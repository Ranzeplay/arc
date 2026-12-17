use arc_shared::acorn::Package as AcornPackage;
use arc_shared::common::options::cmdec_options::CmdecOptions;
use arc_shared::ginkgo::Package as GinkgoPackage;
use std::path::Path;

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
        if super::ginkgo::GinkgoInstructionSet::matches(bytes) {
            return super::ginkgo::GinkgoInstructionSet::decode(bytes, options, source_info_path)
                .map(Self::Ginkgo);
        }
        if super::acorn::AcornInstructionSet::matches(bytes) {
            return super::acorn::AcornInstructionSet::decode(bytes, options, source_info_path)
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
                super::acorn::AcornInstructionSet::execute(&package, repeat, args, verbose)
            }
            Self::Ginkgo(package) => {
                if jit || function_id.is_some() {
                    super::ginkgo::execute_function(package, repeat, jit, function_id)
                } else {
                    super::ginkgo::GinkgoInstructionSet::execute(&package, repeat, args, verbose)
                }
            }
        }
    }
}
