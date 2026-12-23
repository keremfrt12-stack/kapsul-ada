// Dinamik Ada v2.1
// Ayarlar uygulaması (Slint, arayüz ui/ayarlar.slint). Ayarlar ada_ayar.json'a, notlar notlar.json'a,
// görev çubuğu sabitleri gorev_sabit.json'a yazılır; ada ve çubuk dosyaları izleyip 1-2 sn'de uygular.
// Python: ada_ayarlari.py.
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use serde_json::{json, Value};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, Timer, TimerMode, VecModel};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE, WM_CLOSE};

use crate::{logolar, veri};

slint::include_modules!();

const NOTE_MAX: usize = 6000;
const PENCERE: PCWSTR = w!("Dinamik Ada Ayarları");

const ALL_TABS: [(&str, &str); 8] = [
    ("main", "Ana sayfa (saat, hava, müzik)"),
    ("sys", "Sistem durumu"),
    ("apps", "Uygulamalar"),
    ("pomo", "Pomodoro ve notlar"),
    ("clip", "Pano geçmişi"),
    ("vol", "Ses karıştırıcı"),
    ("quick", "Hızlı ayarlar (parlaklık, Wi-Fi, Bluetooth, güç modu)"),
    ("notif", "Bildirim geçmişi (görev çubuğunda saate tıklayınca da açılır)"),
];

/// Arama için her sayfadaki yazılar (sayfa başlığı, satır başlıkları, açıklamalar).
const ARAMA: [&str; 8] = [
    "Genel Adanın davranışı ve çalışma durumu Davranış Tam ekranda gizle Oyun ya da tam ekran videoda ada kendiliğinden gizlenir Bildirim süresi Ada konumu Üst ortaya al Windows açılınca başlat Ada uygulaması Başlat Yeniden başlat Kapat",
    "Pomodoro Odak ve mola süreleri ile bitiş melodisi Odak süresi Mola süresi Bitiş melodisi Melodi testi Melodiyi dene",
    "Notlar Adadaki Pomodoro sayfasında görünen hızlı notlar Yeni not Tamamlandı Notu sil",
    "Görünüm Adanın camı, şekli ve albüm kapağı renkleri Önizleme Cam koyuluğu Ada şekli Kapsül Çentik Köşe yuvarlaklığı Açılışta merhaba hoşgeldin Albüm rengi Albüm rengini yansıt Renk yoğunluğu",
    "Hava durumu Meteoroloji MGM Konum Otomatik Elle İl ve ilçe Yenileme aralığı",
    "Sekmeler Adada hangi sayfaların görüneceğini ve sırasını seç Ana sayfa Sistem durumu Uygulamalar Pomodoro Pano geçmişi Ses karıştırıcı Hızlı ayarlar Bildirim geçmişi",
    "Görev çubuğu Windows görev çubuğunu gizle Otomatik gizle Başlat simgesi Windows 11 10 7 Vista XP Sabitlenen uygulamalar Uygulama ekle Windows görev çubuğundan al Kaldır",
    "Masaüstü saati Duvar kâğıdı Boyut Konum Konumu sıfırla Bileşenler Hava durumu Sistem kartı",
];

/// Türkçe büyük/küçük harf ve şapka farkını yok say (Python: fold).
fn katla(t: &str) -> String {
    t.replace('İ', "i").replace('I', "ı").to_lowercase().replace('â', "a").replace('î', "i").replace('û', "u")
}

struct Durum {
    dir: PathBuf,
    notlar: Vec<(String, bool)>,
    notlar_mtime: u64,
    notlar_kirli: bool,
    sekmeler: Vec<(String, bool)>,
    sabitler: Vec<String>,
    silinen: Option<(usize, (String, bool))>,
    ayar_kirli: bool,
}

type D = Rc<RefCell<Durum>>;

fn prefs_yolu(dir: &Path) -> PathBuf {
    dir.join("ada_ayar.json")
}

/// Önceden çarpılmış BGRA -> Slint görüntüsü
fn bgra_resim(w: u32, h: u32, px: &[u8]) -> Image {
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    for (d, s) in buf.make_mut_slice().iter_mut().zip(px.chunks_exact(4)) {
        *d = Rgba8Pixel { r: s[2], g: s[1], b: s[0], a: s[3] };
    }
    Image::from_rgba8_premultiplied(buf)
}

fn ac_mi_ada() -> bool {
    unsafe { FindWindowW(PCWSTR::null(), w!("DinamikAda.Ada")).0 != 0 }
}

fn ac_mi_cubuk() -> bool {
    unsafe { FindWindowW(w!("DinamikAda.GorevRs"), PCWSTR::null()).0 != 0 }
}

/// Uygulamayı başlatır: çubuk adayı (ve masaüstü saati için Python sürecini) kendisi açar.
fn uygulamayi_baslat() -> bool {
    std::env::current_exe().ok().is_some_and(|exe| {
        use std::os::windows::process::CommandExt;
        std::process::Command::new(exe).creation_flags(0x08000000).spawn().is_ok()
    })
}

