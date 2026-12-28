//! What this computer has and how busy it is. A value the system does not provide is `None`, never a guess.

use serde::Serialize;
use std::{path::Path, sync::OnceLock};
use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, Pid, ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Vendor {
    Nvidia,
    Amd,
    Intel,
    Other,
}

#[derive(Clone, Debug, Serialize)]
pub struct Gpu {
    pub name: String,
    pub vendor: Vendor,
    /// Memory of its own. Integrated graphics share the RAM and report `None`.
    pub vram_mb: Option<u64>,
    /// Order in which DirectX lists the cards; what DirectML calls the device.
    pub adapter: i32,
    pub integrated: bool,
    pub driver: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Hardware {
    pub os: String,
    pub cpu: String,
    pub cores: usize,
    pub threads: usize,
    pub ram_mb: u64,
    pub avx2: bool,
    pub gpus: Vec<Gpu>,
    pub vulkan: bool,
    pub directx12: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Load {
    pub cpu_percent: Option<f32>,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub ram_free_mb: u64,
    pub gpu_percent: Option<u32>,
    pub vram_used_mb: Option<u64>,
    pub vram_total_mb: Option<u64>,
    pub cpu_temp: Option<f32>,
    pub gpu_temp: Option<u32>,
    pub disk_free_mb: Option<u64>,
}

fn vendor(id: u32) -> Vendor {
    match id {
        0x10de => Vendor::Nvidia,
        0x1002 | 0x1022 => Vendor::Amd,
        0x8086 => Vendor::Intel,
        _ => Vendor::Other,
    }
}

fn nvml() -> Option<&'static nvml_wrapper::Nvml> {
    static N: OnceLock<Option<nvml_wrapper::Nvml>> = OnceLock::new();
    N.get_or_init(|| nvml_wrapper::Nvml::init().ok()).as_ref()
}

#[cfg(windows)]
fn gpus() -> Vec<Gpu> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
    let mut out = vec![];
    // SAFETY: plain COM calls on interfaces owned by this function.
    unsafe {
        let Ok(f) = CreateDXGIFactory1::<IDXGIFactory1>() else { return out };
        let mut i = 0;
        while let Ok(a) = f.EnumAdapters1(i) {
            if let Ok(d) = a.GetDesc1() {
                if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 {
                    let end = d.Description.iter().position(|c| *c == 0).unwrap_or(d.Description.len());
                    let vram = (d.DedicatedVideoMemory >> 20) as u64;
                    let v = vendor(d.VendorId);
                    // Integrated graphics reserve a small piece of RAM (128 MB to 2 GB) and call it dedicated.
                    let integrated = vram < 1024 || v == Vendor::Intel && vram < 3000;
                    out.push(Gpu {
                        name: String::from_utf16_lossy(&d.Description[..end]),
                        vendor: v,
                        integrated,
                        adapter: i as i32,
                        vram_mb: (!integrated).then_some(vram),
                        driver: None,
                    });
                }
            }
            i += 1;
        }
    }
    out
}

#[cfg(not(windows))]
fn gpus() -> Vec<Gpu> {
    let read = |p: &Path| std::fs::read_to_string(p).ok().map(|s| s.trim().to_string());
    let hex = |s: Option<String>| s.and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok());
    let mut out: Vec<Gpu> = vec![];
    let mut cards: Vec<_> = std::fs::read_dir("/sys/class/drm").map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).collect()).unwrap_or_default();
    cards.sort();
    for c in cards {
        let n = c.file_name().unwrap_or_default().to_string_lossy().to_string();
        if !n.strip_prefix("card").is_some_and(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit())) {
            continue;
        }
        let d = c.join("device");
        let Some(v) = hex(read(&d.join("vendor"))) else { continue };
        let ven = vendor(v);
        if ven == Vendor::Other {
            continue; // virtual displays of virtual machines
        }
        let vram = read(&d.join("mem_info_vram_total")).and_then(|s| s.parse::<u64>().ok()).map(|b| b >> 20);
        let integrated = ven == Vendor::Intel || ven == Vendor::Amd && vram.is_some_and(|m| m <= 2048);
        let label = match ven {
            Vendor::Nvidia => "NVIDIA",
            Vendor::Amd => "AMD Radeon",
            _ => "Intel",
        };
        out.push(Gpu {
            name: format!("{label} (układ {:04x})", hex(read(&d.join("device"))).unwrap_or(0)),
            vendor: ven,
            integrated,
            adapter: out.len() as i32,
            vram_mb: vram.filter(|_| !integrated),
            driver: None,
        });
    }
    out
}

