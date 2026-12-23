// Dinamik Ada v2.1
// Kendini kuran tek exe. İndirilen DinamikAda.exe çalıştırılınca kurulum penceresi açılır; kurulum
// kullanıcı klasörüne yapılır (yönetici izni gerekmez): %LOCALAPPDATA%\Programs\Dinamik Ada.
// Başlat menüsü kısayolu, "Uygulamalar"daki kaldırma kaydı ve (ayar açıksa) açılışta başlatma eklenir.
// Kaldırma: Ayarlar > Uygulamalar ya da `DinamikAda.exe --kaldir`.
use std::path::{Path, PathBuf};

use windows::core::{w, ComInterface, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE};
use windows::Win32::UI::Shell::{IShellLinkW, SHGetKnownFolderPath, ShellLink, FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, KNOWN_FOLDER_FLAG};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, FindWindowW, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE};

use crate::{veri, wide};

pub const EXE_ADI: &str = "DinamikAda.exe";
const KALDIR_ANAHTAR: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\DinamikAda");
const SIMGE: &[u8] = include_bytes!("../../DinamikAda.ico");
/// kurulumda eski yerden taşınan kişisel dosyalar
const VERILER: [&str; 5] = ["ada_ayar.json", "notlar.json", "kisayollar.json", "gorev_sabit.json", "kapsul.jpg"];

fn bilinen(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}

/// Kurulum klasörü (geliştirme: --kur-hedef <klasör>).
pub fn hedef() -> PathBuf {
    let args: Vec<String> = std::env::args().collect();
    if let Some(d) = args.iter().position(|a| a == "--kur-hedef").and_then(|i| args.get(i + 1)) {
        return PathBuf::from(d);
    }
    bilinen(&FOLDERID_LocalAppData).unwrap_or_default().join("Programs").join("Dinamik Ada")
}

fn ayni(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
    n(a) == n(b)
}

/// Bu exe kurulmadan (ör. İndirilenler'den) mi çalışıyor? Geliştirme derlemesi ve verisi yanında
/// duran eski/taşınabilir kurulumlar olduğu gibi çalışır.
pub fn kurulum_gerekli() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let Some(klasor) = exe.parent() else { return false };
    if exe.to_string_lossy().to_lowercase().contains("\\target\\") || klasor.join("ada_ayar.json").exists() {
        return false;
    }
    !ayni(klasor, &hedef())
}

pub fn kurulu_mu() -> bool {
    hedef().join(EXE_ADI).exists()
}

/// Çalışan Dinamik Ada'nın exe yolu ve süreç kimliği (çubuk ya da ada penceresinden).
fn calisan() -> Option<(PathBuf, u32)> {
    unsafe {
        let mut h = FindWindowW(w!("DinamikAda.GorevRs"), PCWSTR::null());
        if h.0 == 0 {
            h = FindWindowW(PCWSTR::null(), w!("DinamikAda.Ada"));
        }
        if h.0 == 0 {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        surec_yolu(pid).map(|p| (p, pid))
    }
}

fn surec_yolu(pid: u32) -> Option<PathBuf> {
    unsafe {
        let ph = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(ph, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(ph);
        ok.then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n as usize])))
    }
}

/// Bu exe'den açılmış ayarlar/karşılama pencerelerini kapatır (kaydedip çıkarlar) ve bekler:
/// ayrı süreç oldukları için açık kalırlarsa exe kilitli kalır.
fn pencereleri_kapat(exe: &Path) {
    unsafe extern "system" fn topla(h: HWND, l: LPARAM) -> BOOL {
        let v = &mut *(l.0 as *mut Vec<(HWND, u32)>);
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        // yalnızca başlıklı pencereler: winit'in başlıksız iç penceresi kapanırsa süreç hiç çıkamaz
        if pid != std::process::id() && IsWindowVisible(h).as_bool() && GetWindowTextLengthW(h) > 0 {
            v.push((h, pid));
        }
        true.into()
    }
    let mut v: Vec<(HWND, u32)> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(topla), LPARAM(&mut v as *mut _ as isize));
        v.retain(|&(_, pid)| surec_yolu(pid).is_some_and(|p| ayni(&p, exe)));
        // tutamaçlar kapatmadan önce: süreç kimliği yeniden kullanılamasın
        let surecler: Vec<_> = v.iter().filter_map(|&(_, pid)| OpenProcess(PROCESS_SYNCHRONIZE, false, pid).ok()).collect();
        for &(h, _) in &v {
            let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        for ph in surecler {
            WaitForSingleObject(ph, 5_000);
            let _ = CloseHandle(ph);
        }
    }
}

/// Çalışan kopyayı düzgünce kapatır (Windows görev çubuğu geri gelir) ve bitmesini bekler.
fn calisani_kapat() -> Option<PathBuf> {
    let (exe, pid) = calisan()?;
    let dir = exe.parent()?.to_path_buf();
    veri::update(&dir.join("ada_ayar.json"), "app_quit", serde_json::json!(true));
    unsafe {
        let h = FindWindowW(w!("DinamikAda.GorevRs"), PCWSTR::null());
        if h.0 != 0 {
            let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        if let Ok(ph) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(ph, 10_000);
            let _ = CloseHandle(ph);
        }
    }
    Some(exe)
}

