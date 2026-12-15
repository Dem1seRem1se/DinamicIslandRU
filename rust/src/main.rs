#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};
use std::path::PathBuf;
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::thread;
use serde::{Deserialize, Serialize};

mod widgets;
mod system_monitor;
mod gpu_monitor;
mod weather;
mod notifications;
mod automation;

#[cfg(windows)]
mod native_renderer;
#[cfg(windows)]
mod native_window;

use chrono::{Datelike, Local};
use eframe::egui_wgpu::{self, wgpu};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Sense, Stroke,
    StrokeKind, Vec2, ViewportBuilder, ViewportCommand,
};

const APP_TITLE: &str = "Dynamic Island RU";
const APP_VERSION: &str = "0.8.1-dev.1";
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
    #[serde(default = "default_theme_mode")]
    theme_mode: String,
    accent: [u8; 3],
    opacity: f32,
    glow: f32,
    radius: f32,
    font_family: String,
    font_size: f32,
    island_tabs: Vec<String>,
    #[serde(default = "default_island_widgets")]
    island_widgets: Vec<String>,
    #[serde(default = "widgets::current_schema_version")]
    widget_schema_version: u32,
    #[serde(default)]
    hidden_island_widgets: Vec<String>,
    #[serde(default)]
    compact_hidden_island_widgets: Vec<String>,
    #[serde(default)]
    full_hidden_island_widgets: Vec<String>,
    #[serde(default)]
    widget_settings: std::collections::BTreeMap<String, widgets::WidgetSettings>,
    #[serde(default = "default_card_spacing")]
    card_spacing: f32,
    #[serde(default = "default_island_scale")]
    island_scale: f32,
    #[serde(default = "default_border_strength")]
    border_strength: f32,
    #[serde(default = "default_animation_intensity")]
    animation_intensity: f32,
    #[serde(default = "default_weather_city")]
    weather_city: String,
}

fn apply_app_style(ctx: &egui::Context, design: &DesignSettings) {
    let light = resolved_light_theme(&design.theme_mode);
    let theme = if light { egui::Theme::Light } else { egui::Theme::Dark };
    ctx.set_theme(theme);
    let mut style = (*ctx.style_of(theme)).clone();
    let family = if design.font_family == "Моноширинный" {
        egui::FontFamily::Monospace
    } else {
        egui::FontFamily::Proportional
    };
    style.override_font_id = Some(FontId::new(design.font_size.clamp(11.0, 24.0), family));
    style.visuals.dark_mode = !light;

    let accent = Color32::from_rgb(design.accent[0], design.accent[1], design.accent[2]);
    let accent_soft = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if light { 34 } else { 58 });
    let text = if light { Color32::from_rgb(37, 32, 51) } else { Color32::from_rgb(244, 241, 255) };
    let muted = if light { Color32::from_rgb(119, 113, 134) } else { Color32::from_rgb(153, 149, 173) };
    let surface = if light { Color32::from_rgb(255, 255, 255) } else { Color32::from_rgb(33, 31, 48) };
    let surface_subtle = if light { Color32::from_rgb(245, 242, 250) } else { Color32::from_rgb(41, 38, 58) };
    let border = if light { Color32::from_rgb(227, 223, 236) } else { Color32::from_rgb(53, 49, 73) };

    style.visuals.override_text_color = Some(text);
    style.visuals.panel_fill = if light { Color32::from_rgb(240, 238, 245) } else { Color32::from_rgb(21, 20, 33) };
    style.visuals.window_fill = surface;
    style.visuals.extreme_bg_color = if light { Color32::WHITE } else { Color32::from_rgb(16, 16, 26) };
    style.visuals.faint_bg_color = surface_subtle;
    style.visuals.text_edit_bg_color = Some(if light { Color32::WHITE } else { Color32::from_rgb(25, 23, 38) });
    style.visuals.widgets.noninteractive.bg_fill = surface_subtle;
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, muted);
    style.visuals.widgets.inactive.bg_fill = surface_subtle;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, border);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, text);
    style.visuals.widgets.hovered.bg_fill = accent_soft;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, accent);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.1, text);
    style.visuals.widgets.active.bg_fill = accent;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.2, Color32::WHITE);
    style.visuals.selection.bg_fill = accent_soft;
    style.visuals.selection.stroke = Stroke::new(1.0, accent);
    style.visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 12], blur: 32, spread: 0,
        color: Color32::from_black_alpha(if light { 28 } else { 112 }),
    };
    style.visuals.window_corner_radius = CornerRadius::same(18);
    style.visuals.menu_corner_radius = CornerRadius::same(12);
    style.visuals.widgets.noninteractive.corner_radius = CornerRadius::same(10);
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(10);
    style.visuals.widgets.hovered.corner_radius = CornerRadius::same(10);
    style.visuals.widgets.active.corner_radius = CornerRadius::same(10);
    style.spacing.item_spacing = Vec2::new(13.0, 11.0);
    style.spacing.button_padding = Vec2::new(15.0, 9.0);
    style.spacing.interact_size = Vec2::new(42.0, 38.0);
    style.spacing.slider_width = 196.0;
    style.spacing.combo_width = 176.0;
    style.spacing.indent = 22.0;
    style.spacing.window_margin = egui::Margin::same(18);
    style.spacing.menu_margin = egui::Margin::same(10);
    style.visuals.collapsing_header_frame = true;
    ctx.set_style_of(theme, style);
}

#[derive(Clone, Debug, Default, PartialEq)]
struct MediaSessionInfo {
    source_app: String,
    title: String,
    artist: String,
    is_playing: bool,
    position_secs: u64,
    duration_secs: u64,
    artwork: Option<Arc<Vec<u8>>>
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

#[derive(Clone, Debug)]
enum MediaCommand {
    SelectSession(String),
    TogglePlayPause,
    Previous,
    Next,
}

#[derive(Clone, Copy, Debug)]
enum FocusCommand {
    Toggle,
    Reset,
}


fn opacity_alpha(opacity: f32, base_alpha: u8) -> u8 {
    (base_alpha as f32 * opacity.clamp(0.0, 1.0)).round() as u8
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
    let dark = ui.visuals().dark_mode;
    let primary = if dark { Color32::from_rgb(244, 242, 255) } else { Color32::from_rgb(37, 32, 51) };
    let muted = if dark { Color32::from_rgb(158, 153, 179) } else { Color32::from_rgb(119, 113, 134) };
    let title_size = (ui.available_width() / 18.0).clamp(21.0, 29.0);
    ui.horizontal_top(|ui| {
        ui.add_space(1.0);
        ui.vertical(|ui| {
            ui.add(egui::Label::new(egui::RichText::new(eyebrow.to_uppercase()).size(9.5).strong().color(accent)).truncate());
            ui.add_space(2.0);
            ui.add(egui::Label::new(egui::RichText::new(title).size(title_size).strong().color(primary)).truncate());
            ui.add_space(1.0);
            ui.add(egui::Label::new(egui::RichText::new(subtitle).size(12.0).color(muted)).truncate());
        });
    });
    let y = ui.cursor().top() + 12.0;
    let x = ui.min_rect().left();
    let right = ui.min_rect().right();
    ui.painter().line_segment([Pos2::new(x, y), Pos2::new(right, y)],
        Stroke::new(1.0, if dark { Color32::from_rgb(57, 52, 76) } else { Color32::from_rgb(226, 221, 237) }));
    ui.painter().line_segment([Pos2::new(x, y), Pos2::new((x + 54.0).min(right), y)],
        Stroke::new(2.5, accent));
    ui.add_space(23.0);
}

/// Select a readable column count for dashboard cards and paired panels.
fn responsive_column_count(ui: &egui::Ui, max_columns: usize, min_column_width: f32) -> usize {
    let max_columns = max_columns.max(1);
    ((ui.available_width() / min_column_width.max(1.0)).floor() as usize).clamp(1, max_columns)
}

/// Main-window panel: use a stable graphite glass surface rather than the island's
/// fully translucent overlay (the main window has no backdrop blur behind its widgets).
fn glass_panel(ui: &mut egui::Ui, accent: Color32, pad: i8, add_contents: impl FnOnce(&mut egui::Ui)) {
    let dark = ui.visuals().dark_mode;
    let panel_fill = if dark { Color32::from_rgb(29, 27, 43) } else { Color32::from_rgb(253, 252, 255) };
    let panel_stroke = if dark { Color32::from_rgb(58, 53, 78) } else { Color32::from_rgb(226, 221, 237) };
    let top_edge = if dark { Color32::from_white_alpha(34) } else { Color32::WHITE };
    let frame = egui::Frame::default()
        .fill(panel_fill)
        .stroke(Stroke::new(1.0, panel_stroke))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(egui::Margin::same(pad));
    let response = frame.show(ui, add_contents).response;
    let rect = response.rect;

    // OVERLORD surfaces use a restrained accent rail instead of a permanent
    // purple outline around every card. Hover adds definition without noise.
    let accent_alpha = if response.is_pointer_button_down_on() { 220 } else if response.hovered() { 176 } else { 112 };
    ui.painter().line_segment(
        [Pos2::new(rect.left() + 16.0, rect.top() + 1.0), Pos2::new(rect.right() - 16.0, rect.top() + 1.0)],
        Stroke::new(1.0, top_edge),
    );
    ui.painter().line_segment(
        [Pos2::new(rect.left() + 16.0, rect.top() + 1.0), Pos2::new((rect.left() + 52.0).min(rect.right() - 8.0), rect.top() + 1.0)],
        Stroke::new(2.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), accent_alpha)),
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(16),
        Stroke::new(if response.hovered() { 1.25 } else { 1.0 }, if response.hovered() {
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if dark { 150 } else { 132 })
        } else { panel_stroke }),
        StrokeKind::Inside,
    );
}

/// Sidebar entry: fixed icon column, left-aligned single-line label, no wrapping.
/// The symbol "island" is drawn as a pill outline (no dependency on font glyph coverage).
fn nav_item(ui: &mut egui::Ui, symbol: &str, label: &str, selected: bool, accent: Color32) -> bool {
    let dark = ui.visuals().dark_mode;
    let width = ui.available_width().clamp(120.0, 200.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::click());
    let pressed = response.is_pointer_button_down_on();
    let painter = ui.painter();
    let accent_fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if pressed { 68 } else if dark { 42 } else { 30 });
    if selected {
        painter.rect_filled(rect, 13.0, accent_fill);
        painter.rect_stroke(rect, 13.0, Stroke::new(if pressed { 1.5 } else { 1.0 }, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if pressed { 190 } else { 118 })), StrokeKind::Inside);
        painter.rect_filled(
            egui::Rect::from_min_size(rect.left_top() + Vec2::new(1.0, 10.0), Vec2::new(3.0, rect.height() - 20.0)),
            2.0, accent,
        );
    } else if response.hovered() || pressed {
        painter.rect_filled(rect, 13.0, if dark {
            Color32::from_white_alpha(if pressed { 28 } else { 15 })
        } else {
            Color32::from_rgb(if pressed { 231 } else { 238 }, if pressed { 226 } else { 234 }, if pressed { 242 } else { 246 })
        });
        if pressed {
            painter.rect_stroke(rect, 13.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 88)), StrokeKind::Inside);
        }
    }
    let foreground = if selected { accent } else if dark { Color32::from_rgb(190, 186, 207) } else { Color32::from_rgb(83, 77, 99) };
    let press_offset = if pressed { Vec2::new(0.0, 1.0) } else { Vec2::ZERO };
    let icon_center = Pos2::new(rect.left() + 25.0, rect.center().y) + press_offset;
    let icon_rect = egui::Rect::from_center_size(icon_center, Vec2::splat(28.0));
    if selected {
        painter.rect_filled(icon_rect, 9.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if dark { 55 } else { 42 }));
    }
    if symbol == "island" {
        painter.rect_stroke(
            egui::Rect::from_center_size(icon_center, Vec2::new(18.0, 10.0)),
            5.0, Stroke::new(1.7, foreground), StrokeKind::Inside,
        );
        painter.circle_filled(Pos2::new(icon_center.x + 5.0, icon_center.y), 1.4, foreground);
    } else {
        painter.text(icon_center, Align2::CENTER_CENTER, symbol, FontId::proportional(16.0), foreground);
    }
    let text_left = rect.left() + 49.0;
    let max_text_width = (rect.right() - text_left - 8.0).max(20.0);
    let mut font_size = if selected { 14.0 } else { 13.5 };
    let mut galley = painter.layout_no_wrap(label.to_owned(), FontId::proportional(font_size), foreground);
    while galley.size().x > max_text_width && font_size > 10.5 {
        font_size -= 0.5;
        galley = painter.layout_no_wrap(label.to_owned(), FontId::proportional(font_size), foreground);
    }
    painter.galley(Pos2::new(text_left, rect.center().y - galley.size().y * 0.5) + press_offset, galley, foreground);
    response.on_hover_text(label).clicked()
}

fn glass_button(ui: &mut egui::Ui, glyph: &str, tooltip: &str, size: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let pressed = response.is_pointer_button_down_on();
    let hovered = response.hovered();
    let fill_alpha = if pressed { 72 } else if hovered { 42 } else { 18 };
    let stroke_alpha = if pressed { 150 } else if hovered { 96 } else { 44 };
    let glyph_alpha = if pressed { 235 } else if hovered { 255 } else { 215 };
    let center = rect.center() + if pressed { Vec2::new(0.0, 1.0) } else { Vec2::ZERO };
    let painter = ui.painter();
    painter.circle_filled(center, size * 0.5, Color32::from_white_alpha(fill_alpha));
    painter.circle_stroke(
        center,
        size * 0.5 - 0.5,
        Stroke::new(if pressed { 1.5 } else { 1.0 }, Color32::from_white_alpha(stroke_alpha)),
    );
    painter.text(
        center,
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(size * 0.5),
        Color32::from_white_alpha(glyph_alpha),
    );
    response.on_hover_text(tooltip).clicked()
}

/// Compact OVERLORD switch with a clear on/off track and tactile pressed state.
fn overlord_switch(ui: &mut egui::Ui, value: &mut bool, accent: Color32) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(48.0, 27.0), Sense::click());
    let dark = ui.visuals().dark_mode;
    let pressed = response.is_pointer_button_down_on();
    let clicked = response.clicked();
    if clicked {
        *value = !*value;
    }
    let track = if *value {
        accent
    } else if dark {
        Color32::from_rgb(62, 59, 77)
    } else {
        Color32::from_rgb(216, 212, 225)
    };
    let track = if pressed { track.gamma_multiply(0.88) } else { track };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(14), track);
    painter.rect_stroke(
        rect,
        CornerRadius::same(14),
        Stroke::new(1.0, if *value { accent } else if dark { Color32::from_rgb(82, 77, 99) } else { Color32::from_rgb(199, 194, 210) }),
        StrokeKind::Inside,
    );
    let switch_progress = ui.ctx().animate_bool(response.id, *value);
    let knob_x = rect.left() + 13.5 + switch_progress * (rect.width() - 27.0);
    let knob_center = Pos2::new(knob_x, rect.center().y + if pressed { 0.5 } else { 0.0 });
    painter.circle_filled(knob_center, 9.5, if *value { Color32::WHITE } else if dark { Color32::from_rgb(231, 228, 241) } else { Color32::WHITE });
    painter.circle_stroke(knob_center, 9.5, Stroke::new(0.7, Color32::from_black_alpha(if dark { 35 } else { 20 })));
    response.on_hover_text(if *value { "Включено" } else { "Выключено" });
    clicked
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

fn format_media_time(seconds: u64) -> String {
    let minutes = seconds / 60;
    let remaining_seconds = seconds % 60;
    format!("{minutes:02}:{remaining_seconds:02}")
}

/// Recognize Yandex Music across Store and desktop package identifiers.
fn is_yandex_music_app(source_app: &str) -> bool {
    let app_id = source_app.to_ascii_lowercase();
    app_id.contains("yandex") && app_id.contains("music")
}

/// Convert Windows application model IDs into readable player names for the music UI.
fn media_source_display_name(source_app: &str) -> String {
    let app_id = source_app.to_ascii_lowercase();
    if is_yandex_music_app(source_app) { return "Яндекс Музыка".to_owned(); }
    if app_id.contains("spotify") { return "Spotify".to_owned(); }
    if app_id.contains("vlc") { return "VLC".to_owned(); }
    if app_id.contains("foobar") { return "foobar2000".to_owned(); }
    if app_id.contains("chrome") { return "Google Chrome".to_owned(); }
    if app_id.contains("msedge") || app_id.contains("microsoftedge") { return "Microsoft Edge".to_owned(); }
    if app_id.contains("firefox") { return "Mozilla Firefox".to_owned(); }
    if app_id.contains("wmplayer") || app_id.contains("zunemusic") { return "Проигрыватель Windows".to_owned(); }

    let fallback = source_app.rsplit(['\\', '/', '.', '_']).find(|part| !part.trim().is_empty())
        .unwrap_or(source_app).trim();
    if fallback.is_empty() { "Неизвестный плеер".to_owned() } else { fallback.to_owned() }
}

/// Keep a user's selected player stable when Windows changes the order of media sessions.
/// When no preferred player remains, favor the active Windows session, then playing sessions,
/// with Yandex Music ahead of other players as the automatic fallback.
fn choose_media_session_index(
    sessions: &[MediaSessionInfo],
    preferred_app: Option<&str>,
    current_app: Option<&str>,
) -> Option<usize> {
    if sessions.is_empty() {
        return None;
    }

    if let Some(preferred) = preferred_app {
        if let Some(index) = sessions.iter().position(|session| session.source_app == preferred) {
            return Some(index);
        }
    }

    let current_index = current_app.and_then(|app_id| {
        sessions.iter().position(|session| session.source_app == app_id)
    });
    if let Some(index) = current_index.filter(|index| sessions[*index].is_playing) {
        return Some(index);
    }

    if let Some(index) = sessions.iter().position(|session| {
        session.is_playing && is_yandex_music_app(&session.source_app)
    }) {
        return Some(index);
    }
    if let Some(index) = sessions.iter().position(|session| session.is_playing) {
        return Some(index);
    }
    if current_index.is_some() {
        return current_index;
    }
    sessions.iter().position(|session| is_yandex_music_app(&session.source_app)).or(Some(0))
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

fn media_artwork_cache_key(source_app: &str, title: &str, artist: &str) -> String {
    format!("{source_app}\\0{title}\\0{artist}")
}

const MEDIA_METADATA_CACHE_TTL: Duration = Duration::from_secs(2);
const MEDIA_COMMAND_ERROR_TTL: Duration = Duration::from_secs(8);

fn media_status_with_command_error(
    command_error: Option<&(String, Instant)>,
    now: Instant,
    fallback: &str,
) -> String {
    match command_error {
        Some((message, recorded_at))
            if now.saturating_duration_since(*recorded_at) < MEDIA_COMMAND_ERROR_TTL => message.clone(),
        _ => fallback.to_owned(),
    }
}

fn media_status_is_error(status: &str) -> bool {
    status.starts_with("Ошибка")
        || status.starts_with("Не удалось")
        || status.contains("отклонил эту команду")
}

fn media_metadata_cache_is_fresh(cached_at: Instant, now: Instant) -> bool {
    now.saturating_duration_since(cached_at) < MEDIA_METADATA_CACHE_TTL
}

fn media_metadata_title_is_usable(title: &str) -> bool {
    !title.trim().is_empty() && title != "Без названия"
}

/// Preserve the last known track details if Windows temporarily fails to refresh metadata.
fn apply_stale_media_metadata(
    info: &mut MediaSessionInfo,
    cached: Option<&(String, String, Option<Arc<Vec<u8>>>, Instant)>,
) -> bool {
    if info.title != "Без названия" {
        return false;
    }
    let Some((title, artist, artwork, _)) = cached else {
        return false;
    };
    info.title = title.clone();
    info.artist = artist.clone();
    info.artwork = artwork.clone();
    true
}

const MEDIA_TIMELINE_CACHE_TTL: Duration = Duration::from_secs(10 * 60);

fn prune_media_timeline_cache(
    cache: &mut HashMap<String, (u64, Instant)>,
    now: Instant,
) {
    cache.retain(|_, (_, sampled_at)| {
        now.saturating_duration_since(*sampled_at) < MEDIA_TIMELINE_CACHE_TTL
    });
}

fn normalize_media_timeline(start_ticks: i64, end_ticks: i64, position_ticks: i64) -> (u64, u64) {
    const TICKS_PER_SECOND: i64 = 10_000_000;
    // Windows media timelines are external input; saturating arithmetic avoids
    // overflow if a provider returns malformed or extreme TimeSpan values.
    let duration_ticks = end_ticks.saturating_sub(start_ticks).max(0);
    let position_ticks = position_ticks.saturating_sub(start_ticks).clamp(0, duration_ticks);
    (
        (position_ticks / TICKS_PER_SECOND) as u64,
        (duration_ticks / TICKS_PER_SECOND) as u64,
    )
}

fn media_poll_interval(has_sessions: bool, is_playing: bool) -> Duration {
    if is_playing {
        Duration::from_millis(900)
    } else if has_sessions {
        Duration::from_millis(1500)
    } else {
        Duration::from_millis(2500)
    }
}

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
            let mut selected_session_app: Option<String> = None;
            // Some media providers keep TimelineProperties.Position static while playing.
            // Track the last raw sample and extrapolate monotonically between polls.
            let mut timeline_samples: HashMap<String, (u64, Instant)> = HashMap::new();
            let mut artwork_cache: HashMap<String, (Option<Arc<Vec<u8>>>, Instant)> = HashMap::new();
            // Avoid an asynchronous GSMTC metadata request for every 900 ms poll.
            // A short TTL still picks up track changes promptly while keeping artwork cached separately.
            let mut metadata_cache: HashMap<String, (String, String, Option<Arc<Vec<u8>>>, Instant)> = HashMap::new();
            // Keep playback command failures visible across polling snapshots instead of
            // letting the next successful metadata poll immediately overwrite the message.
            let mut command_error: Option<(String, Instant)> = None;
            let mut pending_commands: Vec<MediaCommand> = Vec::new();

            loop {
                let mut next_poll_interval = Duration::from_millis(2500);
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
                    // Drain commands before slow metadata/artwork requests for all sessions.
                    while let Some(command) = pending_commands.pop().or_else(|| receiver.try_recv().ok()) {
                        let command = match command {
                            MediaCommand::SelectSession(app_id) => {
                                selected_session_app = Some(app_id.clone());
                                metadata_cache.remove(&app_id);
                                continue;
                            }
                            other => other,
                        };
                        let target_session = if let Some(target_app) = selected_session_app.as_deref() {
                            current_manager.GetSessions().ok().and_then(|view| {
                                let count = view.Size().ok()?;
                                (0..count).find_map(|index| {
                                    let session = view.GetAt(index).ok()?;
                                    let app_id = session.SourceAppUserModelId().ok()?.to_string_lossy();
                                    (app_id == target_app).then_some(session)
                                })
                            })
                        } else {
                            current_manager.GetCurrentSession().ok()
                        };
                        let Some(session) = target_session else { continue; };
                        let is_track_skip = matches!(&command, MediaCommand::Next | MediaCommand::Previous);
                        let command_result = match command {
                            MediaCommand::TogglePlayPause => session.TryTogglePlayPauseAsync(),
                            MediaCommand::Previous => session.TrySkipPreviousAsync(),
                            MediaCommand::Next => session.TrySkipNextAsync(),
                            MediaCommand::SelectSession(_) => continue,
                        };
                        match command_result {
                            Ok(operation) => match operation.await {
                                Ok(true) => { command_error = None; }
                                Ok(false) => {
                                    command_error = Some((
                                        "Плеер не поддерживает или отклонил эту команду".to_owned(),
                                        Instant::now(),
                                    ));
                                }
                                Err(error) => {
                                    command_error = Some((format!("Ошибка команды плееру: {error}"), Instant::now()));
                                }
                            },
                            Err(error) => {
                                command_error = Some((format!("Не удалось отправить команду: {error}"), Instant::now()));
                            }
                        }
                        if is_track_skip {
                            if let Some(app_id) = selected_session_app.as_ref() {
                                metadata_cache.remove(app_id);
                            }
                        }
                    }

                    let current_app_id = current_manager.GetCurrentSession().ok()
                        .and_then(|session| session.SourceAppUserModelId().ok())
                        .map(|value| value.to_string_lossy());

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

                            let metadata_now = Instant::now();
                            let cached_metadata = metadata_cache.get(&info.source_app).and_then(|(title, artist, artwork, cached_at)| {
                                media_metadata_cache_is_fresh(*cached_at, metadata_now)
                                    .then(|| (title.clone(), artist.clone(), artwork.clone()))
                            });
                            if let Some((title, artist, artwork)) = cached_metadata {
                                info.title = title;
                                info.artist = artist;
                                info.artwork = artwork;
                            } else if let Ok(operation) = session.TryGetMediaPropertiesAsync() {
                                if let Ok(properties) = operation.await {
                                    info.title = properties.Title()
                                        .map(|value| value.to_string_lossy())
                                        .ok()
                                        .filter(|value| !value.trim().is_empty())
                                        .unwrap_or_else(|| "Без названия".to_owned());
                                    info.artist = properties.Artist()
                                        .map(|value| value.to_string_lossy())
                                        .unwrap_or_default();
                                    let artwork_key = media_artwork_cache_key(&info.source_app, &info.title, &info.artist);
                                    let cached_artwork = artwork_cache.get(&artwork_key).and_then(|(artwork, cached_at)| {
                                        let ttl = if artwork.is_some() { Duration::from_secs(30 * 60) } else { Duration::from_secs(15) };
                                        (cached_at.elapsed() < ttl).then(|| artwork.clone())
                                    });
                                    let is_selected_for_artwork = selected_session_app.as_deref()
                                        .map(|app_id| app_id == info.source_app)
                                        .unwrap_or_else(|| current_app_id.as_deref() == Some(info.source_app.as_str()));
                                    let artwork = if let Some(cached_artwork) = cached_artwork {
                                        cached_artwork
                                    } else if is_selected_for_artwork {
                                        let artwork = if let Ok(thumbnail) = properties.Thumbnail() {
                                            if let Ok(open_operation) = thumbnail.OpenReadAsync() {
                                                if let Ok(stream) = open_operation.await {
                                                    if let Ok(size) = stream.Size() {
                                                        if size > 0 && size <= 5 * 1024 * 1024 {
                                                            if let Ok(input_stream) = stream.GetInputStreamAt(0) {
                                                                if let Ok(reader) = windows::Storage::Streams::DataReader::CreateDataReader(&input_stream) {
                                                                    if let Ok(load_operation) = reader.LoadAsync(size as u32) {
                                                                        if let Ok(read_count) = load_operation.await {
                                                                            let mut bytes = vec![0u8; read_count as usize];
                                                                            if reader.ReadBytes(&mut bytes).is_ok() && !bytes.is_empty() { Some(Arc::new(bytes)) } else { None }
                                                                        } else { None }
                                                                    } else { None }
                                                                } else { None }
                                                            } else { None }
                                                        } else { None }
                                                    } else { None }
                                                } else { None }
                                            } else { None }
                                        } else { None };
                                        artwork_cache.insert(artwork_key, (artwork.clone(), Instant::now()));
                                        if artwork_cache.len() > 64 {
                                            if let Some(oldest_key) = artwork_cache.iter().min_by_key(|(_, (_, at))| *at).map(|(key, _)| key.clone()) {
                                                artwork_cache.remove(&oldest_key);
                                            }
                                        }
                                        artwork
                                    } else {
                                        None
                                    };
                                    info.artwork = artwork.clone();
                                    // Keep the last valid track if Windows returns empty metadata.
                                    if media_metadata_title_is_usable(&info.title) {
                                        metadata_cache.insert(info.source_app.clone(), (
                                            info.title.clone(), info.artist.clone(), artwork, Instant::now()
                                        ));
                                        if metadata_cache.len() > 32 {
                                            if let Some(oldest_key) = metadata_cache.iter()
                                                .min_by_key(|(_, (_, _, _, at))| *at)
                                                .map(|(key, _)| key.clone())
                                            {
                                                metadata_cache.remove(&oldest_key);
                                            }
                                        }
                                    }
                                }
                            }
                            if info.title == "Без названия" {
                                let source_app = info.source_app.clone();
                                let cached_metadata = metadata_cache.get(&source_app);
                                let _ = apply_stale_media_metadata(&mut info, cached_metadata);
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
                            session_infos.push(info);
                        }
                    }

                    let cache_now = Instant::now();
                    prune_media_timeline_cache(&mut timeline_samples, cache_now);

                    next_poll_interval = media_poll_interval(
                        !session_infos.is_empty(),
                        session_infos.iter().any(|session| session.is_playing),
                    );
                    selected_session_index = choose_media_session_index(
                        &session_infos,
                        selected_session_app.as_deref(),
                        current_app_id.as_deref(),
                    );
                    if selected_session_index.is_none() {
                        selected_session_app = None;
                    }

                    if let Some(index) = selected_session_index.filter(|index| *index < session_infos.len()) {
                        let selected = session_infos[index].clone();
                        let status = media_status_with_command_error(
                            command_error.as_ref(), Instant::now(), "Подключено к системным медиасеансам",
                        );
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
                                status,
                            };
                        }
                    } else if let Ok(mut state) = shared.lock() {
                        let status = media_status_with_command_error(
                            command_error.as_ref(), Instant::now(), "Ожидаю воспроизведения в совместимом приложении",
                        );
                        *state = MediaSnapshot {
                            sessions: session_infos,
                            status,
                            ..Default::default()
                        };
                    }
                }

                // The dedicated worker sleeps on the command channel, so media controls
                // interrupt the wait immediately instead of waiting for the next poll.
                match receiver.recv_timeout(next_poll_interval) {
                    Ok(command) => pending_commands.push(command),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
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
fn default_island_widgets() -> Vec<String> { widgets::default_widget_ids() }
fn default_card_spacing() -> f32 { 10.0 }

/// Shared spacing rule for every island layout. Invalid persisted values fall back safely.
fn island_card_gap(value: f32) -> f32 {
    if value.is_finite() { value.clamp(4.0, 24.0) } else { default_card_spacing() }
}

fn default_island_scale() -> f32 { 1.0 }
fn default_border_strength() -> f32 { 0.55 }
fn default_animation_intensity() -> f32 { 0.65 }
fn default_weather_city() -> String { String::new() }
fn default_theme_mode() -> String { "system".to_owned() }

#[cfg(windows)]
fn system_prefers_light_theme() -> bool {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
        .and_then(|key| key.get_value::<u32, _>("AppsUseLightTheme"))
        .map(|value| value != 0)
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn system_prefers_light_theme() -> bool { false }

fn resolved_light_theme(mode: &str) -> bool {
    match mode { "light" => true, "dark" => false, _ => system_prefers_light_theme() }
}

#[derive(Clone, Copy)]
enum IslandPreset { SystemBlue, Emerald, Violet, Graphite }

fn apply_island_preset(design: &mut DesignSettings, preset: IslandPreset) {
    let (accent, opacity, glow, radius, border_strength) = match preset {
        IslandPreset::SystemBlue => ([77, 156, 255], 0.94, 0.55, 0.34, 0.55),
        IslandPreset::Emerald => ([74, 205, 157], 0.92, 0.48, 0.32, 0.50),
        IslandPreset::Violet => ([139, 92, 246], 0.93, 0.62, 0.35, 0.58),
        IslandPreset::Graphite => ([166, 181, 202], 0.97, 0.22, 0.30, 0.42),
    };
    design.accent = accent;
    design.opacity = opacity;
    design.glow = glow;
    design.radius = radius;
    design.border_strength = border_strength;
}

impl Default for DesignSettings {
    fn default() -> Self {
        Self {
            theme_mode: default_theme_mode(),
            accent: [139, 92, 246],
            opacity: 0.94,
            glow: 0.55,
            radius: 0.34,
            font_family: "Стандартный".to_owned(),
            font_size: 15.0,
            island_tabs: vec!["Обзор".to_owned(), "Заметки".to_owned(), "События".to_owned()],
            island_widgets: default_island_widgets(),
            widget_schema_version: widgets::current_schema_version(),
            hidden_island_widgets: Vec::new(),
            compact_hidden_island_widgets: Vec::new(),
            full_hidden_island_widgets: Vec::new(),
            widget_settings: widgets::default_widget_settings(),
            card_spacing: default_card_spacing(),
            island_scale: default_island_scale(),
            border_strength: default_border_strength(),
            animation_intensity: default_animation_intensity(),
            weather_city: default_weather_city(),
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

fn calendar_event_is_upcoming(event: &CalendarEvent, now: chrono::NaiveDateTime) -> bool {
    let Ok(date) = chrono::NaiveDate::parse_from_str(&event.date, "%Y-%m-%d") else { return false; };
    let Ok(time) = chrono::NaiveTime::parse_from_str(&event.time, "%H:%M") else { return false; };
    date.and_time(time) >= now
}

fn scroll_max_offset(item_count: usize, visible_count: usize) -> usize {
    item_count.saturating_sub(visible_count)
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
    #[serde(default)]
    notification_center: notifications::NotificationCenterState,
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            tasks: Vec::new(),
            notes: String::new(),
            focus_duration_minutes: 25,
            calendar_events: Vec::new(),
            notification_center: notifications::NotificationCenterState::default(),
        }
    }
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

fn russian_weekday(date: chrono::NaiveDate) -> &'static str {
    const DAYS: [&str; 7] = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];
    DAYS[date.weekday().num_days_from_monday() as usize]
}

fn format_network_rate(bytes_per_second: u64) -> String {
    if bytes_per_second >= 1_048_576 {
        format!("{:.1} МБ/с", bytes_per_second as f64 / 1_048_576.0)
    } else if bytes_per_second >= 1_024 {
        format!("{:.0} КБ/с", bytes_per_second as f64 / 1_024.0)
    } else {
        format!("{bytes_per_second} Б/с")
    }
}

/// Relative width of an island card: music needs the most room for the title and controls.
fn island_card_weight(name: &str) -> f32 {
    widgets::widget_definition(name).map(|definition| definition.width_weight).unwrap_or(1.0)
}

/// Splits `total` points between cards without overflow and assigns rounding remainder
/// to the final card so the row fills its available width exactly.
fn weighted_card_widths(names: &[String], total: f32, gap: f32) -> Vec<f32> {
    if names.is_empty() { return Vec::new(); }
    let usable = (total - gap * names.len().saturating_sub(1) as f32).max(1.0);
    let weight_sum: f32 = names.iter().map(|name| island_card_weight(name)).sum::<f32>().max(f32::EPSILON);
    let mut widths: Vec<f32> = names.iter()
        .map(|name| (usable * island_card_weight(name) / weight_sum).floor())
        .collect();
    let allocated: f32 = widths.iter().sum();
    if let Some(last) = widths.last_mut() {
        *last += (usable - allocated).max(0.0);
    }
    widths
}

/// Returns the visible slice for a paged card row, clamping stale page indices safely.
fn widget_page_bounds(total: usize, page: usize, page_size: usize) -> (usize, usize) {
    if total == 0 { return (0, 0); }
    let page_size = page_size.max(1);
    let page_count = (total + page_size - 1) / page_size;
    let safe_page = page.min(page_count - 1);
    let start = safe_page * page_size;
    (start, (start + page_size).min(total))
}

fn format_duration(seconds: u64) -> String {
    let minutes = seconds / 60;
    let remaining_seconds = seconds % 60;
    format!("{minutes:02}:{remaining_seconds:02}")
}

fn app_data_directory_name(version: &str) -> &'static str {
    if version.starts_with("0.6.") { "DynamicIslandRU-Rust" } else { "DynamicIslandRU-Rust-Beta" }
}

fn app_identity_suffix(version: &str) -> &'static str {
    if version.starts_with("0.6.") {
        ""
    } else if version.starts_with("0.7.") {
        "-V07"
    } else if version.starts_with("0.8.") {
        "-V08"
    } else {
        "-Next"
    }
}

fn app_data_dir() -> PathBuf {
    let root = std::env::var_os("APPDATA").map(PathBuf::from)
        .unwrap_or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(std::env::temp_dir));
    root.join(app_data_directory_name(APP_VERSION))
}

fn app_data_path() -> PathBuf {
    app_data_dir().join("data.json")
}

