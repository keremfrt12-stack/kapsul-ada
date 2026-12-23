// Dinamik Ada v2.1
// Windows medya oturumu (Windows.Media.Control): çalan şarkı, kapak, konum, komutlar.
// Ayrı bir iş parçacığında yoklar; ada her karede yalnızca son bilgiyi okur (Python: MediaWatcher).
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Oturum,
    GlobalSystemMediaTransportControlsSessionManager as Yonetici,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Durum,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

#[derive(Clone, Default)]
pub struct Bilgi {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// kapağın ham baytları (PNG/JPEG); art_ver her yeni kapakta artar
    pub art: Option<Arc<Vec<u8>>>,
    pub art_ver: u64,
    /// birden fazla şarkıda aynı çıkan görsel: uygulama logosu (renk yansıtılmaz)
    pub art_generic: bool,
    pub can_prev: bool,
    pub can_next: bool,
    pub can_seek: bool,
    pub pos: f64,
    pub dur: f64,
    pub t_at: Option<Instant>,
}

impl Bilgi {
    /// Şu anki çalma konumu (sn): son okumadan bu yana geçen süre eklenir.
    pub fn live_pos(&self) -> f64 {
        if self.dur <= 0.0 {
            return 0.0;
        }
        let gecen = if self.playing { self.t_at.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0) } else { 0.0 };
        (self.pos + gecen).clamp(0.0, self.dur)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Komut {
    Onceki,
    Sonraki,
    OynatDuraklat,
}

enum Istek {
    Komut(Komut),
    Sar(f64),
}

pub struct Medya {
    pub bilgi: Arc<Mutex<Bilgi>>,
    tx: Sender<Istek>,
}

impl Medya {
    pub fn baslat() -> Medya {
        let bilgi = Arc::new(Mutex::new(Bilgi::default()));
        let (tx, rx) = channel();
        let b = bilgi.clone();
        std::thread::spawn(move || calis(b, rx));
        Medya { bilgi, tx }
    }

    pub fn oku(&self) -> Bilgi {
        self.bilgi.lock().map(|b| b.clone()).unwrap_or_default()
    }

    pub fn komut(&self, k: Komut) {
        if k == Komut::OynatDuraklat {
            // anında görsel geri bildirim
            if let Ok(mut b) = self.bilgi.lock() {
                b.pos = b.live_pos();
                b.t_at = Some(Instant::now());
                b.playing = !b.playing;
            }
        }
        let _ = self.tx.send(Istek::Komut(k));
    }

    pub fn sar(&self, sn: f64) {
        if let Ok(mut b) = self.bilgi.lock() {
            b.pos = sn;
            b.t_at = Some(Instant::now());
        }
        let _ = self.tx.send(Istek::Sar(sn));
    }
}

fn ozet(b: &[u8]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    b.hash(&mut h);
    h.finish()
}

/// Çalan oturumu tercih et (tarayıcıdaki boşta oturum Spotify'ı gölgelemesin).
fn oturum_sec(m: &Yonetici) -> Option<Oturum> {
    let cur = m.GetCurrentSession().ok();
    let caliyor = |s: &Oturum| {
        s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).map(|d| d == Durum::Playing).unwrap_or(false)
    };
    if let Some(c) = &cur {
        if caliyor(c) {
            return cur;
        }
    }
    if let Ok(list) = m.GetSessions() {
        for s in list {
            if caliyor(&s) {
                return Some(s);
            }
        }
    }
    cur
}

fn kapak_oku(s: &Oturum) -> Option<Vec<u8>> {
    let p = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let thumb = p.Thumbnail().ok()?;
    let st = thumb.OpenReadAsync().ok()?.get().ok()?;
    let n = st.Size().ok()? as u32;
    if n == 0 || n > 20_000_000 {
        return None;
    }
    let r = DataReader::CreateDataReader(&st).ok()?;
    r.LoadAsync(n).ok()?.get().ok()?;
    let mut buf = vec![0u8; n as usize];
    r.ReadBytes(&mut buf).ok()?;
    Some(buf)
}

/// 100 ns biriminde şimdiki UTC zamanı (1601'den beri; WinRT DateTime ile aynı)
fn simdi_100ns() -> i64 {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as i64 / 100).unwrap_or(0);
    unix + 116_444_736_000_000_000
}

struct Izleyici {
    key: (String, String),
    key_time: Instant,
    art: Option<Arc<Vec<u8>>>,
    art_ver: u64,
    seen: HashMap<u64, HashSet<(String, String)>>,
}

impl Izleyici {
    fn generic(&self, h: u64) -> bool {
        self.seen.get(&h).map(|s| s.len() >= 2).unwrap_or(false)
    }

    /// Kapağı kararlı tutar: genel logo gerçek kapağın yerine geçmez (yanıp sönmesin).
    fn kapak_guncelle(&mut self, data: Vec<u8>) {
        let h = ozet(&data);
        self.seen.entry(h).or_default().insert(self.key.clone());
        let generic = self.generic(h);
        let take = match &self.art {
            None => true,
            Some(cur) if **cur != data => {
                let cur_generic = self.generic(ozet(cur));
                (cur_generic && !generic) || (!generic && data.len() >= cur.len())
            }
            _ => false,
        };
        if take {
            self.art = Some(Arc::new(data));
            self.art_ver += 1;
        }
    }

