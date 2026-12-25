//! Folders and settings. Settings are one JSON file with a version number; unknown fields survive nothing, missing
//! fields get defaults, and a damaged file is set aside instead of stopping the application.

use crate::store::write_atomic;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const CONFIG_VERSION: u32 = 1;

#[derive(Clone, Debug)]
pub struct Dirs {
    /// Read-only files shipped with the application.
    pub resources: PathBuf,
    /// Settings, own knowledge, statistics. Kept by updates.
    pub data: PathBuf,
    /// Large downloaded files; can be fetched again.
    pub models: PathBuf,
    pub logs: PathBuf,
    /// Update installers.
    pub updates: PathBuf,
}

impl Dirs {
    /// `ZSE_DATA_DIR` moves everything the application writes into one folder (portable use, tests).
    pub fn new(resources: PathBuf) -> Self {
        let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let (data, big) = if let Some(d) = env("ZSE_DATA_DIR") {
            (d.join("data"), d)
        } else if cfg!(windows) {
            (env("APPDATA").unwrap_or_default().join("ZSE Avatar"), env("LOCALAPPDATA").unwrap_or_default().join("ZSE Avatar Data"))
        } else {
            let home = env("HOME").unwrap_or_default();
            (
                env("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config")).join("zse-avatar"),
                env("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share")).join("zse-avatar"),
            )
        };
        Self { resources, models: big.join("models"), logs: big.join("logs"), updates: big.join("updates"), data }
    }
    pub fn create(&self) -> Result<()> {
        for d in [&self.data, &self.models, &self.logs, &self.updates] {
            fs::create_dir_all(d).map_err(|e| anyhow::anyhow!("nie można utworzyć folderu {}: {e}", d.display()))?;
        }
        Ok(())
    }
    pub fn knowledge(&self) -> PathBuf {
        self.data.join("knowledge")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    #[default]
    Auto,
    Low,
    Balanced,
    High,
    Custom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaceMode {
    #[default]
    Auto,
    /// Neural rendering of every frame on the graphics card.
    Live,
    /// Prepared motion pack, no graphics card needed.
    Pack,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LowMemory {
    /// Switch to a smaller language model or to answers from the knowledge base only.
    #[default]
    Downgrade,
    /// Stop the language model until the user starts it again.
    Stop,
    /// Only warn.
    Warn,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TalkMode {
    /// Hold a button (or space) while speaking: the reliable way in a noisy hall.
    #[default]
    Ptt,
    /// Speak freely; the end of a sentence is detected.
    Auto,
}

/// Folder in `assets/characters`.
pub const DEFAULT_CHARACTER: &str = "android";

/// Values of the CUSTOM profile; `None` leaves the decision to the application.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limits {
    pub ram_mb: Option<u64>,
    pub vram_mb: Option<u64>,
    pub cpu_percent: Option<u8>,
    pub threads: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub setup_done: bool,
    pub profile: Profile,
    pub limits: Limits,
    pub priority: Priority,
    pub low_memory: LowMemory,
    pub face_mode: FaceMode,
    pub face_fps: Option<u32>,
    pub face_size: Option<u32>,
    /// Catalogue ids. `None`: chosen by the profile.
    pub llm: Option<String>,
    pub voice: String,
    pub character: String,
    pub speech_speed: f32,
    pub volume: f32,
    pub microphone: Option<String>,
    pub speaker: Option<String>,
    pub talk_mode: TalkMode,
    /// Minutes without a conversation after which the language model leaves the memory; 0 keeps it.
    pub unload_after_min: u32,
    /// Seconds between invitations when nobody is talking; 0 turns them off.
    pub invite_every_s: u32,
    /// Seconds of silence after which the conversation on the screen is cleared.
    pub reset_after_s: u32,
    pub check_updates: bool,
    /// Write visitors' words into the log. Off: only their length.
    pub log_text: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            setup_done: false,
            profile: Profile::Auto,
            limits: Limits::default(),
            priority: Priority::Normal,
            low_memory: LowMemory::Downgrade,
            face_mode: FaceMode::Auto,
            face_fps: None,
            face_size: None,
            llm: None,
            voice: "voice-mc-speech".into(),
            character: DEFAULT_CHARACTER.into(),
            speech_speed: 1.0,
            volume: 1.0,
            microphone: None,
            speaker: None,
            talk_mode: TalkMode::Ptt,
            unload_after_min: 20,
            invite_every_s: 0,
            reset_after_s: 120,
            check_updates: true,
            log_text: false,
        }
    }
}

