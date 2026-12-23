// Dinamik Ada v2.1
// Adanın küçük pencereleri: yeni not, Wi-Fi şifresi, uygulama seçici. Koyu temalı Win32 pencereleri;
// modern (ortak denetimler 6) görünüm, çalışırken yazılan bir manifestle açılan etkinleştirme
// bağlamından gelir (programda kaynak dosyası yok). Pencere açıkken kendi mesaj döngüsü döner
// (Python: QDialog.exec), ada çizilmeye devam eder.
// Python: island_qt.NoteDialog, WifiPasswordDialog, AppPicker.
use std::cell::RefCell;
use std::path::{Path, PathBuf};

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::ApplicationInstallationAndServicing::{ActivateActCtx, CreateActCtxW, DeactivateActCtx, ACTCTXW};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OPENFILENAMEW};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const NOTE_MAX: usize = 6000;

const ID_EDIT: i32 = 10;
const ID_INFO: i32 = 11;
const ID_SHOW: i32 = 12;
const ID_BROWSE: i32 = 13;
const ID_LIST: i32 = 14;
const ID_SEARCH: i32 = 15;

const BG: COLORREF = COLORREF(0x001e1c1c); // #1c1c1e (BGR)
const FIELD: COLORREF = COLORREF(0x002e2c2c); // #2c2c2e

#[derive(Clone, Copy, PartialEq)]
enum Tur {
    Not,
    Sifre,
    Secici,
}

struct Durum {
    tur: Tur,
    bitti: bool,
    tamam: bool,
    font: HFONT,
    br_bg: HBRUSH,
    br_field: HBRUSH,
    /// uygulama seçici: (ad, yol) ve listede görünenlerin indeksleri
    uyg: Vec<(String, String)>,
    gorunen: Vec<usize>,
    secilen: Vec<String>,
    metin: String,
    /// simgeler pencere açıldıktan sonra parça parça yüklenir: (liste, sıradaki, boyut)
    ikon: Option<(HIMAGELIST, usize, i32)>,
}

const T_IKON: usize = 1;

type IlCreate = unsafe extern "system" fn(i32, i32, u32, i32, i32) -> HIMAGELIST;
type IlAdd = unsafe extern "system" fn(HIMAGELIST, HBITMAP, HBITMAP) -> i32;

/// Simge listesi işlevleri ortak denetimler 6'dan (programın içe aktardığı eski sürüm saydamlığı yok sayar).
fn il_fn() -> Option<(IlCreate, IlAdd)> {
    unsafe {
        let m = windows::Win32::System::LibraryLoader::LoadLibraryW(w!("comctl32.dll")).ok()?;
        let c = windows::Win32::System::LibraryLoader::GetProcAddress(m, windows::core::s!("ImageList_Create"))?;
        let a = windows::Win32::System::LibraryLoader::GetProcAddress(m, windows::core::s!("ImageList_Add"))?;
        Some((std::mem::transmute(c), std::mem::transmute(a)))
    }
}

thread_local! {
    static D: RefCell<Option<Durum>> = const { RefCell::new(None) };
    static ACTCTX: RefCell<Option<HANDLE>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    crate::wide(s)
}

/// Ortak denetimler 6 için etkinleştirme bağlamı (bir kez yaratılır).
fn baglam(dir: &Path) -> Option<HANDLE> {
    ACTCTX.with(|c| {
        if let Some(h) = *c.borrow() {
            return Some(h);
        }
        let p = dir.join("simge_onbellek").join("ortak_denetim.manifest");
        let m = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0"><dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency></assembly>"#;
        if std::fs::read_to_string(&p).ok().as_deref() != Some(m) {
            let _ = std::fs::create_dir_all(p.parent()?);
            std::fs::write(&p, m).ok()?;
        }
        let wp = wide(&p.to_string_lossy());
        let ac = ACTCTXW { cbSize: std::mem::size_of::<ACTCTXW>() as u32, lpSource: PCWSTR(wp.as_ptr()), ..Default::default() };
        let h = unsafe { CreateActCtxW(&ac) }.ok()?;
        *c.borrow_mut() = Some(h);
        Some(h)
    })
}

fn sinif() -> PCWSTR {
    static KAYIT: std::sync::Once = std::sync::Once::new();
    let class = w!("DinamikAda.Pencere");
    KAYIT.call_once(|| unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: GetModuleHandleW(None).unwrap().into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&wc);
    });
    class
}

