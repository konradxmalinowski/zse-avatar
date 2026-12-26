//! Finding the right answer and the right passages without a neural model: Polish stems weighted by rarity, plus
//! letter trigrams that forgive misheard and misspelt words. It needs no download, loads in milliseconds and runs on
//! any processor.

use crate::text::{fold, words};
use std::collections::{HashMap, HashSet};

/// Words that say nothing about the topic.
const STOP: &str = "a aby ale albo az bo by byc czy dla do go i ich im ja jak jaka jakie jaki jakich jest ja ktora ktore ktory \
ktorych mi mnie moge mozna moze mozesz mozecie na nad nas nam nasz nie o od oraz po pod przez sa sie swoj ta tak te tego tej \
ten tez to tu tym u was wam wasz wasza wasze waszej waszym waszych waszego we w z za ze zeby co cos chce chcialbym chcialabym \
powiedz prosze jestem jestes macie mam ma masz jakis jakas opowiedz troche no wy ty pan pani tutaj bede bedzie taki takie \
szkola szkole szkoly szkolnej szkolne szkolny zse czym czego sluzy sluza polega byl byla bylo byli dziala dzialaja wyjasnij wytlumacz";

fn stop() -> &'static HashSet<&'static str> {
    static S: std::sync::OnceLock<HashSet<&str>> = std::sync::OnceLock::new();
    S.get_or_init(|| STOP.split_whitespace().collect())
}

/// Light Polish stemmer on folded text: cuts one inflectional ending and keeps at least four letters.
pub fn stem(w: &str) -> String {
    const END: &[&str] = &[
        "owaniem", "owania", "owanie", "owaniu", "ajacy", "ajaca", "osciach", "osciami", "osci", "iami", "iach", "ami", "ach", "ego", "emu", "ymi",
        "imi", "iem", "owi", "owie", "ych", "ich", "ym", "im", "om", "ow", "em", "ie", "ej", "ia", "iu", "io", "ac", "ic", "yc", "ec", "uje", "la",
        "li", "ly", "a", "e", "i", "o", "u", "y", "l",
    ];
    let n = w.len();
    let mut best = 0;
    for e in END {
        if e.len() > best && n >= e.len() + 4 && w.ends_with(e) {
            best = e.len();
        }
    }
    w[..n - best].to_string()
}

/// Stems of the meaningful words, in order.
pub fn stems(text: &str) -> Vec<String> {
    words(&fold(text))
        .into_iter()
        .filter(|w| (w.len() > 2 || w.chars().any(|c| c.is_ascii_digit())) && w.is_ascii() && !stop().contains(w.as_str()))
        .map(|w| stem(&w))
        .collect()
}

fn trigrams(w: &str) -> HashSet<[u8; 3]> {
    let p = format!("^{w}$");
    p.as_bytes().windows(3).map(|x| [x[0], x[1], x[2]]).collect()
}

/// 1 for the same stem, less for a similar spelling, 0 below a usable similarity.
fn likeness(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let (x, y) = (a.len(), b.len());
    if x.min(y) < 4 || x.abs_diff(y) > 4 {
        return 0.0;
    }
    // Compounds and derived forms: "informatyk" - "informatyczn".
    let common = a.bytes().zip(b.bytes()).take_while(|(p, q)| p == q).count();
    if common >= 5 && common * 10 >= x.max(y) * 6 {
        return 0.85;
    }
    let (p, q) = (trigrams(a), trigrams(b));
    let d = 2.0 * p.intersection(&q).count() as f32 / (p.len() + q.len()) as f32;
    if d >= 0.55 {
        d * 0.9
    } else {
        0.0
    }
}

pub struct Idf {
    n: f32,
    df: HashMap<String, u32>,
}

impl Idf {
    pub fn new<'a>(docs: impl Iterator<Item = &'a [String]>) -> Self {
        let (mut n, mut df) = (0.0, HashMap::new());
        for d in docs {
            n += 1.0;
            for t in d.iter().collect::<HashSet<_>>() {
                *df.entry(t.clone()).or_insert(0) += 1;
            }
        }
        Self { n, df }
    }
    pub fn of(&self, t: &str) -> f32 {
        let d = self.df.get(t).copied().unwrap_or(0) as f32;
        ((self.n - d + 0.5) / (d + 0.5) + 1.0).ln()
    }
}

/// Question words change the meaning ("kiedy" is not "gdzie"), but weigh less than the topic.
fn weight(idf: &Idf, t: &str) -> f32 {
    match t {
        "kied" | "kiedy" | "gdzi" | "gdzie" | "ile" | "ilu" | "kto" | "kim" | "czym" | "czemu" | "dlaczego" | "dlaczeg" | "skad" | "ktor" => 2.2,
        // "Kiedy powstał Rzym?" is not a question about the school.
        "powsta" | "zbudowan" | "koszt" | "urodzi" | "lat" => 1.5,
        _ => idf.of(t).clamp(1.0, 5.5),
    }
}

