//! Dedicated Win32 host for the native Direct2D island.
//!
//! The HWND, message loop and all Direct2D/DirectComposition objects are owned
//! by one worker thread. The application communicates with it only through
//! plain Rust snapshots and channel events; COM interfaces never cross threads.

#![cfg(windows)]

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::{
        mpsc::{self, Receiver, Sender, TryRecvError},
        Arc, RwLock,
    },
    thread::{self, JoinHandle},
    time::Instant,
};

use windows::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{GetDC, GetDeviceCaps, ReleaseDC, HBRUSH, MONITORINFO, MONITOR_DEFAULTTONEAREST, MonitorFromWindow, GetMonitorInfoW, VREFRESH},
        System::{Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED}, LibraryLoader::GetModuleHandleW},
        UI::HiDpi::GetDpiForWindow,
        UI::WindowsAndMessaging::{
            MINMAXINFO,
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, GetWindowRect, GetClientRect, GetForegroundWindow,
            GetSystemMetrics, LoadCursorW, PostQuitMessage, RegisterClassW, SetTimer,
            SetWindowPos, ShowWindow, TranslateMessage, WNDCLASSW, CS_HREDRAW, CS_VREDRAW,
            IDC_ARROW, MSG, SW_HIDE, SW_SHOWNA, HTCAPTION, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
            SM_CXSCREEN, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ERASEBKGND, WM_MOVE, WM_NCHITTEST,
            WM_LBUTTONUP, WM_MOUSEWHEEL, WM_SIZE, WM_TIMER, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            HTLEFT, HTRIGHT, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
            HWND_TOPMOST,
        },
    },
};

use crate::native_renderer::{ArtworkRun, DrawRect, GlassStyle, NativeGlassRenderer, TextRun};

const WINDOW_CLASS: PCWSTR = w!("DynamicIslandRU.NativeIsland.0.2");
const TIMER_ID: usize = 1;
const FALLBACK_FRAME_INTERVAL_MS: u32 = 16;

use windows::core::PCWSTR;

#[derive(Clone, Debug)]
pub struct NativeIslandSnapshot {
    pub glass: GlassStyle,
    pub visible: bool,
    pub position: Option<[i32; 2]>,
    pub mode: NativeIslandMode,
    /// Additional logical pixels reserved below the island for a notification toast.
    pub toast_height: i32,
    pub ui_scale: f32,
    pub font_scale: f32,
    pub force_monospace: bool,
    pub artwork: Option<ArtworkRun>,
    pub text_runs: Vec<TextRun>,
    pub shapes: Vec<DrawRect>,
    pub hit_targets: Vec<HitTarget>,
}

