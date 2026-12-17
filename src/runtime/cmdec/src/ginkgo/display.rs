use arc_shared::common::options::cmdec_options::CmdecOptions;
use arc_shared::ginkgo::*;
use log::info;
use std::collections::BTreeSet;

pub(crate) fn print(package: &Package, opt: &CmdecOptions, source: Option<&SourceInfo>) {
    print_views(package, opt, source, None);
}

pub fn print_function(
    package: &Package,
    opt: &CmdecOptions,
    source: Option<&SourceInfo>,
    id: u32,
) -> Result<(), String> {
    let function = match package.symbols.get(&id) {
        Some(Symbol::Function(function)) => function,
        Some(_) => return Err(format!("Symbol #0x{id:08X} is not a function")),
        None => return Err(format!("Function #0x{id:08X} not found")),
    };
    print_views(package, opt, source, Some((id, function)));
    Ok(())
}

fn print_views(
    package: &Package,
    opt: &CmdecOptions,
    source: Option<&SourceInfo>,
    local: Option<(u32, &Function)>,
) {
    let instructions = package
        .instructions
        .iter()
        .filter(|instruction| {
            local.is_none_or(|(_, function)| {
                function.code_length > 0
                    && instruction.offset >= function.code_offset
                    && instruction.offset - function.code_offset < function.code_length
            })
        })
        .collect::<Vec<_>>();
    let mut related_symbols = BTreeSet::new();
    if let Some((id, function)) = local {
        related_symbols.insert(id);
        related_symbols.extend(function.annotation_ids.iter().copied());
        related_symbols.extend(function.generic_type_ids.iter().copied());
        related_symbols.insert(function.return_declaration.type_id);
        related_symbols.extend(
            function
                .parameters
                .iter()
                .map(|parameter| parameter.type_id),
        );
        if let Some(pool) = package.constant_pools.get(function.constant_pool as usize) {
            related_symbols.extend(pool.values().map(|constant| constant.type_id));
        }
        for instruction in &instructions {
            for operand in &instruction.operands {
                if let Operand::Symbol(id) = operand {
                    related_symbols.insert(*id);
                }
            }
        }
    }
    if opt.print_package_descriptor {
        if let Some((id, function)) = local {
            info!("{}: {}", symbol_name(id, source), function);
        } else {
            info!("Ginkgo package\n{:#?}", package.descriptor);
        }
    }
    if opt.print_symbols {
        info!("=== Symbols");
        for (id, symbol) in &package.symbols {
            if local.is_none() || related_symbols.contains(id) {
                info!("{}: {}", symbol_name(*id, source), symbol);
            }
        }
    }
    if opt.print_functions {
        info!("=== Function table");
        for (id, symbol) in &package.symbols {
            if local.is_some_and(|(selected, _)| selected != *id) {
                continue;
            }
            if let Symbol::Function(function) = symbol {
                info!("{}: {}", symbol_name(*id, source), function);
            }
        }
    }
    if opt.print_constants {
        for (pool, constants) in package.constant_pools.iter().enumerate() {
            if local.is_some_and(|(_, function)| function.constant_pool as usize != pool) {
                continue;
            }
            info!("=== Constant pool 0x{:08X}", pool);
            for (id, constant) in constants {
                info!(
                    "0x{:08X}: type {}{} = {}",
                    id,
                    constant.type_id,
                    if constant.is_array { "[]" } else { "" },
                    constant_value(constant)
                );
            }
        }
    }
    if opt.print_instructions {
        info!("=== Instructions (section-relative offsets; function-local jump targets)");
        for instruction in &instructions {
            if let Some((id, Symbol::Function(function))) = package.symbols.iter().find(|(_, symbol)| {
                matches!(symbol, Symbol::Function(f) if f.code_length > 0 && f.code_offset == instruction.offset)
            }) {
                info!("Function {}: offset {}, length {}, registers {}, constant pool 0x{:08X}{}",
                    symbol_name(*id, source), function.code_offset, function.code_length,
                    function.register_count, function.constant_pool,
                    source.and_then(|s| s.function_sources.get(id)).map(|s| format!(", source {}", s)).unwrap_or_default());
            }
            let operands = instruction
                .operands
                .iter()
                .map(|operand| match operand {
                    Operand::Register(id) => format!("r{}", id),
                    Operand::Symbol(id) => symbol_name(*id, source),
                    Operand::Constant(id) => format!("const[0x{id:08X}]"),
                    Operand::Address(value) => format!("relative {:+}", value),
                    Operand::Dimension(value) => format!("dim {}", value),
                })
                .collect::<Vec<_>>()
                .join(", ");
            let flags = instruction
                .flags
                .map(|flags| {
                    format!(
                        " flags=0x{:02X} [{}]",
                        flags,
                        flag_names(instruction.opcode, flags).join(", ")
                    )
                })
                .unwrap_or_default();
            info!(
                "0x{:08X} {:<8} {}{} {:02X?}",
                instruction.offset,
                instruction.opcode.mnemonic(),
                operands,
                flags,
                instruction.raw
            );
        }
    }
    if opt.print_raw_bytes
        && let Some((id, _)) = local
    {
        let raw = instructions
            .iter()
            .flat_map(|instruction| instruction.raw.iter().copied())
            .collect::<Vec<_>>();
        info!(
            "Raw instructions for function {}\n{:02X?}",
            symbol_name(id, source),
            raw
        );
    }
}

