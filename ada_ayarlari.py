# Dinamik Ada v1.1
"""Dinamik Ada Ayarları: adanın ayarları için ayrı uygulama (modern arayüz).

Çalıştırma:   python ada_ayarlari.py
(Adadaki sağ tık menüsünden "Ayarlar…" ile de açılır.)

Ayarlar ada ile aynı klasördeki ada_ayar.json dosyasına, notlar notlar.json dosyasına yazılır.
Ada çalışıyorsa değişiklikleri 1-2 saniye içinde kendisi uygular, yeniden başlatmak gerekmez.

.exe yapmak için (isteğe bağlı):
    pip install pyinstaller
    pyinstaller --noconfirm --onefile --windowed ada_ayarlari.py
Çıkan dist\\ada_ayarlari.exe dosyasını island_qt.py ile aynı klasöre koy.
"""
import json
import os
import shutil
import subprocess
import sys

from PyQt6.QtCore import (QEasingCurve, QPointF, QPropertyAnimation, QRectF, QSize, Qt, QTimer,
                          pyqtProperty, pyqtSignal)
from PyQt6.QtGui import QColor, QFont, QIcon, QPainter, QPainterPath, QPixmap
from PyQt6.QtWidgets import (QGridLayout, QAbstractButton, QAbstractItemView, QApplication, QButtonGroup,
                             QDialog, QFileIconProvider, QFileDialog, QFrame, QHBoxLayout, QLabel, QLineEdit, QListWidget,
                             QListWidgetItem, QPlainTextEdit, QPushButton, QScrollArea, QSlider,
                             QStackedWidget, QVBoxLayout, QWidget)

import ada_tema as T

try:
    import psutil
except Exception:
    psutil = None

HERE = T.app_dir()
STATUS_PATH = os.path.join(HERE, "ada_durum.json")   # çalışan Dinamik Ada'nın durumu

PREFS_PATH = os.path.join(HERE, "ada_ayar.json")
NOTES_PATH = os.path.join(HERE, "notlar.json")
ISLAND_SCRIPT = os.path.join(HERE, "island_qt.py")
NOTE_MAX = 6000                      # ada ile aynı sınır (yaklaşık 800+ kelime)
DEFAULT_BG = "kapsul.jpg"
PREVIEW_W, PREVIEW_H = 360, 120      # adanın arka plan resmi boyutu

ALL_TABS = [("main", "Ana sayfa (saat, hava, müzik)"), ("sys", "Sistem durumu"),
            ("apps", "Uygulamalar"), ("pomo", "Pomodoro ve notlar"),
            ("clip", "Pano geçmişi"), ("vol", "Ses karıştırıcı"),
            ("quick", "Hızlı ayarlar (parlaklık, Wi-Fi, Bluetooth, güç modu)"),
            ("notif", "Bildirim geçmişi (görev çubuğunda saate tıklayınca da açılır)")]

TASKBAR_SCRIPT = os.path.join(HERE, "gorev_cubugu.py")
PINS_PATH = os.path.join(HERE, "gorev_sabit.json")   # görev çubuğuna sabitlenen uygulamalar

# kenar çubuğu: (ikon, ad)
NAV = [("gear", "Genel"), ("pomo", "Pomodoro"), ("notes", "Notlar"), ("look", "Görünüm"),
       ("weather", "Hava durumu"), ("tabs", "Sekmeler"), ("taskbar", "Görev çubuğu"),
       ("desk", "Masaüstü")]

ACCENT_A = T.ACCENT_DEEP_HEX         # açık anahtar, seçili şekil
ACCENT_B = T.ACCENT_HEX              # buz mavisi vurgu

STYLE = """
QWidget { color: #ffffff; font-size: 13px; }
QWidget#root { background: %(ROOT)s; }
QFrame#sidebar { background: rgba(0, 0, 0, 38); border-right: 1px solid rgba(255, 255, 255, 16); }
QLabel { background: transparent; }
QLabel#brand { font-size: 16px; font-weight: 600; }
QLabel#h1 { font-size: 26px; font-weight: 600; }
QLabel#section { color: rgba(255, 255, 255, 150); font-size: 12px; font-weight: 600; }
QLabel#hint { color: rgba(255, 255, 255, 158); font-size: 12px; }
QLabel#rowtitle { font-size: 13.5px; font-weight: 600; }
QLabel#pill { background: rgba(255, 255, 255, 14); border: 1px solid rgba(255, 255, 255, 22);
              border-radius: 10px; padding: 7px 12px; color: rgba(255, 255, 255, 200); }
QLabel#status { color: rgba(255, 255, 255, 150); font-size: 12px; }
QLabel#value { color: #ffffff; font-weight: 600; }

QFrame#card { background: rgba(255, 255, 255, 14); border: 1px solid rgba(255, 255, 255, 22);
              border-radius: 12px; }
QFrame#divider { background: rgba(255, 255, 255, 18); border: none; }

QPushButton { background: rgba(255, 255, 255, 22); border: 1px solid rgba(255, 255, 255, 26);
              border-radius: 8px; padding: 7px 16px; font-weight: 600; }
QPushButton:hover { background: rgba(255, 255, 255, 34); }
QPushButton:pressed { background: rgba(255, 255, 255, 16); }
QPushButton:focus { border: 1px solid #8fd3ff; }
QPushButton:disabled { color: rgba(255, 255, 255, 80); background: rgba(255, 255, 255, 8);
                       border-color: rgba(255, 255, 255, 14); }
QPushButton#primary { border: none; color: #0b1a26; background: #8fd3ff; }
QPushButton#primary:hover { background: #a9ddff; }
QPushButton#primary:disabled { background: rgba(143, 211, 255, 40); color: rgba(255, 255, 255, 90); }
QPushButton#danger { color: #ff9a9a; }
QPushButton#danger:hover { background: rgba(255, 110, 110, 40); border-color: rgba(255, 120, 120, 70); }
QPushButton#danger:disabled { color: rgba(255, 255, 255, 80); }

QPushButton#nav { background: transparent; border: none; border-radius: 8px;
                  padding: 9px 12px; text-align: left; color: rgba(255, 255, 255, 170); font-weight: 500; }
QPushButton#nav:hover { background: rgba(255, 255, 255, 16); color: #ffffff; }
QPushButton#nav:checked { color: #ffffff; font-weight: 600; background: rgba(255, 255, 255, 26); }

QPushButton#step { padding: 0; font-size: 17px; font-weight: 500; border-radius: 8px; }
QLabel#stepval { background: rgba(0, 0, 0, 40); border: 1px solid rgba(255, 255, 255, 22);
                 border-radius: 8px; font-weight: 600; }

QPushButton#segL, QPushButton#segR { background: rgba(0, 0, 0, 40); border: 1px solid rgba(255, 255, 255, 22);
                 padding: 7px 20px; color: rgba(255, 255, 255, 170); }
QPushButton#segL { border-top-right-radius: 0; border-bottom-right-radius: 0; }
QPushButton#segR { border-top-left-radius: 0; border-bottom-left-radius: 0; border-left: none; }
QPushButton#segL:checked, QPushButton#segR:checked { color: #0b1a26; border-color: #8fd3ff;
    background: #8fd3ff; }

QLineEdit, QPlainTextEdit, QListWidget { background: rgba(0, 0, 0, 46); border: 1px solid rgba(255, 255, 255, 24);
              border-radius: 8px; padding: 8px 10px; selection-background-color: rgba(143, 211, 255, 90); }
QLineEdit:focus, QPlainTextEdit:focus { border: 1px solid #8fd3ff; }
QLineEdit:disabled { color: rgba(255, 255, 255, 80); background: rgba(0, 0, 0, 20); }
QListWidget { padding: 6px; outline: 0; }
QListWidget::item { padding: 9px 10px; border-radius: 6px; color: rgba(255, 255, 255, 220); }
QListWidget::item:hover { background: rgba(255, 255, 255, 16); }
QListWidget::item:selected { color: #ffffff; background: rgba(143, 211, 255, 46); }
QListWidget::indicator { width: 18px; height: 18px; border-radius: 5px;
                         border: 1px solid rgba(255, 255, 255, 90); background: rgba(0, 0, 0, 40); }
QListWidget::indicator:checked { background: #3fa9f5; border: 1px solid #3fa9f5; }
QListWidget::indicator:disabled { background: rgba(255, 255, 255, 40); border: 1px solid rgba(255, 255, 255, 40); }

QSlider::groove:horizontal { height: 4px; background: rgba(255, 255, 255, 40); border-radius: 2px; }
QSlider::sub-page:horizontal { border-radius: 2px; background: #8fd3ff; }
QSlider::handle:horizontal { background: #ffffff; width: 16px; height: 16px;
                             margin: -6px 0; border-radius: 8px; }

QScrollArea { background: transparent; border: none; }
QScrollArea > QWidget > QWidget { background: transparent; }
QScrollBar:vertical { background: transparent; width: 10px; margin: 2px; }
QScrollBar::handle:vertical { background: rgba(255, 255, 255, 50); border-radius: 4px; min-height: 30px; }
QScrollBar::handle:vertical:hover { background: rgba(255, 255, 255, 80); }
QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical { height: 0; }
QScrollBar::add-page:vertical, QScrollBar::sub-page:vertical { background: transparent; }
QMenu { background: #1b212b; border: 1px solid rgba(255, 255, 255, 30); padding: 4px; }
QMenu::item { padding: 6px 18px; border-radius: 4px; }
QMenu::item:selected { background: rgba(143, 211, 255, 50); }
"""


