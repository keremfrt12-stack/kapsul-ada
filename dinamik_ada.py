# Dinamik Ada v1.1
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
import time
from datetime import datetime

# Açılışta yüksek öncelik: bilgisayar yeni açılırken Windows her şeyi aynı anda başlatıyor ve
# işlemci/disk kuyruğunda bekliyoruz. Görev çubuğu çizilince normal önceliğe iniyoruz.
_k32 = ctypes.windll.kernel32
_k32.GetCurrentProcess.restype = ctypes.c_void_p
if "--ayarlar" not in sys.argv:
    _k32.SetPriorityClass(ctypes.c_void_p(_k32.GetCurrentProcess()), 0x80)    # HIGH_PRIORITY_CLASS
_T_PY = time.time()                         # Python ana kodu başladı (kütüphaneler yüklenmeden önce)

import ada_tema as T

HERE = T.app_dir()
PREFS_PATH = os.path.join(HERE, "ada_ayar.json")
STATUS_PATH = os.path.join(HERE, "ada_durum.json")
LOG_PATH = os.path.join(HERE, "dinamik_ada.log")
RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
RUN_NAME = "DinamikAda"
MUTEX_NAME = "Local\\DinamikAda.Ana"
# Görev çubuğu artık ayrı, yerel (Rust) bir program: açılışta Python'u beklemeden 1 sn'de çizilir.
# Derlenmiş kurulumda varsa o kullanılır; geliştirirken (python dinamik_ada.py) eski Qt çubuğu.
RUST_BAR = os.path.join(HERE, "DinamikAdaCubuk.exe")
RUST_CLASS = "DinamikAda.GorevRs"


def rust_mode():
    return T.FROZEN and os.path.exists(RUST_BAR)


def rust_bar_window():
    return ctypes.windll.user32.FindWindowW(RUST_CLASS, None)


def rust_bar_running():
    """Penceresi henüz oluşmamış olsa bile (açılışta) çubuk süreci çalışıyor mu: kendi mutex'i."""
    if rust_bar_window():
        return True
    k = ctypes.windll.kernel32
    h = k.OpenMutexW(0x00100000, False, "Local\\DinamikAda.Cubuk")      # SYNCHRONIZE
    if h:
        k.CloseHandle(h)
        return True
    return False


_rust_started_at = [0.0]


def start_rust_bar():
    """Çubuk kapalıysa (ya da bir şekilde kapandıysa) yeniden başlat; en sık 5 sn'de bir."""
    if rust_bar_running() or time.monotonic() - _rust_started_at[0] < 5:
        return
    _rust_started_at[0] = time.monotonic()
    import subprocess
    try:
        subprocess.Popen([RUST_BAR], cwd=HERE, creationflags=0x08000000)
        print("Görev çubuğu başlatıldı (DinamikAdaCubuk.exe):", since_start())
    except Exception as e:
        print("Görev çubuğu başlatılamadı:", e)


class _MediaCopy(ctypes.Structure):
    _fields_ = [("dwData", ctypes.c_size_t), ("cbData", ctypes.c_uint32), ("lpData", ctypes.c_void_p)]


_media_push = {"sig": None, "art_key": None, "art_ver": 0}


