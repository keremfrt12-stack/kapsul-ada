# Dinamik Ada v1.1
"""Başlat düğmesi logoları (vektör çizim): Windows 11, 10, 7, Vista, XP ve adanın kendi ızgarası.

Ada seçilen logoyu görev çubuğunun piksel boyutunda simge_onbellek/baslat_rs.bin dosyasına yazar;
Rust görev çubuğu bu dosyayı okuyup Başlat düğmesinde gösterir.
"""
import math
import os
import struct

from PyQt6.QtCore import QPointF, QRectF, Qt
from PyQt6.QtGui import (QColor, QImage, QLinearGradient, QPainter, QPainterPath, QPen,
                         QRadialGradient)

# (anahtar, ayarlarda görünen ad)
LOGOS = [
    ("win11", "Windows 11"),
    ("win10", "Windows 10"),
    ("win7", "Windows 7"),
    ("vista", "Windows Vista"),
    ("xp", "Windows XP"),
    ("ada", "Dinamik Ada"),
]
DEFAULT = "win11"
BOX = 34.0          # çubuktaki logo kutusu (mantıksal piksel)

MS = [QColor("#f35325"), QColor("#81bc06"), QColor("#05a6f0"), QColor("#ffba08")]   # kırmızı, yeşil, mavi, sarı


def _quad_grid(p, cx, cy, s):
    """Düz 2x2 kare (Windows 11 ve ada)."""
    gap = s * 0.06
    sq = (s - gap) / 2
    return [QRectF(cx - s / 2 + i * (sq + gap), cy - s / 2 + j * (sq + gap), sq, sq) for j in (0, 1) for i in (0, 1)]


def _win11(p, cx, cy, size):
    s = size * 0.56
    g = QLinearGradient(cx - s / 2, cy - s / 2, cx + s / 2, cy + s / 2)
    g.setColorAt(0, QColor("#3ccbff"))
    g.setColorAt(1, QColor("#0a72d9"))
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(g)
    for r in _quad_grid(p, cx, cy, s):
        p.drawRoundedRect(r, s * 0.035, s * 0.035)


def _win10(p, cx, cy, size):
    """Perspektifli pencere: sol kenar kısa, sağ kenar uzun (görev çubuğundaki gibi beyaz)."""
    w = size * 0.56
    hl, hr = size * 0.46, size * 0.60          # sol ve sağ kenar yüksekliği
    x0, x1 = cx - w / 2, cx + w / 2
    gap = size * 0.035
    xm = x0 + w * 0.45                         # dikey ayrım (perspektif: biraz solda)

    def top(x):
        t = (x - x0) / w
        return cy - (hl + (hr - hl) * t) / 2

    def bot(x):
        t = (x - x0) / w
        return cy + (hl + (hr - hl) * t) / 2

    def mid(x):
        return (top(x) + bot(x)) / 2

    panes = [
        (x0, xm - gap / 2, top, lambda x: mid(x) - gap / 2),
        (xm + gap / 2, x1, top, lambda x: mid(x) - gap / 2),
        (x0, xm - gap / 2, lambda x: mid(x) + gap / 2, bot),
        (xm + gap / 2, x1, lambda x: mid(x) + gap / 2, bot),
    ]
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(QColor(255, 255, 255))
    for a, b, ft, fb in panes:
        path = QPainterPath(QPointF(a, ft(a)))
        path.lineTo(b, ft(b))
        path.lineTo(b, fb(b))
        path.lineTo(a, fb(a))
        path.closeSubpath()
        p.drawPath(path)


def _flag(p, cx, cy, w, h, wave, gloss=True, shadow=False):
    """Dalgalanan dört renkli bayrak. Bölmeler kıvrık kenarlı dörtgenlerdir."""
    gap_u, gap_v = 0.07, 0.07

    def pt(u, v):
        # sağa doğru hafif genişleyen, sinüsle dalgalanan yüzey
        x = cx - w / 2 + u * w
        y = cy - h / 2 + v * h * (1 + 0.10 * u) - h * 0.05 * u + wave * h * math.sin(math.pi * (u * 1.15 - 0.15))
        return QPointF(x, y)

    def pane(u0, u1, v0, v1):
        path = QPainterPath(pt(u0, v0))
        n = 10
        for k in range(1, n + 1):
            path.lineTo(pt(u0 + (u1 - u0) * k / n, v0))
        for k in range(1, n + 1):
            path.lineTo(pt(u1, v0 + (v1 - v0) * k / n))
        for k in range(n - 1, -1, -1):
            path.lineTo(pt(u0 + (u1 - u0) * k / n, v1))
        for k in range(n - 1, -1, -1):
            path.lineTo(pt(u0, v0 + (v1 - v0) * k / n))
        path.closeSubpath()
        return path

    m = 0.5
    rects = [(0, m - gap_u / 2, 0, m - gap_v / 2), (m + gap_u / 2, 1, 0, m - gap_v / 2),
             (0, m - gap_u / 2, m + gap_v / 2, 1), (m + gap_u / 2, 1, m + gap_v / 2, 1)]
    p.setPen(Qt.PenStyle.NoPen)
    if shadow:
        p.save()
        p.translate(w * 0.03, h * 0.05)
        for r in rects:
            p.setBrush(QColor(0, 0, 0, 70))
            p.drawPath(pane(*r))
        p.restore()
    for r, c in zip(rects, MS):
        path = pane(*r)
        b = path.boundingRect()
        g = QLinearGradient(b.topLeft(), b.bottomRight())
        g.setColorAt(0, c.lighter(125) if gloss else c)
        g.setColorAt(1, c.darker(108) if gloss else c)
        p.setBrush(g)
        p.drawPath(path)
        if gloss:                                 # bölmenin üst yarısında ince parıltı
            p.save()
            p.setClipPath(path)
            hg = QLinearGradient(0, b.top(), 0, b.bottom())
            hg.setColorAt(0, QColor(255, 255, 255, 110))
            hg.setColorAt(0.5, QColor(255, 255, 255, 0))
            p.fillRect(b, hg)
            p.restore()