pub fn calistir(dir: PathBuf) {
    // zaten açıksa öne getir
    unsafe {
        let h = FindWindowW(PCWSTR::null(), PENCERE);
        if h.0 != 0 {
            let _ = ShowWindow(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
            return;
        }
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    crate::ikon::init(&dir);
    let Ok(ui) = Ayarlar::new() else { return };
    let p = veri::read_json(&prefs_yolu(&dir)).unwrap_or(json!({}));
    let d: D = Rc::new(RefCell::new(Durum {
        dir: dir.clone(),
        notlar: Vec::new(),
        notlar_mtime: 0,
        notlar_kirli: false,
        sekmeler: Vec::new(),
        sabitler: Vec::new(),
        silinen: None,
        ayar_kirli: false,
    }));
    yukle(&ui, &d, &p);
    baglan(&ui, &d);
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--sayfa").and_then(|i| args.get(i + 1)) {
        let ad = katla(i);
        if let Some(n) = ui.get_sayfalar().iter().position(|s| katla(&s) == ad) {
            ui.set_sayfa(n as i32);
        }
    }
    // canlı durum (ada / çubuk) ve dışarıdan değişen notlar
    let izle = Timer::default();
    {
        let (w, d) = (ui.as_weak(), d.clone());
        izle.start(TimerMode::Repeated, Duration::from_millis(1500), move || {
            let Some(ui) = w.upgrade() else { return };
            ui.set_ada_calisiyor(ac_mi_ada());
            ui.set_cubuk_calisiyor(ac_mi_cubuk());
            notlar_dosyasi(&ui, &d);
        });
    }
    ui.set_ada_calisiyor(ac_mi_ada());
    ui.set_cubuk_calisiyor(ac_mi_cubuk());
    pencere_hazirla(PENCERE);
    let _ = ui.run();
    // kapanırken bekleyen kayıtlar (değişiklik yoksa dosyaya dokunma)
    if d.borrow().ayar_kirli {
        kaydet(&ui, &d);
    }
    if d.borrow().notlar_kirli {
        notlar_kaydet(&ui, &d);
    }
}

/// Pencere açılınca: Windows'un başlık çubuğu da koyu olsun, pencere ekranda ortalansın.
fn pencere_hazirla(baslik: PCWSTR) {
    let baslik = baslik.0 as usize;
    Timer::single_shot(Duration::from_millis(50), move || unsafe {
        let h = FindWindowW(PCWSTR::null(), PCWSTR(baslik as *const u16));
        if h.0 != 0 {
            let koyu = BOOL(1);
            let _ = DwmSetWindowAttribute(h, DWMWINDOWATTRIBUTE(20), &koyu as *const _ as _, 4);
            ortala(h);
            let _ = SetForegroundWindow(h);
        }
    });
}

/// İlk açılış karşılaması: Windows ile başlama, görev çubuğu ve ada şekli. Kapatmak da "Başla" sayılır.
pub fn karsilama(dir: PathBuf) {
    const BASLIK: PCWSTR = w!("Dinamik Ada'ya hoş geldin");
    unsafe {
        let h = FindWindowW(PCWSTR::null(), BASLIK);
        if h.0 != 0 {
            let _ = SetForegroundWindow(h);
            return;
        }
    }
    let Ok(ui) = Karsilama::new() else { return };
    let yol = prefs_yolu(&dir);
    let p = veri::read_json(&yol).unwrap_or(json!({}));
    let b = |k: &str| p.get(k).and_then(|x| x.as_bool()).unwrap_or(true);
    ui.set_autostart(b("autostart"));
    ui.set_cubuk(b("taskbar_on"));
    ui.set_centik(p.get("shape").and_then(|x| x.as_str()) == Some("notch"));
    ui.on_bitti(|| {
        let _ = slint::quit_event_loop();
    });
    pencere_hazirla(BASLIK);
    let _ = ui.run();
    veri::update_many(
        &yol,
        vec![
            ("autostart".into(), json!(ui.get_autostart())),
            ("taskbar_on".into(), json!(ui.get_cubuk())),
            ("shape".into(), json!(if ui.get_centik() { "notch" } else { "capsule" })),
            ("welcome_done".into(), json!(true)),
        ],
    );
}

/// Pencereyi bulunduğu ekranın çalışma alanına sığdırıp ortalar (Windows bazen ekranın altına taşırıyor).
unsafe fn ortala(h: windows::Win32::Foundation::HWND) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let mut r = RECT::default();
    if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() || GetWindowRect(h, &mut r).is_err() {
        return;
    }
    let a = mi.rcWork;
    let w = (r.right - r.left).min(a.right - a.left);
    let hh = (r.bottom - r.top).min(a.bottom - a.top);
    let _ = SetWindowPos(h, None, a.left + (a.right - a.left - w) / 2, a.top + (a.bottom - a.top - hh) / 2, w, hh, SWP_NOZORDER | SWP_NOACTIVATE);
}

