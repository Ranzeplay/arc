//! Decoder for Acorn packages.

use crate::acorn::decoders::constant_table::decode_constant_table;
use crate::acorn::decoders::instruction::decode_instructions;
use crate::acorn::decoders::package_descriptor::decode_package_descriptor;
use crate::acorn::decoders::symbol_table::decode_symbol_table;
use arc_shared::acorn::Package;
use arc_shared::acorn::models::descriptors::symbol::Symbol;
use arc_shared::acorn::models::display::group::{GroupDetailViewModel, GroupListViewModel};
use arc_shared::common::options::cmdec_options::CmdecOptions;
use log::{debug, error, info};

mod decoders;

pub fn decode(stream: &[u8], opt: CmdecOptions) -> Option<Package> {
    if !stream.starts_with(&[0x20, 0x24]) {
        error!("Invalid Arc package");
        return None;
    }

    if opt.print_raw_bytes {
        debug!("Raw:\n{:02X?}", stream);
    }

    let mut pos = 2;
    let (pkg_desc, len) = decode_package_descriptor(&stream[pos..]);
    pos += len;
    if opt.print_package_descriptor {
        info!("{:?}", pkg_desc);
    }

    let (symbol_table, len) = decode_symbol_table(&stream[pos..]);
    pos += len;
    if opt.print_symbols {
        info!("{:?}", symbol_table);
    }
    if opt.print_functions {
        info!("=== Function table");
        for symbol in symbol_table.symbols.values() {
            if let Symbol::Function(function) = &symbol.value {
                info!("0x{:016X}: {:?}", symbol.id, function);
            }
        }
    }

    let mut group_detail_list = GroupListViewModel { groups: Vec::new() };
    for symbol in symbol_table.symbols.values() {
        if let Symbol::Group(group) = &symbol.value {
            group_detail_list
                .groups
                .push(GroupDetailViewModel::new(symbol.id, group.clone()));
        }
    }
    if opt.print_symbols {
        info!("{:?}", group_detail_list);
    }

    let (constant_table, len) = decode_constant_table(&stream[pos..]);
    pos += len;
    if opt.print_constants {
        info!("{:?}", constant_table);
        info!("Header length: {:?}", pos);
    }

    let mut package = Package {
        descriptor: pkg_desc,
        symbol_table,
        constant_table,
        instructions: Vec::new(),
    };
    package.instructions = decode_instructions(&stream[pos..], &package, &opt);
    Some(package)
}
