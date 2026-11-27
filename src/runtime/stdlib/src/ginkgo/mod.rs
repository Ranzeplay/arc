//! Standard-library functions exposed through Ginkgo's register-based call ABI.

mod array;
mod console;

use arc_shared::models::execution::data::DataValue;
use std::cell::RefCell;
use std::rc::Rc;

pub type ValueRef = Rc<RefCell<DataValue>>;
pub type NativeFunction = fn(&[ValueRef]) -> Result<Option<ValueRef>, String>;

#[derive(Clone, Copy)]
pub struct Function {
    /// The compiler's full Ginkgo symbol signature, before DJB2 hashing.
    pub signature: &'static str,
    pub invoke: NativeFunction,
}

/// Native functions available to the Ginkgo executor.
pub fn functions() -> &'static [Function] {
    &[
        console::PRINT_STRING,
        console::PRINT_INTEGER,
        console::READ_STRING,
        console::READ_INTEGER,
        console::PRINT_DECIMAL,
        console::READ_DECIMAL,
        array::CREATE_ARRAY,
        array::PUSH_ARRAY,
        array::REMOVE_ELEMENT_FROM_ARRAY,
        array::GET_ARRAY_SIZE,
        array::RESIZE_ARRAY,
        array::CREATE_ARRAY_WITH_SIZE,
    ]
}

fn argument(arguments: &[ValueRef], index: usize) -> Result<ValueRef, String> {
    arguments
        .get(index)
        .cloned()
        .ok_or_else(|| format!("Missing argument {}", index + 1))
}

fn check_argument_count(arguments: &[ValueRef], expected: usize) -> Result<(), String> {
    if arguments.len() == expected {
        Ok(())
    } else {
        Err(format!(
            "Expected {} arguments, received {}",
            expected,
            arguments.len()
        ))
    }
}