# ------------------------- dosya yardımcıları -------------------------
def load_json(path, default):
    return T.load_json(path, default)


def save_json(path, data):
    """Önce geçici dosyaya yazıp yerine koyar: ada yarım dosya okumasın."""
    try:
        tmp = path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(data, f, ensure_ascii=False, indent=2)
        os.replace(tmp, path)
    except Exception as e:
        print("Kaydedilemedi:", path, e)


def file_mtime(path):
    try:
        return os.path.getmtime(path)
    except Exception:
        return 0.0


def update_prefs(**kw):
    """Sadece verilen anahtarları günceller; adanın yazdığı konum (x, y) gibi diğerleri korunur."""
    T.update_json(PREFS_PATH, **{k: v for k, v in kw.items()})


def python_exe():
    if not getattr(sys, "frozen", False):
        exe = sys.executable
        pw = exe.replace("python.exe", "pythonw.exe")
        return pw if os.path.exists(pw) else exe
    return shutil.which("pythonw") or shutil.which("python") or "python"


def app_status():
    """Çalışan Dinamik Ada (ada + görev çubuğu tek süreç) varsa durum dosyası, yoksa None."""
    try:
        with open(STATUS_PATH, encoding="utf-8") as f:
            st = json.load(f)
        pid = int(st.get("pid", 0))
    except Exception:
        return None
    if psutil is not None:
        try:
            if not psutil.pid_exists(pid) or pid == os.getpid():
                return None
        except Exception:
            return None
    return st


def legacy_pids(name):
    """Eski düzende ayrı çalışan island_qt.py / gorev_cubugu.py süreçleri."""
    out = []
    if psutil is None:
        return out
    me = os.getpid()
    for p in psutil.process_iter(["pid", "cmdline"]):
        try:
            cmd = p.info.get("cmdline") or []
            if p.info["pid"] != me and any(name in c for c in cmd):
                out.append(p.info["pid"])
        except Exception:
            pass
    return out


def island_pids():
    st = app_status()
    return ([int(st["pid"])] if st else []) + legacy_pids("island_qt")


def show_native_taskbar():
    """Uygulama zorla kapatıldıysa Windows görev çubuğunu geri getir."""
    try:
        import ctypes
        from ctypes import wintypes
        u = ctypes.windll.user32
        orig = load_json(PREFS_PATH, {}).get("native_tb_state")
        if isinstance(orig, int):                    # asıl "otomatik gizle" ayarını geri yükle
            class ABD(ctypes.Structure):
                _fields_ = [("cbSize", wintypes.DWORD), ("hWnd", wintypes.HWND),
                            ("uCallbackMessage", wintypes.UINT), ("uEdge", wintypes.UINT),
                            ("rc", wintypes.RECT), ("lParam", wintypes.LPARAM)]
            abd = ABD()
            abd.cbSize = ctypes.sizeof(abd)
            abd.hWnd = u.FindWindowW("Shell_TrayWnd", None)
            abd.lParam = orig
            ctypes.windll.shell32.SHAppBarMessage(10, ctypes.byref(abd))
            update_prefs(native_tb_state=None)
        for cls in ("Shell_TrayWnd", "Shell_SecondaryTrayWnd"):
            h = u.FindWindowW(cls, None)
            while h:
                u.ShowWindow(h, 5)
                h = u.FindWindowExW(None, h, cls, None) if cls != "Shell_TrayWnd" else 0
    except Exception:
        pass


def count_words(text):
    return len(text.split())


def enable_dark_titlebar(win):
    """Windows 10/11'de başlık çubuğunu koyu yapar (olmazsa sessizce geçer)."""
    if sys.platform != "win32":
        return
    try:
        import ctypes
        hwnd = int(win.winId())
        val = ctypes.c_int(1)
        for attr in (20, 19):
            if ctypes.windll.dwmapi.DwmSetWindowAttribute(
                    hwnd, attr, ctypes.byref(val), ctypes.sizeof(val)) == 0:
                break
    except Exception:
        pass


# ------------------------- özel bileşenler -------------------------
class Toggle(QAbstractButton):
    """Kaydıran açma/kapama anahtarı (QCheckBox gibi: isChecked, setChecked, toggled)."""

    def __init__(self, checked=False, parent=None):
        super().__init__(parent)
        self.setCheckable(True)
        self.setChecked(checked)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setFixedSize(46, 26)
        self._k = 1.0 if checked else 0.0
        self._anim = QPropertyAnimation(self, b"knob", self)
        self._anim.setDuration(140)
        self._anim.setEasingCurve(QEasingCurve.Type.OutCubic)
        self.toggled.connect(self._animate)

    def _get_knob(self):
        return self._k

    def _set_knob(self, v):
        self._k = v
        self.update()

    knob = pyqtProperty(float, _get_knob, _set_knob)

    def _animate(self, on):
        self._anim.stop()
        self._anim.setStartValue(self._k)
        self._anim.setEndValue(1.0 if on else 0.0)
        self._anim.start()

    def paintEvent(self, e):
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        w, h = self.width(), self.height()
        off, on, t = QColor(255, 255, 255, 46), QColor(ACCENT_A), self._k
        col = QColor(int(off.red() + (on.red() - off.red()) * t),
                     int(off.green() + (on.green() - off.green()) * t),
                     int(off.blue() + (on.blue() - off.blue()) * t),
                     int(off.alpha() + (on.alpha() - off.alpha()) * t))
        if not self.isEnabled():
            col.setAlpha(110)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(col)
        p.drawRoundedRect(QRectF(0, 0, w, h), h / 2, h / 2)
        r = h - 6
        x = 3 + (w - r - 6) * t
        p.setBrush(QColor(255, 255, 255, 255 if self.isEnabled() else 170))
        p.drawEllipse(QRectF(x, 3, r, r))


class Stepper(QWidget):
    """[ − ]  25 dk  [ + ]  biçiminde sayı seçici (QSpinBox yerine)."""
    valueChanged = pyqtSignal(int)

    def __init__(self, lo, hi, value, suffix=""):
        super().__init__()
        self.lo, self.hi, self.suffix = lo, hi, suffix
        self._v = max(lo, min(hi, int(value)))
        lay = QHBoxLayout(self)
        lay.setContentsMargins(0, 0, 0, 0)
        lay.setSpacing(6)
        self.bm = QPushButton("−")
        self.bp = QPushButton("+")
        for b in (self.bm, self.bp):
            b.setObjectName("step")
            b.setFixedSize(36, 36)
            b.setAutoRepeat(True)
            b.setAutoRepeatDelay(350)
            b.setAutoRepeatInterval(70)
            b.setCursor(Qt.CursorShape.PointingHandCursor)
        self.lb = QLabel()
        self.lb.setObjectName("stepval")
        self.lb.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self.lb.setFixedSize(76, 36)
        lay.addWidget(self.bm)
        lay.addWidget(self.lb)
        lay.addWidget(self.bp)
        self.bm.clicked.connect(lambda: self.setValue(self._v - 1))
        self.bp.clicked.connect(lambda: self.setValue(self._v + 1))
        self._refresh()

    def value(self):
        return self._v

    def setValue(self, v):
        v = max(self.lo, min(self.hi, int(v)))
        if v != self._v:
            self._v = v
            self._refresh()
            self.valueChanged.emit(v)

    def _refresh(self):
        self.lb.setText(f"{self._v}{self.suffix}")


class Card(QFrame):
    """Yuvarlak köşeli kart; satırlar arasına ince ayırıcı çizgi koyar."""

    def __init__(self):
        super().__init__()
        self.setObjectName("card")
        self.lay = QVBoxLayout(self)
        self.lay.setContentsMargins(0, 0, 0, 0)
        self.lay.setSpacing(0)
        self._n = 0

    def add(self, w):
        if self._n:
            line = QFrame()
            line.setObjectName("divider")
            line.setFixedHeight(1)
            self.lay.addWidget(line)
        self.lay.addWidget(w)
        self._n += 1


def make_row(title, desc, control=None):
    """Sol: başlık + açıklama, sağ: kontrol. desc bir QLabel de olabilir (canlı durum için)."""
    row = QWidget()
    h = QHBoxLayout(row)
    h.setContentsMargins(20, 14, 20, 14)
    h.setSpacing(18)
    left = QVBoxLayout()
    left.setSpacing(3)
    t = QLabel(title)
    t.setObjectName("rowtitle")
    left.addWidget(t)
    if isinstance(desc, QLabel):
        left.addWidget(desc)
    elif desc:
        d = QLabel(desc)
        d.setObjectName("hint")
        d.setWordWrap(True)
        left.addWidget(d)
    h.addLayout(left, 1)
    if control is not None:
        h.addWidget(control, 0, Qt.AlignmentFlag.AlignVCenter | Qt.AlignmentFlag.AlignRight)
    return row


