//! Native Windows renderer for the Dynamic Island glass surface.
//!
//! The surface is rendered directly into a premultiplied-alpha DXGI composition
//! swap chain. Direct2D owns all drawing; DirectComposition owns presentation.
//! This module is intentionally independent from eframe so the island can be
//! migrated without disturbing the main application window.

#![cfg(windows)]

use std::{collections::HashMap, sync::Arc};
use windows::core::{Interface, Result, w};
use windows_numerics::Vector2;
use windows::Win32::{
    Foundation::{HMODULE, HWND},
    Graphics::{
        Direct2D::{
            Common::{
                D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
                D2D1_GRADIENT_STOP, D2D_SIZE_U, D2D_RECT_F,
            },
            D2D1CreateDevice, ID2D1DeviceContext, ID2D1Factory, ID2D1RenderTarget,
            D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET,
            D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
            D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
            D2D1_BITMAP_OPTIONS_NONE, D2D1_INTERPOLATION_MODE_LINEAR, ID2D1Bitmap1,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        },
        Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1},
        Direct3D11::{
            D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
        },
        DirectComposition::{DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual},
        DirectWrite::{
            DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
            DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL, DWRITE_WORD_WRAPPING_NO_WRAP,
        },
        Dxgi::{
            Common::{
                DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
            },
            IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1,
            DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            DXGI_USAGE_RENDER_TARGET_OUTPUT,
        },
    },
};

#[derive(Clone, Copy, Debug)]
pub struct GlassStyle {
    pub accent: [u8; 3],
    pub opacity: f32,
    pub glow: f32,
    pub radius: f32,
    pub border_strength: f32,
    pub animation_intensity: f32,
    /// Match the native surface to the application's resolved theme.
    pub light_theme: bool,
}

