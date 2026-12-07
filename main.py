from __future__ import annotations
import json, os, sys, time, asyncio, threading, ctypes, subprocess, re, shutil
from pathlib import Path
from PySide6.QtCore import QObject, Signal, Slot, Property, QTimer, QUrl
from PySide6.QtGui import QIcon
from PySide6.QtWidgets import QApplication, QSystemTrayIcon, QMenu, QColorDialog
from PySide6.QtGui import QAction
from PySide6.QtQml import QQmlApplicationEngine
from PySide6.QtQuick import QQuickWindow
try:
    import psutil
except Exception:
    psutil = None

APP_VERSION = "0.1.0 Beta Fixed 3"
APP_DIR = Path(os.getenv("APPDATA", str(Path.home()))) / "DynamicIslandRU"
DATA_FILE = APP_DIR / "data.json"

# Windows Global System Media Transport Controls (PyWinRT)
try:
    from winrt.windows.media.control import GlobalSystemMediaTransportControlsSessionManager as MediaSessionManager
except Exception:
    MediaSessionManager = None

class AppBackend(QObject):
    changed = Signal()
    pageChanged = Signal()
    statusChanged = Signal(str)
    mediaChanged = Signal()
    visibilityRequested = Signal(bool)
    gpuResult = Signal(str, int, int)
    def __init__(self):
        super().__init__()
        self.data = self._load()
        self._focus_total = max(60, min(10800, int(self.data.get("focus_minutes", 25))*60))
        self._focus_left = self._focus_total
        self._focus_running = False
        self._work_seconds = 0
        self._work_running = False
        self._page = "Главная"
        self._media_sessions = []
        self._media_info = {"title":"Нет активного трека", "artist":"", "app":"", "playing":False}
        self._media_session_id = None
        self._media_busy = False
        self._closing = False
        self._tray = None
        self._hotkey_thread = None
        self._hotkey_thread_id = None
        self._hotkeys_enabled = bool(self.data.get("hotkeys_enabled", True))
        self._tray_enabled = bool(self.data.get("minimize_to_tray", True))
        self._hide_fullscreen = bool(self.data.get("hide_in_fullscreen", True))
        self._cpu_percent = 0.0; self._ram_percent = 0.0; self._ram_used = 0.0; self._ram_total = 0.0
        self._gpu_percent = -1; self._gpu_name = "GPU не определён"; self._gpu_temp = -1
        self._fullscreen_active = False; self._own_pid = os.getpid()
        self._island_expanded = False
        self._design_defaults = {"accent":"#4d9cff", "auto_accent":True, "island_width":430, "island_height":66, "island_top":12, "island_opacity":1.0, "animations":True}
        self._design = {**self._design_defaults, **self.data.get("qt_design", {})}
        self._design["island_width"] = max(340, min(720, int(self._design.get("island_width", 430))))
        self._design["island_height"] = max(56, min(160, int(self._design.get("island_height", 66))))
        self._design["island_top"] = max(0, min(160, int(self._design.get("island_top", 12))))
        self._design["island_opacity"] = max(0.35, min(1.0, float(self._design.get("island_opacity", 1.0))))
        self._gpu_busy = False
        self._nvidia_smi = shutil.which("nvidia-smi")
        self.gpuResult.connect(self._apply_gpu_stats)
        if self.autoAccent and self.mainBackground:
            self._derive_accent_from_background()
        self._tick = QTimer(self); self._tick.setInterval(1000); self._tick.timeout.connect(self._on_tick); self._tick.start()
        self._media_timer = QTimer(self); self._media_timer.setInterval(2500); self._media_timer.timeout.connect(self.refreshMedia); self._media_timer.start()
        self._system_timer = QTimer(self); self._system_timer.setInterval(2500); self._system_timer.timeout.connect(self.refreshSystemStats); self._system_timer.start()
        self._fullscreen_timer = QTimer(self); self._fullscreen_timer.setInterval(1200); self._fullscreen_timer.timeout.connect(self.checkFullscreen); self._fullscreen_timer.start()
        if psutil:
            try: psutil.cpu_percent(interval=None)
            except Exception: pass
        self._setup_tray()
        if self._hotkeys_enabled: self.startGlobalHotkeys()
    def _load(self):
        try:
            APP_DIR.mkdir(parents=True, exist_ok=True)
            if DATA_FILE.exists(): return json.loads(DATA_FILE.read_text(encoding="utf-8"))
        except Exception: pass
        return {"tasks": [], "notes": "", "focus_minutes": 25, "work_label": "Рабочая сессия"}
    def _save(self):
        APP_DIR.mkdir(parents=True, exist_ok=True)
        temporary = DATA_FILE.with_suffix(".json.tmp")
        temporary.write_text(json.dumps(self.data, ensure_ascii=False, indent=2), encoding="utf-8")
        temporary.replace(DATA_FILE)
    def _on_tick(self):
        if self._focus_running:
            self._focus_left = max(0, self._focus_left-1)
            if self._focus_left == 0: self._focus_running = False; self.statusChanged.emit("Сессия фокуса завершена")
        if self._work_running: self._work_seconds += 1
        self.changed.emit()
    def _fmt(self, sec): return f"{sec//3600:02d}:{(sec%3600)//60:02d}:{sec%60:02d}"
    @Property(str, notify=changed)
    def focusTime(self): return f"{self._focus_left//60:02d}:{self._focus_left%60:02d}"
    @Property(str, notify=changed)
    def workTime(self): return self._fmt(self._work_seconds)
    @Property(bool, notify=changed)
    def focusRunning(self): return self._focus_running
    @Property(bool, notify=changed)
    def workRunning(self): return self._work_running
    @Property(str, notify=changed)
    def notes(self): return str(self.data.get("notes", ""))
    @Property(list, notify=changed)
    def tasks(self): return [{"text":str(t.get("text","")),"done":bool(t.get("done",False))} for t in self.data.get("tasks",[])]
    @Property(int, notify=changed)
    def taskCount(self): return len(self.data.get("tasks",[]))
    @Property(str, notify=pageChanged)
    def page(self): return self._page
    @Property(float, notify=changed)
    def cpuPercent(self): return self._cpu_percent
    @Property(float, notify=changed)
    def ramPercent(self): return self._ram_percent
    @Property(str, notify=changed)
    def ramText(self): return f"{self._ram_used:.1f} / {self._ram_total:.1f} ГБ"
    @Property(int, notify=changed)
    def gpuPercent(self): return self._gpu_percent
    @Property(str, notify=changed)
    def gpuName(self): return self._gpu_name
    @Property(int, notify=changed)
    def gpuTemp(self): return self._gpu_temp
    @Property(bool, notify=changed)
    def fullscreenActive(self): return self._fullscreen_active
    @Property(bool, notify=changed)
    def hideFullscreen(self): return self._hide_fullscreen
    @Property(bool, notify=changed)
    def islandVisible(self): return not (self._hide_fullscreen and self._fullscreen_active)
    @Property(str, notify=changed)
    def accentColor(self): return str(self._design.get("accent", "#4d9cff"))
    @Property(bool, notify=changed)
    def autoAccent(self): return bool(self._design.get("auto_accent", True))
    @Property(int, notify=changed)
    def islandWidth(self): return int(self._design.get("island_width", 430))
    @Property(int, notify=changed)
    def islandHeight(self): return int(self._design.get("island_height", 66))
    @Property(int, notify=changed)
    def islandTop(self): return int(self._design.get("island_top", 12))
    @Property(float, notify=changed)
    def islandOpacity(self): return float(self._design.get("island_opacity", 1.0))
    @Property(bool, notify=changed)
    def animationsEnabled(self): return bool(self._design.get("animations", True))
    @Property(bool, notify=changed)
    def islandExpanded(self): return self._island_expanded
    @Slot()
    def toggleIslandExpanded(self):
        self._island_expanded = not self._island_expanded
        self.changed.emit()
    def _save_design(self):
        self.data["qt_design"] = dict(self._design)
        self._save()
        self.changed.emit()
    @Slot(str)
    def setAccentColor(self, color):
        if not re.fullmatch(r"#[0-9a-fA-F]{6}", str(color)): return
        self._design["accent"] = str(color).lower(); self._design["auto_accent"] = False; self._save_design()
    @Slot(bool)
    def setAutoAccent(self, enabled):
        self._design["auto_accent"] = bool(enabled)
        if enabled:
            self._derive_accent_from_background()
        self._save_design()
    @Slot(int, int)
    def setIslandSize(self, width, height):
        self._design["island_width"] = max(340, min(720, int(width)))
        self._design["island_height"] = max(56, min(160, int(height)))
        self._save_design()
    @Slot(int)
    def setIslandTop(self, value):
        self._design["island_top"] = max(0, min(160, int(value))); self._save_design()
    @Slot(float)
    def setIslandOpacity(self, value):
        self._design["island_opacity"] = max(0.35, min(1.0, float(value))); self._save_design()
    @Slot(bool)
    def setAnimationsEnabled(self, enabled):
        self._design["animations"] = bool(enabled); self._save_design()
    @Slot()
    def chooseAccentColor(self):
        from PySide6.QtGui import QColor
        chosen = QColorDialog.getColor(QColor(self.accentColor), None, "Цвет акцента")
        if chosen.isValid(): self.setAccentColor(chosen.name())
    @Slot()
    def resetDesign(self):
        self._design = dict(self._design_defaults); self._island_expanded = False
        self.data.pop("qt_design", None); self._save(); self.changed.emit()
    def _derive_accent_from_background(self):
        if not self._design.get("auto_accent", True): return
        path = self.data.get("qt_backgrounds", {}).get("main", "")
        try:
            from PIL import Image
            local = QUrl(path).toLocalFile() if str(path).startswith("file:") else path
            with Image.open(local) as im:
                im.seek(0); im = im.convert("RGB"); im.thumbnail((64, 64))
                r, g, b = im.resize((1, 1)).getpixel((0, 0))
                # Slightly increase saturation/brightness for readable UI accents.
                mx, mn = max(r,g,b), min(r,g,b)
                if mx - mn < 22: r,g,b = (70, 155, 245)
                self._design["accent"] = "#%02x%02x%02x" % (r,g,b)
        except Exception: pass
    @Slot(bool)
    def setHideFullscreen(self, enabled):
        self._hide_fullscreen=bool(enabled); self.data["hide_in_fullscreen"]=self._hide_fullscreen; self._save(); self.changed.emit()
    @Slot()
    def exitApplication(self):
        # Closing the main window is an actual exit; the island is a separate Qt window.
        self._closing = True
        self.stopGlobalHotkeys()
        app = QApplication.instance()
        if app is not None:
            app.quit()

    @Slot(str)
    def navigate(self, page):
        allowed_pages = {"Главная", "Задачи", "Заметки", "Фокус", "Музыка", "Календарь", "Система", "Настройки"}
        if page not in allowed_pages:
            return
        if self._page == page:
            return
        self._page = page
        self.pageChanged.emit()
        self.changed.emit()
    @Slot(str)
    def addTask(self, value):
        value=value.strip()
        if value:
            self.data.setdefault("tasks",[]).append({"text":value,"done":False}); self._save(); self.changed.emit()
    @Slot(int, bool)
    def setTaskDone(self, index, done):
        tasks=self.data.setdefault("tasks",[])
        if 0 <= index < len(tasks): tasks[index]["done"]=done; self._save(); self.changed.emit()
    @Slot(int)
    def deleteTask(self, index):
        tasks=self.data.setdefault("tasks",[])
        if 0 <= index < len(tasks): del tasks[index]; self._save(); self.changed.emit()
    @Slot(str)
    def saveNotes(self, value): self.data["notes"]=value; self._save(); self.changed.emit()
    @Slot()
    def toggleFocus(self):
        if self._focus_left <= 0: self._focus_left=self._focus_total
        self._focus_running=not self._focus_running; self.changed.emit()
    @Slot()
    def resetFocus(self): self._focus_running=False; self._focus_left=self._focus_total; self.changed.emit()
    @Slot(int)
    def setFocusMinutes(self, minutes):
        minutes=max(1,min(180,int(minutes))); self.data["focus_minutes"]=minutes; self._focus_total=minutes*60; self._focus_left=self._focus_total; self._focus_running=False; self._save(); self.changed.emit()
    @Slot()
    def toggleWork(self): self._work_running=not self._work_running; self.changed.emit()
    @Slot()
    def resetWork(self): self._work_running=False; self._work_seconds=0; self.changed.emit()
    @Slot(str)
    def setBackground(self, kind):
        # QML stores a local file URL; persist it in the existing settings file.
        from PySide6.QtWidgets import QFileDialog
        path,_=QFileDialog.getOpenFileName(None,"Выбрать фон",str(Path.home()),"Изображения (*.png *.jpg *.jpeg *.webp *.gif)")
        if path:
            self.data.setdefault("qt_backgrounds",{})[kind]=QUrl.fromLocalFile(path).toString()
            if kind == "main" and self.autoAccent: self._derive_accent_from_background()
            self._save(); self.changed.emit(); self.statusChanged.emit("Фон сохранён")
    @Property(str, notify=mediaChanged)
    def trackTitle(self): return self._media_info.get("title", "Нет активного трека")
    @Property(str, notify=mediaChanged)
    def trackArtist(self): return self._media_info.get("artist", "")
    @Property(str, notify=mediaChanged)
    def trackApp(self): return self._media_info.get("app", "")
    @Property(bool, notify=mediaChanged)
    def trackPlaying(self): return bool(self._media_info.get("playing", False))
    @Property(list, notify=mediaChanged)
    def mediaSessions(self): return [{"id":x["id"],"title":x["title"],"artist":x["artist"],"playing":x["playing"]} for x in self._media_sessions]
    @Property(bool, notify=changed)
    def hotkeysEnabled(self): return self._hotkeys_enabled
    @Property(bool, notify=changed)
    def trayEnabled(self): return self._tray_enabled and self._tray is not None

    @Slot()
    def refreshSystemStats(self):
        if psutil:
            try:
                self._cpu_percent=float(psutil.cpu_percent(interval=None))
                vm=psutil.virtual_memory(); self._ram_percent=float(vm.percent)
                self._ram_used=vm.used/(1024**3); self._ram_total=vm.total/(1024**3)
            except Exception: pass
        # NVIDIA polling is isolated from the GUI thread; missing utility is not retried.
        if self._nvidia_smi and not self._gpu_busy:
            self._gpu_busy = True
            def query_gpu():
                name, usage, temp = "NVIDIA GPU", -1, -1
                try:
                    cp = subprocess.run([self._nvidia_smi, "--query-gpu=name,utilization.gpu,temperature.gpu", "--format=csv,noheader,nounits"], capture_output=True, text=True, timeout=2.0, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
                    if cp.returncode == 0 and cp.stdout.strip():
                        parts = [x.strip() for x in cp.stdout.splitlines()[0].split(",")]
                        name = parts[0]
                        usage = int(float(parts[1])) if len(parts) > 1 and parts[1] not in ("[N/A]", "N/A") else -1
                        temp = int(float(parts[2])) if len(parts) > 2 and parts[2] not in ("[N/A]", "N/A") else -1
                except Exception:
                    name = "NVIDIA: данные недоступны"
                self.gpuResult.emit(name, usage, temp)
            threading.Thread(target=query_gpu, daemon=True, name="DIRU-GPUQuery").start()
        elif not self._nvidia_smi and self._gpu_percent < 0:
            self._gpu_name = "GPU: источник NVIDIA не найден"
        self.changed.emit()

    @Slot(str, int, int)
    def _apply_gpu_stats(self, name, usage, temp):
        self._gpu_busy = False
        self._gpu_name, self._gpu_percent, self._gpu_temp = name, usage, temp
        self.changed.emit()

    def checkFullscreen(self):
        if sys.platform != "win32": return
        try:
            user32=ctypes.windll.user32; kernel32=ctypes.windll.kernel32
            class RECT(ctypes.Structure):
                _fields_=[("left",ctypes.c_long),("top",ctypes.c_long),("right",ctypes.c_long),("bottom",ctypes.c_long)]
            class MONITORINFO(ctypes.Structure):
                _fields_=[("cbSize",ctypes.c_ulong),("rcMonitor",RECT),("rcWork",RECT),("dwFlags",ctypes.c_ulong)]
            foreground=user32.GetForegroundWindow()
            if not foreground or not user32.IsWindowVisible(foreground): active=False
            else:
                pid=ctypes.c_ulong(); user32.GetWindowThreadProcessId(foreground,ctypes.byref(pid))
                rect=RECT(); user32.GetWindowRect(foreground,ctypes.byref(rect))
                mon=user32.MonitorFromWindow(foreground,2); mi=MONITORINFO(); mi.cbSize=ctypes.sizeof(MONITORINFO); user32.GetMonitorInfoW(mon,ctypes.byref(mi))
                a,b=rect,mi.rcMonitor
                covers=(a.left<=b.left+2 and a.top<=b.top+2 and a.right>=b.right-2 and a.bottom>=b.bottom-2)
                active=bool(covers and int(pid.value)!=self._own_pid)
            if active != self._fullscreen_active:
                self._fullscreen_active=active; self.changed.emit()
        except Exception: pass

    def _friendly_app(self, app_id):
        v=(app_id or "").lower()
        for token,name in [("yandex","Яндекс Музыка"),("spotify","Spotify"),("msedge","Microsoft Edge"),("chrome","Google Chrome"),("firefox","Mozilla Firefox"),("opera","Opera"),("brave","Brave")]:
            if token in v: return name
        return (app_id or "Медиаплеер Windows").split("!")[-1]

    @Slot()
    def refreshMedia(self):
        if MediaSessionManager is None or self._media_busy or sys.platform != "win32": return
        self._media_busy=True
        def worker():
            try: result=asyncio.run(self._query_media())
            except Exception as e: result={"error":str(e),"sessions":[],"current":None}
            self._media_result=result
            QTimer.singleShot(0, self._applyMedia)
        threading.Thread(target=worker,daemon=True,name="DIRU-MediaQuery").start()

    async def _query_media(self):
        mgr=await MediaSessionManager.request_async(); sessions=list(mgr.get_sessions() or []); rows=[]; current_id=None
        try:
            cur=mgr.get_current_session(); current_id=cur.source_app_user_model_id if cur else None
        except Exception: pass
        for session in sessions:
            try:
                props=await session.try_get_media_properties_async(); playback=session.get_playback_info(); st=getattr(playback,"playback_status",None); stn=getattr(st,"name",str(st)).upper(); appid=session.source_app_user_model_id or "Приложение"
                rows.append({"id":appid,"title":getattr(props,"title","") or "Без названия","artist":getattr(props,"artist","") or getattr(props,"album_artist",""),"playing":"PLAYING" in stn or stn.endswith(".4"),"status":stn})
            except Exception: continue
        y=[x for x in rows if any(t in x["id"].lower() for t in ("yandex","music.yandex","ru.yandex"))]
        chosen=next((x for x in y if x["playing"]),None) or (y[0] if y else None)
        if chosen is None: chosen=next((x for x in rows if x["id"]==self._media_session_id),None)
        if chosen is None: chosen=next((x for x in rows if x["playing"]),None)
        if chosen is None: chosen=next((x for x in rows if x["id"]==current_id),None)
        if chosen is None and rows: chosen=rows[0]
        return {"sessions":rows,"current":chosen}

    @Slot()
    def _applyMedia(self):
        self._media_busy=False; result=getattr(self,"_media_result",{}); self._media_sessions=result.get("sessions",[]); cur=result.get("current")
        if cur:
            self._media_session_id=cur["id"]; self._media_info={**cur,"app":self._friendly_app(cur["id"])}
        else: self._media_info={"title":"Нет активного трека","artist":"","app":"","playing":False}
        self.mediaChanged.emit()

    def _send_media_action(self, action):
        if MediaSessionManager is None or sys.platform != "win32":
            if sys.platform == "win32":
                vk={"toggle":0xB3,"next":0xB0,"previous":0xB1}[action]
                try: ctypes.windll.user32.keybd_event(vk,0,0,0); ctypes.windll.user32.keybd_event(vk,0,2,0)
                except Exception as e: self.statusChanged.emit(f"Медиаклавиши недоступны: {e}")
            else: self.statusChanged.emit("Управление медиасеансами доступно в Windows")
            return
        def worker():
            async def run_action():
                mgr=await MediaSessionManager.request_async(); sessions=list(mgr.get_sessions() or [])
                target=next((x for x in sessions if x.source_app_user_model_id==self._media_session_id),None) or mgr.get_current_session()
                if target:
                    method={"toggle":"try_toggle_play_pause_async","next":"try_skip_next_async","previous":"try_skip_previous_async"}[action]
                    await getattr(target,method)()
            try: asyncio.run(run_action())
            except Exception as e: QTimer.singleShot(0,lambda:self.statusChanged.emit(f"Не удалось выполнить команду: {e}"))
            QTimer.singleShot(0,self.refreshMedia)
        threading.Thread(target=worker,daemon=True,name="DIRU-MediaControl").start()

    @Slot()
    def previousTrack(self): self._send_media_action("previous")
    @Slot()
    def togglePlayback(self): self._send_media_action("toggle")
    @Slot()
    def nextTrack(self): self._send_media_action("next")
    @Slot(str)
    def selectMediaSession(self, app_id):
        self._media_session_id=app_id; self.refreshMedia()

    def _setup_tray(self):
        if not QSystemTrayIcon.isSystemTrayAvailable(): return
        self._tray=QSystemTrayIcon(QIcon(str(Path(__file__).resolve().parent/"assets"/"Dynamic_Island_RU.ico")))
        menu=QMenu(); show=QAction("Показать Dynamic Island RU",menu); show.triggered.connect(lambda:self.visibilityRequested.emit(True)); menu.addAction(show)
        menu.addSeparator(); quit_action=QAction("Выход",menu); quit_action.triggered.connect(self.exitApplication); menu.addAction(quit_action)
        self._tray.setContextMenu(menu); self._tray.setToolTip(f"Dynamic Island RU {APP_VERSION}"); self._tray.activated.connect(lambda reason:self.visibilityRequested.emit(True) if reason in (QSystemTrayIcon.Trigger,QSystemTrayIcon.DoubleClick) else None); self._tray.show()

    @Slot()
    def hideToTray(self):
        if self._tray_enabled and self._tray:
            self.visibilityRequested.emit(False)
            self.statusChanged.emit("Приложение свёрнуто в системный трей")

    @Slot(bool)
    def setTrayEnabled(self, enabled):
        self._tray_enabled=bool(enabled); self.data["minimize_to_tray"]=self._tray_enabled; self._save(); self.changed.emit()

    @Slot(bool)
    def setHotkeysEnabled(self, enabled):
        self._hotkeys_enabled=bool(enabled); self.data["hotkeys_enabled"]=self._hotkeys_enabled; self._save()
        if self._hotkeys_enabled: self.startGlobalHotkeys()
        else: self.stopGlobalHotkeys()
        self.changed.emit()

    def startGlobalHotkeys(self):
        if sys.platform!="win32" or (self._hotkey_thread and self._hotkey_thread.is_alive()): return
        def loop():
            user32=ctypes.windll.user32; kernel32=ctypes.windll.kernel32; self._hotkey_thread_id=kernel32.GetCurrentThreadId()
            MOD_ALT=0x0001; MOD_CONTROL=0x0002
            registered=[]
            for ident,vk in [(1,0x25),(2,0x20),(3,0x27)]:
                if user32.RegisterHotKey(None,ident,MOD_ALT|MOD_CONTROL,vk): registered.append(ident)
            msg=ctypes.wintypes.MSG()
            while user32.GetMessageW(ctypes.byref(msg),None,0,0)>0:
                if msg.message==0x0312:
                    {1:self.previousTrack,2:self.togglePlayback,3:self.nextTrack}.get(int(msg.wParam),lambda:None)()
            for ident in registered: user32.UnregisterHotKey(None,ident)
        import ctypes.wintypes
        self._hotkey_thread=threading.Thread(target=loop,daemon=True,name="DIRU-Hotkeys"); self._hotkey_thread.start()

    def stopGlobalHotkeys(self):
        if sys.platform=="win32" and self._hotkey_thread_id:
            try: ctypes.windll.user32.PostThreadMessageW(self._hotkey_thread_id,0x0012,0,0)
            except Exception: pass
        self._hotkey_thread=None; self._hotkey_thread_id=None
    @Property(str, notify=changed)
    def mainBackground(self): return self.data.get("qt_backgrounds",{}).get("main","")
    @Property(str, notify=changed)
    def islandBackground(self): return self.data.get("qt_backgrounds",{}).get("island","")
    @Slot(str)
    def clearBackground(self, kind):
        self.data.setdefault("qt_backgrounds", {}).pop(kind, None)
        if kind == "main" and self.autoAccent: self._design["accent"] = self._design_defaults["accent"]
        self._save(); self.changed.emit(); self.statusChanged.emit("Фон сброшен")

if __name__ == "__main__":
    app=QApplication(sys.argv); app.setApplicationName("Dynamic Island RU"); app.setApplicationVersion(APP_VERSION)
    icon=Path(__file__).resolve().parent/"assets"/"Dynamic_Island_RU.ico"
    if icon.exists(): app.setWindowIcon(QIcon(str(icon)))
    engine=QQmlApplicationEngine(); backend=AppBackend(); engine.rootContext().setContextProperty("backend",backend)
    qml=Path(__file__).resolve().parent/"qml"/"Main.qml"; engine.load(QUrl.fromLocalFile(str(qml)))
    if not engine.rootObjects(): sys.exit(1)
    root=engine.rootObjects()[0]
    backend.visibilityRequested.connect(lambda visible: root.setVisible(visible))
    app.aboutToQuit.connect(backend.stopGlobalHotkeys)
    sys.exit(app.exec())
