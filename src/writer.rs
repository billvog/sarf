use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::path::Path;

use crate::error::{Error, Result};
use crate::validation::{validate_dir_path, validate_file_path};
use crate::{EntryKind, EntryMeta, format};

pub struct ArchiveWriter<W: Write> {
    inner: W,
}

impl ArchiveWriter<File> {
    /// Creates archive in disk
    pub fn create(path: &Path) -> Result<Self> {
        let file = File::create(path)?;
        Self::new(file)
    }

    /// Opens existing archive from disk
    pub fn open_existing(path: &Path) -> Result<Self> {
        let mut file = OpenOptions::new().read(true).write(true).open(path)?;
        file.seek(std::io::SeekFrom::End(-1))?;

        Self::from_existing(file)
    }

    /// Opens archives, and handles creation if doesn't exist in disk
    pub fn open(path: &Path) -> Result<Self> {
        if path.exists() {
            Self::open_existing(path)
        } else {
            Self::create(path)
        }
    }
}

impl<W: Write> ArchiveWriter<W> {
    pub fn new(mut inner: W) -> Result<Self> {
        inner.write_all(format::MAGIC)?;
        inner.write_all(&[format::VERSION])?;

        Ok(Self { inner })
    }

    pub fn from_existing(inner: W) -> Result<Self> {
        Ok(Self { inner })
    }

    fn append_meta(&mut self, meta: &EntryMeta) -> Result<()> {
        match meta.kind {
            EntryKind::File => validate_file_path(&meta.path)?,
            EntryKind::Dir => validate_dir_path(&meta.path)?,
        }

        let path_len: u16 = meta
            .path
            .len()
            .try_into()
            .map_err(|_| Error::BadPath(format!("too long: {}", meta.path)))?;

        let meta_kind = if meta.kind == EntryKind::File {
            format::KIND_FILE
        } else {
            format::KIND_DIR
        };

        self.inner.write_all(&[meta_kind])?;
        self.inner.write_all(&path_len.to_le_bytes())?;
        self.inner.write_all(meta.path.as_bytes())?;
        self.inner.write_all(&meta.mode.to_le_bytes())?;
        self.inner.write_all(&meta.mtime.to_le_bytes())?;
        self.inner.write_all(&meta.data_len.to_le_bytes())?;

        Ok(())
    }

    pub fn append_file(&mut self, path: &str, mode: u32, mtime: i64, data: &[u8]) -> Result<()> {
        let data_len: u64 = data
            .len()
            .try_into()
            .map_err(|_| Error::BadFile("too long".into()))?;

        let meta = EntryMeta {
            data_len,
            kind: EntryKind::File,
            mode,
            mtime,
            path: path.into(),
        };

        self.append_meta(&meta)?;
        self.inner.write_all(data)?;

        Ok(())
    }

    pub fn append_file_from_reader<R: Read>(
        &mut self,
        path: &str,
        mode: u32,
        mtime: i64,
        reader: &mut R,
        data_len: u64,
    ) -> Result<()> {
        let meta = EntryMeta {
            data_len,
            kind: EntryKind::File,
            mode,
            mtime,
            path: path.into(),
        };

        self.append_meta(&meta)?;
        let bytes_copied = std::io::copy(reader, &mut self.inner)?;

        if bytes_copied != data_len {
            return Err(Error::BadFile(format!(
                "size changed during copy: expected {data_len} bytes, copied {bytes_copied}"
            )));
        }

        Ok(())
    }

    pub fn append_dir(&mut self, path: &str, mode: u32, mtime: i64) -> Result<()> {
        let meta = EntryMeta {
            data_len: 0u64,
            kind: EntryKind::Dir,
            mode,
            mtime,
            path: path.into(),
        };

        self.append_meta(&meta)?;

        Ok(())
    }

    pub fn finish(mut self) -> Result<()> {
        self.inner.write_all(&[format::KIND_END])?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn append_file_from_reader_errors_on_len_mismatch() {
        let src = b"short";
        let mut src_reader = Cursor::new(src.as_slice());
        let mut archive_bytes = Vec::new();

        let mut writer = ArchiveWriter::new(&mut archive_bytes).unwrap();
        let err = writer
            .append_file_from_reader("a.txt", 0o644, 0, &mut src_reader, (src.len() as u64) + 3)
            .unwrap_err();

        match err {
            Error::BadFile(msg) => assert!(msg.contains("expected") && msg.contains("copied")),
            other => panic!("expected BadFile, got: {other:?}"),
        }
    }
}
