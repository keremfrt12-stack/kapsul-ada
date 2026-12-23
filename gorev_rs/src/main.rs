// Dinamik Ada v2.1
// Uygulamanın tamamı bu program: görev çubuğu (ana iş parçacığı), ada ve masaüstü saati (kendi
// iş parçacıklarında); --ayarlar ve --karsilama kipleri ayrı süreçte açılır. Python yok.
#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]

mod ada;
mod ayarlar;
mod logolar;
mod masaustu;
mod kurulum;
mod cizim;
mod hizli;
mod kablosuz;
mod ikon;
mod ipucu;
mod pencere;
mod sistem;
mod tepsi;
mod veri;
mod yerli;

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Instant;

use windows::core::{w, PCSTR, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const BAR_H: f32 = 52.0;
pub const MARGIN: f32 = 10.0;
pub const WIN_H: f32 = BAR_H + MARGIN + 4.0;
pub const PAD: f32 = 8.0;
pub const PITCH: f32 = 46.0;
pub const ICON: f32 = 28.0;
pub const RADIUS: f32 = 16.0;
pub const BAT_W: f32 = 58.0;

const CUBUK_MUTEX: PCWSTR = w!("Local\\DinamikAda.Cubuk");
/// Görev çubuğu bu süreçte açık mı (açılıyor ya da çalışıyor)
static CUBUK_ACIK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Uygulama kapanıyor (çubuk kapanınca süreç de bitsin)
static CIKIS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const WM_REFRESH: u32 = WM_APP + 1;
const WM_ICONS: u32 = WM_APP + 2;
/// adanın bildirdiği şarkı kuyrukta (WM_COPYDATA çubuk meşgulken gelebilir)
const WM_MEDIA: u32 = WM_APP + 3;
const T_TICK: usize = 1;
const T_TRAY: usize = 3;
const T_EDGE: usize = 4;
const T_ANIM: usize = 5;
const T_TIP: usize = 6;

const SLIDE_MS: f32 = 180.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Start,
    App(usize),
    Tray,
    Net,
    Vol,
    Bat,
    Clock,
    MediaArt,
    PlayPause,
}

pub struct Medya {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub art: Option<ikon::Ikon>,
    pub art_ver: i64,
}

pub struct Uyg {
    pub key: String,
    pub pinned: bool,
    pub path: String,
    pub wins: Vec<HWND>,
}

pub struct Durum {
    /// başka uygulamaya yönlendiren sabitler için öğrenilen eşleşmeler: pencere anahtarı -> sabit anahtarı
    /// son tıklanan (penceresi olmayan) sabit: (anahtar, zaman, o anki sabitsiz anahtarlar)
    pub dir: PathBuf,
    pub dpr: f32,
    pub pins: Vec<String>,
    pub apps: Vec<Uyg>,
    pub fg: HWND,
    pub bat: Option<(u8, bool)>,
    pub start_logo: Option<ikon::Ikon>,
    pub start_name: String,
    pub bat_at: Instant,
    pub net: Option<bool>,
    pub tint: f32,
    pub hover: Option<Hit>,
    pub pressed: bool,
    pub hits: Vec<(cizim::Rect, Hit)>,
    pub ciz: Option<cizim::Cizici>,
    pub sig: String,
    pub prefs_mtime: u64,
    pub pins_mtime: u64,
    pub t0: Instant,
    pub painted: bool,
    pub native_hidden: bool,
    pub fs_hidden: bool,
    pub tray_rect: Option<cizim::Rect>,
    pub tray_ticks: u32,
    pub win_rect: (i32, i32, i32, i32),
    pub closing: bool,
    pub autohide: bool,
    pub off: f32,                          // 0 görünür, 1 aşağı kaymış
    pub anim: Option<(Instant, f32, f32)>, // başlangıç, nereden, nereye
    pub hide_at: Instant,
    pub menu_open: bool,
    pub icons_slow: bool,      // ilk çizimden sonra eksik simgeler Windows'tan alınabilir
    pub icons_pending: bool,
    pub snap_sig: String,
    pub media: Option<Medya>,
    pub tip: Option<ipucu::Ipucu>,
    pub names: std::collections::HashMap<String, String>,
}

thread_local! {
    static DURUM: RefCell<Option<Durum>> = RefCell::new(None);
    static OWN: RefCell<HWND> = RefCell::new(HWND(0));
    static MEDYA_KUYRUK: RefCell<Option<serde_json::Value>> = const { RefCell::new(None) };
}

/// Çubuğun durumu. Windows başka bir pencereye beklerken (ör. Explorer'ın çubuğunu gizlerken) gelen
/// eşzamanlı mesajlar wndproc'u iç içe çağırabilir: durum o an kullanılıyorsa iş atlanır (çökmez).
fn with<R>(f: impl FnOnce(&mut Durum) -> R) -> Option<R> {
    DURUM.with(|d| d.try_borrow_mut().ok()?.as_mut().map(f))
}

fn data_dir() -> PathBuf {
    // --dir "C:\...\DinamikAda" ile verilebilir (geliştirme), yoksa exe'nin klasörü
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--dir") {
        if let Some(d) = args.get(i + 1) {
            return PathBuf::from(d);
        }
    }
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default()
}

fn arg(a: &str) -> bool {
    std::env::args().any(|x| x == a)
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn content_width(n_apps: usize, bat: bool, media: bool) -> f32 {
    PAD + 40.0 + 6.0 + PITCH * n_apps as f32 + 10.0 + if media { 1.0 + 10.0 + 30.0 + 4.0 + 28.0 + 6.0 } else { 0.0 }
        + 1.0 + 6.0 + 26.0 + 2.0 + 30.0 + 30.0
        + if bat { BAT_W } else { 0.0 } + 8.0 + 62.0 + PAD
}

fn battery() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut s).is_err() {
            return None;
        }
    }
    if s.BatteryFlag & 128 != 0 || s.BatteryLifePercent == 255 {
        return None;
    }
    Some((s.BatteryLifePercent, s.ACLineStatus == 1))
}

