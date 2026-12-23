// Dinamik Ada v2.1
// Adanın ayarları: ada_ayar.json (ayarlar uygulaması yazar, ada her saniye bakıp canlı uygular).
// Anahtarlar ve sınırlar Python adasındakiyle (island_qt.py apply_settings) aynı.
use std::path::Path;

use serde_json::Value;

use crate::veri;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sekil {
    Kapsul,
    Centik,
}

#[derive(Clone, Debug)]
pub struct Ayar {
    pub autohide: bool,
    pub glass_tint: f32,
    pub corner_radius: f32,
    pub shape: Sekil,
    pub accent: bool,
    pub accent_strength: f32,
    pub notif_seconds: f32,
    pub greet_on: bool,
    pub pos: Option<(i32, i32)>,
    pub reset_pos: bool,
    pub hava: super::hava::HavaAyar,
    /// büyük haldeki sekmeler, soldan sağa ("main" hep ilk)
    pub tabs: Vec<&'static str>,
    pub pomo_sound: bool,
    pub pomo_focus_min: f32,
    pub pomo_break_min: f32,
}

pub const ALL_PAGES: [&str; 8] = ["main", "quick", "notif", "sys", "apps", "pomo", "clip", "vol"];

impl Default for Ayar {
    fn default() -> Self {
        Ayar {
            autohide: true,
            glass_tint: 0.5,
            corner_radius: 26.0,
            shape: Sekil::Kapsul,
            accent: true,
            accent_strength: 0.85,
            notif_seconds: 20.0,
            greet_on: true,
            pos: None,
            reset_pos: false,
            hava: super::hava::HavaAyar { auto: true, manual: None, minutes: 15 },
            tabs: vec!["main", "quick", "sys", "apps", "pomo", "clip", "vol"],
            pomo_sound: true,
            pomo_focus_min: 25.0,
            pomo_break_min: 5.0,
        }
    }
}

fn num(v: &Value, key: &str, cur: f32, lo: f32, hi: f32) -> f32 {
    v.get(key).and_then(|x| x.as_f64()).map(|x| (x as f32).clamp(lo, hi)).unwrap_or(cur)
}

fn flag(v: &Value, key: &str, cur: bool) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(cur)
}

impl Ayar {
    /// Dosyayı okur; okunamazsa (yazılırken yakalandıysa) None: eski ayarlar kalır.
    pub fn oku(p: &Path, onceki: &Ayar) -> Option<Ayar> {
        let v = if p.exists() { veri::read_json(p)? } else { Value::Object(Default::default()) };
        if !v.is_object() {
            return None;
        }
        let c = onceki;
        let pos = match (v.get("x").and_then(|x| x.as_i64()), v.get("y").and_then(|x| x.as_i64())) {
            (Some(x), Some(y)) => Some((x as i32, y as i32)),
            _ => None,
        };
        Some(Ayar {
            autohide: flag(&v, "autohide", c.autohide),
            glass_tint: num(&v, "glass_tint", c.glass_tint, 0.15, 0.95),
            corner_radius: num(&v, "corner_radius", c.corner_radius, 8.0, 40.0).round(),
            shape: if v.get("shape").and_then(|x| x.as_str()) == Some("notch") { Sekil::Centik } else { Sekil::Kapsul },
            accent: flag(&v, "accent", c.accent),
            accent_strength: num(&v, "accent_strength", c.accent_strength, 0.1, 1.0),
            notif_seconds: num(&v, "notif_seconds", c.notif_seconds, 3.0, 120.0),
            greet_on: flag(&v, "greet_on", true),
            pos,
            reset_pos: flag(&v, "reset_pos", false),
            hava: {
                let auto = flag(&v, "auto_location", c.hava.auto);
                // elle verilen yer: ["Kocaeli", "İzmit"] (yalnızca otomatik kapalıyken)
                let manual = v.get("place").and_then(|p| p.as_array()).filter(|a| !auto && a.len() == 2).and_then(|a| {
                    let (il, ilce) = (a[0].as_str()?, a[1].as_str()?);
                    (!il.is_empty() && !ilce.is_empty()).then(|| (il.to_string(), ilce.to_string()))
                });
                let minutes = num(&v, "weather_minutes", c.hava.minutes as f32, 1.0, 100.0) as u64;
                super::hava::HavaAyar { auto, manual, minutes }
            },
            tabs: match v.get("tabs").and_then(|t| t.as_array()) {
                Some(a) => {
                    let mut t = vec!["main"];
                    for n in a.iter().filter_map(|x| x.as_str()) {
                        if let Some(p) = ALL_PAGES.iter().find(|p| **p == n) {
                            if !t.contains(p) {
                                t.push(p);
                            }
                        }
                    }
                    t
                }
                None => c.tabs.clone(),
            },
            pomo_sound: flag(&v, "pomo_sound", true),
            pomo_focus_min: num(&v, "pomo_focus_min", c.pomo_focus_min, 1.0, 180.0).floor(),
            pomo_break_min: num(&v, "pomo_break_min", c.pomo_break_min, 1.0, 60.0).floor(),
        })
    }
}

/// Yalnızca verilen anahtarları değiştirir (Null: siler); ayarlar uygulamasının yazdıkları korunur.
pub fn guncelle(p: &Path, kv: &[(&str, Value)]) {
    let mut v = if p.exists() {
        match veri::read_json(p) {
            Some(v) => v,
            None => return, // okunamadı: üzerine yazıp ayarları silme
        }
    } else {
        serde_json::json!({})
    };
    let Some(m) = v.as_object_mut() else { return };
    for (k, val) in kv {
        if val.is_null() {
            m.remove(*k);
        } else {
            m.insert(k.to_string(), val.clone());
        }
    }
    veri::write_json(p, &v);
}
