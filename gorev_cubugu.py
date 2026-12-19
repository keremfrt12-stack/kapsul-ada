# Dinamik Ada v1.1
"""Dinamik Ada görev çubuğu: ekranın altında yüzen, adayla aynı buzlu camdan görev çubuğu.

Çalıştırma:   python gorev_cubugu.py   (ya da Ayarlar > Görev çubuğu > Başlat)

- Başlat düğmesi Windows Başlat menüsünü açar.
- Sabitlenen uygulamalar ve açık pencereler simge olarak görünür; tıklayınca öne gelir / küçülür.
  Sağ tık: sabitle / sabitlemeyi kaldır / yeni pencere / kapat.
- Çalan şarkı varsa kapağı ve oynat/duraklat düğmesi görünür.
- Ağ ve ses simgeleri Windows hızlı ayarlarını, saat bildirim merkezini açar.
- "Windows görev çubuğunu gizle" ayarı açıksa Windows'un kendi çubuğu gizlenir; bu uygulama
  kapanınca geri gelir.
Sabitlenenler gorev_sabit.json dosyasına yazılır.
"""
import atexit
import ctypes
import glob
import json
import os
import re
import subprocess
import sys
import time
from ctypes import wintypes
from datetime import datetime

from PyQt6.QtCore import QEasingCurve, QFileInfo, QPoint, QPointF, QRectF, QSize, Qt, QTimer, QVariantAnimation
from PyQt6.QtGui import QColor, QCursor, QFont, QFontMetrics, QImage, QPainter, QPainterPath, QPen, QPixmap
from PyQt6.QtWidgets import QApplication, QFileIconProvider, QMenu, QToolTip, QWidget

import ada_tema as T

try:
    import psutil
except Exception:
    psutil = None

class _LazyIsland:
    """island_qt ağır (winrt, asyncio, ssl): görev çubuğu önce çizilsin, ada modülü ilk
    gerçekten gerektiğinde yüklensin. Açılışta disk yoğunken bu birkaç saniye kazandırır."""
    _mod = None
    _failed = False

    def loaded(self):
        return _LazyIsland._mod is not None

    def __getattr__(self, name):
        if _LazyIsland._mod is None:
            import island_qt
            _LazyIsland._mod = island_qt
        return getattr(_LazyIsland._mod, name)


import importlib.util as _ilu
HAS_MEDIA = _ilu.find_spec("island_qt") is not None     # medya bilgisi adanın izleyicisinden
ISL = _LazyIsland() if HAS_MEDIA else None

HERE = T.app_dir()
PREFS_PATH = os.path.join(HERE, "ada_ayar.json")
PINS_PATH = os.path.join(HERE, "gorev_sabit.json")

BAR_H = 52            # çubuğun yüksekliği
MARGIN = 10           # ekranın altından boşluk
RADIUS = 16
PAD = 8
BAT_W = 58                       # pil simgesi + yüzde
PITCH = 46            # simgeler arası
ICON = 28             # uygulama simgesi boyutu
WIN_H = BAR_H + MARGIN + 4

user32 = ctypes.windll.user32
dwmapi = ctypes.windll.dwmapi
kernel32 = ctypes.windll.kernel32

GWL_EXSTYLE = -20
WS_EX_TOOLWINDOW = 0x00000080
WS_EX_APPWINDOW = 0x00040000
GW_OWNER = 4
SW_RESTORE, SW_MINIMIZE, SW_HIDE, SW_SHOW = 9, 6, 0, 5
WM_CLOSE = 0x0010
WM_GETICON = 0x007F
GCLP_HICON = -14
VK_LWIN, VK_MENU = 0x5B, 0x12
KEYUP = 0x0002

SKIP_EXE = {"textinputhost.exe", "shellexperiencehost.exe", "searchhost.exe",
            "startmenuexperiencehost.exe", "lockapp.exe", "systemsettingsbroker.exe"}


def load_json(path, default):
    return T.load_json(path, default)


def save_json(path, data):
    try:
        tmp = path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(data, f, ensure_ascii=False, indent=2)
        os.replace(tmp, path)
    except Exception as e:
        print("Kaydedilemedi:", path, e)


def update_prefs(**kw):
    T.update_json(PREFS_PATH, **kw)


# ------------------------- pencereler -------------------------
def window_title(h):
    n = user32.GetWindowTextLengthW(h)
    if n <= 0:
        return ""
    buf = ctypes.create_unicode_buffer(n + 1)
    user32.GetWindowTextW(h, buf, n + 1)
    return buf.value


def is_cloaked(h):
    val = ctypes.c_int(0)
    try:
        dwmapi.DwmGetWindowAttribute(h, 14, ctypes.byref(val), ctypes.sizeof(val))
    except Exception:
        return False
    return val.value != 0


def window_pid(h):
    pid = wintypes.DWORD()
    user32.GetWindowThreadProcessId(h, ctypes.byref(pid))
    return pid.value


_exe_cache = {}


def pid_exe(pid):
    if pid in _exe_cache:
        return _exe_cache[pid]
    exe = ""
    try:
        if psutil:
            exe = psutil.Process(pid).exe()
    except Exception:
        exe = ""
    _exe_cache[pid] = exe
    return exe


def list_windows(own):
    """Görev çubuğunda görünmesi gereken üst düzey pencereler: [(hwnd, exe, başlık)]."""
    out = []

    @ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    def cb(h, _):
        try:
            if h in own or not user32.IsWindowVisible(h):
                return True
            ex = user32.GetWindowLongW(h, GWL_EXSTYLE)
            owner = user32.GetWindow(h, GW_OWNER)
            if (ex & WS_EX_TOOLWINDOW) and not (ex & WS_EX_APPWINDOW):
                return True
            if owner and not (ex & WS_EX_APPWINDOW):
                return True
            title = window_title(h)
            if not title or is_cloaked(h):
                return True
            exe = pid_exe(window_pid(h))
            if os.path.basename(exe).lower() in SKIP_EXE:
                return True
            out.append((int(h), exe, title))
        except Exception:
            pass
        return True

    user32.EnumWindows(cb, 0)
    return out


def bring_front(h):
    """Pencereyi öne getirir (Windows'un ön plan kilidini Alt tuşuyla aşar)."""
    if user32.IsIconic(h):
        user32.ShowWindow(h, SW_RESTORE)
    user32.keybd_event(VK_MENU, 0, 0, 0)
    user32.keybd_event(VK_MENU, 0, KEYUP, 0)
    user32.SetForegroundWindow(h)


def send_keys(*vks):
    for vk in vks:
        user32.keybd_event(vk, 0, 0, 0)
    for vk in reversed(vks):
        user32.keybd_event(vk, 0, KEYUP, 0)


