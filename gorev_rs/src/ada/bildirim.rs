// Dinamik Ada v2.1
// Windows bildirimleri (UserNotificationListener): yeni gelenler adada kısa süre görünür, bildirim
// merkezindekiler geçmiş sayfasında listelenir. Ayrı iş parçacığında saniyede bir okunur.
// Python: island_qt.NotificationWatcher.
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::Foundation::Size;
use windows::Storage::Streams::DataReader;
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

#[derive(Clone, Debug)]
pub struct Bildirim {
    pub id: u32,
    pub app: String,
    pub title: String,
    pub body: String,
    pub logo: Option<Arc<Vec<u8>>>,
    pub aumid: String,
    /// oluşturulma zamanı: 1601'den beri 100 ns (Windows FILETIME)
    pub ts: i64,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Erisim {
    #[default]
    Basliyor,
    Tamam,
    Yok,
    Hata,
}

#[derive(Default)]
pub struct Durum {
    pub erisim: Erisim,
    /// bildirim merkezindekiler, yeniden eskiye
    pub gecmis: Vec<Bildirim>,
    /// geçmiş değişince artar (ada yeniden çizsin)
    pub surum: u64,
    /// adada gösterilmeyi bekleyen yeni bildirimler
    pub kuyruk: VecDeque<Bildirim>,
}

enum Istek {
    Kaldir(u32),
    Temizle,
}

pub struct Bildirimler {
    pub durum: Arc<Mutex<Durum>>,
    tx: Sender<Istek>,
}

impl Bildirimler {
    pub fn baslat() -> Bildirimler {
        let durum = Arc::new(Mutex::new(Durum::default()));
        let (tx, rx) = channel();
        let d = durum.clone();
        std::thread::spawn(move || calis(d, rx));
        Bildirimler { durum, tx }
    }

    /// Geliştirme: Windows'u okumayan boş nesne (PNG dışa aktarma için).
    pub fn bos() -> Bildirimler {
        Bildirimler { durum: Arc::new(Mutex::new(Durum::default())), tx: channel().0 }
    }

    pub fn siradaki(&self) -> Option<Bildirim> {
        self.durum.lock().ok()?.kuyruk.pop_front()
    }

    /// Bildirimi merkezden kaldırır (Windows silemese de listede gizli kalır).
    pub fn kaldir(&self, id: u32) {
        if let Ok(mut d) = self.durum.lock() {
            d.gecmis.retain(|b| b.id != id);
            d.surum += 1;
        }
        let _ = self.tx.send(Istek::Kaldir(id));
    }

    pub fn temizle(&self) {
        if let Ok(mut d) = self.durum.lock() {
            d.gecmis.clear();
            d.surum += 1;
        }
        let _ = self.tx.send(Istek::Temizle);
    }
}

fn logo_oku(n: &UserNotification) -> Option<Vec<u8>> {
    let r = n.AppInfo().ok()?.DisplayInfo().ok()?.GetLogo(Size { Width: 128.0, Height: 128.0 }).ok()?;
    let st = r.OpenReadAsync().ok()?.get().ok()?;
    let n = st.Size().ok()? as u32;
    if n == 0 || n > 5_000_000 {
        return None;
    }
    let rd = DataReader::CreateDataReader(&st).ok()?;
    rd.LoadAsync(n).ok()?.get().ok()?;
    let mut buf = vec![0u8; n as usize];
    rd.ReadBytes(&mut buf).ok()?;
    Some(buf)
}

fn oku(n: &UserNotification) -> Bildirim {
    let info = n.AppInfo().ok();
    let app = info.as_ref().and_then(|i| i.DisplayInfo().ok()).and_then(|d| d.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default();
    let aumid = info
        .as_ref()
        .and_then(|i| i.AppUserModelId().ok().map(|s| s.to_string()).filter(|s| !s.is_empty()))
        .or_else(|| info.as_ref().and_then(|i| i.PackageFamilyName().ok()).map(|p| p.to_string()).filter(|p| !p.is_empty()).map(|p| format!("{p}!App")))
        .unwrap_or_default();
    // Windows dinleyicisi toast görsellerini (profil fotoğrafı) vermez: yalnızca metin ve uygulama logosu
    let texts: Vec<String> = (|| {
        let b = n.Notification().ok()?.Visual().ok()?.GetBinding(&KnownNotificationBindings::ToastGeneric().ok()?).ok()?;
        Some(b.GetTextElements().ok()?.into_iter().filter_map(|t| t.Text().ok().map(|s| s.to_string())).collect())
    })()
    .unwrap_or_default();
    Bildirim {
        id: n.Id().unwrap_or(0),
        app,
        title: texts.first().cloned().unwrap_or_default(),
        body: texts.get(1..).map(|t| t.join(" ")).unwrap_or_default(),
        logo: logo_oku(n).map(Arc::new),
        aumid,
        ts: n.CreationTime().map(|t| t.UniversalTime).unwrap_or(0),
    }
}

fn calis(durum: Arc<Mutex<Durum>>, rx: Receiver<Istek>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let set = |e: Erisim| {
        if let Ok(mut d) = durum.lock() {
            d.erisim = e;
        }
    };
    let Ok(l) = UserNotificationListener::Current() else { return set(Erisim::Hata) };
    let mut access = l.GetAccessStatus().unwrap_or(UserNotificationListenerAccessStatus::Denied);
    if access == UserNotificationListenerAccessStatus::Unspecified {
        access = l.RequestAccessAsync().and_then(|o| o.get()).unwrap_or(access);
    }
    if access != UserNotificationListenerAccessStatus::Allowed {
        return set(Erisim::Yok); // Ayarlar > Gizlilik > Bildirimler
    }
    set(Erisim::Tamam);
    let mut parsed: HashMap<u32, Bildirim> = HashMap::new();
    let mut dismissed: HashSet<u32> = HashSet::new();
    let mut seen: Option<HashSet<u32>> = None;
    loop {
        // adadan gelen silme istekleri
        while let Ok(i) = rx.try_recv() {
            match i {
                Istek::Kaldir(id) => {
                    dismissed.insert(id);
                    let _ = l.RemoveNotification(id);
                }
                Istek::Temizle => {
                    dismissed.extend(parsed.keys());
                    let _ = l.ClearNotifications();
                }
            }
        }
        if let Ok(items) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|o| o.get()) {
            let current: HashMap<u32, UserNotification> = items.into_iter().filter_map(|n| Some((n.Id().ok()?, n))).collect();
            for (id, n) in &current {
                parsed.entry(*id).or_insert_with(|| oku(n));
            }
            parsed.retain(|id, _| current.contains_key(id));
            dismissed.retain(|id| current.contains_key(id)); // merkezden gidenleri unut
            let mut hist: Vec<Bildirim> = parsed
                .values()
                .filter(|b| (!b.title.is_empty() || !b.body.is_empty()) && !dismissed.contains(&b.id))
                .cloned()
                .collect();
            hist.sort_by_key(|b| -b.ts);
            let ids: HashSet<u32> = current.keys().copied().collect();
            if let Ok(mut d) = durum.lock() {
                if hist.iter().map(|b| b.id).ne(d.gecmis.iter().map(|b| b.id)) {
                    d.gecmis = hist;
                    d.surum += 1;
                }
                // ilk okumada eski bildirimler gösterilmez
                if let Some(s) = &seen {
                    for id in ids.difference(s) {
                        if let Some(b) = parsed.get(id).filter(|b| !b.title.is_empty() || !b.body.is_empty()) {
                            d.kuyruk.push_back(b.clone());
                        }
                    }
                }
            }
            seen = Some(ids);
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}
