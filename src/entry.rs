use std::collections::HashMap;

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

pub type EntryIndex = HashMap<String, EntryKind>;
