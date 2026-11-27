use super::{Function, ValueRef, argument, check_argument_count};
use arc_shared::models::execution::data::{DataValue, DataValueType};
use std::cell::RefCell;
use std::io;
use std::rc::Rc;

pub(super) const PRINT_STRING: Function = Function {
    signature: "NArc+NStd+NConsole+FPrintString@Sstring*Snone",
    invoke: print_string,
};

pub(super) const PRINT_INTEGER: Function = Function {
    signature: "NArc+NStd+NConsole+FPrintInteger@Sint*Snone",
    invoke: print_integer,
};

pub(super) const READ_STRING: Function = Function {
    signature: "NArc+NStd+NConsole+FReadString@*Sstring",
    invoke: read_string,
};

pub(super) const READ_INTEGER: Function = Function {
    signature: "NArc+NStd+NConsole+FReadInteger@*Sint",
    invoke: read_integer,
};

pub(super) const PRINT_DECIMAL: Function = Function {
    signature: "NArc+NStd+NConsole+FPrintDecimal@Sdecimal*Snone",
    invoke: print_decimal,
};

pub(super) const READ_DECIMAL: Function = Function {
    signature: "NArc+NStd+NConsole+FReadDecimal@*Sdecimal",
    invoke: read_decimal,
};

fn print_string(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
    check_argument_count(arguments, 1)?;
    let value = argument(arguments, 0)?;
    let borrowed = value.borrow();
    match &borrowed.value {
        DataValueType::String(value) => print!("{value}"),
        _ => return Err("Expected string".to_string()),
    }
    Ok(None)
}

fn print_integer(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
    check_argument_count(arguments, 1)?;
    let value = argument(arguments, 0)?;
    let borrowed = value.borrow();
    match borrowed.value {
        DataValueType::Integer(value) => print!("{value}"),
        _ => return Err("Expected integer".to_string()),
    }
    Ok(None)
}

fn read_string(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
    check_argument_count(arguments, 0)?;
    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .map_err(|error| format!("Failed to read string: {error}"))?;
    Ok(Some(Rc::new(RefCell::new(DataValue::from(input)))))
}

fn read_integer(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
    check_argument_count(arguments, 0)?;
    let input = read_line("integer")?;
    let value = input
        .trim()
        .parse::<i64>()
        .map_err(|error| format!("Failed to parse integer: {error}"))?;
    Ok(Some(Rc::new(RefCell::new(DataValue::from(value)))))
}

fn print_decimal(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
    check_argument_count(arguments, 1)?;
    let value = argument(arguments, 0)?;
    let borrowed = value.borrow();
    match borrowed.value {
        DataValueType::Decimal(value) => print!("{value}"),
        _ => return Err("Expected decimal".to_string()),
    }
    Ok(None)
}

fn read_decimal(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
    check_argument_count(arguments, 0)?;
    let input = read_line("decimal")?;
    let value = input
        .trim()
        .parse::<f64>()
        .map_err(|error| format!("Failed to parse decimal: {error}"))?;
    Ok(Some(Rc::new(RefCell::new(DataValue::from(value)))))
}

fn read_line(value_type: &str) -> Result<String, String> {
    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .map_err(|error| format!("Failed to read {value_type}: {error}"))?;
    Ok(input)
}
