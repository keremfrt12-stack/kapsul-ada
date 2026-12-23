// Dinamik Ada v2.1
// Adanın çizimi: Direct2D (DC render target) -> 32 bit DIB -> UpdateLayeredWindow.
// Renkler ve ölçüler Python adasıyla (island_qt.py, ada_tema.py) aynı.
use windows::core::{w, ComInterface, Result, HSTRING, PCWSTR};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use std::collections::HashMap;
use std::rc::Rc;

use super::ayar::Sekil;
use super::resim::Goruntu;

/// Bir karede çizilecek her şey.
pub struct AdaSahne {
    pub w: f32,
    pub h: f32,
    pub rad: f32,
    pub shape: Sekil,
    pub tint: f32,
    pub expanded: bool,
    pub saat: String,
    pub tarih: String,
    /// açılış görüntüsü: yalnızca cam ve kenar
    pub bos: bool,
    pub muzik: Option<MuzikSahne>,
    /// albüm renginin yansıması: (r, g, b), görünürlük 0..1, ayardaki yoğunluk
    pub renk: Option<((f32, f32, f32), f32, f32)>,
    pub hava: Option<HavaSahne>,
    /// yeni gelen bildirim (ada kısa süre onu gösterir)
    pub bildirim: Option<BildirimSahne>,
    /// büyük haldeki sayfa: None ana sayfa, Some bildirim geçmişi
    pub notif_sayfa: Option<NotifSayfa>,
    /// bildirim okunamıyorsa ana sayfada gösterilen uyarı
    pub notif_uyari: String,
    /// büyük haldeki sekmeler, açık sayfa ve sayfa geçişinin ilerlemesi (0..1)
    pub sekmeler: Vec<&'static str>,
    pub page: &'static str,
    pub page_a: f32,
    pub sistem: Option<super::olcum::Olcum>,
    pub uygulamalar: Option<UygSayfa>,
    pub ses: Option<sayfa::SesSayfa>,
    pub pomo: Option<sayfa::PomoSayfa>,
    pub pano: Option<sayfa::PanoSayfa>,
    pub hizli: Option<sayfa::HizliSayfa>,
    /// küçük halde çalışan Pomodoro: (odak mı, "24:59")
    pub pomo_kucuk: Option<(bool, String)>,
    /// albüm rengine göre vurgu (kaydırıcılar, açık karolar)
    pub ink: D2D1_COLOR_F,
    /// açılış selamlaması
    pub selam: Option<SelamSahne>,
    /// şarj takıldı: (ışığın ilerlemesi 0..1, pil yüzdesi)
    pub sarj: Option<(f32, Option<u8>)>,
}

pub struct SelamSahne {
    /// el yazısının açılan kısmı (0..1), saydamlık, yukarı kayma, camın koyulaşması
    pub prog: f32,
    pub alpha: f32,
    pub lift: f32,
    pub dim: f32,
    /// "hoşgeldin" görüntüsü (yüksekliği min(78, h*0.8) DIP)
    pub img: Option<Rc<Goruntu>>,
}

mod sayfa;
pub use sayfa::*;

pub struct UygSayfa {
    pub ikonlar: Vec<Option<Rc<Goruntu>>>,
    pub hover: Option<usize>,
    /// az önce tıklanan (açılıyor): kısa süre soluk
    pub acilan: Option<usize>,
}

/// üstteki sekme çubuğunun yüksekliği
pub const TAB_H: f32 = 40.0;
pub const MAX_APPS: usize = 12;
pub const APP_ICON: f32 = 32.0;
const APP_PITCH: f32 = 46.0;
const WARN: D2D1_COLOR_F = D2D1_COLOR_F { r: 1.0, g: 0xc4 as f32 / 255.0, b: 0x6b as f32 / 255.0, a: 1.0 };

/// i. sekmenin merkezi (x); sağdaki dişli ayrı
pub fn sekme_x(i: usize) -> f32 {
    28.0 + 34.0 * i as f32
}
pub fn disli_x(w: f32) -> f32 {
    w - 28.0
}
/// Uygulamalar sayfasında i. kutu (içerik koordinatında, 2 sıra x 6)
pub fn uyg_kutu(i: usize, w: f32) -> Kutu {
    let left = (w - (6.0 * APP_PITCH - 14.0)) / 2.0;
    Kutu { x: left + (i % 6) as f32 * APP_PITCH, y: 16.0 + (i / 6) as f32 * APP_PITCH, w: APP_ICON, h: APP_ICON }
}

pub struct BildirimSahne {
    pub app: String,
    pub title: String,
    pub body: String,
    pub logo: Option<Rc<Goruntu>>,
}

pub struct NotifSatir {
    pub app: String,
    pub title: String,
    pub body: String,
    pub when: String,
    pub logo: Option<Rc<Goruntu>>,
}

pub struct NotifSayfa {
    pub baslik: String,
    pub satirlar: Vec<NotifSatir>,
    pub scroll: usize,
    /// fare (içerik koordinatında)
    pub fare: (f32, f32),
    pub uyari: String,
}

pub const NOTIF_ICON: f32 = 46.0;
pub const N_ROW: f32 = 58.0;
pub const N_HEAD: f32 = 40.0;
pub const N_ROWS: usize = 3;

#[derive(Clone, Copy)]
pub struct Kutu {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Kutu {
    pub fn icinde(&self, (px, py): (f32, f32)) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}
/// Bildirim geçmişi sayfası: "Tümünü temizle" düğmesi
pub fn notif_temizle_kutu(w: f32) -> Kutu {
    Kutu { x: w - 16.0 - 104.0, y: 6.0, w: 104.0, h: 28.0 }
}
/// i. satırın kutusu (kaydırmaya göre)
pub fn notif_satir_kutu(i: usize, scroll: usize, w: f32) -> Kutu {
    Kutu { x: 10.0, y: N_HEAD + (i as f32 - scroll as f32) * N_ROW, w: w - 20.0, h: N_ROW - 4.0 }
}
/// satırdaki kapatma (×) düğmesi
pub fn notif_kapat_kutu(r: Kutu) -> Kutu {
    Kutu { x: r.x + r.w - 30.0, y: r.y + 4.0, w: 24.0, h: 20.0 }
}
pub fn notif_sayfa_h(n: usize) -> f32 {
    N_HEAD + n.clamp(1, N_ROWS) as f32 * N_ROW + 10.0
}

pub struct HavaSahne {
    pub kind: String,
    pub night: bool,
    /// kısa: "13°"; uzun: "13°C · Açık"
    pub kisa: String,
    pub uzun: String,
    pub place: String,
}

pub struct MuzikSahne {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub can_prev: bool,
    pub can_next: bool,
    pub pos: f64,
    pub dur: f64,
    pub art_small: Option<Rc<Goruntu>>,
    pub art_big: Option<Rc<Goruntu>>,
    /// sanatçı adı ve ilerleme çizgisinin rengi
    pub ink: D2D1_COLOR_F,
    /// animasyon zamanı (sn)
    pub t: f32,
}

/// Müzik sayfasındaki ilerleme çizgisi: baş, son, y (ada koordinatında)
pub fn wave_geom(w: f32) -> (f32, f32, f32) {
    (20.0, w - 20.0, 106.0)
}
/// Müzik kontrollerinin merkezleri (x) ve yüksekliği: önceki, oynat/duraklat, sonraki
pub fn kontrol_geom(w: f32) -> ([f32; 3], f32) {
    ([w - 124.0, w - 77.0, w - 30.0], 42.0)
}
pub const ART_S: f32 = 24.0;
pub const ART_B: f32 = 76.0;

#[derive(Clone, Copy)]
pub enum Hiza {
    Sol,
    Orta,
    Sag,
}

pub struct Renk;
impl Renk {
    pub const INK: D2D1_COLOR_F = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const INK_2: D2D1_COLOR_F = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 158.0 / 255.0 };
    pub const INK_3: D2D1_COLOR_F = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 105.0 / 255.0 };
    pub const ICE: D2D1_COLOR_F = D2D1_COLOR_F { r: 0x8f as f32 / 255.0, g: 0xd3 as f32 / 255.0, b: 1.0, a: 1.0 };
    pub const BAD: D2D1_COLOR_F = D2D1_COLOR_F { r: 1.0, g: 0x7a as f32 / 255.0, b: 0x7a as f32 / 255.0, a: 1.0 };
    pub const ICE_DEEP: D2D1_COLOR_F = D2D1_COLOR_F { r: 0x3f as f32 / 255.0, g: 0xa9 as f32 / 255.0, b: 0xf5 as f32 / 255.0, a: 1.0 };
}

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
}