def push_media(island, dpr):
    """Çalan şarkıyı Rust görev çubuğuna bildir (kapak, oynat/duraklat, ipucu için)."""
    h = rust_bar_window()
    if not h or island is None:
        return
    i = island.media.info
    art = i.get("art") or b""
    art_key = (i.get("title"), len(art), hash(art[:256]))
    if art_key != _media_push["art_key"]:
        _media_push["art_key"] = art_key
        ver = 0
        if art:
            try:
                import island_qt as ISL
                from PyQt6.QtGui import QImage
                img = QImage.fromData(art)
                if not img.isNull():
                    pm = ISL.masked_pixmap(img, 30, dpr, 7).toImage().convertToFormat(
                        QImage.Format.Format_ARGB32_Premultiplied)
                    w, hh = pm.width(), pm.height()
                    data = bytes(pm.constBits().asstring(pm.sizeInBytes()))
                    path = os.path.join(HERE, "simge_onbellek", "kapak_rs.bin")
                    os.makedirs(os.path.dirname(path), exist_ok=True)
                    with open(path + ".tmp", "wb") as f:
                        f.write(w.to_bytes(4, "little") + hh.to_bytes(4, "little") + data)
                    os.replace(path + ".tmp", path)
                    _media_push["art_ver"] += 1
                    ver = _media_push["art_ver"]
            except Exception as e:
                print("Kapak çubuğa gönderilemedi:", e)
        _media_push["cur_ver"] = ver
    payload = {"title": i.get("title") or "", "artist": i.get("artist") or "",
               "playing": bool(i.get("playing")), "art": _media_push.get("cur_ver", 0)}
    sig = (payload["title"], payload["artist"], payload["playing"], payload["art"], h)
    if sig == _media_push["sig"]:
        return
    _media_push["sig"] = sig
    raw = json.dumps(payload, ensure_ascii=False).encode("utf-8")
    buf = ctypes.create_string_buffer(raw, len(raw))
    cds = _MediaCopy(1, len(raw), ctypes.cast(buf, ctypes.c_void_p))
    res = ctypes.c_size_t()
    ctypes.windll.user32.SendMessageTimeoutW(h, 0x004A, 0, ctypes.byref(cds), 0x0002, 500, ctypes.byref(res))


def close_rust_bar():
    """Çubuk kendi Windows çubuğunu geri getirip kapanır."""
    h = rust_bar_window()
    if h:
        ctypes.windll.user32.PostMessageW(h, 0x0010, 0, 0)       # WM_CLOSE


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
    if _T_PROC:
        print(f"Python başladı: {_T_PY - _T_PROC:.2f} sn | Qt ve tema yüklendi: {time.time() - _T_PROC:.2f} sn")


def _process_start():
    """Sürecin oluşturulma zamanı (time.time() cinsinden), GetProcessTimes ile."""
    ft = [ctypes.c_ulonglong() for _ in range(4)]
    if not _k32.GetProcessTimes(ctypes.c_void_p(_k32.GetCurrentProcess()), *[ctypes.byref(x) for x in ft]):
        return None
    return ft[0].value / 1e7 - 11644473600          # FILETIME (1601'den 100 ns) -> Unix


_T_PROC = _process_start()


def since_start():
    """Süreç başlayalı kaç saniye oldu (açılış süresini ölçmek için)."""
    return f"{time.time() - _T_PROC:.2f} sn" if _T_PROC else "?"


def normal_priority():
    _k32.SetPriorityClass(ctypes.c_void_p(_k32.GetCurrentProcess()), 0x20)    # NORMAL_PRIORITY_CLASS


def load_prefs():
    d = T.load_json(PREFS_PATH, {})
    return d if isinstance(d, dict) else {}


def update_prefs(**kw):
    T.update_json(PREFS_PATH, **kw)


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
    if os.sep + "build_tmp" + os.sep in exe.lower():
        return                     # derleme klasöründeki deneme kopyası başlangıcı ele geçirmesin
    if _autostart_done == (on, exe):
        return
    _autostart_done = (on, exe)
    fast = os.path.join(os.path.dirname(exe), "DinamikAdaBaslat.exe")
    # .NET başlatıcı açılışta Python kadar yavaş yüklendi (7 sn): şimdilik doğrudan uygulama.
    task_exe = RUST_BAR if rust_mode() else exe      # açılışta önce çubuk, o adayı başlatır
    start_menu_shortcut()
    try:
        if on:
            existed, _ = _schtasks("/Query", "/TN", TASK_NAME)
            path = os.path.join(HERE, "_gorev.xml")
            with open(path, "w", encoding="utf-16") as f:
                f.write(_task_xml(task_exe))
            ok, msg = _schtasks("/Create", "/TN", TASK_NAME, "/XML", path, "/F")   # yol değiştiyse de günceller
            try:
                os.remove(path)
            except OSError:
                pass
            # Yedek: görev bir şekilde silinirse Run kaydı yine başlatır (Windows onu geç başlatır;
            # uygulama zaten açıksa --baslangic sessizce çıkar).
            _run_key(f'"{RUST_BAR}"' if rust_mode() else f'"{exe}" --baslangic')
            if ok:
                print("Başlangıç: Görev Zamanlayıcı", "(vardı)" if existed else "(YOKTU, yeniden oluşturuldu)",
                      "->", os.path.basename(task_exe), "+ yedek Run kaydı")
            else:
                print("Görev Zamanlayıcı kullanılamadı, yalnızca Run kaydı:", msg)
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


