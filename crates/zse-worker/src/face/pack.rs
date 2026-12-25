//! Motion pack: pictures rendered in advance by the same neural model, for computers that cannot run it live.
//!
//! A pack holds a few clips (head movement, blinking and gaze included) and, for every fifth frame, the lower face in
//! all lip shapes. Playing it back needs only JPEG decoding and blending, which any processor does in real time.
//!
//! Rendering takes hours on one computer, so it is split: `--shard i/n` renders a part, `--merge 1` joins the parts.

use super::{life::*, lp::*};
use crate::Args;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};
use zse_ipc::Mood;

pub const OPEN: [f32; 6] = [-8.0, 0.0, 12.0, 25.0, 40.0, 58.0];
pub const WIDE: [f32; 3] = [-10.0, 0.0, 9.0];
pub const KEY_EVERY: usize = 5;
pub const MAGIC: &[u8; 8] = b"ZSEPACK1";

#[derive(Serialize, Deserialize, Clone)]
pub struct Blob(pub u32, pub u32);

#[derive(Serialize, Deserialize)]
pub struct Frame {
    pub jpg: Blob,
    pub look: Look,
    pub kp: Vec<[f32; 2]>,
}

#[derive(Serialize, Deserialize)]
pub struct Key {
    pub frame: usize,
    /// One patch per lip shape, `OPEN` major, `WIDE` minor.
    pub shapes: Vec<Blob>,
}

#[derive(Serialize, Deserialize)]
pub struct Clip {
    pub mood: Mood,
    pub frames: Vec<Frame>,
    pub keys: Vec<Key>,
}

#[derive(Serialize, Deserialize)]
pub struct Index {
    pub character: String,
    pub mouth: [u32; 4],
    pub open: Vec<f32>,
    pub wide: Vec<f32>,
    pub clips: Vec<Clip>,
}

/// The same looks every time, on every machine that renders a shard.
fn script(m: &Motion) -> Vec<(Mood, Vec<Look>)> {
    let plan: [(Mood, &Vec<[f32; 3]>, usize, u64); 5] = [
        (Mood::Idle, &m.idle[0], 200, 11),
        (Mood::Listen, &m.idle[2], 150, 23),
        (Mood::Think, &m.idle[1], 75, 31),
        (Mood::Talk, &m.talk[0], 230, 41),
        (Mood::Talk, &m.talk[1], 170, 53),
    ];
    plan.into_iter()
        .map(|(mood, path, n, seed)| {
            let mut life = Life::new(seed);
            // Let smile, gaze and brows settle before the first frame.
            for _ in 0..40 {
                life.step(0.04, mood, 0.0, &mut Look::default());
            }
            (
                mood,
                path.iter()
                    .take(n)
                    .map(|p| {
                        let mut l = Look { pitch: p[0], yaw: p[1], roll: p[2], ..Default::default() };
                        life.step(0.04, mood, 0.0, &mut l);
                        l
                    })
                    .collect(),
            )
        })
        .collect()
}

enum Job {
    Frame,
    Shape(f32, f32),
}

fn jobs(clips: &[(Mood, Vec<Look>)]) -> Vec<(usize, usize, Job)> {
    let mut v = vec![];
    for (c, (_, looks)) in clips.iter().enumerate() {
        for f in 0..looks.len() {
            v.push((c, f, Job::Frame));
            if f % KEY_EVERY == 0 {
                for o in OPEN {
                    for w in WIDE {
                        v.push((c, f, Job::Shape(o, w)));
                    }
                }
            }
        }
    }
    v
}

pub fn encode(rgb: &[u8], w: usize, h: usize, q: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(48 << 10);
    let mut e = jpeg_encoder::Encoder::new(&mut out, q);
    e.set_sampling_factor(if q >= 90 { jpeg_encoder::SamplingFactor::F_1_1 } else { jpeg_encoder::SamplingFactor::F_2_2 });
    e.encode(rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb).expect("in-memory JPEG");
    out
}

