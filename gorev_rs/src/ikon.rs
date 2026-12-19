// Dinamik Ada v1.1
// Uygulama simgeleri: Windows kabuğundan (Store uygulamaları, kısayollar, exe'ler aynı yoldan),
// saydamlığıyla birlikte ham pikseller olarak.
use std::cell::RefCell;
use std::collections::HashMap;

use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::Foundation::SIZE;

#[derive(Clone)]
pub struct Ikon {
    pub w: u32,
    pub h: u32,
    pub bgra: std::rc::Rc<Vec<u8>>, // önceden çarpılmış (premultiplied) BGRA, satırlar yukarıdan aşağı
}

thread_local! {
    static CACHE: RefCell<HashMap<(String, i32), Option<Ikon>>> = RefCell::new(HashMap::new());
    static DIR: RefCell<Option<std::path::PathBuf>> = RefCell::new(None);
}

/// Simgeler diskte de saklanır (simge_onbellek/rs_*.bin): açılışta Windows kabuğu henüz
/// hazırlanırken simge çıkarmak saniyeler sürüyor, diskten okumak milisaniye.
pub fn init(dir: &std::path::Path) {
    let d = dir.join("simge_onbellek");
    let _ = std::fs::create_dir_all(&d);
    DIR.with(|x| *x.borrow_mut() = Some(d));
}

fn disk_path(path: &str, px: i32) -> Option<std::path::PathBuf> {
    // FNV-1a: sürümden sürüme değişmeyen basit bir özet
    let mut h: u64 = 0xcbf29ce484222325;
    for b in format!("{}|{}", path.to_lowercase(), px).bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    DIR.with(|x| x.borrow().as_ref().map(|d| d.join(format!("rs_{h:016x}.bin"))))
}

/// Ham görüntü dosyası: [genişlik u32][yükseklik u32][önceden çarpılmış BGRA].
pub fn read_raw(p: &std::path::Path) -> Option<Ikon> {
    let b = std::fs::read(p).ok()?;
    parse_raw(&b)
}

fn read_disk(path: &str, px: i32) -> Option<Ikon> {
    let b = std::fs::read(disk_path(path, px)?).ok()?;
    parse_raw(&b)
}

fn parse_raw(b: &[u8]) -> Option<Ikon> {
    if b.len() < 8 {
        return None;
    }
    let w = u32::from_le_bytes(b[0..4].try_into().ok()?);
    let h = u32::from_le_bytes(b[4..8].try_into().ok()?);
    if w == 0 || h == 0 || w > 512 || h > 512 || b.len() != 8 + (w * h * 4) as usize {
        return None;
    }
    Some(Ikon { w, h, bgra: std::rc::Rc::new(b[8..].to_vec()) })
}

fn write_disk(path: &str, px: i32, ik: &Ikon) {
    if let Some(p) = disk_path(path, px) {
        let mut b = Vec::with_capacity(8 + ik.bgra.len());
        b.extend_from_slice(&ik.w.to_le_bytes());
        b.extend_from_slice(&ik.h.to_le_bytes());
        b.extend_from_slice(&ik.bgra);
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, b).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

/// slow=false: yalnızca bellek ve disk (ilk çizim beklemesin); bulunamazsa None ve
/// `pending` true olur. slow=true: gerekirse Windows'tan çıkar ve diske yaz.
pub fn get(path: &str, px: i32, slow: bool, pending: &mut bool) -> Option<Ikon> {
    let key = (path.to_lowercase(), px);
    if let Some(v) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return v;
    }
    if let Some(v) = read_disk(path, px) {
        CACHE.with(|c| c.borrow_mut().insert(key, Some(v.clone())));
        return Some(v);
    }
    if !slow {
        *pending = true;
        return None;
    }
    let v = load(path, px);
    if let Some(ik) = &v {
        write_disk(path, px, ik);
    }
    CACHE.with(|c| c.borrow_mut().insert(key, v.clone()));
    v
}

fn load(path: &str, px: i32) -> Option<Ikon> {
    unsafe {
        let wpath = crate::wide(path);
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(wpath.as_ptr()), None).ok()?;
        // büyük al, sonra alan ortalamasıyla tam ekran boyutuna indir: keskin ve pürüzsüz
        let big = (px * 3).max(96);
        let hbm = f.GetImage(SIZE { cx: big, cy: big }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let r = read_bits(hbm);
        let _ = DeleteObject(hbm);
        r.map(|ik| resample(&ik, px as u32))
    }
}

/// Alan ortalamalı (kutu) küçültme. Kaynak önceden çarpılmış alfalı: kanallar düz ortalanır.
pub fn resample(ik: &Ikon, size: u32) -> Ikon {
    if ik.w == size && ik.h == size {
        return ik.clone();
    }
    let (sw, sh) = (ik.w as f32, ik.h as f32);
    let side = sw.min(sh); // kare değilse ortala
    let (ox, oy) = ((sw - side) / 2.0, (sh - side) / 2.0);
    let k = side / size as f32;
    let src = &ik.bgra;
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        let y0 = oy + y as f32 * k;
        let y1 = y0 + k;
        for x in 0..size {
            let x0 = ox + x as f32 * k;
            let x1 = x0 + k;
            let mut acc = [0f32; 4];
            let mut wsum = 0f32;
            let mut yy = y0.floor() as i32;
            while (yy as f32) < y1 {
                let wy = ((yy + 1) as f32).min(y1) - (yy as f32).max(y0);
                if wy > 0.0 && yy >= 0 && (yy as u32) < ik.h {
                    let mut xx = x0.floor() as i32;
                    while (xx as f32) < x1 {
                        let wx = ((xx + 1) as f32).min(x1) - (xx as f32).max(x0);
                        if wx > 0.0 && xx >= 0 && (xx as u32) < ik.w {
                            let i = ((yy as u32 * ik.w + xx as u32) * 4) as usize;
                            let wgt = wx * wy;
                            for c in 0..4 {
                                acc[c] += src[i + c] as f32 * wgt;
                            }
                            wsum += wgt;
                        }
                        xx += 1;
                    }
                }
                yy += 1;
            }
            let o = ((y * size + x) * 4) as usize;
            if wsum > 0.0 {
                for c in 0..4 {
                    out[o + c] = (acc[c] / wsum).round().min(255.0) as u8;
                }
            }
        }
    }
    Ikon { w: size, h: size, bgra: std::rc::Rc::new(out) }
}

unsafe fn read_bits(hbm: HBITMAP) -> Option<Ikon> {
    let mut bm = BITMAP::default();
    if GetObjectW(hbm, std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) == 0 {
        return None;
    }
    let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
    let mut bmi = BITMAPINFO::default();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h; // yukarıdan aşağı
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB.0;
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let dc = GetDC(None);
    let n = GetDIBits(dc, hbm, 0, h as u32, Some(buf.as_mut_ptr() as *mut _), &mut bmi, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if n == 0 {
        return None;
    }
    // Alfa yoksa (eski tarz simge) tamamen opak say.
    if !buf.chunks(4).any(|p| p[3] != 0) {
        for p in buf.chunks_mut(4) {
            p[3] = 255;
        }
    }
    Some(Ikon { w: w as u32, h: h as u32, bgra: std::rc::Rc::new(buf) })
}
