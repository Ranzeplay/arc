use super::{BuiltinType, Declaration, Function, LifecycleKind, PackageDescriptor, Symbol};
use std::fmt::{self, Debug, Display, Formatter};

struct HexId(u32);

impl Debug for HexId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:08X}", self.0)
    }
}

impl Debug for PackageDescriptor {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("PackageDescriptor")
            .field("package_type", &self.package_type)
            .field("name", &self.name)
            .field("version", &self.version)
            .field(
                "entrypoint_function_id",
                &HexId(self.entrypoint_function_id),
            )
            .field("data_alignment_length", &self.data_alignment_length)
            .field(
                "root_function_table_entry_position",
                &self.root_function_table_entry_position,
            )
            .field(
                "root_constant_table_entry_position",
                &self.root_constant_table_entry_position,
            )
            .field(
                "root_group_table_entry_position",
                &self.root_group_table_entry_position,
            )
            .field(
                "region_table_entry_position",
                &self.region_table_entry_position,
            )
            .finish()
    }
}

impl Display for Declaration {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if self.mutable {
            f.write_str("mut ")?;
        }
        match BuiltinType::from_repr(self.type_id) {
            Some(kind) => f.write_str(match kind {
                BuiltinType::None => "none",
                BuiltinType::Any => "any",
                BuiltinType::Integer => "int",
                BuiltinType::Decimal => "decimal",
                BuiltinType::Char => "char",
                BuiltinType::String => "string",
                BuiltinType::Boolean => "bool",
                BuiltinType::Byte => "byte",
                BuiltinType::Function => "function",
            })?,
            None => write!(f, "0x{:08X}", self.type_id)?,
        }
        match self.dimension {
            0 => {}
            1 => f.write_str("[]")?,
            dimension => write!(f, "[{dimension}D]")?,
        }
        if self.allow_none {
            f.write_str("?")?;
        }
        Ok(())
    }
}

impl Debug for Declaration {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(self, f)
    }
}

fn write_ids(f: &mut Formatter<'_>, name: &str, ids: &[u32]) -> fmt::Result {
    if !ids.is_empty() {
        write!(f, " | {name} [")?;
        for (index, id) in ids.iter().enumerate() {
            if index > 0 {
                f.write_str(", ")?;
            }
            write!(f, "0x{id:08X}")?;
        }
        f.write_str("]")?;
    }
    Ok(())
}

impl Display for Function {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("Function (")?;
        for (index, parameter) in self.parameters.iter().enumerate() {
            if index > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{parameter}")?;
        }
        write!(f, ") -> {}", self.return_declaration)?;
        if self.code_length == 0 {
            f.write_str(" | external")?;
        } else {
            write!(f, " | code 0x{:08X}+{}", self.code_offset, self.code_length)?;
        }
        write!(
            f,
            " | registers {} | pool 0x{:08X}",
            self.register_count, self.constant_pool
        )?;
        write_ids(f, "annotations", &self.annotation_ids)?;
        write_ids(f, "generics", &self.generic_type_ids)
    }
}

impl Debug for Function {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(self, f)
    }
}

impl Display for Symbol {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Namespace => f.write_str("Namespace"),
            Self::Function(function) => Display::fmt(function, f),
            Self::GroupField(declaration) => write!(f, "GroupField {declaration}"),
            Self::DataType(None) => f.write_str("DataType builtin"),
            Self::DataType(Some(id)) => write!(f, "DataType 0x{id:08X}"),
            Self::Group {
                field_ids,
                lifecycle_functions,
                function_ids,
                subgroup_ids,
                annotation_ids,
                generic_type_ids,
                derivation_type_ids,
            } => {
                f.write_str("Group")?;
                write_ids(f, "fields", field_ids)?;
                write_ids(f, "functions", function_ids)?;
                if !lifecycle_functions.is_empty() {
                    f.write_str(" | lifecycle [")?;
                    for (index, (kind, id)) in lifecycle_functions.iter().enumerate() {
                        if index > 0 {
                            f.write_str(", ")?;
                        }
                        let name = match kind {
                            LifecycleKind::Constructor => "constructor",
                            LifecycleKind::Destructor => "destructor",
                            LifecycleKind::DeepCopy => "deep_copy",
                            LifecycleKind::ShallowCopy => "shallow_copy",
                        };
                        write!(f, "{name}=0x{id:08X}")?;
                    }
                    f.write_str("]")?;
                }
                write_ids(f, "groups", subgroup_ids)?;
                write_ids(f, "annotations", annotation_ids)?;
                write_ids(f, "generics", generic_type_ids)?;
                write_ids(f, "bases", derivation_type_ids)
            }
            Self::Annotation(id) => write!(f, "Annotation 0x{id:08X}"),
            Self::Enum {
                annotation_ids,
                member_ids,
            } => {
                f.write_str("Enum")?;
                write_ids(f, "members", member_ids)?;
                write_ids(f, "annotations", annotation_ids)
            }
            Self::EnumMember { annotation_ids } => {
                f.write_str("EnumMember")?;
                write_ids(f, "annotations", annotation_ids)
            }
            Self::GenericTypeParameter(id) => write!(f, "GenericTypeParameter 0x{id:08X}"),
        }
    }
}

