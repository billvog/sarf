mod format;

pub mod entry;
pub mod error;
pub mod ops;
pub mod reader;
pub mod validation;
pub mod writer;

pub use entry::*;
pub use error::{Error, Result};
pub use ops::*;
pub use validation::*;

pub fn version() -> &'static str {
    "0.1.0"
}
