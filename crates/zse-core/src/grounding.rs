//! Numbers in an answer as values: digits and Polish number words, so both can be checked against the sources.
//! Small language models invent opening hours, thresholds and prices; a number that no source contains is refused.

use crate::{regex, text::rx};
use fancy_regex::Regex;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::OnceLock,
};

struct Words {
    value: HashMap<String, u32>,
    ordinal: Regex,
    stems: HashMap<String, u32>,
}

fn words() -> &'static Words {
    static W: OnceLock<Words> = OnceLock::new();
    #[derive(Deserialize)]
    struct Raw {
        cardinals: BTreeMap<String, Vec<String>>,
        /// From "fourth" up; "pierwszy", "drugi" and "trzeci" are ordinary words ("w pierwszej kolejności").
        ordinals: BTreeMap<String, String>,
    }
    W.get_or_init(|| {
        let r: Raw = serde_json::from_str(include_str!("../data/words.json")).expect("words.json");
        let num = |k: &str| k.parse::<u32>().expect("number");
        let mut stems: Vec<&String> = r.ordinals.values().collect();
        stems.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
        Words {
            ordinal: rx(&format!("^({})(y|a|e|ego|ej|emu|ym|ymi|ych|ą)$", stems.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("|"))),
            value: r.cardinals.iter().flat_map(|(k, v)| v.iter().map(move |w| (w.clone(), num(k)))).collect(),
            stems: r.ordinals.iter().map(|(k, v)| (v.clone(), num(k))).collect(),
        }
    })
}

fn word_value(t: &str) -> Option<u32> {
    let w = words();
    w.value.get(t).copied().or_else(|| {
        let c = w.ordinal.captures(t).ok()??;
        w.stems.get(c.get(1)?.as_str()).copied()
    })
}

/// Values of number words; consecutive words are combined ("dwadzieścia pięć" = 25). A lone "jeden" is skipped: it
/// is an article-like word ("jeden z kierunków").
pub fn number_words(text: &str) -> BTreeSet<String> {
    const ONE: [&str; 7] = ["jeden", "jedna", "jedno", "jednego", "jednej", "jednemu", "jednym"];
    let (mut out, mut run): (BTreeSet<String>, Vec<(String, u32)>) = Default::default();
    let mut flush = |run: &mut Vec<(String, u32)>| {
        if !run.is_empty() && !(run.len() == 1 && ONE.contains(&run[0].0.as_str())) {
            let (mut total, mut cur) = (0u64, 0u64);
            for (_, v) in run.iter() {
                if *v == 1000 {
                    total += cur.max(1) * 1000;
                    cur = 0;
                } else {
                    cur += *v as u64;
                }
            }
            out.insert((total + cur).to_string());
        }
        run.clear();
    };
    let low = text.to_lowercase();
    for m in regex!(r"[^\W\d_]+|[,.;:!?()]").find_iter(&low).filter_map(|m| m.ok()) {
        match word_value(m.as_str()) {
            Some(v) => run.push((m.as_str().into(), v)),
            None => flush(&mut run),
        }
    }
    flush(&mut run);
    out
}

fn digits(text: &str, join_thousands: bool) -> Vec<String> {
    let t = if join_thousands { crate::text::sub(regex!(r"(?<=\d) (?=\d{3}(?!\d))"), text, "") } else { text.into() };
    regex!(r"\d+(?:[.,:]\d+)*").find_iter(&t).filter_map(|m| m.ok()).map(|m| m.as_str().to_string()).collect()
}

/// Numbers (digits or words) of the answer that the source does not contain.
///
/// "1 500" is read both as 1500 and as 1 and 500 (phone numbers are written in groups); an answer passes when either
/// reading is found. A number word may also match one part of a figure ("ósma" and "8:30"), a digit figure must match
/// whole.
pub fn ungrounded_numbers(answer: &str, source: &str) -> Vec<String> {
    let mut known: BTreeSet<String> = BTreeSet::new();
    for n in digits(source, true).into_iter().chain(digits(source, false)) {
        known.insert(n.replace(',', "."));
        known.insert(n);
    }
    let mut parts: BTreeSet<String> = known.iter().flat_map(|n| n.split(['.', ',', ':']).map(str::to_string).collect::<Vec<_>>()).collect();
    known.extend(number_words(source));
    let missing = |v: Vec<String>| v.into_iter().filter(|n| !known.contains(n) && !known.contains(&n.replace(',', "."))).collect::<Vec<_>>();
    let (joined, split) = (missing(digits(answer, true)), missing(digits(answer, false)));
    let mut bad = if !joined.is_empty() && !split.is_empty() { joined } else { vec![] };
    parts.extend(known.iter().cloned());
    bad.extend(number_words(answer).into_iter().filter(|n| !parts.contains(n)));
    bad
}
