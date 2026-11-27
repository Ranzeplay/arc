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
    pub id: u32,
    /// The compiler's full Ginkgo symbol signature, before DJB2 hashing.
    pub signature: &'static str,
    pub invoke: NativeFunction,
}

static FUNCTION_SCOPES: [&[Function]; 2] = [
    console::ArcStdConsole::FUNCTIONS,
    array::ArcStdArray::FUNCTIONS,
];

/// Native functions available to the Ginkgo executor.
pub fn functions() -> impl Iterator<Item = &'static Function> {
    FUNCTION_SCOPES.iter().flat_map(|scope| scope.iter())
}

pub fn function_by_id(id: u32) -> Option<&'static Function> {
    functions().find(|f| f.id == id)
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
