// Dinamik Ada v1.1
// Hızlı ayarlar: Wi-Fi ağları ve Bluetooth cihazları (listele, bağlan, kes).
// Sonuçlar JSON döner; ada kendi tasarımında gösterir.
use serde_json::{json, Value};
use windows::core::{ComInterface, HSTRING, PCWSTR};
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Devices::Radios::RadioKind;
use windows::Devices::WiFi::*;
use windows::Networking::Connectivity::NetworkInformation;
use windows::Security::Credentials::PasswordCredential;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;

// ---------------------------------------------------------------- Wi-Fi
fn adapter() -> Option<WiFiAdapter> {
    let _ = WiFiAdapter::RequestAccessAsync().ok()?.get();
    let list = WiFiAdapter::FindAllAdaptersAsync().ok()?.get().ok()?;
    if list.Size().ok()? == 0 {
        return None;
    }
    list.GetAt(0).ok()
}

fn connected_ssid(a: &WiFiAdapter) -> Option<String> {
    let prof = a.NetworkAdapter().ok()?.GetConnectedProfileAsync().ok()?.get().ok()?;
    let det = prof.WlanConnectionProfileDetails().ok()?;
    Some(det.GetConnectedSsid().ok()?.to_string())
}

fn saved_profiles() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(list) = NetworkInformation::GetConnectionProfiles() {
        let n = list.Size().unwrap_or(0);
        for i in 0..n {
            if let Ok(p) = list.GetAt(i) {
                if p.IsWlanConnectionProfile().unwrap_or(false) {
                    if let Ok(name) = p.ProfileName() {
                        out.push(name.to_string());
                    }
                }
            }
        }
    }
    out
}

fn is_open(n: &WiFiAvailableNetwork) -> bool {
    use windows::Networking::Connectivity::NetworkAuthenticationType as A;
    matches!(n.SecuritySettings().and_then(|s| s.NetworkAuthenticationType()), Ok(A::Open80211) | Ok(A::None))
}

fn networks(a: &WiFiAdapter) -> Vec<WiFiAvailableNetwork> {
    let _ = a.ScanAsync().ok().and_then(|op| op.get().ok());
    let mut out = Vec::new();
    if let Ok(list) = a.NetworkReport().and_then(|r| r.AvailableNetworks()) {
        for i in 0..list.Size().unwrap_or(0) {
            if let Ok(n) = list.GetAt(i) {
                out.push(n);
            }
        }
    }
    out
}

pub fn wifi_list() -> Value {
    let on = crate::hizli::radio_state(RadioKind::WiFi);
    let Some(a) = adapter() else {
        return json!({"ok": false, "on": on, "networks": [], "err": "Wi-Fi bağdaştırıcısı bulunamadı"});
    };
    let cur = connected_ssid(&a);
    let saved = saved_profiles();
    let mut best: Vec<(String, u8, bool)> = Vec::new(); // ssid, çubuk, açık ağ
    for n in networks(&a) {
        let ssid = n.Ssid().map(|s| s.to_string()).unwrap_or_default();
        if ssid.is_empty() {
            continue; // gizli ağ
        }
        let bars = n.SignalBars().unwrap_or(0);
        let open = is_open(&n);
        match best.iter_mut().find(|b| b.0 == ssid) {
            Some(b) => b.1 = b.1.max(bars),
            None => best.push((ssid, bars, open)),
        }
    }
    best.sort_by(|x, y| {
        let cx = Some(&x.0) == cur.as_ref();
        let cy = Some(&y.0) == cur.as_ref();
        cy.cmp(&cx).then(y.1.cmp(&x.1)).then(x.0.to_lowercase().cmp(&y.0.to_lowercase()))
    });
    let nets: Vec<Value> = best
        .iter()
        .take(20)
        .map(|(ssid, bars, open)| {
            json!({"ssid": ssid, "bars": bars, "secure": !open,
                   "connected": Some(ssid) == cur.as_ref(), "saved": saved.contains(ssid)})
        })
        .collect();
    json!({"ok": true, "on": on, "networks": nets})
}

