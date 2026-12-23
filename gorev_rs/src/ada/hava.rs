// Dinamik Ada v2.1
// Hava durumu: konumu bulur (Windows konumu > IP), yer adını çözer (OpenStreetMap), hava durumunu
// önce MGM'den, olmazsa Open-Meteo'dan alır. Ayrı iş parçacığında, ayardaki aralıkla yeniler.
// Python: island_qt.WeatherWatcher.
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use windows::core::HSTRING;
use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator};
use windows::Foundation::Uri;
use windows::Web::Http::HttpClient;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

/// konum bulunamazsa yedek (İzmit)
const LAT: f64 = 40.77;
const LON: f64 = 29.92;

#[derive(Clone, Debug)]
pub struct Veri {
    pub temp: f64,
    /// ikon türü: clear few partly cloudy fog rain1-3 shower1-3 snow1-3 sleet hail thunder wind dust
    pub kind: String,
    pub desc: String,
    pub place: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct HavaAyar {
    pub auto: bool,
    pub manual: Option<(String, String)>,
    pub minutes: u64,
}

pub struct Hava {
    pub veri: Arc<Mutex<Option<Veri>>>,
    tx: Sender<HavaAyar>,
}

impl Hava {
    pub fn baslat(a: HavaAyar) -> Hava {
        let veri = Arc::new(Mutex::new(None));
        let (tx, rx) = channel();
        let v = veri.clone();
        std::thread::spawn(move || calis(v, a, rx));
        Hava { veri, tx }
    }

    pub fn oku(&self) -> Option<Veri> {
        self.veri.lock().ok().and_then(|v| v.clone())
    }

    /// Ayar değişti: hemen yenile.
    pub fn ayar(&self, a: HavaAyar) {
        let _ = self.tx.send(a);
    }
}

/// 12.8 -> "12,8"; 13.0 -> "13" (MGM'nin gösterdiği gibi)
pub fn fmt_temp(t: f64) -> String {
    let t = (t * 10.0).round() / 10.0;
    if t == t.trunc() { format!("{}", t as i64) } else { format!("{t:.1}").replace('.', ",") }
}

pub fn desc_of(kind: &str) -> &'static str {
    match kind {
        "clear" => "Açık",
        "few" => "Az bulutlu",
        "partly" => "Parçalı bulutlu",
        "fog" => "Sisli",
        "rain1" => "Hafif yağmurlu",
        "rain2" => "Yağmurlu",
        "rain3" => "Kuvvetli yağmurlu",
        "shower1" => "Hafif sağanak",
        "shower2" => "Sağanak",
        "shower3" => "Kuvvetli sağanak",
        "snow1" => "Hafif kar",
        "snow2" => "Karlı",
        "snow3" => "Yoğun kar",
        "sleet" => "Karla karışık yağmur",
        "hail" => "Dolu",
        "thunder" => "Gökgürültülü sağanak",
        "wind" => "Rüzgarlı",
        "dust" => "Toz / kum fırtınası",
        _ => "Çok bulutlu",
    }
}

/// Open-Meteo hava kodu -> ikon türü
fn kind_of_code(code: i64) -> &'static str {
    match code {
        0 => "clear",
        1 => "few",
        2 => "partly",
        45 | 48 => "fog",
        51 | 53 | 61 => "rain1",
        71 | 77 => "snow1",
        55 | 63 => "rain2",
        65 => "rain3",
        56 | 57 | 66 | 67 => "sleet",
        73 | 85 => "snow2",
        75 | 86 => "snow3",
        80 => "shower1",
        81 => "shower2",
        82 => "shower3",
        95 | 96 | 99 => "thunder",
        _ => "cloudy",
    }
}

/// MGM hadise kodu -> ikon türü
fn mgm_kod(code: &str) -> Option<&'static str> {
    Some(match code {
        "A" => "clear",
        "AB" => "few",
        "PB" => "partly",
        "CB" => "cloudy",
        "HY" => "rain1",
        "Y" => "rain2",
        "KY" => "rain3",
        "HSY" | "MSY" => "shower1",
        "SY" => "shower2",
        "KSY" => "shower3",
        "HKY" => "snow1",
        "K" => "snow2",
        "YKY" => "snow3",
        "KKY" => "sleet",
        "D" | "DY" => "hail",
        "GSY" | "KGSY" => "thunder",
        "R" => "wind",
        "S" | "SIS" => "fog",
        _ => return None,
    })
}

