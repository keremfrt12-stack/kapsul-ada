# Dinamik Ada v1.1
"""Dinamik Ada'yı yeniden derler: uygulama\\DinamikAda\\DinamikAda.exe

Kullanım (bu klasörde):   python derle.py
Gerekenler: pip install pyinstaller

Ayar, not ve kısayol dosyalarına (exe'nin yanındaki .json dosyaları, kapsul.jpg) dokunmaz.
Çalışan uygulama varsa önce düzgünce kapatılır (Windows görev çubuğu geri gelir),
derleme bitince yeniden başlatılır.
"""
import json
import os
os.environ.setdefault("PYTHONIOENCODING", "utf-8")
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
TARGET = os.path.join(HERE, "uygulama", "DinamikAda")
WORK = os.path.join(HERE, "build_tmp")
OUT = os.path.join(WORK, "dist")

ARGS = [
    "--noconfirm", "--windowed", "--name", "DinamikAda",
    "--icon", os.path.join(HERE, "DinamikAda.ico"),
    "--distpath", OUT, "--workpath", WORK, "--specpath", WORK,
    "--collect-submodules", "winrt",
    "--add-data", os.path.join(HERE, "DinamikAda.png") + os.pathsep + ".",
    "--add-data", os.path.join(HERE, "ada_hosgeldin.png") + os.pathsep + ".",
    "--hidden-import", "ada_ayarlari", "--hidden-import", "gorev_cubugu",
    "--hidden-import", "island_qt", "--hidden-import", "comtypes.stream", "--hidden-import", "ada_karsilama", "--hidden-import", "ada_masaustu", "--hidden-import", "ada_merhaba", "--hidden-import", "ada_logolar",
    "--hidden-import", "comtypes.gen.UIAutomationClient", "--collect-submodules", "comtypes.gen",
    "--exclude-module", "numpy", "--exclude-module", "tkinter",
    "--exclude-module", "PyQt6.QtWebEngineCore", "--exclude-module", "PyQt6.QtQml",
    "--exclude-module", "PyQt6.QtQuick",
    os.path.join(HERE, "dinamik_ada.py"),
]


def running_pid():
    try:
        with open(os.path.join(TARGET, "ada_durum.json"), encoding="utf-8") as f:
            pid = int(json.load(f)["pid"])
    except Exception:
        return None
    try:
        import psutil
        return pid if psutil.pid_exists(pid) else None
    except Exception:
        return pid


def ask_quit():
    """Çalışan exe'ye ada_ayar.json üzerinden 'kapan' de, kapanmasını bekle."""
    path = os.path.join(TARGET, "ada_ayar.json")
    try:
        with open(path, encoding="utf-8") as f:
            d = json.load(f)
    except Exception:
        d = {}
    d["app_quit"] = True
    with open(path, "w", encoding="utf-8") as f:
        json.dump(d, f, ensure_ascii=False, indent=2)
    for _ in range(40):
        time.sleep(0.25)
        if running_pid() is None:
            return True
    return False


def app_procs():
    """Bu klasördeki süreçler: (ana + görev çubuğu, ayarlar) pid listeleri."""
    import psutil
    exe = os.path.normcase(os.path.join(TARGET, "DinamikAda.exe"))
    bar = os.path.normcase(os.path.join(TARGET, "DinamikAdaCubuk.exe"))
    main_, sett = [], []
    for p in psutil.process_iter(["pid", "exe", "cmdline"]):
        try:
            pe = os.path.normcase(p.info["exe"] or "")
            if pe == bar:
                main_.append(p.info["pid"])
                continue
            if pe != exe:
                continue
            (sett if "--ayarlar" in (p.info["cmdline"] or []) else main_).append(p.info["pid"])
        except Exception:
            pass
    return main_, sett


def close_windows(pid):
    """Sürecin pencerelerine 'kapat' (WM_CLOSE) gönder: ayarlar penceresi düzgünce kapanır."""
    import ctypes
    from ctypes import wintypes
    u = ctypes.windll.user32
    found = []

    @ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    def cb(h, _):
        p = wintypes.DWORD()
        u.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == pid and u.IsWindowVisible(h):
            found.append(h)
        return True
    u.EnumWindows(cb, 0)
    for h in found:
        u.PostMessageW(h, 0x0010, 0, 0)


