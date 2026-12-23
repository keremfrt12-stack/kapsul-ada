// Dinamik Ada v2.1
// Hızlı ayarlar: Wi-Fi, Bluetooth, parlaklık, güç modu. Sistem çağrıları aynı programın
// `--hizli` kipinde, ayrı ve kısa ömürlü bir süreçte yapılır: bir sürücü ya da COM sorunu adayı
// (ve görev çubuğunu) çökertmesin. Python: island_qt.QuickWatcher.
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

pub const GUC: [&str; 3] = ["verimli", "dengeli", "performans"];

#[derive(Default)]
pub struct Durum {
    pub ok: bool,
    pub wifi: Option<bool>,
    pub bt: Option<bool>,
    pub brightness: Option<u8>,
    pub power: Option<String>,
    /// "wifi" / "bt" -> son liste (JSON)
    pub lists: HashMap<&'static str, Value>,
    /// ssid / cihaz kimliği -> bağlanıyor mu (true) kesiliyor mu (false)
    pub connecting: HashMap<String, bool>,
    /// ssid / cihaz kimliği -> son bağlanma sonucu
    pub results: HashMap<String, Value>,
    list_at: HashMap<&'static str, Instant>,
    fetching: HashSet<&'static str>,
    /// gönderilmiş, sonucu beklenen ayarlar: okuma onları geri almasın
    busy: HashSet<&'static str>,
    pending: Vec<(&'static str, String)>,
}

#[derive(Clone)]
pub struct Hizli {
    pub d: Arc<Mutex<Durum>>,
    /// sayfa açık mı (açıkken birkaç saniyede bir durum okunur)
    pub aktif: Arc<AtomicBool>,
    uyar: Arc<Condvar>,
}

fn key_of(cmd: &str) -> &'static str {
    match cmd {
        "wifi" => "wifi",
        "bt" => "bt",
        "parlaklik" => "brightness",
        _ => "power",
    }
}

/// `<program> --hizli <args>`; stdout'un son satırı JSON.
fn calistir(args: &[&str], stdin: Option<&str>) -> Option<Value> {
    let exe = std::env::current_exe().ok()?;
    let mut c = Command::new(exe);
    c.arg("--hizli").args(args).creation_flags(0x0800_0000).stdout(Stdio::piped()).stderr(Stdio::null());
    c.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() });
    let mut ch = c.spawn().ok()?;
    if let (Some(s), Some(mut si)) = (stdin, ch.stdin.take()) {
        let _ = si.write_all(s.as_bytes());
    }
    let out = ch.wait_with_output().ok()?;
    let txt = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(txt.trim().lines().last()?).ok()
}

impl Durum {
    fn uygula(&mut self, v: &Value) {
        for k in ["wifi", "bt", "brightness", "power"] {
            if self.busy.contains(k) {
                continue;
            }
            match k {
                "wifi" => self.wifi = v.get(k).and_then(|x| x.as_bool()),
                "bt" => self.bt = v.get(k).and_then(|x| x.as_bool()),
                "brightness" => self.brightness = v.get(k).and_then(|x| x.as_u64()).map(|x| x as u8),
                _ => self.power = v.get(k).and_then(|x| x.as_str()).map(String::from),
            }
        }
        self.ok = true;
    }

    /// Listeyi yenilemenin zamanı geldi mi
    pub fn eski(&self, kind: &str, sn: u64) -> bool {
        self.list_at.get(kind).map_or(true, |t| t.elapsed().as_secs() >= sn)
    }
}

