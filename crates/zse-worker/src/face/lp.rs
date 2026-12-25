//! LivePortrait on ONNX Runtime: one portrait photo, a new photorealistic picture for every head pose and expression.

use crate::rt::{session, Src};
use anyhow::{ensure, Context, Result};
use image::{imageops, RgbImage};
use ndarray::{Array3, Array4, ArrayD};
use ort::{inputs, session::Session, value::Tensor};
use serde::{Deserialize, Serialize};
use std::path::Path;
use zse_ipc::Device;

pub const SIZE: usize = 512;
pub type Kp = [[f32; 3]; 21];

/// Everything that changes on the face, in the units LivePortrait's expression space uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Look {
    /// Head rotation relative to the photo, degrees.
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
    /// Jaw opening (negative presses the lips together).
    pub open: f32,
    /// Lip width: negative rounds the lips, positive spreads them.
    pub wide: f32,
    pub smile: f32,
    /// 0 open, 1 closed.
    pub blink: f32,
    pub gaze_x: f32,
    pub gaze_y: f32,
    pub brow: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Character {
    pub name: String,
    /// Square around the head in the portrait: x, y, side.
    #[serde(rename = "box")]
    pub head: [u32; 3],
    /// Lower face in the rendered 512x512 picture: x, y, width, height.
    pub mouth: [u32; 4],
}

pub fn load_character(dir: &Path) -> Result<(Character, RgbImage)> {
    let c: Character =
        serde_json::from_slice(&std::fs::read(dir.join("character.json")).with_context(|| format!("brak postaci w {}", dir.display()))?)?;
    Ok((c, image::open(dir.join("portrait.jpg"))?.to_rgb8()))
}

pub struct LivePortrait {
    gen: Session,
    stitch: Session,
    feature: ArrayD<f32>,
    source: Kp,
    kp: Kp,
    exp: Kp,
    pose: [f32; 3],
    scale: f32,
    shift: [f32; 2],
}

fn to_kp(a: ArrayD<f32>) -> Result<Kp> {
    ensure!(a.len() == 63, "unexpected key point tensor {:?}", a.shape());
    let v: Vec<f32> = a.iter().copied().collect();
    Ok(std::array::from_fn(|i| std::array::from_fn(|j| v[i * 3 + j])))
}

fn tensor(k: &Kp) -> Result<Tensor<f32>> {
    Ok(Tensor::from_array(Array3::from_shape_vec((1, 21, 3), k.iter().flatten().copied().collect())?)?)
}

fn rotation(p: f32, y: f32, r: f32) -> [[f32; 3]; 3] {
    let (sp, cp) = p.to_radians().sin_cos();
    let (sy, cy) = y.to_radians().sin_cos();
    let (sr, cr) = r.to_radians().sin_cos();
    let mul = |a: [[f32; 3]; 3], b: [[f32; 3]; 3]| -> [[f32; 3]; 3] {
        std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
    };
    let m = mul(
        mul([[cr, -sr, 0.0], [sr, cr, 0.0], [0.0, 0.0, 1.0]], [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]]),
        [[1.0, 0.0, 0.0], [0.0, cp, -sp], [0.0, sp, cp]],
    );
    std::array::from_fn(|i| std::array::from_fn(|j| m[j][i]))
}

/// Offsets of the 21 implicit key points for an expression.
fn expression(l: &Look) -> Kp {
    let mut d = [[0.0f32; 3]; 21];
    let k = 0.001;
    d[19][1] += l.open * k;
    d[19][2] += l.open * k * 0.1;
    d[17][1] -= l.open * k * 0.1;
    let (e, w) = (l.wide.max(0.0) * k, (-l.wide).max(0.0) * k);
    d[20][2] -= e;
    d[20][1] -= e;
    d[14][1] -= e;
    d[14][1] += w;
    d[3][1] -= w * 0.5;
    d[7][1] -= w * 0.5;
    d[17][2] -= w * 0.5;
    let s = l.smile;
    d[20][1] -= s * 0.01;
    d[14][1] -= s * 0.02;
    d[17][1] += s * 0.0065;
    d[17][2] += s * 0.003;
    d[13][1] -= s * 0.00275;
    d[16][1] -= s * 0.00275;
    d[3][1] -= s * 0.0035;
    d[7][1] -= s * 0.0035;
    let b = l.blink * 15.0 * k;
    d[11][1] += b;
    d[15][1] += b;
    d[13][1] -= b * 0.3;
    d[16][1] -= b * 0.3;
    let (a, c) = if l.gaze_x > 0.0 { (0.7, 1.0) } else { (1.0, 0.7) };
    d[11][0] += l.gaze_x * k * a;
    d[15][0] += l.gaze_x * k * c;
    d[11][1] -= l.gaze_y * k;
    d[15][1] -= l.gaze_y * k;
    if l.brow > 0.0 {
        d[1][1] += l.brow * k;
        d[2][1] -= l.brow * k;
    } else {
        d[1][0] -= l.brow * k;
        d[2][0] += l.brow * k;
        d[1][1] += l.brow * k * 0.3;
        d[2][1] -= l.brow * k * 0.3;
    }
    d
}

