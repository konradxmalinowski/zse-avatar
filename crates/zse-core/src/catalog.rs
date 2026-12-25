//! Models and runtimes that are downloaded separately from the application.
//!
//! An item is installed in `models/<id>/` and counts as installed only when `installed.json` is there, which is
//! written last. Every file is checked against a SHA-256 that ships with the application.

use crate::{
    download::{self, Progress},
    hw::disk_free_mb,
    store::write_atomic,
};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Runtime,
    Llm,
    Asr,
    Vad,
    Voice,
    Face,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteFile {
    /// Tried in order; all serve the same bytes.
    pub urls: Vec<String>,
    pub sha256: String,
    pub size: u64,
    /// Name inside the item's folder. Absent for archives.
    #[serde(default)]
    pub path: Option<String>,
    /// zip, tar.gz or tar.bz2
    #[serde(default)]
    pub unpack: Option<String>,
    #[serde(default)]
    pub strip: usize,
    /// Only these members of the archive (after `strip`).
    #[serde(default)]
    pub keep: Option<Vec<String>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub description: String,
    pub license: String,
    pub source: String,
    pub version: String,
    pub disk_mb: u64,
    /// Without it there is no conversation.
    pub required: bool,
    #[serde(default)]
    pub platform: Option<String>,
    pub files: Vec<RemoteFile>,
}

impl Item {
    pub fn download_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

#[derive(Deserialize)]
struct File {
    format: u32,
    items: Vec<Item>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Installed {
    id: String,
    version: String,
    sha256: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ItemStatus {
    #[serde(flatten)]
    pub item: Item,
    pub installed: bool,
    /// An older version is installed.
    pub outdated: bool,
    pub bytes_on_disk: u64,
    /// Bytes of an interrupted download that will be continued.
    pub partial_bytes: u64,
    pub download_bytes: u64,
}

#[derive(Clone)]
pub struct Catalog {
    pub items: Vec<Item>,
    dir: PathBuf,
}

fn dir_size(p: &Path) -> u64 {
    fs::read_dir(p)
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| match e.file_type() {
                    Ok(t) if t.is_dir() => dir_size(&e.path()),
                    Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
                    _ => 0,
                })
                .sum()
        })
        .unwrap_or(0)
}

impl Catalog {
    pub fn load(file: &Path, models: &Path) -> Result<Self> {
        let f: File = serde_json::from_slice(&fs::read(file).context("brak katalogu modeli")?)?;
        ensure!(f.format == 1, "nieznany format katalogu modeli");
        let os = std::env::consts::OS;
        Ok(Self { items: f.items.into_iter().filter(|i| i.platform.as_deref().is_none_or(|p| p == os)).collect(), dir: models.into() })
    }

    pub fn get(&self, id: &str) -> Result<&Item> {
        self.items.iter().find(|i| i.id == id).with_context(|| format!("nieznany model {id}"))
    }

    pub fn path(&self, id: &str) -> PathBuf {
        self.dir.join(id)
    }

    fn record(&self, id: &str) -> Option<Installed> {
        serde_json::from_slice(&fs::read(self.path(id).join("installed.json")).ok()?).ok()
    }

    pub fn installed(&self, id: &str) -> bool {
        self.record(id).is_some()
    }

    fn partial(&self, i: &Item) -> u64 {
        i.files.iter().map(|f| fs::metadata(self.part(f)).map_or(0, |m| m.len())).sum()
    }

    /// Partial downloads are named after their checksum, so a changed catalogue never continues a different file.
    fn part(&self, f: &RemoteFile) -> PathBuf {
        self.dir.join("downloads").join(format!("{}.part", &f.sha256[..16]))
    }

    pub fn status(&self) -> Vec<ItemStatus> {
        self.items
            .iter()
            .map(|i| {
                let r = self.record(&i.id);
                ItemStatus {
                    installed: r.is_some(),
                    outdated: r.is_some_and(|r| !r.sha256.iter().eq(i.files.iter().map(|f| &f.sha256))),
                    bytes_on_disk: dir_size(&self.path(&i.id)),
                    partial_bytes: self.partial(i),
                    download_bytes: i.download_bytes(),
                    item: i.clone(),
                }
            })
            .collect()
    }

    /// Room that installing needs: what is still to download, plus the unpacked result.
    pub fn room_mb(&self, id: &str) -> Result<u64> {
        let i = self.get(id)?;
        let left = i.download_bytes().saturating_sub(self.partial(i)) >> 20;
        let archive = i.files.iter().any(|f| f.unpack.is_some());
        Ok(left + if archive { i.disk_mb } else { 0 } + 200)
    }