/// Ada (Rust) bu iş parçacığında, kendi mesaj döngüsüyle çalışır; masaüstü saati kendi iş parçacığında.
fn start_island(dir: &std::path::Path) {
    let d = dir.to_path_buf();
    std::thread::spawn(move || masaustu::calistir(d));
    ada::calistir(dir.to_path_buf(), false);
}

/// Uygulamanın tamamını kapat (ada menüsündeki Çıkış, ayarlardaki Kapat): yaşam döngüsü izleyicisi
/// app_quit'i görür, çubuğu düzgünce kapatır (Windows çubuğu geri gelir) ve süreci bitirir.
pub fn uygulamayi_kapat(dir: &std::path::Path) {
    veri::update(&dir.join("ada_ayar.json"), "app_quit", serde_json::json!(true));
}

/// Eskiden Python sürecinin işleri: kapanma isteği, çubuğu açıp kapatma, başlangıç kaydı.
fn yasam(dir: PathBuf) {
    use std::sync::atomic::Ordering;
    let p = dir.join("ada_ayar.json");
    let mut son = 0u64;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(800));
        let m = veri::mtime(&p);
        if m == son {
            continue;
        }
        son = m;
        let v = veri::read_json(&p).unwrap_or(serde_json::json!({}));
        let b = |k: &str, d: bool| v.get(k).and_then(|x| x.as_bool()).unwrap_or(d);
        if b("app_quit", false) {
            veri::update(&p, "app_quit", serde_json::Value::Null);
            veri::log(&dir, "kapanıyor (app_quit)");
            CIKIS.store(true, Ordering::SeqCst);
            if CUBUK_ACIK.load(Ordering::SeqCst) {
                unsafe {
                    let h = FindWindowW(w!("DinamikAda.GorevRs"), PCWSTR::null());
                    let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                // çubuk Windows çubuğunu geri getirip kapanır; takılırsa yine de çık
                for _ in 0..40 {
                    if !CUBUK_ACIK.load(Ordering::SeqCst) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
            std::process::exit(0);
        }
        baslangic_kaydi(b("autostart", true));
        if b("taskbar_on", true) && !CUBUK_ACIK.load(Ordering::SeqCst) {
            // çubuk ayarlardan yeniden açıldı: süreç kendini çubukla yeniden başlatır
            veri::log(&dir, "görev çubuğu açıldı: yeniden başlatılıyor");
            use std::os::windows::process::CommandExt;
            if let Ok(exe) = std::env::current_exe() {
                if std::process::Command::new(exe).arg("--yeniden").arg("--dir").arg(&dir).creation_flags(0x08000000).spawn().is_ok() {
                    std::process::exit(0);
                }
            }
        }
    }
}

/// HKCU Run kaydı (Windows'un olağan açılış yolu). Geliştirme derlemesi (target\) kaydı ele geçirmez.
fn baslangic_kaydi(on: bool) {
    use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};
    let Ok(exe) = std::env::current_exe() else { return };
    let yol = exe.to_string_lossy().to_string();
    if yol.to_lowercase().contains("\\target\\") {
        return;
    }
    let istenen = format!("\"{yol}\"");
    let (anahtar, ad) = (w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), w!("DinamikAda"));
    unsafe {
        let mut buf = [0u16; 1024];
        let mut n = (buf.len() * 2) as u32;
        let su_an = RegGetValueW(HKEY_CURRENT_USER, anahtar, ad, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut n))
            .is_ok()
            .then(|| String::from_utf16_lossy(&buf[..(n as usize / 2).saturating_sub(1)]));
        if on && su_an.as_deref() != Some(istenen.as_str()) {
            let v = wide(&istenen);
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, anahtar, ad, REG_SZ.0, Some(v.as_ptr() as _), (v.len() * 2) as u32);
        } else if !on && su_an.is_some() {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, anahtar, ad);
        }
    }
}

