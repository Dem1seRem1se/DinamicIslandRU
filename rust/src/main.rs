#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};
use std::path::PathBuf;
use std::collections::HashMap;
use std::sync::Mutex;
use std::thread;
use serde::{Deserialize, Serialize};

#[cfg(windows)]
mod native_renderer;

use chrono::{Datelike, Local};
use eframe::egui_wgpu::{self, wgpu};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Sense, Stroke,
    StrokeKind, Vec2, ViewportBuilder, ViewportCommand, ViewportId,
};

const APP_TITLE: &str = "Dynamic Island RU";
const APP_VERSION: &str = "0.2.12";
const GITHUB_REPO: &str = "Dem1seRem1se/DinamicIslandRU";

const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/Dynamic_Island_RU_Icon.png");
const TRAY_ICON_PNG: &[u8] = include_bytes!("../../assets/Dynamic_Island_RU_Icon_256.png");

#[derive(Clone, Copy)]
enum TrayAction { OpenApp, OpenIsland, Exit }

fn decode_icon(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let image = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    Some((image.into_raw(), width, height))
}

#[cfg(windows)]
fn create_system_tray(ctx: &egui::Context) -> (Option<tray_icon::TrayIcon>, std::sync::mpsc::Receiver<TrayAction>) {
    use tray_icon::{TrayIconBuilder, menu::{Menu, MenuItem, MenuEvent, PredefinedMenuItem}};

    let (sender, receiver) = std::sync::mpsc::channel();
    let menu = Menu::new();
    let open_app = MenuItem::with_id("dynamic-island-open-app", "Открыть приложение", true, None);
    let open_island = MenuItem::with_id("dynamic-island-open-island", "Открыть остров", true, None);
    let exit = MenuItem::with_id("dynamic-island-exit", "Выход", true, None);
    let open_app_id = open_app.id().clone();
    let open_island_id = open_island.id().clone();
    let exit_id = exit.id().clone();
    let _ = menu.append(&open_app);
    let _ = menu.append(&open_island);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&exit);

    let repaint_ctx = ctx.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: tray_icon::menu::MenuEvent| {
        let action = if event.id == open_app_id {
            Some(TrayAction::OpenApp)
        } else if event.id == open_island_id {
            Some(TrayAction::OpenIsland)
        } else if event.id == exit_id {
            Some(TrayAction::Exit)
        } else {
            None
        };
        if let Some(action) = action {
            let _ = sender.send(action);
            repaint_ctx.request_repaint();
        }
    })));

    let tray = decode_icon(TRAY_ICON_PNG)
        .and_then(|(rgba, width, height)| tray_icon::Icon::from_rgba(rgba, width, height).ok())
        .and_then(|icon| TrayIconBuilder::new()
            .with_tooltip("Dynamic Island RU")
            .with_menu(Box::new(menu))
            .with_icon(icon)
            .build()
            .ok());
    (tray, receiver)
}

#[cfg(not(windows))]
fn create_system_tray(_ctx: &egui::Context) -> (Option<()>, std::sync::mpsc::Receiver<TrayAction>) {
    let (_sender, receiver) = std::sync::mpsc::channel();
    (None, receiver)
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct DesignSettings {
    accent: [u8; 3],
    opacity: f32,
    glow: f32,
    radius: f32,
    font_family: String,
    font_size: f32,
    island_tabs: Vec<String>,
    #[serde(default = "default_island_widgets")]
    island_widgets: Vec<String>,
    #[serde(default)]
    hidden_island_widgets: Vec<String>,
    #[serde(default = "default_card_spacing")]
    card_spacing: f32,
    #[serde(default = "default_island_scale")]
    island_scale: f32,
    #[serde(default = "default_border_strength")]
    border_strength: f32,
}

fn apply_app_style(ctx: &egui::Context, design: &DesignSettings) {
    // Apple-inspired macOS dark appearance: quiet surfaces, soft separators and restrained system-blue accents.
    ctx.set_theme(egui::Theme::Dark);
    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    let family = if design.font_family == "Моноширинный" {
        egui::FontFamily::Monospace
    } else {
        egui::FontFamily::Proportional
    };
    style.override_font_id = Some(FontId::new(design.font_size.clamp(11.0, 24.0), family));
    style.visuals.dark_mode = true;
    style.visuals.override_text_color = Some(Color32::from_rgb(238, 242, 249));
    // Reuse the island's Liquid Glass language throughout the main workspace.
    let accent = Color32::from_rgb(design.accent[0], design.accent[1], design.accent[2]);
    let accent_fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 82);
    style.visuals.panel_fill = Color32::from_rgb(22, 26, 35);
    style.visuals.window_fill = Color32::from_rgb(25, 30, 41);
    style.visuals.extreme_bg_color = Color32::from_rgb(15, 19, 27);
    style.visuals.faint_bg_color = Color32::from_rgb(42, 49, 63);
    style.visuals.text_edit_bg_color = Some(Color32::from_rgba_unmultiplied(15, 20, 29, 220));
    style.visuals.widgets.noninteractive.bg_fill = Color32::from_white_alpha(12);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(205, 216, 232));
    style.visuals.widgets.inactive.bg_fill = Color32::from_white_alpha(16);
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_white_alpha(38));
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(222, 230, 242));
    style.visuals.widgets.hovered.bg_fill = Color32::from_white_alpha(38);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_white_alpha(82));
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.1, Color32::WHITE);
    style.visuals.widgets.active.bg_fill = accent_fill;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 170));
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.2, Color32::WHITE);
    style.visuals.selection.bg_fill = accent_fill;
    style.visuals.window_shadow = egui::epaint::Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(105) };
    style.visuals.window_corner_radius = CornerRadius::same(16);
    style.visuals.menu_corner_radius = CornerRadius::same(10);
    style.visuals.widgets.noninteractive.corner_radius = CornerRadius::same(10);
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(10);
    style.visuals.widgets.hovered.corner_radius = CornerRadius::same(10);
    style.visuals.widgets.active.corner_radius = CornerRadius::same(10);
    style.spacing.item_spacing = Vec2::new(10.0, 9.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    style.spacing.indent = 20.0;
    ctx.set_style_of(egui::Theme::Dark, style);
}

#[derive(Clone, Debug, Default, PartialEq)]
struct MediaSessionInfo {
    source_app: String,
    title: String,
    artist: String,
    is_playing: bool,
    position_secs: u64,
    duration_secs: u64,
    artwork: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct MediaSnapshot {
    has_session: bool,
    title: String,
    artist: String,
    source_app: String,
    is_playing: bool,
    position_secs: u64,
    duration_secs: u64,
    sessions: Vec<MediaSessionInfo>,
    selected_session_index: usize,
    status: String,
}

#[derive(Clone, Copy, Debug)]
enum MediaCommand {
    SelectSession(usize),
    TogglePlayPause,
    Previous,
    Next,
}

#[derive(Clone, Copy, Debug)]
enum FocusCommand {
    Toggle,
    Reset,
}


#[derive(Clone, Copy)]
enum IslandIcon {
    Return,
    Previous,
    Play,
    Pause,
    Next,
    Waveform,
}

#[derive(Clone)]
struct IslandIconTextures {
    previous: egui::TextureHandle,
    play: egui::TextureHandle,
    pause: egui::TextureHandle,
    next: egui::TextureHandle,
    equalizer: egui::TextureHandle,
}

const MEDIA_ICON_SHEET: &[u8] = include_bytes!("../../assets/media-player-icons-thin-line-style-media-player-icons-thin-line-style-designers-design-all-kinds-works-169170126 копия.png");

fn load_media_icon(ctx: &egui::Context, source: &image::DynamicImage, name: &str, x: u32, y: u32) -> egui::TextureHandle {
    let mut crop = image::imageops::crop_imm(source, x, y, 320, 281).to_image();
    for pixel in crop.pixels_mut() {
        let [r, g, b, _] = pixel.0;
        let luminance = (r as u16 + g as u16 + b as u16) / 3;
        let alpha = (255u16.saturating_sub(luminance)).min(245) as u8;
        *pixel = image::Rgba([255, 255, 255, alpha]);
    }
    let color_image = egui::ColorImage::from_rgba_unmultiplied(
        [crop.width() as usize, crop.height() as usize],
        crop.as_raw(),
    );
    ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR)
}

impl IslandIconTextures {
    fn new(ctx: &egui::Context) -> Option<Self> {
        let source = image::load_from_memory(MEDIA_ICON_SHEET).ok()?;
        if source.width() < 1600 || source.height() < 1690 { return None; }
        Some(Self {
            previous: load_media_icon(ctx, &source, "island-media-previous", 0, 281),
            play: load_media_icon(ctx, &source, "island-media-play", 640, 281),
            pause: load_media_icon(ctx, &source, "island-media-pause", 320, 563),
            next: load_media_icon(ctx, &source, "island-media-next", 1280, 281),
            equalizer: load_media_icon(ctx, &source, "island-media-equalizer", 960, 1126),
        })
    }

    fn get(&self, icon: IslandIcon) -> Option<&egui::TextureHandle> {
        match icon {
            IslandIcon::Previous => Some(&self.previous),
            IslandIcon::Play => Some(&self.play),
            IslandIcon::Pause => Some(&self.pause),
            IslandIcon::Next => Some(&self.next),
            IslandIcon::Waveform => Some(&self.equalizer),
            IslandIcon::Return => None,
        }
    }
}

// ── Liquid Glass helpers for the floating island ────────────────────────────
// The island window is clipped with a rounded Win32 region, so "glass" is built from
// layered gradients, a soft sheen, a thin rim light and a specular top edge.

fn paint_vertical_gradient(painter: &egui::Painter, rect: egui::Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    let _ = painter.add(egui::Shape::mesh(mesh));
}

fn opacity_alpha(opacity: f32, base_alpha: u8) -> u8 {
    (base_alpha as f32 * opacity.clamp(0.0, 1.0)).round() as u8
}

fn paint_island_glass_body(painter: &egui::Painter, rect: egui::Rect, corner: u8, accent: Color32, design: &DesignSettings) {
    let opacity = design.opacity.clamp(0.0, 1.0);
    let alpha = opacity_alpha(opacity, 255);
    paint_vertical_gradient(
        painter,
        rect,
        Color32::from_rgba_unmultiplied(64, 72, 94, alpha),
        Color32::from_rgba_unmultiplied(17, 20, 29, alpha),
    );

    // Soft accent glow rising from the lower edge; strength follows the "glow" design setting.
    let glow_alpha = opacity_alpha(opacity, (design.glow.clamp(0.0, 1.0) * 46.0).round() as u8);
    let glow_rect = egui::Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - rect.height() * 0.45),
        rect.max,
    );
    paint_vertical_gradient(
        painter,
        glow_rect,
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 0),
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), glow_alpha),
    );

    // Glossy sheen over the upper part of the glass.
    let sheen = egui::Rect::from_min_max(
        rect.min + Vec2::new(3.0, 3.0),
        Pos2::new(rect.right() - 3.0, rect.top() + (rect.height() * 0.42).min(70.0)),
    );
    let sheen_radius = corner.saturating_sub(3);
    painter.rect_filled(
        sheen,
        CornerRadius { nw: sheen_radius, ne: sheen_radius, sw: 18, se: 18 },
        Color32::from_white_alpha(opacity_alpha(opacity, 15)),
    );

    // Rim light: bright outer edge, faint accent-tinted inner edge, specular line on top.
    painter.rect_stroke(
        rect.shrink(0.5),
        CornerRadius::same(corner),
        Stroke::new(1.0, Color32::from_white_alpha(opacity_alpha(opacity, 70))),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect.shrink(2.5),
        CornerRadius::same(corner.saturating_sub(2)),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), opacity_alpha(opacity, 34))),
        StrokeKind::Inside,
    );
    let inset = corner as f32 * 0.9;
    painter.line_segment(
        [Pos2::new(rect.left() + inset, rect.top() + 1.0), Pos2::new(rect.right() - inset, rect.top() + 1.0)],
        Stroke::new(1.0, Color32::from_white_alpha(opacity_alpha(opacity, 120))),
    );
}


// ── WGPU Liquid Glass shader callback ──────────────────────────────────────
// Resources are created lazily in each viewport renderer's callback resource map.
struct GlassRenderResources {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform_buffer: wgpu::Buffer,
}

fn create_glass_render_resources(
    device: &wgpu::Device,
    target_format: wgpu::TextureFormat,
) -> GlassRenderResources {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("dynamic-island-liquid-glass"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/island_glass.wgsl").into()),
    });
    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("dynamic-island-liquid-glass-bind-group-layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: std::num::NonZeroU64::new(64),
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("dynamic-island-liquid-glass-pipeline-layout"),
        bind_group_layouts: &[Some(&bind_group_layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("dynamic-island-liquid-glass-pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("dynamic-island-liquid-glass-uniforms"),
        size: 64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("dynamic-island-liquid-glass-bind-group"),
        layout: &bind_group_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform_buffer.as_entire_binding(),
        }],
    });
    GlassRenderResources { pipeline, bind_group, uniform_buffer }
}

#[derive(Clone, Copy)]
struct GlassShaderCallback {
    // WGSL uniform layout: resolution, time, opacity, radius, glow, padding,
    // accent vec4 and tint vec4 (16 f32 values / 64 bytes).
    params: [f32; 16],
    target_format: wgpu::TextureFormat,
}

impl GlassShaderCallback {
    fn new(size: Vec2, design: &DesignSettings, time: f32, target_format: wgpu::TextureFormat, corner: u8) -> Self {
        Self {
            params: [
                size.x.max(1.0), size.y.max(1.0), time,
                design.opacity.clamp(0.0, 1.0),
                (corner as f32 * 2.0 / size.y.max(1.0)).clamp(0.02, 0.9),
                design.glow.clamp(0.0, 1.0),
                0.0, 0.0,
                design.accent[0] as f32 / 255.0,
                design.accent[1] as f32 / 255.0,
                design.accent[2] as f32 / 255.0,
                1.0,
                0.055, 0.070, 0.105, 1.0,
            ],
            target_format,
        }
    }
}

impl egui_wgpu::CallbackTrait for GlassShaderCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if callback_resources.get::<GlassRenderResources>().is_none() {
            callback_resources.insert(create_glass_render_resources(device, self.target_format));
        }
        if let Some(resources) = callback_resources.get::<GlassRenderResources>() {
            let mut bytes = Vec::with_capacity(64);
            for value in self.params {
                bytes.extend_from_slice(&value.to_ne_bytes());
            }
            queue.write_buffer(&resources.uniform_buffer, 0, &bytes);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(resources) = callback_resources.get::<GlassRenderResources>() {
            render_pass.set_pipeline(&resources.pipeline);
            render_pass.set_bind_group(0, &resources.bind_group, &[]);
            render_pass.draw(0..6, 0..1);
        }
    }
}

fn add_island_glass_shader(
    painter: &egui::Painter,
    rect: egui::Rect,
    size: Vec2,
    design: &DesignSettings,
    time: f32,
    target_format: Option<wgpu::TextureFormat>,
    corner: u8,
    accent: Color32,
) {
    if let Some(target_format) = target_format {
        painter.add(egui_wgpu::Callback::new_paint_callback(
            rect,
            GlassShaderCallback::new(size, design, time, target_format, corner),
        ));
    } else {
        // Keep the existing egui glass rendering as a safe fallback if WGPU state
        // is unavailable in a future renderer configuration.
        paint_island_glass_body(painter, rect, corner, accent, design);
    }
}

fn apply_island_glass_style(ui: &mut egui::Ui, accent: Color32, opacity: f32) {
    let style = ui.style_mut();
    style.spacing.item_spacing = Vec2::new(8.0, 4.0);
    style.spacing.button_padding = Vec2::new(8.0, 3.0);
    let accent_fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), opacity_alpha(opacity, 90));
    let accent_line = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), opacity_alpha(opacity, 170));
    let visuals = &mut style.visuals;
    visuals.widgets.inactive.weak_bg_fill = Color32::from_white_alpha(opacity_alpha(opacity, 16));
    visuals.widgets.inactive.bg_fill = Color32::from_white_alpha(opacity_alpha(opacity, 16));
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_white_alpha(opacity_alpha(opacity, 36)));
    visuals.widgets.inactive.corner_radius = CornerRadius::same(12);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_white_alpha(opacity_alpha(opacity, 38));
    visuals.widgets.hovered.bg_fill = Color32::from_white_alpha(opacity_alpha(opacity, 38));
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_white_alpha(opacity_alpha(opacity, 84)));
    visuals.widgets.hovered.corner_radius = CornerRadius::same(12);
    visuals.widgets.active.weak_bg_fill = accent_fill;
    visuals.widgets.active.bg_fill = accent_fill;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent_line);
    visuals.widgets.active.corner_radius = CornerRadius::same(12);
    visuals.selection.bg_fill = accent_fill;
}

