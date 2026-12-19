# Dinamik Ada v1.1
"""İlk açılış karşılama ekranı: başlangıç, görev çubuğu ve ada şekli seçimi.
Yalnızca bir kez gösterilir (ada_ayar.json -> welcome_done)."""
import os

from PyQt6.QtCore import QPointF, QRectF, Qt, pyqtSignal
from PyQt6.QtGui import QColor, QFont, QPainter, QPainterPath, QPen
from PyQt6.QtWidgets import (QAbstractButton, QApplication, QButtonGroup, QHBoxLayout, QLabel,
                             QPushButton, QVBoxLayout, QWidget)

import ada_tema as T

PREFS_PATH = os.path.join(T.app_dir(), "ada_ayar.json")

STYLE = """
QWidget { color: #ffffff; font-size: 13px; background: transparent; }
QLabel#h1 { font-size: 22px; font-weight: 600; }
QLabel#lead { color: rgba(255, 255, 255, 170); font-size: 13px; }
QLabel#rowtitle { font-size: 13.5px; font-weight: 600; }
QLabel#hint { color: rgba(255, 255, 255, 150); font-size: 12px; }
QLabel#section { color: rgba(255, 255, 255, 140); font-size: 11.5px; font-weight: 600; }
QLabel#tip { color: rgba(255, 255, 255, 200); font-size: 12.5px; }
QPushButton { background: rgba(255, 255, 255, 22); border: 1px solid rgba(255, 255, 255, 26);
              border-radius: 9px; padding: 8px 18px; font-weight: 600; }
QPushButton:hover { background: rgba(255, 255, 255, 34); }
QPushButton#primary { border: none; color: #0b1a26; background: #8fd3ff; padding: 9px 26px; }
QPushButton#primary:hover { background: #a9ddff; }
QPushButton#segL, QPushButton#segR { background: rgba(0, 0, 0, 40); border: 1px solid rgba(255, 255, 255, 22);
                 padding: 6px 16px; color: rgba(255, 255, 255, 170); }
QPushButton#segL { border-top-right-radius: 0; border-bottom-right-radius: 0; }
QPushButton#segR { border-top-left-radius: 0; border-bottom-left-radius: 0; border-left: none; }
QPushButton#segL:checked, QPushButton#segR:checked { color: #0b1a26; border-color: #8fd3ff; background: #8fd3ff; }
"""


class Switch(QAbstractButton):
    """Ayarlar uygulamasındakiyle aynı görünümde açma/kapama anahtarı."""

    def __init__(self, on=True):
        super().__init__()
        self.setCheckable(True)
        self.setChecked(on)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setFixedSize(44, 24)

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        on = self.isChecked()
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor("#3fa9f5") if on else QColor(255, 255, 255, 46))
        p.drawRoundedRect(QRectF(0, 0, 44, 24), 12, 12)
        p.setBrush(QColor("#ffffff"))
        p.drawEllipse(QPointF(32 if on else 12, 12), 8, 8)


class IslandPreview(QWidget):
    """Seçilen ada şeklinin küçük, canlı önizlemesi."""

    def __init__(self):
        super().__init__()
        self.shape = "capsule"
        self.setFixedHeight(64)

    def set_shape(self, shape):
        self.shape = shape
        self.update()

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        w, h = 168, 38
        x = (self.width() - w) / 2
        y = 6 if self.shape == "capsule" else 0
        path = QPainterPath()
        if self.shape == "notch":                 # üst köşeler düz, alt köşeler yuvarlak
            r = 16
            path.moveTo(x, y)
            path.lineTo(x + w, y)
            path.lineTo(x + w, y + h - r)
            path.quadTo(x + w, y + h, x + w - r, y + h)
            path.lineTo(x + r, y + h)
            path.quadTo(x, y + h, x, y + h - r)
            path.closeSubpath()
        else:
            path.addRoundedRect(QRectF(x, y, w, h), h / 2, h / 2)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(8, 10, 14, 235))
        p.drawPath(path)
        p.setPen(QPen(QColor(255, 255, 255, 30), 1))
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.drawPath(path)
        # içerik: küçük ekolayzer + saat
        cy = y + h / 2
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(T.ICE)
        for i, bh in enumerate((8, 14, 10)):
            p.drawRoundedRect(QRectF(x + 20 + i * 5, cy - bh / 2, 3, bh), 1.5, 1.5)
        f = QFont(T.ui_family())
        f.setPointSizeF(10)
        f.setWeight(QFont.Weight.DemiBold)
        p.setFont(f)
        p.setPen(QColor("#ffffff"))
        p.drawText(QRectF(x, y, w - 20, h), Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter,
                   __import__("time").strftime("%H:%M"))