impl LivePortrait {
    pub fn load(dir: &Path, c: &Character, photo: &RgbImage, dev: Device, gpu: i32, threads: usize) -> Result<Self> {
        let open = |f: &str, d| session(Src::File(&dir.join(f)), d, gpu, threads);
        let [x, y, side] = c.head;
        ensure!(x + side <= photo.width() && y + side <= photo.height(), "character box outside the portrait");
        let crop = imageops::crop_imm(photo, x, y, side, side).to_image();
        let small = imageops::resize(&crop, 256, 256, imageops::FilterType::Triangle);
        let t = Array4::from_shape_fn((1, 3, 256, 256), |(_, c, y, x)| small.get_pixel(x as u32, y as u32)[c] as f32 / 255.0);
        let feature = open("live_portrait_feature_extractor.onnx", Device::Cpu)?.run(inputs![Tensor::from_array(t.clone())?])?[0]
            .try_extract_array::<f32>()?
            .to_owned();
        let mut m = open("live_portrait_motion_extractor.onnx", Device::Cpu)?;
        let o = m.run(inputs![Tensor::from_array(t)?])?;
        let one = |n: &str| -> Result<f32> { Ok(o[n].try_extract_tensor::<f32>()?.1[0]) };
        let shift = o["translation"].try_extract_tensor::<f32>()?.1;
        let mut s = Self {
            pose: [one("pitch")?, one("yaw")?, one("roll")?],
            scale: one("scale")?,
            shift: [shift[0], shift[1]],
            exp: to_kp(o["expression"].try_extract_array::<f32>()?.to_owned())?,
            kp: to_kp(o["motion_points"].try_extract_array::<f32>()?.to_owned())?,
            source: [[0.0; 3]; 21],
            feature,
            gen: open("live_portrait_generator.onnx", dev)?,
            stitch: open("live_portrait_stitcher.onnx", Device::Cpu)?,
        };
        s.source = s.points(&Look::default());
        Ok(s)
    }

    fn points(&self, l: &Look) -> Kp {
        let r = rotation(self.pose[0] + l.pitch, self.pose[1] + l.yaw, self.pose[2] + l.roll);
        let d = expression(l);
        std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let turned: f32 = (0..3).map(|k| self.kp[i][k] * r[k][j]).sum();
                self.scale * (turned + self.exp[i][j] + d[i][j]) + if j < 2 { self.shift[j] } else { 0.0 }
            })
        })
    }

    /// Key points of a look after stitching, which keeps neck and shoulders where they are in the photo.
    pub fn target(&mut self, l: &Look) -> Result<Kp> {
        let x = self.points(l);
        // This export names its inputs the other way round: "source" is the driving pose.
        let o = self.stitch.run(inputs!["source" => tensor(&x)?, "target" => tensor(&self.source)?])?;
        to_kp(o[0].try_extract_array::<f32>()?.to_owned())
    }

    /// Render to RGB, 512x512.
    pub fn render(&mut self, k: &Kp) -> Result<Vec<u8>> {
        let o = self.gen.run(inputs![
            "feature_volume" => Tensor::from_array(self.feature.clone())?,
            "source" => tensor(k)?, "target" => tensor(&self.source)?])?;
        let (_, v) = o[0].try_extract_tensor::<f32>()?;
        let n = SIZE * SIZE;
        ensure!(v.len() == 3 * n, "unexpected picture size");
        let mut out = vec![0u8; 3 * n];
        for i in 0..n {
            for c in 0..3 {
                out[3 * i + c] = (v[c * n + i].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_look_moves_nothing_and_rotation_is_orthonormal() {
        assert!(expression(&Look::default()).iter().flatten().all(|v| *v == 0.0));
        let r = rotation(10.0, -20.0, 5.0);
        for i in 0..3 {
            for j in 0..3 {
                let dot: f32 = (0..3).map(|k| r[i][k] * r[j][k]).sum();
                assert!((dot - if i == j { 1.0 } else { 0.0 }).abs() < 1e-5);
            }
        }
    }
}
