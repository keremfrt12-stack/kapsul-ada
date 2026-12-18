# Dinamik Ada v0.4 beta
"""Dinamik Ada: ada ve görev çubuğu tek uygulamada.

Çalıştırma:
    python dinamik_ada.py             ada + görev çubuğu (zaten açıksa hiçbir şey yapmaz)
    python dinamik_ada.py --ayarlar   ayarlar penceresi
Derlenmiş hali: DinamikAda.exe (aynı seçeneklerle). Exe olarak çalışırken "Windows açılınca başlat"
ayarı açıksa kendini kullanıcının başlangıç listesine (HKCU\\...\\Run) ekler.

İkisi tek süreçte çalıştığı için Qt, müzik izleyicisi ve sistem okumaları bir kez yüklenir.
Ayarlar uygulaması bu süreçle ada_ayar.json üzerinden konuşur:
    taskbar_on    görev çubuğu açık mı (varsayılan açık)
    app_quit      uygulamayı düzgünce kapat (Windows çubuğunu geri getirerek)
    autostart     Windows açılınca başlat (varsayılan açık)
Çalışma durumu ada_durum.json dosyasına yazılır.
"""
import ctypes
import json
import os
import sys
from datetime import datetime

import ada_tema as T

HERE = T.app_dir()
PREFS_PATH = os.path.join(HERE, "ada_ayar.json")
STATUS_PATH = os.path.join(HERE, "ada_durum.json")
LOG_PATH = os.path.join(HERE, "dinamik_ada.log")
RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
RUN_NAME = "DinamikAda"
MUTEX_NAME = "Local\\DinamikAda.Ana"


def redirect_output():
    """Konsolsuz (pythonw / exe) çalışırken hatalar kaybolmasın: günlük dosyasına yaz."""
    if sys.stderr is not None and sys.stdout is not None:
        return
    try:
        if os.path.exists(LOG_PATH) and os.path.getsize(LOG_PATH) > 512 * 1024:
            os.replace(LOG_PATH, LOG_PATH + ".eski")
        log = open(LOG_PATH, "a", encoding="utf-8", buffering=1)
    except Exception:
        return
    sys.stdout = sys.stdout or log
    sys.stderr = sys.stderr or log
    # faulthandler burada kullanılmıyor: Windows'un dosya penceresi ve kabuk simgeleri içeride
    # kendi yakaladığı COM hataları üretir, faulthandler bunları ölümcül sanıp günlüğü doldurur.
    print("---", datetime.now().strftime("%d.%m.%Y %H:%M:%S"), "başladı", " ".join(sys.argv[1:]))


def load_prefs():
    try:
        with open(PREFS_PATH, encoding="utf-8") as f:
            d = json.load(f)
        return d if isinstance(d, dict) else {}
    except Exception:
        return {}


def update_prefs(**kw):
    d = load_prefs()
    for k, v in kw.items():
        if v is None:
            d.pop(k, None)
        else:
            d[k] = v
    tmp = PREFS_PATH + ".tmp"
    try:
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(d, f, ensure_ascii=False, indent=2)
        os.replace(tmp, PREFS_PATH)
    except Exception as e:
        print("Ayar yazılamadı:", e)


def write_status(**kw):
    try:
        with open(STATUS_PATH, "w", encoding="utf-8") as f:
            json.dump({"pid": os.getpid(), **kw}, f)
    except Exception:
        pass


def clear_status():
    try:
        os.remove(STATUS_PATH)
    except Exception:
        pass


TASK_NAME = "DinamikAda"
_autostart_done = None          # son uygulanan (açık/kapalı, exe yolu): her saniye tekrar etmesin


def _task_xml(exe):
    """Oturum açılır açılmaz başlatan görev. Başlangıç (Run) kaydı Windows tarafından
    bilerek 30-40 sn geciktiriliyor; Görev Zamanlayıcı'nın oturum tetikleyicisi beklemiyor."""
    from xml.sax.saxutils import escape
    user = escape(f"{os.environ.get('USERDOMAIN', '')}\\{os.environ.get('USERNAME', '')}")
    return f"""<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Dinamik Ada: ada ve görev çubuğu</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId>
    <LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled><Hidden>false</Hidden>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{escape(exe)}</Command>
    <WorkingDirectory>{escape(os.path.dirname(exe))}</WorkingDirectory></Exec></Actions>
</Task>"""


def _schtasks(*args):
    import subprocess
    r = subprocess.run(["schtasks", *args], capture_output=True, text=True,
                       creationflags=0x08000000)          # CREATE_NO_WINDOW: konsol açılmasın
    return r.returncode == 0, (r.stdout + r.stderr).strip()


def _run_key(want):
    """Yedek yol: HKCU Run kaydı (want=None ise siler)."""
    import winreg
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN_KEY, 0,
                        winreg.KEY_QUERY_VALUE | winreg.KEY_SET_VALUE) as k:
        try:
            cur = winreg.QueryValueEx(k, RUN_NAME)[0]
        except FileNotFoundError:
            cur = None
        if want and cur != want:
            winreg.SetValueEx(k, RUN_NAME, 0, winreg.REG_SZ, want)
        elif not want and cur is not None:
            winreg.DeleteValue(k, RUN_NAME)