fn main() {
    let t0 = Instant::now();
    let dir = data_dir();
    // Geliştirme: yalnızca Rust adası; kullanıcının adasıyla çakışmasın diye aşağıda durur, ayar yazmaz.
    if arg("--ada-test") || arg("--ada-png") {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        ada::calistir(dir, true);
        return;
    }
    if arg("--ayarlar") {
        ayarlar::calistir(dir);
        return;
    }
    if arg("--masaustu-test") {
        // geliştirme: yalnızca masaüstü saati (--dir ile kopya klasörde)
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let h = ada::hava::Hava::baslat(ada::hava::HavaAyar { auto: true, manual: None, minutes: 15 });
        let o = ada::olcum::Olcer::baslat();
        let _ = masaustu::VERI.set((h.veri.clone(), o.veri.clone()));
        masaustu::calistir(dir);
        return;
    }
    if arg("--kaldir") {
        ayarlar::kaldir_penceresi();
        return;
    }
    {
        let args: Vec<String> = std::env::args().collect();
        if let Some(i) = args.iter().position(|a| a == "--kaldir-son") {
            kurulum::kaldir_son(&args[i + 1..]);
            return;
        }
    }
    // indirilen exe (kurulmamış): önce kurulum
    if kurulum::kurulum_gerekli() && !arg("--yeniden") && !arg("--karsilama") && !arg("--hizli") {
        ayarlar::kurulum_penceresi();
        return;
    }
    if arg("--karsilama") {
        ayarlar::karsilama(dir);
        return;
    }
    // Hızlı ayarlar (adadan): DinamikAdaCubuk.exe --hizli <komut> [değer]
    {
        let args: Vec<String> = std::env::args().collect();
        if let Some(i) = args.iter().position(|a| a == "--hizli") {
            hizli::run(&args[i + 1..]);
            return;
        }
    }
    if arg("--anahtar-test") {
        // geliştirme: açık pencerelerin grup anahtarları
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        pencere::load_key_cache(&dir);
        for l in pencere::debug_keys(HWND(0)) {
            veri::log(&dir, &format!("anahtar-test: {l}"));
        }
        return;
    }
    if arg("--ipucu-test") {
        // geliştirme: ipucunun ve sistem okumalarının görünümü
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let vol = sistem::volume();
        let net = sistem::internet();
        let name = sistem::display_name("shell:AppsFolder\\Microsoft.WindowsStore_8wekyb3d8bbwe!App");
        let text = format!("{} · Ses {:?} · İnternet {:?} · {:?}", sistem::long_date(), vol, net, name);
        veri::log(&dir, &format!("ipucu-test: {text}"));
        if let Ok(mut t) = ipucu::Ipucu::new() {
            let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
            t.show(&text, sw / 2, sh / 2, 1.25);
            std::thread::sleep(std::time::Duration::from_millis(2500));
        }
        return;
    }
    if arg("--tepsi-test") {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let t = Instant::now();
        let r = tepsi::toggle();
        std::thread::sleep(std::time::Duration::from_millis(600));
        veri::log(&dir, &format!("tepsi-test: toggle={r} panel görünür={} ({} ms)", tepsi::overflow_visible(), t.elapsed().as_millis()));
        return;
    }
    if arg("--yeniden") {
        // önceki süreç kapanıyor: tek kopya kilidi bırakılana kadar bekle (en çok 10 sn)
        for _ in 0..50 {
            match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, CUBUK_MUTEX) } {
                Ok(h) => unsafe {
                    let _ = CloseHandle(h);
                    std::thread::sleep(std::time::Duration::from_millis(200));
                },
                Err(_) => break,
            }
        }
    }
    unsafe {
        let _ = CreateMutexW(None, false, CUBUK_MUTEX);
        if std::io::Error::last_os_error().raw_os_error() == Some(183) && !arg("--yukari") {
            // zaten çalışıyor: kullanıcı programa yeniden tıkladı, ayarları aç
            ayarlar::calistir(dir);
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    veri::log(&dir, &format!("--- başladı ({:.2} sn)", veri::since_process_start()));

    let prefs_path = dir.join("ada_ayar.json");
    {
        // önceki oturumdan kalmış kapanma isteği yeni oturumu kapatmasın
        let v = veri::read_json(&prefs_path).unwrap_or_default();
        if v.get("app_quit").is_some() || v.get("taskbar_quit").is_some() {
            veri::update_many(&prefs_path, vec![("app_quit".into(), serde_json::Value::Null), ("taskbar_quit".into(), serde_json::Value::Null)]);
        }
        // ilk açılış: karşılama ekranı (bir kez)
        if v.get("welcome_done").and_then(|x| x.as_bool()) != Some(true) {
            let d = dir.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                use std::os::windows::process::CommandExt;
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).arg("--karsilama").arg("--dir").arg(&d).creation_flags(0x08000000).spawn();
                }
            });
        }
    }
    CUBUK_ACIK.store(veri::get_bool(&prefs_path, "taskbar_on", true), std::sync::atomic::Ordering::SeqCst);
    {
        let d = dir.clone();
        std::thread::spawn(move || yasam(d));
    }
    if !veri::get_bool(&prefs_path, "taskbar_on", true) {
        veri::log(&dir, "görev çubuğu ayarlardan kapalı: yalnızca ada");
        start_island(&dir);
        return;
    }
    let hinst: HINSTANCE = unsafe { GetModuleHandleW(None).unwrap().into() };
    let class = w!("DinamikAda.GorevRs");
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: hinst,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap() },
        lpszClassName: class,
        ..Default::default()
    };
    unsafe { RegisterClassExW(&wc) };

    let (tint, autohide) = veri::prefs(&dir);
    let pins = veri::pins(&dir);
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class,
            w!("DinamikAda.GorevCubugu"),
            WS_POPUP,
            0, 0, 10, 10,
            None, None, hinst, None,
        )
    };
    OWN.with(|o| *o.borrow_mut() = hwnd);
    // Açılışta ilk iş: çubuğun kayıtlı görüntüsü (Direct2D ve simgeler hazırlanmadan önce).
    if show_snapshot(hwnd, &snap_path(&dir)) {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        veri::log(&dir, &format!("kayıtlı görüntü gösterildi: {:.2} sn", veri::since_process_start()));
    }
    // Windows çubuğu zaten oluştuysa bizimki görünür görünmez gizle (ikisi birlikte durmasın).
    let early_hidden = !yerli::bars().is_empty();
    if early_hidden {
        yerli::set_hidden(&dir, true);
        veri::log(&dir, &format!("Windows çubuğu gizlendi: {:.2} sn", veri::since_process_start()));
    }
    // Ada kendi iş parçacığında: çubuğu bekletmesin.
    let ada_is = {
        let d = dir.clone();
        std::thread::spawn(move || start_island(&d))
    };
    ikon::init(&dir);
    pencere::load_key_cache(&dir);
    dark_menus();
    let dpr = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let st = Durum {
        dir: dir.clone(),
        dpr,
        pins,
        apps: Vec::new(),
        fg: HWND(0),
        bat: battery(),
        start_logo: load_start_logo(&start_name(&dir), dpr),
        start_name: start_name(&dir),
        bat_at: Instant::now(),
        net: if arg("--internet-yok") { Some(false) } else { sistem::internet() },
        tint,
        hover: None,
        pressed: false,
        hits: Vec::new(),
        ciz: {
            let c = cizim::Cizici::new().ok();
            veri::log(&dir, &format!("çizici hazır: {:.2} sn", veri::since_process_start()));
            c
        },
        sig: String::new(),
        prefs_mtime: veri::mtime(&prefs_path),
        pins_mtime: veri::mtime(&dir.join("gorev_sabit.json")),
        t0,
        painted: false,
        native_hidden: early_hidden,
        fs_hidden: false,
        tray_rect: None,
        tray_ticks: 0,
        win_rect: (0, 0, 0, 0),
        closing: false,
        autohide,
        off: 0.0,
        anim: None,
        hide_at: Instant::now(),
        menu_open: false,
        icons_slow: false,
        icons_pending: false,
        snap_sig: String::new(),
        media: None,
        tip: None,
        names: std::collections::HashMap::new(),
    };
    DURUM.with(|d| *d.borrow_mut() = Some(st));
    refresh(hwnd, true);
    unsafe {
        let _ = PostMessageW(hwnd, WM_ICONS, WPARAM(0), LPARAM(0));
    }
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, T_TICK, 500, None);
        SetTimer(hwnd, T_EDGE, 60, None);
        // öndeki pencere değişince hemen yenile (etkin uygulama çizgisi gecikmesin)
        SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_win_event), 0, 0, WINEVENT_OUTOFCONTEXT);
        SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, None, Some(on_win_event), 0, 0, WINEVENT_OUTOFCONTEXT);
    }
    tick(hwnd);
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    CUBUK_ACIK.store(false, std::sync::atomic::Ordering::SeqCst);
    // çubuk ayarlardan kapatıldıysa ada ve masaüstü saati çalışmaya devam eder
    if !CIKIS.load(std::sync::atomic::Ordering::SeqCst) {
        veri::log(&dir, "görev çubuğu kapandı, ada sürüyor");
        let _ = ada_is.join();
    }
}

