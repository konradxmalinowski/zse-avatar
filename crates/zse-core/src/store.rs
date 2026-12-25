//! Writing files so that a power cut leaves either the old or the new version, never half of one.

use anyhow::{Context, Result};
use std::{fs, io::Write, path::Path};

pub fn write_atomic(p: &Path, data: &[u8]) -> Result<()> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d)?;
    }
    let tmp = p.with_extension("tmp");
    let mut f = fs::File::create(&tmp).with_context(|| tmp.display().to_string())?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, p).with_context(|| p.display().to_string())
}