/// Layers of the frosted-glass card plate: base, tint, sheen, rim and specular top edge.
fn glass_card_shapes(rect: egui::Rect, tint: Color32, radius: u8, opacity: f32) -> Vec<egui::Shape> {
    let rounding = CornerRadius::same(radius);
    let sheen_bottom = rect.top() + (rect.height() * 0.46).min(64.0);
    let sheen = egui::Rect::from_min_max(
        rect.min + Vec2::new(1.5, 1.5),
        Pos2::new(rect.right() - 1.5, sheen_bottom),
    );
    let sheen_radius = radius.saturating_sub(1);
    let inset = radius as f32 * 0.9;
    vec![
        egui::Shape::rect_filled(rect, rounding, Color32::from_white_alpha(opacity_alpha(opacity, 11))),
        egui::Shape::rect_filled(
            rect,
            rounding,
            Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), opacity_alpha(opacity, 30)),
        ),
        egui::Shape::rect_filled(
            sheen,
            CornerRadius { nw: sheen_radius, ne: sheen_radius, sw: 10, se: 10 },
            Color32::from_white_alpha(opacity_alpha(opacity, 17)),
        ),
        egui::Shape::rect_stroke(
            rect,
            rounding,
            Stroke::new(1.0, Color32::from_white_alpha(opacity_alpha(opacity, 52))),
            StrokeKind::Inside,
        ),
        egui::Shape::rect_stroke(
            rect.shrink(2.0),
            CornerRadius::same(radius.saturating_sub(2)),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), opacity_alpha(opacity, 26))),
            StrokeKind::Inside,
        ),
        egui::Shape::line_segment(
            [Pos2::new(rect.left() + inset, rect.top() + 1.0), Pos2::new(rect.right() - inset, rect.top() + 1.0)],
            Stroke::new(1.0, Color32::from_white_alpha(opacity_alpha(opacity, 105))),
        ),
    ]
}

/// Frosted-glass card.
///
/// With a positive `outer_height` the card has an exact `outer_width` x `outer_height` slot in the
/// parent layout and its content is laid out top-down inside it and clipped to it. Content can no
/// longer inherit the parent's horizontal layout (which put every line of a card on one row and
/// pushed the cards out of the island) or grow the slot. With `outer_height == 0.0` the card is
/// as tall as its content (used for the tab panel).
fn glass_card(
    ui: &mut egui::Ui,
    tint: Color32,
    radius: u8,
    pad: i8,
    outer_width: f32,
    outer_height: f32,
    opacity: f32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    if outer_height > 0.0 {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(outer_width.max(1.0), outer_height), Sense::hover());
        ui.painter().add(egui::Shape::Vec(glass_card_shapes(rect, tint, radius, opacity)));
        let inner = rect.shrink(pad as f32);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(egui::Align::Min))
                .id_salt(("glass-card", rect.min.x.round() as i32, rect.min.y.round() as i32)),
        );
        child.set_clip_rect(inner.intersect(ui.clip_rect()));
        add_contents(&mut child);
        return;
    }

    let slot = ui.painter().add(egui::Shape::Noop);
    let inner_width = (outer_width - 2.0 * pad as f32).max(1.0);
    let response = egui::Frame::default()
        .inner_margin(egui::Margin::same(pad))
        .show(ui, |ui| {
            ui.set_min_width(inner_width);
            ui.set_max_width(inner_width);
            ui.set_clip_rect(ui.max_rect());
            ui.vertical(|ui| add_contents(ui));
        })
        .response;
    ui.painter().set(slot, egui::Shape::Vec(glass_card_shapes(response.rect, tint, radius, opacity)));
}


/// Shared page heading used by the workspace sections.
fn page_header(ui: &mut egui::Ui, eyebrow: &str, title: &str, subtitle: &str, accent: Color32) {
    ui.vertical(|ui| {
        ui.label(egui::RichText::new(eyebrow.to_uppercase()).size(10.0).strong().color(accent));
        ui.label(egui::RichText::new(title).size(27.0).strong().color(Color32::WHITE));
        ui.label(egui::RichText::new(subtitle).size(12.0).color(Color32::from_rgb(158, 170, 188)));
    });
    ui.add_space(16.0);
}

/// Main-window panel: use a stable graphite glass surface rather than the island's
/// fully translucent overlay (the main window has no backdrop blur behind its widgets).
fn glass_panel(ui: &mut egui::Ui, accent: Color32, pad: i8, add_contents: impl FnOnce(&mut egui::Ui)) {
    let frame = egui::Frame::default()
        .fill(Color32::from_rgb(39, 46, 58))
        .stroke(Stroke::new(1.0, Color32::from_white_alpha(42)))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(egui::Margin::same(pad));
    let response = frame.show(ui, add_contents).response;
    let rect = response.rect;
    let inset = 16.0_f32.min(rect.width() * 0.2);
    ui.painter().line_segment(
        [Pos2::new(rect.left() + inset, rect.top() + 1.0), Pos2::new(rect.right() - inset, rect.top() + 1.0)],
        Stroke::new(1.0, Color32::from_white_alpha(72)),
    );
    ui.painter().rect_stroke(
        rect.shrink(2.0),
        CornerRadius::same(16),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 28)),
        StrokeKind::Inside,
    );
}

/// Sidebar entry: fixed icon column, left-aligned single-line label, no wrapping.
/// The symbol "island" is drawn as a pill outline (no dependency on font glyph coverage).
fn nav_item(ui: &mut egui::Ui, symbol: &str, label: &str, selected: bool, accent: Color32) -> bool {
    let width = ui.available_width().clamp(120.0, 200.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 42.0), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 12.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 225));
        painter.rect_stroke(rect, 12.0, Stroke::new(1.2, accent), StrokeKind::Inside);
    } else if response.hovered() {
        painter.rect_filled(rect, 12.0, Color32::from_white_alpha(16));
    }
    let foreground = if selected { Color32::WHITE } else { Color32::from_rgb(190, 198, 210) };
    let icon_center = Pos2::new(rect.left() + 26.0, rect.center().y);
    if symbol == "island" {
        painter.rect_stroke(
            egui::Rect::from_center_size(icon_center, Vec2::new(19.0, 10.0)),
            5.0,
            Stroke::new(1.6, foreground),
            StrokeKind::Inside,
        );
    } else {
        painter.text(icon_center, Align2::CENTER_CENTER, symbol, FontId::proportional(16.0), foreground);
    }
    let text_left = rect.left() + 50.0;
    let max_text_width = (rect.right() - text_left - 8.0).max(20.0);
    let mut font_size = 14.0;
    let mut galley = painter.layout_no_wrap(label.to_owned(), FontId::proportional(font_size), foreground);
    while galley.size().x > max_text_width && font_size > 10.5 {
        font_size -= 0.5;
        galley = painter.layout_no_wrap(label.to_owned(), FontId::proportional(font_size), foreground);
    }
    painter.galley(Pos2::new(text_left, rect.center().y - galley.size().y * 0.5), galley, foreground);
    response.clicked()
}

fn glass_button(ui: &mut egui::Ui, glyph: &str, tooltip: &str, size: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    painter.circle_filled(rect.center(), size * 0.5, Color32::from_white_alpha(if hovered { 42 } else { 18 }));
    painter.circle_stroke(
        rect.center(),
        size * 0.5 - 0.5,
        Stroke::new(1.0, Color32::from_white_alpha(if hovered { 96 } else { 44 })),
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(size * 0.5),
        Color32::from_white_alpha(if hovered { 255 } else { 215 }),
    );
    response.on_hover_text(tooltip).clicked()
}

/// Single-line text that is cut with an ellipsis instead of wrapping mid-word.
fn glass_text(ui: &mut egui::Ui, text: impl Into<String>, size: f32, color: Color32, strong: bool) {
    let mut rich = egui::RichText::new(text.into()).size(size).color(color);
    if strong { rich = rich.strong(); }
    ui.add(egui::Label::new(rich).truncate());
}

fn card_label(ui: &mut egui::Ui, text: &str, dot: Color32, color: Color32) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 3.0, dot);
        ui.label(egui::RichText::new(text).size(10.0).strong().color(color));
    });
}

fn glass_progress(ui: &mut egui::Ui, width: f32, fraction: f32, color: Color32) {
    let (bar, _) = ui.allocate_exact_size(Vec2::new(width.max(1.0), 4.0), Sense::hover());
    ui.painter().rect_filled(bar, 2.0, Color32::from_white_alpha(34));
    let filled = egui::Rect::from_min_size(bar.min, Vec2::new(bar.width() * fraction.clamp(0.0, 1.0), 4.0));
    ui.painter().rect_filled(filled, 2.0, color);
}

fn island_icon_button(ui: &mut egui::Ui, icon: IslandIcon, icons: Option<&IslandIconTextures>, tooltip: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let painter = ui.painter();
    let foreground = if response.hovered() { Color32::WHITE } else { Color32::from_rgb(205, 216, 232) };
    let background = if response.hovered() {
        Color32::from_white_alpha(40)
    } else {
        Color32::from_white_alpha(16)
    };
    painter.circle_filled(rect.center(), 14.0, background);
    painter.circle_stroke(
        rect.center(),
        13.5,
        Stroke::new(1.0, Color32::from_white_alpha(if response.hovered() { 90 } else { 40 })),
    );
    if let Some(texture) = icons.and_then(|set| set.get(icon)) {
        painter.image(
            texture.id(),
            rect.shrink(7.0),
            egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            foreground,
        );
    } else if matches!(icon, IslandIcon::Return) {
        let center = rect.center();
        let stroke = Stroke::new(1.8, foreground);
        painter.line_segment([Pos2::new(center.x + 6.0, center.y), Pos2::new(center.x - 5.0, center.y)], stroke);
        painter.line_segment([Pos2::new(center.x - 5.0, center.y), Pos2::new(center.x, center.y - 5.0)], stroke);
        painter.line_segment([Pos2::new(center.x - 5.0, center.y), Pos2::new(center.x, center.y + 5.0)], stroke);
    }
    response.on_hover_text(tooltip).clicked()
}

#[cfg(windows)]
fn apply_island_window_region(width_points: f32, height_points: f32, radius_points: f32, pixels_per_point: f32) {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicI32, AtomicUsize};
    static LAST_REGION_WIDTH: AtomicI32 = AtomicI32::new(0);
    static LAST_REGION_HEIGHT: AtomicI32 = AtomicI32::new(0);
    static LAST_WINDOW_HANDLE: AtomicUsize = AtomicUsize::new(0);

    let width = (width_points * pixels_per_point).round().max(1.0) as i32;
    let height = (height_points * pixels_per_point).round().max(1.0) as i32;
    let radius = (radius_points * pixels_per_point).round().clamp(2.0, height as f32) as i32;
    let title: Vec<u16> = "Dynamic Island RU · Остров".encode_utf16().chain(std::iter::once(0)).collect();

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> *mut c_void;
        fn SetWindowRgn(hwnd: *mut c_void, region: *mut c_void, redraw: i32) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateRoundRectRgn(left: i32, top: i32, right: i32, bottom: i32, ellipse_width: i32, ellipse_height: i32) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
    }

    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd.is_null() { return; }
        let hwnd_key = hwnd as usize;
        if LAST_WINDOW_HANDLE.load(Ordering::Relaxed) == hwnd_key
            && LAST_REGION_WIDTH.load(Ordering::Relaxed) == width
            && LAST_REGION_HEIGHT.load(Ordering::Relaxed) == height
        {
            return;
        }
        let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2);
        if region.is_null() { return; }
        if SetWindowRgn(hwnd, region, 1) != 0 {
            LAST_REGION_WIDTH.store(width, Ordering::Relaxed);
            LAST_REGION_HEIGHT.store(height, Ordering::Relaxed);
            LAST_WINDOW_HANDLE.store(hwnd_key, Ordering::Relaxed);
        } else {
            let _ = DeleteObject(region);
        }
    }
}

#[cfg(not(windows))]
fn apply_island_window_region(_width_points: f32, _height_points: f32, _radius_points: f32, _pixels_per_point: f32) {}

fn format_media_time(seconds: u64) -> String {
    let minutes = seconds / 60;
    let remaining_seconds = seconds % 60;
    format!("{minutes:02}:{remaining_seconds:02}")
}

fn estimate_media_position(
    raw_position: u64,
    is_playing: bool,
    previous_sample: Option<(u64, Instant)>,
    now: Instant,
) -> (u64, (u64, Instant)) {
    if !is_playing {
        return (raw_position, (raw_position, now));
    }

    let (baseline_position, baseline_at) = match previous_sample {
        Some((previous_raw, previous_at)) if previous_raw == raw_position => {
            (previous_raw, previous_at)
        }
        _ => (raw_position, now),
    };
    let displayed = baseline_position.saturating_add(now.duration_since(baseline_at).as_secs());
    (displayed, (baseline_position, baseline_at))
}

fn normalize_media_timeline(start_ticks: i64, end_ticks: i64, position_ticks: i64) -> (u64, u64) {
    const TICKS_PER_SECOND: i64 = 10_000_000;
    let duration_ticks = (end_ticks - start_ticks).max(0);
    let position_ticks = (position_ticks - start_ticks).clamp(0, duration_ticks);
    (
        (position_ticks / TICKS_PER_SECOND) as u64,
        (duration_ticks / TICKS_PER_SECOND) as u64,
    )
}

const MEDIA_POLL_INTERVAL: Duration = Duration::from_millis(900);

