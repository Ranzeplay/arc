use super::instruction_set::InstructionSet;
use arc_shared::common::execution::data::DataValueType;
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

pub(super) fn execute_function(
    package: GinkgoPackage,
    repeat: u32,
    jit: bool,
    function_id: Option<u32>,
) -> Result<i32, String> {
    use arc_jit_aarch64::context::JitFunctionContext;
    use arc_shared::ginkgo::{PackageType, Symbol};
    use std::rc::Rc;

    if function_id.is_none() && package.descriptor.package_type == PackageType::Library {
        return Err("Library packages cannot be executed".into());
    }
    let target_id = function_id.unwrap_or(package.descriptor.entrypoint_function_id);
    match package.symbols.get(&target_id) {
        Some(Symbol::Function(function)) => {
            if function.code_length == 0 {
                return Err(format!("Function #0x{target_id:08X} is external"));
            }
            if !function.parameters.is_empty() {
                return Err(format!(
                    "Function #0x{target_id:08X} must have no parameters"
                ));
            }
        }
        Some(_) => return Err(format!("Symbol #0x{target_id:08X} is not a function")),
        None => return Err(format!("Function #0x{target_id:08X} not found")),
    }
    if package.descriptor.package_type == PackageType::Library {
        log::warn!("Executing function #0x{target_id:08X} from a library package");
    }
    let runtime = arc_executor::ginkgo::runtime_package(package)?;
    if jit {
        for (&id, symbol) in &runtime.package.symbols {
            if matches!(symbol, Symbol::Function(function) if function.code_length > 0) {
                let function =
                    JitFunctionContext::compile(&runtime.package, id).map_err(|error| {
                        format!("Failed to JIT compile function #0x{id:08X}: {error}")
                    })?;
                runtime.register(Rc::new(function))?;
            }
        }
    }
    for _ in 0..repeat {
        let result = runtime.invoke(target_id, &Default::default())?;
        if function_id.is_some()
            && let Some(value) = result
        {
            println!("{}", format_return_value(&value.borrow().value));
        }
    }
    Ok(0)
}

fn format_return_value(value: &DataValueType) -> String {
    match value {
        DataValueType::Bool(value) => value.to_string(),
        DataValueType::Integer(value) => value.to_string(),
        DataValueType::Decimal(value) => value.to_string(),
        DataValueType::String(value) => value.clone(),
        DataValueType::Char(value) => value.to_string(),
        DataValueType::Byte(value) => value.to_string(),
        DataValueType::None => "none".into(),
        value => format!("{value:?}"),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn return_values_use_readable_scalar_formatting() {
        for (value, expected) in [
            (DataValueType::Bool(true), "true"),
            (DataValueType::Bool(false), "false"),
            (DataValueType::Integer(-123), "-123"),
            (DataValueType::Decimal(1.5), "1.5"),
            (DataValueType::String("hello".into()), "hello"),
            (DataValueType::Char('λ'), "λ"),
            (DataValueType::Byte(255), "255"),
            (DataValueType::None, "none"),
        ] {
            assert_eq!(format_return_value(&value), expected);
        }
    }
}
