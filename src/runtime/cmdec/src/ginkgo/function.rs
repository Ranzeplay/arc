use std::collections::BTreeSet;

use arc_shared::ginkgo::{Operand, Package, Symbol};

use crate::expect;

pub fn validate_functions(package: &Package, code_length: usize) -> Result<(), String> {
    let boundaries: BTreeSet<_> = package
        .instructions
        .iter()
        .map(|i| i.offset)
        .chain([code_length])
        .collect();
    let mut ranges = Vec::new();
    for (&id, symbol) in &package.symbols {
        let Symbol::Function(function) = symbol else {
            continue;
        };
        expect!(
            (function.constant_pool as usize) < package.constant_pools.len(),
            format!("Invalid constant pool for function 0x{:08X}", id)
        );

        // Skip external declaration
        if function.code_length == 0 {
            continue;
        }

        let end = function
            .code_offset
            .checked_add(function.code_length)
            .ok_or("Function range overflow")?;
        expect!(
            end <= code_length
                && boundaries.contains(&function.code_offset)
                && boundaries.contains(&end),
            format!("Invalid code range for function 0x{:08X}", id)
        );

        ranges.push((function.code_offset, end));
        for i in package
            .instructions
            .iter()
            .filter(|i| i.offset >= function.code_offset && i.offset < end)
        {
            for operand in &i.operands {
                if let Operand::Constant(index) = operand {
                    expect!(
                        package.constant_pools[function.constant_pool as usize].contains_key(index),
                        format!(
                            "Invalid constant index 0x{:08X} in pool 0x{:08X} for function 0x{:08X} at {}",
                            index, function.constant_pool, id, i.offset
                        )
                    );
                }
                if let Operand::Address(target) = operand {
                    let instruction_index = package
                        .instructions
                        .binary_search_by_key(&i.offset, |instruction| instruction.offset)
                        .ok();
                    let target = instruction_index
                        .and_then(|index| i64::try_from(index).ok())
                        .and_then(|index| index.checked_add(1))
                        .and_then(|index| index.checked_add(i64::from(*target)))
                        .and_then(|index| usize::try_from(index).ok())
                        .and_then(|index| package.instructions.get(index))
                        .map(|instruction| instruction.offset);
                    expect!(
                        target.is_some_and(|t| {
                            t >= function.code_offset && t < end && boundaries.contains(&t)
                        }),
                        format!(
                            "Invalid jump target in function 0x{:08X} at {}",
                            id, i.offset
                        )
                    );
                }
            }
        }
    }
    ranges.sort_unstable();
    let mut end = 0;
    for (start, next) in ranges {
        expect!(
            start == end,
            "Overlapping functions or code outside a function"
        );
        end = next;
    }
    expect!(end == code_length, "Code outside a function");
    Ok(())
}
