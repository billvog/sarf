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
