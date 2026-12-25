//! Sentence embeddings (mmlw-retrieval-roberta-base): CLS vector, unit length.

use crate::{rt::{session, Src}, Args};
use anyhow::Result;
use ndarray::Array2;
use ort::{inputs, session::Session, value::Tensor};
use tokenizers::{Tokenizer, TruncationParams};

pub struct Embedder {
    s: Session,
    t: Tokenizer,
}

impl Embedder {
    pub fn load(a: &Args) -> Result<Self> {
        let dir = a.path("model")?;
        let mut t = Tokenizer::from_file(dir.join("tokenizer.json")).map_err(|e| anyhow::anyhow!("tokenizer: {e}"))?;
        t.with_truncation(Some(TruncationParams { max_length: 512, ..Default::default() })).map_err(|e| anyhow::anyhow!("{e}"))?;
        t.with_padding(None);
        let mut s = Self { s: session(Src::File(&dir.join("model.onnx")), zse_ipc::Device::Cpu, 0, a.num("threads", 2)?)?, t };
        s.embed(&["zapytanie: test".into()])?;
        Ok(s)
    }
    pub fn name(&self) -> String {
        "mmlw-retrieval-roberta-base".into()
    }
    pub fn embed(&mut self, texts: &[String]) -> Result<(usize, Vec<f32>)> {
        let (mut dim, mut out) = (0, vec![]);
        for t in texts {
            let e = self.t.encode(t.as_str(), true).map_err(|e| anyhow::anyhow!("{e}"))?;
            let ids: Vec<i64> = e.get_ids().iter().map(|x| *x as i64).collect();
            let n = ids.len();
            let o = self.s.run(inputs![
                "input_ids" => Tensor::from_array(Array2::from_shape_vec((1, n), ids)?)?,
                "attention_mask" => Tensor::from_array(Array2::from_elem((1, n), 1i64))?])?;
            let (shape, v) = o[0].try_extract_tensor::<f32>()?;
            dim = shape[shape.len() - 1] as usize;
            let v = &v[..dim];
            let len = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
            out.extend(v.iter().map(|x| x / len));
        }
        Ok((dim, out))
    }
}
