// Dinamik Ada v2.1
// Büyük haldeki sayfalar: ses, Pomodoro + notlar, pano geçmişi, hızlı ayarlar (ve Wi-Fi / Bluetooth
// listesi). Ölçüler Python adasıyla (island_qt.py draw_vol, draw_pomo, draw_clip, draw_quick,
// draw_quick_sub) aynı; koordinatlar sekme çubuğunun altından başlar.
use windows::core::Result;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;

use super::{pt, rgba, AdaCizici, Hiza, Kutu, Renk};

// ---------- sahne verileri ----------

pub struct SesSatir {
    pub label: String,
    pub vol: f32,
    pub mute: bool,
}

pub struct SesSayfa {
    pub ok: bool,
    pub err: String,
    pub items: Vec<SesSatir>,
}

pub struct PomoSayfa {
    pub focus: bool,
    pub kalan: f32,
    pub toplam: f32,
    pub calisiyor: bool,
    /// notlar: sarılmış satırları ve tamamlandı mı
    pub notlar: Vec<(Vec<String>, bool)>,
    pub scroll: f32,
    pub hover: Option<usize>,
}

pub struct PanoSayfa {
    pub satirlar: Vec<String>,
    pub hover: Option<usize>,
    /// az önce kopyalanan satır
    pub flash: Option<usize>,
}

pub struct AltSatir {
    pub name: String,
    pub icon: &'static str,
    /// Wi-Fi sinyali (0-4)
    pub bars: Option<u8>,
    pub status: String,
    pub on: bool,
    pub lock: bool,
    pub dim: bool,
}

/// Wi-Fi ya da Bluetooth listesi
pub struct HizliAlt {
    pub wifi: bool,
    pub on: Option<bool>,
    pub satirlar: Vec<AltSatir>,
    /// liste boşken gösterilecek yazı
    pub mesaj: Option<String>,
    pub scroll: usize,
    pub fare: (f32, f32),
}

pub struct HizliSayfa {
    pub ok: bool,
    pub parlaklik: Option<f32>,
    pub ses: Option<f32>,
    pub sessiz: bool,
    pub wifi: Option<bool>,
    pub bt: Option<bool>,
    pub guc: Option<String>,
    pub alt: Option<HizliAlt>,
}

// ---------- ölçüler (tıklamalar için de kullanılır) ----------

/// i. ses kaydırıcısı: (merkez x, kaydırıcı, isim/yüzde kutusu)
pub fn ses_kutu(i: usize, n: usize, w: f32) -> (f32, Kutu, Kutu) {
    let left = (w - n as f32 * 52.0) / 2.0;
    let cx = left + 52.0 * (i as f32 + 0.5);
    (cx, Kutu { x: cx - 13.0, y: 10.0, w: 26.0, h: 66.0 }, Kutu { x: cx - 25.0, y: 80.0, w: 50.0, h: 36.0 })
}

/// Hızlı ayarlar kaydırıcıları: 0 parlaklık, 1 ses
pub fn hizli_pill(i: usize) -> (f32, Kutu, Kutu) {
    let cx = 38.0 + 52.0 * i as f32;
    (cx, Kutu { x: cx - 13.0, y: 10.0, w: 26.0, h: 66.0 }, Kutu { x: cx - 25.0, y: 80.0, w: 50.0, h: 36.0 })
}

/// (anahtar, ikon, etiket)
pub const KAROLAR: [(&str, &str, &str); 6] = [
    ("wifi", "wifi", "Wi-Fi"),
    ("bt", "bt", "Bluetooth"),
    ("power", "bolt", "Güç modu"),
    ("snip", "snip", "Ekran alıntısı"),
    ("lock", "lock", "Kilitle"),
    ("win", "grid", "Tüm ayarlar"),
];

pub fn hizli_karo(i: usize, w: f32) -> Kutu {
    let (left, gap, th) = (132.0, 8.0, 50.0);
    let tw = (w - 16.0 - left - 2.0 * gap) / 3.0;
    Kutu { x: left + (i % 3) as f32 * (tw + gap), y: 10.0 + (i / 3) as f32 * (th + 8.0), w: tw, h: th }
}

