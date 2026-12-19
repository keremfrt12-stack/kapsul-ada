# Dinamik Ada v1.1
import asyncio
import ctypes
import ctypes.wintypes
import hashlib
import json
import math
import os
import queue
import subprocess
import sys
import threading
import time
import urllib.parse
import urllib.request
from datetime import datetime

from PyQt6.QtCore import (QByteArray, QEasingCurve, QFileInfo, QPointF, QRect, QRectF, QSize, QSizeF, Qt, QTimer,
                          QVariantAnimation)
from PyQt6.QtGui import (QBrush, QColor, QCursor, QFont, QFontMetrics, QImage,
                         QLinearGradient, QPainter, QPainterPath, QPen, QPixmap,
                         QPolygonF, QTextOption)
from PyQt6.QtWidgets import (QAbstractItemView, QApplication, QDialog, QFileDialog,
                             QFileIconProvider, QHBoxLayout, QLineEdit, QListWidget,
                             QListWidgetItem, QMenu, QPushButton, QVBoxLayout, QWidget)

from PyQt6.QtWidgets import QLabel, QPlainTextEdit
import ada_tema as T
from winrt.windows.foundation import Size
from winrt.windows.media.control import (
    GlobalSystemMediaTransportControlsSessionManager as MediaManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlayStatus,
)
from winrt.windows.storage.streams import Buffer, DataReader, InputStreamOptions

# Bildirim paketleri kurulu değilse ada yine çalışır, sadece bildirim göstermez.
try:
    from winrt.windows.ui.notifications import NotificationKinds
    from winrt.windows.ui.notifications.management import (
        UserNotificationListener,
        UserNotificationListenerAccessStatus,
    )
    HAS_NOTIF = True
except Exception:
    HAS_NOTIF = False

try:
    from PyQt6.QtSvg import QSvgRenderer
    HAS_SVG = True
except Exception:
    HAS_SVG = False

# Konum paketi kurulu değilse konum IP'den bulunur.
# Kurulum: pip install winrt-Windows.Devices.Geolocation
try:
    from winrt.windows.devices.geolocation import Geolocator, GeolocationAccessStatus
    HAS_GEO = True
except Exception:
    HAS_GEO = False

try:
    import psutil
    HAS_PSUTIL = True
except Exception:
    HAS_PSUTIL = False

# ------------------------- AYARLAR -------------------------
W, H = 700, 290           # pencere (tuval) boyutu (şarj ışınları için geniş)
SMALL = (150, 36)         # boşta küçük kapsül (saat + hava)
SMALL_MUSIC = (280, 36)   # müzik varken küçük kapsül
BIG = (420, 136)          # fareyle üstüne gelince genişlemiş hali (müzik / saat)
NOTIF = (380, 74)         # bildirim geldiğinde hali
NOTIF_ICON = 46           # bildirimdeki logo / profil fotoğrafı boyutu
SYS = (420, 124)          # sistem durumu ve uygulamalar paneli
CHARGE = (230, 36)        # şarj takılınca küçük kapsül
GREET = (300, 96)         # açılışta "hoşgeldin" yazılırken
# selamlama zamanlaması (saniye): büyüme, yazılış, bekleme, sönme, küçülme
G_GROW, G_WRITE0, G_WRITE, G_HOLD, G_FADE, G_SHRINK = 0.56, 0.32, 1.95, 0.80, 0.30, 0.48
TAB_H = 40                # üstteki sekme çubuğunun yüksekliği
BG_SIZE = (420, 280)      # (eski) arka plan resminin hazırlandığı en büyük boyut
MAX_RAD = 26              # köşe yuvarlaklığı
ART_S = 24                # küçük halde albüm kapağı boyutu
ART_B = 76                # büyük halde albüm kapağı boyutu
GLASS_TINT = 0.5          # camın koyuluğu (0 = tamamen şeffaf, 1 = koyu); ayarlardan değişir
GLASS_BLUR = True         # arkadaki masaüstünü bulanıklaştır (Windows); kapalıysa koyu düz cam
DURATION = 0.20           # açılma/kapanma süresi (saniye)
NOTIF_SECONDS = 20        # bildirim ekranda kaç saniye kalsın

BG_FILE = "kapsul.jpg"    # arka plan resmi (bu dosyayla aynı klasörde)
DARKEN = 0.35             # resmin üstüne siyah katman: 0 = hiç, 1 = tam siyah

AUTO_LOCATION = True      # True: anlık konumu bul, False: hep LAT/LON kullan
MANUAL_PLACE = None       # konum yanlış çıkarsa elle ver: ("Kocaeli", "İzmit"); None: otomatik
ISLAND_SHAPE = "capsule"     # "capsule" (yüzen kapsül) ya da "notch" (üst kenara yapışık çentik)
WEATHER_MINUTES = 15       # hava durumu ve konum kaç dakikada bir yenilensin (ayarlardan değişir)
LAT, LON = 40.77, 29.92   # konum bulunamazsa yedek konum (İzmit)
ACCENT = True             # albüm kapağının baskın rengini arka plana yansıt
ACCENT_STRENGTH = 0.85    # renk yoğunluğu (0-1), soldan sağa doğru azalır
DEBUG = False             # True: konum, MGM ve bildirim görsel bilgilerini konsola yazar

APPS_FILE = "kisayollar.json"   # uygulama kısayolları (bu dosyayla aynı klasörde)
MAX_APPS = 12                   # en fazla kısayol sayısı (2 sıra x 6)
APP_ICON = 32                   # kısayol ikon boyutu
APP_PITCH = 46                  # ikonlar arası mesafe
PAGES = ("main", "quick", "sys", "apps", "pomo", "clip", "vol")  # sayfalar: ana, sistem durumu, uygulamalar

MGM_HEADERS = {"Origin": "https://www.mgm.gov.tr",
               "Referer": "https://www.mgm.gov.tr/",
               "User-Agent": "Mozilla/5.0"}
# -----------------------------------------------------------

HERE = T.app_dir()
APPS_PATH = os.path.join(HERE, APPS_FILE)


def weather_desc(code):
    """Open-Meteo hava kodu -> (ikon türü, açıklama) (yedek kaynak için)."""
    table = {0: "clear", 1: "few", 2: "partly", 3: "cloudy", 45: "fog", 48: "fog",
             51: "rain1", 53: "rain1", 55: "rain2", 56: "sleet", 57: "sleet",
             61: "rain1", 63: "rain2", 65: "rain3", 66: "sleet", 67: "sleet",
             71: "snow1", 73: "snow2", 75: "snow3", 77: "snow1",
             80: "shower1", 81: "shower2", 82: "shower3", 85: "snow2", 86: "snow3",
             95: "thunder", 96: "thunder", 99: "thunder"}
    kind = table.get(code, "cloudy")
    return kind, WX_DESC[kind]


# ikon türleri: clear few partly cloudy fog rain1-3 shower1-3 snow1-3 sleet hail thunder wind dust
WX_DESC = {
    "clear": "Açık", "few": "Az bulutlu", "partly": "Parçalı bulutlu", "cloudy": "Çok bulutlu",
    "fog": "Sisli", "rain1": "Hafif yağmurlu", "rain2": "Yağmurlu", "rain3": "Kuvvetli yağmurlu",
    "shower1": "Hafif sağanak", "shower2": "Sağanak", "shower3": "Kuvvetli sağanak",
    "snow1": "Hafif kar", "snow2": "Karlı", "snow3": "Yoğun kar",
    "sleet": "Karla karışık yağmur", "hail": "Dolu", "thunder": "Gökgürültülü sağanak",
    "wind": "Rüzgarlı", "dust": "Toz / kum fırtınası",
}

# MGM hadise kodu -> ikon türü. Tanınmayan kodda MGM'nin verdiği ada bakılır (kind_from_text).
MGM_HADISE = {
    "A": "clear", "AB": "few", "PB": "partly", "CB": "cloudy",
    "HY": "rain1", "Y": "rain2", "KY": "rain3",
    "HSY": "shower1", "MSY": "shower1", "SY": "shower2", "KSY": "shower3",
    "HKY": "snow1", "K": "snow2", "YKY": "snow3", "KKY": "sleet",
    "D": "hail", "DY": "hail", "GSY": "thunder", "KGSY": "thunder", "R": "wind",
    "S": "fog", "SIS": "fog",
}


def tr_lower(t):
    return t.replace("I", "ı").replace("İ", "i").lower()


def kind_from_text(text):
    """MGM'nin hadise adından ikon türü çıkarır (kod tablosunda yoksa)."""
    t = tr_lower(text or "")
    lvl = 3 if "kuvvetli" in t or "yoğun" in t else 1 if ("hafif" in t or "yer yer" in t) else 2
    if "gökgürültü" in t:
        return "thunder"
    if "dolu" in t:
        return "hail"
    if "karla karışık" in t:
        return "sleet"
    if "kar" in t:
        return f"snow{lvl}"
    if "sağanak" in t:
        return f"shower{lvl}"
    if "yağmur" in t or "yağış" in t:
        return f"rain{lvl}"
    if any(k in t for k in ("sis", "pus", "duman")):
        return "fog"
    if "toz" in t or "kum" in t:
        return "dust"
    if "rüzgar" in t:
        return "wind"
    if "az bulutlu" in t:
        return "few"
    if "parçalı" in t:
        return "partly"
    if "bulutlu" in t or "kapalı" in t:
        return "cloudy"
    if "açık" in t:
        return "clear"
    return None


# ------------------------- Windows yardımcıları -------------------------
async def read_stream_ref(ref):
    """RandomAccessStreamReference -> bytes"""
    try:
        if ref is None:
            return None
        stream = await ref.open_read_async()
        size = int(stream.size)
        if size == 0:
            return None
        buf = Buffer(size)
        await stream.read_async(buf, size, InputStreamOptions.READ_AHEAD)
        try:
            return bytes(memoryview(buf))
        except TypeError:
            reader = DataReader.from_buffer(buf)
            data = bytearray(buf.length)
            reader.read_bytes(data)
            return bytes(data)
    except Exception:
        return None


def send_win_keys(*vks):
    """Windows tuşuyla kısayol (ör. Win+Shift+S, Win+A)."""
    u = ctypes.windll.user32
    keys = (0x5B,) + vks
    for k in keys:
        u.keybd_event(k, 0, 0, 0)
    for k in reversed(keys):
        u.keybd_event(k, 0, 2, 0)


def send_media_key(name):
    """Windows medya tuşunu gönderir (oturum doğrudan komutu desteklemezse yedek yol)."""
    vk = {"prev": 0xB1, "next": 0xB0, "toggle": 0xB3}[name]
    try:
        ctypes.windll.user32.keybd_event(vk, 0, 0, 0)
        ctypes.windll.user32.keybd_event(vk, 0, 2, 0)   # tuşu bırak
    except Exception as e:
        print("Medya tuşu gönderilemedi:", e)


def load_uri_bytes(raw):
    """file:/// veya http(s) adresinden resim baytlarını okur (thread içinde çağrılır)."""
    try:
        if raw.startswith("file:"):
            path = urllib.request.url2pathname(urllib.parse.urlparse(raw).path)
            with open(path, "rb") as f:
                return f.read()
        if raw.startswith("http"):
            with urllib.request.urlopen(raw, timeout=5) as r:
                return r.read()
    except Exception:
        pass
    return None


def load_shortcuts():
    try:
        with open(APPS_PATH, encoding="utf-8") as f:
            return [s for s in json.load(f) if isinstance(s, dict) and s.get("path")]
    except Exception:
        return []


def save_shortcuts(items):
    try:
        with open(APPS_PATH, "w", encoding="utf-8") as f:
            json.dump(items, f, ensure_ascii=False, indent=2)
    except Exception as e:
        print("Kısayollar kaydedilemedi:", e)


# ------------------------- Konum ve hava durumu -------------------------
def mgm_get(url):
    req = urllib.request.Request(url, headers=MGM_HEADERS)
    with urllib.request.urlopen(req, timeout=10) as r:
        return json.load(r)


_TR = str.maketrans("çğıöşüÇĞİÖŞÜ", "cgiosuCGIOSU")


def tr_ascii(s):
    return s.translate(_TR)


def mgm_station(il, ilce):
    """MGM'de il/ilçe için merkezId bulur.
    Sırayla dener: Türkçe harfli il+ilçe, harfsiz il+ilçe, sadece il."""
    tries = [(il, ilce), (tr_ascii(il), tr_ascii(ilce)), (il, None), (tr_ascii(il), None)]
    last = None
    for a, b in tries:
        q = {"il": a}
        if b:
            q["ilce"] = b
        try:
            data = mgm_get("https://servis.mgm.gov.tr/web/merkezler?"
                           + urllib.parse.urlencode(q))
            if data:
                if DEBUG:
                    print("MGM merkez:", q, "->", data[0].get("merkezId"))
                return data[0]["merkezId"]
        except Exception as e:
            last = e
    raise last or ValueError("MGM merkez bulunamadı")


async def win_location():
    status = await Geolocator.request_access_async()
    if status != GeolocationAccessStatus.ALLOWED:
        return None
    pos = await Geolocator().get_geoposition_async()
    pt = pos.coordinate.point.position
    return pt.latitude, pt.longitude


def detect_location():
    """(enlem, boylam, kaynak) döndürür: Windows konumu > IP > sabit ayar."""
    if not AUTO_LOCATION:
        return LAT, LON, "ayar"
    if HAS_GEO:
        try:
            r = asyncio.run(win_location())
            if r:
                return r[0], r[1], "windows"
        except Exception as e:
            if DEBUG:
                print("Windows konumu alınamadı:", e)
    try:
        with urllib.request.urlopen("https://ipwho.is/", timeout=8) as r:
            d = json.load(r)
        if d.get("success"):
            return d["latitude"], d["longitude"], "ip"
    except Exception as e:
        if DEBUG:
            print("IP konumu alınamadı:", e)
    return LAT, LON, "ayar"


def reverse_place(lat, lon):
    """Koordinattan (il, ilçe) bulur (OpenStreetMap Nominatim)."""
    q = urllib.parse.urlencode({"lat": lat, "lon": lon, "format": "jsonv2",
                                "zoom": 12, "accept-language": "tr"})
    req = urllib.request.Request("https://nominatim.openstreetmap.org/reverse?" + q,
                                 headers={"User-Agent": "DinamikAda/1.0"})
    with urllib.request.urlopen(req, timeout=10) as r:
        a = json.load(r).get("address", {})

    def clean(s):
        return s.replace(" Province", "").replace(" İli", "").strip() if s else None

    il = clean(a.get("province") or a.get("state") or a.get("city"))
    ilce = clean(a.get("county") or a.get("town") or a.get("city_district")
                 or a.get("municipality") or a.get("city"))
    if not il:
        raise ValueError("il bulunamadı")
    return il, ilce or il


class WeatherWatcher(threading.Thread):
    """Anlık konumu bulur; hava durumunu önce MGM'den, olmazsa Open-Meteo'dan çeker.
    15 dakikada bir yeniler."""

    def __init__(self):
        super().__init__(daemon=True)
        self.data = None
        self._place_key = None
        self._place = None        # (il, ilçe)
        self._stations = {}       # (il, ilçe) -> MGM istasyon no
        self.wake = threading.Event()

    def place_for(self, lat, lon):
        key = (round(lat, 2), round(lon, 2))      # yaklaşık 1 km duyarlılık
        if key == self._place_key and self._place:
            return self._place
        try:
            self._place = reverse_place(lat, lon)
            self._place_key = key
        except Exception as e:
            print("Yer adı bulunamadı:", e)
            return None
        if DEBUG:
            print("Konum:", lat, lon, "->", self._place)
        return self._place

    def from_mgm(self, place):
        if not place:
            raise ValueError("il/ilçe yok")
        st = self._stations.get(place)
        if st is None:
            st = mgm_station(*place)
            self._stations[place] = st
        item = mgm_get(f"https://servis.mgm.gov.tr/web/sondurumlar?merkezid={st}")[0]
        temp = item.get("sicaklik")
        if temp is None or temp <= -999:
            raise ValueError("MGM sıcaklık verisi yok")
        code = str(item.get("hadiseKodu", ""))
        name = str(item.get("hadiseAdi") or item.get("hadiseAciklama") or "")
        if DEBUG:
            print("MGM istasyon:", st, "veri:", item)
        kind = MGM_HADISE.get(code) or kind_from_text(name) or "cloudy"
        desc = name if (name and code not in MGM_HADISE) else WX_DESC[kind]
        return {"temp": round(float(temp), 1), "kind": kind, "desc": desc}

    def from_open_meteo(self, lat, lon):
        url = (f"https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}"
               "&current=temperature_2m,weather_code&timezone=auto")
        with urllib.request.urlopen(url, timeout=10) as r:
            cur = json.load(r)["current"]
        kind, desc = weather_desc(int(cur["weather_code"]))
        return {"temp": round(float(cur["temperature_2m"]), 1), "kind": kind, "desc": desc}

    def run(self):
        while True:
            wait = max(1, WEATHER_MINUTES) * 60
            try:
                if MANUAL_PLACE:
                    lat, lon, src = LAT, LON, "manuel"
                    place = tuple(MANUAL_PLACE)
                else:
                    lat, lon, src = detect_location()
                    place = self.place_for(lat, lon)
                if DEBUG:
                    print(f"Konum kaynağı: {src} ({lat:.4f}, {lon:.4f}) -> {place}")
                try:
                    d = self.from_mgm(place)
                except Exception as e:
                    print("MGM alınamadı, Open-Meteo deneniyor:", e)
                    d = self.from_open_meteo(lat, lon)
                names = [x for x in (place[1], place[0]) if x] if place else []
                d["place"] = ", ".join(dict.fromkeys(names)) or f"{lat:.2f}, {lon:.2f}"
                if src == "ip":
                    d["place"] += " (IP)"      # IP konumu şehir düzeyinde yanlış olabilir
                self.data = d
            except Exception as e:
                print("Hava durumu hatası:", e)
                wait = 60
            self.wake.wait(wait)
            self.wake.clear()


def fmt_temp(t):
    """12.8 -> '12,8'; 13.0 -> '13' (MGM'nin gösterdiği gibi)."""
    t = round(float(t), 1)
    return str(int(t)) if t == int(t) else f"{t:.1f}".replace(".", ",")


def fmt_bits(bytes_per_s):
    """Görev Yöneticisi gibi bit cinsinden (Kbps / Mbps) gösterir."""
    bits = bytes_per_s * 8
    if bits < 1000:
        return f"{int(bits)} bps"
    if bits < 1_000_000:
        return f"{bits / 1000:.0f} Kbps"
    return f"{bits / 1_000_000:.1f} Mbps"


PDH_FMT_DOUBLE = 0x00000200


class _PdhValue(ctypes.Structure):
    class _U(ctypes.Union):
        _fields_ = [("longValue", ctypes.c_long), ("doubleValue", ctypes.c_double),
                    ("largeValue", ctypes.c_longlong)]
    _fields_ = [("CStatus", ctypes.c_uint32), ("u", _U)]


class PdhQuery:
    """Windows Performans Sayaçları (Görev Yöneticisi'nin kullandığı kaynak).
    Sayaç adları İngilizce verilir, Windows dili Türkçe olsa da çalışır."""

    def __init__(self):
        self.pdh = ctypes.windll.pdh
        self.q = ctypes.c_void_p()
        if self.pdh.PdhOpenQueryW(None, ctypes.c_size_t(0), ctypes.byref(self.q)) != 0:
            raise OSError("PdhOpenQuery başarısız")
        self.counters = {}

    def add(self, name, path):
        h = ctypes.c_void_p()
        r = self.pdh.PdhAddEnglishCounterW(self.q, path, ctypes.c_size_t(0), ctypes.byref(h))
        if r == 0:
            self.counters[name] = h
        else:
            print(f"Sayaç eklenemedi ({name}): 0x{r & 0xFFFFFFFF:08x}")

    def collect(self):
        self.pdh.PdhCollectQueryData(self.q)

    def value(self, name):
        h = self.counters.get(name)
        if h is None:
            return None
        t = ctypes.c_uint32()
        v = _PdhValue()
        r = self.pdh.PdhGetFormattedCounterValue(h, PDH_FMT_DOUBLE, ctypes.byref(t),
                                                 ctypes.byref(v))
        if r != 0 or v.CStatus not in (0, 1):
            return None
        return v.u.doubleValue


NET_SKIP = ("loopback", "vethernet", "virtualbox", "vmware", "bluetooth", "pseudo",
            "isatap", "teredo", "wsl", "hyper-v")


def net_totals():
    """Sadece gerçek ve açık ağ bağdaştırıcılarının toplamı (sanal olanlar sayılmaz)."""
    stats = psutil.net_if_stats()
    rx = tx = 0
    for name, c in psutil.net_io_counters(pernic=True).items():
        st = stats.get(name)
        if not st or not st.isup:
            continue
        low = name.lower()
        if any(k in low for k in NET_SKIP):
            continue
        rx += c.bytes_recv
        tx += c.bytes_sent
    return rx, tx


