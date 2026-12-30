//! SPenServer Desktop app state + One UI layout.
//!
//! Sections (focus blocks):
//! 1. Header — title, theme toggle (auto/light/dark), server status pill
//! 2. Server — start/stop, port, verbose, live log
//! 3. Mapping — desktop bounds + preserve aspect
//! 4. Smoothing — One Euro filter settings
//! 5. Config file — path + save

use crate::config::{self, Config};
use crate::process::{ServerProcess, ServerState};
use crate::theme;
use egui::{Context, RichText, Ui};
use std::path::PathBuf;

#[derive(PartialEq, Clone, Copy)]
pub enum ThemeMode {
    Auto,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Auto => "Auto",
            ThemeMode::Light => "Light",
            ThemeMode::Dark => "Dark",
        }
    }
    pub fn next(self) -> Self {
        match self {
            ThemeMode::Auto => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Auto,
        }
    }
    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            ThemeMode::Auto => system_dark,
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
        }
    }
    /// Native egui `ThemePreference` (for the built-in auto switching).
    fn preference(self) -> egui::ThemePreference {
        match self {
            ThemeMode::Auto => egui::ThemePreference::System,
            ThemeMode::Light => egui::ThemePreference::Light,
            ThemeMode::Dark => egui::ThemePreference::Dark,
        }
    }
}

pub struct SpenApp {
    pub theme_mode: ThemeMode,
    pub applied_dark: Option<bool>,
    pub config: Config,
    pub config_path: PathBuf,
    pub server: ServerProcess,
    pub logs: Vec<String>,
    pub status: ServerState,
    pub status_message: String,
    pub verbose: bool,
    /// Cached from `apply_theme`; kept in sync with the active One UI palette.
    pub dark: bool,
}

impl SpenApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let config_path = config::default_config_path();
        let config = config::load(&config_path);
        Self {
            theme_mode: ThemeMode::Auto,
            applied_dark: None,
            config,
            config_path,
            server: ServerProcess::new(500),
            logs: Vec::new(),
            status: ServerState::Stopped,
            status_message: String::new(),
            verbose: false,
            dark: false,
        }
    }

    /// Drain child output into the log vec and refresh the status pill.
    fn refresh_status(&mut self) {
        self.server.drain();
        for entry in self.server.take_logs() {
            self.logs.push(entry.text);
        }
        if self.logs.len() > 500 {
            let excess = self.logs.len() - 500;
            self.logs.drain(..excess);
        }
        self.status = self.server.state();
    }

    fn apply_theme(&mut self, ctx: &Context) {
        let system_dark = ctx.system_theme() == Some(egui::Theme::Dark);
        let dark = self.theme_mode.is_dark(system_dark);

        if self.applied_dark == Some(dark) {
            return;
        }

        // Install the One UI style/visuals for both themes, then let egui's
        // native theme machinery (driven by ThemePreference) pick between
        // them — that keeps Auto mode reactive without any manual polling.
        ctx.set_style_of(egui::Theme::Dark, std::sync::Arc::new(theme::oneui_style(true)));
        ctx.set_style_of(egui::Theme::Light, std::sync::Arc::new(theme::oneui_style(false)));
        ctx.set_visuals_of(egui::Theme::Dark, theme::oneui_visuals(true));
        ctx.set_visuals_of(egui::Theme::Light, theme::oneui_visuals(false));
        ctx.set_theme(self.theme_mode.preference());

        self.applied_dark = Some(dark);
        self.dark = dark;
    }
}

impl eframe::App for SpenApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.apply_theme(&ctx);
        self.refresh_status();

        // Derive the active palette from the *resolved* visuals, not from
        // `ctx.system_theme()`: winit/Hyprland may report no system theme
        // while egui's `ThemePreference::System` still resolves to dark.
        let dark = ctx.global_style().visuals.dark_mode;
        self.dark = dark;

        // ── Central panel ──
        egui::Frame::central_panel(&ctx.global_style())
            .fill(theme::bg(dark))
            .inner_margin(egui::vec2(theme::SPACE_3, theme::SPACE_3))
            .show(ui, |ui| {
                self.header(ui, dark);
                ui.add_space(theme::SPACE_2);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.server_section(ui, dark);
                        ui.add_space(theme::SPACE_2);
                        self.mapping_section(ui, dark);
                        ui.add_space(theme::SPACE_2);
                        self.smoothing_section(ui, dark);
                        ui.add_space(theme::SPACE_2);
                        self.config_section(ui, dark);
                        ui.add_space(theme::SPACE_3);
                    });
            });

        // Re-request frames while logs stream in or the server runs.
        if self.status == ServerState::Running || self.server.drain() {
            ctx.request_repaint();
        }
    }
}

