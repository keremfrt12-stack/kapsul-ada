// Dinamik Ada v2.1
// Ana ses ve uygulama başına ses (Windows Core Audio). COM işleri kendi iş parçacığında yapılır;
// sayfa açıkken sık (0.4 sn), kapalıyken seyrek (5 sn) okunur. Python: island_qt.VolumeWatcher.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::core::{ComInterface, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

#[derive(Clone, Debug, Default)]
pub struct Uyg {
    pub name: String,
    pub vol: f32,
    pub mute: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Durum {
    pub ok: bool,
    pub err: String,
    pub master: f32,
    pub mute: bool,
    /// en çok 5 uygulama, çalanlar önce
    pub apps: Vec<Uyg>,
}

/// key: "master" ya da uygulama adı
struct Komut {
    key: String,
    value: Option<f32>,
    mute: Option<bool>,
}

pub struct Ses {
    pub durum: Arc<Mutex<Durum>>,
    pub aktif: Arc<AtomicBool>,
    tx: Sender<Option<Komut>>,
}

impl Ses {
    pub fn baslat() -> Ses {
        let durum = Arc::new(Mutex::new(Durum::default()));
        let aktif = Arc::new(AtomicBool::new(false));
        let (tx, rx) = channel();
        let (d, a) = (durum.clone(), aktif.clone());
        std::thread::spawn(move || calis(d, a, rx));
        Ses { durum, aktif, tx }
    }

    /// Geliştirme: Windows'a dokunmayan örnek (PNG dışa aktarma için).
    pub fn ornek(d: Durum) -> Ses {
        Ses { durum: Arc::new(Mutex::new(d)), aktif: Default::default(), tx: channel().0 }
    }

    pub fn oku(&self) -> Durum {
        self.durum.lock().map(|d| d.clone()).unwrap_or_default()
    }

    /// Sayfa açılınca hemen oku.
    pub fn uyandir(&self) {
        let _ = self.tx.send(None);
    }

    /// Ekranda hemen görünsün diye iyimser günceller, sonra Windows'a uygular.
    pub fn ayarla(&self, key: &str, value: Option<f32>, mute: Option<bool>) {
        if let Ok(mut d) = self.durum.lock() {
            if key == "master" {
                d.master = value.unwrap_or(d.master);
                d.mute = mute.unwrap_or(d.mute);
            } else if let Some(a) = d.apps.iter_mut().find(|a| a.name == key) {
                a.vol = value.unwrap_or(a.vol);
                a.mute = mute.unwrap_or(a.mute);
            }
        }
        let _ = self.tx.send(Some(Komut { key: key.into(), value, mute }));
    }
}

fn surec_adi(pid: u32) -> String {
    if pid == 0 {
        return "Sistem".into();
    }
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return "Sistem".into() };
        let mut buf = [0u16; 512];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return "Sistem".into();
        }
        let yol = String::from_utf16_lossy(&buf[..n as usize]);
        let ad = yol.rsplit('\\').next().unwrap_or(&yol);
        ad.strip_suffix(".exe").or_else(|| ad.strip_suffix(".EXE")).unwrap_or(ad).to_string()
    }
}

/// (ad, oturumun sesi, durum) listesi
unsafe fn oturumlar(dev: &IMMDevice) -> windows::core::Result<Vec<(String, ISimpleAudioVolume, AudioSessionState)>> {
    let mgr: IAudioSessionManager2 = dev.Activate(CLSCTX_ALL, None)?;
    let en = mgr.GetSessionEnumerator()?;
    let mut out = Vec::new();
    for i in 0..en.GetCount()? {
        let Ok(c) = en.GetSession(i) else { continue };
        let Ok(c2) = c.cast::<IAudioSessionControl2>() else { continue };
        let Ok(sv) = c.cast::<ISimpleAudioVolume>() else { continue };
        let st = c.GetState().unwrap_or(AudioSessionStateInactive);
        out.push((surec_adi(c2.GetProcessId().unwrap_or(0)), sv, st));
    }
    Ok(out)
}

unsafe fn tur(en: &IMMDeviceEnumerator, komutlar: Vec<Komut>) -> windows::core::Result<Durum> {
    // varsayılan cihaz her turda yeniden alınır: kulaklık takılınca doğru cihaza geçer
    let dev = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
    let ep: IAudioEndpointVolume = dev.Activate(CLSCTX_ALL, None)?;
    if !komutlar.is_empty() {
        let ss = oturumlar(&dev)?;
        for k in komutlar {
            if k.key == "master" {
                if let Some(v) = k.value {
                    let _ = ep.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null());
                }
                if let Some(m) = k.mute {
                    let _ = ep.SetMute(m, std::ptr::null());
                }
            } else {
                for (_, sv, _) in ss.iter().filter(|(ad, _, _)| *ad == k.key) {
                    if let Some(v) = k.value {
                        let _ = sv.SetMasterVolume(v.clamp(0.0, 1.0), std::ptr::null());
                    }
                    if let Some(m) = k.mute {
                        let _ = sv.SetMute(m, std::ptr::null());
                    }
                }
            }
        }
    }
    let mut apps: HashMap<String, (Uyg, bool)> = HashMap::new();
    for (name, sv, st) in oturumlar(&dev)? {
        if st == AudioSessionStateExpired {
            continue;
        }
        let aktif = st == AudioSessionStateActive;
        let e = apps.entry(name.clone()).or_insert_with(|| {
            let u = Uyg { name, vol: sv.GetMasterVolume().unwrap_or(0.0), mute: sv.GetMute().map(|m| m.as_bool()).unwrap_or(false) };
            (u, aktif)
        });
        e.1 |= aktif;
    }
    let mut lst: Vec<(Uyg, bool)> = apps.into_values().collect();
    lst.sort_by_key(|(u, a)| (!a, u.name.to_lowercase()));
    Ok(Durum {
        ok: true,
        err: String::new(),
        master: ep.GetMasterVolumeLevelScalar()?,
        mute: ep.GetMute()?.as_bool(),
        apps: lst.into_iter().take(5).map(|(u, _)| u).collect(),
    })
}

fn calis(durum: Arc<Mutex<Durum>>, aktif: Arc<AtomicBool>, rx: Receiver<Option<Komut>>) {
    let en: IMMDeviceEnumerator = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        match CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) {
            Ok(e) => e,
            Err(_) => {
                if let Ok(mut d) = durum.lock() {
                    d.err = "Ses cihazı okunamadı".into();
                }
                return;
            }
        }
    };
    let mut bekleyen = Vec::new();
    loop {
        let r = unsafe { tur(&en, std::mem::take(&mut bekleyen)) };
        if let Ok(mut d) = durum.lock() {
            *d = r.unwrap_or_else(|_| Durum { ok: false, err: "Ses cihazı okunamadı".into(), ..d.clone() });
        }
        let bekle = Duration::from_millis(if aktif.load(Ordering::Relaxed) { 400 } else { 5000 });
        match rx.recv_timeout(bekle) {
            Ok(k) => {
                bekleyen.extend(k);
                // kaydırıcı sürüklenirken gelen komutları birlikte uygula
                while let Ok(k) = rx.try_recv() {
                    bekleyen.extend(k);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
