// Dinamik Ada v2.1
// Başlat düğmesi logoları (vektör, Direct2D): Windows 11, 10, 7, Vista, XP ve adanın ızgarası.
// Görev çubuğu seçili logoyu kendisi çizer; ayarlar uygulaması seçim kartlarında kullanır.
// Python: ada_logolar.py.
use windows::core::{ComInterface, Result};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

/// (anahtar, ayarlarda görünen ad)
pub const LOGOS: [(&str, &str); 6] = [
    ("win11", "Windows 11"),
    ("win10", "Windows 10"),
    ("win7", "Windows 7"),
    ("vista", "Windows Vista"),
    ("xp", "Windows XP"),
    ("ada", "Dinamik Ada"),
];
pub const DEFAULT: &str = "win11";
/// çubuktaki logo kutusu (DIP)
pub const BOX: f32 = 34.0;

const MS: [u32; 4] = [0xf35325, 0x81bc06, 0x05a6f0, 0xffba08]; // kırmızı, yeşil, mavi, sarı

fn hex(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: ((c >> 16) & 255) as f32 / 255.0, g: ((c >> 8) & 255) as f32 / 255.0, b: (c & 255) as f32 / 255.0, a }
}

/// Qt'nin lighter/darker'ı gibi: parlaklığı oranla değiştirir.
fn olcek(c: D2D1_COLOR_F, k: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: (c.r * k).min(1.0), g: (c.g * k).min(1.0), b: (c.b * k).min(1.0), a: c.a }
}

fn pt(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

struct Ciz {
    f: ID2D1Factory,
    rt: ID2D1RenderTarget,
}

impl Ciz {
    unsafe fn duz(&self, c: D2D1_COLOR_F) -> Result<ID2D1Brush> {
        Ok(self.rt.CreateSolidColorBrush(&c, None)?.cast()?)
    }

    unsafe fn dogrusal(&self, a: D2D_POINT_2F, b: D2D_POINT_2F, st: &[(f32, D2D1_COLOR_F)]) -> Result<ID2D1Brush> {
        let s: Vec<D2D1_GRADIENT_STOP> = st.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: *c }).collect();
        let coll = self.rt.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
        Ok(self.rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: a, endPoint: b }, None, &coll)?.cast()?)
    }

    unsafe fn yol(&self, p: &[D2D_POINT_2F]) -> Result<ID2D1PathGeometry> {
        let g = self.f.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(p[0], D2D1_FIGURE_BEGIN_FILLED);
        s.AddLines(&p[1..]);
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        Ok(g)
    }

    unsafe fn kutu(&self, x: f32, y: f32, w: f32, h: f32, r: f32, b: &ID2D1Brush) {
        let rr = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }, radiusX: r, radiusY: r };
        self.rt.FillRoundedRectangle(&rr, b);
    }

    unsafe fn elips(&self, cx: f32, cy: f32, rx: f32, ry: f32) -> D2D1_ELLIPSE {
        D2D1_ELLIPSE { point: pt(cx, cy), radiusX: rx, radiusY: ry }
    }
}

/// Düz 2x2 kare (Windows 11 ve ada): (x, y, kenar)
fn izgara(cx: f32, cy: f32, s: f32) -> [(f32, f32, f32); 4] {
    let gap = s * 0.06;
    let sq = (s - gap) / 2.0;
    let k = |i: f32, j: f32| (cx - s / 2.0 + i * (sq + gap), cy - s / 2.0 + j * (sq + gap), sq);
    [k(0.0, 0.0), k(1.0, 0.0), k(0.0, 1.0), k(1.0, 1.0)]
}

unsafe fn win11(c: &Ciz, cx: f32, cy: f32, size: f32) -> Result<()> {
    let s = size * 0.56;
    let g = c.dogrusal(pt(cx - s / 2.0, cy - s / 2.0), pt(cx + s / 2.0, cy + s / 2.0), &[(0.0, hex(0x3ccbff, 1.0)), (1.0, hex(0x0a72d9, 1.0))])?;
    for (x, y, q) in izgara(cx, cy, s) {
        c.kutu(x, y, q, q, s * 0.035, &g);
    }
    Ok(())
}

