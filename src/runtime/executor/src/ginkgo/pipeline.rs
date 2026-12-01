use arc_shared::ginkgo::instructions::InstructionType;
use arc_shared::ginkgo::{BuiltinType, Function, Package, PackageType, Symbol};
use arc_shared::models::encodings::data_type_enc::{DataTypeEncoding, Mutability};
use arc_shared::models::execution::data::{ComplexDataValue, DataValue, DataValueType};
use arc_stdlib::ginkgo::function_by_id;
use log::error;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use crate::ginkgo::constant::decode_constant_value;
use crate::{
    arithmetic_shift_instruction, binary_arithmetic_instruction, binary_bitwise_instruction,
    binary_comparison_instruction, binary_logical_instruction, get_ireg_value,
};

pub fn entry(package: &Package) -> Result<u8, String> {
    let desc = &package.descriptor;
    let entry_func = match desc.package_type {
        PackageType::Library => {
            return Err("Library packages cannot be executed".into());
        }
        PackageType::Executable => {
            if let Some(entry) = package.symbols.get(&desc.entrypoint_function_id) {
                match entry {
                    Symbol::Function(func) => func,
                    _ => {
                        return Err("Entry point is not a function".into());
                    }
                }
            } else {
                return Err("Entry point function not found".into());
            }
        }
    };

    let result = exec_func(
        package,
        entry_func,
        desc.entrypoint_function_id,
        &mut BTreeMap::new(),
    );
    result.map(|_| 0)
}

struct FuncCallPrepProps {
    ireg_ids: Vec<u16>,
    func_id: u32,
}

impl FuncCallPrepProps {
    fn new(id: u32) -> Self {
        FuncCallPrepProps {
            ireg_ids: vec![],
            func_id: id,
        }
    }
}