fn symbol_name(id: u32, source: Option<&SourceInfo>) -> String {
    match source.and_then(|s| s.symbol_mapping.get(&id)) {
        Some(name) => format!("#0x{id:08X} ({name})"),
        None => format!("#0x{id:08X}"),
    }
}

fn flag_names(opcode: Opcode, flags: u8) -> Vec<&'static str> {
    use Opcode::*;
    let names: &[&str] = match opcode {
        Add | Subtract | Multiply | Divide | Modulo | BitwiseAnd | BitwiseOr | BitwiseXor
        | LogicalAnd | LogicalOr | LogicalXor => {
            &["last_use_src_a", "last_use_src_b", "use_dest_next"]
        }
        LeftShiftArithmetic | RightShiftArithmetic | RightShiftLogical => {
            &["last_use_src", "last_use_amount", "use_dest_next"]
        }
        Inverse | BitwiseNot | LogicalNot => &["last_use_src", "use_dest_next"],
        Equal | NotEqual | LessThan | LessThanOrEqual | GreaterThan | GreaterThanOrEqual => &[
            "last_use_src_l",
            "last_use_src_r",
            "use_dest_next",
            "cmp_ref",
        ],
        ConditionalJump => &[
            "cond_true",
            "cond_false",
            "cond_not_none",
            "cond_none",
            "last_use_condition",
        ],
        Argument => &["last_use"],
        Invoke => &["is_virt"],
        ReturnWithValue | ReturnWithoutValue => &["expect_return_value"],
        Load => &["load_ref", "usage_hint"],
        InitializeObject => &["usage_hint"],
        Copy | Clone | LoadReference | LoadField | StoreField => &["last_use_src", "usage_hint"],
        LoadArray => &["last_use_array", "last_use_index", "usage_hint"],
        StoreArray => &["last_use_src", "last_use_array", "last_use_index"],
        NoOperation | Label | UnconditionalJump | PrepareFunctionCall => &[],
    };
    names
        .iter()
        .enumerate()
        .filter_map(|(bit, name)| (flags & (1 << bit) != 0).then_some(*name))
        .collect()
}

fn constant_value(constant: &Constant) -> String {
    let bytes = constant.raw_value.as_slice();
    if !constant.is_array {
        match (BuiltinType::from_repr(constant.type_id), bytes.len()) {
            (Some(BuiltinType::None), 0) => return "none".into(),
            (Some(BuiltinType::Integer), 8) => {
                return i64::from_le_bytes(bytes.try_into().unwrap()).to_string();
            }
            (Some(BuiltinType::Decimal), 8) => {
                return format!("{:?}", f64::from_le_bytes(bytes.try_into().unwrap()));
            }
            (Some(BuiltinType::String), _) => {
                if let Ok(text) = std::str::from_utf8(bytes) {
                    return format!("{:?}", text);
                }
            }
            (Some(BuiltinType::Boolean), 1) if bytes[0] <= 1 => return (bytes[0] == 1).to_string(),
            _ => {}
        }
    }
    format!("{:02X?}", bytes)
}