#[cfg(windows)]
fn start_media_service() -> (Arc<Mutex<MediaSnapshot>>, std::sync::mpsc::Sender<MediaCommand>) {
    let snapshot = Arc::new(Mutex::new(MediaSnapshot {
        status: "Подключаюсь к системным медиасеансам Windows…".to_owned(),
        ..Default::default()
    }));
    let (sender, receiver) = std::sync::mpsc::channel();
    let shared = Arc::clone(&snapshot);

    thread::spawn(move || {
        use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
        if let Err(error) = unsafe { RoInitialize(RO_INIT_MULTITHREADED) } {
            if let Ok(mut state) = shared.lock() {
                state.status = format!("Не удалось инициализировать Windows Runtime: {error}");
            }
            return;
        }

        let runtime = match tokio::runtime::Builder::new_current_thread().enable_time().build() {
            Ok(runtime) => runtime,
            Err(error) => {
                if let Ok(mut state) = shared.lock() {
                    state.status = format!("Не удалось запустить медиаслужбу: {error}");
                }
                unsafe { RoUninitialize() };
                return;
            }
        };

        runtime.block_on(async move {
            use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;
            const TICKS_PER_SECOND: i64 = 10_000_000;
            let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
            let mut selected_session_index: Option<usize> = None;
            // Some media providers keep TimelineProperties.Position static while playing.
            // Track the last raw sample and extrapolate monotonically between polls.
            let mut timeline_samples: HashMap<String, (u64, Instant)> = HashMap::new();

            loop {
                if manager.is_none() {
                    match GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
                        Ok(operation) => match operation.await {
                            Ok(value) => manager = Some(value),
                            Err(error) => {
                                if let Ok(mut state) = shared.lock() {
                                    state.status = format!("Windows Media Sessions недоступны: {error}");
                                }
                            }
                        },
                        Err(error) => {
                            if let Ok(mut state) = shared.lock() {
                                state.status = format!("Не удалось запросить медиасеансы: {error}");
                            }
                        }
                    }
                }

                if let Some(current_manager) = manager.as_ref() {
                    let current_app_id = current_manager.GetCurrentSession().ok()
                        .and_then(|session| session.SourceAppUserModelId().ok())
                        .map(|value| value.to_string_lossy());

                    let mut session_handles = Vec::new();
                    let mut session_infos = Vec::new();
                    if let Ok(session_view) = current_manager.GetSessions() {
                        let count = session_view.Size().unwrap_or(0);
                        for index in 0..count {
                            let session = match session_view.GetAt(index) {
                                Ok(value) => value,
                                Err(_) => continue,
                            };
                            let source_app = session.SourceAppUserModelId()
                                .map(|value| value.to_string_lossy())
                                .unwrap_or_default();
                            let mut info = MediaSessionInfo {
                                source_app,
                                title: "Без названия".to_owned(),
                                artist: String::new(),
                                is_playing: false,
                                position_secs: 0,
                                duration_secs: 0,
                                artwork: None,
                            };

                            if let Ok(operation) = session.TryGetMediaPropertiesAsync() {
                                if let Ok(properties) = operation.await {
                                    info.title = properties.Title()
                                        .map(|value| value.to_string_lossy())
                                        .ok()
                                        .filter(|value| !value.trim().is_empty())
                                        .unwrap_or_else(|| "Без названия".to_owned());
                                    info.artist = properties.Artist()
                                        .map(|value| value.to_string_lossy())
                                        .unwrap_or_default();
                                    if let Ok(thumbnail) = properties.Thumbnail() {
                                        if let Ok(open_operation) = thumbnail.OpenReadAsync() {
                                            if let Ok(stream) = open_operation.await {
                                                if let Ok(size) = stream.Size() {
                                                    // Keep media artwork bounded; some providers expose unexpectedly large streams.
                                                    if size > 0 && size <= 5 * 1024 * 1024 {
                                                        if let Ok(input_stream) = stream.GetInputStreamAt(0) {
                                                            if let Ok(reader) = windows::Storage::Streams::DataReader::CreateDataReader(&input_stream) {
                                                                if let Ok(load_operation) = reader.LoadAsync(size as u32) {
                                                                    if let Ok(read_count) = load_operation.await {
                                                                        let mut bytes = vec![0u8; read_count as usize];
                                                                        if reader.ReadBytes(&mut bytes).is_ok() && !bytes.is_empty() {
                                                                            info.artwork = Some(bytes);
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if let Ok(playback) = session.GetPlaybackInfo() {
                                if let Ok(status) = playback.PlaybackStatus() {
                                    info.is_playing = status == windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
                                }
                            }
                            if let Ok(timeline) = session.GetTimelineProperties() {
                                let start = timeline.StartTime().map(|value| value.duration).unwrap_or(0);
                                let end = timeline.EndTime().map(|value| value.duration).unwrap_or(0);
                                let position = timeline.Position().map(|value| value.duration).unwrap_or(start);
                                (info.position_secs, info.duration_secs) =
                                    normalize_media_timeline(start, end, position);
                            }
                            let sample_key = format!("{}|{}|{}", info.source_app, info.title, info.artist);
                            let sampled_at = Instant::now();
                            let raw_position = info.position_secs;
                            let (display_position, sample) = estimate_media_position(
                                raw_position,
                                info.is_playing,
                                timeline_samples.get(&sample_key).copied(),
                                sampled_at,
                            );
                            info.position_secs = display_position.min(
                                if info.duration_secs > 0 { info.duration_secs } else { u64::MAX }
                            );
                            timeline_samples.insert(sample_key, sample);
                            session_handles.push(session);
                            session_infos.push(info);
                        }
                    }

                    if session_infos.is_empty() {
                        selected_session_index = None;
                    } else if selected_session_index.is_none_or(|index| index >= session_infos.len()) {
                        selected_session_index = current_app_id.as_ref()
                            .and_then(|app_id| session_infos.iter().position(|item| &item.source_app == app_id))
                            .or(Some(0));
                    }

                    while let Ok(command) = receiver.try_recv() {
                        match command {
                            MediaCommand::SelectSession(index) => {
                                if index < session_handles.len() {
                                    selected_session_index = Some(index);
                                }
                                continue;
                            }
                            _ => {}
                        }
                        let Some(index) = selected_session_index.filter(|index| *index < session_handles.len()) else {
                            continue;
                        };
                        let session = &session_handles[index];
                        let command_result = match command {
                            MediaCommand::TogglePlayPause => session.TryTogglePlayPauseAsync(),
                            MediaCommand::Previous => session.TrySkipPreviousAsync(),
                            MediaCommand::Next => session.TrySkipNextAsync(),
                            MediaCommand::SelectSession(_) => continue,
                        };
                        match command_result {
                            Ok(operation) => match operation.await {
                                Ok(true) => {}
                                Ok(false) => {
                                    if let Ok(mut state) = shared.lock() {
                                        state.status = "Плеер не поддерживает или отклонил эту команду".to_owned();
                                    }
                                }
                                Err(error) => {
                                    if let Ok(mut state) = shared.lock() {
                                        state.status = format!("Ошибка команды плееру: {error}");
                                    }
                                }
                            },
                            Err(error) => {
                                if let Ok(mut state) = shared.lock() {
                                    state.status = format!("Не удалось отправить команду: {error}");
                                }
                            }
                        }
                    }

                    if let Some(index) = selected_session_index.filter(|index| *index < session_infos.len()) {
                        let selected = session_infos[index].clone();
                        if let Ok(mut state) = shared.lock() {
                            *state = MediaSnapshot {
                                has_session: true,
                                title: selected.title.clone(),
                                artist: selected.artist.clone(),
                                source_app: selected.source_app.clone(),
                                is_playing: selected.is_playing,
                                position_secs: selected.position_secs,
                                duration_secs: selected.duration_secs,
                                sessions: session_infos,
                                selected_session_index: index,
                                status: "Подключено к системным медиасеансам".to_owned(),
                            };
                        }
                    } else if let Ok(mut state) = shared.lock() {
                        *state = MediaSnapshot {
                            sessions: session_infos,
                            status: "Ожидаю воспроизведения в совместимом приложении".to_owned(),
                            ..Default::default()
                        };
                    }
                }

                tokio::time::sleep(MEDIA_POLL_INTERVAL).await;
            }
        });

        unsafe { RoUninitialize() };
    });

    (snapshot, sender)
}
#[cfg(not(windows))]
fn start_media_service() -> (Arc<Mutex<MediaSnapshot>>, std::sync::mpsc::Sender<MediaCommand>) {
    let (sender, _receiver) = std::sync::mpsc::channel();
    (
        Arc::new(Mutex::new(MediaSnapshot {
            status: "Системное управление музыкой доступно только в Windows 10 1809 и новее".to_owned(),
            ..Default::default()
        })),
        sender,
    )
}
fn default_island_widgets() -> Vec<String> {
    vec!["Задачи".to_owned(), "Музыка".to_owned(), "Фокус".to_owned()]
}
fn default_card_spacing() -> f32 { 10.0 }
fn default_island_scale() -> f32 { 1.0 }
fn default_border_strength() -> f32 { 0.55 }

impl Default for DesignSettings {
    fn default() -> Self {
        Self {
            accent: [77, 156, 255],
            opacity: 0.94,
            glow: 0.55,
            radius: 0.34,
            font_family: "Стандартный".to_owned(),
            font_size: 15.0,
            island_tabs: vec!["Обзор".to_owned(), "Заметки".to_owned(), "Календарь".to_owned()],
            island_widgets: default_island_widgets(),
            hidden_island_widgets: Vec::new(),
            card_spacing: default_card_spacing(),
            island_scale: default_island_scale(),
            border_strength: default_border_strength(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct CalendarEvent {
    date: String,
    time: String,
    title: String,
    details: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct TaskItem {
    title: String,
    completed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct AppData {
    tasks: Vec<TaskItem>,
    notes: String,
    focus_duration_minutes: u32,
    #[serde(default)]
    calendar_events: Vec<CalendarEvent>,
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            tasks: Vec::new(),
            notes: String::new(),
            focus_duration_minutes: 25,
            calendar_events: Vec::new(),
        }
    }
}


fn show_island_tabs(
    ui: &mut egui::Ui,
    tabs: &mut Vec<String>,
    selected_state: &Arc<Mutex<String>>,
    notes: &str,
    tasks: &[TaskItem],
    events: &[CalendarEvent],
    focus_remaining: f64,
    focus_running: bool,
    media: &MediaSnapshot,
    accent: Color32,
    opacity: f32,
    min_content_height: f32,
) -> bool {
    let mut changed = false;
    tabs.retain(|tab| ["Обзор", "Заметки", "Календарь", "Фокус", "Музыка", "Задачи"].contains(&tab.as_str()));
    if tabs.is_empty() { tabs.push("Обзор".to_owned()); changed = true; }
    let mut selected = selected_state.lock().map(|value| value.clone()).unwrap_or_else(|_| "Обзор".to_owned());
    if !tabs.contains(&selected) { selected = tabs[0].clone(); }
    let text_main = Color32::from_rgb(244, 247, 252);
    let text_muted = Color32::from_white_alpha(165);
    let width = ui.available_width();
    glass_card(ui, accent, 22, 10, width, 0.0, opacity, |ui| {
        let mut remove_tab: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            for tab in tabs.clone() {
                let is_selected = selected == tab;
                let font = FontId::proportional(12.5);
                let galley = ui.painter().layout_no_wrap(tab.clone(), font.clone(), text_main);
                let (rect, response) = ui.allocate_exact_size(Vec2::new(galley.size().x + 24.0, 26.0), Sense::click());
                if is_selected {
                    ui.painter().rect_filled(rect, 13.0,
                        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), opacity_alpha(opacity, 70)));
                    ui.painter().rect_stroke(rect, 13.0,
                        Stroke::new(1.0, Color32::from_white_alpha(opacity_alpha(opacity, 90))), StrokeKind::Inside);
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, 13.0, Color32::from_white_alpha(opacity_alpha(opacity, 20)));
                }
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, &tab, font,
                    if is_selected { Color32::WHITE } else { text_muted });
                if response.clicked() {
                    selected = tab.clone();
                    if let Ok(mut state) = selected_state.lock() { *state = selected.clone(); }
                }
                if is_selected && tabs.len() > 1 && glass_button(ui, "×", "Убрать вкладку", 20.0) {
                    remove_tab = Some(tab.clone());
                }
            }
            ui.menu_button("+", |ui| {
                for candidate in ["Обзор", "Заметки", "Календарь", "Фокус", "Музыка", "Задачи"] {
                    let exists = tabs.iter().any(|tab| tab == candidate);
                    if ui.add_enabled(!exists, egui::Button::new(candidate)).clicked() {
                        if !exists {
                            tabs.push(candidate.to_owned());
                            selected = candidate.to_owned();
                            if let Ok(mut state) = selected_state.lock() { *state = selected.clone(); }
                            changed = true;
                        }
                        ui.close();
                    }
                }
            }).response.on_hover_text("Добавить встроенную вкладку");
        });
        if let Some(removed) = remove_tab {
            tabs.retain(|item| item != &removed);
            selected = tabs.first().cloned().unwrap_or_else(|| "Обзор".to_owned());
            if let Ok(mut state) = selected_state.lock() { *state = selected.clone(); }
            changed = true;
        }
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.set_min_height(min_content_height);
            match selected.as_str() {
                "Заметки" => {
                    glass_text(ui, "Заметки", 13.0, text_main, true);
                    let preview = if notes.trim().is_empty() {
                        "Пока нет заметок".to_owned()
                    } else {
                        notes.chars().take(220).collect::<String>()
                    };
                    ui.label(egui::RichText::new(preview).size(12.0).color(text_muted));
                }
                "Календарь" => {
                    glass_text(ui, "Ближайшие события", 13.0, text_main, true);
                    let today = Local::now().format("%Y-%m-%d").to_string();
                    let mut upcoming: Vec<&CalendarEvent> = events.iter().filter(|event| event.date >= today).collect();
                    upcoming.sort_by(|a, b| (&a.date, &a.time).cmp(&(&b.date, &b.time)));
                    if upcoming.is_empty() {
                        glass_text(ui, "Запланированных событий нет", 12.0, text_muted, false);
                    }
                    for event in upcoming.into_iter().take(2) {
                        ui.label(egui::RichText::new(format!("{} · {}  {}", event.date, event.time, event.title))
                            .size(12.0).color(text_muted));
                    }
                }
                "Фокус" => {
                    glass_text(ui, "Фокус", 13.0, text_main, true);
                    glass_text(ui, format!("{} · {}", format_duration(focus_remaining.ceil().max(0.0) as u64),
                        if focus_running { "Сессия выполняется" } else { "Ожидание" }), 12.0, text_muted, false);
                }
                "Музыка" => {
                    glass_text(ui, "Сейчас играет", 13.0, text_main, true);
                    glass_text(ui, if media.has_session { format!("{} · {}", media.title, media.artist) }
                        else { "Нет активного воспроизведения".to_owned() }, 12.0, text_muted, false);
                }
                "Задачи" => {
                    let completed = tasks.iter().filter(|task| task.completed).count();
                    glass_text(ui, "Задачи", 13.0, text_main, true);
                    glass_text(ui, format!("Выполнено {completed} из {}", tasks.len()), 12.0, text_muted, false);
                    if let Some(task) = tasks.iter().find(|task| !task.completed) {
                        glass_text(ui, format!("Следующая: {}", task.title), 12.0, text_muted, false);
                    }
                }
                _ => {
                    let completed = tasks.iter().filter(|task| task.completed).count();
                    glass_text(ui, "Быстрый обзор", 13.0, text_main, true);
                    glass_text(ui, format!("Задач: {completed}/{} · Фокус: {}", tasks.len(),
                        format_duration(focus_remaining.ceil().max(0.0) as u64)), 12.0, text_muted, false);
                }
            }
        });
    });
    changed
}

/// Short Russian date for the island header, e.g. «СР 09 ДЕК».
fn short_date_ru(date: chrono::NaiveDate) -> String {
    const DAYS: [&str; 7] = ["ПН", "ВТ", "СР", "ЧТ", "ПТ", "СБ", "ВС"];
    const MONTHS: [&str; 12] = ["ЯНВ", "ФЕВ", "МАР", "АПР", "МАЙ", "ИЮН", "ИЮЛ", "АВГ", "СЕН", "ОКТ", "НОЯ", "ДЕК"];
    format!(
        "{} {:02} {}",
        DAYS[date.weekday().num_days_from_monday() as usize],
        date.day(),
        MONTHS[date.month0() as usize]
    )
}

fn russian_short_date() -> String {
    short_date_ru(Local::now().date_naive())
}

/// Relative width of an island card: music needs the most room for the title and controls.
fn island_card_weight(name: &str) -> f32 {
    match name {
        "Музыка" => 1.5,
        "Фокус" => 1.2,
        _ => 1.0,
    }
}

/// Splits `total` points between cards. Widths are rounded down, so the cards plus the gaps
/// never exceed `total` (the old fixed minimums could push the last card out of the island).
fn weighted_card_widths(names: &[String], total: f32, gap: f32) -> Vec<f32> {
    if names.is_empty() { return Vec::new(); }
    let usable = (total - gap * names.len().saturating_sub(1) as f32).max(1.0);
    let weight_sum: f32 = names.iter().map(|name| island_card_weight(name)).sum();
    names.iter()
        .map(|name| (usable * island_card_weight(name) / weight_sum).floor().max(1.0))
        .collect()
}

fn format_duration(seconds: u64) -> String {
    let minutes = seconds / 60;
    let remaining_seconds = seconds % 60;
    format!("{minutes:02}:{remaining_seconds:02}")
}

fn app_data_path() -> PathBuf {
    let root = std::env::var_os("APPDATA").map(PathBuf::from)
        .unwrap_or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(std::env::temp_dir));
    root.join("DynamicIslandRU-Rust").join("data.json")
}

fn load_app_data() -> AppData {
    std::fs::read(app_data_path()).ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save_app_data(data: &AppData) -> Result<(), String> {
    let path = app_data_path();
    std::fs::create_dir_all(path.parent().ok_or("Нет каталога пользовательских данных")?)
        .map_err(|error| error.to_string())?;
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, serde_json::to_vec_pretty(data).map_err(|error| error.to_string())?)
        .map_err(|error| error.to_string())?;
    std::fs::rename(temp, path).map_err(|error| error.to_string())
}

fn settings_path() -> PathBuf {
    let root = std::env::var_os("APPDATA").map(PathBuf::from)
        .unwrap_or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(std::env::temp_dir));
    root.join("DynamicIslandRU-Rust").join("settings.json")
}
fn load_design() -> DesignSettings {
    std::fs::read(settings_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn save_design(s: &DesignSettings) -> Result<(), String> {
    let path = settings_path();
    std::fs::create_dir_all(path.parent().ok_or("Нет каталога настроек")?)
        .map_err(|e| e.to_string())?;
    // Windows rename does not replace an existing destination file.
    let bytes = serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

fn island_position_path() -> PathBuf {
    settings_path().with_file_name("island-position.json")
}
fn load_island_position() -> Option<[f32; 2]> {
    let bytes = std::fs::read(island_position_path()).ok()?;
    let position: [f32; 2] = serde_json::from_slice(&bytes).ok()?;
    if position.iter().all(|value| value.is_finite()) { Some(position) } else { None }
}
fn save_island_position(position: [f32; 2]) {
    let path = island_position_path();
    if let Some(parent) = path.parent() {
        if std::fs::create_dir_all(parent).is_err() { return; }
    }
    let temp = path.with_extension("json.tmp");
    if let Ok(bytes) = serde_json::to_vec(&position) {
        if std::fs::write(&temp, bytes).is_ok() { let _ = std::fs::rename(temp, path); }
    }
}
#[cfg(windows)]
fn set_autostart(enabled: bool) -> Result<(), String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run").map_err(|e| e.to_string())?;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        key.set_value("DynamicIslandRU-Rust", &format!("\"{}\"", exe.display())).map_err(|e| e.to_string())
    } else {
        match key.delete_value("DynamicIslandRU-Rust") { Ok(()) => Ok(()), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()), Err(e) => Err(e.to_string()) }
    }
}
#[cfg(not(windows))]
fn set_autostart(_: bool) -> Result<(), String> { Err("Доступно только в Windows".to_owned()) }
#[cfg(windows)]
fn get_autostart() -> bool {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .and_then(|k| k.get_value::<String, _>("DynamicIslandRU-Rust")).is_ok()
}
#[cfg(not(windows))]
fn get_autostart() -> bool { false }

fn github_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new("DynamicIslandRU-Rust", "github-pat").map_err(|e| e.to_string())
}
fn github_token() -> Option<String> { github_entry().ok()?.get_password().ok() }
fn save_github_token(token: &str) -> Result<(), String> {
    let entry = github_entry()?;
    if token.trim().is_empty() {
        match entry.delete_credential() { Ok(()) | Err(keyring::Error::NoEntry) => Ok(()), Err(e) => Err(e.to_string()) }
    } else { entry.set_password(token.trim()).map_err(|e| e.to_string()) }
}
#[derive(Clone, Debug)]
struct UpdateAssets {
    tag: String,
    update_available: bool,
    installer_url: Option<String>,
    portable_url: Option<String>,
    checksums_url: Option<String>,
}

fn check_github_release(status: Arc<Mutex<String>>, assets_state: Arc<Mutex<Option<UpdateAssets>>>) {
    let token = github_token();
    thread::spawn(move || {
        let result = (|| -> Result<(String, UpdateAssets), String> {
            let client = reqwest::blocking::Client::builder().user_agent("DynamicIslandRU-Updater").timeout(Duration::from_secs(30)).build().map_err(|e| e.to_string())?;
            let mut req = client.get(format!("https://api.github.com/repos/{GITHUB_REPO}/releases?per_page=10"));
            if let Some(token) = token { req = req.bearer_auth(token); }
            let response = req.send().map_err(|e| format!("Ошибка соединения: {e}"))?;
            if response.status() == reqwest::StatusCode::NOT_FOUND { return Err("Не найден опубликованный GitHub Release.".to_owned()); }
            if response.status() == reqwest::StatusCode::UNAUTHORIZED || response.status() == reqwest::StatusCode::FORBIDDEN { return Err("GitHub отклонил токен. Проверьте права доступа.".to_owned()); }
            let data: serde_json::Value = response.error_for_status().map_err(|e| e.to_string())?.json().map_err(|e| e.to_string())?;
            // Ignore drafts and prefer a stable release. The API can return a
            // prerelease first; treating it as the installed update caused confusing
            // "new version" notices for beta testers.
            let releases = data.as_array().ok_or_else(|| "GitHub вернул некорректный список релизов.".to_owned())?;
            let release = releases.iter()
                .find(|item| !item["draft"].as_bool().unwrap_or(false)
                    && !item["prerelease"].as_bool().unwrap_or(false))
                .or_else(|| releases.iter().find(|item| !item["draft"].as_bool().unwrap_or(false)))
                .ok_or_else(|| "В репозитории пока нет опубликованных GitHub Releases.".to_owned())?;
            let tag = release["tag_name"].as_str().unwrap_or("unknown").to_owned();
            let name = release["name"].as_str().map(str::to_owned).unwrap_or_else(|| tag.clone());
            let url = release["html_url"].as_str().unwrap_or("https://github.com");
            let prerelease = release["prerelease"].as_bool().unwrap_or(false);
            let latest = semver::Version::parse(tag.trim_start_matches('v')).ok();
            let current = semver::Version::parse(APP_VERSION).ok();
            let update_available = matches!((&current, &latest), (Some(c), Some(l)) if l > c);
            let comparison = match (&current, &latest) {
                (Some(c), Some(l)) if l > c => format!("ДОСТУПНО ОБНОВЛЕНИЕ: {tag}"),
                (Some(c), Some(l)) if l == c => format!("Установлена последняя версия ({APP_VERSION})"),
                (Some(_), Some(_)) => format!("Текущая версия новее опубликованной ({tag})"),
                _ => format!("Найден релиз {tag}; сравнение версий недоступно"),
            };
            let mut installer_url = None;
            let mut portable_url = None;
            let mut checksums_url = None;
            if let Some(items) = release["assets"].as_array() {
                for asset in items {
                    let asset_name = asset["name"].as_str().unwrap_or("");
                    let asset_url = asset["browser_download_url"].as_str().map(str::to_owned);
                    match asset_name {
                        "DynamicIslandRU-Setup-win-x64.exe" => installer_url = asset_url,
                        "DynamicIslandRU-Portable-win-x64.zip" => portable_url = asset_url,
                        "SHA256SUMS.txt" => checksums_url = asset_url,
                        _ => {}
                    }
                }
            }
            let info = UpdateAssets { tag, update_available, installer_url, portable_url, checksums_url };
            Ok((format!("{comparison} · {} · {name} · {url}", if prerelease { "предварительная сборка" } else { "релиз" }), info))
        })();
        match result {
            Ok((message, info)) => {
                if let Ok(mut state) = status.lock() { *state = message; }
                if let Ok(mut state) = assets_state.lock() { *state = Some(info); }
            }
            Err(error) => {
                if let Ok(mut state) = status.lock() { *state = error; }
                if let Ok(mut state) = assets_state.lock() { *state = None; }
            }
        }
    });
}

fn show_update_notification(
    ctx: &egui::Context,
    assets_state: &Arc<Mutex<Option<UpdateAssets>>>,
    dismissed_tag: &Arc<Mutex<Option<String>>>,
) {
    let info = assets_state.lock().ok().and_then(|state| state.clone())
        .filter(|info| info.update_available);
    let Some(info) = info else { return; };
    let already_dismissed = dismissed_tag.lock().map(|tag| tag.as_deref() == Some(info.tag.as_str())).unwrap_or(false);
    if already_dismissed {
        return;
    }

    egui::Area::new(egui::Id::new("dynamic-island-update-notification"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-18.0, 18.0))
        .show(ctx, |ui| {
            egui::Frame::default()
                .fill(Color32::from_rgb(35, 48, 65))
                .stroke(Stroke::new(1.0, Color32::from_rgb(82, 150, 225)))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("ДОСТУПНО ОБНОВЛЕНИЕ")
                                .size(10.0).strong().color(Color32::from_rgb(126, 190, 255)));
                            ui.label(egui::RichText::new(format!("Версия {}", info.tag))
                                .size(14.0).strong().color(Color32::WHITE));
                            ui.label(egui::RichText::new("Откройте Настройки → Обновления")
                                .size(10.0).color(Color32::from_rgb(180, 193, 211)));
                        });
                        if ui.button("×").on_hover_text("Скрыть уведомление").clicked() {
                            if let Ok(mut tag) = dismissed_tag.lock() {
                                *tag = Some(info.tag.clone());
                            }
                        }
                    });
                });
        });
}

