use std::fs::OpenOptions;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::entry::EntryMeta;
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
    let mut writer = ArchiveWriter::open_existing(archive)?;

    let src_file = OpenOptions::new().read(true).open(src)?;
    let metadata = src_file.metadata()?;

    let mode = metadata.permissions().mode();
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

pub fn add_dir(archive: &Path, stored_as: &str) -> Result<()> {
    let mut writer = ArchiveWriter::open_existing(archive)?;

    writer.append_dir(stored_as, 0o755, 0)?;
    writer.finish()?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{io::Write, path::PathBuf};
    use tempfile::TempDir;

    use crate::{Error, entry::EntryKind};

    use super::*;

    /// Helper that creates empty temp archive.
    fn tmp_archive() -> (TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("test.sarf");
        create_archive(&archive).unwrap();
        (dir, archive)
    }

    /// Helper that creates temp file and writes contents.
    fn tmp_file(name: PathBuf, contents: &[u8]) -> (TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path_buf = dir.path().join(name);
        let mut file = std::fs::File::create(&path_buf).unwrap();
        file.write_all(contents).unwrap();
        (dir, path_buf)
    }

    #[test]
    fn creates_empty_archive() {
        let (_dir, pathbuf) = tmp_archive();
        assert_eq!(list_archive(&pathbuf).unwrap().len(), 0);
    }

    #[test]
    fn adds_multiple_entries_to_archive() {
        let (_dir1, file1) = tmp_file("file1".into(), b"hello world");
        let (_dir2, file2) = tmp_file("file2".into(), b"this is sarf");

        let (_dir, pathbuf) = tmp_archive();

        add_file(&pathbuf, &file1, "file1").unwrap();
        add_dir(&pathbuf, "dir").unwrap();
        add_file(&pathbuf, &file2, "dir/file2").unwrap();

        let entries = list_archive(&pathbuf).unwrap();

        assert_eq!(entries.len(), 3);

        assert_eq!(entries[0].path, "file1");
        assert_eq!(entries[0].data_len, 11);
        assert_eq!(entries[0].kind, EntryKind::File);

        assert_eq!(entries[1].path, "dir");
        assert_eq!(entries[1].data_len, 0);
        assert_eq!(entries[1].kind, EntryKind::Dir);

        assert_eq!(entries[2].path, "dir/file2");
        assert_eq!(entries[2].data_len, 12);
        assert_eq!(entries[2].kind, EntryKind::File);
    }

    #[test]
    fn rejects_bad_path() {
        let (_dir1, file1) = tmp_file("file1".into(), b"hello world");
        let (_dir, pathbuf) = tmp_archive();

        assert!(matches!(
            add_file(&pathbuf, &file1, "../file1"),
            Err(Error::BadPath(_))
        ));
    }
}