unsafe fn kontrol(parent: HWND, cls: PCWSTR, text: &str, style: u32, ex: WINDOW_EX_STYLE, id: i32, r: (i32, i32, i32, i32), font: HFONT) -> HWND {
    let t = wide(text);
    let h = CreateWindowExW(
        ex, cls, PCWSTR(t.as_ptr()), WINDOW_STYLE(style) | WS_CHILD | WS_VISIBLE,
        r.0, r.1, r.2, r.3, parent, HMENU(id as isize), GetModuleHandleW(None).unwrap_or_default(), None,
    );
    SendMessageW(h, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
    let tema = if cls == w!("Edit") { w!("DarkMode_CFD") } else { w!("DarkMode_Explorer") };
    let _ = windows::Win32::UI::Controls::SetWindowTheme(h, tema, None);
    h
}

fn metin_al(h: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(h) as usize;
        let mut b = vec![0u16; n + 1];
        let k = GetWindowTextW(h, &mut b) as usize;
        String::from_utf16_lossy(&b[..k])
    }
}

/// Pencereyi açar ve kapanana kadar mesajları döndürür. kur: denetimleri yerleştirir (k: DPI ölçeği).
fn ac(dir: &Path, tur: Tur, baslik: &str, boyut: (i32, i32), konum: Option<(i32, i32)>, uyg: Vec<(String, String)>,
      kur: impl FnOnce(HWND, f32, HFONT)) -> Option<Durum> {
    if D.with(|d| d.borrow().is_some()) {
        return None; // zaten bir pencere açık
    }
    let ctx = baglam(dir);
    let mut cookie = 0usize;
    unsafe {
        if let Some(c) = ctx {
            let _ = ActivateActCtx(c, &mut cookie);
        }
        let mut icc = INITCOMMONCONTROLSEX { dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES | ICC_STANDARD_CLASSES };
        let _ = InitCommonControlsEx(&mut icc);
        let t = wide(baslik);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_DLGMODALFRAME, sinif(), PCWSTR(t.as_ptr()),
            WS_CAPTION | WS_SYSMENU | WS_POPUP | WS_CLIPCHILDREN,
            0, 0, 100, 100, None, None, GetModuleHandleW(None).unwrap_or_default(), None,
        );
        if hwnd.0 == 0 {
            if ctx.is_some() {
                let _ = DeactivateActCtx(0, cookie);
            }
            return None;
        }
        let k = GetDpiForWindow(hwnd) as f32 / 96.0;
        let s = |v: i32| (v as f32 * k).round() as i32;
        // istemci alanı boyut kadar olsun
        let mut rc = RECT { left: 0, top: 0, right: s(boyut.0), bottom: s(boyut.1) };
        let _ = AdjustWindowRectExForDpi(&mut rc, WS_CAPTION | WS_SYSMENU | WS_POPUP, false, WS_EX_TOPMOST | WS_EX_DLGMODALFRAME, GetDpiForWindow(hwnd));
        let (ww, wh) = (rc.right - rc.left, rc.bottom - rc.top);
        let (x, y) = match konum {
            Some((cx, top)) => (cx - ww / 2, top),
            None => {
                let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
                ((sw - ww) / 2, (sh - wh) / 3)
            }
        };
        let _ = SetWindowPos(hwnd, None, x, y, ww, wh, SWP_NOZORDER);
        let koyu = BOOL(1);
        let _ = DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(20), &koyu as *const _ as _, 4); // koyu başlık çubuğu
        let font = CreateFontW(-s(13), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"));
        D.with(|d| {
            *d.borrow_mut() = Some(Durum {
                tur, bitti: false, tamam: false, font,
                br_bg: CreateSolidBrush(BG), br_field: CreateSolidBrush(FIELD),
                uyg, gorunen: Vec::new(), secilen: Vec::new(), metin: String::new(), ikon: None,
            })
        });
        kur(hwnd, k, font);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let mut msg = MSG::default();
        while D.with(|d| d.borrow().as_ref().is_some_and(|d| !d.bitti)) {
            if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
                PostQuitMessage(msg.wParam.0 as i32); // uygulama kapanıyor: ana döngü de çıksın
                break;
            }
            if IsDialogMessageW(hwnd, &msg).as_bool() {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = DestroyWindow(hwnd);
        if ctx.is_some() {
            let _ = DeactivateActCtx(0, cookie);
        }
        let d = D.with(|d| d.borrow_mut().take());
        if let Some(d) = &d {
            let _ = DeleteObject(d.font);
            let _ = DeleteObject(d.br_bg);
            let _ = DeleteObject(d.br_field);
        }
        d.filter(|d| d.tamam)
    }
}

