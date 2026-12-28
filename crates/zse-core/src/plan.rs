//! From hardware and settings to a concrete plan: which models, where they run, how many threads, how the face is
//! drawn. Every decision carries a sentence that the user can read.

use crate::{
    config::{FaceMode, Profile, Settings},
    hw::Hardware,
};
use serde::{Deserialize, Serialize};

pub const LLM_SMALL: &str = "llm-qwen3.5-2b";
pub const LLM_MEDIUM: &str = "llm-qwen3.5-4b";
pub const LLM_LARGE: &str = "llm-qwen3.5-9b";

/// Memory a language model needs while running: weights, context and working buffers, MB.
pub fn llm_need_mb(id: &str) -> u64 {
    match id {
        LLM_SMALL => 1900,
        LLM_MEDIUM => 3900,
        LLM_LARGE => 7200,
        _ => 4000,
    }
}

/// Speech recognition, voice, face pack and the window itself, MB of RAM (measured, docs/POMIARY.md).
const BASE_RAM: u64 = 2200;
/// The same with one copy of the recogniser's weights instead of two.
const BASE_RAM_LEAN: u64 = 1800;
/// Neural face on the graphics card, MB of VRAM.
const FACE_VRAM: u64 = 1900;

/// What a run on this computer has shown; kept between starts.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Measured {
    pub fingerprint: String,
    /// Pictures per second the neural face reached; `Some(0.0)` when it could not start at all.
    pub live_fps: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Plan {
    pub profile: Profile,
    /// `None`: answers come from the FAQ only.
    pub llm: Option<String>,
    pub llm_gpu: bool,
    /// Video memory the language model may use, MB.
    pub llm_vram_mb: u64,
    pub ctx: u32,
    pub llm_threads: usize,
    pub asr_threads: usize,
    /// Speech recognition saves memory at the price of some speed.
    pub asr_lean: bool,
    pub face_live: bool,
    pub face_adapter: i32,
    pub fps: u32,
    pub size: u32,
    pub jpeg: u8,
    /// Memory limit for all our processes together, MB.
    pub ram_limit_mb: u64,
    pub cpu_percent: u8,
    pub notes: Vec<String>,
}

