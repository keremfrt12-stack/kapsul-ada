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

from PyQt6.QtCore import (QEasingCurve, QPropertyAnimation, QRectF, Qt, QTimer, pyqtProperty,
                          pyqtSignal)
from PyQt6.QtGui import QColor, QFont, QPainter, QPainterPath, QPixmap
from PyQt6.QtWidgets import (QAbstractButton, QAbstractItemView, QApplication, QButtonGroup,
                             QFileDialog, QFrame, QHBoxLayout, QLabel, QLineEdit, QListWidget,
                             QListWidgetItem, QPlainTextEdit, QPushButton, QScrollArea, QSlider,
                             QStackedWidget, QVBoxLayout, QWidget)

try:
    import psutil
except Exception:
    psutil = None

if getattr(sys, "frozen", False):
    HERE = os.path.dirname(sys.executable)
else:
    HERE = os.path.dirname(os.path.abspath(__file__))

PREFS_PATH = os.path.join(HERE, "ada_ayar.json")
NOTES_PATH = os.path.join(HERE, "notlar.json")
ISLAND_SCRIPT = os.path.join(HERE, "island_qt.py")
NOTE_MAX = 6000                      # ada ile aynı sınır (yaklaşık 800+ kelime)
DEFAULT_BG = "kapsul.jpg"
PREVIEW_W, PREVIEW_H = 360, 120      # adanın arka plan resmi boyutu

ALL_TABS = [("main", "Ana sayfa (saat, hava, müzik)"), ("sys", "Sistem durumu"),
            ("apps", "Uygulamalar"), ("pomo", "Pomodoro ve notlar"),
            ("clip", "Pano geçmişi"), ("vol", "Ses karıştırıcı")]

# kenar çubuğu: (simge, ad)
NAV = [("⚙️", "Genel"), ("⏳", "Pomodoro"), ("📝", "Notlar"), ("🖌️", "Görünüm"),
       ("⛅", "Hava durumu"), ("📑", "Sekmeler")]

ACCENT_A = "#7c5cff"                 # mor
ACCENT_B = "#d6336c"                 # kırmızımsı pembe (adanın renkleriyle uyumlu)