/// Which part of question `a` the wording `b` covers, 0..1. "Kiedy powstała Unia Europejska?" shares only its first half
/// with "Kiedy powstała szkoła?".
pub fn covered(idf: &Idf, a: &[String], b: &[String]) -> f32 {
    let all: f32 = a.iter().map(|t| weight(idf, t)).sum();
    let hit: f32 = a.iter().map(|t| weight(idf, t) * b.iter().map(|u| likeness(t, u)).fold(0.0, f32::max)).sum();
    if all > 0.0 {
        hit / all
    } else {
        0.0
    }
}

/// How well two questions mean the same, 0..1.
pub fn similarity(idf: &Idf, a: &[String], b: &[String]) -> f32 {
    let one = |x: &[String], y: &[String]| -> (f32, f32) {
        let (mut hit, mut all) = (0.0, 0.0);
        for t in x {
            let w = weight(idf, t);
            all += w;
            hit += w * y.iter().map(|u| likeness(t, u)).fold(0.0, f32::max);
        }
        (hit, all)
    };
    let ((h1, a1), (h2, a2)) = (one(a, b), one(b, a));
    if a1 + a2 == 0.0 {
        0.0
    } else {
        (h1 + h2) / (a1 + a2)
    }
}

/// BM25 index of passages.
pub struct Passages {
    idf: Idf,
    docs: Vec<HashMap<String, f32>>,
    len: Vec<f32>,
    avg: f32,
    vocabulary: Vec<String>,
}

impl Passages {
    /// `title` counts three times: a heading names the topic.
    pub fn new<'a>(items: impl Iterator<Item = (&'a str, &'a str)>) -> Self {
        let (mut docs, mut len, mut lists) = (vec![], vec![], vec![]);
        for (title, body) in items {
            let b = stems(body);
            let t = stems(title);
            let mut m = HashMap::new();
            for s in &b {
                *m.entry(s.clone()).or_insert(0.0) += 1.0;
            }
            for s in &t {
                *m.entry(s.clone()).or_insert(0.0) += 3.0;
            }
            len.push(b.len() as f32 + 3.0 * t.len() as f32);
            lists.push(m.keys().cloned().collect::<Vec<_>>());
            docs.push(m);
        }
        let idf = Idf::new(lists.iter().map(|v| v.as_slice()));
        let avg = len.iter().sum::<f32>() / len.len().max(1) as f32;
        let mut vocabulary: Vec<String> = idf.df.keys().cloned().collect();
        vocabulary.sort();
        Self { idf, docs, len, avg, vocabulary }
    }

    pub fn idf(&self) -> &Idf {
        &self.idf
    }

    /// Relevance of every passage, 0..1: the share of the question (by weight) that the passage covers.
    pub fn score(&self, query: &str) -> Vec<f32> {
        // Words of the question with their known spellings.
        let q: Vec<(f32, Vec<(String, f32)>)> = {
            let mut seen = HashSet::new();
            stems(query)
                .into_iter()
                .filter(|s| seen.insert(s.clone()))
                .map(|s| {
                    let mut v: Vec<(String, f32)> = self
                        .vocabulary
                        .iter()
                        .filter_map(|w| {
                            let l = likeness(&s, w);
                            (l >= 0.6).then(|| (w.clone(), l))
                        })
                        .collect();
                    v.sort_by(|a, b| b.1.total_cmp(&a.1));
                    v.truncate(12);
                    (weight(&self.idf, &s), v)
                })
                .collect()
        };
        let total: f32 = q.iter().map(|x| x.0).sum();
        if total == 0.0 {
            return vec![0.0; self.docs.len()];
        }
        self.docs
            .iter()
            .zip(&self.len)
            .map(|(d, len)| {
                let mut s = 0.0;
                for (w, forms) in &q {
                    let best = forms
                        .iter()
                        .filter_map(|(f, l)| {
                            d.get(f).map(|tf| {
                                let sat = tf * 2.2 / (tf + 1.2 * (0.35 + 0.65 * len / self.avg));
                                l * (0.72 + 0.28 * (sat / 2.2))
                            })
                        })
                        .fold(0.0, f32::max);
                    s += w * best;
                }
                s / total
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_join_inflected_forms() {
        for (a, b) in [("rekrutacja", "rekrutacji"), ("kierunki", "kierunków"), ("programista", "programisty"), ("matury", "matur")] {
            assert!(likeness(&stems(a)[0], &stems(b)[0]) >= 0.85, "{a} {b} {:?} {:?}", stems(a), stems(b));
        }
        assert_eq!(likeness(&stems("internat")[0], &stems("matura")[0]), 0.0);
    }
}
