//! One UI design tokens → egui `Style` / `Visuals`.
//!
//! Tokens from the One UI design system (taehyub/my_oneui_designsystem):
//! both palettes are independently tuned, never inversions of each other.

// The app doesn't use every One UI helper at once; keep them all available.
#![allow(dead_code)]

use egui::{
    Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, Style, TextStyle, Vec2, Visuals,
};

// ── Light tokens ────────────────────────────────────────────────────────────
const LIGHT_BG: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const LIGHT_SURFACE: Color32 = Color32::from_rgb(0xF6, 0xF6, 0xF6);
const LIGHT_SURFACE_VARIANT: Color32 = Color32::from_rgb(0xEE, 0xEE, 0xEE);
const LIGHT_SURFACE_ELEVATED: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const LIGHT_TEXT: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
const LIGHT_TEXT_SECONDARY: Color32 = Color32::from_rgb(0x66, 0x66, 0x66);
const LIGHT_TEXT_TERTIARY: Color32 = Color32::from_rgb(0x99, 0x99, 0x99);
const LIGHT_PRIMARY: Color32 = Color32::from_rgb(0x03, 0x81, 0xFE);
const LIGHT_PRIMARY_DARK: Color32 = Color32::from_rgb(0x00, 0x72, 0xDE);
const LIGHT_CONTROL_ACTIVATED: Color32 = Color32::from_rgb(0x3E, 0x91, 0xFF);
const LIGHT_ON_PRIMARY: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const LIGHT_OUTLINE: Color32 = Color32::from_rgba_premultiplied(0x00, 0x00, 0x00, 26); // 10%

// ── Dark tokens ─────────────────────────────────────────────────────────────
const DARK_BG: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
const DARK_SURFACE: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
const DARK_SURFACE_VARIANT: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x2A);
const DARK_SURFACE_ELEVATED: Color32 = Color32::from_rgb(0x25, 0x25, 0x25);
const DARK_TEXT: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const DARK_TEXT_SECONDARY: Color32 = Color32::from_rgb(0x99, 0x99, 0x99);
const DARK_TEXT_TERTIARY: Color32 = Color32::from_rgb(0x66, 0x66, 0x66);
const DARK_PRIMARY: Color32 = Color32::from_rgb(0x3E, 0x91, 0xFF);
const DARK_PRIMARY_DARK: Color32 = Color32::from_rgb(0x32, 0x7B, 0xCC);
const DARK_CONTROL_ACTIVATED: Color32 = Color32::from_rgb(0x3E, 0x91, 0xFF);
const DARK_ON_PRIMARY: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const DARK_OUTLINE: Color32 = Color32::from_rgba_premultiplied(0xFF, 0xFF, 0xFF, 26);

// ── Semantic (both modes) ───────────────────────────────────────────────────
const POSITIVE: Color32 = Color32::from_rgb(0x0A, 0xA6, 0x4E);
const NEGATIVE: Color32 = Color32::from_rgb(0xD9, 0x3B, 0x30);
const WARNING: Color32 = Color32::from_rgb(0xE8, 0x95, 0x00);

// ── Radius hierarchy ────────────────────────────────────────────────────────
pub const RADIUS_BUTTON: CornerRadius = CornerRadius::same(18);
pub const RADIUS_CARD: CornerRadius = CornerRadius::same(16);
pub const RADIUS_DIALOG: CornerRadius = CornerRadius::same(26);
pub const RADIUS_PILL: CornerRadius = CornerRadius::same(24);

// ── Spacing (8px base unit) ─────────────────────────────────────────────────
pub const SPACE_1: f32 = 8.0;
pub const SPACE_2: f32 = 16.0;
pub const SPACE_3: f32 = 24.0;

pub fn oneui_style(dark: bool) -> Style {
    let mut style = Style::default();

    // ── Spacing ──
    style.spacing.item_spacing = Vec2::new(SPACE_2, SPACE_1);
    style.spacing.indent = 20.0;
    style.spacing.button_padding = Vec2::new(SPACE_3, 12.0); // 48px-ish tall buttons
    style.spacing.window_margin = Margin::same(SPACE_3 as i8);
    style.spacing.slider_width = 200.0;
    style.spacing.combo_width = 160.0;

    // ── Widget rounding ──
    style.visuals.widgets.noninteractive.corner_radius = RADIUS_BUTTON;
    style.visuals.widgets.inactive.corner_radius = RADIUS_BUTTON;
    style.visuals.widgets.hovered.corner_radius = RADIUS_BUTTON;
    style.visuals.widgets.active.corner_radius = RADIUS_BUTTON;

    // ── Typography (One UI scale) ──
    // Body 16px, Button 14px medium, Caption 12px, Section title 22px,
    // Card title 18px, Page title 28px, Display 34px.
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(16.0, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::new(14.0, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::new(12.0, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::new(22.0, FontFamily::Proportional));

    style.visuals = oneui_visuals(dark);

    style
}

pub fn primary_color(dark: bool) -> Color32 {
    if dark { DARK_PRIMARY } else { LIGHT_PRIMARY }
}

pub fn oneui_visuals(dark: bool) -> Visuals {
    let (bg, surface, surface_var, surface_el, text, primary, activated, on_primary, outline) =
        if dark {
            (
                DARK_BG,
                DARK_SURFACE,
                DARK_SURFACE_VARIANT,
                DARK_SURFACE_ELEVATED,
                DARK_TEXT,
                DARK_PRIMARY,
                DARK_CONTROL_ACTIVATED,
                DARK_ON_PRIMARY,
                DARK_OUTLINE,
            )
        } else {
            (
                LIGHT_BG,
                LIGHT_SURFACE,
                LIGHT_SURFACE_VARIANT,
                LIGHT_SURFACE_ELEVATED,
                LIGHT_TEXT,
                LIGHT_PRIMARY,
                LIGHT_CONTROL_ACTIVATED,
                LIGHT_ON_PRIMARY,
                LIGHT_OUTLINE,
            )
        };

    let mut visuals = if dark { Visuals::dark() } else { Visuals::light() };

    // ── Panel / window colors ──
    visuals.panel_fill = bg;
    visuals.window_fill = surface;
    visuals.window_stroke = Stroke::new(1.0, outline);
    visuals.faint_bg_color = surface_var;
    visuals.extreme_bg_color = surface;

    // ── Override / selection ──
    visuals.selection.bg_fill = primary.linear_multiply(0.25);
    visuals.selection.stroke = Stroke::new(1.0, activated);
    visuals.hyperlink_color = primary;

    // ── Noninteractive (cards, backgrounds) ──
    visuals.widgets.noninteractive.bg_fill = surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, outline);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, text);
    visuals.widgets.noninteractive.weak_bg_fill = surface_var;

    // ── Inactive (default buttons, sliders) ──
    visuals.widgets.inactive.bg_fill = surface_var;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, text);
    visuals.widgets.inactive.weak_bg_fill = surface_var;

    // ── Hovered (10% darker contained) ──
    visuals.widgets.hovered.bg_fill = surface_var;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, outline);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, text);
    visuals.widgets.hovered.weak_bg_fill = if dark { surface_el } else { LIGHT_SURFACE_VARIANT };

    // ── Active (pressed) ──
    visuals.widgets.active.bg_fill = activated;
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, on_primary);
    visuals.widgets.active.weak_bg_fill = activated;

    // ── Open (combos, etc.) ──
    visuals.widgets.open.bg_fill = surface_var;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, text);

    visuals
}