STYLE = """
QWidget { color: #f2f2f7; font-size: 13px; }
QWidget#root { background: #121215; }
QFrame#sidebar { background: #0d0d10; border-right: 1px solid #1f1f25; }
QLabel { background: transparent; }
QLabel#brand { font-size: 17px; font-weight: 700; }
QLabel#h1 { font-size: 24px; font-weight: 700; }
QLabel#section { color: #8b8b96; font-size: 11px; font-weight: 700; }
QLabel#hint { color: #8b8b96; font-size: 12px; }
QLabel#rowtitle { font-size: 13.5px; font-weight: 600; }
QLabel#pill { background: #17171c; border: 1px solid #26262d; border-radius: 12px;
              padding: 7px 12px; color: #c7c7d1; }
QLabel#status { color: #8b8b96; font-size: 12px; }
QLabel#value { color: #c7c7d1; font-weight: 600; }

QFrame#card { background: #1a1a1f; border: 1px solid #26262d; border-radius: 14px; }
QFrame#divider { background: #26262d; border: none; }

QPushButton { background: #24242a; border: 1px solid #30303a; border-radius: 10px;
              padding: 8px 16px; font-weight: 600; }
QPushButton:hover { background: #2c2c34; }
QPushButton:pressed { background: #202026; }
QPushButton:disabled { color: #5f5f6a; background: #1b1b20; border-color: #26262d; }
QPushButton#primary { border: none; color: #ffffff;
    background: qlineargradient(x1:0, y1:0, x2:1, y2:0, stop:0 #7c5cff, stop:1 #d6336c); }
QPushButton#primary:hover {
    background: qlineargradient(x1:0, y1:0, x2:1, y2:0, stop:0 #8f73ff, stop:1 #e24a80); }
QPushButton#primary:disabled { background: #2a2a32; color: #6a6a75; }
QPushButton#danger { color: #ff6b81; }
QPushButton#danger:hover { background: #3a1f27; border-color: #5a2a36; }
QPushButton#danger:disabled { color: #5f5f6a; }

QPushButton#nav { background: transparent; border: none; border-radius: 10px;
                  padding: 11px 14px; text-align: left; color: #a1a1aa; font-weight: 500; }
QPushButton#nav:hover { background: #17171c; color: #ffffff; }
QPushButton#nav:checked { color: #ffffff; font-weight: 600;
    background: qlineargradient(x1:0, y1:0, x2:1, y2:0,
                                stop:0 rgba(124, 92, 255, 80), stop:1 rgba(214, 51, 108, 45)); }

QPushButton#step { padding: 0; font-size: 18px; font-weight: 500; border-radius: 10px; }
QLabel#stepval { background: #141418; border: 1px solid #2a2a31; border-radius: 10px;
                 font-weight: 600; }

QPushButton#segL, QPushButton#segR { background: #141418; border: 1px solid #2a2a31;
                 padding: 8px 20px; color: #a1a1aa; }
QPushButton#segL { border-top-right-radius: 0; border-bottom-right-radius: 0; }
QPushButton#segR { border-top-left-radius: 0; border-bottom-left-radius: 0; border-left: none; }
QPushButton#segL:checked, QPushButton#segR:checked { color: #ffffff; border: none;
    background: qlineargradient(x1:0, y1:0, x2:1, y2:0, stop:0 #7c5cff, stop:1 #d6336c); }

QLineEdit, QPlainTextEdit, QListWidget { background: #141418; border: 1px solid #2a2a31;
              border-radius: 10px; padding: 8px 10px; selection-background-color: #5b46c9; }
QLineEdit:focus, QPlainTextEdit:focus { border: 1px solid #7c5cff; }
QLineEdit:disabled { color: #5f5f6a; background: #17171b; }
QListWidget { padding: 6px; outline: 0; }
QListWidget::item { padding: 9px 10px; border-radius: 8px; color: #d0d0da; }
QListWidget::item:hover { background: #1f1f26; }
QListWidget::item:selected { color: #ffffff;
    background: qlineargradient(x1:0, y1:0, x2:1, y2:0,
                                stop:0 rgba(124, 92, 255, 90), stop:1 rgba(214, 51, 108, 50)); }
QListWidget::indicator { width: 18px; height: 18px; border-radius: 6px;
                         border: 1px solid #4a4a55; background: #1b1b20; }
QListWidget::indicator:checked { background: #7c5cff; border: 1px solid #7c5cff; }
QListWidget::indicator:disabled { background: #3a3a44; border: 1px solid #3a3a44; }

QSlider::groove:horizontal { height: 6px; background: #2c2c34; border-radius: 3px; }
QSlider::sub-page:horizontal { border-radius: 3px;
    background: qlineargradient(x1:0, y1:0, x2:1, y2:0, stop:0 #7c5cff, stop:1 #d6336c); }
QSlider::handle:horizontal { background: #ffffff; width: 18px; height: 18px;
                             margin: -6px 0; border-radius: 9px; }

QScrollArea { background: transparent; border: none; }
QScrollBar:vertical { background: transparent; width: 10px; margin: 2px; }
QScrollBar::handle:vertical { background: #34343c; border-radius: 4px; min-height: 30px; }
QScrollBar::handle:vertical:hover { background: #4a4a55; }
QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical { height: 0; }
QScrollBar::add-page:vertical, QScrollBar::sub-page:vertical { background: transparent; }
"""


# ------------------------- dosya yardımcıları -------------------------
def load_json(path, default):
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    except Exception:
        return default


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
    d = load_json(PREFS_PATH, {})
    if not isinstance(d, dict):
        d = {}
    d.update(kw)
    save_json(PREFS_PATH, d)


def python_exe():
    if not getattr(sys, "frozen", False):
        exe = sys.executable
        pw = exe.replace("python.exe", "pythonw.exe")
        return pw if os.path.exists(pw) else exe
    return shutil.which("pythonw") or shutil.which("python") or "python"


