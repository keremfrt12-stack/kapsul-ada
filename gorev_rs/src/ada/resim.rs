// Dinamik Ada v2.1
// Görüntü yardımcıları (WIC): kapak çözme, kare kırpma, ölçekleme, baskın renk, yuvarlak köşe maskesi.
use windows::core::Result;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;

/// Premultiplied BGRA görüntü.
#[derive(Clone)]
pub struct Goruntu {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

fn fabrika() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

/// Baytlardan (PNG/JPEG/…) çözer, ortadan kare kırpar ve size x size pikselde verir.
/// pbgra: true -> premultiplied (çizim için), false -> düz BGRA (renk hesabı için).
pub fn kare(data: &[u8], size: u32, pbgra: bool) -> Result<Goruntu> {
    unsafe {
        let f = fabrika()?;
        let st = f.CreateStream()?;
        st.InitializeFromMemory(data)?;
        let dec = f.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = dec.GetFrame(0)?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h)?;
        let m = w.min(h).max(1);
        let clip = f.CreateBitmapClipper()?;
        let rc = WICRect { X: ((w - m) / 2) as i32, Y: ((h - m) / 2) as i32, Width: m as i32, Height: m as i32 };
        clip.Initialize(&frame, &rc)?;
        let sc = f.CreateBitmapScaler()?;
        sc.Initialize(&clip, size, size, WICBitmapInterpolationModeHighQualityCubic)?;
        let conv = f.CreateFormatConverter()?;
        let fmt = if pbgra { GUID_WICPixelFormat32bppPBGRA } else { GUID_WICPixelFormat32bppBGRA };
        conv.Initialize(&sc, &fmt, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut px = vec![0u8; (size * size * 4) as usize];
        conv.CopyPixels(std::ptr::null(), size * 4, &mut px)?;
        Ok(Goruntu { w: size, h: size, px })
    }
}

/// Köşeleri yuvarlatır (radius piksel; None: daire). Kenarlar yumuşak.
pub fn yuvarla(g: &mut Goruntu, radius: Option<f32>) {
    let (w, h) = (g.w as f32, g.h as f32);
    let r = radius.unwrap_or(w.min(h) / 2.0).min(w.min(h) / 2.0).max(0.0);
    for y in 0..g.h {
        for x in 0..g.w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            // en yakın köşe merkezine uzaklık
            let cx = px.clamp(r, w - r);
            let cy = py.clamp(r, h - r);
            let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let cov = (r - d + 0.5).clamp(0.0, 1.0);
            if cov < 1.0 {
                let i = ((y * g.w + x) * 4) as usize;
                for k in 0..4 {
                    g.px[i + k] = (g.px[i + k] as f32 * cov).round() as u8;
                }
            }
        }
    }
}

fn rgb_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    // h: 0..360 (gri: -1), s ve v: 0..255 (Qt getHsv gibi)
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let s = if mx > 0.0 { d / mx * 255.0 } else { 0.0 };
    if d == 0.0 {
        return (-1.0, s, mx);
    }
    let h = if mx == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    ((h + 360.0) % 360.0, s, mx)
}

fn hsv_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let (s, v) = (s / 255.0, v / 255.0);
    if h < 0.0 || s <= 0.0 {
        let c = (v * 255.0).round() as u8;
        return (c, c, c);
    }
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (((r + m) * 255.0).round() as u8, ((g + m) * 255.0).round() as u8, ((b + m) * 255.0).round() as u8)
}

/// Kapaktan baskın, canlı bir renk (gri/siyah/beyaz elenir); yazı okunsun diye parlaklık sınırlanır.
/// Python: island_qt.dominant_color
pub fn baskin_renk(data: &[u8]) -> Option<(u8, u8, u8)> {
    let g = kare(data, 40, false).ok()?;
    let mut kova: std::collections::HashMap<(u8, u8, u8), (f32, u32, u32, u32, u32)> = Default::default();
    for p in g.px.chunks_exact(4) {
        let (b, gg, r) = (p[0], p[1], p[2]);
        let (_, sat, v) = rgb_hsv(r as f32, gg as f32, b as f32);
        if v < 40.0 {
            continue;
        }
        let mut wgt = sat / 255.0 + 0.1;
        if v > 235.0 && sat < 40.0 {
            wgt *= 0.2;
        }
        let e = kova.entry((r >> 4, gg >> 4, b >> 4)).or_default();
        e.0 += wgt;
        e.1 += r as u32;
        e.2 += gg as u32;
        e.3 += b as u32;
        e.4 += 1;
    }
    let b = kova.values().max_by(|a, b| a.0.partial_cmp(&b.0).unwrap())?;
    let (r, gg, bb) = ((b.1 / b.4) as f32, (b.2 / b.4) as f32, (b.3 / b.4) as f32);
    let (h, mut sat, v) = rgb_hsv(r, gg, bb);
    let v = v.clamp(80.0, 180.0);
    if h < 0.0 {
        return Some(hsv_rgb(-1.0, 0.0, v));
    }
    if sat > 30.0 {
        sat = sat.max(90.0);
    }
    Some(hsv_rgb(h, sat.min(255.0), v))
}

