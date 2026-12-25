//! Updates from GitHub Releases, with a way back.
//!
//! A new installer is downloaded next to the running version, checked against `SHA256SUMS` of the release and only
//! then started. Before that the installer of the current version is stored as well, so the previous version can be
//! put back without the internet. Settings, knowledge and models live outside the program folder and are not touched.

use crate::{
    download::{self, agent, Progress},
    logs,
    store::write_atomic,
};
use anyhow::{bail, ensure, Context, Result};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

pub const REPO: &str = "konradxmalinowski/zse-avatar";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Package {
    /// Windows installer, per user, no administrator rights.
    Nsis,
    AppImage,
    Deb,
    /// Started from a build folder: nothing to replace.
    None,
}

impl Package {
    pub fn current() -> Self {
        if cfg!(debug_assertions) {
            Package::None
        } else if cfg!(windows) {
            Package::Nsis
        } else if std::env::var_os("APPIMAGE").is_some() {
            Package::AppImage
        } else if std::env::current_exe().is_ok_and(|p| p.starts_with("/usr")) {
            Package::Deb
        } else {
            Package::None
        }
    }
    fn suffix(self) -> Option<&'static str> {
        match self {
            Package::Nsis => Some("-setup.exe"),
            Package::AppImage => Some(".AppImage"),
            Package::Deb => Some(".deb"),
            Package::None => None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub date: String,
    pub newer: bool,
    /// Has a file for this kind of installation.
    pub installable: bool,
    pub bytes: u64,
    #[serde(skip)]
    file: Option<(String, String)>,
    #[serde(skip)]
    sums: Option<String>,
}

/// Written before an installer starts, read at the next start.
#[derive(Debug, Serialize, Deserialize)]
struct Attempt {
    from: String,
    to: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "result")]
pub enum Outcome {
    Updated {
        from: String,
        to: String,
    },
    /// The installer ran but this is still the old version.
    Failed {
        from: String,
        to: String,
    },
}

pub struct Updater {
    dir: PathBuf,
    pub current: Version,
    pub package: Package,
    api: String,
}

fn get(url: &str) -> Result<String> {
    match agent(url).get(url).set("Accept", "application/vnd.github+json").call() {
        Ok(r) => Ok(r.into_string()?),
        Err(ureq::Error::Status(403 | 429, _)) => bail!("GitHub chwilowo ogranicza liczbę zapytań. Spróbuj za godzinę."),
        Err(ureq::Error::Status(c, _)) => bail!("GitHub odpowiedział kodem {c}."),
        Err(_) => bail!("Brak połączenia z internetem."),
    }
}

