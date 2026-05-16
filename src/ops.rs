use std::fs::{self, OpenOptions, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use crate::Error;
use crate::entry::{EntryKind, EntryMeta};
use crate::error::Result;
use crate::reader::ArchiveReader;
use crate::writer::ArchiveWriter;

pub fn create_archive(archive: &Path) -> Result<()> {
    let writer = ArchiveWriter::create(archive)?;
    writer.finish()?;

    Ok(())
}

pub fn list_archive(archive: &Path) -> Result<Vec<EntryMeta>> {
    let mut reader = ArchiveReader::open(archive)?;
    let mut entries = Vec::new();

    while let Some(meta) = reader.next_entry()? {
        reader.skip_entry_data(&meta)?;
        entries.push(meta);
    }

    Ok(entries)
}

pub fn add_file(archive: &Path, src: &Path, stored_as: &str) -> Result<()> {
    if has_entry(archive, stored_as)? {
        return Err(Error::DuplicateEntry(stored_as.into()));
    }

    let mut writer = ArchiveWriter::open(archive)?;

    let src_file = OpenOptions::new().read(true).open(src)?;
    let metadata = src_file.metadata()?;

    let mode = metadata.permissions().mode() & 0o7777;
    let mtime = metadata
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)
        .map(|x| x.as_secs() as i64)
        .unwrap_or(0);

    let data = std::fs::read(src)?;

    writer.append_file(stored_as, &data, mode, mtime)?;
    writer.finish()?;

    Ok(())
}

pub fn add_dir(archive: &Path, src: &Path, stored_as: &str) -> Result<()> {
    if has_entry(archive, stored_as)? {
        return Err(Error::DuplicateEntry(stored_as.into()));
    }

    let mut writer = ArchiveWriter::open(archive)?;

    let metadata = fs::metadata(src)?;

    let mode = metadata.permissions().mode() & 0o7777;
    let mtime = metadata
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)
        .map(|x| x.as_secs() as i64)
        .unwrap_or(0);

    writer.append_dir(stored_as, mode, mtime)?;
    writer.finish()?;

    Ok(())
}

pub fn remove_entry(archive: &Path, stored_as: &str) -> Result<()> {
    let mut reader = ArchiveReader::open(archive)?;

    // Create temp writer archive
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
                writer.append_file(&meta.path, &sink, meta.mode, meta.mtime)?
            }
        }
    }

    if !found {
        return Err(Error::NotFound(stored_as.into()));
    }

    writer.finish()?;

    // Replace temp file with original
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

