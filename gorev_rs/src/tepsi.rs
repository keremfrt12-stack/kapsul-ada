// Dinamik Ada v1.1
// "Gizli simgeler" paneli (Python: gorev_cubugu.toggle_tray_overflow / place_overflow).
// Windows 11 başka uygulamaların tepsi simgelerini okumaya izin vermiyor; ama kendi çubuğu
// gizliyken bile "Gizli simgeleri göster" düğmesine UI Automation ile basılabiliyor.
use windows::core::{w, BSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn overflow_window() -> HWND {
    unsafe { FindWindowW(w!("TopLevelWindowForOverflowXamlIsland"), None) }
}

pub fn overflow_visible() -> bool {
    let h = overflow_window();
    h.0 != 0 && unsafe { IsWindowVisible(h).as_bool() }
}

/// Paneli aç/kapat. Açıldıysa true (yerleştirme için).
pub fn toggle() -> bool {
    let was = overflow_visible();
    unsafe {
        let Ok(uia) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else {
            return false;
        };
        let tray = FindWindowW(w!("Shell_TrayWnd"), None);
        if tray.0 == 0 {
            return false;
        }
        // Düğmeler görev çubuğunun içindeki XAML köprüsünde; çubuk gizliyken ana pencereden
        // aşağı inilemiyor, köprüden başlamak gerekiyor (Python sürümü de böyle).
        let bridge = FindWindowExW(tray, None, w!("Windows.UI.Composition.DesktopWindowContentBridge"), None);
        let root_h = if bridge.0 != 0 { bridge } else { tray };
        let Ok(root) = uia.ElementFromHandle(root_h) else { return false };
        let Ok(cond) = uia.CreateTrueCondition() else { return false };
        let Ok(all) = root.FindAll(TreeScope_Descendants, &cond) else { return false };
        let n = all.Length().unwrap_or(0);
        for i in 0..n {
            let Ok(e) = all.GetElement(i) else { continue };
            let id: BSTR = e.CurrentAutomationId().unwrap_or_default();
            if id.to_string() != "SystemTrayIcon" {
                continue;
            }
            let cls: BSTR = e.CurrentClassName().unwrap_or_default();
            if !cls.to_string().contains("NormalButton") {
                continue;
            }
            if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                let _ = p.Invoke();
                return !was;
            }
        }
    }
    false
}

/// Paneli (cx: düğmenin ortası, bottom: alt kenarı nereye gelsin) konumuna taşı; panel yoksa false.
pub fn place_overflow(cx: i32, bottom: i32) -> bool {
    let h = overflow_window();
    if h.0 == 0 || !unsafe { IsWindowVisible(h).as_bool() } {
        return false;
    }
    let mut r = RECT::default();
    unsafe {
        if GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        let (w, ht) = (r.right - r.left, r.bottom - r.top);
        let x = (cx - w / 2).max(4).min(GetSystemMetrics(SM_CXSCREEN) - w - 4);
        let _ = SetWindowPos(h, None, x, bottom - ht, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = SetForegroundWindow(h); // dışarı tıklayınca Windows kendisi kapatsın
    }
    true
}
