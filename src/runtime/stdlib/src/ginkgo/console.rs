use super::ValueRef;
use arc_ginkgo_stdlib_macros::arc_ginkgo_functions;
use arc_shared::common::execution::data::{DataValue, DataValueType};
use std::cell::RefCell;
use std::io;
use std::rc::Rc;

pub struct ArcStdConsole;

#[arc_ginkgo_functions]
impl ArcStdConsole {
    #[arc_function_signature("NArc+NStd+NConsole+FPrintString@Sstring*Snone")]
    fn print_string(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
        super::check_argument_count(arguments, 1)?;
        let value = super::argument(arguments, 0)?;
        let borrowed = value.borrow();
        match &borrowed.value {
            DataValueType::String(value) => print!("{value}"),
            _ => return Err("Expected string".to_string()),
        }
        Ok(None)
    }

    #[arc_function_signature("NArc+NStd+NConsole+FPrintInteger@Sint*Snone")]
    fn print_integer(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
        super::check_argument_count(arguments, 1)?;
        let value = super::argument(arguments, 0)?;
        let borrowed = value.borrow();
        match borrowed.value {
            DataValueType::Integer(value) => print!("{value}"),
            _ => return Err("Expected integer".to_string()),
        }
        Ok(None)
    }

    #[arc_function_signature("NArc+NStd+NConsole+FReadString@*Sstring")]
    fn read_string(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
        super::check_argument_count(arguments, 0)?;
        let mut input = String::new();
        io::stdin()
            .read_line(&mut input)
            .map_err(|error| format!("Failed to read string: {error}"))?;
        Ok(Some(Rc::new(RefCell::new(DataValue::from(input)))))
    }

    #[arc_function_signature("NArc+NStd+NConsole+FReadInteger@*Sint")]
    fn read_integer(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
        super::check_argument_count(arguments, 0)?;
        let input = Self::read_line("integer")?;
        let value = input
            .trim()
            .parse::<i64>()
            .map_err(|error| format!("Failed to parse integer: {error}"))?;
        Ok(Some(Rc::new(RefCell::new(DataValue::from(value)))))
    }

    #[arc_function_signature("NArc+NStd+NConsole+FPrintDecimal@Sdecimal*Snone")]
    fn print_decimal(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
        super::check_argument_count(arguments, 1)?;
        let value = super::argument(arguments, 0)?;
        let borrowed = value.borrow();
        match borrowed.value {
            DataValueType::Decimal(value) => print!("{value}"),
            _ => return Err("Expected decimal".to_string()),
        }
        Ok(None)
    }

    #[arc_function_signature("NArc+NStd+NConsole+FReadDecimal@*Sdecimal")]
    fn read_decimal(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
        super::check_argument_count(arguments, 0)?;
        let input = Self::read_line("decimal")?;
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
}
