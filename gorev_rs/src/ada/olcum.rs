// Dinamik Ada v2.1
// Sistem sayfası için işlemci, bellek, disk ve ağ ölçümleri. Görev Yöneticisi'nin kullandığı Windows
// performans sayaçlarından okunur; yalnızca sayfa açıkken saniyede bir. Python: island_qt.SystemWatcher.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::core::w;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::System::Performance::*;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

#[derive(Clone, Copy, Default, Debug)]
pub struct Olcum {
    pub cpu: f32,
    pub ram: f32,
    /// disk etkinliği (%); sayaç yoksa sistem diskinin doluluğu
    pub disk: f32,
    pub disk_etkinlik: bool,
    /// bayt/sn
    pub down: f64,
    pub up: f64,
}

/// masaüstü saatinin sistem kartı açık mı (açıksa sistem sayfası kapalıyken de ölçülür)
pub static MASAUSTU: AtomicBool = AtomicBool::new(false);

pub struct Olcer {
    pub veri: Arc<Mutex<Olcum>>,
    /// sistem sayfası açık mı (kapalıyken ölçülmez)
    pub aktif: Arc<AtomicBool>,
}

impl Olcer {
    pub fn baslat() -> Olcer {
        let veri = Arc::new(Mutex::new(Olcum::default()));
        let aktif = Arc::new(AtomicBool::new(false));
        let (v, a) = (veri.clone(), aktif.clone());
        std::thread::spawn(move || calis(v, a));
        Olcer { veri, aktif }
    }

    pub fn oku(&self) -> Olcum {
        self.veri.lock().map(|d| *d).unwrap_or_default()
    }
}

const NET_SKIP: [&str; 10] = ["loopback", "vethernet", "virtualbox", "vmware", "bluetooth", "pseudo", "isatap", "teredo", "wsl", "hyper-v"];

/// Yalnızca gerçek ve açık ağ bağdaştırıcılarının toplam alınan/gönderilen baytı (sanallar sayılmaz).
fn ag_toplam() -> (u64, u64) {
    let (mut rx, mut tx) = (0u64, 0u64);
    unsafe {
        let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut t).is_err() || t.is_null() {
            return (0, 0);
        }
        let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        for r in rows {
            let flags = r.InterfaceAndOperStatusFlags._bitfield;
            // donanım arayüzü olsun, filtre katmanı (aynı kartın kopyası) olmasın
            if flags & 1 == 0 || flags & 2 != 0 || r.OperStatus != IfOperStatusUp {
                continue;
            }
            let n = r.Alias.iter().position(|&c| c == 0).unwrap_or(r.Alias.len());
            let ad = String::from_utf16_lossy(&r.Alias[..n]).to_lowercase();
            if NET_SKIP.iter().any(|k| ad.contains(k)) {
                continue;
            }
            rx += r.InOctets;
            tx += r.OutOctets;
        }
        let _ = FreeMibTable(t as _);
    }
    (rx, tx)
}

fn ram() -> f32 {
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe {
        if GlobalMemoryStatusEx(&mut m).is_err() || m.ullTotalPhys == 0 {
            return 0.0;
        }
    }
    ((m.ullTotalPhys - m.ullAvailPhys) as f64 / m.ullTotalPhys as f64 * 100.0) as f32
}

/// Sistem diskinin doluluğu (%): disk sayacı yoksa yedek.
fn depolama() -> f32 {
    let (mut free, mut total) = (0u64, 0u64);
    unsafe {
        let _ = windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(w!("C:\\"), None, Some(&mut total), Some(&mut free));
    }
    if total == 0 { 0.0 } else { ((total - free) as f64 / total as f64 * 100.0) as f32 }
}

unsafe fn sayac(h: isize) -> Option<f64> {
    let mut v = PDH_FMT_COUNTERVALUE::default();
    if PdhGetFormattedCounterValue(h, PDH_FMT_DOUBLE, None, &mut v) != 0 || v.CStatus > 1 {
        return None;
    }
    Some(v.Anonymous.doubleValue)
}

fn calis(veri: Arc<Mutex<Olcum>>, aktif: Arc<AtomicBool>) {
    // sayaç adları İngilizce verilir: Windows Türkçe olsa da çalışır
    let (mut q, mut cpu_h, mut idle_h) = (0isize, 0isize, 0isize);
    let ok = unsafe {
        PdhOpenQueryW(None, 0, &mut q) == 0
            && PdhAddEnglishCounterW(q, w!("\\Processor Information(_Total)\\% Processor Utility"), 0, &mut cpu_h) == 0
    };
    unsafe {
        if ok && PdhAddEnglishCounterW(q, w!("\\PhysicalDisk(_Total)\\% Idle Time"), 0, &mut idle_h) != 0 {
            idle_h = 0;
        }
    }
    if ok {
        unsafe { PdhCollectQueryData(q) }; // oran sayaçları iki örnek ister
    }
    let mut son: Option<((u64, u64), Instant)> = None;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        if !aktif.load(Ordering::Relaxed) && !MASAUSTU.load(Ordering::Relaxed) {
            son = None; // açılınca ilk hız değeri doğru çıksın
            continue;
        }
        let net = ag_toplam();
        let now = Instant::now();
        let (down, up) = match son {
            Some(((r0, t0), at)) => {
                let dt = now.duration_since(at).as_secs_f64().max(0.001);
                (net.0.saturating_sub(r0) as f64 / dt, net.1.saturating_sub(t0) as f64 / dt)
            }
            None => (0.0, 0.0),
        };
        son = Some((net, now));
        let (cpu, disk) = unsafe {
            if ok {
                PdhCollectQueryData(q);
            }
            let cpu = if ok { sayac(cpu_h) } else { None };
            let idle = if idle_h != 0 { sayac(idle_h) } else { None };
            (cpu, idle.map(|i| (100.0 - i).clamp(0.0, 100.0) as f32))
        };
        let (disk, disk_etkinlik) = match disk {
            Some(d) => (d, true),
            None => (depolama(), false),
        };
        if let Ok(mut d) = veri.lock() {
            *d = Olcum { cpu: cpu.map(|c| c.clamp(0.0, 100.0) as f32).unwrap_or(d.cpu), ram: ram(), disk, disk_etkinlik, down, up };
        }
    }
}

/// Görev Yöneticisi gibi bit cinsinden: "820 Kbps", "12.4 Mbps"
pub fn fmt_bits(bayt_sn: f64) -> String {
    let b = bayt_sn * 8.0;
    if b < 1000.0 {
        format!("{} bps", b as u64)
    } else if b < 1_000_000.0 {
        format!("{:.0} Kbps", b / 1000.0)
    } else {
        format!("{:.1} Mbps", b / 1_000_000.0)
    }
}
