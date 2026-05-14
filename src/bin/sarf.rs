use std::path::Path;

use sarf::writer::ArchiveWriter;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut w = ArchiveWriter::create(Path::new("/tmp/test.sarf"))?;
    w.append_file("hello.txt", b"hello, world!\n", 0o644, 0)?;
    w.append_dir("subdir", 0o755, 0)?;
    w.finish()?;
    Ok(())
}
