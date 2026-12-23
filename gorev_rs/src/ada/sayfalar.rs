// Dinamik Ada v2.1
// Ses, Pomodoro + notlar, pano ve hızlı ayarlar sayfalarının durumu ve tıklamaları.
// Python: island_qt.py (vol_items, slider_*, pomo_*, list_page_click, quick_click, quick_sub_click).
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::ciz::{self, AltSatir, Kutu};
use super::{bildirim, hizli_izle, pano, Ada};
use crate::veri;

/// Kaydırıcı: ses sayfasında i. öğe ya da hızlı ayarlarda 0 parlaklık / 1 ses
#[derive(Clone, Copy, PartialEq)]
pub enum Kaydirici {
    Ses(usize),
    Hizli(usize),
}

pub struct AltOge {
    pub satir: AltSatir,
    pub key: String,
    pub item: Option<Value>,
}

fn kabuk(s: &str) {
    let p = crate::wide(s);
    unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), PCWSTR(p.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}

/// Windows tuşuyla kısayol (ör. Win+Shift+S, Win+A).
fn win_tuslari(vks: &[u16]) {
    let tus = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() },
        },
    };
    let mut k: Vec<u16> = vec![0x5B];
    k.extend_from_slice(vks);
    let mut v: Vec<INPUT> = k.iter().map(|&x| tus(x, false)).collect();
    v.extend(k.iter().rev().map(|&x| tus(x, true)));
    unsafe { SendInput(&v, std::mem::size_of::<INPUT>() as i32) };
}

