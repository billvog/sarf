#[derive(PartialEq, Debug)]
pub enum EntryKind {
    File,
    Dir,
}

#[derive(Debug)]
pub struct EntryMeta {
    pub kind: EntryKind,
    pub path: String,
    pub mode: u32,
    pub mtime: i64,
    pub data_len: u64,
}
