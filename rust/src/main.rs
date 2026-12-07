#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use chrono::Local;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Sense, Stroke,
    StrokeKind, Vec2, ViewportBuilder, ViewportCommand, ViewportId,
};

const APP_TITLE: &str = "Dynamic Island RU · Rust Prototype";
const APP_VERSION: &str = "0.1.0-alpha.1";

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: ViewportBuilder::default()
            .with_title(APP_TITLE)
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([900.0, 620.0]),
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
}

impl DynamicIslandApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(11, 14, 20);
        visuals.window_fill = Color32::from_rgb(18, 24, 34);
        visuals.override_text_color = Some(Color32::from_rgb(232, 238, 248));
        cc.egui_ctx.set_visuals(visuals);

        Self {
            active_page: "Главная".to_owned(),
            island_open: Arc::new(AtomicBool::new(false)),
        }
    }

    fn show_sidebar(&mut self, ui: &mut egui::Ui) {
        let pages = [
            "Главная",
            "Задачи",
            "Заметки",
            "Фокус",
            "Музыка",
            "Календарь",
            "Система",
            "Настройки",
        ];

        ui.vertical(|ui| {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("DYNAMIC ISLAND")
                    .size(12.0)
                    .strong()
                    .color(Color32::from_rgb(126, 145, 171)),
            );
            ui.add_space(18.0);

            for page in pages {
                let selected = self.active_page == page;
                let response = ui.add_sized(
                    [190.0, 42.0],
                    egui::Button::new(
                        egui::RichText::new(page)
                            .size(14.0)
                            .color(if selected {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(164, 178, 199)
                            }),
                    )
                    .fill(if selected {
                        Color32::from_rgb(35, 67, 105)
                    } else {
                        Color32::TRANSPARENT
                    })
                    .stroke(if selected {
                        Stroke::new(1.0, Color32::from_rgb(77, 156, 255))
                    } else {
                        Stroke::NONE
                    })
                    .corner_radius(CornerRadius::same(12)),
                );

                if response.clicked() {
                    self.active_page = page.to_owned();
                }
            }
        });
    }

    fn show_home(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading(
            egui::RichText::new("Рабочее пространство")
                .size(27.0)
                .strong(),
        );
        ui.label(
            egui::RichText::new("Экспериментальная Rust-версия · графический backend WGPU")
                .color(Color32::from_rgb(145, 162, 186)),
        );
        ui.add_space(24.0);

        egui::Frame::default()
            .fill(Color32::from_rgb(20, 27, 39))
            .stroke(Stroke::new(1.0, Color32::from_rgb(42, 55, 74)))
            .corner_radius(CornerRadius::same(18))
            .inner_margin(22.0)
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Предварительный вид острова")
                        .size(16.0)
                        .strong(),
                );
                ui.add_space(16.0);
                island_preview(ui, "12:45", "Dynamic Island RU", "Графический прототип");
                ui.add_space(18.0);

                if ui
                    .add_sized(
                        [220.0, 42.0],
                        egui::Button::new("Открыть отдельный остров")
                            .fill(Color32::from_rgb(42, 112, 190))
                            .corner_radius(12.0),
                    )
                    .clicked()
                {
                    self.island_open.store(true, Ordering::SeqCst);
                    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                }
            });

        ui.add_space(20.0);
        ui.horizontal_wrapped(|ui| {
            info_card(ui, "Рендерер", "wgpu / DirectX 12*");
            info_card(ui, "Интерфейс", "egui");
            info_card(ui, "Оконная система", "winit");
        });
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new("* Фактический GPU-backend определяется WGPU при запуске.")
                .size(11.0)
                .color(Color32::from_rgb(112, 130, 154)),
        );
    }

    fn show_placeholder(&self, ui: &mut egui::Ui) {
        ui.heading(self.active_page.as_str());
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(
                "Раздел подготовлен в каркасе Rust-версии. Перенос функциональности будет выполняться поэтапно.",
            )
            .color(Color32::from_rgb(160, 176, 198)),
        );
    }

    fn show_island_viewport(&self, ctx: &egui::Context) {
        if !self.island_open.load(Ordering::SeqCst) {
            return;
        }

        let is_open = Arc::clone(&self.island_open);
        let root_ctx = ctx.clone();
        let viewport_id = ViewportId::from_hash_of("dynamic-island-ru-floating-island");
        let builder = ViewportBuilder::default()
            .with_title("Dynamic Island RU · Остров")
            .with_inner_size([440.0, 104.0])
            .with_min_inner_size([360.0, 88.0])
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top();

        ctx.show_viewport_deferred(viewport_id, builder, move |island_ctx, _class| {
            let close_requested =
                island_ctx.input(|input| input.viewport().close_requested());

            if close_requested {
                is_open.store(false, Ordering::SeqCst);
                root_ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(true));
                root_ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
            }

            egui::CentralPanel::default()
                .frame(egui::Frame::default().fill(Color32::TRANSPARENT))
                .show(island_ctx, |ui| {
                    ui.with_layout(Layout::top_down(egui::Align::Center), |ui| {
                        ui.add_space(8.0);
                        egui::Frame::default()
                            .fill(Color32::from_rgb(5, 7, 11))
                            .stroke(Stroke::new(
                                1.0,
                                Color32::from_rgba_unmultiplied(130, 160, 205, 100),
                            ))
                            .corner_radius(32.0)
                            .inner_margin(egui::Margin::symmetric(18, 10))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new("●")
                                            .color(Color32::from_rgb(83, 218, 164))
                                            .size(12.0),
                                    );
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new("Dynamic Island RU")
                                                .strong()
                                                .color(Color32::WHITE),
                                        );
                                        ui.label(
                                            egui::RichText::new("Rust · WGPU prototype")
                                                .size(10.0)
                                                .color(Color32::from_rgb(145, 160, 182)),
                                        );
                                    });
                                    ui.with_layout(
                                        Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .button(
                                                    egui::RichText::new("↩")
                                                        .size(18.0)
                                                        .color(Color32::WHITE),
                                                )
                                                .on_hover_text("Вернуться в приложение")
                                                .clicked()
                                            {
                                                is_open.store(false, Ordering::SeqCst);
                                                island_ctx.send_viewport_cmd(ViewportCommand::Close);
                                                root_ctx.send_viewport_cmd_to(
                                                    ViewportId::ROOT,
                                                    ViewportCommand::Visible(true),
                                                );
                                                root_ctx.send_viewport_cmd_to(
                                                    ViewportId::ROOT,
                                                    ViewportCommand::Focus,
                                                );
                                            }
                                            ui.label(
                                                egui::RichText::new(Local::now().format("%H:%M").to_string())
                                                    .size(17.0)
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            );
                                        },
                                    );
                                });
                            });
                    });
                });

            island_ctx.request_repaint_after(Duration::from_secs(1));
        });
    }
}

