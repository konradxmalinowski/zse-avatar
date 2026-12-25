//! Piper voices (VITS) with exact phoneme timing for the face.

use crate::{
    rt::{session, Src},
    Args,
};
use anyhow::{bail, ensure, Context, Result};
use espeak_rs_sys as es;
use ndarray::{Array1, Array2};
use ort::{inputs, session::Session, value::Tensor};
use std::{
    collections::HashMap,
    ffi::{c_void, CStr, CString},
    path::Path,
};
use zse_ipc::Phone;

pub struct Tts {
    s: Session,
    ids: HashMap<char, i64>,
    pub rate: u32,
    hop: usize,
    name: String,
}

/// Name of the graph value that holds the duration of every phoneme in frames.
const DURATIONS: &str = "/Ceil_output_0";

/// Make the durations a graph output. In protobuf, repeating an embedded message merges it with the first one, so
/// appending a second `graph` field with one output entry is enough; the weights stay untouched.
fn expose_durations(model: &mut Vec<u8>) {
    let mut value_info = vec![0x0a, DURATIONS.len() as u8]; // ValueInfoProto.name
    value_info.extend(DURATIONS.bytes());
    value_info.extend([0x12, 0x04, 0x0a, 0x02, 0x08, 0x01]); // .type = tensor(float)
    let mut graph = vec![0x62, value_info.len() as u8]; // GraphProto.output
    graph.extend(value_info);
    model.extend([0x3a, graph.len() as u8]); // ModelProto.graph
    model.extend(graph);
}

fn espeak_init(data: &Path) -> Result<()> {
    let p = CString::new(data.to_string_lossy().as_bytes())?;
    // SAFETY: called once, from one thread, with valid NUL-terminated strings.
    unsafe {
        let r = es::espeak_Initialize(es::espeak_AUDIO_OUTPUT_AUDIO_OUTPUT_RETRIEVAL, 0, p.as_ptr(), es::espeakINITIALIZE_DONT_EXIT as i32);
        ensure!(r > 0, "brak danych wymowy espeak-ng w {}", data.display());
        let v = CString::new("pl")?;
        ensure!(es::espeak_SetVoiceByName(v.as_ptr()) == es::espeak_ERROR_EE_OK, "espeak-ng: brak języka polskiego");
    }
    Ok(())
}

/// IPA of one clause.
fn phonemize(text: &str) -> Result<String> {
    let c = CString::new(text.replace('\0', " "))?;
    let mut ptr = c.as_ptr() as *const c_void;
    let mut out = String::new();
    // SAFETY: `ptr` walks through `c`, which outlives the loop; espeak sets it to null at the end of the text.
    unsafe {
        while !ptr.is_null() {
            let r = es::espeak_TextToPhonemes(&mut ptr, es::espeakCHARS_UTF8 as i32, 0x02);
            if !r.is_null() {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(&CStr::from_ptr(r).to_string_lossy());
            }
        }
    }
    // "(en)hello(pl)": language switches are not phonemes.
    let mut clean = String::new();
    let mut depth = 0;
    for ch in out.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = (depth - 1i32).max(0),
            _ if depth == 0 => clean.push(ch),
            _ => {}
        }
    }
    Ok(clean.trim().to_string())
}

/// espeak drops punctuation, but the voice was trained with it: it is what makes pauses and question intonation.
fn clauses(text: &str) -> Vec<(String, Option<char>)> {
    let chars: Vec<char> = text.chars().collect();
    let (mut out, mut cur) = (vec![], String::new());
    for (i, &c) in chars.iter().enumerate() {
        let next_space = chars.get(i + 1).is_none_or(|n| n.is_whitespace() || "\"”)".contains(*n));
        if ".!?,;:…".contains(c) && next_space {
            out.push((std::mem::take(&mut cur), Some(if c == '…' { '.' } else { c })));
        } else {
            cur.push(c);
        }
    }
    if !cur.trim().is_empty() {
        out.push((cur, Some('.')));
    }
    out.retain(|(t, _)| t.chars().any(char::is_alphanumeric));
    out
}

