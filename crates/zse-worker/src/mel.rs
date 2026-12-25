//! Log-mel features exactly as NeMo computes them for Parakeet (128 slaney mels, 25 ms Hann window, 10 ms hop,
//! 0.97 pre-emphasis, per-feature normalisation).

use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use std::sync::Arc;

const N_FFT: usize = 512;
const WIN: usize = 400;
const HOP: usize = 160;
pub const N_MEL: usize = 128;

pub struct Mel {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    bank: Vec<(usize, Vec<f32>)>,
}

fn hz_to_mel(f: f32) -> f32 {
    if f < 1000.0 {
        f * 3.0 / 200.0
    } else {
        15.0 + (f / 1000.0).ln() * 27.0 / 6.4f32.ln()
    }
}

fn mel_to_hz(m: f32) -> f32 {
    if m < 15.0 {
        m * 200.0 / 3.0
    } else {
        1000.0 * ((m - 15.0) * 6.4f32.ln() / 27.0).exp()
    }
}

impl Mel {
    pub fn new() -> Self {
        let mut window = vec![0.0; N_FFT];
        let pad = (N_FFT - WIN) / 2;
        for i in 0..WIN {
            window[pad + i] = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (WIN - 1) as f32).cos();
        }
        let top = hz_to_mel(8000.0);
        let edges: Vec<f32> = (0..N_MEL + 2).map(|i| mel_to_hz(top * i as f32 / (N_MEL + 1) as f32)).collect();
        let hz = |k: usize| k as f32 * 16000.0 / N_FFT as f32;
        let bank = (0..N_MEL)
            .map(|m| {
                let (a, b, c) = (edges[m], edges[m + 1], edges[m + 2]);
                let norm = 2.0 / (c - a);
                let w: Vec<f32> = (0..=N_FFT / 2).map(|k| ((hz(k) - a) / (b - a)).min((c - hz(k)) / (c - b)).max(0.0) * norm).collect();
                let first = w.iter().position(|x| *x > 0.0).unwrap_or(0);
                let last = w.iter().rposition(|x| *x > 0.0).unwrap_or(0);
                (first, w[first..=last].to_vec())
            })
            .collect();
        Self { fft: FftPlanner::new().plan_fft_forward(N_FFT), window, bank }
    }

    /// Returns (features in [mel][frame] order, number of frames).
    pub fn compute(&self, pcm: &[f32]) -> (Vec<f32>, usize) {
        let mut x = Vec::with_capacity(pcm.len() + N_FFT);
        x.resize(N_FFT / 2, 0.0);
        x.extend(pcm.iter().enumerate().map(|(i, s)| if i == 0 { *s } else { s - 0.97 * pcm[i - 1] }));
        x.resize(x.len() + N_FFT / 2, 0.0);
        let frames = pcm.len() / HOP + 1;
        let valid = (pcm.len() / HOP).max(2);
        let mut out = vec![0.0; N_MEL * frames];
        let mut buf = vec![Complex32::default(); N_FFT];
        for f in 0..frames {
            for i in 0..N_FFT {
                buf[i] = Complex32::new(x.get(f * HOP + i).copied().unwrap_or(0.0) * self.window[i], 0.0);
            }
            self.fft.process(&mut buf);
            for (m, (first, w)) in self.bank.iter().enumerate() {
                let e: f32 = w.iter().enumerate().map(|(i, w)| w * buf[first + i].norm_sqr()).sum();
                out[m * frames + f] = (e + 2f32.powi(-24)).ln();
            }
        }
        for row in out.chunks_mut(frames) {
            let n = valid.min(frames) as f32;
            let mean = row[..n as usize].iter().sum::<f32>() / n;
            let var = row[..n as usize].iter().map(|v| (v - mean).powi(2)).sum::<f32>() / (n - 1.0).max(1.0);
            let std = var.sqrt() + 1e-5;
            for (i, v) in row.iter_mut().enumerate() {
                *v = if i < n as usize { (*v - mean) / std } else { 0.0 };
            }
        }
        (out, frames)
    }
}