SETTINGS_TITLE = "Dinamik Ada Ayarları"


def focus_settings():
    """Ayarlar zaten açıksa öne getir (ikinci pencere açılmasın)."""
    u = ctypes.windll.user32
    h = u.FindWindowW(None, SETTINGS_TITLE)
    if not h:
        return False
    if u.IsIconic(h):
        u.ShowWindow(h, 9)                         # SW_RESTORE
    u.keybd_event(0x12, 0, 0, 0)                   # Alt: Windows'un ön plan kilidini aşar
    u.keybd_event(0x12, 0, 2, 0)
    u.SetForegroundWindow(h)
    return True


def start_menu_shortcut():
    """Başlat menüsünde 'Dinamik Ada': uygulama açıkken tıklanınca ayarları açar."""
    if not T.FROZEN or os.sep + "build_tmp" + os.sep in sys.executable.lower():
        return
    progs = os.path.join(os.environ.get("APPDATA", ""), "Microsoft", "Windows", "Start Menu", "Programs")
    lnk = os.path.join(progs, "Dinamik Ada.lnk")
    if os.path.exists(lnk):
        return
    # COM'u bu süreçte (arka plan thread'inde) kullanmak Qt'yi çökertebiliyor: ayrı, gizli bir işlemde yap.
    q = lambda v: "'" + v.replace("'", "''") + "'"
    ps = (f"$s=(New-Object -ComObject WScript.Shell).CreateShortcut({q(lnk)});"
          f"$s.TargetPath={q(sys.executable)};$s.WorkingDirectory={q(HERE)};"
          f"$s.Description='Dinamik Ada ayarları';$s.IconLocation={q(sys.executable + ',0')};$s.Save()")
    try:
        import subprocess
        r = subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", ps],
                           capture_output=True, text=True, creationflags=0x08000000, timeout=30)
        print("Başlat menüsü kısayolu", "oluşturuldu." if r.returncode == 0 else "oluşturulamadı: " + r.stderr[:200])
    except Exception as e:
        print("Başlat menüsü kısayolu oluşturulamadı:", e)


def run_settings():
    if focus_settings():
        return 0
    from PyQt6.QtGui import QFont
    from PyQt6.QtWidgets import QApplication
    import ada_ayarlari
    app = QApplication(sys.argv)
    app.setFont(QFont(T.ui_family(), 10))
    app.setWindowIcon(app_icon())
    win = ada_ayarlari.Ayarlar()
    win.show()
    if "--sayfa" in sys.argv[1:-1]:
        win.open_page(sys.argv[sys.argv.index("--sayfa") + 1])
    return app.exec()