pub const SUB_ROW: f32 = 34.0;
pub const SUB_HEAD: f32 = 40.0;
pub const SUB_ROWS: usize = 5;

pub fn alt_geri() -> Kutu {
    Kutu { x: 10.0, y: 4.0, w: 120.0, h: 32.0 }
}
pub fn alt_anahtar(w: f32) -> Kutu {
    Kutu { x: w - 16.0 - 40.0, y: 9.0, w: 40.0, h: 22.0 }
}
pub fn alt_satir(i: usize, scroll: usize, w: f32) -> Kutu {
    Kutu { x: 10.0, y: SUB_HEAD + (i as f32 - scroll as f32) * SUB_ROW, w: w - 20.0, h: SUB_ROW - 2.0 }
}
pub fn alt_h(n: usize) -> f32 {
    SUB_HEAD + n.clamp(1, SUB_ROWS) as f32 * SUB_ROW + 12.0
}

pub const CLIP_MAX: usize = 12;
pub const CLIP_ROWS: usize = 5;
pub fn pano_satir(i: usize, w: f32) -> Kutu {
    Kutu { x: 20.0, y: 10.0 + i as f32 * 21.0, w: w - 40.0, h: 19.0 }
}

pub const POMO_W: f32 = 420.0;
/// notları sarma genişliği (kaydırma çubuğuna yer bırakır)
pub const NOT_SAR: f32 = POMO_W - 242.0;
const NOT_LH: f32 = 13.0;
const NOT_AREA_MAX: f32 = 168.0;

pub struct PomoKutular {
    pub start: Kutu,
    pub reset: Kutu,
    pub mode: Kutu,
    pub add: Kutu,
    /// notların görünen alanı
    pub alan: Kutu,
    /// görünen notlar: (indeks, kutu)
    pub notlar: Vec<(usize, Kutu)>,
    /// notların toplam yüksekliği
    pub toplam: f32,
    pub h: f32,
}

/// satir_sayilari: her notun satır sayısı
pub fn pomo_kutular(satir_sayilari: &[usize], scroll: f32, w: f32) -> PomoKutular {
    let mut y = 0.0;
    let mut pos = Vec::new();
    for (i, &n) in satir_sayilari.iter().enumerate() {
        let hh = n as f32 * NOT_LH + 6.0;
        pos.push((i, y, hh));
        y += hh + 2.0;
    }
    let area_h = y.min(NOT_AREA_MAX);
    let nx = 196.0;
    let alan = Kutu { x: nx, y: 30.0, w: w - 20.0 - nx, h: area_h };
    let notlar = pos
        .into_iter()
        .map(|(i, vy, hh)| (i, Kutu { x: nx, y: alan.y + vy - scroll, w: alan.w, h: hh }))
        .filter(|(_, r)| r.y + r.h >= alan.y && r.y <= alan.y + alan.h)
        .collect();
    let add_y = (alan.y + area_h + 4.0).max(94.0);
    let add = Kutu { x: nx, y: add_y, w: w - 20.0 - nx, h: 20.0 };
    PomoKutular {
        start: Kutu { x: 24.0, y: 80.0, w: 62.0, h: 24.0 },
        reset: Kutu { x: 92.0, y: 80.0, w: 46.0, h: 24.0 },
        mode: Kutu { x: 144.0, y: 80.0, w: 34.0, h: 24.0 },
        add,
        alan,
        notlar,
        toplam: y,
        h: (add.y + add.h + 8.0).max(120.0).min(290.0 - super::TAB_H - 6.0),
    }
}

fn soluk(c: D2D1_COLOR_F, op: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { a: c.a * op, ..c }
}