/// Süre dolunca kısa bir melodi (arka planda).
fn zil() {
    std::thread::spawn(|| unsafe {
        use windows::Win32::System::Diagnostics::Debug::Beep;
        for _ in 0..2 {
            for (f, ms) in [(880, 180), (1175, 180), (1568, 380)] {
                let _ = Beep(f, ms);
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}

impl Ada {
    // ---------- ses ----------

    /// (anahtar, etiket, düzey, sessiz): önce ana ses, sonra uygulamalar
    pub(super) fn ses_ogeleri(&self) -> (bool, String, Vec<(String, ciz::SesSatir)>) {
        let Some(s) = &self.ses else { return (false, String::new(), Vec::new()) };
        let d = s.oku();
        let mut v = vec![("master".to_string(), ciz::SesSatir { label: "Ana".into(), vol: d.master, mute: d.mute })];
        v.extend(d.apps.into_iter().map(|a| (a.name.clone(), ciz::SesSatir { label: a.name, vol: a.vol, mute: a.mute })));
        (d.ok, d.err, v)
    }

    pub(super) fn ses_sayfa(&self) -> Option<ciz::SesSayfa> {
        (self.page == "vol").then(|| {
            let (ok, err, v) = self.ses_ogeleri();
            ciz::SesSayfa { ok, err, items: v.into_iter().map(|(_, s)| s).collect() }
        })
    }

    // ---------- kaydırıcılar ----------

    fn kaydirici_kutu(&self, k: Kaydirici) -> Option<Kutu> {
        match k {
            Kaydirici::Hizli(i) => Some(ciz::hizli_pill(i).1),
            Kaydirici::Ses(i) => {
                let n = self.ses_ogeleri().2.len();
                (i < n).then(|| ciz::ses_kutu(i, n, self.w).1)
            }
        }
    }

    /// Sol tuşa basılınca: kaydırıcıya ya da (ses) etiketine denk geldiyse true. pt: içerik koordinatı.
    pub(super) fn kaydirici_bas(&mut self, pt: (f32, f32)) -> bool {
        if !(self.expanded && self.h > 60.0) || self.notif_cur.is_some() {
            return false;
        }
        let genis = |r: Kutu| Kutu { x: r.x - 8.0, y: r.y - 4.0, w: r.w + 16.0, h: r.h + 8.0 };
        let mut hedef = None;
        match self.page {
            "quick" if self.quick_sub.is_none() => {
                for i in 0..2 {
                    let (_, pill, lab) = ciz::hizli_pill(i);
                    let var = if i == 0 { self.hizli_veri().1.is_some() } else { self.ses_ogeleri().0 };
                    if genis(pill).icinde(pt) && var {
                        hedef = Some(Kaydirici::Hizli(i));
                    } else if i == 1 && lab.icinde(pt) && var {
                        self.sessiz_yap("master"); // etikete tıkla: sessiz
                        return true;
                    }
                }
            }
            "vol" => {
                let (ok, _, items) = self.ses_ogeleri();
                if !ok {
                    return false;
                }
                for (i, (key, _)) in items.iter().enumerate() {
                    let (_, pill, lab) = ciz::ses_kutu(i, items.len(), self.w);
                    if genis(pill).icinde(pt) {
                        hedef = Some(Kaydirici::Ses(i));
                        break;
                    }
                    if lab.icinde(pt) {
                        self.sessiz_yap(&key.clone()); // isme / yüzdeye tıkla: sessize al
                        return true;
                    }
                }
            }
            _ => {}
        }
        let Some(k) = hedef else { return false };
        self.kaydirici = Some(k);
        self.kaydirici_son = -1.0;
        self.kaydirici_ayarla(pt.1);
        true
    }

    fn sessiz_yap(&mut self, key: &str) {
        let (_, _, items) = self.ses_ogeleri();
        if let (Some(s), Some((_, it))) = (&self.ses, items.iter().find(|(k, _)| k == key)) {
            s.ayarla(key, None, Some(!it.mute));
        }
    }

    /// Sürüklerken: y (içerik koordinatı) kaydırıcının değerine çevrilir.
    pub(super) fn kaydirici_ayarla(&mut self, y: f32) {
        let Some(k) = self.kaydirici else { return };
        let Some(pill) = self.kaydirici_kutu(k) else { return };
        let v = (((pill.y + pill.h - y) / pill.h).clamp(0.0, 1.0) * 100.0).round() / 100.0;
        if (v - self.kaydirici_son).abs() < 0.01 {
            return;
        }
        self.kaydirici_son = v;
        let key = match k {
            Kaydirici::Hizli(0) => {
                if let Some(h) = &self.hizli {
                    h.gonder("parlaklik", format!("{}", (v * 100.0).round() as u8));
                }
                return;
            }
            Kaydirici::Hizli(_) => "master".to_string(),
            Kaydirici::Ses(i) => match self.ses_ogeleri().2.into_iter().nth(i) {
                Some((k, _)) => k,
                None => return,
            },
        };
        let (_, _, items) = self.ses_ogeleri();
        let muted = items.iter().find(|(k, _)| *k == key).is_some_and(|(_, s)| s.mute);
        if let Some(s) = &self.ses {
            s.ayarla(&key, Some(v), muted.then_some(false)); // sessizdeyse sesi açınca sessizden çıkar
        }
    }

    // ---------- Pomodoro ve notlar ----------

    pub(super) fn pomo_uzunluk(&self) -> f32 {
        60.0 * if self.pomo_focus { self.ayar.pomo_focus_min } else { self.ayar.pomo_break_min }
    }

    pub(super) fn pomo_kalan(&self) -> f32 {
        if self.pomo_running {
            self.pomo_end.saturating_duration_since(Instant::now()).as_secs_f32()
        } else {
            self.pomo_left
        }
    }

    fn pomo_baslat_duraklat(&mut self) {
        if self.pomo_running {
            self.pomo_left = self.pomo_kalan();
            self.pomo_running = false;
        } else {
            if self.pomo_left <= 0.0 {
                self.pomo_left = self.pomo_uzunluk();
            }
            self.pomo_end = Instant::now() + Duration::from_secs_f32(self.pomo_left);
            self.pomo_running = true;
        }
    }

    pub(super) fn pomo_sifirla(&mut self) {
        self.pomo_running = false;
        self.pomo_left = self.pomo_uzunluk();
    }

    /// Süre dolduysa: sıradaki moda geç, zil çal, bildirim göster. Değiştiyse true.
    pub(super) fn pomo_tick(&mut self) -> bool {
        if !(self.pomo_running && Instant::now() >= self.pomo_end) {
            return false;
        }
        let odak_bitti = self.pomo_focus;
        self.pomo_focus = !self.pomo_focus;
        self.pomo_sifirla();
        if self.ayar.pomo_sound {
            zil();
        }
        let b = bildirim::Bildirim {
            id: 0,
            app: "Pomodoro".into(),
            title: "Süre doldu".into(),
            body: if odak_bitti { "Mola zamanı!" } else { "Odaklanma zamanı!" }.into(),
            logo: None,
            aumid: String::new(),
            ts: 0,
        };
        self.notif_cur = Some((b, Instant::now() + Duration::from_secs_f32(self.ayar.notif_seconds), None));
        true
    }

    pub(super) fn notlar_oku(&mut self) {
        let p = self.dir.join("notlar.json");
        self.notlar_mtime = veri::mtime(&p);
        self.notlar = veri::read_json(&p)
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|n| Some((n.get("text")?.as_str()?.to_string(), n.get("done").and_then(|d| d.as_bool()).unwrap_or(false))))
            .collect();
    }

    fn notlar_kaydet(&mut self) {
        if self.test {
            return;
        }
        let p = self.dir.join("notlar.json");
        veri::write_json(&p, &json!(self.notlar.iter().map(|(t, d)| json!({"text": t, "done": d})).collect::<Vec<_>>()));
        self.notlar_mtime = veri::mtime(&p);
    }

    fn not_satirlari(&mut self) -> Vec<Vec<String>> {
        let Some(c) = self.ciz.as_mut() else { return Vec::new() };
        self.notlar.iter().map(|(t, _)| c.sar(t, ciz::NOT_SAR)).collect()
    }

    pub(super) fn pomo_kutular(&mut self) -> ciz::PomoKutular {
        let n: Vec<usize> = self.not_satirlari().iter().map(|l| l.len()).collect();
        let mut k = ciz::pomo_kutular(&n, self.notes_scroll, ciz::POMO_W);
        let max = (k.toplam - k.alan.h).max(0.0);
        if self.notes_scroll > max {
            self.notes_scroll = max;
            k = ciz::pomo_kutular(&n, max, ciz::POMO_W);
        }
        k
    }

    fn not_at(&mut self, pt: (f32, f32)) -> Option<usize> {
        let k = self.pomo_kutular();
        if !k.alan.icinde(pt) {
            return None;
        }
        k.notlar.iter().find(|(_, r)| r.icinde(pt)).map(|(i, _)| *i)
    }

    pub(super) fn pomo_sayfa(&mut self) -> Option<ciz::PomoSayfa> {
        if self.page != "pomo" {
            return None;
        }
        let lines = self.not_satirlari();
        let hover = self.not_at(self.fare_ici());
        Some(ciz::PomoSayfa {
            focus: self.pomo_focus,
            kalan: self.pomo_kalan(),
            toplam: self.pomo_uzunluk(),
            calisiyor: self.pomo_running,
            notlar: lines.into_iter().zip(self.notlar.iter().map(|(_, d)| *d)).collect(),
            scroll: self.notes_scroll,
            hover,
        })
    }

    pub(super) fn pomo_kucuk(&self) -> Option<(bool, String)> {
        if !self.pomo_running {
            return None;
        }
        let k = self.pomo_kalan().ceil() as i32;
        Some((self.pomo_focus, format!("{:02}:{:02}", k / 60, k % 60)))
    }

    // ---------- pano ----------

    pub(super) fn pano_ekle(&mut self, t: Option<String>) {
        let Some(t) = t.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) else { return };
        if self.clips.first() == Some(&t) {
            return;
        }
        self.clips.retain(|c| *c != t);
        self.clips.insert(0, t.chars().take(2000).collect());
        self.clips.truncate(ciz::CLIP_MAX);
    }

    fn pano_at(&self, pt: (f32, f32)) -> Option<usize> {
        (0..self.clips.len().min(ciz::CLIP_ROWS)).find(|&i| ciz::pano_satir(i, self.w).icinde(pt))
    }

    pub(super) fn pano_sayfa(&self) -> Option<ciz::PanoSayfa> {
        (self.page == "clip").then(|| ciz::PanoSayfa {
            satirlar: self.clips.iter().take(ciz::CLIP_ROWS).cloned().collect(),
            hover: self.pano_at(self.fare_ici()),
            flash: self.flash.filter(|(_, t)| t.elapsed().as_millis() < 800).map(|(i, _)| i),
        })
    }

    // ---------- hızlı ayarlar ----------

    /// (okundu mu, parlaklık 0..1)
    fn hizli_veri(&self) -> (bool, Option<f32>) {
        self.hizli.as_ref().map(|h| {
            let d = h.d.lock().unwrap();
            (d.ok, d.brightness.map(|b| b as f32 / 100.0))
        }).unwrap_or((false, None))
    }

    /// Wi-Fi / Bluetooth listesinin satırları (Python: quick_sub_items).
    pub(super) fn alt_ogeler(&self) -> (Vec<AltOge>, Option<bool>, Option<String>) {
        let (Some(kind), Some(h)) = (self.quick_sub, &self.hizli) else { return (Vec::new(), None, None) };
        let d = h.d.lock().unwrap();
        let on = if kind == "wifi" { d.wifi } else { d.bt };
        let mut out = Vec::new();
        if on == Some(false) {
            return (out, on, None);
        }
        let lst = d.lists.get(kind);
        let hata = |k: &str| d.results.get(k).filter(|r| r.get("ok").and_then(|o| o.as_bool()) != Some(true))
            .map(|r| r.get("err").and_then(|e| e.as_str()).filter(|e| !e.is_empty()).unwrap_or("Bağlanılamadı").to_string());
        let b = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
        let s = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        if kind == "wifi" {
            for n in lst.and_then(|l| l.get("networks")).and_then(|x| x.as_array()).into_iter().flatten() {
                let k = s(n, "ssid");
                let st = match d.connecting.get(&k) {
                    Some(false) => "Kesiliyor…".into(),
                    Some(true) => "Bağlanıyor…".into(),
                    None if b(n, "connected") => "Bağlı".into(),
                    None => hata(&k).unwrap_or_else(|| if b(n, "saved") { "Kayıtlı".into() } else { String::new() }),
                };
                let satir = AltSatir {
                    name: k.clone(), icon: "wifi", bars: Some(n.get("bars").and_then(|x| x.as_u64()).unwrap_or(0) as u8),
                    status: st, on: b(n, "connected"), lock: b(n, "secure"), dim: false,
                };
                out.push(AltOge { satir, key: k, item: Some(n.clone()) });
            }
        } else {
            for dv in lst.and_then(|l| l.get("devices")).and_then(|x| x.as_array()).into_iter().flatten() {
                let k = s(dv, "id");
                let can = b(dv, "can_connect");
                let st = match d.connecting.get(&k) {
                    Some(false) => "Ayrılıyor…".into(),
                    Some(true) => "Bağlanıyor…".into(),
                    None => hata(&k).unwrap_or_else(|| {
                        if b(dv, "connected") { "Bağlı" } else if can { "Bağlan" } else { "Bağlı değil" }.into()
                    }),
                };
                let icon = match s(dv, "kind").as_str() {
                    "audio" => "headset",
                    "input" => "mouse",
                    "phone" => "phone",
                    _ => "device",
                };
                let name = Some(s(dv, "name")).filter(|n| !n.is_empty()).unwrap_or_else(|| "Adsız cihaz".into());
                let satir = AltSatir { name, icon, bars: None, status: st, on: b(dv, "connected"), lock: false, dim: !can };
                out.push(AltOge { satir, key: k, item: Some(dv.clone()) });
            }
            let satir = AltSatir { name: "Yeni cihaz eşle".into(), icon: "plus", bars: None, status: String::new(), on: false, lock: false, dim: false };
            out.push(AltOge { satir, key: "+pair".into(), item: None });
        }
        let mesaj = (out.is_empty()).then(|| match lst {
            None => if kind == "wifi" { "Ağlar aranıyor…" } else { "Cihazlar aranıyor…" }.to_string(),
            Some(l) if l.get("ok").and_then(|o| o.as_bool()) != Some(true) => {
                l.get("err").and_then(|e| e.as_str()).unwrap_or("Liste alınamadı").to_string()
            }
            Some(_) => if kind == "wifi" { "Ağ bulunamadı" } else { "Eşleşmiş cihaz yok" }.to_string(),
        });
        (out, on, mesaj)
    }

    pub(super) fn hizli_sayfa(&self) -> Option<ciz::HizliSayfa> {
        if self.page != "quick" {
            return None;
        }
        let (ses_ok, _, items) = self.ses_ogeleri();
        let master = items.first().map(|(_, s)| (s.vol, s.mute));
        let (ok, parlaklik) = self.hizli_veri();
        let (wifi, bt, guc) = self.hizli.as_ref().map(|h| {
            let d = h.d.lock().unwrap();
            (d.wifi, d.bt, d.power.clone())
        }).unwrap_or_default();
        let alt = self.quick_sub.map(|k| {
            let (og, on, mesaj) = self.alt_ogeler();
            ciz::HizliAlt { wifi: k == "wifi", on, satirlar: og.into_iter().map(|o| o.satir).collect(), mesaj, scroll: self.quick_scroll, fare: self.fare_ici() }
        });
        Some(ciz::HizliSayfa {
            ok,
            parlaklik,
            ses: if ses_ok { master.map(|m| m.0) } else { None },
            sessiz: master.is_some_and(|m| m.1),
            wifi,
            bt,
            guc,
            alt,
        })
    }

    fn alt_ac(&mut self, kind: Option<&'static str>) {
        self.quick_sub = kind;
        self.quick_scroll = 0;
        self.page_t = Instant::now();
        if let (Some(k), Some(h)) = (kind, &self.hizli) {
            h.getir(k);
        }
    }

    fn hizli_tikla(&mut self, pt: (f32, f32)) {
        let Some(h) = self.hizli.clone() else { return };
        if self.quick_sub.is_some() {
            return self.alt_tikla(&h, pt);
        }
        for (i, (key, _, _)) in ciz::KAROLAR.iter().enumerate() {
            if !ciz::hizli_karo(i, self.w).icinde(pt) {
                continue;
            }
            match *key {
                "wifi" | "bt" => {
                    let k: &'static str = if *key == "wifi" { "wifi" } else { "bt" };
                    let cur = { let d = h.d.lock().unwrap(); if k == "wifi" { d.wifi } else { d.bt } };
                    if cur == Some(false) {
                        h.gonder(k, "1".into()); // kapalıysa aç, listeyi göster
                    }
                    self.alt_ac(Some(k));
                }
                "power" => {
                    let cur = h.d.lock().unwrap().power.clone();
                    if let Some(i) = hizli_izle::GUC.iter().position(|g| Some(*g) == cur.as_deref()) {
                        h.gonder("guc", hizli_izle::GUC[(i + 1) % 3].into());
                    }
                }
                "snip" => win_tuslari(&[0x10, 0x53]), // Win+Shift+S
                "lock" => unsafe {
                    let _ = windows::Win32::System::Shutdown::LockWorkStation();
                },
                _ => win_tuslari(&[0x41]), // Win+A
            }
            return;
        }
    }

    fn alt_tikla(&mut self, h: &hizli_izle::Hizli, pt: (f32, f32)) {
        let Some(kind) = self.quick_sub else { return };
        if ciz::alt_geri().icinde(pt) {
            return self.alt_ac(None);
        }
        let sw = ciz::alt_anahtar(self.w);
        if (Kutu { x: sw.x - 6.0, y: sw.y - 6.0, w: sw.w + 12.0, h: sw.h + 12.0 }).icinde(pt) {
            let on = { let d = h.d.lock().unwrap(); if kind == "wifi" { d.wifi } else { d.bt } };
            if let Some(on) = on {
                h.gonder(kind, if on { "0" } else { "1" }.into());
                h.d.lock().unwrap().lists.remove(kind);
                if !on {
                    let h = h.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(2500));
                        h.getir(kind);
                    });
                }
            }
            return;
        }
        if pt.1 < ciz::SUB_HEAD {
            return;
        }
        let (items, _, _) = self.alt_ogeler();
        for (i, it) in items.iter().enumerate().skip(self.quick_scroll).take(ciz::SUB_ROWS) {
            if !ciz::alt_satir(i, self.quick_scroll, self.w).icinde(pt) {
                continue;
            }
            let k = it.key.clone();
            if h.d.lock().unwrap().connecting.contains_key(&k) {
                return;
            }
            if k == "+pair" {
                return kabuk("ms-settings:bluetooth");
            }
            let Some(item) = &it.item else { return };
            let b = |key: &str| item.get(key).and_then(|x| x.as_bool()).unwrap_or(false);
            h.d.lock().unwrap().results.remove(&k);
            if kind == "wifi" {
                if b("connected") {
                    h.baglan("wifi", k, None, false);
                } else if b("secure") && !b("saved") {
                    self.istek = Some(super::Istek::Sifre(k, false));
                } else {
                    h.baglan("wifi", k.clone(), None, true);
                    self.sifre_bekle = Some(k); // kayıtlı şifre tutmazsa sorulur
                }
            } else if b("can_connect") {
                h.baglan("bt", k, None, !b("connected"));
            }
            return;
        }
    }

    pub(super) fn not_ekle(&mut self, t: String) {
        self.notlar.insert(0, (t, false));
        self.notlar.truncate(100);
        self.notes_scroll = 0.0;
        self.notlar_kaydet();
    }

    pub(super) fn sifreyle_baglan(&mut self, ssid: String, pw: String) {
        if let Some(h) = &self.hizli {
            h.d.lock().unwrap().results.remove(&ssid);
            h.baglan("wifi", ssid.clone(), Some(pw), true);
            self.sifre_bekle = Some(ssid);
        }
    }

    /// Bağlanma bitince: şifre gerekiyorsa sor (Python: watch_wifi_result).
    fn sifre_bak(&mut self) {
        let (Some(ssid), Some(h)) = (self.sifre_bekle.clone(), &self.hizli) else { return };
        let d = h.d.lock().unwrap();
        if d.connecting.contains_key(&ssid) {
            return;
        }
        let Some(r) = d.results.get(&ssid) else { return };
        if r.get("need_password").and_then(|x| x.as_bool()) == Some(true) {
            let yanlis = r.get("err").and_then(|e| e.as_str()) == Some("Şifre yanlış");
            drop(d);
            self.istek = Some(super::Istek::Sifre(ssid, yanlis));
        }
        self.sifre_bekle = None;
    }

    /// Bu sayfaların tıklamaları; sayfa bunlardan biri değilse false. pt: içerik koordinatı.
    pub(super) fn sayfa_tikla(&mut self, hwnd: HWND, pt: (f32, f32)) -> bool {
        match self.page {
            "quick" => self.hizli_tikla(pt),
            "vol" => {}
            "clip" => {
                if let Some(i) = self.pano_at(pt) {
                    self.skip_clip = true;
                    pano::yaz(hwnd, &self.clips[i]);
                    self.flash = Some((i, Instant::now()));
                }
            }
            "pomo" => {
                let k = self.pomo_kutular();
                if k.start.icinde(pt) {
                    self.pomo_baslat_duraklat();
                } else if k.reset.icinde(pt) {
                    self.pomo_sifirla();
                } else if k.mode.icinde(pt) {
                    self.pomo_focus = !self.pomo_focus;
                    self.pomo_sifirla();
                } else if k.add.icinde(pt) {
                    self.istek = Some(super::Istek::Not);
                } else if let Some(i) = self.not_at(pt) {
                    self.notlar[i].1 = !self.notlar[i].1;
                    self.notlar_kaydet();
                }
            }
            _ => return false,
        }
        true
    }

    /// Pomodoro / pano sayfasında sağ tık menüsü. Gösterildiyse true.
    pub(super) fn sayfa_menu(&mut self, hwnd: HWND) -> bool {
        if !self.expanded || !matches!(self.page, "pomo" | "clip") {
            return false;
        }
        let pt = self.fare_ici();
        let i = if self.page == "pomo" { self.not_at(pt) } else { self.pano_at(pt) };
        if self.page == "pomo" && i.is_none() {
            return false;
        }
        unsafe {
            let Ok(m) = CreatePopupMenu() else { return true };
            if self.page == "pomo" {
                let _ = AppendMenuW(m, MF_STRING, 1, w!("Notu sil"));
            } else {
                if i.is_some() {
                    let _ = AppendMenuW(m, MF_STRING, 1, w!("Bunu sil"));
                }
                let _ = AppendMenuW(m, MF_STRING, 2, w!("Geçmişi temizle"));
            }
            let mut p = windows::Win32::Foundation::POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, None);
            let _ = DestroyMenu(m);
            match (cmd.0, i) {
                (1, Some(i)) if self.page == "pomo" => {
                    self.notlar.remove(i);
                    self.notlar_kaydet();
                }
                (1, Some(i)) => {
                    self.clips.remove(i);
                }
                (2, _) => self.clips.clear(),
                _ => {}
            }
        }
        true
    }

    /// Fare tekerleği: listeleri kaydırır; kaydıracak bir şey yoksa sayfalar arasında geçer.
    pub(super) fn tekerlek(&mut self, delta: i16) {
        if !self.expanded || self.notif_cur.is_some() {
            return;
        }
        let adim = if delta > 0 { -1i64 } else { 1 };
        match self.page {
            "notif" => {
                let n = self.notif_gecmis().len();
                self.notif_scroll = (self.notif_scroll as i64 + adim).clamp(0, n.saturating_sub(ciz::N_ROWS) as i64) as usize;
                return;
            }
            "quick" if self.quick_sub.is_some() => {
                let n = self.alt_ogeler().0.len();
                self.quick_scroll = (self.quick_scroll as i64 + adim).clamp(0, n.saturating_sub(ciz::SUB_ROWS) as i64) as usize;
                return;
            }
            "pomo" => {
                let k = self.pomo_kutular();
                let a = k.alan;
                if k.toplam > a.h && (Kutu { x: a.x - 6.0, y: a.y - 4.0, w: a.w + 12.0, h: a.h + 8.0 }).icinde(self.fare_ici()) {
                    self.notes_scroll = (self.notes_scroll - delta as f32 / 120.0 * 39.0).clamp(0.0, k.toplam - a.h);
                    return;
                }
            }
            _ => {}
        }
        if self.son_tekerlek.elapsed().as_millis() > 400 {
            self.son_tekerlek = Instant::now();
            let t = self.sekmeler();
            let i = t.iter().position(|p| *p == self.page).unwrap_or(0);
            self.set_page(t[(i + 1) % t.len()]);
        }
    }

    /// Sayfanın içerik yüksekliği (sekme çubuğu hariç)
    pub(super) fn sayfa_h(&mut self) -> Option<(f32, f32)> {
        Some(match self.page {
            "pomo" => (ciz::POMO_W, self.pomo_kutular().h),
            "quick" if self.quick_sub.is_some() => (super::SYS.0, ciz::alt_h(self.alt_ogeler().0.len())),
            "clip" | "vol" | "quick" => super::SYS,
            _ => return None,
        })
    }

    /// Açık sayfaya göre izleyicileri sık / seyrek çalıştırır, listeyi gerekince yeniler.
    pub(super) fn izleyiciler(&mut self) {
        use std::sync::atomic::Ordering::Relaxed;
        let big = self.expanded && self.notif_cur.is_none();
        let ses_on = big && matches!(self.page, "vol" | "quick");
        let hizli_on = big && self.page == "quick";
        if let Some(s) = &self.ses {
            if s.aktif.swap(ses_on, Relaxed) != ses_on && ses_on {
                s.uyandir();
            }
        }
        if let Some(h) = &self.hizli {
            if h.aktif.swap(hizli_on, Relaxed) != hizli_on && hizli_on {
                h.uyandir();
            }
            if let (true, Some(k)) = (hizli_on, self.quick_sub) {
                if h.d.lock().unwrap().eski(k, 6) {
                    h.getir(k);
                }
            }
        }
        if !hizli_on && !self.pencere_acik {
            self.quick_sub = None;
        }
        self.sifre_bak();
    }
}