    fn yenile(&mut self, m: &Yonetici) -> (Bilgi, Option<Oturum>) {
        let Some(s) = oturum_sec(m) else {
            self.key = Default::default();
            self.art = None;
            return (Bilgi::default(), None);
        };
        let p = s.TryGetMediaPropertiesAsync().ok().and_then(|o| o.get().ok());
        let title = p.as_ref().and_then(|p| p.Title().ok()).map(|x| x.to_string()).unwrap_or_default();
        let artist = p.as_ref().and_then(|p| p.Artist().ok()).map(|x| x.to_string()).unwrap_or_default();
        let pi = s.GetPlaybackInfo().ok();
        let playing = pi.as_ref().and_then(|p| p.PlaybackStatus().ok()) == Some(Durum::Playing);
        let ctl = pi.as_ref().and_then(|p| p.Controls().ok());
        let can_prev = ctl.as_ref().and_then(|c| c.IsPreviousEnabled().ok()).unwrap_or(true);
        let can_next = ctl.as_ref().and_then(|c| c.IsNextEnabled().ok()).unwrap_or(true);
        let can_seek = ctl.as_ref().and_then(|c| c.IsPlaybackPositionEnabled().ok()).unwrap_or(false);
        let key = (title.clone(), artist.clone());
        if key != self.key {
            // şarkı değişti
            self.key = key;
            self.art = None;
            self.art_ver += 1;
            self.key_time = Instant::now();
        }
        if let Some(d) = kapak_oku(&s) {
            self.kapak_guncelle(d);
        }
        let (mut pos, mut dur) = (0.0, 0.0);
        if let Ok(tl) = s.GetTimelineProperties() {
            let sec = |v: windows::core::Result<windows::Foundation::TimeSpan>| v.map(|t| t.Duration as f64 / 1e7).unwrap_or(0.0);
            dur = (sec(tl.EndTime()) - sec(tl.StartTime())).max(0.0);
            pos = sec(tl.Position());
            if let Ok(lu) = tl.LastUpdatedTime() {
                let age = (simdi_100ns() - lu.UniversalTime) as f64 / 1e7;
                if playing && age > 0.0 && age < 3600.0 {
                    pos += age;
                }
            }
        }
        let generic = self.art.as_ref().map(|a| self.generic(ozet(a))).unwrap_or(false);
        let b = Bilgi {
            title,
            artist,
            playing,
            art: self.art.clone(),
            art_ver: self.art_ver,
            art_generic: generic,
            can_prev,
            can_next,
            can_seek,
            pos: if dur > 0.0 { pos.min(dur) } else { 0.0 },
            dur,
            t_at: Some(Instant::now()),
        };
        (b, Some(s))
    }

    /// Yeni şarkıda kapak geç gelir: ilk saniyelerde sık bak.
    fn bekleme(&self) -> Duration {
        let age = self.key_time.elapsed().as_secs_f32();
        let fast = age < 8.0 || ((self.art.is_none() || self.art.as_ref().map(|a| self.generic(ozet(a))).unwrap_or(false)) && age < 25.0);
        Duration::from_millis(if fast { 350 } else { 1000 })
    }
}

fn medya_tusu(k: Komut) {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let vk = match k {
        Komut::Onceki => VK_MEDIA_PREV_TRACK,
        Komut::Sonraki => VK_MEDIA_NEXT_TRACK,
        Komut::OynatDuraklat => VK_MEDIA_PLAY_PAUSE,
    };
    let mut a = INPUT { r#type: INPUT_KEYBOARD, ..Default::default() };
    a.Anonymous.ki.wVk = vk;
    let mut b = a;
    b.Anonymous.ki.dwFlags = KEYEVENTF_KEYUP;
    unsafe { SendInput(&[a, b], std::mem::size_of::<INPUT>() as i32) };
}

fn calis(bilgi: Arc<Mutex<Bilgi>>, rx: Receiver<Istek>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let m = loop {
        match Yonetici::RequestAsync().and_then(|o| o.get()) {
            Ok(m) => break m,
            Err(_) => std::thread::sleep(Duration::from_secs(5)),
        }
    };
    let mut iz = Izleyici { key: Default::default(), key_time: Instant::now(), art: None, art_ver: 0, seen: HashMap::new() };
    loop {
        let (b, s) = iz.yenile(&m);
        if let Ok(mut g) = bilgi.lock() {
            *g = b;
        }
        match rx.recv_timeout(iz.bekleme()) {
            Ok(Istek::Komut(k)) => {
                let Some(s) = s else { continue };
                let ok = match k {
                    Komut::Onceki => s.TrySkipPreviousAsync(),
                    Komut::Sonraki => s.TrySkipNextAsync(),
                    Komut::OynatDuraklat => s.TryTogglePlayPauseAsync(),
                }
                .and_then(|o| o.get())
                .unwrap_or(false);
                if !ok && k != Komut::OynatDuraklat {
                    // uygulama (ör. tarayıcı) komutu kabul etmedi: medya tuşunu gönder
                    medya_tusu(k);
                }
            }
            Ok(Istek::Sar(sn)) => {
                if let Some(s) = s {
                    let _ = s.TryChangePlaybackPositionAsync((sn * 1e7) as i64).and_then(|o| o.get());
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => return,
        }
    }
}