fn pt(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

fn pt2dip(pt: f32) -> f32 {
    pt * 96.0 / 72.0
}

pub struct AdaCizici {
    factory: ID2D1Factory,
    rt: ID2D1DCRenderTarget,
    dw: IDWriteFactory,
    f_time_s: IDWriteTextFormat,
    f_clock: IDWriteTextFormat,
    f_tiny: IDWriteTextFormat,
    f_title: IDWriteTextFormat,
    f_small_title: IDWriteTextFormat,
    f_artist: IDWriteTextFormat,
    f_time: IDWriteTextFormat,
    f_weather: IDWriteTextFormat,
    f_weather_b: IDWriteTextFormat,
    f_n_body: IDWriteTextFormat,
    f_letter: IDWriteTextFormat,
    f_pomo: IDWriteTextFormat,
    f_pill: IDWriteTextFormat,
    /// not satırlarını sarma önbelleği: metin -> satırlar
    sarma: HashMap<String, Vec<String>>,
    bitmaps: HashMap<usize, (Rc<Goruntu>, ID2D1Bitmap)>,
    mem_dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    size: (i32, i32),
    bits: *mut u8,
}

fn first_font(dw: &IDWriteFactory, names: &[&str]) -> HSTRING {
    unsafe {
        let mut coll = None;
        if dw.GetSystemFontCollection(&mut coll, false).is_ok() {
            if let Some(c) = coll {
                for n in names {
                    let (mut idx, mut ok) = (0u32, BOOL(0));
                    let h = HSTRING::from(*n);
                    if c.FindFamilyName(&h, &mut idx, &mut ok).is_ok() && ok.as_bool() {
                        return h;
                    }
                }
            }
        }
    }
    HSTRING::from("Segoe UI")
}

impl AdaCizici {
    pub fn new() -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 0.0,
                dpiY: 0.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = factory.CreateDCRenderTarget(&props)?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let ui = first_font(&dw, &["Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI"]);
            let disp = first_font(&dw, &["Segoe UI Variable Display", "Segoe UI Variable", "Segoe UI"]);
            let mk = |fam: &HSTRING, size_pt: f32, bold: bool| -> Result<IDWriteTextFormat> {
                let f = dw.CreateTextFormat(
                    PCWSTR(fam.as_ptr()), None,
                    if bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL },
                    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, pt2dip(size_pt), w!("tr-tr"),
                )?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                Ok(f)
            };
            let f_time_s = mk(&ui, 10.5, true)?;
            let f_clock = mk(&disp, 24.0, true)?;
            let f_tiny = mk(&ui, 8.5, false)?;
            let f_title = mk(&disp, 13.5, true)?;
            let f_small_title = mk(&ui, 10.0, true)?;
            let f_artist = mk(&ui, 10.5, false)?;
            let f_time = mk(&ui, 8.5, false)?;
            let f_weather = mk(&ui, 10.0, false)?;
            let f_weather_b = mk(&ui, 10.5, true)?;
            let f_n_body = mk(&ui, 9.0, false)?;
            let f_letter = mk(&ui, 13.0, true)?;
            let f_pomo = mk(&ui, 24.0, true)?;
            let f_pill = mk(&ui, 8.5, true)?;
            let screen = GetDC(None);
            let mem_dc = CreateCompatibleDC(screen);
            ReleaseDC(None, screen);
            Ok(AdaCizici {
                factory, rt, dw, f_time_s, f_clock, f_tiny, f_title, f_small_title, f_artist, f_time, f_weather, f_weather_b, f_n_body, f_letter, f_pomo, f_pill, sarma: HashMap::new(),
                bitmaps: HashMap::new(), mem_dc, dib: HBITMAP::default(), old: HGDIOBJ::default(),
                size: (0, 0), bits: std::ptr::null_mut(),
            })
        }
    }

    unsafe fn ensure_dib(&mut self, w: i32, h: i32) -> Result<()> {
        if self.size == (w, h) && !self.dib.is_invalid() {
            return Ok(());
        }
        if !self.dib.is_invalid() {
            SelectObject(self.mem_dc, self.old);
            let _ = DeleteObject(self.dib);
        }
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;
        let mut bits = std::ptr::null_mut();
        self.dib = CreateDIBSection(self.mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
        self.bits = bits as *mut u8;
        self.old = SelectObject(self.mem_dc, self.dib);
        self.size = (w, h);
        Ok(())
    }

    pub fn pixels(&self) -> Option<(i32, i32, Vec<u8>)> {
        if self.bits.is_null() {
            return None;
        }
        let n = (self.size.0 * self.size.1 * 4) as usize;
        Some((self.size.0, self.size.1, unsafe { std::slice::from_raw_parts(self.bits, n) }.to_vec()))
    }

    /// Ada şekli (0,0 sol üstte): kapsülde dört köşe yuvarlak, çentikte üst kenar düz.
    unsafe fn shape(&self, w: f32, h: f32, rad: f32, shape: Sekil) -> Result<ID2D1Geometry> {
        if shape == Sekil::Kapsul {
            let g = self.factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: h },
                radiusX: rad,
                radiusY: rad,
            })?;
            return g.cast();
        }
        let r = rad.min(h / 2.0).min(w / 2.0).max(1.0);
        let g = self.factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(0.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
        s.AddLine(pt(w, 0.0));
        s.AddLine(pt(w, h - r));
        let arc = |to: D2D_POINT_2F| D2D1_ARC_SEGMENT {
            point: to,
            size: D2D_SIZE_F { width: r, height: r },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        };
        s.AddArc(&arc(pt(w - r, h)));
        s.AddLine(pt(r, h));
        s.AddArc(&arc(pt(0.0, h - r)));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        g.cast()
    }

    unsafe fn vgrad(&self, y1: f32, y2: f32, stops: &[(f32, D2D1_COLOR_F)]) -> Result<ID2D1LinearGradientBrush> {
        let st: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: *c }).collect();
        let coll = self.rt.CreateGradientStopCollection(&st, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
        self.rt.CreateLinearGradientBrush(
            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: pt(0.0, y1), endPoint: pt(0.0, y2) }, None, &coll,
        )
    }

    /// Görüntüyü (piksel boyutunda hazırlanmış) D2D bitmap'e çevirir; aynı görüntü için önbellekten.
    unsafe fn bitmap(&mut self, g: &Rc<Goruntu>) -> Option<ID2D1Bitmap> {
        let key = Rc::as_ptr(g) as usize;
        if let Some((_, b)) = self.bitmaps.get(&key) {
            return Some(b.clone());
        }
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let b = self.rt.CreateBitmap(D2D_SIZE_U { width: g.w, height: g.h }, Some(g.px.as_ptr() as *const _), g.w * 4, &props).ok()?;
        if self.bitmaps.len() > 6 {
            self.bitmaps.clear();
        }
        self.bitmaps.insert(key, (g.clone(), b.clone()));
        Some(b)
    }

    /// Görüntüyü 1:1 piksel olarak (x, y) DIP noktasına çizer.
    unsafe fn resim(&mut self, g: &Rc<Goruntu>, x: f32, y: f32, dpr: f32, opacity: f32) {
        if let Some(b) = self.bitmap(g) {
            let (w, h) = (g.w as f32 / dpr, g.h as f32 / dpr);
            let d = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
            self.rt.DrawBitmap(&b, Some(&d), opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
        }
    }

    unsafe fn hgrad(&self, x1: f32, x2: f32, stops: &[(f32, D2D1_COLOR_F)]) -> Result<ID2D1LinearGradientBrush> {
        let st: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: *c }).collect();
        let coll = self.rt.CreateGradientStopCollection(&st, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
        self.rt.CreateLinearGradientBrush(
            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: pt(x1, 0.0), endPoint: pt(x2, 0.0) }, None, &coll,
        )
    }

    unsafe fn rrect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, col: D2D1_COLOR_F) -> Result<()> {
        let b = self.rt.CreateSolidColorBrush(&col, None)?;
        self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }, radiusX: r, radiusY: r }, &b);
        Ok(())
    }

    unsafe fn round_stroke(&self) -> Result<ID2D1StrokeStyle> {
        self.factory.CreateStrokeStyle(
            &D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, dashStyle: D2D1_DASH_STYLE_SOLID, dashOffset: 0.0,
            },
            None,
        )
    }

    unsafe fn polyline(&self, pts: &[D2D_POINT_2F], closed: bool) -> Result<ID2D1PathGeometry> {
        let g = self.factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pts[0], if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
        for p in &pts[1..] {
            s.AddLine(*p);
        }
        s.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
        s.Close()?;
        Ok(g)
    }

    /// Çizgi ikonları (ada_tema.draw_icon): 16 birimlik çizim s boyuna ölçeklenir, wdt çizgi kalınlığı.
    pub unsafe fn ikon(&self, name: &str, cx: f32, cy: f32, s: f32, col: D2D1_COLOR_F, wdt: f32) -> Result<()> {
        let k = s / 16.0;
        let mut old = Matrix3x2::default();
        self.rt.GetTransform(&mut old);
        let m = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: cx, M32: cy };
        self.rt.SetTransform(&(m * old));
        let r = self.ikon_ciz(name, col, wdt / k);
        self.rt.SetTransform(&old);
        r
    }

    unsafe fn ikon_ciz(&self, name: &str, col: D2D1_COLOR_F, lw: f32) -> Result<()> {
        let b = self.rt.CreateSolidColorBrush(&col, None)?;
        let st = self.round_stroke()?;
        let line = |p: &[(f32, f32)], closed: bool| -> Result<()> {
            let g = self.polyline(&p.iter().map(|&(x, y)| pt(x, y)).collect::<Vec<_>>(), closed)?;
            self.rt.DrawGeometry(&g, &b, lw, &st);
            Ok(())
        };
        let ell = |x: f32, y: f32, rx: f32, ry: f32| {
            self.rt.DrawEllipse(&D2D1_ELLIPSE { point: pt(x, y), radiusX: rx, radiusY: ry }, &b, lw, &st);
        };
        let rr = |x: f32, y: f32, w: f32, h: f32, r: f32| {
            let rc = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }, radiusX: r, radiusY: r };
            self.rt.DrawRoundedRectangle(&rc, &b, lw, &st);
        };
        // Qt drawArc: (x, y, w, h) kutusundaki elipsin a0 derecesinden span derece (saat yönünün tersi)
        let arc = |x: f32, y: f32, w: f32, h: f32, a0: f32, span: f32| -> Result<()> {
            let (cx, cy, rx, ry) = (x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0);
            let p: Vec<(f32, f32)> = (0..=24)
                .map(|i| (a0 + span * i as f32 / 24.0).to_radians())
                .map(|a| (cx + rx * a.cos(), cy - ry * a.sin()))
                .collect();
            line(&p, false)
        };
        match name {
            "main" => {
                line(&[(-7.0, 0.5), (0.0, -6.5), (7.0, 0.5)], false)?;
                line(&[(-5.0, -1.5), (-5.0, 6.5), (5.0, 6.5), (5.0, -1.5)], false)?;
            }
            "music" => {
                line(&[(-2.0, 4.5), (-2.0, -6.0), (6.0, -7.5), (6.0, 3.0)], false)?;
                ell(-4.3, 4.8, 2.4, 2.0);
                ell(3.7, 3.3, 2.4, 2.0);
            }
            "sys" => line(&[(-8.0, 1.0), (-4.0, 1.0), (-2.0, -5.0), (1.0, 6.0), (3.0, -1.0), (8.0, -1.0)], false)?,
            "apps" => {
                for dx in [-6.5, 1.5] {
                    for dy in [-6.5, 1.5] {
                        rr(dx, dy, 5.0, 5.0, 1.4);
                    }
                }
            }
            "notif" => {
                line(&[(-6.0, 3.5), (-5.0, 2.0), (-5.0, -2.0), (-3.5, -5.5), (0.0, -7.0), (3.5, -5.5), (5.0, -2.0), (5.0, 2.0), (6.0, 3.5)], true)?;
                arc(-2.0, 4.0, 4.0, 3.5, 180.0, 180.0)?;
            }
            "plus" => {
                line(&[(-6.0, 0.0), (6.0, 0.0)], false)?;
                line(&[(0.0, -6.0), (0.0, 6.0)], false)?;
            }
            "pomo" => {
                ell(0.0, 1.5, 6.5, 6.5);
                line(&[(0.0, 1.5), (0.0, -2.5)], false)?;
                line(&[(0.0, 1.5), (2.8, 3.3)], false)?;
                line(&[(-2.5, -7.5), (2.5, -7.5)], false)?;
            }
            "clip" => {
                rr(-6.0, -5.5, 12.0, 13.0, 2.5);
                rr(-3.0, -7.5, 6.0, 4.0, 1.5);
                line(&[(-3.0, 0.5), (3.0, 0.5)], false)?;
                line(&[(-3.0, 4.0), (1.0, 4.0)], false)?;
            }
            "vol" => {
                line(&[(-7.0, -2.5), (-4.0, -2.5), (0.0, -6.0), (0.0, 6.0), (-4.0, 2.5), (-7.0, 2.5)], true)?;
                arc(-2.0, -3.5, 7.0, 7.0, -55.0, 110.0)?;
                arc(-2.0, -7.0, 14.0, 14.0, -55.0, 110.0)?;
            }
            "quick" => {
                rr(-7.5, -6.5, 15.0, 5.5, 2.75);
                rr(-7.5, 1.0, 15.0, 5.5, 2.75);
                ell(3.5, -3.75, 1.4, 1.4);
                ell(-3.5, 3.75, 1.4, 1.4);
            }
            "sun" => {
                ell(0.0, 0.0, 3.2, 3.2);
                for i in 0..8 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_4;
                    line(&[(5.4 * a.cos(), 5.4 * a.sin()), (7.4 * a.cos(), 7.4 * a.sin())], false)?;
                }
            }
            "wifi" => {
                for r in [3.5, 7.0, 10.5] {
                    arc(-r, 4.0 - r, 2.0 * r, 2.0 * r, 50.0, 80.0)?;
                }
                line(&[(0.0, 4.0), (0.0, 4.01)], false)?;
            }
            "bt" => line(&[(-4.5, -3.5), (4.5, 4.0), (0.0, 7.5), (0.0, -7.5), (4.5, -4.0), (-4.5, 3.5)], false)?,
            "bolt" => line(&[(1.5, -7.5), (-4.5, 1.0), (0.0, 1.0), (-1.5, 7.5), (4.5, -1.0), (0.0, -1.0)], true)?,
            "snip" => {
                line(&[(-7.0, -3.0), (-7.0, -7.0), (-3.0, -7.0)], false)?;
                line(&[(3.0, -7.0), (7.0, -7.0), (7.0, -3.0)], false)?;
                line(&[(7.0, 3.0), (7.0, 7.0), (3.0, 7.0)], false)?;
                line(&[(-3.0, 7.0), (-7.0, 7.0), (-7.0, 3.0)], false)?;
                ell(0.0, 0.0, 2.2, 2.2);
            }
            "lock" => {
                rr(-6.0, -1.0, 12.0, 8.5, 2.0);
                arc(-4.0, -8.0, 8.0, 9.0, 0.0, 180.0)?;
                line(&[(-4.0, -3.5), (-4.0, -1.0)], false)?;
                line(&[(4.0, -3.5), (4.0, -1.0)], false)?;
            }
            "lock_s" => {
                rr(-4.5, -0.5, 9.0, 6.5, 1.5);
                arc(-3.0, -5.5, 6.0, 7.0, 0.0, 180.0)?;
            }
            "grid" => {
                for dx in [-6.5, 1.5] {
                    for dy in [-6.5, 1.5] {
                        rr(dx, dy, 5.0, 5.0, 2.5);
                    }
                }
            }
            "back" => line(&[(3.0, -7.0), (-4.0, 0.0), (3.0, 7.0)], false)?,
            "chev" => line(&[(-2.5, -5.0), (2.5, 0.0), (-2.5, 5.0)], false)?,
            "headset" => {
                arc(-6.5, -7.0, 13.0, 13.0, 0.0, 180.0)?;
                rr(-7.5, -0.5, 4.0, 7.0, 1.6);
                rr(3.5, -0.5, 4.0, 7.0, 1.6);
            }
            "mouse" => {
                rr(-4.5, -7.0, 9.0, 14.0, 4.5);
                line(&[(0.0, -7.0), (0.0, -2.5)], false)?;
            }
            "phone" => {
                rr(-4.5, -7.5, 9.0, 15.0, 2.2);
                line(&[(-1.5, 5.0), (1.5, 5.0)], false)?;
            }
            "device" => {
                rr(-7.0, -5.0, 14.0, 10.0, 2.0);
                line(&[(-3.0, 7.5), (3.0, 7.5)], false)?;
            }
            "gear" => {
                ell(0.0, 0.0, 2.6, 2.6);
                let n = 8;
                let mut p = Vec::new();
                for i in 0..n * 2 {
                    let a = std::f32::consts::PI * i as f32 / n as f32;
                    let r = if i % 2 == 0 { 7.2 } else { 5.4 };
                    let d = std::f32::consts::PI / n as f32 * 0.45;
                    for aa in [a - d, a + d] {
                        p.push((aa.cos() * r, aa.sin() * r));
                    }
                }
                line(&p, true)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Tek satırlık metnin genişliği (DIP).
    unsafe fn olc(&self, s: &str, f: &IDWriteTextFormat) -> f32 {
        let u: Vec<u16> = s.encode_utf16().collect();
        let Ok(lay) = self.dw.CreateTextLayout(&u, f, 2000.0, 200.0) else { return 0.0 };
        let mut m = DWRITE_TEXT_METRICS::default();
        if lay.GetMetrics(&mut m).is_err() {
            return 0.0;
        }
        m.width
    }

    /// Saat + hava ikonu + sıcaklık gibi bir satır (Python: wx_line). anchor: ortaya, sola ya da sağa göre.
    unsafe fn wx_line(&self, x: f32, cy: f32, wd: Option<&HavaSahne>, before: &str, after: &str, f: &IDWriteTextFormat,
                      col: D2D1_COLOR_F, isize: f32, al: Hiza, op: f32) -> Result<()> {
        let Some(wd) = wd else {
            if !before.is_empty() {
                self.metin(x, cy, before, f, col, al, None, op)?;
            }
            return Ok(());
        };
        let gap = 6.0;
        let wb = if before.is_empty() { 0.0 } else { self.olc(before, f) };
        let wa = if after.is_empty() { 0.0 } else { self.olc(after, f) };
        let total = wb + if before.is_empty() { 0.0 } else { gap } + isize + if after.is_empty() { 0.0 } else { gap } + wa;
        let mut pos = match al {
            Hiza::Orta => x - total / 2.0,
            Hiza::Sag => x - total,
            Hiza::Sol => x,
        };
        if !before.is_empty() {
            self.metin(pos, cy, before, f, col, Hiza::Sol, None, op)?;
            pos += wb + gap;
        }
        self.ciz_wx(&wd.kind, wd.night, pos + isize / 2.0, cy, isize, op)?;
        pos += isize;
        if !after.is_empty() {
            self.metin(pos + gap, cy, after, f, col, Hiza::Sol, None, op)?;
        }
        Ok(())
    }

    /// Hava ikonu: 64x64'lük çizimden s boyutuna (Python: _wx_icon / draw_wx).
    unsafe fn ciz_wx(&self, kind: &str, night: bool, cx: f32, cy: f32, s: f32, op: f32) -> Result<()> {
        let base = kind.trim_end_matches(['1', '2', '3']);
        let lvl: i32 = kind.chars().last().and_then(|c| c.to_digit(10)).map(|d| d as i32).unwrap_or(2);
        let night = night && matches!(base, "clear" | "few" | "partly");
        let mut old = Matrix3x2::default();
        self.rt.GetTransform(&mut old);
        let k = s / 64.0;
        let m = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: cx - s / 2.0, M32: cy - s / 2.0 };
        self.rt.SetTransform(&(m * old));
        let r = self.wx_sekiller(base, lvl, night, op);
        self.rt.SetTransform(&old);
        r
    }

    unsafe fn wx_sekiller(&self, base: &str, lvl: i32, night: bool, op: f32) -> Result<()> {
        let hex = |h: u32| D2D1_COLOR_F { r: ((h >> 16) & 255) as f32 / 255.0, g: ((h >> 8) & 255) as f32 / 255.0, b: (h & 255) as f32 / 255.0, a: op };
        let st = self.round_stroke()?;
        let grad = |y1: f32, y2: f32, c1: u32, c2: u32| self.vgrad(y1, y2, &[(0.0, hex(c1)), (1.0, hex(c2))]);
        let circle = |x: f32, y: f32, r: f32, b: &ID2D1Brush| {
            self.rt.FillEllipse(&D2D1_ELLIPSE { point: pt(x, y), radiusX: r, radiusY: r }, b);
        };
        let line = |x1: f32, y1: f32, x2: f32, y2: f32, w: f32, c: u32| -> Result<()> {
            let b = self.rt.CreateSolidColorBrush(&hex(c), None)?;
            self.rt.DrawLine(pt(x1, y1), pt(x2, y2), &b, w, &st);
            Ok(())
        };
        let dot = |x: f32, y: f32, r: f32, c: u32| -> Result<()> {
            let b = self.rt.CreateSolidColorBrush(&hex(c), None)?;
            circle(x, y, r, &b.cast()?);
            Ok(())
        };
        // bulut: üç daire + alt dikdörtgen, dikey renk geçişi
        let cloud = |tx: f32, ty: f32, sc: f32, g: &str| -> Result<()> {
            let (c1, c2) = match g {
                "cd" => (0xB9C4D8, 0x7E8BA7),
                "cb" => (0xA3AFC6, 0x74829F),
                _ => (0xFFFFFF, 0xC3D2E8),
            };
            let b: ID2D1Brush = grad(ty + 13.0 * sc, ty + 50.0 * sc, c1, c2)?.cast()?;
            for (x, y, r) in [(20.0, 38.0, 12.0), (32.0, 29.0, 16.0), (47.0, 38.5, 11.5)] {
                circle(tx + x * sc, ty + y * sc, r * sc, &b);
            }
            let (x, y) = (tx + 20.0 * sc, ty + 38.0 * sc);
            self.rt.FillRectangle(&D2D_RECT_F { left: x, top: y, right: x + 27.0 * sc, bottom: y + 12.0 * sc }, &b);
            Ok(())
        };
        let sun = |cx: f32, cy: f32, r: f32| -> Result<()> {
            let ray = self.rt.CreateSolidColorBrush(&hex(0xFFC22E), None)?;
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (c, s) = (a.cos(), a.sin());
                self.rt.DrawLine(pt(cx + c * r * 1.5, cy + s * r * 1.5), pt(cx + c * r * 1.95, cy + s * r * 1.95), &ray, r * 0.30, &st);
            }
            circle(cx, cy, r, &grad(cy - r, cy + r, 0xFFE680, 0xFFA21F)?.cast()?);
            Ok(())
        };
        // hilal: büyük dairenin, kaydırılmış küçük daire dışında kalan kısmı
        let moon = |cx: f32, cy: f32, r: f32| -> Result<()> {
            let (bx, by, rb) = (cx + 0.55 * r, cy - 0.35 * r, 0.85 * r);
            let d = ((bx - cx).powi(2) + (by - cy).powi(2)).sqrt();
            let thu = (by - cy).atan2(bx - cx);
            let delta = ((r * r - rb * rb + d * d) / (2.0 * d) / r).acos();
            let n = 40;
            let mut pts: Vec<D2D_POINT_2F> = (0..=n)
                .map(|i| {
                    let t = thu + delta + (std::f32::consts::TAU - 2.0 * delta) * i as f32 / n as f32;
                    pt(cx + r * t.cos(), cy + r * t.sin())
                })
                .collect();
            let eps = ((d * d + rb * rb - r * r) / (2.0 * d * rb)).acos();
            let psi = thu + std::f32::consts::PI;
            let mut arc: Vec<D2D_POINT_2F> = (0..=n)
                .map(|i| {
                    let t = psi - eps + 2.0 * eps * i as f32 / n as f32;
                    pt(bx + rb * t.cos(), by + rb * t.sin())
                })
                .collect();
            let last = *pts.last().unwrap();
            let dist = |a: D2D_POINT_2F| (a.x - last.x).powi(2) + (a.y - last.y).powi(2);
            if dist(arc[0]) > dist(*arc.last().unwrap()) {
                arc.reverse();
            }
            pts.extend(arc);
            let g = self.polyline(&pts, true)?;
            self.rt.FillGeometry(&g, &grad(cy - r, cy + r, 0xFFF8D6, 0xF0C45A)?, None);
            Ok(())
        };
        let drops = |n: i32, w: f32, len: f32| -> Result<()> {
            for i in 0..n {
                let x = 32.0 + (i as f32 - (n - 1) as f32 / 2.0) * 10.0;
                let y = 47.0 + if i % 2 == 1 { 3.0 } else { 0.0 };
                line(x + 1.8, y, x - 1.8, y + len, w, 0x4FC3F7)?;
            }
            Ok(())
        };
        let dots = |n: i32, r: f32, c: u32| -> Result<()> {
            for i in 0..n {
                let x = 32.0 + (i as f32 - (n - 1) as f32 / 2.0) * 10.0;
                let y = 51.0 + if i % 2 == 1 { 4.0 } else { 0.0 };
                dot(x, y, r, c)?;
            }
            Ok(())
        };
        let wind = |c: u32| -> Result<()> {
            let b = self.rt.CreateSolidColorBrush(&hex(c), None)?;
            let yollar: [[f32; 10]; 3] = [
                [6.0, 22.0, 36.0, 22.0, 44.0, 22.0, 45.0, 10.0, 37.0, 10.0],
                [6.0, 34.0, 48.0, 34.0, 57.0, 34.0, 58.0, 22.0, 50.0, 22.0],
                [6.0, 46.0, 34.0, 46.0, 42.0, 46.0, 43.0, 57.0, 35.0, 57.0],
            ];
            for p in yollar {
                let g = self.factory.CreatePathGeometry()?;
                let sk = g.Open()?;
                sk.BeginFigure(pt(p[0], p[1]), D2D1_FIGURE_BEGIN_HOLLOW);
                sk.AddLine(pt(p[2], p[3]));
                sk.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(p[4], p[5]), point2: pt(p[6], p[7]), point3: pt(p[8], p[9]) });
                sk.EndFigure(D2D1_FIGURE_END_OPEN);
                sk.Close()?;
                self.rt.DrawGeometry(&g, &b, 4.0, &st);
            }
            Ok(())
        };
        match base {
            "clear" => if night { moon(30.0, 32.0, 19.0)? } else { sun(32.0, 32.0, 12.0)? },
            "few" => {
                if night { moon(23.0, 23.0, 12.0)? } else { sun(23.0, 23.0, 9.0)? }
                cloud(10.0, 12.0, 0.72, "cl")?;
            }
            "partly" => {
                if night { moon(22.0, 22.0, 12.0)? } else { sun(21.0, 21.0, 8.5)? }
                cloud(2.0, 6.0, 0.95, "cl")?;
            }
            "cloudy" => {
                cloud(12.0, -3.0, 0.72, "cb")?;
                cloud(-1.0, 6.0, 0.9, "cl")?;
            }
            "rain" | "shower" => {
                cloud(-1.0, -6.0, 1.0, if lvl >= 2 || base == "shower" { "cd" } else { "cl" })?;
                if base == "rain" { drops(lvl + 1, 3.6, 10.0)? } else { drops(lvl + 1, 4.6, 12.0)? }
            }
            "snow" => {
                cloud(-1.0, -6.0, 1.0, if lvl >= 3 { "cd" } else { "cl" })?;
                dots(lvl + 1, 2.8, 0xD6ECFF)?;
            }
            "sleet" => {
                cloud(-1.0, -6.0, 1.0, "cd")?;
                line(27.0, 47.0, 23.0, 57.0, 3.6, 0x4FC3F7)?;
                dot(40.0, 52.0, 2.8, 0xD6ECFF)?;
            }
            "hail" => {
                cloud(-1.0, -6.0, 1.0, "cd")?;
                dots(4, 2.4, 0xEAF6FF)?;
            }
            "thunder" => {
                cloud(-1.0, -8.0, 1.0, "cd")?;
                let p = [(36.0, 36.0), (24.0, 52.0), (32.0, 52.0), (28.0, 62.0), (44.0, 44.0), (35.0, 44.0), (41.0, 36.0)];
                let g = self.polyline(&p.map(|(x, y)| pt(x, y)), true)?;
                self.rt.FillGeometry(&g, &grad(36.0, 62.0, 0xFFF194, 0xFFAE2B)?, None);
            }
            "fog" => {
                for (y, x1, x2) in [(15.0, 14.0, 50.0), (27.0, 8.0, 44.0), (39.0, 16.0, 56.0), (51.0, 12.0, 40.0)] {
                    line(x1, y, x2, y, 5.0, 0xCFD9E8)?;
                }
            }
            "wind" => wind(0xC6E2FF)?,
            "dust" => {
                wind(0xE0B56A)?;
                for (x, y) in [(50.0, 40.0), (55.0, 30.0), (12.0, 54.0), (46.0, 54.0)] {
                    dot(x, y, 2.0, 0xE0B56A)?;
                }
            }
            _ => cloud(-1.0, 6.0, 0.9, "cl")?,
        }
        Ok(())
    }

    /// Tek satır metin; (x, cy) noktasına göre hizalanır, maxw verilirse sonu "…" ile kısaltılır.
    pub unsafe fn metin(&self, x: f32, cy: f32, s: &str, f: &IDWriteTextFormat, col: D2D1_COLOR_F, al: Hiza,
                        maxw: Option<f32>, opacity: f32) -> Result<f32> {
        if s.is_empty() || opacity <= 0.0 {
            return Ok(0.0);
        }
        let u: Vec<u16> = s.encode_utf16().collect();
        let lw = maxw.unwrap_or(2000.0).max(10.0);
        let lay = self.dw.CreateTextLayout(&u, f, lw, 200.0)?;
        if maxw.is_some() {
            let sign = self.dw.CreateEllipsisTrimmingSign(f)?;
            lay.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &sign)?;
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        lay.GetMetrics(&mut m)?;
        let tw = m.width.min(lw);
        let left = match al {
            Hiza::Sol => x,
            Hiza::Orta => x - tw / 2.0,
            Hiza::Sag => x - tw,
        };
        // satırın başlangıcı (m.left) kısaltma ya da hizalamaya göre kayabilir
        let ox = left - m.left;
        let b = self.rt.CreateSolidColorBrush(&D2D1_COLOR_F { a: col.a * opacity, ..col }, None)?;
        self.rt.DrawTextLayout(pt(ox, cy - m.height / 2.0), &lay, &b, D2D1_DRAW_TEXT_OPTIONS_NONE);
        Ok(tw)
    }

    /// Sahneyi (pw x ph piksellik) bitmap'e çizer. (ox, oy): adanın sol üstünün bitmap içindeki yeri (DIP).
    pub fn ciz(&mut self, s: &AdaSahne, pw: i32, ph: i32, dpr: f32, ox: f32, oy: f32) -> Result<()> {
        unsafe {
            self.ensure_dib(pw, ph)?;
            let rc = RECT { left: 0, top: 0, right: pw, bottom: ph };
            self.rt.BindDC(self.mem_dc, &rc)?;
            self.rt.SetDpi(96.0 * dpr, 96.0 * dpr);
            self.rt.BeginDraw();
            self.rt.SetTransform(&Matrix3x2::translation(ox, oy));
            self.rt.Clear(Some(&rgba(0, 0, 0, 0.0)));
            let r = self.ciz_ada(s, dpr);
            let e = self.rt.EndDraw(None, None);
            r?;
            e?;
        }
        Ok(())
    }

    unsafe fn ciz_ada(&mut self, s: &AdaSahne, dpr: f32) -> Result<()> {
        let (w, h) = (s.w, s.h);
        let path = self.shape(w, h, s.rad, s.shape)?;

        // cam: koyu ton + üstten solan parıltı (ada_tema.paint_glass)
        let tint = self.rt.CreateSolidColorBrush(&rgba(14, 20, 30, s.tint.clamp(0.02, 1.0)), None)?;
        self.rt.FillGeometry(&path, &tint, None);
        let glow = self.vgrad(0.0, h, &[
            (0.0, rgba(255, 255, 255, 30.0 / 255.0)),
            (0.45, rgba(255, 255, 255, 6.0 / 255.0)),
            (1.0, rgba(255, 255, 255, 0.0)),
        ])?;
        self.rt.FillGeometry(&path, &glow, None);

        // albüm kapağından gelen renk: kapak tarafından (sol) sağa doğru solar, camın içine karışır
        if let (false, Some(((r, g, b), a, guc))) = (s.bos, s.renk) {
            if a > 0.02 && s.muzik.is_some() && s.bildirim.is_none() {
                let c = D2D1_COLOR_F { r: r / 255.0, g: g / 255.0, b: b / 255.0, a: 1.0 };
                let gr = self.hgrad(0.0, w, &[
                    (0.0, D2D1_COLOR_F { a: (guc * 0.62 * a).clamp(0.0, 1.0), ..c }),
                    (1.0, D2D1_COLOR_F { a: (guc * 0.12 * a).clamp(0.0, 1.0), ..c }),
                ])?;
                self.rt.FillGeometry(&path, &gr, None);
            }
        }

        if !s.bos {
            let layer_params = D2D1_LAYER_PARAMETERS {
                contentBounds: D2D_RECT_F { left: -1e6, top: -1e6, right: 1e6, bottom: 1e6 },
                geometricMask: std::mem::ManuallyDrop::new(Some(path.clone())),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            let layer = self.rt.CreateLayer(None)?;
            self.rt.PushLayer(&layer_params, &layer);
            let r = self.ciz_icerik(s, dpr);
            self.rt.PopLayer();
            r?;
        }

        // camın kenarı (ada_tema.paint_glass_edge)
        let edge = self.vgrad(0.0, h, &[
            (0.0, rgba(255, 255, 255, 70.0 / 255.0)),
            (0.5, rgba(255, 255, 255, 22.0 / 255.0)),
            (1.0, rgba(255, 255, 255, 40.0 / 255.0)),
        ])?;
        self.rt.DrawGeometry(&path, &edge, 1.0, None);
        Ok(())
    }

    unsafe fn ciz_icerik(&mut self, s: &AdaSahne, dpr: f32) -> Result<()> {
        let (w, h) = (s.w, s.h);
        let cx = w / 2.0;
        let clamp01 = |v: f32| v.clamp(0.0, 1.0);
        if let Some(g) = &s.selam {
            return self.ciz_selam(w, h, g, dpr);
        }
        if let (Some((t, pil)), None) = (s.sarj, &s.bildirim) {
            return self.ciz_sarj(w, h, t, pil);
        }
        if let Some(b) = &s.bildirim {
            let a = clamp01((h - 40.0) / 20.0);
            if a > 0.0 {
                self.ciz_bildirim(w, h, b, dpr, a)?;
            }
            return Ok(());
        }
        let small_a = clamp01((60.0 - h) / 10.0);
        let big_a = if s.expanded { clamp01((h - 56.0) / 10.0) } else { 0.0 };

        if small_a > 0.0 {
            if let Some(m) = &s.muzik {
                let col = if m.playing { Renk::INK } else { Renk::INK_2 };
                let tx = if let Some(a) = &m.art_small {
                    self.resim(a, 6.0, (h - ART_S) / 2.0, dpr, small_a);
                    6.0 + ART_S + 10.0
                } else {
                    16.0
                };
                self.metin(tx, h / 2.0, &m.title, &self.f_small_title, col, Hiza::Sol, Some(w - tx - 44.0), small_a)?;
                self.ciz_eq(w - 24.0, h / 2.0, m, small_a)?;
            } else if let Some((focus, t)) = &s.pomo_kucuk {
                let col = if *focus { rgba(0xff, 0x9b, 0x85, 1.0) } else { rgba(0x6f, 0xe3, 0xa8, 1.0) };
                let tw = self.olc(t, &self.f_time_s);
                self.ikon("pomo", cx - tw / 2.0 - 6.0, h / 2.0, 13.0, D2D1_COLOR_F { a: small_a, ..col }, 1.5)?;
                self.metin(cx - tw / 2.0 + 6.0, h / 2.0, t, &self.f_time_s, col, Hiza::Sol, None, small_a)?;
            } else {
                let ws = s.hava.as_ref().map(|w| w.kisa.as_str()).unwrap_or("");
                self.wx_line(cx, h / 2.0, s.hava.as_ref(), &s.saat, ws, &self.f_time_s, Renk::INK, 20.0, Hiza::Orta, small_a)?;
            }
        }
        if big_a > 0.0 {
            self.ciz_sekmeler(w, s, big_a)?;
            let mut old = Matrix3x2::default();
            self.rt.GetTransform(&mut old);
            self.rt.SetTransform(&(Matrix3x2::translation(0.0, TAB_H) * old)); // içerik sekmelerin altında
            let r = self.ciz_sayfa(s, dpr, big_a * s.page_a);
            self.rt.SetTransform(&old);
            r?;
        }
        Ok(())
    }

    /// Sekme çubuğu: soldan sayfa ikonları, sağda ayarlar dişlisi (Python: draw_tabs).
    unsafe fn ciz_sekmeler(&self, w: f32, s: &AdaSahne, op: f32) -> Result<()> {
        for (i, &name) in s.sekmeler.iter().enumerate() {
            let cx = sekme_x(i);
            let sel = name == s.page;
            if sel {
                self.rrect(cx - 14.0, 22.0 - 12.0, 28.0, 24.0, 8.0, rgba(255, 255, 255, 34.0 / 255.0 * op))?;
            }
            let ikon = if name == "main" && s.muzik.is_some() { "music" } else { name };
            let c = if sel { Renk::INK } else { Renk::INK_3 };
            self.ikon(ikon, cx, 22.0, 15.0, D2D1_COLOR_F { a: c.a * op, ..c }, 1.55)?;
        }
        self.ikon("gear", disli_x(w), 22.0, 15.0, D2D1_COLOR_F { a: Renk::INK_3.a * op, ..Renk::INK_3 }, 1.5)
    }

    /// Büyük haldeki sayfa (içerik koordinatında: y=0 sekme çubuğunun altı).
    unsafe fn ciz_sayfa(&mut self, s: &AdaSahne, dpr: f32, big_a: f32) -> Result<()> {
        let w = s.w;
        let cx = w / 2.0;
        if let Some(ns) = &s.notif_sayfa {
            self.ciz_notif_sayfa(w, ns, dpr, big_a)?;
        } else if let Some(o) = &s.sistem {
            self.ciz_sistem(w, o, big_a)?;
        } else if let Some(u) = &s.uygulamalar {
            self.ciz_uygulamalar(w, u, dpr, big_a)?;
        } else if let Some(x) = &s.ses {
            self.ciz_ses(w, x, s.ink, big_a)?;
        } else if let Some(x) = &s.pomo {
            self.ciz_pomo(w, x, big_a)?;
        } else if let Some(x) = &s.pano {
            self.ciz_pano(w, s.h - TAB_H, x, big_a)?;
        } else if let Some(x) = &s.hizli {
            self.ciz_hizli(w, x, s.ink, big_a)?;
        } else {
            if let Some(m) = &s.muzik {
                self.ciz_muzik(w, m, dpr, big_a)?;
                if m.dur <= 0.0 {
                    if let Some(wd) = &s.hava {
                        self.wx_line(w - 22.0, 110.0, Some(wd), "", &wd.kisa, &self.f_weather_b, Renk::INK, 20.0, Hiza::Sag, big_a)?;
                    }
                }
            } else {
                self.metin(cx, 34.0, &s.saat, &self.f_clock, Renk::INK, Hiza::Orta, None, big_a)?;
                match &s.hava {
                    Some(wd) => {
                        self.wx_line(cx, 72.0, Some(wd), "", &wd.uzun, &self.f_weather, Renk::INK, 24.0, Hiza::Orta, big_a)?;
                        if s.notif_uyari.is_empty() {
                            self.metin(cx, 102.0, &wd.place, &self.f_tiny, Renk::INK_2, Hiza::Orta, Some(w - 40.0), big_a)?;
                        } else {
                            self.metin(cx, 102.0, &s.notif_uyari, &self.f_tiny, Renk::BAD, Hiza::Orta, Some(w - 40.0), big_a)?;
                        }
                    }
                    None => {
                        self.metin(cx, 72.0, "Hava durumu yükleniyor…", &self.f_artist, Renk::INK_2, Hiza::Orta, None, big_a)?;
                        self.metin(cx, 102.0, &s.tarih, &self.f_tiny, Renk::INK_2, Hiza::Orta, Some(w - 40.0), big_a)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Sistem durumu: işlemci, bellek, disk çubukları ve ağ hızı (Python: draw_sys).
    unsafe fn ciz_sistem(&self, w: f32, o: &super::olcum::Olcum, op: f32) -> Result<()> {
        let cw = 168.0;
        let (c1, c2) = (24.0, w - 24.0 - cw);
        let bar = |x: f32, y: f32, label: &str, pct: f32| -> Result<()> {
            self.metin(x, y, label, &self.f_tiny, Renk::INK_2, Hiza::Sol, None, op)?;
            self.metin(x + cw, y, &format!("%{}", pct as i32), &self.f_time_s, Renk::INK, Hiza::Sag, None, op)?;
            self.rrect(x, y + 12.0, cw, 4.0, 2.0, rgba(255, 255, 255, 34.0 / 255.0 * op))?;
            let fw = (pct / 100.0).clamp(0.0, 1.0) * cw;
            if fw > 0.0 {
                let c = if pct > 95.0 { Renk::BAD } else if pct > 85.0 { WARN } else { Renk::ICE };
                self.rrect(x, y + 12.0, fw, 4.0, 2.0, D2D1_COLOR_F { a: op, ..c })?;
            }
            Ok(())
        };
        bar(c1, 20.0, "İşlemci", o.cpu)?;
        bar(c2, 20.0, "Bellek", o.ram)?;
        bar(c1, 62.0, if o.disk_etkinlik { "Disk etkinliği" } else { "Depolama" }, o.disk)?;
        use super::olcum::fmt_bits;
        self.metin(c2, 62.0, "Ağ", &self.f_tiny, Renk::INK_2, Hiza::Sol, None, op)?;
        self.metin(c2, 82.0, &format!("↓ {}", fmt_bits(o.down)), &self.f_time_s, Renk::INK, Hiza::Sol, None, op)?;
        self.metin(c2 + cw / 2.0 + 6.0, 82.0, &format!("↑ {}", fmt_bits(o.up)), &self.f_time_s, Renk::INK, Hiza::Sol, None, op)?;
        Ok(())
    }

    /// Uygulama kısayolları: 2 sıra x 6 ikon, sonda artı kutusu (Python: draw_apps).
    unsafe fn ciz_uygulamalar(&mut self, w: f32, u: &UygSayfa, dpr: f32, op: f32) -> Result<()> {
        for (i, ik) in u.ikonlar.iter().enumerate() {
            let r = uyg_kutu(i, w);
            let hot = u.hover == Some(i);
            self.rrect(r.x - 5.0, r.y - 5.0, r.w + 10.0, r.h + 10.0, 10.0, rgba(255, 255, 255, if hot { 44.0 } else { 14.0 } / 255.0 * op))?;
            if let Some(g) = ik {
                let a = if u.acilan == Some(i) { 0.4 } else { 1.0 };
                self.resim(g, r.x, r.y, dpr, op * a);
            }
        }
        let n = u.ikonlar.len();
        if n < MAX_APPS {
            let r = uyg_kutu(n, w);
            let hot = u.hover == Some(n);
            if hot {
                self.rrect(r.x - 5.0, r.y - 5.0, r.w + 10.0, r.h + 10.0, 10.0, rgba(255, 255, 255, 30.0 / 255.0 * op))?;
            }
            let dash = self.factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_FLAT, endCap: D2D1_CAP_STYLE_FLAT, dashCap: D2D1_CAP_STYLE_FLAT,
                    lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, dashStyle: D2D1_DASH_STYLE_DASH, dashOffset: 0.0,
                },
                None,
            )?;
            let b = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, if hot { 120.0 } else { 60.0 } / 255.0 * op), None)?;
            let rc = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: r.x - 5.0, top: r.y - 5.0, right: r.x + r.w + 5.0, bottom: r.y + r.h + 5.0 }, radiusX: 10.0, radiusY: 10.0 };
            self.rt.DrawRoundedRectangle(&rc, &b, 1.2, &dash);
            let c = if hot { Renk::INK } else { Renk::INK_2 };
            self.ikon("plus", r.x + r.w / 2.0, r.y + r.h / 2.0, 14.0, D2D1_COLOR_F { a: c.a * op, ..c }, 1.8)?;
        }
        if n == 0 {
            let r = uyg_kutu(0, w);
            let (tx, cy) = (r.x + r.w + 18.0, r.y + r.h / 2.0);
            self.metin(tx, cy - 7.0, "Uygulama ekle", &self.f_small_title, Renk::INK, Hiza::Sol, None, op)?;
            self.metin(tx, cy + 10.0, "Bir programı ya da kısayolu buraya sürükle", &self.f_tiny, Renk::INK_2, Hiza::Sol, None, op)?;
        }
        Ok(())
    }

    /// Açılışta "hoşgeldin": el yazısı soldan sağa, ucu yumuşak bir perdeyle açılır (Python: draw_greet).
    unsafe fn ciz_selam(&mut self, w: f32, h: f32, g: &SelamSahne, dpr: f32) -> Result<()> {
        // yazı ince: arkadaki pencereler okunmasın diye cam biraz koyulaşır
        self.rrect(-1.0, -1.0, w + 2.0, h + 2.0, 0.0, rgba(8, 11, 18, 120.0 / 255.0 * g.dim))?;
        let Some(img) = &g.img else { return Ok(()) };
        if g.prog <= 0.0 || g.alpha <= 0.0 {
            return Ok(());
        }
        let (iw, ih) = (img.w as f32 / dpr, img.h as f32 / dpr);
        let (x, y) = (w / 2.0 - iw / 2.0, h / 2.0 - g.lift - ih / 2.0);
        if g.prog >= 1.0 {
            self.resim(img, x, y, dpr, g.alpha);
            return Ok(());
        }
        let feather = 0.09 * iw;
        let edge = x + g.prog * (iw + feather);
        let perde = self.hgrad(edge - feather, edge, &[(0.0, rgba(0, 0, 0, 1.0)), (1.0, rgba(0, 0, 0, 0.0))])?;
        let params = D2D1_LAYER_PARAMETERS {
            contentBounds: D2D_RECT_F { left: x, top: y, right: x + iw, bottom: y + ih },
            geometricMask: std::mem::ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: std::mem::ManuallyDrop::new(Some(perde.cast()?)),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        let layer = self.rt.CreateLayer(None)?;
        self.rt.PushLayer(&params, &layer);
        self.resim(img, x, y, dpr, g.alpha);
        self.rt.PopLayer();
        Ok(())
    }

    /// Şarj takılınca: camın içinden soldan sağa geçen yeşil ışık, pil ve yüzde (Python: draw_charging_fx).
    unsafe fn ciz_sarj(&mut self, w: f32, h: f32, t: f32, pil: Option<u8>) -> Result<()> {
        let op = (t * std::f32::consts::PI).sin();
        if op > 0.01 {
            let cx = w * t;
            let ok = |a: f32| rgba(0x6f, 0xe3, 0xa8, a);
            let g = self.hgrad(cx - w * 0.6, cx + w * 0.2, &[(0.0, ok(0.0)), (0.8, ok(110.0 / 255.0 * op)), (1.0, ok(0.0))])?;
            self.rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: h }, &g);
        }
        let txt = match pil {
            Some(p) => format!("Şarj oluyor  %{p}"),
            None => "Şarj oluyor".into(),
        };
        let tw = self.olc(&txt, &self.f_time_s) + 24.0;
        let (bx, cy) = (w / 2.0 - tw / 2.0, h / 2.0);
        let beyaz = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, 220.0 / 255.0), None)?;
        let rc = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: bx, top: cy - 5.5, right: bx + 16.0, bottom: cy + 5.5 }, radiusX: 3.0, radiusY: 3.0 };
        self.rt.DrawRoundedRectangle(&rc, &beyaz, 1.4, None);
        self.rrect(bx + 16.8, cy - 2.2, 1.8, 4.4, 0.9, rgba(255, 255, 255, 220.0 / 255.0))?;
        let fw = 12.0 * (pil.unwrap_or(50) as f32 / 100.0).clamp(0.0, 1.0);
        self.rrect(bx + 2.0, cy - 3.5, fw, 7.0, 1.6, rgba(0x6f, 0xe3, 0xa8, 1.0))?;
        self.metin(bx + 24.0, cy, &txt, &self.f_time_s, Renk::INK, Hiza::Sol, None, 1.0)?;
        Ok(())
    }

    /// Logo ya da (yoksa) baş harfli buz mavisi kare.
    unsafe fn logo_ya_harf(&mut self, logo: &Option<Rc<Goruntu>>, app: &str, x: f32, y: f32, size: f32, rad: f32,
                           dpr: f32, op: f32) -> Result<()> {
        match logo {
            Some(g) => self.resim(g, x, y, dpr, op),
            None => {
                self.rrect(x, y, size, size, rad, D2D1_COLOR_F { a: op, ..Renk::ICE_DEEP })?;
                let harf: String = app.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into());
                self.metin(x + size / 2.0, y + size / 2.0, &harf, &self.f_letter, Renk::INK, Hiza::Orta, None, op)?;
            }
        }
        Ok(())
    }

    /// Yeni bildirim: logo, uygulama, başlık, metin (Python: draw_notification).
    unsafe fn ciz_bildirim(&mut self, w: f32, h: f32, b: &BildirimSahne, dpr: f32, op: f32) -> Result<()> {
        let cy = h / 2.0;
        let (ix, iy) = (14.0, cy - NOTIF_ICON / 2.0);
        self.logo_ya_harf(&b.logo, &b.app, ix, iy, NOTIF_ICON, 13.0, dpr, op)?;
        let tx = ix + NOTIF_ICON + 14.0;
        let mw = Some(w - 18.0 - tx);
        let app = if b.app.is_empty() { "Bildirim" } else { &b.app };
        self.metin(tx, h * 0.25, app, &self.f_time, Renk::INK_2, Hiza::Sol, mw, op)?;
        self.metin(tx, h * 0.50, &b.title, &self.f_small_title, Renk::INK, Hiza::Sol, mw, op)?;
        self.metin(tx, h * 0.75, &b.body, &self.f_n_body, rgba(255, 255, 255, 210.0 / 255.0), Hiza::Sol, mw, op)?;
        Ok(())
    }

    /// Bildirim geçmişi sayfası (Python: draw_notif_page).
    unsafe fn ciz_notif_sayfa(&mut self, w: f32, ns: &NotifSayfa, dpr: f32, op: f32) -> Result<()> {
        self.metin(20.0, 21.0, &ns.baslik, &self.f_small_title, Renk::INK, Hiza::Sol, None, op)?;
        if ns.satirlar.is_empty() {
            let (t, c) = if ns.uyari.is_empty() { ("Yeni bildirim yok", Renk::INK_2) } else { (ns.uyari.as_str(), Renk::BAD) };
            self.metin(w / 2.0, N_HEAD + N_ROW / 2.0 - 4.0, t, &self.f_artist, c, Hiza::Orta, Some(w - 30.0), op)?;
            return Ok(());
        }
        let hr = notif_temizle_kutu(w);
        let hov = hr.icinde(ns.fare);
        if hov {
            self.rrect(hr.x, hr.y, hr.w, hr.h, 9.0, rgba(255, 255, 255, 24.0 / 255.0 * op))?;
        }
        self.metin(hr.x + hr.w / 2.0, hr.y + hr.h / 2.0, "Tümünü temizle", &self.f_tiny, if hov { Renk::INK } else { Renk::INK_2 }, Hiza::Orta, None, op)?;
        let n = ns.satirlar.len();
        let clip = D2D_RECT_F { left: 0.0, top: N_HEAD - 2.0, right: w, bottom: N_HEAD + N_ROWS as f32 * N_ROW };
        self.rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        let st = self.round_stroke()?;
        for (i, b) in ns.satirlar.iter().enumerate().skip(ns.scroll).take(N_ROWS) {
            let r = notif_satir_kutu(i, ns.scroll, w);
            let hov = r.icinde(ns.fare);
            self.rrect(r.x, r.y, r.w, r.h, 12.0, rgba(255, 255, 255, if hov { 30.0 } else { 16.0 } / 255.0 * op))?;
            let (ix, iy) = (r.x + 12.0, r.y + r.h / 2.0 - 15.0);
            self.logo_ya_harf(&b.logo, &b.app, ix, iy, 30.0, 9.0, dpr, op)?;
            let tx = ix + 30.0 + 12.0;
            let tw = r.x + r.w - 12.0 - tx;
            let ww = self.olc(&b.when, &self.f_tiny) + 6.0;
            let app = if b.app.is_empty() { "Bildirim" } else { &b.app };
            self.metin(tx, r.y + 13.0, app, &self.f_tiny, Renk::INK_2, Hiza::Sol, Some(tw - ww - 26.0), op)?;
            if hov {
                let c = notif_kapat_kutu(r);
                let ch = c.icinde(ns.fare);
                if ch {
                    self.rrect(c.x, c.y, c.w, c.h, 7.0, rgba(255, 255, 255, 34.0 / 255.0 * op))?;
                }
                let col = if ch { Renk::INK } else { Renk::INK_2 };
                let br = self.rt.CreateSolidColorBrush(&D2D1_COLOR_F { a: col.a * op, ..col }, None)?;
                let (mx, my) = (c.x + c.w / 2.0, c.y + c.h / 2.0);
                self.rt.DrawLine(pt(mx - 3.5, my - 3.5), pt(mx + 3.5, my + 3.5), &br, 1.4, &st);
                self.rt.DrawLine(pt(mx + 3.5, my - 3.5), pt(mx - 3.5, my + 3.5), &br, 1.4, &st);
            } else {
                self.metin(r.x + r.w - 12.0, r.y + 13.0, &b.when, &self.f_tiny, Renk::INK_3, Hiza::Sag, None, op)?;
            }
            let ana = if b.title.is_empty() { &b.body } else { &b.title };
            self.metin(tx, r.y + 30.0, ana, &self.f_small_title, Renk::INK, Hiza::Sol, Some(tw), op)?;
            if !b.title.is_empty() && !b.body.is_empty() {
                self.metin(tx, r.y + 45.0, &b.body, &self.f_tiny, rgba(255, 255, 255, 190.0 / 255.0), Hiza::Sol, Some(tw), op)?;
            }
        }
        self.rt.PopAxisAlignedClip();
        if n > N_ROWS {
            // kaydırma çubuğu
            let area = N_ROWS as f32 * N_ROW;
            let th = area * N_ROWS as f32 / n as f32;
            let ty = N_HEAD + (area - th) * ns.scroll as f32 / (n - N_ROWS) as f32;
            self.rrect(w - 6.0, ty, 3.0, th, 1.5, rgba(255, 255, 255, 60.0 / 255.0 * op))?;
        }
        Ok(())
    }

    fn sure(s: f64) -> String {
        let s = s.max(0.0) as u64;
        let (h, m, sec) = (s / 3600, s % 3600 / 60, s % 60);
        if h > 0 { format!("{h}:{m:02}:{sec:02}") } else { format!("{m}:{sec:02}") }
    }

    /// Büyük haldeki müzik sayfası (Python: draw_music).
    unsafe fn ciz_muzik(&mut self, w: f32, m: &MuzikSahne, dpr: f32, op: f32) -> Result<()> {
        let fade = |c: D2D1_COLOR_F| D2D1_COLOR_F { a: c.a * op, ..c };
        let (ax, ay) = (20.0, 8.0);
        if let Some(a) = &m.art_big {
            self.resim(a, ax, ay, dpr, op);
        } else {
            self.rrect(ax, ay, ART_B, ART_B, 14.0, rgba(255, 255, 255, 26.0 / 255.0 * op))?;
            self.ikon("music", ax + ART_B / 2.0, ay + ART_B / 2.0, 26.0, fade(Renk::INK_2), 1.8)?;
        }
        // kapağın köşesinde küçük müzik rozeti
        let b = 22.0;
        let (bx, by) = (ax + ART_B - b + 4.0, ay + ART_B - b + 4.0);
        let rr = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: bx, top: by, right: bx + b, bottom: by + b }, radiusX: 6.5, radiusY: 6.5 };
        let fill = self.rt.CreateSolidColorBrush(&fade(Renk::ICE_DEEP), None)?;
        self.rt.FillRoundedRectangle(&rr, &fill);
        let line = self.rt.CreateSolidColorBrush(&rgba(10, 16, 24, 150.0 / 255.0 * op), None)?;
        self.rt.DrawRoundedRectangle(&rr, &line, 1.5, None);
        self.ikon("music", bx + b / 2.0, by + b / 2.0, 12.0, fade(Renk::INK), 1.5)?;

        let tx = ax + ART_B + 18.0;
        let tmax = w - 150.0 - tx;
        self.metin(tx, 30.0, &m.title, &self.f_title, Renk::INK, Hiza::Sol, Some(tmax), op)?;
        self.metin(tx, 54.0, &m.artist, &self.f_artist, m.ink, Hiza::Sol, Some(tmax), op)?;
        self.ciz_kontroller(w, m, op)?;

        if m.dur > 0.0 {
            self.ciz_dalga(w, (m.pos / m.dur) as f32, m.ink, m.playing, m.t, op)?;
            let (xa, xb, cy) = wave_geom(w);
            self.metin(xa, cy + 17.0, &Self::sure(m.pos), &self.f_time, Renk::INK_2, Hiza::Sol, None, op)?;
            self.metin(xb, cy + 17.0, &format!("-{}", Self::sure(m.dur - m.pos)), &self.f_time, Renk::INK_2, Hiza::Sag, None, op)?;
        }
        Ok(())
    }

    /// Sağda: geri sar, oynat/duraklat (büyük), ileri sar.
    unsafe fn ciz_kontroller(&self, w: f32, m: &MuzikSahne, op: f32) -> Result<()> {
        let ([xp, xc, xn], cy) = kontrol_geom(w);
        let tri = |cx: f32, s: f32, left: bool| {
            let d = if left { -1.0 } else { 1.0 };
            [pt(cx - d * s * 0.5, cy - s * 0.62), pt(cx - d * s * 0.5, cy + s * 0.62), pt(cx + d * s * 0.55, cy)]
        };
        for (cx, left, ok) in [(xp, true, m.can_prev), (xn, false, m.can_next)] {
            let b = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, op * if ok { 0.62 } else { 0.22 }), None)?;
            let off = if left { 4.6 } else { -4.6 };
            for c in [cx - off, cx + off] {
                let g = self.polyline(&tri(c, 9.0, left), true)?;
                self.rt.FillGeometry(&g, &b, None);
            }
        }
        if m.playing {
            self.rrect(xc - 8.0, cy - 11.0, 5.5, 22.0, 1.6, rgba(255, 255, 255, op))?;
            self.rrect(xc + 2.5, cy - 11.0, 5.5, 22.0, 1.6, rgba(255, 255, 255, op))?;
        } else {
            let b = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, op), None)?;
            let g = self.polyline(&[pt(xc - 7.0, cy - 11.0), pt(xc - 7.0, cy + 11.0), pt(xc + 10.0, cy)], true)?;
            self.rt.FillGeometry(&g, &b, None);
        }
        Ok(())
    }

    /// Dalgalı ilerleme çizgisi: çalarken akar, kola yaklaşırken düzleşir (Python: draw_wave).
    unsafe fn ciz_dalga(&self, w: f32, frac: f32, col: D2D1_COLOR_F, playing: bool, t: f32, op: f32) -> Result<()> {
        let (xa, xb, cy) = wave_geom(w);
        let xp = xa + (xb - xa) * frac.clamp(0.0, 1.0);
        let st = self.round_stroke()?;
        if xb - xp > 4.0 {
            let rest = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, 60.0 / 255.0 * op), None)?;
            self.rt.DrawLine(pt(xp + 4.0, cy), pt(xb, cy), &rest, 2.0, &st);
        }
        if xp - xa > 1.0 {
            let amp = if playing { 3.0 } else { 1.0 };
            let ph = if playing { t * 5.0 } else { 0.0 };
            let wl = 14.0;
            let mut pts = vec![pt(xa, cy + amp * ph.sin())];
            let mut x = xa;
            while x < xp {
                x = (x + 1.5).min(xp);
                let fade = ((xp - x) / 10.0).clamp(0.0, 1.0);
                pts.push(pt(x, cy + amp * fade * ((x - xa) / wl * std::f32::consts::TAU - ph).sin()));
            }
            let g = self.polyline(&pts, false)?;
            let b = self.rt.CreateSolidColorBrush(&D2D1_COLOR_F { a: col.a * op, ..col }, None)?;
            self.rt.DrawGeometry(&g, &b, 2.4, &st);
        }
        self.rrect(xp - 1.5, cy - 7.0, 3.0, 14.0, 1.5, rgba(255, 255, 255, op))?;
        Ok(())
    }

    /// Küçük haldeki çalma göstergesi: üç ince çubuk (duraklatınca kısa ve soluk).
    unsafe fn ciz_eq(&self, cx: f32, cy: f32, m: &MuzikSahne, op: f32) -> Result<()> {
        let col = if m.playing { m.ink } else { Renk::INK_3 };
        let col = D2D1_COLOR_F { a: col.a * op, ..col };
        for i in 0..3 {
            let hh = if m.playing { 5.0 + 7.0 * (0.5 + 0.5 * (m.t * 2.2 + i as f32 * 1.9).sin()) } else { 4.0 };
            self.rrect(cx - 6.0 + i as f32 * 5.0, cy - hh / 2.0, 3.0, hh, 1.5, col)?;
        }
        Ok(())
    }

    /// Son çizilen bitmap'i katmanlı pencereye basar (x, y: ekran pikseli).
    pub fn goster(&self, hwnd: HWND, x: i32, y: i32) -> Result<()> {
        unsafe {
            let screen = GetDC(None);
            let pos = POINT { x, y };
            let size = SIZE { cx: self.size.0, cy: self.size.1 };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let res = UpdateLayeredWindow(hwnd, screen, Some(&pos), Some(&size), self.mem_dc, Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
            ReleaseDC(None, screen);
            res
        }
    }
}