/// Yeni not (çok satırlı; kelime ve karakter sayısı gösterilir). Boşsa None.
pub fn not_iste(dir: &Path) -> Option<String> {
    let d = ac(dir, Tur::Not, "Yeni not", (480, 340), None, Vec::new(), |h, k, f| unsafe {
        let s = |v: f32| (v * k).round() as i32;
        let e = kontrol(h, w!("Edit"), "", (ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL) as u32 | WS_VSCROLL.0 | WS_TABSTOP.0,
                        WS_EX_CLIENTEDGE, ID_EDIT, (s(12.0), s(12.0), s(456.0), s(252.0)), f);
        SendMessageW(e, EM_SETLIMITTEXT, WPARAM(NOTE_MAX), LPARAM(0));
        kontrol(h, w!("Static"), &format!("0 kelime · 0/{NOTE_MAX} karakter"), 0, WINDOW_EX_STYLE(0), ID_INFO, (s(12.0), s(272.0), s(456.0), s(20.0)), f);
        kontrol(h, w!("Button"), "İptal", (BS_PUSHBUTTON as u32) | WS_TABSTOP.0, WINDOW_EX_STYLE(0), IDCANCEL.0, (s(282.0), s(298.0), s(90.0), s(30.0)), f);
        kontrol(h, w!("Button"), "Ekle", (BS_DEFPUSHBUTTON as u32) | WS_TABSTOP.0, WINDOW_EX_STYLE(0), IDOK.0, (s(378.0), s(298.0), s(90.0), s(30.0)), f);
        let _ = SetFocus(e);
    })?;
    let t = d.metin.trim().to_string();
    (!t.is_empty()).then(|| t.chars().take(NOTE_MAX).collect())
}

/// Wi-Fi şifresi. konum: (adanın ortası x, adanın altı y), fiziksel piksel.
pub fn sifre_iste(dir: &Path, ssid: &str, yanlis: bool, konum: (i32, i32)) -> Option<String> {
    let alt = if yanlis { "Şifre yanlış, tekrar dene" } else { "Ağ güvenlik anahtarını gir" };
    let d = ac(dir, Tur::Sifre, ssid, (340, 132), Some(konum), Vec::new(), |h, k, f| unsafe {
        let s = |v: f32| (v * k).round() as i32;
        kontrol(h, w!("Static"), alt, 0, WINDOW_EX_STYLE(0), ID_INFO, (s(16.0), s(12.0), s(308.0), s(20.0)), f);
        let e = kontrol(h, w!("Edit"), "", (ES_PASSWORD | ES_AUTOHSCROLL) as u32 | WS_TABSTOP.0, WINDOW_EX_STYLE(0x200), ID_EDIT,
                        (s(16.0), s(40.0), s(308.0), s(28.0)), f);
        SendMessageW(e, EM_SETCUEBANNER, WPARAM(1), LPARAM(w!("Şifre").0 as isize));
        kontrol(h, w!("Button"), "Göster", (BS_PUSHBUTTON as u32) | WS_TABSTOP.0, WINDOW_EX_STYLE(0), ID_SHOW, (s(16.0), s(86.0), s(80.0), s(30.0)), f);
        kontrol(h, w!("Button"), "İptal", (BS_PUSHBUTTON as u32) | WS_TABSTOP.0, WINDOW_EX_STYLE(0), IDCANCEL.0, (s(148.0), s(86.0), s(80.0), s(30.0)), f);
        kontrol(h, w!("Button"), "Bağlan", (BS_DEFPUSHBUTTON as u32) | WS_TABSTOP.0, WINDOW_EX_STYLE(0), IDOK.0, (s(234.0), s(86.0), s(90.0), s(30.0)), f);
        let _ = SetFocus(e);
    })?;
    (!d.metin.is_empty()).then_some(d.metin)
}

const START_SKIP: [&str; 7] = ["uninstall", "kaldır", "kaldir", "readme", "help", "yardım", "license"];