fn tr_lower(t: &str) -> String {
    t.replace('I', "ı").replace('İ', "i").to_lowercase()
}

/// MGM'nin hadise adından ikon türü (kod tablosunda yoksa)
fn kind_from_text(text: &str) -> Option<String> {
    let t = tr_lower(text);
    let has = |k: &str| t.contains(k);
    let lvl = if has("kuvvetli") || has("yoğun") { 3 } else if has("hafif") || has("yer yer") { 1 } else { 2 };
    let k = if has("gökgürültü") {
        "thunder".into()
    } else if has("dolu") {
        "hail".into()
    } else if has("karla karışık") {
        "sleet".into()
    } else if has("kar") {
        format!("snow{lvl}")
    } else if has("sağanak") {
        format!("shower{lvl}")
    } else if has("yağmur") || has("yağış") {
        format!("rain{lvl}")
    } else if has("sis") || has("pus") || has("duman") {
        "fog".into()
    } else if has("toz") || has("kum") {
        "dust".into()
    } else if has("rüzgar") {
        "wind".into()
    } else if has("az bulutlu") {
        "few".into()
    } else if has("parçalı") {
        "partly".into()
    } else if has("bulutlu") || has("kapalı") {
        "cloudy".into()
    } else if has("açık") {
        "clear".into()
    } else {
        return None;
    };
    Some(k)
}

fn tr_ascii(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'ç' => 'c', 'ğ' => 'g', 'ı' => 'i', 'ö' => 'o', 'ş' => 's', 'ü' => 'u',
            'Ç' => 'C', 'Ğ' => 'G', 'İ' => 'I', 'Ö' => 'O', 'Ş' => 'S', 'Ü' => 'U',
            c => c,
        })
        .collect()
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn get(url: &str, headers: &[(&str, &str)]) -> Option<Value> {
    let c = HttpClient::new().ok()?;
    let h = c.DefaultRequestHeaders().ok()?;
    for (k, v) in headers {
        let _ = h.TryAppendWithoutValidation(&HSTRING::from(*k), &HSTRING::from(*v));
    }
    let uri = Uri::CreateUri(&HSTRING::from(url)).ok()?;
    let s = c.GetStringAsync(&uri).ok()?.get().ok()?;
    serde_json::from_str(&s.to_string()).ok()
}

const MGM: [(&str, &str); 3] =
    [("Origin", "https://www.mgm.gov.tr"), ("Referer", "https://www.mgm.gov.tr/"), ("User-Agent", "Mozilla/5.0")];

fn win_location() -> Option<(f64, f64)> {
    let st = Geolocator::RequestAccessAsync().ok()?.get().ok()?;
    if st != GeolocationAccessStatus::Allowed {
        return None;
    }
    let p = Geolocator::new().ok()?.GetGeopositionAsync().ok()?.get().ok()?;
    let pos = p.Coordinate().ok()?.Point().ok()?.Position().ok()?;
    Some((pos.Latitude, pos.Longitude))
}

/// (enlem, boylam, ip'den mi): Windows konumu > IP > sabit
fn detect_location() -> (f64, f64, bool) {
    if let Some((a, b)) = win_location() {
        return (a, b, false);
    }
    if let Some(d) = get("https://ipwho.is/", &[]) {
        if d.get("success").and_then(|x| x.as_bool()) == Some(true) {
            if let (Some(a), Some(b)) = (d.get("latitude").and_then(|x| x.as_f64()), d.get("longitude").and_then(|x| x.as_f64())) {
                return (a, b, true);
            }
        }
    }
    (LAT, LON, false)
}

/// Koordinattan (il, ilçe) — OpenStreetMap Nominatim
fn reverse_place(lat: f64, lon: f64) -> Option<(String, String)> {
    let url = format!("https://nominatim.openstreetmap.org/reverse?lat={lat}&lon={lon}&format=jsonv2&zoom=12&accept-language=tr");
    let d = get(&url, &[("User-Agent", "DinamikAda/2.0")])?;
    let a = d.get("address")?;
    let f = |keys: &[&str]| {
        keys.iter().find_map(|k| a.get(*k).and_then(|x| x.as_str())).map(|s| s.replace(" Province", "").replace(" İli", "").trim().to_string())
    };
    let il = f(&["province", "state", "city"])?;
    let ilce = f(&["county", "town", "city_district", "municipality", "city"]).unwrap_or_else(|| il.clone());
    Some((il, ilce))
}

