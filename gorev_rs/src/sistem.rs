// Dinamik Ada v1.1
// İpuçları için küçük sistem okumaları: ses düzeyi, internet, uygulama adı, uzun tarih.
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::Networking::NetworkListManager::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::*;

/// (yüzde, sessiz mi)
pub fn volume() -> Option<(u32, bool)> {
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let vol: IAudioEndpointVolume = dev.Activate(CLSCTX_ALL, None).ok()?;
        let lvl = vol.GetMasterVolumeLevelScalar().ok()?;
        let mute = vol.GetMute().ok()?.as_bool();
        Some(((lvl * 100.0).round() as u32, mute))
    }
}

/// İnternete bağlı mı (Windows'un ağ listesi yöneticisine göre).
pub fn internet() -> Option<bool> {
    unsafe {
        let nlm: INetworkListManager = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok()?;
        let c = nlm.GetConnectivity().ok()?;
        Some(c.0 & (NLM_CONNECTIVITY_IPV4_INTERNET.0 | NLM_CONNECTIVITY_IPV6_INTERNET.0) != 0)
    }
}

/// Kabuğun gösterdiği ad ("Microsoft Edge", "Ayarlar"...).
pub fn display_name(path: &str) -> Option<String> {
    unsafe {
        let w = crate::wide(path);
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None).ok()?;
        let p = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        let s = s?;
        Some(s.strip_suffix(".exe").map(String::from).unwrap_or(s))
    }
}

pub fn long_date() -> String {
    const GUN: [&str; 7] = ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"];
    const AY: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos",
                             "Eylül", "Ekim", "Kasım", "Aralık"];
    let t = unsafe { GetLocalTime() };
    format!("{} {} {}, {}", t.wDay, AY[(t.wMonth as usize).clamp(1, 12) - 1], t.wYear, GUN[t.wDayOfWeek as usize % 7])
}

/// Yerel saat (0-23).
pub fn local_hour() -> u16 {
    unsafe { GetLocalTime() }.wHour
}
