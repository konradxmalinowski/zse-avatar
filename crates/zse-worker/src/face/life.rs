//! What makes a face look alive between and during sentences: head movement measured on people, blinking, gaze,
//! brows, and lips driven by the real timing of the spoken phonemes.

use super::lp::Look;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;
use zse_ipc::{Mood, Phone};

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 24) & 0xff_ffff) as f32 / 0x100_0000 as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f32) as usize).min(n.saturating_sub(1))
    }
}

#[derive(Deserialize)]
pub struct Motion {
    pub fps: f32,
    pub idle: Vec<Vec<[f32; 3]>>,
    pub talk: Vec<Vec<[f32; 3]>>,
}

pub fn load_motion(p: &Path) -> Result<Motion> {
    serde_json::from_slice(&std::fs::read(p).with_context(|| p.display().to_string())?).context("motion.json")
}

/// Lip targets of a phoneme: jaw opening, lip width, how strongly it insists on them.
fn viseme(p: char) -> Option<(f32, f32, f32)> {
    Some(match p {
        'a' => (50.0, 1.0, 1.0),
        'ɛ' | 'e' => (36.0, 4.0, 1.0),
        'ɔ' | 'o' => (40.0, -6.0, 1.0),
        'u' | 'ʊ' => (15.0, -10.0, 1.2),
        'i' => (15.0, 8.0, 1.0),
        'ɨ' | 'ɪ' => (20.0, 4.0, 0.9),
        'j' => (15.0, 6.0, 0.6),
        'w' => (15.0, -8.0, 0.9),
        'p' | 'b' | 'm' => (-8.0, 0.0, 3.0),
        'f' | 'v' => (4.0, 1.0, 2.0),
        's' | 'z' | 't' | 'd' | 'n' | 'l' | 'ʦ' => (15.0, 3.0, 0.7),
        'ʃ' | 'ʒ' | 'ʂ' | 'ʐ' => (17.0, -7.0, 1.0),
        'ɕ' | 'ʑ' | 'ɲ' => (14.0, 1.0, 0.7),
        'r' | 'ɾ' | 'ɹ' => (19.0, 0.0, 0.5),
        'k' | 'ɡ' | 'g' | 'x' | 'h' | 'ŋ' | 'c' | 'ɟ' => (21.0, 0.0, 0.4),
        '.' | '!' | '?' | ',' | ';' | ':' => (0.0, 0.0, 1.0),
        _ => return None, // stress marks, spaces, length: no lip shape of their own
    })
}

/// Lip shape at `t` seconds. Neighbouring phonemes overlap (coarticulation): every one pulls the lips towards its
/// target with a weight that fades with distance, and rounding reaches further than jaw opening.
pub fn lips(phones: &[Phone], t: f32) -> (f32, f32) {
    // At rest before the first sound and after the last one.
    let (mut so, mut wo, mut sw, mut ww) = (0.0, 0.02, 0.0, 0.05);
    for p in phones {
        let mid = (p.t0 + p.t1) * 0.5;
        if (t - mid).abs() > 0.6 {
            continue;
        }
        let Some((open, wide, dom)) = p.p.chars().next().and_then(viseme) else { continue };
        let half = (p.t1 - p.t0) * 0.5;
        let d = ((t - mid).abs() - half * 0.5).max(0.0);
        let loud = if open > 0.0 { 0.82 + 0.45 * p.e } else { 1.0 };
        let a = dom * (-(d / 0.038).powi(2)).exp() + 1e-4;
        so += a * open * loud;
        wo += a;
        let b = dom * (-(d / 0.07).powi(2)).exp();
        sw += b * wide;
        ww += b;
    }
    (so / wo, sw / ww)
}

/// Eyes, brows and smile. Advances one frame per call.
pub struct Life {
    rng: Rng,
    t: f32,
    blink_at: f32,
    look_at: f32,
    gaze: [f32; 2],
    goal: [f32; 2],
    smile: f32,
    brow: f32,
    nod_at: f32,
}

/// Lids close fast and open slowly.
fn blink_curve(dt: f32) -> f32 {
    if !(0.0..0.34).contains(&dt) {
        0.0
    } else if dt < 0.09 {
        (dt / 0.09).powf(1.3)
    } else if dt < 0.13 {
        1.0
    } else {
        let x = 1.0 - (dt - 0.13) / 0.21;
        x * x * (3.0 - 2.0 * x)
    }
}

