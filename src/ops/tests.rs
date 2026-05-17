use std::io::Read;
use std::io::Write;
use std::path::PathBuf;

use tempfile::{NamedTempFile, TempDir, tempdir};

use crate::entry::{EntryIndex, EntryKind};
use crate::error::Error;

use super::add::{add_dir, add_file, with_archive_ctx};
use super::index::{
    build_entry_index, index_has_dir, index_has_file, index_insert_dir, index_insert_file,
};
use super::{create_archive, extract_one, list_archive, remove_entry};

fn temp_archive() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("test.sarf");
    create_archive(&archive).unwrap();
    (dir, archive)
}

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
    use super::*;

    #[test]
    fn single_file() {
        let (_dir1, file1) = temp_file("file1".into(), b"hello world");
        let (_dir, pathbuf) = temp_archive();

        with_archive_ctx(&pathbuf, |ctx| add_file(ctx, &file1, "file1")).unwrap();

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

        with_archive_ctx(&pathbuf, |ctx| {
            add_file(ctx, &file1, "file1")?;
            add_dir(ctx, dir1.path(), "dir")?;
            add_file(ctx, &file2, "dir/file2")
        })
        .unwrap();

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
            with_archive_ctx(&pathbuf, |ctx| add_file(ctx, &file1, "../file1")),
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

        with_archive_ctx(&pathbuf, |ctx| {
            add_file(ctx, &file1, "keep")?;
            add_file(ctx, &file2, "drop")
        })
        .unwrap();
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

        with_archive_ctx(&pathbuf, |ctx| {
            add_file(ctx, &file1, "keep")?;
            add_dir(ctx, dir1.path(), "drop")?;
            add_file(ctx, &file2, "drop/nested")
        })
        .unwrap();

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

        with_archive_ctx(&pathbuf, |ctx| add_file(ctx, &file1, "file1")).unwrap();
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

mod index {
    use super::*;

    #[test]
    fn has_dir_matches_dir_kind_only() {
        let mut index = EntryIndex::new();
        index.insert("test/".into(), EntryKind::Dir);
        index.insert("test-file".into(), EntryKind::File);

        assert!(index_has_dir(&index, "test/").unwrap());
        assert!(matches!(
            index_has_dir(&index, "test-file"),
            Err(Error::BadPath(_))
        ));
        assert!(matches!(
            index_has_dir(&index, "test"),
            Err(Error::BadPath(_))
        ));
    }

    #[test]
    fn has_file_matches_file_kind_only() {
        let mut index = EntryIndex::new();
        index.insert("test/".into(), EntryKind::Dir);
        index.insert("test-file".into(), EntryKind::File);

        assert!(index_has_file(&index, "test-file").unwrap());
        assert!(!index_has_file(&index, "test").unwrap());
        assert!(matches!(
            index_has_file(&index, "test/"),
            Err(Error::BadPath(_))
        ));
    }

    #[test]
    fn insert_rejects_duplicates_with_normalized_inputs() {
        let mut index = EntryIndex::new();

        index_insert_dir(&mut index, "dir/").unwrap();
        assert!(matches!(
            index_insert_dir(&mut index, "dir/"),
            Err(Error::DuplicateEntry(_))
        ));

        index_insert_file(&mut index, "file").unwrap();
        assert!(matches!(
            index_insert_file(&mut index, "file"),
            Err(Error::DuplicateEntry(_))
        ));
    }

    #[test]
    fn build_index_preserves_entry_kinds() {
        let (_dir1, file1) = temp_file("file1".into(), b"hello world");
        let dir1 = tempfile::tempdir().unwrap();
        let (_dir, pathbuf) = temp_archive();

        with_archive_ctx(&pathbuf, |ctx| {
            add_dir(ctx, dir1.path(), "dir")?;
            add_file(ctx, &file1, "dir/file1")
        })
        .unwrap();

        let index = build_entry_index(&pathbuf).unwrap();

        assert_eq!(index.get("dir/"), Some(&EntryKind::Dir));
        assert_eq!(index.get("dir/file1"), Some(&EntryKind::File));
        assert!(index_has_dir(&index, "dir/").unwrap());
        assert!(index_has_file(&index, "dir/file1").unwrap());
    }

    #[test]
    fn insert_rejects_bad_paths() {
        let mut index = EntryIndex::new();

        assert!(matches!(
            index_insert_dir(&mut index, "dir"),
            Err(Error::BadPath(_))
        ));
        assert!(matches!(
            index_insert_file(&mut index, "file/"),
            Err(Error::BadPath(_))
        ));
    }
}
