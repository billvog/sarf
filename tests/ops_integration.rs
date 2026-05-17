use std::io::{Read, Write};
use std::path::PathBuf;

use sarf::{Error, add_path, create_archive, extract_one, list_archive, remove_entry};
use tempfile::{NamedTempFile, TempDir, tempdir};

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

#[test]
fn create_empty_archive_lists_no_entries() {
    let (_dir, archive) = temp_archive();
    assert_eq!(list_archive(&archive).unwrap().len(), 0);
}

#[test]
fn extract_round_trip() {
    let (_src_dir, src_file) = temp_file("file1".into(), b"hello world");
    let (_archive_dir, archive) = temp_archive();
    let mut out = NamedTempFile::new().unwrap();

    add_path(&archive, &src_file, "file1").unwrap();
    extract_one(&archive, "file1", out.path()).unwrap();

    let mut out_contents = Vec::new();
    out.read_to_end(&mut out_contents).unwrap();
    assert_eq!(out_contents, b"hello world");
}

#[test]
fn remove_single_entry() {
    let (_keep_dir, keep_file) = temp_file("keep".into(), b"hello world");
    let (_drop_dir, drop_file) = temp_file("drop".into(), b"this is sarf");
    let (_archive_dir, archive) = temp_archive();

    add_path(&archive, &keep_file, "keep").unwrap();
    add_path(&archive, &drop_file, "drop").unwrap();

    remove_entry(&archive, "drop").unwrap();

    let entries = list_archive(&archive).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, "keep");
}

#[test]
fn remove_nested_dir_removes_children() {
    let (_keep_dir, keep_file) = temp_file("keep".into(), b"hello world");
    let drop_dir = tempdir().unwrap();
    let nested = drop_dir.path().join("nested");
    std::fs::write(&nested, b"this is sarf").unwrap();
    let (_archive_dir, archive) = temp_archive();

    add_path(&archive, &keep_file, "keep").unwrap();
    add_path(&archive, drop_dir.path(), "drop").unwrap();

    remove_entry(&archive, "drop/").unwrap();

    let entries = list_archive(&archive).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, "keep");
}

#[test]
fn remove_missing_returns_not_found() {
    let (_dir, archive) = temp_archive();

    assert!(matches!(
        remove_entry(&archive, "not/there"),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn extract_missing_returns_not_found() {
    let (_dir, archive) = temp_archive();
    let out = NamedTempFile::new().unwrap();

    assert!(matches!(
        extract_one(&archive, "not/there", out.path()),
        Err(Error::NotFound(_))
    ));
}
