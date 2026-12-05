//! Runtime execution engines for Acorn and Ginkgo packages.

pub mod acorn;
pub mod ginkgo;

// Keep the original crate-root API available while the namespaced API is adopted.
pub use acorn::{execute, execute_function, launch};