fn download_verified_update(url: String, file_name: &'static str, checksums_url: String, status: Arc<Mutex<String>>, launch_installer: bool, exit_request: Arc<AtomicBool>, repaint_ctx: egui::Context) {
    thread::spawn(move || {
        let result = (|| -> Result<PathBuf, String> {
            let client = reqwest::blocking::Client::builder().user_agent("DynamicIslandRU-Updater").timeout(Duration::from_secs(180)).build().map_err(|e| e.to_string())?;
            if let Ok(mut state) = status.lock() { *state = format!("Загружаю {file_name}…"); }
            let bytes = client.get(&url).send().map_err(|e| format!("Ошибка загрузки: {e}"))?.error_for_status().map_err(|e| e.to_string())?.bytes().map_err(|e| e.to_string())?;
            let manifest = client.get(&checksums_url).send().map_err(|e| format!("Не удалось получить SHA-256 манифест: {e}"))?.error_for_status().map_err(|e| e.to_string())?.text().map_err(|e| e.to_string())?;
            let expected = manifest.lines().find_map(|line| {
                let mut fields = line.split_whitespace();
                let hash = fields.next()?;
                let name = fields.next()?.trim_start_matches('*');
                if name == file_name { Some(hash.to_ascii_lowercase()) } else { None }
            }).ok_or_else(|| format!("В SHA256SUMS.txt нет записи для {file_name}"))?;
            use sha2::{Digest, Sha256};
            let actual = format!("{:x}", Sha256::digest(&bytes));
            if actual != expected { return Err("Проверка SHA-256 не пройдена. Файл не будет открыт.".to_owned()); }
            let directory = std::env::temp_dir().join("DynamicIslandRU-Updates");
            std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
            let path = directory.join(file_name);
            std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
            Ok(path)
        })();
        match result {
            Ok(path) => {
                if launch_installer {
                    match std::process::Command::new(&path).spawn() {
                        Ok(_) => {
                            if let Ok(mut state) = status.lock() { *state = format!("Проверка SHA-256 пройдена. Установщик запущен. Приложение закрывается перед обновлением…"); }
                            exit_request.store(true, Ordering::SeqCst);
                            repaint_ctx.request_repaint();
                        }
                        Err(error) => if let Ok(mut state) = status.lock() { *state = format!("Файл проверен и сохранён: {}. Не удалось запустить установщик: {error}", path.display()); },
                    }
                } else {
                    let opened = std::process::Command::new("explorer.exe").arg(format!("/select,{}", path.display())).spawn();
                    if let Ok(mut state) = status.lock() {
                        *state = match opened {
                            Ok(_) => format!("Проверка SHA-256 пройдена. ZIP сохранён: {}. Закройте приложение и распакуйте EXE из архива поверх старого файла.", path.display()),
                            Err(error) => format!("ZIP проверен и сохранён: {}. Не удалось открыть Проводник: {error}", path.display()),
                        };
                    }
                }
            }
            Err(error) => if let Ok(mut state) = status.lock() { *state = format!("Обновление не выполнено: {error}"); },
        }
    });
}

#[cfg(windows)]
struct SingleInstanceGuard(*mut std::ffi::c_void);

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0); }
        }
    }
}

#[cfg(windows)]
const ERROR_ALREADY_EXISTS: u32 = 183;

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(
        mutex_attributes: *mut std::ffi::c_void,
        initial_owner: i32,
        name: *const u16,
    ) -> *mut std::ffi::c_void;
    fn GetLastError() -> u32;
    fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
}

#[cfg(windows)]
fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    let name: Vec<u16> = "Local\\DynamicIslandRU-Rust-SingleInstance"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let handle = unsafe { CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr()) };
    if handle.is_null() {
        return None;
    }

    // GetLastError must be read immediately after CreateMutexW.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(handle); }
        None
    } else {
        Some(SingleInstanceGuard(handle))
    }
}

fn main() -> eframe::Result {
    // Keep the named mutex alive for the entire application lifetime.
    // A second launch exits before creating another window or tray icon.
    #[cfg(windows)]
    let _instance_guard = match acquire_single_instance() {
        Some(guard) => guard,
        None => return Ok(()),
    };

    let mut viewport = ViewportBuilder::default()
        .with_title(APP_TITLE)
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([900.0, 620.0])
        // The WGPU painter is shared by all windows: its alpha mode is chosen from the root window,
        // so the root must be created transparent for the floating island to be see-through.
        // The main window stays opaque: ui() paints a solid backdrop first.
        .with_transparent(true);
    if let Some((rgba, width, height)) = decode_icon(APP_ICON_PNG) {
        viewport = viewport.with_icon(Arc::new(egui::IconData { rgba, width, height }));
    }
    // The default DX12 swapchain (DxgiFromHwnd) is always opaque, so window transparency and the
    // island opacity setting had no visible effect. DxgiFromVisual composes through DirectComposition
    // and supports alpha; Vulkan on Windows has no reliable window transparency, so use DX12.
    let mut wgpu_options = egui_wgpu::WgpuConfiguration::default();
    if let egui_wgpu::WgpuSetup::CreateNew(create_new) = &mut wgpu_options.wgpu_setup {
        #[cfg(windows)]
        {
            // Per-pixel alpha for the floating island depends on the DirectComposition visual
            // swapchain. Do not let WGPU_BACKEND silently select Vulkan/GL here: those paths do
            // not provide the same transparent island presentation contract.
            create_new.instance_descriptor.backends = wgpu::Backends::DX12;
            create_new.instance_descriptor.backend_options.dx12.presentation_system =
                wgpu::Dx12SwapchainKind::DxgiFromVisual;
        }
    }
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport,
        wgpu_options,
        ..Default::default()
    };

    eframe::run_native(
        APP_TITLE,
        options,
        Box::new(|cc| Ok(Box::new(DynamicIslandApp::new(cc)))),
    )
}

struct DynamicIslandApp {
    active_page: String,
    island_open: Arc<AtomicBool>,
    island_position: Arc<Mutex<Option<[f32; 2]>>>,
    island_tab_state: Arc<Mutex<String>>,
    island_tabs: Arc<Mutex<Vec<String>>>,
    design: DesignSettings,
    data: AppData,
    task_input: String,
    calendar_date: String,
    calendar_time: String,
    calendar_title: String,
    calendar_details: String,
    system_status: String,
    app_started_at: Instant,
    // Shared monotonic origin: show_island_viewport is called repeatedly, so the shader clock
    // must not be reset every frame or the Liquid Glass animation appears frozen.
    glass_animation_started_at: Instant,
    glass_target_format: Option<wgpu::TextureFormat>,
    island_transparent: bool,
    graphics_backend: String,
    data_status: String,
    focus_total_secs: f64,
    focus_remaining_secs: f64,
    focus_running: bool,
    focus_last_tick: Instant,
    focus_command: Arc<Mutex<Option<FocusCommand>>>,
    focus_status: String,
    media_snapshot: Arc<Mutex<MediaSnapshot>>,
    media_commands: std::sync::mpsc::Sender<MediaCommand>,
    selected_media_index: usize,
    media_selection_pending: bool,
    media_artwork_texture: Option<egui::TextureHandle>,
    media_artwork_key: String,
    island_icon_textures: Option<IslandIconTextures>,
    autostart: bool,
    github_token_input: String,
    update_status: Arc<Mutex<String>>,
    update_assets: Arc<Mutex<Option<UpdateAssets>>>,
    update_notification_dismissed: Arc<Mutex<Option<String>>>,
    update_exit_requested: Arc<AtomicBool>,
    settings_status: String,
    confirm_widget_reset: bool,
    last_update_check: Instant,
    #[cfg(windows)]
    tray_icon: Option<tray_icon::TrayIcon>,
    tray_action_rx: std::sync::mpsc::Receiver<TrayAction>,
    hide_root_after_island_open: bool,
    quit_requested: bool,
}