impl Life {
    pub fn new(seed: u64) -> Self {
        Self { rng: Rng::new(seed), t: 0.0, blink_at: 1.6, look_at: 0.8, gaze: [0.0; 2], goal: [0.0; 2], smile: 0.12, brow: 0.0, nod_at: 2.0 }
    }

    pub fn step(&mut self, dt: f32, mood: Mood, accent: f32, l: &mut Look) {
        self.t += dt;
        if self.t > self.blink_at + 0.34 {
            // People blink every 2 to 6 seconds, now and then twice in a row.
            let gap = if self.rng.unit() < 0.12 { 0.12 } else { 1.7 + 4.6 * self.rng.unit().powi(2) + 0.6 * self.rng.unit() };
            self.blink_at = self.t + gap;
        }
        l.blink = blink_curve(self.t - self.blink_at);
        if self.t > self.look_at {
            let r = &mut self.rng;
            (self.goal, self.look_at) = match mood {
                Mood::Think => ([r.range(4.0, 7.0) * if r.unit() < 0.7 { -1.0 } else { 1.0 }, r.range(2.0, 6.0)], self.t + r.range(0.9, 1.8)),
                Mood::Listen => ([r.range(-0.8, 0.8), r.range(-0.5, 0.5)], self.t + r.range(0.9, 2.2)),
                Mood::Talk if r.unit() < 0.16 => ([r.range(-4.0, 4.0), r.range(-1.5, 2.0)], self.t + r.range(0.35, 0.8)),
                Mood::Idle if r.unit() < 0.22 => ([r.range(-5.0, 5.0), r.range(-2.0, 1.5)], self.t + r.range(0.6, 1.6)),
                _ => ([r.range(-1.0, 1.0), r.range(-0.6, 0.6)], self.t + r.range(0.7, 2.4)),
            };
        }
        // A saccade takes two or three frames.
        let k = 1.0 - (-dt / 0.028).exp();
        for i in 0..2 {
            self.gaze[i] += (self.goal[i] - self.gaze[i]) * k;
        }
        (l.gaze_x, l.gaze_y) = (self.gaze[0], self.gaze[1]);
        let (smile, brow) = match mood {
            Mood::Idle => (0.16, 0.0),
            Mood::Listen => (0.24, 2.2),
            Mood::Think => (0.04, -2.0),
            Mood::Talk => (0.12, 0.8 + 5.0 * accent),
        };
        self.smile += (smile - self.smile) * (1.0 - (-dt / 0.35).exp());
        self.brow += (brow - self.brow) * (1.0 - (-dt / 0.12).exp());
        l.smile = self.smile;
        l.brow = self.brow;
        if mood == Mood::Listen {
            if self.t > self.nod_at + 0.8 {
                self.nod_at = self.t + self.rng.range(1.6, 4.5);
            }
            let x = (self.t - self.nod_at) / 0.8;
            if (0.0..1.0).contains(&x) {
                l.pitch += 1.9 * (std::f32::consts::PI * x).sin().powi(2) * (1.0 - 0.35 * x);
            }
        }
    }
}

/// 0..1 around loud stressed vowels: brows and head follow the rhythm of the sentence.
pub fn accent(phones: &[Phone], t: f32) -> f32 {
    let mut best: f32 = 0.0;
    for w in phones.windows(2) {
        if w[0].p == "ˈ" && w[1].e > 0.62 {
            let mid = (w[1].t0 + w[1].t1) * 0.5;
            best = best.max((w[1].e - 0.62) / 0.38 * (-((t - mid) / 0.13).powi(2)).exp());
        }
    }
    best
}

/// Endless head movement out of the recorded pieces. Jumps between pieces are absorbed over about a second, so the
/// path never repeats and never snaps.
pub struct Head {
    m: Motion,
    rng: Rng,
    talk: bool,
    seq: usize,
    pos: f32,
    until: f32,
    offset: [f32; 3],
    last: [f32; 3],
    mirror: f32,
}

