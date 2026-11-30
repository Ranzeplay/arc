use arc_shared::ginkgo::{DataTypeCategory, Function, LifecycleKind, Symbol, SymbolKind};

use crate::ginkgo::{Reader, declaration::declaration};

pub fn decode_symbol(reader: &mut Reader<'_>) -> Result<Symbol, String> {
    let value = reader.u8()?;
    let kind = SymbolKind::from_repr(value)
        .ok_or_else(|| format!("Unknown symbol kind: 0x{:02X}", value))?;
    Ok(match kind {
        SymbolKind::Namespace => Symbol::Namespace,
        SymbolKind::Function => {
            let code_offset = reader.nonnegative()?;
            let code_length = reader.nonnegative()?;
            let return_declaration = declaration(reader)?;
            let parameters = (0..reader.u32()?)
                .map(|_| declaration(reader))
                .collect::<Result<_, _>>()?;
            Symbol::Function(Function {
                code_offset,
                code_length,
                return_declaration,
                parameters,
                annotation_ids: reader.ids()?,
                generic_type_ids: reader.ids()?,
                register_count: reader.nonnegative()?,
                constant_pool: reader.u32()?,
            })
        }
        SymbolKind::GroupField => Symbol::GroupField(declaration(reader)?),
        SymbolKind::DataType => {
            let value = reader.u8()?;
            let category = DataTypeCategory::from_repr(value)
                .ok_or_else(|| format!("Unknown type category: {}", value))?;
            Symbol::DataType(match category {
                DataTypeCategory::Internal => None,
                DataTypeCategory::Complex => Some(reader.u32()?),
            })
        }
        SymbolKind::Group => Symbol::Group {
            field_ids: reader.ids()?,
            lifecycle_functions: (0..reader.u32()?)
                .map(|_| {
                    let value = reader.u8()?;
                    let kind = LifecycleKind::from_repr(value)
                        .ok_or_else(|| format!("Unknown lifecycle kind: {}", value))?;
                    Ok((kind, reader.u32()?))
                })
                .collect::<Result<_, String>>()?,
            function_ids: reader.ids()?,
            subgroup_ids: reader.ids()?,
            annotation_ids: reader.ids()?,
            generic_type_ids: reader.ids()?,
            derivation_type_ids: reader.ids()?,
        },
        SymbolKind::Annotation => Symbol::Annotation(reader.u32()?),
        SymbolKind::Enum => Symbol::Enum {
            annotation_ids: reader.ids()?,
            member_ids: reader.ids()?,
        },
        SymbolKind::EnumMember => Symbol::EnumMember {
            annotation_ids: reader.ids()?,
        },
        SymbolKind::GenericTypeParameter => Symbol::GenericTypeParameter(reader.u32()?),
    })
}
