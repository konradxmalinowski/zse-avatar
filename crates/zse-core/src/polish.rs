//! Clean-up of a model's answer before it is spoken, and splitting into sentences.

use crate::{
    grounding, regex, safety,
    text::{has, sub},
};

/// What the avatar may say about people and addresses, and where it sends visitors it cannot help.
#[derive(Clone, Debug)]
pub struct Rules {
    pub allowed_people: Vec<String>,
    pub official_emails: Vec<String>,
    pub refusal: String,
}

impl Rules {
    pub fn new(phone_spoken: &str) -> Self {
        Self {
            allowed_people: ["Stanisław Staszic", "Justyna Kunkel", "Sławomir Szewczyk"].map(String::from).to_vec(),
            official_emails: vec!["sekretariat@zse-zdwola.pl".into()],
            refusal: format!(
                "Nie mam pewnej informacji na ten temat, a nie chcę zgadywać. \
Najlepiej zapytać w sekretariacie szkoły, telefon {phone_spoken}."
            ),
        }
    }
}

impl Default for Rules {
    fn default() -> Self {
        Self::new("czterdzieści trzy, osiemset dwadzieścia trzy, trzydzieści jeden, pięćdziesiąt dziewięć")
    }
}

/// Deterministic clean-up of small-model habits: pause dashes, greetings, talk about "context" and "materials".
pub fn polish(answer: &str, r: &Rules) -> String {
    let a = sub(regex!(r"(?<=\d)\s*[\x{2013}\x{2014}]\s*(?=\d)|(?<=\d)\s+-\s+(?=\d)"), answer, "-");
    let a = sub(regex!(r"\s*[\x{2013}\x{2014}]\s*|\s+-\s+"), &a, ", ");
    let a = sub(regex!(r",\s*(?=[,.!?])"), &a, "");
    let a = a.trim_start_matches([',', ' ']);
    // "Witam Państwa na Dniu Patrona!": the whole welcome sentence goes, not just the verb.
    let a = sub(
        regex!(
            r"(?i)^\s*(serdecznie\s+)?witam[y]?(?![^\W\d_])(\s+(serdecznie|państwa|cię|was|wszystkich)(?![^\W\d_]))+(\s+(na|w|we|u|do)\s+[^.!?\n]{0,60}[.!?]+|[!,.]*)\s*"
        ),
        a,
        "",
    );
    let a = sub(
        regex!(r"(?i)^\s*(cześć|hej|witaj|witam|dzień dobry)(?![^\W\d_])(\s+(serdecznie|państwa|cię|was|wszystkich)(?![^\W\d_]))*[!,.]*\s*"),
        &a,
        "",
    );
    let mut a = a.trim().to_string();
    if let Some(c) = a.chars().next().filter(|c| c.is_lowercase()) {
        a = c.to_uppercase().collect::<String>() + &a[c.len_utf8()..];
    }
    let meta = regex!(
        r"(?i)kontek(st|ś)|dostarczon|materiał|w (mojej|naszej) bazie|moim dostępie|mojej wiedzy o szkole|dostępnych (mi )?(danych|informacj(i|ach)|materiałach|dokumentach)|na podstawie (dostępnych|podanych)|w (moich |tych |podanych |dostarczonych )?dokumentach|z (moich |tych |podanych )?dokumentów|skontaktować się z naszymi rodzicami|nazwy plików"
    );
    if has(meta, &a) {
        return r.refusal.clone();
    }
    if safety::classify(&a).is_some() {
        return safety::REFUSAL_TOPIC.into();
    }
    if safety::names_private_person(&a, &r.allowed_people) {
        return r.refusal.clone();
    }
    safety::mask_emails(&a, &r.official_emails)
}

/// Clean-up plus the number check against the text the model was given.
pub fn check_answer(answer: &str, source: &str, r: &Rules) -> String {
    let a = polish(answer, r);
    if grounding::ungrounded_numbers(&a, source).is_empty() {
        a
    } else {
        r.refusal.clone()
    }
}

const ABBR: &[&str] = &[
    "mgr", "inż", "dr", "prof", "hab", "ul", "nr", "tel", "godz", "r", "im", "np", "tj", "ok", "ds", "m", "in", "św", "pt", "tzw", "itd", "itp",
    "al", "pl", "ks", "wg", "zob", "str", "s", "tys", "mln", "zł", "gr", "kl", "ww", "wew", "os", "min", "max", "ur", "zm", "dot", "pn",
];