class AppPicker(QDialog):
    """Başlat menüsündeki uygulamaları listeler; aranabilir, birden fazla seçilebilir."""

    def __init__(self, parent, provider, existing):
        super().__init__(parent)
        self.setObjectName("picker")
        self.setWindowTitle("Görev çubuğuna uygulama ekle")
        self.resize(420, 540)
        self.setStyleSheet("#picker { background: #141922; }")
        self.chosen = []
        have = {os.path.normcase(os.path.normpath(x)) for x in existing}
        lay = QVBoxLayout(self)
        lay.setContentsMargins(18, 18, 18, 18)
        lay.setSpacing(12)
        self.search = QLineEdit()
        self.search.setPlaceholderText("Uygulama ara…")
        self.search.textChanged.connect(self.filter)
        lay.addWidget(self.search)
        self.list = QListWidget()
        self.list.setIconSize(QSize(24, 24))
        self.list.setSelectionMode(QAbstractItemView.SelectionMode.ExtendedSelection)
        self.list.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        self.list.setTextElideMode(Qt.TextElideMode.ElideRight)
        for name, path in T.scan_start_menu():
            if os.path.normcase(os.path.normpath(path)) in have:
                continue
            it = QListWidgetItem(T.file_icon(provider, path), name)
            it.setData(Qt.ItemDataRole.UserRole, path)
            self.list.addItem(it)
        self.list.itemDoubleClicked.connect(lambda it: self.finish([it]))
        lay.addWidget(self.list, 1)
        browse = QPushButton("Dosya seç…")
        browse.clicked.connect(self.browse)
        cancel = QPushButton("İptal")
        cancel.clicked.connect(self.reject)
        add = QPushButton("Ekle")
        add.setObjectName("primary")
        add.clicked.connect(lambda: self.finish(self.list.selectedItems()))
        for b in (browse, cancel, add):
            b.setCursor(Qt.CursorShape.PointingHandCursor)
        row = QHBoxLayout()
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
            self, "Uygulama seç", "", "Uygulamalar (*.exe *.lnk);;Tüm dosyalar (*.*)")
        if path:
            self.chosen = [os.path.normpath(path)]
            self.accept()


def hbox(*widgets, spacing=8):
    w = QWidget()
    h = QHBoxLayout(w)
    h.setContentsMargins(0, 0, 0, 0)
    h.setSpacing(spacing)
    for x in widgets:
        h.addWidget(x)
    return w


# ------------------------- uygulama -------------------------
from PyQt6.QtGui import QBrush, QLinearGradient, QPen


class ShapeChoice(QAbstractButton):
    """Kapsül / çentik seçimi için küçük çizimli kart."""

    def __init__(self, kind, label):
        super().__init__()
        self.kind, self.label = kind, label
        self.setCheckable(True)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setFixedSize(150, 94)

    def paintEvent(self, e):
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        w, h = self.width(), self.height()
        sel = self.isChecked()
        p.setPen(QPen(QColor(ACCENT_B) if sel else QColor(255, 255, 255, 34), 2 if sel else 1))
        p.setBrush(QColor(0, 0, 0, 40))
        p.drawRoundedRect(QRectF(1, 1, w - 2, h - 2), 12, 12)
        screen = QRectF(14, 12, w - 28, 44)                      # küçük ekran
        p.setPen(Qt.PenStyle.NoPen)
        g0 = QLinearGradient(0, screen.top(), 0, screen.bottom())
        g0.setColorAt(0, QColor("#4f86b8"))
        g0.setColorAt(1, QColor("#2b4a6b"))
        p.setBrush(QBrush(g0))
        p.drawRoundedRect(screen, 6, 6)
        iw, ih = 58, 15
        ix = (w - iw) / 2
        p.setPen(QPen(QColor(255, 255, 255, 90), 1))
        p.setBrush(QColor(14, 20, 30, 150))
        if self.kind == "capsule":
            p.drawRoundedRect(QRectF(ix, screen.y() + 7, iw, ih), ih / 2, ih / 2)
        else:
            r = 7.5
            x, y = ix, screen.y()
            path = QPainterPath()
            path.moveTo(x, y)
            path.lineTo(x + iw, y)
            path.lineTo(x + iw, y + ih - r)
            path.arcTo(QRectF(x + iw - 2 * r, y + ih - 2 * r, 2 * r, 2 * r), 0, -90)
            path.lineTo(x + r, y + ih)
            path.arcTo(QRectF(x, y + ih - 2 * r, 2 * r, 2 * r), 270, -90)
            path.closeSubpath()
            p.drawPath(path)
        p.setPen(QColor("#ffffff") if sel else QColor(255, 255, 255, 150))
        p.drawText(QRectF(0, h - 30, w, 24), Qt.AlignmentFlag.AlignCenter, self.label)


class LogoChoice(QAbstractButton):
    """Başlat simgesi seçimi: görev çubuğu camı üstünde logo ve adı."""

    def __init__(self, key, label):
        super().__init__()
        self.key, self.label = key, label
        self.setCheckable(True)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setFixedSize(112, 100)
        self.setToolTip(label)

    def paintEvent(self, e):
        import ada_logolar as L
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        w, h = self.width(), self.height()
        sel = self.isChecked()
        hov = self.underMouse()
        p.setPen(QPen(QColor(ACCENT_B) if sel else QColor(255, 255, 255, 60 if hov else 34), 2 if sel else 1))
        p.setBrush(QColor(255, 255, 255, 10) if hov and not sel else QColor(0, 0, 0, 40))
        p.drawRoundedRect(QRectF(1, 1, w - 2, h - 2), 12, 12)
        bar = QRectF(16, 12, w - 32, 50)                          # küçük görev çubuğu camı
        p.setPen(QPen(QColor(255, 255, 255, 26), 1))
        p.setBrush(QColor(14, 19, 28, 230))
        p.drawRoundedRect(bar, 12, 12)
        L.draw(p, self.key, bar.center().x(), bar.center().y(), 40)
        p.setPen(QColor("#ffffff") if sel else QColor(255, 255, 255, 150))
        p.drawText(QRectF(0, h - 32, w, 24), Qt.AlignmentFlag.AlignCenter, self.label)