pub fn make(hw: &Hardware, s: &Settings, m: &Measured) -> Plan {
    let mut notes = vec![];
    let gpu = hw.best_gpu();
    let vram_all = gpu.and_then(|g| g.vram_mb).unwrap_or(0);
    let custom = s.profile == Profile::Custom;
    // Leave room for the desktop and other programs.
    let vram = match s.limits.vram_mb.filter(|_| custom) {
        Some(v) => v.min(vram_all),
        None => vram_all.saturating_sub(if s.profile == Profile::High { 700 } else { 1200 }),
    };
    let ram_limit = match s.limits.ram_mb.filter(|_| custom) {
        Some(v) => v.min(hw.ram_mb.saturating_sub(1024).max(1024)),
        None => match s.profile {
            Profile::Low => (hw.ram_mb / 2).min(4096),
            Profile::High => hw.ram_mb * 3 / 4,
            _ => hw.ram_mb * 6 / 10,
        },
    };
    let cpu_percent = match s.limits.cpu_percent.filter(|_| custom) {
        Some(v) => v,
        None => match s.profile {
            Profile::Low => 60,
            Profile::High => 100,
            _ => 85,
        },
    };
    let usable = ((hw.cores * cpu_percent as usize) as f32 / 100.0).round().max(1.0) as usize;
    let threads = s.limits.threads.filter(|_| custom).unwrap_or(usable).clamp(1, hw.threads);

    // Face first: it is what the visitor looks at all the time.
    let can_live = hw.directx12 && gpu.is_some();
    let known_slow = m.fingerprint == hw.fingerprint() && m.live_fps.is_some_and(|f| f < 20.0);
    let want_live = match s.face_mode {
        FaceMode::Pack => false,
        FaceMode::Live => true,
        FaceMode::Auto => s.profile != Profile::Low && vram >= FACE_VRAM + 1500,
    };
    let face_live = want_live && can_live && !known_slow && vram >= FACE_VRAM;
    notes.push(if face_live {
        format!("Twarz jest liczona na bieżąco na karcie {}.", gpu.unwrap().name)
    } else if !want_live {
        "Twarz z paczki ruchu: pełny obraz bez obciążania karty graficznej.".into()
    } else if !can_live {
        "Render twarzy na żywo działa na Windowsie z kartą graficzną DirectX 12. Tutaj używana jest paczka ruchu.".into()
    } else if known_slow {
        match m.live_fps {
            Some(f) if f > 0.0 => format!(
                "Render twarzy na żywo osiągnął na tym komputerze {f:.0} klatek na sekundę, za mało na płynny obraz. Używana jest paczka ruchu."
            ),
            _ => "Render twarzy na żywo nie uruchomił się na tej karcie. Używana jest paczka ruchu.".into(),
        }
    } else {
        "Za mało pamięci karty graficznej na render twarzy na żywo. Używana jest paczka ruchu.".into()
    });

    let vram_llm = if hw.vulkan { vram.saturating_sub(if face_live { FACE_VRAM } else { 0 }) } else { 0 };
    let asr_lean = s.profile == Profile::Low || ram_limit < 7000;
    let base = if asr_lean { BASE_RAM_LEAN } else { BASE_RAM };
    let ram_llm = ram_limit.saturating_sub(base);
    let fits_gpu = |id: &str| vram_llm >= llm_need_mb(id);
    let fits_ram = |id: &str| ram_llm >= llm_need_mb(id);
    let auto = || -> Option<&'static str> {
        let order: &[&'static str] = match s.profile {
            Profile::Low => &[LLM_SMALL],
            Profile::High => &[LLM_LARGE, LLM_MEDIUM, LLM_SMALL],
            _ => &[LLM_MEDIUM, LLM_SMALL],
        };
        // The large model is slower than speech on a processor, the medium one needs a strong processor.
        order.iter().copied().find(|id| {
            fits_gpu(id)
                || fits_ram(id)
                    && match *id {
                        LLM_LARGE => false,
                        LLM_MEDIUM => hw.cores >= 6 && hw.avx2,
                        _ => hw.avx2,
                    }
        })
    };
    let llm = match s.llm.as_deref() {
        Some("none") => None,
        Some(id) if fits_gpu(id) || fits_ram(id) => Some(id.to_string()),
        Some(id) => {
            let other = [LLM_MEDIUM, LLM_SMALL].into_iter().find(|x| llm_need_mb(x) < llm_need_mb(id) && (fits_gpu(x) || fits_ram(x)));
            notes.push("Wybrany model językowy nie mieści się w limicie pamięci.".into());
            other.map(String::from)
        }
        None => auto().map(String::from),
    };
    let llm_gpu = llm.as_deref().is_some_and(|id| fits_gpu(id) || vram_llm >= 1500);
    match &llm {
        None if s.llm.as_deref() == Some("none") => {
            notes.push("Model językowy wyłączony: awatar odpowiada tylko sprawdzonymi odpowiedziami z FAQ.".into())
        }
        None => notes.push("Za mało pamięci na model językowy. Awatar odpowiada sprawdzonymi odpowiedziami z FAQ.".into()),
        Some(_) if llm_gpu => notes.push(format!("Model językowy działa na karcie {} (Vulkan).", gpu.map_or("graficznej", |g| &g.name))),
        Some(_) => notes.push("Model językowy działa na procesorze, odpowiedzi spoza FAQ zajmą kilka sekund.".into()),
    }
    let low = s.profile == Profile::Low;
    Plan {
        profile: s.profile,
        llm,
        llm_gpu,
        llm_vram_mb: vram_llm,
        ctx: if low { 3072 } else { 4096 },
        llm_threads: threads.saturating_sub(1).max(1),
        asr_threads: threads.min(8),
        asr_lean,
        face_live,
        face_adapter: gpu.map_or(0, |g| g.adapter),
        fps: s.face_fps.unwrap_or(if low { 20 } else { 25 }),
        size: s.face_size.unwrap_or(if low { 384 } else { 512 }),
        jpeg: if low { 80 } else { 88 },
        ram_limit_mb: ram_limit,
        cpu_percent,
        notes,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::hw::{Gpu, Vendor};

    pub fn pc(cores: usize, ram_gb: u64, gpu: Option<(Vendor, u64)>, windows: bool) -> Hardware {
        Hardware {
            os: "test".into(),
            cpu: "test".into(),
            cores,
            threads: cores * 2,
            ram_mb: ram_gb * 1024,
            avx2: true,
            vulkan: gpu.is_some(),
            directx12: windows && gpu.is_some(),
            gpus: gpu
                .map(|(vendor, gb)| Gpu {
                    name: "Karta".into(),
                    vendor,
                    integrated: gb == 0,
                    adapter: 0,
                    driver: None,
                    vram_mb: (gb > 0).then_some(gb * 1024),
                })
                .into_iter()
                .collect(),
        }
    }

    fn auto(hw: &Hardware) -> Plan {
        make(hw, &Settings::default(), &Measured::default())
    }

    #[test]
    fn auto_profile_on_typical_computers() {
        // Office laptop, 4 GB: no room for a language model, but the avatar still talks.
        let p = auto(&pc(2, 4, None, true));
        assert_eq!((p.llm.as_deref(), p.face_live), (None, false));
        // Laptop with 8 GB and integrated graphics.
        let p = auto(&pc(4, 8, Some((Vendor::Intel, 0)), true));
        assert_eq!((p.llm.as_deref(), p.llm_gpu, p.face_live), (Some(LLM_SMALL), false, false));
        // 16 GB, eight cores, no card.
        assert_eq!(auto(&pc(8, 16, None, true)).llm.as_deref(), Some(LLM_MEDIUM));
        // RTX 5060 8 GB: neural face and the medium model fit together.
        let p = auto(&pc(8, 32, Some((Vendor::Nvidia, 8)), true));
        assert_eq!((p.llm.as_deref(), p.llm_gpu, p.face_live), (Some(LLM_MEDIUM), true, true));
        // Radeon works the same way: neither Vulkan nor DirectML asks for the brand.
        assert_eq!(auto(&pc(8, 32, Some((Vendor::Amd, 8)), true)), p);
        // 6 GB card.
        let p = auto(&pc(8, 16, Some((Vendor::Nvidia, 6)), true));
        assert!(p.llm_gpu && p.llm.is_some());
        // Linux: the face comes from the pack, the language model uses the card.
        let p = auto(&pc(8, 32, Some((Vendor::Nvidia, 8)), false));
        assert!(!p.face_live && p.llm_gpu);
    }

    #[test]
    fn plan_never_exceeds_the_memory_it_was_given() {
        for ram in [4, 6, 8, 12, 16, 32, 64] {
            for vram in [0, 2, 4, 6, 8, 12, 24] {
                for profile in [Profile::Auto, Profile::Low, Profile::Balanced, Profile::High] {
                    for win in [true, false] {
                        let hw = pc(8, ram, (vram > 0).then_some((Vendor::Nvidia, vram)), win);
                        let p = make(&hw, &Settings { profile, ..Default::default() }, &Measured::default());
                        let need = p.llm.as_deref().map_or(0, llm_need_mb);
                        let on_card = p.llm_gpu && need <= p.llm_vram_mb;
                        assert!(
                            on_card || need + if p.asr_lean { BASE_RAM_LEAN } else { BASE_RAM } <= p.ram_limit_mb || need == 0,
                            "{ram}/{vram} {p:?}"
                        );
                        assert!(p.ram_limit_mb < hw.ram_mb);
                        assert!(!p.face_live || vram * 1024 >= FACE_VRAM);
                    }
                }
            }
        }
    }

    #[test]
    fn measured_slow_card_and_user_limits_are_respected() {
        let hw = pc(8, 32, Some((Vendor::Nvidia, 8)), true);
        let m = Measured { fingerprint: hw.fingerprint(), live_fps: Some(9.0) };
        let p = make(&hw, &Settings::default(), &m);
        assert!(!p.face_live && p.notes.iter().any(|n| n.contains("9 klatek")));
        // The same two cards listed the other way round are still the same computer.
        let mut two = hw.clone();
        two.gpus.push(Gpu { name: "Druga".into(), vendor: Vendor::Amd, integrated: true, adapter: 1, driver: None, vram_mb: None });
        let before = two.fingerprint();
        two.gpus.reverse();
        assert_eq!(two.fingerprint(), before);
        let other = Measured { fingerprint: "inny komputer".into(), live_fps: Some(9.0) };
        assert!(make(&hw, &Settings::default(), &other).face_live);

        let mut s = Settings { profile: Profile::Custom, ..Default::default() };
        s.limits.threads = Some(3);
        s.limits.cpu_percent = Some(40);
        s.limits.vram_mb = Some(1000);
        s.limits.ram_mb = Some(4000);
        let p = make(&hw, &s, &Measured::default());
        assert_eq!((p.asr_threads, p.cpu_percent, p.ram_limit_mb, p.face_live, p.llm_gpu), (3, 40, 4000, false, false));
        assert_eq!(p.llm.as_deref(), Some(LLM_SMALL));
    }

    #[test]
    fn a_model_that_does_not_fit_is_replaced_by_a_smaller_one() {
        let s = Settings { llm: Some(LLM_LARGE.into()), ..Default::default() };
        let p = make(&pc(8, 12, None, true), &s, &Measured::default());
        assert_eq!(p.llm.as_deref(), Some(LLM_MEDIUM));
        assert!(p.notes.iter().any(|n| n.contains("nie mieści się")));
    }
}