pub fn crop(rgb: &[u8], r: [u32; 4]) -> Vec<u8> {
    let [x, y, w, h] = r.map(|v| v as usize);
    (y..y + h).flat_map(|row| rgb[(row * SIZE + x) * 3..(row * SIZE + x + w) * 3].iter().copied()).collect()
}

fn part(dir: &Path, i: usize) -> std::path::PathBuf {
    dir.join(format!("{i:05}.jpg"))
}

pub fn build(a: &Args) -> Result<()> {
    let (ch, photo) = load_character(&a.path("character")?)?;
    let motion = load_motion(&a.path("motion")?)?;
    let clips = script(&motion);
    let jobs = jobs(&clips);
    let dir = a.path("parts")?;
    fs::create_dir_all(&dir)?;
    let mut lp = LivePortrait::load(&a.path("model")?, &ch, &photo, a.device()?, 0, a.num("threads", 4)?)?;
    if a.get("merge").is_none() {
        let (i, n) = a.get("shard").unwrap_or("0/1").split_once('/').context("--shard i/n")?;
        let (i, n): (usize, usize) = (i.parse()?, n.parse()?);
        let step: usize = a.num("stride", 1)?; // previews render every n-th job only
        let mine: Vec<usize> = (0..jobs.len()).filter(|j| j % n == i && (j / n) % step == 0).collect();
        eprintln!("{} of {} pictures", mine.len(), jobs.len());
        for (done, j) in mine.iter().enumerate() {
            let out = part(&dir, *j);
            if out.exists() {
                continue;
            }
            let (c, f, job) = &jobs[*j];
            let mut l = clips[*c].1[*f];
            if let Job::Shape(o, w) = job {
                (l.open, l.wide) = (*o, *w);
            }
            let k = lp.target(&l)?;
            let rgb = lp.render(&k)?;
            let jpg = match job {
                Job::Frame => encode(&rgb, SIZE, SIZE, 90),
                Job::Shape(..) => encode(&crop(&rgb, ch.mouth), ch.mouth[2] as usize, ch.mouth[3] as usize, 90),
            };
            // Write then rename: an interrupted run never leaves half a picture behind.
            let tmp = out.with_extension("tmp");
            fs::write(&tmp, jpg)?;
            fs::rename(tmp, out)?;
            if done % 20 == 0 {
                eprintln!("{done}/{}", mine.len());
            }
        }
        return Ok(());
    }
    let mut data = vec![];
    let mut blob = |j: usize| -> Result<Blob> {
        let b = fs::read(part(&dir, j)).with_context(|| format!("picture {j} is missing"))?;
        let r = Blob(data.len() as u32, b.len() as u32);
        data.extend(b);
        Ok(r)
    };
    let mut idx = Index {
        character: ch.name.clone(),
        mouth: ch.mouth,
        open: OPEN.to_vec(),
        wide: WIDE.to_vec(),
        clips: clips.iter().map(|(m, _)| Clip { mood: *m, frames: vec![], keys: vec![] }).collect(),
    };
    for (j, (c, f, job)) in jobs.iter().enumerate() {
        match job {
            Job::Frame => {
                let look = clips[*c].1[*f];
                let kp = lp.target(&look)?.iter().map(|p| [(p[0] + 1.0) * 256.0, (p[1] + 1.0) * 256.0]).collect();
                idx.clips[*c].frames.push(Frame { jpg: blob(j)?, look, kp });
            }
            Job::Shape(..) => {
                let b = blob(j)?;
                let keys = &mut idx.clips[*c].keys;
                if keys.last().is_none_or(|k| k.frame != *f) {
                    keys.push(Key { frame: *f, shapes: vec![] });
                }
                keys.last_mut().unwrap().shapes.push(b);
            }
        }
    }
    ensure!(idx.clips.iter().all(|c| c.keys.iter().all(|k| k.shapes.len() == OPEN.len() * WIDE.len())), "incomplete pack");
    let json = serde_json::to_vec(&idx)?;
    let mut out = MAGIC.to_vec();
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(json);
    out.extend(data);
    fs::write(a.path("out")?, &out)?;
    eprintln!("{} pictures, {:.1} MB", jobs.len(), out.len() as f32 / 1e6);
    Ok(())
}