/// Eski kurulum: çalışan kopyanın ya da başlangıç kaydının gösterdiği, verisi olan klasör.
fn eski_kurulum(calisan_exe: Option<&Path>) -> Option<PathBuf> {
    let run = kayit_oku(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), w!("DinamikAda")).map(|s| PathBuf::from(s.trim_matches('"')));
    [calisan_exe.map(Path::to_path_buf), run]
        .into_iter()
        .flatten()
        .find(|e| e.parent().is_some_and(|d| d.join("ada_ayar.json").exists() && !ayni(d, &hedef())))
}

fn kayit_oku(kok: HKEY, anahtar: PCWSTR, ad: PCWSTR) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut n = (buf.len() * 2) as u32;
    unsafe { RegGetValueW(kok, anahtar, ad, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut n)) }
        .is_ok()
        .then(|| String::from_utf16_lossy(&buf[..(n as usize / 2).saturating_sub(1)]))
}

fn kayit_yaz(ad: &str, deger: &str) {
    let (a, v) = (wide(ad), wide(deger));
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, KALDIR_ANAHTAR, PCWSTR(a.as_ptr()), REG_SZ.0, Some(v.as_ptr() as _), (v.len() * 2) as u32);
    }
}

fn kayit_dword(ad: &str, deger: u32) {
    let a = wide(ad);
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, KALDIR_ANAHTAR, PCWSTR(a.as_ptr()), REG_DWORD.0, Some(&deger as *const u32 as _), 4);
    }
}

fn kisayol(lnk: &Path, exe: &Path, simge: &Path) -> bool {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(sl) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { return false };
        let _ = sl.SetPath(&HSTRING::from(exe.as_os_str()));
        if let Some(d) = exe.parent() {
            let _ = sl.SetWorkingDirectory(&HSTRING::from(d.as_os_str()));
        }
        let _ = sl.SetDescription(w!("Dinamik Ada: ada, görev çubuğu ve masaüstü saati"));
        let _ = sl.SetIconLocation(&HSTRING::from(simge.as_os_str()), 0);
        let Ok(pf) = sl.cast::<IPersistFile>() else { return false };
        pf.Save(&HSTRING::from(lnk.as_os_str()), true).is_ok()
    }
}

fn baslat_kisayolu() -> Option<PathBuf> {
    Some(bilinen(&FOLDERID_Programs)?.join("Dinamik Ada.lnk"))
}

fn masaustu_kisayolu() -> Option<PathBuf> {
    Some(bilinen(&FOLDERID_Desktop)?.join("Dinamik Ada.lnk"))
}

pub struct Secim {
    pub baslat_menusu: bool,
    pub masaustu: bool,
}

