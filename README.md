# sarf 📦

## What it is

A small custom archive format plus a CLI/library to create, inspect, add, remove, and extract entries.

`sarf` is inspired by an earlier C prototype and rethinks the tool from the ground up, including an improved archive format and a more robust design.

Earlier C prototype repository: https://github.com/billvog/sarf-c

## Quick usage

```bash
# build
cargo build

# show CLI help
cargo run --bin sarf -- --help

# run tests
cargo test
```

## Archive format

A `.sarf` archive is a linear binary stream:

1. File header
2. Zero or more entries
3. End marker

### File header

- `magic` (4 bytes): `SARF`
- `version` (1 byte): currently `0x01`

### Entry record

Each entry is encoded as:

- `kind` (1 byte): `1 = file`, `2 = dir`
- `path_len` (2 bytes, little-endian)
- `path` (`path_len` bytes, UTF-8)
- `mode` (4 bytes, little-endian)
- `mtime` (8 bytes, little-endian, unix seconds)
- `data_len` (8 bytes, little-endian)
- `data` (`data_len` bytes; file contents for file entries, empty for dir entries)

### End marker

- Single byte `0x00` in place of `kind` to mark end-of-archive.

### Path rules

- Stored paths are relative paths.
- Path separator is `/`.
- Absolute paths and parent traversal (`..`) are not valid.

This keeps the format simple and stream-friendly:

- no on-disk central directory/index yet
- an in-memory entry index can be built at runtime by scanning entries