/// Masaüstü saatinin bir karesi (src/masaustu.rs doldurur).
pub struct MasaustuSahne {
    pub s: f32,
    pub tarih: String,
    pub saat: String,
    /// hava ikonu türü, gece mi, yazı
    pub hava: Option<(String, bool, String)>,
    /// ad, yüzde, uyarı rengi mi (işlemci, bellek, pil ya da disk)
    pub sistem: Option<Vec<(String, f32, bool)>>,
}

impl AdaCizici {
    /// Masaüstü saati (Python: ada_masaustu.DesktopClock): her duvar kâğıdında okunsun diye
    /// içeriğin altına yumuşak bir gölge eklenir.
    pub fn ciz_masaustu(&mut self, m: &MasaustuSahne, pw: i32, ph: i32, dpr: f32) -> Result<()> {
        unsafe {
            self.ensure_dib(pw, ph)?;
            let rc = RECT { left: 0, top: 0, right: pw, bottom: ph };
            self.rt.BindDC(self.mem_dc, &rc)?;
            self.rt.SetDpi(96.0 * dpr, 96.0 * dpr);
            self.rt.BeginDraw();
            self.rt.SetTransform(&Matrix3x2::identity());
            self.rt.Clear(Some(&rgba(0, 0, 0, 0.0)));
            let r = self.masaustu_icerik(m);
            let e = self.rt.EndDraw(None, None);
            r?;
            e?;
            self.golge((5.0 * dpr) as usize, (2.0 * dpr) as usize, 0.5);
        }
        Ok(())
    }

