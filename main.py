from __future__ import annotations
import json, os, sys, time, asyncio, threading, ctypes, subprocess, re, shutil
from pathlib import Path
from PySide6.QtQuickControls2 import QQuickStyle
from PySide6.QtCore import QObject, Signal, Slot, Property, QTimer, QUrl, QPoint
from PySide6.QtGui import QIcon, QGuiApplication
from PySide6.QtWidgets import QApplication, QSystemTrayIcon, QMenu, QColorDialog
from PySide6.QtGui import QAction
from PySide6.QtQml import QQmlApplicationEngine
from PySide6.QtQuick import QQuickWindow
try:
    import psutil
except Exception:
    psutil = None

APP_VERSION = "0.2.0"
APP_DIR = Path(os.getenv("APPDATA", str(Path.home()))) / "DynamicIslandRU"
DATA_FILE = APP_DIR / "data.json"

# Windows Global System Media Transport Controls (PyWinRT)
try:
    from winrt.windows.media.control import GlobalSystemMediaTransportControlsSessionManager as MediaSessionManager
except Exception as _winrt_exc:
    MediaSessionManager = None
    WINRT_ERROR = f"{type(_winrt_exc).__name__}: {_winrt_exc}"
else:
    WINRT_ERROR = ""

class AppBackend(QObject):
    changed = Signal()
    pageChanged = Signal()
    tasksChanged = Signal()
    islandOptionsChanged = Signal()
    mediaResultReady = Signal()
    mediaRefreshRequested = Signal()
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
        self._track_position_seconds = 0.0
        self._track_duration_seconds = 0.0
        self._track_position_timestamp = time.monotonic()
        self._display_mode = "app"
        self._island_window = None
        self._island_screen_name = str(self.data.get("island_screen_name", "") or "")
        self._screen_objects = []
        self._connected_screen_ids = set()
        self._media_session_id = None
        self._media_busy = False
        self._media_user_choice = False
        self._media_checked = False
        self._media_error = ""
        self._media_problems = []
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
        self._island_pinned = False
        self._island_hover = False
        self._island_color = "#4d9cff"
        self._island_opt_defaults = {"hover_expand": True, "show_title": True, "show_artist": False, "title_marquee": True,
                                     "show_metrics": False, "show_gpu": False, "dynamic_colors": True}
        saved_opts = self.data.get("qt_island_options", {})
        self._island_opts = {**self._island_opt_defaults, **{k: bool(v) for k, v in (saved_opts.items() if isinstance(saved_opts, dict) else []) if k in self._island_opt_defaults}}
        self._design_defaults = {"accent":"#4d9cff", "auto_accent":True, "island_width":430, "island_height":66, "island_top":12, "island_opacity":1.0, "animations":True}
        self._design = {**self._design_defaults, **self.data.get("qt_design", {})}
        self._design["island_width"] = max(340, min(720, int(self._design.get("island_width", 430))))
        self._design["island_height"] = max(56, min(160, int(self._design.get("island_height", 66))))
        self._design["island_top"] = max(0, min(160, int(self._design.get("island_top", 12))))
        self._design["island_opacity"] = max(0.35, min(1.0, float(self._design.get("island_opacity", 1.0))))
        self._gpu_busy = False
        self._nvidia_smi = shutil.which("nvidia-smi")
        self.gpuResult.connect(self._apply_gpu_stats)
        self._refresh_screens()
        gui_app = QGuiApplication.instance()
        if gui_app is not None:
            gui_app.screenAdded.connect(lambda *_: self._refresh_screens())
            gui_app.screenRemoved.connect(lambda *_: self._refresh_screens())
        # Результаты фоновых потоков возвращаются в основной поток только через сигналы:
        # QTimer.singleShot из обычного Python-потока не срабатывает (там нет цикла событий Qt).
        self.mediaResultReady.connect(self._applyMedia)
        self.mediaRefreshRequested.connect(self.refreshMedia)
        if self.autoAccent and self.mainBackground:
            self._derive_accent_from_background()
        self._derive_island_color()
        self._tick = QTimer(self); self._tick.setInterval(1000); self._tick.timeout.connect(self._on_tick); self._tick.start()
        self._media_timer = QTimer(self); self._media_timer.setInterval(2500); self._media_timer.timeout.connect(self.refreshMedia); self._media_timer.start()
        self._system_timer = QTimer(self); self._system_timer.setInterval(2500); self._system_timer.timeout.connect(self.refreshSystemStats); self._system_timer.start()
        self._fullscreen_timer = QTimer(self); self._fullscreen_timer.setInterval(1200); self._fullscreen_timer.timeout.connect(self.checkFullscreen); self._fullscreen_timer.start()
        if psutil:
            try: psutil.cpu_percent(interval=None)
            except Exception: pass
        QTimer.singleShot(300, self.refreshMedia)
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
    def _autostart_command(self):
        if getattr(sys, "frozen", False):
            return f'"{Path(sys.executable).resolve()}"'
        python_exe = Path(sys.executable).resolve()
        pythonw = python_exe.with_name("pythonw.exe")
        if pythonw.exists():
            python_exe = pythonw
        return f'"{python_exe}" "{Path(sys.argv[0]).resolve()}"'

    def _get_autostart_enabled(self):
        if os.name != "nt":
            return False
        try:
            import winreg
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\\Microsoft\\Windows\\CurrentVersion\\Run", 0, winreg.KEY_QUERY_VALUE) as key:
                value, _ = winreg.QueryValueEx(key, "DynamicIslandRU")
            return bool(value)
        except (OSError, ImportError):
            return False

    @Property(bool, notify=changed)
    def autoStart(self):
        return self._get_autostart_enabled()

    @Slot(bool)
    def setAutoStart(self, enabled):
        if os.name != "nt":
            self.statusChanged.emit("Автозапуск доступен только в Windows")
            return
        try:
            import winreg
            run_key = r"Software\\Microsoft\\Windows\\CurrentVersion\\Run"
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, run_key, 0, winreg.KEY_SET_VALUE) as key:
                if enabled:
                    winreg.SetValueEx(key, "DynamicIslandRU", 0, winreg.REG_SZ, self._autostart_command())
                else:
                    try:
                        winreg.DeleteValue(key, "DynamicIslandRU")
                    except FileNotFoundError:
                        pass
            self.changed.emit()
            self.statusChanged.emit("Автозапуск включён" if enabled else "Автозапуск отключён")
        except Exception as exc:
            self.statusChanged.emit(f"Не удалось изменить автозапуск: {exc}")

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
    @staticmethod
    def _format_media_time(seconds):
        seconds = max(0, int(seconds))
        hours, remainder = divmod(seconds, 3600)
        minutes, secs = divmod(remainder, 60)
        return f"{hours:02d}:{minutes:02d}:{secs:02d}" if hours else f"{minutes:02d}:{secs:02d}"
    @Property(str, notify=changed)
    def trackTime(self):
        if self._track_duration_seconds <= 0:
            return "--:-- / --:--"
        elapsed = self._track_position_seconds
        if self.trackPlaying:
            elapsed += max(0.0, time.monotonic() - self._track_position_timestamp)
        elapsed = min(elapsed, self._track_duration_seconds)
        remaining = max(0.0, self._track_duration_seconds - elapsed)
        return f"{self._format_media_time(elapsed)} / {self._format_media_time(remaining)}"
    @Property(bool, notify=changed)
    def focusRunning(self): return self._focus_running
    @Property(bool, notify=changed)
    def workRunning(self): return self._work_running
    @Property(int, notify=changed)
    def focusMinutes(self): return int(self._focus_total//60)
    @Property(str, notify=changed)
    def notes(self): return str(self.data.get("notes", ""))
    @Property(list, notify=tasksChanged)
    def tasks(self): return [{"text":str(t.get("text","")),"done":bool(t.get("done",False))} for t in self.data.get("tasks",[])]
    @Property(int, notify=tasksChanged)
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
    def displayMode(self): return self._display_mode
    @Property(list, notify=changed)
    def screenNames(self):
        return [f"{s.name() or 'Монитор'} · {s.geometry().width()}×{s.geometry().height()} · {(s.refreshRate() or 60.0):.0f} Гц" for s in self._screen_objects]
    @Property(int, notify=changed)
    def islandScreenIndex(self):
        for i, screen in enumerate(self._screen_objects):
            if screen.name() == self._island_screen_name:
                return i
        return 0
    @Property(float, notify=changed)
    def monitorRefreshRate(self):
        if not self._screen_objects:
            return 60.0
        return float(self._screen_objects[self.islandScreenIndex].refreshRate() or 60.0)

    @Slot(int, result=int)
    def animationDuration(self, base_ms):
        # Округляем длительность до целого числа кадров текущего монитора,
        # сохраняя исходную длительность анимации максимально близкой.
        rate = max(30.0, min(360.0, self.monitorRefreshRate))
        frames = max(1, round(max(1, int(base_ms)) * rate / 1000.0))
        return max(1, round(frames * 1000.0 / rate))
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
    def islandExpanded(self): return self._island_pinned or (self._island_hover and bool(self._island_opts.get("hover_expand", True)))
    @Property(bool, notify=changed)
    def islandPinned(self): return self._island_pinned
    @Property(str, notify=changed)
    def islandAccent(self): return self._island_color
    @Property("QVariantMap", notify=islandOptionsChanged)
    def islandOptions(self): return dict(self._island_opts)
    def _refresh_screens(self):
        self._screen_objects = list(QGuiApplication.screens())
        for screen in self._screen_objects:
            key = id(screen)
            if key not in self._connected_screen_ids:
                try:
                    screen.refreshRateChanged.connect(self._on_screen_refresh_changed)
                    self._connected_screen_ids.add(key)
                except Exception:
                    pass
        if self._island_window is not None and self._screen_objects:
            self._apply_island_screen()
        self.changed.emit()

    @Slot(float)
    def _on_screen_refresh_changed(self, _rate):
        self.changed.emit()

    @Slot(QObject)
    def attachIslandWindow(self, window):
        self._island_window = window
        try:
            window.screenChanged.connect(self._on_island_screen_changed)
        except Exception:
            pass
        self._apply_island_screen()

    def _apply_island_screen(self):
        if self._island_window is None or not self._screen_objects:
            return
        screen = self._screen_objects[self.islandScreenIndex]
        try:
            if self._island_window.screen() != screen:
                self._island_window.setScreen(screen)
            geometry = screen.availableGeometry()
            x = geometry.x() + max(0, (geometry.width() - self._island_window.width()) // 2)
            y = geometry.y() + self.islandTop
            self._island_window.setPosition(QPoint(x, y))
        except Exception as exc:
            self.statusChanged.emit(f"Не удалось переместить остров на монитор: {exc}")

    def _on_island_screen_changed(self, screen):
        if screen is None:
            return
        self._island_screen_name = screen.name()
        self.data["island_screen_name"] = self._island_screen_name
        self._save()
        self.changed.emit()

    @Slot(int)
    def setIslandScreen(self, index):
        if not 0 <= int(index) < len(self._screen_objects):
            return
        self._island_screen_name = self._screen_objects[int(index)].name()
        self.data["island_screen_name"] = self._island_screen_name
        self._save()
        self._apply_island_screen()
        self.changed.emit()

    @Slot()
    def showIsland(self):
        self._display_mode = "island"
        self._island_pinned = False
        self._island_hover = False
        self.changed.emit()

    @Slot()
    def showApplication(self):
        self._display_mode = "app"
        self.changed.emit()

    @Slot()
    def hideApplication(self):
        self._display_mode = "hidden"
        self.changed.emit()

    @Slot()
    def toggleIslandExpanded(self):
        # «+» закрепляет раскрытый остров, «−» снимает закрепление и сворачивает его.
        if self._island_pinned:
            self._island_pinned = False; self._island_hover = False
        else:
            self._island_pinned = True
        self.changed.emit()
    @Slot(bool)
    def setIslandHover(self, hovered):
        before = self.islandExpanded
        self._island_hover = bool(hovered)
        if self.islandExpanded != before: self.changed.emit()
    @Slot(str, bool)
    def setIslandOption(self, key, value):
        if key not in self._island_opt_defaults: return
        self._island_opts[key] = bool(value)
        if key == "hover_expand" and not value: self._island_hover = False
        self.data["qt_island_options"] = dict(self._island_opts); self._save()
        self.islandOptionsChanged.emit(); self.changed.emit()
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
        self._design = dict(self._design_defaults); self._island_pinned = False; self._island_hover = False
        self._island_opts = dict(self._island_opt_defaults)
        self.data.pop("qt_design", None); self.data.pop("qt_island_options", None); self._save()
        self.islandOptionsChanged.emit(); self.changed.emit()
    def _average_color(self, path):
        try:
            from PIL import Image
            local = QUrl(path).toLocalFile() if str(path).startswith("file:") else path
            with Image.open(local) as im:
                im.seek(0); im = im.convert("RGB"); im.thumbnail((64, 64))
                r, g, b = im.resize((1, 1)).getpixel((0, 0))
            mx, mn = max(r, g, b), min(r, g, b)
            if mx - mn < 22: return None
            k = 1.0 if mx >= 150 else 150 / max(mx, 1)
            r, g, b = [min(255, int(c * k)) for c in (r, g, b)]
            return "#%02x%02x%02x" % (r, g, b)
        except Exception:
            return None
    def _derive_island_color(self):
        path = self.data.get("qt_backgrounds", {}).get("island", "")
        color = self._average_color(path) if path else None
        self._island_color = color or "#4d9cff"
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
        try:
            if self._tray is not None: self._tray.hide()
        except Exception: pass
        try: self._save()
        except Exception: pass
        app = QApplication.instance()
        if app is not None:
            app.quit()
        # Запасной выход: если цикл событий не завершился (например, из-за фоновых потоков), закрываем процесс.
        QTimer.singleShot(2500, lambda: os._exit(0))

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
            self.data.setdefault("tasks",[]).append({"text":value,"done":False}); self._save(); self.tasksChanged.emit(); self.changed.emit()
    @Slot(int, bool)
    def setTaskDone(self, index, done):
        tasks=self.data.setdefault("tasks",[])
        if 0 <= index < len(tasks): tasks[index]["done"]=done; self._save(); self.tasksChanged.emit(); self.changed.emit()
    @Slot(int)
    def deleteTask(self, index):
        tasks=self.data.setdefault("tasks",[])
        if 0 <= index < len(tasks): del tasks[index]; self._save(); self.tasksChanged.emit(); self.changed.emit()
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
            if kind == "island": self._derive_island_color()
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

    @staticmethod
    def _is_yandex_music(app_id):
        v = (app_id or "").lower()
        return ("yandex" in v or "яндекс" in v or "ymusic" in v) and "browser" not in v

    def _friendly_app(self, app_id):
        v=(app_id or "").lower()
        if "yandex" in v or "яндекс" in v or "ymusic" in v:
            return "Яндекс Браузер" if "browser" in v else "Яндекс Музыка"
        for token,name in [("spotify","Spotify"),("msedge","Microsoft Edge"),("chrome","Google Chrome"),("firefox","Mozilla Firefox"),("opera","Opera"),("brave","Brave")]:
            if token in v: return name
        return (app_id or "Медиаплеер Windows").split("!")[-1]

    @Slot()
    def refreshMedia(self):
        if MediaSessionManager is None or self._media_busy or sys.platform != "win32": return
        self._media_busy=True
        def worker():
            try: result=asyncio.run(self._query_media())
            except Exception as e: result={"error":f"{type(e).__name__}: {e}","sessions":[],"current":None,"problems":[]}
            self._media_result=result
            self.mediaResultReady.emit()
        threading.Thread(target=worker,daemon=True,name="DIRU-MediaQuery").start()

    def _choose_session(self, rows, current_id):
        if not rows: return None
        if self._media_user_choice:
            picked=next((x for x in rows if x["id"]==self._media_session_id),None)
            if picked: return picked
        preferred=str(self.data.get("media_preferred","") or "")
        if preferred:
            fav=next((x for x in rows if x["id"]==preferred),None)
            if fav: return fav
        ym=[x for x in rows if self._is_yandex_music(x["id"])]
        return (next((x for x in ym if x["playing"]),None) or (ym[0] if ym else None)
                or next((x for x in rows if x["playing"]),None)
                or next((x for x in rows if x["id"]==current_id),None) or rows[0])

    async def _query_media(self):
        mgr=await MediaSessionManager.request_async()
        sessions=list(mgr.get_sessions() or []); rows=[]; problems=[]; current_id=None
        try:
            cur=mgr.get_current_session(); current_id=cur.source_app_user_model_id if cur else None
        except Exception: pass
        for session in sessions:
            appid="Приложение"
            try: appid=session.source_app_user_model_id or appid
            except Exception: pass
            title=""; artist=""; playing=False; stn="UNKNOWN"
            position_seconds=0.0; duration_seconds=0.0
            try:
                props=await session.try_get_media_properties_async()
                title=getattr(props,"title","") or ""
                artist=getattr(props,"artist","") or getattr(props,"album_artist","") or ""
            except Exception as e: problems.append(f"{appid}: {type(e).__name__}: {e}")
            try:
                timeline=session.get_timeline_properties()
                start_time=getattr(timeline,"start_time",None)
                end_time=getattr(timeline,"end_time",None)
                position=getattr(timeline,"position",None)
                start_seconds=start_time.total_seconds() if start_time is not None else 0.0
                end_seconds=end_time.total_seconds() if end_time is not None else 0.0
                position_seconds=max(0.0, position.total_seconds()-start_seconds) if position is not None else 0.0
                duration_seconds=max(0.0, end_seconds-start_seconds)
            except Exception:
                pass
            try:
                st=session.get_playback_info().playback_status
                stn=str(getattr(st,"name",st)).upper()
                try: playing=int(st)==4
                except Exception: playing="PLAYING" in stn
            except Exception as e: problems.append(f"{appid}: {type(e).__name__}: {e}")
            # Сеанс попадает в список, даже если метаданные недоступны: Яндекс Музыку можно выбрать вручную.
            rows.append({"id":appid,"app":self._friendly_app(appid),"title":title or "Без названия","artist":artist,"playing":playing,"status":stn,"position_seconds":position_seconds,"duration_seconds":duration_seconds})
        return {"sessions":rows,"current":self._choose_session(rows,current_id),"problems":problems}

    @Slot()
    def _applyMedia(self):
        self._media_busy=False; result=getattr(self,"_media_result",None) or {}
        self._media_checked=True; self._media_error=str(result.get("error","")); self._media_problems=list(result.get("problems",[]))
        self._media_sessions=result.get("sessions",[]); cur=result.get("current")
        if cur:
            self._media_session_id=cur["id"]; self._media_info={**cur,"app":self._friendly_app(cur["id"])}
            self._track_position_seconds=float(cur.get("position_seconds",0.0) or 0.0)
            self._track_duration_seconds=float(cur.get("duration_seconds",0.0) or 0.0)
            self._track_position_timestamp=time.monotonic()
        else:
            self._media_info={"title":"Нет активного трека","artist":"","app":"","playing":False}
            self._track_position_seconds=0.0; self._track_duration_seconds=0.0
            self._track_position_timestamp=time.monotonic()
        snapshot=(json.dumps(self._media_sessions,sort_keys=True,default=str),json.dumps(self._media_info,sort_keys=True,default=str),self._media_error,json.dumps(self._media_problems))
        if snapshot != getattr(self,"_media_snapshot",None):
            self._media_snapshot=snapshot; self.mediaChanged.emit()

    @Property(str, notify=mediaChanged)
    def trackSessionId(self): return str(self._media_info.get("id",""))
    @Property(str, notify=mediaChanged)
    def mediaPreferredId(self): return str(self.data.get("media_preferred","") or "")
    @Property(bool, notify=mediaChanged)
    def mediaAutoSelect(self): return not self._media_user_choice
    @Property(str, notify=mediaChanged)
    def mediaStatus(self):
        if sys.platform != "win32": return "Управление медиасеансами доступно только в Windows"
        if MediaSessionManager is None:
            return "Компонент WinRT не загружен (" + WINRT_ERROR + "). Запустите install.bat ещё раз; пока работают системные медиаклавиши."
        if self._media_error: return "Ошибка чтения медиасеансов: " + self._media_error + ". Запустите install.bat ещё раз."
        if not self._media_checked: return "Поиск медиасеансов…"
        if not self._media_sessions: return "Windows не видит медиасеансов. Запустите воспроизведение в Яндекс Музыке или другом плеере."
        text=f"Найдено медиасеансов: {len(self._media_sessions)}"
        if self._media_problems: text+=" · часть данных недоступна"
        return text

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
            except Exception as e: self.statusChanged.emit(f"Не удалось выполнить команду: {e}")
            self.mediaRefreshRequested.emit()
        threading.Thread(target=worker,daemon=True,name="DIRU-MediaControl").start()

    @Slot()
    def previousTrack(self): self._send_media_action("previous")
    @Slot()
    def togglePlayback(self): self._send_media_action("toggle")
    @Slot()
    def nextTrack(self): self._send_media_action("next")
    @Slot(str)
    def selectMediaSession(self, app_id):
        self._media_session_id=app_id; self._media_user_choice=True; self.mediaChanged.emit(); self.refreshMedia()
    @Slot(str)
    def rememberMediaSession(self, app_id):
        # Запоминает приложение как приоритетное: оно выбирается автоматически, пока присутствует в списке сеансов.
        self.data["media_preferred"]=str(app_id); self._media_session_id=str(app_id); self._media_user_choice=False
        self._save(); self.mediaChanged.emit(); self.refreshMedia(); self.statusChanged.emit("Приоритетный плеер сохранён")
    @Slot()
    def forgetPreferredMedia(self):
        self.data.pop("media_preferred",None); self._save(); self.mediaChanged.emit(); self.refreshMedia()
    @Slot()
    def autoSelectMedia(self):
        self._media_user_choice=False; self.mediaChanged.emit(); self.refreshMedia()

    def _setup_tray(self):
        if not QSystemTrayIcon.isSystemTrayAvailable(): return
        self._tray=QSystemTrayIcon(QIcon(str(Path(__file__).resolve().parent/"assets"/"Dynamic_Island_RU.ico")))
        menu=QMenu(); show=QAction("Показать Dynamic Island RU",menu); show.triggered.connect(lambda *_:self.visibilityRequested.emit(True)); menu.addAction(show)
        menu.addSeparator(); quit_action=QAction("Выход",menu); quit_action.triggered.connect(lambda *_:self.exitApplication()); menu.addAction(quit_action)
        self._tray_menu=menu; self._tray_actions=(show,quit_action)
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
        if kind == "island": self._derive_island_color()
        self._save(); self.changed.emit(); self.statusChanged.emit("Фон сброшен")

if __name__ == "__main__":
    app=QApplication(sys.argv); app.setApplicationName("Dynamic Island RU"); app.setApplicationVersion(APP_VERSION)
    icon=Path(__file__).resolve().parent/"assets"/"Dynamic_Island_RU.ico"
    if icon.exists(): app.setWindowIcon(QIcon(str(icon)))
    app.setQuitOnLastWindowClosed(False)  # выход выполняет exitApplication()
    QQuickStyle.setStyle("Basic")  # native Windows style ignores custom background/contentItem
    engine=QQmlApplicationEngine(); backend=AppBackend(); engine.rootContext().setContextProperty("backend",backend)
    qml=Path(__file__).resolve().parent/"qml"/"Main.qml"; engine.load(QUrl.fromLocalFile(str(qml)))
    if not engine.rootObjects(): sys.exit(1)
    root=engine.rootObjects()[0]
    def _on_visibility_requested(visible):
        if visible:
            backend.showApplication()
            QTimer.singleShot(0, lambda: (root.raise_(), root.requestActivate()))
        else:
            backend.hideApplication()
    backend.visibilityRequested.connect(_on_visibility_requested)
    app.aboutToQuit.connect(backend.stopGlobalHotkeys)
    sys.exit(app.exec())
