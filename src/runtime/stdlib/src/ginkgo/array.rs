use super::{Function, ValueRef, argument, check_argument_count};
use arc_shared::base_type_id::{INTEGER_TYPE_ID, NONE_TYPE_ID};
use arc_shared::models::encodings::data_type_enc::{DataTypeEncoding, Mutability};
use arc_shared::models::execution::data::{DataValue, DataValueType};
use std::cell::RefCell;
use std::rc::Rc;

pub(super) const CREATE_ARRAY: Function = Function {
    signature: "NArc+NStd+NArray+FCreateArray@*AT",
    invoke: create_array,
};

pub(super) const PUSH_ARRAY: Function = Function {
    signature: "NArc+NStd+NArray+FPushArray@AT&Sint*Snone",
    invoke: push_array,
};

pub(super) const REMOVE_ELEMENT_FROM_ARRAY: Function = Function {
    signature: "NArc+NStd+NArray+FRemoveElementFromArray@AT&Sint*Snone",
    invoke: remove_element_from_array,
};

pub(super) const GET_ARRAY_SIZE: Function = Function {
    signature: "NArc+NStd+NArray+FGetArraySize@AT*Sint",
    invoke: get_array_size,
};

pub(super) const RESIZE_ARRAY: Function = Function {
    signature: "NArc+NStd+NArray+FResizeArray@AT&Sint*Snone",
    invoke: resize_array,
};

pub(super) const CREATE_ARRAY_WITH_SIZE: Function = Function {
    signature: "NArc+NStd+NArray+FCreateArray@Sint*AT",
    invoke: create_array_with_size,
};

fn create_array(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
    check_argument_count(arguments, 0)?;
    Ok(Some(array_value(Vec::new())))
}

fn push_array(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
    check_argument_count(arguments, 2)?;
    let array = argument(arguments, 0)?;
    let value = argument(arguments, 1)?;
    let value = {
        let value = value.borrow();
        if !matches!(value.value, DataValueType::Integer(_)) {
            return Err("Expected integer".to_string());
        }
        Rc::new(RefCell::new(value.clone()))
    };
    let mut array = array.borrow_mut();
    match &mut array.value {
        DataValueType::Array(values) => values.push(value),
        _ => return Err("Expected array".to_string()),
    }
    Ok(None)
}

fn remove_element_from_array(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
    check_argument_count(arguments, 2)?;
    let array = argument(arguments, 0)?;
    let index = integer_argument(argument(arguments, 1)?)?;
    let mut array = array.borrow_mut();
    match &mut array.value {
        DataValueType::Array(values) => {
            let index = usize::try_from(index).map_err(|_| "Index is out of bounds".to_string())?;
            if index >= values.len() {
                return Err("Index is out of bounds".to_string());
            }
            values.remove(index);
        }
        _ => return Err("Expected array".to_string()),
    }
    Ok(None)
}

fn get_array_size(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
    check_argument_count(arguments, 1)?;
    let array = argument(arguments, 0)?;
    let array = array.borrow();
    match &array.value {
        DataValueType::Array(values) => Ok(Some(Rc::new(RefCell::new(DataValue::from(
            values.len() as i64,
        ))))),
        _ => Err("Expected array".to_string()),
    }
}

fn resize_array(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
    check_argument_count(arguments, 2)?;
    let array = argument(arguments, 0)?;
    let capacity = integer_argument(argument(arguments, 1)?)?;
    let capacity =
        usize::try_from(capacity).map_err(|_| "Expected non-negative capacity".to_string())?;
    let mut array = array.borrow_mut();
    match &mut array.value {
        DataValueType::Array(values) => values.resize(capacity, none_value()),
        _ => return Err("Expected array".to_string()),
    }
    Ok(None)
}

fn create_array_with_size(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
    check_argument_count(arguments, 1)?;
    let size = integer_argument(argument(arguments, 0)?)?;
    let size = usize::try_from(size).map_err(|_| "Expected non-negative size".to_string())?;
    Ok(Some(array_value(Vec::with_capacity(size))))
}

fn integer_argument(value: ValueRef) -> Result<i64, String> {
    let value = value.borrow();
    match value.value {
        DataValueType::Integer(value) => Ok(value),
        _ => Err("Expected integer".to_string()),
    }
}

fn array_value(values: Vec<ValueRef>) -> ValueRef {
    Rc::new(RefCell::new(DataValue {
        data_type: DataTypeEncoding {
            type_id: *INTEGER_TYPE_ID,
            dimension: 1,
            mutability: Mutability::Mutable,
        },
        value: DataValueType::Array(values),
    }))
}

fn none_value() -> ValueRef {
    Rc::new(RefCell::new(DataValue {
        data_type: DataTypeEncoding {
            type_id: *NONE_TYPE_ID,
            dimension: 0,
            mutability: Mutability::Mutable,
        },
        value: DataValueType::None,
    }))
}
