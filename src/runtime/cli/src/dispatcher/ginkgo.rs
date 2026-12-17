use super::instruction_set::InstructionSet;
use arc_shared::common::options::cmdec_options::CmdecOptions;
use arc_shared::ginkgo::{Package as GinkgoPackage, SourceInfo};
use std::path::Path;

pub(super) struct GinkgoInstructionSet;

impl InstructionSet for GinkgoInstructionSet {
    type Package = GinkgoPackage;

    fn matches(bytes: &[u8]) -> bool {
        arc_cmdec::ginkgo::is_ginkgo(bytes)
    }

    fn decode(
        bytes: &[u8],
        options: &CmdecOptions,
        source_info_path: Option<&Path>,
    ) -> Result<Self::Package, String> {
        let source_info = source_info_path
            .map(read_source_info)
            .transpose()
            .map_err(|error| format!("Failed to read Ginkgo source information: {}", error))?;
        arc_cmdec::Cmdec::decode_ginkgo(bytes, options, source_info.as_ref())
            .ok_or_else(|| "Failed to decode Ginkgo package".to_string())
    }

    fn execute(
        package: &Self::Package,
        repeat: u32,
        _args: Vec<String>,
        _verbose: bool,
    ) -> Result<i32, String> {
        let mut exit_code = 0;
        for _ in 0..repeat {
            exit_code = arc_executor::ginkgo::pipeline::entry(package)? as i32;
            if exit_code != 0 {
                break;
            }
        }
        Ok(exit_code)
    }
}

pub(super) fn execute_jit(package: GinkgoPackage, repeat: u32) -> Result<i32, String> {
    use arc_jit_aarch64::context::JitFunctionContext;
    use arc_shared::ginkgo::{PackageType, Symbol};
    use std::rc::Rc;

    if package.descriptor.package_type == PackageType::Library {
        return Err("Library packages cannot be executed".into());
    }
    let entry_id = package.descriptor.entrypoint_function_id;
    let runtime = arc_executor::ginkgo::runtime_package(package)?;
    runtime.function(entry_id)?;
    for (&id, symbol) in &runtime.package.symbols {
        if matches!(symbol, Symbol::Function(function) if function.code_length > 0) {
            let function = JitFunctionContext::compile(&runtime.package, id)
                .map_err(|error| format!("Failed to JIT compile function #0x{id:08X}: {error}"))?;
            runtime.register(Rc::new(function))?;
        }
    }
    for _ in 0..repeat {
        runtime.invoke(entry_id, &Default::default())?;
    }
    Ok(0)
}

pub(super) fn read_source_info(path: &Path) -> Result<SourceInfo, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let info: SourceInfo = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    if info.instruction_set != "arc-ginkgo" {
        return Err(format!(
            "Unexpected instruction set: {}",
            info.instruction_set
        ));
    }
    Ok(info)
}