fn automation_data_path() -> PathBuf {
    app_data_dir().join("automations.json")
}

fn automation_event_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)
        .unwrap_or_default().as_nanos();
    format!("app-{nanos}")
}

fn automation_timestamp_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH)
        .unwrap_or_default().as_millis().min(u64::MAX as u128) as u64
}

fn read_app_data_file(path: &std::path::Path) -> Option<AppData> {
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice::<AppData>(&bytes).ok()
}

fn load_app_data_from(path: &std::path::Path) -> AppData {
    let backup_path = path.with_extension("json.bak");
    let mut data = read_app_data_file(path)
        .or_else(|| read_app_data_file(&backup_path))
        .unwrap_or_default();
    // unread_count is derived data; rebuild it instead of trusting a stale
    // serialized value from an older or partially migrated data file.
    data.notification_center.reconcile_loaded_state(Local::now().timestamp());
    data
}

fn load_app_data() -> AppData {
    load_app_data_from(&app_data_path())
}

fn save_app_data_to(path: &std::path::Path, data: &AppData) -> Result<(), String> {
    std::fs::create_dir_all(path.parent().ok_or("Нет каталога пользовательских данных")?)
        .map_err(|error| format!("Не удалось создать каталог пользовательских данных: {error}"))?;
    let bytes = serde_json::to_vec_pretty(data)
        .map_err(|error| format!("Не удалось сериализовать пользовательские данные: {error}"))?;

    let temp_path = path.with_extension("json.tmp");
    let backup_path = path.with_extension("json.bak");
    if let Err(error) = std::fs::write(&temp_path, bytes) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("Не удалось записать временный файл данных: {error}"));
    }
    if let Err(error) = std::fs::OpenOptions::new().write(true).open(&temp_path).and_then(|file| file.sync_all()) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("Не удалось завершить запись пользовательских данных: {error}"));
    }

    let mut moved_primary_to_backup = false;
    if path.exists() {
        if read_app_data_file(path).is_some() {
            if backup_path.exists() {
                if let Err(error) = std::fs::remove_file(&backup_path) {
                    let _ = std::fs::remove_file(&temp_path);
                    return Err(format!("Не удалось подготовить резервную копию данных: {error}"));
                }
            }
            if let Err(error) = std::fs::rename(path, &backup_path) {
                let _ = std::fs::remove_file(&temp_path);
                return Err(format!("Не удалось создать резервную копию данных: {error}"));
            }
            moved_primary_to_backup = true;
        } else {
            if backup_path.exists() && read_app_data_file(&backup_path).is_none() {
                if let Err(error) = std::fs::remove_file(&backup_path) {
                    let _ = std::fs::remove_file(&temp_path);
                    return Err(format!("Не удалось удалить повреждённую резервную копию данных: {error}"));
                }
            }
            if let Err(error) = std::fs::remove_file(path) {
                let _ = std::fs::remove_file(&temp_path);
                return Err(format!("Не удалось заменить повреждённый файл данных: {error}"));
            }
        }
    }

    if let Err(error) = std::fs::rename(&temp_path, path) {
        if moved_primary_to_backup && !path.exists() {
            let _ = std::fs::rename(&backup_path, path);
        }
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("Не удалось завершить сохранение пользовательских данных: {error}"));
    }
    Ok(())
}

fn save_app_data(data: &AppData) -> Result<(), String> {
    save_app_data_to(&app_data_path(), data)
}

fn settings_path() -> PathBuf {
    app_data_dir().join("settings.json")
}
fn normalize_widget_config(design: &mut DesignSettings) {
    // Migrate only the two legacy built-in accent defaults to the OVERLORD brand violet.
    // Custom user-picked colors (emerald, graphite, or arbitrary RGB values) remain untouched.
    if design.accent == [166, 132, 255] || design.accent == [77, 156, 255] {
        design.accent = [139, 92, 246];
    }
    widgets::normalize_config(&mut design.widget_schema_version, &mut design.island_widgets,
        &mut design.hidden_island_widgets, &mut design.compact_hidden_island_widgets,
        &mut design.full_hidden_island_widgets, &mut design.widget_settings);

    let had_legacy_calendar_tab = design.island_tabs.iter().any(|tab| tab == "Календарь" || tab == "Дата");
    let mut normalized = Vec::with_capacity(design.island_tabs.len() + 1);
    for tab in std::mem::take(&mut design.island_tabs) {
        let canonical = if tab == "Календарь" || tab == "Дата" { "События".to_owned() } else { tab };
        if !normalized.contains(&canonical) { normalized.push(canonical); }
    }
    if had_legacy_calendar_tab && !normalized.iter().any(|tab| tab == "События") {
        normalized.push("События".to_owned());
    }
    design.island_tabs = normalized;
}

fn read_design_file(path: &std::path::Path) -> Option<DesignSettings> {
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice::<DesignSettings>(&bytes).ok()
}

fn load_design_from(path: &std::path::Path) -> DesignSettings {
    let backup_path = path.with_extension("json.bak");
    let mut design = read_design_file(path)
        .or_else(|| read_design_file(&backup_path))
        .unwrap_or_default();
    normalize_widget_config(&mut design);
    design
}

fn load_design() -> DesignSettings {
    load_design_from(&settings_path())
}

fn save_design_to(path: &std::path::Path, settings: &DesignSettings) -> Result<(), String> {
    std::fs::create_dir_all(path.parent().ok_or("Нет каталога настроек")?)
        .map_err(|e| format!("Не удалось создать каталог настроек: {e}"))?;

    let mut normalized = settings.clone();
    normalize_widget_config(&mut normalized);
    let bytes = serde_json::to_vec_pretty(&normalized)
        .map_err(|e| format!("Не удалось сериализовать настройки: {e}"))?;

    let temp_path = path.with_extension("json.tmp");
    let backup_path = path.with_extension("json.bak");
    std::fs::write(&temp_path, bytes)
        .map_err(|e| format!("Не удалось записать временный конфиг: {e}"))?;
    if let Err(error) = std::fs::OpenOptions::new().write(true).open(&temp_path).and_then(|file| file.sync_all()) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("Не удалось завершить запись временного конфига: {error}"));
    }

    let mut moved_primary_to_backup = false;
    if path.exists() {
        if read_design_file(path).is_some() {
            if backup_path.exists() {
                std::fs::remove_file(&backup_path).map_err(|e| {
                    let _ = std::fs::remove_file(&temp_path);
                    format!("Не удалось подготовить резервную копию настроек: {e}")
                })?;
            }
            if let Err(error) = std::fs::rename(path, &backup_path) {
                let _ = std::fs::remove_file(&temp_path);
                return Err(format!("Не удалось создать резервную копию настроек: {error}"));
            }
            moved_primary_to_backup = true;
        } else {
            // Keep a valid backup untouched when the primary settings file is already damaged.
            if backup_path.exists() && read_design_file(&backup_path).is_none() {
                std::fs::remove_file(&backup_path).map_err(|e| {
                    let _ = std::fs::remove_file(&temp_path);
                    format!("Не удалось удалить повреждённую резервную копию настроек: {e}")
                })?;
            }
            std::fs::remove_file(path).map_err(|e| {
                let _ = std::fs::remove_file(&temp_path);
                format!("Не удалось заменить повреждённый конфиг: {e}")
            })?;
        }
    }

    if let Err(error) = std::fs::rename(&temp_path, path) {
        if moved_primary_to_backup && !path.exists() {
            let _ = std::fs::rename(&backup_path, path);
        }
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("Не удалось завершить сохранение настроек: {error}"));
    }

    Ok(())
}

fn save_design(settings: &DesignSettings) -> Result<(), String> {
    save_design_to(&settings_path(), settings)
}


const DESIGN_PROFILE_SCHEMA_VERSION: u32 = 1;
const MAX_DESIGN_PROFILES: usize = 20;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct DesignProfile {
    id: String,
    name: String,
    design: DesignSettings,
}
impl Default for DesignProfile {
    fn default() -> Self {
        Self { id: "default".to_owned(), name: "Основной".to_owned(), design: DesignSettings::default() }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct DesignProfileStore {
    schema_version: u32,
    active_profile_id: String,
    profiles: Vec<DesignProfile>,
}
impl Default for DesignProfileStore {
    fn default() -> Self {
        Self { schema_version: DESIGN_PROFILE_SCHEMA_VERSION, active_profile_id: "default".to_owned(), profiles: vec![DesignProfile::default()] }
    }
}

fn normalize_design_settings(design: &mut DesignSettings) {
    if !design.opacity.is_finite() { design.opacity = 0.94; }
    design.opacity = design.opacity.clamp(0.0, 1.0);
    if !design.glow.is_finite() { design.glow = 0.55; }
    design.glow = design.glow.clamp(0.0, 1.0);
    if !design.radius.is_finite() { design.radius = 0.34; }
    design.radius = design.radius.clamp(0.12, 0.36);
    if !design.font_size.is_finite() { design.font_size = 15.0; }
    design.font_size = design.font_size.clamp(11.0, 24.0);
    if !design.card_spacing.is_finite() { design.card_spacing = default_card_spacing(); }
    design.card_spacing = design.card_spacing.clamp(4.0, 24.0);
    if !design.island_scale.is_finite() { design.island_scale = 1.0; }
    design.island_scale = design.island_scale.clamp(0.8, 1.2);
    if !design.border_strength.is_finite() { design.border_strength = default_border_strength(); }
    design.border_strength = design.border_strength.clamp(0.0, 1.0);
    if !design.animation_intensity.is_finite() { design.animation_intensity = default_animation_intensity(); }
    design.animation_intensity = design.animation_intensity.clamp(0.0, 1.0);
    if design.font_family != "Стандартный" && design.font_family != "Моноширинный" {
        design.font_family = "Стандартный".to_owned();
    }
    design.weather_city = design.weather_city.trim().chars().take(100).collect();
    if design.weather_city.is_empty() {
        design.weather_city = default_weather_city();
    }
    normalize_widget_config(design);
    // Only the six tabs supported by the native island renderer may enter an imported profile.
    const ALLOWED_TABS: [&str; 6] = ["Обзор", "Заметки", "События", "Фокус", "Музыка", "Задачи"];
    design.island_tabs.retain(|tab| ALLOWED_TABS.contains(&tab.as_str()));
    design.island_tabs.truncate(ALLOWED_TABS.len());
    if design.island_tabs.is_empty() {
        design.island_tabs = DesignSettings::default().island_tabs;
    }
}

impl DesignProfileStore {
    fn normalize(&mut self) {
        self.schema_version = DESIGN_PROFILE_SCHEMA_VERSION;
        let mut ids = std::collections::HashSet::new();
        self.profiles.retain_mut(|profile| {
            profile.id = profile.id.trim().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(48).collect();
            profile.name = profile.name.trim().chars().take(40).collect();
            if profile.id.is_empty() || profile.name.is_empty() || !ids.insert(profile.id.clone()) { return false; }
            normalize_design_settings(&mut profile.design);
            true
        });
        self.profiles.truncate(MAX_DESIGN_PROFILES);
        if self.profiles.is_empty() { self.profiles.push(DesignProfile::default()); }
        if !self.profiles.iter().any(|profile| profile.id == self.active_profile_id) {
            self.active_profile_id = self.profiles[0].id.clone();
        }
    }

    fn import_design_json(json: &str) -> Result<DesignSettings, String> {
        if json.len() > 262144 { return Err("Файл оформления превышает 256 КБ".to_owned()); }
        let mut design: DesignSettings = serde_json::from_str(json)
            .map_err(|error| format!("Некорректный JSON оформления: {error}"))?;
        normalize_design_settings(&mut design);
        Ok(design)
    }

    fn export_design_json(design: &DesignSettings) -> Result<String, String> {
        let mut normalized = design.clone();
        normalize_design_settings(&mut normalized);
        serde_json::to_string_pretty(&normalized).map_err(|error| format!("Не удалось экспортировать оформление: {error}"))
    }

    fn add_profile(&mut self, name: &str, design: &DesignSettings) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 40 { return Err("Название профиля должно содержать от 1 до 40 символов".to_owned()); }
        if self.profiles.len() >= MAX_DESIGN_PROFILES { return Err(format!("Можно создать не более {MAX_DESIGN_PROFILES} профилей")); }
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let mut id = format!("profile-{nonce:x}");
        let mut suffix = 1_u32;
        while self.profiles.iter().any(|profile| profile.id == id) {
            id = format!("profile-{nonce:x}-{suffix}");
            suffix = suffix.saturating_add(1);
        }
        let mut design = design.clone();
        normalize_design_settings(&mut design);
        self.profiles.push(DesignProfile { id: id.clone(), name: name.to_owned(), design });
        self.active_profile_id = id.clone();
        Ok(id)
    }

    fn activate(&mut self, id: &str) -> Option<DesignSettings> {
        let profile = self.profiles.iter().find(|profile| profile.id == id)?;
        self.active_profile_id = id.to_owned();
        Some(profile.design.clone())
    }

    fn rename_profile(&mut self, id: &str, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 40 {
            return Err("Название профиля должно содержать от 1 до 40 символов".to_owned());
        }
        let profile = self.profiles.iter_mut().find(|profile| profile.id == id)
            .ok_or_else(|| "Профиль не найден".to_owned())?;
        profile.name = name.to_owned();
        Ok(())
    }

    fn update_active_design(&mut self, design: &DesignSettings) {
        if let Some(profile) = self.profiles.iter_mut().find(|profile| profile.id == self.active_profile_id) {
            profile.design = design.clone();
            normalize_design_settings(&mut profile.design);
        }
    }

    fn reset_profile(&mut self, id: &str) -> Option<DesignSettings> {
        let profile = self.profiles.iter_mut().find(|profile| profile.id == id)?;
        profile.design = DesignSettings::default();
        self.active_profile_id = id.to_owned();
        Some(profile.design.clone())
    }

    fn remove_profile(&mut self, id: &str) -> bool {
        if self.profiles.len() <= 1 { return false; }
        let previous = self.profiles.len();
        self.profiles.retain(|profile| profile.id != id);
        if self.profiles.len() == previous { return false; }
        if !self.profiles.iter().any(|profile| profile.id == self.active_profile_id) {
            self.active_profile_id = self.profiles[0].id.clone();
        }
        true
    }
}

fn design_profiles_path() -> PathBuf {
    settings_path().with_file_name("design-profiles.json")
}
fn load_design_profiles() -> DesignProfileStore {
    load_design_profiles_from(&design_profiles_path())
}

/// Load profiles without discarding the legacy settings file when the profile
/// store is missing or cannot be recovered. This also handles interrupted first
/// migrations and corrupt profile files with no usable backup.
fn load_design_profiles_with_legacy_settings(
    path: &std::path::Path,
    legacy_design: &DesignSettings,
) -> (DesignProfileStore, DesignSettings) {
    let backup = path.with_extension("json.bak");
    let has_compatible_store =
        read_compatible_design_profiles(path).is_some()
            || read_compatible_design_profiles(&backup).is_some();

    let mut store = load_design_profiles_from(path);
    if !has_compatible_store {
        if let Some(default_profile) = store.profiles.iter_mut().find(|profile| profile.id == "default") {
            default_profile.design = legacy_design.clone();
            normalize_design_settings(&mut default_profile.design);
        }
        // A future-schema file deliberately blocks this write. The in-memory
        // legacy design is still retained for this session rather than replaced
        // with defaults; the newer file remains untouched.
        let _ = save_design_profiles_to(path, &store);
        return (store, legacy_design.clone());
    }

    let design = store.profiles
        .iter()
        .find(|profile| profile.id == store.active_profile_id)
        .map(|profile| profile.design.clone())
        .unwrap_or_else(|| legacy_design.clone());
    (store, design)
}
fn save_design_profiles(store: &DesignProfileStore) -> Result<(), String> {
    save_design_profiles_to(&design_profiles_path(), store)
}

fn read_compatible_design_profiles(path: &std::path::Path) -> Option<DesignProfileStore> {
    let bytes = std::fs::read(path).ok()?;
    let store = serde_json::from_slice::<DesignProfileStore>(&bytes).ok()?;
    if store.schema_version > DESIGN_PROFILE_SCHEMA_VERSION {
        return None;
    }
    Some(store)
}

fn load_design_profiles_from(path: &std::path::Path) -> DesignProfileStore {
    let backup = path.with_extension("json.bak");
    let recovered = read_compatible_design_profiles(path)
        .or_else(|| read_compatible_design_profiles(&backup));
    let mut store = recovered.unwrap_or_default();
    store.normalize();
    store
}
fn profile_file_has_future_schema(path: &std::path::Path) -> bool {
    std::fs::read(path).ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| value.get("schema_version").and_then(serde_json::Value::as_u64))
        .is_some_and(|version| version > DESIGN_PROFILE_SCHEMA_VERSION as u64)
}

fn save_design_profiles_to(path: &std::path::Path, store: &DesignProfileStore) -> Result<(), String> {
    let backup = path.with_extension("json.bak");
    if profile_file_has_future_schema(path) || profile_file_has_future_schema(&backup) {
        return Err("Файл профилей или его резервная копия созданы более новой версией приложения; сохранение заблокировано для защиты данных".to_owned());
    }
    std::fs::create_dir_all(path.parent().ok_or("Нет каталога профилей")?)
        .map_err(|error| format!("Не удалось создать каталог профилей: {error}"))?;
    let mut normalized = store.clone();
    normalized.normalize();
    let bytes = serde_json::to_vec_pretty(&normalized)
        .map_err(|error| format!("Не удалось сериализовать профили: {error}"))?;

    let temp = path.with_extension("json.tmp");
    let mut temp_file = std::fs::OpenOptions::new().create(true).truncate(true).write(true).open(&temp)
        .map_err(|error| format!("Не удалось открыть временный файл профилей: {error}"))?;
    if let Err(error) = std::io::Write::write_all(&mut temp_file, &bytes).and_then(|_| temp_file.sync_all()) {
        drop(temp_file);
        let _ = std::fs::remove_file(&temp);
        return Err(format!("Не удалось завершить запись временного файла профилей: {error}"));
    }
    drop(temp_file);

    let mut moved_primary_to_backup = false;
    if path.exists() {
        if read_compatible_design_profiles(path).is_some() {
            if backup.exists() {
                std::fs::remove_file(&backup).map_err(|error| {
                    let _ = std::fs::remove_file(&temp);
                    format!("Не удалось подготовить резервную копию профилей: {error}")
                })?;
            }
            if let Err(error) = std::fs::rename(path, &backup) {
                let _ = std::fs::remove_file(&temp);
                return Err(format!("Не удалось создать резервную копию профилей: {error}"));
            }
            moved_primary_to_backup = true;
        } else {
            if backup.exists() && read_compatible_design_profiles(&backup).is_none() {
                std::fs::remove_file(&backup).map_err(|error| {
                    let _ = std::fs::remove_file(&temp);
                    format!("Не удалось удалить повреждённую резервную копию профилей: {error}")
                })?;
            }
            std::fs::remove_file(path).map_err(|error| {
                let _ = std::fs::remove_file(&temp);
                format!("Не удалось заменить повреждённые профили: {error}")
            })?;
        }
    }
    if let Err(error) = std::fs::rename(&temp, path) {
        if moved_primary_to_backup && !path.exists() {
            let _ = std::fs::rename(&backup, path);
        }
        let _ = std::fs::remove_file(&temp);
        return Err(format!("Не удалось завершить сохранение профилей: {error}"));
    }
    Ok(())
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
    if let Ok(bytes) = serde_json::to_vec(&position) {
        // Position updates happen after a drag; write directly so later moves also persist on Windows.
        let _ = std::fs::write(path, bytes);
    }
}
#[cfg(windows)]
fn set_autostart(enabled: bool) -> Result<(), String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run").map_err(|e| e.to_string())?;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        key.set_value(&format!("DynamicIslandRU-Rust{}", app_identity_suffix(APP_VERSION)), &format!("\"{}\"", exe.display())).map_err(|e| e.to_string())
    } else {
        match key.delete_value(&format!("DynamicIslandRU-Rust{}", app_identity_suffix(APP_VERSION))) { Ok(()) => Ok(()), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()), Err(e) => Err(e.to_string()) }
    }
}
#[cfg(not(windows))]
fn set_autostart(_: bool) -> Result<(), String> { Err("Доступно только в Windows".to_owned()) }
#[cfg(windows)]
fn get_autostart() -> bool {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .and_then(|k| k.get_value::<String, _>(&format!("DynamicIslandRU-Rust{}", app_identity_suffix(APP_VERSION)))).is_ok()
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

    egui::Area::new(egui::Id::unique("dynamic-island-update-notification"))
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

fn expected_sha256_for_asset(manifest: &str, file_name: &str) -> Option<String> {
    manifest.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let hash = fields.next()?;
        let name = fields.next()?.trim_start_matches('*');
        if name == file_name
            && hash.len() == 64
            && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            Some(hash.to_ascii_lowercase())
        } else {
            None
        }
    })
}

