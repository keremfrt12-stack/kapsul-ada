// Dinamik Ada v1.1
// Çizim: Direct2D (DC render target) -> 32 bit DIB -> UpdateLayeredWindow.
// Ölçüler ve renkler Python sürümüyle (gorev_cubugu.py, ada_tema.py) birebir aynı.
use std::collections::HashMap;

use windows::core::{w, Result};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::ikon::Ikon;
use crate::{Hit, BAR_H, BAT_W, MARGIN, PAD, PITCH, RADIUS, WIN_H};

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
    fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
}

pub struct Sahne {
    pub win_w: f32,
    pub content_w: f32,
    pub tint: f32,
    pub hover: Option<Hit>,
    pub pressed: bool,
    pub time: String,
    pub date: String,
    pub states: Vec<u8>, // 0 kapalı, 1 açık, 2 önde
    pub bat: Option<(u8, bool)>,
    pub net: Option<bool>, // internet var mı (None: bilinmiyor)
    pub media: Option<(bool, Option<Ikon>)>, // çalıyor mu, kapak
    pub start: Option<Ikon>,                  // seçilen Windows logosu (yoksa buz ızgarası)
}

pub struct Cizici {
    factory: ID2D1Factory,
    rt: ID2D1DCRenderTarget,
    f_time: IDWriteTextFormat,
    f_date: IDWriteTextFormat,
    f_pct: IDWriteTextFormat,
    mem_dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    size: (i32, i32),
    bits: *mut u8,
    bitmaps: HashMap<usize, ID2D1Bitmap>,
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
}

