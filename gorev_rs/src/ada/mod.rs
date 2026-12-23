// Dinamik Ada v2.1
// Ada (dynamic island), Rust sürümü. Python adasının (island_qt.py) yerini parça parça alır.
// Faz 1a: pencere, buzlu cam, kapsül/çentik, küçük <-> büyük animasyonu, saat, sürükleyip taşıma,
// ada_ayar.json canlı uygulama, tam ekranda gizlenme.
// Faz 1b: müzik (Windows medya oturumu, kapak, renk yansıması, kontroller, ilerleme çizgisi),
// çalan şarkıyı görev çubuğuna bildirme.
// Faz 1c: hava durumu (konum, MGM + Open-Meteo, hava ikonları).
// Faz 1d: bildirimler (gelen bildirim, tıklayınca uygulaması açılır), bildirim geçmişi sayfası,
// görev çubuğundan sayfa açma (WM_COPYDATA, dwData=2).
// Faz 1f: açılış selamlaması ("hoşgeldin"), şarj takılınca ışık, not / Wi-Fi şifresi / uygulama seçici pencereleri.
// Faz 1e: sekme çubuğu, sistem durumu, uygulama kısayolları, hızlı ayarlar, Pomodoro + notlar, pano, ses
// sayfaları, sağ tık menüsü, sürükle-bırak.
//
// Konum, Python'daki gibi 700 DIP genişliğindeki görünmez "tuvalin" sol üstüdür (ada_ayar.json x, y);
// pencerenin kendisi yalnızca adanın kapladığı alan kadardır (gereksiz piksel kopyalanmaz).
pub mod ayar;
pub mod bildirim;
pub mod olcum;
pub mod hizli_izle;
pub mod pano;
pub mod kutu;
pub mod sayfalar;
pub mod ses;
pub mod ciz;
pub mod hava;
pub mod medya;
pub mod resim;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use serde_json::json;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::{pencere, sistem, veri};
use ayar::{Ayar, Sekil};
use resim::Goruntu;

/// tuval genişliği (DIP): konum kaydı Python adasıyla uyumlu kalsın diye
pub const W: f32 = 700.0;
const SMALL: (f32, f32) = (150.0, 36.0);
const SMALL_MUSIC: (f32, f32) = (280.0, 36.0);
const BIG: (f32, f32) = (420.0, 136.0);
const NOTIF: (f32, f32) = (380.0, 74.0);
/// açılışta "hoşgeldin" yazılırken
const GREET: (f32, f32) = (300.0, 96.0);
/// şarj takılınca küçük kapsül
const CHARGE: (f32, f32) = (230.0, 36.0);
/// selamlama süreleri (sn): büyüme, yazı başlangıcı, yazılış, bekleme, solma, küçülme
const G_GROW: f32 = 0.56;
const G_WRITE0: f32 = 0.32;
const G_WRITE: f32 = 1.95;
const G_HOLD: f32 = 0.80;
const G_FADE: f32 = 0.30;
const G_SHRINK: f32 = 0.48;
const CHARGE_S: f32 = 3.0;
/// el yazısı görüntüsü programın içinde taşınır
static HOSGELDIN: &[u8] = include_bytes!("../../../ada_hosgeldin.png");
/// sistem, uygulamalar ve bildirim sayfaları
const SYS: (f32, f32) = (420.0, 124.0);
use ciz::TAB_H;
/// Rust adasında hazır olan sayfalar (kalanlar geldikçe eklenir)
const HAZIR: [&str; 8] = ["main", "quick", "notif", "sys", "apps", "pomo", "clip", "vol"];

#[derive(Clone)]
struct Kisayol {
    name: String,
    path: String,
}
const DURATION_MS: f32 = 200.0;
/// kenar çizgisi ve yumuşatma için pencere kenarında bırakılan pay (DIP)
const PAY: f32 = 4.0;

const T_POLL: usize = 1;
const T_SANIYE: usize = 2;
const T_BITIR: usize = 3;
const T_SELAM: usize = 4;

struct Anim {
    t0: Instant,
    from: (f32, f32),
    to: (f32, f32),
    ms: f32,
    ease: fn(f32) -> f32,
}

fn out_expo(t: f32) -> f32 {
    if t >= 1.0 { 1.0 } else { 1.0 - 2f32.powf(-10.0 * t.max(0.0)) }
}

fn in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

enum Istek {
    Not,
    /// (ağ adı, şifre yanlış mıydı)
    Sifre(String, bool),
    Secici,
}

struct Ada {
    dir: PathBuf,
    ayar_yolu: PathBuf,
    ayar: Ayar,
    ayar_mtime: u64,
    dpr: f32,
    /// tuvalin sol üstü (mantıksal piksel)
    x: i32,
    y: i32,
    w: f32,
    h: f32,
    tw: f32,
    th: f32,
    anim: Option<Anim>,
    expanded: bool,
    gizli: bool,
    press: Option<(POINT, (i32, i32))>,
    dragging: bool,
    ciz: Option<ciz::AdaCizici>,
    saat: String,
    poll_ms: u32,
    medya: Option<medya::Medya>,
    bildirimler: Option<bildirim::Bildirimler>,
    /// ekrandaki bildirim, ne zamana kadar kalacağı ve logosu
    notif_cur: Option<(bildirim::Bildirim, Instant, Option<Rc<Goruntu>>)>,
    /// büyük haldeki sayfa: "main" ya da "notif"
    page: &'static str,
    /// görev çubuğundan açıldı: dışarı tıklanana kadar açık kalır
    pinned: Option<&'static str>,
    unpin_at: Option<(Instant, &'static str)>,
    notif_scroll: usize,
    notif_logos: HashMap<u32, Option<Rc<Goruntu>>>,
    /// fare ya da veri değişince yeniden çizmek için imza
    fare_sig: (u64, i32, i32),
    page_t: Instant,
    olcer: Option<olcum::Olcer>,
    kisayollar: Vec<Kisayol>,
    uyg_ikon: HashMap<String, Option<Rc<Goruntu>>>,
    acilan: Option<(usize, Instant)>,
    ses: Option<ses::Ses>,
    hizli: Option<hizli_izle::Hizli>,
    /// hızlı ayarlarda açık liste: "wifi" / "bt"
    quick_sub: Option<&'static str>,
    quick_scroll: usize,
    kaydirici: Option<sayfalar::Kaydirici>,
    kaydirici_son: f32,
    pomo_focus: bool,
    pomo_running: bool,
    pomo_end: Instant,
    pomo_left: f32,
    notlar: Vec<(String, bool)>,
    notlar_mtime: u64,
    notes_scroll: f32,
    clips: Vec<String>,
    /// kendi kopyaladığımız metin geçmişe yeniden eklenmesin
    skip_clip: bool,
    flash: Option<(usize, Instant)>,
    son_tekerlek: Instant,
    /// açılış selamlaması: (başladığı an, animasyonlar kapalı mı)
    selam: Option<(Instant, bool)>,
    selam_img: Option<Rc<Goruntu>>,
    /// şarj ışığının başladığı an
    sarj: Option<Instant>,
    fis: Option<bool>,
    pil: Option<u8>,
    /// açılması istenen pencere (ADA ödünç alınmışken açılamaz: mesaj işlendikten sonra açılır)
    istek: Option<Istek>,
    pencere_acik: bool,
    /// şifresiz bağlanma denenen ağ: şifre gerekirse sorulur
    sifre_bekle: Option<String>,
    test_notif: String,
    hava: Option<hava::Hava>,
    hava_veri: Option<hava::Veri>,
    bilgi: medya::Bilgi,
    art_ver: u64,
    art_small: Option<Rc<Goruntu>>,
    art_big: Option<Rc<Goruntu>>,
    /// albüm renginin hedefi ve şu anki (yumuşakça kayan) hali
    accent_target: Option<(f32, f32, f32)>,
    acc: (f32, f32, f32),
    acc_a: f32,
    t0: Instant,
    son_kare: Instant,
    cubuk_sig: String,
    /// geliştirme: kullanıcının adasıyla çakışmasın diye aşağıda durur, ayar dosyasına yazmaz
    test: bool,
}

thread_local! {
    static ADA: RefCell<Option<Ada>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Ada) -> R) -> Option<R> {
    ADA.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

fn arg_val(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}

fn out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn ekran() -> (f32, f32, f32, f32, f32) {
    // (birincil genişlik, sanal sol, sanal üst, sanal sağ, sanal alt) — mantıksal piksel
    unsafe {
        let dpr = GetDpiForSystem() as f32 / 96.0;
        let sw = GetSystemMetrics(SM_CXSCREEN) as f32 / dpr;
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN) as f32 / dpr;
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN) as f32 / dpr;
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN) as f32 / dpr;
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN) as f32 / dpr;
        (sw, vx, vy, vx + vw, vy + vh)
    }
}

