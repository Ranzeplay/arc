use arc_shared::acorn::models::package::Package;
use arc_shared::common::encodings::data_type_enc::{DataTypeEncoding, Mutability};
use arc_shared::common::execution::data::DataValue;

pub fn get_data_from_constant_table(
    package: &Package,
    constant_id: usize,
    is_mutable: bool,
) -> DataValue {
    let constant = package.constant_table.constants.get(&constant_id).unwrap();
    DataValue {
        data_type: DataTypeEncoding {
            type_id: constant.type_id,
            dimension: constant.is_array as u32,
            mutability: if is_mutable {
                Mutability::Mutable
            } else {
                Mutability::Immutable
            },
        },
        value: constant.decoded_value.clone(),
    }
}