impl Head {
    pub fn new(m: Motion, seed: u64) -> Self {
        let mut h =
            Self { m, rng: Rng::new(seed ^ 0x9e37_79b9), talk: false, seq: 0, pos: 0.0, until: 0.0, offset: [0.0; 3], last: [0.0; 3], mirror: 1.0 };
        h.jump(false);
        h.offset = [0.0; 3];
        h
    }

    fn pool(&self) -> &Vec<Vec<[f32; 3]>> {
        if self.talk {
            &self.m.talk
        } else {
            &self.m.idle
        }
    }

    fn sample(&self) -> [f32; 3] {
        let s = &self.pool()[self.seq];
        let i = (self.pos as usize).min(s.len() - 1);
        let j = (i + 1).min(s.len() - 1);
        let f = self.pos.fract();
        let v: [f32; 3] = std::array::from_fn(|k| s[i][k] * (1.0 - f) + s[j][k] * f);
        [v[0], v[1] * self.mirror, v[2] * self.mirror]
    }

    fn jump(&mut self, talk: bool) {
        self.talk = talk;
        self.seq = self.rng.below(self.pool().len());
        let len = self.pool()[self.seq].len() as f32;
        self.pos = self.rng.range(0.0, (len - 50.0).max(0.0));
        self.until = (self.pos + self.rng.range(60.0, 180.0)).min(len - 2.0);
        self.mirror = if self.rng.unit() < 0.5 { -1.0 } else { 1.0 };
        let now = self.sample();
        self.offset = std::array::from_fn(|k| self.last[k] - now[k]);
    }

    pub fn step(&mut self, dt: f32, talk: bool, l: &mut Look) {
        self.pos += dt * self.m.fps;
        if talk != self.talk || self.pos >= self.until {
            self.jump(talk);
        }
        let k = (-dt / 0.4).exp();
        let s = self.sample();
        for i in 0..3 {
            self.offset[i] *= k;
            self.last[i] = s[i] + self.offset[i];
        }
        l.pitch += self.last[0];
        l.yaw += self.last[1];
        l.roll += self.last[2];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ph(p: &str, t0: f32, t1: f32) -> Phone {
        Phone { p: p.into(), t0, t1, e: 1.0 }
    }

    #[test]
    fn lips_close_on_m_and_open_on_a() {
        let s = [ph("m", 0.1, 0.18), ph("a", 0.18, 0.32), ph("m", 0.32, 0.40), ph("a", 0.40, 0.55)];
        assert!(lips(&s, 0.14).0 < 5.0, "{:?}", lips(&s, 0.14));
        assert!(lips(&s, 0.25).0 > 30.0, "{:?}", lips(&s, 0.25));
        assert!(lips(&s, 0.36).0 < 8.0, "{:?}", lips(&s, 0.36));
        assert!(lips(&s, 2.0).0.abs() < 1.0);
    }

    #[test]
    fn rounding_starts_before_the_rounded_vowel() {
        let s = [ph("s", 0.0, 0.1), ph("u", 0.1, 0.25)];
        assert!(lips(&s, 0.17).1 < -7.0);
        assert!(lips(&s, 0.08).1 < 0.0);
    }

    #[test]
    fn head_path_has_no_jumps() {
        let m: Motion = serde_json::from_str(include_str!("../../../../assets/motion.json")).unwrap();
        let mut h = Head::new(m, 5);
        let mut prev: Option<Look> = None;
        for i in 0..5000 {
            let mut l = Look::default();
            h.step(0.04, (i / 400) % 2 == 1, &mut l);
            if let Some(p) = prev {
                assert!((l.pitch - p.pitch).abs() < 1.6 && (l.yaw - p.yaw).abs() < 1.6, "frame {i}");
            }
            assert!(l.pitch.abs() < 9.0 && l.yaw.abs() < 9.0);
            prev = Some(l);
        }
    }

    #[test]
    fn eyes_blink_at_a_human_rate() {
        let (mut life, mut n, mut was) = (Life::new(3), 0, false);
        for _ in 0..25 * 120 {
            let mut l = Look::default();
            life.step(0.04, Mood::Idle, 0.0, &mut l);
            let shut = l.blink > 0.8;
            n += (shut && !was) as u32;
            was = shut;
        }
        assert!((20..=60).contains(&n), "{n} blinks in two minutes");
    }
}
