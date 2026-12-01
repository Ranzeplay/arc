use arc_shared::{ginkgo::BuiltinType, models::execution::data::DataValueType};

pub(super) fn decode_constant_value(
    type_id: u32,
    raw_value: &[u8],
) -> Result<DataValueType, String> {
    let invalid_length = format!(
        "Invalid byte length {} for Ginkgo constant type {}",
        raw_value.len(),
        type_id
    );

    match BuiltinType::from_repr(type_id) {
        Some(BuiltinType::None) if raw_value.is_empty() => Ok(DataValueType::None),
        Some(BuiltinType::Any) if raw_value.is_empty() => Ok(DataValueType::Any),
        Some(BuiltinType::Integer) if raw_value.len() == 8 => Ok(DataValueType::Integer(
            i64::from_le_bytes(raw_value.try_into().map_err(|_| invalid_length)?),
        )),
        Some(BuiltinType::Decimal) if raw_value.len() == 8 => Ok(DataValueType::Decimal(
            f64::from_le_bytes(raw_value.try_into().map_err(|_| invalid_length)?),
        )),
        Some(BuiltinType::Char) if raw_value.len() == 4 => {
            let scalar = u32::from_le_bytes(raw_value.try_into().map_err(|_| invalid_length)?);
            char::from_u32(scalar)
                .map(DataValueType::Char)
                .ok_or(format!(
                    "Invalid Unicode scalar in Ginkgo char constant: {scalar}"
                ))
        }
        Some(BuiltinType::String) => String::from_utf8(raw_value.to_vec())
            .map(DataValueType::String)
            .map_err(|_| "Invalid UTF-8 in Ginkgo string constant".to_string()),
        Some(BuiltinType::Boolean) if raw_value.len() == 1 && raw_value[0] <= 1 => {
            Ok(DataValueType::Bool(raw_value[0] == 1))
        }
        Some(BuiltinType::Byte) if raw_value.len() == 1 => Ok(DataValueType::Byte(raw_value[0])),
        Some(BuiltinType::Function) => Err("Function constants are not supported".to_string()),
        Some(BuiltinType::None | BuiltinType::Any) => Err(invalid_length),
        Some(BuiltinType::Integer | BuiltinType::Decimal | BuiltinType::Char) => {
            Err(invalid_length)
        }
        Some(BuiltinType::Boolean) => Err(invalid_length),
        Some(BuiltinType::Byte) => Err(invalid_length),
        None => Err(format!("Unknown Ginkgo constant type {}", type_id)),
    }
}
