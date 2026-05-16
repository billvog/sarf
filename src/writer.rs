use std::fs::{File, OpenOptions};
use std::io::{Seek, Write};
use std::path::Path;

use crate::error::{Error, Result};
use crate::format::*;
use crate::validation::validate_path;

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
        inner.write_all(MAGIC)?;
        inner.write_all(&[VERSION])?;

        Ok(Self { inner })
    }

    pub fn from_existing(inner: W) -> Result<Self> {
        Ok(Self { inner })
    }

    pub fn append_file(
        &mut self,
        rel_path: &str,
        data: &[u8],
        mode: u32,
        mtime: i64,
    ) -> Result<()> {
        validate_path(rel_path)?;

        let rel_path_len: u16 = rel_path
            .len()
            .try_into()
            .map_err(|_| Error::BadPath(format!("too long: {rel_path}")))?;

        let data_len: u64 = data
            .len()
            .try_into()
            .map_err(|_| Error::BadFile("too long".into()))?;

        self.inner.write_all(&[KIND_FILE])?;
        self.inner.write_all(&rel_path_len.to_le_bytes())?;
        self.inner.write_all(rel_path.as_bytes())?;
        self.inner.write_all(&mode.to_le_bytes())?;
        self.inner.write_all(&mtime.to_le_bytes())?;
        self.inner.write_all(&data_len.to_le_bytes())?;
        self.inner.write_all(data)?;

        Ok(())
    }

    pub fn append_dir(&mut self, rel_path: &str, mode: u32, mtime: i64) -> Result<()> {
        validate_path(rel_path)?;

        // ensure suffix '/' on dirs
        let rel_path = if rel_path.ends_with("/") {
            rel_path
        } else {
            &format!("{}/", rel_path)
        };

        let rel_path_len: u16 = rel_path
            .len()
            .try_into()
            .map_err(|_| Error::BadPath(format!("too long: {rel_path}")))?;

        self.inner.write_all(&[KIND_DIR])?;
        self.inner.write_all(&rel_path_len.to_le_bytes())?;
        self.inner.write_all(rel_path.as_bytes())?;
        self.inner.write_all(&mode.to_le_bytes())?;
        self.inner.write_all(&mtime.to_le_bytes())?;
        self.inner.write_all(&0u64.to_le_bytes())?; // data len

        Ok(())
    }

    pub fn finish(mut self) -> Result<()> {
        self.inner.write_all(&[KIND_END])?;

        Ok(())
    }
}