/// Contained primary button (Samsung Blue, 18px radius, 48px tall).
pub fn primary_button(ui: &mut egui::Ui, text: &str, dark: bool) -> egui::Response {
    let (primary, on_primary) = if dark {
        (DARK_PRIMARY, DARK_ON_PRIMARY)
    } else {
        (LIGHT_PRIMARY, LIGHT_ON_PRIMARY)
    };

    ui.add(
        egui::Button::new(egui::RichText::new(text).color(on_primary).size(14.0))
            .fill(primary)
            .stroke(Stroke::NONE)
            .corner_radius(RADIUS_BUTTON)
            .min_size(Vec2::new(0.0, 40.0)),
    )
}

/// Flat button (transparent bg, primary text).
pub fn flat_button(ui: &mut egui::Ui, text: &str, dark: bool) -> egui::Response {
    let primary = if dark { DARK_PRIMARY } else { LIGHT_PRIMARY };
    ui.add(
        egui::Button::new(egui::RichText::new(text).color(primary).size(14.0))
            .fill(egui::Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(RADIUS_BUTTON)
            .min_size(Vec2::new(0.0, 40.0)),
    )
}

/// Focus block: a rounded surface-colored content group.
///
/// Always spans the full available width (One UI cards are uniform), even
/// when the content inside is narrow.
pub fn focus_block(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    let frame = egui::Frame::group(ui.style())
        .fill(if ui.visuals().dark_mode { DARK_SURFACE } else { LIGHT_SURFACE })
        .corner_radius(RADIUS_CARD)
        .inner_margin(Margin::same(SPACE_2 as i8));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        add_contents(ui);
    });
}

/// Overline label ("STEP 1", section kicker) — 11px uppercase.
pub fn overline(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(11.0)
            .color(color)
            .extra_letter_spacing(0.5),
    );
}

pub fn section_title(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.label(egui::RichText::new(text).size(22.0).color(color));
}

pub fn card_title(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.label(egui::RichText::new(text).size(18.0).color(color));
}

pub fn body_text(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.label(egui::RichText::new(text).size(16.0).color(color));
}

pub fn caption_text(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.label(egui::RichText::new(text).size(12.0).color(color));
}

// Re-export semantic colors for the app.
pub fn semantic_positive(dark: bool) -> Color32 { if dark { Color32::from_rgb(0x2B, 0xD6, 0x71) } else { POSITIVE } }
pub fn semantic_negative(dark: bool) -> Color32 { if dark { Color32::from_rgb(0xFF, 0x6E, 0x6E) } else { NEGATIVE } }
pub fn semantic_warning(dark: bool) -> Color32 { if dark { Color32::from_rgb(0xFF, 0xB7, 0x4D) } else { WARNING } }

pub fn text_secondary(dark: bool) -> Color32 { if dark { DARK_TEXT_SECONDARY } else { LIGHT_TEXT_SECONDARY } }
pub fn text_tertiary(dark: bool) -> Color32 { if dark { DARK_TEXT_TERTIARY } else { LIGHT_TEXT_TERTIARY } }
pub fn bg(dark: bool) -> Color32 { if dark { DARK_BG } else { LIGHT_BG } }
pub fn surface(dark: bool) -> Color32 { if dark { DARK_SURFACE } else { LIGHT_SURFACE } }
pub fn surface_elevated(dark: bool) -> Color32 { if dark { DARK_SURFACE_ELEVATED } else { LIGHT_SURFACE_ELEVATED } }
pub fn text_primary(dark: bool) -> Color32 { if dark { DARK_TEXT } else { LIGHT_TEXT } }
pub fn outline(dark: bool) -> Color32 { if dark { DARK_OUTLINE } else { LIGHT_OUTLINE } }