def window_icon(h):
    """Pencerenin kendi simgesi (UWP uygulamaları için exe simgesi işe yaramaz)."""
    try:
        res = ctypes.c_size_t(0)
        user32.SendMessageTimeoutW(h, WM_GETICON, 1, 0, 0x0002, 120, ctypes.byref(res))
        hicon = res.value
        if not hicon:
            fn = getattr(user32, "GetClassLongPtrW", user32.GetClassLongW)
            hicon = fn(h, GCLP_HICON)
        if hicon:
            img = QImage.fromHICON(hicon)
            if not img.isNull():
                return QPixmap.fromImage(img)
    except Exception:
        pass
    return None


def package_logo(exe, want_px=48):
    """Microsoft Store (paketli) uygulamanın kendi logosu. exe simgesi bunlarda düz kare çıkar.
    Paket klasöründeki AppxManifest.xml'den logo adını okur, en uygun boyuttaki
    'unplated' (zeminsiz) sürümü seçer. Bulamazsa None."""
    low = exe.lower()
    key = "\\windowsapps\\"
    i = low.find(key)
    if i < 0:
        return None
    root = exe[:i + len(key)] + exe[i + len(key):].split("\\")[0]
    try:
        with open(os.path.join(root, "AppxManifest.xml"), encoding="utf-8", errors="ignore") as f:
            man = f.read()
    except Exception:
        return None
    m = re.search(r'Square44x44Logo="([^"]+)"', man) or re.search(r"<Logo>([^<]+)</Logo>", man)
    if not m:
        return None
    base = os.path.join(root, m.group(1).replace("/", "\\"))
    stem = os.path.splitext(base)[0]
    best, best_score = None, None
    for f in glob.glob(glob.escape(stem) + "*.png"):
        name = os.path.basename(f).lower()
        if "lightunplated" in name or "theme-light" in name or "contrast" in name:
            continue
        mt = re.search(r"targetsize-(\d+)", name)
        size = int(mt.group(1)) if mt else (88 if "scale-200" in name else 44)
        score = (0 if "unplated" in name else 1,             # önce zeminsiz
                 0 if size >= want_px else 1,                # yeterince büyük
                 abs(size - want_px))
        if best_score is None or score < best_score:
            best, best_score = f, score
    return best


# ------------------------- Windows görev çubuğu -------------------------
_native_hidden = False


def native_bars():
    out = []
    h = user32.FindWindowW("Shell_TrayWnd", None)
    if h:
        out.append(h)
    prev = 0
    while True:
        prev = user32.FindWindowExW(None, prev, "Shell_SecondaryTrayWnd", None)
        if not prev:
            break
        out.append(prev)
    return out


class _APPBARDATA(ctypes.Structure):
    _fields_ = [("cbSize", wintypes.DWORD), ("hWnd", wintypes.HWND),
                ("uCallbackMessage", wintypes.UINT), ("uEdge", wintypes.UINT),
                ("rc", wintypes.RECT), ("lParam", wintypes.LPARAM)]


_saved_abstate = None


def _appbar_state(new=None):
    """Windows görev çubuğunun kendi 'otomatik gizle' durumu. new verilirse ayarlar."""
    abd = _APPBARDATA()
    abd.cbSize = ctypes.sizeof(abd)
    abd.hWnd = user32.FindWindowW("Shell_TrayWnd", None)
    shell32 = ctypes.windll.shell32
    shell32.SHAppBarMessage.restype = ctypes.c_size_t
    if new is None:
        return int(shell32.SHAppBarMessage(4, ctypes.byref(abd)))      # ABM_GETSTATE
    abd.lParam = new
    shell32.SHAppBarMessage(10, ctypes.byref(abd))                      # ABM_SETSTATE
    return new


def set_native_hidden(hide):
    """Windows çubuğunu gizler. Kendi 'otomatik gizle' moduna alınır ki ekranın altını boş
    bırakmasın; eski ayarı kapanışta geri yüklenir."""
    global _native_hidden, _saved_abstate
    if hide == _native_hidden:
        return
    try:
        if hide:
            # Orijinal durum dosyada saklanır: uygulama zorla kapansa bile bir sonraki kapanışta
            # yarım kalmış "otomatik gizle" değil, kullanıcının asıl ayarı geri yüklenir.
            d = load_json(PREFS_PATH, {})
            orig = d.get("native_tb_state") if isinstance(d, dict) else None
            if not isinstance(orig, int):
                orig = _appbar_state()
                update_prefs(native_tb_state=orig)
            _saved_abstate = orig
            if not (_appbar_state() & 0x1):     # zaten "otomatik gizle"deyse Gezgin'i bekletme
                _appbar_state(orig | 0x1)                               # ABS_AUTOHIDE
        else:
            if _saved_abstate is not None:
                _appbar_state(_saved_abstate)
            _saved_abstate = None
            update_prefs(native_tb_state=None)
    except Exception as e:
        print("Windows çubuğu durumu değiştirilemedi:", e)
    for h in native_bars():
        user32.ShowWindow(h, SW_HIDE if hide else SW_SHOW)
    if not hide:                                   # Explorer durum değişikliğini işlerken bir kez daha göster
        time.sleep(0.3)
        for h in native_bars():
            user32.ShowWindow(h, SW_SHOW)
    _native_hidden = hide


def enforce_native_hidden():
    """Fare alta gelince Windows kendi çubuğunu yeniden gösterir: hemen tekrar gizle."""
    if _native_hidden:
        for h in native_bars():
            if user32.IsWindowVisible(h):
                user32.ShowWindow(h, SW_HIDE)


class _RECT(ctypes.Structure):
    _fields_ = [("left", ctypes.c_long), ("top", ctypes.c_long),
                ("right", ctypes.c_long), ("bottom", ctypes.c_long)]


_saved_workarea = None


def set_full_workarea(on, screen_px=None):
    """Otomatik gizlemede büyütülen pencereler ekranın altına kadar insin (Windows çubuğunun
    boş bıraktığı yer kalmasın). Kapatınca eski çalışma alanı geri yüklenir."""
    global _saved_workarea
    SPI_GETWORKAREA, SPI_SETWORKAREA, SPIF = 0x30, 0x2F, 0x02
    try:
        if on and _saved_workarea is None and screen_px:
            r = _RECT()
            user32.SystemParametersInfoW(SPI_GETWORKAREA, 0, ctypes.byref(r), 0)
            _saved_workarea = (r.left, r.top, r.right, r.bottom)
            full = _RECT(*screen_px)
            user32.SystemParametersInfoW(SPI_SETWORKAREA, 0, ctypes.byref(full), SPIF)
        elif not on and _saved_workarea is not None:
            r = _RECT(*_saved_workarea)
            user32.SystemParametersInfoW(SPI_SETWORKAREA, 0, ctypes.byref(r), SPIF)
            _saved_workarea = None
    except Exception as e:
        print("Çalışma alanı ayarlanamadı:", e)