fn yukle(ui: &Ayarlar, d: &D, p: &Value) {
    let b = |k: &str, v: bool| p.get(k).and_then(|x| x.as_bool()).unwrap_or(v);
    let i = |k: &str, v: i64, lo: i64, hi: i64| p.get(k).and_then(|x| x.as_f64()).map(|x| x as i64).unwrap_or(v).clamp(lo, hi) as i32;
    let yuzde = |k: &str, v: f64, lo: i32, hi: i32| (p.get(k).and_then(|x| x.as_f64()).unwrap_or(v) * 100.0).round().clamp(lo as f64, hi as f64) as i32;
    ui.set_autohide(b("autohide", true));
    ui.set_notif_seconds(i("notif_seconds", 20, 3, 120));
    ui.set_autostart(b("autostart", true));
    ui.set_pomo_focus(i("pomo_focus_min", 25, 1, 180));
    ui.set_pomo_break(i("pomo_break_min", 5, 1, 60));
    ui.set_pomo_sound(b("pomo_sound", true));
    ui.set_tint(yuzde("glass_tint", 0.5, 15, 95));
    ui.set_centik(p.get("shape").and_then(|x| x.as_str()) == Some("notch"));
    ui.set_radius(i("corner_radius", 26, 8, 40));
    ui.set_greet(b("greet_on", true));
    ui.set_accent(b("accent", true));
    ui.set_accent_strength(yuzde("accent_strength", 0.85, 10, 100));
    ui.set_otomatik_konum(b("auto_location", true));
    if let Some(pl) = p.get("place").and_then(|x| x.as_array()).filter(|a| a.len() == 2) {
        ui.set_il(pl[0].as_str().unwrap_or("").into());
        ui.set_ilce(pl[1].as_str().unwrap_or("").into());
    }
    ui.set_hava_dk(i("weather_minutes", 15, 1, 100));
    ui.set_hide_native(b("taskbar_hide_native", false));
    ui.set_tb_autohide(b("taskbar_autohide", true));
    ui.set_desk_on(b("desk_on", true));
    ui.set_desk_scale(yuzde("desk_scale", 1.0, 60, 160));
    ui.set_desk_weather(b("desk_weather", true));
    ui.set_desk_system(b("desk_system", false));

    // sekmeler: kayıtlı sıra, kalanlar sonda; ana sayfa hep açık
    let kayitli: Option<Vec<String>> = p.get("tabs").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect());
    let mut sira: Vec<String> = match &kayitli {
        Some(k) => k.iter().filter(|x| ALL_TABS.iter().any(|t| t.0 == x.as_str())).cloned().collect(),
        None => ALL_TABS.iter().map(|t| t.0.to_string()).collect(),
    };
    if !sira.iter().any(|x| x == "main") {
        sira.insert(0, "main".into());
    }
    for t in ALL_TABS {
        if !sira.iter().any(|x| x == t.0) {
            sira.push(t.0.into());
        }
    }
    d.borrow_mut().sekmeler = sira
        .into_iter()
        .map(|k| {
            let on = k == "main" || kayitli.as_ref().is_none_or(|v| v.contains(&k));
            (k, on)
        })
        .collect();
    sekmeleri_goster(ui, d);

    // Başlat logoları
    let cur = p.get("start_logo").and_then(|x| x.as_str()).unwrap_or(logolar::DEFAULT);
    let px = 80;
    let logos: Vec<LogoSecim> = logolar::LOGOS
        .iter()
        .map(|(k, ad)| LogoSecim {
            resim: logolar::ciz_px(k, px).map(|b| bgra_resim(px, px, &b)).unwrap_or_default(),
            ad: (*ad).into(),
        })
        .collect();
    ui.set_logolar(ModelRc::new(VecModel::from(logos)));
    ui.set_logo(logolar::LOGOS.iter().position(|(k, _)| *k == cur).unwrap_or(0) as i32);

    // önizleme duvarı: klasördeki kapsul.jpg (yoksa çizilmiş gökyüzü kalır)
    if let Some(g) = std::fs::read(d.borrow().dir.join("kapsul.jpg")).ok().and_then(|b| crate::ada::resim::olcekli(&b, 280).ok()) {
        ui.set_duvar(bgra_resim(g.w, g.h, &g.px));
    }

    notlar_oku(d);
    notlari_goster(ui, d, -1);
    sabitleri_oku(ui, d, -1);
}

