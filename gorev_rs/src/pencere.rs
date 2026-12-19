// Dinamik Ada v1.1
// Açık pencereler ve uygulama eşleştirme (Python: gorev_cubugu.list_windows, ada_tema.app_key).
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

use windows::core::{ComInterface, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const APPS_PREFIX: &str = "shell:appsfolder\\";
const APPS_PREFIX_RAW: &str = "shell:AppsFolder\\";
const SKIP_EXE: [&str; 6] = [
    "textinputhost.exe", "shellexperiencehost.exe", "searchhost.exe",
    "startmenuexperiencehost.exe", "lockapp.exe", "systemsettingsbroker.exe",
];

pub struct Pencere {
    pub hwnd: HWND,
    pub exe: String,
    pub title: String,
}

thread_local! {
    static EXE_CACHE: RefCell<HashMap<u32, String>> = RefCell::new(HashMap::new());
    static KEY_CACHE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

/// Python'un kaydettiği kısayol -> anahtar önbelleğini yükle (kısayol çözmek açılışta yavaş).
pub fn load_key_cache(dir: &Path) {
    if let Ok(s) = std::fs::read_to_string(dir.join("simge_onbellek").join("anahtarlar.json")) {
        if let Ok(serde_json::Value::Object(m)) = serde_json::from_str::<serde_json::Value>(s.trim_start_matches('\u{feff}')) {
            KEY_CACHE.with(|c| {
                let mut c = c.borrow_mut();
                for (k, v) in m {
                    if let Some(v) = v.as_str() {
                        c.insert(k, v.to_string());
                    }
                }
            });
        }
    }
}

fn pid_exe(pid: u32) -> String {
    if let Some(e) = EXE_CACHE.with(|c| c.borrow().get(&pid).cloned()) {
        return e;
    }
    let mut exe = String::new();
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 1024];
            let mut n = buf.len() as u32;
            if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok() {
                exe = String::from_utf16_lossy(&buf[..n as usize]);
            }
            let _ = CloseHandle(h);
        }
    }
    EXE_CACHE.with(|c| c.borrow_mut().insert(pid, exe.clone()));
    exe
}

