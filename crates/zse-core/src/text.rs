//! Small text helpers shared by the filters, the search and the knowledge base.

use fancy_regex::Regex;
use std::sync::OnceLock;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Compile a pattern once. Patterns are constants of this crate, so a bad one is a programming error.
pub(crate) fn rx(p: &str) -> Regex {
    Regex::new(p).unwrap_or_else(|e| panic!("pattern {p}: {e}"))
}

#[macro_export]
#[doc(hidden)]
macro_rules! regex {
    ($p:expr) => {{
        static R: std::sync::OnceLock<fancy_regex::Regex> = std::sync::OnceLock::new();
        R.get_or_init(|| $crate::text::rx($p))
    }};
}

pub(crate) fn has(r: &Regex, s: &str) -> bool {
    r.is_match(s).unwrap_or(false)
}

pub(crate) fn sub(r: &Regex, s: &str, to: &str) -> String {
    r.replace_all(s, fancy_regex::NoExpand(to)).into_owned()
}

/// Lower case without Polish diacritics.
pub fn fold(s: &str) -> String {
    s.to_lowercase().replace('ł', "l").replace('ß', "ss").nfkd().filter(|c| !is_combining_mark(*c)).collect()
}

pub fn words(s: &str) -> Vec<String> {
    static W: OnceLock<Regex> = OnceLock::new();
    let r = W.get_or_init(|| rx(r"\w+"));
    r.find_iter(s).filter_map(|m| m.ok()).map(|m| m.as_str().to_string()).collect()
}

/// First `n` characters.
pub fn head(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map_or(s, |(i, _)| &s[..i])
}