class SystemWatcher(threading.Thread):
    """CPU, RAM, disk, ağ ve pil durumunu saniyede bir okur.
    CPU ve disk, Görev Yöneticisi ile aynı Windows sayaçlarından gelir."""

    def __init__(self):
        super().__init__(daemon=True)
        self.data = {"cpu": 0.0, "ram": 0.0, "disk": 0.0, "disk_activity": False,
                     "down": 0.0, "up": 0.0, "battery": None}
        self.charge_events = queue.Queue()
        self.active = False          # sistem sayfası açıkken True
        self.desk = False            # masaüstü sistem kartı açıkken True
        self.wake = threading.Event()

    def run(self):
        if not HAS_PSUTIL:
            return
        drive = (os.path.splitdrive(HERE)[0] or "C:") + "\\"
        pdhq = None
        try:
            pdhq = PdhQuery()
            pdhq.add("cpu", r"\Processor Information(_Total)\% Processor Utility")
            pdhq.add("idle", r"\PhysicalDisk(_Total)\% Idle Time")
            pdhq.collect()
        except Exception as e:
            print("Windows performans sayaçları kullanılamadı, psutil'e dönülüyor:", e)
            pdhq = None
        psutil.cpu_percent(None)
        last = net_totals()
        t0 = time.time()
        plugged = None
        cpu, disk, activity = 0.0, 0.0, False
        idle_ticks = 0
        while True:
            self.wake.wait(1.0)
            self.wake.clear()
            if not self.active and not self.desk:   # sayfa kapalı: yalnızca 3 sn'de bir pil (şarj animasyonu)
                idle_ticks += 1
                if idle_ticks % 3:
                    continue
                try:
                    bat = psutil.sensors_battery()
                    if bat:
                        pl = bool(bat.power_plugged)
                        if pl and plugged is False:
                            self.charge_events.put(True)
                        plugged = pl
                        self.data = {**self.data, "battery": round(bat.percent)}
                except Exception:
                    pass
                last, t0 = net_totals(), time.time()   # açılınca ilk hız değeri doğru çıksın
                continue
            try:
                now = time.time()
                rx, tx = net_totals()
                dt = max(now - t0, 0.001)
                down = max(0.0, (rx - last[0]) / dt)
                up = max(0.0, (tx - last[1]) / dt)
                last, t0 = (rx, tx), now

                cpu_v = idle_v = None
                if pdhq:
                    pdhq.collect()
                    cpu_v = pdhq.value("cpu")
                    idle_v = pdhq.value("idle")
                if cpu_v is not None:
                    cpu = max(0.0, min(100.0, cpu_v))
                elif not pdhq:
                    cpu = psutil.cpu_percent(None)
                if idle_v is not None:
                    disk, activity = max(0.0, min(100.0, 100.0 - idle_v)), True
                elif not activity:
                    try:
                        disk = psutil.disk_usage(drive).percent
                    except Exception:
                        disk = 0.0

                pct, pl = None, None
                bat = psutil.sensors_battery()
                if bat:
                    pct, pl = round(bat.percent), bool(bat.power_plugged)
                if pl is True and plugged is False:      # şarj yeni takıldı
                    self.charge_events.put(True)
                if pl is not None:
                    plugged = pl
                self.data = {"cpu": cpu, "ram": psutil.virtual_memory().percent,
                             "disk": disk, "disk_activity": activity,
                             "down": down, "up": up, "battery": pct}
            except Exception as e:
                print("Sistem izleyici hatası:", e)


class NotificationWatcher(threading.Thread):
    """Windows bildirimlerini okur (UserNotificationListener)."""

    def __init__(self):
        super().__init__(daemon=True)
        self.queue = queue.Queue()
        self.status = "starting"   # starting / ok / denied / error / missing
        self.history = []          # bildirim merkezindekiler, yeniden eskiye
        self._parsed = {}          # bildirim kimliği -> bilgi
        self.cmds = queue.Queue()  # ("remove", id) / ("clear", None)
        self.version = 0           # geçmiş değişince artar (ada yeniden çizsin)
        self.dismissed = set()     # kullanıcının kapattığı bildirimler (Windows silemese de gizli kalır)

    def run(self):
        if not HAS_NOTIF:
            self.status = "missing"
            return
        try:
            asyncio.run(self.main())
        except Exception as e:
            self.status = "error"
            print("Bildirim izleyici hatası:", e)

    async def parse(self, n):
        app, title, body = "", "", ""
        logo, photo = None, None
        try:
            disp = n.app_info.display_info
            app = disp.display_name
            try:
                logo = await read_stream_ref(disp.get_logo(Size(128, 128)))
            except Exception as e:
                print("Logo okuma hatası:", e)
        except Exception as e:
            print("Uygulama bilgisi hatası:", e)
        try:
            binding = n.notification.visual.get_binding("ToastGeneric")
            texts = [t.text for t in binding.get_text_elements()]
            title = texts[0] if texts else ""
            body = " ".join(texts[1:])
            # Not: Windows bildirim dinleyicisi toast görsellerini (profil fotoğrafı) vermez,
            # sadece metin ve uygulama logosunu verir. Bu yüzden burada görsel okunmaz.
        except Exception as e:
            print("Bildirim içeriği hatası:", e)
        aumid = ""
        try:
            aumid = n.app_info.app_user_model_id or ""
        except Exception:
            try:
                pfn = n.app_info.package_family_name
                aumid = f"{pfn}!App" if pfn else ""
            except Exception:
                pass
        ts = 0.0
        try:
            ts = n.creation_time.timestamp()
        except Exception:
            ts = time.time()
        return {"app": app, "title": title, "body": body, "logo": logo, "photo": photo,
                "id": n.id, "aumid": aumid, "ts": ts}

    async def main(self):
        listener = UserNotificationListener.current
        access = listener.get_access_status()
        if access == UserNotificationListenerAccessStatus.UNSPECIFIED:
            access = await listener.request_access_async()
        if access != UserNotificationListenerAccessStatus.ALLOWED:
            self.status = "denied"
            print("Bildirim erişimine izin verilmedi: Ayarlar > Gizlilik > Bildirimler")
            return
        self.status = "ok"
        seen = None
        while True:
            try:
                while not self.cmds.empty():               # adadan gelen silme istekleri
                    op, nid = self.cmds.get_nowait()
                    if op == "clear":
                        self.dismissed.update(self._parsed)
                    else:
                        self.dismissed.add(nid)
                    try:
                        if op == "clear":
                            listener.clear_notifications()
                        else:
                            listener.remove_notification(nid)
                    except Exception as e:
                        if "-2147023728" not in str(e):     # zaten kaldırılmışsa sessiz geç
                            print("Bildirim silinemedi:", e)
                items = await listener.get_notifications_async(NotificationKinds.TOAST)
                current = {n.id: n for n in items}
                for nid, n in current.items():              # geçmiş için hepsini oku (bir kez)
                    if nid not in self._parsed:
                        self._parsed[nid] = await self.parse(n)
                for nid in list(self._parsed):
                    if nid not in current:
                        del self._parsed[nid]
                self.dismissed &= set(current)              # merkezden gidenleri unut
                hist = sorted((v for v in self._parsed.values()
                               if (v["title"] or v["body"]) and v["id"] not in self.dismissed),
                              key=lambda v: -v["ts"])
                if [h["id"] for h in hist] != [h["id"] for h in self.history]:
                    self.history = hist
                    self.version += 1
                if seen is None:
                    seen = set(current)          # ilk okuma: eski bildirimleri gösterme
                else:
                    for nid, n in current.items():
                        if nid not in seen:
                            info = self._parsed.get(nid) or await self.parse(n)
                            if info["title"] or info["body"]:
                                self.queue.put(info)
                    seen = set(current)
            except Exception:
                pass
            await asyncio.sleep(1)


def _secs(v):
    """WinRT TimeSpan -> saniye (timedelta ya da 100 ns tik sayısı gelebilir)."""
    try:
        return float(v.total_seconds())
    except AttributeError:
        try:
            return float(v) / 10_000_000
        except Exception:
            return 0.0


class MediaWatcher(threading.Thread):
    """Windows medya oturumunu OLAY tabanlı izler (şarkı/oynatma değişince anında tepki verir).
    Olaylar kaçarsa diye 2 saniyede bir yedek kontrol de yapar."""

    EMPTY = {"title": "", "artist": "", "playing": False, "art": None,
             "can_prev": True, "can_next": True, "art_generic": False,
             "pos": 0.0, "dur": 0.0, "t_at": 0.0, "can_seek": False}

    def __init__(self):
        super().__init__(daemon=True)
        self.info = dict(self.EMPTY)
        self.loop = None
        self.manager = None
        self.session = None
        self.wake = None
        self._sub = None
        self._sub_id = None
        self._key = None
        self._art = None
        self._key_time = 0.0
        self._art_generic = False
        self._seen = {}     # kapak özeti -> bu kapağı gören şarkı/video anahtarları

    def run(self):
        self.loop = asyncio.new_event_loop()
        asyncio.set_event_loop(self.loop)
        self.loop.run_until_complete(self.main())

    # WinRT olayları başka bir thread'den çağırır
    def poke(self, *args):
        try:
            self.loop.call_soon_threadsafe(self.wake.set)
        except Exception:
            pass

    def pick_session(self):
        """Çalan oturumu tercih et (Chrome'daki boşta oturum Spotify'ı gölgelemesin)."""
        cur = self.manager.get_current_session()
        try:
            if cur and cur.get_playback_info().playback_status == PlayStatus.PLAYING:
                return cur
            for s in self.manager.get_sessions():
                if s.get_playback_info().playback_status == PlayStatus.PLAYING:
                    return s
        except Exception:
            pass
        return cur

    def subscribe(self, s):
        sid = None
        try:
            sid = s.source_app_user_model_id if s else None
        except Exception:
            pass
        if sid == self._sub_id and (self._sub is not None or s is None):
            return
        if self._sub:
            old, t1, t2 = self._sub
            try:
                old.remove_media_properties_changed(t1)
                old.remove_playback_info_changed(t2)
            except Exception:
                pass
            self._sub = None
        self._sub_id = sid
        if s:
            try:
                t1 = s.add_media_properties_changed(self.poke)
                t2 = s.add_playback_info_changed(self.poke)
                self._sub = (s, t1, t2)
            except Exception as e:
                print("Medya olayına abone olunamadı:", e)

    async def update_art(self, p, key):
        """Kapağı her yenilemede tekrar okur ama kararlı tutar:
        - Birden fazla videoda aynı çıkan görsel 'uygulama logosu' sayılır (genel).
        - Gerçek kapak geldikten sonra genel logo onun yerine geçemez, yani geri dönüp yanıp sönmez."""
        data = await read_stream_ref(p.thumbnail)
        if not data:
            return
        h = hashlib.md5(data).hexdigest()
        self._seen.setdefault(h, set()).add(key)
        generic = len(self._seen[h]) >= 2
        if DEBUG:
            print(f"Kapak: {len(data)} bayt, özet {h[:8]}, genel={generic}")
        cur = self._art
        take = False
        if cur is None:
            take = True
        elif data != cur:
            cur_generic = len(self._seen.get(hashlib.md5(cur).hexdigest(), ())) >= 2
            if cur_generic and not generic:
                take = True                       # logodan gerçek kapağa yüksel
            elif not generic and len(data) >= len(cur):
                take = True                       # eşit ya da daha iyi kapak
        if take:
            self._art = data
        if self._art:
            self._art_generic = len(self._seen.get(hashlib.md5(self._art).hexdigest(), ())) >= 2

    async def refresh(self):
        s = self.pick_session()
        self.session = s
        self.subscribe(s)
        if not s:
            self._key = None
            self._art = None
            self.info = dict(self.EMPTY)
            return
        p = await s.try_get_media_properties_async()
        pi = s.get_playback_info()
        status = pi.playback_status
        try:
            can_prev = bool(pi.controls.is_previous_enabled)
            can_next = bool(pi.controls.is_next_enabled)
        except Exception:
            can_prev = can_next = True
        key = (p.title or "", p.artist or "")
        if key != self._key:            # şarkı/video değişti
            self._key = key
            self._art = None
            self._art_generic = False
            self._key_time = time.time()
        await self.update_art(p, key)
        pos = dur = 0.0
        can_seek = False
        try:
            tl = s.get_timeline_properties()
            dur = max(0.0, _secs(tl.end_time) - _secs(tl.start_time))
            pos = _secs(tl.position)
            try:
                lu = tl.last_updated_time
                age = (datetime.now(lu.tzinfo) - lu).total_seconds() if lu else 0.0
                if status == PlayStatus.PLAYING and 0 < age < 3600:
                    pos += age
            except Exception:
                pass
            try:
                can_seek = bool(pi.controls.is_playback_position_enabled)
            except Exception:
                can_seek = False
        except Exception:
            pass
        self.info = {
            "title": key[0],
            "artist": key[1],
            "playing": status == PlayStatus.PLAYING,
            "art": self._art,
            "can_prev": can_prev,
            "can_next": can_next,
            "art_generic": self._art_generic,
            "pos": min(pos, dur) if dur else 0.0,
            "dur": dur,
            "t_at": time.time(),
            "can_seek": can_seek,
        }

    async def main(self):
        self.wake = asyncio.Event()
        self.manager = await MediaManager.request_async()
        try:
            self.manager.add_current_session_changed(self.poke)
            self.manager.add_sessions_changed(self.poke)
        except Exception as e:
            print("Medya yöneticisi olayları kurulamadı:", e)
        while True:
            try:
                await self.refresh()
            except Exception as e:
                print("Medya hatası:", e)
            try:
                # Yeni videoda kapak geç gelir: ilk saniyelerde sık kontrol et
                age = time.time() - self._key_time
                fast = age < 8 or ((self._art is None or self._art_generic) and age < 25)
                await asyncio.wait_for(self.wake.wait(), timeout=0.35 if fast else 2)
            except asyncio.TimeoutError:
                pass
            self.wake.clear()

    def seek(self, seconds):
        s = self.session
        if not self.loop or not s:
            return
        self.info = {**self.info, "pos": seconds, "t_at": time.time()}

        async def go():
            try:
                await s.try_change_playback_position_async(int(seconds * 10_000_000))
            except Exception as e:
                print("Sarma hatası:", e)
            self.wake.set()

        asyncio.run_coroutine_threadsafe(go(), self.loop)

    def live_pos(self):
        """Şu anki çalma konumu (saniye): son okumadan bu yana geçen süreyi ekler."""
        i = self.info
        if not i.get("dur"):
            return 0.0
        p = i["pos"] + (time.time() - i["t_at"] if i["playing"] else 0.0)
        return max(0.0, min(p, i["dur"]))

    def command(self, name):
        s = self.session
        if not self.loop or not s:
            return
        if name == "toggle":   # anında görsel geri bildirim
            self.info = {**self.info, "playing": not self.info["playing"]}

        async def go():
            ok = False
            try:
                if name == "prev":
                    ok = await s.try_skip_previous_async()
                elif name == "next":
                    ok = await s.try_skip_next_async()
                else:
                    ok = await s.try_toggle_play_pause_async()
            except Exception as e:
                print("Medya komutu hatası:", e)
            if not ok and name != "toggle":
                # Uygulama (ör. tarayıcı) komutu SMTC üzerinden kabul etmedi: medya tuşunu gönder
                print(f"'{name}' oturumca kabul edilmedi, medya tuşu gönderiliyor")
                send_media_key(name)
            self.wake.set()

        asyncio.run_coroutine_threadsafe(go(), self.loop)


# ------------------------- Qt görsel yardımcıları -------------------------
AA = (QPainter.RenderHint.Antialiasing
      | QPainter.RenderHint.TextAntialiasing
      | QPainter.RenderHint.SmoothPixmapTransform)


