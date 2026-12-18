"""Dinamik Ada ortak teması: buzlu cam renkleri, çizilmiş ikonlar ve Windows bulanıklık yardımcıları.

Ada (island_qt.py), ayarlar (ada_ayarlari.py) ve görev çubuğu (gorev_cubugu.py) aynı görsel dili
buradan alır. Tek başına çalıştırılmaz.
"""
import ctypes
import sys
from ctypes import wintypes

from PyQt6.QtCore import QPointF, QRectF, Qt
from PyQt6.QtGui import QColor, QFont, QFontDatabase, QIcon, QPainter, QPainterPath, QPen, QPixmap

# ------------------------- renkler -------------------------
INK = QColor(255, 255, 255)                 # ana yazı
INK_2 = QColor(255, 255, 255, 158)          # ikincil yazı (~%62)
INK_3 = QColor(255, 255, 255, 105)          # soluk yazı, pasif ikon
ICE = QColor("#8fd3ff")                     # buz mavisi vurgu (seçili, ilerleme, sanatçı adı)
ICE_DEEP = QColor("#3fa9f5")                # dolu vurgu zemini (rozet, açık anahtar)
TINT = QColor(14, 20, 30)                   # camın koyu tonu (saydamlığı ayardan gelir)
EDGE_HI = QColor(255, 255, 255, 70)         # camın üst kenar parıltısı
EDGE_LO = QColor(255, 255, 255, 22)
OK = QColor("#6fe3a8")
WARN = QColor("#ffc46b")
BAD = QColor("#ff7a7a")

ACCENT_HEX = "#8fd3ff"
ACCENT_DEEP_HEX = "#3fa9f5"


def ui_family():
    """Windows 11'de Segoe UI Variable, yoksa Segoe UI."""
    try:
        fams = set(QFontDatabase.families())
    except Exception:
        fams = set()
    for f in ("Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI"):
        if f in fams:
            return f
    return "Segoe UI"


def display_family():
    try:
        fams = set(QFontDatabase.families())
    except Exception:
        fams = set()
    for f in ("Segoe UI Variable Display", "Segoe UI Variable", "Segoe UI"):
        if f in fams:
            return f
    return "Segoe UI"


def font(size, weight=QFont.Weight.Normal, display=False):
    f = QFont(display_family() if display else ui_family())
    f.setPointSizeF(size)
    f.setWeight(weight)
    f.setHintingPreference(QFont.HintingPreference.PreferNoHinting)
    return f


def lighten_for_text(c, min_light=0.72):
    """Albüm renginden yazıda okunacak açık bir ton türetir (koyu camın üstünde)."""
    h, s, l, a = c.getHslF()
    if h < 0 or s < 0.28:                    # grimsi kapak: buz mavisi daha iyi okunur
        return QColor(ICE)
    return QColor.fromHslF(h, min(s, 0.85), max(l, min_light), 1.0)


# ------------------------- ikonlar -------------------------
ICON_NAMES = ("main", "music", "sys", "apps", "pomo", "clip", "vol", "gear", "weather", "notes",
              "look", "tabs", "taskbar", "power", "plus", "search", "close")