unsafe extern "system" fn on_win_event(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    let own = OWN.with(|o| *o.borrow());
    let _ = PostMessageW(own, WM_REFRESH, WPARAM(0), LPARAM(0));
}

/// Sabitler + açık pencereler -> gruplar (Python: Taskbar.refresh).
fn build_apps(st: &Durum, own: HWND) -> Vec<Uyg> {
    let mut apps: Vec<Uyg> = Vec::new();
    for p in &st.pins {
        let key = pencere::app_key(p);
        if key.is_empty() || apps.iter().any(|a| a.key == key) {
            continue;
        }
        apps.push(Uyg { key, pinned: true, path: p.clone(), wins: Vec::new() });
    }
    for w in pencere::list(own) {
        let (key, path) = pencere::window_key(&w);
        match apps.iter_mut().find(|a| a.key == key) {
            Some(a) => a.wins.push(w.hwnd),
            None => apps.push(Uyg { key, pinned: false, path, wins: vec![w.hwnd] }),
        }
    }
    apps
}

fn refresh(hwnd: HWND, force: bool) {
    let changed = with(|st| {
        st.apps = build_apps(st, hwnd);
        st.fg = unsafe { GetForegroundWindow() };
        if st.bat_at.elapsed().as_secs() >= 5 {
            st.bat_at = Instant::now();
            st.bat = battery();
            st.net = if arg("--internet-yok") { Some(false) } else { sistem::internet() };
        }
        let mut sig = format!("{:?}|{:?}|{}|{:?}|{}|{:?}|", st.net, st.fg.0, veri::now_hm().0, st.bat, st.tint,
                              st.media.as_ref().map(|m| (m.playing, m.art_ver)));
        for a in &st.apps {
            sig.push_str(&a.key);
            for w in &a.wins {
                sig.push_str(&format!(",{}", w.0));
            }
            sig.push(';');
        }
        let c = sig != st.sig;
        st.sig = sig;
        c
    })
    .unwrap_or(false);
    if changed || force {
        render(hwnd);
    }
}

fn render(hwnd: HWND) {
    with(|st| {
        let n = st.apps.len();
        let cw = content_width(n, st.bat.is_some(), st.media.is_some());
        let win_w = cw + 2.0;
        let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let pw = (win_w * st.dpr).round() as i32;
        let ph = (WIN_H * st.dpr).round() as i32;
        let x = (sw - pw) / 2;
        let y = y_for(st, sh, ph);
        st.win_rect = (x, y, pw, ph);
        let now = veri::now_hm();
        let px = (ICON * st.dpr).round() as i32; // tam ekran pikseli (ikon::load kaliteli küçültür)
        let mut icons = Vec::with_capacity(n);
        let mut states = Vec::with_capacity(n);
        let mut pending = false;
        for a in &st.apps {
            icons.push(ikon::get(&a.path, px, st.icons_slow, &mut pending));
            states.push(if a.wins.is_empty() { 0u8 } else if a.wins.contains(&st.fg) { 2 } else { 1 });
        }
        if let Some(c) = st.ciz.as_mut() {
            let scene = cizim::Sahne {
                win_w,
                content_w: cw,
                tint: st.tint,
                hover: st.hover,
                pressed: st.pressed,
                time: now.0,
                date: now.1,
                states,
                bat: st.bat,
                net: st.net,
                media: st.media.as_ref().map(|m| (m.playing, m.art.clone())),
                start: st.start_logo.clone(),
            };
            match c.draw(hwnd, x, y, pw, ph, st.dpr, &scene, &icons, true) {
                Ok(hits) => {
                    st.tray_rect = hits.iter().find(|(_, h)| *h == Hit::Tray).map(|(r, _)| *r);
                    st.hits = hits;
                }
                Err(e) => veri::log(&st.dir, &format!("çizim hatası: {e:?}")),
            }
        }
        st.icons_pending = pending;
        if !pending {
            save_snapshot(st, sw, sh);
        }
        if !st.painted {
            st.painted = true;
            veri::log(&st.dir, &format!("ekrana çizildi: {:.2} sn (süreç başından)", veri::since_process_start()));
        }
    });
}

/// Yarım saniyede bir: ayarlar, Windows çubuğu, tam ekran, ada süreci.
/// Ayarlarda seçilen Başlat logosu (ada_ayar.json "start_logo").
fn start_name(dir: &std::path::Path) -> String {
    veri::read_json(&dir.join("ada_ayar.json"))
        .and_then(|v| v.get("start_logo").and_then(|x| x.as_str()).map(String::from))
        .unwrap_or_else(|| logolar::DEFAULT.into())
}

fn load_start_logo(name: &str, dpr: f32) -> Option<ikon::Ikon> {
    let px = (logolar::BOX * dpr).round() as u32;
    let b = logolar::ciz_px(name, px)?;
    Some(ikon::Ikon { w: px, h: px, bgra: std::rc::Rc::new(b) })
}

