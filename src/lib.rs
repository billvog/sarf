mod format;
mod validation;

pub mod entry;
pub mod error;
pub mod ops;
pub mod reader;
pub mod writer;

pub use entry::*;
pub use error::{Error, Result};
pub use ops::*;

pub fn version() -> &'static str {
    "0.1.0"
}