def _orb(p, cx, cy, r, base_top, base_bot, rim, ring_glow):
    """Parlak cam küre (Windows 7 ve Vista başlat düğmesi)."""
    # dış halka
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(QColor(0, 0, 0, 120))
    p.drawEllipse(QPointF(cx, cy + r * 0.04), r * 1.02, r * 1.02)
    body = QRadialGradient(QPointF(cx, cy + r * 0.55), r * 1.25)
    body.setColorAt(0, ring_glow)
    body.setColorAt(0.45, base_bot)
    body.setColorAt(1, base_top)
    p.setBrush(body)
    p.drawEllipse(QPointF(cx, cy), r, r)
    pen = QPen(rim, max(0.8, r * 0.06))
    p.setPen(pen)
    p.setBrush(Qt.BrushStyle.NoBrush)
    p.drawEllipse(QPointF(cx, cy), r * 0.97, r * 0.97)


def _orb_gloss(p, cx, cy, r):
    """Kürenin üst yarısındaki cam parıltısı (bayrağın üstünde)."""
    p.setPen(Qt.PenStyle.NoPen)
    gl = QLinearGradient(0, cy - r, 0, cy)
    gl.setColorAt(0, QColor(255, 255, 255, 150))
    gl.setColorAt(1, QColor(255, 255, 255, 12))
    p.setBrush(gl)
    p.drawEllipse(QRectF(cx - r * 0.78, cy - r * 0.94, r * 1.56, r * 0.98))


def _win7(p, cx, cy, size):
    r = size * 0.46
    _orb(p, cx, cy, r, QColor("#0e3f86"), QColor("#2f7fd0"), QColor(160, 210, 255, 150), QColor("#7fd0ff"))
    _flag(p, cx, cy + r * 0.03, r * 0.94, r * 0.86, 0.07)
    _orb_gloss(p, cx, cy, r)


def _vista(p, cx, cy, size):
    r = size * 0.46
    _orb(p, cx, cy, r, QColor("#0d1014"), QColor("#202a33"), QColor(140, 170, 190, 140), QColor("#38b6ff"))
    _flag(p, cx, cy + r * 0.03, r * 0.94, r * 0.86, 0.07)
    _orb_gloss(p, cx, cy, r)


def _xp(p, cx, cy, size):
    _flag(p, cx, cy, size * 0.66, size * 0.58, 0.08, gloss=True, shadow=True)


def _ada(p, cx, cy, size):
    s = size * 0.52
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(QColor(0x8f, 0xd3, 0xff))
    for r in _quad_grid(p, cx, cy, s):
        p.drawRoundedRect(r, s * 0.09, s * 0.09)


_DRAW = {"win11": _win11, "win10": _win10, "win7": _win7, "vista": _vista, "xp": _xp, "ada": _ada}


def draw(p, name, cx, cy, size):
    p.save()
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    _DRAW.get(name, _win11)(p, cx, cy, size)
    p.restore()


def render(name, px):
    """px x px önceden çarpılmış (premultiplied) ARGB görüntü."""
    img = QImage(px, px, QImage.Format.Format_ARGB32_Premultiplied)
    img.fill(Qt.GlobalColor.transparent)
    p = QPainter(img)
    draw(p, name, px / 2, px / 2, px)
    p.end()
    return img


def write_for_bar(folder, name, dpr):
    """Görev çubuğu için logoyu yaz: başlık (genişlik, yükseklik) + BGRA (önceden çarpılmış)."""
    px = int(round(BOX * dpr))
    img = render(name, px)
    ptr = img.constBits()
    ptr.setsize(img.sizeInBytes())
    data = bytes(ptr)
    os.makedirs(folder, exist_ok=True)
    path = os.path.join(folder, "baslat_rs.bin")
    with open(path + ".tmp", "wb") as f:
        f.write(struct.pack("<2i", px, px))
        f.write(data)
    os.replace(path + ".tmp", path)
