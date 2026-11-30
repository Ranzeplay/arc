use arc_shared::ginkgo::Declaration;

use crate::ginkgo::Reader;

pub fn declaration(reader: &mut Reader<'_>) -> Result<Declaration, String> {
    Ok(Declaration {
        dimension: reader.i32()?,
        mutable: reader.bool()?,
        type_id: reader.u32()?,
        allow_none: reader.bool()?,
    })
}