def island_pids():
    out = []
    if psutil is None:
        return out
    me = os.getpid()
    for p in psutil.process_iter(["pid", "cmdline"]):
        try:
            cmd = p.info.get("cmdline") or []
            if p.info["pid"] != me and any("island_qt" in c for c in cmd):
                out.append(p.info["pid"])
        except Exception:
            pass
    return out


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
        off, on, t = QColor("#3a3a42"), QColor(ACCENT_A), self._k
        col = QColor(int(off.red() + (on.red() - off.red()) * t),
                     int(off.green() + (on.green() - off.green()) * t),
                     int(off.blue() + (on.blue() - off.blue()) * t))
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
        p.setPen(QPen(QColor(ACCENT_A) if sel else QColor("#2a2a31"), 2 if sel else 1))
        p.setBrush(QColor("#17171c"))
        p.drawRoundedRect(QRectF(1, 1, w - 2, h - 2), 12, 12)
        screen = QRectF(14, 12, w - 28, 44)                      # küçük ekran
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor("#25252d"))
        p.drawRoundedRect(screen, 6, 6)
        iw, ih = 58, 15
        ix = (w - iw) / 2
        g = QLinearGradient(ix, 0, ix + iw, 0)
        g.setColorAt(0, QColor("#6d4aff"))
        g.setColorAt(1, QColor("#d6336c"))
        p.setBrush(QBrush(g))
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
        p.setPen(QColor("#ffffff") if sel else QColor("#9a9aa5"))
        p.drawText(QRectF(0, h - 30, w, 24), Qt.AlignmentFlag.AlignCenter, self.label)


