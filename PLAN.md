# SARF — Simple ARchive Format

A learn-Rust project: build a tar-like CLI from scratch with a custom binary archive format. No compression, no external archive crates.

## Goals

- Learn Rust: ownership, error handling, modules, traits, I/O, binary parsing.
- Build a **library crate** (`sarf`) with primitive archive ops: create empty, add file, remove entry, list entries, extract entry.
- Build a **binary crate** (`sarf-cli`) that wraps the library with higher-level ergonomics: recursive folder add, multi-file ops, selection extract, optional output dir.

## Archive Format (custom)

Keep it dead simple. Stream of entries. No central directory (we'll scan linearly).

```
File layout:
  MAGIC      4 bytes   "SARF"
  VERSION    1 byte    0x01
  <entry>*             zero or more entries
  END_MARK   1 byte    0x00   (entry_kind == 0 means end)

Entry:
  kind        1  byte     1 = file, 2 = dir
  path_len    2  bytes    u16 little-endian
  path        N  bytes    UTF-8 relative path (no leading '/', use '/' separator)
  mode        4  bytes    u32 LE (unix permission bits; informational)
  mtime       8  bytes    i64 LE (unix seconds; 0 if unknown)
  data_len    8  bytes    u64 LE (0 for dirs)
  data        N  bytes    raw file bytes (absent for dirs)
```

Rules:
- Paths stored relative, forward-slash separated, no `..` allowed.
- Directories are explicit entries (data_len = 0). Lets you preserve empty dirs.
- "Remove" = rewrite the archive skipping target entry. Linear scan is fine for v1.

## Project Layout

Convert to a Cargo workspace OR use a single package with both lib + bin targets. Simpler for learning: **single package, lib + bin**.

```
sarf/
├── Cargo.toml
├── PLAN.md
└── src/
    ├── lib.rs            # library entry, pub re-exports
    ├── format.rs         # MAGIC, VERSION, kind constants
    ├── entry.rs          # Entry struct, EntryKind
    ├── error.rs          # Error enum + Result alias
    ├── reader.rs         # ArchiveReader: iterate entries, extract one
    ├── writer.rs         # ArchiveWriter: append entries
    ├── ops.rs            # high-level lib ops: create, list, add_file, remove, extract
    └── bin/
        └── sarf.rs       # CLI binary
```

In `Cargo.toml` add:
```toml
[lib]
name = "sarf"
path = "src/lib.rs"

[[bin]]
name = "sarf"
path = "src/bin/sarf.rs"
```

---

## Milestones

Each milestone = one sitting. Build, run, test before moving on. Don't skip ahead.

### M1 — Hello Rust + project skeleton
**Goal:** project compiles as lib + bin, both runnable.

- Add `[lib]` and `[[bin]]` to Cargo.toml as above.
- `lib.rs`: empty module decls + a `pub fn version() -> &'static str`.
- `src/bin/sarf.rs`: `fn main()` prints `sarf v{version}`.
- Run: `cargo run`, `cargo build`, `cargo test`.

**Learn:** crate vs module, `pub`, `mod`, lib/bin split.

### M2 — Error type
**Goal:** one error enum used everywhere.

- `error.rs`: `pub enum Error { Io(io::Error), BadMagic, BadVersion, BadPath(String), NotFound(String), Utf8, ... }`.
- Implement `From<io::Error>` so `?` works on I/O.
- `pub type Result<T> = std::result::Result<T, Error>;`.
- Implement `Display` and `std::error::Error` (or use `thiserror` later — for learning, hand-roll first).

**Learn:** enums, traits, `?` operator, `From`.

### M3 — Entry struct + format constants
**Goal:** model an entry in memory.

- `format.rs`: `pub const MAGIC: &[u8;4] = b"SARF"; pub const VERSION: u8 = 1; pub const KIND_END: u8 = 0; KIND_FILE = 1; KIND_DIR = 2;`
- `entry.rs`:
  ```
  pub enum EntryKind { File, Dir }
  pub struct EntryMeta { pub kind: EntryKind, pub path: String, pub mode: u32, pub mtime: i64, pub data_len: u64 }
  ```
- No serialization yet. Just types.

**Learn:** structs, enums with no data, visibility.

### M4 — Path validation
**Goal:** reject dangerous paths early.

- `fn validate_path(p: &str) -> Result<()>`: must be non-empty, no leading `/`, no `..` components, valid UTF-8 (already by type), no NUL bytes.
- Unit tests for good/bad paths.

**Learn:** slices, iterators (`.split('/')`, `.any(...)`), unit tests with `#[test]`.

### M5 — Writer: serialize one entry
**Goal:** write header + one file entry to disk and dump bytes with `xxd`.

- `writer.rs`: `pub struct ArchiveWriter<W: Write> { inner: W }`.
- `pub fn create(path: &Path) -> Result<ArchiveWriter<File>>`: open file, write MAGIC + VERSION.
- `pub fn append_file(&mut self, rel_path: &str, data: &[u8], mode: u32, mtime: i64) -> Result<()>`.
- `pub fn append_dir(&mut self, rel_path: &str, mode: u32, mtime: i64) -> Result<()>`.
- `pub fn finish(self) -> Result<()>`: write KIND_END byte.
- Use `u16::to_le_bytes()`, `u64::to_le_bytes()` etc. and `write_all`.

Manual test: build a tiny archive in `main`, then `xxd archive.sarf` and verify layout matches spec.

**Learn:** generics with trait bounds, `Write` trait, byte order, `Drop` (or explicit finish).

### M6 — Reader: iterate entries
**Goal:** read archive and print entries (no extract yet).

- `reader.rs`: `pub struct ArchiveReader<R: Read + Seek> { inner: R }`.
- `pub fn open(path: &Path) -> Result<ArchiveReader<File>>`: read+verify MAGIC, VERSION.
- `pub fn next_entry(&mut self) -> Result<Option<EntryMeta>>`: read kind byte; if END return Ok(None); else parse header.
- After reading header for a file, **seek past data** (`self.inner.seek(SeekFrom::Current(data_len as i64))`). Store position so caller can request data later.
- Better: expose `pub fn read_entry_data(&mut self, into: &mut impl Write) -> Result<()>` to be called immediately after `next_entry` for a file kind. Document the ordering constraint.

**Learn:** `Read`, `Seek`, `Option`, state machines via API contracts.

### M7 — Library ops layer
**Goal:** thin `ops.rs` API the CLI will call.

```
pub fn create_archive(archive: &Path) -> Result<()>
pub fn list_archive(archive: &Path) -> Result<Vec<EntryMeta>>
pub fn add_file(archive: &Path, src: &Path, stored_as: &str) -> Result<()>
pub fn remove_entry(archive: &Path, stored_as: &str) -> Result<()>     // rewrites archive
pub fn extract_one(archive: &Path, stored_as: &str, out: &Path) -> Result<()>
```

`add_file` strategy:
1. If archive missing → create with header.
2. If exists → open r+w, seek to the END marker position, overwrite it with the new entry + new END.

`remove_entry` strategy (v1 simple): read all entries, copy non-matching ones into a temp file, rename over original. Atomic-ish.

**Learn:** module boundaries, designing an API surface, temp files (`tempfile` crate optional).

### M8 — CLI argument parsing
**Goal:** parse subcommands.

Start hand-rolled (educational), then later swap to `clap` if you want.

Subcommands:
```
sarf create  <archive>
sarf list    <archive>
sarf add     <archive> <path>...                  # files or dirs (recursive)
sarf remove  <archive> <stored-path>...
sarf extract <archive> [--out <dir>] [<stored-path>...]
```

Hand-rolled: `std::env::args().collect::<Vec<_>>()`, match on `args[1]`, parse rest. Print usage on error. Exit codes: 0 ok, 1 user error, 2 I/O error.

**Learn:** `std::env`, pattern matching, exit codes, splitting CLI concerns from lib.

### M9 — CLI: recursive add
**Goal:** `sarf add` accepts dirs and walks them.

- Use `std::fs::read_dir` recursively (write your own walker — good practice).
- For each entry: compute `stored_as` = path relative to the CLI's `cwd` (or relative to a chosen base — pick one rule and document it).
- Skip symlinks for v1 (or follow — your call, document it). Skip the archive file itself if it lives in the walked tree.
- Call `lib::ops::add_file` / `add_dir` per entry.

**Learn:** recursion vs iteration, `fs::read_dir`, `Path` vs `PathBuf`, `metadata()`.

### M10 — CLI: extract with selection + --out
**Goal:** extract all or a subset, default out = cwd.

- If no paths given → extract all.
- If `--out` given → prefix every output with that dir. **Re-validate** each stored path (no `..`, no absolute) before writing — defense in depth against malicious archives ("zip slip").
- Create parent dirs as needed (`fs::create_dir_all`).
- Set file mode on unix (`std::os::unix::fs::PermissionsExt`).

**Learn:** cross-platform conditional compilation (`#[cfg(unix)]`), filesystem safety.

### M11 — Polish
- `cargo fmt`, `cargo clippy --all-targets -- -D warnings`.
- README with usage examples.
- Integration tests in `tests/`: round-trip create→add→list→extract, compare bytes.
- Optional: progress output, `--verbose` flag.

**Learn:** Rust tooling, integration vs unit tests.

---

## Stretch (after M11)

- gzip via `flate2`.
- `swap clap` in for arg parsing.
- Streaming extract (don't load file bodies into memory).
- Index footer for O(1) listing.
- Symlink support.
- Checksums per entry (CRC32 or xxhash).

---

## Working Tips

- After each milestone: `cargo build`, `cargo test`, commit.
- Read compiler errors fully — Rust errors are unusually good teachers.
- Reach for `Vec<u8>` and `&[u8]` before `String` for binary data.
- Don't fight the borrow checker — restructure ownership instead.
- When stuck on lifetimes, try cloning first, optimize later.