/// Kurar ya da günceller; kurulu exe'nin yolunu döner. `bildir` ilerleme yazısı alır.
pub fn kur(sec: &Secim, bildir: &dyn Fn(&str)) -> Result<PathBuf, String> {
    let kendi = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = hedef();
    let exe = dir.join(EXE_ADI);
    // deneme (--kur-hedef): çalışan uygulamaya dokunma
    let deneme = std::env::args().any(|a| a == "--kur-hedef");
    if !deneme {
        bildir("Çalışan Dinamik Ada kapatılıyor…");
    }
    let calisan_exe = if deneme { None } else { calisani_kapat() };
    // veriler taşınmadan önce: açık ayarlar penceresi son değişiklikleri yazsın
    if let Some(e) = &calisan_exe {
        pencereleri_kapat(e);
    }
    pencereleri_kapat(&exe);
    let eski = eski_kurulum(calisan_exe.as_deref());
    bildir("Dosyalar kopyalanıyor…");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;
    let mut son_hata = String::new();
    // kapanan sürecin dosyası birkaç saniye kilitli kalabilir (antivirüs taraması vb.)
    for _ in 0..20 {
        match std::fs::copy(&kendi, &exe) {
            Ok(_) => {
                son_hata.clear();
                break;
            }
            Err(e) => {
                son_hata = e.to_string();
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        }
    }
    if !son_hata.is_empty() {
        return Err(format!("Program kopyalanamadı: {son_hata}"));
    }
    let simge = dir.join("DinamikAda.ico");
    let _ = std::fs::write(&simge, SIMGE);
    // önceki kurulumun ayarları, notları ve sabitleri (ilk kurulumda)
    if let Some(eski_exe) = &eski {
        if !dir.join("ada_ayar.json").exists() {
            bildir("Ayarların taşınıyor…");
            let eski_dir = eski_exe.parent().unwrap_or(Path::new(""));
            let (eski_yol, yeni_yol) = (eski_exe.to_string_lossy().replace('\\', "\\\\"), exe.to_string_lossy().replace('\\', "\\\\"));
            for f in VERILER {
                let kaynak = eski_dir.join(f);
                if !kaynak.exists() {
                    continue;
                }
                if f.ends_with(".json") {
                    // sabitlerde eski exe'nin yolu varsa yenisini göster
                    if let Ok(t) = std::fs::read_to_string(&kaynak) {
                        let _ = std::fs::write(dir.join(f), t.replace(&eski_yol, &yeni_yol));
                        continue;
                    }
                }
                let _ = std::fs::copy(&kaynak, dir.join(f));
            }
        }
    }
    // kapatırken yazılan kapanma isteği yeni kurulumu kapatmasın
    veri::update(&dir.join("ada_ayar.json"), "app_quit", serde_json::Value::Null);
    bildir("Kısayollar ekleniyor…");
    if !deneme {
        if let Some(l) = baslat_kisayolu() {
            if sec.baslat_menusu {
                kisayol(&l, &exe, &simge);
            } else {
                let _ = std::fs::remove_file(l);
            }
        }
        if let Some(l) = masaustu_kisayolu() {
            if sec.masaustu {
                kisayol(&l, &exe, &simge);
            } else {
                let _ = std::fs::remove_file(l);
            }
        }
        // Ayarlar > Uygulamalar'daki kayıt
        let e = exe.to_string_lossy();
        kayit_yaz("DisplayName", "Dinamik Ada");
        kayit_yaz("DisplayVersion", env!("CARGO_PKG_VERSION"));
        kayit_yaz("Publisher", "Dinamik Ada");
        kayit_yaz("DisplayIcon", &simge.to_string_lossy());
        kayit_yaz("InstallLocation", &dir.to_string_lossy());
        kayit_yaz("UninstallString", &format!("\"{e}\" --kaldir"));
        kayit_dword("NoModify", 1);
        kayit_dword("NoRepair", 1);
        kayit_dword("EstimatedSize", (std::fs::metadata(&exe).map(|m| m.len()).unwrap_or(0) / 1024) as u32);
    }
    Ok(exe)
}

/// Kaldırma: uygulamayı kapatır, kısayolları ve kayıtları siler; dosyaları geçici klasördeki bir
/// kopya siler (çalışan exe kendini silemez). veriler: ayarlar ve notlar da silinsin mi.
pub fn kaldir(veriler: bool) -> Result<(), String> {
    let kendi = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = kendi.parent().ok_or("klasör yok")?.to_path_buf();
    // deneme (--kur-hedef): yalnızca dosyalar; çalışan uygulama, kısayollar ve kayıtlar kalır
    if !std::env::args().any(|a| a == "--kur-hedef") {
        calisani_kapat();
        for l in [baslat_kisayolu(), masaustu_kisayolu()].into_iter().flatten() {
            let _ = std::fs::remove_file(l);
        }
        unsafe {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), w!("DinamikAda"));
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, KALDIR_ANAHTAR);
        }
    }
    pencereleri_kapat(&kendi);
    let gecici = std::env::temp_dir().join("DinamikAda_kaldir.exe");
    std::fs::copy(&kendi, &gecici).map_err(|e| e.to_string())?;
    use std::os::windows::process::CommandExt;
    std::process::Command::new(&gecici)
        .arg("--kaldir-son")
        .arg(&dir)
        .arg(if veriler { "1" } else { "0" })
        .arg(std::process::id().to_string())
        .creation_flags(0x08000000)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Geçici kopyada: kaldıran süreç bitince kurulum klasörünü temizler, sonra kendini siler.
pub fn kaldir_son(args: &[String]) {
    let (Some(dir), Some(veriler), Some(pid)) = (args.first(), args.get(1), args.get(2).and_then(|p| p.parse::<u32>().ok())) else { return };
    let dir = PathBuf::from(dir);
    unsafe {
        if let Ok(ph) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(ph, 15_000);
            let _ = CloseHandle(ph);
        }
    }
    // yalnızca bizim dosyalarımız: başka bir şey konduysa klasör kalır
    let mut sil: Vec<PathBuf> = vec![dir.join(EXE_ADI), dir.join("DinamikAda.ico"), dir.join("gorev_rs.log"), dir.join("gorev_snapshot.bin")];
    if veriler == "1" {
        sil.extend(VERILER.iter().map(|f| dir.join(f)));
    }
    let _ = std::fs::remove_dir_all(dir.join("simge_onbellek")); // önbellek
    for _ in 0..20 {
        sil.retain(|p| p.exists() && std::fs::remove_file(p).is_err());
        if sil.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    let _ = std::fs::remove_dir(&dir); // boşsa
    // kendini sil: bu süreç bitince gizli bir komut satırı dosyayı siler (yönetici izni gerekmez)
    if let Ok(k) = std::env::current_exe() {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("cmd")
            .raw_arg(format!("/c ping -n 3 127.0.0.1 >nul & del /f /q \"{}\"", k.display()))
            .creation_flags(0x08000000)
            .spawn();
    }
}