fn pt(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

impl Cizici {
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
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            // Qt'de 10 pt / 8.5 pt -> DIP (1/96 inç)
            let f_time = dw.CreateTextFormat(
                w!("Segoe UI Variable Text"), None, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL, 10.0 * 96.0 / 72.0, w!("tr-tr"),
            )?;
            let f_date = dw.CreateTextFormat(
                w!("Segoe UI Variable Text"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL, 8.5 * 96.0 / 72.0, w!("tr-tr"),
            )?;
            let f_pct = dw.CreateTextFormat(
                w!("Segoe UI Variable Text"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL, 8.5 * 96.0 / 72.0, w!("tr-tr"),
            )?;
            f_pct.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f_pct.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            for f in [&f_time, &f_date] {
                f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            }
            let screen = GetDC(None);
            let mem_dc = CreateCompatibleDC(screen);
            ReleaseDC(None, screen);
            Ok(Cizici {
                factory, rt, f_time, f_date, f_pct, mem_dc, dib: HBITMAP::default(), old: HGDIOBJ::default(),
                size: (0, 0), bits: std::ptr::null_mut(), bitmaps: HashMap::new(),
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

    fn bitmap(&mut self, ik: &Ikon) -> Option<ID2D1Bitmap> {
        let key = std::rc::Rc::as_ptr(&ik.bgra) as usize;
        if let Some(b) = self.bitmaps.get(&key) {
            return Some(b.clone());
        }
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let b = unsafe {
            self.rt
                .CreateBitmap(D2D_SIZE_U { width: ik.w, height: ik.h }, Some(ik.bgra.as_ptr() as *const _), ik.w * 4, &props)
                .ok()?
        };
        self.bitmaps.insert(key, b.clone());
        Some(b)
    }

    pub fn draw(
        &mut self, hwnd: HWND, x: i32, y: i32, pw: i32, ph: i32, dpr: f32, s: &Sahne, icons: &[Option<Ikon>], present: bool,
    ) -> Result<Vec<(Rect, Hit)>> {
        let mut hits = Vec::new();
        unsafe {
            self.ensure_dib(pw, ph)?;
            let rc = RECT { left: 0, top: 0, right: pw, bottom: ph };
            self.rt.BindDC(self.mem_dc, &rc)?;
            self.rt.SetDpi(96.0 * dpr, 96.0 * dpr);
            self.rt.BeginDraw();
            self.rt.SetTransform(&Matrix3x2::identity());
            self.rt.Clear(Some(&rgba(0, 0, 0, 0.0)));

            let r = Rect::new((s.win_w - s.content_w) / 2.0, WIN_H - MARGIN - BAR_H, s.content_w, BAR_H);
            let rr = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: RADIUS, radiusY: RADIUS };

            // cam: koyu ton + üstten solan parıltı
            let tint = self.rt.CreateSolidColorBrush(&rgba(14, 19, 28, (0.84 + 0.15 * s.tint).clamp(0.6, 0.98)), None)?;
            self.rt.FillRoundedRectangle(&rr, &tint);
            let glow = self.vgrad(r, &[(0.0, rgba(255, 255, 255, 30.0 / 255.0)), (0.45, rgba(255, 255, 255, 6.0 / 255.0)), (1.0, rgba(255, 255, 255, 0.0))])?;
            self.rt.FillRoundedRectangle(&rr, &glow);

            let cy = r.y + r.h / 2.0;
            let mut x0 = r.x + PAD;
            let white = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, 1.0), None)?;
            let hover_b = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, if s.pressed { 40.0 } else { 26.0 } / 255.0), None)?;
            let hot = |rt: &ID2D1DCRenderTarget, rect: Rect, h: Hit, hits: &mut Vec<(Rect, Hit)>| {
                hits.push((rect, h));
                if s.hover == Some(h) {
                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect.d2d(), radiusX: 9.0, radiusY: 9.0 }, &hover_b);
                }
            };

            // başlat
            let sr = Rect::new(x0, cy - 20.0, 40.0, 40.0);
            hot(&self.rt, sr, Hit::Start, &mut hits);
            let logo = s.start.as_ref().and_then(|ik| self.bitmap(ik).map(|b| (b, ik.w as f32 / dpr)));
            let has_logo = logo.is_some();
            if let Some((b, side)) = logo {
                // ekran pikseline hizalı 1:1 (logo çubuğun piksel boyutunda hazırlandı)
                let lx = ((sr.cx() - side / 2.0) * dpr).round() / dpr;
                let ly = ((cy - side / 2.0) * dpr).round() / dpr;
                self.rt.DrawBitmap(&b, Some(&Rect::new(lx, ly, side, side).d2d()), 1.0,
                                   D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
            }
            let ice = self.rt.CreateSolidColorBrush(&rgba(0x8f, 0xd3, 0xff, 1.0), None)?;
            let (sq, gap) = (7.5f32, 1.8f32);
            for dx in 0..2 {
                if has_logo {
                    break;
                }
                for dy in 0..2 {
                    let left = sr.cx() - sq - gap / 2.0 + dx as f32 * (sq + gap);
                    let top = cy - sq - gap / 2.0 + dy as f32 * (sq + gap);
                    self.rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT { rect: Rect::new(left, top, sq, sq).d2d(), radiusX: 1.6, radiusY: 1.6 }, &ice,
                    );
                }
            }
            x0 += 40.0 + 6.0;

            // uygulamalar
            for (i, ik) in icons.iter().enumerate() {
                let ar = Rect::new(x0 + (PITCH - 40.0) / 2.0, cy - 20.0, 40.0, 40.0);
                hot(&self.rt, ar, Hit::App(i), &mut hits);
                if let Some(ik) = ik {
                    if let Some(b) = self.bitmap(ik) {
                        // ekran pikseline hizalı, 1:1 çiz (bulanıklık olmasın)
                        let side = ik.w as f32 / dpr;
                        let sx = ((ar.cx() - side / 2.0) * dpr).round() / dpr;
                        let sy = ((cy - side / 2.0 - 2.0) * dpr).round() / dpr;
                        let dst = Rect::new(sx, sy, side, side);
                        self.rt.DrawBitmap(&b, Some(&dst.d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
                    }
                }
                let state = s.states.get(i).copied().unwrap_or(0);
                if state > 0 {
                    let active = state == 2;
                    let c = if active { rgba(0x8f, 0xd3, 0xff, 1.0) } else { rgba(255, 255, 255, 140.0 / 255.0) };
                    let b = self.rt.CreateSolidColorBrush(&c, None)?;
                    let iw = if active { 16.0 } else { 5.0 };
                    let ir = Rect::new(ar.cx() - iw / 2.0, r.y + r.h - 6.0, iw, 3.0);
                    self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: ir.d2d(), radiusX: 1.5, radiusY: 1.5 }, &b);
                }
                x0 += PITCH;
            }
            x0 += 10.0;
            let div = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, 40.0 / 255.0), None)?;

            // çalan şarkı: kapak + oynat/duraklat (Python: Taskbar medya bölümü)
            if let Some((playing, art)) = &s.media {
                self.rt.DrawLine(pt(x0, cy - 14.0), pt(x0, cy + 14.0), &div, 1.0, None);
                x0 += 1.0 + 10.0;
                let mr = Rect::new(x0, cy - 15.0, 30.0, 30.0);
                hits.push((mr, Hit::MediaArt));
                let drawn = art.as_ref().and_then(|a| self.bitmap(a)).map(|b| {
                    self.rt.DrawBitmap(&b, Some(&mr.d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                });
                if drawn.is_none() {
                    let ph = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, 30.0 / 255.0), None)?;
                    self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: mr.d2d(), radiusX: 7.0, radiusY: 7.0 }, &ph);
                    let ink2 = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, 158.0 / 255.0), None)?;
                    // nota
                    self.rt.FillEllipse(&D2D1_ELLIPSE { point: pt(mr.cx() - 3.0, cy + 4.0), radiusX: 3.0, radiusY: 2.4 }, &ink2);
                    self.rt.DrawLine(pt(mr.cx() - 0.3, cy + 4.0), pt(mr.cx() - 0.3, cy - 6.0), &ink2, 1.5, None);
                    self.rt.DrawLine(pt(mr.cx() - 0.3, cy - 6.0), pt(mr.cx() + 4.5, cy - 4.0), &ink2, 1.5, None);
                }
                x0 += 30.0 + 4.0;
                let pr = Rect::new(x0, cy - 14.0, 28.0, 28.0);
                hot(&self.rt, pr, Hit::PlayPause, &mut hits);
                let c = pr.cx();
                if *playing {
                    for dx in [-5.0f32, 1.5] {
                        self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: Rect::new(c + dx, cy - 7.0, 3.5, 14.0).d2d(), radiusX: 1.2, radiusY: 1.2 }, &white);
                    }
                } else {
                    let g = self.factory.CreatePathGeometry()?;
                    let sink = g.Open()?;
                    sink.BeginFigure(pt(c - 4.0, cy - 7.0), D2D1_FIGURE_BEGIN_FILLED);
                    sink.AddLine(pt(c - 4.0, cy + 7.0));
                    sink.AddLine(pt(c + 7.0, cy));
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    sink.Close()?;
                    self.rt.FillGeometry(&g, &white, None);
                }
                x0 += 28.0 + 6.0;
            }

            // ayraç
            self.rt.DrawLine(pt(x0, cy - 14.0), pt(x0, cy + 14.0), &div, 1.0, None);
            x0 += 1.0 + 6.0;

            // ⌃ gizli simgeler
            let tr = Rect::new(x0, cy - 15.0, 26.0, 30.0);
            hot(&self.rt, tr, Hit::Tray, &mut hits);
            let round = self.round_stroke()?;
            let soft = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, 220.0 / 255.0), None)?;
            let c = tr.cx();
            self.rt.DrawLine(pt(c - 5.0, cy + 2.5), pt(c, cy - 2.5), &soft, 1.6, &round);
            self.rt.DrawLine(pt(c, cy - 2.5), pt(c + 5.0, cy + 2.5), &soft, 1.6, &round);
            x0 += 26.0 + 2.0;

            // ağ
            let nr = Rect::new(x0, cy - 15.0, 30.0, 30.0);
            hot(&self.rt, nr, Hit::Net, &mut hits);
            let (wx, wy) = (nr.cx(), cy + 1.0 + 3.0);
            let offline = s.net == Some(false);
            let dim = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, 0.32), None)?;
            let arcs = if offline { &dim } else { &white };
            for rad in [3.5f32, 7.0, 10.5] {
                self.arc(wx, wy, rad, 130.0, 50.0, arcs, 1.5, &round)?;
            }
            self.rt.FillEllipse(&D2D1_ELLIPSE { point: pt(wx, wy), radiusX: 1.4, radiusY: 1.4 }, arcs);
            if offline {
                // internet yok: sağ altta küçük kırmızı-turuncu işaret, içinde çarpı
                let warn = self.rt.CreateSolidColorBrush(&rgba(255, 138, 101, 1.0), None)?;
                let (bx, by) = (wx + 7.0, wy - 1.0);
                self.rt.FillEllipse(&D2D1_ELLIPSE { point: pt(bx, by), radiusX: 4.6, radiusY: 4.6 }, &warn);
                let ink = self.rt.CreateSolidColorBrush(&rgba(20, 24, 32, 1.0), None)?;
                self.rt.DrawLine(pt(bx - 1.9, by - 1.9), pt(bx + 1.9, by + 1.9), &ink, 1.4, &round);
                self.rt.DrawLine(pt(bx + 1.9, by - 1.9), pt(bx - 1.9, by + 1.9), &ink, 1.4, &round);
            }
            x0 += 30.0;

            // ses
            let vr = Rect::new(x0, cy - 15.0, 30.0, 30.0);
            hot(&self.rt, vr, Hit::Vol, &mut hits);
            let vx = vr.cx() - 2.0;
            self.speaker(vx, cy, &white, &round)?;
            x0 += 30.0;

            // pil
            if let Some((pct, charging)) = s.bat {
                let br = Rect::new(x0, cy - 15.0, BAT_W, 30.0);
                hot(&self.rt, br, Hit::Bat, &mut hits);
                self.battery(br, cy, pct, charging, &round)?;
                x0 += BAT_W;
            }
            x0 += 8.0;

            // saat
            let cr = Rect::new(x0, cy - 20.0, 62.0, 40.0);
            hot(&self.rt, cr, Hit::Clock, &mut hits);
            let t: Vec<u16> = s.time.encode_utf16().collect();
            let d: Vec<u16> = s.date.encode_utf16().collect();
            self.rt.DrawText(&t, &self.f_time, &Rect::new(cr.x, cy - 17.0, cr.w - 6.0, 18.0).d2d(), &white,
                             D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            let ink2 = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, 158.0 / 255.0), None)?;
            self.rt.DrawText(&d, &self.f_date, &Rect::new(cr.x, cy + 1.0, cr.w - 6.0, 16.0).d2d(), &ink2,
                             D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);

            // camın kenarı
            let edge = self.vgrad(r, &[(0.0, rgba(255, 255, 255, 70.0 / 255.0)), (0.5, rgba(255, 255, 255, 22.0 / 255.0)), (1.0, rgba(255, 255, 255, 40.0 / 255.0))])?;
            let er = D2D1_ROUNDED_RECT { rect: Rect::new(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0).d2d(), radiusX: RADIUS, radiusY: RADIUS };
            self.rt.DrawRoundedRectangle(&er, &edge, 1.0, None);

            self.rt.EndDraw(None, None)?;

            if !present {
                return Ok(hits); // yalnızca görüntü (açılış için diske kaydedilecek)
            }
            let screen = GetDC(None);
            let pos = POINT { x, y };
            let size = SIZE { cx: pw, cy: ph };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let res = UpdateLayeredWindow(hwnd, screen, Some(&pos), Some(&size), self.mem_dc, Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
            ReleaseDC(None, screen);
            res?;
        }
        Ok(hits)
    }

    /// Pil: dolulukla dolan gövde, şarjdayken şimşek; yanında yüzde (Python: draw_battery).
    unsafe fn battery(&self, r: Rect, cy: f32, pct: u8, charging: bool, round: &ID2D1StrokeStyle) -> Result<()> {
        let (bw, bh) = (20.0f32, 10.0f32);
        let (bx, by) = (r.x + 5.0, cy - bh / 2.0);
        let low = pct <= 20 && !charging;
        let ink = if low { rgba(255, 120, 110, 1.0) } else { rgba(255, 255, 255, 1.0) };
        let outline = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, 200.0 / 255.0), None)?;
        let rr = |x: f32, y: f32, w: f32, h: f32, rad: f32| D2D1_ROUNDED_RECT { rect: Rect::new(x, y, w, h).d2d(), radiusX: rad, radiusY: rad };
        self.rt.DrawRoundedRectangle(&rr(bx, by, bw, bh, 2.6), &outline, 1.2, None);
        self.rt.FillRoundedRectangle(&rr(bx + bw + 1.0, by + 3.0, 1.8, bh - 6.0, 0.8), &outline);
        let fill = ((bw - 3.0) * pct.min(100) as f32 / 100.0).max(1.5);
        let fb = self.rt.CreateSolidColorBrush(&if charging { rgba(120, 220, 150, 1.0) } else { ink }, None)?;
        self.rt.FillRoundedRectangle(&rr(bx + 1.5, by + 1.5, fill, bh - 3.0, 1.4), &fb);
        if charging {
            let (cx, cyy) = (bx + bw / 2.0, by + bh / 2.0);
            let g = self.factory.CreatePathGeometry()?;
            let sink = g.Open()?;
            sink.BeginFigure(pt(cx + 1.2, cyy - 6.5), D2D1_FIGURE_BEGIN_FILLED);
            for p in [pt(cx - 3.2, cyy + 0.8), pt(cx - 0.2, cyy + 0.8), pt(cx - 1.2, cyy + 6.5), pt(cx + 3.2, cyy - 0.8), pt(cx + 0.2, cyy - 0.8)] {
                sink.AddLine(p);
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            let dark = self.rt.CreateSolidColorBrush(&rgba(20, 24, 32, 230.0 / 255.0), None)?;
            let white = self.rt.CreateSolidColorBrush(&rgba(255, 255, 255, 1.0), None)?;
            self.rt.DrawGeometry(&g, &dark, 1.6, round);
            self.rt.FillGeometry(&g, &white, None);
        }
        let t: Vec<u16> = format!("{pct}%").encode_utf16().collect();
        let tb = self.rt.CreateSolidColorBrush(&ink, None)?;
        let tx = bx + bw + 5.0;
        self.rt.DrawText(&t, &self.f_pct, &Rect::new(tx, r.y, r.x + r.w - tx, r.h).d2d(), &tb,
                         D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        Ok(())
    }

    /// Son çizilen görüntünün pikselleri (önceden çarpılmış BGRA).
    pub fn pixels(&self) -> Option<Vec<u8>> {
        if self.bits.is_null() {
            return None;
        }
        let n = (self.size.0 * self.size.1 * 4) as usize;
        Some(unsafe { std::slice::from_raw_parts(self.bits, n) }.to_vec())
    }

    unsafe fn vgrad(&self, r: Rect, stops: &[(f32, D2D1_COLOR_F)]) -> Result<ID2D1LinearGradientBrush> {
        let st: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: *c }).collect();
        let coll = self.rt.CreateGradientStopCollection(&st, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
        self.rt.CreateLinearGradientBrush(
            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: pt(0.0, r.y), endPoint: pt(0.0, r.y + r.h) }, None, &coll,
        )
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

    /// (cx, cy) merkezli, a1'den a2'ye (derece, saat yönünün tersi, 0 = sağ) yay; saat yönünde çizilir.
    unsafe fn arc(&self, cx: f32, cy: f32, rad: f32, a1: f32, a2: f32, b: &ID2D1SolidColorBrush, wdt: f32,
                  st: &ID2D1StrokeStyle) -> Result<()> {
        let p = |a: f32| pt(cx + rad * a.to_radians().cos(), cy - rad * a.to_radians().sin());
        let g = self.factory.CreatePathGeometry()?;
        let sink = g.Open()?;
        sink.BeginFigure(p(a1), D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: p(a2), size: D2D_SIZE_F { width: rad, height: rad }, rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE, arcSize: D2D1_ARC_SIZE_SMALL,
        });
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
        self.rt.DrawGeometry(&g, b, wdt, st);
        Ok(())
    }

    unsafe fn speaker(&self, cx: f32, cy: f32, b: &ID2D1SolidColorBrush, st: &ID2D1StrokeStyle) -> Result<()> {
        let g = self.factory.CreatePathGeometry()?;
        let sink = g.Open()?;
        sink.BeginFigure(pt(cx - 6.0, cy - 2.5), D2D1_FIGURE_BEGIN_HOLLOW);
        for p in [pt(cx - 3.0, cy - 2.5), pt(cx + 0.5, cy - 6.0), pt(cx + 0.5, cy + 6.0), pt(cx - 3.0, cy + 2.5), pt(cx - 6.0, cy + 2.5)] {
            sink.AddLine(p);
        }
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        self.rt.DrawGeometry(&g, b, 1.5, st);
        self.arc(cx + 1.5, cy, 3.5, 45.0, -45.0, b, 1.5, st)?;
        self.arc(cx + 1.5, cy, 6.5, 45.0, -45.0, b, 1.5, st)?;
        Ok(())
    }
}
