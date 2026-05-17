use std::{
    fs::File,
    io::{Read, Seek, Write},
    path::Path,
};

use crate::{
    entry::{EntryKind, EntryMeta},
    error::{Error, Result},
    format,
};

pub struct ArchiveReader<R: Read + Seek> {
    inner: R,
}

impl ArchiveReader<File> {
    pub fn open(path: &Path) -> Result<ArchiveReader<File>> {
        let file = File::open(path)?;
        Self::new(file)
    }
}

impl<R: Read + Seek> ArchiveReader<R> {
    pub fn new(mut inner: R) -> Result<Self> {
        let mut magic = [0u8; 4];
        inner.read_exact(&mut magic)?;

        if magic != *format::MAGIC {
            return Err(Error::BadMagic);
        }

        let mut buf = [0u8; 1];
        inner.read_exact(&mut buf)?;
        let version = buf[0];

        if version != format::VERSION {
            return Err(Error::BadVersion(version));
        }

        Ok(Self { inner })
    }

    pub fn next_entry(&mut self) -> Result<Option<EntryMeta>> {
        let kind_raw = self.read_u8()?;
        let kind = match kind_raw {
            format::KIND_FILE => EntryKind::File,
            format::KIND_DIR => EntryKind::Dir,
            format::KIND_END => return Ok(None),
            other => return Err(Error::InvalidKind(other)),
        };

        let path_len = self.read_u16()?;

        let mut path_buf = vec![0u8; path_len as usize];
        self.inner.read_exact(&mut path_buf)?;

        let path =
            String::from_utf8(path_buf).map_err(|_| Error::BadPath("invalid utf8".into()))?;

        let mode = self.read_u32()?;
        let mtime = self.read_i64()?;
        let data_len = self.read_u64()?;

        let meta = EntryMeta {
            kind,
            path,
            mode,
            mtime,
            data_len,
        };

        Ok(Some(meta))
    }

    /// Should be called after `ArchiveReader::next_entry` to read entry data.
    pub fn read_entry_data(&mut self, meta: &EntryMeta, sink: &mut impl Write) -> Result<()> {
        if meta.kind == EntryKind::Dir {
            return Ok(());
        }

        let mut limited = self.inner.by_ref().take(meta.data_len);
        std::io::copy(&mut limited, sink)?;

        Ok(())
    }

    /// Should be called after `ArchiveReader::next_entry` to skip entry data.
    pub fn skip_entry_data(&mut self, meta: &EntryMeta) -> Result<()> {
        if meta.kind == EntryKind::Dir {
            return Ok(());
        }

        self.inner
            .seek(std::io::SeekFrom::Current(meta.data_len as i64))?;

        Ok(())
    }

    // Helper read functions

    fn read_u8(&mut self) -> Result<u8> {
        let mut buf = [0u8; 1];
        self.inner.read_exact(&mut buf)?;
        Ok(buf[0])
    }

    fn read_u16(&mut self) -> Result<u16> {
        let mut buf = [0u8; 2];
        self.inner.read_exact(&mut buf)?;
        Ok(u16::from_le_bytes(buf))
    }

    fn read_u32(&mut self) -> Result<u32> {
        let mut buf = [0u8; 4];
        self.inner.read_exact(&mut buf)?;
        Ok(u32::from_le_bytes(buf))
    }

    fn read_u64(&mut self) -> Result<u64> {
        let mut buf = [0u8; 8];
        self.inner.read_exact(&mut buf)?;
        Ok(u64::from_le_bytes(buf))
    }

    fn read_i64(&mut self) -> Result<i64> {
        let mut buf = [0u8; 8];
        self.inner.read_exact(&mut buf)?;
        Ok(i64::from_le_bytes(buf))
    }
}

#[cfg(test)]
mod tests {
    use crate::writer::ArchiveWriter;
    use std::io::Cursor;

    use super::*;

    #[test]
    fn round_trip() {
        let mut buf: Vec<u8> = Vec::new();

        {
            let mut w = ArchiveWriter::new(&mut buf).unwrap();
            w.append_file("a.txt", b"hello", 0o644, 0).unwrap();
            w.append_dir("d/", 0o755, 0).unwrap();
            w.finish().unwrap();
        }

        let mut r = ArchiveReader::new(Cursor::new(&mut buf)).unwrap();

        let e1 = r.next_entry().unwrap().unwrap();
        assert_eq!(e1.path, "a.txt");
        assert_eq!(e1.kind, EntryKind::File);
        r.skip_entry_data(&e1).unwrap();

        let e2 = r.next_entry().unwrap().unwrap();
        assert_eq!(e2.path, "d/");
        assert_eq!(e2.kind, EntryKind::Dir);
        r.skip_entry_data(&e2).unwrap();

        assert!(r.next_entry().unwrap().is_none());
    }
}