def main():
    print("Derleniyor (birkaç dakika sürebilir)…")
    r = subprocess.run([sys.executable, "-m", "PyInstaller", *ARGS], cwd=HERE)
    if r.returncode != 0:
        sys.exit("Derleme başarısız.")
    built = os.path.join(OUT, "DinamikAda")
    gl = os.path.join(built, "_internal", "PyQt6", "Qt6", "bin", "opengl32sw.dll")
    if os.path.exists(gl):                                  # kullanılmıyor, 20 MB
        os.remove(gl)
    # Kullanılmayan Qt parçaları: açılışta daha az dosya okunsun/taransın.
    qt = os.path.join(built, "_internal", "PyQt6", "Qt6")
    for rel in ("plugins/imageformats/qtiff.dll", "plugins/imageformats/qicns.dll",
                "plugins/imageformats/qtga.dll", "plugins/imageformats/qwbmp.dll",
                "plugins/generic/qtuiotouchplugin.dll", "plugins/platforms/qminimal.dll",
                "plugins/platforms/qoffscreen.dll"):
        p = os.path.join(qt, *rel.split("/"))
        if os.path.exists(p):
            os.remove(p)
    # Görev çubuğu (Rust, gorev_rs/): açılışta Python'u beklemeden çizilir.
    cargo = os.path.expanduser(os.path.join("~", ".cargo", "bin", "cargo.exe"))
    if os.path.exists(cargo):
        env = dict(os.environ)
        sc = os.path.expanduser(os.path.join("~", ".rustup", "toolchains", "stable-x86_64-pc-windows-gnu",
                                             "lib", "rustlib", "x86_64-pc-windows-gnu", "bin", "self-contained"))
        env["PATH"] = os.pathsep.join([os.path.dirname(cargo), sc, env.get("PATH", "")])
        rs = os.path.join(HERE, "gorev_rs")
        r = subprocess.run([cargo, "build", "--release", "-q"], cwd=rs, env=env)
        if r.returncode != 0:
            sys.exit("Görev çubuğu (Rust) derlenemedi.")
        shutil.copy2(os.path.join(rs, "target", "release", "gorev_rs.exe"),
                     os.path.join(built, "DinamikAdaCubuk.exe"))
        print("Görev çubuğu (Rust): derlendi")
    else:
        print("Rust bulunamadı: görev çubuğu Python sürümüyle kalacak")
    tr = os.path.join(qt, "translations")
    if os.path.isdir(tr):                                   # yalnızca Türkçe çeviriler kalsın
        for f in os.listdir(tr):
            if not f.endswith("_tr.qm"):
                os.remove(os.path.join(tr, f))

    # Dosyaları kilitleyen her kopya kapanmalı: ana uygulama ve açık ayarlar penceresi.
    mains, setts = app_procs()
    was_running, settings_open = bool(mains), bool(setts)
    if mains:
        print("Çalışan Dinamik Ada kapatılıyor…")
        ask_quit()
    import ctypes
    h = ctypes.windll.user32.FindWindowW("DinamikAda.GorevRs", None)
    if h:                                                   # çubuk (Python kapalıyken de) kapansın
        ctypes.windll.user32.PostMessageW(h, 0x0010, 0, 0)
    for pid in setts:
        print("Ayarlar penceresi kapatılıyor (ayarlar zaten kaydedildi)…")
        close_windows(pid)
    for _ in range(60):
        if app_procs() == ([], []):
            break
        time.sleep(0.25)
    else:                                                   # hiçbir şeyi silmeden dur
        sys.exit("Dinamik Ada kopyaları kapanmadı; hiçbir dosyaya dokunulmadı. Elle kapatıp tekrar dene.")

    os.makedirs(TARGET, exist_ok=True)
    # kapanan sürecin dosyaları birkaç saniye kilitli kalabilir (antivirüs taraması vb.): yeniden dene
    for attempt in range(20):
        try:
            shutil.rmtree(os.path.join(TARGET, "_internal"), ignore_errors=attempt < 19)
            shutil.copytree(os.path.join(built, "_internal"), os.path.join(TARGET, "_internal"),
                            dirs_exist_ok=True)
            shutil.copy2(os.path.join(built, "DinamikAda.exe"), TARGET)
            if os.path.exists(os.path.join(built, "DinamikAdaCubuk.exe")):
                shutil.copy2(os.path.join(built, "DinamikAdaCubuk.exe"), TARGET)
            old = os.path.join(TARGET, "DinamikAdaBaslat.exe")    # eski C# başlatıcı (artık yok)
            if os.path.exists(old):
                os.remove(old)
            break
        except OSError as e:
            if attempt == 19:
                sys.exit(f"Dosyalar kopyalanamadı: {e}")
            time.sleep(1)
    for name in ("ada_ayar.json", "notlar.json", "kisayollar.json", "kapsul.jpg"):
        src, dst = os.path.join(HERE, name), os.path.join(TARGET, name)
        if os.path.exists(src) and not os.path.exists(dst):  # ilk kurulumda verileri taşı
            shutil.copy2(src, dst)
    print("Hazır:", os.path.join(TARGET, "DinamikAda.exe"))

    if was_running:
        bar = os.path.join(TARGET, "DinamikAdaCubuk.exe")     # çubuk, adayı kendisi başlatır
        subprocess.Popen([bar if os.path.exists(bar) else os.path.join(TARGET, "DinamikAda.exe")], cwd=TARGET)
        print("Yeniden başlatıldı.")
    if settings_open:
        subprocess.Popen([os.path.join(TARGET, "DinamikAda.exe"), "--ayarlar"], cwd=TARGET)
        print("Ayarlar yeniden açıldı.")


if __name__ == "__main__":
    main()