class Welcome(QWidget):
    finished = pyqtSignal()

    def __init__(self):
        super().__init__(None, Qt.WindowType.FramelessWindowHint | Qt.WindowType.WindowStaysOnTopHint)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setWindowTitle("Dinamik Ada'ya hoş geldin")
        self.setStyleSheet(STYLE)
        self.setFixedWidth(500)
        prefs = T.load_json(PREFS_PATH, {}) or {}

        lay = QVBoxLayout(self)
        lay.setContentsMargins(36, 30, 36, 28)
        lay.setSpacing(0)

        self.preview = IslandPreview()
        lay.addWidget(self.preview)
        lay.addSpacing(14)
        h1 = QLabel("Dinamik Ada'ya hoş geldin")
        h1.setObjectName("h1")
        h1.setAlignment(Qt.AlignmentFlag.AlignHCenter)
        lay.addWidget(h1)
        lay.addSpacing(6)
        lead = QLabel("Üstte müzik, bildirimler ve hızlı ayarlar; altta yeni görev çubuğun.\n"
                      "Birkaç seçimle başlayalım.")
        lead.setObjectName("lead")
        lead.setAlignment(Qt.AlignmentFlag.AlignHCenter)
        lay.addWidget(lead)
        lay.addSpacing(24)

        self.sw_auto = Switch(bool(prefs.get("autostart", True)))
        lay.addLayout(self.row("Windows ile başlasın",
                               "Bilgisayar açılınca ada ve görev çubuğu hazır olsun.", self.sw_auto))
        lay.addSpacing(16)
        self.sw_bar = Switch(bool(prefs.get("taskbar_on", True)))
        lay.addLayout(self.row("Yeni görev çubuğunu kullan",
                               "Windows'un görev çubuğu gizlenir; ayarlardan geri açabilirsin.", self.sw_bar))
        lay.addSpacing(16)

        seg = QHBoxLayout()
        seg.setSpacing(0)
        self.sh_capsule = QPushButton("Kapsül")
        self.sh_capsule.setObjectName("segL")
        self.sh_notch = QPushButton("Çentik")
        self.sh_notch.setObjectName("segR")
        grp = QButtonGroup(self)
        for b in (self.sh_capsule, self.sh_notch):
            b.setCheckable(True)
            b.setCursor(Qt.CursorShape.PointingHandCursor)
            grp.addButton(b)
            seg.addWidget(b)
        notch = prefs.get("shape") == "notch"
        (self.sh_notch if notch else self.sh_capsule).setChecked(True)
        self.preview.set_shape("notch" if notch else "capsule")
        self.sh_capsule.toggled.connect(lambda on: on and self.preview.set_shape("capsule"))
        self.sh_notch.toggled.connect(lambda on: on and self.preview.set_shape("notch"))
        segw = QWidget()
        segw.setLayout(seg)
        seg.setContentsMargins(0, 0, 0, 0)
        lay.addLayout(self.row("Ada şekli", "Ekranın üstüne yapışık çentik ya da yüzen kapsül.", segw))

        lay.addSpacing(24)
        sec = QLabel("KISA YOLLAR")
        sec.setObjectName("section")
        lay.addWidget(sec)
        lay.addSpacing(8)
        for t in ("Adanın üstüne gel: büyür, sekmeler arasında gezin",
                  "Görev çubuğunda saate tıkla: bildirim geçmişi",
                  "Ağ, ses ya da pil simgesine tıkla: hızlı ayarlar"):
            lb = QLabel("•  " + t)
            lb.setObjectName("tip")
            lay.addWidget(lb)
            lay.addSpacing(4)

        lay.addSpacing(22)
        foot = QHBoxLayout()
        hint = QLabel("Hepsini sonra Ayarlar'dan değiştirebilirsin.")
        hint.setObjectName("hint")
        foot.addWidget(hint)
        foot.addStretch(1)
        go = QPushButton("Başla")
        go.setObjectName("primary")
        go.setCursor(Qt.CursorShape.PointingHandCursor)
        go.setDefault(True)
        go.clicked.connect(self.done)
        foot.addWidget(go)
        lay.addLayout(foot)
        self._drag = None

    def row(self, title, hint, control):
        r = QHBoxLayout()
        col = QVBoxLayout()
        col.setSpacing(2)
        t = QLabel(title)
        t.setObjectName("rowtitle")
        hl = QLabel(hint)
        hl.setObjectName("hint")
        hl.setWordWrap(True)
        col.addWidget(t)
        col.addWidget(hl)
        r.addLayout(col, 1)
        r.addSpacing(16)
        r.addWidget(control, 0, Qt.AlignmentFlag.AlignVCenter)
        return r

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        rect = QRectF(self.rect()).adjusted(1, 1, -1, -1)
        path = QPainterPath()
        path.addRoundedRect(rect, 22, 22)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(16, 21, 30, 248))
        p.drawPath(path)
        p.setPen(QPen(QColor(255, 255, 255, 34), 1))
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.drawPath(path)

    def mousePressEvent(self, e):                  # çerçevesiz: boş yerden sürükle
        if e.button() == Qt.MouseButton.LeftButton:
            self._drag = e.globalPosition().toPoint() - self.pos()

    def mouseMoveEvent(self, e):
        if self._drag is not None:
            self.move(e.globalPosition().toPoint() - self._drag)

    def mouseReleaseEvent(self, e):
        self._drag = None

    def keyPressEvent(self, e):
        if e.key() in (Qt.Key.Key_Escape, Qt.Key.Key_Return, Qt.Key.Key_Enter):
            self.done()

    def done(self):
        T.update_json(PREFS_PATH, autostart=self.sw_auto.isChecked(), taskbar_on=self.sw_bar.isChecked(),
                      shape="notch" if self.sh_notch.isChecked() else "capsule", welcome_done=True)
        self.close()
        self.finished.emit()

    def show_centered(self):
        self.adjustSize()
        g = QApplication.primaryScreen().availableGeometry()
        self.move(g.x() + (g.width() - self.width()) // 2, g.y() + (g.height() - self.height()) // 2)
        self.show()
        self.raise_()
        self.activateWindow()


def needed():
    return not (T.load_json(PREFS_PATH, {}) or {}).get("welcome_done")
