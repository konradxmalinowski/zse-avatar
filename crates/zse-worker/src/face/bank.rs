//! Real-time playback of a motion pack.

use super::{
    life::Rng,
    lp::{Look, SIZE},
    pack::*,
};
use anyhow::{ensure, Context, Result};
use std::{collections::VecDeque, path::Path};
use zse_ipc::Mood;

/// Frames over which one clip melts into another.
const MELT: usize = 7;

pub struct Bank {
    idx: Index,
    data: Vec<u8>,
    mask: Vec<f32>,
    rng: Rng,
    clip: usize,
    at: usize,
    /// Clip and frame that is fading out, and frames left.
    old: Option<(usize, usize, usize)>,
    until: usize,
    mood: Mood,
    cache: VecDeque<((u32, u32), Vec<u8>)>,
}

fn jpeg(b: &[u8]) -> Result<Vec<u8>> {
    let mut d = zune_jpeg::JpegDecoder::new(b);
    d.decode().map_err(|e| anyhow::anyhow!("uszkodzona klatka: {e:?}"))
}

/// Least-squares similarity (a, b, tx, ty) that maps points `p` to `q`: x' = a x - b y + tx, y' = b x + a y + ty.
fn similarity(p: &[[f32; 2]], q: &[[f32; 2]]) -> [f32; 4] {
    let n = p.len() as f32;
    let c = |v: &[[f32; 2]], i: usize| v.iter().map(|x| x[i]).sum::<f32>() / n;
    let (px, py, qx, qy) = (c(p, 0), c(p, 1), c(q, 0), c(q, 1));
    let (mut s, mut a, mut b) = (1e-6, 0.0, 0.0);
    for (u, v) in p.iter().zip(q) {
        let (x, y, z, w) = (u[0] - px, u[1] - py, v[0] - qx, v[1] - qy);
        s += x * x + y * y;
        a += x * z + y * w;
        b += x * w - y * z;
    }
    let (a, b) = (a / s, b / s);
    [a, b, qx - a * px + b * py, qy - b * px - a * py]
}

impl Bank {
    pub fn load(p: &Path, seed: u64) -> Result<Self> {
        let raw = std::fs::read(p).with_context(|| format!("brak paczki ruchu {}", p.display()))?;
        ensure!(raw.len() > 12 && &raw[..8] == MAGIC, "{} nie jest paczką ruchu", p.display());
        let n = u32::from_le_bytes(raw[8..12].try_into()?) as usize;
        let idx: Index = serde_json::from_slice(raw.get(12..12 + n).context("ucięta paczka ruchu")?)?;
        let data = raw[12 + n..].to_vec();
        let last = idx
            .clips
            .iter()
            .flat_map(|c| c.frames.iter().map(|f| &f.jpg).chain(c.keys.iter().flat_map(|k| &k.shapes)))
            .map(|b| b.0 as usize + b.1 as usize)
            .max()
            .unwrap_or(0);
        ensure!(last > 0 && last <= data.len(), "ucięta paczka ruchu");
        let (w, h) = (idx.mouth[2] as usize, idx.mouth[3] as usize);
        let edge = |i: usize, n: usize, f: f32| {
            let d = (i.min(n - 1 - i) as f32 / f).min(1.0);
            d * d * (3.0 - 2.0 * d)
        };
        let mask = (0..w * h).map(|i| edge(i % w, w, 34.0) * edge(i / w, h, 26.0)).collect();
        let mut s = Self { idx, data, mask, rng: Rng::new(seed), clip: 0, at: 0, old: None, until: 0, mood: Mood::Idle, cache: VecDeque::new() };
        s.until = s.length(0);
        Ok(s)
    }

    fn length(&self, clip: usize) -> usize {
        self.idx.clips[clip].frames.len()
    }

    fn blob(&mut self, b: &Blob) -> Result<Vec<u8>> {
        // Consecutive frames use the same lip pictures; keeping the last few decoded halves the work.
        let key = (b.0, b.1);
        if let Some(i) = self.cache.iter().position(|(k, _)| *k == key) {
            let e = self.cache.remove(i).unwrap();
            let v = e.1.clone();
            self.cache.push_back(e);
            return Ok(v);
        }
        let v = jpeg(&self.data[b.0 as usize..(b.0 + b.1) as usize])?;
        if self.cache.len() >= 24 {
            self.cache.pop_front();
        }
        self.cache.push_back((key, v.clone()));
        Ok(v)
    }

