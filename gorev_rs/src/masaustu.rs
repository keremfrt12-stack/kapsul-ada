// Dinamik Ada v2.1
// Masaüstü saati (Python: ada_masaustu.py): büyük saat, tarih, hava durumu ve isteğe bağlı sistem kartı.
// Duvar kâğıdının hemen üstünde, pencerelerin arkasında durur; Win+D ile de görünür kalır.
// Kendi iş parçacığında çalışır; hava ve sistem verisini adanın izleyicilerinden okur (VERI).
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{json, Value};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::ada::ciz::{AdaCizici, MasaustuSahne};
use crate::ada::{hava, olcum};
use crate::veri;

/// Adanın hava ve sistem verisi (ada açılınca doldurulur).
pub static VERI: OnceLock<(Arc<Mutex<Option<hava::Veri>>>, Arc<Mutex<olcum::Olcum>>)> = OnceLock::new();

const GUN: [&str; 7] = ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"];
const AY: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];

struct Saat {
    dir: PathBuf,
    mtime: u64,
    acik: bool,
    s: f32,
    hava_acik: bool,
    sistem_acik: bool,
    konum: Option<(f64, f64)>,
    ciz: Option<AdaCizici>,
    imza: String,
    /// pencerenin yeri ve boyutu (fiziksel piksel)
    x: i32,
    y: i32,
    boyut: (i32, i32),
    yerlestir: bool,
    surukle: Option<(i32, i32)>,
    tasindi: bool,
}

thread_local! {
    static S: RefCell<Option<Saat>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Saat) -> R) -> Option<R> {
    S.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f))
}

pub fn calistir(dir: PathBuf) {
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let Ok(hm) = GetModuleHandleW(None) else { return };
        let class = w!("DinamikAda.MasaustuRs");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: hm.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        // masaüstüne bağlı: Win+D (masaüstünü göster) saati gizlemesin
        let progman = FindWindowW(w!("Progman"), PCWSTR::null());
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            w!("DinamikAda.Masaustu"),
            WS_POPUP,
            0, 0, 10, 10,
            progman, None, hm, None,
        );
        if hwnd.0 == 0 {
            return;
        }
        S.with(|s| {
            *s.borrow_mut() = Some(Saat {
                dir,
                mtime: u64::MAX,
                acik: false,
                s: 1.0,
                hava_acik: true,
                sistem_acik: false,
                konum: None,
                ciz: AdaCizici::new().ok(),
                imza: String::new(),
                x: 0,
                y: 0,
                boyut: (0, 0),
                yerlestir: true,
                surukle: None,
                tasindi: false,
            })
        });
        tick(hwnd);
        SetTimer(hwnd, 1, 1000, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn ayarlari_oku(st: &mut Saat) -> bool {
    let p = st.dir.join("ada_ayar.json");
    let m = veri::mtime(&p);
    if m == st.mtime {
        return false;
    }
    st.mtime = m;
    let v = veri::read_json(&p).unwrap_or(json!({}));
    let b = |k: &str, d: bool| v.get(k).and_then(|x| x.as_bool()).unwrap_or(d);
    st.acik = b("desk_on", true);
    st.hava_acik = b("desk_weather", true);
    st.sistem_acik = b("desk_system", false);
    st.s = v.get("desk_scale").and_then(|x| x.as_f64()).unwrap_or(1.0).clamp(0.6, 1.6) as f32;
    st.konum = v.get("desk_pos").and_then(|x| x.as_array()).filter(|a| a.len() == 2).and_then(|a| Some((a[0].as_f64()?, a[1].as_f64()?)));
    st.yerlestir = true;
    true
}

fn calisma_alani() -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    r
}

fn sahne(st: &Saat) -> MasaustuSahne {
    let t = unsafe { GetLocalTime() };
    let hava = st.hava_acik.then(|| VERI.get().and_then(|v| v.0.lock().ok()?.clone())).flatten().map(|h| {
        let mut parcalar = vec![format!("{}°", hava::fmt_temp(h.temp))];
        parcalar.extend([h.desc, h.place].into_iter().filter(|s| !s.is_empty()));
        (h.kind, t.wHour >= 18 || t.wHour < 7, parcalar.join("  ·  "))
    });
    let sistem = st.sistem_acik.then(|| {
        let o = VERI.get().and_then(|v| v.1.lock().ok().map(|d| *d)).unwrap_or_default();
        let mut v = vec![("İşlemci".to_string(), o.cpu, o.cpu > 90.0), ("Bellek".to_string(), o.ram, o.ram > 90.0)];
        v.push(match crate::battery() {
            Some((p, _)) => ("Pil".into(), p as f32, p <= 15),
            None => ("Disk".into(), o.disk, o.disk > 90.0),
        });
        v
    });
    MasaustuSahne {
        s: st.s,
        tarih: format!("{}, {} {}", GUN[t.wDayOfWeek as usize % 7], t.wDay, AY[(t.wMonth as usize + 11) % 12]),
        saat: format!("{:02}:{:02}", t.wHour, t.wMinute),
        hava,
        sistem,
    }
}