pub fn wifi_connect(ssid: &str, password: &str) -> Value {
    let Some(a) = adapter() else {
        return json!({"ok": false, "err": "Wi-Fi bağdaştırıcısı bulunamadı"});
    };
    let Some(net) = networks(&a).into_iter().find(|n| n.Ssid().map(|s| s.to_string()).as_deref() == Ok(ssid)) else {
        return json!({"ok": false, "err": "Ağ artık görünmüyor"});
    };
    let res = if password.is_empty() {
        a.ConnectAsync(&net, WiFiReconnectionKind::Automatic).and_then(|op| op.get())
    } else {
        PasswordCredential::new()
            .and_then(|c| {
                c.SetPassword(&HSTRING::from(password))?;
                Ok(c)
            })
            .and_then(|c| a.ConnectWithPasswordCredentialAsync(&net, WiFiReconnectionKind::Automatic, &c))
            .and_then(|op| op.get())
    };
    let st = match res.and_then(|r| r.ConnectionStatus()) {
        Ok(s) => s,
        Err(e) => return json!({"ok": false, "err": format!("Bağlanılamadı ({})", e.code().0)}),
    };
    let (ok, need_pw, err) = match st {
        WiFiConnectionStatus::Success => (true, false, ""),
        WiFiConnectionStatus::InvalidCredential => (false, true, "Şifre yanlış"),
        WiFiConnectionStatus::AccessRevoked => (false, false, "Erişim izni yok"),
        WiFiConnectionStatus::NetworkNotAvailable => (false, false, "Ağ bulunamadı"),
        WiFiConnectionStatus::Timeout => (false, false, "Zaman aşımı"),
        WiFiConnectionStatus::UnsupportedAuthenticationProtocol => (false, false, "Bu ağın güvenlik türü desteklenmiyor"),
        _ => (false, false, "Bağlanılamadı"),
    };
    // kayıtlı olmayan şifreli ağ, şifre verilmeden denenirse: şifre iste
    let need_pw = need_pw || (!ok && password.is_empty() && !is_open(&net));
    json!({"ok": ok, "need_password": need_pw, "err": err})
}

pub fn wifi_disconnect() -> Value {
    match adapter() {
        Some(a) => json!({"ok": a.Disconnect().is_ok()}),
        None => json!({"ok": false}),
    }
}

// ---------------------------------------------------------------- Bluetooth
fn find_all(sel: windows::core::Result<HSTRING>) -> Vec<DeviceInformation> {
    let mut out = Vec::new();
    if let Ok(list) = sel.and_then(|s| DeviceInformation::FindAllAsyncAqsFilter(&s)).and_then(|op| op.get()) {
        for i in 0..list.Size().unwrap_or(0) {
            if let Ok(d) = list.GetAt(i) {
                out.push(d);
            }
        }
    }
    out
}

/// Sınıf koduna göre tür: audio / input / phone / other
fn kind_of(cod: u32) -> &'static str {
    match (cod >> 8) & 0x1f {
        0x04 => "audio",
        0x05 => "input",
        0x02 => "phone",
        0x01 => "computer",
        _ => "other",
    }
}

pub fn bt_list() -> Value {
    let on = crate::hizli::radio_state(RadioKind::Bluetooth);
    let audio = audio_bt_names();
    let mut devs: Vec<Value> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for d in find_all(BluetoothDevice::GetDeviceSelectorFromPairingState(true)) {
        let Ok(id) = d.Id() else { continue };
        let Ok(dev) = BluetoothDevice::FromIdAsync(&id).and_then(|op| op.get()) else { continue };
        let name = dev.Name().map(|s| s.to_string()).unwrap_or_default();
        let connected = dev.ConnectionStatus().ok() == Some(BluetoothConnectionStatus::Connected);
        let cod = dev.ClassOfDevice().and_then(|c| c.RawValue()).unwrap_or(0);
        let mut kind = kind_of(cod);
        let has_audio = audio.iter().any(|a| name_match(a, &name));
        if has_audio {
            kind = "audio";
        }
        names.push(name.clone());
        devs.push(json!({"id": id.to_string(), "name": name, "connected": connected, "kind": kind,
                         "can_connect": has_audio}));
    }
    for d in find_all(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)) {
        let Ok(id) = d.Id() else { continue };
        let Ok(dev) = BluetoothLEDevice::FromIdAsync(&id).and_then(|op| op.get()) else { continue };
        let name = dev.Name().map(|s| s.to_string()).unwrap_or_default();
        if name.is_empty() || names.contains(&name) {
            continue;
        }
        let connected = dev.ConnectionStatus().ok() == Some(BluetoothConnectionStatus::Connected);
        names.push(name.clone());
        devs.push(json!({"id": id.to_string(), "name": name, "connected": connected, "kind": "input",
                         "can_connect": false}));
    }
    devs.sort_by(|a, b| {
        b["connected"].as_bool().cmp(&a["connected"].as_bool())
            .then(a["name"].as_str().unwrap_or("").to_lowercase().cmp(&b["name"].as_str().unwrap_or("").to_lowercase()))
    });
    json!({"ok": true, "on": on, "devices": devs})
}