impl Default for NativeIslandSnapshot {
    fn default() -> Self {
        Self {
            glass: GlassStyle::default(),
            visible: false,
            position: None,
            mode: NativeIslandMode::Full,
            toast_height: 0,
            ui_scale: 1.0,
            font_scale: 1.0,
            force_monospace: false,
            artwork: None,
            text_runs: Vec::new(),
            shapes: Vec::new(),
            hit_targets: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum NativeIslandEvent {
    ToggleExpanded,
    Action(NativeIslandAction),
    CloseRequested,
    DisplayChanged,
    Moved { x: i32, y: i32 },
    RendererFailed(String),
    RendererRecovered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NativeIslandMode {
    Minimal,
    Compact,
    CompactExpanded,
    Full,
}

impl NativeIslandMode {
    fn dimensions(self) -> (i32, i32) {
        match self {
            Self::Minimal => (190, 48),
            Self::Compact => (460, 96),
            Self::CompactExpanded => (460, 244),
            Self::Full => (660, 296),
        }
    }
}

#[derive(Clone, Debug)]
pub enum NativeIslandAction {
    ToggleExpanded,
    SetMode(NativeIslandMode),
    ReturnToApp,
    TogglePlayback,
    PreviousTrack,
    NextTrack,
    WidgetPage(NativeIslandMode, i32),
    FocusToggle,
    FocusReset,
    SelectTab(String),
    AddTab,
    RemoveTab(String),
    DismissNotificationToast,
    ScrollTab(i32),
}

#[derive(Clone, Debug)]
pub struct HitTarget {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub action: NativeIslandAction,
}

enum WindowCommand {
    Show,
    Hide,
    SetMode(NativeIslandMode),
    Shutdown,
}

pub struct NativeIslandWindow {
    commands: Sender<WindowCommand>,
    snapshot: Arc<RwLock<Arc<NativeIslandSnapshot>>>,
    events: Receiver<NativeIslandEvent>,
    worker: Option<JoinHandle<()>>,
}

impl NativeIslandWindow {
    pub fn spawn(initial: NativeIslandSnapshot) -> Result<Self, String> {
        let snapshot = Arc::new(RwLock::new(Arc::new(initial)));
        let thread_snapshot = Arc::clone(&snapshot);
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();

        let worker = thread::Builder::new()
            .name("dynamic-island-native-window".to_owned())
            .spawn(move || {
                let result = run_window(thread_snapshot, command_rx, event_tx, ready_tx.clone());
                if let Err(error) = result {
                    let _ = ready_tx.send(Err(error.clone()));
                }
            })
            .map_err(|error| format!("Не удалось создать поток острова: {error}"))?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                commands: command_tx,
                snapshot,
                events: event_rx,
                worker: Some(worker),
            }),
            Ok(Err(error)) => {
                let _ = worker.join();
                Err(error)
            }
            Err(error) => {
                let _ = worker.join();
                Err(format!("Поток острова завершился при запуске: {error}"))
            }
        }
    }

    pub fn update(&self, snapshot: NativeIslandSnapshot) {
        if let Ok(mut current) = self.snapshot.write() {
            *current = Arc::new(snapshot);
        }
    }

    pub fn show(&self) {
        let _ = self.commands.send(WindowCommand::Show);
    }

    pub fn hide(&self) {
        let _ = self.commands.send(WindowCommand::Hide);
    }

    pub fn set_mode(&self, mode: NativeIslandMode) {
        let _ = self.commands.send(WindowCommand::SetMode(mode));
    }

    pub fn try_recv_event(&self) -> Option<NativeIslandEvent> {
        self.events.try_recv().ok()
    }
}

impl Drop for NativeIslandWindow {
    fn drop(&mut self) {
        let _ = self.commands.send(WindowCommand::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

thread_local! {
    static RENDERER: RefCell<Option<NativeGlassRenderer>> = const { RefCell::new(None) };
    static COMMANDS: RefCell<Option<Receiver<WindowCommand>>> = const { RefCell::new(None) };
    static EVENTS: RefCell<Option<Sender<NativeIslandEvent>>> = const { RefCell::new(None) };
    static SNAPSHOT: RefCell<Option<Arc<RwLock<Arc<NativeIslandSnapshot>>>>> = const { RefCell::new(None) };
    static STARTED_AT: Instant = Instant::now();
    static DPI_SCALE: Cell<f32> = const { Cell::new(1.0) };
    static LAST_RECREATE_ATTEMPT: RefCell<Option<Instant>> = const { RefCell::new(None) };
    static WINDOW_ANIMATION: RefCell<Option<WindowAnimation>> = const { RefCell::new(None) };
    static CUSTOM_SIZES: RefCell<HashMap<NativeIslandMode, (i32, i32)>> = RefCell::new(load_custom_sizes());
    static USER_RESIZING: Cell<bool> = const { Cell::new(false) };
}

fn dimensions_for(mode: NativeIslandMode) -> (i32, i32) {
    CUSTOM_SIZES.with(|sizes| sizes.borrow().get(&mode).copied().unwrap_or_else(|| mode.dimensions()))
}

fn custom_sizes_path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|root| std::path::PathBuf::from(root).join("DynamicIslandRU-Rust-Beta").join("island_sizes.json"))
}

fn load_custom_sizes() -> HashMap<NativeIslandMode, (i32, i32)> {
    let Some(path) = custom_sizes_path() else { return HashMap::new(); };
    let Ok(data) = std::fs::read_to_string(path) else { return HashMap::new(); };
    let Ok(raw) = serde_json::from_str::<HashMap<String, [i32; 2]>>(&data) else { return HashMap::new(); };
    raw.into_iter().filter_map(|(key, value)| {
        let mode = match key.as_str() { "minimal" => NativeIslandMode::Minimal, "compact" => NativeIslandMode::Compact, "compact_expanded" => NativeIslandMode::CompactExpanded, "full" => NativeIslandMode::Full, _ => return None };
        let (min_w, min_h) = match mode { NativeIslandMode::Minimal => (150, 40), NativeIslandMode::Compact => (300, 72), NativeIslandMode::CompactExpanded => (340, 150), NativeIslandMode::Full => (420, 190) };
        Some((mode, (value[0].clamp(min_w, 1100), value[1].clamp(min_h, 700))))
    }).collect()
}

fn save_custom_sizes() {
    let Some(path) = custom_sizes_path() else { return; };
    if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
    let data = CUSTOM_SIZES.with(|sizes| {
        let map: HashMap<&str, [i32; 2]> = sizes.borrow().iter().map(|(mode, (w, h))| {
            let key = match mode { NativeIslandMode::Minimal => "minimal", NativeIslandMode::Compact => "compact", NativeIslandMode::CompactExpanded => "compact_expanded", NativeIslandMode::Full => "full" }; (key, [*w, *h])
        }).collect(); serde_json::to_vec_pretty(&map).ok()
    });
    if let Some(data) = data { let temp = path.with_extension("json.tmp"); if std::fs::write(&temp, data).is_ok() { let _ = std::fs::rename(temp, path); } }
}

fn run_window(
    snapshot: Arc<RwLock<Arc<NativeIslandSnapshot>>>,
    commands: Receiver<WindowCommand>,
    events: Sender<NativeIslandEvent>,
    ready: Sender<Result<(), String>>,
) -> Result<(), String> {
    let _com_apartment = ComApartment::initialize()?;
    COMMANDS.with(|slot| *slot.borrow_mut() = Some(commands));
    EVENTS.with(|slot| *slot.borrow_mut() = Some(events));
    SNAPSHOT.with(|slot| *slot.borrow_mut() = Some(Arc::clone(&snapshot)));

    unsafe {
        let instance = GetModuleHandleW(None)
            .map_err(|error| format!("GetModuleHandleW: {error}"))?;
        let cursor = LoadCursorW(None, IDC_ARROW)
            .map_err(|error| format!("LoadCursorW: {error}"))?;

        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            hCursor: cursor,
            hbrBackground: HBRUSH::default(),
            lpszClassName: WINDOW_CLASS,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err("RegisterClassW не зарегистрировал класс окна".to_owned());
        }

        let initial_mode = snapshot.read().map(|state| state.mode).unwrap_or(NativeIslandMode::Full);
        let (window_width, window_height) = dimensions_for(initial_mode);
        let initial_ui_scale = snapshot.read().map(|state| state.ui_scale.clamp(0.8, 1.2)).unwrap_or(1.0);
        let screen_width = GetSystemMetrics(SM_CXSCREEN).max(window_width);
        let saved_position = snapshot.read().ok().and_then(|state| state.position);
        let x = saved_position.map(|position| position[0]).unwrap_or_else(|| (screen_width - window_width) / 2);
        let y = saved_position.map(|position| position[1]).unwrap_or(12);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            WINDOW_CLASS,
            w!("Dynamic Island RU"),
            WS_POPUP,
            x,
            y,
            window_width,
            window_height,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .map_err(|error| format!("CreateWindowExW: {error}"))?;

        let dpi = GetDpiForWindow(hwnd).max(96);
        let initial_scale = dpi as f32 / 96.0;
        DPI_SCALE.with(|scale| scale.set(initial_scale));
        let layout_scale = initial_scale * initial_ui_scale;
        let physical_width = (window_width as f32 * layout_scale).round() as i32;
        let physical_height = (window_height as f32 * layout_scale).round() as i32;
        let initial_x = if saved_position.is_some() { x } else { (GetSystemMetrics(SM_CXSCREEN) - physical_width) / 2 };
        let _ = SetWindowPos(hwnd, None, initial_x, y, physical_width, physical_height,
            SWP_NOZORDER | SWP_NOACTIVATE);
        match NativeGlassRenderer::new(hwnd, physical_width as u32, physical_height as u32) {
            Ok(renderer) => RENDERER.with(|slot| *slot.borrow_mut() = Some(renderer)),
            Err(error) => {
                let _ = DestroyWindow(hwnd);
                return Err(format!("Не удалось создать Direct2D renderer: {error}"));
            }
        }

        let _ = SetTimer(Some(hwnd), TIMER_ID, refresh_interval_ms(hwnd), None);
        let _ = ShowWindow(hwnd, SW_HIDE);
        let _ = ready.send(Ok(()));

        let mut message = MSG::default();
        loop {
            let result = GetMessageW(&mut message, None, 0, 0);
            if result.0 <= 0 {
                break;
            }
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }

        RENDERER.with(|slot| *slot.borrow_mut() = None);
        COMMANDS.with(|slot| *slot.borrow_mut() = None);
        EVENTS.with(|slot| *slot.borrow_mut() = None);
        SNAPSHOT.with(|slot| *slot.borrow_mut() = None);
    }
    Ok(())
}

fn scaled_snapshot_layout(
    snapshot: &NativeIslandSnapshot,
    hwnd: HWND,
    dpi_and_ui_scale: f32,
) -> (Option<ArtworkRun>, Vec<DrawRect>, Vec<TextRun>) {
    let mut client = RECT::default();
    if unsafe { GetClientRect(hwnd, &mut client) }.is_err() {
        return (snapshot.artwork.clone(), snapshot.shapes.clone(), snapshot.text_runs.clone());
    }
    let (base_width, base_height) = snapshot.mode.dimensions();
    let logical_width = (base_width as f32 * dpi_and_ui_scale).max(1.0);
    let logical_height = ((base_height + snapshot.toast_height.max(0)) as f32 * dpi_and_ui_scale).max(1.0);
    let scale_x = ((client.right - client.left) as f32 / logical_width).clamp(0.45, 2.5);
    let scale_y = ((client.bottom - client.top) as f32 / logical_height).clamp(0.45, 2.5);
    let content_scale = scale_x.min(scale_y);

    let mut shapes = snapshot.shapes.clone();
    for shape in &mut shapes {
        shape.x *= scale_x;
        shape.width *= scale_x;
        shape.y *= scale_y;
        shape.height *= scale_y;
        shape.radius *= content_scale;
        shape.stroke_width *= content_scale;
    }
    let mut text_runs = snapshot.text_runs.clone();
    for run in &mut text_runs {
        run.x *= scale_x;
        run.width *= scale_x;
        run.y *= scale_y;
        run.height *= scale_y;
        run.font_size *= content_scale;
    }
    let mut artwork = snapshot.artwork.clone();
    if let Some(art) = artwork.as_mut() {
        art.x *= scale_x;
        art.y *= scale_y;
        art.size *= content_scale;
    }
    (artwork, shapes, text_runs)
}
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_TIMER if wparam.0 == TIMER_ID => {
            if process_commands(hwnd) {
                unsafe { DestroyWindow(hwnd) }.ok();
                return LRESULT(0);
            }

            let current = SNAPSHOT.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .and_then(|state| state.read().ok().map(|value| Arc::clone(&value)))
            });
            let animation_active = advance_window_animation(hwnd);
            if let Some(state) = current {
                let fullscreen = foreground_is_fullscreen(hwnd);
                if fullscreen {
                    let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
                    WINDOW_ANIMATION.with(|slot| *slot.borrow_mut() = None);
                } else if state.visible && !animation_active {
                    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNA) };
                }
                if state.visible && !animation_active && !fullscreen && !USER_RESIZING.with(Cell::get) {
                    let (base_width, base_height) = dimensions_for(state.mode);
                    let scale = DPI_SCALE.with(Cell::get) * state.ui_scale.clamp(0.8, 1.2);
                    let desired_width = (base_width as f32 * scale).round() as i32;
                    let desired_height = ((base_height + state.toast_height.max(0)) as f32 * scale).round() as i32;
                    let mut rect = RECT::default();
                    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok()
                        && window_size_differs(rect.right - rect.left, rect.bottom - rect.top, desired_width, desired_height)
                    {
                        // Keep the island's horizontal center stable when its layout width changes.
                        let current_width = rect.right - rect.left;
                        let desired_left = centered_window_left(rect.left, current_width, desired_width);
                        let _ = unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), desired_left, rect.top,
                            desired_width, desired_height, SWP_NOACTIVATE | SWP_NOZORDER) };
                    }
                }
                if (state.visible || animation_active) && !fullscreen {
                    let animation_time = STARTED_AT.with(|started| started.elapsed().as_secs_f32());
                    let scale = DPI_SCALE.with(Cell::get) * state.ui_scale.clamp(0.8, 1.2);
                    let (artwork, shapes, text_runs) = scaled_snapshot_layout(&state, hwnd, scale);
                    let render_result = RENDERER.with(|slot| {
                        slot.borrow_mut().as_mut().map(|renderer| {
                            renderer.draw_glass(state.glass, animation_time, scale,
                                state.font_scale.clamp(0.7, 1.5), state.force_monospace,
                                artwork.as_ref(), &shapes, &text_runs)
                        })
                    });
                    match render_result {
                        Some(Ok(())) => {}
                        Some(Err(error)) => {
                            send_event(NativeIslandEvent::RendererFailed(error.to_string()));
                            RENDERER.with(|slot| *slot.borrow_mut() = None);
                            match recreate_renderer_throttled(hwnd) {
                                Ok(true) => send_event(NativeIslandEvent::RendererRecovered),
                                Ok(false) => {}
                                Err(recreate_error) => send_event(NativeIslandEvent::RendererFailed(recreate_error)),
                            }
                        }
                        None => match recreate_renderer_throttled(hwnd) {
                            Ok(true) => send_event(NativeIslandEvent::RendererRecovered),
                            Ok(false) => {}
                            Err(error) => send_event(NativeIslandEvent::RendererFailed(error)),
                        },
                    }
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 as u16 as i16) as f32;
            let y = ((lparam.0 >> 16) as u16 as i16) as f32;
            let action = SNAPSHOT.with(|slot| {
                slot.borrow().as_ref().and_then(|state| state.read().ok()).and_then(|snapshot| {
                    snapshot.hit_targets.iter().find(|target| {
                        let scale = DPI_SCALE.with(Cell::get) * snapshot.ui_scale.clamp(0.8, 1.2);
                        x >= target.x * scale && x <= (target.x + target.width) * scale
                            && y >= target.y * scale && y <= (target.y + target.height) * scale
                    }).map(|target| target.action.clone())
                })
            });
            if let Some(action) = action {
                send_event(NativeIslandEvent::Action(action));
            } else {
                send_event(NativeIslandEvent::ToggleExpanded);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let wheel_delta = ((wparam.0 >> 16) as u16 as i16) as i32;
            let expanded = SNAPSHOT.with(|slot| {
                slot.borrow().as_ref()
                    .and_then(|state| state.read().ok())
                    .is_some_and(|snapshot| matches!(snapshot.mode,
                        NativeIslandMode::CompactExpanded | NativeIslandMode::Full))
            });
            if expanded && wheel_delta != 0 {
                send_event(NativeIslandEvent::Action(NativeIslandAction::ScrollTab(if wheel_delta > 0 { -1 } else { 1 })));
            }
            LRESULT(0)
        }
        WM_SIZE => {
            let width = (lparam.0 as u32 & 0xffff).max(1);
            let height = ((lparam.0 as u32 >> 16) & 0xffff).max(1);
            let resize_error = RENDERER.with(|slot| {
                let mut renderer_slot = slot.borrow_mut();
                let renderer = renderer_slot.as_mut()?;
                match renderer.resize(width, height) {
                    Ok(()) => None,
                    Err(error) => {
                        *renderer_slot = None;
                        Some(error.to_string())
                    }
                }
            });
            if let Some(error) = resize_error {
                send_event(NativeIslandEvent::RendererFailed(error));
                match recreate_renderer_throttled(hwnd) {
                    Ok(true) => send_event(NativeIslandEvent::RendererRecovered),
                    Ok(false) => {}
                    Err(recreate_error) => send_event(NativeIslandEvent::RendererFailed(recreate_error)),
                }
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xffff) as u32;
            DPI_SCALE.with(|scale| scale.set((dpi.max(96)) as f32 / 96.0));
            let suggested = lparam.0 as *const RECT;
            if !suggested.is_null() {
                let rect = unsafe { *suggested };
                let width = (rect.right - rect.left).max(1);
                let height = (rect.bottom - rect.top).max(1);
                let _ = unsafe {
                    SetWindowPos(
                        hwnd,
                        None,
                        rect.left,
                        rect.top,
                        width,
                        height,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    )
                };
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            clamp_window_to_monitor(hwnd);
            let _ = unsafe { SetTimer(Some(hwnd), TIMER_ID, refresh_interval_ms(hwnd), None) };
            send_event(NativeIslandEvent::DisplayChanged);
            LRESULT(0)
        }
        WM_MOVE => {
            let _ = unsafe { SetTimer(Some(hwnd), TIMER_ID, refresh_interval_ms(hwnd), None) };
            LRESULT(0)
        }
        WM_ENTERSIZEMOVE => {
            USER_RESIZING.with(|resizing| resizing.set(true));
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            // Enforce a real minimum tracking size while the user is dragging the
            // island edges. Without this, Windows can shrink the HWND below the
            // usable hit-test area and make it appear impossible to resize again.
            let info = lparam.0 as *mut MINMAXINFO;
            if !info.is_null() {
                let (mode, ui_scale, toast_height) = SNAPSHOT.with(|slot| {
                    slot.borrow().as_ref()
                        .and_then(|state| state.read().ok()
                            .map(|snapshot| (snapshot.mode, snapshot.ui_scale, snapshot.toast_height)))
                        .unwrap_or((NativeIslandMode::Full, 1.0, 0))
                });
                let (min_width, min_height) = match mode {
                    NativeIslandMode::Minimal => (150, 40),
                    NativeIslandMode::Compact => (300, 72),
                    NativeIslandMode::CompactExpanded => (340, 150),
                    NativeIslandMode::Full => (420, 190),
                };
                let scale = DPI_SCALE.with(Cell::get) * ui_scale.clamp(0.8, 1.2);
                unsafe {
                    (*info).ptMinTrackSize.x = (min_width as f32 * scale).ceil() as i32;
                    (*info).ptMinTrackSize.y = ((min_height + toast_height.max(0)) as f32 * scale).ceil() as i32;
                    (*info).ptMaxTrackSize.x = (1100.0 * scale).round() as i32;
                    (*info).ptMaxTrackSize.y = (700.0 * scale).round() as i32;
                }
            }
            LRESULT(0)
        }
        WM_EXITSIZEMOVE => {
            USER_RESIZING.with(|resizing| resizing.set(false));
            let mut rect = RECT::default();
            if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
                let (ui_scale, mode) = SNAPSHOT.with(|slot| slot.borrow().as_ref()
                    .and_then(|state| state.read().ok().map(|snapshot| (snapshot.ui_scale, snapshot.mode)))
                    .unwrap_or((1.0, NativeIslandMode::Full)));
                let logical_scale = (DPI_SCALE.with(Cell::get) * ui_scale.clamp(0.8, 1.2)).max(0.1);
                let (min_w, min_h) = match mode {
                    NativeIslandMode::Minimal => (150, 40),
                    NativeIslandMode::Compact => (300, 72),
                    NativeIslandMode::CompactExpanded => (340, 150),
                    NativeIslandMode::Full => (420, 190),
                };
                let width = (((rect.right - rect.left) as f32 / logical_scale).round() as i32).clamp(min_w, 1100);
                let height = (((rect.bottom - rect.top) as f32 / logical_scale).round() as i32).clamp(min_h, 700);

                // Repair a window that was already dragged below the safe bounds
                // before this protection existed. Apply the corrected dimensions
                // immediately instead of only saving a clamped preference.
                let corrected_width = (width as f32 * logical_scale).round() as i32;
                let corrected_height = (height as f32 * logical_scale).round() as i32;
                if corrected_width != rect.right - rect.left || corrected_height != rect.bottom - rect.top {
                    let _ = unsafe {
                        SetWindowPos(hwnd, None, rect.left, rect.top, corrected_width, corrected_height,
                            SWP_NOZORDER | SWP_NOACTIVATE)
                    };
                }
                CUSTOM_SIZES.with(|sizes| { sizes.borrow_mut().insert(mode, (width, height)); });
                save_custom_sizes();
                send_event(NativeIslandEvent::Moved { x: rect.left, y: rect.top });
            }
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let screen_x = (lparam.0 as u16 as i16) as i32;
            let screen_y = ((lparam.0 >> 16) as u16 as i16) as i32;
            let mut rect = RECT::default();
            if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
                let local_x = screen_x - rect.left;
                let local_y = screen_y - rect.top;
                let width = rect.right - rect.left;
                let height = rect.bottom - rect.top;
                let scale = DPI_SCALE.with(Cell::get) * SNAPSHOT.with(|snapshot| snapshot.borrow().as_ref()
                    .and_then(|state| state.read().ok().map(|value| value.ui_scale))
                    .unwrap_or(1.0).clamp(0.8, 1.2));
                let drag_right = if width < (250.0 * scale) as i32 {
                    0
                } else if width < (500.0 * scale) as i32 {
                    (280.0 * scale) as i32
                } else {
                    width - (90.0 * scale) as i32
                };
                let edge = (9.0 * scale).round() as i32;
                if local_y >= height - edge {
                    if local_x <= edge { return LRESULT(HTBOTTOMLEFT as isize); }
                    if local_x >= width - edge { return LRESULT(HTBOTTOMRIGHT as isize); }
                    return LRESULT(HTBOTTOM as isize);
                }
                if local_y <= edge {
                    if local_x <= edge { return LRESULT(HTTOPLEFT as isize); }
                    if local_x >= width - edge { return LRESULT(HTTOPRIGHT as isize); }
                    return LRESULT(HTTOP as isize);
                }
                if local_x <= edge { return LRESULT(HTLEFT as isize); }
                if local_x >= width - edge { return LRESULT(HTRIGHT as isize); }
                // Interactive controls must win over the draggable caption area.
                // Without this check Windows treats clicks on header buttons (including
                // the compact-to-minimal button) as non-client title-bar drags, so
                // WM_LBUTTONUP is never delivered to the island's hit-test dispatcher.
                let over_interactive_control = SNAPSHOT.with(|slot| {
                    slot.borrow().as_ref()
                        .and_then(|state| state.read().ok())
                        .is_some_and(|snapshot| point_over_hit_target(
                            &snapshot.hit_targets, local_x, local_y, scale,
                        ))
                });
                if !over_interactive_control
                    && local_y > (4.0 * scale) as i32 && local_y < (34.0 * scale) as i32
                    && local_x > (140.0 * scale) as i32 && local_x < drag_right {
                    return LRESULT(HTCAPTION as isize);
                }
            }
            unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
        }
        WM_CLOSE => {
            send_event(NativeIslandEvent::CloseRequested);
            let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

#[derive(Clone, Copy, Debug)]
struct WindowAnimation {
    started: Instant,
    duration_ms: u64,
    from_width: i32,
    from_height: i32,
    to_width: i32,
    to_height: i32,
    center_x: i32,
    top: i32,
    hide_after: bool,
}

fn eased_progress(progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn animation_duration_ms(base_ms: u64, intensity: f32) -> u64 {
    let intensity = if intensity.is_finite() { intensity.clamp(0.0, 1.0) } else { 0.65 };
    (base_ms as f32 * (0.55 + intensity * 0.45)).round().max(1.0) as u64
}

fn begin_window_animation(hwnd: HWND, target: NativeIslandMode, hide_after: bool, show_before: bool) {
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() { return; }
    let from_width = (rect.right - rect.left).max(1);
    let from_height = (rect.bottom - rect.top).max(1);
    let (base_width, base_height) = if hide_after { NativeIslandMode::Minimal.dimensions() } else { dimensions_for(target) };
    let (ui_scale, animation_intensity) = SNAPSHOT.with(|snapshot| snapshot.borrow().as_ref()
        .and_then(|state| state.read().ok().map(|value| (value.ui_scale, value.glass.animation_intensity)))
        .unwrap_or((1.0, 0.65)));
    let ui_scale = ui_scale.clamp(0.8, 1.2);
    let scale = DPI_SCALE.with(Cell::get) * ui_scale;
    let to_width = (base_width as f32 * scale).round() as i32;
    let to_height = (base_height as f32 * scale).round() as i32;
    let center_x = rect.left + from_width / 2;

    if show_before {
        let start_width = (NativeIslandMode::Minimal.dimensions().0 as f32 * scale).round() as i32;
        let start_height = (NativeIslandMode::Minimal.dimensions().1 as f32 * scale).round() as i32;
        let x = center_x - start_width / 2;
        let _ = unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), x, rect.top, start_width, start_height,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW) };
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNA) };
        WINDOW_ANIMATION.with(|slot| *slot.borrow_mut() = Some(WindowAnimation {
            started: Instant::now(), duration_ms: animation_duration_ms(240, animation_intensity),
            from_width: start_width, from_height: start_height,
            to_width, to_height, center_x, top: rect.top, hide_after: false,
        }));
    } else {
        WINDOW_ANIMATION.with(|slot| *slot.borrow_mut() = Some(WindowAnimation {
            started: Instant::now(), duration_ms: animation_duration_ms(
                if hide_after { 170 } else { 230 }, animation_intensity),
            from_width, from_height, to_width, to_height, center_x, top: rect.top, hide_after,
        }));
    }
}

