mod constant;
pub mod context;
pub use context::{InterpretedFunctionContext, runtime_package};
mod instruction_macros;
pub mod pipeline;

#[cfg(test)]
mod tests {
    use arc_shared::common::encodings::data_type_enc::{DataTypeEncoding, Mutability};
    use arc_shared::common::execution::data::{DataValue, DataValueType};
    use arc_shared::ginkgo::{
        BuiltinType, Declaration, Function, Instruction, Opcode, Operand, Package,
        PackageDescriptor, PackageType,
    };
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

    use crate::ginkgo::constant::decode_constant_value;
    use crate::ginkgo::pipeline::exec_func;

    type ShouldNotFail = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn decodes_ginkgo_primitive_constants() {
        assert!(matches!(
            decode_constant_value(BuiltinType::None as u32, &[]).unwrap(),
            DataValueType::None
        ));
        assert!(matches!(
            decode_constant_value(BuiltinType::Any as u32, &[]).unwrap(),
            DataValueType::Any
        ));
        assert!(matches!(
            decode_constant_value(BuiltinType::Integer as u32, &(-42_i64).to_le_bytes()).unwrap(),
            DataValueType::Integer(-42)
        ));
        assert!(matches!(
            decode_constant_value(BuiltinType::Decimal as u32, &1.25_f64.to_le_bytes()).unwrap(),
            DataValueType::Decimal(value) if value == 1.25
        ));
        assert!(matches!(
            decode_constant_value(BuiltinType::Char as u32, &('你' as u32).to_le_bytes()).unwrap(),
            DataValueType::Char('你')
        ));
        assert!(matches!(
            decode_constant_value(BuiltinType::String as u32, "你好".as_bytes()).unwrap(),
            DataValueType::String(value) if value == "你好"
        ));
        assert!(matches!(
            decode_constant_value(BuiltinType::Boolean as u32, &[1]).unwrap(),
            DataValueType::Bool(true)
        ));
        assert!(matches!(
            decode_constant_value(BuiltinType::Byte as u32, &[255]).unwrap(),
            DataValueType::Byte(255)
        ));
    }

    #[test]
    fn rejects_malformed_primitive_constants() {
        assert!(decode_constant_value(BuiltinType::Integer as u32, &[1]).is_err());
        assert!(decode_constant_value(BuiltinType::Boolean as u32, &[2]).is_err());
        assert!(decode_constant_value(BuiltinType::String as u32, &[0xff]).is_err());
        assert!(decode_constant_value(BuiltinType::Char as u32, &u32::MAX.to_le_bytes()).is_err());
    }

    #[test]
    fn jumps_use_function_local_offsets_and_the_selected_boolean_condition() {
        let function = Function {
            code_offset: 100,
            code_length: 15,
            return_declaration: Declaration {
                dimension: 0,
                mutable: false,
                type_id: BuiltinType::Boolean as u32,
                allow_none: false,
            },
            parameters: vec![],
            annotation_ids: vec![],
            generic_type_ids: vec![],
            register_count: 1,
            constant_pool: 0,
        };
        let mut package = Package {
            descriptor: PackageDescriptor {
                package_type: PackageType::Executable,
                name: "test".into(),
                version: 1,
                entrypoint_function_id: 1,
                data_alignment_length: 0,
                root_function_table_entry_position: 0,
                root_constant_table_entry_position: 0,
                root_group_table_entry_position: 0,
                region_table_entry_position: 0,
            },
            symbols: BTreeMap::new(),
            constant_pools: vec![],
            instructions: vec![
                instruction(
                    100,
                    Opcode::ConditionalJump,
                    vec![Operand::Register(0), Operand::Address(2)],
                    0,
                ),
                instruction(106, Opcode::ReturnWithoutValue, vec![], 0),
                Instruction {
                    offset: 108,
                    opcode: Opcode::UnconditionalJump,
                    operands: vec![Operand::Address(0)],
                    flags: None,
                    raw: vec![0; 3],
                },
                instruction(111, Opcode::ReturnWithValue, vec![Operand::Register(0)], 1),
            ],
        };

        for (flags, branch_value) in [(1, true), (2, false)] {
            package.instructions[0].flags = Some(flags);
            for value in [false, true] {
                let mut registers = BTreeMap::from([(
                    0,
                    Rc::new(RefCell::new(DataValue {
                        data_type: DataTypeEncoding {
                            type_id: BuiltinType::Boolean as usize,
                            dimension: 0,
                            mutability: Mutability::Immutable,
                        },
                        value: DataValueType::Bool(value),
                    })),
                )]);
                let result = exec_func(&package, &function, 1, &mut registers).unwrap();
                assert_eq!(result.is_some(), value == branch_value);
            }
        }
    }

