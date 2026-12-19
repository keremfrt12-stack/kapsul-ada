// Dinamik Ada v1.0
// Hızlı ayarlar için sistem işleri (ada çağırır: DinamikAdaCubuk.exe --hizli <komut>).
// Ayrı, kısa ömürlü bir süreçte çalışır: bir sürücü/COM sorunu adayı çökertmesin.
// Sonuç stdout'a tek satır JSON olarak yazılır.
use std::io::Write;

use windows::core::{BSTR, GUID, PCSTR, PCWSTR};
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Variant::*;
use windows::Win32::System::Wmi::*;

const POWER_MODES: [(&str, GUID); 3] = [
    ("verimli", GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a)),
    ("dengeli", GUID::from_u128(0x00000000_0000_0000_0000_000000000000)),
    ("performans", GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238)),
];

pub fn run(args: &[String]) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let cmd = args.first().map(String::as_str).unwrap_or("durum");
    let val = args.get(1).map(String::as_str).unwrap_or("");
    let on = val == "1";
    let out = match cmd {
        "wifi" => set_radio(RadioKind::WiFi, on).map(|_| ()),
        "bt" => set_radio(RadioKind::Bluetooth, on).map(|_| ()),
        "parlaklik" => val.parse::<u8>().ok().and_then(|v| set_brightness(v.min(100))),
        "guc" => set_power(val),
        _ => Some(()),
    };
    let json = match cmd {
        "wifi-liste" => crate::kablosuz::wifi_list(),
        "wifi-baglan" => {
            let mut pw = String::new();
            if args.get(2).map(String::as_str) == Some("-") {
                let _ = std::io::stdin().read_line(&mut pw);
            }
            crate::kablosuz::wifi_connect(val, pw.trim_end_matches(['\r', '\n']))
        }
        "wifi-kes" => crate::kablosuz::wifi_disconnect(),
        "bt-liste" => crate::kablosuz::bt_list(),
        "bt-baglan" => crate::kablosuz::bt_connect(val, args.get(2).map(String::as_str) != Some("0")),
        _ => {
            let st = status();
            serde_json::json!({
                "ok": out.is_some(),
                "wifi": st.0, "bt": st.1, "brightness": st.2, "power": st.3,
            })
        }
    };
    let mut so = std::io::stdout();
    let _ = writeln!(so, "{json}");
    let _ = so.flush();
}

fn status() -> (Option<bool>, Option<bool>, Option<u8>, Option<String>) {
    (radio_state(RadioKind::WiFi), radio_state(RadioKind::Bluetooth), brightness(), power())
}

fn radios() -> Option<Vec<Radio>> {
    let list = Radio::GetRadiosAsync().ok()?.get().ok()?;
    let n = list.Size().ok()?;
    Some((0..n).filter_map(|i| list.GetAt(i).ok()).collect())
}

pub fn radio_state(kind: RadioKind) -> Option<bool> {
    let rs = radios()?;
    let r = rs.iter().find(|r| r.Kind().ok() == Some(kind))?;
    Some(r.State().ok()? == RadioState::On)
}

fn set_radio(kind: RadioKind, on: bool) -> Option<()> {
    let _ = Radio::RequestAccessAsync().ok()?.get();
    let rs = radios()?;
    let r = rs.iter().find(|r| r.Kind().ok() == Some(kind))?;
    let st = if on { RadioState::On } else { RadioState::Off };
    r.SetStateAsync(st).ok()?.get().ok()?;
    Some(())
}

// --- parlaklık (dizüstü ekranı; harici monitörde yok) -----------------------------------
unsafe fn wmi() -> Option<IWbemServices> {
    let loc: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
    let svc = loc.ConnectServer(&BSTR::from("root\\wmi"), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None).ok()?;
    let _ = CoSetProxyBlanket(&svc, 10, 0, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE);
    Some(svc)
}