fn download_verified_update(url: String, file_name: &'static str, checksums_url: String, status: Arc<Mutex<String>>, launch_installer: bool, exit_request: Arc<AtomicBool>, repaint_ctx: egui::Context) {
    thread::spawn(move || {
        let result = (|| -> Result<PathBuf, String> {
            let client = reqwest::blocking::Client::builder().user_agent("DynamicIslandRU-Updater").timeout(Duration::from_secs(180)).build().map_err(|e| e.to_string())?;
            if let Ok(mut state) = status.lock() { *state = format!("Загружаю {file_name}…"); }
            let bytes = client.get(&url).send().map_err(|e| format!("Ошибка загрузки: {e}"))?.error_for_status().map_err(|e| e.to_string())?.bytes().map_err(|e| e.to_string())?;
            let manifest = client.get(&checksums_url).send().map_err(|e| format!("Не удалось получить SHA-256 манифест: {e}"))?.error_for_status().map_err(|e| e.to_string())?.text().map_err(|e| e.to_string())?;
            let expected = expected_sha256_for_asset(&manifest, file_name)
                .ok_or_else(|| format!("В SHA256SUMS.txt нет корректной SHA-256 записи для {file_name}"))?;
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
    let mutex_name = format!("Local\\DynamicIslandRU-Rust-SingleInstance{}", app_identity_suffix(APP_VERSION));
    let name: Vec<u16> = mutex_name.encode_utf16().chain(std::iter::once(0)).collect();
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
    #[cfg(windows)]
    native_island: Option<native_window::NativeIslandWindow>,
    #[cfg(windows)]
    native_mode: native_window::NativeIslandMode,
    #[cfg(windows)]
    native_last_mode: native_window::NativeIslandMode,
    #[cfg(windows)]
    native_last_visible: bool,
    #[cfg(windows)]
    native_last_scale: f32,
    #[cfg(windows)]
    compact_widget_page: usize,
    #[cfg(windows)]
    full_widget_page: usize,
    #[cfg(windows)]
    native_island_status: String,
    #[cfg(windows)]
    native_artwork: Option<Arc<native_renderer::ArtworkRun>>,
    #[cfg(windows)]
    notification_access_status: String,
    #[cfg(windows)]
    notification_access_operation: Option<windows::Foundation::IAsyncOperation<windows::UI::Notifications::Management::UserNotificationListenerAccessStatus>>,
    #[cfg(windows)]
    notification_poll_operation: Option<windows::Foundation::IAsyncOperation<windows::Foundation::Collections::IVectorView<windows::UI::Notifications::UserNotification>>>,
    #[cfg(windows)]
    notification_last_poll: Instant,
    notification_initial_snapshot_loaded: bool,
    notification_persistence: notifications::NotificationPersistenceState,
    notification_last_persistence_retry: Option<Instant>,
    notification_toast_queue: VecDeque<notifications::NotificationItem>,
    notification_active_toast: Option<notifications::NotificationItem>,
    notification_toast_started_at: Option<Instant>,
    notification_toast_until: Option<Instant>,
    notification_search: String,
    notification_filter: u8,
    island_position: Arc<Mutex<Option<[f32; 2]>>>,
    island_tab_state: Arc<Mutex<String>>,
    island_tab_scroll: usize,
    island_tabs: Arc<Mutex<Vec<String>>>,
    design: DesignSettings,
    design_profiles: DesignProfileStore,
    profile_selected_id: String,
    profile_name_input: String,
    profile_import_json: String,
    profile_preview_original: Option<DesignSettings>,
    profile_reset_confirm: bool,
    data: AppData,
    task_input: String,
    calendar_date: String,
    calendar_time: String,
    calendar_title: String,
    calendar_details: String,
    system_status: String,
    system_snapshot: Arc<Mutex<system_monitor::SystemSnapshot>>,
    weather_snapshot: Arc<Mutex<weather::WeatherSnapshot>>,
    weather_commands: std::sync::mpsc::Sender<String>,
    weather_city_input: String,
    app_started_at: Instant,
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
    automation_store: automation::AutomationStore,
    automation_engine: automation::AutomationEngine,
    automation_status: String,
    automation_last_runs: HashMap<String, String>,
    automation_journal: automation::AutomationJournal,
    automation_last_media_state: Option<(String, bool)>,
    automation_media_state_initialized: bool,
}

impl DynamicIslandApp {
    fn persist_design_and_profile(&mut self) -> Result<(), String> {
        self.design_profiles.update_active_design(&self.design);
        // design-profiles.json is authoritative; settings.json is a compatibility mirror.
        save_design_profiles(&self.design_profiles)?;
        save_design(&self.design).map_err(|error| {
            format!("Профиль сохранён, но совместимая копия settings.json не обновлена: {error}")
        })
    }

    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let legacy_design = load_design();
        let profiles_path = design_profiles_path();
        let (mut design_profiles, mut design) =
            load_design_profiles_with_legacy_settings(&profiles_path, &legacy_design);
        if profiles_path.exists()
            && (read_compatible_design_profiles(&profiles_path).is_some()
                || read_compatible_design_profiles(&profiles_path.with_extension("json.bak")).is_some())
        {
            let _ = save_design(&design);
        }
        let profile_selected_id = design_profiles.active_profile_id.clone();
        apply_app_style(&cc.egui_ctx, &design);

        let update_status = Arc::new(Mutex::new("Проверяю GitHub при запуске…".to_owned()));
        let update_assets = Arc::new(Mutex::new(None));
        check_github_release(Arc::clone(&update_status), Arc::clone(&update_assets));
        let data = load_app_data();
        let (automation_store, automation_status) = match automation::AutomationStore::load_with_backup(&automation_data_path()) {
            Ok(store) => (store, "Правила автоматизации загружены".to_owned()),
            Err(error) => (automation::AutomationStore::default(), format!("Не удалось загрузить автоматизации; исходный файл сохранён: {error}")),
        };
        let system_snapshot = system_monitor::start_system_monitor();
        let (weather_snapshot, weather_commands) = weather::start_weather_service(design.weather_city.clone());
        let weather_city_input = design.weather_city.clone();
        let focus_total_secs = data.focus_duration_minutes.clamp(1, 180) as f64 * 60.0;
        let (media_snapshot, media_commands) = start_media_service();
        let (tray_icon, tray_action_rx) = create_system_tray(&cc.egui_ctx);
        #[cfg(windows)]
        let mut native_initial = native_window::NativeIslandSnapshot::default();
        #[cfg(windows)]
        {
            native_initial.position = load_island_position().map(|position| [position[0] as i32, position[1] as i32]);
            native_initial.ui_scale = design.island_scale.clamp(0.8, 1.2);
            native_initial.font_scale = (design.font_size / 13.0).clamp(0.7, 1.5);
            native_initial.force_monospace = design.font_family == "Моноширинный";
        }
        #[cfg(windows)]
        let notification_access_status = {
            use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
            match UserNotificationListener::Current().and_then(|listener| listener.GetAccessStatus()) {
                Ok(UserNotificationListenerAccessStatus::Allowed) => "Доступ к уведомлениям Windows разрешён".to_owned(),
                Ok(UserNotificationListenerAccessStatus::Denied) => "Доступ запрещён в настройках Windows".to_owned(),
                Ok(UserNotificationListenerAccessStatus::Unspecified) => "Разрешение ещё не запрошено".to_owned(),
                Ok(_) => "Получен неизвестный статус разрешения Windows".to_owned(),
                Err(error) => format!("Слушатель уведомлений недоступен: {error}"),
            }
        };
        #[cfg(windows)]
        let (native_island, native_island_status) = match native_window::NativeIslandWindow::spawn(native_initial) {
            Ok(window) => (Some(window), "Нативный Direct2D остров готов".to_owned()),
            Err(error) => (None, format!("Ошибка запуска нативного острова: {error}")),
        };
        Self {
            active_page: "Главная".to_owned(),
            island_open: Arc::new(AtomicBool::new(false)),
            #[cfg(windows)]
            native_island,
            #[cfg(windows)]
            native_mode: native_window::NativeIslandMode::Full,
            #[cfg(windows)]
            native_last_mode: native_window::NativeIslandMode::Full,
            #[cfg(windows)]
            native_last_visible: false,
            #[cfg(windows)]
            native_last_scale: design.island_scale.clamp(0.8, 1.2),
            #[cfg(windows)]
            compact_widget_page: 0,
            #[cfg(windows)]
            full_widget_page: 0,
            #[cfg(windows)]
            native_island_status,
            #[cfg(windows)]
            native_artwork: None,
            #[cfg(windows)]
            notification_access_status,
            #[cfg(windows)]
            notification_access_operation: None,
            #[cfg(windows)]
            notification_poll_operation: None,
            #[cfg(windows)]
            notification_last_poll: Instant::now(),
            notification_initial_snapshot_loaded: false,
            notification_persistence: notifications::NotificationPersistenceState::default(),
            notification_last_persistence_retry: None,
            notification_toast_queue: VecDeque::new(),
            notification_active_toast: None,
            notification_toast_started_at: None,
            notification_toast_until: None,
            notification_search: String::new(),
            notification_filter: 0,
            island_position: Arc::new(Mutex::new(load_island_position())),
            island_tab_state: Arc::new(Mutex::new("Обзор".to_owned())),
            island_tab_scroll: 0,
            island_tabs: Arc::new(Mutex::new(design.island_tabs.clone())),
            design,
            design_profiles,
            profile_selected_id,
            profile_name_input: String::new(),
            profile_import_json: String::new(),
            profile_preview_original: None,
            profile_reset_confirm: false,
            data,
            task_input: String::new(),
            calendar_date: Local::now().format("%Y-%m-%d").to_string(),
            calendar_time: "09:00".to_owned(),
            calendar_title: String::new(),
            calendar_details: String::new(),
            system_status: String::new(),
            system_snapshot,
            weather_snapshot,
            weather_commands,
            weather_city_input,
            app_started_at: Instant::now(),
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
            automation_store,
            automation_engine: automation::AutomationEngine::default(),
            automation_status,
            automation_last_runs: HashMap::new(),
            automation_journal: automation::AutomationJournal::default(),
            automation_last_media_state: None,
            automation_media_state_initialized: false,
        }
    }


    fn save_automation_rules(&mut self) {
        self.automation_status = match self.automation_store.save_atomic(&automation_data_path()) {
            Ok(()) => "Правила автоматизации сохранены".to_owned(),
            Err(error) => format!("Не удалось сохранить правила автоматизации: {error}"),
        };
    }

    fn add_automation_rule(
        &mut self,
        name: &str,
        trigger: automation::AutomationTrigger,
        action: automation::AutomationAction,
    ) {
        if self.automation_store.rules.len() >= 128 {
            self.automation_status = "Достигнут лимит в 128 правил".to_owned();
            return;
        }
        let id = format!("rule-{}", automation_event_id());
        self.automation_store.rules.push(automation::AutomationRule {
            id,
            name: name.to_owned(),
            enabled: true,
            trigger,
            action,
            cooldown_seconds: 30,
        });
        self.save_automation_rules();
    }

    fn publish_automation_event(&mut self, kind: automation::AppEventKind, ctx: &egui::Context) {
        let event = automation::AppEvent {
            id: automation_event_id(),
            occurred_at_ms: automation_timestamp_ms(),
            origin: automation::EventOrigin::Application,
            kind,
        };
        let trigger_label = match &event.kind {
            automation::AppEventKind::NotificationReceived => "Новое уведомление",
            automation::AppEventKind::FocusCompleted => "Фокус завершён",
            automation::AppEventKind::MediaPlaybackChanged { is_playing: true } => "Воспроизведение началось",
            automation::AppEventKind::MediaPlaybackChanged { is_playing: false } => "Воспроизведение приостановлено",
        };
        let evaluation = self
            .automation_engine
            .evaluate_detailed(&self.automation_store, &event);
        for skipped in evaluation.skipped {
            let rule_name = skipped
                .rule_id
                .as_deref()
                .and_then(|id| self.automation_store.rules.iter().find(|rule| rule.id == id))
                .map(|rule| rule.name.clone())
                .unwrap_or_else(|| "Событие".to_owned());
            self.automation_journal
                .record(automation::AutomationJournalEntry {
                    rule_id: skipped.rule_id.unwrap_or_default(),
                    rule_name,
                    trigger_label: trigger_label.to_owned(),
                    action_label: "—".to_owned(),
                    executed_at: Local::now().format("%H:%M:%S").to_string(),
                    result_label: format!("Пропущено: {}", skipped.reason.label()),
                });
        }
        for execution in evaluation.executions {
            let rule_name = self.automation_store.rules.iter()
                .find(|rule| rule.id == execution.rule_id)
                .map(|rule| rule.name.clone())
                .unwrap_or_else(|| execution.rule_id.clone());
            let action_label = match execution.action {
                automation::AutomationAction::ShowIsland => "Показать остров",
                automation::AutomationAction::HideIsland => "Скрыть остров",
            };
            self.automation_last_runs.insert(
                execution.rule_id.clone(),
                format!("Последний запуск: {trigger_label} · {}", Local::now().format("%H:%M:%S")),
            );
            self.automation_journal.record(automation::AutomationJournalEntry {
                rule_id: execution.rule_id.clone(),
                rule_name,
                trigger_label: trigger_label.to_owned(),
                action_label: action_label.to_owned(),
                executed_at: Local::now().format("%H:%M:%S").to_string(),
                result_label: "Выполнено".to_owned(),
            });
            match execution.action {
                automation::AutomationAction::ShowIsland => {
                    self.island_open.store(true, Ordering::SeqCst);
                    #[cfg(windows)]
                    { self.native_mode = native_window::NativeIslandMode::Full; }
                    self.hide_root_after_island_open = true;
                    self.automation_status = format!("Сработало правило: {}", execution.rule_id);
                    ctx.request_repaint();
                }
                automation::AutomationAction::HideIsland => {
                    self.island_open.store(false, Ordering::SeqCst);
                    #[cfg(windows)]
                    if let Some(window) = self.native_island.as_ref() { window.hide(); }
                    self.hide_root_after_island_open = false;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                    self.automation_status = format!("Сработало правило: {}", execution.rule_id);
                    ctx.request_repaint();
                }
            }
        }
    }

    fn poll_media_automation_event(&mut self, ctx: &egui::Context) {
        let current = self.media_snapshot.lock().ok().and_then(|snapshot| {
            snapshot.has_session.then(|| (snapshot.source_app.clone(), snapshot.is_playing))
        });
        if !self.automation_media_state_initialized {
            self.automation_last_media_state = current;
            self.automation_media_state_initialized = true;
            return;
        }

        let previous = self.automation_last_media_state.clone();
        self.automation_last_media_state = current.clone();
        let kind = match (previous, current) {
            (Some((_, was_playing)), Some((_, is_playing))) if was_playing != is_playing => {
                Some(automation::AppEventKind::MediaPlaybackChanged { is_playing })
            }
            (None, Some((_, true))) => Some(automation::AppEventKind::MediaPlaybackChanged { is_playing: true }),
            _ => None,
        };
        if let Some(kind) = kind {
            self.publish_automation_event(kind, ctx);
        }
    }

    fn show_automations(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let dark = ui.visuals().dark_mode;
        let primary = if dark { Color32::from_rgb(245, 243, 255) } else { Color32::from_rgb(37, 32, 51) };
        let muted = if dark { Color32::from_rgb(154, 149, 174) } else { Color32::from_rgb(119, 113, 134) };
        page_header(ui, "RULE ENGINE  /  WORKFLOW", "Автоматизация", "Создавай локальные правила и управляй реакциями приложения.", accent);

        glass_panel(ui, accent, 14, |ui| {
            ui.label(egui::RichText::new("БЫСТРЫЕ СЦЕНАРИИ").size(9.0).strong().color(accent));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let quick = egui::Button::new(egui::RichText::new("◷  Фокус завершён").strong().color(Color32::WHITE))
                    .fill(accent).stroke(Stroke::NONE).corner_radius(CornerRadius::same(10));
                if ui.add(quick).clicked() {
                    self.add_automation_rule("Показать остров после фокуса", automation::AutomationTrigger::FocusCompleted, automation::AutomationAction::ShowIsland);
                }
                let secondary_fill = if dark { Color32::from_rgb(42, 38, 59) } else { Color32::from_rgb(245, 242, 250) };
                let secondary_stroke = if dark { Color32::from_rgb(66, 60, 86) } else { Color32::from_rgb(226, 221, 237) };
                for (label, name, trigger, action) in [
                    ("♫  Старт музыки", "Показать остров при старте музыки", automation::AutomationTrigger::MediaStarted, automation::AutomationAction::ShowIsland),
                    ("Ⅱ  Музыка на паузе", "Скрыть остров на паузе", automation::AutomationTrigger::MediaPaused, automation::AutomationAction::HideIsland),
                ] {
                    let button = egui::Button::new(egui::RichText::new(label).strong().color(primary))
                        .fill(secondary_fill).stroke(Stroke::new(1.0, secondary_stroke)).corner_radius(CornerRadius::same(10));
                    if ui.add(button).clicked() { self.add_automation_rule(name, trigger, action); }
                }
                #[cfg(windows)]
                {
                    let button = egui::Button::new(egui::RichText::new("▣  Новое уведомление").strong().color(primary))
                        .fill(secondary_fill).stroke(Stroke::new(1.0, secondary_stroke)).corner_radius(CornerRadius::same(10));
                    if ui.add(button).clicked() {
                        self.add_automation_rule("Показать остров при уведомлении", automation::AutomationTrigger::NotificationReceived, automation::AutomationAction::ShowIsland);
                    }
                }
            });
        });

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("АКТИВНЫЕ ПРАВИЛА").size(9.0).strong().color(accent));
                ui.label(egui::RichText::new("Мои сценарии").size(18.0).strong().color(primary));
            });
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                egui::Frame::default().fill(if dark { Color32::from_rgb(38, 35, 54) } else { Color32::from_rgb(245, 242, 250) })
                    .corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                        ui.label(egui::RichText::new(format!("{}/128", self.automation_store.rules.len())).size(10.0).strong().color(accent));
                    });
            });
        });

        let mut changed = false;
        let mut remove_id: Option<String> = None;
        for rule in &mut self.automation_store.rules {
            ui.add_space(7.0);
            glass_panel(ui, accent, 12, |ui| {
                ui.horizontal(|ui| {
                    changed |= overlord_switch(ui, &mut rule.enabled, accent);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&rule.name).size(12.0).strong().color(primary));
                        let trigger = match rule.trigger {
                            automation::AutomationTrigger::NotificationReceived => "Новое уведомление",
                            automation::AutomationTrigger::FocusCompleted => "Фокус завершён",
                            automation::AutomationTrigger::MediaStarted => "Началось воспроизведение",
                            automation::AutomationTrigger::MediaPaused => "Воспроизведение приостановлено",
                        };
                        let action = match rule.action {
                            automation::AutomationAction::ShowIsland => "Показать остров",
                            automation::AutomationAction::HideIsland => "Скрыть остров",
                        };
                        ui.label(egui::RichText::new(format!("{trigger}  →  {action}")).size(10.0).color(muted));
                        let last_run = self.automation_last_runs.get(&rule.id).map(String::as_str).unwrap_or("Ещё не срабатывало");
                        ui.label(egui::RichText::new(last_run).size(9.0).color(Color32::from_rgb(64, 174, 133)));
                    });
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        let remove = egui::Button::new(egui::RichText::new("Удалить").size(9.0).strong()
                            .color(if dark { Color32::from_rgb(224, 153, 165) } else { Color32::from_rgb(177, 69, 91) }))
                            .fill(if dark { Color32::from_rgb(57, 35, 48) } else { Color32::from_rgb(252, 240, 244) })
                            .stroke(Stroke::new(1.0, if dark { Color32::from_rgb(91, 52, 69) } else { Color32::from_rgb(239, 211, 220) }))
                            .corner_radius(CornerRadius::same(8));
                        if ui.add(remove).clicked() { remove_id = Some(rule.id.clone()); }
                    });
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Cooldown").size(9.0).color(muted));
                    let mut cooldown = rule.cooldown_seconds as u32;
                    if ui.add(egui::DragValue::new(&mut cooldown).range(0..=86_400).suffix(" сек")).changed() {
                        rule.cooldown_seconds = cooldown as u64;
                        changed = true;
                    }
                });
            });
        }
        if self.automation_store.rules.is_empty() {
            glass_panel(ui, accent, 20, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new("⚡").size(28.0).color(accent));
                    ui.label(egui::RichText::new("Правил пока нет").size(14.0).strong().color(primary));
                    ui.label(egui::RichText::new("Добавь сценарий быстрыми кнопками выше.").size(10.0).color(muted));
                });
            });
        }
        if let Some(id) = remove_id {
            self.automation_store.rules.retain(|rule| rule.id != id);
            self.automation_last_runs.remove(&id);
            changed = true;
        }
        if changed { self.save_automation_rules(); }

        ui.add_space(14.0);
        glass_panel(ui, accent, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("ЖУРНАЛ СОБЫТИЙ").size(9.0).strong().color(accent));
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Очистить").clicked() { self.automation_journal.clear(); }
                    ui.label(egui::RichText::new(format!("{}/{}", self.automation_journal.len(), automation::MAX_JOURNAL_ENTRIES)).size(9.0).color(muted));
                });
            });
            ui.add_space(8.0);
            if self.automation_journal.is_empty() {
                ui.label(egui::RichText::new("Пока события не обрабатывались.").size(10.0).color(muted));
            } else {
                for entry in self.automation_journal.newest_first().take(20) {
                    ui.label(egui::RichText::new(format!("{} · {} · {} → {} · {}", entry.executed_at, entry.rule_name, entry.trigger_label, entry.action_label, entry.result_label))
                        .size(9.0).color(primary));
                    ui.add_space(3.0);
                }
            }
            ui.label(egui::RichText::new("Журнал хранится в памяти до закрытия приложения; максимум 100 записей.").size(9.0).color(muted));
        });
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Защита: повторные события, самозапуск, cooldown и превышение лимитов фиксируются как пропуски.").size(9.0).color(muted));
        ui.label(egui::RichText::new(&self.automation_status).size(10.0).color(Color32::from_rgb(64, 174, 133)));
    }

    fn show_feedback(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let dark = ui.visuals().dark_mode;
        let primary = if dark { Color32::from_rgb(245, 243, 255) } else { Color32::from_rgb(37, 32, 51) };
        let muted = if dark { Color32::from_rgb(154, 149, 174) } else { Color32::from_rgb(119, 113, 134) };
        page_header(ui, "COMMUNITY  /  CONTACT", "Обратная связь", "Нашёл ошибку или есть идея? Давай сделаем приложение лучше.", accent);
        glass_panel(ui, accent, 22, |ui| {
            ui.vertical_centered(|ui| {
                egui::Frame::default()
                    .fill(if dark { Color32::from_rgb(39, 31, 57) } else { Color32::from_rgb(243, 238, 251) })
                    .corner_radius(CornerRadius::same(22))
                    .inner_margin(egui::Margin::same(22))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("✉").size(34.0).color(accent));
                    });
                ui.add_space(10.0);
                ui.label(egui::RichText::new("Есть что рассказать?").size(20.0).strong().color(primary));
                ui.label(egui::RichText::new("Свяжись с разработчиком напрямую в Telegram.").size(11.0).color(muted));
                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    let contact = egui::Frame::default()
                        .fill(if dark { Color32::from_rgb(43, 38, 61) } else { Color32::from_rgb(245, 241, 251) })
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(12, 8));
                    contact.show(ui, |ui| {
                        ui.label(egui::RichText::new("@Dem1seRem1se").size(16.0).strong().color(accent));
                    });
                    let copy = egui::Button::new(egui::RichText::new("Копировать").strong().color(Color32::WHITE))
                        .fill(accent).stroke(Stroke::NONE).corner_radius(CornerRadius::same(10));
                    if ui.add(copy).clicked() {
                        ui.ctx().copy_text("@Dem1seRem1se".to_owned());
                    }
                });
                ui.add_space(8.0);
                ui.hyperlink_to("Открыть Telegram  ↗", "https://t.me/Dem1seRem1se");
            });
        });
    }

    fn show_sidebar(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let dark = ui.visuals().dark_mode;
        let primary = if dark { Color32::from_rgb(244, 241, 255) } else { Color32::from_rgb(37, 32, 51) };
        let muted = if dark { Color32::from_rgb(153, 149, 173) } else { Color32::from_rgb(119, 113, 134) };
        let brand_surface = if dark { Color32::from_rgb(33, 31, 48) } else { Color32::from_rgb(255, 255, 255) };
        let brand_border = if dark { Color32::from_rgb(67, 57, 91) } else { Color32::from_rgb(227, 223, 236) };
        let pages = [
            ("⌂", "Главная"), ("☷", "Уведомления"), ("☑", "Задачи"), ("▤", "Заметки"), ("◷", "Фокус"),
            ("♫", "Музыка"), ("▦", "Календарь"), ("⌘", "Система"), ("⚡", "Автоматизация"), ("✉", "Обратная связь"), ("island", "Конструктор острова"), ("⚙", "Настройки"),
        ];
        ui.vertical(|ui| {
            ui.add_space(8.0);
            egui::Frame::default()
                .fill(brand_surface)
                .stroke(Stroke::new(1.0, brand_border))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(egui::Margin::same(13))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (mark, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                        ui.painter().circle_filled(mark.center(), 16.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if dark { 42 } else { 28 }));
                        ui.painter().circle_stroke(mark.center(), 16.0, Stroke::new(1.0, accent));
                        ui.painter().text(mark.center(), Align2::CENTER_CENTER, "◈", FontId::proportional(22.0), accent);
                        ui.add_space(5.0);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("Dynamic Island").size(14.0).strong().color(primary));
                            ui.label(egui::RichText::new("OVERLORD  /  WORKSPACE").size(8.5).strong().color(muted));
                        });
                    });
                });
            ui.add_space(22.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("РАБОЧЕЕ ПРОСТРАНСТВО").size(9.0).strong().color(muted));
                ui.add_space(4.0);
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.0, accent);
            });
            ui.add_space(10.0);
            egui::ScrollArea::vertical()
                .id_salt("sidebar-navigation")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (index, (symbol, page)) in pages.into_iter().enumerate() {
                        let section = match index {
                            0 => Some("OVERVIEW"),
                            1 => None,
                            7 => Some("SYSTEM"),
                            9 => Some("SUPPORT"),
                            10 => Some("PERSONALIZATION"),
                            _ => None,
                        };
                        if let Some(label) = section {
                            if index > 0 { ui.add_space(12.0); }
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(label).size(8.0).strong().color(muted));
                                ui.add_space(4.0);
                                let (rule, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(12.0), 1.0), Sense::hover());
                                ui.painter().line_segment([rule.left_center(), rule.right_center()], Stroke::new(1.0, brand_border));
                            });
                            ui.add_space(5.0);
                        }
                        let selected = self.active_page == page;
                        if nav_item(ui, symbol, page, selected, accent) {
                            self.active_page = page.to_owned();
                        }
                    }
                });
            ui.with_layout(Layout::bottom_up(egui::Align::Min), |ui| {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(format!("●  {}", APP_VERSION)).size(9.0).strong().color(muted));
                ui.label(egui::RichText::new("PROJECT OVERLORD").size(8.0).strong().color(accent));
            });
        });
    }

    fn show_home(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let dark = ui.visuals().dark_mode;
        let primary = if dark { Color32::from_rgb(245, 243, 255) } else { Color32::from_rgb(37, 32, 51) };
        let muted = if dark { Color32::from_rgb(154, 149, 174) } else { Color32::from_rgb(119, 113, 134) };
        let surface = if dark { Color32::from_rgb(32, 30, 46) } else { Color32::WHITE };
        let surface_subtle = if dark { Color32::from_rgb(38, 35, 54) } else { Color32::from_rgb(245, 242, 250) };
        let border = if dark { Color32::from_rgb(57, 53, 78) } else { Color32::from_rgb(227, 223, 236) };
        let accent_wash = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if dark { 42 } else { 30 });
        let now = Local::now();

        let completed_tasks = self.data.tasks.iter().filter(|task| task.completed).count();
        let active_tasks = self.data.tasks.len().saturating_sub(completed_tasks);
        let notes_count = if self.data.notes.trim().is_empty() { 0usize } else { 1usize };
        let focus_time = format_duration(self.focus_remaining_secs.ceil().max(0.0) as u64);
        let media = self.media_snapshot.lock().map(|value| value.clone()).unwrap_or_default();
        let monitor = self.system_snapshot.lock().map(|value| value.clone()).unwrap_or_default();
        let cpu = monitor.cpu_usage_percent;
        let memory = if monitor.total_memory_bytes > 0 {
            Some((monitor.used_memory_bytes as f64 / monitor.total_memory_bytes as f64 * 100.0).clamp(0.0, 100.0) as f32)
        } else { None };
        let gpu = monitor.gpu_usage_percent;
        let upcoming_tasks: Vec<String> = self.data.tasks.iter()
            .filter(|task| !task.completed)
            .take(3)
            .map(|task| task.title.clone())
            .collect();

        // Header
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("WORKSPACE  /  OVERVIEW").size(9.0).strong().color(accent));
                ui.add_space(3.0);
                ui.label(egui::RichText::new("Панель управления").size(27.0).strong().color(primary));
                ui.label(egui::RichText::new("Добро пожаловать. Всё под контролем.").size(12.0).color(muted));
            });
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                egui::Frame::default().fill(surface).stroke(Stroke::new(1.0, border))
                    .corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::symmetric(13, 9))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                            ui.painter().circle_filled(dot.center(), 4.0, Color32::from_rgb(85, 214, 164));
                            ui.label(egui::RichText::new("Система активна").size(10.0).strong().color(primary));
                        });
                    });
            });
        });
        ui.add_space(18.0);

        // Hero panel — based on the approved OVERLORD dashboard concept.
        let hero_width = ui.available_width();
        let hero_fill = if dark { Color32::from_rgb(29, 27, 43) } else { Color32::from_rgb(240, 234, 251) };
        let hero = egui::Frame::default()
            .fill(hero_fill)
            .stroke(Stroke::new(1.0, border))
            .corner_radius(CornerRadius::same(20))
            .inner_margin(egui::Margin::same(22))
            .show(ui, |ui| {
                ui.set_min_width((hero_width - 44.0).max(300.0));
                ui.set_min_height(166.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        egui::Frame::default().fill(accent_wash).corner_radius(CornerRadius::same(7))
                            .inner_margin(egui::Margin::symmetric(9, 5)).show(ui, |ui| {
                                ui.label(egui::RichText::new("SYSTEM OVERVIEW").size(9.0).strong().color(accent));
                            });
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new("Твой центр управления").size(27.0).strong().color(primary));
                        ui.label(egui::RichText::new("Быстрый доступ к задачам, медиа и состоянию системы.")
                            .size(12.0).color(muted));
                        ui.add_space(16.0);
                        if ui.add_sized([164.0, 40.0], egui::Button::new(
                            egui::RichText::new("Открыть остров  ↗").strong().size(11.0).color(Color32::WHITE))
                            .fill(accent).stroke(Stroke::new(1.0, Color32::from_white_alpha(65)))
                            .corner_radius(CornerRadius::same(11))).clicked() {
                            self.island_open.store(true, Ordering::SeqCst);
                            #[cfg(windows)]
                            { self.native_mode = native_window::NativeIslandMode::Full; }
                            self.hide_root_after_island_open = true;
                            ctx.request_repaint();
                        }
                    });
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::Frame::default()
                            .fill(if dark { Color32::from_rgb(23, 21, 36) } else { Color32::from_rgb(249, 246, 255) })
                            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 90)))
                            .corner_radius(CornerRadius::same(16))
                            .inner_margin(egui::Margin::symmetric(18, 14))
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(now.format("%H:%M").to_string()).size(30.0).strong().color(accent));
                                    ui.label(egui::RichText::new(short_date_ru(now.date_naive())).size(9.0).strong().color(muted));
                                });
                            });
                    });
                });
            });
        let hero_rect = hero.response.rect;
        ui.painter().line_segment(
            [Pos2::new(hero_rect.left() + 22.0, hero_rect.top() + 1.0), Pos2::new(hero_rect.left() + 154.0, hero_rect.top() + 1.0)],
            Stroke::new(2.0, accent),
        );

        // Four live summary cards.
        ui.add_space(18.0);
        let media_title = if media.has_session {
            if media.title.trim().is_empty() { "Активный плеер".to_owned() } else { media.title.clone() }
        } else { "Нет активного трека".to_owned() };
        let media_state = if !media.has_session { "Ожидание".to_owned() } else if media.is_playing { "Воспроизведение".to_owned() } else { "Пауза".to_owned() };
        let metrics = [
            ("АКТИВНЫЕ ЗАДАЧИ", format!("{active_tasks:02}"), format!("{completed_tasks} выполнено"), "☑"),
            ("ЗАМЕТКИ", format!("{notes_count:02}"), if notes_count == 0 { "Личная библиотека · пуста".to_owned() } else { "Личная библиотека".to_owned() }, "▧"),
            ("ФОКУС-СЕССИЯ", focus_time, if self.focus_running { "Сессия выполняется".to_owned() } else { "Готов к запуску".to_owned() }, "◷"),
            ("МЕДИА", media_state, media_title, "♫"),
        ];
        // Adapt the metric grid to the actual content width instead of forcing four
        // narrow cards into every window size.
        let metric_columns = responsive_column_count(ui, 4, 280.0);
        ui.columns(metric_columns, |columns| {
            for (index, (label, value, detail, glyph)) in metrics.iter().enumerate() {
                let column_index = index % metric_columns;
                if index >= metric_columns {
                    columns[column_index].add_space(12.0);
                }
                glass_panel(&mut columns[column_index], accent, 14, |ui| {
                    ui.set_min_height(116.0);
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(egui::RichText::new(*label).size(8.5).strong().color(muted)).truncate());
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(27.0), Sense::hover());
                            ui.painter().rect_filled(icon_rect, 8.0, accent_wash);
                            ui.painter().text(icon_rect.center(), Align2::CENTER_CENTER, *glyph, FontId::proportional(14.0), accent);
                        });
                    });
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(value).size(24.0).strong().color(primary));
                    ui.add_space(2.0);
                    ui.add(egui::Label::new(egui::RichText::new(detail).size(9.0).color(muted)).truncate());
                });
            }
        });

        // Upcoming tasks and live device metrics.
        ui.add_space(18.0);
        // Stack the two information panels when the content area gets narrow.
        let summary_columns = responsive_column_count(ui, 2, 380.0);
        ui.columns(summary_columns, |columns| {
            glass_panel(&mut columns[0], accent, 16, |ui| {
                ui.label(egui::RichText::new("Ближайшие задачи").size(16.0).strong().color(primary));
                ui.label(egui::RichText::new("Твой текущий список дел").size(10.0).color(muted));
                ui.add_space(10.0);
                if upcoming_tasks.is_empty() {
                    ui.label(egui::RichText::new("Пока нет активных задач.").size(11.0).color(muted));
                } else {
                    for (index, task) in upcoming_tasks.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let (ring, _) = ui.allocate_exact_size(Vec2::splat(17.0), Sense::hover());
                            ui.painter().circle_stroke(ring.center(), 6.0, Stroke::new(1.5, accent));
                            ui.add_space(3.0);
                            ui.label(egui::RichText::new(task).size(11.0).color(primary));
                        });
                        if index + 1 < upcoming_tasks.len() {
                            ui.add_space(7.0);
                            ui.separator();
                            ui.add_space(7.0);
                        }
                    }
                }
            });
            let system_column = if summary_columns == 1 { 0 } else { 1 };
            if summary_columns == 1 {
                columns[0].add_space(12.0);
            }
            glass_panel(&mut columns[system_column], accent, 16, |ui| {
                ui.label(egui::RichText::new("Состояние системы").size(16.0).strong().color(primary));
                ui.label(egui::RichText::new("Мониторинг ресурсов").size(10.0).color(muted));
                ui.add_space(12.0);
                let resource_rows = [
                    ("Процессор", cpu),
                    ("Память", memory),
                    ("Графика", gpu),
                ];
                for (index, (name, value)) in resource_rows.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(*name).size(10.0).color(muted));
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(value.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".to_owned()))
                                .size(10.0).strong().color(primary));
                        });
                    });
                    ui.add_space(5.0);
                    ui.add(egui::ProgressBar::new(value.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0)
                        .desired_width(ui.available_width()).fill(accent).text(""));
                    if index + 1 < resource_rows.len() {
                        ui.add_space(10.0);
                    }
                }
            });
        });

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("OVERLORD DESIGN SYSTEM").size(8.5).strong().color(accent));
            ui.add_space(8.0);
            ui.label(egui::RichText::new(format!("DYNAMIC ISLAND RU  ·  {}", APP_VERSION)).size(8.5).color(muted));
        });
    }

    #[cfg(windows)]
    fn poll_notification_access(&mut self, ctx: &egui::Context) {
        use windows::Foundation::AsyncStatus;
        let completion = match self.notification_access_operation.as_ref() {
            Some(operation) => match operation.Status() {
                Ok(AsyncStatus::Completed) => Some(operation.GetResults().map(Some)),
                Ok(AsyncStatus::Error) => Some(Err(windows::core::Error::from_hresult(
                    operation.ErrorCode().unwrap_or(windows::Win32::Foundation::E_FAIL),
                ))),
                Ok(AsyncStatus::Canceled) => Some(Ok(None)),
                Ok(AsyncStatus::Started) => None,
                Ok(_) => Some(Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL))),
                Err(error) => Some(Err(error)),
            },
            None => None,
        };
        if let Some(result) = completion {
            self.notification_access_operation = None;
            use windows::UI::Notifications::Management::UserNotificationListenerAccessStatus;
            self.notification_access_status = match result {
                Ok(Some(UserNotificationListenerAccessStatus::Allowed)) => "Доступ разрешён. История уведомлений Windows подключена.".to_owned(),
                Ok(Some(UserNotificationListenerAccessStatus::Denied)) => "Доступ запрещён. Его можно изменить в параметрах конфиденциальности Windows.".to_owned(),
                Ok(Some(UserNotificationListenerAccessStatus::Unspecified)) => "Окно разрешения закрыто без выбора. Запрос можно повторить.".to_owned(),
                Ok(Some(_)) => "Получен неизвестный статус разрешения Windows".to_owned(),
                Ok(None) => "Запрос разрешения отменён.".to_owned(),
                Err(error) => format!("Ошибка запроса разрешения Windows: {error}"),
            };
        } else if self.notification_access_operation.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    #[cfg(windows)]
    fn poll_windows_notifications(&mut self, ctx: &egui::Context) {
        use windows::Foundation::AsyncStatus;
        use windows::UI::Notifications::{
            NotificationKinds,
        };
        use windows::UI::Notifications::Management::{
            UserNotificationListener, UserNotificationListenerAccessStatus,
        };

        // Enforce the seven-day local retention policy during normal polling.
        // This only prunes the app's local history; it never removes Windows originals.
        let previous_count = self.data.notification_center.notifications.len();
        self.data.notification_center.prune_expired(Local::now().timestamp());
        if self.data.notification_center.notifications.len() != previous_count {
            let center = &self.data.notification_center;
            self.notification_toast_queue.retain(|queued| {
                center.notifications.iter().any(|stored| stored.id == queued.id)
            });
            let active_expired = self.notification_active_toast.as_ref().is_some_and(|active| {
                !center.notifications.iter().any(|stored| stored.id == active.id)
            });
            if active_expired {
                self.notification_active_toast = None;
                self.notification_toast_started_at = None;
                self.notification_toast_until = None;
            }
            // Pruning changes persisted history too; retain dirty state on write failure
            // so the independent persistence retry can finish the cleanup.
            self.notification_persistence.mark_dirty();
            self.data_status = match save_app_data(&self.data) {
                Ok(()) => {
                    self.notification_persistence.mark_saved();
                    "Срок хранения старых уведомлений истёк; история обновлена".to_owned()
                }
                Err(error) => format!("Не удалось сохранить очистку старых уведомлений; повторим попытку: {error}"),
            };
        }

        // Complete the previous WinRT request without blocking the UI thread.
        let completed = self.notification_poll_operation.as_ref().and_then(|operation| {
            match operation.Status() {
                Ok(AsyncStatus::Completed) => Some(operation.GetResults()),
                Ok(AsyncStatus::Error) => Some(Err(windows::core::Error::from_hresult(
                    operation.ErrorCode().unwrap_or(windows::Win32::Foundation::E_FAIL),
                ))),
                Ok(AsyncStatus::Canceled) => None,
                Ok(AsyncStatus::Started) => None,
                Ok(_) => Some(Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL))),
                Err(error) => Some(Err(error)),
            }
        });

        if let Some(result) = completed {
            self.notification_poll_operation = None;
            match result {
                Ok(items) => {
                    let count = items.Size().unwrap_or(0);
                    for index in 0..count {
                        let Ok(notification) = items.GetAt(index) else { continue; };
                        if let Some(item) = Self::notification_item_from_windows(&notification) {
                            let windows_id = item.windows_id;
                            let now = Local::now().timestamp();
                            if self.data.notification_center.ingest(item.clone(), now) {
                                if self.notification_initial_snapshot_loaded {
                                    self.publish_automation_event(automation::AppEventKind::NotificationReceived, ctx);
                                }
                                // Keep the save pending until a local write succeeds. A transient
                                // disk error must not turn the next poll into a silent duplicate.
                                self.notification_persistence.record_ingested(
                                    if self.notification_initial_snapshot_loaded { windows_id } else { None },
                                );
                                // The first listener snapshot is existing Windows history, not new activity.
                                if notifications::enqueue_toast(
                                    &mut self.notification_toast_queue,
                                    item.clone(),
                                    self.notification_initial_snapshot_loaded,
                                    &self.data.notification_center,
                                ) {
                                    // A fresh notification must be surfaced even when the
                                    // island was hidden; keep the app and island mutually exclusive.
                                    // The native window remains responsible for fullscreen suppression.
                                    self.island_open.store(true, Ordering::SeqCst);
                                    self.hide_root_after_island_open = true;
                                    ctx.request_repaint();
                                }
                            }
                        }
                    }
                    self.notification_initial_snapshot_loaded = true;
                }
                Err(error) => {
                    self.notification_access_status =
                        format!("Не удалось прочитать уведомления Windows: {error}");
                }
            }
        }
        
        // Retry persistence independently of the WinRT listener. A failed disk write
        // must be retried even if notification access is later unavailable.
        let persistence_retry_due = self.notification_last_persistence_retry
            .map(|last| last.elapsed() >= Duration::from_secs(3))
            .unwrap_or(true);
        if persistence_retry_due
            && (self.notification_persistence.needs_save()
                || !self.notification_persistence.pending_windows_removals().is_empty())
        {
            self.notification_last_persistence_retry = Some(Instant::now());
            if self.notification_persistence.needs_save() {
                match save_app_data(&self.data) {
                    Ok(()) => {
                        self.notification_persistence.mark_saved();
                        self.data_status = "Получены и сохранены уведомления Windows".to_owned();
                    }
                    Err(error) => {
                        self.data_status = format!("Не удалось сохранить уведомления; повторим попытку: {error}");
                    }
                }
            }

            if !self.notification_persistence.needs_save() {
                if self.data.notification_center.auto_remove_windows {
                    let pending_ids = self.notification_persistence.pending_windows_removals().to_vec();
                    if !pending_ids.is_empty() {
                        match UserNotificationListener::Current() {
                            Ok(listener) => {
                                for id in pending_ids {
                                    let local_copy_exists = self.data.notification_center.notifications
                                        .iter().any(|item| item.windows_id == Some(id));
                                    if !local_copy_exists {
                                        self.notification_persistence.mark_windows_removed(id);
                                        continue;
                                    }
                                    match listener.RemoveNotification(id) {
                                        Ok(()) => self.notification_persistence.mark_windows_removed(id),
                                        Err(error) => {
                                            self.data_status = format!("История сохранена; Windows не удалось удалить уведомление {id}: {error}");
                                        }
                                    }
                                }
                            }
                            Err(error) => {
                                self.data_status = format!("История сохранена; не удалось подключиться для очистки Windows: {error}");
                            }
                        }
                    }
                } else {
                    self.notification_persistence.clear_pending_windows_removals();
                }
            }
        }

        // Poll at a low frequency. WinRT returns an async operation, so the UI remains responsive.
        if self.notification_poll_operation.is_none()
            && self.notification_last_poll.elapsed() >= Duration::from_secs(3)
        {
            self.notification_last_poll = Instant::now();
            match UserNotificationListener::Current().and_then(|listener| {
                let status = listener.GetAccessStatus()?;
                if status != UserNotificationListenerAccessStatus::Allowed {
                    return Ok(None);
                }
                listener.GetNotificationsAsync(NotificationKinds::Toast).map(Some)
            }) {
                Ok(Some(operation)) => {
                    self.notification_poll_operation = Some(operation);
                    ctx.request_repaint_after(Duration::from_millis(150));
                }
                Ok(None) => {}
                Err(error) => {
                    self.notification_access_status =
                        format!("Слушатель уведомлений Windows недоступен: {error}");
                }
            }
        }

        if self.notification_poll_operation.is_some() {
            ctx.request_repaint_after(Duration::from_millis(150));
        } else {
            ctx.request_repaint_after(Duration::from_secs(3));
        }
    }

    #[cfg(windows)]
    fn advance_notification_toast(&mut self, ctx: &egui::Context) {
        // Queue entries are snapshots: re-check them against the live history so
        // a read/dismiss/delete action can never surface an obsolete card later.
        if notifications::reconcile_toast_queue(
            &mut self.notification_toast_queue,
            &mut self.notification_active_toast,
            &self.data.notification_center,
        ) {
            self.notification_toast_started_at = None;
            self.notification_toast_until = None;
        }
        if self.data.notification_center.do_not_disturb {
            self.notification_toast_queue.clear();
            self.notification_active_toast = None;
            self.notification_toast_started_at = None;
            self.notification_toast_until = None;
            return;
        }
        if !self.island_open.load(Ordering::SeqCst) {
            if let Some(active) = self.notification_active_toast.take() {
                self.notification_toast_queue.push_front(active);
            }
            self.notification_toast_started_at = None;
            self.notification_toast_until = None;
            return;
        }

        if self.notification_toast_until.is_some_and(|until| Instant::now() >= until + Duration::from_millis(240)) {
            self.notification_active_toast = None;
            self.notification_toast_started_at = None;
            self.notification_toast_until = None;
        }
        if self.notification_active_toast.is_none() {
            if let Some(next) = self.notification_toast_queue.pop_front() {
                let duration = self.data.notification_center.toast_duration_secs.clamp(3, 10);
                self.notification_active_toast = Some(next);
                self.notification_toast_started_at = Some(Instant::now());
                self.notification_toast_until = Some(Instant::now() + Duration::from_secs(duration as u64));
            }
        }
        if let (Some(started), Some(until)) = (self.notification_toast_started_at, self.notification_toast_until) {
            let now = Instant::now();
            let elapsed = now.saturating_duration_since(started);
            let remaining = until.saturating_duration_since(now);
            if elapsed < Duration::from_millis(220) || remaining < Duration::from_millis(240) {
                // Keep the entrance and dismissal transitions smooth without
                // forcing a high-frequency repaint for the entire display time.
                ctx.request_repaint_after(Duration::from_millis(16));
            } else {
                ctx.request_repaint_after((remaining - Duration::from_millis(240)).min(Duration::from_secs(1)));
            }
        }
    }

    #[cfg(windows)]
    fn notification_item_from_windows(
        notification: &windows::UI::Notifications::UserNotification,
    ) -> Option<notifications::NotificationItem> {
        use windows::UI::Notifications::KnownNotificationBindings;

        let notification_id = notification.Id().ok()?;
        let received_at = notification.CreationTime()
            .map(|value| {
                // WinRT DateTime is measured in 100-nanosecond intervals since 1601-01-01 UTC.
                (value.universal_time - 116_444_736_000_000_000_i64) / 10_000_000
            })
            .unwrap_or_else(|_| Local::now().timestamp());

        let app_name = notification.AppInfo()
            .and_then(|app| app.DisplayInfo())
            .and_then(|display| display.DisplayName())
            .map(|name| name.to_string_lossy())
            .unwrap_or_else(|_| "Приложение Windows".to_owned());

        let mut text_elements = Vec::new();
        if let (Ok(content), Ok(template)) = (
            notification.Notification(),
            KnownNotificationBindings::ToastGeneric(),
        ) {
            if let Ok(visual) = content.Visual() {
                if let Ok(binding) = visual.GetBinding(&template) {
                    if let Ok(elements) = binding.GetTextElements() {
                        for index in 0..elements.Size().unwrap_or(0) {
                            if let Ok(element) = elements.GetAt(index) {
                                if let Ok(text) = element.Text() {
                                    let value = text.to_string_lossy();
                                    if !value.trim().is_empty() {
                                        text_elements.push(value);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        let title = text_elements.first().cloned().unwrap_or_default();
        let body = text_elements.iter().skip(1).cloned().collect::<Vec<_>>().join("\n");
        if title.trim().is_empty() && body.trim().is_empty() {
            return None;
        }

        Some(notifications::NotificationItem {
            id: format!("windows:{notification_id}:{received_at}"),
            windows_id: Some(notification_id),
            app_name,
            title,
            body,
            received_at,
            is_read: false,
            is_dismissed: false,
        })
    }

    fn show_notifications(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let dark = ui.visuals().dark_mode;
        let primary = if dark { Color32::from_rgb(245, 243, 255) } else { Color32::from_rgb(37, 32, 51) };
        let muted = if dark { Color32::from_rgb(154, 149, 174) } else { Color32::from_rgb(119, 113, 134) };
        page_header(ui, "NOTIFICATION CENTER  /  INBOX", "Уведомления", "История событий и управление тем, что отвлекает.", accent);
        let summary_columns = responsive_column_count(ui, 2, 340.0);
        ui.columns(summary_columns, |columns| {
            glass_panel(&mut columns[0], accent, 12, |ui| {
                ui.set_min_height(68.0);
                ui.label(egui::RichText::new("ВСЕГО").size(8.0).strong().color(muted));
                ui.add_space(3.0);
                ui.label(egui::RichText::new(format!("{:02}", self.data.notification_center.notifications.len())).size(23.0).strong().color(primary));
            });
            if summary_columns == 1 { columns[0].add_space(10.0); }
            let second_column = if summary_columns == 1 { 0 } else { 1 };
            glass_panel(&mut columns[second_column], accent, 12, |ui| {
                ui.set_min_height(68.0);
                ui.label(egui::RichText::new("НЕ ПРОЧИТАНО").size(8.0).strong().color(muted));
                ui.add_space(3.0);
                ui.label(egui::RichText::new(format!("{:02}", self.data.notification_center.unread_count)).size(23.0).strong().color(accent));
            });
        });
        ui.add_space(10.0);

        #[cfg(windows)]
        let mut request_windows_access = false;
        let mut do_not_disturb = self.data.notification_center.do_not_disturb;
        let mut auto_remove_windows = self.data.notification_center.auto_remove_windows;
        let mut toast_duration_secs = self.data.notification_center.toast_duration_secs.clamp(3, 10);
        let mut mark_all_read = false;
        let mut clear_dismissed = false;
        let mut dismiss_read = false;
        let mut clear_read = false;
        glass_panel(ui, accent, 16, |ui| {
            #[cfg(windows)]
            {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("СИСТЕМНЫЕ УВЕДОМЛЕНИЯ WINDOWS").size(10.0).strong().color(accent));
                        ui.label(egui::RichText::new(&self.notification_access_status).size(11.0).color(muted));
                    });
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        let access = egui::Button::new(egui::RichText::new("Запросить доступ").strong().color(primary))
                            .fill(if dark { Color32::from_rgb(43, 39, 60) } else { Color32::from_rgb(245, 242, 250) })
                            .stroke(Stroke::new(1.0, if dark { Color32::from_rgb(68, 61, 88) } else { Color32::from_rgb(226, 221, 237) }))
                            .corner_radius(CornerRadius::same(9));
                        if ui.add(access).clicked() { request_windows_access = true; }
                    });
                });
                ui.add_space(5.0);
            ui.separator();
            }
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("НЕ БЕСПОКОИТЬ").size(10.0).strong().color(accent));
                    ui.label(egui::RichText::new("Скрывает всплывающие уведомления Dynamic Island RU, но сохраняет их в истории.")
                        .size(11.0).color(muted));
                });
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    overlord_switch(ui, &mut do_not_disturb, accent);
                    ui.label(egui::RichText::new(if do_not_disturb { "Включено" } else { "Выключено" }).size(10.0).color(muted));
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("АВТООЧИСТКА WINDOWS").size(10.0).strong().color(accent));
                    ui.label(egui::RichText::new("Удалять запись из центра уведомлений Windows после сохранения копии. Баннер Windows эта настройка не блокирует.")
                        .size(11.0).color(muted));
                });
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    overlord_switch(ui, &mut auto_remove_windows, accent);
                    ui.label(egui::RichText::new(if auto_remove_windows { "Включена" } else { "Выключена" }).size(10.0).color(muted));
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("ВРЕМЯ ПОКАЗА КАРТОЧКИ").size(10.0).strong().color(accent));
                ui.label(egui::RichText::new("Сколько секунд уведомление остаётся под островом.").size(11.0).color(muted));
                ui.add_sized([ui.available_width(), 30.0], egui::Slider::new(&mut toast_duration_secs, 3..=10).suffix(" сек."));
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(format!("Непрочитано: {}", self.data.notification_center.unread_count));
                let mark_read = egui::Button::new(egui::RichText::new("Прочитать все").strong().color(Color32::WHITE))
                    .fill(accent).stroke(Stroke::NONE).corner_radius(CornerRadius::same(9));
                if ui.add(mark_read).clicked() { mark_all_read = true; }
            });
            ui.horizontal_wrapped(|ui| {
                let secondary_fill = if dark { Color32::from_rgb(43, 39, 60) } else { Color32::from_rgb(245, 242, 250) };
                let secondary_stroke = if dark { Color32::from_rgb(68, 61, 88) } else { Color32::from_rgb(226, 221, 237) };
                let hide = egui::Button::new(egui::RichText::new("Скрыть прочитанные").color(primary))
                    .fill(secondary_fill).stroke(Stroke::new(1.0, secondary_stroke)).corner_radius(CornerRadius::same(9));
                if ui.add(hide).clicked() { dismiss_read = true; }
                let delete = egui::Button::new(egui::RichText::new("Удалить прочитанные").color(if dark { Color32::from_rgb(224, 153, 165) } else { Color32::from_rgb(177, 69, 91) }))
                    .fill(if dark { Color32::from_rgb(57, 35, 48) } else { Color32::from_rgb(252, 240, 244) })
                    .stroke(Stroke::new(1.0, if dark { Color32::from_rgb(91, 52, 69) } else { Color32::from_rgb(239, 211, 220) }))
                    .corner_radius(CornerRadius::same(9));
                if ui.add(delete).clicked() { clear_read = true; }
                let clear = egui::Button::new(egui::RichText::new("Очистить скрытые").color(primary))
                    .fill(secondary_fill).stroke(Stroke::new(1.0, secondary_stroke)).corner_radius(CornerRadius::same(9));
                if ui.add(clear).clicked() { clear_dismissed = true; }
            });
        });


        let mut muted_apps = self.data.notification_center.muted_apps.clone();
        let mut app_preferences_changed = false;
        let mut app_names: Vec<String> = self.data.notification_center.notifications.iter()
            .map(|item| item.app_name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .collect();
        app_names.sort_by_key(|name| name.to_lowercase());
        app_names.dedup_by(|left, right| left.to_lowercase() == right.to_lowercase());
        glass_panel(ui, accent, 14, |ui| {
            ui.label(egui::RichText::new("ВСПЛЫВАЮЩИЕ КАРТОЧКИ ПО ПРИЛОЖЕНИЯМ").size(10.0).strong().color(accent));
            ui.label(egui::RichText::new("Отключённые приложения останутся в истории, но не будут показывать карточки под островом.")
                .size(11.0).color(muted));
            ui.add_space(6.0);
            if app_names.is_empty() {
                ui.label(egui::RichText::new("Список появится после получения первых уведомлений.")
                    .size(11.0).color(muted));
            } else {
                egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                    for app_name in &app_names {
                        let mut show_toasts = !muted_apps.iter()
                            .any(|muted| muted.to_lowercase() == app_name.to_lowercase());
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(app_name).size(11.0).color(primary));
                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                if overlord_switch(ui, &mut show_toasts, accent) {
                                    if show_toasts {
                                        muted_apps.retain(|muted| muted.to_lowercase() != app_name.to_lowercase());
                                    } else if !muted_apps.iter().any(|muted| muted.to_lowercase() == app_name.to_lowercase()) {
                                        muted_apps.push(app_name.clone());
                                    }
                                    app_preferences_changed = true;
                                }
                            });
                        });
                    }
                });
            }
        });

        #[cfg(windows)]
        if request_windows_access {
            use windows::UI::Notifications::Management::UserNotificationListener;
            match UserNotificationListener::Current().and_then(|listener| listener.RequestAccessAsync()) {
                Ok(operation) => {
                    self.notification_access_operation = Some(operation);
                    self.notification_access_status = "Ожидаю ответ Windows…".to_owned();
                }
                Err(error) => self.notification_access_status = format!("Не удалось запросить разрешение: {error}"),
            }
        }

        let mut changed = app_preferences_changed;
        if muted_apps != self.data.notification_center.muted_apps {
            self.data.notification_center.muted_apps = muted_apps;
            changed = true;
        }
        if app_preferences_changed {
            let center = &self.data.notification_center;
            self.notification_toast_queue.retain(|item| center.should_surface(item));
            let dismiss_active = self.notification_active_toast.as_ref()
                .is_some_and(|item| !center.should_surface(item));
            if dismiss_active {
                self.notification_active_toast = None;
                self.notification_toast_started_at = None;
                self.notification_toast_until = None;
            }
        }
        if do_not_disturb != self.data.notification_center.do_not_disturb {
            self.data.notification_center.do_not_disturb = do_not_disturb;
            changed = true;
        }
        if auto_remove_windows != self.data.notification_center.auto_remove_windows {
            self.data.notification_center.auto_remove_windows = auto_remove_windows;
            changed = true;
        }
        if toast_duration_secs != self.data.notification_center.toast_duration_secs {
            self.data.notification_center.toast_duration_secs = toast_duration_secs;
            changed = true;
        }
        if mark_all_read {
            self.data.notification_center.mark_all_read();
            changed = true;
        }
        if clear_dismissed {
            let previous = self.data.notification_center.notifications.len();
            self.data.notification_center.clear_dismissed();
            changed |= previous != self.data.notification_center.notifications.len();
        }
        if dismiss_read {
            let hidden = self.data.notification_center.dismiss_read();
            changed |= hidden > 0;
        }
        if clear_read {
            let removed = self.data.notification_center.clear_read();
            changed |= removed > 0;
        }

        // Keep transient toast surfaces consistent with every history/policy action.
        // This covers mark-all-read, hide/delete operations, DND and per-app muting.
        if changed {
            let center = &self.data.notification_center;
            self.notification_toast_queue.retain(|queued| center.should_surface(queued));
            let dismiss_active = self.notification_active_toast.as_ref()
                .is_some_and(|active| !center.should_surface(active));
            if dismiss_active {
                self.notification_active_toast = None;
                self.notification_toast_started_at = None;
                self.notification_toast_until = None;
            }
        }

        ui.add_space(12.0);
        if ui.available_width() < 560.0 {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("ИСТОРИЯ").size(10.0).strong().color(accent));
                ui.add_sized([ui.available_width(), 38.0], egui::TextEdit::singleline(&mut self.notification_search)
                    .hint_text("Поиск по приложению и тексту…"));
            });
        } else {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("ИСТОРИЯ").size(10.0).strong().color(accent));
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_sized([260.0, 38.0], egui::TextEdit::singleline(&mut self.notification_search)
                        .hint_text("Поиск по приложению и тексту…"));
                });
            });
        }
        ui.horizontal_wrapped(|ui| {
            let filters = [
                ("Все", 0u8, self.data.notification_center.notifications.len()),
                ("Непрочитанные", 1u8, self.data.notification_center.unread_count),
                ("Прочитанные", 2u8, self.data.notification_center.notifications.iter().filter(|item| item.is_read).count()),
            ];
            for (label, filter, count) in filters {
                let selected = self.notification_filter == filter;
                let fill = if selected { accent } else if dark { Color32::from_rgb(39, 36, 55) } else { Color32::from_rgb(245, 242, 250) };
                let stroke = if selected { accent } else if dark { Color32::from_rgb(63, 58, 83) } else { Color32::from_rgb(226, 221, 237) };
                let foreground = if selected { Color32::WHITE } else { primary };
                let button = egui::Button::new(egui::RichText::new(format!("{label}  {count}")).size(10.0).strong().color(foreground))
                    .fill(fill).stroke(Stroke::new(1.0, stroke)).corner_radius(CornerRadius::same(10));
                if ui.add(button).clicked() { self.notification_filter = filter; }
            }
        });
        let search = self.notification_search.trim().to_lowercase();
        let items: Vec<notifications::NotificationItem> = self.data.notification_center.notifications.iter()
            .filter(|item| match self.notification_filter {
                1 => !item.is_read,
                2 => item.is_read,
                _ => true,
            })
            .filter(|item| search.is_empty() || [
                item.app_name.as_str(), item.title.as_str(), item.body.as_str()
            ].iter().any(|value| value.to_lowercase().contains(&search)))
            .cloned()
            .collect();
        if items.is_empty() {
            glass_panel(ui, accent, 22, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    ui.label(egui::RichText::new("♧").size(36.0).color(accent));
                    let empty_title = if self.data.notification_center.notifications.is_empty() {
                        "Пока уведомлений нет"
                    } else {
                        "Ничего не найдено"
                    };
                    ui.label(egui::RichText::new(empty_title).size(16.0).strong().color(primary));
                    ui.label(egui::RichText::new("Измените фильтр или поисковый запрос. История при этом не изменяется.")
                        .size(11.0).color(muted));
                    ui.add_space(20.0);
                });
            });
        } else {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for item in items {
                    glass_panel(ui, accent, 12, |ui| {
                        ui.horizontal(|ui| {
                            let (app_mark, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                            let app_tile = if dark { Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 44) }
                                else { Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 28) };
                            ui.painter().rect_filled(app_mark, CornerRadius::same(12), app_tile);
                            let app_glyph = item.app_name.chars().next().map(|ch| ch.to_uppercase().collect::<String>()).unwrap_or_else(|| "•".to_owned());
                            ui.painter().text(app_mark.center(), Align2::CENTER_CENTER, app_glyph, FontId::proportional(17.0), accent);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(&item.app_name).size(10.0).strong().color(accent));
                                    if !item.is_read && !item.is_dismissed {
                                        ui.label(egui::RichText::new("НОВОЕ").size(9.0).strong().color(accent));
                                    }
                                });
                                ui.label(egui::RichText::new(&item.title).size(13.0).strong().color(primary));
                                if !item.body.is_empty() {
                                    ui.label(egui::RichText::new(&item.body).size(11.0).color(muted));
                                }
                                let received = chrono::DateTime::<chrono::Utc>::from_timestamp(item.received_at, 0)
                                    .map(|value| value.with_timezone(&Local).format("%d.%m.%Y · %H:%M").to_string())
                                    .unwrap_or_else(|| "Время неизвестно".to_owned());
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(received).size(9.0).color(muted));
                                    if item.is_read {
                                        ui.label(egui::RichText::new("ПРОЧИТАНО").size(8.0).strong().color(muted));
                                    } else {
                                        ui.label(egui::RichText::new("● НОВОЕ").size(8.0).strong().color(accent));
                                    }
                                });
                            });
                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                if !item.is_read && ui.small_button("Прочитано").clicked() {
                                    self.data.notification_center.mark_read(&item.id);
                                    changed = true;
                                }
                                if !item.is_dismissed && ui.small_button("Скрыть").clicked() {
                                    self.data.notification_center.dismiss(&item.id);
                                    changed = true;
                                }
                            });
                        });
                    });
                    ui.add_space(6.0);
                }
            });
        }

        // A notification acknowledged or hidden in the history must no longer
        // remain queued for a later toast. Keep the local history untouched.
        {
            let center = &self.data.notification_center;
            self.notification_toast_queue.retain(|item| center.should_surface(item));
            let dismiss_active = self.notification_active_toast.as_ref()
                .is_some_and(|item| !center.should_surface(item));
            if dismiss_active {
                self.notification_active_toast = None;
                self.notification_toast_started_at = None;
                self.notification_toast_until = None;
            }
        }

        if changed {
            self.data_status = match save_app_data(&self.data) {
                Ok(()) => "Центр уведомлений сохранён".to_owned(),
                Err(error) => format!("Не удалось сохранить центр уведомлений: {error}"),
            };
        }
        if !self.data_status.is_empty() {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(&self.data_status).size(10.0).color(Color32::from_rgb(126, 190, 156)));
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Режим тишины действует внутри приложения и не изменяет системный режим «Не беспокоить» Windows.")
            .size(10.0).color(muted));
    }

    fn show_tasks(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let dark = ui.visuals().dark_mode;
        let primary = if dark { Color32::from_rgb(245, 243, 255) } else { Color32::from_rgb(37, 32, 51) };
        let muted = if dark { Color32::from_rgb(154, 149, 174) } else { Color32::from_rgb(119, 113, 134) };
        let completed = self.data.tasks.iter().filter(|task| task.completed).count();
        let total = self.data.tasks.len();
        let active = total.saturating_sub(completed);
        page_header(ui, "ПЛАНИРОВАНИЕ  /  WORKFLOW", "Задачи", "Собери планы в одном месте и держи фокус на главном.", accent);

        let metric_columns = responsive_column_count(ui, 3, 240.0);
        ui.columns(metric_columns, |columns| {
            for (index, (label, value)) in [("ВСЕГО", total), ("В РАБОТЕ", active), ("ГОТОВО", completed)].into_iter().enumerate() {
                let column_index = index % metric_columns;
                if index >= metric_columns { columns[column_index].add_space(10.0); }
                glass_panel(&mut columns[column_index], accent, 12, |ui| {
                    ui.set_min_height(70.0);
                    ui.label(egui::RichText::new(label).size(8.0).strong().color(muted));
                    ui.add_space(3.0);
                    ui.label(egui::RichText::new(format!("{value:02}")).size(24.0).strong().color(primary));
                });
            }
        });
        ui.add_space(12.0);

        let mut add_requested = false;
        glass_panel(ui, accent, 14, |ui| {
            ui.label(egui::RichText::new("НОВАЯ ЗАДАЧА").size(9.0).strong().color(accent));
            ui.add_space(7.0);
            if ui.available_width() < 440.0 {
                let response = ui.add_sized(
                    [ui.available_width(), 40.0],
                    egui::TextEdit::singleline(&mut self.task_input).hint_text("Например: подготовить обновление…"),
                );
                let button = egui::Button::new(egui::RichText::new("＋  Добавить").strong().color(Color32::WHITE))
                    .fill(accent).corner_radius(CornerRadius::same(10));
                add_requested = ui.add_sized([ui.available_width(), 40.0], button).clicked()
                    || (response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)));
            } else {
                ui.horizontal(|ui| {
                    let response = ui.add_sized(
                        [ui.available_width() - 112.0, 40.0],
                        egui::TextEdit::singleline(&mut self.task_input).hint_text("Например: подготовить обновление…"),
                    );
                    let button = egui::Button::new(egui::RichText::new("＋  Добавить").strong().color(Color32::WHITE))
                        .fill(accent).corner_radius(CornerRadius::same(10));
                    add_requested = ui.add_sized([104.0, 40.0], button).clicked()
                        || (response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)));
                });
            }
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
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("ТЕКУЩИЙ СПИСОК").size(10.0).strong().color(accent));
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(format!("{completed}/{total} завершено")).size(10.0).color(muted));
            });
        });
        ui.add_space(7.0);
        ui.add(egui::ProgressBar::new(if total == 0 { 0.0 } else { completed as f32 / total as f32 })
            .desired_height(5.0).fill(accent).text(""));

        let mut changed = false;
        let mut remove_index = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if self.data.tasks.is_empty() {
                glass_panel(ui, accent, 24, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new("✦").size(30.0).color(accent));
                        ui.label(egui::RichText::new("Пока здесь чисто").size(16.0).strong().color(primary));
                        ui.label(egui::RichText::new("Добавь первую задачу — и начнём наводить порядок.").size(11.0).color(muted));
                    });
                });
            }
            for (index, task) in self.data.tasks.iter_mut().enumerate() {
                ui.add_space(7.0);
                glass_panel(ui, accent, 12, |ui| {
                    ui.horizontal(|ui| {
                        let checkbox = ui.checkbox(&mut task.completed, "");
                        if checkbox.changed() { changed = true; }
                        ui.vertical(|ui| {
                            let text = if task.completed {
                                egui::RichText::new(&task.title).size(12.0).strikethrough().color(muted)
                            } else {
                                egui::RichText::new(&task.title).size(12.0).strong().color(primary)
                            };
                            ui.label(text);
                            ui.label(egui::RichText::new(if task.completed { "ВЫПОЛНЕНО" } else { "В РАБОТЕ" })
                                .size(8.0).strong().color(if task.completed { Color32::from_rgb(64, 174, 133) } else { accent }));
                        });
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            let remove = egui::Button::new(egui::RichText::new("Удалить").size(9.0).color(if dark { Color32::from_rgb(224, 153, 165) } else { Color32::from_rgb(177, 69, 91) }))
                                .fill(if dark { Color32::from_rgb(57, 35, 48) } else { Color32::from_rgb(252, 240, 244) })
                                .stroke(Stroke::new(1.0, if dark { Color32::from_rgb(91, 52, 69) } else { Color32::from_rgb(239, 211, 220) }))
                                .corner_radius(CornerRadius::same(8));
                            if ui.add(remove).clicked() { remove_index = Some(index); }
                        });
                    });
                });
            }
        });

        if let Some(index) = remove_index {
            self.data.tasks.remove(index);
            self.island_tab_scroll = 0;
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
            ui.label(egui::RichText::new(&self.data_status).size(10.0).color(Color32::from_rgb(64, 174, 133)));
        }
    }

    fn show_notes(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let dark = ui.visuals().dark_mode;
        let primary = if dark { Color32::from_rgb(245, 243, 255) } else { Color32::from_rgb(37, 32, 51) };
        let muted = if dark { Color32::from_rgb(154, 149, 174) } else { Color32::from_rgb(119, 113, 134) };
        let border = if dark { Color32::from_rgb(57, 53, 78) } else { Color32::from_rgb(227, 223, 236) };
        let chars = self.data.notes.chars().count();
        page_header(ui, "ЛИЧНАЯ БИБЛИОТЕКА  /  NOTES", "Заметки", "Пространство для мыслей, идей и важных деталей.", accent);

        let summary_columns = responsive_column_count(ui, 2, 340.0);
        ui.columns(summary_columns, |columns| {
            glass_panel(&mut columns[0], accent, 12, |ui| {
                ui.set_min_height(68.0);
                ui.label(egui::RichText::new("СИМВОЛЫ").size(8.0).strong().color(muted));
                ui.add_space(3.0);
                ui.label(egui::RichText::new(format!("{chars}")).size(23.0).strong().color(primary));
            });
            if summary_columns == 1 { columns[0].add_space(10.0); }
            let second_column = if summary_columns == 1 { 0 } else { 1 };
            glass_panel(&mut columns[second_column], accent, 12, |ui| {
                ui.set_min_height(68.0);
                ui.label(egui::RichText::new("СТАТУС").size(8.0).strong().color(muted));
                ui.add_space(3.0);
                ui.label(egui::RichText::new(if chars == 0 { "Пусто" } else { "Черновик" }).size(16.0).strong().color(accent));
            });
        });
        ui.add_space(12.0);

        glass_panel(ui, accent, 0, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.label(egui::RichText::new("НОВАЯ СТРАНИЦА  /  ЛИЧНЫЕ ЗАПИСИ").size(9.0).strong().color(accent));
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new("LOCAL STORAGE").size(8.0).strong().color(muted));
                    ui.add_space(16.0);
                });
            });
            ui.add_space(8.0);
            egui::Frame::default().fill(if dark { Color32::from_rgb(26, 24, 39) } else { Color32::from_rgb(250, 248, 253) })
                .stroke(Stroke::new(1.0, border)).corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("✎").size(18.0).color(accent));
                        ui.label(egui::RichText::new("Мои заметки").size(16.0).strong().color(primary));
                    });
                    ui.add_space(8.0);
                    ui.add_sized([ui.available_width(), 360.0], egui::TextEdit::multiline(&mut self.data.notes)
                        .desired_width(f32::INFINITY).desired_rows(18)
                        .hint_text("Начни записывать идею…"));
                });
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Изменения хранятся локально на этом компьютере.").size(9.0).color(muted));
                if ui.add_sized([150.0, 36.0], egui::Button::new(egui::RichText::new("Сохранить заметки").strong().color(Color32::WHITE))
                    .fill(accent).corner_radius(CornerRadius::same(10))).clicked() {
                    self.island_tab_scroll = 0;
                    self.data_status = match save_app_data(&self.data) {
                        Ok(()) => "Заметки сохранены".to_owned(),
                        Err(error) => format!("Не удалось сохранить заметки: {error}"),
                    };
                }
            });
            ui.add_space(12.0);
        });
        if !self.data_status.is_empty() {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(&self.data_status).size(10.0).color(Color32::from_rgb(64, 174, 133)));
        }
    }

    fn show_focus(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let dark = ui.visuals().dark_mode;
        let primary = if dark { Color32::from_rgb(245, 243, 255) } else { Color32::from_rgb(37, 32, 51) };
        let muted = if dark { Color32::from_rgb(154, 149, 174) } else { Color32::from_rgb(119, 113, 134) };
        let remaining = self.focus_remaining_secs.ceil().max(0.0) as u64;
        let progress = if self.focus_total_secs > 0.0 {
            (1.0 - self.focus_remaining_secs / self.focus_total_secs).clamp(0.0, 1.0) as f32
        } else { 0.0 };
        page_header(ui, "DEEP WORK  /  CONCENTRATION", "Режим фокуса", "Выдели время на главное. Таймер работает во всех разделах.", accent);

        ui.add_space(4.0);
        glass_panel(ui, accent, 22, |ui| {
            ui.vertical_centered(|ui| {
                egui::Frame::default()
                    .fill(if dark { Color32::from_rgb(27, 24, 42) } else { Color32::from_rgb(243, 238, 251) })
                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 90)))
                    .corner_radius(CornerRadius::same(22))
                    .inner_margin(egui::Margin::symmetric(34, 24))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(if self.focus_running { "SESSION IN PROGRESS" } else { "FOCUS SESSION" })
                            .size(9.0).strong().color(accent));
                        ui.add_space(5.0);
                        let (ring_rect, _) = ui.allocate_exact_size(Vec2::splat(190.0), Sense::hover());
                        let center = ring_rect.center();
                        let painter = ui.painter();
                        let ring_radius = 78.0;
                        let track = if dark { Color32::from_rgb(54, 49, 72) } else { Color32::from_rgb(229, 224, 238) };
                        painter.circle_stroke(center, ring_radius, Stroke::new(10.0, track));
                        painter.circle_stroke(center, ring_radius, Stroke::new(18.0,
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if dark { 22 } else { 18 })));
                        if progress > 0.0 {
                            let segments = (progress * 96.0).ceil().max(1.0) as usize;
                            let points: Vec<Pos2> = (0..=segments).map(|index| {
                                let angle = -std::f32::consts::FRAC_PI_2
                                    + std::f32::consts::TAU * progress * index as f32 / segments as f32;
                                Pos2::new(center.x + ring_radius * angle.cos(), center.y + ring_radius * angle.sin())
                            }).collect();
                            painter.add(egui::Shape::line(points, Stroke::new(10.0, accent)));
                        }
                        painter.text(center, Align2::CENTER_CENTER, format_duration(remaining),
                            FontId::proportional(34.0), primary);
                        painter.text(center + Vec2::new(0.0, 29.0), Align2::CENTER_CENTER, "ОСТАЛОСЬ",
                            FontId::proportional(8.0), muted);
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(if self.focus_running {
                            "Сосредоточься на текущей задаче"
                        } else if remaining == 0 {
                            "Время сессии истекло"
                        } else if self.focus_remaining_secs < self.focus_total_secs {
                            "Сессия приостановлена"
                        } else {
                            "Готов к началу"
                        }).size(11.0).color(muted));
                    });
                ui.add_space(16.0);
                ui.add_enabled_ui(!self.focus_running, |ui| {
                    let mut minutes = (self.focus_total_secs / 60.0).round() as u32;
                    if ui.add_sized([ui.available_width(), 30.0], egui::Slider::new(&mut minutes, 1..=180).suffix(" мин").text("Длительность"))
                        .changed() {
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
                ui.horizontal_wrapped(|ui| {
                    if self.focus_running {
                        let pause = egui::Button::new(egui::RichText::new("Ⅱ  Пауза").strong().color(primary))
                            .fill(if dark { Color32::from_rgb(44, 40, 61) } else { Color32::from_rgb(245, 242, 250) })
                            .stroke(Stroke::new(1.0, if dark { Color32::from_rgb(68, 61, 88) } else { Color32::from_rgb(226, 221, 237) }))
                            .corner_radius(CornerRadius::same(11));
                        if ui.add_sized([120.0, 40.0], pause).clicked() {
                            self.focus_running = false;
                            self.focus_status = "Сессия приостановлена".to_owned();
                        }
                    } else {
                        let label = if self.focus_remaining_secs < self.focus_total_secs && self.focus_remaining_secs > 0.0 {
                            "▶  Продолжить"
                        } else { "▶  Начать фокус" };
                        if ui.add_sized([150.0, 40.0], egui::Button::new(egui::RichText::new(label).strong().color(Color32::WHITE))
                            .fill(accent).corner_radius(CornerRadius::same(11))).clicked() {
                            if self.focus_remaining_secs <= 0.0 { self.focus_remaining_secs = self.focus_total_secs; }
                            self.focus_running = true;
                            self.focus_last_tick = Instant::now();
                            self.focus_status = "Сосредоточьтесь на текущей задаче".to_owned();
                        }
                    }
                    let reset = egui::Button::new(egui::RichText::new("↺  Сбросить").strong().color(primary))
                        .fill(if dark { Color32::from_rgb(44, 40, 61) } else { Color32::from_rgb(245, 242, 250) })
                        .stroke(Stroke::new(1.0, if dark { Color32::from_rgb(68, 61, 88) } else { Color32::from_rgb(226, 221, 237) }))
                        .corner_radius(CornerRadius::same(11));
                    if ui.add_sized([112.0, 40.0], reset).clicked() {
                        self.focus_running = false;
                        self.focus_remaining_secs = self.focus_total_secs;
                        self.focus_last_tick = Instant::now();
                        self.focus_status = "Таймер сброшен".to_owned();
                    }
                });
                ui.add_space(10.0);
                ui.label(egui::RichText::new(&self.focus_status).size(10.0).color(muted));
            });
        });
        ui.add_space(12.0);
        let summary_columns = responsive_column_count(ui, 2, 340.0);
        ui.columns(summary_columns, |columns| {
            glass_panel(&mut columns[0], accent, 12, |ui| {
                ui.set_min_height(68.0);
                ui.label(egui::RichText::new("ДЛИТЕЛЬНОСТЬ").size(8.0).strong().color(muted));
                ui.add_space(3.0);
                ui.label(egui::RichText::new(format!("{} минут", (self.focus_total_secs / 60.0).round() as u32))
                    .size(15.0).strong().color(primary));
            });
            if summary_columns == 1 { columns[0].add_space(10.0); }
            let second_column = if summary_columns == 1 { 0 } else { 1 };
            glass_panel(&mut columns[second_column], accent, 12, |ui| {
                ui.set_min_height(68.0);
                ui.label(egui::RichText::new("СОСТОЯНИЕ").size(8.0).strong().color(muted));
                ui.add_space(3.0);
                ui.label(egui::RichText::new(if self.focus_running { "●  Активна" } else if self.focus_remaining_secs < self.focus_total_secs { "Ⅱ  Пауза" } else { "○  Готова" })
                    .size(15.0).strong().color(accent));
            });
        });
    }

    fn sync_media_artwork(&mut self, ctx: &egui::Context) {
        let media = self.media_snapshot.lock().map(|state| state.clone()).unwrap_or_default();
        let selected = media.sessions.get(media.selected_session_index).cloned().unwrap_or_default();
        let key = media_artwork_cache_key(&selected.source_app, &selected.title, &selected.artist);
        let needs_refresh = key != self.media_artwork_key
            || (selected.artwork.is_some() && self.media_artwork_texture.is_none());
        if !needs_refresh { return; }
        self.media_artwork_key = key;
        #[cfg(windows)]
        {
            self.native_artwork = selected.artwork.as_ref().and_then(|bytes| {
                let rgba = image::load_from_memory(bytes).ok()?.thumbnail(512, 512).to_rgba8();
                let (width, height) = rgba.dimensions();
                if width == 0 || height == 0 || width > 512 || height > 512 { return None; }
                let mut bgra = Vec::with_capacity((width * height * 4) as usize);
                for pixel in rgba.pixels() {
                    let [red, green, blue, alpha] = pixel.0;
                    bgra.extend_from_slice(&[
                        ((blue as u16 * alpha as u16 + 127) / 255) as u8,
                        ((green as u16 * alpha as u16 + 127) / 255) as u8,
                        ((red as u16 * alpha as u16 + 127) / 255) as u8,
                        alpha,
                    ]);
                }
                Some(Arc::new(native_renderer::ArtworkRun {
                    bgra_premultiplied: Arc::from(bgra),
                    width,
                    height,
                    x: 0.0,
                    y: 0.0,
                    size: 1.0,
                }))
            });
        }
        self.media_artwork_texture = selected.artwork.clone().and_then(|bytes| {
            let decoded = image::load_from_memory(&bytes).ok()?;
            let rgba = decoded.thumbnail(512, 512).to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            if size[0] == 0 || size[1] == 0 || size[0] > 2048 || size[1] > 2048 { return None; }
            let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            Some(ctx.load_texture("media-album-artwork", color_image, egui::TextureOptions::LINEAR))
        });
    }

    fn show_music(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let dark = ui.visuals().dark_mode;
        let primary = if dark { Color32::from_rgb(245, 243, 255) } else { Color32::from_rgb(37, 32, 51) };
        let muted = if dark { Color32::from_rgb(154, 149, 174) } else { Color32::from_rgb(119, 113, 134) };
        let media = self.media_snapshot.lock().map(|state| state.clone()).unwrap_or_default();
        if self.media_selection_pending && media.selected_session_index == self.selected_media_index { self.media_selection_pending = false; }
        if media.sessions.is_empty() { self.selected_media_index = 0; self.media_selection_pending = false; }
        else if self.selected_media_index >= media.sessions.len() { self.selected_media_index = media.selected_session_index.min(media.sessions.len()-1); self.media_selection_pending = false; }
        else if !self.media_selection_pending { self.selected_media_index = media.selected_session_index; }
        let selected = media.sessions.get(self.selected_media_index).cloned().unwrap_or_default();

        page_header(ui, "MEDIA CONTROL  /  NOW PLAYING", "Музыка", "Управляй воспроизведением во всех совместимых приложениях.", accent);
        if media.sessions.len() > 1 {
            glass_panel(ui, accent, 12, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("ИСТОЧНИК").size(9.0).strong().color(accent));
                    let mut selected_index = self.selected_media_index;
                    egui::ComboBox::from_id_salt("media-session-select")
                        .selected_text(format!("{} · {}", media_source_display_name(&selected.source_app), selected.title))
                        .show_ui(ui, |ui| {
                            for (index, session) in media.sessions.iter().enumerate() {
                                let source_name = media_source_display_name(&session.source_app);
                                let label = if session.artist.is_empty() { format!("{} · {}", source_name, session.title) }
                                    else { format!("{} · {} — {}", source_name, session.title, session.artist) };
                                ui.selectable_value(&mut selected_index, index, label);
                            }
                        });
                    if selected_index != self.selected_media_index {
                        self.selected_media_index = selected_index;
                        self.media_selection_pending = true;
                        let selected_app = media.sessions.get(selected_index).map(|session| session.source_app.clone()).unwrap_or_default();
                        let _ = self.media_commands.send(MediaCommand::SelectSession(selected_app));
                    }
                });
            });
            ui.add_space(12.0);
        }

        let source_display_name = media_source_display_name(&selected.source_app);
        let title = if media.has_session { selected.title.as_str() } else { "Ничего не воспроизводится" };
        let subtitle = if media.has_session && !selected.artist.is_empty() { selected.artist.as_str() }
            else if media.has_session { source_display_name.as_str() }
            else { "Запусти музыку в совместимом приложении" };
        let progress = if selected.duration_secs > 0 { selected.position_secs as f32 / selected.duration_secs as f32 } else { 0.0 };
        let cover_bg = if dark { Color32::from_rgb(27, 24, 42) } else { Color32::from_rgb(243, 238, 251) };

        let compact_layout = ui.available_width() < 620.0;
        glass_panel(ui, accent, 22, |ui| {
            ui.with_layout(
                if compact_layout { Layout::top_down(egui::Align::Min) } else { Layout::left_to_right(egui::Align::Center) },
                |ui| {
                ui.vertical(|ui| {
                    if let Some(texture) = &self.media_artwork_texture {
                        let cover_size = if compact_layout { 168.0 } else { 196.0 };
                        ui.add(egui::Image::new((texture.id(), Vec2::splat(cover_size))).corner_radius(egui::CornerRadius::same(18)));
                    } else {
                        egui::Frame::default().fill(cover_bg)
                            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 100)))
                            .corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::same(54)).show(ui, |ui| {
                                ui.label(egui::RichText::new("♫").size(62.0).strong().color(accent));
                            });
                    }
                    ui.add_space(7.0);
                    ui.label(egui::RichText::new(if media.has_session { "ACTIVE MEDIA SESSION" } else { "MEDIA STANDBY" }).size(8.0).strong().color(accent));
                });
                ui.add_space(22.0);
                ui.vertical(|ui| {
                    ui.add_space(9.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(title).size(22.0).strong().color(primary));
                        let source_badge = egui::Frame::default()
                            .fill(if dark { Color32::from_rgb(43, 38, 61) } else { Color32::from_rgb(245, 241, 251) })
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(8, 4));
                        source_badge.show(ui, |ui| {
                            ui.label(egui::RichText::new(source_display_name.as_str()).size(9.0).strong().color(accent));
                        });
                    });
                    ui.label(egui::RichText::new(subtitle).size(12.0).color(muted));
                    ui.add_space(22.0);
                    ui.add(egui::ProgressBar::new(progress.clamp(0.0, 1.0)).desired_width(ui.available_width()).desired_height(7.0).fill(accent).text(""));
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format_media_time(selected.position_secs)).size(9.0).color(muted));
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(format!("-{}", format_media_time(selected.duration_secs.saturating_sub(selected.position_secs)))).size(9.0).color(muted));
                        });
                    });
                    ui.add_space(15.0);
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(media.has_session, |ui| {
                            if ui.add_sized([48.0, 42.0], egui::Button::new("⏮").corner_radius(CornerRadius::same(14))).clicked() {
                                let _ = self.media_commands.send(MediaCommand::Previous);
                            }
                            if ui.add_sized([62.0, 48.0], egui::Button::new(egui::RichText::new(if selected.is_playing { "Ⅱ" } else { "▶" }).size(18.0).color(Color32::WHITE))
                                .fill(accent).stroke(Stroke::NONE).corner_radius(CornerRadius::same(16))).clicked() {
                                let _ = self.media_commands.send(MediaCommand::TogglePlayPause);
                            }
                            if ui.add_sized([48.0, 42.0], egui::Button::new("⏭").corner_radius(CornerRadius::same(14))).clicked() {
                                let _ = self.media_commands.send(MediaCommand::Next);
                            }
                        });
                    });
                    ui.add_space(8.0);
                    let playback_label = if selected.is_playing { "●  ВОСПРОИЗВЕДЕНИЕ" } else if media.has_session { "Ⅱ  ПАУЗА" } else { "○  ОЖИДАНИЕ" };
                    let playback_color = if selected.is_playing { Color32::from_rgb(64, 174, 133) } else { muted };
                    egui::Frame::default()
                        .fill(if selected.is_playing {
                            Color32::from_rgba_unmultiplied(64, 174, 133, if dark { 34 } else { 22 })
                        } else if dark { Color32::from_rgb(42, 38, 58) } else { Color32::from_rgb(245, 242, 250) })
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(9, 5))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(playback_label).size(9.0).strong().color(playback_color));
                        });
                });
            });
        });
        ui.add_space(10.0);
        let status_color = if media_status_is_error(&media.status) { Color32::from_rgb(220, 100, 105) } else { Color32::from_rgb(64, 174, 133) };
        ui.label(egui::RichText::new(&media.status).size(10.0).color(status_color));
        ui.label(egui::RichText::new("Перемотка отключена. Команды отправляются активному системному медиасеансу.").size(9.0).color(muted));
    }

    fn show_calendar(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let dark = ui.visuals().dark_mode;
        let primary = if dark { Color32::from_rgb(245, 243, 255) } else { Color32::from_rgb(37, 32, 51) };
        let muted = if dark { Color32::from_rgb(154, 149, 174) } else { Color32::from_rgb(119, 113, 134) };
        let today = Local::now().format("%Y-%m-%d").to_string();
        page_header(ui, "PLANNING  /  SCHEDULE", "Календарь", "События и планы, сохранённые локально на этом устройстве.", accent);

        let summary_columns = responsive_column_count(ui, 2, 360.0);
        ui.columns(summary_columns, |columns| {
            glass_panel(&mut columns[0], accent, 14, |ui| {
                ui.set_min_height(92.0);
                ui.label(egui::RichText::new("ВЫБРАННАЯ ДАТА").size(8.0).strong().color(accent));
                ui.add_space(5.0);
                if ui.available_width() < 340.0 {
                    ui.vertical(|ui| {
                        ui.add_sized([ui.available_width(), 38.0], egui::TextEdit::singleline(&mut self.calendar_date).hint_text("ГГГГ-ММ-ДД"));
                        let today_button = egui::Button::new(egui::RichText::new("Сегодня").strong().color(accent))
                            .fill(if dark { Color32::from_rgb(43, 38, 61) } else { Color32::from_rgb(245, 241, 251) })
                            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 90)))
                            .corner_radius(CornerRadius::same(9));
                        if ui.add_sized([ui.available_width(), 36.0], today_button).clicked() { self.calendar_date = today.clone(); }
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.add_sized([ui.available_width() - 88.0, 38.0], egui::TextEdit::singleline(&mut self.calendar_date).hint_text("ГГГГ-ММ-ДД"));
                        let today_button = egui::Button::new(egui::RichText::new("Сегодня").strong().color(accent))
                            .fill(if dark { Color32::from_rgb(43, 38, 61) } else { Color32::from_rgb(245, 241, 251) })
                            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 90)))
                            .corner_radius(CornerRadius::same(9));
                        if ui.add_sized([80.0, 38.0], today_button).clicked() { self.calendar_date = today.clone(); }
                    });
                }
                if chrono::NaiveDate::parse_from_str(&self.calendar_date, "%Y-%m-%d").is_err() {
                    ui.label(egui::RichText::new("Некорректная дата").size(9.0).color(Color32::from_rgb(220, 100, 105)));
                }
            });
            if summary_columns == 1 { columns[0].add_space(10.0); }
            let second_column = if summary_columns == 1 { 0 } else { 1 };
            glass_panel(&mut columns[second_column], accent, 14, |ui| {
                ui.set_min_height(92.0);
                let count = self.data.calendar_events.iter().filter(|event| event.date == self.calendar_date).count();
                ui.label(egui::RichText::new("СОБЫТИЯ НА ДАТУ").size(8.0).strong().color(muted));
                ui.add_space(2.0);
                ui.label(egui::RichText::new(format!("{count:02}")).size(25.0).strong().color(primary));
                ui.label(egui::RichText::new("запланировано").size(9.0).color(muted));
            });
        });
        ui.add_space(12.0);

        glass_panel(ui, accent, 14, |ui| {
            ui.label(egui::RichText::new("＋  ДОБАВИТЬ СОБЫТИЕ").size(9.0).strong().color(accent));
            ui.add_space(8.0);
            if ui.available_width() < 460.0 {
                ui.add_sized([ui.available_width(), 38.0], egui::TextEdit::singleline(&mut self.calendar_title).hint_text("Название события"));
                ui.add_sized([ui.available_width(), 38.0], egui::TextEdit::singleline(&mut self.calendar_time).hint_text("Время · ЧЧ:ММ"));
            } else {
                ui.horizontal(|ui| {
                    ui.add_sized([88.0, 38.0], egui::TextEdit::singleline(&mut self.calendar_time).hint_text("ЧЧ:ММ"));
                    ui.add_sized([ui.available_width(), 38.0], egui::TextEdit::singleline(&mut self.calendar_title).hint_text("Название события"));
                });
            }
            ui.add_sized([ui.available_width(), 38.0], egui::TextEdit::singleline(&mut self.calendar_details).hint_text("Описание (необязательно)"));
            let valid_date = chrono::NaiveDate::parse_from_str(&self.calendar_date, "%Y-%m-%d").is_ok();
            let valid_time = chrono::NaiveTime::parse_from_str(&self.calendar_time, "%H:%M").is_ok();
            if ui.add_enabled(valid_date && valid_time && !self.calendar_title.trim().is_empty(),
                egui::Button::new(egui::RichText::new("Сохранить событие").strong().color(Color32::WHITE))
                    .fill(accent).corner_radius(CornerRadius::same(10))).clicked() {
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

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("ПЛАН НА ДЕНЬ").size(10.0).strong().color(accent));
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(&self.calendar_date).size(10.0).color(muted));
            });
        });
        let mut remove = None;
        let mut found = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (index, event) in self.data.calendar_events.iter().enumerate() {
                if event.date != self.calendar_date { continue; }
                found = true;
                ui.add_space(6.0);
                glass_panel(ui, accent, 12, |ui| {
                    ui.horizontal(|ui| {
                        egui::Frame::default().fill(if dark { Color32::from_rgb(43, 36, 61) } else { Color32::from_rgb(243, 238, 251) })
                            .corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                                ui.label(egui::RichText::new(&event.time).size(12.0).strong().color(accent));
                            });
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&event.title).size(12.0).strong().color(primary));
                            if !event.details.is_empty() { ui.label(egui::RichText::new(&event.details).size(10.0).color(muted)); }
                        });
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            let remove_button = egui::Button::new(egui::RichText::new("Удалить").size(9.0)
                                .color(if dark { Color32::from_rgb(224, 153, 165) } else { Color32::from_rgb(177, 69, 91) }))
                                .fill(if dark { Color32::from_rgb(57, 35, 48) } else { Color32::from_rgb(252, 240, 244) })
                                .stroke(Stroke::new(1.0, if dark { Color32::from_rgb(91, 52, 69) } else { Color32::from_rgb(239, 211, 220) }))
                                .corner_radius(CornerRadius::same(8));
                            if ui.add(remove_button).clicked() { remove = Some(index); }
                        });
                    });
                });
            }
            if !found {
                glass_panel(ui, accent, 22, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new("◷").size(28.0).color(accent));
                        ui.label(egui::RichText::new("День пока свободен").size(15.0).strong().color(primary));
                        ui.label(egui::RichText::new("Добавь событие выше, чтобы запланировать дела.").size(10.0).color(muted));
                    });
                });
            }
        });
        if let Some(index) = remove {
            self.data.calendar_events.remove(index);
            self.island_tab_scroll = 0;
            self.data_status = match save_app_data(&self.data) {
                Ok(()) => "Событие удалено".to_owned(),
                Err(error) => format!("Не удалось сохранить удаление: {error}"),
            };
        }
        if !self.data_status.is_empty() {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(&self.data_status).size(10.0).color(Color32::from_rgb(64, 174, 133)));
        }
    }

    fn show_system(&mut self, ui: &mut egui::Ui) {
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let dark = ui.visuals().dark_mode;
        let primary = if dark { Color32::from_rgb(245, 243, 255) } else { Color32::from_rgb(37, 32, 51) };
        let muted = if dark { Color32::from_rgb(154, 149, 174) } else { Color32::from_rgb(119, 113, 134) };
        let media = self.media_snapshot.lock().map(|state| state.clone()).unwrap_or_default();
        let monitor = self.system_snapshot.lock().map(|value| value.clone()).unwrap_or_default();
        let weather = self.weather_snapshot.lock().map(|value| value.clone()).unwrap_or_default();
        let cpu = monitor.cpu_usage_percent;
        let memory_pct = if monitor.total_memory_bytes > 0 {
            Some((monitor.used_memory_bytes as f64 / monitor.total_memory_bytes as f64 * 100.0).clamp(0.0, 100.0) as f32)
        } else { None };
        let gpu = monitor.gpu_usage_percent;
        let memory_text = if monitor.total_memory_bytes > 0 {
            format!("{:.1} / {:.1} ГБ", monitor.used_memory_bytes as f64 / 1_073_741_824.0, monitor.total_memory_bytes as f64 / 1_073_741_824.0)
        } else { "Недоступно".to_owned() };
        page_header(ui, "DEVICE  /  TELEMETRY", "Система", "Состояние устройства, ресурсов и внутренних компонентов.", accent);

        let metric_columns = responsive_column_count(ui, 3, 240.0);
        ui.columns(metric_columns, |columns| {
            for (index, (label, value)) in [
                ("CPU", cpu.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".to_owned())),
                ("RAM", memory_pct.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".to_owned())),
                ("GPU", gpu.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".to_owned())),
            ].into_iter().enumerate() {
                let column_index = index % metric_columns;
                if index >= metric_columns { columns[column_index].add_space(10.0); }
                glass_panel(&mut columns[column_index], accent, 12, |ui| {
                    ui.set_min_height(70.0);
                    ui.label(egui::RichText::new(label).size(8.0).strong().color(muted));
                    ui.add_space(3.0);
                    ui.label(egui::RichText::new(value).size(23.0).strong().color(accent));
                });
            }
        });
        ui.add_space(12.0);

        glass_panel(ui, accent, 16, |ui| {
            ui.label(egui::RichText::new("МОНИТОРИНГ РЕСУРСОВ").size(9.0).strong().color(accent));
            ui.add_space(10.0);
            for (name, value, detail) in [
                ("Процессор", cpu, "Загрузка CPU"),
                ("Оперативная память", memory_pct, "Использование RAM"),
                ("Графический процессор", gpu, "Загрузка GPU"),
            ] {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(name).size(11.0).strong().color(primary));
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(value.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "Нет данных".to_owned()))
                            .size(10.0).strong().color(muted));
                    });
                });
                ui.add_space(4.0);
                let metric_color = match value {
                    Some(v) if v >= 90.0 => Color32::from_rgb(231, 104, 119),
                    Some(v) if v >= 75.0 => Color32::from_rgb(231, 171, 83),
                    Some(_) => accent,
                    None => muted,
                };
                ui.add(egui::ProgressBar::new(value.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0)
                    .desired_height(7.0).fill(metric_color).text(""));
                ui.label(egui::RichText::new(detail).size(8.0).color(muted));
                ui.add_space(9.0);
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(format!("Память: {memory_text}")).size(10.0).color(primary));
                ui.label(egui::RichText::new(format!("CPU / система: {}", monitor.max_sensor_temperature_c.map(|v| format!("{v:.0} °C")).unwrap_or_else(|| "температура недоступна".to_owned())))
                    .size(10.0).color(muted));
                ui.label(egui::RichText::new(format!("GPU: {}", monitor.gpu_temperature_c.map(|v| format!("{v:.1} °C")).unwrap_or_else(|| "температура недоступна".to_owned())))
                    .size(10.0).color(muted));
            });
        });

        ui.add_space(12.0);
        let summary_columns = responsive_column_count(ui, 2, 380.0);
        ui.columns(summary_columns, |columns| {
            glass_panel(&mut columns[0], accent, 14, |ui| {
                ui.label(egui::RichText::new("ПЛАТФОРМА").size(9.0).strong().color(accent));
                ui.add_space(8.0);
                for line in [
                    format!("ОС: {} · {}", std::env::consts::OS, std::env::consts::ARCH),
                    format!("Версия: {}", APP_VERSION),
                    "Интерфейс: egui / eframe 0.38 · WGPU".to_owned(),
                    format!("Видеоадаптер: {}", self.graphics_backend),
                    format!("Время работы: {}", format_duration(self.app_started_at.elapsed().as_secs())),
                ] {
                    ui.label(egui::RichText::new(line).size(10.0).color(primary));
                    ui.add_space(4.0);
                }
                #[cfg(windows)]
                ui.label(egui::RichText::new(format!("Остров: {}", if self.native_island.is_some() { "DirectComposition активен" } else { "рендерер недоступен" })).size(9.0).color(muted));
                #[cfg(not(windows))]
                ui.label(egui::RichText::new("Нативный остров доступен в Windows-сборке").size(9.0).color(muted));
            });
            if summary_columns == 1 { columns[0].add_space(12.0); }
            let second_column = if summary_columns == 1 { 0 } else { 1 };
            glass_panel(&mut columns[second_column], accent, 14, |ui| {
                ui.label(egui::RichText::new("СЛУЖБЫ И ПОДКЛЮЧЕНИЯ").size(9.0).strong().color(accent));
                ui.add_space(8.0);
                for (name, status) in [
                    ("Системный трей", if cfg!(windows) { "Поддерживается" } else { "Недоступен" }),
                    ("Медиасеанс", if media.has_session { "Активен" } else { "Ожидание" }),
                    ("Автозапуск", if self.autostart { "Включён" } else { "Выключен" }),
                    ("Плавающий остров", if self.island_open.load(Ordering::SeqCst) { "Открыт" } else { "Закрыт" }),
                    ("Интернет", match monitor.internet_connected { Some(true) => "Подключён", Some(false) => "Нет подключения", None => "Нет данных" }),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(name).size(10.0).color(muted));
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            let status_color = match status {
                                "Поддерживается" | "Активен" | "Включён" | "Открыт" | "Подключён" =>
                                    Color32::from_rgb(64, 174, 133),
                                "Недоступен" | "Нет подключения" =>
                                    Color32::from_rgb(220, 100, 105),
                                _ => muted,
                            };
                            ui.label(egui::RichText::new(status).size(10.0).strong().color(status_color));
                        });
                    });
                    ui.add_space(7.0);
                }
                ui.separator();
                ui.label(egui::RichText::new(format!("Медиаслужба: {}", media.status)).size(9.0).color(muted));
                #[cfg(windows)]
                ui.label(egui::RichText::new(format!("Рендерер: {}", self.native_island_status)).size(9.0).color(muted));
            });
        });

        ui.add_space(12.0);
        glass_panel(ui, accent, 14, |ui| {
            ui.label(egui::RichText::new("СЕТЬ И ПОГОДА").size(9.0).strong().color(accent));
            ui.add_space(7.0);
            ui.horizontal_wrapped(|ui| {
                for line in [
                    format!("Сетевые интерфейсы: {}", monitor.network_interfaces),
                    format!("↓ {}", format_network_rate(monitor.download_bytes_per_sec)),
                    format!("↑ {}", format_network_rate(monitor.upload_bytes_per_sec)),
                    format!("Погода: {} · {} · {}", weather.city, weather.temperature, weather.condition),
                ] {
                    ui.label(egui::RichText::new(line).size(10.0).color(primary));
                }
            });
            ui.label(egui::RichText::new(format!("Статус погоды: {}", weather.status)).size(9.0).color(muted));
        });

        ui.add_space(12.0);
        glass_panel(ui, accent, 14, |ui| {
            ui.label(egui::RichText::new("ЛОКАЛЬНОЕ ХРАНИЛИЩЕ").size(9.0).strong().color(accent));
            ui.add_space(7.0);
            ui.label(egui::RichText::new(format!("Данные: {}", app_data_path().display())).size(9.0).color(muted));
            ui.label(egui::RichText::new(format!("Настройки: {}", settings_path().display())).size(9.0).color(muted));
            if ui.button("Обновить сведения").clicked() {
                self.system_status = format!("Обновлено: {}", Local::now().format("%d.%m.%Y %H:%M:%S"));
            }
            if !self.system_status.is_empty() {
                ui.label(egui::RichText::new(&self.system_status).size(9.0).color(Color32::from_rgb(64, 174, 133)));
            }
        });
    }

    fn show_island_builder(&mut self, ui: &mut egui::Ui) {
        // Persist every actual edit, not only clicks on the two save buttons.
        // This prevents a tester from losing a rearrangement when navigating away.
        let original_design = serde_json::to_vec(&self.design).ok();
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let dark = ui.visuals().dark_mode;
        let muted = if dark { Color32::from_rgb(153, 149, 173) } else { Color32::from_rgb(119, 113, 134) };
        let secondary = if dark { Color32::from_rgb(177, 172, 196) } else { Color32::from_rgb(101, 94, 120) };
        page_header(ui, "OVERLORD  /  ISLAND STUDIO", "Конструктор острова",
            "Собери собственный интерфейс острова: виджеты, композицию, материалы и поведение.", accent);

        let enabled_widgets = self.design.island_widgets.len();
        let active_profile = self.design_profiles.profiles.iter()
            .find(|profile| profile.id == self.profile_selected_id)
            .map(|profile| profile.name.clone())
            .unwrap_or_else(|| "Стандартный".to_owned());
        glass_panel(ui, accent, 14, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("АКТИВНЫЙ ПРОФИЛЬ").size(8.0).strong().color(muted));
                    ui.label(egui::RichText::new(&active_profile).size(14.0).strong());
                });
                ui.add_space(24.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("ВИДЖЕТЫ В КОНФИГУРАЦИИ").size(8.0).strong().color(muted));
                    ui.label(egui::RichText::new(format!("{enabled_widgets:02}")).size(18.0).strong().color(accent));
                });
                ui.add_space(24.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("РЕЖИМ ПРИЛОЖЕНИЯ").size(8.0).strong().color(muted));
                    ui.label(egui::RichText::new(if dark { "Dark · OVERLORD" } else { "Light · OVERLORD" }).size(12.0).strong().color(secondary));
                });
            });
        });
        ui.add_space(10.0);

        // Профили оформления хранятся отдельно от задач, заметок, календаря и уведомлений.
        glass_panel(ui, accent, 18, |ui| {
            ui.label(egui::RichText::new("ПРОФИЛИ ОФОРМЛЕНИЯ").size(10.0).strong().color(accent));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("design-profile-selector")
                    .selected_text(self.design_profiles.profiles.iter()
                        .find(|profile| profile.id == self.profile_selected_id)
                        .map(|profile| profile.name.as_str()).unwrap_or("Профиль"))
                    .show_ui(ui, |ui| {
                        for profile in &self.design_profiles.profiles {
                            ui.selectable_value(&mut self.profile_selected_id, profile.id.clone(), &profile.name);
                        }
                    });
                if ui.button("Применить").clicked() {
                    if let Some(design) = self.design_profiles.activate(&self.profile_selected_id) {
                        self.design = design;
                        self.profile_preview_original = None;
                        apply_app_style(ui.ctx(), &self.design);
                        self.island_tabs = Arc::new(Mutex::new(self.design.island_tabs.clone()));
                        self.settings_status = match self.persist_design_and_profile() {
                            Ok(()) => "Профиль оформления применён".to_owned(),
                            Err(error) => format!("Профиль применён, ошибка сохранения: {error}"),
                        };
                    }
                }
                if ui.button("Предпросмотр").clicked() {
                    if let Some(profile) = self.design_profiles.profiles.iter().find(|profile| profile.id == self.profile_selected_id) {
                        if self.profile_preview_original.is_none() { self.profile_preview_original = Some(self.design.clone()); }
                        self.design = profile.design.clone();
                        self.island_tabs = Arc::new(Mutex::new(self.design.island_tabs.clone()));
                        apply_app_style(ui.ctx(), &self.design);
                        self.settings_status = format!("Предпросмотр профиля «{}» — изменения пока не сохранены", profile.name);
                    }
                }
                if self.profile_preview_original.is_some() && ui.button("Отменить предпросмотр").clicked() {
                    if let Some(previous) = self.profile_preview_original.take() {
                        self.design = previous;
                        self.island_tabs = Arc::new(Mutex::new(self.design.island_tabs.clone()));
                        apply_app_style(ui.ctx(), &self.design);
                        self.settings_status = "Предпросмотр отменён".to_owned();
                    }
                }
            });
            ui.vertical(|ui| {
                ui.label("Название профиля");
                ui.add_sized([ui.available_width(), 38.0], egui::TextEdit::singleline(&mut self.profile_name_input).hint_text("Например, Ночной"));
                ui.horizontal_wrapped(|ui| {
                if ui.button("Создать из текущего").clicked() {
                    match self.design_profiles.add_profile(&self.profile_name_input, &self.design) {
                        Ok(id) => {
                            self.profile_selected_id = id;
                            self.profile_name_input.clear();
                            self.profile_preview_original = None;
                            self.settings_status = match save_design_profiles(&self.design_profiles) {
                                Ok(()) => "Новый профиль создан".to_owned(),
                                Err(error) => format!("Профиль создан, но не сохранён: {error}"),
                            };
                        }
                        Err(error) => self.settings_status = error,
                    }
                }
                if ui.button("Переименовать выбранный").clicked() {
                    match self.design_profiles.rename_profile(&self.profile_selected_id, &self.profile_name_input) {
                        Ok(()) => {
                            self.profile_name_input.clear();
                            self.settings_status = match save_design_profiles(&self.design_profiles) {
                                Ok(()) => "Название профиля обновлено".to_owned(),
                                Err(error) => format!("Название изменено, но не сохранено: {error}"),
                            };
                        }
                        Err(error) => self.settings_status = error,
                    }
                }
                });
            });
            ui.horizontal_wrapped(|ui| {
                if !self.profile_reset_confirm && ui.button("Сбросить выбранный профиль").clicked() {
                    self.profile_reset_confirm = true;
                }
                if self.profile_reset_confirm {
                    ui.label("Вернуть выбранному профилю стандартное оформление?");
                    if ui.button("Подтвердить сброс").clicked() {
                        if let Some(design) = self.design_profiles.reset_profile(&self.profile_selected_id) {
                            self.design = design;
                            apply_app_style(ui.ctx(), &self.design);
                            self.island_tabs = Arc::new(Mutex::new(self.design.island_tabs.clone()));
                            self.profile_preview_original = None;
                            self.settings_status = match self.persist_design_and_profile() {
                                Ok(()) => "Оформление выбранного профиля сброшено".to_owned(),
                                Err(error) => format!("Сброс выполнен, ошибка сохранения: {error}"),
                            };
                        }
                        self.profile_reset_confirm = false;
                    }
                    if ui.button("Отмена").clicked() {
                        self.profile_reset_confirm = false;
                    }
                }
                if ui.button("Удалить выбранный").clicked() {
                    if self.design_profiles.remove_profile(&self.profile_selected_id) {
                        self.profile_selected_id = self.design_profiles.active_profile_id.clone();
                        if let Some(design) = self.design_profiles.activate(&self.profile_selected_id) {
                            self.design = design;
                            apply_app_style(ui.ctx(), &self.design);
                            self.island_tabs = Arc::new(Mutex::new(self.design.island_tabs.clone()));
                        }
                        self.profile_preview_original = None;
                        self.settings_status = match self.persist_design_and_profile() {
                            Ok(()) => "Профиль удалён".to_owned(),
                            Err(error) => format!("Профиль удалён, но сохранён не полностью: {error}"),
                        };
                    } else {
                        self.settings_status = "Нельзя удалить последний профиль".to_owned();
                    }
                }
                if ui.button("Экспорт выбранного в буфер").clicked() {
                    if let Some(profile) = self.design_profiles.profiles.iter().find(|profile| profile.id == self.profile_selected_id) {
                        match DesignProfileStore::export_design_json(&profile.design) {
                            Ok(json) => {
                                ui.ctx().copy_text(json);
                                self.settings_status = "JSON оформления скопирован в буфер обмена".to_owned();
                            }
                            Err(error) => self.settings_status = error,
                        }
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(egui::RichText::new("ИМПОРТ JSON").size(10.0).strong().color(accent));
            ui.add_sized([ui.available_width(), 150.0], egui::TextEdit::multiline(&mut self.profile_import_json)
                .desired_rows(7).desired_width(f32::INFINITY)
                .hint_text("Вставьте сюда JSON, экспортированный из Dynamic Island RU"));
            if ui.button("Импортировать как новый профиль").clicked() {
                match DesignProfileStore::import_design_json(&self.profile_import_json) {
                    Ok(imported) => {
                        let suggested_name = if self.profile_name_input.trim().is_empty() { "Импортированный" } else { self.profile_name_input.trim() };
                        match self.design_profiles.add_profile(suggested_name, &imported) {
                            Ok(id) => {
                                self.profile_selected_id = id;
                                self.design = imported;
                                apply_app_style(ui.ctx(), &self.design);
                                self.island_tabs = Arc::new(Mutex::new(self.design.island_tabs.clone()));
                                self.profile_preview_original = None;
                                self.profile_import_json.clear();
                                self.profile_name_input.clear();
                                self.settings_status = match self.persist_design_and_profile() {
                                    Ok(()) => "Оформление импортировано и применено".to_owned(),
                                    Err(error) => format!("Оформление применено, ошибка сохранения: {error}"),
                                };
                            }
                            Err(error) => self.settings_status = error,
                        }
                    }
                    Err(error) => self.settings_status = error,
                }
            }
            ui.label(egui::RichText::new(format!("Профилей: {} / {}", self.design_profiles.profiles.len(), MAX_DESIGN_PROFILES))
                .size(10.0).color(muted));
        });

        // Live visual mock-up of the island, using the current saved card order and visibility.
        glass_panel(ui, accent, 20, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("LIVE PREVIEW  /  ПОЛНАЯ ПАНЕЛЬ").size(10.0).strong().color(accent));
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new("Пример внешнего вида").size(10.0).color(muted));
                });
            });
            ui.add_space(10.0);
            let visible = widgets::visible_widget_ids(&self.design.island_widgets, &self.design.hidden_island_widgets,
                &self.design.full_hidden_island_widgets);
            let preview_width = ui.available_width().min(720.0);
            let preview_backdrop = if dark { Color32::from_rgb(55, 51, 78) } else { Color32::from_rgb(226, 221, 239) };
            let preview_surface = if dark { Color32::from_rgb(13, 18, 28) } else { Color32::from_rgb(250, 248, 253) };
            let preview_text = if dark { Color32::WHITE } else { Color32::from_rgb(39, 34, 52) };
            let preview_muted = if dark { Color32::from_white_alpha(150) } else { muted };
            // The preview follows the active app theme while keeping enough contrast to judge opacity.
            egui::Frame::default()
                .fill(preview_backdrop)
                .corner_radius(CornerRadius::same(22))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
            egui::Frame::default()
                .fill(Color32::from_rgba_unmultiplied(preview_surface.r(), preview_surface.g(), preview_surface.b(), (self.design.opacity.clamp(0.0, 1.0) * 255.0) as u8))
                .stroke(Stroke::new(1.0 + self.design.border_strength.clamp(0.0, 1.0) * 1.5,
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 80 + (self.design.border_strength * 120.0) as u8)))
                .corner_radius(CornerRadius::same((self.design.radius.clamp(0.12, 0.36) * 100.0) as u8))
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_min_width((preview_width - 32.0).max(280.0));
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(russian_short_date()).size(10.0).color(preview_muted));
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(Local::now().format("%H:%M").to_string())
                                .size(15.0).strong().monospace().color(preview_text));
                        });
                    });
                    ui.add_space(10.0);
                    if visible.is_empty() {
                        ui.label(egui::RichText::new("Все карточки скрыты — добавьте виджет ниже")
                            .size(12.0).color(preview_muted));
                    } else {
                        egui::ScrollArea::horizontal()
                            .id_salt("island-builder-full-preview-cards")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = island_card_gap(self.design.card_spacing);
                                    // Keep preview cards readable; overflow is horizontally scrollable instead of
                                    // squeezing every card into an unusably narrow column.
                                    let width = 148.0_f32;
                                    for name in &visible {
                                        let definition = widgets::widget_definition(name);
                                        let color = definition.map(|item| Color32::from_rgb(item.accent[0], item.accent[1], item.accent[2])).unwrap_or(accent);
                                        let subtitle = definition.map(|item| item.preview_value).unwrap_or("Встроенный виджет");
                                        glass_card(ui, color, 18, 10, width, 76.0, self.design.opacity, |ui| {
                                            glass_text(ui, widgets::widget_definition(name).map(|item| item.title.to_uppercase()).unwrap_or_else(|| "ВИДЖЕТ".to_owned()), 9.0, preview_muted, true);
                                            ui.add_space(5.0);
                                            glass_text(ui, subtitle, 12.0, preview_text, true);
                                        });
                                    }
                                });
                            });
                    }
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Заметки  ·  События  ·  Быстрые вкладки")
                        .size(10.0).color(preview_muted));
                });
                });
        });

        ui.add_space(12.0);
        glass_panel(ui, accent, 18, |ui| {
            ui.label(egui::RichText::new("WIDGET LIBRARY  /  КАРТОЧКИ И ПОРЯДОК").size(10.0).strong().color(accent));
            ui.label(egui::RichText::new("Добавляйте и удаляйте виджеты, а порядок меняйте стрелками.")
                .size(11.0).color(secondary));
            ui.add_space(8.0);
            // The registry is the single source of truth for available built-in widgets.
            for definition in widgets::BUILTIN_WIDGETS.iter() {
                let widget_id = definition.id.to_owned();
                let enabled = self.design.island_widgets.contains(&widget_id);
                let original_compact = !self.design.compact_hidden_island_widgets.contains(&widget_id);
                let original_full = !self.design.full_hidden_island_widgets.contains(&widget_id);
                let original_options = self.design.widget_settings.get(&widget_id).cloned().unwrap_or_default();
                let mut compact_visible = original_compact;
                let mut full_visible = original_full;
                let mut show_title = original_options.show_title;
                let mut show_details = original_options.show_details;
                let mut operation: Option<bool> = None;
                let mut move_by: Option<isize> = None;
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(definition.title).size(13.0).strong());
                            ui.label(egui::RichText::new(definition.description).size(10.0).color(muted));
                        });
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            if enabled {
                                if ui.button("Удалить").on_hover_text("Убрать виджет из острова").clicked() { operation = Some(false); }
                                let position = self.design.island_widgets.iter().position(|name| name == &widget_id).unwrap_or(0);
                                if ui.add_enabled(position + 1 < self.design.island_widgets.len(), egui::Button::new("↓").small())
                                    .on_hover_text("Переместить правее").clicked() { move_by = Some(1); }
                                if ui.add_enabled(position > 0, egui::Button::new("↑").small())
                                    .on_hover_text("Переместить левее").clicked() { move_by = Some(-1); }
                            } else if ui.button("Добавить").on_hover_text("Добавить виджет на остров").clicked() { operation = Some(true); }
                        });
                    });
                    if enabled {
                        ui.add_space(5.0);
                        for (label, value) in [
                            ("Компактный режим", &mut compact_visible),
                            ("Полная панель", &mut full_visible),
                            ("Заголовок", &mut show_title),
                            ("Дополнительные сведения", &mut show_details),
                        ] {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(label).size(10.0).color(muted));
                                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                    overlord_switch(ui, value, accent);
                                });
                            });
                        }
                    }
                });
                if let Some(add) = operation {
                    if add {
                        if !self.design.island_widgets.contains(&widget_id) { self.design.island_widgets.push(widget_id.clone()); }
                        self.design.hidden_island_widgets.retain(|name| name != &widget_id);
                        self.design.widget_settings.entry(widget_id.clone()).or_default();
                    } else {
                        self.design.island_widgets.retain(|name| name != &widget_id);
                        self.design.hidden_island_widgets.retain(|name| name != &widget_id);
                        self.design.compact_hidden_island_widgets.retain(|name| name != &widget_id);
                        self.design.full_hidden_island_widgets.retain(|name| name != &widget_id);
                    }
                }
                if enabled {
                    if compact_visible != original_compact {
                        self.design.compact_hidden_island_widgets.retain(|name| name != &widget_id);
                        if !compact_visible { self.design.compact_hidden_island_widgets.push(widget_id.clone()); }
                    }
                    if full_visible != original_full {
                        self.design.full_hidden_island_widgets.retain(|name| name != &widget_id);
                        if !full_visible { self.design.full_hidden_island_widgets.push(widget_id.clone()); }
                    }
                    if show_title != original_options.show_title || show_details != original_options.show_details {
                        self.design.widget_settings.insert(widget_id.clone(), widgets::WidgetSettings { show_title, show_details });
                    }
                }
                if let Some(delta) = move_by {
                    if let Some(position) = self.design.island_widgets.iter().position(|name| name == &widget_id) {
                        let target = (position as isize + delta) as usize;
                        if target < self.design.island_widgets.len() { self.design.island_widgets.swap(position, target); }
                    }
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
                        self.design.widget_schema_version = widgets::current_schema_version();
                        self.design.hidden_island_widgets.clear();
                        self.design.compact_hidden_island_widgets.clear();
                        self.design.full_hidden_island_widgets.clear();
                        self.design.widget_settings = widgets::default_widget_settings();
                        self.confirm_widget_reset = false;
                    }
                    if ui.button("Отмена").clicked() {
                        self.confirm_widget_reset = false;
                    }
                }
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new("Сохранить конфигурацию").fill(accent)).clicked() {
                        self.island_tabs = Arc::new(Mutex::new(self.design.island_tabs.clone()));
                        self.settings_status = match self.persist_design_and_profile() {
                            Ok(()) => "Конфигурация острова сохранена".to_owned(),
                            Err(error) => format!("Ошибка сохранения: {error}"),
                        };
                    }
                });
            });
        });

        ui.add_space(12.0);
        glass_panel(ui, accent, 18, |ui| {
            ui.label(egui::RichText::new("VISUAL SYSTEM  /  ОФОРМЛЕНИЕ ОСТРОВА").size(10.0).strong().color(accent));
            ui.add_space(8.0);
            ui.label(egui::RichText::new("ГОТОВЫЕ ТЕМЫ").size(10.0).strong().color(secondary));
            let mut selected_preset = None;
            ui.horizontal_wrapped(|ui| {
                if ui.button("Системная").clicked() { selected_preset = Some(IslandPreset::SystemBlue); }
                if ui.button("Изумруд").clicked() { selected_preset = Some(IslandPreset::Emerald); }
                if ui.button("Фиолетовая").clicked() { selected_preset = Some(IslandPreset::Violet); }
                if ui.button("Графит").clicked() { selected_preset = Some(IslandPreset::Graphite); }
            });
            if let Some(preset) = selected_preset {
                apply_island_preset(&mut self.design, preset);
                apply_app_style(ui.ctx(), &self.design);
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Цвет акцента");
                let mut color = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
                if ui.color_edit_button_srgba(&mut color).changed() {
                    self.design.accent = [color.r(), color.g(), color.b()];
                    apply_app_style(ui.ctx(), &self.design);
                }
                ui.label(egui::RichText::new(format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b()))
                    .size(11.0).color(secondary));
            });
            ui.add_sized([ui.available_width(), 30.0], egui::Slider::new(&mut self.design.opacity, 0.0..=1.0).text("Непрозрачность фона").step_by(0.01));
            ui.add_sized([ui.available_width(), 30.0], egui::Slider::new(&mut self.design.glow, 0.0..=1.0).text("Свечение").step_by(0.01));
            ui.add_sized([ui.available_width(), 30.0], egui::Slider::new(&mut self.design.radius, 0.12..=0.36).text("Скругление").step_by(0.01));
            ui.add_sized([ui.available_width(), 30.0], egui::Slider::new(&mut self.design.border_strength, 0.0..=1.0).text("Выраженность рамки").step_by(0.01));
            ui.add_sized([ui.available_width(), 30.0], egui::Slider::new(&mut self.design.animation_intensity, 0.0..=1.0).text("Интенсивность анимации").step_by(0.01));
            ui.add_sized([ui.available_width(), 30.0], egui::Slider::new(&mut self.design.card_spacing, 4.0..=24.0).text("Расстояние между карточками").step_by(1.0));
            ui.add_sized([ui.available_width(), 30.0], egui::Slider::new(&mut self.design.island_scale, 0.8..=1.2).text("Масштаб острова").step_by(0.01));
            ui.horizontal_wrapped(|ui| {
                ui.label("Семейство шрифта");
                egui::ComboBox::from_id_salt("builder-font-family")
                    .selected_text(&self.design.font_family)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.design.font_family, "Стандартный".to_owned(), "Стандартный");
                        ui.selectable_value(&mut self.design.font_family, "Моноширинный".to_owned(), "Моноширинный");
                    });
            });
            ui.add_sized([ui.available_width(), 30.0], egui::Slider::new(&mut self.design.font_size, 11.0..=24.0).text("Размер шрифта").step_by(0.5));
            if ui.add(egui::Button::new("Применить и сохранить всё оформление").fill(accent)).clicked() {
                apply_app_style(ui.ctx(), &self.design);
                self.settings_status = match self.persist_design_and_profile() {
                    Ok(()) => "Оформление острова сохранено".to_owned(),
                    Err(error) => format!("Ошибка сохранения: {error}"),
                };
            }
            if !self.settings_status.is_empty() {
                ui.label(egui::RichText::new(&self.settings_status).size(11.0).color(Color32::from_rgb(145, 210, 170)));
            }
        });

        let current_design = serde_json::to_vec(&self.design).ok();
        if current_design != original_design && self.profile_preview_original.is_none() {
            #[cfg(windows)]
            {
                self.compact_widget_page = 0;
                self.full_widget_page = 0;
            }
            self.settings_status = match self.persist_design_and_profile() {
                Ok(()) => "Изменения конструктора автоматически сохранены".to_owned(),
                Err(error) => format!("Не удалось сохранить настройки: {error}"),
            };
        }
    }

    fn show_settings(&mut self, ui: &mut egui::Ui) {
        let update_repaint_ctx = ui.ctx().clone();
        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
        let dark = ui.visuals().dark_mode;
        let primary = if dark { Color32::from_rgb(245, 243, 255) } else { Color32::from_rgb(37, 32, 51) };
        let muted = if dark { Color32::from_rgb(154, 149, 174) } else { Color32::from_rgb(119, 113, 134) };
        page_header(ui, "PREFERENCES  /  PERSONALIZATION", "Настройки", "Настрой внешний вид, поведение и обновления приложения.", accent);
        let summary_columns = responsive_column_count(ui, 2, 380.0);
        ui.columns(summary_columns, |columns| {
            glass_panel(&mut columns[0], accent, 14, |ui| {
                ui.set_min_height(78.0);
                ui.horizontal(|ui| {
                    let (preview, _) = ui.allocate_exact_size(Vec2::new(42.0, 42.0), Sense::hover());
                    let preview_fill = if dark { Color32::from_rgb(35, 31, 51) } else { Color32::from_rgb(245, 242, 250) };
                    ui.painter().rect_filled(preview, CornerRadius::same(12), preview_fill);
                    ui.painter().rect_filled(egui::Rect::from_min_size(preview.min + Vec2::new(7.0, 8.0), Vec2::new(28.0, 5.0)), 3.0, accent);
                    ui.painter().rect_filled(egui::Rect::from_min_size(preview.min + Vec2::new(7.0, 19.0), Vec2::new(20.0, 4.0)), 2.0, muted);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("ТЕКУЩАЯ ТЕМА").size(8.0).strong().color(muted));
                        ui.label(egui::RichText::new(match self.design.theme_mode.as_str() { "light" => "Светлая", "dark" => "Тёмная", _ => "Системная" }).size(16.0).strong().color(primary));
                        ui.label(egui::RichText::new("OVERLORD UI").size(8.0).strong().color(accent));
                    });
                });
            });
            if summary_columns == 1 { columns[0].add_space(10.0); }
            let second_column = if summary_columns == 1 { 0 } else { 1 };
            glass_panel(&mut columns[second_column], accent, 14, |ui| {
                ui.set_min_height(78.0);
                ui.horizontal(|ui| {
                    let (swatch, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                    ui.painter().circle_filled(swatch.center(), 17.0, accent);
                    ui.painter().circle_stroke(swatch.center(), 17.0, Stroke::new(2.0, Color32::from_white_alpha(90)));
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("АКЦЕНТ OVERLORD").size(8.0).strong().color(muted));
                        ui.label(egui::RichText::new(format!("#{:02X}{:02X}{:02X}", self.design.accent[0], self.design.accent[1], self.design.accent[2])).size(13.0).strong().color(primary));
                        ui.label(egui::RichText::new("VIOLET IDENTITY").size(8.0).strong().color(accent));
                    });
                });
            });
        });
        ui.add_space(10.0);

        glass_panel(ui, accent, 18, |ui| {
            ui.label(egui::RichText::new("ТЕМА ПРИЛОЖЕНИЯ").size(10.0).strong().color(accent));
            ui.add_space(8.0);
            let previous_mode = self.design.theme_mode.clone();
            ui.horizontal_wrapped(|ui| {
                for (mode, label, glyph) in [("system", "Системная", "◐"), ("dark", "Тёмная", "☾"), ("light", "Светлая", "☼")] {
                    let selected = self.design.theme_mode == mode;
                    let idle_fill = if dark { Color32::from_rgb(40, 37, 57) } else { Color32::from_rgb(245, 242, 250) };
                    let idle_stroke = if dark { Color32::from_rgb(65, 59, 85) } else { Color32::from_rgb(226, 221, 237) };
                    let button = egui::Button::new(egui::RichText::new(format!("{glyph}  {label}")).strong()
                        .color(if selected { Color32::WHITE } else { primary }))
                        .fill(if selected { accent } else { idle_fill })
                        .stroke(Stroke::new(1.0, if selected { accent } else { idle_stroke }))
                        .corner_radius(CornerRadius::same(11));
                    if ui.add_sized([112.0, 42.0], button).clicked() {
                        self.design.theme_mode = mode.to_owned();
                    }
                }
            });
            if self.design.theme_mode != previous_mode {
                apply_app_style(ui.ctx(), &self.design);
                self.settings_status = match self.persist_design_and_profile() {
                    Ok(()) => "Тема приложения сохранена".to_owned(),
                    Err(error) => format!("Не удалось сохранить тему: {error}"),
                };
            }
            ui.label(egui::RichText::new("Системная тема учитывает параметр оформления приложений Windows.").size(11.0)
                .color(if ui.visuals().dark_mode { muted } else { muted }));
        });
        ui.add_space(12.0);

        ui.label(egui::RichText::new("Настройка внешнего вида острова перенесена в раздел «Конструктор острова».")
            .size(12.0).color(muted));
        ui.add_space(12.0);
        glass_panel(ui, accent, 18, |ui| {
            ui.label(egui::RichText::new("ПОВЕДЕНИЕ ПРИЛОЖЕНИЯ").size(10.0).strong().color(accent));
            ui.add_space(8.0);
            let mut autostart = self.autostart;
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Запускать приложение вместе с Windows").size(12.0));
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    overlord_switch(ui, &mut autostart, accent);
                });
            });
            if autostart != self.autostart {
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
            ui.label(egui::RichText::new("ПОГОДА").size(10.0).strong().color(accent));
            ui.add_space(8.0);
            ui.label("Город для погодного виджета");
            let apply_weather = egui::Button::new(egui::RichText::new("Применить и обновить").strong().color(Color32::WHITE))
                .fill(accent).stroke(Stroke::NONE).corner_radius(CornerRadius::same(9));
            let narrow_weather_form = ui.available_width() < 440.0;
            let mut apply_weather_requested = false;
            if narrow_weather_form {
                ui.add_sized([ui.available_width(), 38.0], egui::TextEdit::singleline(&mut self.weather_city_input)
                    .hint_text("Например, Ставрополь"));
                apply_weather_requested = ui.add_sized([ui.available_width(), 38.0], apply_weather).clicked();
            } else {
                ui.horizontal(|ui| {
                    ui.add_sized([ui.available_width() - 172.0, 38.0], egui::TextEdit::singleline(&mut self.weather_city_input)
                        .hint_text("Например, Ставрополь"));
                    apply_weather_requested = ui.add_sized([164.0, 38.0], apply_weather).clicked();
                });
            }
            if apply_weather_requested {
                let city = self.weather_city_input.trim().to_owned();
                self.design.weather_city = city.clone();
                let send_result = self.weather_commands.send(city);
                self.settings_status = match (send_result, self.persist_design_and_profile()) {
                    (Ok(()), Ok(())) => "Город сохранён. Погода обновляется в фоне.".to_owned(),
                    (Err(error), _) => format!("Не удалось передать запрос погоде: {error}"),
                    (_, Err(error)) => format!("Город применён, но настройки не сохранены: {error}"),
                };
            }
            ui.label("Данные: Open-Meteo · обновление каждые 30 минут. Запрос выполняется в фоновом потоке.");
        });

        ui.add_space(12.0);
        glass_panel(ui, accent, 18, |ui| {
            ui.label(egui::RichText::new("ОБНОВЛЕНИЯ").size(10.0).strong().color(accent));
            ui.add_space(8.0);
            let status = self.update_status.lock().map(|value| value.clone()).unwrap_or_else(|_| "Статус проверки недоступен".to_owned());
            ui.label(egui::RichText::new(status).size(11.0).color(muted));
            let check_updates = egui::Button::new(egui::RichText::new("↻  Проверить обновления").strong().color(Color32::WHITE))
                .fill(accent).stroke(Stroke::NONE).corner_radius(CornerRadius::same(10));
            if ui.add(check_updates).clicked() {
                if let Ok(mut value) = self.update_status.lock() {
                    *value = "Проверяю GitHub…".to_owned();
                }
                check_github_release(Arc::clone(&self.update_status), Arc::clone(&self.update_assets));
                self.settings_status = "Проверка обновлений запущена".to_owned();
            }
            let assets = self.update_assets.lock().ok().and_then(|value| value.clone());
            if let Some(info) = assets.filter(|info| info.update_available) {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(format!("Доступна версия {}", info.tag)).strong().color(Color32::from_rgb(64, 174, 133)));
                if let (Some(url), Some(checksums)) = (info.installer_url.clone(), info.checksums_url.clone()) {
                    let install = egui::Button::new(egui::RichText::new("Скачать и запустить установщик").strong().color(Color32::WHITE))
                        .fill(accent).stroke(Stroke::NONE).corner_radius(CornerRadius::same(9));
                    if ui.add(install).clicked() {
                        download_verified_update(url, "DynamicIslandRU-Setup-win-x64.exe", checksums, Arc::clone(&self.update_status), true, Arc::clone(&self.update_exit_requested), update_repaint_ctx.clone());
                    }
                } else {
                    ui.label("Установщик отсутствует в этом релизе.");
                }
                if let (Some(url), Some(checksums)) = (info.portable_url.clone(), info.checksums_url.clone()) {
                    let portable = egui::Button::new(egui::RichText::new("Скачать portable-обновление").strong().color(primary))
                        .fill(if dark { Color32::from_rgb(43, 39, 60) } else { Color32::from_rgb(245, 242, 250) })
                        .stroke(Stroke::new(1.0, if dark { Color32::from_rgb(68, 61, 88) } else { Color32::from_rgb(226, 221, 237) }))
                        .corner_radius(CornerRadius::same(9));
                    if ui.add(portable).clicked() {
                        download_verified_update(url, "DynamicIslandRU-Portable-win-x64.zip", checksums, Arc::clone(&self.update_status), false, Arc::clone(&self.update_exit_requested), update_repaint_ctx.clone());
                    }
                } else {
                    ui.label("Portable-архив отсутствует в этом релизе.");
                }
            }
            ui.add_space(8.0);
            ui.label("Токен GitHub (необязательно, хранится в защищённом хранилище Windows)");
            ui.add_sized([ui.available_width(), 40.0], egui::TextEdit::singleline(&mut self.github_token_input)
                .password(true).desired_width(f32::INFINITY).hint_text("Вставьте токен с доступом Contents: Read"));
            ui.horizontal(|ui| {
                let save_token = egui::Button::new(egui::RichText::new("Сохранить токен").strong().color(Color32::WHITE))
                    .fill(accent).stroke(Stroke::NONE).corner_radius(CornerRadius::same(9));
                if ui.add(save_token).clicked() {
                    self.settings_status = match save_github_token(&self.github_token_input) {
                        Ok(()) => {
                            self.github_token_input.clear();
                            "Токен GitHub сохранён в системном хранилище".to_owned()
                        }
                        Err(error) => format!("Не удалось сохранить токен: {error}"),
                    };
                }
                let delete_token = egui::Button::new(egui::RichText::new("Удалить токен").strong().color(muted))
                    .fill(if dark { Color32::from_rgb(44, 40, 61) } else { Color32::from_rgb(245, 242, 250) })
                    .stroke(Stroke::new(1.0, if dark { Color32::from_rgb(68, 61, 88) } else { Color32::from_rgb(226, 221, 237) }))
                    .corner_radius(CornerRadius::same(9));
                if ui.add(delete_token).clicked() {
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
            ui.label(egui::RichText::new("Dynamic Island RU").size(16.0).strong().color(primary));
            ui.label(egui::RichText::new("PROJECT OVERLORD").size(11.0).strong().color(accent));
            ui.label(format!("Версия: {}", APP_VERSION));
            ui.label("Владелец и автор проекта: Dem1seRem1se");
            ui.label("Основной ИИ-разработчик: Саныч (ChatGPT, GPT-6)");
            ui.label("Приглашённый консультант: Клодыч Лимитыч (Claude)");
            ui.hyperlink_to("Исходный код на GitHub", "https://github.com/Dem1seRem1se/DinamicIslandRU");
            ui.label("Лицензия: MIT");
        });

        if !self.settings_status.is_empty() {
            ui.add_space(10.0);
            ui.label(egui::RichText::new(&self.settings_status).size(11.0).color(Color32::from_rgb(126, 190, 156)));
        }
    }


}