    #[test]
    fn array_load_and_store_access_elements_and_report_invalid_indices() {
        let code = vec![
            instruction(
                0,
                Opcode::LoadArray,
                vec![
                    Operand::Register(0),
                    Operand::Register(1),
                    Operand::Register(2),
                ],
                0,
            ),
            instruction(
                8,
                Opcode::StoreArray,
                vec![
                    Operand::Register(3),
                    Operand::Register(0),
                    Operand::Register(1),
                ],
                0,
            ),
            instruction(16, Opcode::ReturnWithoutValue, vec![], 0),
        ];
        let function = Function {
            code_offset: 0,
            code_length: 18,
            return_declaration: Declaration {
                dimension: 0,
                mutable: false,
                type_id: 0,
                allow_none: false,
            },
            parameters: vec![],
            annotation_ids: vec![],
            generic_type_ids: vec![],
            register_count: 4,
            constant_pool: 0,
        };
        let package = Package {
            descriptor: PackageDescriptor {
                package_type: PackageType::Executable,
                name: "test".into(),
                version: 1,
                entrypoint_function_id: 1,
                data_alignment_length: 0,
                root_function_table_entry_position: 0,
                root_constant_table_entry_position: 0,
                root_group_table_entry_position: 0,
                region_table_entry_position: 0,
            },
            symbols: BTreeMap::new(),
            constant_pools: vec![BTreeMap::new()],
            instructions: code,
        };
        let int_type = DataTypeEncoding {
            type_id: 2,
            dimension: 0,
            mutability: Mutability::Mutable,
        };
        let array = Rc::new(RefCell::new(DataValue {
            data_type: DataTypeEncoding {
                type_id: 2,
                dimension: 1,
                mutability: Mutability::Mutable,
            },
            value: DataValueType::Array(Rc::new(RefCell::new(vec![Rc::new(RefCell::new(
                DataValue {
                    data_type: int_type,
                    value: DataValueType::Integer(10),
                },
            ))]))),
        }));
        let mut registers = BTreeMap::from([
            (0, array.clone()),
            (
                1,
                Rc::new(RefCell::new(DataValue {
                    data_type: int_type,
                    value: DataValueType::Integer(0),
                })),
            ),
            (
                3,
                Rc::new(RefCell::new(DataValue {
                    data_type: int_type,
                    value: DataValueType::Integer(42),
                })),
            ),
        ]);

        exec_func(&package, &function, 1, &mut registers).unwrap();
        assert!(matches!(
            registers.get(&2).unwrap().borrow().value,
            DataValueType::Integer(10)
        ));
        let array = array.borrow();
        let DataValueType::Array(values) = &array.value else {
            panic!("array register changed type")
        };
        assert!(matches!(
            values.borrow()[0].borrow().value,
            DataValueType::Integer(42)
        ));

        for (index, expected_error) in [
            (-1, "ld_arr index is negative"),
            (1, "ld_arr index is out of bounds"),
        ] {
            registers.insert(
                1,
                Rc::new(RefCell::new(DataValue {
                    data_type: int_type,
                    value: DataValueType::Integer(index),
                })),
            );
            assert_eq!(
                exec_func(&package, &function, 1, &mut registers).unwrap_err(),
                expected_error
            );
        }
    }

    #[test]
    fn comparison_instruction_handles_equality_types_and_mismatches() -> ShouldNotFail {
        struct Comparison {
            src_l: u16,
            src_r: u16,
            dest: u16,
        }

        fn register(value: DataValueType) -> Rc<RefCell<DataValue>> {
            Rc::new(RefCell::new(DataValue {
                data_type: DataTypeEncoding {
                    type_id: BuiltinType::Integer as usize,
                    dimension: 0,
                    mutability: Mutability::Mutable,
                },
                value,
            }))
        }

        let comparison = Comparison {
            src_l: 0,
            src_r: 1,
            dest: 2,
        };
        let mut registers = BTreeMap::from([
            (0, register(DataValueType::Integer(7))),
            (1, register(DataValueType::Integer(7))),
        ]);

        crate::binary_comparison_instruction!(
            registers, comparison, "equal", ==, equality, false
        );
        assert!(matches!(
            registers.get(&2).unwrap().borrow().value,
            DataValueType::Bool(true)
        ));

        registers.insert(0, register(DataValueType::Decimal(1.5)));
        registers.insert(1, register(DataValueType::Decimal(1.5)));
        crate::binary_comparison_instruction!(
            registers, comparison, "equal", ==, equality, false
        );
        assert!(matches!(
            registers.get(&2).unwrap().borrow().value,
            DataValueType::Bool(true)
        ));

        registers.insert(0, register(DataValueType::String("same".into())));
        registers.insert(1, register(DataValueType::String("same".into())));
        crate::binary_comparison_instruction!(
            registers, comparison, "equal", ==, equality, false
        );
        assert!(matches!(
            registers.get(&2).unwrap().borrow().value,
            DataValueType::Bool(true)
        ));

        registers.insert(0, register(DataValueType::Bool(true)));
        registers.insert(1, register(DataValueType::Bool(false)));
        crate::binary_comparison_instruction!(
            registers, comparison, "not equal", !=, equality, true
        );
        assert!(matches!(
            registers.get(&2).unwrap().borrow().value,
            DataValueType::Bool(true)
        ));

        registers.insert(0, register(DataValueType::Integer(7)));
        registers.insert(1, register(DataValueType::String("7".into())));
        crate::binary_comparison_instruction!(
            registers, comparison, "equal", ==, equality, false
        );
        assert!(matches!(
            registers.get(&2).unwrap().borrow().value,
            DataValueType::Bool(false)
        ));
        crate::binary_comparison_instruction!(
            registers, comparison, "not equal", !=, equality, true
        );
        assert!(matches!(
            registers.get(&2).unwrap().borrow().value,
            DataValueType::Bool(true)
        ));

        Ok(())
    }

    fn instruction(
        offset: usize,
        opcode: Opcode,
        operands: Vec<Operand>,
        flags: u8,
    ) -> Instruction {
        Instruction {
            offset,
            opcode,
            operands,
            flags: Some(flags),
            raw: vec![
                0;
                match opcode {
                    Opcode::ConditionalJump => 6,
                    Opcode::UnconditionalJump => 3,
                    _ => 0,
                }
            ],
        }
    }
}
