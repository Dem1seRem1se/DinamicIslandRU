//! Native Windows renderer for the Dynamic Island glass surface.
//!
//! The surface is rendered directly into a premultiplied-alpha DXGI composition
//! swap chain. Direct2D owns all drawing; DirectComposition owns presentation.
//! This module is intentionally independent from eframe so the island can be
//! migrated without disturbing the main application window.

#![cfg(windows)]

use windows::core::{Interface, Result};
use windows::Win32::{
    Foundation::{HMODULE, HWND},
    Graphics::{
        Direct2D::{
            Common::{
                D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
                D2D1_GRADIENT_STOP, D2D1_POINT_2F, D2D1_RECT_F,
            },
            D2D1CreateDevice, ID2D1DeviceContext, ID2D1Factory, ID2D1RenderTarget,
            D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET,
            D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
            D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
        },
        Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1},
        Direct3D11::{
            D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
        },
        DirectComposition::{DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual},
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
}

impl Default for GlassStyle {
    fn default() -> Self {
        Self {
            accent: [88, 156, 255],
            opacity: 0.92,
            glow: 0.55,
            radius: 30.0,
            border_strength: 0.55,
        }
    }
}

pub struct NativeGlassRenderer {
    context: ID2D1DeviceContext,
    factory: ID2D1Factory,
    swap_chain: IDXGISwapChain1,
    _composition_device: IDCompositionDevice,
    _composition_target: IDCompositionTarget,
    _composition_visual: IDCompositionVisual,
    width: u32,
    height: u32,
}

impl NativeGlassRenderer {
    /// Attach a premultiplied-alpha Direct2D surface to an existing borderless HWND.
    /// The caller owns the HWND and its message loop.
    pub unsafe fn new(hwnd: HWND, width: u32, height: u32) -> Result<Self> {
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
            width,
            height,
        })
    }

    /// Draw the project's Liquid Glass body using the saved design values.
    /// All colors are supplied as straight-alpha inputs; Direct2D writes the
    /// premultiplied result required by the composition swap chain.
    pub fn draw_glass(&self, style: GlassStyle, animation_time: f32) -> Result<()> {
        let opacity = style.opacity.clamp(0.0, 1.0);
        let glow = style.glow.clamp(0.0, 1.0);
        let border = style.border_strength.clamp(0.0, 1.0);
        let radius = style.radius.clamp(8.0, self.height as f32 * 0.5);

        unsafe {
            let target: ID2D1RenderTarget = self.context.cast()?;
            self.context.BeginDraw();
            self.context.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));

            let rect = D2D1_RECT_F {
                left: 0.75,
                top: 0.75,
                right: self.width as f32 - 0.75,
                bottom: self.height as f32 - 0.75,
            };
            let rounded = D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius };

            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: D2D1_COLOR_F { r: 0.25, g: 0.28, b: 0.36, a: opacity },
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: D2D1_COLOR_F { r: 0.055, g: 0.070, b: 0.105, a: opacity },
                },
            ];
            let stop_collection = target.CreateGradientStopCollection(&stops, Default::default(), Default::default())?;
            let gradient = target.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D1_POINT_2F { x: 0.0, y: 0.0 },
                    endPoint: D2D1_POINT_2F { x: 0.0, y: self.height as f32 },
                },
                None,
                &stop_collection,
            )?;
            target.FillRoundedRectangle(&rounded, &gradient);

            let ar = style.accent[0] as f32 / 255.0;
            let ag = style.accent[1] as f32 / 255.0;
            let ab = style.accent[2] as f32 / 255.0;
            let pulse = 0.5 + 0.5 * (animation_time * 0.85).sin();
            let glow_brush = target.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: ar,
                    g: ag,
                    b: ab,
                    a: opacity * glow * (0.10 + pulse * 0.035),
                },
                None,
            )?;
            let glow_rect = D2D1_ROUNDED_RECT {
                rect: D2D1_RECT_F {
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
                &D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: opacity * 0.055 },
                None,
            )?;
            let sheen_rect = D2D1_ROUNDED_RECT {
                rect: D2D1_RECT_F {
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
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: opacity * (0.12 + border * 0.20),
                },
                None,
            )?;
            target.DrawRoundedRectangle(&rounded, &rim_brush, 1.0, None);

            let accent_rim = target.CreateSolidColorBrush(
                &D2D1_COLOR_F { r: ar, g: ag, b: ab, a: opacity * border * 0.20 },
                None,
            )?;
            let inner = D2D1_ROUNDED_RECT {
                rect: D2D1_RECT_F {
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
                D2D1_POINT_2F { x: radius * 0.9, y: 1.5 },
                D2D1_POINT_2F { x: self.width as f32 - radius * 0.9, y: 1.5 },
                &top_line,
                1.0,
                None,
            );

            self.context.EndDraw(None, None)?;
            self.swap_chain.Present(1, DXGI_PRESENT(0)).ok()?;
        }
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        self.width = width.max(1);
        self.height = height.max(1);
        // Recreate the composition target bitmap after the swap chain is resized.
        unsafe {
            self.context.SetTarget(None);
            self.swap_chain.ResizeBuffers(
                0,
                self.width,
                self.height,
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
        Ok(())
    }
}
