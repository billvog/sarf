use std::{fmt, io};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    BadMagic,
    BadVersion(u8),
    BadPath(String),
    BadFile(String),
    NotFound(String),
    UnexpectedEof,
    InvalidKind(u8),
    DuplicateEntry(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "io error: {e}"),
            Error::BadMagic => write!(f, "not a sarf archive (bad magic)"),
            Error::BadVersion(v) => write!(f, "unsupported version: {v}"),
            Error::BadPath(p) => write!(f, "invalid path: {p}"),
            Error::BadFile(v) => write!(f, "bad file: {v}"),
            Error::NotFound(p) => write!(f, "entry not found: {p}"),
            Error::UnexpectedEof => write!(f, "unexpected end of archive"),
            Error::InvalidKind(k) => write!(f, "invalid entry kind: {k}"),
            Error::DuplicateEntry(e) => write!(f, "duplicate entry: {e}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_works() {
        let e = Error::BadMagic;
        assert_eq!(e.to_string(), "not a sarf archive (bad magic)");
    }

    #[test]
    fn from_io_works() {
        let io_err = io::Error::other("boom");
        let e: Error = io_err.into();
        assert!(matches!(e, Error::Io(_)));
    }
}