/// Başlat menüsündeki uygulama kısayolları: (ad, yol), ada göre sıralı.
fn baslat_menusu() -> Vec<(String, String)> {
    let mut dirs = Vec::new();
    if let Ok(p) = std::env::var("ProgramData") {
        dirs.push(PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Ok(p) = std::env::var("APPDATA") {
        dirs.push(PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    let mut found: std::collections::BTreeMap<String, (String, String)> = Default::default();
    let mut yigin = dirs;
    while let Some(d) = yigin.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                yigin.push(p);
                continue;
            }
            if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
                continue;
            }
            let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let low = name.to_lowercase();
            if START_SKIP.iter().any(|k| low.contains(k)) {
                continue;
            }
            found.entry(low).or_insert((name, p.to_string_lossy().into_owned()));
        }
    }
    found.into_values().collect()
}

/// Uygulama seçici: Başlat menüsündeki uygulamalar, aranabilir, birden çok seçilebilir; ya da bir dosya.
pub fn uygulama_sec(dir: &Path, var_olan: &[String]) -> Vec<String> {
    let have: Vec<String> = var_olan.iter().map(|p| p.to_lowercase()).collect();
    let uyg: Vec<(String, String)> = baslat_menusu().into_iter().filter(|(_, p)| !have.contains(&p.to_lowercase())).collect();
    let d = ac(dir, Tur::Secici, "Uygulama ekle", (380, 500), None, uyg, |h, k, f| unsafe {
        let s = |v: f32| (v * k).round() as i32;
        let e = kontrol(h, w!("Edit"), "", (ES_AUTOHSCROLL as u32) | WS_TABSTOP.0, WINDOW_EX_STYLE(0x200), ID_SEARCH, (s(12.0), s(12.0), s(356.0), s(28.0)), f);
        SendMessageW(e, EM_SETCUEBANNER, WPARAM(1), LPARAM(w!("Uygulama ara…").0 as isize));
        let lv = kontrol(h, w!("SysListView32"), "", (LVS_REPORT | LVS_NOCOLUMNHEADER | LVS_SHOWSELALWAYS) as u32 | WS_TABSTOP.0 | WS_VSCROLL.0,
                         WINDOW_EX_STYLE(0), ID_LIST, (s(12.0), s(50.0), s(356.0), s(392.0)), f);
        SendMessageW(lv, LVM_SETEXTENDEDLISTVIEWSTYLE, WPARAM(0), LPARAM((LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize));
        SendMessageW(lv, LVM_SETBKCOLOR, WPARAM(0), LPARAM(BG.0 as isize));
        SendMessageW(lv, LVM_SETTEXTBKCOLOR, WPARAM(0), LPARAM(BG.0 as isize));
        SendMessageW(lv, LVM_SETTEXTCOLOR, WPARAM(0), LPARAM(0x00ffffff));
        let mut col = LVCOLUMNW { mask: LVCF_WIDTH, cx: s(330.0), ..Default::default() };
        SendMessageW(lv, LVM_INSERTCOLUMNW, WPARAM(0), LPARAM(&mut col as *mut _ as isize));
        // simgeler (28 DIP) açıldıktan sonra yüklenir: önbellekte yoksa Windows kabuğundan, yavaş olabilir
        if let Some((create, _)) = il_fn() {
            let px = s(28.0);
            let il = create(px, px, ILC_COLOR32.0, 64, 64);
            SendMessageW(lv, LVM_SETIMAGELIST, WPARAM(LVSIL_SMALL as usize), LPARAM(il.0));
            D.with(|d| d.borrow_mut().as_mut().unwrap().ikon = Some((il, 0, px)));
            SetTimer(h, T_IKON, 1, None);
        }
        doldur(lv, "");
        kontrol(h, w!("Button"), "Dosya seç…", (BS_PUSHBUTTON as u32) | WS_TABSTOP.0, WINDOW_EX_STYLE(0), ID_BROWSE, (s(12.0), s(456.0), s(100.0), s(30.0)), f);
        kontrol(h, w!("Button"), "İptal", (BS_PUSHBUTTON as u32) | WS_TABSTOP.0, WINDOW_EX_STYLE(0), IDCANCEL.0, (s(182.0), s(456.0), s(90.0), s(30.0)), f);
        kontrol(h, w!("Button"), "Ekle", (BS_DEFPUSHBUTTON as u32) | WS_TABSTOP.0, WINDOW_EX_STYLE(0), IDOK.0, (s(278.0), s(456.0), s(90.0), s(30.0)), f);
        let _ = SetFocus(e);
    });
    d.map(|d| d.secilen).unwrap_or_default()
}

/// Önceden çarpılmış BGRA (yukarıdan aşağı) -> 32 bit DIB
unsafe fn hbitmap(w: u32, h: u32, px: &[u8]) -> Option<HBITMAP> {
    let bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let b = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
    if bits.is_null() || px.len() < (w * h * 4) as usize {
        let _ = DeleteObject(b);
        return None;
    }
    std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u8, (w * h * 4) as usize);
    Some(b)
}