    unsafe fn yazi(&self, px: f32, kalin: DWRITE_FONT_WEIGHT, buyuk: bool) -> Result<IDWriteTextFormat> {
        let fam = if buyuk {
            first_font(&self.dw, &["Segoe UI Variable Display", "Segoe UI Variable", "Segoe UI"])
        } else {
            first_font(&self.dw, &["Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI"])
        };
        let f = self.dw.CreateTextFormat(PCWSTR(fam.as_ptr()), None, kalin, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px.max(6.0), w!("tr-tr"))?;
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        Ok(f)
    }

    /// Yazıyı taban çizgisine göre çizer (sag: x sağ kenar). Genişliği döner.
    unsafe fn taban(&self, x: f32, taban: f32, s: &str, f: &IDWriteTextFormat, col: D2D1_COLOR_F, sag: bool) -> Result<f32> {
        let u: Vec<u16> = s.encode_utf16().collect();
        let lay = self.dw.CreateTextLayout(&u, f, 4000.0, 1000.0)?;
        let mut lm = [DWRITE_LINE_METRICS::default(); 1];
        let mut n = 0u32;
        let _ = lay.GetLineMetrics(Some(&mut lm), &mut n);
        let mut m = DWRITE_TEXT_METRICS::default();
        lay.GetMetrics(&mut m)?;
        let left = if sag { x - m.width } else { x };
        let b = self.rt.CreateSolidColorBrush(&col, None)?;
        self.rt.DrawTextLayout(pt(left - m.left, taban - lm[0].baseline), &lay, &b, D2D1_DRAW_TEXT_OPTIONS_NONE);
        Ok(m.width)
    }

