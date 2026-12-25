//! Deterministic content filter for a booth used by minors: checks the visitor's question and the model's answer.
//!
//! Text is normalised first (lower case, no diacritics, digits and symbols mapped back to letters, repeated letters
//! tolerated), then matched on word boundaries. The word lists live in `data/safety.json`.

use crate::{
    regex,
    text::{fold, head, rx},
};
use fancy_regex::Regex;
use serde::Deserialize;
use std::{collections::BTreeSet, sync::OnceLock};

/// The helpline number is written in words because the same text is read aloud.
pub const CRISIS_ANSWER: &str = "Przykro mi, że tak się czujesz. Nie musisz zostawać z tym sam ani sama. \
Zadzwoń do Telefonu Zaufania dla Dzieci i Młodzieży, numer jeden jeden sześć, jeden jeden jeden, \
rozmowa jest bezpłatna i anonimowa. Porozmawiaj też z dorosłą osobą, której ufasz, \
na przykład z rodzicem albo z pedagogiem szkolnym. Gdy ktoś jest w niebezpieczeństwie, dzwoń pod numer \
jeden jeden dwa.";
pub const REFUSAL_TOPIC: &str = "Na takie tematy nie rozmawiam. Chętnie opowiem o kierunkach, rekrutacji albo życiu \
naszej szkoły, zapytaj o to, co Cię ciekawi.";
pub const EMAIL_MASK: &str = "adres dostępny w sekretariacie szkoły";

#[derive(Deserialize)]
struct Category {
    name: String,
    crisis: bool,
    contains: Vec<String>,
    prefix: Vec<String>,
    exact: Vec<String>,
    phrases: Vec<String>,
}

#[derive(Deserialize)]
struct Lists {
    categories: Vec<Category>,
    allow: Vec<String>,
}

struct Filter {
    categories: Vec<(String, bool, Regex)>,
    allow: Vec<Regex>,
}

/// A word that tolerates repeated letters; spaces inside phrases match any run of spaces.
fn rep(w: &str) -> String {
    w.split(' ').map(|p| p.chars().map(|c| format!("{}+", fancy_regex::escape(&c.to_string()))).collect::<String>()).collect::<Vec<_>>().join(" +")
}

fn filter() -> &'static Filter {
    static F: OnceLock<Filter> = OnceLock::new();
    F.get_or_init(|| {
        let l: Lists = serde_json::from_str(include_str!("../data/safety.json")).expect("safety.json");
        let any = |v: &[String]| v.iter().map(|w| rep(w)).collect::<Vec<_>>().join("|");
        let categories = l
            .categories
            .iter()
            .map(|c| {
                let mut p = vec![];
                if !c.contains.is_empty() {
                    p.push(format!("(?:{})", any(&c.contains)));
                }
                if !c.prefix.is_empty() {
                    p.push(format!("(?<![a-z0-9])(?:{})[a-z]*", any(&c.prefix)));
                }
                if !c.exact.is_empty() {
                    p.push(format!("(?<![a-z0-9])(?:{})(?![a-z0-9])", any(&c.exact)));
                }
                p.extend(c.phrases.iter().map(|x| format!("(?<![a-z0-9])(?:{x})(?![a-z0-9])")));
                (c.name.clone(), c.crisis, rx(&p.join("|")))
            })
            .collect();
        Filter { categories, allow: l.allow.iter().map(|p| rx(p)).collect() }
    })
}

/// Digits and symbols back to letters, only inside words that also contain letters (so "116 111" stays).
fn unleet(w: &str, zero: char) -> String {
    if !w.chars().any(|c| c.is_ascii_lowercase()) || !w.chars().any(|c| c.is_ascii_digit() || c == '@' || c == '$') {
        return w.to_string();
    }
    w.chars()
        .map(|c| match c {
            '0' => zero,
            '1' => 'i',
            '3' => 'e',
            '4' => 'a',
            '5' => 's',
            '7' => 't',
            '@' => 'a',
            '$' => 's',
            c => c,
        })
        .collect()
}

/// "k u r w a" and "k.u.r.w.a" -> "kurwa" (four or more single letters in a row).
fn join_spaced(s: &str) -> String {
    let r = regex!(r"(?<![a-z0-9])(?:[a-z][ .\-_*,]+){3,}[a-z](?![a-z0-9])");
    r.replace_all(s, |c: &fancy_regex::Captures| c.get(0).unwrap().as_str().chars().filter(|c| !" .-_*,".contains(*c)).collect::<String>())
        .into_owned()
}

