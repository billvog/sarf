use crate::error::{Error, Result};

pub fn normalize_entry_path(p: &str) -> Result<String> {
    let p = p.replace('\\', "/");
    let p = p.trim_start_matches("./").trim_start_matches("/");
    let p = p.trim_end_matches("/");

    validate_path(p)?;

    Ok(p.to_string())
}

pub fn normalize_file_path(p: &str) -> Result<String> {
    normalize_entry_path(p)
}

pub fn normalize_dir_path(p: &str) -> Result<String> {
    let p = normalize_entry_path(p)?;
    let p = format!("{p}/");
    Ok(p)
}

pub fn validate_path(p: &str) -> Result<()> {
    if p.is_empty() {
        return Err(bad_path("empty"));
    }
    if p == "." {
        return Err(bad_path("cannot be '.'"));
    }
    if p.starts_with("./") {
        return Err(bad_path(format!("starts with './': {p}")));
    }
    if p.starts_with('/') {
        return Err(bad_path(format!("leading slash: {p}")));
    }
    if p.contains('\0') {
        return Err(bad_path(format!("contains NUL byte: {p}")));
    }

    let mut components = p.split('/');
    if components.any(|x| x == "..") {
        return Err(bad_path(format!("contains '..': {p}")));
    }

    let mut components = p.split('/');
    if p.ends_with('/') {
        let _ = components.next_back();
    }

    if components.any(|x| x.is_empty()) {
        return Err(bad_path(format!("contains '//': {p}")));
    }

    Ok(())
}

pub fn validate_file_path(p: &str) -> Result<()> {
    validate_path(p)?;

    if p.ends_with('/') {
        return Err(bad_path(format!("file must not end with '/': {p}")));
    }

    Ok(())
}

pub fn validate_dir_path(p: &str) -> Result<()> {
    validate_path(p)?;

    if !p.ends_with('/') {
        return Err(bad_path(format!("dir must end with '/': {p}")));
    }

    Ok(())
}

fn bad_path(msg: impl Into<String>) -> Error {
    Error::BadPath(msg.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty() {
        assert!(matches!(validate_path(""), Err(Error::BadPath(_))));
    }

    #[test]
    fn rejects_dot_prefix_forms() {
        assert!(matches!(validate_path("."), Err(Error::BadPath(_))));
        assert!(matches!(
            validate_path("./some/file"),
            Err(Error::BadPath(_))
        ));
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
        assert!(validate_path("some/file/").is_ok());
    }
}