    unsafe fn masaustu_icerik(&self, m: &MasaustuSahne) -> Result<()> {
        let s = m.s;
        let x = 20.0;
        let mut y = 20.0 + 24.0 * s;
        let beyaz = |a: u8| rgba(255, 255, 255, a as f32 / 255.0);
        self.taban(x + 4.0 * s, y, &m.tarih, &self.yazi(22.0 * s, DWRITE_FONT_WEIGHT_SEMI_BOLD, false)?, beyaz(235), false)?;
        y += 104.0 * s;
        self.taban(x, y, &m.saat, &self.yazi(112.0 * s, DWRITE_FONT_WEIGHT_LIGHT, true)?, beyaz(245), false)?;
        if let Some((tur, gece, yazi)) = &m.hava {
            y += 36.0 * s;
            let isz = 22.0 * s;
            self.ciz_wx(tur, *gece, x + 4.0 * s + isz / 2.0, y - 7.0 * s, isz, 1.0)?;
            self.taban(x + 4.0 * s + isz + 10.0 * s, y, yazi, &self.yazi(18.0 * s, DWRITE_FONT_WEIGHT_MEDIUM, false)?, beyaz(225), false)?;
        }
        if let Some(ogeler) = &m.sistem {
            y += 22.0 * s;
            let (rx, ry, rw, rh) = (x + 2.0 * s, y, 380.0 * s, 76.0 * s);
            let rr = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: rx, top: ry, right: rx + rw, bottom: ry + rh }, radiusX: 16.0 * s, radiusY: 16.0 * s };
            self.rt.FillRoundedRectangle(&rr, &self.rt.CreateSolidColorBrush(&rgba(14, 20, 30, 150.0 / 255.0), None)?);
            self.rt.DrawRoundedRectangle(&rr, &self.rt.CreateSolidColorBrush(&beyaz(34), None)?, 1.0, None);
            let cw = (rw - 32.0 * s - 40.0 * s) / 3.0;
            let (lab, val) = (self.yazi(12.5 * s, DWRITE_FONT_WEIGHT_NORMAL, false)?, self.yazi(15.0 * s, DWRITE_FONT_WEIGHT_SEMI_BOLD, false)?);
            for (i, (ad, yuzde, uyari)) in ogeler.iter().enumerate() {
                let cx = rx + 16.0 * s + i as f32 * (cw + 20.0 * s);
                self.taban(cx, ry + 27.0 * s, ad, &lab, beyaz(165), false)?;
                self.taban(cx + cw, ry + 27.0 * s, &format!("%{}", yuzde.round() as i32), &val, beyaz(255), true)?;
                self.rrect(cx, ry + 44.0 * s, cw, 5.0 * s, 2.5 * s, beyaz(40))?;
                let fw = cw * (yuzde / 100.0).clamp(0.0, 1.0);
                if fw > 0.0 {
                    let c = if *uyari { rgba(0xff, 0x7a, 0x7a, 1.0) } else { rgba(0x8f, 0xd3, 0xff, 1.0) };
                    self.rrect(cx, ry + 44.0 * s, fw, 5.0 * s, 2.5 * s, c)?;
                }
            }
        }
        Ok(())
    }

    /// İçeriğin siyah, bulanık silüeti (dy aşağı kaydırılmış, op saydamlıkta) içeriğin altına eklenir.
    /// Gölge siyah olduğundan önceden çarpılmış renkler değişmez, yalnızca saydamlık artar.
    unsafe fn golge(&mut self, r: usize, dy: usize, op: f32) {
        let (w, h) = (self.size.0 as usize, self.size.1 as usize);
        if self.bits.is_null() || w == 0 || h == 0 {
            return;
        }
        let px = std::slice::from_raw_parts_mut(self.bits, w * h * 4);
        let mut a: Vec<f32> = (0..w * h).map(|i| px[i * 4 + 3] as f32).collect();
        for _ in 0..2 {
            kutu_bulanik(&mut a, w, h, r.max(1));
        }
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let sa = if y >= dy { a[(y - dy) * w + x] * op } else { 0.0 };
                let ca = px[i * 4 + 3] as f32;
                px[i * 4 + 3] = (ca + sa * (1.0 - ca / 255.0)).round().min(255.0) as u8;
            }
        }
    }
}

