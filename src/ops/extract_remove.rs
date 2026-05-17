use std::fs::{self, OpenOptions, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use crate::Error;
use crate::entry::EntryKind;
use crate::error::Result;
use crate::reader::ArchiveReader;
use crate::writer::ArchiveWriter;

pub fn remove_entry(archive: &Path, stored_as: &str) -> Result<()> {
    let mut reader = ArchiveReader::open(archive)?;

    let temp = tempfile::NamedTempFile::new_in(archive.parent().unwrap_or(Path::new(".")))?;
    let mut writer = ArchiveWriter::new(&temp)?;

    let is_dir = stored_as.ends_with('/');
    let mut found = false;

    while let Some(meta) = reader.next_entry()? {
        if (is_dir && meta.path.starts_with(stored_as)) || meta.path == stored_as {
            found = true;
            reader.skip_entry_data(&meta)?;
            continue;
        }

        match meta.kind {
            EntryKind::Dir => {
                writer.append_dir(&meta.path, meta.mode, meta.mtime)?;
                reader.skip_entry_data(&meta)?;
            }
            EntryKind::File => {
                let mut sink = Vec::new();
                reader.read_entry_data(&meta, &mut sink)?;
                writer.append_file(&meta.path, meta.mode, meta.mtime, &sink)?
            }
        }
    }

    if !found {
        return Err(Error::NotFound(stored_as.into()));
    }

    writer.finish()?;
    temp.persist(archive).map_err(|e| Error::Io(e.error))?;

    Ok(())
}

pub fn extract_one(archive: &Path, stored_as: &str, out: &Path) -> Result<()> {
    let mut reader = ArchiveReader::open(archive)?;
    let mut found = false;

    while let Some(meta) = reader.next_entry()? {
        if meta.path != stored_as {
            reader.skip_entry_data(&meta)?;
            continue;
        }

        found = true;

        match meta.kind {
            EntryKind::Dir => fs::create_dir_all(out)?,
            EntryKind::File => {
                if let Some(parent) = out.parent() {
                    fs::create_dir_all(parent)?;
                }

                let mut file = OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .open(out)?;

                reader.read_entry_data(&meta, &mut file)?;

                let safe_mode = if meta.mode == 0 { 0o644 } else { meta.mode };
                file.set_permissions(Permissions::from_mode(safe_mode))?;

                if meta.mtime > 0 {
                    file.set_modified(
                        std::time::UNIX_EPOCH + Duration::from_secs(meta.mtime as u64),
                    )?;
                }
            }
        }

        break;
    }

    if !found {
        return Err(Error::NotFound(stored_as.into()));
    }

    Ok(())
}
