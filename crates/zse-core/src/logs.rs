//! Log file with rotation, plus the latest lines in memory for the diagnostics view.

use serde::Serialize;
use std::{
    collections::VecDeque,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};
use time::{format_description::BorrowedFormatItem, macros::format_description, OffsetDateTime, UtcOffset};

const KEEP: usize = 2000;
const MAX_FILE: u64 = 5 << 20;
const STAMP: &[BorrowedFormatItem<'_>] = format_description!("[year]-[month]-[day] [hour]:[minute]:[second].[subsecond digits:3]");

#[derive(Clone, Debug, Serialize)]
pub struct Line {
    pub time: String,
    pub level: &'static str,
    pub part: String,
    pub text: String,
}

struct Log {
    file: Option<(PathBuf, fs::File, u64)>,
    lines: VecDeque<Line>,
    offset: UtcOffset,
}

fn log() -> &'static Mutex<Log> {
    static L: OnceLock<Mutex<Log>> = OnceLock::new();
    L.get_or_init(|| Mutex::new(Log { file: None, lines: VecDeque::new(), offset: UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC) }))
}

/// Call before starting threads: the local time zone can only be read safely then.
pub fn init(dir: &Path) {
    let mut l = log().lock().unwrap_or_else(|e| e.into_inner());
    let p = dir.join("zse-avatar.log");
    if let Ok(f) = fs::OpenOptions::new().create(true).append(true).open(&p) {
        let n = f.metadata().map_or(0, |m| m.len());
        l.file = Some((p, f, n));
    }
}

pub fn write(level: &'static str, part: &str, text: impl AsRef<str>) {
    let mut l = log().lock().unwrap_or_else(|e| e.into_inner());
    let time = OffsetDateTime::now_utc().to_offset(l.offset).format(STAMP).unwrap_or_default();
    for t in text.as_ref().lines().take(40) {
        let line = Line { time: time.clone(), level, part: part.into(), text: crate::text::head(t, 1000).into() };
        let row = format!("{time} {level:<5} {part}: {}\n", line.text);
        if cfg!(debug_assertions) {
            eprint!("{row}");
        }
        if let Some((p, f, n)) = &mut l.file {
            if *n > MAX_FILE {
                let _ = fs::rename(&*p, p.with_extension("1.log"));
                if let Ok(new) = fs::File::create(&*p) {
                    (*f, *n) = (new, 0);
                }
            }
            let _ = f.write_all(row.as_bytes());
            *n += row.len() as u64;
        }
        if l.lines.len() >= KEEP {
            l.lines.pop_front();
        }
        l.lines.push_back(line);
    }
}

pub fn info(part: &str, text: impl AsRef<str>) {
    write("info", part, text)
}
pub fn warn(part: &str, text: impl AsRef<str>) {
    write("warn", part, text)
}
pub fn error(part: &str, text: impl AsRef<str>) {
    write("error", part, text)
}

pub fn recent(n: usize) -> Vec<Line> {
    let l = log().lock().unwrap_or_else(|e| e.into_inner());
    l.lines.iter().skip(l.lines.len().saturating_sub(n)).cloned().collect()
}