/// Yatay ve dikey kutu bulanıklığı (yarıçap r).
fn kutu_bulanik(a: &mut [f32], w: usize, h: usize, r: usize) {
    let mut t = vec![0f32; a.len()];
    let n = (2 * r + 1) as f32;
    for y in 0..h {
        let row = &a[y * w..(y + 1) * w];
        let mut sum: f32 = (0..=r).map(|i| row[i.min(w - 1)]).sum::<f32>() + row[0] * r as f32;
        for x in 0..w {
            t[y * w + x] = sum / n;
            sum += row[(x + r + 1).min(w - 1)] - row[x.saturating_sub(r)];
        }
    }
    for x in 0..w {
        let col = |y: usize| t[y.min(h - 1) * w + x];
        let mut sum: f32 = (0..=r).map(col).sum::<f32>() + col(0) * r as f32;
        for y in 0..h {
            a[y * w + x] = sum / n;
            sum += col(y + r + 1) - col(y.saturating_sub(r));
        }
    }
}

/// Geliştirme: premultiplied BGRA görüntüyü verilen zemin rengine oturtup PNG olarak yazar.
pub fn png_yaz(path: &std::path::Path, w: i32, h: i32, bgra: &[u8], zemin: (u8, u8, u8)) -> Result<()> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    let mut px = bgra.to_vec();
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u32;
        let inv = 255 - a;
        p[0] = (p[0] as u32 + zemin.2 as u32 * inv / 255).min(255) as u8;
        p[1] = (p[1] as u32 + zemin.1 as u32 * inv / 255).min(255) as u8;
        p[2] = (p[2] as u32 + zemin.0 as u32 * inv / 255).min(255) as u8;
        p[3] = 255;
    }
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let st = f.CreateStream()?;
        let p = HSTRING::from(path.as_os_str());
        st.InitializeFromFilename(&p, GENERIC_WRITE.0)?;
        let enc = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        enc.Initialize(&st, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        enc.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(|| windows::core::Error::from(E_FAIL))?;
        frame.Initialize(None)?;
        frame.SetSize(w as u32, h as u32)?;
        let mut fmt = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut fmt)?;
        frame.WritePixels(h as u32, (w * 4) as u32, &px)?;
        frame.Commit()?;
        enc.Commit()?;
    }
    Ok(())
}