/// NVIDIA's own library knows the exact name, memory and driver version.
fn add_nvidia(gpus: &mut Vec<Gpu>) {
    let Some(n) = nvml() else { return };
    let driver = n.sys_driver_version().ok();
    for i in 0..n.device_count().unwrap_or(0) {
        let Ok(d) = n.device_by_index(i) else { continue };
        let name = d.name().unwrap_or_else(|_| "NVIDIA".into());
        let vram = d.memory_info().ok().map(|m| m.total >> 20);
        match gpus.iter_mut().filter(|g| g.vendor == Vendor::Nvidia).nth(i as usize) {
            Some(g) => {
                g.name = name;
                g.vram_mb = vram.or(g.vram_mb);
                g.integrated = false;
                g.driver = driver.clone();
            }
            None => {
                gpus.push(Gpu { name, vendor: Vendor::Nvidia, vram_mb: vram, adapter: gpus.len() as i32, integrated: false, driver: driver.clone() })
            }
        }
    }
}

fn vulkan() -> bool {
    if cfg!(windows) {
        std::env::var_os("SystemRoot").is_some_and(|r| Path::new(&r).join("System32/vulkan-1.dll").exists())
    } else {
        ["/usr/lib/x86_64-linux-gnu", "/lib/x86_64-linux-gnu", "/usr/lib64", "/usr/lib"].iter().any(|d| Path::new(d).join("libvulkan.so.1").exists())
    }
}

impl Hardware {
    pub fn detect() -> Self {
        let mut s = System::new();
        s.refresh_cpu_list(CpuRefreshKind::nothing());
        s.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        let threads = s.cpus().len().max(1);
        let mut g = gpus();
        add_nvidia(&mut g);
        #[cfg(target_arch = "x86_64")]
        let avx2 = std::arch::is_x86_feature_detected!("avx2");
        #[cfg(not(target_arch = "x86_64"))]
        let avx2 = false;
        Self {
            os: System::long_os_version().unwrap_or_else(|| std::env::consts::OS.into()),
            cpu: s.cpus().first().map(|c| c.brand().trim().to_string()).filter(|b| !b.is_empty()).unwrap_or_else(|| "nieznany procesor".into()),
            cores: s.physical_core_count().unwrap_or(threads).max(1),
            threads,
            ram_mb: s.total_memory() >> 20,
            avx2,
            vulkan: vulkan(),
            directx12: cfg!(windows) && !g.is_empty(),
            gpus: g,
        }
    }

    /// The card with the most memory of its own.
    pub fn best_gpu(&self) -> Option<&Gpu> {
        self.gpus.iter().filter(|g| !g.integrated).max_by_key(|g| g.vram_mb.unwrap_or(0))
    }

    /// Changes when the hardware does; measurements are kept per fingerprint. Windows lists the cards in an order that
    /// depends on the display in use, so they are sorted first.
    pub fn fingerprint(&self) -> String {
        let mut cards: Vec<String> = self.gpus.iter().map(|g| format!("{}:{}", g.name, g.driver.as_deref().unwrap_or("-"))).collect();
        cards.sort();
        format!("{}|{}|{}|{}", self.cpu, self.threads, self.ram_mb / 512, cards.join(","))
    }
}

