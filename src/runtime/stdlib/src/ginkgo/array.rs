use super::ValueRef;
use arc_ginkgo_stdlib_macros::arc_ginkgo_functions;
use arc_shared::base_type_id::{INTEGER_TYPE_ID, NONE_TYPE_ID};
use arc_shared::common::encodings::data_type_enc::{DataTypeEncoding, Mutability};
use arc_shared::common::execution::data::{DataValue, DataValueType};
use std::cell::RefCell;
use std::rc::Rc;

pub struct ArcStdArray;

#[arc_ginkgo_functions]
impl ArcStdArray {
    #[arc_function_signature("NArc+NStd+NArray+FCreateArray@*AT")]
    fn create_array(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
        super::check_argument_count(arguments, 0)?;
        Ok(Some(Self::array_value(Vec::new())))
    }

    #[arc_function_signature("NArc+NStd+NArray+FPushArray@AT&Sint*Snone")]
    fn push_array(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
        super::check_argument_count(arguments, 2)?;
        let array = super::argument(arguments, 0)?;
        let value = super::argument(arguments, 1)?;
        let value = {
            let value = value.borrow();
            if !matches!(value.value, DataValueType::Integer(_)) {
                return Err("Expected integer".to_string());
            }
            Rc::new(RefCell::new(value.clone()))
        };
        let mut array = array.borrow_mut();
        match &mut array.value {
            DataValueType::Array(values) => values.borrow_mut().push(value),
            _ => return Err("Expected array".to_string()),
        }
        Ok(None)
    }

    #[arc_function_signature("NArc+NStd+NArray+FRemoveElementFromArray@AT&Sint*Snone")]
    fn remove_element_from_array(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
        super::check_argument_count(arguments, 2)?;
        let array = super::argument(arguments, 0)?;
        let index = Self::integer_argument(super::argument(arguments, 1)?)?;
        let mut array = array.borrow_mut();
        match &mut array.value {
            DataValueType::Array(values) => {
                let index =
                    usize::try_from(index).map_err(|_| "Index is out of bounds".to_string())?;
                let mut values = values.borrow_mut();
                if index >= values.len() {
                    return Err("Index is out of bounds".to_string());
                }
                values.remove(index);
            }
            _ => return Err("Expected array".to_string()),
        }
        Ok(None)
    }

    #[arc_function_signature("NArc+NStd+NArray+FGetArraySize@AT*Sint")]
    fn get_array_size(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
        super::check_argument_count(arguments, 1)?;
        let array = super::argument(arguments, 0)?;
        let array = array.borrow();
        match &array.value {
            DataValueType::Array(values) => Ok(Some(Rc::new(RefCell::new(DataValue::from(
                values.borrow().len() as i64,
            ))))),
            _ => Err("Expected array".to_string()),
        }
    }

    #[arc_function_signature("NArc+NStd+NArray+FResizeArray@AT&Sint*Snone")]
    fn resize_array(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
        super::check_argument_count(arguments, 2)?;
        let array = super::argument(arguments, 0)?;
        let size = Self::integer_argument(super::argument(arguments, 1)?)?;
        let size = usize::try_from(size).map_err(|_| "Expected non-negative size".to_string())?;
        let mut array = array.borrow_mut();
        match &mut array.value {
            DataValueType::Array(values) => values.borrow_mut().resize(size, Self::none_value()),
            _ => return Err("Expected array".to_string()),
        }
        Ok(None)
    }

    #[arc_function_signature("NArc+NStd+NArray+FCreateArray@Sint*AT")]
    fn create_array_with_size(arguments: &[ValueRef]) -> Result<Option<ValueRef>, String> {
        super::check_argument_count(arguments, 1)?;
        let size = Self::integer_argument(super::argument(arguments, 0)?)?;
        let size = usize::try_from(size).map_err(|_| "Expected non-negative size".to_string())?;
        Ok(Some(Self::array_value(Vec::with_capacity(size))))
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
            value: DataValueType::Array(Rc::new(RefCell::new(values))),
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
}
