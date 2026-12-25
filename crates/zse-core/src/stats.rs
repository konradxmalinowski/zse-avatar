//! Booth statistics: counters per day, never the words of a visitor.

use crate::store::write_atomic;
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

type Day = BTreeMap<String, u64>;

pub struct Stats {
    dir: PathBuf,
    today: Mutex<(String, Day)>,
}

#[derive(Debug, Serialize)]
pub struct Summary {
    pub today: Day,
    pub total: Day,
    pub days: usize,
}

fn date() -> String {
    let d = time::OffsetDateTime::now_utc();
    format!("{}-{:02}-{:02}", d.year(), d.month() as u8, d.day())
}

fn read(p: &Path) -> Day {
    fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

impl Stats {
    pub fn new(data: &Path) -> Self {
        let dir = data.join("stats");
        let d = date();
        let day = read(&dir.join(format!("{d}.json")));
        Self { dir, today: Mutex::new((d, day)) }
    }

    pub fn count(&self, key: &str) {
        let mut t = self.today.lock().unwrap();
        let d = date();
        if t.0 != d {
            *t = (d.clone(), Day::new());
        }
        *t.1.entry(key.into()).or_insert(0) += 1;
        let _ = write_atomic(&self.dir.join(format!("{d}.json")), &serde_json::to_vec(&t.1).unwrap_or_default());
    }

    pub fn summary(&self) -> Summary {
        let mut total = Day::new();
        let mut days = 0;
        for e in fs::read_dir(&self.dir).into_iter().flatten().filter_map(|e| e.ok()).filter(|e| e.path().extension().is_some_and(|x| x == "json")) {
            days += 1;
            for (k, v) in read(&e.path()) {
                *total.entry(k).or_insert(0) += v;
            }
        }
        Summary { today: self.today.lock().unwrap().1.clone(), total, days }
    }

    pub fn clear(&self) {
        let _ = fs::remove_dir_all(&self.dir);
        self.today.lock().unwrap().1.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_survive_a_restart_and_can_be_cleared() {
        let d = tempfile::tempdir().unwrap();
        let s = Stats::new(d.path());
        s.count("questions_voice");
        s.count("questions_voice");
        let s = Stats::new(d.path());
        s.count("questions_voice");
        assert_eq!(s.summary().total["questions_voice"], 3);
        s.clear();
        assert!(s.summary().total.is_empty());
    }
}
