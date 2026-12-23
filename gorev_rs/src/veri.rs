// Dinamik Ada v1.1
// Dosyalar, saat ve günlük: Python tarafıyla aynı ada_ayar.json / gorev_sabit.json dosyaları.
use std::io::Write;
use std::path::Path;

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

pub fn log(dir: &Path, s: &str) {
    let p = dir.join("gorev_rs.log");
    if std::fs::metadata(&p).map(|m| m.len() > 300_000).unwrap_or(false) {
        let _ = std::fs::remove_file(&p);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let t = unsafe { GetLocalTime() };
        let _ = writeln!(
            f,
            "{:02}.{:02}.{} {:02}:{:02}:{:02}.{:03} {}",
            t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds, s
        );
    }
}

/// Süreç oluşturulalı kaç saniye oldu.
pub fn since_process_start() -> f64 {
    unsafe {
        let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        if GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u).is_err() {
            return -1.0;
        }
        let created = ((c.dwHighDateTime as u64) << 32 | c.dwLowDateTime as u64) as f64 / 1e7;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0)
            + 11_644_473_600.0;
        now - created
    }
}

pub fn now_hm() -> (String, String) {
    let t = unsafe { GetLocalTime() };
    (
        format!("{:02}:{:02}", t.wHour, t.wMinute),
        format!("{:02}.{:02}.{}", t.wDay, t.wMonth, t.wYear),
    )
}

pub fn mtime(p: &Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn read_json(p: &Path) -> Option<serde_json::Value> {
    // Python tarafı dosyayı yerine koyarken bir an okunamayabilir: birkaç kez dene
    for i in 0..6 {
        if let Ok(s) = std::fs::read_to_string(p) {
            let s = s.trim_start_matches('\u{feff}');
            if let Ok(v) = serde_json::from_str(s) {
                return Some(v);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(20 * (i + 1)));
    }
    None
}

/// (cam koyuluğu, otomatik gizle)
pub fn prefs(dir: &Path) -> (f32, bool) {
    let v = read_json(&dir.join("ada_ayar.json")).unwrap_or(serde_json::Value::Null);
    let tint = v.get("glass_tint").and_then(|x| x.as_f64()).unwrap_or(0.5).clamp(0.15, 0.95) as f32;
    let autohide = v.get("taskbar_autohide").and_then(|x| x.as_bool()).unwrap_or(true);
    (tint, autohide)
}

pub fn pins(dir: &Path) -> Vec<String> {
    read_json(&dir.join("gorev_sabit.json"))
        .and_then(|v| v.as_array().cloned())
        .map(|a| a.into_iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

pub fn get_i64(p: &Path, key: &str) -> Option<i64> {
    read_json(p)?.get(key)?.as_i64()
}

pub fn get_bool(p: &Path, key: &str, default: bool) -> bool {
    read_json(p).and_then(|v| v.get(key).and_then(|x| x.as_bool())).unwrap_or(default)
}

/// Yalnızca bir anahtarı değiştir (Null: sil). Dosya okunamıyorsa dokunma: ayarlar silinmesin.
pub fn update(p: &Path, key: &str, val: serde_json::Value) {
    update_many(p, vec![(key.to_string(), val)]);
}

/// Verilen anahtarları değiştir (Null: sil); diğerleri (adanın yazdığı konum gibi) korunur.
pub fn update_many(p: &Path, kv: Vec<(String, serde_json::Value)>) {
    let mut v = if p.exists() {
        match read_json(p) {
            Some(v) => v,
            None => return,
        }
    } else {
        serde_json::json!({})
    };
    if let Some(m) = v.as_object_mut() {
        for (key, val) in kv {
            if val.is_null() {
                m.remove(&key);
            } else {
                m.insert(key, val);
            }
        }
    }
    write_json(p, &v);
}

pub fn write_json(p: &Path, v: &serde_json::Value) {
    let tmp = p.with_extension("json.tmp");
    if let Ok(s) = serde_json::to_string_pretty(v) {
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }
}
