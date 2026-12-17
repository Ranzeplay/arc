use super::instruction_set::DecodedPackage;
use arc_jit_aarch64::context::JitFunctionContext;
use arc_shared::common::options::cmdec_options::CmdecOptions;
use std::path::Path;

pub fn decode(opt: CmdecOptions, source_path: Option<&Path>) -> Result<(), String> {
    let stream = std::fs::read(&opt.path)
        .map_err(|error| format!("Failed to read {}: {error}", opt.path.display()))?;
    DecodedPackage::decode(&stream, &opt, source_path)?;
    Ok(())
}

pub fn decode_local(
    mut opt: CmdecOptions,
    source_path: Option<&Path>,
    function_id: u32,
    jit: bool,
    core: bool,
) -> Result<(), String> {
    let stream = std::fs::read(&opt.path)
        .map_err(|error| format!("Failed to read {}: {error}", opt.path.display()))?;
    if !arc_cmdec::ginkgo::is_ginkgo(&stream) {
        return Err("Local function decoding requires a Ginkgo package".into());
    }
    let source = source_path
        .map(super::ginkgo::read_source_info)
        .transpose()
        .map_err(|error| format!("Failed to read Ginkgo source information: {error}"))?;
    let package = arc_cmdec::ginkgo::decode(&stream)?;
    arc_cmdec::ginkgo::print_function(&package, &opt, source.as_ref(), function_id)?;
    if jit {
        let function = JitFunctionContext::compile(&package, function_id)?;
        function.print_instructions(core);
    }
    Ok(())
}