impl AdaCizici {
    /// Metni genişliğe göre satırlara böler; sığmayan uzun kelimeler karakterden bölünür (Python: wrap_text).
    pub fn sar(&mut self, text: &str, width: f32) -> Vec<String> {
        if let Some(l) = self.sarma.get(text) {
            return l.clone();
        }
        let olc = |s: &str| unsafe { self.olc(s, &self.f_n_body) };
        let mut lines = Vec::new();
        for para in text.split('\n') {
            let mut cur = String::new();
            for word in para.split(' ') {
                let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
                if olc(&cand) <= width {
                    cur = cand;
                    continue;
                }
                if !cur.is_empty() {
                    lines.push(std::mem::take(&mut cur));
                }
                let mut wd: Vec<char> = word.chars().collect();
                while wd.len() > 1 && olc(&wd.iter().collect::<String>()) > width {
                    let mut k = 1;
                    while k < wd.len() - 1 && olc(&wd[..k + 1].iter().collect::<String>()) <= width {
                        k += 1;
                    }
                    lines.push(wd[..k].iter().collect());
                    wd.drain(..k);
                }
                cur = wd.into_iter().collect();
            }
            lines.push(cur);
        }
        if self.sarma.len() > 200 {
            self.sarma.clear();
        }
        self.sarma.insert(text.to_string(), lines.clone());
        lines
    }

