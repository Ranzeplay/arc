#![cfg(target_arch = "aarch64")]

pub mod context;
pub mod lifecycle;

pub use arc_jit_shared::RuntimePackage;

#[cfg(test)]
mod tests;