impl Updater {
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.into(),
            current: Version::parse(env!("CARGO_PKG_VERSION")).expect("version"),
            package: Package::current(),
            api: format!("https://api.github.com/repos/{REPO}/releases?per_page=30"),
        }
    }

    #[doc(hidden)]
    pub fn for_tests(dir: &Path, current: &str, package: Package, api: String) -> Self {
        Self { dir: dir.into(), current: Version::parse(current).unwrap(), package, api }
    }

    /// Stable releases of the application, newest first. Releases that only carry models are skipped.
    pub fn releases(&self) -> Result<Vec<Release>> {
        #[derive(Deserialize)]
        struct Asset {
            name: String,
            size: u64,
            browser_download_url: String,
        }
        #[derive(Deserialize)]
        struct Raw {
            tag_name: String,
            draft: bool,
            prerelease: bool,
            body: Option<String>,
            published_at: Option<String>,
            assets: Vec<Asset>,
        }
        let raw: Vec<Raw> = serde_json::from_str(&get(&self.api)?).context("nieczytelna odpowiedź GitHuba")?;
        let mut out: Vec<(Version, Release)> = raw
            .into_iter()
            .filter(|r| !r.draft && !r.prerelease)
            .filter_map(|r| {
                let v = Version::parse(r.tag_name.strip_prefix('v')?).ok()?;
                let file = self.package.suffix().and_then(|s| r.assets.iter().find(|a| a.name.ends_with(s)));
                let sums = r.assets.iter().find(|a| a.name == "SHA256SUMS").map(|a| a.browser_download_url.clone());
                Some((
                    v.clone(),
                    Release {
                        newer: v > self.current,
                        version: v.to_string(),
                        notes: r.body.unwrap_or_default(),
                        date: r.published_at.unwrap_or_default().chars().take(10).collect(),
                        installable: file.is_some() && sums.is_some(),
                        bytes: file.map_or(0, |a| a.size),
                        file: file.map(|a| (a.name.clone(), a.browser_download_url.clone())),
                        sums,
                    },
                ))
            })
            .collect();
        out.sort_by(|a, b| b.0.cmp(&a.0));
        Ok(out.into_iter().map(|x| x.1).collect())
    }

    fn stored(&self, version: &str) -> Option<PathBuf> {
        let s = self.package.suffix()?;
        fs::read_dir(self.dir.join(version)).ok()?.filter_map(|e| e.ok()).map(|e| e.path()).find(|p| p.to_string_lossy().ends_with(s))
    }

    /// Versions that can be installed without the internet.
    pub fn local_versions(&self) -> Vec<String> {
        let mut v: Vec<Version> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .filter_map(|e| Version::parse(&e.file_name().to_string_lossy()).ok())
            .filter(|v| *v != self.current && self.stored(&v.to_string()).is_some())
            .collect();
        v.sort();
        v.reverse();
        v.iter().map(|v| v.to_string()).collect()
    }

    /// Download the installer of a release and check it. Nothing on the computer changes yet.
    pub fn download(&self, r: &Release, cancel: &AtomicBool, progress: &mut dyn FnMut(Progress)) -> Result<PathBuf> {
        let (name, url) = r.file.as_ref().context("To wydanie nie ma pliku dla tego systemu.")?;
        let sums = get(r.sums.as_ref().context("To wydanie nie ma sum kontrolnych.")?)?;
        let sha = sums
            .lines()
            .find_map(|l| {
                let (h, n) = l.split_once(char::is_whitespace)?;
                (n.trim().trim_start_matches('*') == name).then(|| h.to_lowercase())
            })
            .filter(|h| h.len() == 64)
            .context("Brak sumy kontrolnej instalatora.")?;
        ensure!(!name.contains(['/', '\\']), "niepoprawna nazwa pliku");
        let dir = self.dir.join(&r.version);
        fs::create_dir_all(&dir)?;
        let target = dir.join(name);
        if target.exists() && download::sha256_file(&target, cancel, &mut |_| {})? == sha {
            return Ok(target);
        }
        let part = dir.join(format!("{name}.part"));
        download::fetch(std::slice::from_ref(url), &sha, &part, cancel, progress)?;
        fs::rename(&part, &target)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&target, fs::Permissions::from_mode(0o755))?;
        }
        Ok(target)
    }

    /// Download an update. The installer of the running version is stored first: it is the way back.
    pub fn prepare(&self, version: &str, cancel: &AtomicBool, progress: &mut dyn FnMut(Progress)) -> Result<()> {
        let all = self.releases()?;
        let r = all.iter().find(|r| r.version == version).context("Nie ma takiego wydania.")?;
        let cur = self.current.to_string();
        if self.stored(&cur).is_none() {
            match all.iter().find(|r| r.version == cur && r.installable) {
                Some(old) => {
                    self.download(old, cancel, &mut |_| {}).context("Nie udało się zachować obecnej wersji")?;
                }
                None => logs::warn("update", "brak instalatora obecnej wersji, powrót nie będzie możliwy"),
            }
        }
        self.download(r, cancel, progress)?;
        // Keep the current, the new and one older version.
        let mut old: Vec<Version> = fs::read_dir(&self.dir)?
            .filter_map(|e| e.ok())
            .filter_map(|e| Version::parse(&e.file_name().to_string_lossy()).ok())
            .filter(|v| *v != self.current && v.to_string() != version)
            .collect();
        old.sort();
        old.pop();
        for v in old {
            let _ = fs::remove_dir_all(self.dir.join(v.to_string()));
        }
        Ok(())
    }

    /// Start the stored installer of `version`. When this returns `true`, the application must quit at once.
    pub fn apply(&self, version: &str) -> Result<bool> {
        let f = self.stored(version).context("Ta wersja nie jest pobrana.")?;
        write_atomic(&self.dir.join("attempt.json"), &serde_json::to_vec(&Attempt { from: self.current.to_string(), to: version.into() })?)?;
        match self.package {
            Package::Nsis => {
                // /S: silent, /R: start the application again afterwards.
                std::process::Command::new(&f).args(["/S", "/R"]).spawn().context("Nie można uruchomić instalatora")?;
                Ok(true)
            }
            Package::AppImage => {
                let me = PathBuf::from(std::env::var_os("APPIMAGE").context("APPIMAGE")?);
                replace_file(&f, &me)?;
                std::process::Command::new(&me).spawn()?;
                Ok(true)
            }
            Package::Deb => {
                // The system asks for the administrator's password in its own window.
                let ok = std::process::Command::new("pkexec")
                    .args(["apt-get", "install", "-y", "--allow-downgrades"])
                    .arg(&f)
                    .status()
                    .context("Nie można uruchomić instalatora pakietów")?
                    .success();
                ensure!(ok, "Instalacja pakietu nie powiodła się albo została anulowana.");
                std::process::Command::new("/usr/bin/zse-avatar").spawn()?;
                Ok(true)
            }
            Package::None => bail!("Program uruchomiony z folderu projektu nie aktualizuje się sam."),
        }
    }

    /// What became of the last update. Reported once.
    pub fn outcome(&self) -> Option<Outcome> {
        let p = self.dir.join("attempt.json");
        let a: Attempt = serde_json::from_slice(&fs::read(&p).ok()?).ok()?;
        let _ = fs::remove_file(&p);
        Some(if a.to == self.current.to_string() { Outcome::Updated { from: a.from, to: a.to } } else { Outcome::Failed { from: a.from, to: a.to } })
    }
}

/// Put `new` in the place of `old`. The old file is renamed first, so at every moment a complete program exists.
pub fn replace_file(new: &Path, old: &Path) -> Result<()> {
    let (tmp, keep) = (old.with_extension("new"), old.with_extension("previous"));
    fs::copy(new, &tmp).context("Nie można zapisać nowej wersji")?;
    fs::OpenOptions::new().write(true).open(&tmp)?.sync_all()?; // Windows flushes only files opened for writing
    fs::copy(old, &keep)?;
    if let Err(e) = fs::rename(&tmp, old) {
        let _ = fs::remove_file(&tmp);
        return Err(e).context("Nie można podmienić programu");
    }
    Ok(())
}