/// Arayüzdeki değerler -> ada_ayar.json (yalnızca bu anahtarlar; konum gibi diğerleri korunur).
fn kaydet(ui: &Ayarlar, d: &D) {
    d.borrow_mut().ayar_kirli = false;
    let dd = d.borrow();
    let auto = ui.get_otomatik_konum();
    let (il, ilce) = (ui.get_il().trim().to_string(), ui.get_ilce().trim().to_string());
    let tabs: Vec<String> = dd.sekmeler.iter().filter(|t| t.1).map(|t| t.0.clone()).collect();
    let logo = logolar::LOGOS.get(ui.get_logo() as usize).map(|l| l.0).unwrap_or(logolar::DEFAULT);
    let kv = vec![
        ("autohide", json!(ui.get_autohide())),
        ("notif_seconds", json!(ui.get_notif_seconds())),
        ("pomo_focus_min", json!(ui.get_pomo_focus())),
        ("pomo_break_min", json!(ui.get_pomo_break())),
        ("pomo_sound", json!(ui.get_pomo_sound())),
        ("glass_tint", json!(ui.get_tint() as f64 / 100.0)),
        ("accent", json!(ui.get_accent())),
        ("greet_on", json!(ui.get_greet())),
        ("start_logo", json!(logo)),
        ("shape", json!(if ui.get_centik() { "notch" } else { "capsule" })),
        ("corner_radius", json!(ui.get_radius())),
        ("desk_on", json!(ui.get_desk_on())),
        ("desk_weather", json!(ui.get_desk_weather())),
        ("desk_system", json!(ui.get_desk_system())),
        ("desk_scale", json!(ui.get_desk_scale() as f64 / 100.0)),
        ("accent_strength", json!(ui.get_accent_strength() as f64 / 100.0)),
        ("auto_location", json!(auto)),
        ("weather_minutes", json!(ui.get_hava_dk())),
        ("place", if auto || il.is_empty() { Value::Null } else { json!([il.clone(), if ilce.is_empty() { il } else { ilce }]) }),
        ("tabs", json!(tabs)),
        ("taskbar_hide_native", json!(ui.get_hide_native())),
        ("taskbar_autohide", json!(ui.get_tb_autohide())),
        ("autostart", json!(ui.get_autostart())),
    ];
    veri::update_many(&prefs_yolu(&dd.dir), kv.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
}

fn prefs_yaz(d: &D, k: &str, v: Value) {
    veri::update(&prefs_yolu(&d.borrow().dir), k, v);
}

/// Durum satırında kısa bir bildirim, 2,6 sn sonra varsayılan yazıya döner.
fn bildir(ui: &Ayarlar, t: &str) {
    thread_local! { static ZAMAN: Timer = Timer::default(); }
    ui.set_durum(format!("✓  {t}").into());
    let w = ui.as_weak();
    ZAMAN.with(|z| {
        z.start(TimerMode::SingleShot, Duration::from_millis(2600), move || {
            if let Some(ui) = w.upgrade() {
                ui.set_durum("Değişiklikler otomatik kaydedilir. Ada açıksa 1-2 saniyede uygulanır.".into());
            }
        })
    });
}

// ---------------- sekmeler ----------------
fn sekmeleri_goster(ui: &Ayarlar, d: &D) {
    let v: Vec<SekmeSatir> = d
        .borrow()
        .sekmeler
        .iter()
        .map(|(k, on)| SekmeSatir {
            anahtar: k.into(),
            ad: ALL_TABS.iter().find(|t| t.0 == k).map(|t| t.1).unwrap_or("").into(),
            acik: *on,
        })
        .collect();
    ui.set_sekmeler(ModelRc::new(VecModel::from(v)));
}

// ---------------- notlar ----------------
fn notlar_yolu(d: &D) -> PathBuf {
    d.borrow().dir.join("notlar.json")
}

fn notlar_oku(d: &D) {
    let p = notlar_yolu(d);
    let v = veri::read_json(&p).and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let mut dd = d.borrow_mut();
    dd.notlar = v
        .iter()
        .map(|n| (n.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string(), n.get("done").and_then(|x| x.as_bool()).unwrap_or(false)))
        .collect();
    dd.notlar_mtime = veri::mtime(&p);
}

fn not_etiketi(t: &str, bitti: bool) -> String {
    let ilk: String = t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(34).collect();
    let ilk = if ilk.is_empty() { "(boş not)".to_string() } else { ilk };
    if bitti { format!("✓  {ilk}") } else { ilk }
}

fn notlari_goster(ui: &Ayarlar, d: &D, sec: i32) {
    let v: Vec<NotSatir> = d.borrow().notlar.iter().map(|(t, b)| NotSatir { etiket: not_etiketi(t, *b).into() }).collect();
    let n = v.len() as i32;
    ui.set_notlar(ModelRc::new(VecModel::from(v)));
    not_sec(ui, d, if sec < n { sec } else { -1 });
}

fn not_bilgisi(t: &str) -> String {
    format!("{} kelime · {}/{NOTE_MAX} karakter", t.split_whitespace().count(), t.chars().count())
}

fn not_sec(ui: &Ayarlar, d: &D, i: i32) {
    ui.set_not_secili(i);
    let n = (i >= 0).then(|| d.borrow().notlar.get(i as usize).cloned()).flatten();
    match n {
        Some((t, b)) => {
            ui.set_not_bilgi(not_bilgisi(&t).into());
            ui.set_not_metni(t.into());
            ui.set_not_bitti(b);
        }
        None => {
            ui.set_not_secili(-1);
            ui.set_not_metni(SharedString::new());
            ui.set_not_bitti(false);
            ui.set_not_bilgi(SharedString::new());
        }
    }
}

fn notlar_kaydet(ui: &Ayarlar, d: &D) {
    let p = notlar_yolu(d);
    let v: Vec<Value> = d.borrow().notlar.iter().map(|(t, b)| json!({"text": t, "done": b})).collect();
    veri::write_json(&p, &Value::Array(v));
    let mut dd = d.borrow_mut();
    dd.notlar_mtime = veri::mtime(&p);
    dd.notlar_kirli = false;
    drop(dd);
    bildir(ui, "Not kaydedildi");
}

/// Ada bir notu işaretlediyse ya da sildiyse burada da güncelle (yazarken dokunma).
fn notlar_dosyasi(ui: &Ayarlar, d: &D) {
    let p = notlar_yolu(d);
    {
        let dd = d.borrow();
        if dd.notlar_kirli || veri::mtime(&p) == dd.notlar_mtime {
            return;
        }
    }
    notlar_oku(d);
    notlari_goster(ui, d, ui.get_not_secili());
}

// ---------------- sabitlenen uygulamalar ----------------
fn sabitler_yolu(d: &D) -> PathBuf {
    d.borrow().dir.join("gorev_sabit.json")
}

fn uyg_adi(p: &str) -> String {
    let ad = crate::sistem::display_name(p).unwrap_or_else(|| {
        Path::new(p).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string())
    });
    let magaza = p.to_lowercase().starts_with("shell:appsfolder\\");
    if !magaza && !Path::new(p).exists() { format!("{ad}  (bulunamadı)") } else { ad }
}