pub fn disk_free_mb(p: &Path) -> Option<u64> {
    let mut p = p.to_path_buf();
    while !p.exists() {
        p = p.parent()?.to_path_buf();
    }
    let p = p.canonicalize().ok()?;
    let clean = p.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    Disks::new_with_refreshed_list()
        .iter()
        .filter(|d| Path::new(&clean).starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space() >> 20)
}

/// Samples the load. One instance per application: processor use is measured between two calls.
pub struct Monitor {
    sys: System,
    first: bool,
}

impl Default for Monitor {
    fn default() -> Self {
        Self { sys: System::new(), first: true }
    }
}

impl Monitor {
    pub fn sample(&mut self, models: &Path) -> Load {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        let mut l = Load {
            cpu_percent: (!std::mem::take(&mut self.first)).then(|| self.sys.global_cpu_usage()),
            ram_total_mb: self.sys.total_memory() >> 20,
            ram_used_mb: self.sys.used_memory() >> 20,
            ram_free_mb: self.sys.available_memory() >> 20,
            disk_free_mb: disk_free_mb(models),
            ..Default::default()
        };
        l.cpu_temp = sysinfo::Components::new_with_refreshed_list()
            .iter()
            .filter(|c| {
                let n = c.label().to_lowercase();
                n.contains("package") || n.contains("tctl") || n.contains("cpu")
            })
            .filter_map(|c| c.temperature())
            .filter(|t| t.is_finite() && (1.0..130.0).contains(t))
            .reduce(f32::max);
        if let Some(d) = nvml().and_then(|n| n.device_by_index(0).ok()) {
            l.gpu_percent = d.utilization_rates().ok().map(|u| u.gpu);
            l.gpu_temp = d.temperature(nvml_wrapper::enum_wrappers::device::TemperatureSensor::Gpu).ok();
            if let Ok(m) = d.memory_info() {
                (l.vram_used_mb, l.vram_total_mb) = (Some(m.used >> 20), Some(m.total >> 20));
            }
        } else if cfg!(target_os = "linux") {
            // The AMD driver publishes the same figures as files.
            for i in 0..4 {
                let f = |n: &str| std::fs::read_to_string(format!("/sys/class/drm/card{i}/device/{n}")).ok()?.trim().parse::<u64>().ok();
                if let Some(t) = f("mem_info_vram_total") {
                    l.vram_total_mb = Some(t >> 20);
                    l.vram_used_mb = f("mem_info_vram_used").map(|v| v >> 20);
                    l.gpu_percent = f("gpu_busy_percent").map(|v| v as u32);
                    break;
                }
            }
        }
        l
    }

    /// Memory of our own processes, MB.
    pub fn processes_mb(&mut self, pids: &[u32]) -> Vec<Option<u64>> {
        let p: Vec<Pid> = pids.iter().map(|p| Pid::from_u32(*p)).collect();
        self.sys.refresh_processes_specifics(ProcessesToUpdate::Some(&p), true, ProcessRefreshKind::nothing().with_memory());
        p.iter().map(|p| self.sys.process(*p).map(|x| x.memory() >> 20)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_gives_plausible_values_on_this_machine() {
        let h = Hardware::detect();
        assert!(h.threads >= h.cores && h.cores > 0 && h.ram_mb > 500, "{h:?}");
        let mut m = Monitor::default();
        let a = m.sample(Path::new("/"));
        assert!(a.cpu_percent.is_none(), "the first sample has nothing to compare with");
        std::thread::sleep(std::time::Duration::from_millis(250));
        let b = m.sample(Path::new("/"));
        assert!(b.cpu_percent.is_some_and(|c| (0.0..=100.0).contains(&c)));
        assert!(b.ram_used_mb <= b.ram_total_mb && b.disk_free_mb.is_some());
        assert!(m.processes_mb(&[std::process::id()])[0].is_some_and(|v| v > 1));
    }
}
