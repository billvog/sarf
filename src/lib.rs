mod entry;
mod format;
mod validation;

pub mod error;
pub mod ops;
pub mod reader;
pub mod writer;

pub use error::{Error, Result};

pub fn version() -> &'static str {
    "0.1.0"
}