fn tick(hwnd: HWND) {
    with(|st| {
        ayarlari_oku(st);
        olcum::MASAUSTU.store(st.acik && st.sistem_acik, Ordering::Relaxed);
        let gorunur = unsafe { IsWindowVisible(hwnd).as_bool() };
        if !st.acik {
            if gorunur {
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
            return;
        }
        let m = sahne(st);
        let imza = format!(
            "{} {} {} {:?} {:?}",
            m.tarih,
            m.saat,
            m.s,
            m.hava.as_ref().map(|h| &h.2),
            m.sistem.as_ref().map(|v| v.iter().map(|x| x.1.round() as i32).collect::<Vec<_>>())
        );
        if imza == st.imza && !st.yerlestir && gorunur {
            return;
        }
        st.imza = imza;
        let dpr = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
        let s = m.s;
        let mut h = 30.0 * s + 112.0 * s;
        if m.hava.is_some() {
            h += 34.0 * s;
        }
        if m.sistem.is_some() {
            h += 92.0 * s;
        }
        let boyut = (((400.0 * s + 40.0) * dpr).ceil() as i32, ((h + 40.0) * dpr).ceil() as i32);
        if boyut != st.boyut {
            st.boyut = boyut;
            st.yerlestir = true; // hava durumu geldi/gitti: boyut değişti
        }
        if st.yerlestir && st.surukle.is_none() {
            st.yerlestir = false;
            let a = calisma_alani();
            let (aw, ah) = (a.right - a.left, a.bottom - a.top);
            let (x, y) = match st.konum {
                Some((fx, fy)) => (a.left + (fx * aw as f64) as i32, a.top + (fy * ah as f64) as i32),
                None => (a.left + aw * 5 / 100, a.top + ah * 16 / 100),
            };
            st.x = x.clamp(a.left, (a.right - boyut.0).max(a.left));
            st.y = y.clamp(a.top, (a.bottom - boyut.1).max(a.top));
        }
        let Some(c) = st.ciz.as_mut() else { return };
        if c.ciz_masaustu(&m, boyut.0, boyut.1, dpr).is_ok() {
            let _ = c.goster(hwnd, st.x, st.y);
            if std::env::args().any(|a| a == "--masaustu-test") {
                if let Some((w, h, px)) = c.pixels() {
                    let _ = crate::ada::ciz::png_yaz(&st.dir.join("masaustu_test.png"), w, h, &px, (58, 92, 128));
                }
            }
        }
        if !gorunur {
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    });
}

fn menu(hwnd: HWND) {
    let Some(dir) = with(|st| st.dir.clone()) else { return };
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(m, MF_STRING, 1, w!("Masaüstü ayarları"));
        let _ = AppendMenuW(m, MF_STRING, 2, w!("Konumu sıfırla"));
        let _ = AppendMenuW(m, MF_STRING, 3, w!("Saati gizle"));
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, None);
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(m);
        let ayar = dir.join("ada_ayar.json");
        match cmd.0 {
            1 => {
                use std::os::windows::process::CommandExt;
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe)
                        .args(["--ayarlar", "--sayfa", "Masaüstü", "--dir"])
                        .arg(&dir)
                        .creation_flags(0x08000000)
                        .spawn();
                }
            }
            2 => veri::update(&ayar, "desk_pos", Value::Null),
            3 => veri::update(&ayar, "desk_on", json!(false)),
            _ => {}
        }
    }
    tick(hwnd);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            tick(hwnd);
            LRESULT(0)
        }
        // hep pencerelerin arkasında
        WM_WINDOWPOSCHANGING => {
            let p = &mut *(lp.0 as *mut WINDOWPOS);
            p.hwndInsertAfter = HWND_BOTTOM;
            p.flags &= !SWP_NOZORDER;
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => {
            with(|st| {
                st.yerlestir = true;
                st.imza.clear();
            });
            tick(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            with(|st| {
                st.surukle = Some((p.x - st.x, p.y - st.y));
                st.tasindi = false;
            });
            SetCapture(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            if let Some(Some((x, y))) = with(|st| {
                st.surukle.map(|(ox, oy)| {
                    st.x = p.x - ox;
                    st.y = p.y - oy;
                    st.tasindi = true;
                    (st.x, st.y)
                })
            }) {
                let _ = SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            let kayit = with(|st| {
                let k = st.surukle.take().is_some() && st.tasindi;
                k.then(|| {
                    let a = calisma_alani();
                    let fx = ((st.x - a.left) as f64 / (a.right - a.left).max(1) as f64 * 10000.0).round() / 10000.0;
                    let fy = ((st.y - a.top) as f64 / (a.bottom - a.top).max(1) as f64 * 10000.0).round() / 10000.0;
                    st.konum = Some((fx, fy));
                    (st.dir.join("ada_ayar.json"), fx, fy)
                })
            })
            .flatten();
            if msg == WM_LBUTTONUP {
                let _ = ReleaseCapture();
            }
            if let Some((p, fx, fy)) = kayit {
                veri::update(&p, "desk_pos", json!([fx, fy]));
                with(|st| st.mtime = veri::mtime(&p)); // kendi yazdığımız: yeniden yerleştirme
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            menu(hwnd);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