    /// Dikey kaydırıcı: yuvarlak zemin ve alttan dolan kısım.
    unsafe fn dikey_dolgu(&self, r: Kutu, v: f32, col: D2D1_COLOR_F, op: f32) -> Result<()> {
        self.rrect(r.x, r.y, r.w, r.h, 13.0, rgba(255, 255, 255, 28.0 / 255.0 * op))?;
        let fh = r.h * v.clamp(0.0, 1.0);
        if fh <= 0.0 {
            return Ok(());
        }
        let rc = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h }, radiusX: 13.0, radiusY: 13.0 };
        let g = self.factory.CreateRoundedRectangleGeometry(&rc)?;
        let b = self.rt.CreateSolidColorBrush(&soluk(col, op), None)?;
        let dolu = D2D_RECT_F { left: r.x, top: r.y + r.h - fh, right: r.x + r.w, bottom: r.y + r.h };
        let rg = self.factory.CreateRectangleGeometry(&dolu)?;
        // kesişim: kaydırıcının yuvarlak şekli içinde kalan dolu dikdörtgen
        let pg = self.factory.CreatePathGeometry()?;
        let sink = pg.Open()?;
        rg.CombineWithGeometry(&g, D2D1_COMBINE_MODE_INTERSECT, None, 0.25, &sink)?;
        sink.Close()?;
        self.rt.FillGeometry(&pg, &b, None);
        Ok(())
    }

    /// Ses karıştırıcı: ana ses + uygulamalar (Python: draw_vol).
    pub(super) unsafe fn ciz_ses(&self, w: f32, s: &SesSayfa, ink: D2D1_COLOR_F, op: f32) -> Result<()> {
        if !s.ok {
            let (t, c) = if s.err.is_empty() { ("Ses bilgisi alınıyor…", Renk::INK_2) } else { (s.err.as_str(), Renk::BAD) };
            return self.metin(w / 2.0, 62.0, t, &self.f_artist, c, Hiza::Orta, None, op).map(|_| ());
        }
        for (i, it) in s.items.iter().enumerate() {
            let (cx, pill, _) = ses_kutu(i, s.items.len(), w);
            let col = if it.mute { rgba(255, 255, 255, 70.0 / 255.0) } else { ink };
            self.dikey_dolgu(pill, it.vol, col, op)?;
            self.metin(cx, 91.0, &it.label, &self.f_tiny, Renk::INK_2, Hiza::Orta, Some(48.0), op)?;
            if it.mute {
                self.metin(cx, 106.0, "Sessiz", &self.f_tiny, Renk::INK_3, Hiza::Orta, None, op)?;
            } else {
                self.metin(cx, 106.0, &format!("{}", (it.vol * 100.0).round() as i32), &self.f_time_s, Renk::INK, Hiza::Orta, None, op)?;
            }
        }
        Ok(())
    }

    unsafe fn hap(&self, r: Kutu, label: &str, strong: bool, op: f32) -> Result<()> {
        let bg = if strong { Renk::ICE } else { rgba(255, 255, 255, 30.0 / 255.0) };
        self.rrect(r.x, r.y, r.w, r.h, r.h / 2.0, soluk(bg, op))?;
        let fg = if strong { rgba(0x0b, 0x1a, 0x26, 1.0) } else { Renk::INK };
        self.metin(r.x + r.w / 2.0, r.y + r.h / 2.0, label, &self.f_pill, fg, Hiza::Orta, None, op)?;
        Ok(())
    }

    /// Pomodoro sayacı ve hızlı notlar (Python: draw_pomo).
    pub(super) unsafe fn ciz_pomo(&self, w: f32, p: &PomoSayfa, op: f32) -> Result<()> {
        let kalan = p.kalan.max(0.0).ceil() as i32;
        let col = if p.focus { rgba(0xff, 0x9b, 0x85, 1.0) } else { rgba(0x6f, 0xe3, 0xa8, 1.0) };
        self.metin(24.0, 16.0, if p.focus { "Odak" } else { "Mola" }, &self.f_tiny, col, Hiza::Sol, None, op)?;
        self.metin(24.0, 42.0, &format!("{:02}:{:02}", kalan / 60, kalan % 60), &self.f_pomo, Renk::INK, Hiza::Sol, None, op)?;
        self.rrect(24.0, 62.0, 154.0, 4.0, 2.0, rgba(255, 255, 255, 40.0 / 255.0 * op))?;
        let frac = if p.toplam > 0.0 { (1.0 - p.kalan / p.toplam).clamp(0.0, 1.0) } else { 0.0 };
        if frac > 0.0 {
            self.rrect(24.0, 62.0, 154.0 * frac, 4.0, 2.0, soluk(col, op))?;
        }
        let k = pomo_kutular(&p.notlar.iter().map(|(l, _)| l.len()).collect::<Vec<_>>(), p.scroll, w);
        self.hap(k.start, if p.calisiyor { "Duraklat" } else { "Başlat" }, true, op)?;
        self.hap(k.reset, "Sıfırla", false, op)?;
        self.hap(k.mode, if p.focus { "Mola" } else { "Odak" }, false, op)?;

        self.metin(196.0, 16.0, "Notlar", &self.f_tiny, Renk::INK_2, Hiza::Sol, None, op)?;
        if p.notlar.is_empty() {
            self.metin(196.0, 44.0, "Henüz not yok", &self.f_tiny, Renk::INK_3, Hiza::Sol, None, op)?;
        }
        let a = k.alan;
        self.rt.PushAxisAlignedClip(&D2D_RECT_F { left: a.x, top: a.y, right: a.x + a.w, bottom: a.y + a.h }, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        let st = self.round_stroke()?;
        for (i, r) in &k.notlar {
            let (lines, done) = &p.notlar[*i];
            if p.hover == Some(*i) {
                self.rrect(r.x, r.y, r.w, r.h, 7.0, rgba(255, 255, 255, 30.0 / 255.0 * op))?;
            }
            let c = pt(r.x + 9.0, r.y + 9.5);
            let e = D2D1_ELLIPSE { point: c, radiusX: 5.0, radiusY: 5.0 };
            if *done {
                let b = self.rt.CreateSolidColorBrush(&rgba(80, 200, 140, 230.0 / 255.0 * op), None)?;
                self.rt.FillEllipse(&e, &b);
            }
            let b = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, 150.0 / 255.0 * op), None)?;
            self.rt.DrawEllipse(&e, &b, 1.2, None);
            if *done {
                let b = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, op), None)?;
                self.rt.DrawLine(pt(c.x - 2.5, c.y), pt(c.x - 0.5, c.y + 2.2), &b, 1.4, &st);
                self.rt.DrawLine(pt(c.x - 0.5, c.y + 2.2), pt(c.x + 3.0, c.y - 2.4), &b, 1.4, &st);
            }
            let fg = if *done { rgba(0x77, 0x77, 0x77, 1.0) } else { Renk::INK };
            for (j, ln) in lines.iter().enumerate() {
                let ly = r.y + 9.5 + j as f32 * 13.0;
                if ly < a.y - 8.0 || ly > a.y + a.h + 8.0 {
                    continue;
                }
                let tw = self.metin(r.x + 20.0, ly, ln, &self.f_n_body, fg, Hiza::Sol, None, op)?;
                if *done && tw > 0.0 {
                    let b = self.rt.CreateSolidColorBrush(&soluk(fg, op), None)?;
                    self.rt.DrawLine(pt(r.x + 20.0, ly + 0.5), pt(r.x + 20.0 + tw, ly + 0.5), &b, 1.0, None);
                }
            }
        }
        self.rt.PopAxisAlignedClip();
        if k.toplam > a.h && a.h > 0.0 {
            let max_s = k.toplam - a.h;
            let th = (a.h * a.h / k.toplam).max(16.0);
            let ty = a.y + (p.scroll / max_s) * (a.h - th);
            self.rrect(a.x + a.w - 3.0, ty, 3.0, th, 1.5, rgba(255, 255, 255, 90.0 / 255.0 * op))?;
        }
        self.metin(196.0, k.add.y + k.add.h / 2.0, "+ Not ekle", &self.f_n_body, Renk::ICE, Hiza::Sol, None, op)?;
        Ok(())
    }

    /// Pano geçmişi (Python: draw_clip). h: içerik yüksekliği
    pub(super) unsafe fn ciz_pano(&self, w: f32, h: f32, p: &PanoSayfa, op: f32) -> Result<()> {
        if p.satirlar.is_empty() {
            self.ikon("clip", w / 2.0, h / 2.0 - 22.0, 18.0, soluk(Renk::INK_3, op), 1.5)?;
            self.metin(w / 2.0, h / 2.0 + 2.0, "Pano geçmişi boş", &self.f_artist, Renk::INK_2, Hiza::Orta, None, op)?;
            self.metin(w / 2.0, h / 2.0 + 20.0, "Bir şey kopyalayınca burada görünür", &self.f_tiny, Renk::INK_3, Hiza::Orta, None, op)?;
            return Ok(());
        }
        for (i, t) in p.satirlar.iter().take(CLIP_ROWS).enumerate() {
            let r = pano_satir(i, w);
            let flash = p.flash == Some(i);
            let bg = if flash {
                rgba(0x6f, 0xe3, 0xa8, 90.0 / 255.0)
            } else {
                rgba(255, 255, 255, if p.hover == Some(i) { 40.0 } else { 14.0 } / 255.0)
            };
            self.rrect(r.x, r.y, r.w, r.h, 7.0, soluk(bg, op))?;
            let line = if flash { "Kopyalandı".to_string() } else { t.split_whitespace().collect::<Vec<_>>().join(" ") };
            self.metin(r.x + 9.0, r.y + r.h / 2.0, &line, &self.f_n_body, Renk::INK, Hiza::Sol, Some(r.w - 18.0), op)?;
        }
        Ok(())
    }

    /// Hızlı ayarlar: parlaklık ve ses kaydırıcıları, 6 karo (Python: draw_quick).
    pub(super) unsafe fn ciz_hizli(&self, w: f32, q: &HizliSayfa, ink: D2D1_COLOR_F, op: f32) -> Result<()> {
        if let Some(alt) = &q.alt {
            return self.ciz_hizli_alt(w, alt, ink, op);
        }
        let koyu = rgba(16, 22, 32, 1.0);
        for (i, (v, ad, ikon)) in [(q.parlaklik, "Parlaklık", "sun"), (q.ses, "Ses", "vol")].into_iter().enumerate() {
            let (cx, pill, _) = hizli_pill(i);
            let muted = i == 1 && q.sessiz;
            self.dikey_dolgu(pill, v.unwrap_or(0.0), if muted { rgba(255, 255, 255, 70.0 / 255.0) } else { ink }, op)?;
            let dark = v.unwrap_or(0.0) > 0.2 && !muted;
            let ic = if dark { rgba(16, 22, 32, 220.0 / 255.0) } else { Renk::INK_2 };
            self.ikon(ikon, cx, pill.y + pill.h - 12.0, 12.0, soluk(ic, op), 1.5)?;
            self.metin(cx, 91.0, ad, &self.f_tiny, Renk::INK_2, Hiza::Orta, Some(50.0), op)?;
            let (txt, f, c) = match v {
                None => ("—".to_string(), &self.f_tiny, Renk::INK_3),
                Some(_) if muted => ("Sessiz".to_string(), &self.f_tiny, Renk::INK),
                Some(x) => (format!("{}", (x * 100.0).round() as i32), &self.f_time_s, Renk::INK),
            };
            self.metin(cx, 106.0, &txt, f, c, Hiza::Orta, None, op)?;
        }
        for (i, (key, ikon, label)) in KAROLAR.iter().enumerate() {
            let r = hizli_karo(i, w);
            let (on, sub, var) = match *key {
                "wifi" | "bt" => {
                    let st = if *key == "wifi" { q.wifi } else { q.bt };
                    let sub = if !q.ok { "…" } else { match st { None => "—", Some(true) => "Açık", Some(false) => "Kapalı" } };
                    (st == Some(true), sub.to_string(), st.is_some())
                }
                "power" => {
                    let sub = if !q.ok {
                        "…"
                    } else {
                        match q.guc.as_deref() {
                            Some("verimli") => "Verimli",
                            Some("dengeli") => "Dengeli",
                            Some("performans") => "Performans",
                            _ => "—",
                        }
                    };
                    (q.guc.as_deref() == Some("performans"), sub.to_string(), q.guc.is_some())
                }
                _ => (false, String::new(), true),
            };
            self.rrect(r.x, r.y, r.w, r.h, 12.0, soluk(if on { ink } else { rgba(255, 255, 255, 26.0 / 255.0) }, op))?;
            let fg = if on { koyu } else if var || !q.ok { Renk::INK } else { Renk::INK_3 };
            self.ikon(ikon, r.x + 17.0, r.y + 17.0, 14.0, soluk(fg, op), 1.55)?;
            if matches!(*key, "wifi" | "bt") {
                self.ikon("chev", r.x + r.w - 12.0, r.y + 37.0, 9.0, soluk(fg, op), 1.5)?;
            }
            if !sub.is_empty() {
                let sc = if on { rgba(16, 22, 32, 190.0 / 255.0) } else { Renk::INK_2 };
                self.metin(r.x + r.w - 9.0, r.y + 17.0, &sub, &self.f_tiny, sc, Hiza::Sag, Some(r.w - 34.0), op)?;
            }
            self.metin(r.x + 11.0, r.y + 37.0, label, &self.f_tiny, fg, Hiza::Sol, Some(r.w - 16.0), op)?;
        }
        Ok(())
    }

    unsafe fn wifi_cubuk(&self, cx: f32, cy: f32, bars: u8, col: D2D1_COLOR_F, op: f32) -> Result<()> {
        let st = self.round_stroke()?;
        for (i, r) in [3.5f32, 7.0, 10.5].into_iter().enumerate() {
            let lit = bars as usize >= i + 2 || (i == 0 && bars >= 1);
            let c = if lit { col } else { D2D1_COLOR_F { a: 70.0 / 255.0, ..col } };
            let b = self.rt.CreateSolidColorBrush(&soluk(c, op), None)?;
            let p: Vec<_> = (0..=12)
                .map(|k| (50.0 + 80.0 * k as f32 / 12.0f32).to_radians())
                .map(|a| pt(cx + r * a.cos(), cy + 4.0 - r * a.sin()))
                .collect();
            let g = self.polyline(&p, false)?;
            self.rt.DrawGeometry(&g, &b, 1.5, &st);
        }
        let b = self.rt.CreateSolidColorBrush(&soluk(col, op), None)?;
        self.rt.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy + 4.0), radiusX: 1.3, radiusY: 1.3 }, &b);
        Ok(())
    }

    /// Wi-Fi ağları / Bluetooth cihazları (Python: draw_quick_sub).
    unsafe fn ciz_hizli_alt(&self, w: f32, a: &HizliAlt, ink: D2D1_COLOR_F, op: f32) -> Result<()> {
        let ad = if a.wifi { "Wi-Fi" } else { "Bluetooth" };
        let back = alt_geri();
        self.ikon("back", back.x + 10.0, back.y + back.h / 2.0, 12.0, soluk(Renk::INK, op), 1.6)?;
        self.metin(back.x + 24.0, back.y + back.h / 2.0, ad, &self.f_small_title, Renk::INK, Hiza::Sol, None, op)?;
        // anahtar
        let sw = alt_anahtar(w);
        let on = a.on == Some(true);
        self.rrect(sw.x, sw.y, sw.w, sw.h, sw.h / 2.0, soluk(if on { ink } else { rgba(255, 255, 255, 46.0 / 255.0) }, op))?;
        let kx = if on { sw.x + sw.w - 11.0 } else { sw.x + 11.0 };
        let kb = self.rt.CreateSolidColorBrush(&soluk(if on { rgba(16, 22, 32, 1.0) } else { rgba(255, 255, 255, 220.0 / 255.0) }, op), None)?;
        self.rt.FillEllipse(&D2D1_ELLIPSE { point: pt(kx, sw.y + sw.h / 2.0), radiusX: 7.0, radiusY: 7.0 }, &kb);
        if a.on == Some(false) {
            self.metin(w / 2.0, SUB_HEAD + SUB_ROW / 2.0, &format!("{ad} kapalı"), &self.f_artist, Renk::INK_2, Hiza::Orta, None, op)?;
            return Ok(());
        }
        if let Some(m) = &a.mesaj {
            self.metin(w / 2.0, SUB_HEAD + SUB_ROW / 2.0, m, &self.f_artist, Renk::INK_2, Hiza::Orta, Some(w - 30.0), op)?;
            if a.wifi {
                return Ok(());
            }
        }
        let n = a.satirlar.len();
        let clip = D2D_RECT_F { left: 0.0, top: SUB_HEAD - 2.0, right: w, bottom: SUB_HEAD + SUB_ROWS as f32 * SUB_ROW };
        self.rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        for (i, it) in a.satirlar.iter().enumerate().skip(a.scroll).take(SUB_ROWS) {
            let r = alt_satir(i, a.scroll, w);
            let hov = r.icinde(a.fare) && !it.dim;
            if it.on || hov {
                self.rrect(r.x, r.y, r.w, r.h, 10.0, rgba(255, 255, 255, if it.on { 30.0 } else { 18.0 } / 255.0 * op))?;
            }
            let col = if it.on { ink } else if it.dim { Renk::INK_3 } else { Renk::INK };
            let cy = r.y + r.h / 2.0;
            match it.bars {
                Some(b) => self.wifi_cubuk(r.x + 18.0, cy - 1.0, b, col, op)?,
                None => self.ikon(it.icon, r.x + 18.0, cy, 13.0, soluk(col, op), 1.5)?,
            }
            let stw = if it.status.is_empty() { 0.0 } else { self.olc(&it.status, &self.f_tiny) + 8.0 };
            let name_w = r.w - 40.0 - stw - if it.lock { 16.0 } else { 0.0 };
            let nw = self.metin(r.x + 36.0, cy, &it.name, &self.f_artist, if it.dim { Renk::INK_2 } else { Renk::INK }, Hiza::Sol, Some(name_w), op)?;
            if it.lock {
                self.ikon("lock_s", r.x + 36.0 + nw.min(name_w) + 10.0, cy, 9.0, soluk(Renk::INK_3, op), 1.3)?;
            }
            if !it.status.is_empty() {
                let ok = ["Bağlı", "Kayıtlı", "Bağlan", "Bağlı değil", "Bağlanıyor…", "Kesiliyor…", "Ayrılıyor…"].contains(&it.status.as_str());
                let c = if it.status == "Bağlı" { ink } else if ok { Renk::INK_2 } else { Renk::BAD };
                self.metin(r.x + r.w - 10.0, cy, &it.status, &self.f_tiny, c, Hiza::Sag, None, op)?;
            }
        }
        self.rt.PopAxisAlignedClip();
        if n > SUB_ROWS {
            let area = SUB_ROWS as f32 * SUB_ROW;
            let th = area * SUB_ROWS as f32 / n as f32;
            let ty = SUB_HEAD + (area - th) * a.scroll as f32 / (n - SUB_ROWS) as f32;
            self.rrect(w - 6.0, ty, 3.0, th, 1.5, rgba(255, 255, 255, 60.0 / 255.0 * op))?;
        }
        Ok(())
    }
}
