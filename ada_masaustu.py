# Dinamik Ada v1.1
"""Masaüstü saati ve bileşenleri: büyük saat, tarih, hava durumu ve isteğe bağlı sistem kartı.
Duvar kâğıdının hemen üstünde, pencerelerin arkasında durur; Win+D ile de görünür kalır."""
import ctypes
import os
import subprocess
import sys
import time
from datetime import datetime

from PyQt6.QtCore import QPointF, QRectF, Qt, QTimer
from PyQt6.QtGui import QColor, QFont, QFontMetricsF, QImage, QPainter, QPainterPath, QPen
from PyQt6.QtWidgets import QApplication, QMenu, QWidget

import ada_tema as T

PREFS_PATH = os.path.join(T.app_dir(), "ada_ayar.json")
GUN = ("Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar")
AY = ("Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
      "Kasım", "Aralık")


def _font(px, weight=QFont.Weight.Normal, display=False):
    fam = T.ui_family()
    if display and "Variable" in fam:
        fam = fam.replace("Text", "Display") if "Text" in fam else fam + " Display"
    f = QFont(fam)
    f.setPixelSize(max(6, int(round(px))))
    f.setWeight(weight)
    return f


class DesktopClock(QWidget):
    def __init__(self, island=None):
        super().__init__(None, Qt.WindowType.FramelessWindowHint | Qt.WindowType.Tool
                         | Qt.WindowType.WindowStaysOnBottomHint | Qt.WindowType.WindowDoesNotAcceptFocus)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating)
        self.setWindowTitle("DinamikAda.Masaustu")
        self.island = island
        self.prefs = {}
        self._mtime = None
        self._sig = None
        self._drag = None
        self._owned = False
        self.timer = QTimer(self)
        self.timer.timeout.connect(self.tick)
        self.timer.start(1000)
        self.tick()

    # --- ayarlar ---
    def pref(self, key, default):
        return self.prefs.get(key, default)

    def load_prefs(self):
        try:
            m = os.path.getmtime(PREFS_PATH)
        except OSError:
            m = 0
        if m == self._mtime:
            return False
        self._mtime = m
        d = T.load_json(PREFS_PATH, {})
        self.prefs = d if isinstance(d, dict) else {}
        return True

    @property
    def scale(self):
        try:
            return max(0.6, min(1.6, float(self.pref("desk_scale", 1.0))))
        except (TypeError, ValueError):
            return 1.0

    # --- veri ---
    def weather(self):
        try:
            return self.island.weather.data if self.island and self.pref("desk_weather", True) else None
        except Exception:
            return None

    def system(self):
        if not (self.island and self.pref("desk_system", False)):
            return None
        try:
            return self.island.sysw.data
        except Exception:
            return None

    # --- yerleşim ---
    def layout_size(self):
        s = self.scale
        w = 400 * s
        h = 30 * s + 112 * s
        if self.weather():
            h += 34 * s
        if self.system() is not None:
            h += 92 * s
        return int(w + 40), int(h + 40)

    def place(self):
        w, h = self.layout_size()
        self.setFixedSize(w, h)
        g = QApplication.primaryScreen().availableGeometry()
        pos = self.pref("desk_pos", None)
        if isinstance(pos, list) and len(pos) == 2:
            x = g.x() + int(float(pos[0]) * g.width())
            y = g.y() + int(float(pos[1]) * g.height())
        else:
            x = g.x() + int(g.width() * 0.05)
            y = g.y() + int(g.height() * 0.16)
        x = max(g.x(), min(x, g.right() - w))
        y = max(g.y(), min(y, g.bottom() - h))
        self.move(x, y)

    def own_to_desktop(self):
        """Masaüstü penceresine bağla: Win+D (masaüstünü göster) saati gizlemesin."""
        if self._owned or not T.IS_WIN:
            return
        try:
            u = ctypes.windll.user32
            progman = u.FindWindowW("Progman", None)
            if progman:
                u.SetWindowLongPtrW(ctypes.c_void_p(int(self.winId())), -8, ctypes.c_void_p(progman))
                self._owned = True
        except Exception as e:
            print("Masaüstü saati bağlanamadı:", e)

    def tick(self):
        changed = self.load_prefs()
        on = bool(self.pref("desk_on", True))
        sysw = getattr(self.island, "sysw", None)
        if sysw is not None:
            sysw.desk = on and bool(self.pref("desk_system", False))
        if not on:
            if self.isVisible():
                self.hide()
            return
        if changed or not self.isVisible():
            self.place()
        if not self.isVisible():
            self.show()
            self.own_to_desktop()
        wd = self.weather()
        sd = self.system()
        sig = (datetime.now().strftime("%H:%M %d"), changed,
               (wd or {}).get("temp"), (wd or {}).get("desc"),
               None if sd is None else (round(sd.get("cpu", 0)), round(sd.get("ram", 0)), sd.get("battery")))
        if sig != self._sig:
            if self._sig is not None and (bool(self._sig[2] is None) != bool(wd is None)):
                self.place()                         # hava durumu geldi/gitti: boyut değişti
            self._sig = sig
            self.update()

    # --- çizim ---
    def shadow_text(self, p, x, y, text, font, color, align=Qt.AlignmentFlag.AlignLeft):
        fm = QFontMetricsF(font)
        tw = fm.horizontalAdvance(text)
        if align == Qt.AlignmentFlag.AlignHCenter:
            x -= tw / 2
        path = QPainterPath()
        path.addText(QPointF(x, y), font, text)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(color))
        p.drawPath(path)
        return tw

    def shadow_image(self):
        """Her duvar kâğıdında okunsun diye içeriğin arkasına yumuşak, bulanık gölge.
        İçeriğin siyah silüeti küçültülüp büyütülerek bulanıklaştırılır (dakikada bir yenilenir)."""
        dpr = self.devicePixelRatioF()
        key = (self._sig, self.width(), self.height(), dpr)
        if getattr(self, "_shadow_key", None) == key:
            return self._shadow
        img = QImage(int(self.width() * dpr), int(self.height() * dpr), QImage.Format.Format_ARGB32_Premultiplied)
        img.setDevicePixelRatio(dpr)
        img.fill(Qt.GlobalColor.transparent)
        q = QPainter(img)
        q.setRenderHint(QPainter.RenderHint.Antialiasing)
        self.draw_content(q)
        q.setCompositionMode(QPainter.CompositionMode.CompositionMode_SourceIn)
        q.fillRect(QRectF(0, 0, self.width(), self.height()), QColor(0, 0, 0))
        q.end()
        f = 6
        small = img.scaled(max(1, img.width() // f), max(1, img.height() // f),
                           Qt.AspectRatioMode.IgnoreAspectRatio, Qt.TransformationMode.SmoothTransformation)
        blur = small.scaled(img.width(), img.height(), Qt.AspectRatioMode.IgnoreAspectRatio,
                            Qt.TransformationMode.SmoothTransformation)
        blur.setDevicePixelRatio(dpr)
        self._shadow, self._shadow_key = blur, key
        return blur

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        p.setRenderHint(QPainter.RenderHint.TextAntialiasing)
        p.setOpacity(0.5)
        p.drawImage(QPointF(0, 2), self.shadow_image())
        p.setOpacity(1.0)
        self.draw_content(p)

    def draw_content(self, p):
        s = self.scale
        now = datetime.now()
        x = 20
        y = 20 + 24 * s
        date = f"{GUN[now.weekday()]}, {now.day} {AY[now.month - 1]}"
        self.shadow_text(p, x + 4 * s, y, date, _font(22 * s, QFont.Weight.DemiBold), QColor(255, 255, 255, 235))
        y += 104 * s
        self.shadow_text(p, x, y, now.strftime("%H:%M"), _font(112 * s, QFont.Weight.Light, display=True),
                         QColor(255, 255, 255, 245))
        wd = self.weather()
        if wd:
            y += 36 * s
            isz = 22 * s
            import island_qt as ISL
            ISL.draw_wx(p, wd["kind"], x + 4 * s + isz / 2, y - 7 * s, isz, now.hour >= 18 or now.hour < 7)
            parts = [f"{ISL.fmt_temp(wd['temp'])}°", wd.get("desc") or ""]
            if wd.get("place"):
                parts.append(wd["place"])
            self.shadow_text(p, x + 4 * s + isz + 10 * s, y, "  ·  ".join(t for t in parts if t),
                             _font(18 * s, QFont.Weight.Medium), QColor(255, 255, 255, 225))
        sd = self.system()
        if sd is not None:
            y += 22 * s
            self.draw_system(p, QRectF(x + 2 * s, y, 380 * s, 76 * s), sd, s)

    def draw_system(self, p, r, d, s):
        path = QPainterPath()
        path.addRoundedRect(r, 16 * s, 16 * s)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(14, 20, 30, 150))
        p.drawPath(path)
        p.setPen(QPen(QColor(255, 255, 255, 34), 1))
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.drawPath(path)
        items = [("İşlemci", d.get("cpu", 0)), ("Bellek", d.get("ram", 0))]
        bat = d.get("battery")
        items.append(("Pil", bat) if bat is not None else ("Disk", d.get("disk", 0)))
        cw = (r.width() - 32 * s - 2 * 20 * s) / 3
        lab = _font(12.5 * s)
        val = _font(15 * s, QFont.Weight.DemiBold)
        for i, (name, pct) in enumerate(items):
            cx = r.x() + 16 * s + i * (cw + 20 * s)
            p.setFont(lab)
            p.setPen(QColor(255, 255, 255, 165))
            p.drawText(QPointF(cx, r.y() + 27 * s), name)
            p.setFont(val)
            p.setPen(QColor("#ffffff"))
            t = f"%{int(round(pct or 0))}"
            p.drawText(QPointF(cx + cw - QFontMetricsF(val).horizontalAdvance(t), r.y() + 27 * s), t)
            bar = QRectF(cx, r.y() + 44 * s, cw, 5 * s)
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(255, 255, 255, 40))
            p.drawRoundedRect(bar, 2.5 * s, 2.5 * s)
            fw = bar.width() * max(0.0, min(1.0, (pct or 0) / 100))
            if fw > 0:
                low_bat = name == "Pil" and (pct or 0) <= 15
                hot = name != "Pil" and (pct or 0) > 90
                p.setBrush(T.BAD if (low_bat or hot) else T.ICE)
                p.drawRoundedRect(QRectF(bar.x(), bar.y(), fw, bar.height()), 2.5 * s, 2.5 * s)

    # --- fare: sürükle, sağ tık menüsü ---
    def mousePressEvent(self, e):
        if e.button() == Qt.MouseButton.LeftButton:
            self._drag = e.globalPosition().toPoint() - self.pos()

    def mouseMoveEvent(self, e):
        if self._drag is not None:
            self.move(e.globalPosition().toPoint() - self._drag)

    def mouseReleaseEvent(self, e):
        if self._drag is None:
            return
        self._drag = None
        g = QApplication.primaryScreen().availableGeometry()
        fx = round((self.x() - g.x()) / max(1, g.width()), 4)
        fy = round((self.y() - g.y()) / max(1, g.height()), 4)
        T.update_json(PREFS_PATH, desk_pos=[fx, fy])

    def contextMenuEvent(self, e):
        m = QMenu(self)
        m.setStyleSheet("QMenu{background:#1b212b;color:#fff;border:1px solid rgba(255,255,255,30);padding:4px;}"
                        "QMenu::item{padding:6px 18px;border-radius:4px;}"
                        "QMenu::item:selected{background:rgba(143,211,255,50);}")
        a_set = m.addAction("Masaüstü ayarları")
        a_reset = m.addAction("Konumu sıfırla")
        a_hide = m.addAction("Saati gizle")
        act = m.exec(e.globalPos())
        if act == a_set:
            try:
                if T.FROZEN:
                    subprocess.Popen([sys.executable, "--ayarlar", "--sayfa", "Masaüstü"], creationflags=0x08000000)
                else:
                    subprocess.Popen([sys.executable.replace("python.exe", "pythonw.exe"),
                                      os.path.join(T.app_dir(), "ada_ayarlari.py"), "--sayfa", "Masaüstü"],
                                     creationflags=0x08000000)
            except Exception as ex:
                print("Ayarlar açılamadı:", ex)
        elif act == a_reset:
            T.update_json(PREFS_PATH, desk_pos=None)
        elif act == a_hide:
            T.update_json(PREFS_PATH, desk_on=False)