def run_main():
    mutex = single_instance()
    if mutex is None:
        if "--baslangic" in sys.argv[1:]:          # açılışta ikinci kez başlatıldıysa sessiz kal
            return 0
        # Kullanıcı exe'ye / Başlat menüsündeki kısayola tıkladı: uygulama zaten açık, ayarları aç.
        print("Dinamik Ada zaten çalışıyor: ayarlar açılıyor.")
        normal_priority()
        return run_settings()
    from PyQt6.QtCore import QTimer
    from PyQt6.QtGui import QFont
    from PyQt6.QtWidgets import QApplication

    class _LazyG:
        """Eski Python görev çubuğu: Rust çubuk varken hiç yüklenmez (açılışta ~1,5 sn kazanç)."""
        def __getattr__(self, name):
            import gorev_cubugu
            return getattr(gorev_cubugu, name)

    G = _LazyG()
    print("Modüller yüklendi:", since_start())

    app = QApplication(sys.argv)
    app.setQuitOnLastWindowClosed(False)
    app.setFont(QFont(T.ui_family(), 10))
    app.setWindowIcon(app_icon())
    update_prefs(app_quit=None, taskbar_quit=None)
    print("QApplication hazır:", since_start())

    # Önce görev çubuğu (hafif), ada modülü (winrt, ağ, asyncio: ağır) hemen ardından.
    state = {"bar": None, "island": None, "mtime": None,
             "t0": __import__("time").monotonic(), "waited": False}

    def load_island():
        QApplication.processEvents()              # görev çubuğu önce ekrana çizilsin
        import island_qt as ISL
        island = ISL.Island()
        island.show()
        state["island"] = island
        if state["bar"] is not None:
            state["bar"].media = island.media
            state["bar"]._art_key = None
        print("Ada gösterildi:", since_start())
        normal_priority()                          # açılış bitti
        try:
            import ada_masaustu as M
            state["desk"] = M.DesktopClock(island)  # masaüstü saati (ayarlardan kapatılabilir)
        except Exception as e:
            print("Masaüstü saati açılamadı:", e)
        try:
            import ada_karsilama as K
            if K.needed():                         # ilk açılış: karşılama ekranı (bir kez)
                w = K.Welcome()
                state["welcome"] = w
                w.finished.connect(lambda: state.pop("welcome", None))
                QTimer.singleShot(400, w.show_centered)
        except Exception as e:
            print("Karşılama ekranı açılamadı:", e)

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
        if state.get("want_rust") and not state.get("session_end"):
            start_rust_bar()                       # çubuk çöktüyse ya da kapandıysa geri gelsin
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
        if rust_mode():
            state["want_rust"] = want
            if want:
                start_rust_bar()
            else:
                close_rust_bar()
            on = bool(d.get("autostart", True))
            if _autostart_done != (on, sys.executable):
                import threading
                threading.Thread(target=set_autostart, args=(on,), daemon=True).start()
            write_status(taskbar=bool(rust_bar_window()), started=datetime.now().isoformat(timespec="seconds"))
            return
        bar = state["bar"]
        state["pending"] = False
        if want and bar is None:
            if not shell_ready():
                state["pending"] = True                # bir sonraki saniye tekrar dene
                return
            isl = state["island"]
            print("Görev çubuğu kuruluyor:", since_start())
            state["bar"] = G.Taskbar(media=isl.media if isl else None, embedded=True)
            print("Görev çubuğu kuruldu:", since_start())
            state["bar"].on_first_paint = lambda: print("Görev çubuğu ekrana çizildi:", since_start())
            state["bar"].show()
            print("Görev çubuğu açıldı (", since_start(), "). Windows çubuğu gizli:", G._native_hidden,
                  "| bulunan Windows çubuğu:", len(G.native_bars()))
        elif not want and bar is not None:
            bar.shutdown()
            state["bar"] = None
            print("Görev çubuğu kapatıldı (ayar).")
        elif not want and bar is None and state.get("logged_off") is None:
            state["logged_off"] = True
            print("Görev çubuğu ayarlardan kapalı; yalnızca ada çalışıyor.")
        on = bool(d.get("autostart", True))
        if _autostart_done != (on, sys.executable):     # schtasks yavaş: çubuğun ilk çizimini bekletmesin
            import threading
            threading.Thread(target=set_autostart, args=(on,), daemon=True).start()
        write_status(taskbar=state["bar"] is not None, started=datetime.now().isoformat(timespec="seconds"))

    def on_session_end(*_):
        state["session_end"] = True               # Windows kapanıyor / oturum kapanıyor

    def on_quit():
        d = load_prefs()
        if rust_mode():
            # Windows kapanırken çubuk kendi karar verir (WM_ENDSESSION); elle kapatınca onu da kapat.
            if not state.get("session_end"):
                close_rust_bar()
            clear_status()
            return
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
    QTimer.singleShot(60, load_island)            # çubuk ekrana çizildikten sonra
    timer = QTimer()
    timer.timeout.connect(sync)
    timer.start(1000)
    media_timer = QTimer()
    if rust_mode():
        def media_tick():
            try:
                push_media(state["island"], app.primaryScreen().devicePixelRatio())
            except Exception as e:
                print("Medya çubuğa gönderilemedi:", e)
        media_timer.timeout.connect(media_tick)
        media_timer.start(300)
    code = app.exec()
    ctypes.windll.kernel32.CloseHandle(mutex)
    return code


if __name__ == "__main__":
    redirect_output()
    sys.exit(run_settings() if "--ayarlar" in sys.argv[1:] else run_main())