/// Perspektifli pencere: sol kenar kısa, sağ kenar uzun (beyaz).
unsafe fn win10(c: &Ciz, cx: f32, cy: f32, size: f32) -> Result<()> {
    let w = size * 0.56;
    let (hl, hr) = (size * 0.46, size * 0.60);
    let (x0, x1) = (cx - w / 2.0, cx + w / 2.0);
    let gap = size * 0.035;
    let xm = x0 + w * 0.45;
    let yuk = |x: f32| hl + (hr - hl) * (x - x0) / w;
    let top = |x: f32| cy - yuk(x) / 2.0;
    let bot = |x: f32| cy + yuk(x) / 2.0;
    let b = c.duz(hex(0xffffff, 1.0))?;
    let bolmeler: [(f32, f32, bool); 4] = [(x0, xm - gap / 2.0, true), (xm + gap / 2.0, x1, true), (x0, xm - gap / 2.0, false), (xm + gap / 2.0, x1, false)];
    for (a, e, ust) in bolmeler {
        let p = if ust {
            [pt(a, top(a)), pt(e, top(e)), pt(e, cy - gap / 2.0), pt(a, cy - gap / 2.0)]
        } else {
            [pt(a, cy + gap / 2.0), pt(e, cy + gap / 2.0), pt(e, bot(e)), pt(a, bot(a))]
        };
        c.rt.FillGeometry(&c.yol(&p)?, &b, None);
    }
    Ok(())
}

/// Dalgalanan dört renkli bayrak; bölmeler kıvrık kenarlı dörtgenler.
unsafe fn bayrak(c: &Ciz, cx: f32, cy: f32, w: f32, h: f32, wave: f32, gloss: bool, shadow: bool) -> Result<()> {
    let (gu, gv) = (0.07, 0.07);
    let p = |u: f32, v: f32| {
        let x = cx - w / 2.0 + u * w;
        let y = cy - h / 2.0 + v * h * (1.0 + 0.10 * u) - h * 0.05 * u + wave * h * (std::f32::consts::PI * (u * 1.15 - 0.15)).sin();
        pt(x, y)
    };
    let bolme = |u0: f32, u1: f32, v0: f32, v1: f32| {
        let n = 10;
        let mut v = vec![p(u0, v0)];
        for k in 1..=n {
            v.push(p(u0 + (u1 - u0) * k as f32 / n as f32, v0));
        }
        for k in 1..=n {
            v.push(p(u1, v0 + (v1 - v0) * k as f32 / n as f32));
        }
        for k in (0..n).rev() {
            v.push(p(u0 + (u1 - u0) * k as f32 / n as f32, v1));
        }
        for k in (0..n).rev() {
            v.push(p(u0, v0 + (v1 - v0) * k as f32 / n as f32));
        }
        v
    };
    let m = 0.5;
    let rects = [(0.0, m - gu / 2.0, 0.0, m - gv / 2.0), (m + gu / 2.0, 1.0, 0.0, m - gv / 2.0),
                 (0.0, m - gu / 2.0, m + gv / 2.0, 1.0), (m + gu / 2.0, 1.0, m + gv / 2.0, 1.0)];
    if shadow {
        let b = c.duz(hex(0, 70.0 / 255.0))?;
        for r in rects {
            let v: Vec<_> = bolme(r.0, r.1, r.2, r.3).into_iter().map(|q| pt(q.x + w * 0.03, q.y + h * 0.05)).collect();
            c.rt.FillGeometry(&c.yol(&v)?, &b, None);
        }
    }
    for (r, col) in rects.iter().zip(MS) {
        let v = bolme(r.0, r.1, r.2, r.3);
        let (mut l, mut t, mut rr, mut bb) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for q in &v {
            l = l.min(q.x);
            t = t.min(q.y);
            rr = rr.max(q.x);
            bb = bb.max(q.y);
        }
        let base = hex(col, 1.0);
        let (c0, c1) = if gloss { (olcek(base, 1.25), olcek(base, 1.0 / 1.08)) } else { (base, base) };
        let geo = c.yol(&v)?;
        let g = c.dogrusal(pt(l, t), pt(rr, bb), &[(0.0, c0), (1.0, c1)])?;
        c.rt.FillGeometry(&geo, &g, None);
        if gloss {
            // bölmenin üst yarısında ince parıltı
            let hg = c.dogrusal(pt(0.0, t), pt(0.0, bb), &[(0.0, hex(0xffffff, 110.0 / 255.0)), (0.5, hex(0xffffff, 0.0))])?;
            c.rt.FillGeometry(&geo, &hg, None);
        }
    }
    Ok(())
}

