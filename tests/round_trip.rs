use std::io::Cursor;

use sarf::entry::EntryKind;
use sarf::reader::ArchiveReader;
use sarf::writer::ArchiveWriter;

#[test]
fn writer_reader_round_trip_with_file_and_dir() {
    let mut archive_bytes = Vec::new();

    {
        let mut writer = ArchiveWriter::new(&mut archive_bytes).unwrap();
        writer.append_file("a.txt", 0o644, 0, b"hello").unwrap();
        writer.append_dir("d/", 0o755, 0).unwrap();
        writer.finish().unwrap();
    }

    let mut reader = ArchiveReader::new(Cursor::new(archive_bytes)).unwrap();

    let e1 = reader.next_entry().unwrap().unwrap();
    assert_eq!(e1.path, "a.txt");
    assert_eq!(e1.kind, EntryKind::File);

    let mut out = Vec::new();
    reader.read_entry_data(&e1, &mut out).unwrap();
    assert_eq!(out, b"hello");

    let e2 = reader.next_entry().unwrap().unwrap();
    assert_eq!(e2.path, "d/");
    assert_eq!(e2.kind, EntryKind::Dir);
    reader.skip_entry_data(&e2).unwrap();

    assert!(reader.next_entry().unwrap().is_none());
}

#[test]
fn streaming_writer_reader_round_trip() {
    let src = b"hello from reader";
    let mut src_reader = Cursor::new(src.as_slice());
    let mut archive_bytes = Vec::new();

    {
        let mut writer = ArchiveWriter::new(&mut archive_bytes).unwrap();
        writer
            .append_file_from_reader("a.txt", 0o644, 123, &mut src_reader, src.len() as u64)
            .unwrap();
        writer.finish().unwrap();
    }

    let mut reader = ArchiveReader::new(Cursor::new(archive_bytes)).unwrap();
    let meta = reader.next_entry().unwrap().unwrap();
    assert_eq!(meta.path, "a.txt");
    assert_eq!(meta.kind, EntryKind::File);
    assert_eq!(meta.data_len, src.len() as u64);

    let mut out = Vec::new();
    reader.read_entry_data(&meta, &mut out).unwrap();
    assert_eq!(out, src);

    assert!(reader.next_entry().unwrap().is_none());
}