fn tick(hwnd: HWND) {
    let mut redraw = false;
    let mut quit = false;
    with(|st| {
        let prefs_path = st.dir.join("ada_ayar.json");
        let pm = veri::mtime(&prefs_path);
        if pm != st.prefs_mtime {
            st.prefs_mtime = pm;
            (st.tint, st.autohide) = veri::prefs(&st.dir);
            let ad = start_name(&st.dir);
            if ad != st.start_name {
                st.start_logo = load_start_logo(&ad, st.dpr);
                st.start_name = ad;
            }
            if !veri::get_bool(&prefs_path, "taskbar_on", true) {
                quit = true;
            }
            redraw = true;
        }
        let pn = veri::mtime(&st.dir.join("gorev_sabit.json"));
        if pn != st.pins_mtime {
            st.pins_mtime = pn;
            st.pins = veri::pins(&st.dir);
            redraw = true;
        }
        // Windows çubuğu açılışta bizden sonra oluşabilir: oluşunca gizle (en fazla 60 sn bekle)
        if !st.native_hidden {
            if !yerli::bars().is_empty() {
                yerli::set_hidden(&st.dir, true);
                st.native_hidden = true;
                veri::log(&st.dir, &format!("Windows çubuğu gizlendi: {:.2} sn", veri::since_process_start()));
            } else if st.t0.elapsed().as_secs() > 60 {
                st.native_hidden = true;
            }
        } else if !tepsi::overflow_visible() {
            yerli::enforce();
        }
        // tam ekran uygulama (oyun, video) öndeyse çubuk çekilir
        let fs = pencere::foreground_is_fullscreen(hwnd);
        if fs != st.fs_hidden {
            st.fs_hidden = fs;
            unsafe {
                let _ = ShowWindow(hwnd, if fs { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
        }
    });
    if quit {
        close_bar(hwnd);
        return;
    }
    refresh(hwnd, redraw);
}

fn on_media(hwnd: HWND, v: &serde_json::Value) {
    let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string();
    with(|st| {
        if title.is_empty() {
            st.media = None;
            return;
        }
        let ver = v.get("art").and_then(|x| x.as_i64()).unwrap_or(0);
        let old_ver = st.media.as_ref().map(|m| m.art_ver);
        let art = if Some(ver) == old_ver {
            st.media.as_ref().and_then(|m| m.art.clone())
        } else if ver > 0 {
            ikon::read_raw(&st.dir.join("simge_onbellek").join("kapak_rs.bin"))
        } else {
            None
        };
        st.media = Some(Medya {
            title,
            artist: v.get("artist").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            playing: v.get("playing").and_then(|x| x.as_bool()).unwrap_or(false),
            art,
            art_ver: ver,
        });
    });
    refresh(hwnd, true);
}

fn tip_text(st: &mut Durum, h: Hit) -> Option<String> {
    Some(match h {
        Hit::Start => "Başlat".into(),
        Hit::Tray => "Gizli simgeler".into(),
        Hit::Clock => sistem::long_date(),
        Hit::Net => match sistem::internet() {
            Some(true) => "İnternet bağlı · Hızlı ayarlar".into(),
            Some(false) => "İnternet yok · Hızlı ayarlar".into(),
            None => "Hızlı ayarlar".into(),
        },
        Hit::Vol => match sistem::volume() {
            Some((_, true)) => "Ses kapalı".into(),
            Some((v, false)) => format!("Ses %{v}"),
            None => "Ses".into(),
        },
        Hit::Bat => {
            let (pct, ch) = st.bat?;
            if ch {
                format!("Pil %{pct} · {}", if pct >= 100 { "dolu, prize takılı" } else { "şarj oluyor" })
            } else {
                format!("Pil %{pct}")
            }
        }
        Hit::MediaArt | Hit::PlayPause => {
            let m = st.media.as_ref()?;
            if m.artist.is_empty() { m.title.clone() } else { format!("{} — {}", m.title, m.artist) }
        }
        Hit::App(i) => {
            let a = st.apps.get(i)?;
            let path = a.path.clone();
            let wins = a.wins.clone();
            let mut t = match wins.first() {
                Some(w) => pencere::title_of(*w),
                None => String::new(),
            };
            if t.is_empty() {
                t = match st.names.get(&path) {
                    Some(n) => n.clone(),
                    None => {
                        let n = sistem::display_name(&path).unwrap_or_else(|| "Uygulama".into());
                        st.names.insert(path.clone(), n.clone());
                        n
                    }
                };
            }
            if wins.len() > 1 {
                t.push_str(&format!("  (+{})", wins.len() - 1));
            }
            t
        }
    })
}

fn show_tip(hwnd: HWND) {
    with(|st| {
        let Some(h) = st.hover else { return };
        if st.off > 0.01 || st.menu_open {
            return;
        }
        let Some(r) = st.hits.iter().find(|(_, x)| *x == h).map(|(r, _)| *r) else { return };
        let Some(text) = tip_text(st, h) else { return };
        if st.tip.is_none() {
            st.tip = ipucu::Ipucu::new().ok();
        }
        let (x, y, _, _) = st.win_rect;
        let cx = x + ((r.x + r.w / 2.0) * st.dpr) as i32;
        let bottom = y + ((WIN_H - MARGIN - BAR_H - 8.0) * st.dpr) as i32;
        let dpr = st.dpr;
        if let Some(t) = st.tip.as_mut() {
            t.show(&text, cx, bottom, dpr);
        }
    });
    let _ = hwnd;
}

fn hide_tip(hwnd: HWND) {
    unsafe {
        let _ = KillTimer(hwnd, T_TIP);
    }
    with(|st| {
        if let Some(t) = st.tip.as_mut() {
            t.hide();
        }
    });
}

fn snap_path(dir: &std::path::Path) -> PathBuf {
    dir.join("simge_onbellek").join("cubuk_rs.bin")
}

/// Yalnızca sabitler (saat, çalışma çizgileri yok): açılışta gerçek çizim gelene kadar bu görünür.
/// Sabitler, ton ya da ekran değiştiyse yeniden kaydedilir.
fn save_snapshot(st: &mut Durum, sw: i32, sh: i32) {
    if arg("--yukari") {
        return;
    }
    let pinned: Vec<&Uyg> = st.apps.iter().filter(|a| a.pinned).collect();
    let sig = format!("{}|{}|{}|{}|{}|{}|{}", pinned.iter().map(|a| a.key.as_str()).collect::<Vec<_>>().join(";"),
                      st.tint, st.dpr, st.bat.is_some(), sw, sh, st.start_name);
    if sig == st.snap_sig {
        return;
    }
    let cw = content_width(pinned.len(), st.bat.is_some(), false);
    let win_w = cw + 2.0;
    let pw = (win_w * st.dpr).round() as i32;
    let ph = (WIN_H * st.dpr).round() as i32;
    let (x, y) = ((sw - pw) / 2, sh - ph);
    let px = (ICON * st.dpr).round() as i32; // tam ekran pikseli (ikon::load kaliteli küçültür)
    let mut pend = false;
    let icons: Vec<Option<ikon::Ikon>> = pinned.iter().map(|a| ikon::get(&a.path, px, false, &mut pend)).collect();
    let scene = cizim::Sahne {
        win_w, content_w: cw, tint: st.tint, hover: None, pressed: false,
        time: String::new(), date: String::new(), states: vec![0; pinned.len()], bat: st.bat, net: Some(true), media: None,
        start: st.start_logo.clone(),
    };
    let Some(c) = st.ciz.as_mut() else { return };
    if c.draw(HWND(0), x, y, pw, ph, st.dpr, &scene, &icons, false).is_err() {
        return;
    }
    let Some(px) = c.pixels() else { return };
    let mut b = Vec::with_capacity(24 + px.len());
    for v in [x, y, pw, ph, sw, sh] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&px);
    let p = snap_path(&st.dir);
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, b).is_ok() && std::fs::rename(&tmp, &p).is_ok() {
        st.snap_sig = sig;
    }
}

/// Kayıtlı görüntüyü yalnızca GDI ile pencereye bas (Direct2D/DirectWrite yüklenmeden).
fn show_snapshot(hwnd: HWND, path: &std::path::Path) -> bool {
    use windows::Win32::Graphics::Gdi::*;
    let Ok(b) = std::fs::read(path) else { return false };
    if b.len() < 24 {
        return false;
    }
    let v: Vec<i32> = (0..6).map(|i| i32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap())).collect();
    let (x, y, w, h, sw, sh) = (v[0], v[1], v[2], v[3], v[4], v[5]);
    unsafe {
        if sw != GetSystemMetrics(SM_CXSCREEN) || sh != GetSystemMetrics(SM_CYSCREEN) {
            return false; // ekran değişmiş: eski görüntü yanlış yerde olur
        }
    }
    if w <= 0 || h <= 0 || b.len() != 24 + (w * h * 4) as usize {
        return false;
    }
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(screen);
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;
        let mut bits = std::ptr::null_mut();
        let ok = match CreateDIBSection(mem, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(dib) => {
                std::ptr::copy_nonoverlapping(b[24..].as_ptr(), bits as *mut u8, b.len() - 24);
                let old = SelectObject(mem, dib);
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                let r = UpdateLayeredWindow(hwnd, screen, Some(&POINT { x, y }), Some(&SIZE { cx: w, cy: h }), mem,
                                            Some(&POINT { x: 0, y: 0 }), COLORREF(0), Some(&blend), ULW_ALPHA);
                SelectObject(mem, old);
                let _ = DeleteObject(dib);
                r.is_ok()
            }
            Err(_) => false,
        };
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        ok
    }
}