impl Hizli {
    pub fn baslat() -> Hizli {
        let h = Hizli { d: Default::default(), aktif: Default::default(), uyar: Default::default() };
        let (d, a, u) = (h.d.clone(), h.aktif.clone(), h.uyar.clone());
        std::thread::spawn(move || {
            let mut son = Instant::now() - Duration::from_secs(60);
            loop {
                let isler = {
                    let g = d.lock().unwrap();
                    let (mut g, _) = u.wait_timeout(g, Duration::from_secs(1)).unwrap();
                    std::mem::take(&mut g.pending)
                };
                for (cmd, val) in isler {
                    let res = calistir(&[cmd, &val], None);
                    let mut g = d.lock().unwrap();
                    if !g.pending.iter().any(|(c, _)| *c == cmd) {
                        g.busy.remove(key_of(cmd)); // bu arada yenisi gelmediyse sonuçlandı
                    }
                    if let Some(r) = res {
                        g.uygula(&r);
                    }
                    son = Instant::now();
                }
                if a.load(Ordering::Relaxed) && son.elapsed().as_secs() > 4 {
                    if let Some(r) = calistir(&["durum"], None) {
                        d.lock().unwrap().uygula(&r);
                    }
                    son = Instant::now();
                }
            }
        });
        h
    }

    /// Geliştirme: süreç çalıştırmayan boş nesne (PNG dışa aktarma için).
    pub fn bos() -> Hizli {
        Hizli { d: Default::default(), aktif: Default::default(), uyar: Default::default() }
    }

    pub fn uyandir(&self) {
        self.uyar.notify_one();
    }

    /// İyimser güncelleme: ekranda hemen değişsin, sistem birazdan doğrular.
    /// cmd: "wifi" / "bt" ("1" / "0"), "parlaklik" (0-100), "guc" (verimli / dengeli / performans)
    pub fn gonder(&self, cmd: &'static str, val: String) {
        let mut g = self.d.lock().unwrap();
        match cmd {
            "wifi" => g.wifi = Some(val == "1"),
            "bt" => g.bt = Some(val == "1"),
            "parlaklik" => g.brightness = val.parse().ok(),
            _ => g.power = Some(val.clone()),
        }
        g.pending.retain(|(c, _)| *c != cmd); // aynı komutun yalnızca sonuncusu gider
        g.pending.push((cmd, val));
        g.busy.insert(key_of(cmd));
        drop(g);
        self.uyandir();
    }

    /// Wi-Fi ağlarını / Bluetooth cihazlarını arka planda getirir (lists[kind]).
    pub fn getir(&self, kind: &'static str) {
        if !self.d.lock().unwrap().fetching.insert(kind) {
            return;
        }
        let d = self.d.clone();
        std::thread::spawn(move || {
            let res = calistir(&[if kind == "wifi" { "wifi-liste" } else { "bt-liste" }], None);
            let mut g = d.lock().unwrap();
            if let Some(r) = res {
                if let (Some(on), false) = (r.get("on").and_then(|x| x.as_bool()), g.busy.contains(kind)) {
                    if kind == "wifi" { g.wifi = Some(on) } else { g.bt = Some(on) }
                }
                g.lists.insert(kind, r);
            }
            g.fetching.remove(kind);
            g.list_at.insert(kind, Instant::now());
        });
    }

    /// Ağa / cihaza bağlan (ya da kes). Sonuç results[key] içine yazılır.
    pub fn baglan(&self, kind: &'static str, key: String, sifre: Option<String>, on: bool) {
        self.d.lock().unwrap().connecting.insert(key.clone(), on);
        let (d, me) = (self.d.clone(), self.clone());
        std::thread::spawn(move || {
            let res = match (kind, on, &sifre) {
                ("wifi", false, _) => calistir(&["wifi-kes"], None),
                ("wifi", true, Some(s)) => calistir(&["wifi-baglan", &key, "-"], Some(&format!("{s}\n"))),
                ("wifi", true, None) => calistir(&["wifi-baglan", &key], None),
                _ => calistir(&["bt-baglan", &key, if on { "1" } else { "0" }], None),
            };
            let ok = res.as_ref().and_then(|r| r.get("ok")).and_then(|x| x.as_bool()) == Some(true);
            {
                let mut g = d.lock().unwrap();
                g.connecting.remove(&key);
                g.results.insert(key, res.unwrap_or_else(|| serde_json::json!({"ok": false, "err": "Yanıt yok"})));
                g.list_at.remove(kind); // hemen yenile
            }
            if kind == "bt" && ok {
                std::thread::sleep(Duration::from_millis(2500)); // bağlantı birkaç saniyede oturur
            }
            me.getir(kind);
        });
    }
}
