//! From microphone samples to utterances, and from recognised text to words worth answering.

use crate::{
    regex,
    text::{fold, has, sub, words},
};
use std::collections::{HashSet, VecDeque};

pub const RATE: usize = 16000;
/// Samples per voice-activity decision (32 ms).
pub const BLOCK: usize = 512;
/// Quieter recordings contain no speech.
pub const MIN_RMS: f32 = 0.004;
const START: f32 = 0.6;
const STOP: f32 = 0.45;
/// Silence that ends a sentence.
const SILENCE: usize = RATE * 700 / 1000;
const MIN_SPEECH: usize = RATE * 450 / 1000;
const MAX_SPEECH: usize = RATE * 20;
const PREROLL: usize = RATE * 3 / 10;

pub fn rms(a: &[f32]) -> f32 {
    if a.is_empty() {
        0.0
    } else {
        (a.iter().map(|x| x * x).sum::<f32>() / a.len() as f32).sqrt()
    }
}

#[derive(Debug, PartialEq)]
pub enum Heard {
    Start,
    /// Enough speech to consider interrupting the avatar.
    Barge(Vec<f32>),
    Noise,
    Utterance(Vec<f32>),
}

/// Hands-free listening: cuts the sound into utterances using speech probabilities.
#[derive(Default)]
pub struct Segmenter {
    pre: VecDeque<f32>,
    speech: Vec<f32>,
    active: bool,
    voiced: usize,
    quiet: usize,
    barges: usize,
}

impl Segmenter {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// `block` is [`BLOCK`] samples long, `p` the probability that it contains speech.
    pub fn feed(&mut self, block: &[f32], p: f32) -> Vec<Heard> {
        let mut out = vec![];
        if !self.active {
            if p < START {
                self.pre.extend(block);
                let extra = self.pre.len().saturating_sub(PREROLL);
                self.pre.drain(..extra);
                return out;
            }
            self.active = true;
            self.speech = self.pre.drain(..).collect();
            (self.voiced, self.quiet, self.barges) = (0, 0, 0);
            out.push(Heard::Start);
        }
        self.speech.extend_from_slice(block);
        if p >= STOP {
            self.voiced += block.len();
            self.quiet = 0;
        } else {
            self.quiet += block.len();
        }
        // Checked twice, in case the first piece was too short to understand.
        if self.barges < 2 && self.voiced >= [RATE * 4 / 10, RATE][self.barges] {
            self.barges += 1;
            out.push(Heard::Barge(self.speech.clone()));
        }
        if self.quiet >= SILENCE || self.speech.len() >= MAX_SPEECH {
            self.active = false;
            let s = std::mem::take(&mut self.speech);
            out.push(if self.voiced >= MIN_SPEECH { Heard::Utterance(s) } else { Heard::Noise });
        }
        out
    }
}

/// The avatar's own voice coming back through the microphone: most words are its own.
pub fn is_echo(text: &str, spoken: &str) -> bool {
    let w: Vec<String> = words(&text.to_lowercase()).into_iter().filter(|w| w.chars().count() > 2).collect();
    if w.is_empty() || spoken.is_empty() {
        return false;
    }
    let own: HashSet<String> = words(&spoken.to_lowercase()).into_iter().collect();
    w.iter().filter(|x| own.contains(*x)).count() as f32 / w.len() as f32 >= 0.6
}

/// Clean up a transcript. Empty when it holds nothing to answer.
pub fn clean(text: &str) -> String {
    // The recogniser spells the school's acronym the way it sounds.
    let t = sub(regex!(r"(?i)\bz(et|ed)?[ -]?[ei]s[ -]?[ei]\b|\bzetese\b"), text, "ZSE");
    // The patron's name is rare outside this school and comes out as "Stasic", "Stasicz" or "Staszyc".
    let t = regex!(r"(?i)\bsta(?:s|sz|ś)[iy]cz?(a|em|owi|u|ie)?\b").replace_all(&t, "Staszic$1").into_owned();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    // Hesitation sounds alone are not a question.
    if has(regex!(r"(?i)^[\s.,!?]*((e+|y+|m+|a+|hm+|mhm|aha|yhm|uhm|no|tak|ok|okej)[\s.,!?]*)*$"), &t) {
        return String::new();
    }
    // "tak, tak, tak, tak, tak": a decoding loop on noise.
    let w = words(&fold(&t));
    if w.len() >= 5 && w.iter().collect::<HashSet<_>>().len() == 1 {
        return String::new();
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut Segmenter, p: f32, ms: usize) -> Vec<Heard> {
        (0..ms * RATE / 1000 / BLOCK).flat_map(|_| s.feed(&[0.1; BLOCK], p)).collect()
    }

    #[test]
    fn one_sentence_gives_one_utterance_with_its_beginning() {
        let mut s = Segmenter::default();
        assert!(run(&mut s, 0.05, 1000).is_empty());
        let mut ev = run(&mut s, 0.9, 1500);
        ev.extend(run(&mut s, 0.1, 400)); // a pause inside the sentence
        ev.extend(run(&mut s, 0.9, 500));
        ev.extend(run(&mut s, 0.1, 900));
        assert_eq!(ev[0], Heard::Start);
        assert_eq!(ev.iter().filter(|e| matches!(e, Heard::Barge(_))).count(), 2);
        let Heard::Utterance(u) = ev.last().unwrap() else { panic!("{ev:?}") };
        assert!(u.len() > RATE * 24 / 10 + PREROLL - BLOCK, "{}", u.len());
    }

    #[test]
    fn a_click_is_noise_and_endless_sound_is_cut() {
        let mut s = Segmenter::default();
        run(&mut s, 0.9, 100);
        assert_eq!(run(&mut s, 0.0, 900).last(), Some(&Heard::Noise));
        assert!(run(&mut s, 0.9, 21_000).iter().any(|e| matches!(e, Heard::Utterance(_))));
    }

    #[test]
    fn transcripts_are_cleaned() {
        assert_eq!(clean("Gdzie jest zet es e?"), "Gdzie jest ZSE?");
        assert_eq!(clean("Czy Stasic był księdzem? Opowiedz o Staszycu."), "Czy Staszic był księdzem? Opowiedz o Staszicu.");
        assert_eq!(clean("Yyy..."), "");
        assert_eq!(clean("tak tak tak tak tak"), "");
        assert_eq!(clean(" Kim był  Staszic? "), "Kim był Staszic?");
        assert!(is_echo("w technikum kształcimy", "W technikum kształcimy w sześciu zawodach"));
        assert!(!is_echo("a ile to trwa", "W technikum kształcimy w sześciu zawodach"));
    }
}