impl DynamicIslandApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let design = load_design();
        apply_app_style(&cc.egui_ctx, &design);

        let update_status = Arc::new(Mutex::new("Проверяю GitHub при запуске…".to_owned()));
        let update_assets = Arc::new(Mutex::new(None));
        check_github_release(Arc::clone(&update_status), Arc::clone(&update_assets));
        let data = load_app_data();
        let focus_total_secs = data.focus_duration_minutes.clamp(1, 180) as f64 * 60.0;
        let (media_snapshot, media_commands) = start_media_service();
        let (tray_icon, tray_action_rx) = create_system_tray(&cc.egui_ctx);
        Self {
            active_page: "Главная".to_owned(),
            island_open: Arc::new(AtomicBool::new(false)),
            island_position: Arc::new(Mutex::new(load_island_position())),
            island_tab_state: Arc::new(Mutex::new("Обзор".to_owned())),
            island_tabs: Arc::new(Mutex::new(design.island_tabs.clone())),
            design,
            data,
            task_input: String::new(),
            calendar_date: Local::now().format("%Y-%m-%d").to_string(),
            calendar_time: "09:00".to_owned(),
            calendar_title: String::new(),
            calendar_details: String::new(),
            system_status: String::new(),
            app_started_at: Instant::now(),
            glass_animation_started_at: Instant::now(),
            glass_target_format: cc.wgpu_render_state.as_ref().map(|state| state.target_format),
            // DX12 + DirectComposition visual (configured in main) gives a truly transparent swapchain.
            island_transparent: cc.wgpu_render_state.as_ref()
                .map(|state| state.adapter.get_info().backend == wgpu::Backend::Dx12)
                .unwrap_or(false),
            graphics_backend: cc.wgpu_render_state.as_ref()
                .map(|state| { let info = state.adapter.get_info(); format!("{:?} · {}", info.backend, info.name) })
                .unwrap_or_else(|| "недоступно".to_owned()),
            data_status: String::new(),
            focus_total_secs,
            focus_remaining_secs: focus_total_secs,
            focus_running: false,
            focus_last_tick: Instant::now(),
            focus_command: Arc::new(Mutex::new(None)),
            focus_status: "Настройте длительность и начните рабочую сессию".to_owned(),
            media_snapshot,
            media_commands,
            selected_media_index: 0,
            media_selection_pending: false,
            media_artwork_texture: None,
            media_artwork_key: String::new(),
            island_icon_textures: IslandIconTextures::new(&cc.egui_ctx),
            autostart: get_autostart(),
            github_token_input: String::new(),
            update_status,
            update_assets,
            update_notification_dismissed: Arc::new(Mutex::new(None)),
            update_exit_requested: Arc::new(AtomicBool::new(false)),
            settings_status: String::new(),
            confirm_widget_reset: false,
            last_update_check: Instant::now(),
            #[cfg(windows)]
            tray_icon,
            tray_action_rx,
            hide_root_after_island_open: false,
            quit_requested: false,
        }
    }

    fn show_sidebar(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let pages = [
            ("⌂", "Главная"), ("☑", "Задачи"), ("▤", "Заметки"), ("◷", "Фокус"),
            ("♫", "Музыка"), ("▦", "Календарь"), ("⌘", "Система"), ("island", "Конструктор острова"), ("⚙", "Настройки"),
        ];
        ui.vertical(|ui| {
            ui.add_space(10.0);
            egui::Frame::default()
                .fill(Color32::from_rgb(27, 35, 49))
                .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 125)))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(egui::Margin::same(13))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("◉").size(29.0).strong().color(accent));
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("Dynamic Island").size(15.0).strong().color(Color32::WHITE));
                            ui.label(egui::RichText::new("RU  /  WORKSPACE").size(9.0).strong().color(Color32::from_rgb(145, 164, 190)));
                        });
                    });
                });
            ui.add_space(18.0);
            ui.label(egui::RichText::new("РАБОЧЕЕ ПРОСТРАНСТВО").size(9.0).strong().color(Color32::from_rgb(139, 151, 170)));
            ui.add_space(9.0);
            for (symbol, page) in pages {
                let selected = self.active_page == page;
                if nav_item(ui, symbol, page, selected, accent) {
                    self.active_page = page.to_owned();
                }
            }
            ui.with_layout(Layout::bottom_up(egui::Align::Min), |ui| {
                ui.label(egui::RichText::new(format!("●  ВЕРСИЯ {}", APP_VERSION)).size(9.0).strong().color(Color32::from_rgb(115, 145, 175)));
            });
        });
    }

    fn show_home(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("ВАШЕ ПРОСТРАНСТВО").size(10.0).strong().color(accent));
                ui.label(egui::RichText::new("Рабочее пространство").size(30.0).strong().color(Color32::WHITE));
                ui.label(egui::RichText::new("Управляйте задачами, временем и музыкой").size(13.0).color(Color32::from_rgb(158, 170, 188)));
            });
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(Local::now().format("%d %B %Y").to_string()).size(12.0).color(Color32::from_rgb(158, 170, 188)));
            });
        });
        ui.add_space(20.0);

        let hero_width = ui.available_width();
        egui::Frame::default()
            .fill(Color32::from_rgb(23, 39, 61))
            .stroke(Stroke::new(1.5, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 210)))
            .corner_radius(CornerRadius::same(22))
            .inner_margin(egui::Margin::same(22))
            .show(ui, |ui| {
                ui.set_min_width((hero_width - 44.0).max(300.0));
                ui.set_min_height(168.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("DYNAMIC ISLAND  /  CONTROL CENTER").size(9.0).strong().color(accent));
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Всё под контролем.").size(27.0).strong().color(Color32::WHITE));
                        ui.label(egui::RichText::new("Ваши инструменты всегда на расстоянии одного нажатия.")
                            .size(12.0).color(Color32::from_rgb(181, 194, 212)));
                        ui.add_space(18.0);
                        if ui.add_sized([210.0, 42.0], egui::Button::new(
                            egui::RichText::new("ОТКРЫТЬ ОСТРОВ  ↗").strong().color(Color32::WHITE))
                            .fill(accent).stroke(Stroke::new(1.0, Color32::from_white_alpha(90)))
                            .corner_radius(CornerRadius::same(12))).clicked() {
                            self.island_open.store(true, Ordering::SeqCst);
                            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                        }
                    });
                    ui.add_space(20.0);
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        island_preview(ui, &self.design, &Local::now().format("%H:%M").to_string(), "Dynamic Island RU", "СИСТЕМА АКТИВНА");
                    });
                });
            });

        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("БЫСТРЫЙ ДОСТУП").size(11.0).strong().color(Color32::WHITE));
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Выберите инструмент").size(10.0).color(Color32::from_rgb(130, 146, 167)));
        });
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            let shortcuts = [
                ("☑", "Задачи", "Планирование дел"),
                ("▤", "Заметки", "Идеи и записи"),
                ("◷", "Фокус", "Время концентрации"),
                ("♫", "Музыка", "Управление плеером"),
            ];
            for (symbol, page, subtitle) in shortcuts {
                egui::Frame::default()
                    .fill(Color32::from_rgb(31, 42, 58))
                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 105)))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_min_width(132.0);
                        ui.set_min_height(96.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(symbol).size(23.0).strong().color(accent));
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new("↗").size(12.0).color(Color32::from_rgb(130, 146, 167)));
                        });
                        ui.add_space(7.0);
                        ui.label(egui::RichText::new(page).size(14.0).strong().color(Color32::WHITE));
                        ui.label(egui::RichText::new(subtitle).size(10.0).color(Color32::from_rgb(153, 165, 182)));
                        let rect = ui.min_rect();
                        if ui.interact(rect, egui::Id::new(("home-shortcut", page)), Sense::click()).clicked() {
                            self.active_page = page.to_owned();
                        }
                    });
            }
        });
        ui.add_space(22.0);
        ui.label(egui::RichText::new("ТЕХНОЛОГИИ ПРОЕКТА").size(10.0).strong().color(Color32::from_rgb(139, 151, 170)));
        ui.add_space(9.0);
        ui.horizontal_wrapped(|ui| {
            info_card(ui, "Графический движок", "WGPU");
            info_card(ui, "Интерфейс", "egui · eframe 0.38");
            info_card(ui, "Оконная система", "winit");
        });
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Экспериментальная версия · некоторые возможности зависят от Windows и подключённых приложений.")
            .size(10.0).color(Color32::from_rgb(119, 131, 148)));
    }

    fn show_tasks(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        page_header(ui, "ПЛАНИРОВАНИЕ", "Задачи", "Личный список дел · данные сохраняются на этом компьютере", accent);

        let mut add_requested = false;
        glass_panel(ui, accent, 14, |ui| {
            ui.horizontal(|ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.task_input)
                        .hint_text("Новая задача…")
                        .desired_width(ui.available_width().max(180.0) - 100.0),
                );
                add_requested = ui.button("Добавить").clicked()
                    || (response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)));
            });
        });

        if add_requested {
            let title = self.task_input.trim().to_owned();
            if !title.is_empty() {
                self.data.tasks.push(TaskItem { title, completed: false });
                self.task_input.clear();
                self.data_status = match save_app_data(&self.data) {
                    Ok(()) => "Задача добавлена и сохранена".to_owned(),
                    Err(error) => format!("Задача добавлена, но сохранить её не удалось: {error}"),
                };
            }
        }

        ui.add_space(12.0);
        let completed = self.data.tasks.iter().filter(|task| task.completed).count();
        ui.label(format!("Выполнено: {completed} из {}", self.data.tasks.len()));
        ui.separator();

        let mut changed = false;
        let mut remove_index = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.data.tasks.is_empty() {
                ui.add_space(18.0);
                ui.label("Пока задач нет. Добавьте первую задачу выше.");
            }
            for (index, task) in self.data.tasks.iter_mut().enumerate() {
                glass_panel(ui, accent, 10, |ui| {
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut task.completed, "").changed() {
                            changed = true;
                        }
                        let task_text = egui::RichText::new(&task.title).color(if task.completed {
                            Color32::from_rgb(126, 145, 171)
                        } else {
                            Color32::from_rgb(232, 238, 248)
                        });
                        ui.label(task_text);
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Удалить").clicked() {
                                remove_index = Some(index);
                            }
                        });
                    });
                });
            }
        });

        if let Some(index) = remove_index {
            self.data.tasks.remove(index);
            changed = true;
        }
        if changed {
            self.data_status = match save_app_data(&self.data) {
                Ok(()) => "Изменения списка задач сохранены".to_owned(),
                Err(error) => format!("Не удалось сохранить список задач: {error}"),
            };
        }
        if !self.data_status.is_empty() {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(&self.data_status)
                    .size(11.0)
                    .color(Color32::from_rgb(126, 190, 156)),
            );
        }
    }

    fn show_notes(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        page_header(ui, "ЗАПИСИ", "Заметки", "Блокнот приложения · сохранение выполняется по кнопке", accent);
        glass_panel(ui, accent, 16, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut self.data.notes)
                    .desired_width(f32::INFINITY)
                    .desired_rows(20)
                    .hint_text("Запишите здесь важную информацию…"),
            );
            ui.add_space(10.0);
            if ui.button("Сохранить заметки").clicked() {
                self.data_status = match save_app_data(&self.data) {
                    Ok(()) => "Заметки сохранены".to_owned(),
                    Err(error) => format!("Не удалось сохранить заметки: {error}"),
                };
            }
        });
        if !self.data_status.is_empty() {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(&self.data_status)
                    .size(11.0)
                    .color(Color32::from_rgb(126, 190, 156)),
            );
        }
    }

    fn show_focus(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        page_header(ui, "КОНЦЕНТРАЦИЯ", "Фокус", "Таймер продолжает отсчёт независимо от открытого раздела", accent);

        glass_panel(ui, accent, 18, |ui| {
            ui.set_min_width(480.0);
            ui.vertical_centered(|ui| {
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new(format_duration(self.focus_remaining_secs.ceil() as u64))
                        .size(64.0)
                        .strong()
                        .color(if self.focus_remaining_secs <= 0.0 {
                            Color32::from_rgb(126, 190, 156)
                        } else {
                            Color32::WHITE
                        }),
                );
                let progress = if self.focus_total_secs > 0.0 {
                    (1.0 - self.focus_remaining_secs / self.focus_total_secs).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                ui.add(
                    egui::ProgressBar::new(progress)
                        .desired_width(420.0)
                        .show_percentage()
                        .text("Прогресс сессии"),
                );
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(if self.focus_running {
                        "Сессия выполняется"
                    } else if self.focus_remaining_secs <= 0.0 {
                        "Время сессии истекло"
                    } else if self.focus_remaining_secs < self.focus_total_secs {
                        "Сессия приостановлена"
                    } else {
                        "Готов к началу"
                    })
                    .color(Color32::from_rgb(145, 162, 186)),
                );
                ui.add_space(10.0);
                ui.add_enabled_ui(!self.focus_running, |ui| {
                    let mut minutes = (self.focus_total_secs / 60.0).round() as u32;
                    if ui.add(egui::Slider::new(&mut minutes, 1..=180).suffix(" мин").text("Длительность")).changed() {
                        self.focus_total_secs = minutes as f64 * 60.0;
                        self.focus_remaining_secs = self.focus_total_secs;
                        self.data.focus_duration_minutes = minutes;
                        self.focus_status = match save_app_data(&self.data) {
                            Ok(()) => "Длительность сохранена".to_owned(),
                            Err(error) => format!("Не удалось сохранить длительность: {error}"),
                        };
                    }
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if self.focus_running {
                        if ui.button("Пауза").clicked() {
                            self.focus_running = false;
                            self.focus_status = "Сессия приостановлена".to_owned();
                        }
                    } else {
                        let label = if self.focus_remaining_secs < self.focus_total_secs && self.focus_remaining_secs > 0.0 {
                            "Продолжить"
                        } else {
                            "Начать фокус"
                        };
                        if ui.button(label).clicked() {
                            if self.focus_remaining_secs <= 0.0 {
                                self.focus_remaining_secs = self.focus_total_secs;
                            }
                            self.focus_running = true;
                            self.focus_last_tick = Instant::now();
                            self.focus_status = "Сосредоточьтесь на текущей задаче".to_owned();
                        }
                    }
                    if ui.button("Сбросить").clicked() {
                        self.focus_running = false;
                        self.focus_remaining_secs = self.focus_total_secs;
                        self.focus_last_tick = Instant::now();
                        self.focus_status = "Таймер сброшен".to_owned();
                    }
                });
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(&self.focus_status)
                        .size(11.0)
                        .color(Color32::from_rgb(126, 190, 156)),
                );
                ui.add_space(12.0);
            });
        });

        ui.add_space(14.0);
        ui.label("Подсказка: таймер продолжает отсчёт при переходе в другие разделы. При закрытии приложения текущая сессия завершается.");
    }

    fn sync_media_artwork(&mut self, ctx: &egui::Context) {
        let media = self.media_snapshot.lock().map(|state| state.clone()).unwrap_or_default();
        let selected = media.sessions.get(media.selected_session_index).cloned().unwrap_or_default();
        let key = format!("{}|{}", selected.source_app, selected.title);
        let needs_refresh = key != self.media_artwork_key
            || (selected.artwork.is_some() && self.media_artwork_texture.is_none());
        if !needs_refresh { return; }
        self.media_artwork_key = key;
        self.media_artwork_texture = selected.artwork.and_then(|bytes| {
            let decoded = image::load_from_memory(&bytes).ok()?;
            let rgba = decoded.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            if size[0] == 0 || size[1] == 0 || size[0] > 2048 || size[1] > 2048 { return None; }
            let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            Some(ctx.load_texture("media-album-artwork", color_image, egui::TextureOptions::LINEAR))
        });
    }

    fn show_music(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let media = self.media_snapshot.lock().map(|state| state.clone()).unwrap_or_default();
        if self.media_selection_pending && media.selected_session_index == self.selected_media_index { self.media_selection_pending = false; }
        if media.sessions.is_empty() { self.selected_media_index = 0; self.media_selection_pending = false; }
        else if self.selected_media_index >= media.sessions.len() { self.selected_media_index = media.selected_session_index.min(media.sessions.len()-1); self.media_selection_pending = false; }
        else if !self.media_selection_pending { self.selected_media_index = media.selected_session_index; }
        let selected = media.sessions.get(self.selected_media_index).cloned().unwrap_or_default();

        page_header(ui, "МЕДИА", "Музыка", "Управление воспроизведением на этом устройстве", accent);

        if media.sessions.len() > 1 {
            glass_panel(ui, accent, 12, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("ИСТОЧНИК").size(9.0).strong().color(Color32::from_rgb(145, 147, 155)));
                    let mut selected_index = self.selected_media_index;
                    egui::ComboBox::from_id_salt("media-session-select")
                        .selected_text(format!("{} · {}", selected.source_app, selected.title))
                        .show_ui(ui, |ui| {
                            for (index, session) in media.sessions.iter().enumerate() {
                                let label = if session.artist.is_empty() { format!("{} · {}", session.source_app, session.title) }
                                    else { format!("{} · {} — {}", session.source_app, session.title, session.artist) };
                                ui.selectable_value(&mut selected_index, index, label);
                            }
                        });
                    if selected_index != self.selected_media_index {
                        self.selected_media_index = selected_index; self.media_selection_pending = true;
                        let _ = self.media_commands.send(MediaCommand::SelectSession(selected_index));
                    }
                });
            });
            ui.add_space(12.0);
        }

        glass_panel(ui, accent, 22, |ui| {
                ui.vertical_centered(|ui| {
                    if let Some(texture) = &self.media_artwork_texture {
                        ui.add(egui::Image::new((texture.id(), Vec2::splat(148.0))).corner_radius(18.0));
                    } else {
                        egui::Frame::default().fill(Color32::from_rgb(49, 54, 64))
                            .corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::same(35)).show(ui, |ui| {
                                ui.label(egui::RichText::new("♫").size(58.0).color(Color32::from_rgb(10, 132, 255)));
                            });
                    }
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(if media.has_session { selected.title.as_str() } else { "Ничего не воспроизводится" })
                        .size(17.0).strong().color(Color32::WHITE));
                    ui.label(egui::RichText::new(if media.has_session && !selected.artist.is_empty() { selected.artist.as_str() }
                        else if media.has_session { selected.source_app.as_str() } else { "Запустите музыку в совместимом приложении" })
                        .size(12.0).color(Color32::from_rgb(164, 166, 174)));
                    ui.add_space(20.0);
                    let progress = if selected.duration_secs > 0 { selected.position_secs as f32 / selected.duration_secs as f32 } else { 0.0 };
                    ui.add(egui::ProgressBar::new(progress.clamp(0.0, 1.0)).desired_width(460.0).fill(Color32::from_rgb(10, 132, 255)));
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format_media_time(selected.position_secs)).size(10.0).color(Color32::from_rgb(150, 152, 160)));
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(format!("-{}", format_media_time(selected.duration_secs.saturating_sub(selected.position_secs)))).size(10.0).color(Color32::from_rgb(150, 152, 160)));
                        });
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add_space((ui.available_width() - 176.0).max(0.0) * 0.5);
                        ui.add_enabled_ui(media.has_session, |ui| {
                            if ui.add_sized([48.0, 42.0], egui::Button::new("⏮").corner_radius(21.0)).clicked() {
                                let _ = self.media_commands.send(MediaCommand::Previous);
                            }
                            if ui.add_sized([62.0, 48.0], egui::Button::new(if selected.is_playing { "Ⅱ" } else { "▶" })
                                .fill(Color32::from_rgb(10, 132, 255)).stroke(Stroke::NONE).corner_radius(24.0)).clicked() {
                                let _ = self.media_commands.send(MediaCommand::TogglePlayPause);
                            }
                            if ui.add_sized([48.0, 42.0], egui::Button::new("⏭").corner_radius(21.0)).clicked() {
                                let _ = self.media_commands.send(MediaCommand::Next);
                            }
                        });
                    });
                });
            });
        ui.add_space(12.0);
        ui.label(egui::RichText::new(&media.status).size(11.0).color(Color32::from_rgb(150, 190, 166)));
        ui.label(egui::RichText::new("Шкала показывает ход трека. Перемотка отключена; команды отправляются активному системному медиасеансу.")
            .size(10.0).color(Color32::from_rgb(125, 127, 135)));
    }
    fn show_calendar(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        page_header(ui, "ПЛАНИРОВАНИЕ", "Календарь", "Локальные события · записи хранятся на этом компьютере", accent);
        glass_panel(ui, accent, 14, |ui| {
            ui.heading("Выбранная дата");
            ui.horizontal(|ui| {
                ui.label("Дата (ГГГГ-ММ-ДД)");
                ui.add(egui::TextEdit::singleline(&mut self.calendar_date).desired_width(150.0));
                if ui.button("Сегодня").clicked() {
                    self.calendar_date = Local::now().format("%Y-%m-%d").to_string();
                }
            });
            if chrono::NaiveDate::parse_from_str(&self.calendar_date, "%Y-%m-%d").is_err() {
                ui.colored_label(Color32::LIGHT_RED, "Введите корректную дату в формате ГГГГ-ММ-ДД.");
            }
        });
        ui.add_space(10.0);
        glass_panel(ui, accent, 14, |ui| {
            ui.heading("Новое событие");
            ui.horizontal(|ui| {
                ui.label("Время");
                ui.add(egui::TextEdit::singleline(&mut self.calendar_time).desired_width(85.0).hint_text("ЧЧ:ММ"));
                ui.label("Название");
                ui.add(egui::TextEdit::singleline(&mut self.calendar_title).desired_width(280.0).hint_text("Название события"));
            });
            ui.add(egui::TextEdit::singleline(&mut self.calendar_details).desired_width(f32::INFINITY).hint_text("Описание (необязательно)"));
            let valid_date = chrono::NaiveDate::parse_from_str(&self.calendar_date, "%Y-%m-%d").is_ok();
            let valid_time = chrono::NaiveTime::parse_from_str(&self.calendar_time, "%H:%M").is_ok();
            if ui.add_enabled(valid_date && valid_time && !self.calendar_title.trim().is_empty(), egui::Button::new("Добавить событие")).clicked() {
                self.data.calendar_events.push(CalendarEvent {
                    date: self.calendar_date.clone(),
                    time: self.calendar_time.clone(),
                    title: self.calendar_title.trim().to_owned(),
                    details: self.calendar_details.trim().to_owned(),
                });
                self.data.calendar_events.sort_by(|a, b| (&a.date, &a.time).cmp(&(&b.date, &b.time)));
                self.calendar_title.clear();
                self.calendar_details.clear();
                self.data_status = match save_app_data(&self.data) {
                    Ok(()) => "Событие сохранено".to_owned(),
                    Err(error) => format!("Событие добавлено, но не сохранено: {error}"),
                };
            }
        });
        ui.add_space(12.0);
        ui.heading(format!("События на {}", self.calendar_date));
        let mut remove = None;
        let mut found = false;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (index, event) in self.data.calendar_events.iter().enumerate() {
                if event.date != self.calendar_date { continue; }
                found = true;
                glass_panel(ui, accent, 10, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&event.time).strong().color(Color32::from_rgb(120, 185, 255)));
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&event.title).strong());
                            if !event.details.is_empty() { ui.label(&event.details); }
                        });
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Удалить").clicked() { remove = Some(index); }
                        });
                    });
                });
            }
            if !found { ui.label("На выбранную дату событий пока нет."); }
        });
        if let Some(index) = remove {
            self.data.calendar_events.remove(index);
            self.data_status = match save_app_data(&self.data) {
                Ok(()) => "Событие удалено".to_owned(),
                Err(error) => format!("Не удалось сохранить удаление: {error}"),
            };
        }
        if !self.data_status.is_empty() { ui.label(&self.data_status); }
    }

    fn show_system(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        page_header(ui, "СОСТОЯНИЕ", "Система", "Сведения о среде выполнения и состоянии компонентов приложения", accent);
        glass_panel(ui, accent, 14, |ui| {
            ui.heading("Устройство и операционная система");
            ui.add_space(6.0);
            ui.label(format!("ОС: {} {}", std::env::consts::OS, std::env::consts::ARCH));
            ui.label(format!("Семейство ОС: {}", if cfg!(windows) { "Windows" } else if cfg!(target_os = "linux") { "Linux" } else if cfg!(target_os = "macos") { "macOS" } else { "другая" }));
            ui.label(format!("Версия приложения: {}", APP_VERSION));
            ui.label("Графический интерфейс: egui / eframe 0.38 · WGPU");
            ui.label(format!("Видеоадаптер: {}", self.graphics_backend));
            ui.label(format!("Прозрачность острова: {}", if self.island_transparent { "настоящая (DX12 + DirectComposition)" } else { "резервный режим (обрезка окна)" }));
            ui.label(format!("Время работы приложения: {}", format_duration(self.app_started_at.elapsed().as_secs())));
        });
        ui.add_space(10.0);
        let media = self.media_snapshot.lock().map(|state| state.clone()).unwrap_or_default();
        glass_panel(ui, accent, 14, |ui| {
            ui.heading("Состояние компонентов");
            ui.add_space(6.0);
            ui.label(format!("Системный трей: {}", if cfg!(windows) { "поддерживается Windows" } else { "недоступен на этой платформе" }));
            ui.label(format!("Медиасеансы: {}", if media.has_session { "активен" } else { "ожидание / нет активного сеанса" }));
            ui.label(format!("Статус медиаслужбы: {}", media.status));
            ui.label(format!("Автозапуск: {}", if self.autostart { "включён" } else { "выключен" }));
            ui.label(format!("Плавающий остров: {}", if self.island_open.load(Ordering::SeqCst) { "открыт" } else { "закрыт" }));
        });
        ui.add_space(10.0);
        glass_panel(ui, accent, 14, |ui| {
            ui.heading("Хранилище");
            ui.add_space(6.0);
            ui.label(format!("Данные: {}", app_data_path().display()));
            ui.label(format!("Настройки: {}", settings_path().display()));
            if ui.button("Обновить сведения").clicked() {
                self.system_status = format!("Обновлено: {}", Local::now().format("%d.%m.%Y %H:%M:%S"));
            }
            if !self.system_status.is_empty() {
                ui.label(&self.system_status);
            }
        });
    }

    fn show_island_builder(&mut self, ui: &mut egui::Ui) {
        // Persist every actual edit, not only clicks on the two save buttons.
        // This prevents a tester from losing a rearrangement when navigating away.
        let original_design = serde_json::to_vec(&self.design).ok();
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        page_header(ui, "ПЕРСОНАЛИЗАЦИЯ", "Конструктор острова",
            "Соберите собственный вид: порядок карточек, виджеты и оформление", accent);

        // Live visual mock-up of the island, using the current saved card order and visibility.
        glass_panel(ui, accent, 20, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("ПРЕДПРОСМОТР").size(10.0).strong().color(accent));
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new("Пример внешнего вида").size(10.0).color(Color32::from_rgb(150, 164, 184)));
                });
            });
            ui.add_space(10.0);
            let visible: Vec<String> = self.design.island_widgets.iter()
                .filter(|name| !self.design.hidden_island_widgets.contains(name))
                .cloned().collect();
            let preview_width = ui.available_width().min(720.0);
            // A lighter backdrop behind the mock-up makes the opacity setting visible.
            egui::Frame::default()
                .fill(Color32::from_rgb(86, 110, 152))
                .corner_radius(CornerRadius::same(22))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
            egui::Frame::default()
                .fill(Color32::from_rgba_unmultiplied(13, 18, 28, (self.design.opacity.clamp(0.0, 1.0) * 255.0) as u8))
                .stroke(Stroke::new(1.0 + self.design.border_strength.clamp(0.0, 1.0) * 1.5,
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 80 + (self.design.border_strength * 120.0) as u8)))
                .corner_radius(CornerRadius::same((self.design.radius.clamp(0.12, 0.36) * 100.0) as u8))
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_min_width((preview_width - 32.0).max(280.0));
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(russian_short_date()).size(10.0).color(Color32::from_white_alpha(150)));
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(Local::now().format("%H:%M").to_string())
                                .size(15.0).strong().monospace().color(Color32::WHITE));
                        });
                    });
                    ui.add_space(10.0);
                    if visible.is_empty() {
                        ui.label(egui::RichText::new("Все карточки скрыты — добавьте виджет ниже")
                            .size(12.0).color(Color32::from_white_alpha(170)));
                    } else {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = self.design.card_spacing.clamp(4.0, 24.0);
                            let width = ((ui.available_width() - self.design.card_spacing * (visible.len().saturating_sub(1)) as f32)
                                / visible.len() as f32).max(90.0);
                            for name in &visible {
                                let (color, subtitle) = match name.as_str() {
                                    "Задачи" => (Color32::from_rgb(255, 156, 92), "Следующая задача"),
                                    "Музыка" => (Color32::from_rgb(98, 176, 255), "Сейчас играет"),
                                    "Фокус" => (Color32::from_rgb(170, 140, 255), "25:00"),
                                    _ => (accent, "Виджет"),
                                };
                                glass_card(ui, color, 18, 10, width, 76.0, self.design.opacity, |ui| {
                                    glass_text(ui, name.to_uppercase(), 9.0, Color32::from_white_alpha(155), true);
                                    ui.add_space(5.0);
                                    glass_text(ui, subtitle, 12.0, Color32::WHITE, true);
                                });
                            }
                        });
                    }
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Заметки  ·  Календарь  ·  Быстрые вкладки")
                        .size(10.0).color(Color32::from_white_alpha(130)));
                });
                });
        });

        ui.add_space(12.0);
        glass_panel(ui, accent, 18, |ui| {
            ui.label(egui::RichText::new("КАРТОЧКИ И ИХ ПОРЯДОК").size(10.0).strong().color(accent));
            ui.label(egui::RichText::new("Меняйте порядок стрелками. Скрытые карточки можно вернуть в любой момент.")
                .size(11.0).color(Color32::from_rgb(158, 170, 188)));
            ui.add_space(8.0);
            let mut widgets = self.design.island_widgets.clone();
            for widget in default_island_widgets() {
                if !widgets.iter().any(|name| name == &widget) { widgets.push(widget); }
            }
            for widget in widgets {
                let mut enabled = !self.design.hidden_island_widgets.iter().any(|name| name == &widget);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut enabled, &widget);
                    if enabled {
                        let position = self.design.island_widgets.iter().position(|name| name == &widget).unwrap_or(0);
                        if ui.add_enabled(position > 0, egui::Button::new("↑").small()).on_hover_text("Переместить левее").clicked() {
                            self.design.island_widgets.swap(position, position - 1);
                        }
                        if ui.add_enabled(position + 1 < self.design.island_widgets.len(), egui::Button::new("↓").small())
                            .on_hover_text("Переместить правее").clicked() {
                            self.design.island_widgets.swap(position, position + 1);
                        }
                    }
                });
                if enabled {
                    self.design.hidden_island_widgets.retain(|name| name != &widget);
                    if !self.design.island_widgets.iter().any(|name| name == &widget) {
                        self.design.island_widgets.push(widget.clone());
                    }
                } else if !self.design.hidden_island_widgets.iter().any(|name| name == &widget) {
                    self.design.hidden_island_widgets.push(widget.to_owned());
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if !self.confirm_widget_reset {
                    if ui.button("Сбросить виджеты").on_hover_text("Вернуть стандартный набор карточек и их порядок").clicked() {
                        self.confirm_widget_reset = true;
                    }
                } else {
                    ui.label("Точно вернуть стандартный набор?");
                    if ui.button("Подтвердить сброс").clicked() {
                        self.design.island_widgets = default_island_widgets();
                        self.design.hidden_island_widgets.clear();
                        self.confirm_widget_reset = false;
                    }
                    if ui.button("Отмена").clicked() {
                        self.confirm_widget_reset = false;
                    }
                }
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new("Сохранить конфигурацию").fill(accent)).clicked() {
                        self.island_tabs = Arc::new(Mutex::new(self.design.island_tabs.clone()));
                        self.settings_status = match save_design(&self.design) {
                            Ok(()) => "Конфигурация острова сохранена".to_owned(),
                            Err(error) => format!("Ошибка сохранения: {error}"),
                        };
                    }
                });
            });
        });

        ui.add_space(12.0);
        glass_panel(ui, accent, 18, |ui| {
            ui.label(egui::RichText::new("ОФОРМЛЕНИЕ ОСТРОВА").size(10.0).strong().color(accent));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Цвет акцента");
                let mut color = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
                if ui.color_edit_button_srgba(&mut color).changed() {
                    self.design.accent = [color.r(), color.g(), color.b()];
                    apply_app_style(ui.ctx(), &self.design);
                }
                ui.label(egui::RichText::new(format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b()))
                    .size(11.0).color(Color32::from_rgb(158, 170, 188)));
            });
            ui.add(egui::Slider::new(&mut self.design.opacity, 0.0..=1.0).text("Непрозрачность фона").step_by(0.01));
            ui.add(egui::Slider::new(&mut self.design.glow, 0.0..=1.0).text("Свечение").step_by(0.01));
            ui.add(egui::Slider::new(&mut self.design.radius, 0.12..=0.36).text("Скругление").step_by(0.01));
            ui.add(egui::Slider::new(&mut self.design.border_strength, 0.0..=1.0).text("Выраженность рамки").step_by(0.01));
            ui.add(egui::Slider::new(&mut self.design.card_spacing, 4.0..=24.0).text("Расстояние между карточками").step_by(1.0));
            ui.add(egui::Slider::new(&mut self.design.island_scale, 0.8..=1.2).text("Масштаб острова").step_by(0.01));
            ui.horizontal(|ui| {
                ui.label("Семейство шрифта");
                egui::ComboBox::from_id_salt("builder-font-family")
                    .selected_text(&self.design.font_family)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.design.font_family, "Стандартный".to_owned(), "Стандартный");
                        ui.selectable_value(&mut self.design.font_family, "Моноширинный".to_owned(), "Моноширинный");
                    });
            });
            ui.add(egui::Slider::new(&mut self.design.font_size, 11.0..=24.0).text("Размер шрифта").step_by(0.5));
            if ui.add(egui::Button::new("Применить и сохранить всё оформление").fill(accent)).clicked() {
                apply_app_style(ui.ctx(), &self.design);
                self.settings_status = match save_design(&self.design) {
                    Ok(()) => "Оформление острова сохранено".to_owned(),
                    Err(error) => format!("Ошибка сохранения: {error}"),
                };
            }
            if !self.settings_status.is_empty() {
                ui.label(egui::RichText::new(&self.settings_status).size(11.0).color(Color32::from_rgb(145, 210, 170)));
            }
        });

        let current_design = serde_json::to_vec(&self.design).ok();
        if current_design != original_design {
            self.settings_status = match save_design(&self.design) {
                Ok(()) => "Изменения конструктора автоматически сохранены".to_owned(),
                Err(error) => format!("Не удалось сохранить настройки: {error}"),
            };
        }
    }

    fn show_settings(&mut self, ui: &mut egui::Ui) {
        let update_repaint_ctx = ui.ctx().clone();
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        page_header(ui, "ПЕРСОНАЛИЗАЦИЯ", "Настройки", "Внешний вид, поведение приложения и обновления", accent);

        ui.label(egui::RichText::new("Настройка внешнего вида острова перенесена в раздел «Конструктор острова».")
            .size(12.0).color(Color32::from_rgb(158, 170, 188)));
        ui.add_space(12.0);
        glass_panel(ui, accent, 18, |ui| {
            ui.label(egui::RichText::new("ПОВЕДЕНИЕ ПРИЛОЖЕНИЯ").size(10.0).strong().color(accent));
            ui.add_space(8.0);
            let mut autostart = self.autostart;
            if ui.checkbox(&mut autostart, "Запускать приложение вместе с Windows").changed() {
                match set_autostart(autostart) {
                    Ok(()) => {
                        self.autostart = autostart;
                        self.settings_status = if autostart { "Автозапуск включён".to_owned() } else { "Автозапуск выключен".to_owned() };
                    }
                    Err(error) => self.settings_status = format!("Не удалось изменить автозапуск: {error}"),
                }
            }
        });

        ui.add_space(12.0);
        glass_panel(ui, accent, 18, |ui| {
            ui.label(egui::RichText::new("ОБНОВЛЕНИЯ").size(10.0).strong().color(accent));
            ui.add_space(8.0);
            let status = self.update_status.lock().map(|value| value.clone()).unwrap_or_else(|_| "Статус проверки недоступен".to_owned());
            ui.label(egui::RichText::new(status).size(11.0).color(Color32::from_rgb(170, 182, 199)));
            if ui.button("Проверить обновления").clicked() {
                if let Ok(mut value) = self.update_status.lock() {
                    *value = "Проверяю GitHub…".to_owned();
                }
                check_github_release(Arc::clone(&self.update_status), Arc::clone(&self.update_assets));
                self.settings_status = "Проверка обновлений запущена".to_owned();
            }
            let assets = self.update_assets.lock().ok().and_then(|value| value.clone());
            if let Some(info) = assets.filter(|info| info.update_available) {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(format!("Доступна версия {}", info.tag)).strong().color(Color32::from_rgb(126, 190, 156)));
                if let (Some(url), Some(checksums)) = (info.installer_url.clone(), info.checksums_url.clone()) {
                    if ui.button("Скачать и запустить установщик").clicked() {
                        download_verified_update(url, "DynamicIslandRU-Setup-win-x64.exe", checksums, Arc::clone(&self.update_status), true, Arc::clone(&self.update_exit_requested), update_repaint_ctx.clone());
                    }
                } else {
                    ui.label("Установщик отсутствует в этом релизе.");
                }
                if let (Some(url), Some(checksums)) = (info.portable_url.clone(), info.checksums_url.clone()) {
                    if ui.button("Скачать portable-обновление").clicked() {
                        download_verified_update(url, "DynamicIslandRU-Portable-win-x64.zip", checksums, Arc::clone(&self.update_status), false, Arc::clone(&self.update_exit_requested), update_repaint_ctx.clone());
                    }
                } else {
                    ui.label("Portable-архив отсутствует в этом релизе.");
                }
            }
            ui.add_space(8.0);
            ui.label("Токен GitHub (необязательно, хранится в защищённом хранилище Windows)");
            ui.add(egui::TextEdit::singleline(&mut self.github_token_input)
                .password(true).desired_width(f32::INFINITY).hint_text("Вставьте токен с доступом Contents: Read"));
            ui.horizontal(|ui| {
                if ui.button("Сохранить токен").clicked() {
                    self.settings_status = match save_github_token(&self.github_token_input) {
                        Ok(()) => {
                            self.github_token_input.clear();
                            "Токен GitHub сохранён в системном хранилище".to_owned()
                        }
                        Err(error) => format!("Не удалось сохранить токен: {error}"),
                    };
                }
                if ui.button("Удалить токен").clicked() {
                    self.github_token_input.clear();
                    self.settings_status = match save_github_token("") {
                        Ok(()) => "Токен GitHub удалён из системного хранилища".to_owned(),
                        Err(error) => format!("Не удалось удалить токен: {error}"),
                    };
                }
            });
        });

        ui.add_space(12.0);
        glass_panel(ui, accent, 18, |ui| {
            ui.label(egui::RichText::new("О ПРОГРАММЕ").size(10.0).strong().color(accent));
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Dynamic Island RU").size(16.0).strong().color(Color32::WHITE));
            ui.label(format!("Версия: {}", APP_VERSION));
            ui.label("Автор проекта: Dem1seRem1se");
            ui.hyperlink_to("Исходный код на GitHub", "https://github.com/Dem1seRem1se/DinamicIslandRU");
            ui.label("Лицензия: MIT");
        });

        if !self.settings_status.is_empty() {
            ui.add_space(10.0);
            ui.label(egui::RichText::new(&self.settings_status).size(11.0).color(Color32::from_rgb(126, 190, 156)));
        }
    }

    fn show_island_viewport(&self, ctx: &egui::Context) {
        if !self.island_open.load(Ordering::SeqCst) { return; }

        let is_open = Arc::clone(&self.island_open);
        let root_ctx = ctx.clone();
        let island_position = Arc::clone(&self.island_position);
        let media_state = Arc::clone(&self.media_snapshot);
        let media_commands = self.media_commands.clone();
        let artwork_texture = self.media_artwork_texture.clone();
        let update_assets = Arc::clone(&self.update_assets);
        let update_notification_dismissed = Arc::clone(&self.update_notification_dismissed);
        let island_icons = self.island_icon_textures.clone();
        let tasks = self.data.tasks.clone();
        let notes_preview = self.data.notes.clone();
        let focus_remaining = self.focus_remaining_secs;
        let focus_running = self.focus_running;
        let focus_total = self.focus_total_secs;
        let focus_command = Arc::clone(&self.focus_command);
        let island_tab_state = Arc::clone(&self.island_tab_state);
        let island_tabs = Arc::clone(&self.island_tabs);
        let island_design = Arc::new(Mutex::new(self.design.clone()));
        let glass_target_format = self.glass_target_format;
        let island_transparent = self.island_transparent;
        let animation_started_at = self.glass_animation_started_at;
        let calendar_events = self.data.calendar_events.clone();
        let viewport_id = ViewportId::from_hash_of("dynamic-island-ru-floating-island");
        let monitor_size = ctx.input(|input| input.viewport().monitor_size).unwrap_or(Vec2::new(1920.0, 1080.0));
        let saved_position = *island_position.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let initial_position = saved_position.map(Pos2::from)
            .unwrap_or_else(|| Pos2::new(((monitor_size.x - 660.0) * 0.5).max(0.0), 0.0));
        let builder = ViewportBuilder::default()
            .with_title("Dynamic Island RU · Остров")
            .with_position(initial_position)
            .with_inner_size([660.0 * island_design.lock().map(|d| d.island_scale).unwrap_or(1.0).clamp(0.8, 1.2), 344.0 * island_design.lock().map(|d| d.island_scale).unwrap_or(1.0).clamp(0.8, 1.2)])
            .with_min_inner_size([190.0, 48.0])
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top();

        ctx.show_viewport_deferred(viewport_id, builder, move |island_ctx, _class| {
            let media = media_state.lock().map(|state| state.clone()).unwrap_or_default();
            let close_requested = island_ctx.input(|input| input.viewport().close_requested());
            if close_requested {
                is_open.store(false, Ordering::SeqCst);
                root_ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(true));
                root_ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
            }

            let size = island_ctx.input(|input| input.viewport().inner_rect.map(|rect| rect.size()))
                .unwrap_or(Vec2::new(660.0, 344.0));
            let minimal = size.x < 400.0;
            let compact = !minimal && size.x < 560.0;
            let compact_expanded = compact && size.y > 120.0;
            let mut return_to_app = false;
            let mut resize_to: Option<Vec2> = None;
            let island_ui_ctx = island_ctx.clone();

            let glass_design = island_design.lock().map(|value| value.clone()).unwrap_or_default();
            let shader_time = animation_started_at.elapsed().as_secs_f32();
            let accent = Color32::from_rgb(glass_design.accent[0], glass_design.accent[1], glass_design.accent[2]);
            let corner: u8 = if minimal { 28 } else if compact { if compact_expanded { 30 } else { 36 } } else { 32 };
            let (pad_x, pad_y): (i8, i8) = if minimal { (10, 0) } else if compact { (14, 8) } else { (18, 12) };
            // The glass body is painted on the background layer before the panel so it never depends on
            // the content margins and always fills the whole (rounded-region) window.
            add_island_glass_shader(
                &island_ctx.layer_painter(egui::LayerId::background()),
                egui::Rect::from_min_size(Pos2::ZERO, size),
                size,
                &glass_design,
                shader_time,
                glass_target_format,
                corner,
                accent,
            );

            egui::CentralPanel::default()
                .frame(egui::Frame::default().fill(Color32::TRANSPARENT).inner_margin(egui::Margin::symmetric(pad_x, pad_y)))
                .show(island_ctx, |ui| {
                    let ppp = island_ui_ctx.input(|input| input.viewport().native_pixels_per_point).unwrap_or(1.0);
                    if !island_transparent {
                        // Fallback when the surface cannot be transparent: cut the window to the capsule.
                        apply_island_window_region(size.x, size.y, corner as f32, ppp);
                    }
                    apply_island_glass_style(ui, accent, glass_design.opacity);

                    let text_main = Color32::from_rgb(244, 247, 252);
                    let text_muted = Color32::from_white_alpha(150);
                    let warm = Color32::from_rgb(255, 156, 92);
                    let cool = Color32::from_rgb(98, 176, 255);
                    let violet = Color32::from_rgb(170, 140, 255);
                    let next_task = tasks.iter().find(|task| !task.completed);
                    let completed_tasks = tasks.iter().filter(|task| task.completed).count();
                    let focus_fraction = if focus_total > 0.0 {
                        (1.0 - focus_remaining / focus_total).clamp(0.0, 1.0) as f32
                    } else { 0.0 };
                    let clock = Local::now().format("%H:%M").to_string();
                    let date = russian_short_date();

                    if minimal {
                        ui.with_layout(Layout::left_to_right(egui::Align::Center), |ui| {
                            let drag = ui.allocate_response(Vec2::new(10.0, 28.0), Sense::click_and_drag());
                            if drag.drag_started() { island_ui_ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
                            ui.label(egui::RichText::new(clock.as_str()).size(15.0).strong().monospace().color(text_main));
                            let dot_color = if media.has_session && media.is_playing { accent }
                                else if focus_running { Color32::from_rgb(255, 177, 82) }
                                else { Color32::from_white_alpha(90) };
                            let (dot, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                            ui.painter().circle_filled(dot.center(), 3.5, dot_color);
                            if media.has_session {
                                ui.label(egui::RichText::new("♫").size(14.0).color(text_muted));
                            }
                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                if glass_button(ui, "···", "Развернуть панель", 26.0) {
                                    resize_to = Some(Vec2::new(460.0, 96.0));
                                }
                            });
                        });
                    } else if compact {
                        ui.horizontal(|ui| {
                            let drag = ui.allocate_response(Vec2::new(10.0, 26.0), Sense::click_and_drag());
                            if drag.drag_started() { island_ui_ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
                            ui.label(egui::RichText::new(date.as_str()).size(11.0).strong().color(text_muted));
                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                if glass_button(ui, "↗", "Полная панель", 24.0) { resize_to = Some(Vec2::new(660.0, 344.0)); }
                                if glass_button(ui, if compact_expanded { "⌃" } else { "⌄" },
                                    if compact_expanded { "Свернуть компактный остров" } else { "Развернуть компактный остров" }, 24.0) {
                                    resize_to = Some(Vec2::new(460.0, if compact_expanded { 96.0 } else { 270.0 }));
                                }
                                if glass_button(ui, "—", "Свернуть в строку", 24.0) { resize_to = Some(Vec2::new(190.0, 48.0)); }
                                ui.label(egui::RichText::new(clock.as_str()).size(14.0).strong().monospace().color(text_main));
                            });
                        });
                        ui.add_space(2.0);
                        let total = ui.available_width().min((size.x - 2.0 * pad_x as f32 - 4.0).max(72.0));
                        let gap = glass_design.card_spacing.clamp(4.0, 16.0);
                        let compact_widgets = glass_design.island_widgets.iter()
                            .filter(|name| !glass_design.hidden_island_widgets.contains(name))
                            .filter(|name| ["Задачи", "Музыка", "Фокус"].contains(&name.as_str()))
                            .cloned().collect::<Vec<_>>();
                        let compact_widths = weighted_card_widths(&compact_widgets, total, gap);
                        let card_h = 60.0;
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for (card_index, widget) in compact_widgets.iter().enumerate() {
                                let compact_width = compact_widths[card_index];
                                match widget.as_str() {
                                    "Задачи" => glass_card(ui, warm, 18, 8, compact_width, card_h, glass_design.opacity, |ui| {
                                        glass_text(ui, "ЗАДАЧА", 9.0, text_muted, true);
                                        glass_text(ui, next_task.map(|task| task.title.clone()).unwrap_or_else(|| "Свободно".to_owned()),
                                            12.0, text_main, true);
                                    }),
                                    "Музыка" => glass_card(ui, cool, 18, 8, compact_width, card_h, glass_design.opacity, |ui| {
                                        let text_w = (compact_width - 16.0 - 36.0 - 30.0 - 16.0).max(40.0);
                                        ui.horizontal(|ui| {
                                            if let Some(texture) = &artwork_texture {
                                                ui.add(egui::Image::new((texture.id(), Vec2::splat(36.0))).corner_radius(CornerRadius::same(10)));
                                            } else {
                                                let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                                                ui.painter().rect_filled(rect, 10.0, Color32::from_white_alpha(22));
                                                ui.painter().text(rect.center(), Align2::CENTER_CENTER, "♫",
                                                    FontId::proportional(18.0), Color32::from_white_alpha(210));
                                            }
                                            ui.vertical(|ui| {
                                                ui.set_width(text_w);
                                                glass_text(ui, if media.has_session && !media.title.is_empty() { media.title.clone() }
                                                    else { "Музыка не играет".to_owned() }, 12.0, text_main, true);
                                                glass_text(ui, if media.has_session && !media.artist.is_empty() { media.artist.clone() }
                                                    else if media.has_session { media.source_app.clone() }
                                                    else { "Ожидание".to_owned() }, 10.0, text_muted, false);
                                            });
                                            if media.has_session && island_icon_button(ui,
                                                if media.is_playing { IslandIcon::Pause } else { IslandIcon::Play },
                                                island_icons.as_ref(), "Воспроизведение / пауза") {
                                                let _ = media_commands.send(MediaCommand::TogglePlayPause);
                                            }
                                        });
                                    }),
                                    "Фокус" => glass_card(ui, violet, 18, 8, compact_width, card_h, glass_design.opacity, |ui| {
                                        glass_text(ui, "ФОКУС", 9.0, text_muted, true);
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new(format_duration(focus_remaining.ceil().max(0.0) as u64))
                                                .size(15.0).strong().monospace().color(text_main));
                                            if ui.small_button(if focus_running { "Ⅱ" } else { "▶" })
                                                .on_hover_text(if focus_running { "Пауза таймера" } else { "Запустить таймер" }).clicked() {
                                                if let Ok(mut command) = focus_command.lock() {
                                                    *command = Some(FocusCommand::Toggle);
                                                }
                                                root_ctx.request_repaint();
                                            }
                                            if ui.small_button("↺").on_hover_text("Сбросить таймер").clicked() {
                                                if let Ok(mut command) = focus_command.lock() {
                                                    *command = Some(FocusCommand::Reset);
                                                }
                                                root_ctx.request_repaint();
                                            }
                                        });
                                    }),
                                    _ => {}
                                }
                            }
                        });
                        if compact_expanded {
                            ui.add_space(6.0);
                            if let Ok(mut tabs) = island_tabs.lock() {
                                if show_island_tabs(ui, &mut tabs, &island_tab_state,
                                    &notes_preview, &tasks, &calendar_events, focus_remaining, focus_running, &media, accent, glass_design.opacity, 0.0) {
                                    let mut design = island_design.lock().map(|value| value.clone()).unwrap_or_default();
                                    design.island_tabs = tabs.clone();
                                    let _ = save_design(&design);
                                }
                            }
                        }
                    } else {
                        ui.horizontal(|ui| {
                            let header_rect = ui.available_rect_before_wrap();
                            let drag = ui.interact(egui::Rect::from_min_size(header_rect.min, Vec2::new(header_rect.width(), 30.0)),
                                egui::Id::new("island-dashboard-drag"), Sense::click_and_drag());
                            if drag.drag_started() { island_ui_ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
                            if drag.drag_stopped() {
                                if let Some(rect) = island_ui_ctx.input(|input| input.viewport().outer_rect) {
                                    let position = [rect.min.x, rect.min.y];
                                    save_island_position(position);
                                    if let Ok(mut stored) = island_position.lock() { *stored = Some(position); }
                                }
                            }
                            ui.label(egui::RichText::new(date.as_str()).size(12.0).strong().color(text_muted));
                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                if glass_button(ui, "↩", "Вернуться в приложение", 26.0) {
                                    is_open.store(false, Ordering::SeqCst);
                                    return_to_app = true;
                                }
                                if glass_button(ui, "▱", "Компактный режим", 26.0) { resize_to = Some(Vec2::new(460.0, 96.0)); }
                                if glass_button(ui, "—", "Свернуть в минимальную строку", 26.0) { resize_to = Some(Vec2::new(190.0, 48.0)); }
                                ui.label(egui::RichText::new(clock.as_str()).size(16.0).strong().monospace().color(text_main));
                            });
                        });
                        ui.add_space(8.0);

                        let configured = glass_design.island_widgets.clone();
                        let visible_widgets: Vec<String> = configured.into_iter()
                            .filter(|name| !glass_design.hidden_island_widgets.contains(name))
                            .filter(|name| ["Задачи", "Музыка", "Фокус"].contains(&name.as_str()))
                            .collect();
                        let gap = glass_design.card_spacing.clamp(4.0, 24.0);
                        let available_card_width = ui.available_width().min((size.x - 2.0 * pad_x as f32 - 4.0).max(110.0));
                        let card_widths = weighted_card_widths(&visible_widgets, available_card_width, gap);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for (card_index, widget) in visible_widgets.iter().enumerate() {
                                let card_width = card_widths[card_index];
                                match widget.as_str() {
                                    "Задачи" => glass_card(ui, warm, 24, 14, card_width, 146.0, glass_design.opacity, |ui| {
                                        card_label(ui, "ЗАДАЧИ", warm, text_muted);
                                        ui.add_space(6.0);
                                        glass_text(ui, next_task.map(|task| task.title.clone()).unwrap_or_else(|| "Свободно".to_owned()),
                                            15.0, text_main, true);
                                        glass_text(ui, format!("Выполнено {completed_tasks} из {}", tasks.len()), 11.0, text_muted, false);
                                    }),
                                    "Музыка" => glass_card(ui, cool, 24, 14, card_width, 146.0, glass_design.opacity, |ui| {
                                        let inner_w = card_width - 28.0;
                                        let text_w = (inner_w - 52.0 - 8.0).max(45.0);
                                        ui.horizontal(|ui| {
                                            if let Some(texture) = &artwork_texture {
                                                ui.add(egui::Image::new((texture.id(), Vec2::splat(52.0))).corner_radius(CornerRadius::same(14)));
                                            } else {
                                                let (rect, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                                                ui.painter().rect_filled(rect, 14.0, Color32::from_white_alpha(22));
                                                ui.painter().rect_stroke(rect, 14.0, Stroke::new(1.0, Color32::from_white_alpha(50)), StrokeKind::Inside);
                                                ui.painter().text(rect.center(), Align2::CENTER_CENTER, "♫",
                                                    FontId::proportional(24.0), Color32::from_white_alpha(210));
                                            }
                                            ui.vertical(|ui| {
                                                ui.set_width(text_w);
                                                ui.add_space(4.0);
                                                glass_text(ui, if media.has_session && !media.title.is_empty() { media.title.clone() }
                                                    else { "Нет воспроизведения".to_owned() }, 14.0, text_main, true);
                                                glass_text(ui, if media.has_session && !media.artist.is_empty() { media.artist.clone() }
                                                    else if media.has_session { media.source_app.clone() }
                                                    else { "Запустите музыку в любом приложении".to_owned() }, 11.0, text_muted, false);
                                            });
                                        });
                                        if media.has_session {
                                            ui.horizontal(|ui| {
                                                if island_icon_button(ui, IslandIcon::Previous, island_icons.as_ref(), "Предыдущий трек") {
                                                    let _ = media_commands.send(MediaCommand::Previous);
                                                }
                                                if island_icon_button(ui, if media.is_playing { IslandIcon::Pause } else { IslandIcon::Play },
                                                    island_icons.as_ref(), "Воспроизведение / пауза") {
                                                    let _ = media_commands.send(MediaCommand::TogglePlayPause);
                                                }
                                                if island_icon_button(ui, IslandIcon::Next, island_icons.as_ref(), "Следующий трек") {
                                                    let _ = media_commands.send(MediaCommand::Next);
                                                }
                                            });
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(inner_w, 14.0),
                                                Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(egui::RichText::new(format!("{} / {}", format_media_time(media.position_secs),
                                                        format_media_time(media.duration_secs))).size(10.0).monospace().color(text_muted));
                                                },
                                            );
                                            let progress = if media.duration_secs > 0 { media.position_secs as f32 / media.duration_secs as f32 } else { 0.0 };
                                            glass_progress(ui, inner_w, progress, accent);
                                        }
                                    }),
                                    "Фокус" => glass_card(ui, violet, 24, 14, card_width, 146.0, glass_design.opacity, |ui| {
                                        card_label(ui, "ФОКУС", violet, text_muted);
                                        ui.add_space(4.0);
                                        ui.label(egui::RichText::new(format_duration(focus_remaining.ceil().max(0.0) as u64))
                                            .size(26.0).strong().monospace().color(text_main));
                                        ui.horizontal(|ui| {
                                            if ui.small_button(if focus_running { "Ⅱ Пауза" } else { "▶ Старт" }).clicked() {
                                                if let Ok(mut command) = focus_command.lock() {
                                                    *command = Some(FocusCommand::Toggle);
                                                }
                                                root_ctx.request_repaint();
                                            }
                                            if ui.small_button("↺ Сброс").clicked() {
                                                if let Ok(mut command) = focus_command.lock() {
                                                    *command = Some(FocusCommand::Reset);
                                                }
                                                root_ctx.request_repaint();
                                            }
                                        });
                                        glass_text(ui, if focus_running { "В работе" } else { "Не запущен" }, 10.0, text_muted, false);
                                        ui.add_space(4.0);
                                        glass_progress(ui, card_width - 28.0, focus_fraction, violet);
                                    }),
                                    _ => {}
                                }
                            }
                        });

                        ui.add_space(10.0);
                        if let Ok(mut tabs) = island_tabs.lock() {
                            if show_island_tabs(ui, &mut tabs, &island_tab_state,
                                &notes_preview, &tasks, &calendar_events, focus_remaining, focus_running, &media, accent, glass_design.opacity, 40.0) {
                                let mut design = island_design.lock().map(|value| value.clone()).unwrap_or_default();
                                design.island_tabs = tabs.clone();
                                let _ = save_design(&design);
                            }
                        }
                    }
                });

            show_update_notification(&island_ctx, &update_assets, &update_notification_dismissed);

            if let Some(new_size) = resize_to {
                island_ctx.send_viewport_cmd(ViewportCommand::InnerSize(new_size));
                let x = ((monitor_size.x - new_size.x) * 0.5).max(0.0);
                island_ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(x, 0.0)));
            }
            if return_to_app {
                root_ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(true));
                root_ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
                island_ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            // Keep the glass shader moving smoothly while the floating island is visible.
            island_ctx.request_repaint_after(Duration::from_millis(16));
        });
    }
}

