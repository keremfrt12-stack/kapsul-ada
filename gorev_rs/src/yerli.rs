// Dinamik Ada v1.1
// Windows'un kendi görev çubuğu: gizle / geri getir (Python: gorev_cubugu.set_native_hidden).
// Asıl "otomatik gizle" ayarı ada_ayar.json'da native_tb_state olarak saklanır; uygulama çökse
// bile bir sonraki kapanışta kullanıcının asıl ayarı geri yüklenir.
use std::path::Path;

use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn bars() -> Vec<HWND> {
    let mut v = Vec::new();
    unsafe {
        let h = FindWindowW(w!("Shell_TrayWnd"), None);
        if h.0 != 0 {
            v.push(h);
        }
        let mut s = FindWindowExW(None, None, w!("Shell_SecondaryTrayWnd"), None);
        while s.0 != 0 {
            v.push(s);
            s = FindWindowExW(None, s, w!("Shell_SecondaryTrayWnd"), None);
        }
    }
    v
}

fn appbar_state(new: Option<u32>) -> u32 {
    unsafe {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: FindWindowW(w!("Shell_TrayWnd"), None),
            ..Default::default()
        };
        match new {
            None => SHAppBarMessage(ABM_GETSTATE, &mut abd) as u32,
            Some(n) => {
                abd.lParam = LPARAM(n as isize);
                SHAppBarMessage(ABM_SETSTATE, &mut abd);
                n
            }
        }
    }
}

pub fn set_hidden(dir: &Path, hide: bool) {
    let prefs = dir.join("ada_ayar.json");
    if hide {
        let orig = crate::veri::get_i64(&prefs, "native_tb_state").map(|v| v as u32).unwrap_or_else(|| {
            let o = appbar_state(None);
            crate::veri::update(&prefs, "native_tb_state", serde_json::json!(o));
            o
        });
        if appbar_state(None) & 1 == 0 {
            appbar_state(Some(orig | 1)); // ABS_AUTOHIDE
        }
        enforce();
    } else {
        if let Some(o) = crate::veri::get_i64(&prefs, "native_tb_state") {
            appbar_state(Some(o as u32));
        }
        crate::veri::update(&prefs, "native_tb_state", serde_json::Value::Null);
        for h in bars() {
            unsafe {
                let _ = ShowWindow(h, SW_SHOW);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        for h in bars() {
            unsafe {
                let _ = ShowWindow(h, SW_SHOW);
            }
        }
    }
}

/// Fare alta gelince Windows kendi çubuğunu yeniden gösterir: hemen tekrar gizle.
pub fn enforce() {
    for h in bars() {
        unsafe {
            if IsWindowVisible(h).as_bool() {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
    }
}