fn advance_window_animation(hwnd: HWND) -> bool {
    WINDOW_ANIMATION.with(|slot| {
        let mut animation = slot.borrow_mut();
        let Some(current) = *animation else { return false; };
        let elapsed = current.started.elapsed().as_secs_f32() * 1000.0;
        let progress = (elapsed / current.duration_ms.max(1) as f32).clamp(0.0, 1.0);
        let eased = eased_progress(progress);
        let width = (current.from_width as f32
            + (current.to_width - current.from_width) as f32 * eased).round() as i32;
        let height = (current.from_height as f32
            + (current.to_height - current.from_height) as f32 * eased).round() as i32;
        let x = current.center_x - width / 2;
        let _ = unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), x, current.top, width.max(1), height.max(1),
            SWP_NOACTIVATE | SWP_NOZORDER) };
        if progress >= 1.0 {
            if current.hide_after { let _ = unsafe { ShowWindow(hwnd, SW_HIDE) }; }
            let mut final_rect = RECT::default();
            if unsafe { GetWindowRect(hwnd, &mut final_rect) }.is_ok() {
                send_event(NativeIslandEvent::Moved { x: final_rect.left, y: final_rect.top });
            }
            *animation = None;
            false
        } else {
            true
        }
    })
}

fn process_commands(hwnd: HWND) -> bool {
    let mut shutdown = false;
    COMMANDS.with(|slot| {
        let borrow = slot.borrow();
        let Some(receiver) = borrow.as_ref() else { return };
        loop {
            match receiver.try_recv() {
                Ok(WindowCommand::Show) => {
                    let target = SNAPSHOT.with(|snapshot| snapshot.borrow().as_ref()
                        .and_then(|state| state.read().ok().map(|value| value.mode))
                        .unwrap_or(NativeIslandMode::Full));
                    begin_window_animation(hwnd, target, false, true);
                }
                Ok(WindowCommand::Hide) => {
                    begin_window_animation(hwnd, NativeIslandMode::Minimal, true, false);
                }
                Ok(WindowCommand::SetMode(mode)) => {
                    begin_window_animation(hwnd, mode, false, false);
                }
                Ok(WindowCommand::Shutdown) => shutdown = true,
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
    });
    shutdown
}

fn recreate_renderer(hwnd: HWND) -> Result<(), String> {
    let mut client = RECT::default();
    unsafe { GetClientRect(hwnd, &mut client) }
        .map_err(|error| format!("GetClientRect при восстановлении Direct2D: {error}"))?;
    let width = (client.right - client.left).max(1) as u32;
    let height = (client.bottom - client.top).max(1) as u32;
    let renderer = unsafe { NativeGlassRenderer::new(hwnd, width, height) }
        .map_err(|error| format!("Повторное создание Direct2D: {error}"))?;
    RENDERER.with(|slot| *slot.borrow_mut() = Some(renderer));
    Ok(())
}

fn recreate_renderer_throttled(hwnd: HWND) -> Result<bool, String> {
    let should_attempt = LAST_RECREATE_ATTEMPT.with(|last| {
        let now = Instant::now();
        let mut last = last.borrow_mut();
        if last.as_ref().map(|previous| now.duration_since(*previous).as_secs_f32() >= 1.0).unwrap_or(true) {
            *last = Some(now);
            true
        } else {
            false
        }
    });
    if !should_attempt { return Ok(false); }
    recreate_renderer(hwnd)?;
    Ok(true)
}

fn refresh_interval_ms(hwnd: HWND) -> u32 {
    unsafe {
        let dc = GetDC(Some(hwnd));
        if dc.0.is_null() {
            return FALLBACK_FRAME_INTERVAL_MS;
        }
        let refresh_hz = GetDeviceCaps(Some(dc), VREFRESH);
        let _ = ReleaseDC(Some(hwnd), dc);
        if refresh_hz > 1 {
            (1000 / refresh_hz as u32).max(1)
        } else {
            FALLBACK_FRAME_INTERVAL_MS
        }
    }
}

struct ComApartment;

impl ComApartment {
    fn initialize() -> Result<Self, String> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .map_err(|error| format!("COM initialization failed: {error}"))?;
        Ok(Self)
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        RENDERER.with(|slot| *slot.borrow_mut() = None);
        unsafe { CoUninitialize() };
    }
}

fn foreground_is_fullscreen(island_hwnd: HWND) -> bool {
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground == island_hwnd || foreground.0.is_null() {
            return false;
        }
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST);
        if monitor.0.is_null() {
            return false;
        }
        let mut info = MONITORINFO::default();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return false;
        }
        let mut rect = RECT::default();
        if GetWindowRect(foreground, &mut rect).is_err() {
            return false;
        }
        rect.left <= info.rcMonitor.left + 1
            && rect.top <= info.rcMonitor.top + 1
            && rect.right >= info.rcMonitor.right - 1
            && rect.bottom >= info.rcMonitor.bottom - 1
    }
}

