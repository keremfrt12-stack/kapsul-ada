// Dinamik Ada v2.1
// Pano geçmişi için metin okuma / yazma (Win32 pano). Parola yöneticilerinin "izleme" dediği
// gizli kopyalar kaydedilmez. Python: island_qt.on_clipboard / copy_clip.
use windows::core::w;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;

const CF_UNICODETEXT: u32 = 13;

/// Panodaki metin (gizli kopyaysa ya da metin yoksa None).
pub fn oku(hwnd: HWND) -> Option<String> {
    unsafe {
        let gizli = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        if gizli != 0 && IsClipboardFormatAvailable(gizli).is_ok() {
            return None;
        }
        IsClipboardFormatAvailable(CF_UNICODETEXT).ok()?;
        OpenClipboard(hwnd).ok()?;
        let r = (|| {
            let h = GetClipboardData(CF_UNICODETEXT).ok()?;
            let g = HGLOBAL(h.0 as _);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            let _ = GlobalUnlock(g);
            Some(s)
        })();
        let _ = CloseClipboard();
        r
    }
}

pub fn yaz(hwnd: HWND, s: &str) {
    let u: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(hwnd).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, u.len() * 2) {
            let p = GlobalLock(g) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(u.as_ptr(), p, u.len());
                let _ = GlobalUnlock(g);
                if SetClipboardData(CF_UNICODETEXT, HANDLE(g.0 as _)).is_err() {
                    let _ = GlobalFree(g);
                }
            }
        }
        let _ = CloseClipboard();
    }
}