/// Arama metnine uyan uygulamalarla listeyi yeniden doldurur.
unsafe fn doldur(lv: HWND, ara: &str) {
    let ara = ara.trim().to_lowercase();
    SendMessageW(lv, LVM_DELETEALLITEMS, WPARAM(0), LPARAM(0));
    let gorunen: Vec<(usize, String)> = D.with(|d| {
        d.borrow().as_ref().map(|d| d.uyg.iter().enumerate().filter(|(_, (n, _))| n.to_lowercase().contains(&ara)).map(|(i, (n, _))| (i, n.clone())).collect())
    })
    .unwrap_or_default();
    for (row, (i, n)) in gorunen.iter().enumerate() {
        let mut t = wide(n);
        let mut it = LVITEMW { mask: LVIF_TEXT | LVIF_IMAGE, iItem: row as i32, iImage: *i as i32, pszText: PWSTR(t.as_mut_ptr()), ..Default::default() };
        SendMessageW(lv, LVM_INSERTITEMW, WPARAM(0), LPARAM(&mut it as *mut _ as isize));
    }
    D.with(|d| {
        if let Some(d) = d.borrow_mut().as_mut() {
            d.gorunen = gorunen.into_iter().map(|(i, _)| i).collect();
        }
    });
}

/// Seçilen satırların yolları
unsafe fn secili(lv: HWND) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = -1i32;
    loop {
        i = SendMessageW(lv, LVM_GETNEXTITEM, WPARAM(i as usize), LPARAM(LVNI_SELECTED as isize)).0 as i32;
        if i < 0 {
            break;
        }
        D.with(|d| {
            if let Some(d) = d.borrow().as_ref() {
                if let Some(&k) = d.gorunen.get(i as usize) {
                    out.push(d.uyg[k].1.clone());
                }
            }
        });
    }
    out
}

fn dosya_sec(owner: HWND) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    let filtre: Vec<u16> = "Uygulamalar\0*.exe;*.lnk;*.bat\0Tüm dosyalar\0*.*\0\0".encode_utf16().collect();
    let baslik = wide("Uygulama seç");
    let mut of = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filtre.as_ptr()),
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrTitle: PCWSTR(baslik.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    unsafe { GetOpenFileNameW(&mut of) }.as_bool().then(|| {
        let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
        String::from_utf16_lossy(&buf[..n])
    })
}