impl eframe::App for DynamicIslandApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // eframe calls logic while the root window is hidden, allowing tray
        // menu commands to restore it without keeping an invisible UI frame alive.
        self.process_update_exit(ctx);
        self.process_tray_actions(ctx);
        self.poll_media_automation_event(ctx);
        #[cfg(windows)]
        self.poll_notification_access(ctx);
        #[cfg(windows)]
        self.poll_windows_notifications(ctx);
        #[cfg(windows)]
        self.advance_notification_toast(ctx);
        #[cfg(windows)]
        self.process_native_island_events(ctx);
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
                self.publish_automation_event(automation::AppEventKind::FocusCompleted, ctx);
            }
            ctx.request_repaint_after(Duration::from_millis(250));
        } else {
            self.focus_last_tick = now;
        }
        self.sync_media_artwork(ctx);
        #[cfg(windows)]
        self.sync_native_island(ctx);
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
        if close_requested {
            self.island_open.store(false, Ordering::SeqCst);
            #[cfg(windows)]
            if let Some(window) = self.native_island.as_ref() { window.hide(); }
        }
        self.sync_media_artwork(&ctx);
        let dark = ui.visuals().dark_mode;
        let shell_bg = if dark { Color32::from_rgb(16, 16, 26) } else { Color32::from_rgb(244, 243, 248) };
        let top_fill = if dark { Color32::from_rgba_unmultiplied(21, 20, 33, 248) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 252) };
        let side_fill = if dark { Color32::from_rgba_unmultiplied(21, 20, 33, 250) } else { Color32::from_rgba_unmultiplied(240, 238, 245, 252) };
        let content_fill = if dark { Color32::from_rgba_unmultiplied(16, 16, 26, 250) } else { Color32::from_rgba_unmultiplied(244, 243, 248, 252) };
        let primary_text = if dark { Color32::from_rgb(244, 241, 255) } else { Color32::from_rgb(37, 32, 51) };
        let muted_text = if dark { Color32::from_rgb(153, 149, 173) } else { Color32::from_rgb(119, 113, 134) };
        let compact_shell = ui.available_width() < 980.0;
        // Keep the main window opaque while using the selected app theme.
        ui.painter().rect_filled(ui.max_rect(), 0.0, shell_bg);
        egui::Panel::top("top_bar")
            .frame(
                egui::Frame::default()
                    .fill(top_fill)
                    .stroke(Stroke::new(1.0, if dark { Color32::from_white_alpha(24) } else { Color32::from_rgb(220, 224, 234) }))
                    .inner_margin(egui::Margin::symmetric(if compact_shell { 16 } else { 28 }, if compact_shell { 12 } else { 18 })),
            )
            .show(ui, |ui| {
                let narrow_topbar = ui.available_width() < 720.0;
                ui.horizontal(|ui| {
                    ui.horizontal(|ui| {
                        let accent = Color32::from_rgb(self.design.accent[0], self.design.accent[1], self.design.accent[2]);
                        let (mark, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                        ui.painter().circle_filled(mark.center(), 14.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if dark { 42 } else { 28 }));
                        ui.painter().text(mark.center(), Align2::CENTER_CENTER, "◈", FontId::proportional(19.0), accent);
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new("DYNAMIC ISLAND RU  /  OVERLORD")
                                    .size(9.0)
                                    .strong()
                                    .color(accent),
                            );
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&self.active_page)
                                        .size(if narrow_topbar { 17.0 } else { 22.0 })
                                        .strong()
                                        .color(primary_text),
                                ).truncate(),
                            );
                        });
                    });
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        let clock_format = if narrow_topbar { "%H:%M" } else { "%d.%m.%Y · %H:%M" };
                        ui.label(
                            egui::RichText::new(Local::now().format(clock_format).to_string())
                                .size(if narrow_topbar { 11.0 } else { 13.0 })
                                .color(muted_text),
                        );
                        if !narrow_topbar {
                            ui.add_space(12.0);
                            ui.label(
                                egui::RichText::new(APP_VERSION)
                                    .size(11.0)
                                    .color(muted_text),
                            );
                        }
                    });
                });
            });

        egui::Panel::left("navigation")
            .exact_size(if compact_shell { 184.0 } else { 220.0 })
            .resizable(false)
            .frame(
                egui::Frame::default()
                    .fill(side_fill)
                    .stroke(Stroke::new(1.0, if dark { Color32::from_white_alpha(28) } else { Color32::from_rgb(222, 226, 235) }))
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ui, |ui| self.show_sidebar(ui));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(content_fill)
                    .inner_margin(egui::Margin::same(if compact_shell { 18 } else { 28 })),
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
                        } else if self.active_page == "Уведомления" {
                            self.show_notifications(ui);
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
                        } else if self.active_page == "Автоматизация" {
                            self.show_automations(ui);
                        } else if self.active_page == "Обратная связь" {
                            self.show_feedback(ui);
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
        #[cfg(windows)]
        {
            self.process_native_island_events(&ctx);
            self.sync_native_island(&ctx);
            if self.hide_root_after_island_open && self.native_island.is_some() && self.native_island_status.starts_with("Нативный") {
                self.hide_root_after_island_open = false;
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            }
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

    #[cfg(windows)]
    fn native_add_text(
        snapshot: &mut native_window::NativeIslandSnapshot,
        text: impl Into<String>,
        x: f32, y: f32, width: f32, height: f32,
        size: f32, color: [u8; 4], bold: bool, monospace: bool,
    ) {
        let text = text.into();
        let text = if width >= 48.0 && height >= 14.0 {
            let effective_size = size * snapshot.font_scale.max(0.7);
            let glyph_factor = if bold { 0.56 } else { 0.52 };
            let max_chars = ((width.max(1.0) - 2.0) / (effective_size.max(1.0) * glyph_factor))
                .floor()
                .max(1.0) as usize;
            let mut chars = text.chars();
            let mut fitted = chars.by_ref().take(max_chars).collect::<String>();
            if chars.next().is_some() {
                while fitted.chars().count() >= max_chars { fitted.pop(); }
                fitted.push('\u{2026}');
            }
            fitted
        } else {
            text
        };
        snapshot.text_runs.push(native_renderer::TextRun {
            text, x, y, width, height, font_size: size,
            color, bold, monospace,
        });
    }

    #[cfg(windows)]
    fn native_add_shape(
        snapshot: &mut native_window::NativeIslandSnapshot,
        x: f32, y: f32, width: f32, height: f32, radius: f32,
        fill: [u8; 4], stroke: [u8; 4],
    ) {
        snapshot.shapes.push(native_renderer::DrawRect {
            x, y, width, height, radius, fill, stroke, stroke_width: 1.0,
        });
    }

    #[cfg(windows)]
    fn native_add_hit(
        snapshot: &mut native_window::NativeIslandSnapshot,
        x: f32, y: f32, width: f32, height: f32,
        action: native_window::NativeIslandAction,
    ) {
        snapshot.hit_targets.push(native_window::HitTarget { x, y, width, height, action });
    }

    #[cfg(windows)]
    fn build_native_island_snapshot(&self) -> native_window::NativeIslandSnapshot {
        use native_window::{NativeIslandAction as Action, NativeIslandMode as Mode};

        let mode = self.native_mode;
        let media = self.media_snapshot.lock().map(|value| value.clone()).unwrap_or_default();
        let mut snapshot = native_window::NativeIslandSnapshot::default();
        snapshot.visible = self.island_open.load(Ordering::SeqCst);
        snapshot.position = self.island_position.lock().ok().and_then(|position| {
            position.as_ref().map(|value| [value[0] as i32, value[1] as i32])
        });
        snapshot.mode = mode;
        snapshot.ui_scale = self.design.island_scale.clamp(0.8, 1.2);
        snapshot.font_scale = (self.design.font_size / 13.0).clamp(0.7, 1.5);
        snapshot.force_monospace = self.design.font_family == "Моноширинный";
        snapshot.glass = native_renderer::GlassStyle {
            accent: self.design.accent,
            opacity: self.design.opacity.clamp(0.0, 1.0),
            glow: self.design.glow.clamp(0.0, 1.0),
            radius: (self.design.radius.clamp(0.12, 0.36) * 100.0).clamp(8.0, 170.0),
            border_strength: self.design.border_strength.clamp(0.0, 1.0),
            animation_intensity: self.design.animation_intensity.clamp(0.0, 1.0),
            light_theme: resolved_light_theme(&self.design.theme_mode),
        };

        let light_theme = resolved_light_theme(&self.design.theme_mode);
        let main = if light_theme { [39, 34, 52, 255] } else { [244, 247, 252, 255] };
        let muted = if light_theme { [111, 103, 128, 230] } else { [190, 199, 215, 225] };
        let accent = self.design.accent;
        let accent_rgba = [accent[0], accent[1], accent[2], 255];
        let control_fill = if light_theme { [255, 255, 255, 220] } else { [255, 255, 255, 18] };
        let control_stroke = if light_theme { [210, 202, 226, 190] } else { [255, 255, 255, 42] };
        let control_active = [accent[0], accent[1], accent[2], if light_theme { 42 } else { 58 }];
        let warm = [255, 156, 92];
        let now = Local::now();
        let clock = now.format("%H:%M").to_string();
        let date = russian_short_date();
        let today = now.format("%Y-%m-%d").to_string();
        let mut upcoming_events: Vec<&CalendarEvent> = self.data.calendar_events.iter()
            .filter(|event| calendar_event_is_upcoming(event, now.naive_local()))
            .collect();
        upcoming_events.sort_by(|a, b| (&a.date, &a.time).cmp(&(&b.date, &b.time)));
        let next_event = upcoming_events.first().copied();
        let next_event_title = next_event.map(|event| event.title.as_str()).unwrap_or("Нет событий");
        let next_event_date = next_event
            .and_then(|event| chrono::NaiveDate::parse_from_str(&event.date, "%Y-%m-%d").ok())
            .map(|date| date.format("%d.%m").to_string())
            .unwrap_or_else(|| "—".to_owned());
        let next_event_time = next_event.map(|event| event.time.as_str()).unwrap_or("—");
        let upcoming_event_count = upcoming_events.len();
        let monitor = self.system_snapshot.lock().map(|value| value.clone()).unwrap_or_default();
        let system_cpu = monitor.cpu_usage_percent.map(|value| format!("{value:.0}%")).unwrap_or_else(|| "Недоступно".to_owned());
        let system_memory = if monitor.total_memory_bytes > 0 {
            format!("{:.1} / {:.1} ГБ", monitor.used_memory_bytes as f64 / 1_073_741_824.0, monitor.total_memory_bytes as f64 / 1_073_741_824.0)
        } else { "Недоступно".to_owned() };
        let system_gpu = monitor.gpu_usage_percent
            .map(|value| format!("{value:.0}%"))
            .unwrap_or_else(|| "Нет данных".to_owned());
        let system_temperature = monitor.max_sensor_temperature_c.map(|value| format!("{value:.0} °C")).unwrap_or_else(|| "Недоступно".to_owned());
        let system_gpu_temperature = monitor.gpu_temperature_c.map(|value| format!("{value:.0} °C")).unwrap_or_else(|| "—".to_owned());
        let network_status = match monitor.internet_connected {
            Some(true) => format!("Подключено · {} адапт.", monitor.network_interfaces),
            Some(false) => format!("Нет связи · {} адапт.", monitor.network_interfaces),
            None if monitor.network_interfaces > 0 => format!("Адаптеры · {}", monitor.network_interfaces),
            None => "Сеть недоступна".to_owned(),
        };
        let network_download = format_network_rate(monitor.download_bytes_per_sec);
        let network_upload = format_network_rate(monitor.upload_bytes_per_sec);
        let weather = self.weather_snapshot.lock().map(|value| value.clone()).unwrap_or_default();
        let weather_city = weather.city;
        let weather_condition = weather.condition;
        let weather_temperature = weather.temperature;
        let next_task = self.data.tasks.iter().find(|task| !task.completed);
        let completed = self.data.tasks.iter().filter(|task| task.completed).count();
        let remaining = format_duration(self.focus_remaining_secs.ceil().max(0.0) as u64);
        let next_task_title = next_task.map(|task| task.title.as_str()).unwrap_or("Свободно");
        let widget_data = widgets::WidgetDataSnapshot {
            next_task: next_task_title,
            completed_tasks: completed,
            total_tasks: self.data.tasks.len(),
            has_media_session: media.has_session,
            media_title: &media.title,
            media_artist: &media.artist,
            media_source_app: &media.source_app,
            media_is_playing: media.is_playing,
            focus_remaining: &remaining,
            focus_running: self.focus_running,
                        next_event_title,
            next_event_date: &next_event_date,
            next_event_time,
            upcoming_events: upcoming_event_count,
            system_cpu: &system_cpu,
            system_memory: &system_memory,
            system_gpu: &system_gpu,
            system_temperature: &system_temperature,
            system_gpu_temperature: &system_gpu_temperature,
            network_status: &network_status,
            network_download: &network_download,
            network_upload: &network_upload,
            weather_city: &weather_city,
            weather_condition: &weather_condition,
            weather_temperature: &weather_temperature,
        };
        let selected_tab = self.island_tab_state.lock().map(|value| value.clone()).unwrap_or_else(|_| "Обзор".to_owned());

        match mode {
            Mode::Minimal => {
                Self::native_add_text(&mut snapshot, clock, 18.0, 10.0, 72.0, 28.0,
                    18.0, main, true, true);
                let indicator = if media.has_session && media.is_playing { accent }
                    else if self.focus_running { warm } else { [145, 153, 170] };
                Self::native_add_shape(&mut snapshot, 100.0, 16.0, 15.0, 15.0, 8.0,
                    [indicator[0], indicator[1], indicator[2], 42], [indicator[0], indicator[1], indicator[2], 0]);
                Self::native_add_shape(&mut snapshot, 104.0, 20.0, 7.0, 7.0, 4.0,
                    [indicator[0], indicator[1], indicator[2], 255], [indicator[0], indicator[1], indicator[2], 0]);
                if media.has_session {
                    Self::native_add_text(&mut snapshot, "♫", 123.0, 11.0, 24.0, 24.0, 18.0, muted, true, false);
                }
                Self::native_add_text(&mut snapshot, "···", 151.0, 9.0, 28.0, 28.0, 18.0, main, true, false);
                Self::native_add_hit(&mut snapshot, 145.0, 4.0, 40.0, 40.0, Action::SetMode(Mode::Compact));
            }
            Mode::Compact | Mode::CompactExpanded => {
                // Floating control capsules keep the header tactile without adding visual clutter.
                for (x, width) in [(270.0, 32.0), (304.0, 26.0), (408.0, 30.0)] {
                    Self::native_add_shape(&mut snapshot, x, 2.0, width, 30.0, 9.0, control_fill, control_stroke);
                }
                Self::native_add_shape(&mut snapshot, 438.0, 2.0, 22.0, 30.0, 9.0, control_active, control_stroke);
                Self::native_add_text(&mut snapshot, date, 16.0, 8.0, 110.0, 20.0, 11.0, muted, true, false);
                // Keep a narrow, centered clock lane clear of both control clusters.
                Self::native_add_text(&mut snapshot, clock, 346.0, 7.0, 50.0, 24.0, 15.0, main, true, true);
                Self::native_add_text(&mut snapshot, "↩", 274.0, 5.0, 24.0, 28.0, 17.0, main, true, false);
                Self::native_add_hit(&mut snapshot, 270.0, 2.0, 32.0, 30.0, Action::ReturnToApp);
                Self::native_add_text(&mut snapshot, "—", 308.0, 5.0, 18.0, 28.0, 16.0, main, true, false);
                Self::native_add_hit(&mut snapshot, 304.0, 2.0, 26.0, 30.0, Action::SetMode(Mode::Minimal));
                Self::native_add_text(&mut snapshot, "↗", 412.0, 5.0, 24.0, 28.0, 18.0, main, true, false);
                Self::native_add_hit(&mut snapshot, 408.0, 2.0, 30.0, 30.0, Action::SetMode(Mode::Full));
                let next_mode = if mode == Mode::CompactExpanded { Mode::Compact } else { Mode::CompactExpanded };
                Self::native_add_text(&mut snapshot, if mode == Mode::CompactExpanded { "⌃" } else { "⌄" },
                    442.0, 5.0, 18.0, 28.0, 17.0, main, true, false);
                Self::native_add_hit(&mut snapshot, 438.0, 2.0, 22.0, 30.0, Action::SetMode(next_mode));
                let widgets = widgets::visible_widget_ids(&self.design.island_widgets, &self.design.hidden_island_widgets,
                    &self.design.compact_hidden_island_widgets);
                const COMPACT_PAGE_SIZE: usize = 3;
                let (page_start, page_end) = widget_page_bounds(widgets.len(), self.compact_widget_page, COMPACT_PAGE_SIZE);
                let page_count = (widgets.len() + COMPACT_PAGE_SIZE - 1) / COMPACT_PAGE_SIZE;
                let page = if page_count == 0 { 0 } else { self.compact_widget_page.min(page_count - 1) };
                if page_count > 1 {
                    Self::native_add_text(&mut snapshot, "‹", 208.0, 5.0, 20.0, 28.0, 17.0, main, true, false);
                    Self::native_add_hit(&mut snapshot, 204.0, 2.0, 24.0, 30.0, Action::WidgetPage(Mode::Compact, -1));
                    Self::native_add_text(&mut snapshot, "›", 234.0, 5.0, 20.0, 28.0, 17.0, main, true, false);
                    Self::native_add_hit(&mut snapshot, 230.0, 2.0, 24.0, 30.0, Action::WidgetPage(Mode::Compact, 1));
                    Self::native_add_text(&mut snapshot, format!("{}/{}", page + 1, page_count), 257.0, 8.0, 26.0, 20.0, 9.0, muted, false, true);
                }
                let visible_page = &widgets[page_start..page_end];
                let gap = island_card_gap(self.design.card_spacing);
                let widths = weighted_card_widths(visible_page, 432.0, gap);
                let mut x = 14.0;
                for (index, widget) in visible_page.iter().enumerate() {
                    let width = widths.get(index).copied().unwrap_or(1.0);
                    let color = widgets::widget_definition(widget).map(|definition| definition.accent).unwrap_or(accent);
                    let card_height = if widget == "music" { 58.0 } else { 52.0 };
                    Self::native_add_shape(&mut snapshot, x, 34.0, width, card_height, 14.0,
                        [color[0], color[1], color[2], 48], [color[0], color[1], color[2], 88]);
                    Self::native_add_shape(&mut snapshot, x + 12.0, 35.0, (width - 24.0).min(42.0), 2.0, 1.0,
                        [color[0], color[1], color[2], 135], [color[0], color[1], color[2], 0]);
                    Self::native_add_shape(&mut snapshot, x + 1.0, 44.0, 3.0, 30.0, 1.5,
                        [color[0], color[1], color[2], 190], [color[0], color[1], color[2], 0]);
                    let widget_options = self.design.widget_settings.get(widget).cloned().unwrap_or_default();
                    match widgets::widget_content(widget, &widget_data) {
                        Some(widgets::WidgetContent::Tasks { next_task, .. }) => {
                            if widget_options.show_title {
                                Self::native_add_text(&mut snapshot, "ЗАДАЧА", x + 10.0, 39.0, width - 18.0, 13.0, 9.0, muted, true, false);
                            }
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot, next_task, x + 10.0, 55.0, width - 18.0, 23.0, 11.0, main, true, false);
                            }
                        }
                        Some(widgets::WidgetContent::Music { has_session, title, artist, is_playing, .. }) => {
                            if let Some(base) = self.native_artwork.as_ref() {
                                let mut art = (**base).clone();
                                art.x = x + 10.0; art.y = 46.0; art.size = 26.0;
                                snapshot.artwork = Some(art);
                            }
                            Self::native_add_text(&mut snapshot,
                                if has_session && !title.is_empty() { title } else { "Музыка не играет" },
                                x + 42.0, 38.0, (width - 52.0).max(8.0), 15.0, 9.5, main, true, false);
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot,
                                    if has_session && !artist.is_empty() { artist } else { "Ожидание" },
                                    x + 42.0, 51.0, (width - 52.0).max(8.0), 11.0, 7.5, muted, false, false);
                            }
                            if has_session {
                                let time_label = format!(
                                    "{} / {}",
                                    format_media_time(media.position_secs),
                                    format_media_time(media.duration_secs),
                                );
                                Self::native_add_text(&mut snapshot, time_label,
                                    x + 42.0, 61.0, (width - 52.0).max(8.0), 10.0, 7.0, muted, false, true);

                                // Keep transport controls inside the music card at every compact width.
                                // The previous fixed offsets could push Next beyond a narrow card and
                                // leave its hit target partly outside the visible control group.
                                let control_gap = 3.0;
                                let control_width = ((width - 20.0 - control_gap * 2.0) / 3.0).max(18.0);
                                let group_width = control_width * 3.0 + control_gap * 2.0;
                                let group_start = x + ((width - group_width) * 0.5).max(0.0);
                                for (index, (label, action)) in [
                                    ("|◀", Action::PreviousTrack),
                                    (if is_playing { "Ⅱ" } else { "▶" }, Action::TogglePlayback),
                                    ("▶|", Action::NextTrack),
                                ].into_iter().enumerate() {
                                    let active_control = label == (if is_playing { "Ⅱ" } else { "▶" });
                                    let control_x = group_start + index as f32 * (control_width + control_gap);
                                    Self::native_add_shape(&mut snapshot, control_x, 72.0, control_width, 17.0, 7.0,
                                        if active_control { control_active } else { control_fill },
                                        control_stroke);
                                    let glyph_width = control_width.min(18.0);
                                    Self::native_add_text(&mut snapshot, label,
                                        control_x + (control_width - glyph_width) * 0.5, 72.0,
                                        glyph_width, 17.0, 9.0, main, true, true);
                                    Self::native_add_hit(&mut snapshot, control_x - 1.0, 70.0,
                                        control_width + 2.0, 21.0, action);
                                }
                            }
                        }
                        Some(widgets::WidgetContent::Focus { remaining, running }) => {
                            if widget_options.show_title {
                                Self::native_add_text(&mut snapshot, "ФОКУС", x + 10.0, 39.0, width - 18.0, 13.0, 9.0, muted, true, false);
                            }
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot, remaining, x + 10.0, 55.0, width - 45.0, 24.0, 14.0, main, true, true);
                            }
                            Self::native_add_text(&mut snapshot, if running { "Ⅱ" } else { "▶" },
                                x + width - 30.0, 55.0, 22.0, 22.0, 14.0, main, true, false);
                            Self::native_add_hit(&mut snapshot, x + width - 36.0, 50.0, 34.0, 30.0, Action::FocusToggle);
                        }
                                                Some(widgets::WidgetContent::Events { next_title, next_date, next_time, upcoming }) => {
                            if widget_options.show_title {
                                Self::native_add_text(&mut snapshot, "СОБЫТИЯ", x + 9.0, 39.0, width - 16.0, 12.0, 8.5, muted, true, false);
                            }
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot, next_title, x + 9.0, 53.0, width - 16.0, 17.0, 9.5, main, true, false);
                                Self::native_add_text(&mut snapshot, if upcoming > 0 { format!("{next_date} · {next_time}") } else { "Нет планов".to_owned() },
                                    x + 9.0, 69.0, width - 16.0, 13.0, 8.0, muted, false, false);
                            }
                        }
                        Some(widgets::WidgetContent::System { cpu, memory, gpu, gpu_temperature, .. }) => {
                            if widget_options.show_title { Self::native_add_text(&mut snapshot, "СИСТЕМА", x + 9.0, 39.0, width - 16.0, 12.0, 8.5, muted, true, false); }
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot, format!("CPU {cpu} · GPU {gpu}"), x + 9.0, 53.0, width - 16.0, 16.0, 7.6, main, true, false);
                                let gpu_temp = gpu_temperature.strip_suffix(" °C").unwrap_or(gpu_temperature);
                                Self::native_add_text(&mut snapshot, format!("RAM {memory} · {gpu_temp}°"), x + 9.0, 69.0, width - 16.0, 13.0, 7.2, muted, false, false);
                            }
                        }
                        Some(widgets::WidgetContent::Network { download, upload, .. }) => {
                            if widget_options.show_title { Self::native_add_text(&mut snapshot, "СЕТЬ", x + 9.0, 39.0, width - 16.0, 12.0, 8.5, muted, true, false); }
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot, format!("↓ {download}"), x + 9.0, 53.0, width - 16.0, 16.0, 9.0, main, true, false);
                                Self::native_add_text(&mut snapshot, format!("↑ {upload}"), x + 9.0, 69.0, width - 16.0, 13.0, 8.0, muted, false, false);
                            }
                        }
                        Some(widgets::WidgetContent::Weather { city, condition, temperature }) => {
                            if widget_options.show_title { Self::native_add_text(&mut snapshot, city, x + 9.0, 39.0, width - 16.0, 12.0, 8.5, muted, true, false); }
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot, temperature, x + 9.0, 53.0, width - 16.0, 17.0, 12.0, main, true, false);
                                Self::native_add_text(&mut snapshot, condition, x + 9.0, 69.0, width - 16.0, 13.0, 8.0, muted, false, false);
                            }
                        }
                        None => {}
                    }
                    x += width + gap;
                }
                if mode == Mode::CompactExpanded {
                    let tabs = self.island_tabs.lock().map(|value| value.clone()).unwrap_or_else(|_| vec!["Обзор".to_owned()]);
                    let visible_tab_count = tabs.len().min(4);
                    let tab_width = if visible_tab_count == 0 { 0.0 }
                        else { ((432.0 - 24.0 - visible_tab_count as f32 * 5.0) / visible_tab_count as f32).clamp(58.0, 108.0) };
                    let mut tab_x = 14.0;
                    for tab in tabs.iter().take(visible_tab_count) {
                        let selected = selected_tab == *tab;
                        if selected {
                            Self::native_add_shape(&mut snapshot, tab_x, 96.0, tab_width, 26.0, 13.0,
                                [accent[0], accent[1], accent[2], 64], [accent[0], accent[1], accent[2], 110]);
                        }
                        Self::native_add_text(&mut snapshot, tab.clone(), tab_x + 8.0, 101.0, tab_width - 28.0, 18.0,
                            10.5, if selected { main } else { muted }, selected, false);
                        Self::native_add_hit(&mut snapshot, tab_x, 94.0, tab_width - 18.0, 30.0, Action::SelectTab(tab.clone()));
                        if selected && tabs.len() > 1 {
                            Self::native_add_text(&mut snapshot, "×", tab_x + tab_width - 19.0, 100.0, 15.0, 18.0, 11.0, muted, true, false);
                            Self::native_add_hit(&mut snapshot, tab_x + tab_width - 21.0, 94.0, 20.0, 30.0, Action::RemoveTab(tab.clone()));
                        }
                        tab_x += tab_width + 5.0;
                    }
                    Self::native_add_text(&mut snapshot, "+", tab_x + 2.0, 100.0, 18.0, 18.0, 15.0, accent_rgba, true, false);
                    Self::native_add_hit(&mut snapshot, tab_x, 94.0, 24.0, 30.0, Action::AddTab);
                    self.native_add_selected_tab_content(&mut snapshot, &media, 134.0, 430.0, &main, &muted);
                }
            }
            Mode::Full => {
                // Keep the entire control cluster inside the safe area of the rounded right edge.
                for x in [566.0, 594.0] {
                    Self::native_add_shape(&mut snapshot, x, 4.0, 24.0, 32.0, 10.0, control_fill, control_stroke);
                }
                Self::native_add_shape(&mut snapshot, 622.0, 4.0, 24.0, 32.0, 10.0, control_active, control_stroke);
                Self::native_add_text(&mut snapshot, date, 18.0, 11.0, 130.0, 22.0, 12.0, muted, true, false);
                // The clock lane ends before the first control; keep a clear gap between them.
                Self::native_add_text(&mut snapshot, clock, 506.0, 8.0, 56.0, 27.0, 16.0, main, true, true);
                Self::native_add_text(&mut snapshot, "↩", 569.0, 7.0, 18.0, 28.0, 17.0, main, true, false);
                Self::native_add_hit(&mut snapshot, 566.0, 4.0, 24.0, 32.0, Action::ReturnToApp);
                Self::native_add_text(&mut snapshot, "▱", 597.0, 7.0, 18.0, 28.0, 15.0, main, true, false);
                Self::native_add_hit(&mut snapshot, 594.0, 4.0, 24.0, 32.0, Action::SetMode(Mode::Compact));
                Self::native_add_text(&mut snapshot, "—", 625.0, 7.0, 18.0, 28.0, 15.0, main, true, false);
                Self::native_add_hit(&mut snapshot, 622.0, 4.0, 24.0, 32.0, Action::SetMode(Mode::Minimal));

                let widgets = widgets::visible_widget_ids(&self.design.island_widgets, &self.design.hidden_island_widgets,
                    &self.design.full_hidden_island_widgets);
                const FULL_PAGE_SIZE: usize = 4;
                let (page_start, page_end) = widget_page_bounds(widgets.len(), self.full_widget_page, FULL_PAGE_SIZE);
                let page_count = (widgets.len() + FULL_PAGE_SIZE - 1) / FULL_PAGE_SIZE;
                let page = if page_count == 0 { 0 } else { self.full_widget_page.min(page_count - 1) };
                if page_count > 1 {
                    Self::native_add_text(&mut snapshot, "‹", 426.0, 7.0, 20.0, 28.0, 17.0, main, true, false);
                    Self::native_add_hit(&mut snapshot, 422.0, 4.0, 24.0, 32.0, Action::WidgetPage(Mode::Full, -1));
                    Self::native_add_text(&mut snapshot, "›", 452.0, 7.0, 20.0, 28.0, 17.0, main, true, false);
                    Self::native_add_hit(&mut snapshot, 448.0, 4.0, 24.0, 32.0, Action::WidgetPage(Mode::Full, 1));
                    Self::native_add_text(&mut snapshot, format!("{}/{}", page + 1, page_count), 477.0, 10.0, 30.0, 20.0, 9.0, muted, false, true);
                }
                let visible_page = &widgets[page_start..page_end];
                let gap = island_card_gap(self.design.card_spacing);
                let widths = weighted_card_widths(visible_page, 624.0, gap);
                let mut x = 18.0;
                for (index, widget) in visible_page.iter().enumerate() {
                    let width = widths.get(index).copied().unwrap_or(1.0);
                    let color = widgets::widget_definition(widget).map(|definition| definition.accent).unwrap_or(accent);
                    Self::native_add_shape(&mut snapshot, x, 46.0, width, 116.0, 20.0,
                        [color[0], color[1], color[2], if light_theme { 242 } else { 246 }],
                        [color[0], color[1], color[2], if light_theme { 62 } else { 78 }]);
                    Self::native_add_shape(&mut snapshot, x + 14.0, 47.0, (width - 28.0).min(54.0), 2.0, 1.0,
                        [color[0], color[1], color[2], 145], [color[0], color[1], color[2], 0]);
                    Self::native_add_shape(&mut snapshot, x + 1.0, 62.0, 3.0, 78.0, 1.5,
                        [color[0], color[1], color[2], 180], [color[0], color[1], color[2], 0]);
                    let widget_options = self.design.widget_settings.get(widget).cloned().unwrap_or_default();
                    match widgets::widget_content(widget, &widget_data) {
                        Some(widgets::WidgetContent::Tasks { next_task, completed, total }) => {
                            if widget_options.show_title {
                                Self::native_add_text(&mut snapshot, "ЗАДАЧИ", x + 14.0, 55.0, width - 28.0, 18.0, 10.0, muted, true, false);
                            }
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot, next_task,
                                    x + 14.0, 78.0, width - 28.0, 30.0, 13.0, main, true, false);
                                Self::native_add_text(&mut snapshot, format!("Выполнено {completed} из {total}"),
                                    x + 14.0, 130.0, width - 28.0, 18.0, 11.0, muted, false, false);
                            }
                        }
                        Some(widgets::WidgetContent::Music { has_session, title, artist, source_app, is_playing }) => {
                            if widget_options.show_title {
                                Self::native_add_text(&mut snapshot, "МУЗЫКА", x + 14.0, 55.0, width - 28.0, 18.0, 10.0, muted, true, false);
                            }
                            if let Some(base) = self.native_artwork.as_ref() {
                                let mut art = (**base).clone();
                                art.x = x + 14.0; art.y = 76.0; art.size = 38.0;
                                snapshot.artwork = Some(art);
                            }
                            Self::native_add_text(&mut snapshot,
                                if has_session && !title.is_empty() { title } else { "Нет воспроизведения" },
                                x + 60.0, 76.0, width - 74.0, 28.0, 12.0, main, true, false);
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot,
                                    if has_session && !artist.is_empty() { artist }
                                    else if has_session { source_app } else { "Запустите музыку" },
                                    x + 60.0, 104.0, width - 74.0, 18.0, 10.0, muted, false, false);
                            }
                            if has_session {
                                let control_y = 126.0;
                                // Fit all three transport controls to the card without overlap.
                                let control_gap = 4.0;
                                let control_width = ((width - 24.0 - control_gap * 2.0) / 3.0).clamp(22.0, 42.0);
                                let group_width = control_width * 3.0 + control_gap * 2.0;
                                let group_start = (width - group_width).max(0.0) * 0.5;
                                for (index, (label, action)) in [
                                    ("|◀", Action::PreviousTrack),
                                    (if is_playing { "Ⅱ" } else { "▶" }, Action::TogglePlayback),
                                    ("▶|", Action::NextTrack),
                                ].into_iter().enumerate() {
                                    let active_control = label == (if is_playing { "Ⅱ" } else { "▶" });
                                    let control_x = x + group_start + index as f32 * (control_width + control_gap);
                                    Self::native_add_shape(&mut snapshot, control_x, control_y - 3.0, control_width, 28.0, 9.0,
                                        if active_control { control_active } else { control_fill },
                                        control_stroke);
                                    // Use a narrow glyph box centered on the capsule; a full-width
                                    // left-aligned text layout made Play/Pause look shifted.
                                    let glyph_width = 16.0_f32.min(control_width - 4.0).max(10.0);
                                    let glyph_x = control_x + (control_width - glyph_width) * 0.5;
                                    Self::native_add_text(&mut snapshot, label, glyph_x, control_y - 1.0,
                                        glyph_width, 24.0, if control_width < 30.0 { 11.0 } else { 14.0 }, main, true, true);
                                    Self::native_add_hit(&mut snapshot, control_x, control_y - 3.0, control_width, 28.0, action);
                                }
                            }
                        }
                        Some(widgets::WidgetContent::Focus { remaining, running }) => {
                            if widget_options.show_title {
                                Self::native_add_text(&mut snapshot, "ФОКУС", x + 14.0, 64.0, width - 28.0, 18.0, 10.0, muted, true, false);
                            }
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot, remaining, x + 14.0, 78.0, width - 28.0, 32.0, 22.0, main, true, true);
                                Self::native_add_text(&mut snapshot, if running { "В работе" } else { "Не запущен" },
                                    x + 14.0, 111.0, width - 28.0, 16.0, 10.0, muted, false, false);
                            }
                            let button_gap = 6.0;
                            let button_width = ((width - 20.0 - button_gap) * 0.5).clamp(28.0, 76.0);
                            let group_width = button_width * 2.0 + button_gap;
                            let group_start = (width - group_width).max(0.0) * 0.5;
                            let first_button_x = x + group_start;
                            let second_button_x = first_button_x + button_width + button_gap;
                            Self::native_add_shape(&mut snapshot, first_button_x, 130.0, button_width, 30.0, 10.0, control_active, control_stroke);
                            Self::native_add_shape(&mut snapshot, second_button_x, 130.0, button_width, 30.0, 10.0, control_fill, control_stroke);
                            let toggle_label = if button_width < 48.0 { if running { "Ⅱ" } else { "▶" } }
                                else if running { "Ⅱ Пауза" } else { "▶ Старт" };
                            let reset_label = if button_width < 48.0 { "↺" } else { "↺ Сброс" };
                            Self::native_add_text(&mut snapshot, toggle_label,
                                first_button_x + 3.0, 136.0, button_width - 6.0, 20.0, 11.0, main, true, true);
                            Self::native_add_hit(&mut snapshot, first_button_x, 130.0, button_width, 30.0, Action::FocusToggle);
                            Self::native_add_text(&mut snapshot, reset_label, second_button_x + 3.0, 136.0,
                                button_width - 6.0, 20.0, 10.0, muted, false, true);
                            Self::native_add_hit(&mut snapshot, second_button_x, 130.0, button_width, 30.0, Action::FocusReset);
                        }
                                                Some(widgets::WidgetContent::Events { next_title, next_date, next_time, upcoming }) => {
                            if widget_options.show_title {
                                Self::native_add_text(&mut snapshot, "ПЛАНИРУЕМЫЕ СОБЫТИЯ", x + 14.0, 55.0, width - 28.0, 18.0, 10.0, muted, true, false);
                            }
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot, next_title, x + 14.0, 80.0, width - 28.0, 24.0, 13.0, main, true, false);
                                let detail = if upcoming > 0 { format!("{next_date} · {next_time}") } else { "Нет запланированных событий".to_owned() };
                                Self::native_add_text(&mut snapshot, detail, x + 14.0, 119.0, width - 28.0, 18.0, 10.5, muted, false, false);
                            }
                        }
                        Some(widgets::WidgetContent::System { cpu, memory, gpu, temperature, gpu_temperature }) => {
                            if widget_options.show_title { Self::native_add_text(&mut snapshot, "СИСТЕМА", x + 14.0, 55.0, width - 28.0, 18.0, 10.0, muted, true, false); }
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot, format!("CPU {cpu}  |  GPU {gpu}"), x + 14.0, 80.0, width - 28.0, 22.0, 12.0, main, true, false);
                                Self::native_add_text(&mut snapshot, format!("RAM {memory}  |  GPU {gpu_temperature}"), x + 14.0, 119.0, width - 28.0, 18.0, 9.0, muted, false, false);
                            }
                        }
                        Some(widgets::WidgetContent::Network { status, download, upload }) => {
                            if widget_options.show_title { Self::native_add_text(&mut snapshot, "СЕТЬ", x + 14.0, 55.0, width - 28.0, 18.0, 10.0, muted, true, false); }
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot, status, x + 14.0, 80.0, width - 28.0, 22.0, 10.0, main, true, false);
                                Self::native_add_text(&mut snapshot, format!("↓ {download}   ↑ {upload}"), x + 14.0, 119.0, width - 28.0, 18.0, 9.0, muted, false, false);
                            }
                        }
                        Some(widgets::WidgetContent::Weather { city, condition, temperature }) => {
                            if widget_options.show_title { Self::native_add_text(&mut snapshot, city, x + 14.0, 55.0, width - 28.0, 18.0, 10.0, muted, true, false); }
                            if widget_options.show_details {
                                Self::native_add_text(&mut snapshot, temperature, x + 14.0, 80.0, width - 28.0, 28.0, 20.0, main, true, false);
                                Self::native_add_text(&mut snapshot, condition, x + 14.0, 119.0, width - 28.0, 18.0, 10.0, muted, false, false);
                            }
                        }
                        None => {}
                    }
                    x += width + gap;
                }

                let tabs = self.island_tabs.lock().map(|value| value.clone()).unwrap_or_else(|_| vec!["Обзор".to_owned()]);
                let visible_tab_count = tabs.len().min(6);
                let tab_width = if visible_tab_count == 0 { 0.0 }
                    else { ((624.0 - 24.0 - visible_tab_count as f32 * 6.0) / visible_tab_count as f32).clamp(72.0, 116.0) };
                let mut tab_x = 18.0;
                for tab in tabs.iter().take(visible_tab_count) {
                    let selected = selected_tab == *tab;
                    if selected {
                        Self::native_add_shape(&mut snapshot, tab_x, 165.0, tab_width, 28.0, 14.0,
                            [accent[0], accent[1], accent[2], 70], [accent[0], accent[1], accent[2], 120]);
                    }
                    Self::native_add_text(&mut snapshot, tab.clone(), tab_x + 9.0, 170.0, tab_width - 28.0, 18.0,
                        11.0, if selected { main } else { muted }, selected, false);
                    Self::native_add_hit(&mut snapshot, tab_x, 163.0, tab_width - 18.0, 32.0, Action::SelectTab(tab.clone()));
                    if selected && tabs.len() > 1 {
                        Self::native_add_text(&mut snapshot, "×", tab_x + tab_width - 19.0, 169.0, 15.0, 18.0, 11.0, muted, true, false);
                        Self::native_add_hit(&mut snapshot, tab_x + tab_width - 21.0, 163.0, 20.0, 32.0, Action::RemoveTab(tab.clone()));
                    }
                    tab_x += tab_width + 6.0;
                }
                Self::native_add_text(&mut snapshot, "+", tab_x + 2.0, 169.0, 18.0, 18.0, 15.0, accent_rgba, true, false);
                Self::native_add_hit(&mut snapshot, tab_x, 163.0, 24.0, 32.0, Action::AddTab);
                self.native_add_selected_tab_content(&mut snapshot, &media, 198.0, 620.0, &main, &muted);
            }
        }

        if snapshot.visible {
            if let Some(toast) = self.notification_active_toast.as_ref() {
                let (base_width, base_height) = match mode {
                    Mode::Minimal => (190.0, 48.0),
                    Mode::Compact => (460.0, 96.0),
                    Mode::CompactExpanded => (460.0, 244.0),
                    Mode::Full => (660.0, 296.0),
                };
                let now = Instant::now();
                let elapsed = self.notification_toast_started_at.map(|started| now.saturating_duration_since(started).as_secs_f32()).unwrap_or(0.0);
                let fade_in = (elapsed / 0.22).clamp(0.0, 1.0);
                let fade_out = self.notification_toast_until.map(|until| (until.saturating_duration_since(now).as_secs_f32() / 0.24).clamp(0.0, 1.0)).unwrap_or(1.0);
                let opacity = fade_in.min(fade_out);
                let slide = (1.0 - fade_in) * 14.0;
                // Keep the native window at a stable size for the whole toast lifecycle;
                // animate only the card pixels to avoid resizing on every frame.
                snapshot.toast_height = 88;
                let x = 8.0;
                let y = base_height + 8.0 + slide;
                let width = base_width - 16.0;
                let alpha = |value: u8| (value as f32 * opacity).round() as u8;
                Self::native_add_hit(&mut snapshot, x, y, width, 72.0, Action::DismissNotificationToast);
                let toast_surface = if light_theme { [255, 255, 255, alpha(250)] } else { [24, 30, 42, alpha(248)] };
                let toast_border = if light_theme { 155 } else { 115 };
                Self::native_add_shape(&mut snapshot, x, y, width, 72.0, 18.0,
                    toast_surface, [accent[0], accent[1], accent[2], alpha(toast_border)]);
                Self::native_add_shape(&mut snapshot, x + 1.0, y + 12.0, 3.0, 48.0, 2.0,
                    [accent[0], accent[1], accent[2], alpha(235)], [accent[0], accent[1], accent[2], 0]);
                let (app_limit, title_limit, body_limit) = match mode {
                    Mode::Minimal => (20, 20, 26),
                    Mode::Compact => (30, 42, 64),
                    Mode::CompactExpanded => (30, 42, 64),
                    Mode::Full => (40, 56, 90),
                };
                let fit_text = |value: &str, limit: usize| {
                    let mut chars = value.chars();
                    let text = chars.by_ref().take(limit).collect::<String>();
                    if chars.next().is_some() { format!("{text}…") } else { text }
                };
                let app = fit_text(&toast.app_name, app_limit);
                let title = fit_text(&toast.title, title_limit);
                let body = fit_text(&toast.body, body_limit);
                Self::native_add_text(&mut snapshot, app, x + 12.0, y + 7.0, width - 24.0, 14.0,
                    9.0, [accent[0], accent[1], accent[2], alpha(255)], true, false);
                Self::native_add_text(&mut snapshot, title, x + 12.0, y + 23.0, width - 24.0, 18.0,
                    12.0, [main[0], main[1], main[2], alpha(main[3])], true, false);
                if !body.is_empty() {
                    Self::native_add_text(&mut snapshot, body, x + 12.0, y + 44.0, width - 24.0, 18.0,
                        9.5, [muted[0], muted[1], muted[2], alpha(muted[3])], false, false);
                }
            }
        }
        snapshot
    }

    #[cfg(windows)]
    fn native_add_selected_tab_content(
        &self,
        snapshot: &mut native_window::NativeIslandSnapshot,
        media: &MediaSnapshot,
        top: f32,
        width: f32,
        main: &[u8; 4],
        muted: &[u8; 4],
    ) {
        let selected = self.island_tab_state.lock().map(|value| value.clone()).unwrap_or_else(|_| "Обзор".to_owned());
        let light_theme = snapshot.glass.light_theme;
        let accent = self.design.accent;
        let panel_fill = if light_theme { [255, 255, 255, 224] } else { [24, 22, 36, 224] };
        let panel_border = if light_theme { [220, 213, 232, 210] } else { [75, 67, 99, 210] };
        let compact_panel = top < 160.0;
        let panel_height = if compact_panel { 108.0 } else { 96.0 };
        Self::native_add_shape(snapshot, 14.0, top - 6.0, width + 16.0, panel_height, 14.0, panel_fill, panel_border);
        Self::native_add_shape(snapshot, 14.0, top + 8.0, 3.0, panel_height - 34.0, 1.5,
            [accent[0], accent[1], accent[2], 210], [accent[0], accent[1], accent[2], 0]);
        Self::native_add_shape(snapshot, 28.0, top - 5.0, 48.0, 1.5, 0.75,
            [accent[0], accent[1], accent[2], 145], [accent[0], accent[1], accent[2], 0]);
        Self::native_add_shape(snapshot, 28.0, top + 23.0, (width - 12.0).max(24.0), 1.0, 0.5,
            if light_theme { [221, 216, 233, 170] } else { [255, 255, 255, 28] },
            [accent[0], accent[1], accent[2], 0]);
        let mut add = |text: String, y: f32, size: f32, color: [u8; 4], bold: bool| {
            Self::native_add_text(snapshot, text, 22.0, y, (width - 18.0).max(40.0), 22.0, size, color, bold, false);
        };
        let mut scroll_max = 0usize;
        match selected.as_str() {
            "Заметки" => {
                let lines: Vec<&str> = self.data.notes.lines().collect();
                scroll_max = scroll_max_offset(lines.len(), 3);
                add("Заметки".to_owned(), top, 13.0, *main, true);
                if lines.is_empty() {
                    add("Пока нет заметок".to_owned(), top + 28.0, 11.0, *muted, false);
                } else {
                    for (index, line) in lines.iter().skip(self.island_tab_scroll).take(3).enumerate() {
                        add((*line).to_owned(), top + 27.0 + index as f32 * 21.0, 10.5, *muted, false);
                    }
                }
            }
                        "События" => {
                add("Планируемые события".to_owned(), top, 13.0, *main, true);
                let now = Local::now();
                let mut events: Vec<&CalendarEvent> = self.data.calendar_events.iter()
                    .filter(|event| calendar_event_is_upcoming(event, now.naive_local()))
                    .collect();
                events.sort_by(|a, b| (&a.date, &a.time).cmp(&(&b.date, &b.time)));
                scroll_max = scroll_max_offset(events.len(), 3);
                if events.is_empty() {
                    add("Запланированных событий нет".to_owned(), top + 28.0, 11.0, *muted, false);
                } else {
                    for (index, event) in events.into_iter().skip(self.island_tab_scroll).take(3).enumerate() {
                        add(format!("{} · {}  {}", event.date, event.time, event.title),
                            top + 26.0 + index as f32 * 24.0, 11.0, *muted, false);
                    }
                }
            }
            "Задачи" => {
                scroll_max = scroll_max_offset(self.data.tasks.len(), 3);
                let done = self.data.tasks.iter().filter(|task| task.completed).count();
                add(format!("Задачи · выполнено {done} из {}", self.data.tasks.len()), top, 13.0, *main, true);
                for (index, task) in self.data.tasks.iter().skip(self.island_tab_scroll).take(3).enumerate() {
                    add(format!("{} {}", if task.completed { "✓" } else { "○" }, task.title),
                        top + 28.0 + index as f32 * 24.0, 11.0, *muted, false);
                }
            }
            "Музыка" => {
                add("Сейчас играет".to_owned(), top, 13.0, *main, true);
                add(if media.has_session { format!("{} · {}", media.title, media.artist) }
                    else { "Нет активного воспроизведения".to_owned() }, top + 28.0, 11.0, *muted, false);
                if media.has_session {
                    add(format!("{} / {}", format_media_time(media.position_secs), format_media_time(media.duration_secs)),
                        top + 54.0, 10.0, *muted, false);
                }
            }
            "Фокус" => {
                add(format!("Фокус · {}", format_duration(self.focus_remaining_secs.ceil().max(0.0) as u64)),
                    top, 13.0, *main, true);
                add(if self.focus_running { "Сессия выполняется".to_owned() } else { "Ожидание".to_owned() },
                    top + 28.0, 11.0, *muted, false);
            }
            _ => {
                let done = self.data.tasks.iter().filter(|task| task.completed).count();
                add("Быстрый обзор".to_owned(), top, 13.0, *main, true);
                add(format!("Задач: {done}/{} · Фокус: {}", self.data.tasks.len(),
                    format_duration(self.focus_remaining_secs.ceil().max(0.0) as u64)),
                    top + 28.0, 11.0, *muted, false);
            }
        }
        if scroll_max > 0 {
            let track_x = width + 13.0;
            let track_y = top + 31.0;
            let track_height = 54.0;
            let thumb_height = (track_height * 3.0 / (scroll_max as f32 + 3.0)).clamp(12.0, track_height);
            let travel = track_height - thumb_height;
            let thumb_y = track_y + travel * self.island_tab_scroll as f32 / scroll_max as f32;
            Self::native_add_shape(snapshot, track_x, track_y, 2.0, track_height, 1.0,
                if light_theme { [211, 205, 223, 130] } else { [255, 255, 255, 42] },
                if light_theme { [211, 205, 223, 130] } else { [255, 255, 255, 42] });
            Self::native_add_shape(snapshot, track_x - 0.5, thumb_y, 3.0, thumb_height, 1.5,
                [accent[0], accent[1], accent[2], 235], [accent[0], accent[1], accent[2], 235]);
        }
    }

    #[cfg(windows)]
    fn sync_native_island(&mut self, ctx: &egui::Context) {
        let visible = self.island_open.load(Ordering::SeqCst);
        let mode = self.native_mode;
        if let Some(window) = self.native_island.as_ref() {
            window.update(self.build_native_island_snapshot());
            let scale = self.design.island_scale.clamp(0.8, 1.2);
            if mode != self.native_last_mode || (scale - self.native_last_scale).abs() > 0.001 {
                window.set_mode(mode);
                self.native_last_mode = mode;
                self.native_last_scale = scale;
            }
            if visible != self.native_last_visible {
                if visible { window.show(); } else { window.hide(); }
                self.native_last_visible = visible;
            }
        }
        if visible {
            ctx.request_repaint_after(Duration::from_millis(32));
        }
    }

    #[cfg(windows)]
    fn process_native_island_events(&mut self, ctx: &egui::Context) {
        use native_window::{NativeIslandAction as Action, NativeIslandEvent as Event, NativeIslandMode as Mode};
        let events: Vec<Event> = self.native_island.as_ref()
            .map(|window| std::iter::from_fn(|| window.try_recv_event()).collect())
            .unwrap_or_default();
        for event in events {
            match event {
                Event::ToggleExpanded => {
                    self.native_mode = if self.native_mode == Mode::Full { Mode::Compact } else { Mode::Full };
                }
                Event::CloseRequested => {
                    self.island_open.store(false, Ordering::SeqCst);
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                Event::DisplayChanged => {
                    if let Some(window) = self.native_island.as_ref() { window.set_mode(self.native_mode); }
                }
                Event::Moved { x, y } => {
                    let position = [x as f32, y as f32];
                    save_island_position(position);
                    if let Ok(mut stored) = self.island_position.lock() { *stored = Some(position); }
                }
                Event::RendererFailed(error) => {
                    self.native_island_status = format!("Ошибка Direct2D: {error}");
                    self.island_open.store(false, Ordering::SeqCst);
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                Event::RendererRecovered => {
                    self.native_island_status = "Нативный Direct2D renderer восстановлен".to_owned();
                }
                Event::Action(action) => match action {
                    Action::ToggleExpanded => {
                        self.native_mode = if self.native_mode == Mode::Full { Mode::Compact } else { Mode::Full };
                    }
                    Action::SetMode(mode) => self.native_mode = mode,
                    Action::WidgetPage(mode, delta) => {
                        let (active, globally_hidden, mode_hidden, page_size) = match mode {
                            Mode::Compact | Mode::CompactExpanded => (
                                &self.design.island_widgets,
                                &self.design.hidden_island_widgets,
                                &self.design.compact_hidden_island_widgets,
                                3usize,
                            ),
                            Mode::Full => (
                                &self.design.island_widgets,
                                &self.design.hidden_island_widgets,
                                &self.design.full_hidden_island_widgets,
                                4usize,
                            ),
                            Mode::Minimal => continue,
                        };
                        let count = widgets::visible_widget_ids(active, globally_hidden, mode_hidden).len();
                        let page_count = (count + page_size - 1) / page_size;
                        if page_count > 0 {
                            let current = if matches!(mode, Mode::Full) { &mut self.full_widget_page } else { &mut self.compact_widget_page };
                            *current = ((*current as isize + delta as isize).clamp(0, page_count as isize - 1)) as usize;
                        }
                    }
                    Action::ReturnToApp => {
                        self.island_open.store(false, Ordering::SeqCst);
                        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(ViewportCommand::Focus);
                    }
                    Action::TogglePlayback => { let _ = self.media_commands.send(MediaCommand::TogglePlayPause); }
                    Action::PreviousTrack => { let _ = self.media_commands.send(MediaCommand::Previous); }
                    Action::NextTrack => { let _ = self.media_commands.send(MediaCommand::Next); }
                    Action::FocusToggle => {
                        if let Ok(mut command) = self.focus_command.lock() { *command = Some(FocusCommand::Toggle); }
                    }
                    Action::FocusReset => {
                        if let Ok(mut command) = self.focus_command.lock() { *command = Some(FocusCommand::Reset); }
                    }
                    Action::SelectTab(tab) => {
                        if let Ok(mut selected) = self.island_tab_state.lock() { *selected = tab; }
                        self.island_tab_scroll = 0;
                    }
                    Action::ScrollTab(delta) => {
                        let selected = self.island_tab_state.lock().map(|value| value.clone()).unwrap_or_else(|_| "Обзор".to_owned());
                        let max_scroll = match selected.as_str() {
                            "Заметки" => scroll_max_offset(self.data.notes.lines().count(), 3),
                            "События" => {
                                let now = Local::now();
                                scroll_max_offset(self.data.calendar_events.iter()
                                    .filter(|event| calendar_event_is_upcoming(event, now.naive_local()))
                                    .count(), 3)
                            }
                            "Задачи" => scroll_max_offset(self.data.tasks.len(), 3),
                            _ => 0,
                        };
                        self.island_tab_scroll = (self.island_tab_scroll as isize + delta.signum() as isize)
                            .clamp(0, max_scroll as isize) as usize;
                    }
                    Action::DismissNotificationToast => {
                        self.notification_active_toast = None;
                        self.notification_toast_started_at = None;
                        self.notification_toast_until = None;
                    }
                    Action::AddTab => {
                        const AVAILABLE: [&str; 6] = ["Обзор", "Заметки", "События", "Фокус", "Музыка", "Задачи"];
                        let mut changed = false;
                        if let Ok(mut tabs) = self.island_tabs.lock() {
                            if let Some(next) = AVAILABLE.iter().find(|candidate| !tabs.iter().any(|tab| tab.as_str() == **candidate)) {
                                tabs.push((*next).to_owned());
                                if let Ok(mut selected) = self.island_tab_state.lock() { *selected = (*next).to_owned(); }
                                self.island_tab_scroll = 0;
                                self.design.island_tabs = tabs.clone();
                                changed = true;
                            }
                        }
                        if changed {
                            if let Err(error) = self.persist_design_and_profile() { self.settings_status = error; }
                        }
                    }
                    Action::RemoveTab(tab) => {
                        let mut changed = false;
                        if let Ok(mut tabs) = self.island_tabs.lock() {
                            if tabs.len() > 1 {
                                tabs.retain(|candidate| candidate != &tab);
                                let next = tabs.first().cloned().unwrap_or_else(|| "Обзор".to_owned());
                                if let Ok(mut selected) = self.island_tab_state.lock() { *selected = next; }
                                self.island_tab_scroll = 0;
                                self.design.island_tabs = tabs.clone();
                                changed = true;
                            }
                        }
                        if changed {
                            if let Err(error) = self.persist_design_and_profile() { self.settings_status = error; }
                        }
                    }
                }
            }
        }
    }

    fn process_update_exit(&mut self, ctx: &egui::Context) {
        if self.update_exit_requested.swap(false, Ordering::SeqCst) {
            self.quit_requested = true;
            self.island_open.store(false, Ordering::SeqCst);
            #[cfg(windows)]
            if let Some(window) = self.native_island.as_ref() { window.hide(); }
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn process_tray_actions(&mut self, ctx: &egui::Context) {
        while let Ok(action) = self.tray_action_rx.try_recv() {
            match action {
                TrayAction::OpenApp => {
                    self.island_open.store(false, Ordering::SeqCst);
                    #[cfg(windows)]
                    if let Some(window) = self.native_island.as_ref() { window.hide(); }
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayAction::OpenIsland => {
                    self.island_open.store(true, Ordering::SeqCst);
                    #[cfg(windows)]
                    { self.native_mode = native_window::NativeIslandMode::Full; }
                    self.hide_root_after_island_open = true;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.request_repaint();
                }
                TrayAction::Exit => {
                    self.quit_requested = true;
                    self.island_open.store(false, Ordering::SeqCst);
                    #[cfg(windows)]
                    if let Some(window) = self.native_island.as_ref() { window.hide(); }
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
mod updater_tests {
    use super::*;

    #[test]
    fn checksum_parser_accepts_standard_sha256_manifest_entries() {
        let digest = "a".repeat(64);
        let manifest = format!("{digest}  installer.exe\n{digest} *portable.zip\n");
        assert_eq!(expected_sha256_for_asset(&manifest, "installer.exe"), Some(digest.clone()));
        assert_eq!(expected_sha256_for_asset(&manifest, "portable.zip"), Some(digest));
    }

    #[test]
    fn checksum_parser_rejects_missing_malformed_and_wrong_asset_entries() {
        let manifest = format!("{}  other.exe\nnot-a-hash  installer.exe\n{}  short.exe\n",
            "b".repeat(64), "c".repeat(63));
        assert_eq!(expected_sha256_for_asset(&manifest, "installer.exe"), None);
        assert_eq!(expected_sha256_for_asset(&manifest, "missing.exe"), None);
        assert_eq!(expected_sha256_for_asset(&manifest, "short.exe"), None);
    }
}

#[cfg(test)]
mod design_theme_tests {
    use super::*;

    #[test]
    fn explicit_theme_modes_resolve_consistently_for_app_and_native_island() {
        assert!(resolved_light_theme("light"));
        assert!(!resolved_light_theme("dark"));
    }

    #[test]
    fn native_tab_scroll_is_clamped_to_available_content() {
        assert_eq!(scroll_max_offset(0, 3), 0);
        assert_eq!(scroll_max_offset(2, 3), 0);
        assert_eq!(scroll_max_offset(3, 3), 0);
        assert_eq!(scroll_max_offset(4, 3), 1);
        assert_eq!(scroll_max_offset(12, 3), 9);
    }
}

#[cfg(test)]
mod app_data_tests {
    use super::*;

    fn temporary_app_data_path() -> PathBuf {
        static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir()
            .join(format!("dynamic-island-ru-data-{}-{unique}", std::process::id()))
            .join("data.json")
    }

    fn test_media_session(source_app: &str, is_playing: bool) -> MediaSessionInfo {
        MediaSessionInfo {
            source_app: source_app.to_owned(),
            is_playing,
            ..Default::default()
        }
    }

    #[test]
    fn v07_build_uses_isolated_storage_autostart_and_instance_identity() {
        assert_eq!(app_data_directory_name("0.7.0-beta.1"), "DynamicIslandRU-Rust-Beta");
        assert_eq!(app_identity_suffix("0.7.0-beta.1"), "-V07");
        assert_eq!(app_data_directory_name("0.7.0"), "DynamicIslandRU-Rust-Beta");
        assert_eq!(app_identity_suffix("0.7.0"), "-V07");
        assert_eq!(app_data_directory_name("0.6.0"), "DynamicIslandRU-Rust");
        assert_eq!(app_data_directory_name("0.8.0"), "DynamicIslandRU-Rust-Beta");
        assert_eq!(app_identity_suffix("0.8.0-dev.1"), "-V08");
        assert_eq!(app_identity_suffix("0.6.0"), "");
    }

    #[test]
    fn media_selection_keeps_the_users_choice_after_session_reordering() {
        let sessions = vec![
            test_media_session("ru.yandex.music", true),
            test_media_session("Spotify.exe", true),
        ];
        assert_eq!(
            choose_media_session_index(&sessions, Some("Spotify.exe"), Some("ru.yandex.music")),
            Some(1)
        );
    }

    #[test]
    fn media_selection_prefers_the_current_playing_windows_session() {
        let sessions = vec![
            test_media_session("ru.yandex.music", true),
            test_media_session("Spotify.exe", true),
        ];
        assert_eq!(
            choose_media_session_index(&sessions, None, Some("Spotify.exe")),
            Some(1)
        );
    }

    #[test]
    fn media_selection_prefers_yandex_when_no_current_session_is_available() {
        let sessions = vec![
            test_media_session("Spotify.exe", true),
            test_media_session("ru.yandex.music", true),
        ];
        assert_eq!(choose_media_session_index(&sessions, None, None), Some(1));
    }

    #[test]
    fn media_selection_retains_a_paused_current_session_as_fallback() {
        let sessions = vec![
            test_media_session("Spotify.exe", false),
            test_media_session("VLC.exe", false),
        ];
        assert_eq!(
            choose_media_session_index(&sessions, None, Some("VLC.exe")),
            Some(1)
        );
    }

    #[test]
    fn media_timeline_normalization_clamps_position_to_track_bounds() {
        const TICKS_PER_SECOND: i64 = 10_000_000;
        assert_eq!(
            normalize_media_timeline(
                TICKS_PER_SECOND,
                4 * TICKS_PER_SECOND,
                3 * TICKS_PER_SECOND,
            ),
            (2, 3),
        );
        assert_eq!(
            normalize_media_timeline(
                TICKS_PER_SECOND,
                4 * TICKS_PER_SECOND,
                0,
            ),
            (0, 3),
        );
        assert_eq!(
            normalize_media_timeline(
                4 * TICKS_PER_SECOND,
                TICKS_PER_SECOND,
                2 * TICKS_PER_SECOND,
            ),
            (0, 0),
        );
    }

    #[test]
    fn media_position_extrapolates_static_playing_timeline_without_jumping() {
        let now = Instant::now();
        let previous = Some((42, now - Duration::from_secs(3)));
        let (displayed, sample) = estimate_media_position(42, true, previous, now);
        assert_eq!(displayed, 45);
        assert_eq!(sample, previous.unwrap());
    }

    #[test]
    fn media_position_resets_baseline_when_track_position_changes_or_pauses() {
        let now = Instant::now();
        let previous = Some((42, now - Duration::from_secs(10)));
        let (changed_position, changed_sample) =
            estimate_media_position(7, true, previous, now);
        assert_eq!(changed_position, 7);
        assert_eq!(changed_sample, (7, now));

        let (paused_position, paused_sample) =
            estimate_media_position(7, false, Some((12, now - Duration::from_secs(5))), now);
        assert_eq!(paused_position, 7);
        assert_eq!(paused_sample, (7, now));
    }

    #[test]
    fn timeline_cache_prunes_stale_tracks_but_keeps_recent_samples() {
        let now = Instant::now();
        let mut cache = HashMap::from([
            ("recent".to_owned(), (12, now - Duration::from_secs(30))),
            ("stale".to_owned(), (45, now - Duration::from_secs(11 * 60))),
        ]);
        prune_media_timeline_cache(&mut cache, now);
        assert!(cache.contains_key("recent"));
        assert!(!cache.contains_key("stale"));
    }

    #[test]
    fn media_source_names_are_readable_and_have_a_safe_fallback() {
        assert_eq!(media_source_display_name("ru.yandex.music"), "Яндекс Музыка");
        assert_eq!(media_source_display_name("Spotify.exe"), "Spotify");
        assert_eq!(media_source_display_name("VideoLAN.VLC"), "VLC");
        assert_eq!(media_source_display_name("org.example.CustomPlayer"), "CustomPlayer");
        assert_eq!(media_source_display_name(""), "Неизвестный плеер");
    }

    #[test]
    fn media_poll_interval_adapts_to_playback_state() {
        assert_eq!(media_poll_interval(true, true), Duration::from_millis(900));
        assert_eq!(media_poll_interval(true, false), Duration::from_millis(1500));
        assert_eq!(media_poll_interval(false, false), Duration::from_millis(2500));
    }

    #[test]
    fn media_metadata_falls_back_to_last_known_values_when_refresh_is_empty() {
        let now = Instant::now();
        let artwork = Some(Arc::new(vec![1, 2, 3]));
        let cached = (
            "Предыдущий трек".to_owned(),
            "Исполнитель".to_owned(),
            artwork.clone(),
            now - Duration::from_secs(5),
        );
        let mut info = MediaSessionInfo {
            title: "Без названия".to_owned(),
            ..Default::default()
        };
        assert!(apply_stale_media_metadata(&mut info, Some(&cached)));
        assert_eq!(info.title, "Предыдущий трек");
        assert_eq!(info.artist, "Исполнитель");
        assert_eq!(info.artwork, artwork);
    }

    #[test]
    fn media_metadata_does_not_override_a_successful_refresh() {
        let now = Instant::now();
        let cached = (
            "Старый трек".to_owned(),
            "Старый исполнитель".to_owned(),
            None,
            now,
        );
        let mut info = MediaSessionInfo {
            title: "Новый трек".to_owned(),
            artist: "Новый исполнитель".to_owned(),
            ..Default::default()
        };
        assert!(!apply_stale_media_metadata(&mut info, Some(&cached)));
        assert_eq!(info.title, "Новый трек");
        assert_eq!(info.artist, "Новый исполнитель");
    }

    #[test]
    fn media_metadata_cache_expires_after_short_ttl() {
        let now = Instant::now();
        assert!(media_metadata_cache_is_fresh(now, now + Duration::from_millis(1500)));
        assert!(!media_metadata_cache_is_fresh(now, now + Duration::from_secs(2)));
        assert!(!media_metadata_cache_is_fresh(now, now + Duration::from_secs(3)));
    }

    #[test]
    fn media_error_status_is_visually_distinguished() {
        assert!(media_status_is_error("Ошибка команды плееру"));
        assert!(media_status_is_error("Не удалось отправить команду"));
        assert!(media_status_is_error("Плеер не поддерживает или отклонил эту команду"));
        assert!(!media_status_is_error("Подключено к системным медиасеансам"));
        assert!(!media_status_is_error("Ожидаю воспроизведения"));
    }

    #[test]
    fn media_command_error_remains_visible_until_its_ttl_expires() {
        let now = Instant::now();
        let error = ("Ошибка команды".to_owned(), now);
        assert_eq!(
            media_status_with_command_error(Some(&error), now + Duration::from_secs(4), "Подключено"),
            "Ошибка команды",
        );
        assert_eq!(
            media_status_with_command_error(Some(&error), now + Duration::from_secs(9), "Подключено"),
            "Подключено",
        );
        assert_eq!(
            media_status_with_command_error(None, now, "Ожидание"),
            "Ожидание",
        );
    }

    #[test]
    fn unusable_media_title_is_not_accepted_for_metadata_cache() {
        assert!(media_metadata_title_is_usable("Название трека"));
        assert!(!media_metadata_title_is_usable("Без названия"));
        assert!(!media_metadata_title_is_usable(""));
        assert!(!media_metadata_title_is_usable("   "));
    }

    #[test]
    fn app_data_save_keeps_previous_valid_backup() {
        let path = temporary_app_data_path();
        let first = AppData { notes: "Первая заметка".to_owned(), ..AppData::default() };
        let second = AppData { notes: "Вторая заметка".to_owned(), ..AppData::default() };
        save_app_data_to(&path, &first).expect("first data save should succeed");
        save_app_data_to(&path, &second).expect("second data save should succeed");
        assert_eq!(read_app_data_file(&path).expect("current data should be valid"), second);
        assert_eq!(read_app_data_file(&path.with_extension("json.bak")).expect("backup should be valid"), first);
        let _ = std::fs::remove_dir_all(path.parent().expect("data path has a parent"));
    }

    #[test]
    fn app_data_load_recovers_from_backup_when_primary_is_invalid() {
        let path = temporary_app_data_path();
        std::fs::create_dir_all(path.parent().expect("data path has a parent")).unwrap();
        std::fs::write(&path, b"{ invalid json").unwrap();
        let backup = AppData { notes: "Восстановленная заметка".to_owned(), ..AppData::default() };
        std::fs::write(path.with_extension("json.bak"), serde_json::to_vec(&backup).unwrap()).unwrap();
        assert_eq!(load_app_data_from(&path), backup);
        let _ = std::fs::remove_dir_all(path.parent().expect("data path has a parent"));
    }

    #[test]
    fn app_data_round_trips_through_json() {
        let data = AppData {
            tasks: vec![
                TaskItem { title: "Первая задача".to_owned(), completed: false },
                TaskItem { title: "Вторая задача".to_owned(), completed: true },
            ],
            notes: "Текст заметки".to_owned(),
            focus_duration_minutes: 40,
            notification_center: notifications::NotificationCenterState::default(),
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
    fn loading_app_data_reconciles_notification_unread_count() {
        let path = temporary_app_data_path();
        let mut data = AppData::default();
        data.notification_center.notifications.push_back(notifications::NotificationItem {
            id: "persisted".to_owned(),
            windows_id: None,
            app_name: "Тест".to_owned(),
            title: "Заголовок".to_owned(),
            body: "Текст".to_owned(),
            received_at: Local::now().timestamp() - 10,
            is_read: false,
            is_dismissed: false,
        });
        data.notification_center.notifications.push_back(notifications::NotificationItem {
            id: "expired".to_owned(),
            windows_id: None,
            app_name: "Тест".to_owned(),
            title: "Старое уведомление".to_owned(),
            body: "Истёк срок хранения".to_owned(),
            received_at: Local::now().timestamp() - notifications::NOTIFICATION_RETENTION_SECS - 1,
            is_read: false,
            is_dismissed: false,
        });
        data.notification_center.unread_count = 77;
        save_app_data_to(&path, &data).expect("test data should save");
        let restored = load_app_data_from(&path);
        assert_eq!(restored.notification_center.unread_count, 1);
        assert_eq!(restored.notification_center.notifications.len(), 1);
        assert_eq!(restored.notification_center.notifications.front().unwrap().id, "persisted");
        let _ = std::fs::remove_dir_all(path.parent().expect("data path has a parent"));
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
    fn island_card_gap_is_shared_and_safe_for_persisted_values() {
        assert_eq!(island_card_gap(10.0), 10.0);
        assert_eq!(island_card_gap(2.0), 4.0);
        assert_eq!(island_card_gap(30.0), 24.0);
        assert_eq!(island_card_gap(f32::NAN), default_card_spacing());
        assert_eq!(island_card_gap(f32::INFINITY), default_card_spacing());
    }

    #[test]
    fn weighted_card_widths_never_exceed_the_available_width() {
        let names: Vec<String> = widgets::BUILTIN_WIDGETS.iter()
            .map(|definition| definition.id.to_owned())
            .collect();
        for total in [150.0_f32, 300.0, 428.0, 624.0] {
            for gap in [4.0_f32, 10.0, 16.0] {
                let widths = weighted_card_widths(&names, total, gap);
                assert_eq!(widths.len(), widgets::BUILTIN_WIDGETS.len());
                let used: f32 = widths.iter().sum::<f32>() + gap * (widths.len() - 1) as f32;
                assert!((used - total).abs() < 0.01,
                    "card row should fill the available width exactly: total {total}, gap {gap}, used {used}");
                assert!(widths[1] > widths[0], "music card must be wider than the tasks card");
            }
        }
        assert!(weighted_card_widths(&[], 400.0, 10.0).is_empty());
    }

    #[test]
    fn widget_page_bounds_clamp_and_cover_all_cards_without_overlap() {
        assert_eq!(widget_page_bounds(0, 0, 3), (0, 0));
        assert_eq!(widget_page_bounds(7, 0, 3), (0, 3));
        assert_eq!(widget_page_bounds(7, 1, 3), (3, 6));
        assert_eq!(widget_page_bounds(7, 2, 3), (6, 7));
        assert_eq!(widget_page_bounds(7, 99, 3), (6, 7));
        assert_eq!(widget_page_bounds(7, 1, 0), (1, 2));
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
        assert_eq!(restored.animation_intensity, default_animation_intensity());
        assert_eq!(restored.widget_schema_version, widgets::current_schema_version());
        assert_eq!(restored.island_widgets, widgets::default_widget_ids());
        assert!(restored.compact_hidden_island_widgets.is_empty());
        assert!(restored.full_hidden_island_widgets.is_empty());
        assert!(restored.widget_settings.values().all(|options| options.show_title && options.show_details));
    }

    fn temporary_settings_path() -> PathBuf {
        static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir()
            .join(format!("dynamic-island-ru-settings-{}-{unique}", std::process::id()))
            .join("settings.json")
    }

    #[test]
    fn settings_save_replaces_existing_file_and_preserves_previous_valid_backup() {
        let path = temporary_settings_path();
        let mut first = DesignSettings::default();
        first.accent = [10, 20, 30];
        save_design_to(&path, &first).expect("first settings save should succeed");

        let mut second = DesignSettings::default();
        second.accent = [40, 50, 60];
        save_design_to(&path, &second).expect("second settings save should succeed");

        let current = read_design_file(&path).expect("new settings should be valid");
        let backup = read_design_file(&path.with_extension("json.bak"))
            .expect("previous settings should be kept as a valid backup");
        assert_eq!(current.accent, [40, 50, 60]);
        assert_eq!(backup.accent, [10, 20, 30]);

        let _ = std::fs::remove_dir_all(path.parent().expect("settings path has a parent"));
    }

    #[test]
    fn settings_load_recovers_from_backup_when_primary_is_invalid() {
        let path = temporary_settings_path();
        std::fs::create_dir_all(path.parent().expect("settings path has a parent"))
            .expect("temporary settings directory should be created");
        std::fs::write(&path, b"{ invalid json").expect("invalid primary should be written");

        let mut backup = DesignSettings::default();
        backup.accent = [70, 80, 90];
        let backup_bytes = serde_json::to_vec_pretty(&backup).expect("backup should serialize");
        std::fs::write(path.with_extension("json.bak"), backup_bytes)
            .expect("backup should be written");

        let restored = load_design_from(&path);
        assert_eq!(restored.accent, [70, 80, 90]);

        let mut updated = DesignSettings::default();
        updated.accent = [100, 110, 120];
        save_design_to(&path, &updated)
            .expect("saving after recovery should preserve the valid backup");
        assert_eq!(read_design_file(&path).unwrap().accent, [100, 110, 120]);
        assert_eq!(
            read_design_file(&path.with_extension("json.bak")).unwrap().accent,
            [70, 80, 90],
        );

        let _ = std::fs::remove_dir_all(path.parent().expect("settings path has a parent"));
    }

    #[test]
    fn widget_config_normalization_removes_duplicates_and_unknown_entries() {
        let mut design = DesignSettings {
            island_widgets: vec!["Музыка".to_owned(), "music".to_owned(), "Неизвестный".to_owned(), "Задачи".to_owned()],
            hidden_island_widgets: vec!["Музыка".to_owned(), "Фокус".to_owned(), "Фокус".to_owned(), "Неизвестный".to_owned()],
            compact_hidden_island_widgets: vec!["Задачи".to_owned(), "focus".to_owned(), "tasks".to_owned(), "unknown".to_owned()],
            full_hidden_island_widgets: vec!["Музыка".to_owned(), "music".to_owned()],
            widget_settings: std::collections::BTreeMap::from([
                ("music".to_owned(), widgets::WidgetSettings { show_title: false, show_details: true }),
                ("unknown".to_owned(), widgets::WidgetSettings { show_title: false, show_details: false }),
            ]),
            ..DesignSettings::default()
        };
        normalize_widget_config(&mut design);
        assert_eq!(design.island_widgets, vec!["music".to_owned(), "tasks".to_owned()]);
        assert_eq!(design.hidden_island_widgets, vec!["music".to_owned()]);
        assert_eq!(design.compact_hidden_island_widgets, vec!["tasks".to_owned()]);
        assert_eq!(design.full_hidden_island_widgets, vec!["music".to_owned()]);
        assert_eq!(design.widget_settings.get("music"), Some(&widgets::WidgetSettings { show_title: false, show_details: true }));
        assert!(!design.widget_settings.contains_key("unknown"));
        assert!(design.widget_settings.contains_key("tasks"));
        assert!(design.widget_settings.contains_key("focus"));
    }


    #[test]
    fn legacy_calendar_tab_becomes_events_tab_without_duplicate_date_tab() {
        let mut design = DesignSettings::default();
        design.island_tabs = vec!["Обзор".to_owned(), "Календарь".to_owned()];
        normalize_widget_config(&mut design);
        assert_eq!(design.island_tabs, vec!["Обзор".to_owned(), "События".to_owned()]);
    }

    #[test]
    fn widget_configuration_round_trips_visibility_and_individual_options() {
        let path = temporary_settings_path();
        let mut design = DesignSettings::default();
        design.island_widgets = vec!["music".to_owned(), "tasks".to_owned()];
        design.hidden_island_widgets = vec!["tasks".to_owned()];
        design.compact_hidden_island_widgets = vec!["tasks".to_owned()];
        design.full_hidden_island_widgets = vec!["music".to_owned()];
        design.widget_settings.insert("music".to_owned(), widgets::WidgetSettings {
            show_title: false,
            show_details: true,
        });
        save_design_to(&path, &design).expect("widget configuration should save");
        let restored = load_design_from(&path);
        assert_eq!(restored.island_widgets, design.island_widgets);
        assert_eq!(restored.hidden_island_widgets, design.hidden_island_widgets);
        assert_eq!(restored.compact_hidden_island_widgets, design.compact_hidden_island_widgets);
        assert_eq!(restored.full_hidden_island_widgets, design.full_hidden_island_widgets);
        assert_eq!(restored.widget_settings.get("music"), design.widget_settings.get("music"));
        assert_eq!(restored.widget_schema_version, widgets::current_schema_version());
        let _ = std::fs::remove_dir_all(path.parent().expect("settings path has a parent"));
    }

    #[test]
    fn widget_config_supports_removing_every_widget() {
        let mut design = DesignSettings::default();
        design.island_widgets.clear();
        design.hidden_island_widgets.clear();
        design.compact_hidden_island_widgets.clear();
        design.full_hidden_island_widgets.clear();
        normalize_widget_config(&mut design);
        assert!(design.island_widgets.is_empty());
        assert!(design.hidden_island_widgets.is_empty());
        assert!(design.compact_hidden_island_widgets.is_empty());
        assert!(design.full_hidden_island_widgets.is_empty());
    }

    #[test]
    fn island_presets_apply_complete_valid_styles() {
        let mut design = DesignSettings::default();
        for preset in [IslandPreset::SystemBlue, IslandPreset::Emerald, IslandPreset::Violet, IslandPreset::Graphite] {
            apply_island_preset(&mut design, preset);
            assert!(design.opacity.is_finite() && (0.0..=1.0).contains(&design.opacity));
            assert!(design.glow.is_finite() && (0.0..=1.0).contains(&design.glow));
            assert!(design.border_strength.is_finite() && (0.0..=1.0).contains(&design.border_strength));
            assert!((0.12..=0.36).contains(&design.radius));
        }
        assert_eq!(design.accent, [166, 181, 202]);
    }


    #[test]
    fn corrupt_profile_store_without_backup_migrates_legacy_settings() {
        let path = temporary_settings_path().with_file_name("profiles-corrupt-no-backup.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"{truncated profile json").unwrap();

        let mut legacy = DesignSettings::default();
        legacy.accent = [17, 83, 149];
        legacy.opacity = 0.73;

        let (store, active_design) = load_design_profiles_with_legacy_settings(&path, &legacy);

        assert_eq!(active_design.accent, [17, 83, 149]);
        assert_eq!(active_design.opacity, 0.73);
        assert_eq!(store.profiles[0].design.accent, [17, 83, 149]);
        let repaired = read_compatible_design_profiles(&path)
            .expect("legacy settings should be migrated into a valid profile store");
        assert_eq!(repaired.profiles[0].design.accent, [17, 83, 149]);

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn design_profiles_round_trip_and_keep_independent_designs() {
        let path = temporary_settings_path().with_file_name("profiles-test.json");
        let mut store = DesignProfileStore::default();
        let mut emerald = DesignSettings::default();
        apply_island_preset(&mut emerald, IslandPreset::Emerald);
        let id = store.add_profile("Изумруд", &emerald).expect("profile should be created");
        save_design_profiles_to(&path, &store).expect("profiles should save");
        let mut loaded = load_design_profiles_from(&path);
        let restored = loaded.activate(&id).expect("profile should exist");
        assert_eq!(restored.accent, emerald.accent);
        assert_eq!(loaded.profiles.len(), 2);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn design_profile_import_validates_and_clamps_untrusted_values() {
        let mut design = DesignSettings::default();
        design.opacity = 5.0;
        design.font_size = 100.0;
        let json = serde_json::to_string(&design).unwrap();
        let imported = DesignProfileStore::import_design_json(&json).expect("valid design should import");
        assert_eq!(imported.opacity, 1.0);
        assert_eq!(imported.font_size, 24.0);
        assert!(DesignProfileStore::import_design_json("{broken").is_err());
    }

    #[test]
    fn design_profile_import_discards_unknown_tabs_and_restores_empty_city() {
        let mut design = DesignSettings::default();
        design.island_tabs = vec!["Обзор".to_owned(), "Вкладка-инъекция".to_owned(), "Музыка".to_owned()];
        design.weather_city = "   ".to_owned();
        let json = serde_json::to_string(&design).unwrap();
        let imported = DesignProfileStore::import_design_json(&json).expect("profile should import");
        assert_eq!(imported.island_tabs, vec!["Обзор".to_owned(), "Музыка".to_owned()]);
        assert_eq!(imported.weather_city, default_weather_city());
    }

    #[test]
    fn design_profile_rename_validates_name() {
        let mut store = DesignProfileStore::default();
        assert!(store.rename_profile("default", "  ").is_err());
        assert!(store.rename_profile("default", "Ночной режим").is_ok());
        assert_eq!(store.profiles[0].name, "Ночной режим");
    }

    #[test]
    fn design_profile_json_export_import_round_trip() {
        let mut design = DesignSettings::default();
        apply_island_preset(&mut design, IslandPreset::Violet);
        let json = DesignProfileStore::export_design_json(&design).expect("export should work");
        let imported = DesignProfileStore::import_design_json(&json).expect("import should work");
        assert_eq!(imported.accent, design.accent);
        assert_eq!(imported.font_family, design.font_family);
    }

    #[test]
    fn future_profile_schema_is_not_overwritten_by_older_app() {
        let path = temporary_settings_path().with_file_name("profiles-future-schema.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let future = br#"{ "schema_version": 999, "active_profile_id": "future", "profiles": [] }"#;
        std::fs::write(&path, future).unwrap();
        let loaded = load_design_profiles_from(&path);
        assert_eq!(loaded.schema_version, DESIGN_PROFILE_SCHEMA_VERSION);
        assert!(save_design_profiles_to(&path, &loaded).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), future.to_vec());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn design_profiles_load_from_backup_when_primary_is_corrupt() {
        let path = temporary_settings_path().with_file_name("profiles-recovery.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let backup = path.with_extension("json.bak");
        let mut expected = DesignProfileStore::default();
        expected.profiles[0].name = "Резервная тема".to_owned();
        std::fs::write(&path, "{broken").unwrap();
        std::fs::write(&backup, serde_json::to_vec(&expected).unwrap()).unwrap();
        let loaded = load_design_profiles_from(&path);
        assert_eq!(loaded.profiles[0].name, "Резервная тема");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn design_profiles_recovery_keeps_backup_and_ignores_stale_temp_file() {
        let path = temporary_settings_path().with_file_name("profiles-crash-recovery.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let backup = path.with_extension("json.bak");
        let temp = path.with_extension("json.tmp");

        let mut recovered = DesignProfileStore::default();
        recovered.profiles[0].name = "Последняя сохранённая тема".to_owned();
        std::fs::write(&path, b"{truncated").unwrap();
        std::fs::write(&backup, serde_json::to_vec(&recovered).unwrap()).unwrap();

        let mut stale = DesignProfileStore::default();
        stale.profiles[0].name = "Незавершённая тема".to_owned();
        std::fs::write(&temp, serde_json::to_vec(&stale).unwrap()).unwrap();

        let loaded = load_design_profiles_from(&path);
        assert_eq!(loaded.profiles[0].name, "Последняя сохранённая тема");

        let mut next = loaded.clone();
        next.profiles[0].name = "Новая сохранённая тема".to_owned();
        save_design_profiles_to(&path, &next).expect("recovery save should succeed");

        let primary = read_compatible_design_profiles(&path).unwrap();
        let preserved_backup = read_compatible_design_profiles(&backup).unwrap();
        assert_eq!(primary.profiles[0].name, "Новая сохранённая тема");
        assert_eq!(preserved_backup.profiles[0].name, "Последняя сохранённая тема");
        assert!(!temp.exists(), "stale temporary file should be replaced or removed");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn design_profiles_save_keeps_previous_valid_store_as_backup() {
        let path = temporary_settings_path().with_file_name("profiles-rotation.json");
        let mut first = DesignProfileStore::default();
        first.profiles[0].name = "Первая тема".to_owned();
        save_design_profiles_to(&path, &first).expect("initial profile store should save");
        let mut second = first.clone();
        second.profiles[0].name = "Вторая тема".to_owned();
        save_design_profiles_to(&path, &second).expect("updated profile store should save");
        let primary = read_compatible_design_profiles(&path).expect("primary should be valid");
        let backup = read_compatible_design_profiles(&path.with_extension("json.bak"))
            .expect("previous store should be kept as backup");
        assert_eq!(primary.profiles[0].name, "Вторая тема");
        assert_eq!(backup.profiles[0].name, "Первая тема");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn future_profile_schema_in_backup_blocks_profile_overwrite() {
        let path = temporary_settings_path().with_file_name("profiles-future-backup.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let backup = path.with_extension("json.bak");
        let future = br#"{ "schema_version": 999, "active_profile_id": "future", "profiles": [] }"#;
        std::fs::write(&backup, future).unwrap();
        assert!(save_design_profiles_to(&path, &DesignProfileStore::default()).is_err());
        assert_eq!(std::fs::read(&backup).unwrap(), future.to_vec());
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn resetting_one_profile_keeps_other_profiles_unchanged() {
        let mut store = DesignProfileStore::default();
        let mut other = DesignSettings::default();
        apply_island_preset(&mut other, IslandPreset::Emerald);
        let other_id = store.add_profile("Изумруд", &other).unwrap();
        let mut changed = other.clone();
        changed.opacity = 0.35;
        store.update_active_design(&changed);
        let reset = store.reset_profile("default").expect("default profile should reset");
        assert_eq!(reset.opacity, DesignSettings::default().opacity);
        assert_eq!(store.active_profile_id, "default");
        assert_eq!(store.profiles.iter().find(|p| p.id == other_id).unwrap().design.opacity, 0.35);
    }

    #[test]
    fn design_profile_edits_update_only_the_active_profile() {
        let mut store = DesignProfileStore::default();
        let mut second = DesignSettings::default();
        apply_island_preset(&mut second, IslandPreset::Emerald);
        let second_id = store.add_profile("Изумруд", &second).unwrap();
        let mut edited = second.clone();
        edited.opacity = 0.42;
        store.update_active_design(&edited);
        assert_eq!(store.profiles[0].design.opacity, DesignSettings::default().opacity);
        assert_eq!(store.profiles.iter().find(|p| p.id == second_id).unwrap().design.opacity, 0.42);
    }

    #[test]
    fn design_profile_store_enforces_profile_limit() {
        let mut store = DesignProfileStore::default();
        for index in 1..MAX_DESIGN_PROFILES {
            store.add_profile(&format!("Профиль {index}"), &DesignSettings::default()).unwrap();
        }
        assert_eq!(store.profiles.len(), MAX_DESIGN_PROFILES);
        assert!(store.add_profile("Лишний", &DesignSettings::default()).is_err());
    }

    #[test]
    fn design_profile_store_repairs_invalid_selection_and_preserves_one_profile() {
        let mut store = DesignProfileStore::default();
        store.active_profile_id = "missing".to_owned();
        store.normalize();
        assert_eq!(store.active_profile_id, "default");
        assert!(!store.remove_profile("default"));
        assert!(store.activate("default").is_some());
    }

    #[test]
    fn upcoming_event_filter_compares_both_date_and_time() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 10).unwrap()
            .and_hms_opt(12, 0, 0).unwrap();
        let event = |date: &str, time: &str| CalendarEvent {
            date: date.to_owned(),
            time: time.to_owned(),
            title: "Тест".to_owned(),
            details: String::new(),
        };
        assert!(!calendar_event_is_upcoming(&event("2026-12-10", "11:59"), now));
        assert!(calendar_event_is_upcoming(&event("2026-12-10", "12:01"), now));
        assert!(calendar_event_is_upcoming(&event("2026-12-11", "00:00"), now));
        assert!(!calendar_event_is_upcoming(&event("не-дата", "12:01"), now));
        assert!(!calendar_event_is_upcoming(&event("2026-12-10", "не-время"), now));
    }

    #[test]
    fn network_rate_uses_human_readable_units() {
        assert_eq!(format_network_rate(500), "500 Б/с");
        assert_eq!(format_network_rate(2048), "2 КБ/с");
        assert_eq!(format_network_rate(1_572_864), "1.5 МБ/с");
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
    fn media_timeline_handles_extreme_provider_timestamps_without_overflow() {
        let expected = (i64::MAX / 10_000_000) as u64;
        assert_eq!(
            normalize_media_timeline(i64::MIN, i64::MAX, i64::MAX),
            (expected, expected),
        );
        assert_eq!(
            normalize_media_timeline(i64::MAX, i64::MIN, i64::MIN),
            (0, 0),
        );
    }

    #[test]
    fn media_session_selection_is_clamped_to_available_sessions() {
        let sessions = [MediaSessionInfo { source_app: "player.a".to_owned(), ..Default::default() },
                        MediaSessionInfo { source_app: "player.b".to_owned(), ..Default::default() }];
        assert_eq!(sessions.get(0).unwrap().source_app, "player.a");
        assert_eq!(sessions.get(1).unwrap().source_app, "player.b");
        assert!(sessions.get(2).is_none());
    }

    #[test]
    fn artwork_cache_key_includes_source_title_and_artist() {
        assert_ne!(media_artwork_cache_key("player", "Track", "Artist A"), media_artwork_cache_key("player", "Track", "Artist B"));
        assert_ne!(media_artwork_cache_key("player A", "Track", "Artist"), media_artwork_cache_key("player B", "Track", "Artist"));
    }

    #[test]
    fn media_selection_tracks_preferred_player_when_session_order_changes() {
        let sessions = [
            MediaSessionInfo { source_app: "player.b".to_owned(), ..Default::default() },
            MediaSessionInfo { source_app: "player.a".to_owned(), ..Default::default() },
        ];
        assert_eq!(choose_media_session_index(&sessions, Some("player.a"), None), Some(1));
    }

    #[test]
    fn overlord_accent_migration_updates_only_legacy_defaults() {
        let mut legacy_violet = DesignSettings::default();
        legacy_violet.accent = [166, 132, 255];
        normalize_widget_config(&mut legacy_violet);
        assert_eq!(legacy_violet.accent, [139, 92, 246]);

        let mut legacy_blue = DesignSettings::default();
        legacy_blue.accent = [77, 156, 255];
        normalize_widget_config(&mut legacy_blue);
        assert_eq!(legacy_blue.accent, [139, 92, 246]);

        let mut custom = DesignSettings::default();
        custom.accent = [20, 190, 145];
        normalize_widget_config(&mut custom);
        assert_eq!(custom.accent, [20, 190, 145]);
    }

    #[test]
    fn yandex_music_is_the_automatic_fallback_when_nothing_is_playing() {
        let sessions = [
            MediaSessionInfo { source_app: "player.other".to_owned(), ..Default::default() },
            MediaSessionInfo { source_app: "ru.yandex.desktop.music".to_owned(), ..Default::default() },
        ];
        assert_eq!(choose_media_session_index(&sessions, None, None), Some(1));
        assert!(is_yandex_music_app("Yandex.Music"));
    }

    #[test]
    fn active_playing_session_precedes_yandex_automatic_fallback() {
        let sessions = [
            MediaSessionInfo { source_app: "player.active".to_owned(), is_playing: true, ..Default::default() },
            MediaSessionInfo { source_app: "ru.yandex.desktop.music".to_owned(), ..Default::default() },
        ];
        assert_eq!(choose_media_session_index(&sessions, None, Some("player.active")), Some(0));
    }
}