pub fn bt_connect(id: &str, connect: bool) -> Value {
    let name = BluetoothDevice::FromIdAsync(&HSTRING::from(id))
        .and_then(|op| op.get())
        .and_then(|d| d.Name())
        .map(|s| s.to_string())
        .unwrap_or_default();
    if name.is_empty() {
        return json!({"ok": false, "err": "Cihaz bulunamadı"});
    }
    let n = unsafe { ks_oneshot(&name, connect) };
    if n == 0 {
        return json!({"ok": false, "err": "Bu cihaz buradan bağlanamıyor"});
    }
    json!({"ok": true})
}

fn name_match(endpoint: &str, device: &str) -> bool {
    !device.is_empty() && endpoint.to_lowercase().contains(&device.to_lowercase())
}

/// Bluetooth ses uç noktalarının adları ("Kulaklık (WH-1000XM4)" gibi).
fn audio_bt_names() -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let _ = for_bt_audio(|name, _| out.push(name.to_string()));
    }
    out
}

/// Her Bluetooth ses uç noktası için (ad, KS denetimi) çağırır.
unsafe fn for_bt_audio(mut f: impl FnMut(&str, &IKsControl)) -> Option<()> {
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
    // etkin + fişi çekik (bağlı olmayan kulaklıklar böyle görünür)
    let col = en.EnumAudioEndpoints(eAll, DEVICE_STATE_ACTIVE | DEVICE_STATE_UNPLUGGED).ok()?;
    for i in 0..col.GetCount().ok()? {
        let Ok(dev) = col.Item(i) else { continue };
        let Some(name) = friendly_name(&dev) else { continue };
        let Ok(topo) = dev.Activate::<IDeviceTopology>(CLSCTX_ALL, None) else { continue };
        let Ok(conn) = topo.GetConnector(0) else { continue };
        let Ok(to) = conn.GetConnectedTo() else { continue };
        let Ok(part) = to.cast::<IPart>() else { continue };
        let Ok(t2) = part.GetTopologyObject() else { continue };
        let Ok(pid) = t2.GetDeviceId() else { continue };
        let id = pid.to_string().unwrap_or_default();
        CoTaskMemFree(Some(pid.0 as *const _));
        let up = id.to_uppercase();
        if !(up.contains("BTHENUM") || up.contains("BTHHFENUM") || up.contains("BTHLEENUM")) {
            continue;
        }
        let w = crate::wide(&id);
        let Ok(ks_dev) = en.GetDevice(PCWSTR(w.as_ptr())) else { continue };
        let Ok(ks) = ks_dev.Activate::<IKsControl>(CLSCTX_ALL, None) else { continue };
        f(&name, &ks);
    }
    Some(())
}

unsafe fn friendly_name(dev: &IMMDevice) -> Option<String> {
    let store = dev.OpenPropertyStore(STGM_READ).ok()?;
    let v = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
    let p = PropVariantToStringAlloc(&v).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const _));
    s
}

const KSPROPSETID_BT_AUDIO: windows::core::GUID = windows::core::GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);

/// Bluetooth ses cihazını bağla (0) / ayır (1): Windows'un "Bağlan" düğmesiyle aynı yol.
unsafe fn ks_oneshot(device: &str, connect: bool) -> usize {
    let mut n = 0;
    let _ = for_bt_audio(|name, ks| {
        if !name_match(name, device) {
            return;
        }
        let mut prop = KSIDENTIFIER::default();
        prop.Anonymous.Anonymous.Set = KSPROPSETID_BT_AUDIO;
        prop.Anonymous.Anonymous.Id = if connect { 0 } else { 1 };
        prop.Anonymous.Anonymous.Flags = KSPROPERTY_TYPE_GET;
        let mut ret = 0u32;
        if ks.KsProperty(&prop, std::mem::size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut ret).is_ok() {
            n += 1;
        }
    });
    n
}