def draw_icon(p, name, cx, cy, s=16.0, color=INK, width=1.6):
    """Tek çizgi kalınlığında, yuvarlak uçlu ikonlar. s: ikonun kaba boyu (piksel)."""
    k = s / 16.0
    pen = QPen(QColor(color), width)
    pen.setCapStyle(Qt.PenCapStyle.RoundCap)
    pen.setJoinStyle(Qt.PenJoinStyle.RoundJoin)
    p.save()
    p.setPen(pen)
    p.setBrush(Qt.BrushStyle.NoBrush)
    p.translate(cx, cy)
    p.scale(k, k)
    pen.setWidthF(width / k)
    p.setPen(pen)

    def P(*pts):
        path = QPainterPath()
        path.moveTo(*pts[0])
        for q in pts[1:]:
            path.lineTo(*q)
        return path

    if name == "main":                           # ev
        p.drawPath(P((-7, 0.5), (0, -6.5), (7, 0.5)))
        p.drawPath(P((-5, -1.5), (-5, 6.5), (5, 6.5), (5, -1.5)))
    elif name == "music":                        # nota
        p.drawPath(P((-2, 4.5), (-2, -6), (6, -7.5), (6, 3)))
        p.drawEllipse(QPointF(-4.3, 4.8), 2.4, 2.0)
        p.drawEllipse(QPointF(3.7, 3.3), 2.4, 2.0)
    elif name == "sys":                          # nabız
        p.drawPath(P((-8, 1), (-4, 1), (-2, -5), (1, 6), (3, -1), (8, -1)))
    elif name == "apps":                         # 2x2
        for dx in (-6.5, 1.5):
            for dy in (-6.5, 1.5):
                p.drawRoundedRect(QRectF(dx, dy, 5, 5), 1.4, 1.4)
    elif name == "pomo":                         # kronometre
        p.drawEllipse(QPointF(0, 1.5), 6.5, 6.5)
        p.drawLine(QPointF(0, 1.5), QPointF(0, -2.5))
        p.drawLine(QPointF(0, 1.5), QPointF(2.8, 3.3))
        p.drawLine(QPointF(-2.5, -7.5), QPointF(2.5, -7.5))
    elif name == "clip":                         # pano
        p.drawRoundedRect(QRectF(-6, -5.5, 12, 13), 2.5, 2.5)
        p.drawRoundedRect(QRectF(-3, -7.5, 6, 4), 1.5, 1.5)
        p.drawLine(QPointF(-3, 0.5), QPointF(3, 0.5))
        p.drawLine(QPointF(-3, 4), QPointF(1, 4))
    elif name == "vol":                          # hoparlör
        sp = P((-7, -2.5), (-4, -2.5), (0, -6), (0, 6), (-4, 2.5), (-7, 2.5))
        sp.closeSubpath()
        p.drawPath(sp)
        p.drawArc(QRectF(-2, -3.5, 7, 7), -55 * 16, 110 * 16)
        p.drawArc(QRectF(-2, -7, 14, 14), -55 * 16, 110 * 16)
    elif name == "gear":                         # dişli
        p.drawEllipse(QPointF(0, 0), 2.6, 2.6)
        path = QPainterPath()
        import math
        n = 8
        for i in range(n * 2):
            a = math.pi * i / n
            r = 7.2 if i % 2 == 0 else 5.4
            a1, a2 = a - math.pi / n * 0.45, a + math.pi / n * 0.45
            for j, aa in enumerate((a1, a2)):
                pt = (math.cos(aa) * r, math.sin(aa) * r)
                if i == 0 and j == 0:
                    path.moveTo(*pt)
                else:
                    path.lineTo(*pt)
        path.closeSubpath()
        p.drawPath(path)
    elif name == "weather":                      # güneş + bulut
        p.drawArc(QRectF(-6, -7, 8, 8), 20 * 16, 200 * 16)
        path = QPainterPath()
        path.moveTo(-6, 6.5)
        path.lineTo(5, 6.5)
        path.arcTo(QRectF(2, 0.5, 6, 6), 270, 180)
        path.arcTo(QRectF(-3, -3, 8, 8), 20, 150)
        path.arcTo(QRectF(-8.5, 1.5, 5, 5), 90, 180)
        p.drawPath(path)
    elif name == "notes":                        # kalemli kağıt
        p.drawPath(P((3, -7), (-6, -7), (-6, 7), (6, 7), (6, -2)))
        p.drawPath(P((7.5, -6.5), (1, 0), (0, 2.5), (2.5, 1.5), (9, -5)))
        p.drawLine(QPointF(-3, 1), QPointF(-1.5, 1))
        p.drawLine(QPointF(-3, 4), QPointF(3, 4))
    elif name == "look":                         # fırça/damla
        path = QPainterPath()
        path.moveTo(0, -7.5)
        path.cubicTo(4, -2.5, 6.5, 0.5, 6.5, 2.5)
        path.arcTo(QRectF(-6.5, -4, 13, 13), 0, -180)
        path.cubicTo(-6.5, 0.5, -4, -2.5, 0, -7.5)
        p.drawPath(path)
        p.drawArc(QRectF(-3.5, 0, 7, 7), 200 * 16, 70 * 16)
    elif name == "tabs":                         # sekme satırları
        for y in (-5, 0, 5):
            p.drawLine(QPointF(-3, y), QPointF(7, y))
            p.drawPoint(QPointF(-6.5, y))
    elif name == "taskbar":                      # alt çubuk
        p.drawRoundedRect(QRectF(-7.5, -6.5, 15, 13), 2.5, 2.5)
        p.drawLine(QPointF(-7.5, 2.5), QPointF(7.5, 2.5))
        p.drawLine(QPointF(-3, 5), QPointF(-1, 5))
        p.drawLine(QPointF(1, 5), QPointF(3, 5))
    elif name == "power":
        p.drawArc(QRectF(-6.5, -5, 13, 13), 120 * 16, -240 * 16)
        p.drawLine(QPointF(0, -7.5), QPointF(0, -0.5))
    elif name == "plus":
        p.drawLine(QPointF(-6, 0), QPointF(6, 0))
        p.drawLine(QPointF(0, -6), QPointF(0, 6))
    elif name == "search":
        p.drawEllipse(QPointF(-1.5, -1.5), 5, 5)
        p.drawLine(QPointF(2.2, 2.2), QPointF(6.5, 6.5))
    elif name == "close":
        p.drawLine(QPointF(-5, -5), QPointF(5, 5))
        p.drawLine(QPointF(5, -5), QPointF(-5, 5))
    p.restore()