fn sabitleri_oku(ui: &Ayarlar, d: &D, sec: i32) {
    let p = sabitler_yolu(d);
    let v: Vec<String> = veri::read_json(&p).and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())).unwrap_or_default();
    let satirlar: Vec<SabitSatir> = v
        .iter()
        .map(|p| {
            let mut pend = false;
            let simge = crate::ikon::get(p, 48, true, &mut pend).map(|ik| bgra_resim(ik.w, ik.h, &ik.bgra)).unwrap_or_default();
            SabitSatir { simge, ad: uyg_adi(p).into(), yol: p.into() }
        })
        .collect();
    let n = satirlar.len() as i32;
    d.borrow_mut().sabitler = v;
    ui.set_sabitler(ModelRc::new(VecModel::from(satirlar)));
    ui.set_sabit_secili(if sec < n { sec } else { n - 1 });
}

fn sabitleri_yaz(ui: &Ayarlar, d: &D, v: Vec<String>, sec: i32, mesaj: &str) {
    veri::write_json(&sabitler_yolu(d), &json!(v));
    sabitleri_oku(ui, d, sec);
    bildir(ui, mesaj);
}

/// İki sabit listesini, aynı uygulamayı iki kez koymadan birleştirir.
fn birlestir(ilk: &[String], sonra: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for p in ilk.iter().chain(sonra) {
        let k = crate::pencere::app_key(p);
        if !k.is_empty() && !keys.contains(&k) {
            keys.push(k);
            out.push(p.clone());
        }
    }
    out
}

/// Windows görev çubuğuna sabitlenenler, Windows'taki sırasıyla (Python: native_pins).
fn windows_sabitleri() -> Vec<String> {
    let klasor = PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    let mut dosyalar: Vec<(String, String)> = std::fs::read_dir(&klasor)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let ad = e.file_name().to_string_lossy().to_lowercase();
                    ad.ends_with(".lnk").then(|| (ad, e.path().to_string_lossy().into_owned()))
                })
                .collect()
        })
        .unwrap_or_default();
    dosyalar.sort();
    // sıra: Taskband\Favorites bloğundaki adların geçtiği yer
    let blob = kayit_ikili(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband", "Favorites");
    let mut metin = String::new();
    for off in 0..2 {
        if blob.len() > off {
            let u: Vec<u16> = blob[off..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            metin.push_str(&String::from_utf16_lossy(&u));
            metin.push('\u{0}');
        }
    }
    let kucuk = metin.to_lowercase();
    let mut bulunan: Vec<(usize, String)> = Vec::new();
    for (ad, yol) in &dosyalar {
        if let Some(i) = kucuk.find(ad.as_str()) {
            bulunan.push((i, yol.clone()));
        }
    }
    // Store uygulamaları: paket_13karakter!Uygulama
    let ok = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_');
    let karakterler: Vec<(usize, char)> = metin.char_indices().collect();
    for (n, &(i, c)) in karakterler.iter().enumerate() {
        if c != '!' {
            continue;
        }
        let mut a = n;
        while a > 0 && ok(karakterler[a - 1].1) {
            a -= 1;
        }
        let mut b = n + 1;
        while b < karakterler.len() && ok(karakterler[b].1) {
            b += 1;
        }
        let sol: String = karakterler[a..n].iter().map(|x| x.1).collect();
        let sag: String = karakterler[n + 1..b].iter().map(|x| x.1).collect();
        let aile = sol.rsplit('_').next().unwrap_or("");
        if sol.contains('_') && aile.len() == 13 && aile.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) && !sag.is_empty() {
            let p = format!("shell:AppsFolder\\{sol}!{sag}");
            if !bulunan.iter().any(|x| x.1 == p) {
                bulunan.push((i, p));
            }
        }
    }
    bulunan.sort_by_key(|x| x.0);
    let mut out: Vec<String> = bulunan.into_iter().map(|x| x.1).collect();
    for (_, yol) in dosyalar {
        if !out.contains(&yol) {
            out.push(yol); // blokta bulunamayan kısayollar sona
        }
    }
    out
}

fn kayit_ikili(anahtar: &str, deger: &str) -> Vec<u8> {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY};
    let (k, v) = (crate::wide(anahtar), crate::wide(deger));
    let mut n = 0u32;
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_BINARY, None, None, Some(&mut n)).is_err() {
            return Vec::new();
        }
        let mut b = vec![0u8; n as usize];
        if RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).is_err() {
            return Vec::new();
        }
        b.truncate(n as usize);
        b
    }
}

fn melodi() {
    std::thread::spawn(|| {
        for (f, ms) in [(880, 180), (1175, 180), (1568, 380)] {
            unsafe {
                let _ = windows::Win32::System::Diagnostics::Debug::Beep(f, ms);
            }
        }
    });
}