fn y_for(st: &Durum, sh: i32, ph: i32) -> i32 {
    let up = if arg("--yukari") { (200.0 * st.dpr) as i32 } else { 0 };
    sh - ph - up + (st.off * (ph as f32 + 2.0 * st.dpr)).round() as i32
}

fn slide_to(hwnd: HWND, st: &mut Durum, target: f32) {
    if let Some((_, _, to)) = st.anim {
        if to == target {
            return;
        }
    }
    if (st.off - target).abs() < 0.001 {
        return;
    }
    if target > 0.0 {
        st.hover = None;
        if let Some(t) = st.tip.as_mut() {
            t.hide();
        }
    }
    st.anim = Some((Instant::now(), st.off, target));
    unsafe {
        SetTimer(hwnd, T_ANIM, 15, None);
    }
}

fn anim_step(hwnd: HWND) {
    with(|st| {
        let Some((t0, from, to)) = st.anim else {
            unsafe {
                let _ = KillTimer(hwnd, T_ANIM);
            }
            return;
        };
        let p = (t0.elapsed().as_secs_f32() * 1000.0 / SLIDE_MS).min(1.0);
        let e = 1.0 - (1.0 - p).powi(3); // OutCubic
        st.off = from + (to - from) * e;
        let (x, _, pw, ph) = st.win_rect;
        let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        let y = y_for(st, sh, ph);
        st.win_rect = (x, y, pw, ph);
        unsafe {
            let _ = SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            if p >= 1.0 {
                st.anim = None;
                let _ = KillTimer(hwnd, T_ANIM);
            }
        }
    });
}

/// Python: check_autohide. Önde büyütülmüş/tam ekran uygulama varken aşağı kay; fare en alta
/// gelince ya da çubuğun üstündeyken görün, ayrılınca 0.7 sn sonra tekrar kay.
fn check_autohide(hwnd: HWND) {
    with(|st| {
        if !st.autohide || st.fs_hidden {
            slide_to(hwnd, st, 0.0);
            return;
        }
        let mut pos = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut pos);
        }
        let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let at_edge = pos.y >= sh - 1 && pos.x >= 0 && pos.x < sw;
        let (x, y, pw, ph) = st.win_rect;
        let over = st.off < 0.5 && pos.x >= x && pos.x < x + pw && pos.y >= y && pos.y < y + ph;
        if at_edge || over || st.menu_open || tepsi::overflow_visible() || !pencere::app_in_front(hwnd) {
            st.hide_at = Instant::now() + std::time::Duration::from_millis(700);
            slide_to(hwnd, st, 0.0);
        } else if Instant::now() >= st.hide_at {
            slide_to(hwnd, st, 1.0);
        }
    });
}

/// Ayarlar uygulaması: aynı programın --ayarlar kipi (zaten açıksa öne gelir).
fn open_settings(dir: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg("--ayarlar").current_dir(dir).creation_flags(0x08000000).spawn();
    }
}

/// Menüler Windows'un koyu temasıyla çizilsin (uxtheme'in belgelenmemiş ama kararlı 135/136. işlevleri).
fn dark_menus() {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    unsafe {
        if let Ok(ux) = LoadLibraryW(w!("uxtheme.dll")) {
            if let Some(f) = GetProcAddress(ux, PCSTR(135 as *const u8)) {
                let set: extern "system" fn(i32) -> i32 = std::mem::transmute(f);
                set(2); // ForceDark
            }
            if let Some(f) = GetProcAddress(ux, PCSTR(136 as *const u8)) {
                let flush: extern "system" fn() = std::mem::transmute(f);
                flush();
            }
        }
    }
}