/// Parlak cam küre (Windows 7 ve Vista).
unsafe fn kure(c: &Ciz, cx: f32, cy: f32, r: f32, ust: u32, alt: u32, kenar: (u32, f32), isik: u32) -> Result<()> {
    let b = c.duz(hex(0, 120.0 / 255.0))?;
    c.rt.FillEllipse(&c.elips(cx, cy + r * 0.04, r * 1.02, r * 1.02), &b);
    let st = [(0.0, hex(isik, 1.0)), (0.45, hex(alt, 1.0)), (1.0, hex(ust, 1.0))];
    let s: Vec<D2D1_GRADIENT_STOP> = st.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: *c }).collect();
    let coll = c.rt.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
    let rg = c.rt.CreateRadialGradientBrush(
        &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: pt(cx, cy + r * 0.55), gradientOriginOffset: pt(0.0, 0.0), radiusX: r * 1.25, radiusY: r * 1.25 },
        None, &coll,
    )?;
    c.rt.FillEllipse(&c.elips(cx, cy, r, r), &rg);
    let k = c.duz(hex(kenar.0, kenar.1))?;
    c.rt.DrawEllipse(&c.elips(cx, cy, r * 0.97, r * 0.97), &k, (r * 0.06).max(0.8), None);
    Ok(())
}

unsafe fn kure_parilti(c: &Ciz, cx: f32, cy: f32, r: f32) -> Result<()> {
    let g = c.dogrusal(pt(0.0, cy - r), pt(0.0, cy), &[(0.0, hex(0xffffff, 150.0 / 255.0)), (1.0, hex(0xffffff, 12.0 / 255.0))])?;
    c.rt.FillEllipse(&c.elips(cx, cy - r * 0.94 + r * 0.49, r * 0.78, r * 0.49), &g);
    Ok(())
}

unsafe fn ciz(c: &Ciz, name: &str, cx: f32, cy: f32, size: f32) -> Result<()> {
    match name {
        "win10" => win10(c, cx, cy, size),
        "win7" | "vista" => {
            let r = size * 0.46;
            if name == "win7" {
                kure(c, cx, cy, r, 0x0e3f86, 0x2f7fd0, (0xa0d2ff, 150.0 / 255.0), 0x7fd0ff)?;
            } else {
                kure(c, cx, cy, r, 0x0d1014, 0x202a33, (0x8caabe, 140.0 / 255.0), 0x38b6ff)?;
            }
            bayrak(c, cx, cy + r * 0.03, r * 0.94, r * 0.86, 0.07, true, false)?;
            kure_parilti(c, cx, cy, r)
        }
        "xp" => bayrak(c, cx, cy, size * 0.66, size * 0.58, 0.08, true, true),
        "ada" => {
            let s = size * 0.52;
            let b = c.duz(hex(0x8fd3ff, 1.0))?;
            for (x, y, q) in izgara(cx, cy, s) {
                c.kutu(x, y, q, q, s * 0.09, &b);
            }
            Ok(())
        }
        _ => win11(c, cx, cy, size),
    }
}

/// px x px önceden çarpılmış BGRA (satırlar yukarıdan aşağı). COM başlatılmış olmalı.
pub fn ciz_px(name: &str, px: u32) -> Option<Vec<u8>> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let bmp = wic.CreateBitmap(px, px, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad).ok()?;
        let f: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok()?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0, dpiY: 96.0,
            ..Default::default()
        };
        let rt = f.CreateWicBitmapRenderTarget(&bmp, &props).ok()?;
        rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        rt.BeginDraw();
        rt.Clear(Some(&hex(0, 0.0)));
        rt.SetTransform(&Matrix3x2::identity());
        let c = Ciz { f, rt };
        let ok = ciz(&c, name, px as f32 / 2.0, px as f32 / 2.0, px as f32).is_ok();
        if c.rt.EndDraw(None, None).is_err() || !ok {
            return None;
        }
        let mut out = vec![0u8; (px * px * 4) as usize];
        bmp.CopyPixels(std::ptr::null(), px * 4, &mut out).ok()?;
        Some(out)
    }
}
