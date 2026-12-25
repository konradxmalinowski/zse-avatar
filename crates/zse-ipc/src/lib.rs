//! Protocol between the application and its worker processes.
//!
//! A message is a JSON header with an optional binary payload:
//! `[u32 json length][u32 payload length][json][payload]`, little endian, over stdin and stdout.
//! Pipes keep every component on this computer: no port is opened. A worker ends when its stdin closes, so it cannot
//! outlive the application, not even after a crash.

use anyhow::{bail, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::io::{Read, Write};

pub const PROTOCOL: u32 = 1;
const MAX_JSON: usize = 16 << 20;
const MAX_BIN: usize = 512 << 20;

/// Write one message and flush it.
pub fn write_msg<W: Write, T: Serialize>(w: &mut W, msg: &T, bin: &[u8]) -> Result<()> {
    let json = serde_json::to_vec(msg)?;
    w.write_all(&(json.len() as u32).to_le_bytes())?;
    w.write_all(&(bin.len() as u32).to_le_bytes())?;
    w.write_all(&json)?;
    w.write_all(bin)?;
    w.flush()?;
    Ok(())
}

/// Read one message. `Ok(None)` means the other side closed the pipe between messages.
pub fn read_msg<R: Read, T: DeserializeOwned>(r: &mut R) -> Result<Option<(T, Vec<u8>)>> {
    let mut head = [0u8; 8];
    let mut got = 0;
    while got < 8 {
        match r.read(&mut head[got..]) {
            Ok(0) if got == 0 => return Ok(None),
            Ok(0) => bail!("pipe closed inside a message header"),
            Ok(n) => got += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e.into()),
        }
    }
    let jl = u32::from_le_bytes(head[..4].try_into().unwrap()) as usize;
    let bl = u32::from_le_bytes(head[4..].try_into().unwrap()) as usize;
    if jl > MAX_JSON || bl > MAX_BIN {
        bail!("message too large ({jl} + {bl} bytes)");
    }
    let mut json = vec![0u8; jl];
    r.read_exact(&mut json)?;
    let mut bin = vec![0u8; bl];
    r.read_exact(&mut bin)?;
    Ok(Some((serde_json::from_slice(&json)?, bin)))
}

pub fn f32_to_bytes(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub fn bytes_to_f32(b: &[u8]) -> Vec<f32> {
    b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect()
}

/// One phoneme of synthesised speech with its exact place in the audio.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Phone {
    pub p: String,
    /// Start and end in seconds.
    pub t0: f32,
    pub t1: f32,
    /// Loudness relative to the loudest phoneme of the sentence, 0..1.
    pub e: f32,
}

/// Which compute device a worker may use.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Device {
    Cpu,
    DirectMl,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    Idle,
    Listen,
    Think,
    Talk,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    Ping {
        id: u64,
    },
    /// asr: payload is 16 kHz mono f32.
    Transcribe {
        id: u64,
    },
    /// asr: payload is 16 kHz mono f32, whole 512-sample blocks. Answers with one probability per block.
    Vad {
        id: u64,
    },
    VadReset,
    /// tts
    Synth {
        id: u64,
        text: String,
        speed: f32,
    },
    /// face: phonemes of the next sentence; they are played against `Clock`.
    Speech {
        utt: u64,
        phones: Vec<Phone>,
        seconds: f32,
    },
    /// face: sentence `utt` is at `pos` seconds right now.
    Clock {
        utt: u64,
        pos: f32,
    },
    /// face: stop talking now.
    Hush,
    Mood {
        mood: Mood,
    },
    Quality {
        fps: u32,
        jpeg: u8,
        size: u32,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum Event {
    Ready {
        protocol: u32,
        device: String,
        model: String,
        load_ms: u64,
    },
    Pong {
        id: u64,
    },
    Text {
        id: u64,
        text: String,
        ms: u64,
    },
    Probs {
        id: u64,
        probs: Vec<f32>,
    },
    /// tts: payload is mono f32 at `rate`.
    Audio {
        id: u64,
        rate: u32,
        phones: Vec<Phone>,
        ms: u64,
    },
    /// face: payload is a JPEG.
    Frame {
        n: u64,
        ms: f32,
    },
    /// face, once a second.
    FaceStats {
        fps: f32,
        ms: f32,
        mode: String,
    },
    Log {
        level: String,
        msg: String,
    },
    /// `fatal`: the worker stops after this message.
    Error {
        id: Option<u64>,
        msg: String,
        fatal: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_round_trip_keeps_header_and_payload() {
        let mut buf = Vec::new();
        write_msg(&mut buf, &Request::Transcribe { id: 7 }, &f32_to_bytes(&[0.5, -1.0])).unwrap();
        write_msg(&mut buf, &Request::Hush, &[]).unwrap();
        let mut r = &buf[..];
        let (m, b): (Request, _) = read_msg(&mut r).unwrap().unwrap();
        assert!(matches!(m, Request::Transcribe { id: 7 }));
        assert_eq!(bytes_to_f32(&b), vec![0.5, -1.0]);
        assert!(matches!(read_msg::<_, Request>(&mut r).unwrap().unwrap().0, Request::Hush));
        assert!(read_msg::<_, Request>(&mut r).unwrap().is_none());
    }

    #[test]
    fn truncated_and_oversized_messages_are_errors_not_panics() {
        let mut buf = Vec::new();
        write_msg(&mut buf, &Request::Hush, &[]).unwrap();
        assert!(read_msg::<_, Request>(&mut &buf[..buf.len() - 2]).is_err());
        assert!(read_msg::<_, Request>(&mut &buf[..5]).is_err());
        assert!(read_msg::<_, Request>(&mut &[0xffu8; 16][..]).is_err());
    }
}
