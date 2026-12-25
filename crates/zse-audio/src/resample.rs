//! Sample rate conversion with a windowed sinc filter: no aliasing in speech, no dependency.

const HALF: usize = 16;

pub struct Resampler {
    step: f64,
    cut: f64,
    buf: Vec<f32>,
    /// Position of the next output sample in `buf`.
    pos: f64,
    pass: bool,
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        let ratio = to as f64 / from as f64;
        let cut = ratio.min(1.0) * 0.94;
        let pad = Self::reach(cut);
        Self { step: 1.0 / ratio, cut, buf: vec![0.0; pad], pos: pad as f64, pass: from == to }
    }

    fn reach(cut: f64) -> usize {
        (HALF as f64 / cut).ceil() as usize
    }

    pub fn push(&mut self, x: &[f32]) -> Vec<f32> {
        if self.pass {
            return x.to_vec();
        }
        self.buf.extend_from_slice(x);
        let r = Self::reach(self.cut);
        let mut out = Vec::with_capacity((x.len() as f64 / self.step) as usize + 2);
        while self.pos + r as f64 + 1.0 < self.buf.len() as f64 {
            let c = self.pos.floor() as usize;
            let (mut s, mut n) = (0.0, 0.0);
            for i in c + 1 - r..=c + r {
                let t = (i as f64 - self.pos) * self.cut;
                let w = t / HALF as f64;
                if w.abs() < 1.0 {
                    let sinc = if t.abs() < 1e-9 { 1.0 } else { (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t) };
                    let k = sinc * (0.5 + 0.5 * (std::f64::consts::PI * w).cos());
                    s += k * self.buf[i] as f64;
                    n += k;
                }
            }
            out.push((s / n) as f32);
            self.pos += self.step;
        }
        let drop = (self.pos.floor() as usize).saturating_sub(r);
        self.buf.drain(..drop);
        self.pos -= drop as f64;
        out
    }

    /// The tail that waits for samples that will not come.
    pub fn finish(&mut self) -> Vec<f32> {
        if self.pass {
            vec![]
        } else {
            self.push(&vec![0.0; Self::reach(self.cut) + 1])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(f: f32, rate: u32, n: usize) -> Vec<f32> {
        (0..n).map(|i| (2.0 * std::f32::consts::PI * f * i as f32 / rate as f32).sin()).collect()
    }
    fn level(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn length_and_tone_are_kept_and_aliases_removed() {
        for (from, to) in [(22050, 48000), (48000, 16000), (44100, 16000), (16000, 16000)] {
            let mut r = Resampler::new(from, to);
            // In uneven pieces, as a sound card delivers them.
            let x = tone(1000.0, from, from as usize);
            let mut y: Vec<f32> = x.chunks(441).flat_map(|c| r.push(c)).collect();
            y.extend(r.finish());
            assert!((y.len() as i64 - to as i64).abs() < 8, "{from}->{to}: {}", y.len());
            let want = tone(1000.0, to, y.len());
            let err: f32 = y.iter().zip(&want).skip(200).take(to as usize - 600).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(err < 0.02, "{from}->{to}: {err}");
        }
        let mut r = Resampler::new(48000, 16000);
        let y = r.push(&tone(11000.0, 48000, 48000)); // cannot exist at 16 kHz
        assert!(level(&y[200..]) < 0.01, "{}", level(&y[200..]));
    }
}