fn context_menu(hwnd: HWND, h: Option<Hit>) {
    let app = match h {
        Some(Hit::App(i)) => with(|st| st.apps.get(i).map(|a| (a.path.clone(), a.wins.clone()))).flatten(),
        _ => None,
    };
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        if let Some((path, wins)) = &app {
            if !path.is_empty() {
                let _ = AppendMenuW(m, MF_STRING, 1, w!("Yeni pencere"));
            }
            if !wins.is_empty() {
                let t = if wins.len() > 1 { w!("Tüm pencereleri kapat") } else { w!("Pencereyi kapat") };
                let _ = AppendMenuW(m, MF_STRING, 2, t);
            }
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
        }
        let _ = AppendMenuW(m, MF_STRING, 10, w!("Dinamik Ada ayarları"));
        let _ = AppendMenuW(m, MF_STRING, 11, w!("Görev Yöneticisi"));
        let mut pos = POINT::default();
        let _ = GetCursorPos(&mut pos);
        let top = with(|st| st.win_rect.1 + ((WIN_H - MARGIN - BAR_H) * st.dpr) as i32).unwrap_or(pos.y);
        with(|st| st.menu_open = true);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_BOTTOMALIGN | TPM_CENTERALIGN | TPM_RIGHTBUTTON,
                                 pos.x, top - 6, 0, hwnd, None);
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(m);
        with(|st| st.menu_open = false);
        match cmd.0 {
            1 => {
                if let Some((p, _)) = &app {
                    launch(p)
                }
            }
            2 => {
                if let Some((_, wins)) = &app {
                    for w in wins {
                        pencere::close(*w);
                    }
                }
            }
            10 => {
                if let Some(d) = with(|st| st.dir.clone()) {
                    open_settings(&d)
                }
            }
            11 => {
                ShellExecuteW(None, w!("open"), w!("taskmgr.exe"), None, None, SW_SHOWNORMAL);
            }
            _ => {}
        }
    }
}

fn close_bar(hwnd: HWND) {
    let first = with(|st| {
        let f = !st.closing;
        if f {
            st.closing = true;
            veri::log(&st.dir, "kapanıyor: Windows çubuğu geri getiriliyor");
            yerli::set_hidden(&st.dir, false);
        }
        f
    })
    .unwrap_or(false);
    if first {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

fn hit_at(st: &Durum, lx: f32, ly: f32) -> Option<Hit> {
    st.hits.iter().find(|(r, _)| r.contains(lx, ly)).map(|(_, h)| *h)
}

/// Adada bir sayfayı açar (hızlı ayarlar, bildirimler). Ada çalışmıyorsa false.
fn ada_ac(page: &str) -> bool {
    unsafe {
        let h = FindWindowW(PCWSTR::null(), w!("DinamikAda.Ada"));
        if h.0 == 0 {
            return false;
        }
        let data = page.as_bytes();
        let cds = windows::Win32::System::DataExchange::COPYDATASTRUCT {
            dwData: 2,
            cbData: data.len() as u32,
            lpData: data.as_ptr() as *mut _,
        };
        let mut res = 0usize;
        let r = SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&cds as *const _ as isize),
                                    SMTO_ABORTIFHUNG, 800, Some(&mut res));
        r.0 != 0 && res == 1
    }
}