def masked_pixmap(img, size, dpr, radius=None):
    """Görseli ortadan kare kırpar. radius=None: daire, sayı: yuvarlak kare. Kenarlar pürüzsüz."""
    px = max(1, int(round(size * dpr)))
    w, h = img.width(), img.height()
    m = min(w, h)
    sq = img.copy((w - m) // 2, (h - m) // 2, m, m)
    sq = sq.scaled(px, px, Qt.AspectRatioMode.IgnoreAspectRatio,
                   Qt.TransformationMode.SmoothTransformation)
    out = QPixmap(px, px)
    out.fill(Qt.GlobalColor.transparent)
    p = QPainter(out)
    p.setRenderHints(AA)
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(QColor("white"))
    if radius is None:
        p.drawEllipse(QRectF(0, 0, px, px))
    else:
        r = radius * dpr
        p.drawRoundedRect(QRectF(0, 0, px, px), r, r)
    p.setCompositionMode(QPainter.CompositionMode.CompositionMode_SourceIn)
    p.drawImage(0, 0, sq)
    p.end()
    out.setDevicePixelRatio(dpr)
    return out


def logo_tile(img, size, dpr, inner_ratio=0.70):
    """Uygulama logosu: gri yuvarlak kare zeminin ortasında, kenar boşluğuyla."""
    px = max(1, int(round(size * dpr)))
    out = QPixmap(px, px)
    out.fill(Qt.GlobalColor.transparent)
    p = QPainter(out)
    p.setRenderHints(AA)
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(QColor(58, 58, 62))
    p.drawRoundedRect(QRectF(0, 0, px, px), px * 0.24, px * 0.24)
    inner = int(px * inner_ratio)
    sc = img.scaled(inner, inner, Qt.AspectRatioMode.KeepAspectRatio,
                    Qt.TransformationMode.SmoothTransformation)
    p.drawImage((px - sc.width()) // 2, (px - sc.height()) // 2, sc)
    p.end()
    out.setDevicePixelRatio(dpr)
    return out


def dominant_color(img):
    """Kapaktan baskın, canlı bir renk seçer (gri/siyah/beyazı eler), yazı okunsun diye koyulaştırır."""
    n = 40
    sm = img.scaled(n, n, Qt.AspectRatioMode.IgnoreAspectRatio,
                    Qt.TransformationMode.SmoothTransformation)
    buckets = {}
    for y in range(n):
        for x in range(n):
            c = sm.pixelColor(x, y)
            h, sat, v, _ = c.getHsv()
            if v < 40:
                continue
            wgt = sat / 255 + 0.1
            if v > 235 and sat < 40:
                wgt *= 0.2
            key = (c.red() >> 4, c.green() >> 4, c.blue() >> 4)
            b = buckets.setdefault(key, [0.0, 0, 0, 0, 0])
            b[0] += wgt
            b[1] += c.red()
            b[2] += c.green()
            b[3] += c.blue()
            b[4] += 1
    if not buckets:
        return None
    b = max(buckets.values(), key=lambda t: t[0])
    col = QColor(int(b[1] / b[4]), int(b[2] / b[4]), int(b[3] / b[4]))
    h, sat, v, _ = col.getHsv()
    v = max(80, min(v, 180))
    if h < 0:                       # gri: renk tonu yok
        return QColor.fromHsv(0, 0, v)
    if sat > 30:
        sat = max(sat, 90)
    return QColor.fromHsv(h, min(sat, 255), v)


def mk_font(size, bold=False, family=None):
    f = QFont(family or T.ui_family())
    f.setPointSizeF(size)
    f.setWeight(QFont.Weight.DemiBold if bold else QFont.Weight.Normal)
    return f


def clamp01(v):
    return max(0.0, min(1.0, v))


def icon_for(provider, path):
    """Kısayol (.lnk) ise hedef programın ikonunu verir; böylece ok işareti görünmez."""
    if path.lower().endswith(".lnk"):
        try:
            target = QFileInfo(path).symLinkTarget()
            if target and os.path.exists(target):
                path = target
        except Exception:
            pass
    return provider.icon(QFileInfo(path))


START_DIRS = [
    os.path.join(os.environ.get("ProgramData", r"C:\ProgramData"),
                 r"Microsoft\Windows\Start Menu\Programs"),
    os.path.join(os.environ.get("APPDATA", ""), r"Microsoft\Windows\Start Menu\Programs"),
]
SKIP_WORDS = ("uninstall", "kaldır", "kaldir", "readme", "help", "yardım", "license")


def scan_start_menu():
    """Başlat menüsündeki uygulama kısayollarını (ad, yol) olarak listeler."""
    found = {}
    for base in START_DIRS:
        if not base or not os.path.isdir(base):
            continue
        for root, _, files in os.walk(base):
            for f in files:
                if not f.lower().endswith(".lnk"):
                    continue
                name = f[:-4]
                if any(k in name.lower() for k in SKIP_WORDS):
                    continue
                found.setdefault(name.lower(), (name, os.path.join(root, f)))
    return sorted(found.values(), key=lambda t: t[0].lower())


class AppPicker(QDialog):
    """Yüklü uygulamaları listeler; aranabilir, birden fazla seçilebilir."""

    def __init__(self, provider, existing):
        super().__init__(None, Qt.WindowType.WindowStaysOnTopHint)
        self.setWindowTitle("Uygulama ekle")
        self.resize(380, 500)
        self.setStyleSheet(
            "QDialog{background:#1c1c1e;}"
            "QLineEdit{background:#2c2c2e;color:#fff;border:1px solid #444;"
            "border-radius:8px;padding:6px;}"
            "QListWidget{background:#1c1c1e;color:#fff;border:none;outline:0;}"
            "QListWidget::item{padding:6px;border-radius:8px;}"
            "QListWidget::item:selected{background:#3a3a5a;}"
            "QPushButton{background:#2c2c2e;color:#fff;border:1px solid #444;"
            "border-radius:8px;padding:6px 14px;}"
            "QPushButton:hover{background:#3a3a3c;}")
        self.chosen = []
        have = {os.path.normcase(os.path.normpath(x)) for x in existing}

        lay = QVBoxLayout(self)
        self.search = QLineEdit()
        self.search.setPlaceholderText("Uygulama ara…")
        self.search.textChanged.connect(self.filter)
        lay.addWidget(self.search)

        self.list = QListWidget()
        self.list.setIconSize(QSize(28, 28))
        self.list.setSelectionMode(QAbstractItemView.SelectionMode.ExtendedSelection)
        for name, path in scan_start_menu():
            if os.path.normcase(os.path.normpath(path)) in have:
                continue
            it = QListWidgetItem(icon_for(provider, path), name)
            it.setData(Qt.ItemDataRole.UserRole, path)
            self.list.addItem(it)
        self.list.itemDoubleClicked.connect(lambda it: self.finish([it]))
        lay.addWidget(self.list)

        row = QHBoxLayout()
        browse = QPushButton("Dosya seç…")
        browse.clicked.connect(self.browse)
        cancel = QPushButton("İptal")
        cancel.clicked.connect(self.reject)
        add = QPushButton("Ekle")
        add.clicked.connect(lambda: self.finish(self.list.selectedItems()))
        row.addWidget(browse)
        row.addStretch(1)
        row.addWidget(cancel)
        row.addWidget(add)
        lay.addLayout(row)
        self.search.setFocus()

    def filter(self, text):
        t = text.lower().strip()
        for i in range(self.list.count()):
            it = self.list.item(i)
            it.setHidden(t not in it.text().lower())

    def finish(self, items):
        self.chosen = [it.data(Qt.ItemDataRole.UserRole) for it in items]
        if self.chosen:
            self.accept()

    def browse(self):
        path, _ = QFileDialog.getOpenFileName(
            self, "Uygulama seç", "", "Uygulamalar (*.exe *.lnk *.bat);;Tüm dosyalar (*.*)")
        if path:
            self.chosen = [path]
            self.accept()


# ------------------------- Hava durumu ikonları (SVG) -------------------------
PI = math.pi
WX_GRADS = {   # (üst renk, alt renk)
    "cl": ("#FFFFFF", "#C3D2E8"),
    "cd": ("#B9C4D8", "#7E8BA7"),
    "cb": ("#A3AFC6", "#74829F"),
    "sun": ("#FFE680", "#FFA21F"),
    "bolt": ("#FFF194", "#FFAE2B"),
}


def _wx_grad(name, y1, y2):
    return ("grad", y1, y2, WX_GRADS[name][0], WX_GRADS[name][1])


def _wx_cloud(tx=0.0, ty=0.0, sc=1.0, g="cl"):
    gr = _wx_grad(g, ty + 13 * sc, ty + 50 * sc)
    T = lambda x, y: (tx + x * sc, ty + y * sc)
    out = []
    for cx, cy, r in ((20, 38, 12), (32, 29, 16), (47, 38.5, 11.5)):
        x, y = T(cx, cy)
        out.append(("circle", (x, y, r * sc), gr, None))
    x, y = T(20, 38)
    out.append(("rect", (x, y, 27 * sc, 12 * sc), gr, None))
    return out


def _wx_sun(cx, cy, r, rays=True):
    out = []
    if rays:
        for i in range(8):
            a = i * PI / 4
            out.append(("line", (cx + math.cos(a) * r * 1.5, cy + math.sin(a) * r * 1.5,
                                 cx + math.cos(a) * r * 1.95, cy + math.sin(a) * r * 1.95),
                        None, ("#FFC22E", r * 0.30)))
    out.append(("circle", (cx, cy, r), _wx_grad("sun", cy - r, cy + r), None))
    return out


def _wx_moon(cx, cy, r):
    bx, by, rb = cx + 0.55 * r, cy - 0.35 * r, 0.85 * r
    d = math.hypot(bx - cx, by - cy)
    thu = math.atan2(by - cy, bx - cx)
    a = (r * r - rb * rb + d * d) / (2 * d)
    delta = math.acos(a / r)
    pts = []
    n = 40
    for i in range(n + 1):
        t = thu + delta + (2 * PI - 2 * delta) * i / n
        pts.append((cx + r * math.cos(t), cy + r * math.sin(t)))
    eps = math.acos((d * d + rb * rb - r * r) / (2 * d * rb))
    psi = thu + PI
    arc = []
    for i in range(n + 1):
        t = psi - eps + 2 * eps * i / n
        arc.append((bx + rb * math.cos(t), by + rb * math.sin(t)))
    if math.dist(arc[0], pts[-1]) > math.dist(arc[-1], pts[-1]):
        arc.reverse()
    pts += arc
    return [("poly", pts, ("grad", cy - r, cy + r, "#FFF8D6", "#F0C45A"), None)]


def _wx_line(x1, y1, x2, y2, w, color):
    return ("line", (x1, y1, x2, y2), None, (color, w))


def _wx_dot(x, y, r, color):
    return ("circle", (x, y, r), color, None)


def _wx_drops(n, w, color="#4FC3F7", length=10):
    out = []
    for i in range(n):
        x = 32 + (i - (n - 1) / 2) * 10
        y = 47 + (3 if i % 2 else 0)
        out.append(_wx_line(x + 1.8, y, x - 1.8, y + length, w, color))
    return out


def _wx_dots(n, r, color):
    out = []
    for i in range(n):
        x = 32 + (i - (n - 1) / 2) * 10
        y = 51 + (4 if i % 2 else 0)
        out.append(_wx_dot(x, y, r, color))
    return out


def _wx_wind(color):
    paths = [
        [(6, 22), (36, 22), (44, 22, 45, 10, 37, 10)],
        [(6, 34), (48, 34), (57, 34, 58, 22, 50, 22)],
        [(6, 46), (34, 46), (42, 46, 43, 57, 35, 57)],
    ]
    return [("path", p, None, (color, 4)) for p in paths]


def _wx_icon(kind, night=False):
    base = kind.rstrip("123")
    lvl = int(kind[-1]) if kind[-1:] in "123" else 2
    out = []
    if base == "clear":
        out += _wx_moon(30, 32, 19) if night else _wx_sun(32, 32, 12)
    elif base == "few":
        out += _wx_moon(23, 23, 12) if night else _wx_sun(23, 23, 9)
        out += _wx_cloud(10, 12, 0.72)
    elif base == "partly":
        out += _wx_moon(22, 22, 12) if night else _wx_sun(21, 21, 8.5)
        out += _wx_cloud(2, 6, 0.95)
    elif base == "cloudy":
        out += _wx_cloud(12, -3, 0.72, "cb")
        out += _wx_cloud(-1, 6, 0.9)
    elif base in ("rain", "shower"):
        out += _wx_cloud(-1, -6, 1.0, "cd" if (lvl >= 2 or base == "shower") else "cl")
        out += _wx_drops(lvl + 1, 3.6 if base == "rain" else 4.6, length=10 if base == "rain" else 12)
    elif base == "snow":
        out += _wx_cloud(-1, -6, 1.0, "cd" if lvl >= 3 else "cl")
        out += _wx_dots(lvl + 1, 2.8, "#D6ECFF")
    elif base == "sleet":
        out += _wx_cloud(-1, -6, 1.0, "cd")
        out.append(_wx_line(27, 47, 23, 57, 3.6, "#4FC3F7"))
        out.append(_wx_dot(40, 52, 2.8, "#D6ECFF"))
    elif base == "hail":
        out += _wx_cloud(-1, -6, 1.0, "cd")
        out += _wx_dots(4, 2.4, "#EAF6FF")
    elif base == "thunder":
        out += _wx_cloud(-1, -8, 1.0, "cd")
        out.append(("poly", [(36, 36), (24, 52), (32, 52), (28, 62), (44, 44), (35, 44), (41, 36)],
                    _wx_grad("bolt", 36, 62), None))
    elif base == "fog":
        for y, x1, x2 in ((15, 14, 50), (27, 8, 44), (39, 16, 56), (51, 12, 40)):
            out.append(_wx_line(x1, y, x2, y, 5, "#CFD9E8"))
    elif base == "wind":
        out += _wx_wind("#C6E2FF")
    elif base == "dust":
        out += _wx_wind("#E0B56A")
        for x, y in ((50, 40), (55, 30), (12, 54), (46, 54)):
            out.append(_wx_dot(x, y, 2, "#E0B56A"))
    else:
        out += _wx_cloud(-1, 6, 0.9)
    return out


# SVG metni üretir
def _wx_svg(shapes):
    defs, body = [], []
    gid = 0

    def fill_attr(f):
        nonlocal gid
        if f is None:
            return 'fill="none"'
        if isinstance(f, str):
            return f'fill="{f}"'
        gid += 1
        _, y1, y2, c1, c2 = f
        defs.append(f'<linearGradient id="g{gid}" gradientUnits="userSpaceOnUse" x1="0" y1="{y1:.2f}" '
                    f'x2="0" y2="{y2:.2f}"><stop offset="0" stop-color="{c1}"/>'
                    f'<stop offset="1" stop-color="{c2}"/></linearGradient>')
        return f'fill="url(#g{gid})"'

    for kind, g, f, st in shapes:
        sa = ""
        if st:
            sa = f' stroke="{st[0]}" stroke-width="{st[1]:.2f}" stroke-linecap="round" stroke-linejoin="round"'
        fa = fill_attr(f)
        if kind == "circle":
            body.append(f'<circle cx="{g[0]:.2f}" cy="{g[1]:.2f}" r="{g[2]:.2f}" {fa}{sa}/>')
        elif kind == "rect":
            body.append(f'<rect x="{g[0]:.2f}" y="{g[1]:.2f}" width="{g[2]:.2f}" height="{g[3]:.2f}" {fa}{sa}/>')
        elif kind == "line":
            body.append(f'<line x1="{g[0]:.2f}" y1="{g[1]:.2f}" x2="{g[2]:.2f}" y2="{g[3]:.2f}" fill="none"{sa}/>')
        elif kind == "poly":
            pts = " ".join(f"{x:.2f},{y:.2f}" for x, y in g)
            body.append(f'<polygon points="{pts}" {fa}{sa}/>')
        elif kind == "path":
            (mx, my), (lx, ly), c = g
            d = f"M{mx} {my} L{lx} {ly} C{c[0]} {c[1]} {c[2]} {c[3]} {c[4]} {c[5]}"
            body.append(f'<path d="{d}" fill="none"{sa}/>')
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">'
            '<defs>' + "".join(defs) + '</defs>' + "".join(body) + '</svg>')


_WX_CACHE = {}
_WX_PM = {}


def draw_wx(p, kind, cx, cy, s, night=False):
    """Hava ikonunu (SVG) çizer. s = ikon kutusunun kenarı (piksel)."""
    if not HAS_SVG:
        return
    night = bool(night) and kind.rstrip("123") in ("clear", "few", "partly")
    r = _WX_CACHE.get((kind, night))
    if r is None:
        r = QSvgRenderer(QByteArray(_wx_svg(_wx_icon(kind, night)).encode("utf-8")))
        _WX_CACHE[(kind, night)] = r
    dpr = max(1.0, p.device().devicePixelRatioF()) if p.device() else 1.0
    pk = (kind, night, round(s, 1), dpr)
    pm = _WX_PM.get(pk)
    if pm is None:                                  # SVG'yi bir kez resme çevir, sonra hep onu çiz
        px = max(1, int(round(s * dpr)))
        img = QImage(px, px, QImage.Format.Format_ARGB32_Premultiplied)
        img.fill(Qt.GlobalColor.transparent)
        ip = QPainter(img)
        ip.setRenderHints(AA)
        r.render(ip, QRectF(0, 0, px, px))
        ip.end()
        pm = QPixmap.fromImage(img)
        pm.setDevicePixelRatio(dpr)
        _WX_PM[pk] = pm
    p.drawPixmap(QPointF(cx - s / 2, cy - s / 2), pm)


# ------------------------- Ada -------------------------
PREFS_PATH = os.path.join(HERE, "ada_ayar.json")     # konum ve tercihler
NOTES_PATH = os.path.join(HERE, "notlar.json")      # hızlı notlar
CLIP_MAX = 12                                       # pano geçmişinde en fazla kayıt
CLIP_ROWS = 5                                       # panelde görünen satır


POMO_W = 420                                        # Pomodoro/not sayfasının genişliği
NOTE_MAX = 6000                                      # bir notun en fazla karakter sayısı


NOTE_AREA_MAX = 168                                 # notların görünen en fazla yüksekliği (fazlası kaydırılır)
ALL_PAGES = ("main", "quick", "notif", "sys", "apps", "pomo", "clip", "vol")


def file_mtime(path):
    try:
        return os.path.getmtime(path)
    except Exception:
        return 0.0


class WifiPasswordDialog(QDialog):
    """Wi-Fi şifresi: adanın altında, aynı koyu cam görünümde küçük bir kutu."""

    def __init__(self, ssid, wrong=False):
        super().__init__(None, Qt.WindowType.FramelessWindowHint | Qt.WindowType.WindowStaysOnTopHint
                         | Qt.WindowType.Tool)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setFixedWidth(340)
        self.setStyleSheet(
            "QWidget#kutu{background:rgba(20,26,36,245);border:1px solid rgba(255,255,255,40);"
            "border-radius:16px;}"
            "QLabel{color:#e8edf5;font-size:13px;}"
            "QLabel#alt{color:#9aa6b8;font-size:11px;}"
            "QLabel#hata{color:#ff8a65;font-size:11px;}"
            "QLineEdit{background:rgba(255,255,255,22);color:#fff;border:1px solid rgba(255,255,255,40);"
            "border-radius:9px;padding:7px 10px;font-size:13px;}"
            "QLineEdit:focus{border:1px solid #8fd3ff;}"
            "QPushButton{background:rgba(255,255,255,26);color:#fff;border:none;border-radius:9px;"
            "padding:7px 16px;font-size:12px;}"
            "QPushButton:hover{background:rgba(255,255,255,40);}"
            "QPushButton#ana{background:#8fd3ff;color:#101620;font-weight:600;}"
            "QPushButton#ana:hover{background:#a9ddff;}")
        outer = QVBoxLayout(self)
        outer.setContentsMargins(0, 0, 0, 0)
        box = QWidget()
        box.setObjectName("kutu")
        outer.addWidget(box)
        lay = QVBoxLayout(box)
        lay.setContentsMargins(16, 14, 16, 14)
        lay.setSpacing(8)
        title = QLabel(ssid)
        title.setStyleSheet("font-size:14px;font-weight:600;color:#fff;")
        lay.addWidget(title)
        sub = QLabel("Şifre yanlış, tekrar dene" if wrong else "Ağ güvenlik anahtarını gir")
        sub.setObjectName("hata" if wrong else "alt")
        lay.addWidget(sub)
        self.edit = QLineEdit()
        self.edit.setEchoMode(QLineEdit.EchoMode.Password)
        self.edit.setPlaceholderText("Şifre")
        self.edit.returnPressed.connect(self.accept)
        lay.addWidget(self.edit)
        row = QHBoxLayout()
        self.show_pw = QPushButton("Göster")
        self.show_pw.setCheckable(True)
        self.show_pw.toggled.connect(lambda v: (
            self.edit.setEchoMode(QLineEdit.EchoMode.Normal if v else QLineEdit.EchoMode.Password),
            self.show_pw.setText("Gizle" if v else "Göster")))
        row.addWidget(self.show_pw)
        row.addStretch(1)
        cancel = QPushButton("İptal")
        cancel.clicked.connect(self.reject)
        ok = QPushButton("Bağlan")
        ok.setObjectName("ana")
        ok.clicked.connect(self.accept)
        row.addWidget(cancel)
        row.addWidget(ok)
        lay.addLayout(row)

    def password(self):
        return self.edit.text()


class NoteDialog(QDialog):
    """Çok satırlı yeni not penceresi (kelime ve karakter sayısını gösterir)."""

    def __init__(self):
        super().__init__(None, Qt.WindowType.WindowStaysOnTopHint)
        self.setWindowTitle("Yeni not")
        self.resize(480, 340)
        self.setStyleSheet(
            "QDialog{background:#1c1c1e;}"
            "QPlainTextEdit{background:#2c2c2e;color:#fff;border:1px solid #444;"
            "border-radius:8px;padding:6px;font-size:13px;}"
            "QLabel{color:#aaa;}"
            "QPushButton{background:#2c2c2e;color:#fff;border:1px solid #444;"
            "border-radius:8px;padding:6px 16px;}"
            "QPushButton:hover{background:#3a3a3c;}")
        lay = QVBoxLayout(self)
        self.edit = QPlainTextEdit()
        self.edit.setPlaceholderText("Notunu yaz…")
        self.edit.textChanged.connect(self.count)
        lay.addWidget(self.edit)
        self.info = QLabel("")
        lay.addWidget(self.info)
        row = QHBoxLayout()
        row.addStretch(1)
        cancel = QPushButton("İptal")
        cancel.clicked.connect(self.reject)
        ok = QPushButton("Ekle")
        ok.clicked.connect(self.accept)
        row.addWidget(cancel)
        row.addWidget(ok)
        lay.addLayout(row)
        self.count()
        self.edit.setFocus()

    def count(self):
        t = self.edit.toPlainText()
        if len(t) > NOTE_MAX:
            self.edit.blockSignals(True)
            self.edit.setPlainText(t[:NOTE_MAX])
            c = self.edit.textCursor()
            c.movePosition(c.MoveOperation.End)
            self.edit.setTextCursor(c)
            self.edit.blockSignals(False)
            t = t[:NOTE_MAX]
        self.info.setText(f"{len(t.split())} kelime · {len(t)}/{NOTE_MAX} karakter")

    def text(self):
        return self.edit.toPlainText().strip()


def play_chime():
    """Süre dolunca kısa bir melodi çalar (arka planda çalar, ada donmaz)."""
    def run():
        try:
            import winsound
            for _ in range(2):
                for freq, ms in ((880, 180), (1175, 180), (1568, 380)):
                    winsound.Beep(freq, ms)
                time.sleep(0.25)
        except Exception:
            try:
                import winsound
                winsound.MessageBeep(winsound.MB_ICONEXCLAMATION)
            except Exception:
                pass
    threading.Thread(target=run, daemon=True).start()


def wrap_text(text, fm, width):
    """Metni verilen piksel genişliğine göre satırlara böler. Sığmayan uzun kelimeler karakterden bölünür."""
    lines = []
    for para in str(text).split("\n"):
        cur = ""
        for word in para.split(" "):
            cand = word if not cur else cur + " " + word
            if fm.horizontalAdvance(cand) <= width:
                cur = cand
                continue
            if cur:
                lines.append(cur)
                cur = ""
            while fm.horizontalAdvance(word) > width and len(word) > 1:
                k = 1
                while k < len(word) - 1 and fm.horizontalAdvance(word[:k + 1]) <= width:
                    k += 1
                lines.append(word[:k])
                word = word[k:]
            cur = word
        lines.append(cur)
    return lines or [""]


def load_json(path, default):
    return T.load_json(path, default)


def save_json(path, data):
    try:
        tmp = path + ".tmp"                      # önce geçici dosya: yarım dosya okunmasın
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(data, f, ensure_ascii=False, indent=2)
        os.replace(tmp, path)
    except Exception as e:
        print("Kaydedilemedi:", path, e)


def foreground_is_fullscreen(own_hwnd=0):
    """Öndeki pencere tüm ekranı kaplıyorsa (oyun, tam ekran video) True."""
    try:
        from ctypes import wintypes
        u = ctypes.WinDLL("user32")

        class MONITORINFO(ctypes.Structure):
            _fields_ = [("cbSize", wintypes.DWORD), ("rcMonitor", wintypes.RECT),
                        ("rcWork", wintypes.RECT), ("dwFlags", wintypes.DWORD)]

        u.GetForegroundWindow.restype = wintypes.HWND
        u.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
        u.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
        u.MonitorFromWindow.argtypes = [wintypes.HWND, wintypes.DWORD]
        u.MonitorFromWindow.restype = ctypes.c_void_p
        u.GetMonitorInfoW.argtypes = [ctypes.c_void_p, ctypes.POINTER(MONITORINFO)]
        u.GetWindowLongW.argtypes = [wintypes.HWND, ctypes.c_int]

        hwnd = u.GetForegroundWindow()
        if not hwnd or hwnd == own_hwnd:
            return False
        cls = ctypes.create_unicode_buffer(128)
        u.GetClassNameW(hwnd, cls, 128)
        if cls.value in ("Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"):
            return False
        quns = ctypes.c_int(0)                 # Windows'un kendi tam ekran bilgisi (bildirimleri de susturur)
        ctypes.windll.shell32.SHQueryUserNotificationState(ctypes.byref(quns))
        if quns.value in (2, 3, 4):            # tam ekran uygulama, D3D tam ekran, sunum modu
            return True
        u.IsZoomed.argtypes = [wintypes.HWND]
        zoomed = bool(u.IsZoomed(hwnd))
        r = wintypes.RECT()
        u.GetWindowRect(hwnd, ctypes.byref(r))
        mi = MONITORINFO()
        mi.cbSize = ctypes.sizeof(MONITORINFO)
        if not u.GetMonitorInfoW(u.MonitorFromWindow(hwnd, 2), ctypes.byref(mi)):
            return False
        m = mi.rcMonitor
        if not (r.left <= m.left and r.top <= m.top and r.right >= m.right and r.bottom >= m.bottom):
            return False
        exact = (r.left, r.top, r.right, r.bottom) == (m.left, m.top, m.right, m.bottom)
        has_caption = bool(u.GetWindowLongW(hwnd, -16) & 0x00C00000)
        if zoomed:
            # Büyütülmüş pencere ekran kenarından taşar ve tam ekran değildir (Copilot gibi başlıksız
            # olanlar dahil). Büyütülmüşken tam ekrana geçen video ise ekranı birebir kaplar, başlığı yoktur.
            return exact and not has_caption
        return exact or not has_caption      # tam ekran: ya tam ekran boyutunda ya da başlık çubuğu yok
    except Exception:
        return False


class QuickWatcher(threading.Thread):
    """Hızlı ayarlar: Wi-Fi, Bluetooth, parlaklık, güç modu. Sistem çağrılarını görev çubuğu
    programı (DinamikAdaCubuk.exe --hizli) ayrı, kısa ömürlü bir süreçte yapar: bir sürücü ya da
    COM sorunu adayı çökertmesin. Sayfa açıkken birkaç saniyede bir durum okunur."""

    POWER = ("verimli", "dengeli", "performans")
    KEY = {"wifi": "wifi", "bt": "bt", "parlaklik": "brightness", "guc": "power"}

    def __init__(self):
        super().__init__(daemon=True)
        self.data = {"ok": False, "wifi": None, "bt": None, "brightness": None, "power": None}
        self.active = False
        self.wake = threading.Event()
        self._pending = {}              # komut -> değer (aynı komutun yalnızca sonuncusu gider)
        self._busy = set()              # gönderilmiş, sonucu beklenen: okuma onu geri almasın
        self._lock = threading.Lock()
        self.exe = self._find_exe()
        self.lists = {}                 # "wifi" / "bt" -> son liste
        self.list_at = {"wifi": 0.0, "bt": 0.0}
        self._fetching = set()
        self.connecting = {}            # ssid / cihaz kimliği -> "bagla" / "kes"
        self.results = {}               # ssid / cihaz kimliği -> son bağlanma sonucu

    @staticmethod
    def _find_exe():
        for p in (os.path.join(HERE, "DinamikAdaCubuk.exe"),
                  os.path.join(HERE, "gorev_rs", "target", "release", "gorev_rs.exe")):
            if os.path.exists(p):
                return p
        return None

    def send(self, cmd, value):
        """İyimser güncelleme: ekranda hemen değişsin, sistem birazdan doğrular."""
        d = dict(self.data)
        d[self.KEY[cmd]] = value
        self.data = d
        with self._lock:
            self._pending[cmd] = value
            self._busy.add(self.KEY[cmd])
        self.wake.set()

    def fetch(self, kind):
        """Wi-Fi ağlarını / Bluetooth cihazlarını arka planda getirir (self.lists[kind])."""
        if kind in self._fetching:
            return
        self._fetching.add(kind)

        def job():
            try:
                res = self._run("wifi-liste" if kind == "wifi" else "bt-liste")
                if res is not None:
                    self.lists = dict(self.lists, **{kind: res})
                    if "on" in res and kind not in self._busy and \
                            {"wifi": "wifi", "bt": "bt"}[kind] not in self._busy:
                        self.data = dict(self.data, **{kind: res["on"]})
            finally:
                self._fetching.discard(kind)
                self.list_at[kind] = time.time()
        threading.Thread(target=job, daemon=True).start()

    def connect(self, kind, key, password=None, on=True):
        """Ağa / cihaza bağlan (ya da kes). Sonuç self.results[key] içine yazılır."""
        self.connecting = dict(self.connecting, **{key: "kes" if not on else "bagla"})

        def job():
            if kind == "wifi":
                if not on:
                    res = self._run("wifi-kes")
                elif password is not None:
                    res = self._run("wifi-baglan", key, "-", stdin=password + "\n")
                else:
                    res = self._run("wifi-baglan", key)
            else:
                res = self._run("bt-baglan", key, "1" if on else "0")
            c = dict(self.connecting)
            c.pop(key, None)
            self.connecting = c
            self.results = dict(self.results, **{key: res or {"ok": False, "err": "Yanıt yok"}})
            self.list_at[kind] = 0.0                 # hemen yenile
            if kind == "bt" and res and res.get("ok"):
                time.sleep(2.5)                      # bağlantı birkaç saniyede oturur
            self.fetch(kind)
        threading.Thread(target=job, daemon=True).start()

    def _run(self, *args, stdin=None):
        import subprocess
        if not self.exe:
            return None
        try:
            r = subprocess.run([self.exe, "--hizli", *args], capture_output=True, text=True,
                               input=stdin, encoding="utf-8",
                               timeout=40, creationflags=0x08000000)
            lines = (r.stdout or "").strip().splitlines()
            return json.loads(lines[-1]) if lines else None
        except Exception as e:
            print("Hızlı ayarlar:", e)
            return None

    def _apply(self, res, keep=()):
        if not res:
            return
        d = dict(self.data)
        for k in ("wifi", "bt", "brightness", "power"):
            if k not in keep:
                d[k] = res.get(k)
        d["ok"] = True
        self.data = d

    def run(self):
        last = 0.0
        while True:
            self.wake.wait(timeout=1.0)
            self.wake.clear()
            with self._lock:
                jobs = list(self._pending.items())
                self._pending.clear()
            for cmd, val in jobs:
                arg = ("1" if val else "0") if cmd in ("wifi", "bt") else str(val)
                res = self._run(cmd, arg)
                with self._lock:
                    if cmd not in self._pending:          # bu arada yenisi gelmediyse sonuçlandı
                        self._busy.discard(self.KEY[cmd])
                    keep = set(self._busy)
                self._apply(res, keep)
                last = time.time()
            if self.active and time.time() - last > 4:
                with self._lock:
                    keep = set(self._busy)
                self._apply(self._run("durum"), keep)
                last = time.time()


class VolumeWatcher(threading.Thread):
    """Ana ses ve uygulama başına ses (pycaw). Windows COM işleri bu thread'de yapılır."""

    def __init__(self):
        super().__init__(daemon=True)
        self.data = {"ok": False, "err": "", "master": 0.0, "mute": False, "apps": []}
        self.cmds = queue.Queue()
        self.wake = threading.Event()
        self.active = False          # ses sayfası açıkken True: sık oku; kapalıyken seyrek
        self._ep = None

    def set(self, key, value=None, mute=None):
        """key: 'master' ya da uygulama adı. Ekranda hemen görünsün diye iyimser güncelleme yapar."""
        self.cmds.put((key, value, mute))
        d = dict(self.data)
        if key == "master":
            if value is not None:
                d["master"] = value
            if mute is not None:
                d["mute"] = mute
        else:
            d["apps"] = [dict(a) for a in d["apps"]]
            for a in d["apps"]:
                if a["name"] == key:
                    if value is not None:
                        a["vol"] = value
                    if mute is not None:
                        a["mute"] = mute
        self.data = d
        self.wake.set()

    @staticmethod
    def sname(s):
        try:
            proc = s.Process
            name = proc.name() if proc is not None else "Sistem"
        except Exception:
            name = "Sistem"
        return name[:-4] if name.lower().endswith(".exe") else name

    def endpoint(self, AU):
        if self._ep is None:
            self._ep = self._make_endpoint(AU)
        return self._ep

    @staticmethod
    def _make_endpoint(AU):
        dev = AU.GetSpeakers()
        ep = getattr(dev, "EndpointVolume", None)
        if ep is None:                                  # eski pycaw sürümleri
            from comtypes import CLSCTX_ALL
            from ctypes import POINTER, cast
            from pycaw.pycaw import IAudioEndpointVolume
            iface = dev.Activate(IAudioEndpointVolume._iid_, CLSCTX_ALL, None)
            ep = cast(iface, POINTER(IAudioEndpointVolume))
        return ep

    def run(self):
        try:
            import comtypes
            try:
                comtypes.CoInitialize()
            except Exception:
                pass
            from pycaw.pycaw import AudioUtilities as AU
        except Exception as e:
            self.data = {**self.data, "err": "Ses için: pip install pycaw"}
            if DEBUG:
                print("pycaw yüklenemedi:", e)
            return
        while True:
            try:
                self.apply(AU)
                self.data = self.read(AU)
            except Exception as e:
                self._ep = None                          # cihaz değişmiş olabilir: yeniden bul
                self.data = {**self.data, "ok": False, "err": "Ses cihazı okunamadı"}
                if DEBUG:
                    print("Ses hatası:", e)
            self.wake.wait(0.4 if self.active else 5.0)
            self.wake.clear()

    def apply(self, AU):
        cmds = []
        while True:
            try:
                cmds.append(self.cmds.get_nowait())
            except queue.Empty:
                break
        if not cmds:
            return
        sessions = None
        for key, value, mute in cmds:
            try:
                if key == "master":
                    ep = self.endpoint(AU)
                    if value is not None:
                        ep.SetMasterVolumeLevelScalar(float(value), None)
                    if mute is not None:
                        ep.SetMute(1 if mute else 0, None)
                else:
                    if sessions is None:
                        sessions = AU.GetAllSessions()
                    for s in sessions:
                        if self.sname(s) == key:
                            sv = s.SimpleAudioVolume
                            if value is not None:
                                sv.SetMasterVolume(float(value), None)
                            if mute is not None:
                                sv.SetMute(1 if mute else 0, None)
            except Exception as e:
                if DEBUG:
                    print("Ses komutu hatası:", e)

    def read(self, AU):
        ep = self.endpoint(AU)
        master = float(ep.GetMasterVolumeLevelScalar())
        mute = bool(ep.GetMute())
        apps = {}
        for s in AU.GetAllSessions():
            try:
                name = self.sname(s)
                sv = s.SimpleAudioVolume
                v = float(sv.GetMasterVolume())
                m = bool(sv.GetMute())
                try:
                    st = int(s.State)
                except Exception:
                    st = 1
            except Exception:
                continue
            if st == 2:                                 # süresi dolmuş oturum
                continue
            a = apps.get(name)
            if a is None:
                apps[name] = {"name": name, "vol": v, "mute": m, "active": st == 1}
            elif st == 1:
                a["active"] = True
        lst = sorted(apps.values(), key=lambda a: (not a["active"], a["name"].lower()))
        return {"ok": True, "err": "", "master": master, "mute": mute, "apps": lst[:5]}


class Island(QWidget):
    def __init__(self):
        super().__init__()
        self.media = MediaWatcher()
        self.media.start()
        self.weather = WeatherWatcher()
        self.weather.start()
        self.notifs = NotificationWatcher()
        self.notifs.start()
        self.sysw = SystemWatcher()
        self.sysw.start()

        self.setWindowFlags(Qt.WindowType.FramelessWindowHint
                            | Qt.WindowType.WindowStaysOnTopHint
                            | Qt.WindowType.Tool
                            | Qt.WindowType.WindowDoesNotAcceptFocus)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating)
        self.setWindowTitle("DinamikAda.Ada")      # görev çubuğu bu adla bulup mesaj gönderir
        self.pinned = None                          # çubuktan açıldı: dışarı tıklanana kadar açık
        self._unpin_at = (0.0, None)
        self.setFixedSize(W, H)
        self.setAcceptDrops(True)
        geo = QApplication.primaryScreen().geometry()
        self.move(geo.x() + (geo.width() - W) // 2, geo.y() + 4)
        self.init_extras()

        self.w, self.h = SMALL
        self.tw, self.th = SMALL
        self.greet = None                # açılış selamlaması başladığı an (sürerken)
        self.expanded = False
        self.art_key = None
        self.art_small = None
        self.art_big = None
        self.notif_cur = None
        self.notif_until = 0.0
        self.notif_photo = None
        self.notif_logo = None
        self._shown_notif = None
        self._media_sig = None
        self.accent_target = None
        self.acc = [0.0, 0.0, 0.0]
        self.acc_a = 0.0
        self.page = "main"            # main / sys / apps
        self.page_a = 1.0
        self._last_wheel = 0.0
        self.charging = False
        self.charge_phase = 0.0

        self.shortcuts = load_shortcuts()
        self.app_icons = {}
        self._hover_app = -1
        self._launch_i = -1            # son tıklanan kısayol (kısa süre soluk görünür)
        self._launch_until = 0.0
        self._icon_provider = QFileIconProvider()

        self.bg_pm = None
        self.load_bg()

        self._blur_ok = False
        self._rgn_key = None
        self.f_time_s = mk_font(10.5, True)
        self.f_title = mk_font(13.5, True, T.display_family())
        self.f_small_title = mk_font(10, True)
        self.f_artist = mk_font(10.5)
        self.f_clock = mk_font(24, True, T.display_family())
        self.f_weather = mk_font(10)
        self.f_weather_b = mk_font(10.5, True)
        self.f_tiny = mk_font(8.5)
        self.f_time = mk_font(8.5)
        self.f_n_app = mk_font(8.5)
        self.f_n_title = mk_font(10, True)
        self.f_n_body = mk_font(9)
        self.f_letter = mk_font(13, True)
        self.f_sys_label = mk_font(8.5)
        self.f_sys_val = mk_font(10.5, True)
        self.f_charge = mk_font(10.5, True)

        self.anim = QVariantAnimation(self)
        self.anim.setDuration(int(DURATION * 1000))
        self.anim.setEasingCurve(QEasingCurve.Type.OutCubic)
        self.anim.valueChanged.connect(self.on_anim)

        self.page_anim = QVariantAnimation(self)
        self.page_anim.setDuration(180)
        self.page_anim.setStartValue(0.0)
        self.page_anim.setEndValue(1.0)
        self.page_anim.valueChanged.connect(self.on_page_anim)

        self.charge_anim = QVariantAnimation(self)
        self.charge_anim.setDuration(3000)
        self.charge_anim.setStartValue(0.0)
        self.charge_anim.setEndValue(1.0)
        self.charge_anim.setEasingCurve(QEasingCurve.Type.InOutSine)
        self.charge_anim.valueChanged.connect(self.on_charge_anim)
        self.charge_anim.finished.connect(self.end_charging)

        self.poll_timer = QTimer(self)
        self.poll_timer.timeout.connect(self.poll)
        self.poll_timer.start(30)
        self.clock_timer = QTimer(self)
        self.clock_timer.timeout.connect(self.update)
        self.clock_timer.start(1000)

    # --- arka plan resmi ---
    def load_bg(self):
        """Eski arka plan resmi özelliği kaldırıldı: ada artık buzlu cam."""
        self.bg_pm = None

    # --- buzlu cam: Windows bulanıklığı ve pencere bölgesi ---

    # --- yardımcılar ---
    def small_size(self):
        return SMALL_MUSIC if self.media.info["title"] else SMALL

    def page_size(self):
        w, h = SYS if self.page in ("sys", "apps", "pomo", "clip", "vol", "quick", "notif") else BIG
        if self.page == "notif":
            h = self.notif_page_h()
        if self.page == "quick" and self.quick_sub:
            h = self.quick_sub_h()
        if self.page == "pomo":                      # notlar uzadıkça ada uzar
            w, h = POMO_W, self.pomo_content_h()
        return (w, h + TAB_H)

    def weather_short(self):
        d = self.weather.data
        return f"{fmt_temp(d['temp'])}°" if d else ""

    def build_art(self):
        info = self.media.info
        key = (info["title"], info["artist"], len(info["art"]) if info["art"] else 0,
               info["art_generic"])
        if key == self.art_key:
            return
        self.art_key = key
        self.art_small = None
        self.art_big = None
        self.accent_target = None
        if info["art"]:
            img = QImage.fromData(info["art"])
            if not img.isNull():
                if ACCENT and not info["art_generic"]:
                    self.accent_target = dominant_color(img)
                dpr = self.devicePixelRatioF()
                self.art_small = masked_pixmap(img, ART_S, dpr, 6)
                self.art_big = masked_pixmap(img, ART_B, dpr, 12)
        self.update()

    def content_x(self):
        x1 = (W - self.w) / 2
        return x1 + 14 + ART_B + 14 if self.art_big else x1 + 34

    def notif_status_text(self):
        return {
            "denied": "Bildirim erişimi yok (Ayarlar > Gizlilik > Bildirimler)",
            "error": "Bildirim okuma hatası",
            "missing": "Bildirim paketleri kurulu değil",
        }.get(self.notifs.status, "")

    def show_notification(self, n, now):
        self.notif_cur = n
        self.notif_until = now + NOTIF_SECONDS
        dpr = self.devicePixelRatioF()
        self.notif_photo = None
        self.notif_logo = None
        if n.get("photo"):
            img = QImage.fromData(n["photo"])
            if not img.isNull():
                self.notif_photo = masked_pixmap(img, NOTIF_ICON, dpr, None)
        if n.get("logo"):
            img = QImage.fromData(n["logo"])
            if not img.isNull():
                self.notif_logo = (logo_tile(img, 20, dpr, 0.86) if self.notif_photo
                                   else logo_tile(img, NOTIF_ICON, dpr, 0.86))
        self.update()

    # --- uygulama kısayolları ---
    def get_icon(self, path):
        pm = self.app_icons.get(path)
        if pm is None:
            dpr = self.devicePixelRatioF()
            icon = icon_for(self._icon_provider, path)
            px = max(1, int(round(APP_ICON * dpr)))
            # program ikonları büyük boyutlarda da gelir: iki kat isteyip tam kutuya küçült
            pm = icon.pixmap(QSize(px * 2, px * 2)).scaled(
                px, px, Qt.AspectRatioMode.KeepAspectRatio,
                Qt.TransformationMode.SmoothTransformation)
            pm.setDevicePixelRatio(dpr)
            self.app_icons[path] = pm
        return pm

    def app_rect(self, i):
        x1 = (W - self.w) / 2
        left = x1 + (self.w - (6 * APP_PITCH - 14)) / 2
        col, row = i % 6, i // 6
        return QRectF(left + col * APP_PITCH, 16 + row * APP_PITCH, APP_ICON, APP_ICON)

    def app_at(self, pt):
        if self.page != "apps" or self.h <= 60:
            return -1
        for i in range(min(len(self.shortcuts) + 1, MAX_APPS)):   # son kutu: artı
            if self.app_rect(i).adjusted(-4, -4, 4, 4).contains(QPointF(pt.x(), pt.y() - TAB_H)):
                return i
        return -1

    def add_shortcut(self, path):
        path = os.path.normpath(path)
        if not os.path.exists(path) or len(self.shortcuts) >= MAX_APPS:
            return
        if any(s["path"].lower() == path.lower() for s in self.shortcuts):
            return
        name = os.path.splitext(os.path.basename(path))[0]
        self.shortcuts.append({"name": name, "path": path})
        save_shortcuts(self.shortcuts)
        self.update()

    def remove_shortcut(self, i):
        if 0 <= i < len(self.shortcuts):
            self.app_icons.pop(self.shortcuts[i]["path"], None)
            del self.shortcuts[i]
            save_shortcuts(self.shortcuts)
            self.update()

    def pick_shortcut(self):
        dlg = AppPicker(self._icon_provider, [x["path"] for x in self.shortcuts])
        if dlg.exec() == QDialog.DialogCode.Accepted:
            for path in dlg.chosen:
                self.add_shortcut(path)
            self.set_page("apps")

    def launch_app(self, i):
        """Uygulamayı arka planda başlatır (ada donmaz) ve ikonu kısa süre soluklaştırır."""
        path = self.shortcuts[i]["path"]

        def run():
            try:
                if path.lower().endswith(".exe"):      # kabuğu beklemeden doğrudan başlat
                    subprocess.Popen([path], cwd=os.path.dirname(path) or None)
                else:
                    os.startfile(path)
            except Exception:
                try:
                    os.startfile(path)
                except Exception as e:
                    print("Uygulama açılamadı:", e)

        threading.Thread(target=run, daemon=True).start()
        self._launch_i = i
        self._launch_until = time.perf_counter() + 0.7
        self.update()

    # --- sürükle-bırak ---
    def dragEnterEvent(self, e):
        if e.mimeData().hasUrls():
            e.acceptProposedAction()
            self.set_page("apps")

    def dropEvent(self, e):
        for url in e.mimeData().urls():
            f = url.toLocalFile()
            if f:
                self.add_shortcut(f)
        e.acceptProposedAction()

    # --- ikonlu hava satırı ---
    def wx_line(self, p, x, cy, wd, before, after, font, color, isize, anchor="c"):
        if not wd:
            if before:
                self.text(p, x, cy, before, font, color, anchor)
            return
        fm = QFontMetrics(font)
        gap = 6
        wb = fm.horizontalAdvance(before) if before else 0
        wa = fm.horizontalAdvance(after) if after else 0
        total = wb + (gap if before else 0) + isize + (gap if after else 0) + wa
        pos = x - total / 2 if anchor == "c" else x - total if anchor == "e" else x
        if before:
            self.text(p, pos, cy, before, font, color, "w")
            pos += wb + gap
        hour = datetime.now().hour
        draw_wx(p, wd["kind"], pos + isize / 2, cy, isize, hour >= 18 or hour < 7)
        pos += isize
        if after:
            self.text(p, pos + gap, cy, after, font, color, "w")

    # --- metin çizimi ---
    def text(self, p, x, y, s, font, color, anchor="w", maxw=None):
        p.setFont(font)
        p.setPen(QColor(color))
        if maxw is not None:
            s = QFontMetrics(font).elidedText(s, Qt.TextElideMode.ElideRight, int(max(10, maxw)))
        opt = QTextOption()
        opt.setWrapMode(QTextOption.WrapMode.NoWrap)
        if anchor == "w":
            rect = QRectF(x, y - 20, 600, 40)
            opt.setAlignment(Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignVCenter)
        elif anchor == "e":
            rect = QRectF(x - 600, y - 20, 600, 40)
            opt.setAlignment(Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter)
        else:
            rect = QRectF(x - 300, y - 20, 600, 40)
            opt.setAlignment(Qt.AlignmentFlag.AlignHCenter | Qt.AlignmentFlag.AlignVCenter)
        p.drawText(rect, s, opt)

    def draw_controls(self, p, cy, x2, playing, can_prev=True, can_next=True):
        """Sağda: geri sar, oynat/duraklat (büyük), ileri sar."""
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor("white"))
        base = p.opacity()

        def tri(cx, cy, s, left):
            d = -1 if left else 1
            p.drawPolygon(QPolygonF([QPointF(cx - d * s * 0.5, cy - s * 0.62),
                                     QPointF(cx - d * s * 0.5, cy + s * 0.62),
                                     QPointF(cx + d * s * 0.55, cy)]))

        for cx, left, ok in ((x2 - 124, True, can_prev), (x2 - 30, False, can_next)):
            p.setOpacity(base * (0.62 if ok else 0.22))
            s = 9.0
            tri(cx - (4.6 if left else -4.6), cy, s, left)
            tri(cx + (4.6 if left else -4.6), cy, s, left)
        p.setOpacity(base)
        cx = x2 - 77
        if playing:
            p.drawRoundedRect(QRectF(cx - 8, cy - 11, 5.5, 22), 1.6, 1.6)
            p.drawRoundedRect(QRectF(cx + 2.5, cy - 11, 5.5, 22), 1.6, 1.6)
        else:
            p.drawPolygon(QPolygonF([QPointF(cx - 7, cy - 11), QPointF(cx - 7, cy + 11),
                                     QPointF(cx + 10, cy)]))

    # --- çizim ---
    def island_rect(self):
        x1 = (W - self.w) / 2
        return QRect(int(x1) - 2, 0, int(self.w) + 5, int(self.h) + 3)

    def update(self, *args):
        """Bağımsız çağrıda tüm pencereyi değil, yalnızca adanın şimdiki ve önceki alanını yeniden çiz."""
        if args:
            return super().update(*args)
        r = self.island_rect()
        prev = getattr(self, "_last_rect", None)
        self._last_rect = r
        super().update(r.united(prev) if prev is not None else r)

    def paintEvent(self, ev):
        p = QPainter(self)
        p.setClipRect(ev.rect())
        p.setCompositionMode(QPainter.CompositionMode.CompositionMode_Source)
        p.fillRect(ev.rect(), Qt.GlobalColor.transparent)
        p.setCompositionMode(QPainter.CompositionMode.CompositionMode_SourceOver)
        p.setRenderHints(AA)
        self.draw_island(p)
        p.end()

    def showEvent(self, e):
        super().showEvent(e)
        QTimer.singleShot(0, self.apply_glass)
        if not hasattr(self, "_greet_done"):
            self._greet_done = True
            QTimer.singleShot(450, self.start_greet)
        if not hasattr(self, "_snap_timer"):
            self._snap_key = None
            self._snap_timer = QTimer(self)
            self._snap_timer.timeout.connect(self.save_boot_snapshot)
            self._snap_timer.start(30000)
            QTimer.singleShot(5000, self.save_boot_snapshot)

    def sync_start_logo(self, d):
        """Seçilen Başlat logosunu görev çubuğunun piksel boyutunda yazar (Rust çubuk okur)."""
        try:
            import ada_logolar as L
            name = d.get("start_logo", L.DEFAULT)
            dpr = QApplication.primaryScreen().devicePixelRatio()
            folder = os.path.join(T.app_dir(), "simge_onbellek")
            key = (name, dpr)
            if key == getattr(self, "_logo_key", None) and os.path.exists(os.path.join(folder, "baslat_rs.bin")):
                return
            L.write_for_bar(folder, name, dpr)
            self._logo_key = key
        except Exception as e:
            print("Başlat logosu yazılamadı:", e)

    # --- açılış selamlaması ---
    def start_greet(self):
        """Açılışta ada genişler, içinde el yazısıyla "merhaba" yazılır, sonra normal haline döner."""
        d = load_json(PREFS_PATH, {})
        if isinstance(d, dict) and not d.get("greet_on", True):
            return
        if self.expanded or self.notif_cur or self.charging or not self.isVisible():
            return
        ok = ctypes.c_int(1)                    # Windows'ta animasyonlar kapalıysa yazılış yerine solma
        ctypes.windll.user32.SystemParametersInfoW(0x1042, 0, ctypes.byref(ok), 0)
        self.greet_reduced = not ok.value
        self.greet = time.monotonic()
        self.set_target(GREET, G_GROW * 1000, QEasingCurve.Type.OutExpo)
        self._greet_timer = QTimer(self)
        self._greet_timer.timeout.connect(self.greet_tick)
        self._greet_timer.start(15)

    def greet_tick(self):
        if self.greet is None:
            return
        if time.monotonic() - self.greet >= G_WRITE0 + G_WRITE + G_HOLD + G_FADE:
            self.end_greet()
        else:
            self.update()

    def end_greet(self, fast=False):
        if self.greet is None:
            return
        self.greet = None
        self._greet_timer.stop()
        if not fast:
            self.set_target(self.small_size(), G_SHRINK * 1000, QEasingCurve.Type.InOutCubic)
        self.update()

    def draw_greet(self, p, path, h):
        import ada_merhaba
        t = time.monotonic() - self.greet
        if self.greet_reduced:
            prog = 1.0
            alpha = clamp01((t - G_WRITE0) / 0.3)
        else:
            x = clamp01((t - G_WRITE0) / G_WRITE)
            prog = 0.5 - math.cos(math.pi * x) / 2     # kalem yavaş başlar, yavaş biter
            alpha = 1.0
        fade0 = G_WRITE0 + G_WRITE + G_HOLD
        if t > fade0:
            f = clamp01((t - fade0) / G_FADE)
            alpha *= 1 - f * f
        lift = 3.0 * clamp01((t - fade0) / G_FADE) if t > fade0 else 0.0
        p.save()
        p.setClipPath(path)
        # yazı ince: arkadaki pencereler okunmasın diye selamlama boyunca cam biraz koyulaşır
        dim = clamp01(t / G_GROW) * (1 - clamp01((t - fade0) / G_FADE) if t > fade0 else 1)
        p.fillPath(path, QColor(8, 11, 18, int(120 * dim)))
        if ada_merhaba.available():               # el yazısı görüntüsü ("hoşgeldin")
            ada_merhaba.draw_image(p, W / 2, h / 2 - lift, min(78.0, h * 0.8), prog, alpha)
        else:                                      # görüntü yoksa çizilen "merhaba"
            ada_merhaba.draw(p, W / 2 + 2, h / 2 - 2 - lift, min(50.0, h * 0.64), prog, alpha)
        p.restore()

    def save_boot_snapshot(self):
        """Kapalı adanın yazısız görüntüsünü kaydeder. Bilgisayar açılırken Rust görev çubuğu bunu
        hemen gösterir; Python ve Qt yüklenince gerçek ada tam üstüne gelir."""
        try:
            if (self.expanded or self.notif_cur or self.charging or not self.isVisible()
                    or abs(self.h - SMALL[1]) > 0.5 or abs(self.w - self.tw) > 0.5):
                return
            dpr = self.devicePixelRatioF()
            m = 4                                        # kenar çizgisi için pay
            x1 = (W - self.w) / 2
            key = (self.x(), self.y(), round(self.w), round(self.h), ISLAND_SHAPE, GLASS_TINT, MAX_RAD, dpr)
            if key == self._snap_key:
                return
            iw, ih = int(round((self.w + 2 * m) * dpr)), int(round((self.h + 2 * m) * dpr))
            img = QImage(iw, ih, QImage.Format.Format_ARGB32_Premultiplied)
            img.fill(Qt.GlobalColor.transparent)
            img.setDevicePixelRatio(dpr)
            p = QPainter(img)
            p.setRenderHints(AA)
            p.translate(m - x1, m)
            self._snap_blank = True
            try:
                self.draw_island(p)
            finally:
                self._snap_blank = False
                p.end()
            self._rgn_key = None
            u = ctypes.windll.user32
            sw, sh = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
            px = int(round((self.x() + x1 - m) * dpr))
            py = int(round((self.y() - m) * dpr))
            ptr = img.constBits()
            ptr.setsize(img.sizeInBytes())
            data = bytes(ptr)
            if len(data) != iw * ih * 4:
                return
            import struct
            folder = os.path.join(T.app_dir(), "simge_onbellek")
            os.makedirs(folder, exist_ok=True)
            path = os.path.join(folder, "ada_rs.bin")
            with open(path + ".tmp", "wb") as f:
                f.write(struct.pack("<6i", px, py, iw, ih, sw, sh))
                f.write(data)
            os.replace(path + ".tmp", path)
            self._snap_key = key
        except Exception as e:
            print("Açılış görüntüsü kaydedilemedi:", e)

    def apply_glass(self):
        """Cam Qt'nin yarı saydamlığıyla çizilir. Windows akrilik bulanıklığı bu tür (katmanlı)
        pencerede tüm pencereyi siyaha boyadığı için kullanılmaz; eski bir sürümden kalmışsa kapatılır."""
        hwnd = int(self.winId())
        T.set_blur_behind(hwnd, False)
        T.clear_region(hwnd)
        self._blur_ok = False
        self._rgn_key = None
        self.update()

    def sync_region(self, x1, w, h, rad):
        if not self._blur_ok:
            return
        key = (int(round(x1)), int(round(w)), int(round(h)), ISLAND_SHAPE)
        if key == self._rgn_key:
            return
        self._rgn_key = key
        T.set_round_region(int(self.winId()), x1, 0, w, h, rad,
                           notch=(ISLAND_SHAPE == "notch"), dpr=self.devicePixelRatioF())

    def accent_ink(self):
        """Sanatçı adı ve ilerleme çizgisinin rengi: albüm rengi varsa ondan, yoksa buz mavisi."""
        if self.acc_a > 0.3:
            return T.lighten_for_text(QColor(int(self.acc[0]), int(self.acc[1]), int(self.acc[2])))
        return QColor(T.ICE)

    def wave_geom(self):
        """Müzik sayfasındaki ilerleme çizgisinin (içerik koordinatında) başı, sonu ve yüksekliği."""
        x1 = (W - self.w) / 2
        return x1 + 20, x1 + self.w - 20, 106.0

    def draw_wave(self, p, frac, col, playing):
        xa, xb, cy = self.wave_geom()
        xp = xa + (xb - xa) * clamp01(frac)
        p.setBrush(Qt.BrushStyle.NoBrush)
        rest = QPen(QColor(255, 255, 255, 60), 2.0)
        rest.setCapStyle(Qt.PenCapStyle.RoundCap)
        p.setPen(rest)
        if xb - xp > 4:
            p.drawLine(QPointF(xp + 4, cy), QPointF(xb, cy))
        if xp - xa > 1:
            amp = 3.0 if playing else 1.0
            ph = time.perf_counter() * 5.0 if playing else 0.0
            wl = 14.0
            path = QPainterPath()
            x = xa
            path.moveTo(x, cy + amp * math.sin(ph))
            while x < xp:
                x = min(xp, x + 1.5)
                fade = clamp01((xp - x) / 10.0)                 # kola yaklaşırken düzleşir
                path.lineTo(x, cy + amp * fade * math.sin((x - xa) / wl * 2 * math.pi - ph))
            pen = QPen(col, 2.4)
            pen.setCapStyle(Qt.PenCapStyle.RoundCap)
            pen.setJoinStyle(Qt.PenJoinStyle.RoundJoin)
            p.setPen(pen)
            p.drawPath(path)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor("white"))
        p.drawRoundedRect(QRectF(xp - 1.5, cy - 7, 3, 14), 1.5, 1.5)

    @staticmethod
    def fmt_time(s):
        s = int(max(0, s))
        h, rem = divmod(s, 3600)
        m, sec = divmod(rem, 60)
        return f"{h}:{m:02d}:{sec:02d}" if h else f"{m}:{sec:02d}"

    def draw_music(self, p, x1, x2, h, info, wd, ws):
        ax, ay = x1 + 20, 8
        if self.art_big:
            p.drawPixmap(QPointF(ax, ay), self.art_big)
        else:
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(255, 255, 255, 26))
            p.drawRoundedRect(QRectF(ax, ay, ART_B, ART_B), 14, 14)
            T.draw_icon(p, "music", ax + ART_B / 2, ay + ART_B / 2, 26, T.INK_2, 1.8)
        # kapağın köşesinde küçük müzik rozeti
        b = 22
        br = QRectF(ax + ART_B - b + 4, ay + ART_B - b + 4, b, b)
        p.setPen(QPen(QColor(10, 16, 24, 150), 1.5))
        p.setBrush(QColor(T.ICE_DEEP))
        p.drawRoundedRect(br, 6.5, 6.5)
        T.draw_icon(p, "music", br.center().x(), br.center().y(), 12, QColor("white"), 1.5)

        tx = ax + ART_B + 18
        tmax = x2 - 150 - tx
        ink = self.accent_ink()
        self.text(p, tx, 30, info["title"], self.f_title, "#ffffff", "w", tmax)
        self.text(p, tx, 54, info["artist"], self.f_artist, ink, "w", tmax)
        self.draw_controls(p, 42, x2, info["playing"], info["can_prev"], info["can_next"])

        dur = info.get("dur") or 0.0
        if dur > 0:
            pos = self.media.live_pos()
            self.draw_wave(p, pos / dur, ink, info["playing"])
            xa, xb, cy = self.wave_geom()
            self.text(p, xa, cy + 17, self.fmt_time(pos), self.f_time, T.INK_2, "w")
            self.text(p, xb, cy + 17, "-" + self.fmt_time(dur - pos), self.f_time, T.INK_2, "e")
        elif wd:
            self.wx_line(p, x2 - 22, 110, wd, "", ws, self.f_weather_b, T.INK, 20, "e")

    def draw_eq(self, p, cx, cy, playing):
        """Küçük haldeki çalma göstergesi: üç ince çubuk (duraklatınca kısa ve soluk)."""
        p.setPen(Qt.PenStyle.NoPen)
        col = self.accent_ink() if playing else T.INK_3
        p.setBrush(col)
        t = time.time()
        for i in range(3):
            if playing:
                hh = 5 + 7 * (0.5 + 0.5 * math.sin(t * 2.2 + i * 1.9))
            else:
                hh = 4
            p.drawRoundedRect(QRectF(cx - 6 + i * 5, cy - hh / 2, 3, hh), 1.5, 1.5)

    def draw_battery(self, p, x, cy, pct):
        p.setPen(QPen(QColor(255, 255, 255, 220), 1.4))
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.drawRoundedRect(QRectF(x, cy - 5.5, 16, 11), 3, 3)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(255, 255, 255, 220))
        p.drawRoundedRect(QRectF(x + 16.8, cy - 2.2, 1.8, 4.4), 0.9, 0.9)
        p.setBrush(T.OK)
        fw = 12 * clamp01((pct or 50) / 100)
        p.drawRoundedRect(QRectF(x + 2, cy - 3.5, fw, 7), 1.6, 1.6)

    # --- sekme çubuğu: soldan sıralı ikonlar, sağda ayarlar ---

    def gear_center(self):
        return QPointF((W + self.w) / 2 - 28, 22)

    def draw_island(self, p):
        info = self.media.info
        w, h = self.w, self.h
        x1 = (W - w) / 2
        x2 = x1 + w
        rad = min(h / 2, MAX_RAD)
        rect = QRectF(x1, 0, w, h)
        path = QPainterPath()
        self.build_shape(path, rect, rad)
        self.sync_region(x1, w, h, rad)

        T.paint_glass(p, path, rect, GLASS_TINT, self._blur_ok)
        if getattr(self, "_snap_blank", False):     # açılış görüntüsü: yalnızca cam ve kenar
            self.draw_border(p, path)
            return
        if self.greet is not None:
            self.draw_greet(p, path, h)
            self.draw_border(p, path)
            return

        # albüm kapağından gelen renk: kapak tarafından (sol) sağa doğru solar, camın içine karışır
        if self.acc_a > 0.02 and not self.notif_cur and info["title"]:
            c = QColor(int(self.acc[0]), int(self.acc[1]), int(self.acc[2]))
            g = QLinearGradient(x1, 0, x2, 0)
            c1, c2 = QColor(c), QColor(c)
            c1.setAlphaF(clamp01(ACCENT_STRENGTH * 0.62 * self.acc_a))
            c2.setAlphaF(clamp01(ACCENT_STRENGTH * 0.12 * self.acc_a))
            g.setColorAt(0, c1)
            g.setColorAt(1, c2)
            p.fillPath(path, QBrush(g))

        charging_on = self.charging and not self.notif_cur
        p.setClipPath(path)
        if charging_on:
            self.draw_charging_fx(p, x1, x2, w, h, rad)

        now = datetime.now().strftime("%H:%M")
        ws = self.weather_short()
        wd = self.weather.data

        # --- bildirim ---
        if self.notif_cur:
            a = clamp01((h - 40) / 20)
            if a > 0:
                p.setOpacity(a)
                self.draw_notification(p, x1, x2, h)
                p.setOpacity(1)
            self.draw_border(p, path)
            return

        if charging_on:
            bat = self.sysw.data.get("battery")
            txt = "Şarj oluyor" + (f"  %{bat}" if bat is not None else "")
            fm = QFontMetrics(self.f_charge)
            tw = fm.horizontalAdvance(txt) + 24
            bx = W / 2 - tw / 2
            self.draw_battery(p, bx, h / 2, bat)
            self.text(p, bx + 24, h / 2, txt, self.f_charge, "#ffffff", "w")
            self.draw_border(p, path)
            return

        small_a = clamp01((60 - h) / 10)
        big_a = clamp01((h - 56) / 10) if self.expanded else 0.0   # küçülürken sayfa belirmesin

        # --- küçük hal ---
        if small_a > 0:
            p.setOpacity(small_a)
            if info["title"]:
                color = QColor(255, 255, 255) if info["playing"] else T.INK_2
                if self.art_small:
                    p.drawPixmap(QPointF(x1 + 6, (h - ART_S) / 2), self.art_small)
                    tx = x1 + 6 + ART_S + 10
                else:
                    tx = x1 + 16
                self.text(p, tx, h / 2, info["title"], self.f_small_title, color,
                          "w", x2 - tx - 44)
                self.draw_eq(p, x2 - 24, h / 2, info["playing"])
            else:
                if self.pomo_running:
                    rm = int(math.ceil(self.pomo_remaining()))
                    col = QColor("#ff9b85") if self.pomo_mode == "focus" else T.OK
                    txt = f"{rm // 60:02d}:{rm % 60:02d}"
                    tw = QFontMetrics(self.f_time_s).horizontalAdvance(txt)
                    T.draw_icon(p, "pomo", W / 2 - tw / 2 - 6, h / 2, 13, col, 1.5)
                    self.text(p, W / 2 - tw / 2 + 6, h / 2, txt, self.f_time_s, col, "w")
                else:
                    self.wx_line(p, W / 2, h / 2, wd, now, ws, self.f_time_s, "#ffffff", 20, "c")
            p.setOpacity(1)

        # --- büyük hal ---
        if big_a > 0:
            p.setOpacity(big_a)
            self.draw_tabs(p)
            p.setOpacity(big_a * self.page_a)
            p.save()
            p.translate(0, TAB_H)          # içerik sekme çubuğunun altında başlar
            h = self.content_h()
            if self.page == "sys":
                self.draw_sys(p, x1, x2, h)
            elif self.page == "apps":
                self.draw_apps(p, x1, x2, h)
            elif self.page == "pomo":
                self.draw_pomo(p, x1, x2, h)
            elif self.page == "clip":
                self.draw_clip(p, x1, x2, h)
            elif self.page == "vol":
                self.draw_vol(p, x1, x2, h)
            elif self.page == "notif":
                self.draw_notif_page(p, x1, x2, h)
            elif self.page == "quick" and self.quick_sub:
                self.draw_quick_sub(p, x1, x2, h)
            elif self.page == "quick":
                self.draw_quick(p, x1, x2, h)
            elif info["title"]:
                self.draw_music(p, x1, x2, h, info, wd, ws)
            else:
                self.text(p, W / 2, 34, now, self.f_clock, "#ffffff", "c")
                if wd:
                    self.wx_line(p, W / 2, 72, wd, "",
                                 f"{fmt_temp(wd['temp'])}°C · {wd['desc']}",
                                 self.f_weather, T.INK, 24, "c")
                else:
                    self.text(p, W / 2, 72, "Hava durumu yükleniyor…", self.f_artist, T.INK_2, "c")
                st = self.notif_status_text()
                if st:
                    self.text(p, W / 2, 102, st, self.f_tiny, T.BAD, "c")
                elif wd and wd.get("place"):
                    self.text(p, W / 2, 102, wd["place"], self.f_tiny, T.INK_2, "c")
            p.restore()
            p.setOpacity(1)

        self.draw_border(p, path)

    # --- sekme çubuğu ---
    def content_h(self):
        """Sekme çubuğunun altında kalan içerik alanının yüksekliği."""
        return max(self.h - TAB_H, 40)

    def tab_geom(self):
        x1 = (W - self.w) / 2
        return x1 + 28, 0, 34

    def tab_center(self, i):
        left, _, pitch = self.tab_geom()
        return QPointF(left + pitch * i, 22)

    def draw_tabs(self, p):
        for i, name in enumerate(PAGES):
            c = self.tab_center(i)
            sel = (name == self.page)
            if sel:
                p.setPen(Qt.PenStyle.NoPen)
                p.setBrush(QColor(255, 255, 255, 34))
                p.drawRoundedRect(QRectF(c.x() - 14, c.y() - 12, 28, 24), 8, 8)
            self.draw_tab_icon(p, "music" if (name == "main" and self.media.info["title"]) else name,
                               c, sel)
        T.draw_icon(p, "gear", self.gear_center().x(), self.gear_center().y(), 15, T.INK_3, 1.5)

    def draw_tab_icon(self, p, name, c, sel):
        T.draw_icon(p, name, c.x(), c.y(), 15, T.INK if sel else T.INK_3, 1.55)

    # --- ek özellikler: sürükleme, otomatik gizleme, pomodoro, notlar, pano ---
    def init_extras(self):
        self._press = None
        self._dragging = False
        self.autohide = True
        self._slider = None
        self._slider_last = -1.0
        self.vol = VolumeWatcher()
        self.vol.start()
        self.quick = QuickWatcher()
        self.quick.start()
        self.notif_scroll = 0
        self._notif_logos = {}
        self.quick_sub = None           # None / "wifi" / "bt": hızlı ayarlarda açılan liste
        self.quick_scroll = 0
        self._quick_dialog = None
        self.pomo_mode = "focus"                 # focus / break
        self.pomo_len = {"focus": 25 * 60, "break": 5 * 60}
        self.pomo_left = float(self.pomo_len["focus"])
        self.pomo_running = False
        self.pomo_end = 0.0
        self.notes = load_json(NOTES_PATH, [])
        if not isinstance(self.notes, list):
            self.notes = []
        self.clips = []
        self._hover_row = -1
        self._nl_key = None
        self._nl_lines = []
        self.notes_scroll = 0.0
        self.pomo_sound = True
        self._flash = (-1, 0.0)
        self._skip_clip = False
        self.f_pomo = mk_font(24, True)
        self.load_prefs()
        cb = QApplication.clipboard()
        cb.dataChanged.connect(self.on_clipboard)
        self.add_clip(cb.text())
        self.fs_timer = QTimer(self)
        self.fs_timer.timeout.connect(self.check_fullscreen)
        self.fs_timer.start(1000)
        self._prefs_mtime = file_mtime(PREFS_PATH)
        self._notes_mtime = file_mtime(NOTES_PATH)
        self.apply_settings(live=False)
        self.cfg_timer = QTimer(self)
        self.cfg_timer.timeout.connect(self.check_config)
        self.cfg_timer.start(1000)

    # tercihler ve konum
    def load_prefs(self):
        d = load_json(PREFS_PATH, {})
        self.autohide = bool(d.get("autohide", True))
        if "x" in d and "y" in d:
            try:
                self.move_clamped(int(d["x"]), int(d["y"]))
            except Exception:
                pass

    def save_prefs(self, pos=True):
        # yalnızca kendi anahtarları: ayarlar uygulamasının yazdıkları korunur, okunamazsa yazılmaz
        kw = {"autohide": self.autohide, "reset_pos": None}
        kw.update({"x": self.x(), "y": self.y()} if pos else {"x": None, "y": None})
        T.update_json(PREFS_PATH, **kw)
        self._prefs_mtime = file_mtime(PREFS_PATH)

    def reset_position(self):
        geo = QApplication.primaryScreen().geometry()
        self.move(geo.x() + (geo.width() - W) // 2, geo.y() + 4)
        self.save_prefs(pos=False)

    def move_clamped(self, x, y):
        """Adanın ekran dışına kaçmasını engeller."""
        r = None
        for s in QApplication.screens():
            g = s.geometry()
            r = g if r is None else r.united(g)
        if r is None:
            self.move(x, y)
            return
        cx = min(max(x + W // 2, r.left() + 60), r.right() - 60)
        y = min(max(y, r.top()), r.bottom() - 60)
        self.move(cx - W // 2, y)

    def check_fullscreen(self):
        if not self.autohide:
            return
        fs = foreground_is_fullscreen(int(self.winId()))
        if fs and self.isVisible():
            self.hide()
        elif not fs and not self.isVisible():
            self.show()

    # pomodoro
    def pomo_remaining(self):
        if self.pomo_running:
            return max(0.0, self.pomo_end - time.time())
        return self.pomo_left

    def pomo_toggle(self):
        if self.pomo_running:
            self.pomo_left = self.pomo_remaining()
            self.pomo_running = False
        else:
            if self.pomo_left <= 0:
                self.pomo_left = float(self.pomo_len[self.pomo_mode])
            self.pomo_end = time.time() + self.pomo_left
            self.pomo_running = True
        self.update()

    def pomo_reset(self):
        self.pomo_running = False
        self.pomo_left = float(self.pomo_len[self.pomo_mode])
        self.update()

    def pomo_switch(self):
        self.pomo_mode = "break" if self.pomo_mode == "focus" else "focus"
        self.pomo_reset()

    def extras_tick(self):
        """poll() içinden sık çağrılır: pomodoro bitişi ve kısa süreli vurgular."""
        if self.pomo_running and time.time() >= self.pomo_end:
            done = self.pomo_mode
            self.pomo_running = False
            self.pomo_mode = "break" if done == "focus" else "focus"
            self.pomo_left = float(self.pomo_len[self.pomo_mode])
            if self.pomo_sound:
                play_chime()
            self.notifs.queue.put({
                "app": "Pomodoro", "title": "Süre doldu",
                "body": "Mola zamanı!" if done == "focus" else "Odaklanma zamanı!",
                "logo": None, "photo": None})
        if self._flash[0] >= 0 and time.perf_counter() > self._flash[1]:
            self._flash = (-1, 0.0)
            self.update()

    def note_geom(self):
        """Notları sarar. Dönüş: ([(indeks, sanal_y, yükseklik, satırlar)], toplam yükseklik, görünen alan yüksekliği)."""
        key = tuple(str(n.get("text", "")) for n in self.notes)
        if self._nl_key != key:                      # metin değişmedikçe yeniden hesaplama
            fm = QFontMetrics(self.f_n_body)
            wrap_w = POMO_W - 242                    # sabit son genişliğe göre sar, kaydırma çubuğuna yer bırak
            self._nl_lines = [wrap_text(t, fm, wrap_w) for t in key]
            self._nl_key = key
        LH = 13
        pos = []
        y = 0.0
        for i, lines in enumerate(self._nl_lines):
            hh = len(lines) * LH + 6
            pos.append((i, y, hh, lines))
            y += hh + 2
        area_h = min(y, float(NOTE_AREA_MAX))
        self.notes_scroll = min(max(self.notes_scroll, 0.0), max(0.0, y - area_h))
        return pos, y, area_h

    def note_area(self):
        x1 = (W - self.w) / 2
        nx = x1 + 196
        return QRectF(nx, 30, x1 + self.w - 20 - nx, self.note_geom()[2])

    def note_rows(self):
        """Görünen not satırları: [(indeks, kutu, satırlar)] (kaydırma uygulanmış, içerik koordinatı)."""
        area = self.note_area()
        out = []
        for i, vy, hh, lines in self.note_geom()[0]:
            y = area.y() + vy - self.notes_scroll
            if y + hh < area.y() or y > area.bottom():
                continue
            out.append((i, QRectF(area.x(), y, area.width(), hh), lines))
        return out

    def pomo_rects(self):
        x1 = (W - self.w) / 2
        x2 = x1 + self.w
        nx = x1 + 196
        add_y = max(94.0, self.note_area().bottom() + 4)
        return {"start": QRectF(x1 + 24, 80, 62, 24),
                "reset": QRectF(x1 + 92, 80, 46, 24),
                "mode": QRectF(x1 + 144, 80, 34, 24),
                "add": QRectF(nx, add_y, x2 - 20 - nx, 20)}

    def pomo_content_h(self):
        """Notlar uzadıkça sayfa yüksekliği de uzar (üst sınıra kadar), sonrası kaydırılır."""
        return min(max(120.0, self.pomo_rects()["add"].bottom() + 8), H - TAB_H - 6)

    def notes_wheel(self, e):
        """Fare notların üstündeyse tekerlek notları kaydırır. Kaydıracak bir şey yoksa False döner."""
        total, area_h = self.note_geom()[1:]
        if total <= area_h:
            return False
        pt = QPointF(e.position().x(), e.position().y() - TAB_H)
        if not self.note_area().adjusted(-6, -4, 6, 4).contains(pt):
            return False
        self.notes_scroll = min(max(self.notes_scroll - e.angleDelta().y() / 120.0 * 39.0, 0.0),
                                total - area_h)
        self.update()
        return True

    def pill(self, p, rect, label, strong):
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(T.ICE) if strong else QColor(255, 255, 255, 30))
        p.drawRoundedRect(rect, rect.height() / 2, rect.height() / 2)
        self.text(p, rect.center().x(), rect.center().y(), label, mk_font(8.5, True),
                  "#0b1a26" if strong else "#ffffff", "c")

    def draw_pomo(self, p, x1, x2, h):
        rem = self.pomo_remaining()
        total = float(self.pomo_len[self.pomo_mode])
        mm, ss = divmod(int(math.ceil(rem)), 60)
        focus = self.pomo_mode == "focus"
        col = "#ff9b85" if focus else "#6fe3a8"
        self.text(p, x1 + 24, 16, "Odak" if focus else "Mola", self.f_sys_label, col, "w")
        self.text(p, x1 + 24, 42, f"{mm:02d}:{ss:02d}", self.f_pomo, "#ffffff", "w")
        bar = QRectF(x1 + 24, 62, 154, 4)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(255, 255, 255, 40))
        p.drawRoundedRect(bar, 2, 2)
        frac = clamp01(1 - rem / total) if total else 0.0
        if frac > 0:
            p.setBrush(QColor(col))
            p.drawRoundedRect(QRectF(bar.x(), bar.y(), bar.width() * frac, 4), 2, 2)
        R = self.pomo_rects()
        self.pill(p, R["start"], "Duraklat" if self.pomo_running else "Başlat", True)
        self.pill(p, R["reset"], "Sıfırla", False)
        self.pill(p, R["mode"], "Mola" if focus else "Odak", False)

        # hızlı notlar: tam metin, satırlara sarılmış, uzunsa fare tekerleğiyle kaydırılır
        self.text(p, x1 + 196, 16, "Notlar", self.f_sys_label, T.INK_2, "w")
        if not self.notes:
            self.text(p, x1 + 196, 44, "Henüz not yok", self.f_tiny, T.INK_3, "w")
        _, total_h, area_h = self.note_geom()
        area = self.note_area()
        p.save()
        p.setClipRect(area, Qt.ClipOperation.IntersectClip)
        for i, r, lines in self.note_rows():
            done = bool(self.notes[i].get("done"))
            if i == self._hover_row:
                p.setPen(Qt.PenStyle.NoPen)
                p.setBrush(QColor(255, 255, 255, 30))
                p.drawRoundedRect(r, 7, 7)
            c = QPointF(r.x() + 9, r.y() + 9.5)
            p.setPen(QPen(QColor(255, 255, 255, 150), 1.2))
            p.setBrush(QColor(80, 200, 140, 230) if done else Qt.BrushStyle.NoBrush)
            p.drawEllipse(c, 5, 5)
            if done:
                p.setPen(QPen(QColor("#ffffff"), 1.4))
                p.drawLine(QPointF(c.x() - 2.5, c.y()), QPointF(c.x() - 0.5, c.y() + 2.2))
                p.drawLine(QPointF(c.x() - 0.5, c.y() + 2.2), QPointF(c.x() + 3, c.y() - 2.4))
            f = QFont(self.f_n_body)
            f.setStrikeOut(done)
            for k, ln in enumerate(lines):
                ly = r.y() + 9.5 + k * 13
                if ly < area.y() - 8 or ly > area.bottom() + 8:
                    continue
                self.text(p, r.x() + 20, ly, ln, f, "#777777" if done else "#ffffff", "w")
        p.restore()
        if total_h > area_h > 0:                     # kaydırma çubuğu
            max_s = total_h - area_h
            th = max(16.0, area_h * area_h / total_h)
            ty = area.y() + (self.notes_scroll / max_s) * (area_h - th)
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(255, 255, 255, 90))
            p.drawRoundedRect(QRectF(area.right() - 3, ty, 3, th), 1.5, 1.5)
        self.text(p, x1 + 196, R["add"].center().y(), "+ Not ekle", self.f_n_body, T.ICE, "w")

    def add_note_dialog(self):
        dlg = NoteDialog()
        if dlg.exec() == QDialog.DialogCode.Accepted:
            text = dlg.text()
            if text:
                self.notes.insert(0, {"text": text[:NOTE_MAX], "done": False})
                del self.notes[100:]
                self.notes_scroll = 0.0
                save_json(NOTES_PATH, self.notes)
                self._notes_mtime = file_mtime(NOTES_PATH)
                self.update()

    # pano geçmişi
    def on_clipboard(self):
        if self._skip_clip:
            self._skip_clip = False
            return
        try:
            cb = QApplication.clipboard()
            md = cb.mimeData()
            if md is not None and any("ExcludeClipboardContentFromMonitorProcessing" in f
                                      for f in md.formats()):
                return                      # parola yöneticileri gibi gizli kopyaları kaydetme
            self.add_clip(cb.text())
        except Exception:
            pass

    def add_clip(self, t):
        t = (t or "").strip()
        if not t or (self.clips and self.clips[0] == t):
            return
        if t in self.clips:
            self.clips.remove(t)
        self.clips.insert(0, t[:2000])
        del self.clips[CLIP_MAX:]
        self.update()

    def copy_clip(self, i):
        self._skip_clip = True
        QApplication.clipboard().setText(self.clips[i])
        self._flash = (i, time.perf_counter() + 0.8)
        self.update()

    def draw_clip(self, p, x1, x2, h):
        if not self.clips:
            T.draw_icon(p, "clip", W / 2, h / 2 - 22, 18, T.INK_3, 1.5)
            self.text(p, W / 2, h / 2 + 2, "Pano geçmişi boş", self.f_artist, T.INK_2, "c")
            self.text(p, W / 2, h / 2 + 20, "Bir şey kopyalayınca burada görünür",
                      self.f_tiny, T.INK_3, "c")
            return
        now = time.perf_counter()
        for i, t in enumerate(self.clips[:CLIP_ROWS]):
            r = QRectF(x1 + 20, 10 + i * 21, x2 - x1 - 40, 19)
            flash = (i == self._flash[0] and now < self._flash[1])
            p.setPen(Qt.PenStyle.NoPen)
            fc = QColor(T.OK)
            fc.setAlpha(90)
            p.setBrush(fc if flash else QColor(255, 255, 255, 40 if i == self._hover_row else 14))
            p.drawRoundedRect(r, 7, 7)
            line = "Kopyalandı" if flash else " ".join(t.split())
            self.text(p, r.x() + 9, r.center().y(), line, self.f_n_body, "#ffffff", "w",
                      r.width() - 18)

    def row_at(self, wpt):
        """Pano satırı veya not satırı indeksi (pencere koordinatıyla)."""
        if not self.expanded or self.h <= 60:
            return -1
        pt = QPointF(wpt.x(), wpt.y() - TAB_H)
        x1 = (W - self.w) / 2
        x2 = x1 + self.w
        if self.page == "clip":
            for i in range(min(len(self.clips), CLIP_ROWS)):
                if QRectF(x1 + 20, 10 + i * 21, x2 - x1 - 40, 19).contains(pt):
                    return i
        elif self.page == "pomo":
            if self.note_area().contains(pt):
                for i, r, lines in self.note_rows():
                    if r.contains(pt):
                        return i
        return -1

    def list_page_click(self, wpt):
        pt = QPointF(wpt.x(), wpt.y() - TAB_H)
        if self.page == "pomo":
            R = self.pomo_rects()
            if R["start"].contains(pt):
                self.pomo_toggle()
            elif R["reset"].contains(pt):
                self.pomo_reset()
            elif R["mode"].contains(pt):
                self.pomo_switch()
            elif R["add"].contains(pt):
                self.add_note_dialog()
            else:
                i = self.row_at(wpt)
                if 0 <= i < len(self.notes):
                    self.notes[i]["done"] = not self.notes[i].get("done")
                    save_json(NOTES_PATH, self.notes)
                    self.update()
        elif self.page == "clip":
            i = self.row_at(wpt)
            if 0 <= i < len(self.clips):
                self.copy_clip(i)

    # --- ses karıştırıcı sekmesi ---
    def vol_items(self):
        d = self.vol.data
        items = [{"key": "master", "label": "Ana", "vol": d["master"], "mute": d["mute"]}]
        for a in d["apps"]:
            items.append({"key": a["name"], "label": a["name"], "vol": a["vol"], "mute": a["mute"]})
        return items

    def vol_rects(self, n):
        """Her öğe için (merkez x, kaydırıcı kutusu, isim/yüzde kutusu)."""
        x1 = (W - self.w) / 2
        pitch = 52
        left = x1 + (self.w - n * pitch) / 2
        out = []
        for i in range(n):
            cx = left + pitch * (i + 0.5)
            out.append((cx, QRectF(cx - 13, 10, 26, 66), QRectF(cx - 25, 80, 50, 36)))
        return out

    def draw_vol(self, p, x1, x2, h):
        d = self.vol.data
        if not d.get("ok"):
            err = d.get("err")
            self.text(p, W / 2, h / 2, err or "Ses bilgisi alınıyor…", self.f_artist,
                      T.BAD if err else T.INK_2, "c")
            return
        items = self.vol_items()
        ink = self.accent_ink()
        for i, (cx, pill, lab) in enumerate(self.vol_rects(len(items))):
            it = items[i]
            col = QColor(255, 255, 255, 70) if it["mute"] else QColor(ink)
            path = QPainterPath()
            path.addRoundedRect(pill, 13, 13)
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(255, 255, 255, 28))
            p.drawPath(path)
            fh = pill.height() * clamp01(it["vol"])
            if fh > 0:
                p.save()
                p.setClipPath(path, Qt.ClipOperation.IntersectClip)
                p.fillRect(QRectF(pill.x(), pill.bottom() - fh, pill.width(), fh), col)
                p.restore()
            self.text(p, cx, 91, it["label"], self.f_sys_label, T.INK_2, "c", 48)
            if it["mute"]:
                self.text(p, cx, 106, "Sessiz", self.f_tiny, T.INK_3, "c")
            else:
                self.text(p, cx, 106, f"{int(round(it['vol'] * 100))}", self.f_sys_val, "#ffffff", "c")

    # --- hızlı ayarlar sayfası ---
    QUICK_TILES = (("wifi", "wifi", "Wi-Fi"), ("bt", "bt", "Bluetooth"), ("power", "bolt", "Güç modu"),
                   ("snip", "snip", "Ekran alıntısı"), ("lock", "lock", "Kilitle"),
                   ("win", "grid", "Tüm ayarlar"))
    POWER_NAMES = {"verimli": "Verimli", "dengeli": "Dengeli", "performans": "Performans"}

    def quick_pills(self):
        """(anahtar, merkez x, kaydırıcı kutusu, etiket kutusu): parlaklık ve ses."""
        x1 = (W - self.w) / 2
        out = []
        for i, key in enumerate(("brightness", "volume")):
            cx = x1 + 38 + 52 * i
            out.append((key, cx, QRectF(cx - 13, 10, 26, 66), QRectF(cx - 25, 80, 50, 36)))
        return out

    def quick_tiles(self):
        x1, x2 = (W - self.w) / 2, (W + self.w) / 2
        left = x1 + 132
        gap = 8
        tw = (x2 - 16 - left - 2 * gap) / 3
        th = 50
        out = []
        for i, t in enumerate(self.QUICK_TILES):
            r, c = divmod(i, 3)
            out.append((t, QRectF(left + c * (tw + gap), 10 + r * (th + 8), tw, th)))
        return out

    def quick_value(self, key):
        """Kaydırıcı değeri 0..1 ya da None (bu bilgisayarda yok / henüz okunmadı)."""
        if key == "brightness":
            b = self.quick.data.get("brightness")
            return None if b is None else b / 100
        d = self.vol.data
        return d["master"] if d.get("ok") else None

    def draw_quick(self, p, x1, x2, h):
        ink = self.accent_ink()
        qd = self.quick.data
        for key, cx, pill, lab in self.quick_pills():
            v = self.quick_value(key)
            muted = key == "volume" and bool(self.vol.data.get("mute"))
            path = QPainterPath()
            path.addRoundedRect(pill, 13, 13)
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(255, 255, 255, 28))
            p.drawPath(path)
            if v is not None and v > 0:
                fh = pill.height() * clamp01(v)
                p.save()
                p.setClipPath(path, Qt.ClipOperation.IntersectClip)
                p.fillRect(QRectF(pill.x(), pill.bottom() - fh, pill.width(), fh),
                           QColor(255, 255, 255, 70) if muted else QColor(ink))
                p.restore()
            dark = (v or 0) > 0.2 and not muted
            T.draw_icon(p, "sun" if key == "brightness" else "vol", cx, pill.bottom() - 12, 12,
                        QColor(16, 22, 32, 220) if dark else T.INK_2, 1.5)
            if v is None:
                txt = "—"
            elif muted:
                txt = "Sessiz"
            else:
                txt = f"{int(round(v * 100))}"
            self.text(p, cx, 91, "Parlaklık" if key == "brightness" else "Ses", self.f_sys_label, T.INK_2, "c", 50)
            self.text(p, cx, 106, txt, self.f_sys_val if (v is not None and not muted) else self.f_tiny,
                      "#ffffff" if v is not None else T.INK_3, "c")
        for (key, icon, label), r in self.quick_tiles():
            if key in ("wifi", "bt"):
                st = qd.get(key)
                on = bool(st)
                sub = "…" if not qd.get("ok") else ("—" if st is None else ("Açık" if st else "Kapalı"))
            elif key == "power":
                st = qd.get("power")
                on = st == "performans"
                sub = "…" if not qd.get("ok") else self.POWER_NAMES.get(st, "—")
            else:
                on, sub, st = False, "", True
            path = QPainterPath()
            path.addRoundedRect(r, 12, 12)
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(ink) if on else QColor(255, 255, 255, 26))
            p.drawPath(path)
            fg = QColor(16, 22, 32) if on else (T.INK if (st is not None or not qd.get("ok")) else T.INK_3)
            T.draw_icon(p, icon, r.x() + 17, r.y() + 17, 14, fg, 1.55)
            if key in ("wifi", "bt"):
                T.draw_icon(p, "chev", r.right() - 12, r.y() + 37, 9, fg, 1.5)
            if sub:
                self.text(p, r.right() - 9, r.y() + 17, sub, self.f_tiny,
                          QColor(16, 22, 32, 190) if on else T.INK_2, "e", r.width() - 34)
            self.text(p, r.x() + 11, r.y() + 37, label, self.f_tiny, fg, "w", r.width() - 16)

    def quick_click(self, pos):
        pt = QPointF(pos.x(), pos.y() - TAB_H)
        qd = self.quick.data
        for key, cx, pill, lab in self.quick_pills():
            if lab.contains(pt) and key == "volume" and self.vol.data.get("ok"):
                self.vol.set("master", mute=not self.vol.data.get("mute"))   # etikete tıkla: sessiz
                self.update()
                return
        for (key, icon, label), r in self.quick_tiles():
            if not r.contains(pt):
                continue
            if key in ("wifi", "bt"):
                if qd.get(key) is False:
                    self.quick.send(key, True)               # kapalıysa aç, listeyi göster
                self.open_quick_sub(key)
            elif key == "power":
                cur = qd.get("power")
                if cur in QuickWatcher.POWER:
                    self.quick.send("guc", QuickWatcher.POWER[(QuickWatcher.POWER.index(cur) + 1) % 3])
            elif key == "snip":
                send_win_keys(0x10, 0x53)                  # Win+Shift+S
            elif key == "lock":
                ctypes.windll.user32.LockWorkStation()
            elif key == "win":
                send_win_keys(0x41)                        # Win+A
            self.update()
            return

    # --- bildirim geçmişi ---
    N_ROW = 58
    N_HEAD = 40
    N_ROWS = 3
    GUN = ("Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar")
    AY = ("Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül",
          "Ekim", "Kasım", "Aralık")

    def notif_items(self):
        return self.notifs.history

    def notif_page_h(self):
        n = len(self.notif_items())
        return self.N_HEAD + min(max(n, 1), self.N_ROWS) * self.N_ROW + 10

    def notif_row_rect(self, i):
        x1 = (W - self.w) / 2
        y = self.N_HEAD + (i - self.notif_scroll) * self.N_ROW
        return QRectF(x1 + 10, y, self.w - 20, self.N_ROW - 4)

    def notif_head_geom(self):
        x2 = (W + self.w) / 2
        return QRectF(x2 - 16 - 104, 6, 104, 28)          # "Tümünü temizle"

    def notif_logo_pm(self, n):
        key = (n["id"], self.devicePixelRatioF())
        pm = self._notif_logos.get(key)
        if pm is None and n.get("logo"):
            img = QImage.fromData(n["logo"])
            pm = logo_tile(img, 30, self.devicePixelRatioF(), 0.86) if not img.isNull() else False
            self._notif_logos[key] = pm
        return pm or None

    def fmt_notif_time(self, ts):
        lt = time.localtime(ts)
        now = time.localtime()
        hm = time.strftime("%H:%M", lt)
        if lt.tm_yday == now.tm_yday and lt.tm_year == now.tm_year:
            return hm
        if time.time() - ts < 2 * 86400 and (now.tm_yday - lt.tm_yday) % 365 == 1:
            return "Dün " + hm
        return f"{lt.tm_mday} {self.AY[lt.tm_mon - 1][:3]} {hm}"

    def draw_notif_page(self, p, x1, x2, h):
        lt = time.localtime()
        self.text(p, x1 + 20, 21, f"{lt.tm_mday} {self.AY[lt.tm_mon - 1]} {self.GUN[lt.tm_wday]}",
                  self.f_n_title, "#ffffff", "w")
        items = self.notif_items()
        mpos = QPointF(self.mapFromGlobal(QCursor.pos()))
        mpt = QPointF(mpos.x(), mpos.y() - TAB_H)
        if items:
            hr = self.notif_head_geom()
            hov = hr.contains(mpt)
            if hov:
                p.setPen(Qt.PenStyle.NoPen)
                p.setBrush(QColor(255, 255, 255, 24))
                p.drawRoundedRect(hr, 9, 9)
            self.text(p, hr.center().x(), hr.center().y(), "Tümünü temizle", self.f_tiny,
                      T.INK if hov else T.INK_2, "c")
        if not items:
            st = self.notif_status_text()
            self.text(p, W / 2, self.N_HEAD + self.N_ROW / 2 - 4, st or "Yeni bildirim yok",
                      self.f_artist, T.BAD if st else T.INK_2, "c")
            return
        self.notif_scroll = max(0, min(self.notif_scroll, len(items) - self.N_ROWS))
        p.save()
        p.setClipRect(QRectF(x1, self.N_HEAD - 2, self.w, self.N_ROWS * self.N_ROW + 2))
        for i, n in enumerate(items):
            if not (self.notif_scroll <= i < self.notif_scroll + self.N_ROWS):
                continue
            r = self.notif_row_rect(i)
            hov = r.contains(mpt)
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(255, 255, 255, 30 if hov else 16))
            p.drawRoundedRect(r, 12, 12)
            pm = self.notif_logo_pm(n)
            ix, iy = r.x() + 12, r.center().y() - 15
            if pm:
                p.drawPixmap(QPointF(ix, iy), pm)
            else:
                p.setBrush(QColor(T.ICE_DEEP))
                p.drawRoundedRect(QRectF(ix, iy, 30, 30), 9, 9)
                self.text(p, ix + 15, iy + 15, (n["app"] or "?")[:1].upper(), self.f_letter, "#ffffff", "c")
            tx = ix + 30 + 12
            tw = r.right() - 12 - tx
            when = self.fmt_notif_time(n["ts"])
            ww = QFontMetrics(self.f_tiny).horizontalAdvance(when) + 6
            close_r = QRectF(r.right() - 30, r.y() + 4, 24, 20)
            self.text(p, tx, r.y() + 13, n["app"] or "Bildirim", self.f_tiny, T.INK_2, "w", tw - ww - 26)
            if hov:
                ch = close_r.contains(mpt)
                if ch:
                    p.setBrush(QColor(255, 255, 255, 34))
                    p.drawRoundedRect(close_r, 7, 7)
                pen = QPen(T.INK if ch else T.INK_2, 1.4)
                pen.setCapStyle(Qt.PenCapStyle.RoundCap)
                p.setPen(pen)
                c = close_r.center()
                p.drawLine(QPointF(c.x() - 3.5, c.y() - 3.5), QPointF(c.x() + 3.5, c.y() + 3.5))
                p.drawLine(QPointF(c.x() + 3.5, c.y() - 3.5), QPointF(c.x() - 3.5, c.y() + 3.5))
                p.setPen(Qt.PenStyle.NoPen)
            else:
                self.text(p, r.right() - 12, r.y() + 13, when, self.f_tiny, T.INK_3, "e")
            self.text(p, tx, r.y() + 30, n["title"] or n["body"], self.f_n_title, "#ffffff", "w", tw)
            if n["title"] and n["body"]:
                self.text(p, tx, r.y() + 45, n["body"], self.f_tiny, QColor(255, 255, 255, 190), "w", tw)
        p.restore()
        if len(items) > self.N_ROWS:
            area = self.N_ROWS * self.N_ROW
            th = area * self.N_ROWS / len(items)
            ty = self.N_HEAD + (area - th) * self.notif_scroll / (len(items) - self.N_ROWS)
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(255, 255, 255, 60))
            p.drawRoundedRect(QRectF(x2 - 6, ty, 3, th), 1.5, 1.5)

    def open_notif_app(self, n):
        """Bildirime tıklanınca: uygulamasını aç, bildirimi merkezden kaldır."""
        aumid = n.get("aumid")
        if aumid:
            try:
                os.startfile("shell:AppsFolder\\" + aumid)
            except Exception as e:
                print("Uygulama açılamadı:", aumid, e)
        if n.get("id") is not None:
            self.notifs.cmds.put(("remove", n["id"]))
            self.notifs.history = [h for h in self.notifs.history if h.get("id") != n["id"]]
        if self.pinned:
            self.unpin()

    def notif_page_click(self, pos):
        pt = QPointF(pos.x(), pos.y() - TAB_H)
        items = self.notif_items()
        if items and self.notif_head_geom().contains(pt):
            self.notifs.cmds.put(("clear", None))
            self.notifs.history = []
            self.update()
            return
        for i, n in enumerate(items):
            if not (self.notif_scroll <= i < self.notif_scroll + self.N_ROWS):
                continue
            r = self.notif_row_rect(i)
            if not r.contains(pt):
                continue
            if QRectF(r.right() - 30, r.y() + 4, 24, 20).contains(pt):   # ×: yalnızca kaldır
                self.notifs.cmds.put(("remove", n["id"]))
                self.notifs.history = [h for h in items if h["id"] != n["id"]]
            else:
                self.open_notif_app(n)
            self.update()
            return

    # --- Wi-Fi / Bluetooth listesi ---
    SUB_ROW = 34
    SUB_HEAD = 40
    SUB_ROWS = 5

    def quick_sub_items(self):
        """Listede gösterilecek satırlar: dict(key, name, icon, status, dim, action)."""
        kind = self.quick_sub
        lst = self.quick.lists.get(kind) or {}
        on = self.quick.data.get(kind)
        out = []
        if on is False:
            return out
        conn = self.quick.connecting
        res = self.quick.results
        if kind == "wifi":
            for n in lst.get("networks", []):
                k = n["ssid"]
                if k in conn:
                    st = "Kesiliyor…" if conn[k] == "kes" else "Bağlanıyor…"
                elif n["connected"]:
                    st = "Bağlı"
                elif k in res and not res[k].get("ok"):
                    st = res[k].get("err") or "Bağlanılamadı"
                elif n["saved"]:
                    st = "Kayıtlı"
                else:
                    st = ""
                out.append({"key": k, "name": k, "icon": ("wifi", n["bars"]), "status": st,
                            "on": n["connected"], "lock": n["secure"], "dim": False, "item": n})
        else:
            icons = {"audio": "headset", "input": "mouse", "phone": "phone"}
            for d in lst.get("devices", []):
                k = d["id"]
                if k in conn:
                    st = "Ayrılıyor…" if conn[k] == "kes" else "Bağlanıyor…"
                elif k in res and not res[k].get("ok"):
                    st = res[k].get("err") or "Bağlanılamadı"
                else:
                    st = "Bağlı" if d["connected"] else ("Bağlan" if d["can_connect"] else "Bağlı değil")
                out.append({"key": k, "name": d["name"] or "Adsız cihaz",
                            "icon": (icons.get(d["kind"], "device"), None), "status": st,
                            "on": d["connected"], "lock": False, "dim": not d["can_connect"], "item": d})
            out.append({"key": "+pair", "name": "Yeni cihaz eşle", "icon": ("plus", None),
                        "status": "", "on": False, "lock": False, "dim": False, "item": None})
        return out

    def quick_sub_h(self):
        n = len(self.quick_sub_items())
        rows = min(max(n, 1), self.SUB_ROWS)
        return self.SUB_HEAD + rows * self.SUB_ROW + 12

    def open_quick_sub(self, kind):
        self.quick_sub = kind
        self.quick_scroll = 0
        self.quick.fetch(kind)
        self.page_a = 0.0
        self.page_anim.stop()
        self.page_anim.start()
        self.update()

    def quick_sub_geom(self):
        x1, x2 = (W - self.w) / 2, (W + self.w) / 2
        back = QRectF(x1 + 10, 4, 120, 32)
        sw = QRectF(x2 - 16 - 40, 9, 40, 22)
        return back, sw

    def quick_row_rect(self, i):
        x1, x2 = (W - self.w) / 2, (W + self.w) / 2
        y = self.SUB_HEAD + (i - self.quick_scroll) * self.SUB_ROW
        return QRectF(x1 + 10, y, self.w - 20, self.SUB_ROW - 2)

    def draw_wifi_bars(self, p, cx, cy, bars, col):
        dim = QColor(col)
        dim.setAlpha(70)
        for i, r_ in enumerate((3.5, 7.0, 10.5)):
            pen = QPen(QColor(col) if bars >= i + 2 or (i == 0 and bars >= 1) else dim, 1.5)
            pen.setCapStyle(Qt.PenCapStyle.RoundCap)
            p.setPen(pen)
            p.setBrush(Qt.BrushStyle.NoBrush)
            p.drawArc(QRectF(cx - r_, cy + 4 - r_, 2 * r_, 2 * r_), 50 * 16, 80 * 16)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(col))
        p.drawEllipse(QPointF(cx, cy + 4), 1.3, 1.3)

    def draw_quick_sub(self, p, x1, x2, h):
        kind = self.quick_sub
        ink = self.accent_ink()
        back, sw = self.quick_sub_geom()
        T.draw_icon(p, "back", back.x() + 10, back.center().y(), 12, T.INK, 1.6)
        self.text(p, back.x() + 24, back.center().y(), "Wi-Fi" if kind == "wifi" else "Bluetooth",
                  self.f_n_title, "#ffffff", "w")
        on = self.quick.data.get(kind)
        # anahtar
        path = QPainterPath()
        path.addRoundedRect(sw, sw.height() / 2, sw.height() / 2)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(ink) if on else QColor(255, 255, 255, 46))
        p.drawPath(path)
        kx = sw.right() - 11 if on else sw.x() + 11
        p.setBrush(QColor(16, 22, 32) if on else QColor(255, 255, 255, 220))
        p.drawEllipse(QPointF(kx, sw.center().y()), 7, 7)

        items = self.quick_sub_items()
        lst = self.quick.lists.get(kind)
        if on is False:
            self.text(p, W / 2, self.SUB_HEAD + self.SUB_ROW / 2,
                      ("Wi-Fi" if kind == "wifi" else "Bluetooth") + " kapalı", self.f_artist, T.INK_2, "c")
            return
        if not items or (kind == "bt" and len(items) == 1 and lst is None):
            msg = "Ağlar aranıyor…" if kind == "wifi" else "Cihazlar aranıyor…"
            if lst is not None and not lst.get("ok"):
                msg = lst.get("err") or "Liste alınamadı"
            elif lst is not None:
                msg = "Ağ bulunamadı" if kind == "wifi" else "Eşleşmiş cihaz yok"
            self.text(p, W / 2, self.SUB_HEAD + self.SUB_ROW / 2, msg, self.f_artist, T.INK_2, "c")
            if kind == "wifi":
                return
        self.quick_scroll = max(0, min(self.quick_scroll, len(items) - self.SUB_ROWS))
        mpos = QPointF(self.mapFromGlobal(QCursor.pos()))
        mpt = QPointF(mpos.x(), mpos.y() - TAB_H)
        p.save()
        p.setClipRect(QRectF(x1, self.SUB_HEAD - 2, self.w, self.SUB_ROWS * self.SUB_ROW + 2))
        for i, it in enumerate(items):
            if not (self.quick_scroll <= i < self.quick_scroll + self.SUB_ROWS):
                continue
            r = self.quick_row_rect(i)
            hov = r.contains(mpt) and not it["dim"]
            if it["on"] or hov:
                p.setPen(Qt.PenStyle.NoPen)
                p.setBrush(QColor(255, 255, 255, 30 if it["on"] else 18))
                p.drawRoundedRect(r, 10, 10)
            col = QColor(ink) if it["on"] else (T.INK_3 if it["dim"] else T.INK)
            icon, bars = it["icon"]
            cy = r.center().y()
            if icon == "wifi":
                self.draw_wifi_bars(p, r.x() + 18, cy - 1, bars, col)
            else:
                T.draw_icon(p, icon, r.x() + 18, cy, 13, col, 1.5)
            st = it["status"]
            stw = QFontMetrics(self.f_tiny).horizontalAdvance(st) + 8 if st else 0
            name_w = r.width() - 40 - stw - (16 if it["lock"] else 0)
            self.text(p, r.x() + 36, cy, it["name"], self.f_artist,
                      "#ffffff" if not it["dim"] else T.INK_2, "w", name_w)
            if it["lock"]:
                nw = min(QFontMetrics(self.f_artist).horizontalAdvance(it["name"]), name_w)
                T.draw_icon(p, "lock_s", r.x() + 36 + nw + 10, cy, 9, T.INK_3, 1.3)
            if st:
                bad = st not in ("Bağlı", "Kayıtlı", "Bağlan", "Bağlı değil", "Bağlanıyor…",
                                 "Kesiliyor…", "Ayrılıyor…")
                self.text(p, r.right() - 10, cy, st, self.f_tiny,
                          QColor(ink) if st == "Bağlı" else (T.BAD if bad else T.INK_2), "e")
        p.restore()
        if len(items) > self.SUB_ROWS:                 # kaydırma çubuğu
            area = self.SUB_ROWS * self.SUB_ROW
            th = area * self.SUB_ROWS / len(items)
            ty = self.SUB_HEAD + (area - th) * self.quick_scroll / (len(items) - self.SUB_ROWS)
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(255, 255, 255, 60))
            p.drawRoundedRect(QRectF(x2 - 6, ty, 3, th), 1.5, 1.5)

    def quick_sub_click(self, pos):
        pt = QPointF(pos.x(), pos.y() - TAB_H)
        kind = self.quick_sub
        back, sw = self.quick_sub_geom()
        if back.contains(pt):
            self.quick_sub = None
            self.page_a = 0.0
            self.page_anim.stop()
            self.page_anim.start()
            self.update()
            return
        if sw.adjusted(-6, -6, 6, 6).contains(pt):
            on = self.quick.data.get(kind)
            if on is not None:
                self.quick.send(kind, not on)
                self.quick.lists.pop(kind, None)
                if not on:
                    QTimer.singleShot(2500, lambda: self.quick.fetch(kind))
            self.update()
            return
        if pt.y() < self.SUB_HEAD:
            return
        items = self.quick_sub_items()
        for i, it in enumerate(items):
            if not (self.quick_scroll <= i < self.quick_scroll + self.SUB_ROWS):
                continue
            if not self.quick_row_rect(i).contains(pt):
                continue
            k = it["key"]
            if k in self.quick.connecting:
                return
            if k == "+pair":
                os.startfile("ms-settings:bluetooth")
                return
            if kind == "wifi":
                n = it["item"]
                if n["connected"]:
                    self.quick.connect("wifi", k, on=False)
                elif n["secure"] and not n["saved"]:
                    self.ask_wifi_password(k)
                else:
                    self.quick.results.pop(k, None)
                    self.quick.connect("wifi", k)
                    self.watch_wifi_result(k)
            else:
                d = it["item"]
                if d["can_connect"]:
                    self.quick.results.pop(k, None)
                    self.quick.connect("bt", k, on=not d["connected"])
            self.update()
            return

    def watch_wifi_result(self, ssid, tries=0):
        """Bağlanma bitince: şifre gerekiyorsa sor, değilse sonucu göster."""
        if ssid in self.quick.connecting and tries < 120:
            QTimer.singleShot(250, lambda: self.watch_wifi_result(ssid, tries + 1))
            return
        self.update()
        res = self.quick.results.get(ssid) or {}
        if res.get("need_password"):
            self.ask_wifi_password(ssid, wrong=bool(res.get("err") == "Şifre yanlış"))

    def ask_wifi_password(self, ssid, wrong=False):
        if self._quick_dialog is not None:
            return
        dlg = WifiPasswordDialog(ssid, wrong)
        g = self.geometry()
        dlg.adjustSize()
        dlg.move(g.x() + (g.width() - dlg.width()) // 2, g.y() + int(self.h) + 12)
        self._quick_dialog = dlg

        def done(code):
            self._quick_dialog = None
            if code == QDialog.DialogCode.Accepted and dlg.password():
                self.quick.results.pop(ssid, None)
                self.quick.connect("wifi", ssid, password=dlg.password())
                self.watch_wifi_result(ssid)
            dlg.deleteLater()
        dlg.finished.connect(done)
        dlg.show()
        dlg.raise_()
        dlg.activateWindow()
        dlg.edit.setFocus()

    def slider_press(self, e):
        if self.page == "quick" and self.quick_sub:
            return False
        if self.page == "quick" and self.expanded and self.h > 60:
            pt = QPointF(e.position().x(), e.position().y() - TAB_H)
            for key, cx, pill, lab in self.quick_pills():
                if pill.adjusted(-8, -4, 8, 4).contains(pt) and self.quick_value(key) is not None:
                    self._slider = ("q", key)
                    self._slider_last = -1.0
                    self.slider_set(self._slider, pt.y())
                    return True
            return False
        if not (self.page == "vol" and self.expanded and self.h > 60 and self.vol.data.get("ok")):
            return False
        pt = QPointF(e.position().x(), e.position().y() - TAB_H)
        items = self.vol_items()
        for i, (cx, pill, lab) in enumerate(self.vol_rects(len(items))):
            if pill.adjusted(-8, -4, 8, 4).contains(pt):
                self._slider = i
                self._slider_last = -1.0
                self.slider_set(i, pt.y())
                return True
            if lab.contains(pt):                      # isme / yüzdeye tıkla: sessize al
                self.vol.set(items[i]["key"], mute=not items[i]["mute"])
                self.update()
                return True
        return False

    def slider_move(self, e):
        self.slider_set(self._slider, e.position().y() - TAB_H)

    def slider_release(self, e):
        self._slider = None

    def slider_set(self, i, y):
        if isinstance(i, tuple):                          # hızlı ayarlar kaydırıcısı
            key = i[1]
            pill = next(pl for k, cx, pl, lab in self.quick_pills() if k == key)
            v = round(clamp01((pill.bottom() - y) / pill.height()) * 100) / 100
            if abs(v - self._slider_last) < 0.01:
                return
            self._slider_last = v
            if key == "brightness":
                self.quick.send("parlaklik", int(round(v * 100)))
            else:
                self.vol.set("master", value=v, mute=False if self.vol.data.get("mute") else None)
            self.update()
            return
        items = self.vol_items()
        if not (0 <= i < len(items)):
            return
        pill = self.vol_rects(len(items))[i][1]
        v = round(clamp01((pill.bottom() - y) / pill.height()) * 100) / 100
        if abs(v - self._slider_last) < 0.01:
            return
        self._slider_last = v
        it = items[i]
        self.vol.set(it["key"], value=v, mute=False if it["mute"] else None)
        self.update()

    # --- ayarlar uygulamasıyla bağlantı ---
    def apply_settings(self, live=True):
        """ada_ayar.json içindeki ayarları uygular (ayarlar uygulaması bu dosyayı yazar)."""
        global NOTIF_SECONDS, DARKEN, ACCENT, ACCENT_STRENGTH, BG_FILE
        global AUTO_LOCATION, MANUAL_PLACE, PAGES, WEATHER_MINUTES, ISLAND_SHAPE
        global GLASS_TINT, GLASS_BLUR, MAX_RAD
        d = load_json(PREFS_PATH, {})
        if not isinstance(d, dict):
            return
        self.sync_start_logo(d)
        try:
            new_rad = max(8, min(40, int(d.get("corner_radius", MAX_RAD))))
        except (TypeError, ValueError):
            new_rad = MAX_RAD
        if new_rad != MAX_RAD:
            MAX_RAD = new_rad
            self._rgn_key = None
            if live:
                self.update()

        def num(key, cur, lo, hi):
            try:
                return min(max(float(d.get(key, cur)), lo), hi)
            except Exception:
                return cur

        self.autohide = bool(d.get("autohide", self.autohide))
        if not self.autohide and live and not self.isVisible():
            self.show()
        NOTIF_SECONDS = num("notif_seconds", NOTIF_SECONDS, 3, 120)
        self.pomo_sound = bool(d.get("pomo_sound", True))
        fmin = int(num("pomo_focus_min", self.pomo_len["focus"] // 60, 1, 180))
        bmin = int(num("pomo_break_min", self.pomo_len["break"] // 60, 1, 60))
        self.pomo_len = {"focus": fmin * 60, "break": bmin * 60}
        if not self.pomo_running:
            self.pomo_left = float(self.pomo_len[self.pomo_mode])
        ACCENT_STRENGTH = num("accent_strength", ACCENT_STRENGTH, 0.1, 1.0)
        GLASS_TINT = num("glass_tint", GLASS_TINT, 0.15, 0.95)
        new_blur = bool(d.get("glass_blur", GLASS_BLUR))
        if new_blur != GLASS_BLUR:
            GLASS_BLUR = new_blur
            if live:
                self.apply_glass()

        new_dark = num("darken", DARKEN, 0.0, 0.9)
        new_bg = str(d.get("bg_file") or BG_FILE)
        bg_changed = (new_dark != DARKEN) or (new_bg != BG_FILE)
        DARKEN, BG_FILE = new_dark, new_bg
        new_accent = bool(d.get("accent", ACCENT))
        if new_accent != ACCENT:
            ACCENT = new_accent
            self.accent_target = None
            if live:
                self.art_key = None                  # kapak rengini yeniden hesapla

        auto = bool(d.get("auto_location", AUTO_LOCATION))
        pl = d.get("place")
        manual = (tuple(pl) if (not auto and isinstance(pl, (list, tuple)) and len(pl) == 2
                                and all(pl)) else None)
        loc_changed = (auto != AUTO_LOCATION) or (manual != MANUAL_PLACE)
        AUTO_LOCATION, MANUAL_PLACE = auto, manual
        new_shape = "notch" if str(d.get("shape", ISLAND_SHAPE)) == "notch" else "capsule"
        if new_shape != ISLAND_SHAPE:
            ISLAND_SHAPE = new_shape
            if live:
                self.apply_shape_position()
                self.update()
        new_min = int(num("weather_minutes", WEATHER_MINUTES, 1, 100))
        if new_min != WEATHER_MINUTES:
            WEATHER_MINUTES = new_min
            loc_changed = True                       # yeni aralıkla hemen yenile
        tabs = d.get("tabs")
        if isinstance(tabs, list) and "quick" not in tabs and not d.get("quick_tab_seen"):
            # 1.0: yeni "Hızlı ayarlar" sekmesi bir kez eklenir; kullanıcı kapatırsa kapalı kalır
            tabs = list(tabs)
            tabs.insert(1 if tabs[:1] == ["main"] else 0, "quick")
            try:
                T.update_json(os.path.join(HERE, "ada_ayar.json"), tabs=tabs, quick_tab_seen=True)
            except Exception:
                pass
        if isinstance(tabs, list):
            valid = [t for t in tabs if t in ALL_PAGES]
            if "main" not in valid:
                valid.insert(0, "main")
            PAGES = tuple(dict.fromkeys(valid))
            if live and self.page not in PAGES:
                self.set_page("main")

        if live:
            if bg_changed:
                self.load_bg()
            if loc_changed:
                self.weather.wake.set()              # hava durumunu hemen yenile
            if d.get("reset_pos"):
                self.reset_position()
            self.update()

    def check_config(self):
        m = file_mtime(PREFS_PATH)
        if m != self._prefs_mtime:
            self._prefs_mtime = m
            self.apply_settings()
        m = file_mtime(NOTES_PATH)
        if m != self._notes_mtime:
            self._notes_mtime = m
            data = load_json(NOTES_PATH, None)
            if isinstance(data, list):
                self.notes = data
                self.update()

    def open_settings(self):
        T.launch("settings")

    def build_shape(self, path, rect, rad):
        """Kapsül: dört köşe yuvarlak. Çentik: üstü düz (ekrana yapışık), alt köşeler yuvarlak."""
        if ISLAND_SHAPE != "notch":
            path.addRoundedRect(rect, rad, rad)
            return
        x, y, w, h = rect.x(), rect.y(), rect.width(), rect.height()
        r = max(1.0, min(rad, h / 2, w / 2))
        path.moveTo(x, y)
        path.lineTo(x + w, y)
        path.lineTo(x + w, y + h - r)
        path.arcTo(QRectF(x + w - 2 * r, y + h - 2 * r, 2 * r, 2 * r), 0, -90)
        path.lineTo(x + r, y + h)
        path.arcTo(QRectF(x, y + h - 2 * r, 2 * r, 2 * r), 270, -90)
        path.closeSubpath()

    def apply_shape_position(self):
        """Çentikte ada ekranın en üstüne yapışır; kapsülde üstten 4 piksel aşağıda durur."""
        try:
            top = self.screen().geometry().y()
            y = self.y()
            if ISLAND_SHAPE == "notch":
                if y != top:
                    self.move(self.x(), top)
            elif y <= top:
                self.move(self.x(), top + 4)
        except Exception:
            pass

    def draw_page_dots(self, p, h):
        p.setPen(Qt.PenStyle.NoPen)
        for i, name in enumerate(PAGES):
            p.setBrush(QColor(255, 255, 255, 230 if self.page == name else 80))
            p.drawEllipse(QPointF(W / 2 - 12 + i * 12, h - 7), 2.5, 2.5)

    def draw_apps(self, p, x1, x2, h):
        p.setPen(Qt.PenStyle.NoPen)
        for i, sc in enumerate(self.shortcuts):
            r = self.app_rect(i)
            hot = (i == self._hover_app)
            p.setBrush(QColor(255, 255, 255, 44 if hot else 14))
            p.drawRoundedRect(r.adjusted(-5, -5, 5, 5), 10, 10)
            base_op = p.opacity()
            if i == self._launch_i:                    # tıklandı: açılıyor
                p.setOpacity(base_op * 0.4)
            p.drawPixmap(r.topLeft(), self.get_icon(sc["path"]))
            p.setOpacity(base_op)
        if len(self.shortcuts) < MAX_APPS:           # artı kutusu
            i = len(self.shortcuts)
            r = self.app_rect(i)
            hot = (i == self._hover_app)
            pen = QPen(QColor(255, 255, 255, 120 if hot else 60), 1.2)
            pen.setStyle(Qt.PenStyle.DashLine)
            p.setPen(pen)
            p.setBrush(QColor(255, 255, 255, 30 if hot else 0))
            p.drawRoundedRect(r.adjusted(-5, -5, 5, 5), 10, 10)
            T.draw_icon(p, "plus", r.center().x(), r.center().y(), 14,
                        T.INK if hot else T.INK_2, 1.8)
        if not self.shortcuts:
            r = self.app_rect(0)
            self.text(p, r.right() + 18, r.center().y() - 7, "Uygulama ekle",
                      self.f_n_title, "#ffffff", "w")
            self.text(p, r.right() + 18, r.center().y() + 10,
                      "Artıya tıkla ya da bir programı buraya sürükle", self.f_tiny, T.INK_2, "w")

    def draw_sys(self, p, x1, x2, h):
        if not HAS_PSUTIL:
            self.text(p, W / 2, h / 2, "Sistem durumu için: pip install psutil",
                      self.f_artist, T.BAD, "c")
            return
        d = self.sysw.data
        cw = 168
        c1 = x1 + 24
        c2 = x2 - 24 - cw
        ink = QColor(T.ICE)

        def bar(cx, y, label, pct):
            self.text(p, cx, y, label, self.f_sys_label, T.INK_2, "w")
            self.text(p, cx + cw, y, f"%{int(pct)}", self.f_sys_val, "#ffffff", "e")
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(255, 255, 255, 34))
            p.drawRoundedRect(QRectF(cx, y + 12, cw, 4), 2, 2)
            fw = clamp01(pct / 100) * cw
            if fw > 0:
                p.setBrush(T.BAD if pct > 95 else T.WARN if pct > 85 else ink)
                p.drawRoundedRect(QRectF(cx, y + 12, fw, 4), 2, 2)

        bar(c1, 20, "İşlemci", d["cpu"])
        bar(c2, 20, "Bellek", d["ram"])
        bar(c1, 62, "Disk etkinliği" if d.get("disk_activity") else "Depolama", d["disk"])
        self.text(p, c2, 62, "Ağ", self.f_sys_label, T.INK_2, "w")
        self.text(p, c2, 82, f"↓ {fmt_bits(d['down'])}", self.f_sys_val, "#ffffff", "w")
        self.text(p, c2 + cw / 2 + 6, 82, f"↑ {fmt_bits(d['up'])}", self.f_sys_val, "#ffffff", "w")

    def draw_charging_fx(self, p, x1, x2, w, h, rad):
        """Şarj takılınca: camın içinden soldan sağa geçen yumuşak yeşil ışık (ada dışına taşmaz)."""
        t = self.charge_phase
        op = math.sin(t * math.pi)
        if op <= 0.01:
            return
        cx = x1 + w * t
        g = QLinearGradient(cx - w * 0.6, 0, cx + w * 0.2, 0)
        c = QColor(T.OK)
        c0 = QColor(c)
        c0.setAlpha(0)
        c1 = QColor(c)
        c1.setAlpha(int(110 * op))
        g.setColorAt(0.0, c0)
        g.setColorAt(0.8, c1)
        g.setColorAt(1.0, c0)
        p.fillRect(QRectF(x1, 0, w, h), QBrush(g))

    def draw_border(self, p, path):
        p.setClipping(False)
        T.paint_glass_edge(p, path, QRectF(0, 0, W, self.h))

    def draw_notification(self, p, x1, x2, h):
        n = self.notif_cur
        app = n["app"] or "Bildirim"
        cy = h / 2
        ic = NOTIF_ICON
        ix, iy = x1 + 14, cy - ic / 2
        if self.notif_photo:                      # profil fotoğrafı + köşede küçük logo
            p.drawPixmap(QPointF(ix, iy), self.notif_photo)
            if self.notif_logo:
                p.setPen(Qt.PenStyle.NoPen)
                p.setBrush(QColor(18, 22, 30))
                p.drawRoundedRect(QRectF(ix + ic - 19.5, iy + ic - 19.5, 23, 23), 7, 7)
                p.drawPixmap(QPointF(ix + ic - 18, iy + ic - 18), self.notif_logo)
        elif self.notif_logo:                     # sadece uygulama logosu
            p.drawPixmap(QPointF(ix, iy), self.notif_logo)
        else:                                     # hiçbiri yoksa harfli buz mavisi kare
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(T.ICE_DEEP))
            p.drawRoundedRect(QRectF(ix, iy, ic, ic), 13, 13)
            self.text(p, ix + ic / 2, cy, app[:1].upper(), self.f_letter, "#ffffff", "c")
        tx = ix + ic + 14
        mw = x2 - 18 - tx
        self.text(p, tx, h * 0.25, app, self.f_n_app, T.INK_2, "w", mw)
        self.text(p, tx, h * 0.50, n["title"], self.f_n_title, "#ffffff", "w", mw)
        self.text(p, tx, h * 0.75, n["body"], self.f_n_body, QColor(255, 255, 255, 210), "w", mw)

    # --- görev çubuğundan açma (WM_COPYDATA, dwData=2: sayfa adı) ---
    def nativeEvent(self, event_type, message):
        try:
            if event_type == b"windows_generic_MSG":
                msg = ctypes.wintypes.MSG.from_address(int(message))
                if msg.message == 0x004A:
                    class _CDS(ctypes.Structure):
                        _fields_ = [("dwData", ctypes.c_size_t), ("cbData", ctypes.c_uint32),
                                    ("lpData", ctypes.c_void_p)]
                    cds = _CDS.from_address(msg.lParam)
                    if cds.dwData == 2:
                        page = ctypes.string_at(cds.lpData, cds.cbData).decode("utf-8", "replace")
                        QTimer.singleShot(0, lambda: self.pin_open(page))
                        return True, 1
        except Exception as e:
            print("Çubuk mesajı okunamadı:", e)
        return False, 0          # not: super().nativeEvent bu PyQt6 sürümünde çöküyor

    def pin_open(self, page):
        t, last = self._unpin_at
        if self.pinned == page or (last == page and time.time() - t < 0.5):
            self.unpin()                             # aynı düğmeye yeniden basıldı: kapat
            self._unpin_at = (0.0, None)
            return
        if page not in ALL_PAGES:
            return
        self.pinned = page
        self.notif_cur = None
        if self.page != page:
            self.set_page(page)
        self.expanded = True
        self.set_target(self.page_size())
        self.update()

    def unpin(self):
        if self.pinned:
            self._unpin_at = (time.time(), self.pinned)
        self.pinned = None

    def check_unpin(self, inside):
        """Ada dışına tıklanınca ya da Esc'ye basılınca çubuktan açılan sayfayı kapat."""
        if not self.pinned or self._quick_dialog is not None:
            return
        ks = ctypes.windll.user32.GetAsyncKeyState
        if (ks(0x01) & 0x8000 or ks(0x02) & 0x8000) and not inside:
            self.unpin()
        elif ks(0x1B) & 0x8000:
            self.unpin()

    # --- fare ---
    def mousePressEvent(self, e):
        if e.button() == Qt.MouseButton.LeftButton:     # tıklama mı sürükleme mi: bırakınca belli olur
            if self.slider_press(e):
                return
            self._press = (e.globalPosition(), self.pos())
            self._dragging = False
            return
        self.handle_click(e)

    def mouseMoveEvent(self, e):
        if self._slider is not None and (e.buttons() & Qt.MouseButton.LeftButton):
            self.slider_move(e)
            return
        if self._press is None or not (e.buttons() & Qt.MouseButton.LeftButton):
            return
        gp0, pos0 = self._press
        d = e.globalPosition() - gp0
        if not self._dragging and (abs(d.x()) > 6 or abs(d.y()) > 6):
            self._dragging = True
        if self._dragging:
            self.move_clamped(pos0.x() + int(d.x()), pos0.y() + int(d.y()))

    def mouseReleaseEvent(self, e):
        if self._slider is not None and e.button() == Qt.MouseButton.LeftButton:
            self.slider_release(e)
            return
        if e.button() != Qt.MouseButton.LeftButton or self._press is None:
            return
        was_drag = self._dragging
        self._press = None
        self._dragging = False
        if was_drag:
            self.save_prefs()
        else:
            self.handle_click(e)

    def handle_click(self, e):
        if (e.button() == Qt.MouseButton.RightButton and self.expanded
                and self.page in ("pomo", "clip")):
            i = self.row_at(e.position())
            if self.page == "pomo" and 0 <= i < len(self.notes):
                m = QMenu(self)
                act = m.addAction("Notu sil")
                if m.exec(e.globalPosition().toPoint()) == act:
                    del self.notes[i]
                    save_json(NOTES_PATH, self.notes)
                    self.update()
                return
            if self.page == "clip":
                m = QMenu(self)
                one = m.addAction("Bunu sil") if 0 <= i < len(self.clips) else None
                allc = m.addAction("Geçmişi temizle")
                ch = m.exec(e.globalPosition().toPoint())
                if ch is not None and ch == allc:
                    self.clips.clear()
                elif one is not None and ch == one:
                    del self.clips[i]
                self.update()
                return
        if e.button() == Qt.MouseButton.RightButton:
            idx = self.app_at(e.position())
            m = QMenu(self)
            rem = (m.addAction(f"“{self.shortcuts[idx]['name']}” kaldır")
                   if 0 <= idx < len(self.shortcuts) else None)
            add = m.addAction("Uygulama ekle…")
            m.addSeparator()
            settings_act = m.addAction("Ayarlar…")
            reset_pos = m.addAction("Konumu sıfırla")
            hide_act = m.addAction("Tam ekranda gizle")
            hide_act.setCheckable(True)
            hide_act.setChecked(self.autohide)
            m.addSeparator()
            quit_ = m.addAction("Çıkış")
            chosen = m.exec(e.globalPosition().toPoint())
            if chosen is None:
                return
            if chosen == settings_act:
                self.open_settings()
            elif chosen == reset_pos:
                self.reset_position()
            elif chosen == hide_act:
                self.autohide = hide_act.isChecked()
                self.save_prefs()
                if not self.autohide and not self.isVisible():
                    self.show()
            elif chosen == quit_:
                QApplication.quit()
            elif chosen == add:
                self.pick_shortcut()
            elif rem is not None and chosen == rem:
                self.remove_shortcut(idx)
            return
        if self.notif_cur:                 # bildirime tıkla: uygulamasını aç ve kapat
            if e.button() == Qt.MouseButton.LeftButton:
                self.open_notif_app(self.notif_cur)
            self.notif_cur = None
            self.update()
            return
        info = self.media.info
        x, y = e.position().x(), e.position().y()
        if self.expanded and self.h > 60 and y < TAB_H:
            if abs(x - self.gear_center().x()) <= 16:   # sağdaki dişli: ayarlar
                self.open_settings()
                return
            for i, name in enumerate(PAGES):       # üstteki sekmelere tıkla
                if abs(x - self.tab_center(i).x()) <= 16:
                    self.set_page(name)
                    break
            return
        if self.expanded and self.h > 60 and self.page == "apps":
            i = self.app_at(e.position())
            if 0 <= i < len(self.shortcuts):
                self.launch_app(i)
            elif i == len(self.shortcuts):       # artı kutusu
                self.pick_shortcut()
            return
        if self.expanded and self.h > 60 and self.page in ("pomo", "clip"):
            self.list_page_click(e.position())
            return
        if self.expanded and self.h > 60 and self.page == "notif":
            self.notif_page_click(e.position())
            return
        if self.expanded and self.h > 60 and self.page == "quick" and self.quick_sub:
            self.quick_sub_click(e.position())
            return
        if self.expanded and self.h > 60 and self.page == "quick":
            self.quick_click(e.position())
            return
        if not (self.expanded and self.h > 60 and info["title"] and self.page == "main"):
            return
        cy = y - TAB_H
        xa, xb, wy = self.wave_geom()
        if info.get("dur") and info.get("can_seek") and abs(cy - wy) <= 10 and xa - 6 <= x <= xb + 6:
            self.media.seek(clamp01((x - xa) / (xb - xa)) * info["dur"])   # çizgiye tıkla: sar
            self.update()
            return
        if abs(cy - 42) > 20:
            return
        x2 = (W + self.w) / 2
        for cx, name in ((x2 - 124, "prev"), (x2 - 77, "toggle"), (x2 - 30, "next")):
            if abs(x - cx) <= 22:
                if (name == "prev" and not info["can_prev"]) or \
                        (name == "next" and not info["can_next"]):
                    return          # bu video/uygulama o komutu sunmuyor
                self.media.command(name)
                self.update()
                return

    # --- sayfa değiştirme (ana / sistem durumu / uygulamalar) ---
    def toggle_page(self):
        self.set_page(PAGES[(PAGES.index(self.page) + 1) % len(PAGES)])

    def set_page(self, page):
        if page == self.page:
            return
        self.quick_sub = None
        self.page = page
        self.page_a = 0.0
        self.page_anim.stop()
        self.page_anim.start()
        self.update()

    def on_page_anim(self, v):
        self.page_a = float(v)
        self.update()

    def wheelEvent(self, e):
        if self.page == "notif" and self.expanded:
            step = -1 if e.angleDelta().y() > 0 else 1
            self.notif_scroll = max(0, min(self.notif_scroll + step, len(self.notif_items()) - self.N_ROWS))
            self.update()
            e.accept()
            return
        if self.page == "quick" and self.quick_sub and self.expanded:
            n = len(self.quick_sub_items())
            step = -1 if e.angleDelta().y() > 0 else 1
            self.quick_scroll = max(0, min(self.quick_scroll + step, n - self.SUB_ROWS))
            self.update()
            e.accept()
            return
        if self.page == "pomo" and self.expanded and self.notes_wheel(e):
            e.accept()
            return
        now = time.perf_counter()
        if (self.expanded and not self.notif_cur and not self.charging
                and now - self._last_wheel > 0.4):
            self._last_wheel = now
            self.toggle_page()
        e.accept()

    # --- şarj animasyonu ---
    def start_charging(self):
        self.charging = True
        self.charge_phase = 0.0
        self.charge_anim.stop()
        self.charge_anim.start()
        self.update()

    def on_charge_anim(self, v):
        self.charge_phase = float(v)
        self.update()

    def end_charging(self):
        self.charging = False
        self.charge_phase = 0.0
        self.update()

    # --- animasyon ---
    def on_anim(self, v):
        self.w, self.h = v.width(), v.height()
        self.update()

    def set_target(self, size, ms=None, curve=None):
        self.tw, self.th = size
        self.anim.stop()
        self.anim.setDuration(int(ms or DURATION * 1000))
        self.anim.setEasingCurve(curve or QEasingCurve.Type.OutCubic)
        self.anim.setStartValue(QSizeF(self.w, self.h))
        self.anim.setEndValue(QSizeF(size[0], size[1]))
        self.anim.start()

    # --- fare takibi, bildirim kuyruğu ---
    def step_accent(self):
        """Rengi yumuşakça yeni hedefe kaydırır."""
        tgt = self.accent_target
        goal_a = 1.0 if tgt is not None else 0.0
        changed = False
        if tgt is not None:
            t = [tgt.red(), tgt.green(), tgt.blue()]
            if self.acc_a < 0.02:                 # görünmezken doğrudan ayarla
                self.acc = [float(v) for v in t]
            for i in range(3):
                d = t[i] - self.acc[i]
                if abs(d) > 0.5:
                    self.acc[i] += d * 0.18
                    changed = True
        da = goal_a - self.acc_a
        if abs(da) > 0.005:
            self.acc_a += da * 0.18
            changed = True
        if changed:
            self.update()

    def poll(self):
        self.apply_shape_position()
        self.build_art()
        self.step_accent()
        self.extras_tick()
        now = time.perf_counter()

        info = self.media.info
        sig = (info["title"], info["artist"], info["playing"],
               info["can_prev"], info["can_next"])
        if sig != self._media_sig:
            self._media_sig = sig
            self.update()
        # müzik sayfası açıkken dalgalı ilerleme çizgisi akar; küçük haldeki çubuklar yavaşça oynar
        if info["title"] and info["playing"] and not self.notif_cur and self.isVisible():
            if self.expanded and self.page == "main" and self.h > 60:
                if now - getattr(self, "_wave_t", 0.0) > 0.05:     # dalga ~20 kare/sn
                    self._wave_t = now
                    self.update()
            elif not self.expanded and now - getattr(self, "_eq_t", 0.0) > 0.25:
                self._eq_t = now
                self.update()
        big = self.expanded and self.h > 60
        vol_on = big and self.page in ("vol", "quick")
        quick_on = big and self.page == "quick"
        if quick_on != self.quick.active:
            self.quick.active = quick_on
            if quick_on:
                self.quick.wake.set()
        if big and self.page == "notif":
            mp = QPointF(self.mapFromGlobal(QCursor.pos()))
            key = (self.notifs.version, len(self.notifs.history), int(mp.x()) // 6, int(mp.y()) // 6)
            if key != getattr(self, "_notif_seen", None):
                self._notif_seen = key
                self.update()
        seen = (self.quick.data, self.quick.lists, self.quick.connecting, self.quick.results)
        if quick_on and seen != getattr(self, "_quick_seen", None):
            self._quick_seen = seen                        # arka planda gelen durum: yeniden çiz
            self.update()
        if quick_on and self.quick_sub:
            every = 10.0 if self.quick_sub == "wifi" else 4.0
            if time.time() - self.quick.list_at.get(self.quick_sub, 0) > every:
                self.quick.fetch(self.quick_sub)
            mp = QPointF(self.mapFromGlobal(QCursor.pos()))
            hv = next((i for i in range(len(self.quick_sub_items()))
                       if self.quick_row_rect(i).contains(QPointF(mp.x(), mp.y() - TAB_H))), -1)
            if hv != getattr(self, "_quick_hover", -1):
                self._quick_hover = hv                     # satır vurgusu
                self.update()
        sys_on = big and self.page == "sys"
        if vol_on != self.vol.active:
            self.vol.active = vol_on
            if vol_on:
                self.vol.wake.set()
        if sys_on != self.sysw.active:
            self.sysw.active = sys_on
            if sys_on:
                self.sysw.wake.set()

        try:
            self.sysw.charge_events.get_nowait()
            if not self.charging:
                self.start_charging()
        except queue.Empty:
            pass

        if self.notif_cur and now > self.notif_until:
            self.notif_cur = None
        if not self.notif_cur and self.greet is None:
            try:
                self.show_notification(self.notifs.queue.get_nowait(), now)
            except queue.Empty:
                pass

        pos = QCursor.pos()
        geo = self.geometry()
        if self.greet is not None:
            bw, bh = GREET
        elif self.notif_cur:
            bw, bh = NOTIF
        elif self.charging:
            bw, bh = CHARGE
        elif self.expanded:
            bw, bh = self.page_size()
        else:
            bw, bh = self.small_size()
        left = geo.x() + (W - bw) / 2
        top = geo.y()
        inside = left <= pos.x() <= left + bw and top <= pos.y() <= top + bh

        if self.greet is not None and inside:
            self.end_greet(fast=True)                      # fare geldi: selamlamayı kes, adayı aç
        if self.greet is not None:
            want = (self.tw, self.th)
        elif self.notif_cur:
            if inside:                      # fare üstündeyken bildirim biraz daha kalsın
                self.notif_until = max(self.notif_until, now + 1.5)
            want = NOTIF
        elif self.charging:
            want = CHARGE
        else:
            inside = inside or self._slider is not None     # kaydırıcıyı tutarken ada açık kalsın
            inside = inside or self._quick_dialog is not None   # şifre sorulurken de açık kalsın
            self.check_unpin(inside)
            inside = inside or self.pinned is not None          # çubuktan açıldıysa açık kalsın
            self.expanded = inside
            if not inside and self.page != "main":
                self.set_page("main")
            want = self.page_size() if inside else self.small_size()

        if (self.tw, self.th) != want:
            self.set_target(want)
        if self.notif_cur is not self._shown_notif:
            self._shown_notif = self.notif_cur
            self.update()

        if self._launch_i >= 0 and now > self._launch_until:
            self._launch_i = -1
            self.update()

        # uygulama ikonunun üstüne gelince vurgula
        hv = self.app_at(QPointF(self.mapFromGlobal(pos))) if self.expanded else -1
        if hv != self._hover_app:
            self._hover_app = hv
            self.update()

        hr = self.row_at(QPointF(self.mapFromGlobal(pos))) if self.expanded else -1
        if hr != self._hover_row:
            self._hover_row = hr
            self.update()

        # boştayken (küçük, hareketsiz) daha seyrek uyan; fare gelince hemen hızlan
        busy = (self.expanded or self.notif_cur or self.charging
                or (self.tw, self.th) != (round(self.w), round(self.h)))
        iv = 30 if busy else 60
        if self.poll_timer.interval() != iv:
            self.poll_timer.setInterval(iv)


if __name__ == "__main__":
    app = QApplication(sys.argv)
    app.setQuitOnLastWindowClosed(False)   # liste penceresi kapanınca ada kapanmasın
    island = Island()
    island.show()
    sys.exit(app.exec())