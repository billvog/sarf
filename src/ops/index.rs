use std::path::Path;

use crate::entry::{EntryIndex, EntryKind};
use crate::error::{Error, Result};
use crate::ops::archive::list_archive;
use crate::validation::{validate_dir_path, validate_file_path};

pub fn build_entry_index(archive: &Path) -> Result<EntryIndex> {
    let mut index = EntryIndex::new();
    let entries = list_archive(archive)?;
    for entry in entries {
        index.insert(entry.path, entry.kind);
    }
    Ok(index)
}

pub fn index_has_entry(index: &EntryIndex, path: &str, kind: &EntryKind) -> bool {
    if let Some(entry_kind) = index.get(path)
        && entry_kind == kind
    {
        return true;
    }

    false
}

pub fn index_has_file(index: &EntryIndex, path: &str) -> Result<bool> {
    validate_file_path(path)?;
    Ok(index_has_entry(index, path, &EntryKind::File))
}

pub fn index_has_dir(index: &EntryIndex, path: &str) -> Result<bool> {
    validate_dir_path(path)?;
    Ok(index_has_entry(index, path, &EntryKind::Dir))
}

pub fn index_insert_file(index: &mut EntryIndex, path: &str) -> Result<()> {
    // Check if file is already in archive.
    // It also validates the path.
    let is_duplicate = index_has_file(index, path)?;
    if is_duplicate {
        return Err(Error::DuplicateEntry(path.into()));
    }

    index.insert(path.into(), EntryKind::File);

    Ok(())
}

pub fn index_insert_dir(index: &mut EntryIndex, path: &str) -> Result<()> {
    // Check if dir is already in archive.
    // It also validates the path.
    let is_duplicate = index_has_dir(index, path)?;
    if is_duplicate {
        return Err(Error::DuplicateEntry(path.into()));
    }

    index.insert(path.into(), EntryKind::Dir);

    Ok(())
}
