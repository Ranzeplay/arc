#[macro_export]
macro_rules! get_ireg_value {
    ($iregs:ident, $reg_id:expr) => {
        $iregs
            .get(&$reg_id)
            .ok_or(format!("No register found for id {}", $reg_id).to_string())?
            .borrow()
            .clone()
    };
}

#[macro_export]
macro_rules! binary_arithmetic_instruction {
    ($iregs:ident, $x:ident, $name:literal, $symbol:tt) => {
        let a = get_ireg_value!($iregs, $x.src_a);
        let b = get_ireg_value!($iregs, $x.src_b);

        let enc = a.data_type.clone();

        match (&a.value, &b.value) {
            (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                $iregs.insert(
                    $x.dest,
                    Rc::new(RefCell::new(DataValue {
                        data_type: enc,
                        value: DataValueType::Integer(a $symbol b),
                    })),
                );
            }
            (DataValueType::Decimal(a), DataValueType::Decimal(b)) => {
                $iregs.insert(
                    $x.dest,
                    Rc::new(RefCell::new(DataValue {
                        data_type: enc,
                        value: DataValueType::Decimal(a $symbol b),
                    })),
                );
            }
            _ => return Err(concat!("Unexpected instruction type in ", $name).into()),
        }
    };
}

#[macro_export]
macro_rules! arithmetic_shift_instruction {
    ($iregs:ident, $x:ident, $name:literal, $symbol:tt) => {
        let src = get_ireg_value!($iregs, $x.src);
        let amount = get_ireg_value!($iregs, $x.amount);

        let enc = src.data_type.clone();

        match (&src.value, &amount.value) {
            (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                $iregs.insert(
                    $x.dest,
                    Rc::new(RefCell::new(DataValue {
                        data_type: enc,
                        value: DataValueType::Integer(a $symbol b),
                    })),
                );
            }
            _ => return Err(concat!("Unexpected instruction type in ", $name).into()),
        }
    };
}

#[macro_export]
macro_rules! binary_bitwise_instruction {
    ($iregs:ident, $x:ident, $name:literal, $symbol:tt) => {
        let a = get_ireg_value!($iregs, $x.src_a);
        let b = get_ireg_value!($iregs, $x.src_b);

        let enc = a.data_type.clone();

        match (&a.value, &b.value) {
            (DataValueType::Integer(a), DataValueType::Integer(b)) => {
                $iregs.insert(
                    $x.dest,
                    Rc::new(RefCell::new(DataValue {
                        data_type: enc,
                        value: DataValueType::Integer(a $symbol b),
                    })),
                );
            }
            (DataValueType::Bool(a), DataValueType::Bool(b)) => {
                $iregs.insert(
                    $x.dest,
                    Rc::new(RefCell::new(DataValue {
                        data_type: enc,
                        value: DataValueType::Bool(a $symbol b),
                    })),
                );
            }
            _ => return Err(concat!("Unexpected instruction type in ", $name).into()),
        }
    };
}

#[macro_export]
macro_rules! binary_comparison_instruction {
    (@compare $a:expr, $b:expr, $name:literal, $symbol:tt, ordering) => {
        match ($a, $b) {
            (DataValueType::Integer(a), DataValueType::Integer(b)) => a $symbol b,
            (DataValueType::Decimal(a), DataValueType::Decimal(b)) => a $symbol b,
            _ => return Err(concat!("Unexpected instruction type in ", $name).into()),
        }
    };
    (@compare $a:expr, $b:expr, $name:literal, $symbol:tt, equality, $fallback:expr) => {
        match ($a, $b) {
            (DataValueType::Integer(a), DataValueType::Integer(b)) => a $symbol b,
            (DataValueType::Decimal(a), DataValueType::Decimal(b)) => a $symbol b,
            (DataValueType::String(a), DataValueType::String(b)) => a $symbol b,
            (DataValueType::Bool(a), DataValueType::Bool(b)) => a $symbol b,
            _ => $fallback,
        }
    };
    ($iregs:ident, $x:ident, $name:literal, $symbol:tt, $mode:ident $(, $fallback:expr)?) => {
        let a = $crate::get_ireg_value!($iregs, $x.src_l);
        let b = $crate::get_ireg_value!($iregs, $x.src_r);

        let enc = DataTypeEncoding {
            type_id: BuiltinType::Boolean as usize,
            dimension: 0,
            mutability: Mutability::Mutable,
        };

        let value = $crate::binary_comparison_instruction!(
            @compare &a.value, &b.value, $name, $symbol, $mode $(, $fallback)?
        );

        $iregs.insert(
            $x.dest,
            Rc::new(RefCell::new(DataValue {
                data_type: enc,
                value: DataValueType::Bool(value),
            })),
        );
    };
}

#[macro_export]
macro_rules! binary_logical_instruction {
    ($iregs:ident, $x:ident, $name:literal, $symbol:tt) => {
        let a = get_ireg_value!($iregs, $x.src_a);
        let b = get_ireg_value!($iregs, $x.src_b);

        let enc = a.data_type.clone();

        match (&a.value, &b.value) {
            (DataValueType::Bool(a), DataValueType::Bool(b)) => {
                $iregs.insert(
                    $x.dest,
                    Rc::new(RefCell::new(DataValue {
                        data_type: enc,
                        value: DataValueType::Bool(*a $symbol *b),
                    })),
                );
            }
            _ => return Err(concat!("Unexpected instruction type in ", $name).into()),
        }
    };
}