/// Albüm renginden koyu camın üstünde okunacak açık ton (ada_tema.lighten_for_text). None: buz mavisi.
pub fn yazi_tonu(r: f32, g: f32, b: f32) -> Option<(f32, f32, f32)> {
    let (r, g, b) = (r / 255.0, g / 255.0, b / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let l = (mx + mn) / 2.0;
    let d = mx - mn;
    if d == 0.0 {
        return None;
    }
    let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
    if s < 0.28 {
        return None; // grimsi kapak
    }
    let sektor = if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    let h = sektor / 6.0;
    let (s, l) = (s.min(0.85), l.max(0.72));
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |t: f32| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    Some((f(h + 1.0 / 3.0) * 255.0, f(h) * 255.0, f(h - 1.0 / 3.0) * 255.0))
}

/// Uygulama logosu: gri yuvarlak kare zeminin ortasında, kenar boşluğuyla (Python: logo_tile).
pub fn logo_karo(data: &[u8], px: u32, inner_ratio: f32) -> Result<Goruntu> {
    let inner = ((px as f32 * inner_ratio) as u32).max(1);
    let (lw, lh, lpx) = unsafe {
        let f = fabrika()?;
        let st = f.CreateStream()?;
        st.InitializeFromMemory(data)?;
        let dec = f.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = dec.GetFrame(0)?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h)?;
        let k = inner as f32 / w.max(h).max(1) as f32;
        let (sw, sh) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
        let sc = f.CreateBitmapScaler()?;
        sc.Initialize(&frame, sw, sh, WICBitmapInterpolationModeHighQualityCubic)?;
        let conv = f.CreateFormatConverter()?;
        conv.Initialize(&sc, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut buf = vec![0u8; (sw * sh * 4) as usize];
        conv.CopyPixels(std::ptr::null(), sw * 4, &mut buf)?;
        (sw, sh, buf)
    };
    // zemin: (58, 58, 62) yuvarlak kare
    let mut g = Goruntu { w: px, h: px, px: [62u8, 58, 58, 255].repeat((px * px) as usize) };
    yuvarla(&mut g, Some(px as f32 * 0.24));
    let (ox, oy) = ((px - lw) / 2, (px - lh) / 2);
    for y in 0..lh {
        for x in 0..lw {
            let s = ((y * lw + x) * 4) as usize;
            let d = (((y + oy) * px + x + ox) * 4) as usize;
            let a = lpx[s + 3] as u32;
            for k in 0..4 {
                g.px[d + k] = (lpx[s + k] as u32 + g.px[d + k] as u32 * (255 - a) / 255) as u8;
            }
        }
    }
    Ok(g)
}

/// Görüntüyü oranını koruyarak h piksel yüksekliğe ölçekler (önceden çarpılmış BGRA).
pub fn olcekli(data: &[u8], h: u32) -> Result<Goruntu> {
    unsafe {
        let f = fabrika()?;
        let st = f.CreateStream()?;
        st.InitializeFromMemory(data)?;
        let dec = f.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = dec.GetFrame(0)?;
        let (mut sw, mut sh) = (0u32, 0u32);
        frame.GetSize(&mut sw, &mut sh)?;
        let h = h.max(1);
        let w = ((sw as f32 * h as f32 / sh.max(1) as f32).round() as u32).max(1);
        let sc = f.CreateBitmapScaler()?;
        sc.Initialize(&frame, w, h, WICBitmapInterpolationModeHighQualityCubic)?;
        let conv = f.CreateFormatConverter()?;
        conv.Initialize(&sc, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut px = vec![0u8; (w * h * 4) as usize];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        Ok(Goruntu { w, h, px })
    }
}