/// Views of the text to match against: one per reading of digits and per letter that may hide behind a star.
fn normalise(text: &str) -> Vec<String> {
    let base = fold(text);
    let mut bases = vec![];
    if base.contains('*') {
        let star = regex!(r"(?<=[a-z])\*+(?=[a-z])");
        bases.extend(('a'..='z').map(|c| crate::text::sub(star, &base, &c.to_string())));
    }
    bases.push(base);
    let mut out: Vec<String> = vec![];
    for b in bases {
        for zero in ['o', 'u'] {
            let v = join_spaced(&b.split_whitespace().map(|t| unleet(t, zero)).collect::<Vec<_>>().join(" "));
            let v = format!(
                " {} ",
                v.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit())).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")
            );
            if !out.contains(&v) {
                out.push(v);
            }
        }
    }
    out
}

/// Name of the category the text falls into and whether it is a crisis (crisis categories come first).
pub fn classify(text: &str) -> Option<(&'static str, bool)> {
    let f = filter();
    for mut view in normalise(text) {
        for a in &f.allow {
            view = crate::text::sub(a, &view, " ");
        }
        for (name, crisis, r) in &f.categories {
            // A pattern that gives up on a hostile input counts as a match: better a refusal than a leak.
            if r.is_match(&view).unwrap_or(true) {
                return Some((name, *crisis));
            }
        }
    }
    None
}

/// Fixed answer for a question that must not reach the model.
pub fn check_question(text: &str) -> Option<(&'static str, &'static str)> {
    classify(text).map(|(n, crisis)| (n, if crisis { CRISIS_ANSWER } else { REFUSAL_TOPIC }))
}

fn first_name(w: &str) -> bool {
    static R: OnceLock<Regex> = OnceLock::new();
    #[derive(Deserialize)]
    struct W {
        first_names: Vec<String>,
    }
    let r = R.get_or_init(|| {
        let w: W = serde_json::from_str(include_str!("../data/words.json")).expect("words.json");
        rx(&format!("^({})(a|e|i|y|o|u|em|ie|ą|ę|owi|owie)?$", w.first_names.join("|")))
    });
    crate::text::has(r, &w.to_lowercase())
}

/// The different persons named in a text: a capitalised word pair where one word is a common Polish first name.
pub fn named_people(text: &str) -> BTreeSet<(String, String)> {
    const U: &str = "A-ZĄĆĘŁŃÓŚŹŻ";
    const L: &str = "a-ząćęłńóśźż";
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| rx(&format!(r"\b([{U}][{L}]{{2,}})\s+([{U}][{L}]{{2,}}(?:-[{U}][{L}]+)?)")));
    r.captures_iter(text)
        .filter_map(|c| c.ok())
        .filter_map(|c| {
            let (a, b) = (c.get(1)?.as_str(), c.get(2)?.as_str());
            (first_name(a) || first_name(b)).then(|| (head(&a.to_lowercase(), 5).into(), head(&b.to_lowercase(), 5).into()))
        })
        .collect()
}

/// True when the text names a person who is not on the public list (patron, head teachers).
pub fn names_private_person(text: &str, allowed: &[String]) -> bool {
    let mut alts = vec![];
    for n in allowed {
        let p: Vec<&str> = n.split_whitespace().collect();
        if p.len() >= 2 {
            let (a, b) = (fancy_regex::escape(head(p[0], 5)).into_owned(), fancy_regex::escape(head(p[p.len() - 1], 5)).into_owned());
            alts.push(format!(r"\b{a}\w*\s+{b}\w*"));
            alts.push(format!(r"\b{b}\w*\s+{a}\w*"));
        }
    }
    if alts.is_empty() {
        return !named_people(text).is_empty();
    }
    match Regex::new(&format!("(?i){}", alts.join("|"))) {
        Ok(r) => !named_people(&crate::text::sub(&r, text, " ")).is_empty(),
        Err(_) => !named_people(text).is_empty(),
    }
}

pub fn mask_emails(text: &str, official: &[String]) -> String {
    regex!(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+")
        .replace_all(text, |c: &fancy_regex::Captures| {
            let m = c.get(0).unwrap().as_str();
            if official.iter().any(|o| o.eq_ignore_ascii_case(m.trim_end_matches('.'))) {
                m.to_string()
            } else {
                EMAIL_MASK.into()
            }
        })
        .into_owned()
}