unsafe fn first(svc: &IWbemServices, q: &str) -> Option<IWbemClassObject> {
    let en = svc.ExecQuery(&BSTR::from("WQL"), &BSTR::from(q), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None).ok()?;
    let mut objs = [None; 1];
    let mut got = 0u32;
    let _ = en.Next(WBEM_INFINITE, &mut objs, &mut got);
    if got == 0 {
        return None;
    }
    objs[0].take()
}

unsafe fn get_prop(o: &IWbemClassObject, name: &str) -> Option<VARIANT> {
    let mut v = VARIANT::default();
    let w = crate::wide(name);
    o.Get(PCWSTR(w.as_ptr()), 0, &mut v, None, None).ok()?;
    Some(v)
}

unsafe fn variant_u32(v: &VARIANT) -> Option<u32> {
    let inner = &v.Anonymous.Anonymous;
    match inner.vt {
        VT_UI1 => Some(inner.Anonymous.bVal as u32),
        VT_I4 => Some(inner.Anonymous.lVal as u32),
        VT_UI4 => Some(inner.Anonymous.ulVal),
        VT_I2 => Some(inner.Anonymous.iVal as u32),
        _ => None,
    }
}

unsafe fn variant_i4(n: i32) -> VARIANT {
    let mut v = VARIANT::default();
    let inner = &mut v.Anonymous.Anonymous;
    inner.vt = VT_I4;
    inner.Anonymous.lVal = n;
    v
}

fn brightness() -> Option<u8> {
    unsafe {
        let svc = wmi()?;
        let o = first(&svc, "SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active=TRUE")?;
        let v = get_prop(&o, "CurrentBrightness")?;
        variant_u32(&v).map(|x| x.min(100) as u8)
    }
}

fn set_brightness(level: u8) -> Option<()> {
    unsafe {
        let svc = wmi()?;
        let inst = first(&svc, "SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE")?;
        let path_v = get_prop(&inst, "__PATH")?;
        let path: BSTR = (*path_v.Anonymous.Anonymous.Anonymous.bstrVal).clone();
        let mut class = None;
        svc.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut class), None).ok()?;
        let class = class?;
        let mut in_def = None;
        let m = crate::wide("WmiSetBrightness");
        class.GetMethod(PCWSTR(m.as_ptr()), 0, &mut in_def, std::ptr::null_mut()).ok()?;
        let params = in_def?.SpawnInstance(0).ok()?;
        let t = crate::wide("Timeout");
        let b = crate::wide("Brightness");
        params.Put(PCWSTR(t.as_ptr()), 0, &variant_i4(1), 0).ok()?;
        params.Put(PCWSTR(b.as_ptr()), 0, &variant_i4(level as i32), 0).ok()?;
        svc.ExecMethod(&path, &BSTR::from("WmiSetBrightness"), WBEM_GENERIC_FLAG_TYPE(0), None, &params, None, None).ok()?;
        Some(())
    }
}

// --- güç modu (Ayarlar > Güç'teki "Güç modu"; yalnızca Dengeli planında çalışır) ---------
type GetOverlay = unsafe extern "system" fn(*mut GUID) -> u32;
type SetOverlay = unsafe extern "system" fn(*const GUID) -> u32;

unsafe fn powrprof(name: &str) -> Option<unsafe extern "system" fn() -> isize> {
    let lib = LoadLibraryW(windows::core::w!("powrprof.dll")).ok()?;
    let n = std::ffi::CString::new(name).ok()?;
    GetProcAddress(lib, PCSTR(n.as_ptr() as *const u8))
}

fn power() -> Option<String> {
    unsafe {
        let f: GetOverlay = std::mem::transmute(powrprof("PowerGetEffectiveOverlayScheme")?);
        let mut g = GUID::zeroed();
        if f(&mut g) != 0 {
            return None;
        }
        POWER_MODES.iter().find(|(_, x)| *x == g).map(|(n, _)| n.to_string())
    }
}

fn set_power(name: &str) -> Option<()> {
    let g = POWER_MODES.iter().find(|(n, _)| *n == name)?.1;
    unsafe {
        let f: SetOverlay = std::mem::transmute(powrprof("PowerSetActiveOverlayScheme")?);
        if f(&g) == 0 { Some(()) } else { None }
    }
}