/// Split off the first complete sentence of a growing text: `(sentence, rest)`. Abbreviations and numbers ("ul.",
/// "21.05") do not end a sentence. `None` until one is complete.
pub fn next_sentence(buf: &str, finished: bool) -> Option<(String, String)> {
    for m in regex!(r"([.!?…]+[\x{22}”)]?)(\s+|$)").captures_iter(buf).filter_map(|m| m.ok()) {
        let (all, mark) = (m.get(0)?, m.get(1)?.as_str());
        let word = crate::text::words(&buf[..all.start()].rsplit(char::is_whitespace).next().unwrap_or("").replace(['„', '('], " "))
            .pop()
            .unwrap_or_default()
            .to_lowercase();
        let at_end = all.end() == buf.len();
        if mark == "." && (ABBR.contains(&word.as_str()) || word.chars().all(|c| c.is_ascii_digit()) && !word.is_empty()) && !(finished && at_end) {
            continue;
        }
        if at_end && !finished {
            return None; // more may follow: "4." and then "0"
        }
        if buf[..all.end()].trim().chars().count() < 12 && !at_end {
            continue; // "Tak." alone sounds clipped, say it with the next sentence
        }
        return Some((buf[..all.end()].trim().into(), buf[all.end()..].into()));
    }
    (finished && !buf.trim().is_empty()).then(|| (buf.trim().to_string(), String::new()))
}

pub fn sentences(text: &str) -> Vec<String> {
    let (mut out, mut rest) = (vec![], text.to_string());
    while let Some((s, r)) = next_sentence(&rest, true) {
        out.push(s);
        rest = r;
    }
    out
}

/// Spelling that a Polish voice reads correctly.
pub fn for_speech(text: &str) -> String {
    let t = sub(regex!(r"[\x{1F000}-\x{1FAFF}\x{2600}-\x{27BF}\x{FE0F}]"), text, "");
    let t = sub(regex!(r"https?://\S+|www\.\S+"), &t, "stronę internetową");
    let t = regex!(r"\b(ZSE|UE|PLC|IT|CNC|PDF|SMS|USB|AI|LED|3D|WF)\b")
        .replace_all(&t, |c: &fancy_regex::Captures| match &c[1] {
            "ZSE" => "zet es e",
            "UE" => "u e",
            "PLC" => "pe el ce",
            "IT" => "aj ti",
            "CNC" => "ce en ce",
            "PDF" => "pe de ef",
            "SMS" => "es em es",
            "USB" => "u es be",
            "AI" => "ej aj",
            "LED" => "led",
            "3D" => "trzy de",
            _ => "wu ef",
        })
        .into_owned();
    let t = regex!(r"(\d{4})\s?r\.").replace_all(&t, "$1 roku").into_owned();
    let t = sub(regex!(r"\bgodz\.\s?"), &t, "");
    let t = regex!(r"\b(\d{1,2}):00\b").replace_all(&t, "$1").into_owned();
    let t = regex!(r"\b(\d{1,2}):(\d{2})\b").replace_all(&t, "$1 $2").into_owned();
    let t = sub(regex!(r"[*_#`>|]+"), &t, "").replace(['\u{2013}', '\u{2014}'], ",");
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_respect_abbreviations_and_dates() {
        assert_eq!(
            sentences("Szkoła jest przy ul. Dolnej. Dyrektorem jest mgr inż. Justyna Kunkel. Zapraszamy 21.05 o godz. 8.30!"),
            ["Szkoła jest przy ul. Dolnej.", "Dyrektorem jest mgr inż. Justyna Kunkel.", "Zapraszamy 21.05 o godz. 8.30!"]
        );
        assert_eq!(sentences("Tak. Mamy sześć kierunków."), ["Tak. Mamy sześć kierunków."]);
    }

    #[test]
    fn talk_about_sources_is_replaced_by_the_refusal() {
        let r = Rules::default();
        for s in ["Niestety, w dostępnych mi informacjach nie ma numeru sali.", "W dostępnych informacjach tego nie ma."] {
            assert_eq!(polish(s, &r), r.refusal, "{s}");
        }
        let fine = "Informacje o rekrutacji są dostępne w sekretariacie.";
        assert_eq!(polish(fine, &r), fine);
    }

    #[test]
    fn streaming_waits_for_a_complete_sentence() {
        assert!(next_sentence("Mamy sześć kierunków.", false).is_none());
        let (s, r) = next_sentence("Mamy sześć kierunków. Wybierz", false).unwrap();
        assert_eq!((s.as_str(), r.as_str()), ("Mamy sześć kierunków.", "Wybierz"));
        assert!(next_sentence("Przemysł 4.", false).is_none());
    }

    #[test]
    fn speech_text_spells_out_what_a_voice_misreads() {
        assert_eq!(
            for_speech("**ZSE** działa od 1947 r. w godz. 8:00-15:30, www.zse.pl 🙂"),
            "zet es e działa od 1947 roku w 8-15 30, stronę internetową"
        );
    }
}
