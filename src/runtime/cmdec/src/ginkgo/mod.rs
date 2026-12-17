use arc_shared::ginkgo::*;
use std::collections::BTreeMap;

mod declaration;
mod decompression;
mod display;
mod function;
mod instruction;
mod reader;
mod symbol;
#[cfg(test)]
mod tests;

pub(crate) use display::print;
pub use display::print_function;
use reader::Reader;

use crate::ginkgo::{
    decompression::decompress, function::validate_functions, symbol::decode_symbol,
};

const GINKGO_MAGIC: &[u8] = b"GINKGO\0\0";

pub fn is_ginkgo(stream: &[u8]) -> bool {
    stream.starts_with(GINKGO_MAGIC)
}

#[macro_export]
macro_rules! expect {
    ($expected:expr, $error_message:expr) => {
        if !$expected {
            return Err($error_message.into());
        }
    };
}

/// Decode a Ginkgo package without interpreting it as Acorn bytecode.
pub fn decode(stream: &[u8]) -> Result<Package, String> {
    let mut reader = Reader::new(stream, stream.len());

    expect!(reader.take(8)? == GINKGO_MAGIC, "Invalid Ginkgo magic");

    let version = reader.u32()?;
    expect!(
        version == 2,
        format!("Unsupported Ginkgo format version: {}", version)
    );

    let method = reader.u8()?;
    expect!(
        method <= 1,
        format!("Unsupported Ginkgo compression method: {}", method)
    );
    let method = CompressionType::from_repr(method).ok_or("Unsupported compression method")?;

    const MAX_PAYLOAD: usize = 256 * 1024 * 1024;
    let uncompressed_len = reader.length()?;
    let compressed_len = reader.length()?;
    expect!(
        uncompressed_len <= MAX_PAYLOAD,
        "Ginkgo uncompressed payload exceeds limit"
    );

    let payload_start = reader.pos;
    reader.take(compressed_len)?;
    expect!(
        reader.pos == stream.len(),
        "Trailing bytes after Ginkgo compressed payload"
    );

    let payload = decompress(method, &stream[payload_start..reader.pos], uncompressed_len)?;

    decode_payload(&payload)
}

fn decode_payload(stream: &[u8]) -> Result<Package, String> {
    let mut reader = Reader::new(stream, stream.len());

    let value = reader.u8()?;
    let package_type =
        PackageType::from_repr(value).ok_or_else(|| format!("Unknown package type: {}", value))?;
    let name_length = reader.length()?;
    let name = std::str::from_utf8(reader.take(name_length)?)
        .map_err(|e| e.to_string())?
        .to_owned();
    let descriptor = PackageDescriptor {
        package_type,
        name,
        version: reader.i64()?,
        entrypoint_function_id: reader.u32()?,
        data_alignment_length: reader.u64()?,
        root_function_table_entry_position: reader.u64()?,
        root_constant_table_entry_position: reader.u64()?,
        root_group_table_entry_position: reader.u64()?,
        region_table_entry_position: reader.u64()?,
    };

    let mut symbols = BTreeMap::new();
    for _ in 0..reader.u32()? {
        let id = reader.u32()?;
        expect!(
            symbols.insert(id, decode_symbol(&mut reader)?).is_none(),
            format!("Duplicate symbol ID: {}", id)
        );
    }

    let mut constant_pools = Vec::new();
    for _ in 0..reader.u32()? {
        let mut constants = BTreeMap::new();
        for _ in 0..reader.u32()? {
            let id = reader.u32()?;
            let type_id = reader.u32()?;
            let is_array = reader.bool()?;
            let length = reader.length()?;
            let constant = Constant {
                type_id,
                is_array,
                raw_value: reader.take(length)?.to_vec(),
            };
            expect!(
                constants.insert(id, constant).is_none(),
                format!("Duplicate constant index: 0x{:08X}", id)
            );
        }
        constant_pools.push(constants);
    }

    let code = &stream[reader.pos..];
    let mut code_reader = Reader::new(code, code.len());

    let mut instructions = Vec::new();
    while code_reader.pos < code.len() {
        instructions.push(instruction::decode(&mut code_reader)?);
    }
    let package = Package {
        descriptor,
        symbols,
        constant_pools,
        instructions,
    };
    validate_functions(&package, code.len())?;
    Ok(package)
}