/// Uygulamayı düzgünce kapat: Python süreci app_quit'i görür, çubuğu kapatır (çubuk Windows çubuğunu
/// geri getirir). Python yoksa çubuğa doğrudan kapan denir.
fn uygulamayi_kapat(d: &D) {
    prefs_yaz(d, "app_quit", json!(true));
    unsafe {
        let h = FindWindowW(w!("DinamikAda.GorevRs"), PCWSTR::null());
        if h.0 != 0 {
            let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

fn baglan(ui: &Ayarlar, d: &D) {
    // ayar değişince 250 ms bekleyip kaydet (kaydırıcı sürüklenirken her adımda yazmasın)
    let kayit = Rc::new(Timer::default());
    {
        let (w, d, t) = (ui.as_weak(), d.clone(), kayit.clone());
        ui.on_degisti(move || {
            d.borrow_mut().ayar_kirli = true;
            let (w, d) = (w.clone(), d.clone());
            t.start(TimerMode::SingleShot, Duration::from_millis(250), move || {
                if let Some(ui) = w.upgrade() {
                    kaydet(&ui, &d);
                    bildir(&ui, "Kaydedildi");
                }
            });
        });
    }
    {
        let w = ui.as_weak();
        ui.on_ara(move |t| {
            let Some(ui) = w.upgrade() else { return };
            let q = katla(t.trim());
            let gor: Vec<bool> = ARAMA.iter().map(|s| q.is_empty() || katla(s).contains(&q)).collect();
            let ilk = gor.iter().position(|&g| g);
            ui.set_sonuc_yok(!q.is_empty() && ilk.is_none());
            let cur = ui.get_sayfa() as usize;
            if let Some(i) = ilk {
                if !gor.get(cur).copied().unwrap_or(false) {
                    ui.set_sayfa(i as i32); // açık sayfada yoksa ilk bulunana geç
                }
            }
            ui.set_gorunen(ModelRc::new(VecModel::from(gor)));
        });
    }
    {
        let (w, d) = (ui.as_weak(), d.clone());
        ui.on_konum_sifirla(move || {
            prefs_yaz(&d, "reset_pos", json!(true));
            if let Some(ui) = w.upgrade() {
                bildir(&ui, "Ada üst ortaya taşınacak");
            }
        });
    }
    {
        let (w, d) = (ui.as_weak(), d.clone());
        ui.on_saat_sifirla(move || {
            prefs_yaz(&d, "desk_pos", Value::Null);
            if let Some(ui) = w.upgrade() {
                bildir(&ui, "Saat varsayılan yerine döndü");
            }
        });
    }
    ui.on_melodi(melodi);
    {
        let w = ui.as_weak();
        ui.on_ada_baslat(move || {
            if let Some(ui) = w.upgrade() {
                bildir(&ui, if uygulamayi_baslat() { "Ada başlatılıyor…" } else { "Başlatılamadı." });
            }
        });
    }
    {
        let d = d.clone();
        ui.on_ada_kapat(move || uygulamayi_kapat(&d));
    }
    {
        let (w, d) = (ui.as_weak(), d.clone());
        ui.on_ada_yeniden(move || {
            uygulamayi_kapat(&d);
            let w = w.clone();
            Timer::single_shot(Duration::from_millis(3500), move || {
                uygulamayi_baslat();
                if let Some(ui) = w.upgrade() {
                    bildir(&ui, "Ada yeniden başlatılıyor…");
                }
            });
        });
    }
    {
        let (w, d) = (ui.as_weak(), d.clone());
        ui.on_cubuk_baslat(move || {
            prefs_yaz(&d, "taskbar_on", json!(true));
            // uygulama açıksa kendini çubukla yeniden başlatır; hiç açık değilse başlat
            if !ac_mi_cubuk() && !ac_mi_ada() {
                uygulamayi_baslat();
            }
            if let Some(ui) = w.upgrade() {
                bildir(&ui, "Görev çubuğu başlatılıyor…");
            }
        });
    }
    {
        let d = d.clone();
        ui.on_cubuk_kapat(move || {
            // çubuk kendini kapatır, Windows çubuğunu geri açar
            veri::update_many(&prefs_yolu(&d.borrow().dir), vec![("taskbar_on".into(), json!(false)), ("taskbar_quit".into(), json!(true))]);
        });
    }
    // sekmeler
    {
        let (w, d, t) = (ui.as_weak(), d.clone(), kayit.clone());
        let _ = t;
        ui.on_sekme_ac(move |i| {
            let Some(ui) = w.upgrade() else { return };
            if let Some(s) = d.borrow_mut().sekmeler.get_mut(i as usize).filter(|s| s.0 != "main") {
                s.1 = !s.1;
            }
            sekmeleri_goster(&ui, &d);
            ui.invoke_degisti();
        });
    }
    {
        let (w, d) = (ui.as_weak(), d.clone());
        ui.on_sekme_tasi(move |i, yon| {
            let Some(ui) = w.upgrade() else { return };
            let j = i + yon;
            {
                let mut dd = d.borrow_mut();
                if i < 0 || j < 0 || j as usize >= dd.sekmeler.len() {
                    return;
                }
                dd.sekmeler.swap(i as usize, j as usize);
            }
            sekmeleri_goster(&ui, &d);
            ui.invoke_degisti();
        });
    }
    // notlar
    let not_zaman = Rc::new(Timer::default());
    let not_kaydet_sonra = {
        let (w, d, t) = (ui.as_weak(), d.clone(), not_zaman.clone());
        Rc::new(move |ms: u64| {
            d.borrow_mut().notlar_kirli = true;
            let (w, d) = (w.clone(), d.clone());
            t.start(TimerMode::SingleShot, Duration::from_millis(ms), move || {
                if let Some(ui) = w.upgrade() {
                    notlar_kaydet(&ui, &d);
                }
            });
        })
    };
    {
        let (w, d) = (ui.as_weak(), d.clone());
        ui.on_not_sec(move |i| {
            if let Some(ui) = w.upgrade() {
                not_sec(&ui, &d, i);
            }
        });
    }
    {
        let (w, d, k) = (ui.as_weak(), d.clone(), not_kaydet_sonra.clone());
        ui.on_not_yazildi(move |t| {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.get_not_secili();
            if i < 0 {
                return;
            }
            let mut t = t.to_string();
            if t.chars().count() > NOTE_MAX {
                t = t.chars().take(NOTE_MAX).collect();
                ui.set_not_metni(t.clone().into());
            }
            let etiket = {
                let mut dd = d.borrow_mut();
                let Some(n) = dd.notlar.get_mut(i as usize) else { return };
                n.0 = t.clone();
                not_etiketi(&n.0, n.1)
            };
            ui.get_notlar().set_row_data(i as usize, NotSatir { etiket: etiket.into() });
            ui.set_not_bilgi(not_bilgisi(&t).into());
            k(400);
        });
    }
    {
        let (w, d, k) = (ui.as_weak(), d.clone(), not_kaydet_sonra.clone());
        ui.on_not_isaret(move || {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.get_not_secili();
            let etiket = {
                let mut dd = d.borrow_mut();
                let Some(n) = dd.notlar.get_mut(i as usize) else { return };
                n.1 = ui.get_not_bitti();
                not_etiketi(&n.0, n.1)
            };
            ui.get_notlar().set_row_data(i as usize, NotSatir { etiket: etiket.into() });
            k(100);
        });
    }
    {
        let (w, d, k) = (ui.as_weak(), d.clone(), not_kaydet_sonra.clone());
        ui.on_not_yeni(move || {
            let Some(ui) = w.upgrade() else { return };
            d.borrow_mut().notlar.insert(0, (String::new(), false));
            notlari_goster(&ui, &d, 0);
            k(100);
        });
    }
    {
        let (w, d, k) = (ui.as_weak(), d.clone(), not_kaydet_sonra.clone());
        ui.on_not_sil(move || {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.get_not_secili();
            let n = {
                let mut dd = d.borrow_mut();
                if i < 0 || i as usize >= dd.notlar.len() {
                    return;
                }
                let n = dd.notlar.remove(i as usize);
                dd.silinen = Some((i as usize, n));
                dd.notlar.len() as i32
            };
            notlari_goster(&ui, &d, i.min(n - 1));
            k(100);
            // 8 sn boyunca geri alınabilir
            ui.set_geri_al_var(true);
            bildir(&ui, "Not silindi");
            let w = ui.as_weak();
            Timer::single_shot(Duration::from_secs(8), move || {
                if let Some(ui) = w.upgrade() {
                    ui.set_geri_al_var(false);
                }
            });
        });
    }
    {
        let (w, d, k) = (ui.as_weak(), d.clone(), not_kaydet_sonra.clone());
        ui.on_geri_al(move || {
            let Some(ui) = w.upgrade() else { return };
            ui.set_geri_al_var(false);
            let Some((i, n)) = d.borrow_mut().silinen.take() else { return };
            let i = {
                let mut dd = d.borrow_mut();
                let i = i.min(dd.notlar.len());
                dd.notlar.insert(i, n);
                i as i32
            };
            notlari_goster(&ui, &d, i);
            k(100);
            bildir(&ui, "Not geri getirildi");
        });
    }
    // sabitlenen uygulamalar
    {
        let (w, d) = (ui.as_weak(), d.clone());
        ui.on_sabit_ekle(move || {
            // seçici kendi iş parçacığında (kendi mesaj döngüsüyle) açılır, sonuç buraya döner
            let (w, dir, var) = (w.clone(), d.borrow().dir.clone(), d.borrow().sabitler.clone());
            std::thread::spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                }
                crate::ikon::init(&dir);
                let secilen = crate::ada::kutu::uygulama_sec(&dir, &var);
                if secilen.is_empty() {
                    return;
                }
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = w.upgrade() else { return };
                    let Some(d) = DURUM.with(|x| x.borrow().clone()) else { return };
                    let v = birlestir(&d.borrow().sabitler.clone(), &secilen);
                    let n = v.len() as i32;
                    sabitleri_yaz(&ui, &d, v, n - 1, "Görev çubuğuna eklendi");
                });
            });
        });
    }
    DURUM.with(|x| *x.borrow_mut() = Some(d.clone()));
    {
        let (w, d) = (ui.as_weak(), d.clone());
        ui.on_sabit_al(move || {
            let Some(ui) = w.upgrade() else { return };
            let yerli = windows_sabitleri();
            if yerli.is_empty() {
                bildir(&ui, "Windows görev çubuğunda sabitlenen uygulama bulunamadı.");
                return;
            }
            let once = d.borrow().sabitler.len();
            let v = birlestir(&yerli, &d.borrow().sabitler.clone());
            let eklenen = v.len().saturating_sub(once);
            let m = if eklenen > 0 { format!("{eklenen} uygulama eklendi") } else { "Hepsi zaten ekliydi; sıra Windows'a göre güncellendi".into() };
            sabitleri_yaz(&ui, &d, v, -1, &m);
        });
    }
    {
        let (w, d) = (ui.as_weak(), d.clone());
        ui.on_sabit_kaldir(move || {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.get_sabit_secili();
            let mut v = d.borrow().sabitler.clone();
            if i < 0 || i as usize >= v.len() {
                return;
            }
            v.remove(i as usize);
            sabitleri_yaz(&ui, &d, v, i, "Kaldırıldı");
        });
    }
    {
        let (w, d) = (ui.as_weak(), d.clone());
        ui.on_sabit_tasi(move |yon| {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.get_sabit_secili();
            let j = i + yon;
            let mut v = d.borrow().sabitler.clone();
            if i < 0 || j < 0 || j as usize >= v.len() {
                return;
            }
            v.swap(i as usize, j as usize);
            sabitleri_yaz(&ui, &d, v, j, "Görev çubuğu güncellendi");
        });
    }
}