impl SpenApp {
    fn header(&mut self, ui: &mut Ui, dark: bool) {
        let text = theme::text_primary(dark);
        let text2 = theme::text_secondary(dark);

        // NOTE: egui 0.38's `horizontal_top` allocates the *full* remaining
        // vertical height (it would swallow the ScrollArea below); plain
        // `horizontal` grows only as much as its content needs.
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("S-Pen Server").size(28.0).color(text));
                ui.label(
                    RichText::new("Pen input bridge")
                        .size(12.0)
                        .color(text2),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Theme toggle (Auto → Light → Dark)
                let theme_btn = ui.add(
                    egui::Button::new(
                        RichText::new(self.theme_mode.label())
                            .size(13.0)
                            .color(theme::primary_color(dark)),
                    )
                    .fill(egui::Color32::TRANSPARENT)
                    .stroke(egui::Stroke::new(
                        1.0,
                        theme::primary_color(dark).linear_multiply(0.4),
                    ))
                    .corner_radius(theme::RADIUS_PILL)
                    .min_size(egui::vec2(72.0, 36.0)),
                );
                if theme_btn.clicked() {
                    self.theme_mode = self.theme_mode.next();
                }

                // Status pill
                let (pill_color, pill_text) = match self.status {
                    ServerState::Running => (theme::semantic_positive(dark), "Running"),
                    ServerState::Stopped => (text2, "Stopped"),
                    ServerState::Starting => (theme::semantic_warning(dark), "Starting"),
                };
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 5.0, pill_color);
                    ui.label(RichText::new(pill_text).size(13.0).color(pill_color));
                });
            });
        });
    }

    fn server_section(&mut self, ui: &mut Ui, dark: bool) {
        let text = theme::text_primary(dark);
        let text2 = theme::text_secondary(dark);

        theme::focus_block(ui, |ui| {
            theme::overline(ui, "Server", text2);
            ui.add_space(theme::SPACE_1);
            theme::card_title(ui, "Control", text);
            ui.add_space(theme::SPACE_1);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Port").size(14.0).color(text2));
                ui.add(
                    egui::DragValue::new(&mut self.config.port)
                        .range(1024..=65535)
                        .speed(1.0),
                );
            });

            ui.checkbox(&mut self.verbose, "Verbose logging");

            ui.add_space(theme::SPACE_1);
            ui.horizontal(|ui| {
                let running = self.status == ServerState::Running;
                if running {
                    let resp = ui.add(
                        egui::Button::new(
                            RichText::new("Stop server")
                                .size(14.0)
                                .color(egui::Color32::WHITE),
                        )
                        .fill(theme::semantic_negative(dark))
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(theme::RADIUS_BUTTON)
                        .min_size(egui::vec2(140.0, 40.0)),
                    );
                    if resp.clicked() {
                        self.server.stop();
                        self.status = ServerState::Stopped;
                        self.logs.push("— server stopped —".into());
                    }
                } else {
                    let resp = ui.add(
                        egui::Button::new(
                            RichText::new("Start server")
                                .size(14.0)
                                .color(egui::Color32::WHITE),
                        )
                        .fill(theme::primary_color(dark))
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(theme::RADIUS_BUTTON)
                        .min_size(egui::vec2(140.0, 40.0)),
                    );
                    if resp.clicked() {
                        match self.server.start(self.config.port, self.verbose, &[]) {
                            Ok(()) => {
                                self.status = ServerState::Starting;
                                self.logs.push(format!(
                                    "— server started on port {} —",
                                    self.config.port
                                ));
                            }
                            Err(e) => {
                                self.status_message = e.clone();
                                self.logs.push(format!("— start failed: {e} —"));
                            }
                        }
                        self.refresh_status();
                    }
                }

                if !self.status_message.is_empty() {
                    ui.colored_label(theme::semantic_negative(dark), &self.status_message);
                }
            });

            // ── Live log ──
            ui.add_space(theme::SPACE_2);
            ui.separator();
            ui.add_space(theme::SPACE_1);
            theme::overline(ui, "Log", text2);
            let log_height = 180.0;
            let scroll = egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .max_height(log_height);
            scroll.show(ui, |ui| {
                for line in &self.logs {
                    ui.label(
                        RichText::new(line)
                            .size(12.0)
                            .monospace()
                            .color(text2),
                    );
                }
            });
        });
    }

    fn mapping_section(&mut self, ui: &mut Ui, dark: bool) {
        let text = theme::text_primary(dark);
        let text2 = theme::text_secondary(dark);

        theme::focus_block(ui, |ui| {
            theme::overline(ui, "Input", text2);
            ui.add_space(theme::SPACE_1);
            theme::card_title(ui, "Mapping", text);
            theme::caption_text(ui, "Tablet area -> desktop bounds", text2);
            ui.add_space(theme::SPACE_1);

            let m = &mut self.config.mapping;
            ui.horizontal(|ui| {
                ui.label(RichText::new("X").size(14.0).color(text2));
                ui.add(egui::DragValue::new(&mut m.desktop_x).range(-10000..=10000));
                ui.label(RichText::new("Y").size(14.0).color(text2));
                ui.add(egui::DragValue::new(&mut m.desktop_y).range(-10000..=10000));
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Width").size(14.0).color(text2));
                ui.add(egui::DragValue::new(&mut m.desktop_w).range(64..=16384));
                ui.label(RichText::new("Height").size(14.0).color(text2));
                ui.add(egui::DragValue::new(&mut m.desktop_h).range(64..=16384));
            });
            ui.checkbox(
                &mut m.preserve_aspect,
                RichText::new("Preserve aspect ratio")
                    .size(14.0)
                    .color(text),
            );
            theme::caption_text(
                ui,
                "0,0,1920,1080 is silently replaced by the selected monitor's bounds at runtime",
                text2,
            );
        });
    }

    fn smoothing_section(&mut self, ui: &mut Ui, dark: bool) {
        let text = theme::text_primary(dark);
        let text2 = theme::text_secondary(dark);

        theme::focus_block(ui, |ui| {
            theme::overline(ui, "Filter", text2);
            ui.add_space(theme::SPACE_1);
            theme::card_title(ui, "Smoothing", text);
            theme::caption_text(ui, "One Euro filter on pen input", text2);
            ui.add_space(theme::SPACE_1);

            let s = &mut self.config.smoothing;
            ui.checkbox(&mut s.enabled, RichText::new("Enabled").size(14.0).color(text));
            ui.add_enabled_ui(s.enabled, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Min cutoff").size(14.0).color(text2));
                    ui.add(
                        egui::DragValue::new(&mut s.min_cutoff)
                            .range(0.1..=100.0)
                            .speed(0.1),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Beta").size(14.0).color(text2));
                    ui.add(
                        egui::DragValue::new(&mut s.beta)
                            .range(0.0..=0.01)
                            .speed(0.0001),
                    );
                });
            });
        });
    }

    fn config_section(&mut self, ui: &mut Ui, dark: bool) {
        let text2 = theme::text_secondary(dark);

        theme::focus_block(ui, |ui| {
            theme::overline(ui, "Config", text2);
            ui.add_space(theme::SPACE_1);

            ui.label(
                RichText::new(self.config_path.display().to_string())
                    .size(12.0)
                    .monospace()
                    .color(text2),
            );

            ui.add_space(theme::SPACE_1);
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Save config")
                            .size(14.0)
                            .color(theme::primary_color(dark)),
                    )
                    .fill(egui::Color32::TRANSPARENT)
                    .stroke(egui::Stroke::new(1.0, theme::primary_color(dark)))
                    .corner_radius(theme::RADIUS_BUTTON)
                    .min_size(egui::vec2(140.0, 40.0)),
                )
                .clicked()
            {
                match config::save(&self.config_path, &self.config) {
                    Ok(()) => {
                        self.logs.push(format!(
                            "— config saved to {} —",
                            self.config_path.display()
                        ));
                        self.status_message = String::new();
                    }
                    Err(e) => {
                        self.logs.push(format!("— save failed: {e} —"));
                        self.status_message = e;
                    }
                }
            }
            theme::caption_text(
                ui,
                "Restart the server after editing to apply changes",
                text2,
            );
        });
    }
}