def set_autostart(on):
    """Yalnızca derlenmiş exe kendini başlangıca ekler (betik yolu taşınabilir değil).
    Önce Görev Zamanlayıcı (gecikmesiz), olmazsa Run kaydı."""
    global _autostart_done
    if not T.FROZEN:
        return
    exe = sys.executable
    if _autostart_done == (on, exe):
        return
    _autostart_done = (on, exe)
    try:
        if on:
            path = os.path.join(HERE, "_gorev.xml")
            with open(path, "w", encoding="utf-16") as f:
                f.write(_task_xml(exe))
            ok, msg = _schtasks("/Create", "/TN", TASK_NAME, "/XML", path, "/F")
            try:
                os.remove(path)
            except OSError:
                pass
            if ok:
                _run_key(None)                         # iki kez başlamasın
                print("Başlangıç: Görev Zamanlayıcı (oturum açılınca hemen).")
            else:
                print("Görev Zamanlayıcı kullanılamadı, Run kaydı kullanılıyor:", msg)
                _run_key(f'"{exe}"')
        else:
            _schtasks("/Delete", "/TN", TASK_NAME, "/F")
            _run_key(None)
    except Exception as e:
        print("Başlangıç kaydı değiştirilemedi:", e)


def single_instance():
    """İkinci kopya açılmasın. Tutamaç süreç boyunca açık kalmalı."""
    k32 = ctypes.windll.kernel32
    h = k32.CreateMutexW(None, False, MUTEX_NAME)
    if k32.GetLastError() == 183:                 # ERROR_ALREADY_EXISTS
        return None
    return h


def app_icon():
    from PyQt6.QtGui import QIcon
    base = getattr(sys, "_MEIPASS", os.path.dirname(os.path.abspath(__file__)))
    path = os.path.join(base, "DinamikAda.png")
    return QIcon(path) if os.path.exists(path) else QIcon()


def run_settings():
    from PyQt6.QtGui import QFont
    from PyQt6.QtWidgets import QApplication
    import ada_ayarlari
    app = QApplication(sys.argv)
    app.setFont(QFont(T.ui_family(), 10))
    app.setWindowIcon(app_icon())
    win = ada_ayarlari.Ayarlar()
    win.show()
    return app.exec()


def run_main():
    mutex = single_instance()
    if mutex is None:
        print("Dinamik Ada zaten çalışıyor.")
        return 0
    from PyQt6.QtCore import QTimer
    from PyQt6.QtGui import QFont
    from PyQt6.QtWidgets import QApplication
    import island_qt as ISL
    import gorev_cubugu as G

    app = QApplication(sys.argv)
    app.setQuitOnLastWindowClosed(False)
    app.setFont(QFont(T.ui_family(), 10))
    app.setWindowIcon(app_icon())
    update_prefs(app_quit=None, taskbar_quit=None)

    island = ISL.Island()
    island.show()
    state = {"bar": None, "mtime": None, "t0": __import__("time").monotonic(), "waited": False}

    def shell_ready():
        """Windows açılırken bu uygulama Gezgin'den önce başlayabilir: çubuğu gizlemeden önce
        Windows görev çubuğunun oluşmasını bekle (en fazla 60 sn)."""
        if G.native_bars():
            return True
        if __import__("time").monotonic() - state["t0"] > 60:
            return True
        if not state["waited"]:
            state["waited"] = True
            print("Windows görev çubuğu henüz yok, bekleniyor…")
        return False

    def sync():
        try:
            m = os.path.getmtime(PREFS_PATH)
        except Exception:
            m = 0.0
        if m == state["mtime"] and not state.get("pending"):
            return
        state["mtime"] = m
        d = load_prefs()
        if d.get("app_quit"):
            update_prefs(app_quit=None)
            app.quit()
            return
        if d.get("taskbar_quit"):                  # eski ayarlar sürümü "Kapat" dediyse
            update_prefs(taskbar_quit=None, taskbar_on=False)
            return
        want = bool(d.get("taskbar_on", True))
        bar = state["bar"]
        state["pending"] = False
        if want and bar is None:
            if not shell_ready():
                state["pending"] = True                # bir sonraki saniye tekrar dene
                return
            state["bar"] = G.Taskbar(media=island.media, embedded=True)
            state["bar"].show()
            print("Görev çubuğu açıldı. Windows çubuğu gizli:", G._native_hidden,
                  "| bulunan Windows çubuğu:", len(G.native_bars()))
        elif not want and bar is not None:
            bar.shutdown()
            state["bar"] = None
            print("Görev çubuğu kapatıldı (ayar).")
        elif not want and bar is None and state.get("logged_off") is None:
            state["logged_off"] = True
            print("Görev çubuğu ayarlardan kapalı; yalnızca ada çalışıyor.")
        set_autostart(bool(d.get("autostart", True)))
        write_status(taskbar=state["bar"] is not None, started=datetime.now().isoformat(timespec="seconds"))

    def on_session_end(*_):
        state["session_end"] = True               # Windows kapanıyor / oturum kapanıyor

    def on_quit():
        d = load_prefs()
        if state.get("session_end") and d.get("autostart", True) and d.get("taskbar_on", True):
            # Bilgisayar kapanırken Windows çubuğunu "otomatik gizle"de bırak: açılışta önce o
            # görünüp sonra bizimki gelmesin. Asıl ayar prefs'te (native_tb_state) duruyor;
            # uygulama elle kapatılınca her zamanki gibi geri yüklenir.
            print("Windows kapanıyor: Windows çubuğu gizli bırakıldı.")
            clear_status()
            return
        if state["bar"] is not None:
            state["bar"].shutdown()
            state["bar"] = None
        G._restore_native()
        clear_status()

    app.commitDataRequest.connect(on_session_end)
    app.aboutToQuit.connect(on_quit)
    sync()
    timer = QTimer()
    timer.timeout.connect(sync)
    timer.start(1000)
    code = app.exec()
    ctypes.windll.kernel32.CloseHandle(mutex)
    return code


if __name__ == "__main__":
    redirect_output()
    sys.exit(run_settings() if "--ayarlar" in sys.argv[1:] else run_main())