pub fn exec_func(
    package: &Package,
    func: &Function,
    func_id: u32,
    iregs: &mut BTreeMap<u16, Rc<RefCell<DataValue>>>,
) -> Result<Option<Rc<RefCell<DataValue>>>, String> {
    if func.code_length == 0 {
        error!("Function {} is external and cannot be executed", func_id);
        return Err("Function is external and cannot be executed".to_string());
    }

    let entry_instruction_index = package
        .instructions
        .binary_search_by_key(&func.code_offset, |instr| instr.offset)
        .expect("Function code offset not found in instructions");

    let jump_target = |instruction_index: usize, displacement: i16| {
        i64::try_from(instruction_index)
            .ok()
            .and_then(|index| index.checked_add(1))
            .and_then(|index| index.checked_add(i64::from(displacement)))
            .and_then(|target| usize::try_from(target).ok())
            .and_then(|target_index| {
                package
                    .instructions
                    .get(target_index)
                    .map(|target| (target_index, target))
            })
            .filter(|(_, target)| {
                func.code_offset
                    .checked_add(func.code_length)
                    .is_some_and(|end| target.offset >= func.code_offset && target.offset < end)
            })
            .map(|(target_index, _)| target_index)
            .ok_or_else(|| {
                format!("Invalid jump displacement {displacement} in function {func_id}")
            })
    };

    let mut current_instruction_index = entry_instruction_index;

    let mut fcp = FuncCallPrepProps::new(0);

    loop {
        let current_instruction = &package.instructions[current_instruction_index];
        let instr = match current_instruction.instruction_type() {
            Ok(instr) => instr,
            Err(err) => {
                error!(
                    "Failed to convert instruction at offset {}: {}",
                    current_instruction.offset, err
                );
                return Err("Failed to convert instruction".to_string());
            }
        };

        match instr {
            InstructionType::NoOperation(_) => {}
            InstructionType::Add(x) => {
                binary_arithmetic_instruction!(iregs, x, "add", +);
            }
            InstructionType::Subtract(x) => {
                binary_arithmetic_instruction!(iregs, x, "subtract", -);
            }
            InstructionType::Multiply(x) => {
                binary_arithmetic_instruction!(iregs, x, "multiply", *);
            }
            InstructionType::Divide(x) => {
                binary_arithmetic_instruction!(iregs, x, "divide", /);
            }
            InstructionType::Modulo(x) => {
                binary_arithmetic_instruction!(iregs, x, "modulo", %);
            }
            InstructionType::Inverse(x) => {
                let a = get_ireg_value!(iregs, x.src);

                let enc = a.data_type.clone();

                match &a.value {
                    DataValueType::Integer(a) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Integer(-a),
                            })),
                        );
                    }
                    DataValueType::Decimal(a) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Decimal(-a),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in inverse"),
                }
            }
            InstructionType::LeftShiftArithmetic(x) => {
                arithmetic_shift_instruction!(iregs, x, "shift left arithmetic", <<);
            }
            InstructionType::RightShiftArithmetic(x) => {
                arithmetic_shift_instruction!(iregs, x, "shift right arithmetic", >>);
            }
            InstructionType::RightShiftLogical(x) => {
                let src = get_ireg_value!(iregs, x.src);
                let amount = get_ireg_value!(iregs, x.amount);

                let enc = src.data_type.clone();

                match (&src.value, &amount.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Integer((*a as u64 >> b) as i64),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in right shift logical"),
                }
            }
            InstructionType::BitwiseAnd(x) => {
                binary_bitwise_instruction!(iregs, x, "bitwise and", &);
            }
            InstructionType::BitwiseOr(x) => {
                binary_bitwise_instruction!(iregs, x, "bitwise or", |);
            }
            InstructionType::BitwiseXor(x) => {
                binary_bitwise_instruction!(iregs, x, "bitwise xor", ^);
            }
            InstructionType::BitwiseNot(x) => {
                let a = get_ireg_value!(iregs, x.src);

                let enc = a.data_type.clone();

                match &a.value {
                    DataValueType::Integer(a) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Integer(!a),
                            })),
                        );
                    }
                    DataValueType::Bool(a) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(!a),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in bitwise not"),
                }
            }
            InstructionType::Equal(x) => {
                binary_comparison_instruction!(iregs, x, "equal", ==, equality, false);
            }
            InstructionType::NotEqual(x) => {
                binary_comparison_instruction!(iregs, x, "not equal", !=, equality, true);
            }
            InstructionType::LessThan(x) => {
                binary_comparison_instruction!(iregs, x, "less than", <, ordering);
            }
            InstructionType::LessThanOrEqual(x) => {
                binary_comparison_instruction!(iregs, x, "less than or equal", <=, ordering);
            }
            InstructionType::GreaterThan(x) => {
                binary_comparison_instruction!(iregs, x, "greater than", >, ordering);
            }
            InstructionType::GreaterThanOrEqual(x) => {
                binary_comparison_instruction!(iregs, x, "greater than or equal", >=, ordering);
            }
            InstructionType::Label(_) => {}
            InstructionType::UnconditionalJump(x) => {
                current_instruction_index = jump_target(current_instruction_index, x.target)?;
                continue;
            }
            InstructionType::ConditionalJump(x) => {
                let cond = get_ireg_value!(iregs, x.condition);

                if let DataValueType::Bool(b) = cond.value {
                    if (x.condition_true && b) || (x.condition_false && !b) {
                        current_instruction_index =
                            jump_target(current_instruction_index, x.target)?;
                        continue;
                    }
                } else {
                    return Err("Unexpected instruction type in conditional jump".into());
                }
            }
            InstructionType::PrepareFunctionCall(x) => {
                fcp = FuncCallPrepProps::new(x.function_id);
            }
            InstructionType::Argument(x) => {
                fcp.ireg_ids.push(x.src);
            }
            InstructionType::Invoke(x) => {
                let arguments = fcp
                    .ireg_ids
                    .iter()
                    .map(|ireg_id| {
                        iregs
                            .get(ireg_id)
                            .cloned()
                            .ok_or(format!("No register found for id {ireg_id}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;

                let result = match package.symbols.get(&fcp.func_id) {
                    Some(Symbol::Function(func)) if func.code_length > 0 => {
                        // In-package function
                        let mut arg_iregs = arguments
                            .into_iter()
                            .enumerate()
                            .map(|(index, value)| (index as u16, value))
                            .collect();
                        exec_func(package, func, fcp.func_id, &mut arg_iregs)?
                    }
                    Some(Symbol::Function(_)) | None => {
                        // External funcion: stdlib for now
                        let native = function_by_id(fcp.func_id)
                            .ok_or_else(|| format!("Function 0x{:08x} not found", fcp.func_id))?;
                        (native.invoke)(&arguments)?
                    }
                    Some(_) => return Err("Symbol is not a function".into()),
                };
                if let Some(ret_value) = result {
                    iregs.insert(x.dest, ret_value);
                }
            }
            InstructionType::ReturnWithValue(rv) => {
                let return_value = iregs.get(&rv.src).ok_or("No register found")?.clone();
                return Ok(Some(return_value));
            }
            InstructionType::ReturnWithoutValue(_) => {
                return Ok(None);
            }
            InstructionType::Load(x) => {
                let constant = package
                    .constant_pools
                    .get(func.constant_pool as usize)
                    .ok_or("Constant pool not found")?
                    .get(&x.constant_index)
                    .ok_or("Constant not found")?;

                let dt = DataTypeEncoding {
                    type_id: constant.type_id as usize,
                    dimension: if constant.is_array { 1 } else { 0 },
                    mutability: Mutability::Mutable,
                };

                let value = decode_constant_value(constant.type_id, &constant.raw_value)?;
                iregs.insert(
                    x.dest,
                    Rc::new(RefCell::new(DataValue {
                        data_type: dt,
                        value,
                    })),
                );
            }
            InstructionType::Copy(x) => {
                let src_value = iregs.get(&x.src).ok_or("No register found")?.clone();
                iregs.insert(x.dest, src_value);
            }
            InstructionType::Clone(x) => {
                let src_value = get_ireg_value!(iregs, x.src);
                let cloned_value = Rc::new(RefCell::new(DataValue {
                    data_type: src_value.data_type.clone(),
                    value: src_value.value.clone(),
                }));
                iregs.insert(x.dest, cloned_value);
            }
            InstructionType::LoadReference(ldr) => {
                let src_value = iregs.get(&ldr.src).ok_or("No register found")?.clone();
                iregs.insert(ldr.dest, src_value);
            }
            InstructionType::InitializeObject(x) => {
                let dt = DataTypeEncoding {
                    type_id: x.type_id as usize,
                    dimension: x.dimension as u32,
                    mutability: Mutability::Immutable,
                };

                let obj = DataValueType::Complex(ComplexDataValue {
                    data_type: Rc::new(dt),
                    values: HashMap::new(),
                });

                iregs.insert(
                    x.dest,
                    Rc::new(RefCell::new(DataValue {
                        data_type: dt,
                        value: obj,
                    })),
                );
            }
            InstructionType::LogicalAnd(x) => {
                binary_logical_instruction!(iregs, x, "logical and", &&);
            }
            InstructionType::LogicalOr(x) => {
                binary_logical_instruction!(iregs, x, "logical or", ||);
            }
            InstructionType::LogicalXor(x) => {
                binary_logical_instruction!(iregs, x, "logical xor", !=);
            }
            InstructionType::LogicalNot(x) => {
                let a = get_ireg_value!(iregs, x.src);
                let enc = a.data_type.clone();

                match &a.value {
                    DataValueType::Bool(a) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(!*a),
                            })),
                        );
                    }
                    _ => return Err("Unexpected instruction type in divide".into()),
                }
            }
            InstructionType::LoadField(x) => {
                let src_value = get_ireg_value!(iregs, x.src);
                let DataValueType::Complex(complex) = &src_value.value else {
                    return Err("Unexpected instruction type in load field".into());
                };

                let cell = complex
                    .values
                    .get(&(x.field_id as usize))
                    .ok_or("Field not found")?
                    .clone();
                let value = cell.borrow_mut().clone();
                iregs.insert(x.dest, Rc::new(RefCell::new(value)));
            }
            InstructionType::StoreField(x) => {
                let src_value = get_ireg_value!(iregs, x.src);
                let DataValueType::Complex(complex) = &src_value.value else {
                    return Err("Unexpected instruction type in load field".into());
                };

                let cell = complex
                    .values
                    .get(&(x.field_id as usize))
                    .ok_or("Field not found")?;
                let value = iregs.get(&x.src).ok_or("No register found")?.clone();
                cell.swap(&value);
            }
            InstructionType::LoadArray(x) => {
                let array_value = get_ireg_value!(iregs, x.array);
                let index_value = get_ireg_value!(iregs, x.index);
                let DataValueType::Array(values) = array_value.value else {
                    return Err("ld_arr source is not an array".into());
                };
                let DataValueType::Integer(index) = index_value.value else {
                    return Err("ld_arr index is not an integer".into());
                };

                let index =
                    usize::try_from(index).map_err(|_| "ld_arr index is negative".to_string())?;
                let value = values
                    .borrow()
                    .get(index)
                    .cloned()
                    .ok_or("ld_arr index is out of bounds".to_string())?;
                iregs.insert(x.dest, value);
            }
            InstructionType::StoreArray(x) => {
                let src = iregs
                    .get(&x.src)
                    .cloned()
                    .ok_or(format!("No register found for id {}", x.src))?;
                let array_value = iregs
                    .get(&x.array)
                    .cloned()
                    .ok_or(format!("No register found for id {}", x.array))?;

                let index_value = get_ireg_value!(iregs, x.index);
                let mut array_value = array_value.borrow_mut();

                let DataValueType::Array(values) = &mut array_value.value else {
                    return Err("st_arr target is not an array".to_string());
                };
                let DataValueType::Integer(index) = index_value.value else {
                    return Err("st_arr index is not an integer".to_string());
                };
                
                let index =
                    usize::try_from(index).map_err(|_| "st_arr index is negative".to_string())?;
                let mut values = values.borrow_mut();

                let slot = values
                    .get_mut(index)
                    .ok_or_else(|| "st_arr index is out of bounds".to_string())?;
                *slot = src;
            }
        }

        current_instruction_index += 1;
    }
}