impl Debug for Symbol {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(self, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declaration(type_id: u32) -> Declaration {
        Declaration {
            dimension: 0,
            mutable: false,
            type_id,
            allow_none: false,
        }
    }

    fn function() -> Function {
        Function {
            code_offset: 16,
            code_length: 24,
            return_declaration: declaration(BuiltinType::None as u32),
            parameters: vec![declaration(BuiltinType::Integer as u32)],
            annotation_ids: vec![],
            generic_type_ids: vec![],
            register_count: 4,
            constant_pool: 1,
        }
    }

    #[test]
    fn functions_have_compact_signatures_and_metadata() {
        let mut function = function();
        let expected =
            "Function (int) -> none | code 0x00000010+24 | registers 4 | pool 0x00000001";
        assert_eq!(function.to_string(), expected);
        assert_eq!(format!("{function:?}"), expected);
        assert_eq!(format!("{function:#?}"), expected);
        assert_eq!(Symbol::Function(function.clone()).to_string(), expected);
        function.code_length = 0;
        function.annotation_ids = vec![u32::MAX];
        function.generic_type_ids = vec![0xdead_beef];
        assert_eq!(
            function.to_string(),
            "Function (int) -> none | external | registers 4 | pool 0x00000001 | annotations [0xFFFFFFFF] | generics [0xDEADBEEF]"
        );
        function.parameters.clear();
        assert!(function.to_string().starts_with("Function () -> none"));
    }

    #[test]
    fn declarations_use_type_names_and_preserve_modifiers() {
        let mut value = declaration(BuiltinType::Char as u32);
        value.mutable = true;
        value.allow_none = true;
        value.dimension = 1;
        assert_eq!(value.to_string(), "mut char[]?");
        assert_eq!(format!("{value:#?}"), "mut char[]?");
        value.type_id = 0xdead_beef;
        value.dimension = 2;
        assert_eq!(value.to_string(), "mut 0xDEADBEEF[2D]?");
        for (kind, expected) in [
            (BuiltinType::None, "none"),
            (BuiltinType::Any, "any"),
            (BuiltinType::Integer, "int"),
            (BuiltinType::Decimal, "decimal"),
            (BuiltinType::Char, "char"),
            (BuiltinType::String, "string"),
            (BuiltinType::Boolean, "bool"),
            (BuiltinType::Byte, "byte"),
            (BuiltinType::Function, "function"),
        ] {
            assert_eq!(declaration(kind as u32).to_string(), expected);
        }
    }

    #[test]
    fn all_symbol_variants_have_concise_summaries() {
        let variants = [
            (Symbol::Namespace, "Namespace"),
            (
                Symbol::GroupField(declaration(BuiltinType::Byte as u32)),
                "GroupField byte",
            ),
            (Symbol::DataType(None), "DataType builtin"),
            (Symbol::DataType(Some(42)), "DataType 0x0000002A"),
            (Symbol::Annotation(42), "Annotation 0x0000002A"),
            (
                Symbol::Enum {
                    annotation_ids: vec![42],
                    member_ids: vec![99, 100],
                },
                "Enum | members [0x00000063, 0x00000064] | annotations [0x0000002A]",
            ),
            (
                Symbol::EnumMember {
                    annotation_ids: vec![42],
                },
                "EnumMember | annotations [0x0000002A]",
            ),
            (
                Symbol::EnumMember {
                    annotation_ids: vec![],
                },
                "EnumMember",
            ),
            (
                Symbol::Enum {
                    annotation_ids: vec![],
                    member_ids: vec![],
                },
                "Enum",
            ),
            (
                Symbol::GenericTypeParameter(42),
                "GenericTypeParameter 0x0000002A",
            ),
        ];
        for (symbol, expected) in variants {
            assert_eq!(symbol.to_string(), expected);
            assert_eq!(format!("{symbol:?}"), expected);
            assert_eq!(format!("{symbol:#?}"), expected);
        }
    }

    #[test]
    fn groups_keep_all_references_and_omit_empty_lists() {
        let symbol = Symbol::Group {
            field_ids: vec![1],
            lifecycle_functions: vec![
                (LifecycleKind::Constructor, u32::MAX),
                (LifecycleKind::Destructor, 2),
                (LifecycleKind::DeepCopy, 3),
                (LifecycleKind::ShallowCopy, 4),
            ],
            function_ids: vec![0xdead_beef],
            subgroup_ids: vec![5],
            annotation_ids: vec![6],
            generic_type_ids: vec![7],
            derivation_type_ids: vec![8],
        };
        assert_eq!(
            symbol.to_string(),
            "Group | fields [0x00000001] | functions [0xDEADBEEF] | lifecycle [constructor=0xFFFFFFFF, destructor=0x00000002, deep_copy=0x00000003, shallow_copy=0x00000004] | groups [0x00000005] | annotations [0x00000006] | generics [0x00000007] | bases [0x00000008]"
        );
        let empty = Symbol::Group {
            field_ids: vec![],
            lifecycle_functions: vec![],
            function_ids: vec![],
            subgroup_ids: vec![],
            annotation_ids: vec![],
            generic_type_ids: vec![],
            derivation_type_ids: vec![],
        };
        assert_eq!(empty.to_string(), "Group");
    }
}