impl eframe::App for DynamicIslandApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::default()
                    .fill(Color32::from_rgb(11, 14, 20))
                    .inner_margin(egui::Margin::symmetric(24, 18)),
            )
            .show_inside(ui, |ui| {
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

        egui::SidePanel::left("navigation")
            .exact_width(220.0)
            .resizable(false)
            .frame(
                egui::Frame::default()
                    .fill(Color32::from_rgb(15, 20, 29))
                    .inner_margin(egui::Margin::same(14)),
            )
            .show_inside(ui, |ui| self.show_sidebar(ui));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(Color32::from_rgb(11, 14, 20))
                    .inner_margin(egui::Margin::same(24)),
            )
            .show_inside(ui, |ui| {
                if self.active_page == "Главная" {
                    self.show_home(ui, &ctx);
                } else {
                    self.show_placeholder(ui);
                }
            });

        self.show_island_viewport(&ctx);
        ctx.request_repaint_after(Duration::from_secs(1));
        let _ = frame;
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

fn island_preview(ui: &mut egui::Ui, clock: &str, title: &str, subtitle: &str) {
    let desired_size = Vec2::new(ui.available_width().min(560.0), 74.0);
    let (rect, _) = ui.allocate_exact_size(desired_size, Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(
        rect,
        CornerRadius::same(36),
        Color32::from_rgb(5, 7, 11),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(36),
        Stroke::new(1.0, Color32::from_rgb(61, 77, 101)),
        StrokeKind::Inside,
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
