use std::fs::{self, OpenOptions};
use std::path::Path;

use crate::entry::EntryIndex;
use crate::error::Error;
use crate::error::Result;
use crate::ops::helpers::mode_mtime_from_metadata;
use crate::ops::index::{build_entry_index, index_insert_dir, index_insert_file};
use crate::validation::{normalize_dir_path, normalize_entry_path, normalize_file_path};
use crate::writer::ArchiveWriter;

pub struct ArchiveContext<'a> {
    writer: &'a mut ArchiveWriter<fs::File>,
    index: &'a mut EntryIndex,
    archive_realpath: &'a Path,
}

pub fn add_path(archive: &Path, src: &Path, stored_as: &str) -> Result<()> {
    let mut writer = ArchiveWriter::open(archive)?;
    let mut index = build_entry_index(archive)?;

    let archive_realpath = std::fs::canonicalize(archive)?;
    let stored_as = normalize_entry_path(stored_as)?;

    {
        let mut ctx = ArchiveContext {
            writer: &mut writer,
            index: &mut index,
            archive_realpath: &archive_realpath,
        };

        recursive_add_path(&mut ctx, src, &stored_as)?;
    }

    writer.finish()?;
    Ok(())
}
fn recursive_add_path(ctx: &mut ArchiveContext<'_>, current: &Path, stored_as: &str) -> Result<()> {
    let root_meta = std::fs::symlink_metadata(current)?;
    let root_ft = root_meta.file_type();

    if root_ft.is_dir() {
        add_dir(ctx, current, stored_as)?;

        for entry in std::fs::read_dir(current)? {
            let entry = entry?;
            let entry_path = entry.path();

            let entry_file_name = entry.file_name();
            let entry_file_name = entry_file_name
                .to_str()
                .ok_or(Error::BadPath("not utf-8".into()))?;

            let entry_stored_as = join_path(stored_as, entry_file_name);

            let meta = std::fs::symlink_metadata(&entry_path)?;
            let ft = meta.file_type();

            if ft.is_dir() {
                recursive_add_path(ctx, &entry_path, &entry_stored_as)?;
            } else if ft.is_file() {
                add_file(ctx, &entry_path, &entry_stored_as)?;
            } else if ft.is_symlink() {
                eprintln!("skipping symlink {}", entry_path.display());
            }
        }
    } else if root_ft.is_file() {
        add_file(ctx, current, stored_as)?;
    } else if root_ft.is_symlink() {
        eprintln!("skipping symlink {}", current.display());
    }

    Ok(())
}

fn join_path(parent: &str, child: &str) -> String {
    if parent.is_empty() {
        return String::from(child);
    }
    format!("{parent}/{child}")
}

pub fn add_file(ctx: &mut ArchiveContext<'_>, src: &Path, stored_as: &str) -> Result<()> {
    let entry_realpath = std::fs::canonicalize(src)?;
    if ctx.archive_realpath == entry_realpath {
        return Ok(());
    }

    let stored_as = normalize_file_path(stored_as)?;

    index_insert_file(ctx.index, &stored_as)?;

    let mut src_file = OpenOptions::new().read(true).open(src)?;
    let metadata = src_file.metadata()?;

    let (mode, mtime) = mode_mtime_from_metadata(&metadata)?;
    let size = metadata.len();

    ctx.writer
        .append_file_from_reader(&stored_as, mode, mtime, &mut src_file, size)?;

    Ok(())
}

pub fn add_dir(ctx: &mut ArchiveContext<'_>, src: &Path, stored_as: &str) -> Result<()> {
    let stored_as = normalize_dir_path(stored_as)?;

    index_insert_dir(ctx.index, &stored_as)?;

    let metadata = fs::metadata(src)?;
    let (mode, mtime) = mode_mtime_from_metadata(&metadata)?;

    ctx.writer.append_dir(&stored_as, mode, mtime)?;

    Ok(())
}

#[cfg(test)]
pub(super) fn with_archive_ctx<T>(
    archive: &Path,
    f: impl FnOnce(&mut ArchiveContext<'_>) -> Result<T>,
) -> Result<T> {
    let mut writer = ArchiveWriter::open(archive)?;
    let mut index = build_entry_index(archive)?;
    let archive_realpath = std::fs::canonicalize(archive)?;

    let out = {
        let mut ctx = ArchiveContext {
            writer: &mut writer,
            index: &mut index,
            archive_realpath: &archive_realpath,
        };
        f(&mut ctx)?
    };

    writer.finish()?;
    Ok(out)
}
