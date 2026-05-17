use std::fs::Metadata;
use std::os::unix::fs::PermissionsExt;

use crate::error::Result;

pub(super) fn mode_mtime_from_metadata(metadata: &Metadata) -> Result<(u32, i64)> {
    let mode = metadata.permissions().mode() & 0o7777;
    let mtime = metadata
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|x| x.as_secs() as i64)
        .unwrap_or(0);
    Ok((mode, mtime))
}