thread_local! {
    /// seçici iş parçacığından dönen sonucun ulaşacağı durum (Rc iş parçacıkları arasında taşınamaz)
    static DURUM: RefCell<Option<D>> = const { RefCell::new(None) };
}

/// Kurulum penceresi (kurulmamış exe çalıştırılınca). Kurulum arka planda yapılır.
pub fn kurulum_penceresi() {
    const BASLIK: PCWSTR = w!("Dinamik Ada kurulumu");
    unsafe {
        let h = FindWindowW(PCWSTR::null(), BASLIK);
        if h.0 != 0 {
            let _ = SetForegroundWindow(h);
            return;
        }
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let Ok(ui) = Kurulum::new() else { return };
    ui.set_guncelleme(crate::kurulum::kurulu_mu());
    ui.set_yer(crate::kurulum::hedef().display().to_string().into());
    let w = ui.as_weak();
    ui.on_kur(move || {
        let Some(ui) = w.upgrade() else { return };
        ui.set_mesgul(true);
        ui.set_hata(SharedString::new());
        let sec = crate::kurulum::Secim { baslat_menusu: ui.get_baslat_menusu(), masaustu: ui.get_masaustu() };
        let w = ui.as_weak();
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            let bildir = |t: &str| {
                let t = SharedString::from(t);
                let _ = w.upgrade_in_event_loop(move |ui| ui.set_durum(t));
            };
            let sonuc = crate::kurulum::kur(&sec, &bildir);
            let _ = w.upgrade_in_event_loop(move |ui| match sonuc {
                Ok(exe) => {
                    ui.set_bitti(true);
                    ui.set_mesgul(false);
                    ui.set_durum("✓  Kuruldu. Dinamik Ada açılıyor…".into());
                    if !std::env::args().any(|a| a == "--kur-hedef") {
                        let _ = std::process::Command::new(&exe).current_dir(exe.parent().unwrap_or(std::path::Path::new("."))).spawn();
                    }
                    Timer::single_shot(Duration::from_millis(1800), || {
                        let _ = slint::quit_event_loop();
                    });
                }
                Err(e) => {
                    ui.set_mesgul(false);
                    ui.set_durum(SharedString::new());
                    ui.set_hata(e.into());
                }
            });
        });
    });
    ui.on_vazgec(|| {
        let _ = slint::quit_event_loop();
    });
    pencere_hazirla(BASLIK);
    let _ = ui.run();
}

/// Kaldırma penceresi (Ayarlar > Uygulamalar'dan ya da --kaldir).
pub fn kaldir_penceresi() {
    const BASLIK: PCWSTR = w!("Dinamik Ada'yı kaldır");
    let Ok(ui) = Kaldir::new() else { return };
    let w = ui.as_weak();
    ui.on_kaldir(move || {
        let Some(ui) = w.upgrade() else { return };
        ui.set_mesgul(true);
        ui.set_durum("Kaldırılıyor…".into());
        let veriler = ui.get_veriler();
        let w = ui.as_weak();
        std::thread::spawn(move || {
            let sonuc = crate::kurulum::kaldir(veriler);
            let _ = w.upgrade_in_event_loop(move |ui| {
                ui.set_mesgul(false);
                match sonuc {
                    Ok(()) => {
                        ui.set_bitti(true);
                        ui.set_durum(SharedString::new());
                    }
                    Err(e) => {
                        ui.set_durum(SharedString::new());
                        ui.set_hata(format!("Kaldırılamadı: {e}").into());
                    }
                }
            });
        });
    });
    ui.on_kapat(|| {
        let _ = slint::quit_event_loop();
    });
    pencere_hazirla(BASLIK);
    let _ = ui.run();
}