impl Settings {
    /// Bring values from an edited or older file into a valid range.
    fn sane(mut self) -> Self {
        self.version = CONFIG_VERSION;
        self.speech_speed = if self.speech_speed.is_finite() { self.speech_speed.clamp(0.6, 1.6) } else { 1.0 };
        self.volume = if self.volume.is_finite() { self.volume.clamp(0.0, 1.0) } else { 1.0 };
        self.limits.cpu_percent = self.limits.cpu_percent.map(|v| v.clamp(10, 100));
        self.limits.threads = self.limits.threads.map(|v| v.clamp(1, 256));
        self.limits.ram_mb = self.limits.ram_mb.map(|v| v.max(1024));
        self.face_fps = self.face_fps.map(|v| v.clamp(10, 30));
        self.face_size = self.face_size.map(|v| v.clamp(256, 512));
        self
    }

    /// Settings and, if the file was damaged, a message for the user.
    pub fn load(data: &Path) -> (Self, Option<String>) {
        let p = data.join("settings.json");
        let Ok(raw) = fs::read(&p) else { return (Self::default(), None) };
        match serde_json::from_slice::<serde_json::Value>(&raw).ok().filter(|v| v.is_object()) {
            Some(v) if v["version"].as_u64().unwrap_or(1) <= CONFIG_VERSION as u64 => {
                if let Ok(s) = serde_json::from_value::<Settings>(v) {
                    return (s.sane(), None);
                }
            }
            // Written by a newer version before a roll-back: keep what is understood, field by field.
            Some(v) => {
                let _ = fs::copy(&p, data.join("settings.newer.json"));
                let mut base = serde_json::to_value(Self::default()).expect("settings");
                for (k, x) in v.as_object().unwrap() {
                    let mut trial = base.clone();
                    if trial.get(k).is_some() {
                        trial[k] = x.clone();
                        if serde_json::from_value::<Settings>(trial.clone()).is_ok() {
                            base = trial;
                        }
                    }
                }
                return (
                    serde_json::from_value::<Settings>(base).expect("settings").sane(),
                    Some("Ustawienia pochodzą z nowszej wersji programu, część mogła wrócić do domyślnych.".into()),
                );
            }
            None => {}
        }
        let _ = fs::rename(&p, data.join("settings.damaged.json"));
        (Self::default(), Some("Plik ustawień był uszkodzony. Przywrócono domyślne, stary plik to settings.damaged.json.".into()))
    }

    pub fn save(&self, data: &Path) -> Result<()> {
        write_atomic(&data.join("settings.json"), &serde_json::to_vec_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_restart_damage_and_rollback() {
        let d = tempfile::tempdir().unwrap();
        let s = Settings { profile: Profile::High, speech_speed: 1.2, ..Default::default() };
        s.save(d.path()).unwrap();
        assert_eq!(Settings::load(d.path()), (s, None));

        fs::write(d.path().join("settings.json"), r#"{"version":9,"profile":"low","volume":0.4,"face_mode":"hologram","new":1}"#).unwrap();
        let (s, note) = Settings::load(d.path());
        assert_eq!((s.profile, s.volume, s.face_mode), (Profile::Low, 0.4, FaceMode::Auto));
        assert!(note.is_some() && d.path().join("settings.newer.json").exists());

        fs::write(d.path().join("settings.json"), "{\"profile\": ").unwrap();
        let (s, note) = Settings::load(d.path());
        assert_eq!(s, Settings::default());
        assert!(note.is_some() && d.path().join("settings.damaged.json").exists());
    }

    #[test]
    fn values_out_of_range_are_corrected() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("settings.json"), r#"{"speech_speed":99,"face_fps":500,"limits":{"cpu_percent":1}}"#).unwrap();
        let s = Settings::load(d.path()).0;
        assert_eq!((s.speech_speed, s.face_fps, s.limits.cpu_percent), (1.6, Some(30), Some(10)));
    }
}