fn has_entry(archive: &Path, stored_as: &str) -> Result<bool> {
    let mut reader = ArchiveReader::open(archive)?;
    while let Some(meta) = reader.next_entry()? {
        if meta.path == stored_as {
            return Ok(true);
        }

        reader.skip_entry_data(&meta)?;
    }

    Ok(false)
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        path::PathBuf,
    };
    use tempfile::{NamedTempFile, TempDir};

    use super::*;
    use crate::{Error, entry::EntryKind};

    /// Helper that creates empty temp archive.
    fn temp_archive() -> (TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("test.sarf");
        create_archive(&archive).unwrap();
        (dir, archive)
    }

    /// Helper that creates temp file and writes contents.
    fn temp_file(name: PathBuf, contents: &[u8]) -> (TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path_buf = dir.path().join(name);
        let mut file = std::fs::File::create(&path_buf).unwrap();
        file.write_all(contents).unwrap();
        (dir, path_buf)
    }

    mod create {
        use super::*;

        #[test]
        fn empty() {
            let (_dir, pathbuf) = temp_archive();
            assert_eq!(list_archive(&pathbuf).unwrap().len(), 0);
        }
    }

    mod add {
        use tempfile::tempdir;

        use super::*;

        #[test]
        fn single_file() {
            let (_dir1, file1) = temp_file("file1".into(), b"hello world");
            let (_dir, pathbuf) = temp_archive();

            add_file(&pathbuf, &file1, "file1").unwrap();

            let entries = list_archive(&pathbuf).unwrap();

            assert_eq!(entries.len(), 1);

            assert_eq!(entries[0].path, "file1");
            assert_eq!(entries[0].data_len, 11);
            assert_eq!(entries[0].kind, EntryKind::File);
        }

        #[test]
        fn multiple_entries() {
            let (_dir1, file1) = temp_file("file1".into(), b"hello world");
            let (_dir2, file2) = temp_file("file2".into(), b"this is sarf");
            let dir1 = tempdir().unwrap();

            let (_dir, pathbuf) = temp_archive();

            add_file(&pathbuf, &file1, "file1").unwrap();
            add_dir(&pathbuf, dir1.path(), "dir").unwrap();
            add_file(&pathbuf, &file2, "dir/file2").unwrap();

            let entries = list_archive(&pathbuf).unwrap();

            assert_eq!(entries.len(), 3);

            assert_eq!(entries[0].path, "file1");
            assert_eq!(entries[0].data_len, 11);
            assert_eq!(entries[0].kind, EntryKind::File);

            assert_eq!(entries[1].path, "dir/");
            assert_eq!(entries[1].data_len, 0);
            assert_eq!(entries[1].kind, EntryKind::Dir);

            assert_eq!(entries[2].path, "dir/file2");
            assert_eq!(entries[2].data_len, 12);
            assert_eq!(entries[2].kind, EntryKind::File);
        }

        #[test]
        fn rejects_bad_path() {
            let (_dir1, file1) = temp_file("file1".into(), b"hello world");
            let (_dir, pathbuf) = temp_archive();

            assert!(matches!(
                add_file(&pathbuf, &file1, "../file1"),
                Err(Error::BadPath(_))
            ));
        }
    }

    mod remove {
        use super::*;

        #[test]
        fn removes_single() {
            let (_dir1, file1) = temp_file("keep".into(), b"hello world");
            let (_dir2, file2) = temp_file("drop".into(), b"this is sarf");
            let (_dir, pathbuf) = temp_archive();

            add_file(&pathbuf, &file1, "keep").unwrap();
            add_file(&pathbuf, &file2, "drop").unwrap();
            remove_entry(&pathbuf, "drop").unwrap();

            let entries = list_archive(&pathbuf).unwrap();

            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].path, "keep");
        }

        #[test]
        fn removes_nested() {
            let (_dir1, file1) = temp_file("keep".into(), b"hello world");
            let (_dir2, file2) = temp_file("drop".into(), b"this is sarf");
            let dir1 = tempfile::tempdir().unwrap();

            let (_dir, pathbuf) = temp_archive();

            add_file(&pathbuf, &file1, "keep").unwrap();
            add_dir(&pathbuf, &dir1.path(), "drop").unwrap();
            add_file(&pathbuf, &file2, "drop/nested").unwrap();

            remove_entry(&pathbuf, "drop/").unwrap();

            let entries = list_archive(&pathbuf).unwrap();

            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].path, "keep");
        }

        #[test]
        fn missing_returns_not_found() {
            let (_dir, pathbuf) = temp_archive();

            assert!(matches!(
                remove_entry(&pathbuf, "not/there"),
                Err(Error::NotFound(_))
            ));
        }
    }

    mod extract {
        use super::*;

        #[test]
        fn round_trip() {
            let (_dir1, file1) = temp_file("file1".into(), b"hello world");
            let (_dir, pathbuf) = temp_archive();

            let mut temp_out = NamedTempFile::new().unwrap();

            add_file(&pathbuf, &file1, "file1").unwrap();
            extract_one(&pathbuf, "file1", temp_out.path()).unwrap();

            let mut temp_out_contents = Vec::new();
            temp_out.read_to_end(&mut temp_out_contents).unwrap();

            assert_eq!(temp_out_contents, b"hello world");
        }

        #[test]
        fn missing_returns_not_found() {
            let (_dir, pathbuf) = temp_archive();
            let temp_out = NamedTempFile::new().unwrap();

            assert!(matches!(
                extract_one(&pathbuf, "not/there", temp_out.path()),
                Err(Error::NotFound(_))
            ));
        }
    }
}