impl Default for GlassStyle {
    fn default() -> Self {
        Self {
            accent: [88, 156, 255],
            opacity: 0.92,
            glow: 0.55,
            radius: 30.0,
            border_strength: 0.55,
            animation_intensity: 0.65,
            light_theme: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ArtworkRun {
    pub bgra_premultiplied: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct DrawRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    pub fill: [u8; 4],
    pub stroke: [u8; 4],
    pub stroke_width: f32,
}

#[derive(Clone, Debug)]
pub struct TextRun {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub font_size: f32,
    pub color: [u8; 4],
    pub bold: bool,
    pub monospace: bool,
}

pub struct NativeGlassRenderer {
    context: ID2D1DeviceContext,
    factory: ID2D1Factory,
    swap_chain: IDXGISwapChain1,
    _composition_device: IDCompositionDevice,
    _composition_target: IDCompositionTarget,
    _composition_visual: IDCompositionVisual,
    text_factory: IDWriteFactory,
    text_formats: HashMap<(u32, bool, bool), IDWriteTextFormat>,
    artwork_cache: Option<(Arc<[u8]>, u32, u32, ID2D1Bitmap1)>,
    width: u32,
    height: u32,
}

impl NativeGlassRenderer {
    /// Attach a premultiplied-alpha Direct2D surface to an existing borderless HWND.
    /// The caller owns the HWND and its message loop.
    pub unsafe fn new(hwnd: HWND, width: u32, height: u32) -> Result<Self> {
        unsafe {
        let width = width.max(1);
        let height = height.max(1);
        let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
        let mut d3d_device = None;

        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&feature_levels),
            D3D11_SDK_VERSION,
            Some(&mut d3d_device),
            None,
            None,
        )?;

        let d3d_device = d3d_device.expect("D3D11CreateDevice returned no device");
        let dxgi_device: IDXGIDevice = d3d_device.cast()?;
        let adapter = dxgi_device.GetAdapter()?;
        let factory: IDXGIFactory2 = adapter.GetParent()?;

        let swap_chain_desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: width,
            Height: height,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: Default::default(),
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: 0,
        };
        let swap_chain = factory.CreateSwapChainForComposition(&dxgi_device, &swap_chain_desc, None)?;

        let d2d_device = D2D1CreateDevice(&dxgi_device, None)?;
        let context = d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        let d2d_factory = d2d_device.GetFactory()?;
        let text_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let back_buffer: IDXGISurface = swap_chain.GetBuffer(0)?;
        let bitmap_properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        let target_bitmap = context.CreateBitmapFromDxgiSurface(&back_buffer, Some(&bitmap_properties))?;
        context.SetTarget(&target_bitmap);

        let composition_device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)?;
        let composition_target = composition_device.CreateTargetForHwnd(hwnd, true)?;
        let composition_visual = composition_device.CreateVisual()?;
        composition_visual.SetContent(&swap_chain)?;
        composition_target.SetRoot(&composition_visual)?;
        composition_device.Commit()?;

        Ok(Self {
            context,
            factory: d2d_factory,
            swap_chain,
            _composition_device: composition_device,
            _composition_target: composition_target,
            _composition_visual: composition_visual,
            text_factory,
            text_formats: HashMap::new(),
            artwork_cache: None,
            width,
            height,
        })
        }
    }

    /// Draw the project's Liquid Glass body using the saved design values.
    /// All colors are supplied as straight-alpha inputs; Direct2D writes the
    /// premultiplied result required by the composition swap chain.
    /// Draw the Liquid Glass surface and all text in one Direct2D frame.
    pub fn draw_glass(
        &mut self,
        style: GlassStyle,
        animation_time: f32,
        scale: f32,
        font_scale: f32,
        force_monospace: bool,
        artwork: Option<&ArtworkRun>,
        shapes: &[DrawRect],
        text_runs: &[TextRun],
    ) -> Result<()> {
        let opacity = style.opacity.clamp(0.0, 1.0);
        let glow = style.glow.clamp(0.0, 1.0);
        let border = style.border_strength.clamp(0.0, 1.0);
        let animation_intensity = style.animation_intensity.clamp(0.0, 1.0);
        let radius = (style.radius * scale).clamp(8.0, self.height as f32 * 0.5);

        unsafe {
            let target: ID2D1RenderTarget = self.context.cast()?;
            self.context.BeginDraw();
            self.context.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));

            let rect = D2D_RECT_F {
                left: 0.75,
                top: 0.75,
                right: self.width as f32 - 0.75,
                bottom: self.height as f32 - 0.75,
            };
            let rounded = D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius };

            let (top_surface, bottom_surface, rim_alpha, sheen_alpha) = if style.light_theme {
                (
                    D2D1_COLOR_F { r: 0.99, g: 0.985, b: 1.0, a: opacity * 0.97 },
                    D2D1_COLOR_F { r: 0.88, g: 0.86, b: 0.93, a: opacity * 0.98 },
                    0.22,
                    0.30,
                )
            } else {
                (
                    D2D1_COLOR_F { r: 0.17, g: 0.15, b: 0.23, a: opacity },
                    D2D1_COLOR_F { r: 0.045, g: 0.04, b: 0.075, a: opacity },
                    0.16,
                    0.075,
                )
            };
            let stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: top_surface },
                D2D1_GRADIENT_STOP { position: 1.0, color: bottom_surface },
            ];
            let stop_collection = target.CreateGradientStopCollection(&stops, Default::default(), Default::default())?;
            let gradient = target.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: Vector2::new(0.0, 0.0),
                    endPoint: Vector2::new(0.0, self.height as f32),
                },
                None,
                &stop_collection,
            )?;
            target.FillRoundedRectangle(&rounded, &gradient);

            let ar = style.accent[0] as f32 / 255.0;
            let ag = style.accent[1] as f32 / 255.0;
            let ab = style.accent[2] as f32 / 255.0;
            // Zero intensity keeps the glow static; higher values increase its pulse depth and speed.
            let pulse = 0.5 + 0.5 * animation_intensity
                * (animation_time * (0.25 + animation_intensity * 0.60)).sin();
            let glow_brush = target.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: ar,
                    g: ag,
                    b: ab,
                    a: opacity * glow * if style.light_theme { 0.045 + pulse * 0.018 } else { 0.13 + pulse * 0.055 },
                },
                None,
            )?;
            let glow_rect = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: 3.0,
                    top: self.height as f32 * 0.56,
                    right: self.width as f32 - 3.0,
                    bottom: self.height as f32 - 3.0,
                },
                radiusX: (radius - 3.0).max(1.0),
                radiusY: (radius - 3.0).max(1.0),
            };
            target.FillRoundedRectangle(&glow_rect, &glow_brush);

            let sheen_brush = target.CreateSolidColorBrush(
                &D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: opacity * sheen_alpha },
                None,
            )?;
            let sheen_rect = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: 3.0,
                    top: 3.0,
                    right: self.width as f32 - 3.0,
                    bottom: (self.height as f32 * 0.40).min(70.0),
                },
                radiusX: (radius - 3.0).max(1.0),
                radiusY: (radius - 3.0).max(1.0),
            };
            target.FillRoundedRectangle(&sheen_rect, &sheen_brush);

            let rim_brush = target.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: if style.light_theme { 0.42 } else { 1.0 },
                    g: if style.light_theme { 0.37 } else { 1.0 },
                    b: if style.light_theme { 0.56 } else { 1.0 },
                    a: opacity * (rim_alpha + border * 0.20),
                },
                None,
            )?;
            target.DrawRoundedRectangle(&rounded, &rim_brush, 1.0, None);

            let accent_rim = target.CreateSolidColorBrush(
                &D2D1_COLOR_F { r: ar, g: ag, b: ab, a: opacity * border * 0.28 },
                None,
            )?;
            let inner = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: 2.5,
                    top: 2.5,
                    right: self.width as f32 - 2.5,
                    bottom: self.height as f32 - 2.5,
                },
                radiusX: (radius - 2.5).max(1.0),
                radiusY: (radius - 2.5).max(1.0),
            };
            target.DrawRoundedRectangle(&inner, &accent_rim, 1.0, None);

            let top_line = target.CreateSolidColorBrush(
                &D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: opacity * 0.24 },
                None,
            )?;
            target.DrawLine(
                Vector2::new(radius * 0.9, 1.5),
                Vector2::new(self.width as f32 - radius * 0.9, 1.5),
                &top_line,
                1.0,
                None,
            );
            // A restrained violet glint makes the upper rim read as a designed surface,
            // not a generic translucent rectangle.
            let accent_glint = target.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: ar, g: ag, b: ab,
                    a: opacity * border * if style.light_theme { 0.20 } else { 0.32 },
                },
                None,
            )?;
            target.DrawLine(
                Vector2::new(radius * 0.95, 2.5),
                Vector2::new((radius * 0.95 + self.width as f32 * 0.22).min(self.width as f32 - radius), 2.5),
                &accent_glint,
                1.5,
                None,
            );



            for shape in shapes {
                let rect = D2D_RECT_F {
                    left: shape.x * scale,
                    top: shape.y * scale,
                    right: (shape.x + shape.width).max(shape.x + 1.0) * scale,
                    bottom: (shape.y + shape.height).max(shape.y + 1.0) * scale,
                };
                let rounded = D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: shape.radius.max(0.0) * scale,
                    radiusY: shape.radius.max(0.0) * scale,
                };
                // Give larger widget surfaces a restrained floating depth without
                // adding heavy shadows to the small transport and navigation controls.
                if shape.width >= 100.0 && shape.height >= 44.0 {
                    let shadow_rect = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: rect.left,
                            top: rect.top + 2.0 * scale,
                            right: rect.right,
                            bottom: rect.bottom + 2.0 * scale,
                        },
                        radiusX: shape.radius.max(0.0) * scale,
                        radiusY: shape.radius.max(0.0) * scale,
                    };
                    let shadow = self.context.CreateSolidColorBrush(
                        &D2D1_COLOR_F {
                            r: 0.0, g: 0.0, b: 0.0,
                            a: if style.light_theme { 0.075 } else { 0.18 },
                        },
                        None,
                    )?;
                    self.context.FillRoundedRectangle(&shadow_rect, &shadow);
                }
                let fill = self.context.CreateSolidColorBrush(
                    &D2D1_COLOR_F {
                        r: shape.fill[0] as f32 / 255.0,
                        g: shape.fill[1] as f32 / 255.0,
                        b: shape.fill[2] as f32 / 255.0,
                        a: shape.fill[3] as f32 / 255.0,
                    },
                    None,
                )?;
                self.context.FillRoundedRectangle(&rounded, &fill);
                if shape.stroke_width > 0.0 && shape.stroke[3] > 0 {
                    let stroke = self.context.CreateSolidColorBrush(
                        &D2D1_COLOR_F {
                            r: shape.stroke[0] as f32 / 255.0,
                            g: shape.stroke[1] as f32 / 255.0,
                            b: shape.stroke[2] as f32 / 255.0,
                            a: shape.stroke[3] as f32 / 255.0,
                        },
                        None,
                    )?;
                    self.context.DrawRoundedRectangle(&rounded, &stroke, shape.stroke_width * scale, None);
                }
            }

            if let Some(art) = artwork {
                let recreate = self.artwork_cache.as_ref().map(|(pixels, width, height, _)| {
                    pixels.as_ref() != art.bgra_premultiplied.as_ref()
                        || *width != art.width || *height != art.height
                }).unwrap_or(true);
                if recreate {
                    let bitmap_properties = D2D1_BITMAP_PROPERTIES1 {
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                        },
                        dpiX: 96.0,
                        dpiY: 96.0,
                        bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                        colorContext: std::mem::ManuallyDrop::new(None),
                    };
                    let bitmap = self.context.CreateBitmap(
                        D2D_SIZE_U { width: art.width, height: art.height },
                        Some(art.bgra_premultiplied.as_ptr() as *const std::ffi::c_void),
                        art.width.saturating_mul(4),
                        &bitmap_properties,
                    )?;
                    self.artwork_cache = Some((Arc::clone(&art.bgra_premultiplied), art.width, art.height, bitmap));
                }
                if let Some((_, _, _, bitmap)) = self.artwork_cache.as_ref() {
                    let destination = D2D_RECT_F {
                        left: art.x * scale,
                        top: art.y * scale,
                        right: (art.x + art.size) * scale,
                        bottom: (art.y + art.size) * scale,
                    };
                    self.context.DrawBitmap(bitmap, Some(&destination), 1.0,
                        D2D1_INTERPOLATION_MODE_LINEAR, None, None);
                }
            }

            for run in text_runs {
                let size_key = (run.font_size.clamp(8.0, 64.0) * scale * font_scale * 10.0).round() as u32;
                let effective_monospace = run.monospace || force_monospace;
                let key = (size_key, run.bold, effective_monospace);
                if !self.text_formats.contains_key(&key) {
                    let font_name = if effective_monospace { w!("Consolas") } else { w!("Segoe UI") };
                    let format = self.text_factory.CreateTextFormat(
                        font_name,
                        None,
                        if run.bold { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL },
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        size_key as f32 / 10.0,
                        w!("ru-RU"),
                    )?;
                    // Island labels are single-line UI elements; wrapping spills into adjacent cards.
                    format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                    self.text_formats.insert(key, format);
                }
                let brush = self.context.CreateSolidColorBrush(
                    &D2D1_COLOR_F {
                        r: run.color[0] as f32 / 255.0,
                        g: run.color[1] as f32 / 255.0,
                        b: run.color[2] as f32 / 255.0,
                        a: run.color[3] as f32 / 255.0,
                    },
                    None,
                )?;
                let utf16: Vec<u16> = run.text.encode_utf16().collect();
                let text_rect = D2D_RECT_F {
                    left: run.x * scale,
                    top: run.y * scale,
                    right: (run.x + run.width).max(run.x + 1.0) * scale,
                    bottom: (run.y + run.height).max(run.y + 1.0) * scale,
                };
                let format = self.text_formats.get(&key).expect("text format was inserted");
                self.context.DrawText(
                    &utf16,
                    format,
                    &text_rect,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
            self.context.EndDraw(None, None)?;
            self.swap_chain.Present(1, DXGI_PRESENT(0)).ok()?;
        }
        Ok(())
    }


    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        let width = width.max(1);
        let height = height.max(1);
        if self.width == width && self.height == height {
            return Ok(());
        }
        // Recreate the composition target bitmap after the swap chain is resized.
        unsafe {
            self.context.SetTarget(None);
            self.swap_chain.ResizeBuffers(
                0,
                width,
                height,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                Default::default(),
            )?;
            let back_buffer: IDXGISurface = self.swap_chain.GetBuffer(0)?;
            let bitmap_properties = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let target_bitmap = self.context.CreateBitmapFromDxgiSurface(&back_buffer, Some(&bitmap_properties))?;
            self.context.SetTarget(&target_bitmap);
        }
        self.width = width;
        self.height = height;
        Ok(())
    }
}