fn bitir(hwnd: HWND, tamam: bool) {
    let tur = D.with(|d| d.borrow().as_ref().map(|d| d.tur));
    let mut sonuc = String::new();
    let mut secilen = Vec::new();
    unsafe {
        match tur {
            Some(Tur::Secici) if tamam => {
                secilen = secili(GetDlgItem(hwnd, ID_LIST));
                if secilen.is_empty() {
                    return; // bir şey seçilmeden "Ekle" kapatmaz
                }
            }
            Some(Tur::Not | Tur::Sifre) => sonuc = metin_al(GetDlgItem(hwnd, ID_EDIT)),
            _ => {}
        }
    }
    D.with(|d| {
        if let Some(d) = d.borrow_mut().as_mut() {
            d.bitti = true;
            d.tamam = tamam;
            d.metin = sonuc;
            if !secilen.is_empty() {
                d.secilen = secilen;
            }
        }
    });
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wp.0 & 0xffff) as i32;
            let kod = ((wp.0 >> 16) & 0xffff) as u32;
            match id {
                x if x == IDOK.0 => bitir(hwnd, true),
                x if x == IDCANCEL.0 => bitir(hwnd, false),
                ID_SHOW => {
                    // şifreyi göster / gizle
                    let e = GetDlgItem(hwnd, ID_EDIT);
                    let gizli = SendMessageW(e, EM_GETPASSWORDCHAR, WPARAM(0), LPARAM(0)).0 != 0;
                    SendMessageW(e, EM_SETPASSWORDCHAR, WPARAM(if gizli { 0 } else { '●' as usize }), LPARAM(0));
                    let _ = InvalidateRect(e, None, true);
                    let _ = SetWindowTextW(HWND(lp.0), if gizli { w!("Gizle") } else { w!("Göster") });
                }
                ID_BROWSE => {
                    if let Some(p) = dosya_sec(hwnd) {
                        D.with(|d| {
                            if let Some(d) = d.borrow_mut().as_mut() {
                                d.secilen = vec![p];
                                d.bitti = true;
                                d.tamam = true;
                            }
                        });
                    }
                }
                ID_SEARCH if kod == EN_CHANGE => doldur(GetDlgItem(hwnd, ID_LIST), &metin_al(HWND(lp.0))),
                ID_EDIT if kod == EN_CHANGE && D.with(|d| d.borrow().as_ref().map(|d| d.tur)) == Some(Tur::Not) => {
                    let t = metin_al(HWND(lp.0));
                    let s = wide(&format!("{} kelime · {}/{NOTE_MAX} karakter", t.split_whitespace().count(), t.chars().count()));
                    let _ = SetWindowTextW(GetDlgItem(hwnd, ID_INFO), PCWSTR(s.as_ptr()));
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_NOTIFY => {
            let h = &*(lp.0 as *const NMHDR);
            if h.idFrom == ID_LIST as usize && h.code == NM_DBLCLK {
                bitir(hwnd, true); // çift tıklama: ekle
            }
            LRESULT(0)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let dc = HDC(wp.0 as isize);
            SetTextColor(dc, COLORREF(0x00ffffff));
            SetBkColor(dc, FIELD);
            LRESULT(D.with(|d| d.borrow().as_ref().map(|d| d.br_field.0)).unwrap_or(0))
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let dc = HDC(wp.0 as isize);
            let hata = D.with(|d| d.borrow().as_ref().map(|d| d.tur)) == Some(Tur::Sifre)
                && GetDlgCtrlID(HWND(lp.0)) == ID_INFO
                && metin_al(HWND(lp.0)).starts_with("Şifre yanlış");
            SetTextColor(dc, if hata { COLORREF(0x00658aff) } else { COLORREF(0x00b8a69a) });
            SetBkColor(dc, BG);
            LRESULT(D.with(|d| d.borrow().as_ref().map(|d| d.br_bg.0)).unwrap_or(0))
        }
        WM_ERASEBKGND => {
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            if let Some(b) = D.with(|d| d.borrow().as_ref().map(|d| d.br_bg)) {
                FillRect(HDC(wp.0 as isize), &rc, b);
            }
            LRESULT(1)
        }
        WM_TIMER if wp.0 == T_IKON => {
            // her seferde birkaç simge; liste dizini = uygulama dizini, sırayla eklenir
            let Some((il, i, px)) = D.with(|d| d.borrow().as_ref().and_then(|d| d.ikon)) else { return LRESULT(0) };
            let yollar: Vec<String> = D.with(|d| d.borrow().as_ref().map(|d| d.uyg.iter().skip(i).take(6).map(|u| u.1.clone()).collect())).unwrap_or_default();
            if let Some((_, add)) = il_fn() {
                for p in &yollar {
                    let mut pend = false;
                    let bm = crate::ikon::get(p, px, true, &mut pend).and_then(|ik| hbitmap(ik.w, ik.h, &ik.bgra));
                    let bm = bm.or_else(|| hbitmap(px as u32, px as u32, &vec![0u8; (px * px * 4) as usize]));
                    if let Some(b) = bm {
                        add(il, b, HBITMAP(0));
                        let _ = DeleteObject(b);
                    }
                }
            }
            let son = yollar.len() < 6;
            D.with(|d| d.borrow_mut().as_mut().unwrap().ikon = Some((il, i + yollar.len(), px)));
            let _ = InvalidateRect(GetDlgItem(hwnd, ID_LIST), None, false);
            if son {
                let _ = KillTimer(hwnd, T_IKON);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            bitir(hwnd, false);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
