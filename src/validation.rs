use crate::error::{Error, Result};

pub fn validate_path(p: &str) -> Result<()> {
    if p.is_empty() {
        return Err(Error::BadPath("empty".into()));
    }
    if p.starts_with('/') {
        return Err(Error::BadPath(format!("leading slash: {p}")));
    }
    if p.contains('\0') {
        return Err(Error::BadPath(format!("contains NUL byte: {p}")));
    }
    if p.split('/').any(|x| x == "..") {
        return Err(Error::BadPath(format!("contains '..': {p}")));
    }
    if p.split('/').any(|x| x.is_empty()) {
        return Err(Error::BadPath(format!("contains '//': {p}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty() {
        assert!(matches!(validate_path(""), Err(Error::BadPath(_))));
    }

    #[test]
    fn rejects_leading_slash() {
        assert!(matches!(
            validate_path("/some/file"),
            Err(Error::BadPath(_))
        ));
    }

    #[test]
    fn rejects_nul_byte() {
        assert!(matches!(
            validate_path("some/\0/file"),
            Err(Error::BadPath(_))
        ));
    }

    #[test]
    fn rejects_invalid_component() {
        assert!(matches!(
            validate_path("some/../file"),
            Err(Error::BadPath(_))
        ));

        assert!(matches!(
            validate_path("some//file"),
            Err(Error::BadPath(_))
        ));
    }

    #[test]
    fn accepts_valid_paths() {
        assert!(validate_path("test").is_ok());
        assert!(validate_path("some/file").is_ok());
    }
}