def icon_pixmap(name, size=20, color=INK, width=1.6, dpr=2.0):
    pm = QPixmap(int(size * dpr), int(size * dpr))
    pm.setDevicePixelRatio(dpr)
    pm.fill(Qt.GlobalColor.transparent)
    p = QPainter(pm)
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    draw_icon(p, name, size / 2, size / 2, size * 0.8, color, width)
    p.end()
    return pm


def make_icon(name, size=20, normal=INK_2, active=INK):
    ic = QIcon()
    ic.addPixmap(icon_pixmap(name, size, normal), QIcon.Mode.Normal, QIcon.State.Off)
    ic.addPixmap(icon_pixmap(name, size, active), QIcon.Mode.Normal, QIcon.State.On)
    ic.addPixmap(icon_pixmap(name, size, active), QIcon.Mode.Active, QIcon.State.Off)
    return ic


# ------------------------- cam yüzey çizimi -------------------------
def paint_glass(p, path, rect, tint_alpha, blurred=True):
    """Camın kendisi: koyu ton + üstten solan parıltı. Kenar çizgisi ayrı (paint_glass_edge)."""
    a = tint_alpha
    c = QColor(TINT)
    c.setAlphaF(max(0.02, min(1.0, a)))
    p.fillPath(path, c)
    from PyQt6.QtGui import QLinearGradient, QBrush
    g = QLinearGradient(0, rect.top(), 0, rect.bottom())
    g.setColorAt(0.0, QColor(255, 255, 255, 30))
    g.setColorAt(0.45, QColor(255, 255, 255, 6))
    g.setColorAt(1.0, QColor(255, 255, 255, 0))
    p.fillPath(path, QBrush(g))


def paint_glass_edge(p, path, rect):
    from PyQt6.QtGui import QLinearGradient, QBrush
    g = QLinearGradient(0, rect.top(), 0, rect.bottom())
    g.setColorAt(0.0, EDGE_HI)
    g.setColorAt(0.5, EDGE_LO)
    g.setColorAt(1.0, QColor(255, 255, 255, 40))
    p.setPen(QPen(QBrush(g), 1.0))
    p.setBrush(Qt.BrushStyle.NoBrush)
    p.drawPath(path)


# ------------------------- Windows: gerçek bulanıklık -------------------------
IS_WIN = sys.platform == "win32"


class _ACCENTPOLICY(ctypes.Structure):
    _fields_ = [("AccentState", ctypes.c_int), ("AccentFlags", ctypes.c_int),
                ("GradientColor", ctypes.c_uint), ("AnimationId", ctypes.c_int)]


class _WINCOMPATTRDATA(ctypes.Structure):
    _fields_ = [("Attribute", ctypes.c_int), ("Data", ctypes.POINTER(_ACCENTPOLICY)),
                ("SizeOfData", ctypes.c_size_t)]


def win_build():
    if not IS_WIN:
        return 0
    try:
        return sys.getwindowsversion().build
    except Exception:
        return 0