@atexit.register
def _restore_native():
    set_full_workarea(False)
    if _native_hidden:
        set_native_hidden(False)


SHELL_CLASSES = {"Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"}
SHELL_EXE = {"startmenuexperiencehost.exe", "searchhost.exe", "shellexperiencehost.exe",
             "searchapp.exe"}


# --- Windows'un "gizli simgeler" paneli -------------------------------------------------
# Windows 11 başka uygulamaların tepsi simgelerini okumaya izin vermiyor. Ama kendi çubuğu
# gizliyken bile "Gizli simgeleri göster" düğmesine UI Automation ile basılabiliyor: panel tek
# başına açılır, Windows çubuğu gizli kalır; biz de paneli kendi ⌃ düğmemizin üstüne taşırız.
_uia = None
_chev_cond = None


def _uia_client():
    global _uia, _chev_cond
    if _uia is None:
        import comtypes.client
        try:
            from comtypes.gen import UIAutomationClient as U
        except ImportError:
            comtypes.client.GetModule("UIAutomationCore.dll")
            from comtypes.gen import UIAutomationClient as U
        _uia = (comtypes.client.CreateObject(U.CUIAutomation, interface=U.IUIAutomation), U)
        uia = _uia[0]
        # dilden bağımsız: ⌃ düğmesi "SystemTrayIcon" kimlikli tek NormalButton
        _chev_cond = uia.CreateAndCondition(
            uia.CreatePropertyCondition(U.UIA_AutomationIdPropertyId, "SystemTrayIcon"),
            uia.CreatePropertyCondition(U.UIA_ClassNamePropertyId, "SystemTray.NormalButton"))
    return _uia


def overflow_window():
    return user32.FindWindowW("TopLevelWindowForOverflowXamlIsland", None) or 0


def overflow_visible():
    h = overflow_window()
    return bool(h and user32.IsWindowVisible(h))


def toggle_tray_overflow():
    """Windows'un gizli simgeler panelini aç/kapat. Başarısızsa False."""
    try:
        uia, U = _uia_client()
        tray = user32.FindWindowW("Shell_TrayWnd", None)
        bridge = user32.FindWindowExW(tray, None, "Windows.UI.Composition.DesktopWindowContentBridge", None)
        if not bridge:
            return False
        btn = uia.ElementFromHandle(bridge).FindFirst(U.TreeScope_Descendants, _chev_cond)
        if not btn:
            return False
        btn.GetCurrentPattern(U.UIA_InvokePatternId).QueryInterface(U.IUIAutomationInvokePattern).Invoke()
        return True
    except Exception as e:
        print("Gizli simgeler paneli açılamadı:", e)
        return False


class SYSTEM_POWER_STATUS(ctypes.Structure):
    _fields_ = [("ACLineStatus", ctypes.c_ubyte), ("BatteryFlag", ctypes.c_ubyte),
                ("BatteryLifePercent", ctypes.c_ubyte), ("SystemStatusFlag", ctypes.c_ubyte),
                ("BatteryLifeTime", wintypes.DWORD), ("BatteryFullLifeTime", wintypes.DWORD)]


def battery():
    """(yüzde, şarjda mı, kalan saniye ya da None); pil yoksa None. Ucuz bir sistem çağrısı."""
    s = SYSTEM_POWER_STATUS()
    if not ctypes.windll.kernel32.GetSystemPowerStatus(ctypes.byref(s)):
        return None
    if s.BatteryFlag & 128 or s.BatteryLifePercent == 255:      # pil yok / bilinmiyor
        return None
    left = None if s.BatteryLifeTime == 0xFFFFFFFF else int(s.BatteryLifeTime)
    return int(s.BatteryLifePercent), s.ACLineStatus == 1, left


def window_class(h):
    buf = ctypes.create_unicode_buffer(256)
    user32.GetClassNameW(h, buf, 256)
    return buf.value