fn send_keys(keys: &[VIRTUAL_KEY]) {
    let mut inputs = Vec::new();
    for k in keys {
        let mut i = INPUT { r#type: INPUT_KEYBOARD, ..Default::default() };
        i.Anonymous.ki.wVk = *k;
        inputs.push(i);
    }
    for k in keys.iter().rev() {
        let mut i = INPUT { r#type: INPUT_KEYBOARD, ..Default::default() };
        i.Anonymous.ki.wVk = *k;
        i.Anonymous.ki.dwFlags = KEYEVENTF_KEYUP;
        inputs.push(i);
    }
    unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
}

fn launch(path: &str) {
    if path.is_empty() {
        return;
    }
    let p = wide(path);
    let dir = std::path::Path::new(path).parent().map(|d| wide(&d.to_string_lossy()));
    let dptr = dir.as_ref().map(|d| PCWSTR(d.as_ptr())).unwrap_or(PCWSTR::null());
    unsafe { ShellExecuteW(None, w!("open"), PCWSTR(p.as_ptr()), None, dptr, SW_SHOWNORMAL) };
}

/// Python: Taskbar.activate. Kapalıysa aç, öndeyse küçült (birden çok pencerede sıradakine geç).
fn activate(i: usize) {
    let a = with(|st| st.apps.get(i).map(|a| (a.path.clone(), a.wins.clone(), st.fg))).flatten();
    let Some((path, wins, fg)) = a else { return };
    if wins.is_empty() {
        launch(&path);
        return;
    }
    if let Some(k) = wins.iter().position(|w| *w == fg) {
        if wins.len() > 1 {
            pencere::bring_front(wins[(k + 1) % wins.len()]);
        } else {
            pencere::minimize(fg);
        }
    } else {
        pencere::bring_front(wins[0]);
    }
}

fn mouse_pos(lp: LPARAM) -> (f32, f32) {
    ((lp.0 & 0xFFFF) as i16 as f32, ((lp.0 >> 16) & 0xFFFF) as i16 as f32)
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TIMER if wp.0 == T_TICK => {
                tick(hwnd);
                LRESULT(0)
            }
            WM_TIMER if wp.0 == T_EDGE => {
                check_autohide(hwnd);
                LRESULT(0)
            }
            WM_TIMER if wp.0 == T_ANIM => {
                anim_step(hwnd);
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                let (x, y) = mouse_pos(lp);
                let h = with(|st| hit_at(st, x / st.dpr, y / st.dpr)).flatten();
                context_menu(hwnd, h);
                let _ = PostMessageW(hwnd, WM_REFRESH, WPARAM(0), LPARAM(0));
                LRESULT(0)
            }
            WM_TIMER if wp.0 == T_TRAY => {
                // gizli simgeler paneli açılınca ⌃ düğmesinin üstüne taşı
                let done = with(|st| {
                    st.tray_ticks += 1;
                    let (x, y, _, _) = st.win_rect;
                    let moved = st.tray_rect.map(|r| {
                        let cx = x + ((r.x + r.w / 2.0) * st.dpr) as i32;
                        let top = y + ((WIN_H - MARGIN - BAR_H) * st.dpr) as i32;
                        tepsi::place_overflow(cx, top - (8.0 * st.dpr) as i32)
                    });
                    moved == Some(true) || st.tray_ticks > 40
                })
                .unwrap_or(true);
                if done {
                    let _ = KillTimer(hwnd, T_TRAY);
                }
                LRESULT(0)
            }
            WM_ICONS => {
                // çubuk ekranda: diskte olmayan simgeleri şimdi Windows'tan al
                let need = with(|st| {
                    let n = st.icons_pending;
                    st.icons_slow = true;
                    n
                })
                .unwrap_or(false);
                if need {
                    render(hwnd);
                    with(|st| veri::log(&st.dir, &format!("simgeler alındı: {:.2} sn", veri::since_process_start())));
                }
                LRESULT(0)
            }
            WM_REFRESH => {
                refresh(hwnd, false);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let (x, y) = mouse_pos(lp);
                let changed = with(|st| {
                    let h = hit_at(st, x / st.dpr, y / st.dpr);
                    let c = h != st.hover;
                    st.hover = h;
                    c
                })
                .unwrap_or(false);
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                if changed {
                    render(hwnd);
                    // ipucu açıkken başka düğmeye geçince hemen, değilse kısa bir bekleyişten sonra
                    let shown = with(|st| st.tip.as_ref().map(|t| t.visible).unwrap_or(false)).unwrap_or(false);
                    if shown {
                        show_tip(hwnd);
                    } else {
                        SetTimer(hwnd, T_TIP, 450, None);
                    }
                }
                LRESULT(0)
            }
            0x02A3 => {
                // WM_MOUSELEAVE
                with(|st| {
                    st.hover = None;
                    st.pressed = false;
                });
                hide_tip(hwnd);
                render(hwnd);
                LRESULT(0)
            }
            WM_TIMER if wp.0 == T_TIP => {
                let _ = KillTimer(hwnd, T_TIP);
                show_tip(hwnd);
                LRESULT(0)
            }
            WM_COPYDATA => {
                // ada (Python) çalan şarkıyı bildirir: {"title","artist","playing","art"}
                let cds = &*(lp.0 as *const windows::Win32::System::DataExchange::COPYDATASTRUCT);
                if cds.dwData == 1 && !cds.lpData.is_null() {
                    let bytes = std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize);
                    if let Ok(v) = serde_json::from_slice::<serde_json::Value>(bytes) {
                        // gönderen ada beklerken çubuk meşgul olabilir: sonra işle
                        MEDYA_KUYRUK.with(|k| *k.borrow_mut() = Some(v));
                        let _ = PostMessageW(hwnd, WM_MEDIA, WPARAM(0), LPARAM(0));
                    }
                }
                LRESULT(1)
            }
            WM_MEDIA => {
                if let Some(v) = MEDYA_KUYRUK.with(|k| k.borrow_mut().take()) {
                    on_media(hwnd, &v);
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                hide_tip(hwnd);
                with(|st| st.pressed = true);
                render(hwnd);
                LRESULT(0)
            }
            WM_LBUTTONUP | WM_MBUTTONUP => {
                let (x, y) = mouse_pos(lp);
                let h = with(|st| {
                    st.pressed = false;
                    hit_at(st, x / st.dpr, y / st.dpr)
                })
                .flatten();
                render(hwnd);
                match (h, msg == WM_MBUTTONUP) {
                    (Some(Hit::App(i)), true) => {
                        // orta tık: yeni pencere aç
                        if let Some(p) = with(|st| st.apps.get(i).map(|a| a.path.clone())).flatten() {
                            launch(&p);
                        }
                    }
                    (_, true) => {}
                    (Some(Hit::Start), _) => send_keys(&[VK_LWIN]),
                    (Some(Hit::Net | Hit::Vol | Hit::Bat), _) => {
                        if !ada_ac("quick") {
                            send_keys(&[VK_LWIN, VIRTUAL_KEY(b'A' as u16)]); // ada yoksa Windows paneli
                        }
                    }
                    (Some(Hit::PlayPause | Hit::MediaArt), _) => {
                        send_keys(&[VK_MEDIA_PLAY_PAUSE]);
                        with(|st| {
                            if let Some(m) = st.media.as_mut() {
                                m.playing = !m.playing; // ada yeni durumu birazdan doğrular
                            }
                        });
                        render(hwnd);
                    }
                    (Some(Hit::Clock), _) => {
                        if !ada_ac("notif") {
                            send_keys(&[VK_LWIN, VIRTUAL_KEY(b'N' as u16)]);
                        }
                    }
                    (Some(Hit::App(i)), _) => {
                        activate(i);
                        let _ = PostMessageW(hwnd, WM_REFRESH, WPARAM(0), LPARAM(0));
                    }
                    (Some(Hit::Tray), _) => {
                        if tepsi::toggle() {
                            with(|st| st.tray_ticks = 0);
                            SetTimer(hwnd, T_TRAY, 25, None);
                        }
                    }
                    (None, _) => {}
                }
                LRESULT(0)
            }
            WM_QUERYENDSESSION => LRESULT(1),
            WM_ENDSESSION => {
                if wp.0 != 0 {
                    // Bilgisayar kapanıyor: başlangıçta yine açılacaksak Windows çubuğu gizli kalsın
                    // (açılışta önce o görünüp sonra bizimki gelmesin). Asıl ayar native_tb_state'te.
                    with(|st| {
                        st.closing = true;
                        let p = st.dir.join("ada_ayar.json");
                        if !veri::get_bool(&p, "autostart", true) {
                            yerli::set_hidden(&st.dir, false);
                        }
                        veri::log(&st.dir, "Windows kapanıyor");
                    });
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                close_bar(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
