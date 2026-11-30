use arc_shared::ginkgo::instructions::InstructionType;
use arc_shared::ginkgo::{BuiltinType, Function, Package, PackageType, Symbol};
use arc_shared::models::encodings::data_type_enc::{DataTypeEncoding, Mutability};
use arc_shared::models::execution::data::{ComplexDataValue, DataValue, DataValueType};
use arc_stdlib::ginkgo::function_by_id;
use log::error;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

pub fn entry(package: &Package) -> Result<u8, String> {
    let desc = &package.descriptor;
    let entry_func = match desc.package_type {
        PackageType::Library => {
            return Err("Library packages cannot be executed".to_string());
        }
        PackageType::Executable => {
            if let Some(entry) = package.symbols.get(&desc.entrypoint_function_id) {
                match entry {
                    Symbol::Function(func) => func,
                    _ => {
                        return Err("Entry point is not a function".to_string());
                    }
                }
            } else {
                return Err("Entry point function not found".to_string());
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
    macro_rules! get_ireg_value {
        ($reg_id:expr) => {
            iregs
                .get(&$reg_id)
                .expect(&format!("No register found for id {}", $reg_id))
                .clone()
                .borrow()
                .clone()
        };
    }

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
                let a = iregs
                    .get(&x.src_a)
                    .expect("No register found")
                    .clone()
                    .borrow()
                    .clone();
                let b = iregs
                    .get(&x.src_b)
                    .expect("No register found")
                    .clone()
                    .borrow()
                    .clone();

                let enc = a.data_type.clone();

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Integer(a + b),
                            })),
                        );
                    }
                    (DataValueType::Decimal(a), DataValueType::Decimal(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Decimal(a + b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in add"),
                }
            }
            InstructionType::Subtract(x) => {
                let a = get_ireg_value!(x.src_a);
                let b = get_ireg_value!(x.src_b);

                let enc = a.data_type.clone();

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Integer(a - b),
                            })),
                        );
                    }
                    (DataValueType::Decimal(a), DataValueType::Decimal(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Decimal(a - b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in subtract"),
                }
            }
            InstructionType::Multiply(x) => {
                let a = get_ireg_value!(x.src_a);
                let b = get_ireg_value!(x.src_b);

                let enc = a.data_type.clone();

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Integer(a * b),
                            })),
                        );
                    }
                    (DataValueType::Decimal(a), DataValueType::Decimal(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Decimal(a * b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in multiply"),
                }
            }
            InstructionType::Divide(x) => {
                let a = get_ireg_value!(x.src_a);
                let b = get_ireg_value!(x.src_b);

                let enc = a.data_type.clone();

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Integer(a / b),
                            })),
                        );
                    }
                    (DataValueType::Decimal(a), DataValueType::Decimal(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Decimal(a / b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in divide"),
                }
            }
            InstructionType::Modulo(x) => {
                let a = get_ireg_value!(x.src_a);
                let b = get_ireg_value!(x.src_b);

                let enc = a.data_type.clone();

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Integer(a % b),
                            })),
                        );
                    }
                    (DataValueType::Decimal(a), DataValueType::Decimal(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Decimal(a % b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in modulo"),
                }
            }
            InstructionType::Inverse(x) => {
                let a = get_ireg_value!(x.src);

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
                let src = get_ireg_value!(x.src);
                let amount = get_ireg_value!(x.amount);

                let enc = src.data_type.clone();

                match (&src.value, &amount.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Integer(a << b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in left shift arithmetic"),
                }
            }
            InstructionType::RightShiftArithmetic(x) => {
                let src = get_ireg_value!(x.src);
                let amount = get_ireg_value!(x.amount);

                let enc = src.data_type.clone();

                match (&src.value, &amount.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Integer(a >> b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in right shift arithmetic"),
                }
            }
            InstructionType::RightShiftLogical(x) => {
                let src = get_ireg_value!(x.src);
                let amount = get_ireg_value!(x.amount);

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
                let a = get_ireg_value!(x.src_a);
                let b = get_ireg_value!(x.src_b);

                let enc = a.data_type.clone();

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Integer(a & b),
                            })),
                        );
                    }
                    (DataValueType::Bool(a), DataValueType::Bool(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a & b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in bitwise and"),
                }
            }
            InstructionType::BitwiseOr(x) => {
                let a = get_ireg_value!(x.src_a);
                let b = get_ireg_value!(x.src_b);

                let enc = a.data_type.clone();

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Integer(a | b),
                            })),
                        );
                    }
                    (DataValueType::Bool(a), DataValueType::Bool(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a | b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in add"),
                }
            }
            InstructionType::BitwiseXor(x) => {
                let a = get_ireg_value!(x.src_a);
                let b = get_ireg_value!(x.src_b);

                let enc = a.data_type.clone();

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Integer(a ^ b),
                            })),
                        );
                    }
                    (DataValueType::Bool(a), DataValueType::Bool(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a ^ b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in bitwise xor"),
                }
            }
            InstructionType::BitwiseNot(x) => {
                let a = get_ireg_value!(x.src);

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
                let a = get_ireg_value!(x.src_l);
                let b = get_ireg_value!(x.src_r);

                let enc = DataTypeEncoding {
                    type_id: BuiltinType::Boolean as usize,
                    dimension: 0,
                    mutability: Mutability::Mutable,
                };

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a == b),
                            })),
                        );
                    }
                    (DataValueType::Decimal(a), DataValueType::Decimal(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a == b),
                            })),
                        );
                    }
                    (DataValueType::String(a), DataValueType::String(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a.eq(b)),
                            })),
                        );
                    }
                    (DataValueType::Bool(a), DataValueType::Bool(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a == b),
                            })),
                        );
                    }
                    _ => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(false),
                            })),
                        );
                    }
                }
            }
            InstructionType::NotEqual(x) => {
                let a = get_ireg_value!(x.src_l);
                let b = get_ireg_value!(x.src_r);

                let enc = DataTypeEncoding {
                    type_id: BuiltinType::Boolean as usize,
                    dimension: 0,
                    mutability: Mutability::Mutable,
                };

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a != b),
                            })),
                        );
                    }
                    (DataValueType::Decimal(a), DataValueType::Decimal(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a != b),
                            })),
                        );
                    }
                    (DataValueType::String(a), DataValueType::String(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(!a.eq(b)),
                            })),
                        );
                    }
                    (DataValueType::Bool(a), DataValueType::Bool(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a != b),
                            })),
                        );
                    }
                    _ => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(true),
                            })),
                        );
                    }
                }
            }
            InstructionType::LessThan(x) => {
                let a = get_ireg_value!(x.src_l);
                let b = get_ireg_value!(x.src_r);

                let enc = DataTypeEncoding {
                    type_id: BuiltinType::Boolean as usize,
                    dimension: 0,
                    mutability: Mutability::Mutable,
                };

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a < b),
                            })),
                        );
                    }
                    (DataValueType::Decimal(a), DataValueType::Decimal(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a < b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in less than"),
                }
            }
            InstructionType::LessThanOrEqual(x) => {
                let a = get_ireg_value!(x.src_l);
                let b = get_ireg_value!(x.src_r);

                let enc = DataTypeEncoding {
                    type_id: BuiltinType::Boolean as usize,
                    dimension: 0,
                    mutability: Mutability::Mutable,
                };

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a <= b),
                            })),
                        );
                    }
                    (DataValueType::Decimal(a), DataValueType::Decimal(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a <= b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in less than or equal"),
                }
            }
            InstructionType::GreaterThan(x) => {
                let a = get_ireg_value!(x.src_l);
                let b = get_ireg_value!(x.src_r);

                let enc = DataTypeEncoding {
                    type_id: BuiltinType::Boolean as usize,
                    dimension: 0,
                    mutability: Mutability::Mutable,
                };

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a > b),
                            })),
                        );
                    }
                    (DataValueType::Decimal(a), DataValueType::Decimal(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a > b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in greater than"),
                }
            }
            InstructionType::GreaterThanOrEqual(x) => {
                let a = get_ireg_value!(x.src_l);
                let b = get_ireg_value!(x.src_r);

                let enc = DataTypeEncoding {
                    type_id: BuiltinType::Boolean as usize,
                    dimension: 0,
                    mutability: Mutability::Mutable,
                };

                match (&a.value, &b.value) {
                    (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a >= b),
                            })),
                        );
                    }
                    (DataValueType::Decimal(a), DataValueType::Decimal(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(a >= b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in greater than or equal"),
                }
            }
            InstructionType::Label(_) => {}
            InstructionType::UnconditionalJump(x) => {
                current_instruction_index = jump_target(current_instruction_index, x.target)?;
                continue;
            }
            InstructionType::ConditionalJump(x) => {
                let cond = get_ireg_value!(x.condition);

                if let DataValueType::Bool(b) = cond.value {
                    if (x.condition_true && b) || (x.condition_false && !b) {
                        current_instruction_index =
                            jump_target(current_instruction_index, x.target)?;
                        continue;
                    }
                } else {
                    panic!("Unexpected instruction type in conditional jump");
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
                            .ok_or_else(|| format!("No register found for id {ireg_id}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;

                let result = match package.symbols.get(&fcp.func_id) {
                    Some(Symbol::Function(func)) if func.code_length > 0 => {
                        let mut arg_iregs = arguments
                            .into_iter()
                            .enumerate()
                            .map(|(index, value)| (index as u16, value))
                            .collect();
                        exec_func(package, func, fcp.func_id, &mut arg_iregs)?
                    }
                    Some(Symbol::Function(_)) | None => {
                        let native = function_by_id(fcp.func_id)
                            .ok_or_else(|| format!("Function 0x{:08x} not found", fcp.func_id))?;
                        (native.invoke)(&arguments)?
                    }
                    Some(_) => return Err("Symbol is not a function".to_string()),
                };
                if let Some(ret_value) = result {
                    iregs.insert(x.dest, ret_value);
                }
            }
            InstructionType::ReturnWithValue(rv) => {
                let return_value = iregs.get(&rv.src).expect("No register found").clone();
                return Ok(Some(return_value));
            }
            InstructionType::ReturnWithoutValue(_) => {
                return Ok(None);
            }
            InstructionType::Load(x) => {
                let constant = package
                    .constant_pools
                    .get(func.constant_pool as usize)
                    .expect("Constant pool not found")
                    .get(&x.constant_index)
                    .expect("Constant not found");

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
                let src_value = iregs.get(&x.src).expect("No register found").clone();
                iregs.insert(x.dest, src_value);
            }
            InstructionType::Clone(x) => {
                let src_value = get_ireg_value!(x.src);
                let cloned_value = Rc::new(RefCell::new(DataValue {
                    data_type: src_value.data_type.clone(),
                    value: src_value.value.clone(),
                }));
                iregs.insert(x.dest, cloned_value);
            }
            InstructionType::LoadReference(ldr) => {
                let src_value = iregs.get(&ldr.src).expect("No register found").clone();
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
                let a = get_ireg_value!(x.src_a);
                let b = get_ireg_value!(x.src_b);

                let enc = a.data_type.clone();

                match (&a.value, &b.value) {
                    (DataValueType::Bool(a), DataValueType::Bool(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(*a && *b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in divide"),
                }
            }
            InstructionType::LogicalOr(x) => {
                let a = get_ireg_value!(x.src_a);
                let b = get_ireg_value!(x.src_b);

                let enc = a.data_type.clone();

                match (&a.value, &b.value) {
                    (DataValueType::Bool(a), DataValueType::Bool(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(*a || *b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in divide"),
                }
            }
            InstructionType::LogicalXor(x) => {
                let a = get_ireg_value!(x.src_a);
                let b = get_ireg_value!(x.src_b);

                let enc = a.data_type.clone();

                match (&a.value, &b.value) {
                    (DataValueType::Bool(a), DataValueType::Bool(b)) => {
                        iregs.insert(
                            x.dest,
                            Rc::new(RefCell::new(DataValue {
                                data_type: enc,
                                value: DataValueType::Bool(*a != *b),
                            })),
                        );
                    }
                    _ => panic!("Unexpected instruction type in divide"),
                }
            }
            InstructionType::LogicalNot(x) => {
                let a = get_ireg_value!(x.src);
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
                    _ => panic!("Unexpected instruction type in divide"),
                }
            }
            InstructionType::LoadField(x) => {
                let src_value = get_ireg_value!(x.src);
                let complex = if let DataValueType::Complex(obj) = &src_value.value {
                    obj
                } else {
                    panic!("Unexpected instruction type in load field");
                };

                let cell = complex
                    .values
                    .get(&(x.field_id as usize))
                    .expect("Field not found")
                    .clone();
                let value = cell.borrow_mut().clone();
                iregs.insert(x.dest, Rc::new(RefCell::new(value)));
            }
            InstructionType::StoreField(x) => {
                let src_value = get_ireg_value!(x.src);
                let complex = if let DataValueType::Complex(obj) = &src_value.value {
                    obj
                } else {
                    panic!("Unexpected instruction type in load field");
                };

                let cell = complex
                    .values
                    .get(&(x.field_id as usize))
                    .expect("Field not found");
                let value = iregs.get(&x.src).expect("No register found").clone();
                cell.swap(&value);
            }
            InstructionType::LoadArray(x) => {
                let array_value = get_ireg_value!(x.array);
                let index_value = get_ireg_value!(x.index);
                let DataValueType::Array(values) = array_value.value else {
                    return Err("ld_arr source is not an array".to_string());
                };
                let DataValueType::Integer(index) = index_value.value else {
                    return Err("ld_arr index is not an integer".to_string());
                };
                let index =
                    usize::try_from(index).map_err(|_| "ld_arr index is negative".to_string())?;
                let value = values
                    .borrow()
                    .get(index)
                    .cloned()
                    .ok_or_else(|| "ld_arr index is out of bounds".to_string())?;
                iregs.insert(x.dest, value);
            }
            InstructionType::StoreArray(x) => {
                let src = iregs
                    .get(&x.src)
                    .cloned()
                    .ok_or_else(|| format!("No register found for id {}", x.src))?;
                let array_value = iregs
                    .get(&x.array)
                    .cloned()
                    .ok_or_else(|| format!("No register found for id {}", x.array))?;
                let index_value = get_ireg_value!(x.index);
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

fn decode_constant_value(type_id: u32, raw_value: &[u8]) -> Result<DataValueType, String> {
    let invalid_length = || {
        format!(
            "Invalid byte length {} for Ginkgo constant type {}",
            raw_value.len(),
            type_id
        )
    };

    match BuiltinType::from_repr(type_id) {
        Some(BuiltinType::None) if raw_value.is_empty() => Ok(DataValueType::None),
        Some(BuiltinType::Any) if raw_value.is_empty() => Ok(DataValueType::Any),
        Some(BuiltinType::Integer) if raw_value.len() == 8 => Ok(DataValueType::Integer(
            i64::from_le_bytes(raw_value.try_into().map_err(|_| invalid_length())?),
        )),
        Some(BuiltinType::Decimal) if raw_value.len() == 8 => Ok(DataValueType::Decimal(
            f64::from_le_bytes(raw_value.try_into().map_err(|_| invalid_length())?),
        )),
        Some(BuiltinType::Char) if raw_value.len() == 4 => {
            let scalar = u32::from_le_bytes(raw_value.try_into().map_err(|_| invalid_length())?);
            char::from_u32(scalar)
                .map(DataValueType::Char)
                .ok_or_else(|| format!("Invalid Unicode scalar in Ginkgo char constant: {scalar}"))
        }
        Some(BuiltinType::String) => String::from_utf8(raw_value.to_vec())
            .map(DataValueType::String)
            .map_err(|_| "Invalid UTF-8 in Ginkgo string constant".to_string()),
        Some(BuiltinType::Boolean) if raw_value.len() == 1 && raw_value[0] <= 1 => {
            Ok(DataValueType::Bool(raw_value[0] == 1))
        }
        Some(BuiltinType::Byte) if raw_value.len() == 1 => Ok(DataValueType::Byte(raw_value[0])),
        Some(BuiltinType::Function) => Err("Function constants are not supported".to_string()),
        Some(BuiltinType::None | BuiltinType::Any) => Err(invalid_length()),
        Some(BuiltinType::Integer | BuiltinType::Decimal | BuiltinType::Char) => {
            Err(invalid_length())
        }
        Some(BuiltinType::Boolean) => Err(invalid_length()),
        Some(BuiltinType::Byte) => Err(invalid_length()),
        None => Err(format!("Unknown Ginkgo constant type {}", type_id)),
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_constant_value, exec_func};
    use arc_shared::ginkgo::{
        BuiltinType, Declaration, Function, Instruction, Opcode, Operand, Package,
        PackageDescriptor, PackageType,
    };
    use arc_shared::models::encodings::data_type_enc::{DataTypeEncoding, Mutability};
    use arc_shared::models::execution::data::{DataValue, DataValueType};
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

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