fn mgm_station(il: &str, ilce: &str) -> Option<i64> {
    let tries = [(il.to_string(), Some(ilce.to_string())), (tr_ascii(il), Some(tr_ascii(ilce))), (il.to_string(), None), (tr_ascii(il), None)];
    for (a, b) in tries {
        let mut url = format!("https://servis.mgm.gov.tr/web/merkezler?il={}", enc(&a));
        if let Some(b) = b {
            url += &format!("&ilce={}", enc(&b));
        }
        if let Some(id) = get(&url, &MGM).and_then(|d| d.get(0)?.get("merkezId")?.as_i64()) {
            return Some(id);
        }
    }
    None
}

fn from_mgm(st: i64) -> Option<(f64, String, String)> {
    let d = get(&format!("https://servis.mgm.gov.tr/web/sondurumlar?merkezid={st}"), &MGM)?;
    let it = d.get(0)?;
    let temp = it.get("sicaklik")?.as_f64()?;
    if temp <= -999.0 {
        return None;
    }
    let code = it.get("hadiseKodu").and_then(|x| x.as_str()).unwrap_or("");
    let name = it.get("hadiseAdi").or_else(|| it.get("hadiseAciklama")).and_then(|x| x.as_str()).unwrap_or("");
    let kind = mgm_kod(code).map(String::from).or_else(|| kind_from_text(name)).unwrap_or_else(|| "cloudy".into());
    let desc = if !name.is_empty() && mgm_kod(code).is_none() { name.to_string() } else { desc_of(&kind).to_string() };
    Some(((temp * 10.0).round() / 10.0, kind, desc))
}

fn from_open_meteo(lat: f64, lon: f64) -> Option<(f64, String, String)> {
    let url = format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code&timezone=auto");
    let c = get(&url, &[])?.get("current")?.clone();
    let kind = kind_of_code(c.get("weather_code")?.as_i64()?);
    Some(((c.get("temperature_2m")?.as_f64()? * 10.0).round() / 10.0, kind.into(), desc_of(kind).into()))
}

fn calis(veri: Arc<Mutex<Option<Veri>>>, mut ayar: HavaAyar, rx: Receiver<HavaAyar>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut place_cache: Option<((i64, i64), (String, String))> = None;
    let mut stations: HashMap<(String, String), i64> = HashMap::new();
    loop {
        let (lat, lon, ip) = if ayar.manual.is_some() || !ayar.auto { (LAT, LON, false) } else { detect_location() };
        let place = match &ayar.manual {
            Some(p) => Some(p.clone()),
            None => {
                let key = ((lat * 100.0).round() as i64, (lon * 100.0).round() as i64); // ~1 km
                match &place_cache {
                    Some((k, p)) if *k == key => Some(p.clone()),
                    _ => {
                        let p = reverse_place(lat, lon);
                        if let Some(p) = &p {
                            place_cache = Some((key, p.clone()));
                        }
                        p
                    }
                }
            }
        };
        let mgm = place.as_ref().and_then(|p| {
            let st = match stations.get(p) {
                Some(s) => *s,
                None => {
                    let s = mgm_station(&p.0, &p.1)?;
                    stations.insert(p.clone(), s);
                    s
                }
            };
            from_mgm(st)
        });
        let sonuc = mgm.or_else(|| from_open_meteo(lat, lon));
        let mut wait = ayar.minutes.max(1) * 60;
        match sonuc {
            Some((temp, kind, desc)) => {
                let mut names: Vec<String> = Vec::new();
                if let Some((il, ilce)) = &place {
                    for n in [ilce, il] {
                        if !n.is_empty() && !names.contains(n) {
                            names.push(n.clone());
                        }
                    }
                }
                let mut place = if names.is_empty() { format!("{lat:.2}, {lon:.2}") } else { names.join(", ") };
                if ip {
                    place += " (IP)"; // IP konumu şehir düzeyinde yanlış olabilir
                }
                if let Ok(mut v) = veri.lock() {
                    *v = Some(Veri { temp, kind, desc, place });
                }
            }
            None => wait = 60,
        }
        match rx.recv_timeout(Duration::from_secs(wait)) {
            Ok(a) => ayar = a,
            Err(RecvTimeoutError::Timeout) => {}
            Err(_) => return,
        }
    }
}
