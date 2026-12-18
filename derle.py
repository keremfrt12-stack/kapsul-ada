# Dinamik Ada v0.4 beta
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
    "--hidden-import", "ada_ayarlari", "--hidden-import", "gorev_cubugu",
    "--hidden-import", "island_qt", "--hidden-import", "comtypes.stream",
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


def main():
    print("Derleniyor (birkaç dakika sürebilir)…")
    r = subprocess.run([sys.executable, "-m", "PyInstaller", *ARGS], cwd=HERE)
    if r.returncode != 0:
        sys.exit("Derleme başarısız.")
    built = os.path.join(OUT, "DinamikAda")
    gl = os.path.join(built, "_internal", "PyQt6", "Qt6", "bin", "opengl32sw.dll")
    if os.path.exists(gl):                                  # kullanılmıyor, 20 MB
        os.remove(gl)

    was_running = running_pid() is not None
    if was_running:
        print("Çalışan Dinamik Ada kapatılıyor…")
        if not ask_quit():
            sys.exit("Uygulama kapanmadı. Elle kapatıp tekrar dene.")

    os.makedirs(TARGET, exist_ok=True)
    # kapanan sürecin dosyaları birkaç saniye kilitli kalabilir (antivirüs taraması vb.): yeniden dene
    for attempt in range(20):
        try:
            shutil.rmtree(os.path.join(TARGET, "_internal"), ignore_errors=attempt < 19)
            shutil.copytree(os.path.join(built, "_internal"), os.path.join(TARGET, "_internal"),
                            dirs_exist_ok=True)
            shutil.copy2(os.path.join(built, "DinamikAda.exe"), TARGET)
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
        subprocess.Popen([os.path.join(TARGET, "DinamikAda.exe")], cwd=TARGET)
        print("Yeniden başlatıldı.")


if __name__ == "__main__":
    main()