    /// Best place to continue in a clip of `mood`: the frame whose head pose, eyes and brows are closest to now.
    fn cut(&mut self, mood: Mood) {
        let now = self.idx.clips[self.clip].frames[self.at].look;
        let cost = |l: &Look| {
            let d = |a: f32, b: f32, w: f32| ((a - b) * w).powi(2);
            d(l.pitch, now.pitch, 1.0)
                + d(l.yaw, now.yaw, 1.2)
                + d(l.roll, now.roll, 1.0)
                + d(l.blink, now.blink, 4.0)
                + d(l.gaze_x, now.gaze_x, 0.35)
                + d(l.gaze_y, now.gaze_y, 0.35)
                + d(l.brow, now.brow, 0.15)
        };
        let mut all: Vec<(f32, usize, usize)> = vec![];
        for (c, clip) in self.idx.clips.iter().enumerate().filter(|(_, c)| c.mood == mood) {
            for (f, frame) in clip.frames.iter().enumerate().take(clip.frames.len().saturating_sub(45)) {
                if c == self.clip && f.abs_diff(self.at) < 40 {
                    continue;
                }
                all.push((cost(&frame.look), c, f));
            }
        }
        if all.is_empty() {
            return;
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        // One of the few best cuts, not always the same one, so the movement does not repeat.
        let good = all.iter().take_while(|x| x.0 < all[0].0 + 0.4).count().min(12);
        let (_, c, f) = all[self.rng.below(good)];
        self.old = Some((self.clip, self.at, MELT));
        (self.clip, self.at) = (c, f);
        let left = self.length(c) - f;
        self.until = f + (50 + self.rng.below(130)).min(left - 1);
    }

    /// A clip frame with the lower face replaced by lip shape (`open`, `wide`).
    fn picture(&mut self, clip: usize, at: usize, open: f32, wide: f32) -> Result<Vec<u8>> {
        let b = self.idx.clips[clip].frames[at].jpg.clone();
        let mut img = self.blob(&b)?;
        if (open.abs() < 0.8 && wide.abs() < 0.5) || self.idx.clips[clip].keys.is_empty() {
            return Ok(img);
        }
        let find = |v: &[f32], x: f32| -> (usize, f32) {
            let x = x.clamp(v[0], v[v.len() - 1]);
            let i = v.windows(2).position(|w| x <= w[1]).unwrap_or(v.len() - 2);
            // Mostly one of the two pictures: an even mix of two lip shapes would look blurred.
            let f = (x - v[i]) / (v[i + 1] - v[i]);
            let f = f * f * (3.0 - 2.0 * f);
            (i, f * f * (3.0 - 2.0 * f))
        };
        let (oi, of) = find(&self.idx.open, open);
        let (wi, wf) = find(&self.idx.wide, wide);
        let nw = self.idx.wide.len();
        let ki = (0..self.idx.clips[clip].keys.len()).min_by_key(|k| self.idx.clips[clip].keys[*k].frame.abs_diff(at)).unwrap();
        let mut sum: Vec<f32> = vec![];
        for (i, a) in [
            (oi * nw + wi, (1.0 - of) * (1.0 - wf)),
            (oi * nw + wi + 1, (1.0 - of) * wf),
            ((oi + 1) * nw + wi, of * (1.0 - wf)),
            ((oi + 1) * nw + wi + 1, of * wf),
        ] {
            if a < 0.02 {
                continue;
            }
            let b = self.idx.clips[clip].keys[ki].shapes[i].clone();
            let p = self.blob(&b)?;
            if sum.is_empty() {
                sum = vec![0.0; p.len() + 1];
            }
            for (s, v) in sum.iter_mut().zip(&p) {
                *s += *v as f32 * a;
            }
            *sum.last_mut().unwrap() += a;
        }
        let total = sum.pop().unwrap();
        // The head moved a little since the key frame: carry the patch along.
        let c = &self.idx.clips[clip];
        let t = similarity(&c.frames[at].kp, &c.frames[c.keys[ki].frame].kp);
        let [mx, my, mw, mh] = self.idx.mouth.map(|v| v as usize);
        for y in my.saturating_sub(6)..(my + mh + 6).min(SIZE) {
            for x in mx.saturating_sub(6)..(mx + mw + 6).min(SIZE) {
                let u = t[0] * x as f32 - t[1] * y as f32 + t[2] - mx as f32;
                let v = t[1] * x as f32 + t[0] * y as f32 + t[3] - my as f32;
                if u < 0.0 || v < 0.0 || u >= (mw - 1) as f32 || v >= (mh - 1) as f32 {
                    continue;
                }
                let (i, j, fu, fv) = (u as usize, v as usize, u.fract(), v.fract());
                let k = j * mw + i;
                let m = self.mask[k];
                if m <= 0.0 {
                    continue;
                }
                let w = [(1.0 - fu) * (1.0 - fv), fu * (1.0 - fv), (1.0 - fu) * fv, fu * fv];
                let o = (y * SIZE + x) * 3;
                for c in 0..3 {
                    let p = (sum[k * 3 + c] * w[0] + sum[(k + 1) * 3 + c] * w[1] + sum[(k + mw) * 3 + c] * w[2] + sum[(k + mw + 1) * 3 + c] * w[3])
                        / total;
                    img[o + c] = (img[o + c] as f32 * (1.0 - m) + p * m + 0.5) as u8;
                }
            }
        }
        Ok(img)
    }

    pub fn step(&mut self, mood: Mood, open: f32, wide: f32) -> Result<Vec<u8>> {
        self.at += 1;
        // Two melts at once would need three pictures; the next cut waits a quarter of a second at most.
        if self.old.is_none() && (mood != self.mood || self.at >= self.until) {
            self.at = self.at.min(self.length(self.clip) - 1);
            self.mood = mood;
            self.cut(mood);
        }
        self.at = self.at.min(self.length(self.clip) - 1);
        let mut img = self.picture(self.clip, self.at, open, wide)?;
        if let Some((c, f, left)) = self.old {
            let f = (f + 1).min(self.length(c) - 1);
            let prev = self.picture(c, f, open, wide)?;
            let a = left as f32 / (MELT + 1) as f32;
            let a = (a * a * (3.0 - 2.0 * a) * 256.0) as u32;
            for (n, o) in img.iter_mut().zip(&prev) {
                *n = ((*n as u32 * (256 - a) + *o as u32 * a) >> 8) as u8;
            }
            self.old = (left > 1).then_some((c, f, left - 1));
        }
        Ok(img)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similarity_recovers_rotation_scale_and_shift() {
        let p = [[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 80.0]];
        let (a, b, x, y) = (0.98, 0.05, 3.0, -4.0);
        let q = p.map(|v: [f32; 2]| [a * v[0] - b * v[1] + x, b * v[0] + a * v[1] + y]);
        let t = similarity(&p, &q);
        for (g, w) in t.iter().zip([a, b, x, y]) {
            assert!((g - w).abs() < 1e-3, "{t:?}");
        }
    }
}