def set_blur_behind(hwnd, on=True, acrylic=True, tint=0x01000000):
    """Pencerenin arkasındaki masaüstünü bulanıklaştırır (çerçevesiz, saydam pencerelerde).
    tint: AABBGGRR. Başarılıysa True. Desteklenmezse False (çağıran koyu düz cama döner)."""
    if not IS_WIN:
        return False
    try:
        pol = _ACCENTPOLICY()
        if on:
            pol.AccentState = 4 if acrylic else 3          # ACRYLICBLURBEHIND / BLURBEHIND
            pol.AccentFlags = 2
            pol.GradientColor = tint
        else:
            pol.AccentState = 0
        data = _WINCOMPATTRDATA()
        data.Attribute = 19                                # WCA_ACCENT_POLICY
        data.SizeOfData = ctypes.sizeof(pol)
        data.Data = ctypes.pointer(pol)
        fn = ctypes.windll.user32.SetWindowCompositionAttribute
        return bool(fn(wintypes.HWND(hwnd), ctypes.byref(data)))
    except Exception:
        return False


def set_round_region(hwnd, x, y, w, h, radius, notch=False, dpr=1.0):
    """Bulanıklığın yalnızca adanın şeklinde görünmesi için pencere bölgesini ayarlar."""
    if not IS_WIN:
        return
    try:
        g = ctypes.windll.gdi32
        u = ctypes.windll.user32
        L, T = int(round(x * dpr)), int(round(y * dpr))
        R, B = int(round((x + w) * dpr)) + 1, int(round((y + h) * dpr)) + 1
        d = max(2, int(round(2 * radius * dpr)))
        rgn = g.CreateRoundRectRgn(L, T, R, B, d, d)
        if notch:                                          # üst köşeler düz
            top = g.CreateRectRgn(L, T, R, T + max(1, (B - T) // 2))
            g.CombineRgn(rgn, rgn, top, 2)                 # RGN_OR
            g.DeleteObject(top)
        if not u.SetWindowRgn(wintypes.HWND(hwnd), rgn, True):
            g.DeleteObject(rgn)
    except Exception:
        pass


def clear_region(hwnd):
    if IS_WIN:
        try:
            ctypes.windll.user32.SetWindowRgn(wintypes.HWND(hwnd), None, True)
        except Exception:
            pass


def enable_window_backdrop(win):
    """Ayarlar penceresi gibi çerçeveli pencerelere Windows 11 akrilik zemin + koyu başlık.
    Başarılıysa True döner; o zaman pencere arka planı saydam bırakılmalı."""
    if not IS_WIN:
        return False
    try:
        hwnd = int(win.winId())
        dwm = ctypes.windll.dwmapi
        one = ctypes.c_int(1)
        for attr in (20, 19):                              # koyu başlık çubuğu
            if dwm.DwmSetWindowAttribute(hwnd, attr, ctypes.byref(one), ctypes.sizeof(one)) == 0:
                break
        if win_build() >= 22621:
            class MARGINS(ctypes.Structure):
                _fields_ = [("l", ctypes.c_int), ("r", ctypes.c_int),
                            ("t", ctypes.c_int), ("b", ctypes.c_int)]
            m = MARGINS(-1, -1, -1, -1)
            dwm.DwmExtendFrameIntoClientArea(hwnd, ctypes.byref(m))
            kind = ctypes.c_int(3)                         # DWMSBT_TRANSIENTWINDOW (akrilik)
            return dwm.DwmSetWindowAttribute(hwnd, 38, ctypes.byref(kind),
                                             ctypes.sizeof(kind)) == 0
    except Exception:
        pass
    return False


# ------------------------- uygulama klasörü ve başlatma -------------------------
import os as _os
import subprocess as _sp

FROZEN = bool(getattr(sys, "frozen", False))
MAIN_EXE = "DinamikAda.exe"


def app_dir():
    """Ayar ve not dosyalarının durduğu klasör: exe'nin yanı ya da betiklerin klasörü."""
    if FROZEN:
        return _os.path.dirname(sys.executable)
    return _os.path.dirname(_os.path.abspath(__file__))


def _pythonw():
    exe = sys.executable
    pw = exe[:-10] + "pythonw.exe" if exe.lower().endswith("python.exe") else exe
    return pw if _os.path.exists(pw) else exe


def command_for(mode):
    """mode: 'main' (ada + görev çubuğu) ya da 'settings'. Konsol penceresi açmayan komut."""
    here = app_dir()
    if FROZEN:
        exe = sys.executable
        return [exe] if mode == "main" else [exe, "--ayarlar"]
    script = "dinamik_ada.py" if mode == "main" else "ada_ayarlari.py"
    return [_pythonw(), _os.path.join(here, script)]


def launch(mode):
    try:
        _sp.Popen(command_for(mode), cwd=app_dir())
        return True
    except Exception as e:
        print("Başlatılamadı:", mode, e)
        return False
