//! Speech recognition with NVIDIA Parakeet TDT 0.6b v3 (25 European languages, Polish included) and Silero VAD.

use crate::{
    mel::{Mel, N_MEL},
    rt::{session, session_with, Src},
    Args,
};
use anyhow::{ensure, Context, Result};
use ndarray::{Array1, Array2, Array3, ArrayView3, Axis};
use ort::{inputs, session::Session, value::Tensor};

pub struct Asr {
    enc: Session,
    dec: Session,
    join: Session,
    mel: Mel,
    tokens: Vec<String>,
    name: String,
}

/// Frames the duration outputs stand for.
const DURATIONS: [usize; 5] = [0, 1, 2, 3, 4];

impl Asr {
    pub fn load(a: &Args) -> Result<Self> {
        let dir = a.path("model")?;
        let threads = a.num("threads", 4)?;
        let dev = a.device()?;
        let gpu = a.num("gpu", 0)?;
        let lean = a.get("lean") == Some("1");
        let open = |f: &str, d, t| session_with(Src::File(&dir.join(f)), d, gpu, t, lean);
        let tokens = std::fs::read_to_string(dir.join("tokens.txt"))
            .context("tokens.txt")?
            .lines()
            .map(|l| l.rsplit_once(' ').map_or(l, |x| x.0).to_string())
            .collect();
        let mut s = Self {
            enc: open("encoder.int8.onnx", dev, threads)?,
            dec: open("decoder.int8.onnx", zse_ipc::Device::Cpu, 1)?,
            join: open("joiner.int8.onnx", zse_ipc::Device::Cpu, 1)?,
            mel: Mel::new(),
            tokens,
            name: "parakeet-tdt-0.6b-v3".into(),
        };
        s.transcribe(&vec![0.0; 16000])?; // the first run allocates; do it before a visitor waits for it
        Ok(s)
    }

    pub fn name(&self) -> String {
        self.name.clone()
    }

    fn predict(&mut self, token: i32, h: &Array3<f32>, c: &Array3<f32>) -> Result<(Array3<f32>, Array3<f32>, Array3<f32>)> {
        let o = self.dec.run(inputs![
            Tensor::from_array(Array2::from_elem((1, 1), token))?,
            Tensor::from_array(Array1::from_elem(1, 1i32))?,
            Tensor::from_array(h.clone())?,
            Tensor::from_array(c.clone())?
        ])?;
        let g = |i: usize| -> Result<Array3<f32>> { Ok(o[i].try_extract_array::<f32>()?.to_owned().into_dimensionality()?) };
        Ok((g(0)?, g(2)?, g(3)?))
    }

    pub fn transcribe(&mut self, pcm: &[f32]) -> Result<String> {
        if pcm.len() < 1600 {
            return Ok(String::new());
        }
        let (f, n) = self.mel.compute(pcm);
        let enc: Array3<f32> = {
            let o = self.enc.run(inputs![
                Tensor::from_array(ndarray::Array::from_shape_vec((1, N_MEL, n), f)?)?,
                Tensor::from_array(Array1::from_elem(1, n as i64))?
            ])?;
            o[0].try_extract_array::<f32>()?.to_owned().into_dimensionality()?
        };
        let blank = self.tokens.len() - 1;
        let (mut h, mut c) = (Array3::zeros((2, 1, 640)), Array3::zeros((2, 1, 640)));
        let (mut dec, mut nh, mut nc) = self.predict(blank as i32, &h, &c)?;
        let (mut t, mut same, mut text) = (0usize, 0, String::new());
        while t < enc.len_of(Axis(2)) {
            let frame: ArrayView3<f32> = enc.slice(ndarray::s![.., .., t..t + 1]);
            let (k, dur) = {
                let o = self.join.run(inputs![Tensor::from_array(frame.to_owned())?, Tensor::from_array(dec.clone())?])?;
                let (_, l) = o[0].try_extract_tensor::<f32>()?;
                ensure!(l.len() == blank + 1 + DURATIONS.len(), "unexpected joiner output {}", l.len());
                let best = |s: &[f32]| s.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
                (best(&l[..=blank]), DURATIONS[best(&l[blank + 1..])])
            };
            if k != blank {
                text.push_str(&self.tokens[k]);
                (h, c) = (nh, nc);
                (dec, nh, nc) = self.predict(k as i32, &h, &c)?;
                same += 1;
            }
            let step = if k == blank { dur.max(1) } else { dur };
            // More than ten tokens on one frame is a decoding loop, never speech.
            if step > 0 || same > 10 {
                t += step.max(1);
                same = 0;
            }
        }
        Ok(text.replace('▁', " ").trim().to_string())
    }
}

pub struct Vad {
    s: Session,
    h: Array3<f32>,
    c: Array3<f32>,
}

impl Vad {
    pub fn load(a: &Args) -> Result<Self> {
        Ok(Self {
            s: session(Src::File(&a.path("model")?.join("silero_vad.onnx")), zse_ipc::Device::Cpu, 0, 1)?,
            h: Array3::zeros((2, 1, 64)),
            c: Array3::zeros((2, 1, 64)),
        })
    }
    pub fn reset(&mut self) {
        self.h.fill(0.0);
        self.c.fill(0.0);
    }
    /// One speech probability per 512 samples.
    pub fn feed(&mut self, pcm: &[f32]) -> Result<Vec<f32>> {
        let mut out = vec![];
        for b in pcm.as_chunks::<512>().0 {
            let o = self.s.run(inputs![
                Tensor::from_array(Array2::from_shape_vec((1, 512), b.to_vec())?)?,
                Tensor::from_array(self.h.clone())?,
                Tensor::from_array(self.c.clone())?
            ])?;
            out.push(o[0].try_extract_tensor::<f32>()?.1[0]);
            let (h, c) = (o[1].try_extract_array::<f32>()?.to_owned(), o[2].try_extract_array::<f32>()?.to_owned());
            drop(o);
            self.h = h.into_dimensionality()?;
            self.c = c.into_dimensionality()?;
        }
        Ok(out)
    }
}
