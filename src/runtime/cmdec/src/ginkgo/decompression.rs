use arc_shared::ginkgo::CompressionType;
use zstd::{
    bulk::Decompressor,
    zstd_safe::{DParameter::WindowLogMax, find_frame_compressed_size},
};

use crate::expect;

pub fn decompress(
    method: CompressionType,
    src: &[u8],
    uncompressed_len: usize,
) -> Result<Vec<u8>, String> {
    match method {
        CompressionType::Uncompressed => decompress_uncompressed(src, uncompressed_len),
        CompressionType::Zstd => decompress_zstd(src, uncompressed_len),
    }
}

fn decompress_uncompressed(src: &[u8], uncompressed_len: usize) -> Result<Vec<u8>, String> {
    expect!(
        src.len() == uncompressed_len,
        "Ginkgo uncompressed payload length mismatch"
    );

    Ok(src.into())
}

fn decompress_zstd(src: &[u8], uncompressed_len: usize) -> Result<Vec<u8>, String> {
    let frame_len = find_frame_compressed_size(src)
        .map_err(|e| format!("Invalid Ginkgo zstd frame: {:?}", e))?;
    expect!(
        frame_len == src.len(),
        "Ginkgo payload must contain exactly one zstd frame"
    );

    let mut decoder = Decompressor::new().map_err(|e| e.to_string())?;
    // 2^28 = 256MiB window
    decoder
        .set_parameter(WindowLogMax(28))
        .map_err(|e| e.to_string())?;

    let payload = decoder
        .decompress(src, uncompressed_len)
        .map_err(|e| format!("Failed to decompress Ginkgo payload: {}", e))?;
    expect!(
        payload.len() == uncompressed_len,
        "Ginkgo uncompressed payload length mismatch"
    );

    Ok(payload)
}