impl Tts {
    pub fn load(a: &Args) -> Result<Self> {
        let dir = a.path("model")?;
        let onnx = std::fs::read_dir(&dir)
            .with_context(|| dir.display().to_string())?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "onnx"))
            .context("brak pliku .onnx głosu")?;
        let cfg: serde_json::Value = serde_json::from_slice(&std::fs::read(onnx.with_extension("onnx.json"))?)?;
        let ids = cfg["phoneme_id_map"]
            .as_object()
            .context("phoneme_id_map")?
            .iter()
            .filter_map(|(k, v)| Some((k.chars().next()?, v[0].as_i64()?)))
            .collect();
        espeak_init(&a.get("espeak").map(Into::into).unwrap_or_else(|| dir.join("espeak-ng-data")))?;
        let mut bytes = std::fs::read(&onnx)?;
        expose_durations(&mut bytes);
        let s = session(Src::Bytes(&bytes), zse_ipc::Device::Cpu, 0, a.num("threads", 2)?)?;
        let mut t = Self {
            s,
            ids,
            rate: cfg["audio"]["sample_rate"].as_u64().unwrap_or(22050) as u32,
            hop: 256,
            name: onnx.file_stem().unwrap_or_default().to_string_lossy().into(),
        };
        t.synth("Cześć.", 1.0)?;
        Ok(t)
    }

    pub fn name(&self) -> String {
        self.name.clone()
    }

    pub fn synth(&mut self, text: &str, speed: f32) -> Result<(Vec<f32>, Vec<Phone>)> {
        let mut seq: Vec<char> = vec![];
        for (t, p) in clauses(text) {
            if !seq.is_empty() {
                seq.push(' ');
            }
            seq.extend(phonemize(&t)?.chars().filter(|c| self.ids.contains_key(c)));
            seq.extend(p.filter(|c| self.ids.contains_key(c)));
        }
        if seq.is_empty() {
            bail!("brak tekstu do wypowiedzenia");
        }
        // ^ _ p1 _ p2 _ ... $
        let mut ids = vec![self.ids[&'^'], 0];
        for c in &seq {
            ids.extend([self.ids[c], 0]);
        }
        ids.push(self.ids[&'$']);
        let n = ids.len();
        let (pcm, dur) = {
            let o = self.s.run(inputs![
                "input" => Tensor::from_array(Array2::from_shape_vec((1, n), ids)?)?,
                "input_lengths" => Tensor::from_array(Array1::from_elem(1, n as i64))?,
                "scales" => Tensor::from_array(Array1::from(vec![0.5f32, 1.0 / speed.clamp(0.5, 2.0), 0.333]))?])?;
            (o["output"].try_extract_tensor::<f32>()?.1.to_vec(), o[DURATIONS].try_extract_tensor::<f32>()?.1.to_vec())
        };
        ensure!(dur.len() == n, "durations do not match phonemes");
        let sec = self.hop as f32 / self.rate as f32;
        let mut at = (dur[0] + dur[1]) * sec;
        let mut phones: Vec<Phone> = vec![];
        for (i, c) in seq.iter().enumerate() {
            let d = (dur[2 + 2 * i] + dur[3 + 2 * i]) * sec;
            phones.push(Phone { p: c.to_string(), t0: at, t1: at + d, e: 0.0 });
            at += d;
        }
        for p in &mut phones {
            let (a, b) = ((p.t0 * self.rate as f32) as usize, ((p.t1 * self.rate as f32) as usize).min(pcm.len()));
            p.e = if b > a { (pcm[a..b].iter().map(|x| x * x).sum::<f32>() / (b - a) as f32).sqrt() } else { 0.0 };
        }
        let top = phones.iter().map(|p| p.e).fold(1e-6, f32::max);
        phones.iter_mut().for_each(|p| p.e /= top);
        Ok((pcm, phones))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clauses_keep_punctuation_and_decimal_numbers() {
        let c = clauses("Cześć! Kurs trwa 1,5 roku, tak? No");
        assert_eq!(c.iter().map(|x| x.0.trim()).collect::<Vec<_>>(), ["Cześć", "Kurs trwa 1,5 roku", "tak", "No"]);
        assert_eq!(c.iter().map(|x| x.1.unwrap()).collect::<String>(), "!,?.");
        assert!(clauses(" ... ").is_empty());
    }
}
