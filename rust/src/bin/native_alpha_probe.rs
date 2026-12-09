#![cfg_attr(not(windows), allow(dead_code))]

// Isolated proof-of-concept for true per-pixel alpha on Windows.
// This deliberately does not replace the production island yet.
// It uses UpdateLayeredWindow + a 32-bit premultiplied-alpha DIB.

#[cfg(not(windows))]
fn main() {
    eprintln!("This diagnostic prototype is Windows-only.");
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicPtr, AtomicU8, Ordering};

    type Hwnd = isize;
    type Hdc = isize;
    type Hinstance = isize;
    type Hbitmap = isize;
    type Hgd = isize;
    type Bool = i32;
    type Uint = u32;
    type Wparam = usize;
    type Lparam = isize;
    type Lresult = isize;

    const WS_POPUP: u32 = 0x8000_0000;
    const WS_EX_TOPMOST: u32 = 0x0000_0008;
    const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
    const WS_EX_LAYERED: u32 = 0x0008_0000;
    const SW_SHOW: i32 = 5;
    const WM_DESTROY: u32 = 0x0002;
    const WM_KEYDOWN: u32 = 0x0100;
    const VK_ESCAPE: usize = 0x1B;
    const VK_1: usize = 0x31;
    const VK_2: usize = 0x32;
    const VK_3: usize = 0x33;
    const BI_RGB: u32 = 0;
    const DIB_RGB_COLORS: u32 = 0;
    const ULW_ALPHA: u32 = 2;
    const AC_SRC_OVER: u8 = 0;
    const AC_SRC_ALPHA: u8 = 1;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOACTIVATE: u32 = 0x0010;

    #[repr(C)]
    struct Point { x: i32, y: i32 }
    #[repr(C)]
    struct Size { cx: i32, cy: i32 }
    #[repr(C)]
    struct BlendFunction { op: u8, flags: u8, source_constant_alpha: u8, alpha_format: u8 }
    #[repr(C)]
    struct BitmapInfoHeader {
        size: u32, width: i32, height: i32, planes: u16, bit_count: u16,
        compression: u32, size_image: u32, x_pels_per_meter: i32,
        y_pels_per_meter: i32, clr_used: u32, clr_important: u32,
    }
    #[repr(C)]
    struct RgbQuad { blue: u8, green: u8, red: u8, reserved: u8 }
    #[repr(C)]
    struct BitmapInfo { header: BitmapInfoHeader, colors: [RgbQuad; 1] }
    #[repr(C)]
    struct WndClassW {
        style: u32,
        wnd_proc: Option<unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult>,
        cls_extra: i32, wnd_extra: i32, instance: Hinstance,
        icon: isize, cursor: isize, background: isize,
        menu_name: *const u16, class_name: *const u16,
    }
    #[repr(C)]
    struct Msg {
        hwnd: Hwnd, message: u32, w_param: Wparam, l_param: Lparam,
        time: u32, point: Point, private: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassW(class: *const WndClassW) -> u16;
        fn CreateWindowExW(ex_style: u32, class: *const u16, title: *const u16,
            style: u32, x: i32, y: i32, width: i32, height: i32,
            parent: Hwnd, menu: isize, instance: Hinstance, param: *mut c_void) -> Hwnd;
        fn DefWindowProcW(hwnd: Hwnd, msg: u32, wp: Wparam, lp: Lparam) -> Lresult;
        fn ShowWindow(hwnd: Hwnd, cmd: i32) -> Bool;
        fn UpdateWindow(hwnd: Hwnd) -> Bool;
        fn GetMessageW(msg: *mut Msg, hwnd: Hwnd, min: u32, max: u32) -> Bool;
        fn TranslateMessage(msg: *const Msg) -> Bool;
        fn DispatchMessageW(msg: *const Msg) -> Lresult;
        fn PostQuitMessage(code: i32);
        fn SetWindowPos(hwnd: Hwnd, after: Hwnd, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> Bool;
        fn UpdateLayeredWindow(hwnd: Hwnd, dst: Hdc, dst_pt: *const Point,
            size: *const Size, src: Hdc, src_pt: *const Point,
            color_key: u32, blend: *const BlendFunction, flags: u32) -> Bool;
        fn GetDC(hwnd: Hwnd) -> Hdc;
        fn ReleaseDC(hwnd: Hwnd, dc: Hdc) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateCompatibleDC(dc: Hdc) -> Hdc;
        fn CreateDIBSection(dc: Hdc, info: *const BitmapInfo, usage: u32,
            bits: *mut *mut c_void, section: isize, offset: u32) -> Hbitmap;
        fn SelectObject(dc: Hdc, object: Hgd) -> Hgd;
        fn DeleteObject(object: Hgd) -> Bool;
        fn DeleteDC(dc: Hdc) -> Bool;
    }

    const WIDTH: usize = 520;
    const HEIGHT: usize = 142;
    static PIXELS: AtomicPtr<u32> = AtomicPtr::new(null_mut());
    static OPACITY: AtomicU8 = AtomicU8::new(102);

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn rounded_distance(x: f32, y: f32, half_w: f32, half_h: f32, radius: f32) -> f32 {
        let qx = x.abs() - half_w + radius;
        let qy = y.abs() - half_h + radius;
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius
    }

    // BGRA premultiplied alpha: the key difference from drawing opaque egui panels.
    unsafe fn paint_dib() {
        unsafe {
        let ptr = PIXELS.load(Ordering::Acquire);
        if ptr.is_null() { return; }
        let opacity = OPACITY.load(Ordering::Relaxed) as f32 / 255.0;
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let nx = x as f32 - WIDTH as f32 * 0.5;
                let ny = y as f32 - HEIGHT as f32 * 0.5;
                let d = rounded_distance(nx, ny, WIDTH as f32 * 0.5 - 1.0,
                    HEIGHT as f32 * 0.5 - 1.0,  forty());
                let aa = (0.9 - d).clamp(0.0, 1.0);
                let alpha = (opacity * aa * 255.0).round() as u8;
                let edge = (1.0 - d.abs() / 2.2).clamp(0.0, 1.0);
                let top = (1.0 - y as f32 / HEIGHT as f32).clamp(0.0, 1.0);
                let r = (24.0 + 34.0 * top + 52.0 * edge).clamp(0.0, 255.0) as u8;
                let g = (29.0 + 32.0 * top + 72.0 * edge).clamp(0.0, 255.0) as u8;
                let b = (43.0 + 38.0 * top + 105.0 * edge).clamp(0.0, 255.0) as u8;
                let premul = |v: u8| -> u8 { ((v as u16 * alpha as u16) / 255) as u8 };
                let pixel = ((alpha as u32) << 24) | ((premul(r) as u32) << 16)
                    | ((premul(g) as u32) << 8) | premul(b) as u32;
                ptr.add(y * WIDTH + x).write(pixel);
            }
        }
        }
    }

    const fn forty() -> f32 { 40.0 }

    unsafe fn present(hwnd: Hwnd, mem_dc: Hdc) {
        unsafe {
        paint_dib();
        let screen = GetDC(0);
        let dst = Point { x: 0, y: 30 };
        let src = Point { x: 0, y: 0 };
        let size = Size { cx: WIDTH as i32, cy: HEIGHT as i32 };
        let blend = BlendFunction { op: AC_SRC_OVER, flags: 0,
            source_constant_alpha: 255, alpha_format: AC_SRC_ALPHA };
        let _ = UpdateLayeredWindow(hwnd, screen, &dst, &size, mem_dc, &src,
            0, &blend, ULW_ALPHA);
        let _ = ReleaseDC(0, screen);
        }
    }

    unsafe extern "system" fn window_proc(hwnd: Hwnd, msg: u32, wp: Wparam, lp: Lparam) -> Lresult {
        unsafe { match msg {
            WM_KEYDOWN => {
                match wp {
                    VK_1 => OPACITY.store(0, Ordering::Relaxed),
                    VK_2 => OPACITY.store(102, Ordering::Relaxed),
                    VK_3 => OPACITY.store(255, Ordering::Relaxed),
                    VK_ESCAPE => { PostQuitMessage(0); return 0; }
                    _ => {}
                }
                // The HDC is retained by the window thread via a simple re-create on demand.
                let _ = lp;
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_DESTROY => { PostQuitMessage(0); 0 }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        } }
    }

    pub fn run() {
        unsafe {
            let instance = 0;
            let class_name = wide("DynamicIslandNativeAlphaProbe");
            let title = wide("Native per-pixel alpha probe — 1: 0%, 2: 40%, 3: 100%, Esc: exit");
            let class = WndClassW {
                style: 0, wnd_proc: Some(window_proc), cls_extra: 0, wnd_extra: 0,
                instance, icon: 0, cursor: 0, background: 0,
                menu_name: null(), class_name: class_name.as_ptr(),
            };
            if RegisterClassW(&class) == 0 { panic!("RegisterClassW failed"); }
            let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                class_name.as_ptr(), title.as_ptr(), WS_POPUP, 0, 30,
                WIDTH as i32, HEIGHT as i32, 0, 0, instance, null_mut());
            if hwnd == 0 { panic!("CreateWindowExW failed"); }

            let screen = GetDC(0);
            let mem_dc = CreateCompatibleDC(screen);
            let mut info: BitmapInfo = zeroed();
            info.header = BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width: WIDTH as i32, height: -(HEIGHT as i32), planes: 1,
                bit_count: 32, compression: BI_RGB, size_image: (WIDTH * HEIGHT * 4) as u32,
                x_pels_per_meter: 0, y_pels_per_meter: 0, clr_used: 0, clr_important: 0,
            };
            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, 0, 0);
            if bitmap == 0 || bits.is_null() { panic!("CreateDIBSection failed"); }
            let old = SelectObject(mem_dc, bitmap);
            PIXELS.store(bits.cast(), Ordering::Release);
            let _ = ReleaseDC(0, screen);

            let _ = SetWindowPos(hwnd, -1, 0, 30, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            present(hwnd, mem_dc);
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = UpdateWindow(hwnd);

            let mut msg: Msg = zeroed();
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                let opacity_key = msg.message == WM_KEYDOWN
                    && (msg.w_param == VK_1 || msg.w_param == VK_2 || msg.w_param == VK_3);
                let _ = TranslateMessage(&msg);
                let _ = DispatchMessageW(&msg);
                // Dispatch first so window_proc stores the new opacity before repaint.
                if opacity_key {
                    present(hwnd, mem_dc);
                }
            }
            PIXELS.store(null_mut(), Ordering::Release);
            let _ = SelectObject(mem_dc, old);
            let _ = DeleteObject(bitmap);
            let _ = DeleteDC(mem_dc);
        }
    }
}

#[cfg(windows)]
fn main() { win::run(); }