class Ayarlar(QWidget):
    def __init__(self):
        super().__init__()
        self.setObjectName("root")
        self.setAttribute(Qt.WidgetAttribute.WA_StyledBackground, True)
        self.setWindowTitle("Dinamik Ada Ayarları")
        self.resize(980, 680)
        self.setMinimumSize(840, 580)
        # Windows 11 (22H2+): pencerenin arkası akrilik cam; değilse koyu düz zemin
        self.glass = T.IS_WIN and T.win_build() >= 22621
        if self.glass:
            self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setStyleSheet(STYLE % {"ROOT": "rgba(14, 20, 30, 120)" if self.glass else "#141922"})
        self.loading = True
        self.prefs = load_json(PREFS_PATH, {})
        if not isinstance(self.prefs, dict):
            self.prefs = {}
        self.notes = load_json(NOTES_PATH, [])
        if not isinstance(self.notes, list):
            self.notes = []
        self._notes_mtime = file_mtime(NOTES_PATH)
        self._notes_dirty = False

        outer = QHBoxLayout(self)
        outer.setContentsMargins(0, 0, 0, 0)
        outer.setSpacing(0)
        self.stack = QStackedWidget()
        outer.addWidget(self.build_sidebar())
        right = QWidget()
        rl = QVBoxLayout(right)
        rl.setContentsMargins(0, 0, 0, 0)
        rl.setSpacing(0)
        rl.addWidget(self.stack, 1)
        self.status = QLabel("")
        self.status.setObjectName("status")
        self.status.setContentsMargins(36, 0, 0, 0)
        self.status.setFixedHeight(36)
        rl.addWidget(self.status)
        outer.addWidget(right, 1)

        self.build_general()
        self.build_pomo()
        self.build_notes()
        self.build_look()
        self.build_weather()
        self.build_tabs()
        self.build_taskbar()
        self.build_desktop()

        self.default_status = "Değişiklikler otomatik kaydedilir. Ada açıksa 1-2 saniyede uygulanır."
        self.status.setText(self.default_status)
        self.toast_timer = QTimer(self)
        self.toast_timer.setSingleShot(True)
        self.toast_timer.timeout.connect(lambda: self.status.setText(self.default_status))
        self.save_timer = QTimer(self)
        self.save_timer.setSingleShot(True)
        self.save_timer.timeout.connect(self.flush_prefs)
        self.notes_timer = QTimer(self)
        self.notes_timer.setSingleShot(True)
        self.notes_timer.timeout.connect(self.flush_notes)
        self.watch = QTimer(self)
        self.watch.timeout.connect(self.check_notes_file)
        self.watch.start(1500)
        self.island_timer = QTimer(self)
        self.island_timer.timeout.connect(self.refresh_island_state)
        self.island_timer.start(2000)
        self.refresh_island_state()
        self.island_timer.timeout.connect(self.refresh_taskbar_state)
        self.loading = False

    # ----- iskelet -----
    def build_sidebar(self):
        bar = QFrame()
        bar.setObjectName("sidebar")
        bar.setFixedWidth(224)
        lay = QVBoxLayout(bar)
        lay.setContentsMargins(14, 24, 14, 16)
        lay.setSpacing(4)
        mark = QLabel()
        mark.setPixmap(self.brand_mark())
        brand = QLabel("Dinamik Ada")
        brand.setObjectName("brand")
        sub = QLabel("Ayarlar")
        sub.setObjectName("hint")
        top = QHBoxLayout()
        top.setContentsMargins(8, 0, 0, 0)
        top.setSpacing(10)
        top.addWidget(mark)
        tl = QVBoxLayout()
        tl.setSpacing(0)
        tl.addWidget(brand)
        tl.addWidget(sub)
        top.addLayout(tl, 1)
        lay.addLayout(top)
        lay.addSpacing(18)
        self.search = QLineEdit()
        self.search.setPlaceholderText("Ayarlarda ara")
        self.search.setClearButtonEnabled(True)
        self.search.textChanged.connect(self.on_search)
        lay.addWidget(self.search)
        lay.addSpacing(10)
        self.nav_group = QButtonGroup(self)
        self.nav_group.setExclusive(True)
        for i, (ic, name) in enumerate(NAV):
            b = QPushButton(f"  {name}")
            b.setIcon(T.make_icon(ic, 18))
            b.setIconSize(QSize(18, 18))
            b.setObjectName("nav")
            b.setCheckable(True)
            b.setCursor(Qt.CursorShape.PointingHandCursor)
            self.nav_group.addButton(b, i)
            lay.addWidget(b)
            b.clicked.connect(lambda _=False, k=i: self.stack.setCurrentIndex(k))
        self.nav_group.button(0).setChecked(True)
        self.no_result = QLabel("Sonuç yok")
        self.no_result.setObjectName("hint")
        self.no_result.setContentsMargins(12, 6, 0, 0)
        self.no_result.hide()
        lay.addWidget(self.no_result)
        lay.addStretch(1)
        self.pill = QLabel("")
        self.pill.setObjectName("pill")
        lay.addWidget(self.pill)
        return bar

    @staticmethod
    def brand_mark():
        """Küçük cam ada: marka işareti."""
        dpr = 2.0
        pm = QPixmap(int(34 * dpr), int(20 * dpr))
        pm.setDevicePixelRatio(dpr)
        pm.fill(Qt.GlobalColor.transparent)
        p = QPainter(pm)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = QRectF(1, 3, 32, 14)
        path = QPainterPath()
        path.addRoundedRect(r, 7, 7)
        p.fillPath(path, QColor(14, 20, 30, 200))
        p.setPen(QPen(QColor(255, 255, 255, 110), 1))
        p.drawPath(path)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(ACCENT_B))
        p.drawEllipse(QPointF(9, 10), 3, 3)
        p.setBrush(QColor(255, 255, 255, 200))
        p.drawRoundedRect(QRectF(15, 8.5, 13, 3), 1.5, 1.5)
        p.end()
        return pm

    def showEvent(self, e):
        super().showEvent(e)
        if not getattr(self, "_backdrop_done", False):
            self._backdrop_done = True
            ok = T.enable_window_backdrop(self)
            if self.glass and not ok:          # akrilik açılamadı: düz koyu zemine dön
                self.setStyleSheet(STYLE % {"ROOT": "#141922"})

    def new_page(self, title, subtitle=""):
        """Kaydırılabilir bir sayfa ekler, içerik düzenini (layout) döndürür."""
        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.Shape.NoFrame)
        holder = QWidget()
        hl = QHBoxLayout(holder)
        hl.setContentsMargins(0, 0, 0, 0)
        inner = QWidget()
        inner.setMaximumWidth(820)
        lay = QVBoxLayout(inner)
        lay.setContentsMargins(36, 30, 36, 30)
        lay.setSpacing(14)
        h = QLabel(title)
        h.setObjectName("h1")
        lay.addWidget(h)
        if subtitle:
            s = QLabel(subtitle)
            s.setObjectName("hint")
            s.setWordWrap(True)
            lay.addWidget(s)
        lay.addSpacing(4)
        hl.addWidget(inner, 1)
        scroll.setWidget(holder)
        self.stack.addWidget(scroll)
        return lay

    # ----- Masaüstü -----
    def build_desktop(self):
        lay = self.new_page("Masaüstü", "Duvar kâğıdının üstünde büyük saat, tarih ve küçük bileşenler.")
        self.section(lay, "Saat")
        card = Card()
        self.cb_desk = Toggle(bool(self.prefs.get("desk_on", True)))
        self.cb_desk.toggled.connect(self.changed)
        card.add(make_row("Masaüstü saati", "Pencerelerin arkasında, masaüstünde görünür. Win+D ile de kalır.",
                          self.cb_desk))
        self.sl_desk = QSlider(Qt.Orientation.Horizontal)
        self.sl_desk.setRange(60, 160)
        self.sl_desk.setValue(int(round(float(self.prefs.get("desk_scale", 1.0)) * 100)))
        self.lb_desk = QLabel(f"%{self.sl_desk.value()}")
        self.lb_desk.setObjectName("value")
        self.sl_desk.valueChanged.connect(lambda v: self.lb_desk.setText(f"%{v}"))
        self.sl_desk.valueChanged.connect(self.changed)
        card.add(make_row("Boyut", "Saatin ve bileşenlerin büyüklüğü.", self.slider_box(self.sl_desk, self.lb_desk)))
        reset = QPushButton("Konumu sıfırla")
        reset.clicked.connect(lambda: (update_prefs(desk_pos=None), self.toast("Saat varsayılan yerine döndü")))
        card.add(make_row("Konum", "Saati fareyle sürükleyerek taşıyabilirsin.", reset))
        lay.addWidget(card)
        self.section(lay, "Bileşenler")
        card2 = Card()
        self.cb_desk_wx = Toggle(bool(self.prefs.get("desk_weather", True)))
        self.cb_desk_wx.toggled.connect(self.changed)
        card2.add(make_row("Hava durumu", "Saatin altında sıcaklık, durum ve konum.", self.cb_desk_wx))
        self.cb_desk_sys = Toggle(bool(self.prefs.get("desk_system", False)))
        self.cb_desk_sys.toggled.connect(self.changed)
        card2.add(make_row("Sistem kartı", "İşlemci, bellek ve pil (masaüstü bilgisayarda disk) kullanımı.",
                           self.cb_desk_sys))
        lay.addWidget(card2)
        lay.addStretch(1)

    def open_page(self, name):
        for i, (_, n) in enumerate(NAV):
            if n == name:
                self.stack.setCurrentIndex(i)
                self.nav_group.button(i).setChecked(True)
                return

    # ----- arama -----
    @staticmethod
    def fold(t):
        """Türkçe büyük/küçük harf ve şapka farkını yok say."""
        t = t.replace("İ", "i").replace("I", "ı").lower()
        return t.translate(str.maketrans("âîû", "aiu"))

    def page_texts(self, i):
        """Sayfadaki görünür yazılar: (widget, katlanmış metin)."""
        cache = getattr(self, "_search_cache", None)
        if cache is None:
            cache = self._search_cache = {}
        if i not in cache:
            from PyQt6.QtWidgets import QAbstractButton
            out = []
            page = self.stack.widget(i)
            for w in page.findChildren(QLabel) + page.findChildren(QAbstractButton):
                t = w.text() if hasattr(w, "text") else ""
                if t:
                    out.append((w, self.fold(t)))
            out.append((None, self.fold(NAV[i][1])))
            cache[i] = out
        return cache[i]

    def on_search(self, text):
        q = self.fold(text.strip())
        first = None
        for i in range(len(NAV)):
            btn = self.nav_group.button(i)
            if not q:
                btn.show()
                continue
            hits = [w for w, t in self.page_texts(i) if q in t]
            btn.setVisible(bool(hits))
            if hits and first is None:
                first = (i, next((w for w in hits if w is not None), None))
        self.no_result.setVisible(bool(q) and first is None)
        if first is None:
            return
        i, w = first
        cur = self.stack.currentIndex()
        cur_hits = [x for x, t in self.page_texts(cur) if q in t] if not self.nav_group.button(cur).isHidden() else []
        if cur_hits:                                   # açık sayfada da varsa orada kal
            i, w = cur, next((x for x in cur_hits if x is not None), None)
        self.stack.setCurrentIndex(i)
        self.nav_group.button(i).setChecked(True)
        if w is not None:
            self.stack.widget(i).ensureWidgetVisible(w, 40, 80)

    def section(self, lay, text):
        lb = QLabel(text.upper())
        lb.setObjectName("section")
        lb.setContentsMargins(4, 8, 0, 0)
        lay.addWidget(lb)

    def hint(self, text):
        lb = QLabel(text)
        lb.setObjectName("hint")
        lb.setWordWrap(True)
        lb.setContentsMargins(4, 0, 4, 0)
        return lb

    def toast(self, text, ok=True):
        self.status.setText(("✓  " if ok else "") + text)
        self.toast_timer.start(2600)

    # ----- ortak -----
    def changed(self, *args):
        if not self.loading:
            self.save_timer.start(250)

    def collect(self):
        auto = self.rb_auto.isChecked()
        il, ilce = self.ed_il.text().strip(), self.ed_ilce.text().strip()
        return {
            "autohide": self.cb_autohide.isChecked(),
            "notif_seconds": self.sp_notif.value(),
            "pomo_focus_min": self.sp_focus.value(),
            "pomo_break_min": self.sp_break.value(),
            "pomo_sound": self.cb_sound.isChecked(),
            "glass_tint": self.sl_dark.value() / 100.0,
            "accent": self.cb_accent.isChecked(),
            "greet_on": self.cb_greet.isChecked(),
            "start_logo": next((k for k, b in self.logo_btns.items() if b.isChecked()), "win11"),
            "shape": "notch" if self.sh_notch.isChecked() else "capsule",
            "corner_radius": self.sl_rad.value(),
            "desk_on": self.cb_desk.isChecked(),
            "desk_weather": self.cb_desk_wx.isChecked(),
            "desk_system": self.cb_desk_sys.isChecked(),
            "desk_scale": self.sl_desk.value() / 100.0,
            "accent_strength": self.sl_acc.value() / 100.0,
            "auto_location": auto,
            "weather_minutes": self.sp_weather.value(),
            "place": None if (auto or not il) else [il, ilce or il],
            "tabs": self.tab_order(),
            "taskbar_hide_native": self.cb_hide_native.isChecked(),
            "taskbar_autohide": self.cb_tb_autohide.isChecked(),
            "autostart": self.cb_autostart.isChecked(),
        }

    def flush_prefs(self):
        update_prefs(**self.collect())
        self.toast("Kaydedildi")

    # ----- Genel -----
    def build_general(self):
        lay = self.new_page("Genel", "Adanın davranışı ve çalışma durumu.")
        self.section(lay, "Davranış")
        card = Card()
        self.cb_autohide = Toggle(bool(self.prefs.get("autohide", True)))
        self.cb_autohide.toggled.connect(self.changed)
        card.add(make_row("Tam ekranda gizle",
                          "Oyun ya da tam ekran videoda ada kendiliğinden gizlenir.", self.cb_autohide))
        self.sp_notif = Stepper(3, 120, int(self.prefs.get("notif_seconds", 20)), " sn")
        self.sp_notif.valueChanged.connect(self.changed)
        card.add(make_row("Bildirim süresi", "Bildirim adada ne kadar kalsın.", self.sp_notif))
        btn_pos = QPushButton("Üst ortaya al")
        btn_pos.setCursor(Qt.CursorShape.PointingHandCursor)
        btn_pos.clicked.connect(self.reset_pos)
        card.add(make_row("Ada konumu",
                          "Adayı sürükleyerek taşıyabilirsin. Konum otomatik hatırlanır.", btn_pos))
        self.cb_autostart = Toggle(bool(self.prefs.get("autostart", True)))
        self.cb_autostart.toggled.connect(self.changed)
        card.add(make_row("Windows açılınca başlat",
                          "Bilgisayar açıldığında ada ve görev çubuğu kendiliğinden gelir.",
                          self.cb_autostart))
        lay.addWidget(card)

        self.section(lay, "Ada uygulaması")
        card2 = Card()
        self.lb_island = QLabel("")
        self.lb_island.setObjectName("hint")
        self.btn_start = QPushButton("Başlat")
        self.btn_start.setObjectName("primary")
        self.btn_start.clicked.connect(self.start_island)
        self.btn_restart = QPushButton("Yeniden başlat")
        self.btn_restart.clicked.connect(self.restart_island)
        self.btn_stop = QPushButton("Kapat")
        self.btn_stop.setObjectName("danger")
        self.btn_stop.clicked.connect(self.stop_island)
        for b in (self.btn_start, self.btn_restart, self.btn_stop):
            b.setCursor(Qt.CursorShape.PointingHandCursor)
        card2.add(make_row("Ada", self.lb_island,
                           hbox(self.btn_start, self.btn_restart, self.btn_stop)))
        lay.addWidget(card2)
        if psutil is None:
            lay.addWidget(self.hint("Çalışan adayı görmek ve kapatmak için: pip install psutil"))
        lay.addStretch(1)

    def reset_pos(self):
        update_prefs(reset_pos=True)
        self.toast("Ada üst ortaya taşınacak")

    def refresh_island_state(self):
        pids = island_pids()
        running = bool(pids)
        on = "<span style='color:#6fe3a8'>●</span>&nbsp;&nbsp;Çalışıyor"
        off = "<span style='color:rgba(255,255,255,0.45)'>●</span>&nbsp;&nbsp;Çalışmıyor"
        if psutil is None:
            self.lb_island.setText("Durum bilinmiyor (psutil kurulu değil).")
            self.pill.setText("<span style='color:rgba(255,255,255,0.45)'>●</span>&nbsp;&nbsp;Durum bilinmiyor")
        else:
            self.lb_island.setText(on if running else off)
            self.pill.setText(on if running else off)
        self.btn_start.setEnabled(not running)
        self.btn_restart.setEnabled(running)
        self.btn_stop.setEnabled(running)

    def start_island(self):
        if T.launch("main"):
            self.toast("Ada başlatılıyor…")
        else:
            self.toast("Başlatılamadı.", ok=False)
        QTimer.singleShot(2000, self.refresh_island_state)
        QTimer.singleShot(2000, self.refresh_taskbar_state)

    def stop_island(self):
        st = app_status()
        if st:                                       # düzgün kapat: Windows çubuğunu kendisi geri getirir
            update_prefs(app_quit=True)
            QTimer.singleShot(3000, lambda pid=int(st["pid"]): self.force_stop(pid))
        for pid in legacy_pids("island_qt"):
            try:
                psutil.Process(pid).terminate()
            except Exception:
                pass
        QTimer.singleShot(1200, self.refresh_island_state)
        QTimer.singleShot(1200, self.refresh_taskbar_state)

    def force_stop(self, pid):
        try:
            if psutil is not None and psutil.pid_exists(pid):
                psutil.Process(pid).terminate()
                show_native_taskbar()
        except Exception:
            pass
        self.refresh_island_state()
        self.refresh_taskbar_state()

    def restart_island(self):
        self.stop_island()
        QTimer.singleShot(3500, self.start_island)

    # ----- Pomodoro -----
    def build_pomo(self):
        lay = self.new_page("Pomodoro", "Odak ve mola süreleri ile bitiş melodisi.")
        card = Card()
        self.sp_focus = Stepper(1, 180, int(self.prefs.get("pomo_focus_min", 25)), " dk")
        self.sp_focus.valueChanged.connect(self.changed)
        card.add(make_row("Odak süresi", "Bir çalışma turunun uzunluğu.", self.sp_focus))
        self.sp_break = Stepper(1, 60, int(self.prefs.get("pomo_break_min", 5)), " dk")
        self.sp_break.valueChanged.connect(self.changed)
        card.add(make_row("Mola süresi", "Turlar arasındaki dinlenme.", self.sp_break))
        self.cb_sound = Toggle(bool(self.prefs.get("pomo_sound", True)))
        self.cb_sound.toggled.connect(self.changed)
        card.add(make_row("Bitiş melodisi", "Süre dolunca kısa bir melodi çalar.", self.cb_sound))
        btn = QPushButton("Melodiyi dene")
        btn.setCursor(Qt.CursorShape.PointingHandCursor)
        btn.clicked.connect(self.test_sound)
        card.add(make_row("Melodi testi", "Sesin çalıştığından emin ol.", btn))
        lay.addWidget(card)
        lay.addWidget(self.hint("Çalışan sayaç etkilenmez; yeni süre sıfırlayınca ya da "
                                "bir sonraki turda geçerli olur."))
        lay.addStretch(1)

    def test_sound(self):
        try:
            import threading
            import winsound

            def run():
                for freq, ms in ((880, 180), (1175, 180), (1568, 380)):
                    winsound.Beep(freq, ms)
            threading.Thread(target=run, daemon=True).start()
        except Exception:
            QApplication.beep()

    # ----- Notlar -----
    def build_notes(self):
        lay = self.new_page("Notlar", "Adadaki Pomodoro sayfasında görünen hızlı notlar.")
        row = QHBoxLayout()
        row.setSpacing(14)

        left = QVBoxLayout()
        left.setSpacing(10)
        btn_new = QPushButton("+  Yeni not")
        btn_new.setObjectName("primary")
        btn_new.setCursor(Qt.CursorShape.PointingHandCursor)
        btn_new.clicked.connect(self.note_new)
        left.addWidget(btn_new)
        self.note_list = QListWidget()
        self.note_list.setFixedWidth(240)
        self.note_list.setMinimumHeight(360)
        self.note_list.currentRowChanged.connect(self.note_selected)
        left.addWidget(self.note_list, 1)
        row.addLayout(left)

        card = Card()
        box = QWidget()
        bl = QVBoxLayout(box)
        bl.setContentsMargins(14, 14, 14, 14)
        bl.setSpacing(10)
        self.note_edit = QPlainTextEdit()
        self.note_edit.setMinimumHeight(290)
        self.note_edit.setPlaceholderText("Bir not seç ya da yeni not ekle…")
        self.note_edit.textChanged.connect(self.note_text_changed)
        bl.addWidget(self.note_edit, 1)
        self.note_info = QLabel("")
        self.note_info.setObjectName("hint")
        bl.addWidget(self.note_info)
        bottom = QHBoxLayout()
        bottom.setSpacing(10)
        self.cb_done = Toggle(False)
        self.cb_done.toggled.connect(self.note_done_changed)
        lab = QLabel("Tamamlandı")
        bottom.addWidget(self.cb_done)
        bottom.addWidget(lab)
        bottom.addStretch(1)
        btn_del = QPushButton("Notu sil")
        btn_del.setObjectName("danger")
        btn_del.setCursor(Qt.CursorShape.PointingHandCursor)
        btn_del.clicked.connect(self.note_delete)
        bottom.addWidget(btn_del)
        bl.addLayout(bottom)
        card.add(box)
        row.addWidget(card, 1)
        lay.addLayout(row, 1)
        self.fill_note_list()

    def note_label(self, n):
        first = " ".join(str(n.get("text", "")).split())[:34] or "(boş not)"
        return ("✓  " if n.get("done") else "") + first

    def fill_note_list(self, select=-1):
        prev = self.loading
        self.loading = True
        self.note_list.clear()
        for n in self.notes:
            self.note_list.addItem(QListWidgetItem(self.note_label(n)))
        self.loading = prev
        if 0 <= select < len(self.notes):
            self.note_list.setCurrentRow(select)
        else:
            self.note_selected(-1)

    def cur(self):
        i = self.note_list.currentRow()
        return i if 0 <= i < len(self.notes) else -1

    def note_selected(self, row):
        prev = self.loading
        self.loading = True
        i = self.cur()
        if i < 0:
            self.note_edit.setPlainText("")
            self.note_edit.setEnabled(False)
            self.cb_done.setEnabled(False)
            self.cb_done.setChecked(False)
            self.note_info.setText("")
        else:
            self.note_edit.setEnabled(True)
            self.cb_done.setEnabled(True)
            self.note_edit.setPlainText(str(self.notes[i].get("text", "")))
            self.cb_done.setChecked(bool(self.notes[i].get("done")))
            self.update_note_info()
        self.loading = prev

    def update_note_info(self):
        t = self.note_edit.toPlainText()
        self.note_info.setText(f"{count_words(t)} kelime · {len(t)}/{NOTE_MAX} karakter")

    def note_text_changed(self):
        if self.loading:
            return
        i = self.cur()
        if i < 0:
            return
        t = self.note_edit.toPlainText()
        if len(t) > NOTE_MAX:
            self.loading = True
            self.note_edit.setPlainText(t[:NOTE_MAX])
            c = self.note_edit.textCursor()
            c.movePosition(c.MoveOperation.End)
            self.note_edit.setTextCursor(c)
            self.loading = False
            t = t[:NOTE_MAX]
        self.notes[i]["text"] = t
        self.note_list.item(i).setText(self.note_label(self.notes[i]))
        self.update_note_info()
        self._notes_dirty = True
        self.notes_timer.start(400)

    def note_done_changed(self, checked):
        if self.loading:
            return
        i = self.cur()
        if i >= 0:
            self.notes[i]["done"] = bool(checked)
            self.note_list.item(i).setText(self.note_label(self.notes[i]))
            self._notes_dirty = True
            self.notes_timer.start(100)

    def note_new(self):
        self.notes.insert(0, {"text": "", "done": False})
        self.fill_note_list(select=0)
        self.note_edit.setFocus()
        self._notes_dirty = True
        self.notes_timer.start(100)

    def note_delete(self):
        i = self.cur()
        if i < 0:
            return
        del self.notes[i]
        self.fill_note_list(select=min(i, len(self.notes) - 1))
        self._notes_dirty = True
        self.notes_timer.start(100)

    def flush_notes(self):
        save_json(NOTES_PATH, self.notes)
        self._notes_mtime = file_mtime(NOTES_PATH)
        self._notes_dirty = False
        self.toast("Not kaydedildi")

    def check_notes_file(self):
        """Ada bir notu işaretlediyse/sildiyse burada da güncelle (yazarken dokunma)."""
        m = file_mtime(NOTES_PATH)
        if m == self._notes_mtime or self._notes_dirty:
            return
        self._notes_mtime = m
        data = load_json(NOTES_PATH, None)
        if isinstance(data, list):
            keep = self.note_list.currentRow()
            self.notes = data
            self.fill_note_list(select=keep)

    # ----- Görünüm -----
    def build_look(self):
        lay = self.new_page("Görünüm", "Adanın camı, şekli ve albüm kapağı renkleri.")

        # önizleme: örnek bir masaüstü üstünde cam ada (koyuluk ve renk ayarı canlı yansır)
        pcard = Card()
        pbox = QWidget()
        pl = QVBoxLayout(pbox)
        pl.setContentsMargins(20, 18, 20, 14)
        pl.setSpacing(8)
        self.preview = QLabel()
        self.preview.setFixedSize(PREVIEW_W + 120, PREVIEW_H + 20)
        self.preview.setAlignment(Qt.AlignmentFlag.AlignCenter)
        pl.addWidget(self.preview, 0, Qt.AlignmentFlag.AlignHCenter)
        cap = QLabel("Önizleme: örnek masaüstü üstünde")
        cap.setObjectName("hint")
        cap.setAlignment(Qt.AlignmentFlag.AlignHCenter)
        pl.addWidget(cap)
        pcard.add(pbox)
        lay.addWidget(pcard)

        self.section(lay, "Cam")
        card = Card()
        self.cb_blur = Toggle(False)          # bulanıklık kaldırıldı; önizleme için gizli tutulur
        self.cb_blur.setVisible(False)
        self.sl_dark = QSlider(Qt.Orientation.Horizontal)
        self.sl_dark.setRange(15, 95)
        self.sl_dark.setValue(int(round(float(self.prefs.get("glass_tint", 0.5)) * 100)))
        self.lb_dark = QLabel(f"%{self.sl_dark.value()}")
        self.lb_dark.setObjectName("value")
        self.sl_dark.valueChanged.connect(lambda v: self.lb_dark.setText(f"%{v}"))
        self.sl_dark.valueChanged.connect(self.render_preview)
        self.sl_dark.valueChanged.connect(self.changed)
        card.add(make_row("Cam koyuluğu", "Düşük: arkası daha çok görünür. Yüksek: yazılar her zeminde okunur.",
                          self.slider_box(self.sl_dark, self.lb_dark)))
        self.sh_capsule = ShapeChoice("capsule", "Kapsül")
        self.sh_notch = ShapeChoice("notch", "Çentik")
        shape_grp = QButtonGroup(self)
        shape_grp.setExclusive(True)
        shape_grp.addButton(self.sh_capsule)
        shape_grp.addButton(self.sh_notch)
        self._shape_group = shape_grp
        (self.sh_notch if self.prefs.get("shape") == "notch" else self.sh_capsule).setChecked(True)
        self.sh_notch.toggled.connect(self.changed)
        self.sh_notch.toggled.connect(self.render_preview)
        card.add(make_row("Ada şekli", "Kapsül ekranın üstünde yüzer, çentik üst kenara yapışır.",
                          hbox(self.sh_capsule, self.sh_notch, spacing=10)))
        self.sl_rad = QSlider(Qt.Orientation.Horizontal)
        self.sl_rad.setRange(8, 40)
        self.sl_rad.setValue(int(self.prefs.get("corner_radius", 26)))
        self.lb_rad = QLabel(f"{self.sl_rad.value()} px")
        self.lb_rad.setObjectName("value")
        self.sl_rad.valueChanged.connect(lambda v: self.lb_rad.setText(f"{v} px"))
        self.sl_rad.valueChanged.connect(self.render_preview)
        self.sl_rad.valueChanged.connect(self.changed)
        card.add(make_row("Köşe yuvarlaklığı", "Az: daha keskin köşeler. Çok: daha yumuşak, hap gibi bir ada.",
                          self.slider_box(self.sl_rad, self.lb_rad)))
        self.cb_greet = Toggle(bool(self.prefs.get("greet_on", True)))
        self.cb_greet.toggled.connect(self.changed)
        card.add(make_row("Açılışta merhaba", "Uygulama açılınca ada genişleyip el yazısıyla \"hoşgeldin\" yazar, "
                          "sonra normal haline döner.", self.cb_greet))
        lay.addWidget(card)

        self.section(lay, "Albüm rengi")
        card2 = Card()
        self.cb_accent = Toggle(bool(self.prefs.get("accent", True)))
        self.cb_accent.toggled.connect(self.changed)
        self.cb_accent.toggled.connect(self.render_preview)
        card2.add(make_row("Albüm rengini yansıt",
                           "Çalan şarkının kapak rengi camın içine karışır; sanatçı adı ve "
                           "ilerleme çizgisi de o rengi alır.", self.cb_accent))
        self.sl_acc = QSlider(Qt.Orientation.Horizontal)
        self.sl_acc.setRange(10, 100)
        self.sl_acc.setValue(int(round(float(self.prefs.get("accent_strength", 0.85)) * 100)))
        self.lb_acc = QLabel(f"%{self.sl_acc.value()}")
        self.lb_acc.setObjectName("value")
        self.sl_acc.valueChanged.connect(lambda v: self.lb_acc.setText(f"%{v}"))
        self.sl_acc.valueChanged.connect(self.changed)
        self.sl_acc.valueChanged.connect(self.render_preview)
        card2.add(make_row("Renk yoğunluğu", "Albüm renginin ne kadar belirgin olacağı.",
                           self.slider_box(self.sl_acc, self.lb_acc)))
        lay.addWidget(card2)
        lay.addStretch(1)
        self.load_preview_wall()
        self.render_preview()

    def slider_box(self, slider, label):
        slider.setFixedWidth(220)
        label.setFixedWidth(46)
        label.setAlignment(Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter)
        return hbox(slider, label, spacing=12)

    def load_preview_wall(self):
        """Önizleme için örnek masaüstü: klasördeki resim, yoksa çizilmiş bir gökyüzü."""
        pw, ph = PREVIEW_W + 120, PREVIEW_H + 20
        path = os.path.join(HERE, DEFAULT_BG)
        pm = QPixmap(path) if os.path.exists(path) else QPixmap()
        if pm.isNull():
            pm = QPixmap(pw, ph)
            p = QPainter(pm)
            g = QLinearGradient(0, 0, pw, ph)
            g.setColorAt(0, QColor("#4f86b8"))
            g.setColorAt(1, QColor("#1f3550"))
            p.fillRect(pm.rect(), QBrush(g))
            p.end()
        pm = pm.scaled(pw, ph, Qt.AspectRatioMode.KeepAspectRatioByExpanding,
                       Qt.TransformationMode.SmoothTransformation)
        pm = pm.copy((pm.width() - pw) // 2, (pm.height() - ph) // 2, pw, ph)
        self._wall = pm
        self._wall_blur = pm.scaled(pw // 12, ph // 12, Qt.AspectRatioMode.IgnoreAspectRatio,
                                    Qt.TransformationMode.SmoothTransformation).scaled(
            pw, ph, Qt.AspectRatioMode.IgnoreAspectRatio, Qt.TransformationMode.SmoothTransformation)

    def render_preview(self, *args):
        if not hasattr(self, "_wall") or not hasattr(self, "sl_acc"):
            return
        pw, ph = PREVIEW_W + 120, PREVIEW_H + 20
        out = QPixmap(pw, ph)
        out.fill(Qt.GlobalColor.transparent)
        p = QPainter(out)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        frame = QPainterPath()
        frame.addRoundedRect(QRectF(0, 0, pw, ph), 10, 10)
        p.setClipPath(frame)
        p.drawPixmap(0, 0, self._wall)
        notch = self.sh_notch.isChecked()
        iw, ih = 300, 96
        r = QRectF((pw - iw) / 2, 0 if notch else 12, iw, ih)
        isl = QPainterPath()
        rad = min(ih / 2, self.sl_rad.value() * 0.9)      # önizleme adası gerçeğinden biraz küçük
        if notch:
            isl.moveTo(r.left(), r.top())
            isl.lineTo(r.right(), r.top())
            isl.lineTo(r.right(), r.bottom() - rad)
            isl.arcTo(QRectF(r.right() - 2 * rad, r.bottom() - 2 * rad, 2 * rad, 2 * rad), 0, -90)
            isl.lineTo(r.left() + rad, r.bottom())
            isl.arcTo(QRectF(r.left(), r.bottom() - 2 * rad, 2 * rad, 2 * rad), 270, -90)
            isl.closeSubpath()
        else:
            isl.addRoundedRect(r, rad, rad)
        p.save()
        p.setClipPath(isl, Qt.ClipOperation.IntersectClip)
        if self.cb_blur.isChecked():
            p.drawPixmap(0, 0, self._wall_blur)
        p.restore()
        T.paint_glass(p, isl, r, self.sl_dark.value() / 100.0, self.cb_blur.isChecked())
        acc = QColor("#d9708f")
        if self.cb_accent.isChecked():
            g = QLinearGradient(r.left(), 0, r.right(), 0)
            a1, a2 = QColor(acc), QColor(acc)
            st = self.sl_acc.value() / 100.0
            a1.setAlphaF(min(1.0, st * 0.62))
            a2.setAlphaF(min(1.0, st * 0.12))
            g.setColorAt(0, a1)
            g.setColorAt(1, a2)
            p.fillPath(isl, QBrush(g))
        T.paint_glass_edge(p, isl, r)
        # örnek içerik: kapak, şarkı adı, sanatçı, ilerleme
        ax, ay = r.left() + 16, r.top() + 14
        cov = QLinearGradient(ax, ay, ax + 46, ay + 46)
        cov.setColorAt(0, QColor("#f0a3bd"))
        cov.setColorAt(1, QColor("#7b4f8a"))
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QBrush(cov))
        p.drawRoundedRect(QRectF(ax, ay, 46, 46), 9, 9)
        f1 = T.font(10.5, QFont.Weight.DemiBold, display=True)
        f2 = T.font(9)
        p.setFont(f1)
        p.setPen(QColor("white"))
        p.drawText(QRectF(ax + 58, ay + 4, 200, 20), Qt.AlignmentFlag.AlignLeft, "Gece Yarısı Treni")
        p.setFont(f2)
        ink = T.lighten_for_text(acc) if self.cb_accent.isChecked() else QColor(T.ICE)
        p.setPen(ink)
        p.drawText(QRectF(ax + 58, ay + 24, 200, 18), Qt.AlignmentFlag.AlignLeft, "Kalben")
        y = r.bottom() - 18
        xa, xb = r.left() + 16, r.right() - 16
        xp = xa + (xb - xa) * 0.62
        wave = QPainterPath()
        import math
        wave.moveTo(xa, y)
        x = xa
        while x < xp:
            x = min(xp, x + 1.5)
            wave.lineTo(x, y + 2.4 * min(1.0, (xp - x) / 8) * math.sin((x - xa) / 12 * 2 * math.pi))
        pen = QPen(ink, 2)
        pen.setCapStyle(Qt.PenCapStyle.RoundCap)
        p.setPen(pen)
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.drawPath(wave)
        p.setPen(QPen(QColor(255, 255, 255, 60), 2))
        p.drawLine(QPointF(xp + 4, y), QPointF(xb, y))
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor("white"))
        p.drawRoundedRect(QRectF(xp - 1.5, y - 6, 3, 12), 1.5, 1.5)
        p.end()
        self.preview.setPixmap(out)

    # ----- Hava durumu -----
    def build_weather(self):
        lay = self.new_page("Hava durumu", "Veriler Meteoroloji Genel Müdürlüğü'nden (MGM) alınır.")
        place = self.prefs.get("place")
        auto = bool(self.prefs.get("auto_location", True))

        self.rb_auto = QPushButton("Otomatik")
        self.rb_auto.setObjectName("segL")
        self.rb_manual = QPushButton("Elle")
        self.rb_manual.setObjectName("segR")
        grp = QButtonGroup(self)
        grp.setExclusive(True)
        for b in (self.rb_auto, self.rb_manual):
            b.setCheckable(True)
            b.setCursor(Qt.CursorShape.PointingHandCursor)
            grp.addButton(b)
        self._loc_group = grp
        (self.rb_auto if auto else self.rb_manual).setChecked(True)
        seg = QWidget()
        sl = QHBoxLayout(seg)
        sl.setContentsMargins(0, 0, 0, 0)
        sl.setSpacing(0)
        sl.addWidget(self.rb_auto)
        sl.addWidget(self.rb_manual)

        self.ed_il = QLineEdit()
        self.ed_il.setPlaceholderText("İl (ör. Kocaeli)")
        self.ed_il.setFixedWidth(160)
        self.ed_ilce = QLineEdit()
        self.ed_ilce.setPlaceholderText("İlçe (ör. İzmit)")
        self.ed_ilce.setFixedWidth(160)
        if isinstance(place, (list, tuple)) and len(place) == 2:
            self.ed_il.setText(str(place[0]))
            self.ed_ilce.setText(str(place[1]))

        card = Card()
        card.add(make_row("Konum", "Otomatik: Windows konumu, olmazsa IP adresi.", seg))
        card.add(make_row("İl ve ilçe", "Konumu elle verirsen buraya yaz.",
                          hbox(self.ed_il, self.ed_ilce)))
        self.sp_weather = Stepper(1, 100, int(self.prefs.get("weather_minutes", 15)), " dk")
        self.sp_weather.valueChanged.connect(self.changed)
        card.add(make_row("Yenileme aralığı",
                          "Konum ve hava durumu bu sürede bir yeniden alınır.", self.sp_weather))
        lay.addWidget(card)
        lay.addWidget(self.hint("IP ile bulunan konum şehir düzeyinde yanlış çıkabilir. "
                                "Doğru çıkmazsa \"Elle\"yi seçip il ve ilçeyi yaz."))
        lay.addStretch(1)

        self.rb_auto.toggled.connect(self.update_loc_fields)
        self.rb_auto.toggled.connect(self.changed)
        self.ed_il.textChanged.connect(self.changed)
        self.ed_ilce.textChanged.connect(self.changed)
        self.update_loc_fields()

    def update_loc_fields(self, *args):
        manual = self.rb_manual.isChecked()
        self.ed_il.setEnabled(manual)
        self.ed_ilce.setEnabled(manual)

    # ----- Sekmeler -----
    def build_tabs(self):
        lay = self.new_page("Sekmeler", "Adada hangi sayfaların görüneceğini ve sırasını seç.")
        lay.addWidget(self.hint("İşaretli sekmeler adada görünür. Sürükleyerek sırayı değiştirebilirsin. "
                                "Ana sayfa her zaman açık kalır."))
        self.tab_list = QListWidget()
        self.tab_list.setDragDropMode(QAbstractItemView.DragDropMode.InternalMove)
        self.tab_list.setMinimumHeight(320)
        names = dict(ALL_TABS)
        saved = self.prefs.get("tabs")
        order = [k for k in saved if k in names] if isinstance(saved, list) else [k for k, _ in ALL_TABS]
        if "main" not in order:
            order.insert(0, "main")
        for k, _ in ALL_TABS:
            if k not in order:
                order.append(k)
        on = set(saved) if isinstance(saved, list) else {k for k, _ in ALL_TABS}
        on.add("main")
        for k in order:
            it = QListWidgetItem(names[k])
            it.setData(Qt.ItemDataRole.UserRole, k)
            flags = it.flags() | Qt.ItemFlag.ItemIsUserCheckable
            if k == "main":
                flags &= ~Qt.ItemFlag.ItemIsUserCheckable
            it.setFlags(flags)
            it.setCheckState(Qt.CheckState.Checked if k in on else Qt.CheckState.Unchecked)
            self.tab_list.addItem(it)
        self.tab_list.itemChanged.connect(self.changed)
        self.tab_list.model().rowsMoved.connect(self.changed)
        lay.addWidget(self.tab_list)
        lay.addStretch(1)

    def tab_order(self):
        out = []
        for i in range(self.tab_list.count()):
            it = self.tab_list.item(i)
            if it.checkState() == Qt.CheckState.Checked:
                out.append(it.data(Qt.ItemDataRole.UserRole))
        if "main" not in out:
            out.insert(0, "main")
        return out

    # ----- Görev çubuğu -----
    def build_taskbar(self):
        lay = self.new_page("Görev çubuğu",
                            "Adayla aynı buzlu camdan, ekranın altında yüzen görev çubuğu.")
        card = Card()
        self.lb_tb = QLabel("")
        self.lb_tb.setObjectName("hint")
        self.btn_tb_start = QPushButton("Başlat")
        self.btn_tb_start.setObjectName("primary")
        self.btn_tb_start.clicked.connect(self.start_taskbar)
        self.btn_tb_stop = QPushButton("Kapat")
        self.btn_tb_stop.setObjectName("danger")
        self.btn_tb_stop.clicked.connect(self.stop_taskbar)
        for b in (self.btn_tb_start, self.btn_tb_stop):
            b.setCursor(Qt.CursorShape.PointingHandCursor)
        card.add(make_row("Görev çubuğu", self.lb_tb, hbox(self.btn_tb_start, self.btn_tb_stop)))
        self.cb_hide_native = Toggle(bool(self.prefs.get("taskbar_hide_native", False)))
        self.cb_hide_native.toggled.connect(self.changed)
        card.add(make_row("Windows görev çubuğunu gizle",
                          "Açıkken Windows'un kendi çubuğu gizlenir, kapatınca geri gelir.",
                          self.cb_hide_native))
        self.cb_tb_autohide = Toggle(bool(self.prefs.get("taskbar_autohide", True)))
        self.cb_tb_autohide.toggled.connect(self.changed)
        card.add(make_row("Otomatik gizle",
                          "Bir uygulama tam ekran ya da büyütülmüşken çubuk aşağı kayar; fareyi en alta "
                          "götürünce geri gelir.", self.cb_tb_autohide))
        lay.addWidget(card)

        import ada_logolar as L
        self.section(lay, "Başlat simgesi")
        lcard = Card()
        lbox = QWidget()
        grid = QGridLayout(lbox)
        grid.setContentsMargins(18, 16, 18, 16)
        grid.setHorizontalSpacing(10)
        grid.setVerticalSpacing(10)
        self.logo_grp = QButtonGroup(self)
        self.logo_grp.setExclusive(True)
        cur = self.prefs.get("start_logo", L.DEFAULT)
        self.logo_btns = {}
        for i, (key, label) in enumerate(L.LOGOS):
            b = LogoChoice(key, label)
            b.setChecked(key == cur)
            b.toggled.connect(self.changed)
            self.logo_grp.addButton(b)
            self.logo_btns[key] = b
            grid.addWidget(b, i // 3, i % 3)
        grid.setColumnStretch(3, 1)
        lcard.add(lbox)
        lay.addWidget(lcard)

        self.section(lay, "Sabitlenen uygulamalar")
        self.icon_provider = QFileIconProvider()
        self.pin_list = QListWidget()
        self.pin_list.setIconSize(QSize(24, 24))
        self.pin_list.setDragDropMode(QAbstractItemView.DragDropMode.InternalMove)
        self.pin_list.setMinimumHeight(220)
        self.pin_list.model().rowsMoved.connect(self.save_pins)
        self.pin_list.itemSelectionChanged.connect(self.pin_sel_changed)
        lay.addWidget(self.pin_list)
        self.btn_pin_add = QPushButton("+  Uygulama ekle")
        self.btn_pin_add.setObjectName("primary")
        self.btn_pin_add.clicked.connect(self.add_pins)
        self.btn_pin_import = QPushButton("Windows görev çubuğundan al")
        self.btn_pin_import.clicked.connect(self.import_native_pins)
        self.btn_pin_del = QPushButton("Kaldır")
        self.btn_pin_del.setObjectName("danger")
        self.btn_pin_del.clicked.connect(self.remove_pins)
        for b in (self.btn_pin_add, self.btn_pin_import, self.btn_pin_del):
            b.setCursor(Qt.CursorShape.PointingHandCursor)
        row = QHBoxLayout()
        row.addWidget(self.btn_pin_add)
        row.addWidget(self.btn_pin_import)
        row.addStretch(1)
        row.addWidget(self.btn_pin_del)
        lay.addLayout(row)
        lay.addWidget(self.hint("Sürükleyerek sırayı değiştirebilirsin; görev çubuğu hemen güncellenir. "
                                "Çubukta bir simgeye sağ tıklayarak da sabitleyip kaldırabilirsin."))
        lay.addStretch(1)
        self.fill_pins()
        self.refresh_taskbar_state()

    # ----- sabitlenen uygulamalar -----
    def fill_pins(self):
        pins = load_json(PINS_PATH, [])
        pins = [p for p in pins if isinstance(p, str)] if isinstance(pins, list) else []
        self.pin_list.blockSignals(True)
        self.pin_list.clear()
        for p in pins:
            store = p.lower().startswith(T.APPS_PREFIX.lower())
            pm = T.shell_icon(p, 48) if (store or p.lower().endswith(".lnk")) else None
            icon = QIcon(pm) if pm is not None else T.file_icon(self.icon_provider, p)
            it = QListWidgetItem(icon, T.shell_display_name(p))
            it.setData(Qt.ItemDataRole.UserRole, p)
            if not store and not os.path.exists(p):
                it.setText(it.text() + "  (bulunamadı)")
            it.setToolTip(p)
            self.pin_list.addItem(it)
        self.pin_list.blockSignals(False)
        if not pins:
            it = QListWidgetItem("Henüz sabitlenen uygulama yok. “Uygulama ekle” ile başla.")
            it.setFlags(Qt.ItemFlag.NoItemFlags)
            self.pin_list.addItem(it)
        self.pin_sel_changed()

    def current_pins(self):
        out = []
        for i in range(self.pin_list.count()):
            p = self.pin_list.item(i).data(Qt.ItemDataRole.UserRole)
            if p:
                out.append(p)
        return out

    def save_pins(self, *_):
        save_json(PINS_PATH, self.current_pins())
        self.toast("Görev çubuğu güncellendi")

    def pin_sel_changed(self):
        self.btn_pin_del.setEnabled(bool(self.pin_list.selectedItems()))

    def add_pins(self):
        dlg = AppPicker(self, self.icon_provider, self.current_pins())
        if dlg.exec() != QDialog.DialogCode.Accepted:
            return
        pins = T.merge_pins(self.current_pins(), dlg.chosen)   # aynı uygulama iki kez eklenmesin
        save_json(PINS_PATH, pins)
        self.fill_pins()
        self.toast("Görev çubuğuna eklendi")

    def import_native_pins(self):
        """Windows görev çubuğuna sabitlenenleri, Windows'taki sırasıyla başa al."""
        native = T.native_pins()
        if not native:
            self.toast("Windows görev çubuğunda sabitlenen uygulama bulunamadı.", ok=False)
            return
        before = len(self.current_pins())
        pins = T.merge_pins(native, self.current_pins())
        save_json(PINS_PATH, pins)
        self.fill_pins()
        added = len(pins) - before
        self.toast(f"{added} uygulama eklendi" if added > 0 else "Hepsi zaten ekliydi; sıra Windows'a göre güncellendi")

    def remove_pins(self):
        gone = {it.data(Qt.ItemDataRole.UserRole) for it in self.pin_list.selectedItems()}
        save_json(PINS_PATH, [p for p in self.current_pins() if p not in gone])
        self.fill_pins()
        self.toast("Kaldırıldı")

    def taskbar_running(self):
        st = app_status()
        return bool(st and st.get("taskbar")) or bool(legacy_pids("gorev_cubugu"))

    def refresh_taskbar_state(self):
        if not hasattr(self, "lb_tb"):
            return
        running = self.taskbar_running()
        self.lb_tb.setText("<span style='color:#6fe3a8'>●</span>&nbsp;&nbsp;Çalışıyor" if running
                           else "<span style='color:rgba(255,255,255,0.45)'>●</span>&nbsp;&nbsp;Çalışmıyor")
        self.btn_tb_start.setEnabled(not running)
        self.btn_tb_stop.setEnabled(running)

    def start_taskbar(self):
        update_prefs(taskbar_on=True)            # çalışan Dinamik Ada çubuğu açar
        if not app_status():
            T.launch("main")
            QTimer.singleShot(2000, self.refresh_island_state)
        self.toast("Görev çubuğu başlatılıyor…")
        QTimer.singleShot(2000, self.refresh_taskbar_state)

    def stop_taskbar(self):
        # çubuk kendini kapatır, Windows çubuğunu geri açar (eski ayrı süreç taskbar_quit'e bakar)
        update_prefs(taskbar_on=False, taskbar_quit=True)
        QTimer.singleShot(2500, self.refresh_taskbar_state)

    def closeEvent(self, e):
        if self.notes_timer.isActive():
            self.flush_notes()
        if self.save_timer.isActive():
            self.flush_prefs()
        super().closeEvent(e)


if __name__ == "__main__":
    app = QApplication(sys.argv)
    app.setFont(QFont(T.ui_family(), 10))
    win = Ayarlar()
    win.show()
    if "--sayfa" in sys.argv[1:-1]:
        win.open_page(sys.argv[sys.argv.index("--sayfa") + 1])
    sys.exit(app.exec())