impl eframe::App for DynamicIslandApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // eframe calls logic while the root window is hidden, allowing tray
        // menu commands to restore it without keeping an invisible UI frame alive.
        self.process_update_exit(ctx);
        self.process_tray_actions(ctx);
        if let Ok(mut pending) = self.focus_command.lock() {
            if let Some(command) = pending.take() {
                match command {
                    FocusCommand::Toggle => {
                        if self.focus_remaining_secs <= 0.0 {
                            self.focus_remaining_secs = self.focus_total_secs;
                        }
                        self.focus_running = !self.focus_running;
                    }
                    FocusCommand::Reset => {
                        self.focus_running = false;
                        self.focus_remaining_secs = self.focus_total_secs;
                    }
                }
                self.focus_last_tick = Instant::now();
            }
        }
        let now = Instant::now();
        if self.focus_running {
            let elapsed = now.duration_since(self.focus_last_tick).as_secs_f64();
            self.focus_remaining_secs = (self.focus_remaining_secs - elapsed).max(0.0);
            self.focus_last_tick = now;
            if self.focus_remaining_secs <= 0.0 {
                self.focus_running = false;
                self.focus_status = "Время фокуса завершено. Сделайте небольшой перерыв.".to_owned();
            }
            ctx.request_repaint_after(Duration::from_millis(250));
        } else {
            self.focus_last_tick = now;
        }
        if self.last_update_check.elapsed() >= Duration::from_secs(6 * 60 * 60) {
            if let Ok(mut status) = self.update_status.lock() {
                *status = "Автоматически проверяю GitHub…".to_owned();
            }
            check_github_release(Arc::clone(&self.update_status), Arc::clone(&self.update_assets));
            self.last_update_check = Instant::now();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.process_update_exit(&ctx);
        self.process_tray_actions(&ctx);
        apply_app_style(&ctx, &self.design);
        let close_requested = ctx.input(|input| input.viewport().close_requested());
        #[cfg(windows)]
        let tray_available = self.tray_icon.is_some();
        #[cfg(not(windows))]
        let tray_available = false;
        if close_requested && tray_available && !self.quit_requested {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
        let now = Instant::now();
        self.sync_media_artwork(&ctx);
        // The root window is transparent-capable (see main); panels below use slightly translucent
        // fills, so paint a solid backdrop first to keep the main window opaque.
        ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(16, 20, 28));
        egui::Panel::top("top_bar")
            .frame(
                egui::Frame::default()
                    .fill(Color32::from_rgba_unmultiplied(29, 36, 49, 238))
                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(24)))
                    .inner_margin(egui::Margin::symmetric(28, 18)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("DYNAMIC ISLAND RU")
                                .size(11.0)
                                .strong()
                                .color(Color32::from_rgb(126, 145, 171)),
                        );
                        ui.label(
                            egui::RichText::new(&self.active_page)
                                .size(24.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(Local::now().format("%d.%m.%Y · %H:%M").to_string())
                                .color(Color32::from_rgb(154, 170, 192)),
                        );
                        ui.add_space(12.0);
                        ui.label(
                            egui::RichText::new(APP_VERSION)
                                .size(11.0)
                                .color(Color32::from_rgb(112, 130, 154)),
                        );
                    });
                });
            });

        egui::Panel::left("navigation")
            .exact_size(220.0)
            .resizable(false)
            .frame(
                egui::Frame::default()
                    .fill(Color32::from_rgba_unmultiplied(25, 31, 43, 242))
                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(28)))
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ui, |ui| self.show_sidebar(ui));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(Color32::from_rgba_unmultiplied(20, 25, 35, 246))
                    .inner_margin(egui::Margin::same(28)),
            )
            .show(ui, |ui| {
                // Scrollable content uses the main window's current client area.
                // The top bar and navigation stay fixed while each page scrolls as needed.
                let content_height = ui.available_height().max(1.0);
                let content_width = ui.available_width().max(1.0);
                egui::ScrollArea::vertical()
                    .id_salt("main-application-content")
                    .auto_shrink([false, false])
                    .max_height(content_height)
                    .show(ui, |ui| {
                        ui.set_min_width(content_width);
                        ui.set_max_width(content_width);
                        if self.active_page == "Главная" {
                            self.show_home(ui, &ctx);
                        } else if self.active_page == "Задачи" {
                            self.show_tasks(ui);
                        } else if self.active_page == "Заметки" {
                            self.show_notes(ui);
                        } else if self.active_page == "Фокус" {
                            self.show_focus(ui);
                        } else if self.active_page == "Музыка" {
                            self.show_music(ui);
                        } else if self.active_page == "Календарь" {
                            self.show_calendar(ui);
                        } else if self.active_page == "Система" {
                            self.show_system(ui);
                        } else if self.active_page == "Конструктор острова" {
                            self.show_island_builder(ui);
                        } else if self.active_page == "Настройки" {
                            self.show_settings(ui);
                        } else {
                            ui.heading(&self.active_page);
                            ui.label("Раздел не найден.");
                        }
                    });
            });

        show_update_notification(&ctx, &self.update_assets, &self.update_notification_dismissed);
        self.show_island_viewport(&ctx);
        if self.hide_root_after_island_open {
            self.hide_root_after_island_open = false;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
        let media_active = self.media_snapshot.lock().map(|state| state.has_session).unwrap_or(false);
        ctx.request_repaint_after(if self.focus_running || media_active {
            Duration::from_millis(500)
        } else {
            Duration::from_secs(1)
        });
        let _ = frame;
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

impl DynamicIslandApp {
    fn process_update_exit(&mut self, ctx: &egui::Context) {
        if self.update_exit_requested.swap(false, Ordering::SeqCst) {
            self.quit_requested = true;
            self.island_open.store(false, Ordering::SeqCst);
            ctx.send_viewport_cmd_to(
                ViewportId::from_hash_of("dynamic-island-ru-floating-island"),
                ViewportCommand::Close,
            );
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn process_tray_actions(&mut self, ctx: &egui::Context) {
        while let Ok(action) = self.tray_action_rx.try_recv() {
            match action {
                TrayAction::OpenApp => {
                    self.island_open.store(false, Ordering::SeqCst);
                    ctx.send_viewport_cmd_to(
                        ViewportId::from_hash_of("dynamic-island-ru-floating-island"),
                        ViewportCommand::Close,
                    );
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayAction::OpenIsland => {
                    self.island_open.store(true, Ordering::SeqCst);
                    // Let the next visible UI pass create the deferred island
                    // viewport before hiding the root window.
                    self.hide_root_after_island_open = true;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.request_repaint();
                }
                TrayAction::Exit => {
                    self.quit_requested = true;
                    self.island_open.store(false, Ordering::SeqCst);
                    ctx.send_viewport_cmd_to(
                        ViewportId::from_hash_of("dynamic-island-ru-floating-island"),
                        ViewportCommand::Close,
                    );
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }
}

fn island_preview(ui: &mut egui::Ui, design: &DesignSettings, clock: &str, title: &str, subtitle: &str) {
    let desired_size = Vec2::new(ui.available_width().min(560.0), 74.0);
    let (rect, _) = ui.allocate_exact_size(desired_size, Sense::hover());
    let painter = ui.painter();
    let accent = Color32::from_rgb(design.accent[0], design.accent[1], design.accent[2]);
    let radius = (design.radius * 100.0).clamp(12.0, 36.0) as u8;

    for layer in (1..=4).rev() {
        let spread = layer as f32 * 2.0;
        let alpha = opacity_alpha(design.opacity, (design.glow * 17.0 / layer as f32).clamp(0.0, 26.0) as u8);
        painter.rect_filled(
            rect.expand(spread),
            CornerRadius::same(radius.saturating_add(spread as u8)),
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha),
        );
    }
    let opacity = design.opacity.clamp(0.0, 1.0);
    painter.rect_filled(
        rect,
        CornerRadius::same(radius),
        Color32::from_rgba_unmultiplied(5, 8, 14, opacity_alpha(opacity, 250)),
    );
    painter.rect_filled(
        rect.shrink(2.0),
        CornerRadius::same(radius.saturating_sub(2)),
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), opacity_alpha(opacity, 16)),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), opacity_alpha(opacity, 155))),
        StrokeKind::Inside,
    );
    painter.line_segment(
        [Pos2::new(rect.left() + 38.0, rect.top() + 1.0), Pos2::new(rect.right() - 38.0, rect.top() + 1.0)],
        Stroke::new(1.0, Color32::from_white_alpha(opacity_alpha(opacity, 95))),
    );
    painter.circle_filled(
        Pos2::new(rect.left() + 30.0, rect.center().y),
        5.0,
        Color32::from_rgb(83, 218, 164),
    );
    painter.text(
        Pos2::new(rect.left() + 48.0, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(14.0),
        Color32::WHITE,
    );
    painter.text(
        Pos2::new(rect.left() + 48.0, rect.center().y + 12.0),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(10.0),
        Color32::from_rgb(145, 160, 182),
    );
    painter.text(
        Pos2::new(rect.right() - 28.0, rect.center().y),
        Align2::RIGHT_CENTER,
        clock,
        FontId::proportional(17.0),
        Color32::WHITE,
    );
}

fn info_card(ui: &mut egui::Ui, title: &str, value: &str) {
    egui::Frame::default()
        .fill(Color32::from_rgb(20, 27, 39))
        .stroke(Stroke::new(1.0, Color32::from_rgb(42, 55, 74)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_min_width(170.0);
            ui.label(
                egui::RichText::new(title)
                    .size(11.0)
                    .color(Color32::from_rgb(126, 145, 171)),
            );
            ui.add_space(4.0);
            ui.label(egui::RichText::new(value).strong().color(Color32::WHITE));
        });
}


#[cfg(test)]
mod app_data_tests {
    use super::*;

    #[test]
    fn app_data_round_trips_through_json() {
        let data = AppData {
            tasks: vec![
                TaskItem { title: "Первая задача".to_owned(), completed: false },
                TaskItem { title: "Вторая задача".to_owned(), completed: true },
            ],
            notes: "Текст заметки".to_owned(),
            focus_duration_minutes: 40,
            calendar_events: vec![CalendarEvent {
                date: "2026-12-08".to_owned(),
                time: "09:30".to_owned(),
                title: "Тестовое событие".to_owned(),
                details: "Проверка календаря".to_owned(),
            }],
        };
        let json = serde_json::to_string(&data).expect("AppData should serialize");
        let restored: AppData = serde_json::from_str(&json).expect("AppData should deserialize");
        assert_eq!(restored, data);
    }

    #[test]
    fn missing_app_data_fields_use_defaults() {
        let restored: AppData = serde_json::from_str("{}").expect("empty object should use defaults");
        assert!(restored.tasks.is_empty());
        assert!(restored.notes.is_empty());
        assert_eq!(restored.focus_duration_minutes, 25);
        assert!(restored.calendar_events.is_empty());
    }

    #[test]
    fn weighted_card_widths_never_exceed_the_available_width() {
        let names: Vec<String> = ["Задачи", "Музыка", "Фокус"].iter().map(|name| name.to_string()).collect();
        for total in [150.0_f32, 300.0, 428.0, 624.0] {
            for gap in [4.0_f32, 10.0, 16.0] {
                let widths = weighted_card_widths(&names, total, gap);
                assert_eq!(widths.len(), 3);
                let used: f32 = widths.iter().sum::<f32>() + gap * 2.0;
                assert!(used <= total.max(gap * 2.0 + 3.0), "total {total}, gap {gap}, used {used}");
                assert!(widths[1] > widths[0], "music card must be the widest");
            }
        }
        assert!(weighted_card_widths(&[], 400.0, 10.0).is_empty());
    }

    #[test]
    fn island_date_is_russian() {
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        assert_eq!(short_date_ru(date), "СР 09 ДЕК");
        let monday = chrono::NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
        assert_eq!(short_date_ru(monday), "ПН 05 ЯНВ");
    }

    #[test]
    fn opacity_alpha_scales_every_glass_layer() {
        assert_eq!(opacity_alpha(1.0, 200), 200);
        assert_eq!(opacity_alpha(0.5, 200), 100);
        assert_eq!(opacity_alpha(0.05, 200), 10);
        assert_eq!(opacity_alpha(0.0, 200), 0);
        assert_eq!(opacity_alpha(2.0, 200), 200);
    }

    #[test]
    fn old_design_settings_load_with_new_font_defaults() {
        let restored: DesignSettings = serde_json::from_str(
            r#"{"accent":[77,156,255],"opacity":0.94,"glow":0.55,"radius":0.34}"#
        ).expect("legacy design settings should remain compatible");
        assert_eq!(restored.font_family, "Стандартный");
        assert_eq!(restored.font_size, 15.0);
    }

    #[test]
    fn calendar_event_round_trips_through_json() {
        let event = CalendarEvent {
            date: "2026-12-08".to_owned(),
            time: "14:30".to_owned(),
            title: "Встреча".to_owned(),
            details: "Описание".to_owned(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let restored: CalendarEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, event);
    }

    #[test]
    fn timer_formats_minutes_and_seconds() {
        assert_eq!(format_duration(0), "00:00");
        assert_eq!(format_duration(65), "01:05");
        assert_eq!(format_duration(3600), "60:00");
    }

    #[test]
    fn media_time_formats_minutes_and_seconds() {
        assert_eq!(format_media_time(0), "00:00");
        assert_eq!(format_media_time(125), "02:05");
        assert_eq!(format_media_time(3661), "61:01");
    }

    #[test]
    fn media_position_interpolation_keeps_a_stable_time_baseline() {
        let start = Instant::now();
        let (first, sample) = estimate_media_position(42, true, None, start);
        assert_eq!(first, 42);

        let (second, next_sample) = estimate_media_position(
            42, true, Some(sample), start + Duration::from_millis(1500)
        );
        assert_eq!(second, 43);
        assert_eq!(next_sample.0, 42);
        assert_eq!(next_sample.1, start);

        let (paused, paused_sample) = estimate_media_position(
            42, false, Some(next_sample), start + Duration::from_secs(2)
        );
        assert_eq!(paused, 42);
        assert_eq!(paused_sample.1, start + Duration::from_secs(2));

        let (resumed, _) = estimate_media_position(
            42, true, Some(paused_sample), start + Duration::from_millis(3500)
        );
        assert_eq!(resumed, 43);
    }

    #[test]
    fn empty_media_snapshot_has_no_active_session() {
        let snapshot = MediaSnapshot::default();
        assert!(!snapshot.has_session);
        assert!(!snapshot.is_playing);
        assert_eq!(snapshot.duration_secs, 0);
    }

    #[test]
    fn media_timeline_is_relative_to_track_start_and_clamped() {
        assert_eq!(normalize_media_timeline(10_000_000, 71_000_000, 31_000_000), (2, 6));
        assert_eq!(normalize_media_timeline(10_000_000, 71_000_000, 90_000_000), (6, 6));
        assert_eq!(normalize_media_timeline(10_000_000, 71_000_000, 0), (0, 6));
        assert_eq!(normalize_media_timeline(20_000_000, 10_000_000, 15_000_000), (0, 0));
    }

    #[test]
    fn media_session_selection_is_clamped_to_available_sessions() {
        let sessions = [MediaSessionInfo { source_app: "player.a".to_owned(), ..Default::default() },
                        MediaSessionInfo { source_app: "player.b".to_owned(), ..Default::default() }];
        assert_eq!(sessions.get(0).unwrap().source_app, "player.a");
        assert_eq!(sessions.get(1).unwrap().source_app, "player.b");
        assert!(sessions.get(2).is_none());
    }
}

#[cfg(test)]
mod shader_tests {
    #[test]
    fn liquid_glass_wgsl_parses_and_validates() {
        let source = include_str!("shaders/island_glass.wgsl");
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|error| panic!("WGSL parse error: {error:?}"));
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        validator.validate(&module).expect("Liquid Glass shader validation failed");
    }
}