impl Ada {
    fn small_size(&self) -> (f32, f32) {
        if self.bilgi.title.is_empty() { SMALL } else { SMALL_MUSIC }
    }

    fn page_size(&mut self) -> (f32, f32) {
        if let Some((w, h)) = self.sayfa_h() {
            return (w, h + TAB_H);
        }
        match self.page {
            "notif" => (SYS.0, ciz::notif_sayfa_h(self.notif_gecmis().len()) + TAB_H),
            "sys" | "apps" => (SYS.0, SYS.1 + TAB_H),
            _ => (BIG.0, BIG.1 + TAB_H),
        }
    }

    fn sekmeler(&self) -> Vec<&'static str> {
        self.ayar.tabs.iter().copied().filter(|t| HAZIR.contains(t)).collect()
    }

    fn page_a(&self) -> f32 {
        (self.page_t.elapsed().as_secs_f32() / 0.18).min(1.0)
    }

    fn kisayol_kaydet(&self) {
        if !self.test {
            veri::write_json(&self.dir.join("kisayollar.json"), &json!(self.kisayollar.iter().map(|k| json!({"name": k.name, "path": k.path})).collect::<Vec<_>>()));
        }
    }

    /// Sürükle-bırak ile kısayol ekleme (Python: add_shortcut).
    fn kisayol_ekle(&mut self, path: &str) {
        let p = std::path::Path::new(path);
        if !p.exists() || self.kisayollar.len() >= ciz::MAX_APPS || self.kisayollar.iter().any(|k| k.path.eq_ignore_ascii_case(path)) {
            return;
        }
        let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        self.kisayollar.push(Kisayol { name, path: path.to_string() });
        self.kisayol_kaydet();
    }

    fn uyg_ikonu(&mut self, path: &str) -> Option<Rc<Goruntu>> {
        if let Some(g) = self.uyg_ikon.get(path) {
            return g.clone();
        }
        let px = (ciz::APP_ICON * self.dpr).round() as i32;
        let mut pending = false;
        let g = crate::ikon::get(path, px, true, &mut pending).map(|ik| Rc::new(Goruntu { w: ik.w, h: ik.h, px: (*ik.bgra).clone() }));
        self.uyg_ikon.insert(path.to_string(), g.clone());
        g
    }

    /// Uygulamalar sayfasında fare (içerik koordinatı) hangi kutunun üstünde; son kutu artı.
    fn uyg_at(&self, pt: (f32, f32)) -> Option<usize> {
        (0..(self.kisayollar.len() + 1).min(ciz::MAX_APPS)).find(|&i| {
            let r = ciz::uyg_kutu(i, self.w);
            ciz::Kutu { x: r.x - 4.0, y: r.y - 4.0, w: r.w + 8.0, h: r.h + 8.0 }.icinde(pt)
        })
    }

    fn uyg_sayfa(&mut self) -> Option<ciz::UygSayfa> {
        if self.page != "apps" {
            return None;
        }
        let paths: Vec<String> = self.kisayollar.iter().map(|k| k.path.clone()).collect();
        let ikonlar = paths.iter().map(|p| self.uyg_ikonu(p)).collect();
        let acilan = self.acilan.filter(|(_, t)| t.elapsed().as_millis() < 700).map(|(i, _)| i);
        Some(ciz::UygSayfa { ikonlar, hover: self.uyg_at(self.fare_ici()), acilan })
    }

    fn notif_gecmis(&self) -> Vec<bildirim::Bildirim> {
        self.bildirimler.as_ref().and_then(|b| b.durum.lock().ok().map(|d| d.gecmis.clone())).unwrap_or_default()
    }

    fn notif_uyari(&self) -> String {
        let e = self.bildirimler.as_ref().and_then(|b| b.durum.lock().ok().map(|d| d.erisim));
        match e {
            Some(bildirim::Erisim::Yok) => "Bildirim erişimi yok (Ayarlar > Gizlilik > Bildirimler)".into(),
            Some(bildirim::Erisim::Hata) => "Bildirim okuma hatası".into(),
            _ => String::new(),
        }
    }

    fn logo(&self, data: &Option<std::sync::Arc<Vec<u8>>>, size: f32) -> Option<Rc<Goruntu>> {
        let px = (size * self.dpr).round() as u32;
        data.as_ref().and_then(|d| resim::logo_karo(d, px, 0.86).ok()).map(Rc::new)
    }

    /// Fare (içerik koordinatında, sekme çubuğunun altı).
    fn fare_ici(&self) -> (f32, f32) {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        (p.x as f32 / self.dpr - (self.x as f32 + (W - self.w) / 2.0), p.y as f32 / self.dpr - (self.y + self.test_kayma()) as f32 - TAB_H)
    }

    fn notif_sayfa(&mut self) -> Option<ciz::NotifSayfa> {
        if self.page != "notif" {
            return None;
        }
        let items = self.notif_gecmis();
        self.notif_scroll = self.notif_scroll.min(items.len().saturating_sub(ciz::N_ROWS));
        let satirlar = items
            .iter()
            .map(|b| {
                let logo = match self.notif_logos.get(&b.id) {
                    Some(l) => l.clone(),
                    None => {
                        let l = self.logo(&b.logo, 30.0);
                        self.notif_logos.insert(b.id, l.clone());
                        l
                    }
                };
                ciz::NotifSatir { app: b.app.clone(), title: b.title.clone(), body: b.body.clone(), when: zaman_metni(b.ts), logo }
            })
            .collect();
        Some(ciz::NotifSayfa { baslik: bugun_baslik(), satirlar, scroll: self.notif_scroll, fare: self.fare_ici(), uyari: self.notif_uyari() })
    }

    fn set_page(&mut self, page: &'static str) {
        if self.page != page {
            self.page = page;
            self.page_t = Instant::now();
            self.notif_scroll = 0;
            self.quick_sub = None;
            if let Some(o) = &self.olcer {
                o.aktif.store(page == "sys", std::sync::atomic::Ordering::Relaxed);
            }
        }
    }

    /// Sağ tık menüsü (Python: handle_click, sağ tuş).
    fn menu(&mut self, hwnd: HWND) {
        if self.sayfa_menu(hwnd) {
            return;
        }
        let idx = if self.expanded && self.page == "apps" {
            let (x, y) = self.fare_ici();
            self.uyg_at((x, y)).filter(|&i| i < self.kisayollar.len())
        } else {
            None
        };
        unsafe {
            let Ok(m) = CreatePopupMenu() else { return };
            if let Some(i) = idx {
                let t = crate::wide(&format!("“{}” kaldır", self.kisayollar[i].name));
                let _ = AppendMenuW(m, MF_STRING, 1, PCWSTR(t.as_ptr()));
                let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
            }
            let _ = AppendMenuW(m, MF_STRING, 6, w!("Uygulama ekle…"));
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(m, MF_STRING, 2, w!("Ayarlar…"));
            let _ = AppendMenuW(m, MF_STRING, 3, w!("Konumu sıfırla"));
            let _ = AppendMenuW(m, MF_STRING | if self.ayar.autohide { MF_CHECKED } else { MF_UNCHECKED }, 4, w!("Tam ekranda gizle"));
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(m, MF_STRING, 5, w!("Çıkış"));
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, None);
            let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(m);
            match cmd.0 {
                1 => {
                    if let Some(i) = idx {
                        let k = self.kisayollar.remove(i);
                        self.uyg_ikon.remove(&k.path);
                        self.kisayol_kaydet();
                    }
                }
                2 => crate::open_settings(&self.dir),
                3 => {
                    let (x, y) = self.varsayilan_konum();
                    self.x = x;
                    self.y = y;
                    self.apply_shape_position();
                    self.konum_kaydet(false);
                }
                4 => {
                    self.ayar.autohide = !self.ayar.autohide;
                    if !self.test {
                        ayar::guncelle(&self.ayar_yolu, &[("autohide", json!(self.ayar.autohide))]);
                        self.ayar_mtime = veri::mtime(&self.ayar_yolu);
                    }
                }
                5 => {
                    if self.test {
                        PostQuitMessage(0)
                    } else {
                        crate::uygulamayi_kapat(&self.dir)
                    }
                }
                6 => self.istek = Some(Istek::Secici),
                _ => {}
            }
        }
    }

    /// Görev çubuğundan sayfa açma; aynı düğmeye yeniden basılırsa kapatır.
    fn pin_open(&mut self, page: &'static str) {
        if self.pinned == Some(page) || self.unpin_at.is_some_and(|(t, p)| p == page && t.elapsed().as_millis() < 500) {
            self.unpin();
            self.unpin_at = None;
            return;
        }
        self.pinned = Some(page);
        self.notif_cur = None;
        self.set_page(page);
        self.expanded = true;
        let s = self.page_size();
        self.set_target(s);
    }

    fn unpin(&mut self) {
        if let Some(p) = self.pinned.take() {
            self.unpin_at = Some((Instant::now(), p));
        }
    }

    /// Ada dışına tıklanınca ya da Esc'ye basılınca çubuktan açılan sayfayı kapat.
    fn check_unpin(&mut self, inside: bool) {
        if self.pinned.is_none() {
            return;
        }
        let down = |vk: VIRTUAL_KEY| unsafe { GetAsyncKeyState(vk.0 as i32) } as u16 & 0x8000 != 0;
        if ((down(VK_LBUTTON) || down(VK_RBUTTON)) && !inside) || down(VK_ESCAPE) {
            self.unpin();
        }
    }

    fn notif_ac(&mut self, b: &bildirim::Bildirim) {
        if !b.aumid.is_empty() {
            let p = crate::wide(&format!("shell:AppsFolder\\{}", b.aumid));
            unsafe {
                windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), PCWSTR(p.as_ptr()), None, None, SW_SHOWNORMAL);
            }
        }
        if let Some(n) = &self.bildirimler {
            n.kaldir(b.id);
        }
        self.unpin();
    }

    fn notif_sayfa_tikla(&mut self, pt: (f32, f32)) {
        let items = self.notif_gecmis();
        if !items.is_empty() && ciz::notif_temizle_kutu(self.w).icinde(pt) {
            if let Some(n) = &self.bildirimler {
                n.temizle();
            }
            return;
        }
        for (i, b) in items.iter().enumerate().skip(self.notif_scroll).take(ciz::N_ROWS) {
            let r = ciz::notif_satir_kutu(i, self.notif_scroll, self.w);
            if !r.icinde(pt) {
                continue;
            }
            if ciz::notif_kapat_kutu(r).icinde(pt) {
                if let Some(n) = &self.bildirimler {
                    n.kaldir(b.id); // ×: yalnızca kaldır
                }
            } else {
                self.notif_ac(b);
            }
            return;
        }
    }

    fn rad(&self) -> f32 {
        (self.h / 2.0).min(self.ayar.corner_radius)
    }

    fn test_kayma(&self) -> i32 {
        if self.test { 150 } else { 0 }
    }

    fn varsayilan_konum(&self) -> (i32, i32) {
        let (sw, ..) = ekran();
        (((sw - W) / 2.0).round() as i32, if self.ayar.shape == Sekil::Centik { 0 } else { 4 })
    }

    /// Adanın ekran dışına kaçmasını engeller (Python: move_clamped).
    fn move_clamped(&mut self, x: i32, y: i32) {
        let (_, l, t, r, b) = ekran();
        let cx = ((x as f32 + W / 2.0).max(l + 60.0)).min(r - 60.0);
        let y = (y as f32).max(t).min(b - 60.0);
        self.x = (cx - W / 2.0).round() as i32;
        self.y = y.round() as i32;
    }

    /// Çentikte ada ekranın en üstüne yapışır; kapsülde üstten 4 piksel aşağıda durur.
    fn apply_shape_position(&mut self) {
        if self.ayar.shape == Sekil::Centik {
            self.y = 0;
        } else if self.y <= 0 {
            self.y = 4;
        }
    }

    fn set_target(&mut self, size: (f32, f32)) {
        if (self.tw, self.th) == size {
            return;
        }
        self.tw = size.0;
        self.th = size.1;
        self.anim = Some(Anim { t0: Instant::now(), from: (self.w, self.h), to: size, ms: DURATION_MS, ease: out_cubic });
    }

    fn set_target_ex(&mut self, size: (f32, f32), ms: f32, ease: fn(f32) -> f32) {
        self.tw = size.0;
        self.th = size.1;
        self.anim = Some(Anim { t0: Instant::now(), from: (self.w, self.h), to: size, ms, ease });
    }

    /// Açılışta ada genişler, içinde el yazısıyla "hoşgeldin" yazılır, sonra normal haline döner.
    fn selam_baslat(&mut self) {
        if !self.ayar.greet_on || self.expanded || self.notif_cur.is_some() || self.sarj.is_some() || self.gizli {
            return;
        }
        let mut ok = windows::Win32::Foundation::BOOL(1);
        unsafe {
            // Windows'ta animasyonlar kapalıysa yazılış yerine solma
            let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut ok as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        }
        self.selam = Some((Instant::now(), !ok.as_bool()));
        self.set_target_ex(GREET, G_GROW * 1000.0, out_expo);
    }

    fn selam_bitir(&mut self, hizli: bool) {
        if self.selam.take().is_some() && !hizli {
            let s = self.small_size();
            self.set_target_ex(s, G_SHRINK * 1000.0, in_out_cubic);
        }
    }

    fn selam_sahne(&mut self) -> Option<ciz::SelamSahne> {
        let (t0, reduced) = self.selam?;
        let t = t0.elapsed().as_secs_f32();
        let c = |v: f32| v.clamp(0.0, 1.0);
        let (prog, mut alpha) = if reduced {
            (1.0, c((t - G_WRITE0) / 0.3))
        } else {
            let x = c((t - G_WRITE0) / G_WRITE);
            (0.5 - (std::f32::consts::PI * x).cos() / 2.0, 1.0) // kalem yavaş başlar, yavaş biter
        };
        let fade0 = G_WRITE0 + G_WRITE + G_HOLD;
        let f = if t > fade0 { c((t - fade0) / G_FADE) } else { 0.0 };
        alpha *= 1.0 - f * f;
        let ih = (78.0f32.min(self.h * 0.8) * self.dpr).round() as u32;
        if self.selam_img.as_ref().map(|g| g.h) != Some(ih) {
            self.selam_img = resim::olcekli(HOSGELDIN, ih).ok().map(Rc::new);
        }
        Some(ciz::SelamSahne { prog, alpha, lift: 3.0 * f, dim: c(t / G_GROW) * (1.0 - f), img: self.selam_img.clone() })
    }

    fn sarj_sahne(&self) -> Option<(f32, Option<u8>)> {
        let x = (self.sarj?.elapsed().as_secs_f32() / CHARGE_S).min(1.0);
        Some((0.5 - (std::f32::consts::PI * x).cos() / 2.0, self.pil)) // yavaş başla, yavaş bit
    }

    /// Fiş yeni takıldıysa şarj ışığını başlatır (saniyede bir).
    fn pil_bak(&mut self) {
        let mut ps = windows::Win32::System::Power::SYSTEM_POWER_STATUS::default();
        if unsafe { windows::Win32::System::Power::GetSystemPowerStatus(&mut ps) }.is_err() || ps.BatteryFlag & 128 != 0 {
            return; // pil yok (masaüstü)
        }
        self.pil = (ps.BatteryLifePercent <= 100).then_some(ps.BatteryLifePercent);
        let fis = ps.ACLineStatus == 1;
        if fis && self.fis == Some(false) && self.sarj.is_none() {
            self.sarj = Some(Instant::now());
        }
        self.fis = Some(fis);
    }

    fn step_anim(&mut self) -> bool {
        let Some(a) = &self.anim else { return false };
        let t = a.t0.elapsed().as_secs_f32() * 1000.0 / a.ms;
        let e = (a.ease)(t);
        self.w = a.from.0 + (a.to.0 - a.from.0) * e;
        self.h = a.from.1 + (a.to.1 - a.from.1) * e;
        if t >= 1.0 {
            self.w = a.to.0;
            self.h = a.to.1;
            self.anim = None;
        }
        true
    }

    fn sahne(&mut self, bos: bool) -> ciz::AdaSahne {
        let notif_sayfa = self.notif_sayfa();
        let uygulamalar = self.uyg_sayfa();
        ciz::AdaSahne {
            sekmeler: self.sekmeler(),
            page: self.page,
            page_a: self.page_a(),
            sistem: if self.page == "sys" { Some(self.olcer.as_ref().map(|o| o.oku()).unwrap_or_default()) } else { None },
            uygulamalar,
            ses: self.ses_sayfa(),
            pomo: self.pomo_sayfa(),
            pano: self.pano_sayfa(),
            hizli: self.hizli_sayfa(),
            pomo_kucuk: self.pomo_kucuk(),
            ink: self.accent_ink(),
            selam: self.selam_sahne(),
            sarj: self.sarj_sahne(),
            bildirim: self.notif_cur.as_ref().map(|(b, _, logo)| ciz::BildirimSahne {
                app: b.app.clone(),
                title: b.title.clone(),
                body: b.body.clone(),
                logo: logo.clone(),
            }),
            notif_sayfa,
            notif_uyari: self.notif_uyari(),
            w: self.w,
            h: self.h,
            rad: self.rad(),
            shape: self.ayar.shape,
            tint: self.ayar.glass_tint,
            expanded: self.expanded,
            saat: self.saat.clone(),
            tarih: sistem::long_date(),
            bos,
            muzik: self.muzik_sahne(),
            renk: Some((self.acc, self.acc_a, self.ayar.accent_strength)),
            hava: self.hava_veri.as_ref().map(|d| {
                let hour = sistem::local_hour();
                ciz::HavaSahne {
                    kind: d.kind.clone(),
                    night: hour >= 18 || hour < 7,
                    kisa: format!("{}°", hava::fmt_temp(d.temp)),
                    uzun: format!("{}°C · {}", hava::fmt_temp(d.temp), d.desc),
                    place: d.place.clone(),
                }
            }),
        }
    }

    fn muzik_sahne(&self) -> Option<ciz::MuzikSahne> {
        let b = &self.bilgi;
        if b.title.is_empty() {
            return None;
        }
        Some(ciz::MuzikSahne {
            title: b.title.clone(),
            artist: b.artist.clone(),
            playing: b.playing,
            can_prev: b.can_prev,
            can_next: b.can_next,
            pos: b.live_pos(),
            dur: b.dur,
            art_small: self.art_small.clone(),
            art_big: self.art_big.clone(),
            ink: self.accent_ink(),
            t: self.t0.elapsed().as_secs_f32(),
        })
    }

    /// Sanatçı adı ve ilerleme çizgisinin rengi: albüm rengi varsa ondan, yoksa buz mavisi.
    fn accent_ink(&self) -> windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
        if self.acc_a > 0.3 {
            if let Some((r, g, b)) = resim::yazi_tonu(self.acc.0, self.acc.1, self.acc.2) {
                return windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F { r: r / 255.0, g: g / 255.0, b: b / 255.0, a: 1.0 };
            }
        }
        ciz::Renk::ICE
    }

    /// Kapak değiştiyse küçük ve büyük kapağı ve baskın rengi hazırlar (Python: build_art).
    fn build_art(&mut self) -> bool {
        if self.bilgi.art_ver == self.art_ver {
            return false;
        }
        self.art_ver = self.bilgi.art_ver;
        self.art_small = None;
        self.art_big = None;
        self.accent_target = None;
        if let Some(data) = self.bilgi.art.clone() {
            let dpr = self.dpr;
            let mk = |size: f32, rad: f32| {
                let px = (size * dpr).round().max(1.0) as u32;
                resim::kare(&data, px, true).ok().map(|mut g| {
                    resim::yuvarla(&mut g, Some(rad * dpr));
                    Rc::new(g)
                })
            };
            self.art_small = mk(ciz::ART_S, 6.0);
            self.art_big = mk(ciz::ART_B, 12.0);
            if self.ayar.accent && !self.bilgi.art_generic {
                self.accent_target = resim::baskin_renk(&data).map(|(r, g, b)| (r as f32, g as f32, b as f32));
            }
        }
        true
    }

    /// Rengi yumuşakça yeni hedefe kaydırır.
    fn step_accent(&mut self) -> bool {
        let mut changed = false;
        let goal_a = if self.accent_target.is_some() { 1.0 } else { 0.0 };
        if let Some(t) = self.accent_target {
            if self.acc_a < 0.02 {
                self.acc = t; // görünmezken doğrudan ayarla
            }
            for (c, g) in [(&mut self.acc.0, t.0), (&mut self.acc.1, t.1), (&mut self.acc.2, t.2)] {
                let d = g - *c;
                if d.abs() > 0.5 {
                    *c += d * 0.18;
                    changed = true;
                }
            }
        }
        let da = goal_a - self.acc_a;
        if da.abs() > 0.005 {
            self.acc_a += da * 0.18;
            changed = true;
        }
        changed
    }

    /// Çalan şarkıyı Rust görev çubuğuna bildirir (kapak, oynat/duraklat, ipucu için).
    fn cubuga_bildir(&mut self) {
        if self.test {
            return;
        }
        let b = &self.bilgi;
        let sig = format!("{}|{}|{}|{}", b.title, b.artist, b.playing, self.art_ver);
        if sig == self.cubuk_sig {
            return;
        }
        let h = unsafe { FindWindowW(w!("DinamikAda.GorevRs"), None) };
        if h.0 == 0 {
            return;
        }
        self.cubuk_sig = sig;
        let mut art = 0u64;
        if let Some(data) = &b.art {
            let px = (30.0 * self.dpr).round() as u32;
            if let Ok(mut g) = resim::kare(data, px, true) {
                resim::yuvarla(&mut g, Some(7.0 * self.dpr));
                let path = self.dir.join("simge_onbellek").join("kapak_rs.bin");
                let _ = std::fs::create_dir_all(path.parent().unwrap());
                let mut out = Vec::with_capacity(8 + g.px.len());
                out.extend_from_slice(&g.w.to_le_bytes());
                out.extend_from_slice(&g.h.to_le_bytes());
                out.extend_from_slice(&g.px);
                let tmp = path.with_extension("tmp");
                if std::fs::write(&tmp, out).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
                    art = self.art_ver;
                }
            }
        }
        let raw = json!({"title": b.title, "artist": b.artist, "playing": b.playing, "art": art}).to_string();
        let cds = windows::Win32::System::DataExchange::COPYDATASTRUCT {
            dwData: 1,
            cbData: raw.len() as u32,
            lpData: raw.as_ptr() as *mut _,
        };
        let mut res = 0usize;
        unsafe {
            SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&cds as *const _ as isize), SMTO_ABORTIFHUNG, 500, Some(&mut res));
        }
    }

    /// Adaya tıklama (sürükleme değil). (x, y): ada içi koordinat (Python: handle_click).
    fn tikla(&mut self, hwnd: HWND, x: f32, y: f32) {
        if let Some((b, _, _)) = self.notif_cur.take() {
            self.notif_ac(&b); // bildirime tıkla: uygulamasını aç ve kapat
            return;
        }
        if !(self.expanded && self.h > 60.0) {
            return;
        }
        if y < TAB_H {
            if (x - ciz::disli_x(self.w)).abs() <= 16.0 {
                crate::open_settings(&self.dir); // sağdaki dişli: ayarlar
                return;
            }
            if let Some(&p) = self.sekmeler().iter().enumerate().find(|(i, _)| (x - ciz::sekme_x(*i)).abs() <= 16.0).map(|(_, p)| p) {
                self.set_page(p);
            }
            return;
        }
        let y = y - TAB_H;
        if self.sayfa_tikla(hwnd, (x, y)) {
            return;
        }
        match self.page {
            "notif" => return self.notif_sayfa_tikla((x, y)),
            "sys" => return,
            "apps" => {
                if let Some(i) = self.uyg_at((x, y)).filter(|&i| i < self.kisayollar.len()) {
                    crate::launch(&self.kisayollar[i].path);
                    self.acilan = Some((i, Instant::now()));
                }
                if self.uyg_at((x, y)) == Some(self.kisayollar.len()) {
                    self.istek = Some(Istek::Secici); // artı kutusu
                }
                return;
            }
            _ => {}
        }
        if self.bilgi.title.is_empty() {
            return;
        }
        let b = &self.bilgi;
        let (xa, xb, wy) = ciz::wave_geom(self.w);
        if b.dur > 0.0 && b.can_seek && (y - wy).abs() <= 10.0 && x >= xa - 6.0 && x <= xb + 6.0 {
            let sn = ((x - xa) / (xb - xa)).clamp(0.0, 1.0) as f64 * b.dur;
            if let Some(m) = &self.medya {
                m.sar(sn);
            }
            return;
        }
        let ([xp, xc, xn], cy) = ciz::kontrol_geom(self.w);
        if (y - cy).abs() > 20.0 {
            return;
        }
        let k = if (x - xp).abs() <= 22.0 && b.can_prev {
            medya::Komut::Onceki
        } else if (x - xc).abs() <= 22.0 {
            medya::Komut::OynatDuraklat
        } else if (x - xn).abs() <= 22.0 && b.can_next {
            medya::Komut::Sonraki
        } else {
            return;
        };
        if let Some(m) = &self.medya {
            m.komut(k);
            self.bilgi = m.oku();
        }
    }

    /// Adayı çizip pencereye basar. Pencere adanın alanı + kenar payı kadardır.
    fn render(&mut self, hwnd: HWND) {
        if self.gizli {
            return;
        }
        let dpr = self.dpr;
        let x1 = self.x as f32 + (W - self.w) / 2.0;
        let y1 = (self.y + self.test_kayma()) as f32;
        let px = ((x1 - PAY) * dpr).floor() as i32;
        let py = ((y1 - PAY) * dpr).floor() as i32;
        let pw = ((self.w + 2.0 * PAY) * dpr).ceil() as i32 + 1;
        let ph = ((self.h + 2.0 * PAY) * dpr).ceil() as i32 + 1;
        // adanın bitmap içindeki yeri: alt piksel kayması korunur (titreme olmasın)
        let ox = x1 - px as f32 / dpr;
        let oy = y1 - py as f32 / dpr;
        let sahne = self.sahne(false);
        let Some(c) = self.ciz.as_mut() else { return };
        if let Err(e) = c.ciz(&sahne, pw, ph, dpr, ox, oy) {
            veri::log(&self.dir, &format!("ada çizilemedi: {e}"));
            return;
        }
        let _ = c.goster(hwnd, px, py);
    }

    fn ayar_uygula(&mut self, ilk: bool) {
        let Some(a) = Ayar::oku(&self.ayar_yolu, &self.ayar) else { return };
        if let Some(h) = &self.hava {
            if a.hava != self.ayar.hava {
                h.ayar(a.hava.clone()); // konum ya da aralık değişti: hemen yenile
            }
        }
        let pomo_degisti = (a.pomo_focus_min, a.pomo_break_min) != (self.ayar.pomo_focus_min, self.ayar.pomo_break_min);
        self.ayar = a;
        if pomo_degisti && !self.pomo_running {
            self.pomo_sifirla();
        }
        if ilk {
            match self.ayar.pos {
                Some((x, y)) => self.move_clamped(x, y),
                None => {
                    let (x, y) = self.varsayilan_konum();
                    self.x = x;
                    self.y = y;
                }
            }
        }
        if self.ayar.reset_pos && !self.test {
            let (x, y) = self.varsayilan_konum();
            self.x = x;
            self.y = y;
            self.konum_kaydet(false);
        }
        self.apply_shape_position();
    }

    fn konum_kaydet(&mut self, pos: bool) {
        if self.test {
            return;
        }
        let kv: Vec<(&str, serde_json::Value)> = if pos {
            vec![("x", json!(self.x)), ("y", json!(self.y)), ("reset_pos", serde_json::Value::Null)]
        } else {
            vec![("x", serde_json::Value::Null), ("y", serde_json::Value::Null), ("reset_pos", serde_json::Value::Null)]
        };
        ayar::guncelle(&self.ayar_yolu, &kv);
        self.ayar_mtime = veri::mtime(&self.ayar_yolu);
    }

    /// Fare adanın (hedef boyutuyla) üstünde mi.
    fn fare_icinde(&mut self) -> bool {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        let (mx, my) = (p.x as f32 / self.dpr, p.y as f32 / self.dpr);
        let (bw, bh) = if self.selam.is_some() {
            GREET
        } else if self.notif_cur.is_some() {
            NOTIF
        } else if self.sarj.is_some() {
            CHARGE
        } else if self.expanded {
            self.page_size()
        } else {
            self.small_size()
        };
        let left = self.x as f32 + (W - bw) / 2.0;
        let top = (self.y + self.test_kayma()) as f32;
        mx >= left && mx <= left + bw && my >= top && my <= top + bh
    }

    fn poll(&mut self, hwnd: HWND) {
        let mut dirty = false;
        if let Some(m) = &self.medya {
            let yeni = m.oku();
            let b = &self.bilgi;
            if (yeni.title.as_str(), yeni.artist.as_str(), yeni.playing, yeni.can_prev, yeni.can_next, yeni.art_ver)
                != (b.title.as_str(), b.artist.as_str(), b.playing, b.can_prev, b.can_next, b.art_ver)
            {
                dirty = true;
                if self.test {
                    veri::log(&self.dir, &format!("ada-test medya: {:?} / {:?} çalıyor={} kapak={}B süre={:.0}",
                        yeni.title, yeni.artist, yeni.playing, yeni.art.as_ref().map(|a| a.len()).unwrap_or(0), yeni.dur));
                }
            }
            self.bilgi = yeni;
        }
        if self.build_art() {
            dirty = true;
        }
        if let Some(h) = &self.hava {
            let yeni = h.oku();
            if yeni.as_ref().map(|d| (d.temp, &d.kind, &d.desc, &d.place))
                != self.hava_veri.as_ref().map(|d| (d.temp, &d.kind, &d.desc, &d.place))
            {
                if self.test {
                    veri::log(&self.dir, &format!("ada-test hava: {yeni:?}"));
                }
                self.hava_veri = yeni;
                dirty = true;
            }
        }
        if self.step_accent() {
            dirty = true;
        }
        self.cubuga_bildir();
        // müzik sayfası açıkken dalgalı çizgi akar (~20 kare/sn); küçük haldeki çubuklar yavaşça oynar
        if self.bilgi.playing && !self.bilgi.title.is_empty() {
            let ms = self.son_kare.elapsed().as_millis();
            if (self.expanded && self.h > 60.0 && ms > 50) || (!self.expanded && ms > 250) {
                dirty = true;
            }
        }
        if self.notif_cur.as_ref().is_some_and(|(_, until, _)| Instant::now() > *until) {
            self.notif_cur = None;
            dirty = true;
        }
        if self.notif_cur.is_none() {
            if let Some(b) = self.bildirimler.as_ref().and_then(|n| n.siradaki()) {
                let logo = self.logo(&b.logo, ciz::NOTIF_ICON);
                let until = Instant::now() + Duration::from_secs_f32(self.ayar.notif_seconds);
                self.notif_cur = Some((b, until, logo));
                dirty = true;
            }
        }
        let mut inside = self.fare_icinde() || self.dragging;
        if let Some((t0, _)) = self.selam {
            if inside {
                self.selam_bitir(true); // fare geldi: selamlamayı kes, adayı aç
            } else if t0.elapsed().as_secs_f32() >= G_WRITE0 + G_WRITE + G_HOLD + G_FADE {
                self.selam_bitir(false);
            }
            dirty = true;
        }
        if self.sarj.is_some_and(|t| t.elapsed().as_secs_f32() >= CHARGE_S) {
            self.sarj = None;
            dirty = true;
        }
        let want = if self.selam.is_some() {
            (self.tw, self.th)
        } else if let Some((_, until, _)) = &mut self.notif_cur {
            if inside {
                // fare üstündeyken bildirim biraz daha kalsın
                *until = (*until).max(Instant::now() + Duration::from_millis(1500));
            }
            NOTIF
        } else if self.sarj.is_some() {
            dirty = true;
            CHARGE
        } else {
            inside = inside || self.pencere_acik || self.kaydirici.is_some();
            self.check_unpin(inside);
            inside = inside || self.pinned.is_some();
            if inside != self.expanded {
                self.expanded = inside;
                dirty = true;
            }
            if !inside && self.page != "main" {
                self.set_page("main");
            }
            if self.expanded { self.page_size() } else { self.small_size() }
        };
        if self.pomo_tick() {
            dirty = true;
        }
        self.izleyiciler();
        if self.pomo_running && self.son_kare.elapsed().as_millis() >= 500 {
            dirty = true; // çalışan sayaç
        }
        if self.expanded {
            // fare satırların / ikonların üstünde gezdikçe vurgu; sistem sayfası saniyede bir yenilenir
            let (fx, fy) = self.fare_ici();
            let surum = self.bildirimler.as_ref().and_then(|b| b.durum.lock().ok().map(|d| d.surum)).unwrap_or(0);
            let key = (surum, (fx / 6.0) as i32, (fy / 6.0) as i32);
            if key != self.fare_sig {
                self.fare_sig = key;
                dirty = true;
            }
            if self.page_a() < 1.0
                || (self.page == "sys" && self.son_kare.elapsed().as_millis() >= 1000)
                || (matches!(self.page, "vol" | "quick") && self.son_kare.elapsed().as_millis() >= 250)
                || self.flash.is_some_and(|(_, t)| t.elapsed().as_millis() < 900)
                || self.acilan.is_some_and(|(_, t)| t.elapsed().as_millis() < 800)
            {
                dirty = true;
            }
        }
        self.set_target(want);
        if self.step_anim() {
            dirty = true;
        }
        if dirty {
            self.son_kare = Instant::now();
            self.render(hwnd);
        }
        // boştayken seyrek uyan; fare gelince hemen hızlan
        let busy = self.expanded || self.notif_cur.is_some() || self.selam.is_some() || self.sarj.is_some() || self.anim.is_some() || self.acc_a > 0.005 && self.accent_target.is_none();
        let iv = if busy { 16 } else { 60 };
        if iv != self.poll_ms {
            self.poll_ms = iv;
            unsafe {
                SetTimer(hwnd, T_POLL, iv, None);
            }
        }
    }

    fn saniye(&mut self, hwnd: HWND) {
        let mut dirty = false;
        let m = veri::mtime(&self.ayar_yolu);
        if m != self.ayar_mtime {
            self.ayar_mtime = m;
            self.ayar_uygula(false);
            dirty = true;
        }
        if self.test {
            if let Some(d) = self.bildirimler.as_ref().and_then(|b| b.durum.lock().ok().map(|d| (d.erisim, d.gecmis.len()))) {
                let k = format!("{:?} {}", d.0, d.1);
                if k != self.test_notif {
                    veri::log(&self.dir, &format!("ada-test bildirim: erişim {:?}, merkezde {} bildirim", d.0, d.1));
                    self.test_notif = k;
                }
            }
            // ölçümler: geliştirme kipinde sayfa kapalıyken de okunur ve 3. saniyede günlüğe yazılır
            if let Some(o) = &self.olcer {
                o.aktif.store(true, std::sync::atomic::Ordering::Relaxed);
                if self.t0.elapsed().as_secs() == 5 {
                    veri::log(&self.dir, &format!("ada-test ölçüm: {:?}", o.oku()));
                    if let Some(s) = &self.ses {
                        let d = s.oku();
                        veri::log(&self.dir, &format!("ada-test ses: ok={} ana={:.2} sessiz={} uygulama={}", d.ok, d.master, d.mute, d.apps.len()));
                    }
                    veri::log(&self.dir, &format!("ada-test pano: {} kayıt, notlar: {}", self.clips.len(), self.notlar.len()));
                }
            }
        }
        if veri::mtime(&self.dir.join("notlar.json")) != self.notlar_mtime {
            self.notlar_oku(); // ayarlar ya da başka bir yerden değişti
            dirty = true;
        }
        self.pil_bak();
        let (hm, _) = veri::now_hm();
        if hm != self.saat {
            self.saat = hm;
            dirty = true;
        }
        // tam ekranda gizlen
        let fs = self.ayar.autohide && pencere::foreground_is_fullscreen(hwnd);
        if fs != self.gizli {
            self.gizli = fs;
            unsafe {
                let _ = ShowWindow(hwnd, if fs { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
            dirty = !fs;
        }
        if dirty {
            self.render(hwnd);
        }
    }
}

/// Adayı bu iş parçacığında çalıştırır (kendi mesaj döngüsüyle). test: geliştirme kipi.
pub fn calistir(dir: PathBuf, test: bool) {
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let ayar_yolu = dir.join("ada_ayar.json");
    crate::ikon::init(&dir);
    let mut ada = Ada {
        dir: dir.clone(),
        ayar_mtime: veri::mtime(&ayar_yolu),
        ayar_yolu,
        ayar: Ayar::default(),
        dpr: unsafe { GetDpiForSystem() } as f32 / 96.0,
        x: 0,
        y: 4,
        w: SMALL.0,
        h: SMALL.1,
        tw: SMALL.0,
        th: SMALL.1,
        anim: None,
        expanded: false,
        gizli: false,
        press: None,
        dragging: false,
        ciz: None,
        saat: veri::now_hm().0,
        poll_ms: 0,
        medya: None,
        bildirimler: None,
        notif_cur: None,
        page: "main",
        pinned: None,
        unpin_at: None,
        notif_scroll: 0,
        notif_logos: HashMap::new(),
        fare_sig: (0, 0, 0),
        page_t: Instant::now(),
        olcer: None,
        kisayollar: veri::read_json(&dir.join("kisayollar.json"))
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|k| {
                let path = k.get("path")?.as_str().filter(|p| !p.is_empty())?.to_string();
                Some(Kisayol { name: k.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string(), path })
            })
            .collect(),
        uyg_ikon: HashMap::new(),
        acilan: None,
        ses: None,
        hizli: None,
        quick_sub: None,
        quick_scroll: 0,
        kaydirici: None,
        kaydirici_son: -1.0,
        pomo_focus: true,
        pomo_running: false,
        pomo_end: Instant::now(),
        pomo_left: 0.0,
        notlar: Vec::new(),
        notlar_mtime: 0,
        notes_scroll: 0.0,
        clips: Vec::new(),
        skip_clip: false,
        flash: None,
        son_tekerlek: Instant::now(),
        selam: None,
        selam_img: None,
        sarj: None,
        fis: None,
        pil: None,
        istek: None,
        pencere_acik: false,
        sifre_bekle: None,
        test_notif: String::new(),
        hava: None,
        hava_veri: None,
        bilgi: Default::default(),
        art_ver: 0,
        art_small: None,
        art_big: None,
        accent_target: None,
        acc: (0.0, 0.0, 0.0),
        acc_a: 0.0,
        t0: Instant::now(),
        son_kare: Instant::now(),
        cubuk_sig: String::new(),
        test,
    };
    ada.ayar_uygula(true);
    ada.pomo_sifirla();
    ada.notlar_oku();
    match ciz::AdaCizici::new() {
        Ok(c) => ada.ciz = Some(c),
        Err(e) => {
            veri::log(&dir, &format!("ada çizicisi kurulamadı: {e}"));
            return;
        }
    }

    if let Some(out) = arg_val("--ada-png") {
        // geliştirme: --hava <tür> verilirse haller bu havayla çizilir
        if std::env::args().any(|a| a == "--bildirim") {
            let logo = arg_val("--kapak").and_then(|p| std::fs::read(p).ok()).map(std::sync::Arc::new);
            let ornek = |id: u32, app: &str, t: &str, b: &str| bildirim::Bildirim {
                id, app: app.into(), title: t.into(), body: b.into(), logo: logo.clone(), aumid: String::new(),
                ts: medya_simdi() - id as i64 * 36_000_000_000,
            };
            let l = ada.logo(&logo, ciz::NOTIF_ICON);
            ada.notif_cur = Some((ornek(1, "WhatsApp", "Ayşe", "Akşam yemeğe geliyor musun? Haber ver."), Instant::now(), l));
            let n = bildirim::Bildirimler::bos();
            if let Ok(mut d) = n.durum.lock() {
                d.erisim = bildirim::Erisim::Tamam;
                d.gecmis = vec![ornek(1, "WhatsApp", "Ayşe", "Akşam yemeğe geliyor musun?"), ornek(2, "Outlook", "Toplantı", ""), ornek(30, "", "Güncelleme hazır", "Yeniden başlatınca kurulacak")];
            }
            ada.bildirimler = Some(n);
        }
        if let Some(k) = arg_val("--hava") {
            ada.hava_veri = Some(hava::Veri { temp: 12.8, kind: k.clone(), desc: hava::desc_of(&k).into(), place: "İzmit, Kocaeli".into() });
        }
        // geliştirme: --kapak <resim> verilirse müzik halleri de bu kapakla çizilir
        if let Some(k) = arg_val("--kapak").and_then(|p| std::fs::read(p).ok()) {
            ada.bilgi = medya::Bilgi {
                title: "Deneme Şarkısı — Uzun Bir Başlık".into(),
                artist: "Sanatçı Adı".into(),
                playing: true,
                art: Some(std::sync::Arc::new(k)),
                art_ver: 1,
                can_prev: true,
                can_next: false,
                dur: 214.0,
                pos: 83.0,
                ..Default::default()
            };
            ada.build_art();
            if let Some(t) = ada.accent_target {
                ada.acc = t;
                ada.acc_a = 1.0;
            }
        }
        png_disa_aktar(&mut ada, PathBuf::from(out));
        return;
    }

    let hinst: HINSTANCE = unsafe { GetModuleHandleW(None).unwrap().into() };
    let class = w!("DinamikAda.AdaRs");
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: hinst,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap() },
        lpszClassName: class,
        ..Default::default()
    };
    unsafe { RegisterClassExW(&wc) };
    // görev çubuğu ve açılış yer tutucusu adayı bu başlıkla bulur
    let title: PCWSTR = if test { w!("DinamikAda.AdaTest") } else { w!("DinamikAda.Ada") };
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_ACCEPTFILES,
            class, title, WS_POPUP, 0, 0, 10, 10, None, None, hinst, None,
        )
    };
    if hwnd.0 == 0 {
        veri::log(&dir, "ada penceresi oluşturulamadı");
        return;
    }
    ada.dpr = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    ada.medya = Some(medya::Medya::baslat());
    ada.bildirimler = Some(bildirim::Bildirimler::baslat());
    ada.olcer = Some(olcum::Olcer::baslat());
    ada.ses = Some(ses::Ses::baslat());
    ada.hizli = Some(hizli_izle::Hizli::baslat());
    unsafe {
        let _ = windows::Win32::System::DataExchange::AddClipboardFormatListener(hwnd);
    }
    ada.pano_ekle(pano::oku(hwnd));
    ada.hava = Some(hava::Hava::baslat(ada.ayar.hava.clone()));
    if let (Some(h), Some(o)) = (&ada.hava, &ada.olcer) {
        let _ = crate::masaustu::VERI.set((h.veri.clone(), o.veri.clone()));
    }
    ada.render(hwnd);
    ADA.with(|a| *a.borrow_mut() = Some(ada));
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, T_SANIYE, 1000, None);
        SetTimer(hwnd, T_SELAM, 450, None);
        if let Some(s) = arg_val("--sure").and_then(|s| s.parse::<u32>().ok()) {
            SetTimer(hwnd, T_BITIR, s * 1000, None);
        }
    }
    if test {
        // geliştirme: --kutu-test not|sifre|secici pencereyi açılışta açar (sonuç kaydedilmez)
        let istek = match arg_val("--kutu-test").as_deref() {
            Some("not") => Some(Istek::Not),
            Some("sifre") => Some(Istek::Sifre("EvAgim_5G".into(), true)),
            Some("secici") => Some(Istek::Secici),
            _ => None,
        };
        with(|a| a.istek = istek);
    }
    with(|a| a.poll(hwnd));
    veri::log(&dir, &format!("rust ada açıldı: {:.2} sn", veri::since_process_start()));
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Geliştirme: adanın birkaç halini PNG olarak yazar (görsel karşılaştırma için).
fn png_disa_aktar(ada: &mut Ada, out: PathBuf) {
    let _ = std::fs::create_dir_all(&out);
    // örnek ölçümler ve kısayollar (kullanıcının dosyasına yazılmaz)
    let o = olcum::Olcum { cpu: 23.0, ram: 88.0, disk: 4.0, disk_etkinlik: true, down: 1_540_000.0, up: 61_000.0 };
    ada.olcer = Some(olcum::Olcer { veri: std::sync::Arc::new(std::sync::Mutex::new(o)), aktif: Default::default() });
    let uyg = |n: &str, v: f32, m: bool| ses::Uyg { name: n.into(), vol: v, mute: m };
    ada.ses = Some(ses::Ses::ornek(ses::Durum {
        ok: true, err: String::new(), master: 0.64, mute: false,
        apps: vec![uyg("Spotify", 0.8, false), uyg("chrome", 0.45, false), uyg("Discord", 0.3, true)],
    }));
    let h = hizli_izle::Hizli::bos();
    {
        let mut d = h.d.lock().unwrap();
        d.ok = true;
        d.wifi = Some(true);
        d.bt = Some(false);
        d.brightness = Some(70);
        d.power = Some("performans".into());
        d.lists.insert("wifi", json!({"ok": true, "on": true, "networks": [
            {"ssid": "EvAgim_5G", "bars": 4, "secure": true, "connected": true, "saved": true},
            {"ssid": "Komsu", "bars": 2, "secure": true, "connected": false, "saved": false},
            {"ssid": "Kafe Misafir", "bars": 1, "secure": false, "connected": false, "saved": true}]}));
    }
    ada.hizli = Some(h);
    ada.notlar = vec![("Faturayı öde".into(), true), ("Yarın 10:00 toplantı için sunumu bitir ve ekibe gönder".into(), false), ("Süt al".into(), false)];
    ada.clips = vec!["https://example.com/belge".into(), "Merhaba, toplantı saat üçte.".into(), "42".into()];
    ada.pomo_running = true;
    ada.pomo_end = Instant::now() + Duration::from_secs(14 * 60 + 32);
    if ada.kisayollar.is_empty() {
        for p in [r"C:\Windows\explorer.exe", r"C:\Windows\System32\notepad.exe", r"C:\Windows\System32\cmd.exe"] {
            ada.kisayollar.push(Kisayol { name: String::new(), path: p.into() });
        }
    }
    let small = if ada.notif_cur.is_some() { NOTIF } else { ada.small_size() };
    ada.page_t = Instant::now() - Duration::from_secs(1);
    let haller: [(&str, (f32, f32), bool, Sekil); 13] = [
        ("selam", GREET, false, Sekil::Kapsul),
        ("sarj", CHARGE, false, Sekil::Kapsul),
        ("ses", (SYS.0, SYS.1 + TAB_H), true, Sekil::Kapsul),
        ("pomo", (0.0, 0.0), true, Sekil::Kapsul),
        ("pano", (SYS.0, SYS.1 + TAB_H), true, Sekil::Kapsul),
        ("hizli", (SYS.0, SYS.1 + TAB_H), true, Sekil::Kapsul),
        ("wifi", (0.0, 0.0), true, Sekil::Kapsul),
        ("kucuk", small, false, Sekil::Kapsul),
        ("buyuk", (BIG.0, BIG.1 + TAB_H), true, Sekil::Kapsul),
        ("centik", small, false, Sekil::Centik),
        ("sistem", (SYS.0, SYS.1 + TAB_H), true, Sekil::Kapsul),
        ("uygulamalar", (SYS.0, SYS.1 + TAB_H), true, Sekil::Kapsul),
        ("notif_sayfa", (SYS.0, ciz::notif_sayfa_h(ada.notif_gecmis().len()) + TAB_H), true, Sekil::Kapsul),
    ];
    let dpr = ada.dpr;
    for (ad, (w, h), exp, sh) in haller {
        ada.quick_sub = None;
        ada.selam = (ad == "selam").then(|| (Instant::now() - Duration::from_millis(1500), false));
        ada.sarj = (ad == "sarj").then(|| Instant::now() - Duration::from_millis(1500));
        ada.pil = Some(64);
        match ad {
            "ses" => ada.page = "vol",
            "pomo" => ada.page = "pomo",
            "pano" => ada.page = "clip",
            "hizli" => ada.page = "quick",
            "wifi" => {
                ada.page = "quick";
                ada.quick_sub = Some("wifi");
            }
            "sistem" => ada.page = "sys",
            "uygulamalar" => ada.page = "apps",
            "notif_sayfa" => {
                if ada.bildirimler.is_none() {
                    continue;
                }
                ada.page = "notif";
            }
            _ => {}
        }
        if exp {
            ada.notif_cur = None;
        }
        let (w, h) = if w == 0.0 { ada.page_size() } else { (w, h) };
        ada.w = w;
        ada.h = h;
        ada.expanded = exp;
        ada.ayar.shape = sh;
        let pw = ((w + 2.0 * PAY) * dpr).ceil() as i32;
        let ph = ((h + 2.0 * PAY) * dpr).ceil() as i32;
        let sahne = ada.sahne(false);
        let Some(c) = ada.ciz.as_mut() else { return };
        if c.ciz(&sahne, pw, ph, dpr, PAY, PAY).is_err() {
            continue;
        }
        if let Some((iw, ih, px)) = c.pixels() {
            let _ = ciz::png_yaz(&out.join(format!("{ad}.png")), iw, ih, &px, (88, 104, 128));
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            match wp.0 {
                T_POLL => {
                    with(|a| a.poll(hwnd));
                    pencere_isle(hwnd);
                }
                T_SANIYE => {
                    with(|a| a.saniye(hwnd));
                }
                T_BITIR => {
                    PostQuitMessage(0);
                }
                T_SELAM => {
                    let _ = KillTimer(hwnd, T_SELAM);
                    with(|a| a.selam_baslat());
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            if with(|a| {
                let (x, y) = a.fare_ici();
                let r = a.kaydirici_bas((x, y));
                if r {
                    a.render(hwnd);
                }
                r
            }) == Some(true)
            {
                SetCapture(hwnd);
                return LRESULT(0);
            }
            with(|a| {
                a.press = Some((p, (a.x, a.y)));
                a.dragging = false;
            });
            SetCapture(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if with(|a| a.kaydirici.is_some()) == Some(true) {
                with(|a| {
                    let y = a.fare_ici().1;
                    a.kaydirici_ayarla(y);
                    a.render(hwnd);
                });
                return LRESULT(0);
            }
            if wp.0 & 0x0001 != 0 {
                // sol tuş basılı (MK_LBUTTON)
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                with(|a| {
                    let Some((p0, (x0, y0))) = a.press else { return };
                    let (dx, dy) = ((p.x - p0.x) as f32 / a.dpr, (p.y - p0.y) as f32 / a.dpr);
                    if !a.dragging && (dx.abs() > 6.0 || dy.abs() > 6.0) {
                        a.dragging = true;
                    }
                    if a.dragging {
                        a.move_clamped(x0 + dx.round() as i32, y0 + dy.round() as i32);
                        if a.ayar.shape == Sekil::Centik {
                            a.y = 0; // çentik üst kenara yapışık kalır, yalnızca yatay taşınır
                        }
                        a.render(hwnd);
                    }
                });
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            if with(|a| a.kaydirici.take().is_some()) == Some(true) {
                return LRESULT(0);
            }
            with(|a| {
                let was_drag = a.dragging;
                a.press = None;
                a.dragging = false;
                if was_drag {
                    a.apply_shape_position();
                    a.konum_kaydet(true);
                } else {
                    let mut p = POINT::default();
                    let _ = GetCursorPos(&mut p);
                    let x = p.x as f32 / a.dpr - (a.x as f32 + (W - a.w) / 2.0);
                    let y = p.y as f32 / a.dpr - (a.y + a.test_kayma()) as f32;
                    a.tikla(hwnd, x, y);
                    a.render(hwnd);
                }
            });
            pencere_isle(hwnd);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            with(|a| {
                a.menu(hwnd);
                a.render(hwnd);
            });
            pencere_isle(hwnd);
            LRESULT(0)
        }
        WM_DROPFILES => {
            use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
            let h = HDROP(wp.0 as isize);
            let n = DragQueryFileW(h, u32::MAX, None);
            let mut yollar = Vec::new();
            for i in 0..n {
                let mut buf = [0u16; 1024];
                let l = DragQueryFileW(h, i, Some(&mut buf)) as usize;
                yollar.push(String::from_utf16_lossy(&buf[..l]));
            }
            DragFinish(h);
            with(|a| {
                for y in &yollar {
                    a.kisayol_ekle(y);
                }
                a.set_page("apps");
                a.render(hwnd);
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp.0 >> 16) & 0xffff) as u16 as i16;
            with(|a| {
                a.tekerlek(delta);
                a.render(hwnd);
            });
            LRESULT(0)
        }
        WM_COPYDATA => {
            // görev çubuğu bir sayfayı açtırır: dwData=2, veri sayfa adı (ör. "notif")
            let cds = &*(lp.0 as *const windows::Win32::System::DataExchange::COPYDATASTRUCT);
            if cds.dwData != 2 || cds.lpData.is_null() {
                return LRESULT(0);
            }
            let ad = std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize);
            let page: &'static str = match ad {
                b"notif" => "notif",
                b"main" => "main",
                b"sys" => "sys",
                b"apps" => "apps",
                b"quick" => "quick",
                b"pomo" => "pomo",
                b"clip" => "clip",
                b"vol" => "vol",
                _ => return LRESULT(0), // henüz yok (sekmeler Faz 1e'de): çubuk kendi yedeğine döner
            };
            with(|a| {
                a.pin_open(page);
                a.render(hwnd);
            });
            LRESULT(1)
        }
        WM_CLIPBOARDUPDATE => {
            with(|a| {
                if std::mem::take(&mut a.skip_clip) {
                    return;
                }
                a.pano_ekle(pano::oku(hwnd));
            });
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wp.0 & 0xffff) as f32;
            with(|a| {
                a.dpr = dpi / 96.0;
                a.render(hwnd);
            });
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            with(|a| {
                let (x, y) = (a.x, a.y);
                a.move_clamped(x, y);
                a.render(hwnd);
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn medya_simdi() -> i64 {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as i64 / 100).unwrap_or(0);
    unix + 116_444_736_000_000_000
}

const AY: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
const GUN: [&str; 7] = ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"];

/// 1601'den beri 100 ns (UTC) -> yerel saat ve yerel gün numarası
fn yerel(ts: i64) -> Option<(windows::Win32::Foundation::SYSTEMTIME, i64)> {
    use windows::Win32::System::Time::*;
    let ft = FILETIME { dwLowDateTime: ts as u32, dwHighDateTime: (ts >> 32) as u32 };
    let (mut utc, mut loc) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let mut lft = FILETIME::default();
    unsafe {
        FileTimeToSystemTime(&ft, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut loc).ok()?;
        SystemTimeToFileTime(&loc, &mut lft).ok()?;
    }
    let l = ((lft.dwHighDateTime as i64) << 32) | lft.dwLowDateTime as i64;
    Some((loc, l / 864_000_000_000))
}

/// Bildirim zamanı: bugünse "14:05", dünse "Dün 14:05", değilse "3 Ara 14:05"
fn zaman_metni(ts: i64) -> String {
    let (Some((t, gun)), Some((_, bugun))) = (yerel(ts), yerel(medya_simdi())) else { return String::new() };
    let hm = format!("{:02}:{:02}", t.wHour, t.wMinute);
    if gun == bugun {
        hm
    } else if gun == bugun - 1 {
        format!("Dün {hm}")
    } else {
        let ay: String = AY[(t.wMonth as usize).clamp(1, 12) - 1].chars().take(3).collect();
        format!("{} {ay} {hm}", t.wDay)
    }
}

/// "21 Aralık Pazartesi"
fn bugun_baslik() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{} {} {}", t.wDay, AY[(t.wMonth as usize).clamp(1, 12) - 1], GUN[t.wDayOfWeek as usize % 7])
}

/// İstenen pencereyi açar (ADA ödünç alınmamışken çağrılmalı) ve sonucunu uygular.
fn pencere_isle(hwnd: HWND) {
    let Some((istek, dir, var_olan, konum)) = with(|a| {
        let i = a.istek.take()?;
        a.pencere_acik = true;
        let konum = (
            ((a.x as f32 + W / 2.0) * a.dpr) as i32,
            ((a.y + a.test_kayma()) as f32 * a.dpr + (a.h + 12.0) * a.dpr) as i32,
        );
        Some((i, a.dir.clone(), a.kisayollar.iter().map(|k| k.path.clone()).collect::<Vec<_>>(), konum))
    })
    .flatten() else {
        return;
    };
    match istek {
        Istek::Not => {
            if let Some(t) = kutu::not_iste(&dir) {
                with(|a| a.not_ekle(t));
            }
        }
        Istek::Sifre(ssid, yanlis) => {
            if let Some(pw) = kutu::sifre_iste(&dir, &ssid, yanlis, konum) {
                with(|a| a.sifreyle_baglan(ssid, pw));
            }
        }
        Istek::Secici => {
            let secilen = kutu::uygulama_sec(&dir, &var_olan);
            with(|a| {
                for p in &secilen {
                    a.kisayol_ekle(p);
                }
                if !secilen.is_empty() {
                    a.set_page("apps");
                }
            });
        }
    }
    with(|a| {
        a.pencere_acik = false;
        a.render(hwnd);
    });
}