fn window_size_differs(current_width: i32, current_height: i32, desired_width: i32, desired_height: i32) -> bool {
    (current_width - desired_width).abs() > 1 || (current_height - desired_height).abs() > 1
}

fn centered_window_left(current_left: i32, current_width: i32, new_width: i32) -> i32 {
    current_left + (current_width.max(1) - new_width.max(1)) / 2
}

fn clamp_window_to_monitor(hwnd: HWND) {
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor.0.is_null() { return; }
        let mut info = MONITORINFO::default();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if !GetMonitorInfoW(monitor, &mut info).as_bool() { return; }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() { return; }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        let x = rect.left.clamp(info.rcWork.left, (info.rcWork.right - width).max(info.rcWork.left));
        let y = rect.top.clamp(info.rcWork.top, (info.rcWork.bottom - height).max(info.rcWork.top));
        if x != rect.left || y != rect.top {
            let _ = SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE);
        }
    }
}

fn point_over_hit_target(targets: &[HitTarget], x: i32, y: i32, scale: f32) -> bool {
    targets.iter().any(|target| {
        let left = (target.x * scale).round() as i32;
        let top = (target.y * scale).round() as i32;
        let right = ((target.x + target.width) * scale).round() as i32;
        let bottom = ((target.y + target.height) * scale).round() as i32;
        x >= left && x <= right && y >= top && y <= bottom
    })
}

