# Dinamik Ada v1.1
"""Açılış selamlaması: adada tek bir el yazısı çizgisiyle yazılan "merhaba".

Yol, bitişik yazının orta çizgisi boyunca elle yerleştirilmiş noktalardan geçen yumuşak bir eğridir
(Catmull-Rom). Yazılış animasyonu yolun uzunluğu boyunca ilerler; böylece kalem hızı sabit görünür.
"""
from PyQt6.QtCore import QPointF, QRectF, Qt
from PyQt6.QtGui import QColor, QLinearGradient, QPainterPath, QPen

# Taban çizgisi y=0, küçük harf yüksekliği 20, uzun harfler 46 birim (yukarısı eksi).
STROKE = [
    # giriş ve m (üç tepe)
    (-4, 2), (0, -6), (4, -15), (7, -19.5), (10, -16), (11, -6), (11, 0),
    (12.5, -12), (16, -19), (19.5, -18), (21, -10), (21, 0),
    (22.5, -12), (26, -19), (29.5, -18), (31, -10), (31.5, -2), (35, 0.5), (39, -3),
    # e
    (45, -9), (48, -14.5), (46.5, -19), (42.5, -18), (40.5, -11), (42, -3), (46.5, 0.5), (52, -3),
    # r
    (56, -12), (58, -18.5), (60.5, -16.5), (63.5, -19.5), (65, -14), (65, -5), (67, 0), (71, -3),
    # h (ilmekli uzun harf)
    (76, -16), (80, -32), (81.5, -44), (79, -48), (76, -43.5), (75.5, -30), (75.5, -14), (75.5, 0),
    (76.5, -10), (79.5, -17.5), (83.5, -18.5), (86, -13), (86, -5), (88, 0), (92, -3),
    # a
    (97, -12), (101, -18.5), (97.5, -20), (93, -15), (92.5, -6), (95.5, 0), (99.5, -4), (102, -12),
    (103, -19.5), (102.5, -9), (103, -2), (106, 0.5), (110, -3),
    # b (ilmekli uzun harf, sonda üstten bağlantı)
    (115, -16), (119, -32), (120.5, -44), (118, -48), (115, -43.5), (114.5, -30), (114.5, -14),
    (115, -3), (118.5, 0.5), (122.5, -4), (124, -12), (122, -18.5), (118.5, -17.5), (123, -17.5),
    (129, -18.5),
    # a ve çıkış
    (133.5, -19), (130.5, -20), (126.5, -14.5), (126.5, -5.5), (129.5, 0), (133.5, -4), (136, -12),
    (137, -19.5), (136.5, -9), (137, -2), (140, 0.5), (145, -3), (149, -8),
]

SLANT = 0.16
_cache = {}


def word_path():
    """Noktalardan geçen Catmull-Rom eğrisi (kübik Bézier parçaları)."""
    if "p" in _cache:
        return _cache["p"]
    pts = [QPointF(x, y) for x, y in STROKE]
    path = QPainterPath(pts[0])
    for i in range(len(pts) - 1):
        p0 = pts[i - 1] if i > 0 else pts[i]
        p1, p2 = pts[i], pts[i + 1]
        p3 = pts[i + 2] if i + 2 < len(pts) else p2
        c1 = p1 + (p2 - p0) / 6.0
        c2 = p2 - (p3 - p1) / 6.0
        path.cubicTo(c1, c2, p2)
    _cache["p"] = path
    return path


def samples(n=900):
    """Yol boyunca eşit aralıklı noktalar (yazılış animasyonu için)."""
    if "s" in _cache:
        return _cache["s"]
    path = word_path()
    s = [path.pointAtPercent(i / (n - 1)) for i in range(n)]
    _cache["s"] = s
    return s


def bounds():
    return word_path().boundingRect()


def draw(p, cx, cy, height, progress, opacity=1.0, ink=None):
    """Kelimeyi (cx, cy) merkezli, verilen yükseklikte çizer. progress: 0..1 yazılmış kısım."""
    if progress <= 0 or opacity <= 0:
        return
    b = bounds()
    k = height / b.height()
    pts = samples()
    n = len(pts)
    upto = max(2, min(n, int(progress * (n - 1)) + 2))
    p.save()
    p.setOpacity(p.opacity() * opacity)
    p.translate(cx, cy)
    p.shear(-SLANT, 0)                           # bitişik yazının sağa eğimi
    p.scale(k, k)
    p.translate(-(b.left() + b.width() / 2), -(b.top() + b.height() / 2))
    line = QPainterPath(pts[0])
    for q in pts[1:upto]:
        line.lineTo(q)
    g = QLinearGradient(b.left(), 0, b.right(), 0)
    base = QColor(ink) if ink is not None else QColor(198, 228, 255)
    g.setColorAt(0.0, base)
    g.setColorAt(0.55, QColor(255, 255, 255))
    g.setColorAt(1.0, QColor(255, 255, 255))
    pen = QPen(g, 3.1 / k * (height / 52.0), Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap,
               Qt.PenJoinStyle.RoundJoin)
    p.setPen(pen)
    p.setBrush(Qt.BrushStyle.NoBrush)
    p.drawPath(line)
    p.restore()


# --- "hoşgeldin": el yazısı görüntüsü (beyaz, saydam arka plan) ---
_img = {}


def _image():
    if "src" not in _img:
        import os
        import sys
        from PyQt6.QtGui import QImage
        base = getattr(sys, "_MEIPASS", os.path.dirname(os.path.abspath(__file__)))
        im = QImage(os.path.join(base, "ada_hosgeldin.png"))
        _img["src"] = None if im.isNull() else im.convertToFormat(QImage.Format.Format_ARGB32_Premultiplied)
    return _img["src"]


def available():
    return _image() is not None


def draw_image(p, cx, cy, height, progress, opacity=1.0):
    """El yazısını soldan sağa, ucu yumuşak bir perdeyle açar (kalemle yazılıyormuş gibi)."""
    src = _image()
    if src is None or progress <= 0 or opacity <= 0:
        return
    from PyQt6.QtGui import QImage, QPainter
    dpr = p.device().devicePixelRatioF() if p.device() else 1.0
    pw = int(round(height * src.width() / src.height() * dpr))
    ph = int(round(height * dpr))
    key = (pw, ph)
    if _img.get("key") != key:                    # boyuta göre bir kez yumuşak ölçekle
        _img["key"] = key
        _img["scaled"] = src.scaled(pw, ph, Qt.AspectRatioMode.IgnoreAspectRatio,
                                    Qt.TransformationMode.SmoothTransformation)
    sc = _img["scaled"]
    feather = 0.09 * pw                           # perdenin yumuşak ucu
    edge = progress * (pw + feather)
    if progress >= 1:
        frame = sc
    else:
        frame = QImage(sc)
        q = QPainter(frame)
        q.setCompositionMode(QPainter.CompositionMode.CompositionMode_DestinationIn)
        g = QLinearGradient(edge - feather, 0, edge, 0)
        g.setColorAt(0, QColor(0, 0, 0, 255))
        g.setColorAt(1, QColor(0, 0, 0, 0))
        q.fillRect(0, 0, pw, ph, g)
        q.end()
    frame.setDevicePixelRatio(dpr)
    p.save()
    p.setOpacity(p.opacity() * opacity)
    p.drawImage(QPointF(cx - pw / dpr / 2, cy - ph / dpr / 2), frame)
    p.restore()