    pub fn install(&self, id: &str, cancel: &AtomicBool, progress: &mut dyn FnMut(Progress)) -> Result<()> {
        let item = self.get(id)?;
        if self.record(id).is_some_and(|r| r.sha256.iter().eq(item.files.iter().map(|f| &f.sha256))) {
            return Ok(());
        }
        fs::create_dir_all(self.dir.join("downloads"))?;
        if let Some(free) = disk_free_mb(&self.dir) {
            let need = self.room_mb(id)?;
            ensure!(free >= need, "Za mało miejsca na dysku: potrzeba {need} MB, wolne jest {free} MB.");
        }
        let staging = self.dir.join(format!("{id}.new"));
        let _ = fs::remove_dir_all(&staging);
        fs::create_dir_all(&staging)?;
        let total = item.download_bytes();
        let mut before = 0;
        for f in &item.files {
            let part = self.part(f);
            let have = fs::metadata(&part).map_or(0, |m| m.len());
            progress(Progress { done: (before + have).min(total), total, speed: 0, phase: "connect" });
            download::fetch(&f.urls, &f.sha256, &part, cancel, &mut |p| progress(Progress { done: (before + p.done).min(total), total, ..p }))?;
            before += f.size;
            progress(Progress { done: before.min(total), total, speed: 0, phase: "unpack" });
            match &f.unpack {
                Some(kind) => {
                    unpack(&part, kind, f.strip, f.keep.as_deref(), &staging)?;
                    fs::remove_file(&part)?;
                }
                None => fs::rename(&part, staging.join(f.path.as_deref().context("catalogue entry without path")?))?,
            }
        }
        let rec = Installed { id: id.into(), version: item.version.clone(), sha256: item.files.iter().map(|f| f.sha256.clone()).collect() };
        write_atomic(&staging.join("installed.json"), &serde_json::to_vec_pretty(&rec)?)?;
        // Swap folders; an older version stays until the new one is in place.
        let (target, old) = (self.path(id), self.dir.join(format!("{id}.old")));
        let _ = fs::remove_dir_all(&old);
        if target.exists() {
            fs::rename(&target, &old).context("nie można zastąpić poprzedniej wersji, model jest w użyciu")?;
        }
        if let Err(e) = fs::rename(&staging, &target) {
            let _ = fs::rename(&old, &target);
            return Err(e.into());
        }
        let _ = fs::remove_dir_all(&old);
        Ok(())
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        let i = self.get(id)?;
        for f in &i.files {
            let _ = fs::remove_file(self.part(f));
        }
        let p = self.path(id);
        if p.exists() {
            // Without the record the item is gone even if a file is still locked.
            let _ = fs::remove_file(p.join("installed.json"));
            fs::remove_dir_all(&p).with_context(|| format!("nie można usunąć {}", i.name))?;
        }
        Ok(())
    }

    /// Remove leftovers of interrupted installations.
    pub fn clean(&self) {
        for e in fs::read_dir(&self.dir).into_iter().flatten().filter_map(|e| e.ok()) {
            let n = e.file_name().to_string_lossy().to_string();
            if n.ends_with(".new") || n.ends_with(".old") {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }
}

/// Unpack below `dest`. Members that point outside are refused.
fn unpack(archive: &Path, kind: &str, strip: usize, keep: Option<&[String]>, dest: &Path) -> Result<()> {
    use std::path::Component;
    let place = |p: &Path| -> Result<Option<PathBuf>> {
        ensure!(p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)), "niebezpieczna ścieżka w archiwum: {}", p.display());
        let rel: PathBuf = p.components().filter(|c| matches!(c, Component::Normal(_))).skip(strip).collect();
        let wanted = keep.is_none_or(|k| k.iter().any(|x| Path::new(x) == rel));
        Ok((!rel.as_os_str().is_empty() && wanted).then(|| dest.join(rel)))
    };
    let f = std::io::BufReader::new(fs::File::open(archive)?);
    if kind == "zip" {
        let mut z = zip::ZipArchive::new(f)?;
        for i in 0..z.len() {
            let mut m = z.by_index(i)?;
            let Some(to) = place(Path::new(&m.name()?.replace('\\', "/")))? else { continue };
            if m.is_dir() {
                fs::create_dir_all(to)?;
            } else {
                fs::create_dir_all(to.parent().unwrap())?;
                std::io::copy(&mut m, &mut fs::File::create(to)?)?;
            }
        }
        return Ok(());
    }
    let r: Box<dyn std::io::Read> = match kind {
        "tar.gz" => Box::new(flate2::read::GzDecoder::new(f)),
        "tar.bz2" => Box::new(bzip2::read::BzDecoder::new(f)),
        _ => bail!("nieznany rodzaj archiwum {kind}"),
    };
    for e in tar::Archive::new(r).entries()? {
        let mut e = e?;
        let Some(to) = place(&e.path()?)? else { continue };
        let t = e.header().entry_type();
        if t.is_dir() {
            fs::create_dir_all(to)?;
            continue;
        }
        fs::create_dir_all(to.parent().unwrap())?;
        if t.is_symlink() {
            let l = e.link_name()?.context("pusty odnośnik")?.into_owned();
            ensure!(l.components().count() == 1 && matches!(l.components().next(), Some(Component::Normal(_))), "niebezpieczny odnośnik w archiwum");
            #[cfg(unix)]
            std::os::unix::fs::symlink(l, to)?;
        } else if t.is_file() {
            let mut out = fs::File::create(&to)?;
            std::io::copy(&mut e, &mut out)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&to, fs::Permissions::from_mode(e.header().mode()? & 0o755))?;
            }
        }
    }
    Ok(())
}