pub fn window_pid(h: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

pub fn title_of(h: HWND) -> String {
    title(h)
}

fn title(h: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn class_name(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn cloaked(h: HWND) -> bool {
    let mut v = 0i32;
    unsafe {
        DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as *mut _, 4).is_ok() && v != 0
    }
}

pub fn list(own: HWND) -> Vec<Pencere> {
    let mut out: Vec<Pencere> = Vec::new();
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        let (out, own) = &mut *(lp.0 as *mut (&mut Vec<Pencere>, HWND));
        if h == *own || !IsWindowVisible(h).as_bool() {
            return TRUE;
        }
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let app = ex & WS_EX_APPWINDOW.0 != 0;
        if ex & WS_EX_TOOLWINDOW.0 != 0 && !app {
            return TRUE;
        }
        if GetWindow(h, GW_OWNER).0 != 0 && !app {
            return TRUE;
        }
        let t = title(h);
        if t.is_empty() || cloaked(h) {
            return TRUE;
        }
        let exe = pid_exe(window_pid(h));
        let base = Path::new(&exe).file_name().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        if SKIP_EXE.contains(&base.as_str()) {
            return TRUE;
        }
        out.push(Pencere { hwnd: h, exe, title: t });
        TRUE
    }
    let mut ctx: (&mut Vec<Pencere>, HWND) = (&mut out, own);
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    out
}

fn package_family(path: &str) -> Option<String> {
    let low = path.to_lowercase().replace('/', "\\");
    let i = low.find("\\windowsapps\\")?;
    let folder = low[i + 13..].split('\\').next()?.to_string();
    let parts: Vec<&str> = folder.split('_').collect();
    if parts.len() < 2 {
        return None;
    }
    Some(format!("{}_{}", parts[0], parts[parts.len() - 1]))
}

fn lnk_target(path: &str) -> Option<String> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let pf: IPersistFile = link.cast().ok()?;
        let w = crate::wide(path);
        pf.Load(PCWSTR(w.as_ptr()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
        let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
        let t = String::from_utf16_lossy(&buf[..n]);
        if !t.is_empty() && Path::new(&t).exists() {
            Some(t)
        } else {
            None
        }
    }
}

/// Aynı uygulamanın sabiti ile çalışan penceresini eşleştiren anahtar.
pub fn app_key(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    if let Some(k) = KEY_CACHE.with(|c| c.borrow().get(path).cloned()) {
        return k;
    }
    let low = path.to_lowercase();
    let key = if let Some(rest) = low.strip_prefix(APPS_PREFIX) {
        format!("pkg:{}", rest.split('!').next().unwrap_or(""))
    } else {
        let mut p = path.to_string();
        if low.ends_with(".lnk") {
            if let Some(t) = lnk_target(path) {
                p = t;
            } else {
                let base = Path::new(&low).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if base == "file explorer.lnk" || base == "dosya gezgini.lnk" {
                    p = format!("{}\\explorer.exe", std::env::var("WINDIR").unwrap_or("C:\\Windows".into()));
                }
            }
        }
        match package_family(&p) {
            Some(f) => format!("pkg:{f}"),
            None => p.to_lowercase(),
        }
    };
    KEY_CACHE.with(|c| c.borrow_mut().insert(path.to_string(), key.clone()));
    key
}

pub fn bring_front(h: HWND) {
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        keybd_event(VK_MENU.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        let _ = SetForegroundWindow(h);
    }
}

pub fn minimize(h: HWND) {
    unsafe {
        let _ = ShowWindow(h, SW_MINIMIZE);
    }
}

pub fn close(h: HWND) {
    unsafe {
        let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

/// Store (UWP) penceresi ApplicationFrameHost'a aittir: içindeki asıl uygulamanın exe'sini bul.
fn uwp_child_exe(h: HWND) -> Option<String> {
    let frame_pid = window_pid(h);
    let mut found: (u32, String) = (frame_pid, String::new());
    unsafe extern "system" fn cb(c: HWND, lp: LPARAM) -> BOOL {
        let f = &mut *(lp.0 as *mut (u32, String));
        let pid = window_pid(c);
        if pid != f.0 {
            f.1 = pid_exe(pid);
            return FALSE;
        }
        TRUE
    }
    unsafe {
        let _ = EnumChildWindows(h, Some(cb), LPARAM(&mut found as *mut _ as isize));
    }
    if found.1.is_empty() { None } else { Some(found.1) }
}

/// Pencerenin uygulama kimliği (AppUserModelID). Windows görev çubuğu da gruplamayı buna göre yapar.
fn window_aumid(h: HWND) -> Option<String> {
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let v = store.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let p = PropVariantToStringAlloc(&v).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.filter(|x| !x.is_empty())
    }
}

/// Paketli (Store) bir sürecin uygulama kimliği.
fn process_aumid(pid: u32) -> Option<String> {
    use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let hp = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut len = 512u32;
        let mut buf = vec![0u16; len as usize];
        let r = GetApplicationUserModelId(hp, &mut len, windows::core::PWSTR(buf.as_mut_ptr()));
        let _ = windows::Win32::Foundation::CloseHandle(hp);
        if r.is_err() {
            return None;
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
        let s = String::from_utf16_lossy(&buf[..n]);
        if s.is_empty() { None } else { Some(s) }
    }
}

/// "PaketAilesi!Uygulama" biçimindeki kimlikten anahtar ve simge yolu.
fn packaged_key(aumid: &str) -> Option<(String, String)> {
    let (fam, _) = aumid.split_once('!')?;
    if !fam.contains('_') {
        return None; // paketli değil (ör. tarayıcıların kendi koydukları kimlikler)
    }
    Some((format!("pkg:{}", fam.to_lowercase()), format!("{APPS_PREFIX_RAW}{aumid}")))
}

pub fn debug_keys(own: HWND) -> Vec<String> {
    list(own)
        .iter()
        .map(|w| {
            let (k, p) = window_key(w);
            format!("{} | exe={} | aumid_w={:?} | aumid_p={:?} | anahtar={} | yol={}", title(w.hwnd), w.exe,
                    window_aumid(w.hwnd), process_aumid(window_pid(w.hwnd)), k, p)
        })
        .collect()
}

/// Pencerenin grup anahtarı ve simge yolu.
pub fn window_key(w: &Pencere) -> (String, String) {
    // Store uygulamaları (Ayarlar, Copilot, WhatsApp…): sabitle aynı paket anahtarını üret
    let pid = window_pid(w.hwnd);
    let mut aumid = window_aumid(w.hwnd).filter(|a| a.contains('!'));
    if aumid.is_none() {
        aumid = process_aumid(pid);
    }
    if aumid.is_none() && w.exe.to_lowercase().ends_with("applicationframehost.exe") {
        // çerçevenin içindeki asıl uygulama sürecinin kimliği
        let frame_pid = pid;
        let mut found: (u32, u32) = (frame_pid, 0);
        unsafe extern "system" fn cb(c: HWND, lp: LPARAM) -> BOOL {
            let f = &mut *(lp.0 as *mut (u32, u32));
            let p = window_pid(c);
            if p != f.0 {
                f.1 = p;
                return FALSE;
            }
            TRUE
        }
        unsafe {
            let _ = EnumChildWindows(w.hwnd, Some(cb), LPARAM(&mut found as *mut _ as isize));
        }
        if found.1 != 0 {
            aumid = process_aumid(found.1);
        }
    }
    if let Some(k) = aumid.as_deref().and_then(packaged_key) {
        return k;
    }
    if w.exe.to_lowercase().ends_with("applicationframehost.exe") {
        if let Some(exe) = uwp_child_exe(w.hwnd) {
            return (app_key(&exe), exe);
        }
        return (format!("hwnd:{}", w.hwnd.0), w.exe.clone());
    }
    if w.exe.is_empty() {
        return (format!("hwnd:{}", w.hwnd.0), String::new());
    }
    (app_key(&w.exe), w.exe.clone())
}

/// Öndeki pencere tüm ekranı kaplıyorsa (oyun, tam ekran video) true (Python: foreground_is_fullscreen).
pub fn foreground_is_fullscreen(own: HWND) -> bool {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let h = GetForegroundWindow();
        if h.0 == 0 || h == own {
            return false;
        }
        let c = class_name(h);
        if ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&c.as_str()) {
            return false;
        }
        // Windows'un kendi tam ekran bilgisi: tam ekran uygulama, D3D tam ekran ya da sunum modu
        if let Ok(q) = windows::Win32::UI::Shell::SHQueryUserNotificationState() {
            if matches!(q.0, 2 | 3 | 4) {
                return true;
            }
        }
        let zoomed = IsZoomed(h).as_bool();
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
            return false;
        }
        let m = mi.rcMonitor;
        if !(r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom) {
            return false;
        }
        let exact = r == m;
        let caption = GetWindowLongW(h, GWL_STYLE) as u32 & 0x00C0_0000 != 0;
        if zoomed {
            // büyütülmüş pencere ekran kenarından taşar (Copilot gibi başlıksızlar dahil); büyütülmüşken
            // tam ekrana geçen video ise ekranı birebir kaplar ve başlığı yoktur
            return exact && !caption;
        }
        exact || !caption
    }
}

const SHELL_EXE: [&str; 5] = [
    "startmenuexperiencehost.exe", "searchhost.exe", "shellexperiencehost.exe", "searchapp.exe", "dinamikada.exe",
];

/// Önde büyütülmüş ya da tam ekran bir uygulama var mı (Python: Taskbar.app_in_front).
pub fn app_in_front(own: HWND) -> bool {
    unsafe {
        let h = GetForegroundWindow();
        if h.0 == 0 || h == own {
            return false;
        }
        if ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&class_name(h).as_str()) {
            return false;
        }
        let pid = window_pid(h);
        if pid == std::process::id() {
            return false;
        }
        let exe = pid_exe(pid);
        let base = Path::new(&exe).file_name().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        if SHELL_EXE.contains(&base.as_str()) {
            return false;
        }
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return false;
        }
        if IsZoomed(h).as_bool() {
            return true;
        }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        r.left <= 0 && r.top <= 0 && r.right >= GetSystemMetrics(SM_CXSCREEN) && r.bottom >= GetSystemMetrics(SM_CYSCREEN)
    }
}