# ------------------------- çubuk -------------------------
class Taskbar(QWidget):
    def __init__(self, media=None, embedded=False):
        """media: adanın MediaWatcher'ı (aynı süreçte çalışırken ikinci izleyici açılmasın).
        embedded: Dinamik Ada uygulamasının içinde; kapanınca uygulamayı değil yalnızca çubuğu kapatır."""
        super().__init__()
        self.setWindowTitle("DinamikAda.GorevCubugu")     # hızlı başlatıcı bu pencereyi bekler
        self.embedded = embedded
        self.setWindowFlags(Qt.WindowType.FramelessWindowHint
                            | Qt.WindowType.WindowStaysOnTopHint
                            | Qt.WindowType.Tool
                            | Qt.WindowType.WindowDoesNotAcceptFocus)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating)
        self.setMouseTracking(True)
        self.provider = QFileIconProvider()
        self.icons = {}
        if not os.path.exists(PINS_PATH):          # ilk açılış: Windows'un sabitlediklerini aynen al
            save_json(PINS_PATH, T.native_pins())
        self.pins = [p for p in load_json(PINS_PATH, []) if isinstance(p, str)]
        # yol -> uygulama anahtarı. Kısayol hedefini çözmek Windows kabuğuna soruyor; açılışta
        # kabuk meşgulken yavaş, bu yüzden diskte de saklanıyor.
        self._keys_path = os.path.join(HERE, "simge_onbellek", "anahtarlar.json")
        k = load_json(self._keys_path, {})
        self._keys = k if isinstance(k, dict) else {}
        self._keys_dirty = False
        self._names = {}
        self.peeking = False                       # ⌃: Windows çubuğu geçici olarak açık
        self._peek_until = 0.0
        self.windows = []
        self.groups = []
        self.hits = []
        self.hover = None
        self.pressed = None
        self.fg = 0
        self.tint = 0.5
        self.blur = True
        self._blur_ok = False
        self._rgn_key = None
        self._prefs_mtime = 0.0
        self.f_time = T.font(10, QFont.Weight.DemiBold)
        self.f_date = T.font(8.5)
        self.media = media
        if self.media is None and HAS_MEDIA and not embedded:   # gömülüyken ana uygulama verir
            try:
                self.media = ISL.MediaWatcher()
                self.media.start()
            except Exception as e:
                print("Medya izleyici başlatılamadı:", e)
                self.media = None
        self._art_key = None
        self._art = None
        self.autohide = True
        self.off = 0.0                      # 0: görünür, 1: ekranın altına saklı
        self._hide_at = 0.0
        self._menu_open = False
        self.slide = QVariantAnimation(self)
        self.slide.setDuration(180)
        self.slide.setEasingCurve(QEasingCurve.Type.OutCubic)
        self.slide.valueChanged.connect(self._on_slide)
        self.apply_prefs()
        self.refresh()
        self.place()
        self.t_fast = QTimer(self)
        self.t_fast.timeout.connect(self.refresh)
        self.t_fast.start(1000)
        self.t_prefs = QTimer(self)
        self.t_prefs.timeout.connect(self.check_prefs)
        self.t_prefs.start(1000)
        self.t_edge = QTimer(self)                   # fare ekranın altına geldi mi (ucuz yoklama)
        self.t_edge.timeout.connect(self.check_autohide)
        self.t_edge.start(80)
        QApplication.primaryScreen().geometryChanged.connect(lambda *_: self.place())

    # --- konum ve cam ---
    def place(self):
        """Pencere yalnızca çubuk kadar geniş: her çizimde tüm ekran genişliği yeniden işlenmesin."""
        g = QApplication.primaryScreen().geometry()
        w = int(self.content_width()) + 2
        if self.width() != w or self.height() != WIN_H:
            self.setFixedSize(w, WIN_H)
        self.move(g.x() + (g.width() - w) // 2, self.y_for(self.off))
        self._rgn_key = None

    # --- otomatik gizleme ---
    def y_for(self, off):
        g = QApplication.primaryScreen().geometry()
        return int(g.y() + g.height() - WIN_H + off * (WIN_H + 2))

    def _on_slide(self, v):
        self.off = float(v)
        self.move(self.x(), self.y_for(self.off))

    def slide_to(self, target):
        if self.slide.state() == QVariantAnimation.State.Running and self.slide.endValue() == target:
            return
        if abs(self.off - target) < 0.001:
            return
        if target > 0:
            QToolTip.hideText()
            self.hover = None
        self.slide.stop()
        self.slide.setStartValue(self.off)
        self.slide.setEndValue(float(target))
        self.slide.start()

    def app_in_front(self):
        """Önde büyütülmüş ya da tam ekran bir uygulama var mı (masaüstü, Başlat menüsü, bu çubuk değil)."""
        h = user32.GetForegroundWindow()
        if not h or int(h) == int(self.winId()):
            return False
        if window_class(h) in SHELL_CLASSES:
            return False
        if os.path.basename(pid_exe(window_pid(h))).lower() in SHELL_EXE:
            return False
        if window_pid(h) == os.getpid():
            return False
        if not user32.IsWindowVisible(h) or user32.IsIconic(h):
            return False
        if user32.IsZoomed(h):                       # büyütülmüş pencere
            return True
        r = wintypes.RECT()                          # tam ekran: pencere ekranın tamamını kaplıyor
        if not user32.GetWindowRect(h, ctypes.byref(r)):
            return False
        sw, sh = user32.GetSystemMetrics(0), user32.GetSystemMetrics(1)
        return r.left <= 0 and r.top <= 0 and r.right >= sw and r.bottom >= sh

    def open_tray(self):
        """Gizli simgeler panelini aç ve bu çubuğun ⌃ düğmesinin üstüne yerleştir."""
        was_open = overflow_visible()
        if not toggle_tray_overflow():
            self.peek_native()                     # eski yol: Windows çubuğunu geçici göster
            return
        if was_open:
            return                                 # ikinci tık paneli kapatır
        self._tray_tries = 0
        QTimer.singleShot(40, self.place_overflow)

    def place_overflow(self):
        h = overflow_window()
        if not h or not user32.IsWindowVisible(h):
            self._tray_tries += 1
            if self._tray_tries == 10:             # açılmadıysa (durum karıştıysa) bir kez daha bas
                toggle_tray_overflow()
            if self._tray_tries < 25:
                QTimer.singleShot(40, self.place_overflow)
            return
        r = wintypes.RECT()
        user32.GetWindowRect(h, ctypes.byref(r))   # fiziksel piksel (süreç DPI farkında)
        w, hh = r.right - r.left, r.bottom - r.top
        dpr = self.devicePixelRatioF()
        tr = getattr(self, "_tray_rect", None)
        c = self.mapToGlobal(tr.center().toPoint()) if tr is not None else self.geometry().center()
        top = self.mapToGlobal(QPoint(0, 0)).y()
        scr = QApplication.primaryScreen().geometry()
        x = int(c.x() * dpr - w / 2)
        x = max(int(scr.left() * dpr) + 8, min(x, int(scr.right() * dpr) - w - 8))
        y = int(top * dpr - hh - 10 * dpr)
        user32.SetWindowPos(h, 0, x, y, 0, 0, 0x0001 | 0x0004 | 0x0010)   # NOSIZE|NOZORDER|NOACTIVATE
        user32.SetForegroundWindow(h)              # dışarı tıklayınca Windows kendisi kapatsın

    def peek_native(self):
        """Sistem simgeleri (OneDrive, pil, arka plan uygulamaları) Windows'un kendi çubuğunda:
        onu geçici olarak göster, bu çubuğu aşağı kaydır."""
        if not _native_hidden:
            return
        self.peeking = True
        self._peek_until = time.monotonic() + 2.0
        self._peek_prev = int(user32.GetForegroundWindow() or 0)
        for h in native_bars():
            user32.ShowWindow(h, SW_SHOW)
        self.slide_to(1.0)
        # Windows çubuğu "otomatik gizle"de: Win+B onu açar ve sistem simgeleri alanına odaklar
        QTimer.singleShot(80, lambda: send_keys(VK_LWIN, ord("B")))

    def check_peek(self):
        """Fare Windows çubuğundan ve açtığı menülerden uzaklaşınca tekrar gizle."""
        pos = QCursor.pos()
        g = QApplication.primaryScreen().geometry()
        near = pos.y() >= g.bottom() - 70
        bars = native_bars()
        shell_pid = window_pid(bars[0]) if bars else 0
        fg = user32.GetForegroundWindow()
        # gerçek bir menü / panel açık mı (taşma paneli, tepsi menüsü)? Yalnızca çubukta klavye
        # odağı olması (Win+B'nin bıraktığı) beklemek için sebep değil.
        shell_menu = (bool(fg) and window_pid(fg) == shell_pid
                      and window_class(fg) not in ("Shell_TrayWnd", "Shell_SecondaryTrayWnd"))
        now = time.monotonic()
        if near or shell_menu:
            self._peek_until = max(self._peek_until, now + 1.2)
        if now < self._peek_until:
            return
        self.peeking = False
        enforce_native_hidden()
        self._hide_at = now + 0.7
        prev = getattr(self, "_peek_prev", 0)                     # odak gizli çubukta kalmasın
        if fg and window_class(fg) in ("Shell_TrayWnd", "Shell_SecondaryTrayWnd") \
                and prev and user32.IsWindow(prev):
            bring_front(prev)

    def check_autohide(self):
        if self.peeking:
            self.check_peek()
            return
        enforce_native_hidden()
        if not self.autohide or not self.isVisible():
            if self.off > 0:
                self.slide_to(0.0)
            return
        pos = QCursor.pos()
        g = QApplication.primaryScreen().geometry()
        at_edge = pos.y() >= g.bottom() - 1 and g.left() <= pos.x() <= g.right()
        over = self.geometry().contains(pos) and self.off < 0.5
        now = time.monotonic()
        if at_edge or over or self._menu_open or overflow_visible() or not self.app_in_front():
            self._hide_at = now + 0.7                # fare ayrılınca biraz bekle
            self.slide_to(0.0)
        elif now >= self._hide_at:
            self.slide_to(1.0)

    def showEvent(self, e):
        super().showEvent(e)
        QTimer.singleShot(0, self.apply_glass)

    def apply_glass(self):
        """Cam Qt'nin yarı saydamlığıyla çizilir (akrilik bu pencerede her yeri siyaha boyuyor)."""
        hwnd = int(self.winId())
        T.set_blur_behind(hwnd, False)
        T.clear_region(hwnd)
        self._blur_ok = False
        self._rgn_key = None
        self.update()

    def bar_rect(self, win_w=None):
        w = self.content_width()
        win_w = self.width() if win_w is None else win_w
        return QRectF((win_w - w) / 2, WIN_H - MARGIN - BAR_H, w, BAR_H)

    def sync_region(self, r):
        if not self._blur_ok:
            return
        key = (int(r.x()), int(r.width()))
        if key == self._rgn_key:
            return
        self._rgn_key = key
        T.set_round_region(int(self.winId()), r.x(), r.y(), r.width(), r.height(), RADIUS,
                           dpr=self.devicePixelRatioF())

    # --- ayarlar ---
    def apply_prefs(self):
        d = load_json(PREFS_PATH, {})
        if not isinstance(d, dict):
            d = {}
        if d.get("taskbar_quit") and not self.embedded:   # gömülüyken ana uygulama ilgilenir
            update_prefs(taskbar_quit=None)
            QApplication.quit()
            return
        try:
            self.tint = min(max(float(d.get("glass_tint", 0.5)), 0.15), 0.95)
        except Exception:
            pass
        blur = bool(d.get("glass_blur", True))
        if blur != self.blur:
            self.blur = blur
            if self.isVisible():
                self.apply_glass()
        set_native_hidden(bool(d.get("taskbar_hide_native", False)))
        self.autohide = bool(d.get("taskbar_autohide", True))
        self.update()

    def check_prefs(self):
        try:
            m = os.path.getmtime(PREFS_PATH)
        except Exception:
            m = 0.0
        if m != self._prefs_mtime:
            self._prefs_mtime = m
            self.apply_prefs()
        try:
            pm = os.path.getmtime(PINS_PATH)
        except Exception:
            pm = 0.0
        if pm != getattr(self, "_pins_mtime", None):            # ayarlardan sabitleme değişti
            first = getattr(self, "_pins_mtime", None) is None
            self._pins_mtime = pm
            if not first:
                self.pins = [p for p in load_json(PINS_PATH, []) if isinstance(p, str)]
                self.icons.clear()
                self._sig = None
                self.refresh()
        fs = ISL.foreground_is_fullscreen(int(self.winId())) if (HAS_MEDIA and ISL.loaded()) else False
        if fs and self.isVisible():
            self.hide()
        elif not fs and not self.isVisible():
            self.show()

    # --- içerik ---
    def refresh(self):
        own = {int(self.winId())}
        wins = list_windows(own)
        groups = []
        index = {}
        for p in self.pins:                                    # önce sabitlenenler, sırasıyla
            key = self.key_of(p)
            if not key or key in index:
                continue
            index[key] = len(groups)
            groups.append({"key": key, "path": p, "pinned": True, "wins": []})
        for h, exe, title in wins:
            if not exe or exe.lower().endswith("applicationframehost.exe"):   # UWP: her pencere ayrı
                key = f"hwnd:{h}"
            else:
                key = self.key_of(exe)                         # .lnk / Store sabitiyle eşleşir
            gi = index.get(key)
            if gi is None:
                gi = len(groups)
                index[key] = gi
                groups.append({"key": key, "path": exe, "pinned": False, "wins": []})
            groups[gi]["wins"].append((h, title))
        fg = int(user32.GetForegroundWindow() or 0)
        now = time.monotonic()
        if now >= getattr(self, "_bat_at", 0):             # pil durumu 5 sn'de bir yeter
            self._bat_at = now + 5
            self.bat = battery()
        sig = ([(g["key"], tuple(w[0] for w in g["wins"])) for g in groups], fg,
               datetime.now().strftime("%H:%M"), self.media_sig(), self.bat)
        changed = sig != getattr(self, "_sig", None)
        self._sig = sig
        self.groups, self.fg = groups, fg
        snap_sig = (tuple(g["key"] for g in groups if g["pinned"]), round(self.tint, 2),
                    self.devicePixelRatioF(), self.bat is None, len(self.icons))
        if snap_sig != getattr(self, "_snap_sig", None):     # sabitler değişti: görüntüyü yenile
            self._snap_sig = snap_sig
            QTimer.singleShot(3000, self.save_snapshot)
        self.update_art()
        if changed:
            if int(self.content_width()) + 2 != self.width():
                self.place()
            self.update()

    def save_snapshot(self):
        """Hızlı başlatıcı (DinamikAdaBaslat.exe) açılışta Python yüklenene kadar bu görüntüyü
        gösterir: yalnızca sabitler, saat ve pil yazısı yok (saati başlatıcı kendisi yazar)."""
        saved = (self.groups, self.hover, self.pressed, self.media, self.fg)
        try:
            self.groups = [dict(g, wins=[]) for g in self.groups if g["pinned"]]
            self.hover = self.pressed = None
            self.media, self.fg, self._snapping = None, 0, True
            dpr = self.devicePixelRatioF()
            w = int(self.content_width()) + 2
            img = QImage(int(round(w * dpr)), int(round(WIN_H * dpr)),
                         QImage.Format.Format_ARGB32_Premultiplied)
            img.setDevicePixelRatio(dpr)
            img.fill(0)
            self._paint(QPainter(img), w, snap=True)
        except Exception as e:
            print("Başlatıcı görüntüsü çizilemedi:", e)
            return
        finally:
            self.groups, self.hover, self.pressed, self.media, self.fg = saved
            self._snapping = False
        g = QApplication.primaryScreen().geometry()
        x, y = g.x() + (g.width() - w) // 2, self.y_for(0)
        c = getattr(self, "_snap_clock", QRectF())
        d = os.path.join(HERE, "simge_onbellek")
        try:
            os.makedirs(d, exist_ok=True)
            img.save(os.path.join(d, "cubuk.tmp.png"), "PNG")
            os.replace(os.path.join(d, "cubuk.tmp.png"), os.path.join(d, "cubuk.png"))
            save_json(os.path.join(d, "cubuk.json"), {
                "x": int(round(x * dpr)), "y": int(round(y * dpr)),
                "w": img.width(), "h": img.height(), "dpr": dpr,
                "clock": [int(round(c.x() * dpr)), int(round(c.y() * dpr)),
                          int(round((c.width() - 6) * dpr)), int(round(c.height() * dpr))],
                "time_pt": 10, "date_pt": 8.5})
        except Exception as e:
            print("Başlatıcı görüntüsü kaydedilemedi:", e)

    def key_of(self, path):
        k = self._keys.get(path)
        if k is None:
            k = T.app_key(path)
            self._keys[path] = k
            if path.lower().endswith(".lnk"):          # yalnızca yavaş olanları diske yaz
                self._keys_dirty = True
                QTimer.singleShot(2000, self.save_keys)
        return k

    def save_keys(self):
        if not self._keys_dirty:
            return
        self._keys_dirty = False
        os.makedirs(os.path.dirname(self._keys_path), exist_ok=True)
        save_json(self._keys_path, {p: k for p, k in self._keys.items() if p.lower().endswith(".lnk")})

    def name_of(self, path):
        n = self._names.get(path)
        if n is None:
            n = T.shell_display_name(path) if path else "Uygulama"
            self._names[path] = n
        return n

    def media_sig(self):
        if not self.media:
            return None
        i = self.media.info
        return (i.get("title"), i.get("playing"), len(i.get("art") or b""))

    def update_art(self):
        if not self.media:
            return
        i = self.media.info
        key = (i.get("title"), len(i.get("art") or b""))
        if key == self._art_key:
            return
        self._art_key = key
        self._art = None
        if i.get("art"):
            img = QImage.fromData(i["art"])
            if not img.isNull():
                self._art = ISL.masked_pixmap(img, 30, self.devicePixelRatioF(), 7)

    def _icon_cache_path(self, key, px):
        import hashlib
        h = hashlib.sha1(f"{key}|{px}".encode("utf-8", "replace")).hexdigest()[:20]
        return os.path.join(HERE, "simge_onbellek", h + ".png")

    def group_icon(self, g):
        key = g["key"]
        pm = self.icons.get(key)
        if pm is not None:
            return pm
        dpr = self.devicePixelRatioF()
        px = int(round(ICON * dpr))
        cache = None if key.startswith("hwnd:") else self._icon_cache_path(key, px)
        if cache and os.path.exists(cache):             # diskteki önbellek: Windows'a sormadan anında
            pm = QPixmap(cache)
            if not pm.isNull():
                pm.setDevicePixelRatio(dpr)
                self.icons[key] = pm
                return pm
        pm = None
        if key.startswith("hwnd:") and g["wins"]:
            pm = window_icon(g["wins"][0][0])
        elif g["path"] and (g["path"].lower().startswith(T.APPS_PREFIX.lower())
                            or g["path"].lower().endswith(".lnk")):
            pm = T.shell_icon(g["path"], px * 2)
        elif g["path"] and package_logo(g["path"], px):
            pm = QPixmap(package_logo(g["path"], px))
        elif g["path"]:
            try:
                icon = ISL.icon_for(self.provider, g["path"]) if HAS_MEDIA else \
                    self.provider.icon(QFileInfo(g["path"]))
                pm = icon.pixmap(QSize(px * 2, px * 2))
            except Exception:
                pm = None
            if (pm is None or pm.isNull()) and g["wins"]:
                pm = window_icon(g["wins"][0][0])
        if pm is None or pm.isNull():
            pm = T.icon_pixmap("apps", ICON, T.INK_2, 1.6, dpr)
            self._icon_fallback = True                 # yedek simgeyi önbelleğe yazma
        pm = pm.scaled(px, px, Qt.AspectRatioMode.KeepAspectRatio,
                       Qt.TransformationMode.SmoothTransformation)
        pm.setDevicePixelRatio(dpr)
        self.icons[key] = pm
        if cache and not getattr(self, "_icon_fallback", False):
            try:
                os.makedirs(os.path.dirname(cache), exist_ok=True)
                pm.save(cache, "PNG")
            except Exception:
                pass
        self._icon_fallback = False
        return pm

    def has_media(self):
        return bool(self.media and self.media.info.get("title"))

    def content_width(self):
        w = PAD + 40 + 6 + PITCH * len(self.groups) + 10
        if self.has_media():
            w += 1 + 10 + 30 + 4 + 28 + 6
        w += 1 + 6 + 26 + 2 + 30 + 30 + 8 + 62 + PAD
        if getattr(self, "bat", None):
            w += BAT_W
        return w

    # --- çizim ---
    def paintEvent(self, e):
        self._paint(QPainter(self), self.width())

    def _paint(self, p, win_w, snap=False):
        """snap=True: hızlı başlatıcı için açılıştaki hali (yalnızca sabitler, saat/pil yazısız)."""
        p.setRenderHints(QPainter.RenderHint.Antialiasing | QPainter.RenderHint.TextAntialiasing
                         | QPainter.RenderHint.SmoothPixmapTransform)
        p.setCompositionMode(QPainter.CompositionMode.CompositionMode_Source)
        p.fillRect(QRectF(0, 0, win_w, WIN_H), Qt.GlobalColor.transparent)
        p.setCompositionMode(QPainter.CompositionMode.CompositionMode_SourceOver)
        r = self.bar_rect(win_w)
        if not snap:
            self.sync_region(r)
        path = QPainterPath()
        path.addRoundedRect(r, RADIUS, RADIUS)
        # bulanıklık yok: arkadaki yazılar simgelere karışmasın diye ayarın üstüne okunabilir bir taban
        T.paint_glass(p, path, r, 0.45 + 0.5 * self.tint, self._blur_ok)
        hits = []
        cy = r.center().y()
        x = r.x() + PAD

        def hot(rect, kind, data=None):
            hits.append((rect, kind, data))
            if self.hover is not None and self.hover[0] == kind and self.hover[1] == data:
                p.setPen(Qt.PenStyle.NoPen)
                p.setBrush(QColor(255, 255, 255, 40 if self.pressed else 26))
                p.drawRoundedRect(rect, 9, 9)

        # başlat
        sr = QRectF(x, cy - 20, 40, 40)
        hot(sr, "start")
        s, gap = 7.5, 1.8
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(T.ICE))
        for dx in (0, 1):
            for dy in (0, 1):
                p.drawRoundedRect(QRectF(sr.center().x() - s - gap / 2 + dx * (s + gap),
                                         cy - s - gap / 2 + dy * (s + gap), s, s), 1.6, 1.6)
        x += 40 + 6

        # uygulamalar
        for gi, g in enumerate(self.groups):
            ar = QRectF(x + (PITCH - 40) / 2, cy - 20, 40, 40)
            hot(ar, "app", gi)
            pm = self.group_icon(g)
            p.drawPixmap(QPointF(ar.center().x() - ICON / 2, cy - ICON / 2 - 2), pm)
            wins = g["wins"]
            if wins:
                active = any(h == self.fg for h, _ in wins)
                p.setPen(Qt.PenStyle.NoPen)
                p.setBrush(QColor(T.ICE) if active else QColor(255, 255, 255, 140))
                iw = 16 if active else 5
                p.drawRoundedRect(QRectF(ar.center().x() - iw / 2, r.bottom() - 6, iw, 3), 1.5, 1.5)
            x += PITCH
        x += 10

        def divider():
            p.setPen(QPen(QColor(255, 255, 255, 40), 1))
            p.drawLine(QPointF(x, cy - 14), QPointF(x, cy + 14))

        # medya
        if self.has_media():
            divider()
            x += 1 + 10
            mr = QRectF(x, cy - 15, 30, 30)
            if self._art:
                p.drawPixmap(mr.topLeft(), self._art)
            else:
                p.setPen(Qt.PenStyle.NoPen)
                p.setBrush(QColor(255, 255, 255, 30))
                p.drawRoundedRect(mr, 7, 7)
                T.draw_icon(p, "music", mr.center().x(), cy, 14, T.INK_2, 1.5)
            hits.append((mr, "media_art", None))
            x += 30 + 4
            pr = QRectF(x, cy - 14, 28, 28)
            hot(pr, "playpause")
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor("white"))
            c = pr.center()
            if self.media.info.get("playing"):
                p.drawRoundedRect(QRectF(c.x() - 5, cy - 7, 3.5, 14), 1.2, 1.2)
                p.drawRoundedRect(QRectF(c.x() + 1.5, cy - 7, 3.5, 14), 1.2, 1.2)
            else:
                from PyQt6.QtGui import QPolygonF
                p.drawPolygon(QPolygonF([QPointF(c.x() - 4, cy - 7), QPointF(c.x() - 4, cy + 7),
                                         QPointF(c.x() + 7, cy)]))
            x += 28 + 6

        # ağ, ses, saat
        divider()
        x += 1 + 6
        tr = QRectF(x, cy - 15, 26, 30)                          # ⌃: sistem simgeleri
        hot(tr, "tray")
        self._tray_rect = QRectF(tr)
        pen = QPen(QColor(255, 255, 255, 220), 1.6)
        pen.setCapStyle(Qt.PenCapStyle.RoundCap)
        pen.setJoinStyle(Qt.PenJoinStyle.RoundJoin)
        p.setPen(pen)
        tc = tr.center()
        p.drawPolyline([QPointF(tc.x() - 5, tc.y() + 2.5), QPointF(tc.x(), tc.y() - 2.5),
                        QPointF(tc.x() + 5, tc.y() + 2.5)])
        x += 26 + 2
        nr = QRectF(x, cy - 15, 30, 30)
        hot(nr, "quick")
        self.draw_wifi(p, nr.center().x(), cy + 1)
        x += 30
        vr = QRectF(x, cy - 15, 30, 30)
        hot(vr, "quick2")
        T.draw_icon(p, "vol", vr.center().x() + 1, cy, 15, T.INK, 1.5)
        x += 30
        if getattr(self, "bat", None):
            br = QRectF(x, cy - 15, BAT_W, 30)
            hot(br, "battery")
            self.draw_battery(p, br, *self.bat[:2])
            x += BAT_W
        x += 8
        cr = QRectF(x, cy - 20, 62, 40)
        hot(cr, "clock")
        if snap:                                   # saati başlatıcı kendisi canlı yazar
            self._snap_clock = QRectF(cr)
        now = datetime.now()
        p.setFont(self.f_time)
        p.setPen(QColor("white") if not snap else QColor(0, 0, 0, 0))
        p.drawText(QRectF(cr.x(), cy - 17, cr.width() - 6, 18),
                   Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter, now.strftime("%H:%M"))
        p.setFont(self.f_date)
        p.setPen(T.INK_2 if not snap else QColor(0, 0, 0, 0))
        p.drawText(QRectF(cr.x(), cy + 1, cr.width() - 6, 16),
                   Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter, now.strftime("%d.%m.%Y"))

        T.paint_glass_edge(p, path, r)
        p.end()
        if snap:
            return
        self.hits = hits
        cb = getattr(self, "on_first_paint", None)
        if cb:                                   # açılış ölçümü için
            self.on_first_paint = None
            cb()

    def draw_battery(self, p, r, pct, charging):
        """Pil: dolulukla dolan gövde, şarjdayken şimşek; yanında yüzde."""
        if getattr(self, "_snapping", False):     # başlatıcı görüntüsünde eski yüzde görünmesin
            return
        bw, bh = 20.0, 10.0
        bx, by = r.x() + 5, r.center().y() - bh / 2
        low = pct <= 20 and not charging
        ink = QColor(255, 120, 110) if low else QColor("white")
        p.setPen(QPen(QColor(255, 255, 255, 200), 1.2))
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.drawRoundedRect(QRectF(bx, by, bw, bh), 2.6, 2.6)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(255, 255, 255, 200))
        p.drawRoundedRect(QRectF(bx + bw + 1, by + 3, 1.8, bh - 6), 0.8, 0.8)    # uç
        fill = max(1.5, (bw - 3) * min(pct, 100) / 100)
        p.setBrush(QColor(120, 220, 150) if charging else ink)
        p.drawRoundedRect(QRectF(bx + 1.5, by + 1.5, fill, bh - 3), 1.4, 1.4)
        if charging:                                                       # şimşek
            cx, cy = bx + bw / 2, by + bh / 2
            bolt = QPainterPath()
            bolt.moveTo(cx + 1.2, cy - 6.5)
            bolt.lineTo(cx - 3.2, cy + 0.8)
            bolt.lineTo(cx - 0.2, cy + 0.8)
            bolt.lineTo(cx - 1.2, cy + 6.5)
            bolt.lineTo(cx + 3.2, cy - 0.8)
            bolt.lineTo(cx + 0.2, cy - 0.8)
            bolt.closeSubpath()
            p.setPen(QPen(QColor(20, 24, 32, 230), 1.6))
            p.setBrush(QColor("white"))
            p.drawPath(bolt)
        p.setFont(self.f_date)
        p.setPen(ink)
        p.drawText(QRectF(bx + bw + 5, r.y(), r.right() - (bx + bw + 5), r.height()),
                   Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignVCenter, f"{pct}%")

    @staticmethod
    def draw_wifi(p, cx, cy):
        pen = QPen(QColor("white"), 1.5)
        pen.setCapStyle(Qt.PenCapStyle.RoundCap)
        p.setPen(pen)
        p.setBrush(Qt.BrushStyle.NoBrush)
        for r in (3.5, 7.0, 10.5):
            p.drawArc(QRectF(cx - r, cy + 3 - r, 2 * r, 2 * r), 50 * 16, 80 * 16)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor("white"))
        p.drawEllipse(QPointF(cx, cy + 3), 1.4, 1.4)

    # --- fare ---
    def hit_at(self, pt):
        for rect, kind, data in self.hits:
            if rect.contains(pt):
                return kind, data
        return None

    def mouseMoveEvent(self, e):
        h = self.hit_at(e.position())
        if h != self.hover:
            self.hover = h
            self.update()
            QToolTip.hideText()
        if h and h[0] == "app":
            g = self.groups[h[1]]
            tip = g["wins"][0][1] if g["wins"] else self.name_of(g["path"])
            if len(g["wins"]) > 1:
                tip += f"  (+{len(g['wins']) - 1})"
            QToolTip.showText(e.globalPosition().toPoint(), tip, self)
        elif h and h[0] == "battery" and getattr(self, "bat", None):
            pct, ch, left = self.bat
            if ch:
                tip = f"Pil %{pct} · " + ("dolu, prize takılı" if pct >= 100 else "şarj oluyor")
            else:
                tip = f"Pil %{pct}"
                if left:
                    tip += f" · {left // 3600} sa {left % 3600 // 60} dk kaldı"
            QToolTip.showText(e.globalPosition().toPoint(), tip, self)
        elif h and h[0] == "tray":
            QToolTip.showText(e.globalPosition().toPoint(), "Gizli simgeler", self)

    def leaveEvent(self, e):
        QToolTip.hideText()                       # fare çıkınca ipucu takılı kalmasın
        self.hover = None
        self.pressed = None
        self.update()

    def mousePressEvent(self, e):
        self.pressed = self.hit_at(e.position())
        self.update()

    def mouseReleaseEvent(self, e):
        h = self.hit_at(e.position())
        self.pressed = None
        self.update()
        if h is None:
            return
        kind, data = h
        if e.button() == Qt.MouseButton.RightButton:
            if kind == "app":
                self.app_menu(data, e.globalPosition().toPoint())
            else:
                self.bar_menu(e.globalPosition().toPoint())
            return
        if kind == "start":
            send_keys(VK_LWIN)
        elif kind in ("quick", "quick2", "battery"):
            send_keys(VK_LWIN, ord("A"))
        elif kind == "clock":
            send_keys(VK_LWIN, ord("N"))
        elif kind == "tray":
            self.open_tray()
        elif kind == "playpause" and self.media:
            self.media.command("toggle")
            self.update()
        elif kind == "app":
            self.activate(data)

    def activate(self, gi):
        g = self.groups[gi]
        wins = [h for h, _ in g["wins"]]
        if not wins:
            self.launch(g["path"])
            return
        if self.fg in wins:                           # öndeyse küçült, birden çok pencere varsa sıradakine geç
            if len(wins) > 1:
                bring_front(wins[(wins.index(self.fg) + 1) % len(wins)])
            else:
                user32.ShowWindow(self.fg, SW_MINIMIZE)
        else:
            bring_front(wins[0])
        QTimer.singleShot(150, self.refresh)

    def launch(self, path):
        if not path:
            return
        if path.lower().startswith(T.APPS_PREFIX.lower()):     # Store uygulaması
            try:
                os.startfile(path)
            except Exception as e:
                print("Açılamadı:", e)
            return
        try:
            if path.lower().endswith(".exe"):
                subprocess.Popen([path], cwd=os.path.dirname(path) or None)
            else:
                os.startfile(path)
        except Exception:
            try:
                os.startfile(path)
            except Exception as e:
                print("Açılamadı:", e)

    def app_menu(self, gi, pos):
        g = self.groups[gi]
        m = QMenu(self)
        name = self.name_of(g["path"])
        new = m.addAction(f"Yeni pencere: {name}") if g["path"] else None
        pin = None
        if g["path"] and not g["key"].startswith("hwnd:"):
            pin = m.addAction("Sabitlemeyi kaldır" if g["pinned"] else "Görev çubuğuna sabitle")
        close = m.addAction("Pencereyi kapat" if len(g["wins"]) == 1 else "Tüm pencereleri kapat") \
            if g["wins"] else None
        self._menu_open = True
        ch = m.exec(pos)
        self._menu_open = False
        if ch is None:
            return
        if ch == new:
            self.launch(g["path"])
        elif ch == pin:
            if g["pinned"]:
                self.pins = [p for p in self.pins if self.key_of(p) != g["key"]]
            else:
                self.pins.append(g["path"])
            save_json(PINS_PATH, self.pins)
            self.icons.pop(g["key"], None)
            self.refresh()
        elif ch == close:
            for h, _ in g["wins"]:
                user32.PostMessageW(h, WM_CLOSE, 0, 0)

    def bar_menu(self, pos):
        m = QMenu(self)
        st = m.addAction("Ayarlar…")
        tm = m.addAction("Görev Yöneticisi")
        m.addSeparator()
        q = m.addAction("Görev çubuğunu kapat")
        self._menu_open = True
        ch = m.exec(pos)
        self._menu_open = False
        if ch == st:
            T.launch("settings")
        elif ch == tm:
            try:
                os.startfile("taskmgr.exe")
            except Exception:
                pass
        elif ch == q:
            if self.embedded:
                update_prefs(taskbar_on=False)          # ana uygulama çubuğu kapatır
            else:
                QApplication.quit()

    def shutdown(self):
        """Gömülü çalışırken çubuğu kapat: zamanlayıcılar durur, Windows çubuğu geri gelir."""
        for t in (self.t_fast, self.t_prefs, self.t_edge):
            t.stop()
        self.slide.stop()
        set_native_hidden(False)
        self.hide()
        self.deleteLater()


if __name__ == "__main__":
    if sys.stderr is None or sys.stdout is None:     # pythonw: hatalar kaybolmasın, dosyaya yaz
        _log = open(os.path.join(HERE, "gorev_cubugu.log"), "a", encoding="utf-8", buffering=1)
        sys.stdout = sys.stdout or _log
        sys.stderr = sys.stderr or _log
        print("---", datetime.now().strftime("%d.%m.%Y %H:%M:%S"), "başladı")
    app = QApplication(sys.argv)
    app.setQuitOnLastWindowClosed(False)
    app.setFont(QFont(T.ui_family(), 10))
    app.aboutToQuit.connect(_restore_native)
    bar = Taskbar()
    bar.show()
    sys.exit(app.exec())