class Ayarlar(QWidget):
    def __init__(self):
        super().__init__()
        self.setObjectName("root")
        self.setAttribute(Qt.WidgetAttribute.WA_StyledBackground, True)
        self.setWindowTitle("Dinamik Ada Ayarları")
        self.resize(960, 660)
        self.setMinimumSize(820, 560)
        self.setStyleSheet(STYLE)
        self.loading = True
        self.prefs = load_json(PREFS_PATH, {})
        if not isinstance(self.prefs, dict):
            self.prefs = {}
        self.notes = load_json(NOTES_PATH, [])
        if not isinstance(self.notes, list):
            self.notes = []
        self._notes_mtime = file_mtime(NOTES_PATH)
        self._notes_dirty = False
        self.bg_file = self.prefs.get("bg_file") or DEFAULT_BG
        self._bg_base = None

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
        self.loading = False

    # ----- iskelet -----
    def build_sidebar(self):
        bar = QFrame()
        bar.setObjectName("sidebar")
        bar.setFixedWidth(224)
        lay = QVBoxLayout(bar)
        lay.setContentsMargins(14, 24, 14, 16)
        lay.setSpacing(4)
        brand = QLabel(f"<span style='color:#a78bfa'>●</span>&nbsp;&nbsp;Dinamik Ada")
        brand.setObjectName("brand")
        sub = QLabel("Ayarlar")
        sub.setObjectName("hint")
        sub.setContentsMargins(24, 0, 0, 0)
        lay.addWidget(brand)
        lay.addWidget(sub)
        lay.addSpacing(18)
        self.nav_group = QButtonGroup(self)
        self.nav_group.setExclusive(True)
        for i, (ic, name) in enumerate(NAV):
            b = QPushButton(f"{ic}     {name}")
            b.setObjectName("nav")
            b.setCheckable(True)
            b.setCursor(Qt.CursorShape.PointingHandCursor)
            self.nav_group.addButton(b, i)
            lay.addWidget(b)
            b.clicked.connect(lambda _=False, k=i: self.stack.setCurrentIndex(k))
        self.nav_group.button(0).setChecked(True)
        lay.addStretch(1)
        self.pill = QLabel("")
        self.pill.setObjectName("pill")
        lay.addWidget(self.pill)
        return bar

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
            "bg_file": self.bg_file,
            "darken": self.sl_dark.value() / 100.0,
            "accent": self.cb_accent.isChecked(),
            "shape": "notch" if self.sh_notch.isChecked() else "capsule",
            "accent_strength": self.sl_acc.value() / 100.0,
            "auto_location": auto,
            "weather_minutes": self.sp_weather.value(),
            "place": None if (auto or not il) else [il, ilce or il],
            "tabs": self.tab_order(),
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
        on = "<span style='color:#34d399'>●</span>&nbsp;&nbsp;Çalışıyor"
        off = "<span style='color:#71717a'>●</span>&nbsp;&nbsp;Çalışmıyor"
        if psutil is None:
            self.lb_island.setText("Durum bilinmiyor (psutil kurulu değil).")
            self.pill.setText("<span style='color:#71717a'>●</span>&nbsp;&nbsp;Durum bilinmiyor")
        else:
            self.lb_island.setText(on if running else off)
            self.pill.setText(on if running else off)
        self.btn_start.setEnabled(not running)
        self.btn_restart.setEnabled(running)
        self.btn_stop.setEnabled(running)

    def start_island(self):
        if not os.path.exists(ISLAND_SCRIPT):
            self.toast("island_qt.py bulunamadı. Bu uygulamayı onunla aynı klasöre koy.", ok=False)
            return
        try:
            subprocess.Popen([python_exe(), ISLAND_SCRIPT], cwd=HERE)
            self.toast("Ada başlatılıyor…")
        except Exception as e:
            self.toast(f"Başlatılamadı: {e}", ok=False)
        QTimer.singleShot(1500, self.refresh_island_state)

    def stop_island(self):
        for pid in island_pids():
            try:
                psutil.Process(pid).terminate()
            except Exception:
                pass
        QTimer.singleShot(800, self.refresh_island_state)

    def restart_island(self):
        self.stop_island()
        QTimer.singleShot(1200, self.start_island)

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
        lay = self.new_page("Görünüm", "Adanın arka planı ve albüm kapağı renkleri.")

        # önizleme kartı
        pcard = Card()
        pbox = QWidget()
        pl = QVBoxLayout(pbox)
        pl.setContentsMargins(20, 18, 20, 18)
        pl.setSpacing(8)
        self.preview = QLabel()
        self.preview.setFixedSize(PREVIEW_W, PREVIEW_H)
        self.preview.setAlignment(Qt.AlignmentFlag.AlignCenter)
        pl.addWidget(self.preview, 0, Qt.AlignmentFlag.AlignHCenter)
        cap = QLabel("Önizleme (karartma canlı yansır)")
        cap.setObjectName("hint")
        cap.setAlignment(Qt.AlignmentFlag.AlignHCenter)
        pl.addWidget(cap)
        pcard.add(pbox)
        lay.addWidget(pcard)

        card = Card()
        self.lb_bg = QLabel("")
        self.lb_bg.setObjectName("hint")
        self.lb_bg.setWordWrap(True)
        b1 = QPushButton("Resim seç…")
        b1.clicked.connect(self.pick_bg)
        b2 = QPushButton("Varsayılan")
        b2.clicked.connect(self.default_bg)
        for b in (b1, b2):
            b.setCursor(Qt.CursorShape.PointingHandCursor)
        self.sh_capsule = ShapeChoice("capsule", "Kapsül")
        self.sh_notch = ShapeChoice("notch", "Çentik")
        shape_grp = QButtonGroup(self)
        shape_grp.setExclusive(True)
        shape_grp.addButton(self.sh_capsule)
        shape_grp.addButton(self.sh_notch)
        self._shape_group = shape_grp
        (self.sh_notch if self.prefs.get("shape") == "notch" else self.sh_capsule).setChecked(True)
        self.sh_notch.toggled.connect(self.changed)
        card.add(make_row("Ada şekli", "Kapsül ekranın üstünde yüzer, çentik üst kenara yapışır.",
                          hbox(self.sh_capsule, self.sh_notch, spacing=10)))
        card.add(make_row("Arka plan resmi", self.lb_bg, hbox(b1, b2)))

        self.sl_dark = QSlider(Qt.Orientation.Horizontal)
        self.sl_dark.setRange(0, 90)
        self.sl_dark.setValue(int(round(float(self.prefs.get("darken", 0.35)) * 100)))
        self.lb_dark = QLabel(f"%{self.sl_dark.value()}")
        self.lb_dark.setObjectName("value")
        self.sl_dark.valueChanged.connect(lambda v: self.lb_dark.setText(f"%{v}"))
        self.sl_dark.valueChanged.connect(self.render_preview)
        self.sl_dark.valueChanged.connect(self.changed)
        card.add(make_row("Resmin karartılması", "Yazıların okunması için resmin üstüne siyah katman.",
                          self.slider_box(self.sl_dark, self.lb_dark)))

        self.cb_accent = Toggle(bool(self.prefs.get("accent", True)))
        self.cb_accent.toggled.connect(self.changed)
        card.add(make_row("Albüm rengini yansıt", "Çalan şarkının kapak rengi adanın arka planına karışır.",
                          self.cb_accent))

        self.sl_acc = QSlider(Qt.Orientation.Horizontal)
        self.sl_acc.setRange(10, 100)
        self.sl_acc.setValue(int(round(float(self.prefs.get("accent_strength", 0.85)) * 100)))
        self.lb_acc = QLabel(f"%{self.sl_acc.value()}")
        self.lb_acc.setObjectName("value")
        self.sl_acc.valueChanged.connect(lambda v: self.lb_acc.setText(f"%{v}"))
        self.sl_acc.valueChanged.connect(self.changed)
        card.add(make_row("Renk yoğunluğu", "Albüm renginin ne kadar belirgin olacağı.",
                          self.slider_box(self.sl_acc, self.lb_acc)))
        lay.addWidget(card)
        lay.addStretch(1)
        self.show_bg_preview()

    def slider_box(self, slider, label):
        slider.setFixedWidth(220)
        label.setFixedWidth(46)
        label.setAlignment(Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter)
        return hbox(slider, label, spacing=12)

    def bg_path(self):
        return self.bg_file if os.path.isabs(self.bg_file) else os.path.join(HERE, self.bg_file)

    def show_bg_preview(self):
        path = self.bg_path()
        pm = QPixmap(path) if os.path.exists(path) else QPixmap()
        if pm.isNull():
            self._bg_base = None
            self.lb_bg.setText(f"{path}\n(bulunamadı: ada düz siyah görünür)")
        else:
            pm = pm.scaled(PREVIEW_W, PREVIEW_H, Qt.AspectRatioMode.KeepAspectRatioByExpanding,
                           Qt.TransformationMode.SmoothTransformation)
            x, y = (pm.width() - PREVIEW_W) // 2, (pm.height() - PREVIEW_H) // 2
            self._bg_base = pm.copy(x, y, PREVIEW_W, PREVIEW_H)
            self.lb_bg.setText(path)
        self.render_preview()

    def render_preview(self, *args):
        out = QPixmap(PREVIEW_W, PREVIEW_H)
        out.fill(Qt.GlobalColor.transparent)
        p = QPainter(out)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        path = QPainterPath()
        path.addRoundedRect(QRectF(0, 0, PREVIEW_W, PREVIEW_H), 30, 30)
        p.setClipPath(path)
        if self._bg_base is not None:
            p.drawPixmap(0, 0, self._bg_base)
        else:
            p.fillRect(out.rect(), QColor(0, 0, 0))
        p.fillRect(out.rect(), QColor(0, 0, 0, int(255 * self.sl_dark.value() / 100.0)))
        p.end()
        self.preview.setPixmap(out)

    def pick_bg(self):
        path, _ = QFileDialog.getOpenFileName(self, "Arka plan resmi", HERE,
                                              "Resimler (*.jpg *.jpeg *.png *.webp *.bmp)")
        if path:
            inside = os.path.dirname(os.path.abspath(path)) == os.path.abspath(HERE)
            self.bg_file = os.path.basename(path) if inside else path
            self.show_bg_preview()
            self.changed()

    def default_bg(self):
        self.bg_file = DEFAULT_BG
        self.show_bg_preview()
        self.changed()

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

    def closeEvent(self, e):
        if self.notes_timer.isActive():
            self.flush_notes()
        if self.save_timer.isActive():
            self.flush_prefs()
        super().closeEvent(e)


if __name__ == "__main__":
    app = QApplication(sys.argv)
    app.setFont(QFont("Segoe UI", 10))
    win = Ayarlar()
    win.show()
    enable_dark_titlebar(win)
    sys.exit(app.exec())