#[cfg(test)]
mod positioning_tests {
    use super::{
        animation_duration_ms, centered_window_left, eased_progress, point_over_hit_target,
        window_size_differs, HitTarget, NativeIslandAction,
    };

    #[test]
    fn interactive_header_buttons_are_excluded_from_caption_drag_area() {
        let targets = [HitTarget {
            x: 304.0,
            y: 2.0,
            width: 26.0,
            height: 30.0,
            action: NativeIslandAction::SetMode(super::NativeIslandMode::Minimal),
        }];
        // At 125% scale, the center of the minus button must remain clickable.
        assert!(point_over_hit_target(&targets, 396, 21, 1.25));
        assert!(!point_over_hit_target(&targets, 370, 21, 1.25));
    }

    #[test]
    fn animation_easing_is_monotonic_and_reaches_both_endpoints() {
        assert!((eased_progress(0.0) - 0.0).abs() < f32::EPSILON);
        assert!((eased_progress(1.0) - 1.0).abs() < f32::EPSILON);
        let values = [0.0, 0.25, 0.5, 0.75, 1.0].map(eased_progress);
        assert!(values.windows(2).all(|pair| pair[0] <= pair[1]));
    }

    #[test]
    fn animation_intensity_scales_transition_duration_safely() {
        assert_eq!(animation_duration_ms(240, 0.0), 132);
        assert_eq!(animation_duration_ms(240, 1.0), 240);
        assert!(animation_duration_ms(240, 0.75) > animation_duration_ms(240, 0.25));
        assert_eq!(animation_duration_ms(170, f32::NAN), animation_duration_ms(170, 0.65));
    }

    #[test]
    fn resize_detection_checks_width_and_height_independently() {
        assert!(window_size_differs(460, 224, 660, 224));
        assert!(window_size_differs(660, 224, 660, 296));
        assert!(!window_size_differs(660, 296, 660, 296));
        assert!(!window_size_differs(660, 296, 661, 296));
    }

    #[test]
    fn resizing_keeps_the_window_horizontal_center() {
        assert_eq!(centered_window_left(310, 660, 190), 545);
        assert_eq!(centered_window_left(545, 190, 660), 310);
        assert_eq!(centered_window_left(-900, 460, 460), -900);
    }
}

fn send_event(event: NativeIslandEvent) {
    EVENTS.with(|slot| {
        if let Some(sender) = slot.borrow().as_ref() {
            let _ = sender.send(event);
        }
    });
}
