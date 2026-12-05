use crate::acorn::models::descriptors::constant::ConstantTable;
use crate::acorn::models::descriptors::package::PackageDescriptor;
use crate::acorn::models::descriptors::symbol::SymbolTable;
use crate::acorn::models::instruction::Instruction;
use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct Package {
    pub descriptor: PackageDescriptor,
    pub symbol_table: SymbolTable,
    pub constant_table: ConstantTable,
    pub instructions: Vec<Rc<Instruction>>,
}
