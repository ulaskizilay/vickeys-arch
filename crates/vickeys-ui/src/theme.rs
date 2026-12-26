//! Dark control-panel theme and small custom widgets for `vickeys-ui`.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Response, RichText, Sense, Stroke,
    Ui, Vec2,
};

pub const BG: Color32 = Color32::from_rgb(0x0f, 0x10, 0x1a);
pub const PANEL: Color32 = Color32::from_rgb(0x15, 0x16, 0x23);
pub const CARD: Color32 = Color32::from_rgb(0x19, 0x1b, 0x2b);
pub const CARD_HOVER: Color32 = Color32::from_rgb(0x26, 0x28, 0x40);
pub const BORDER: Color32 = Color32::from_rgb(0x37, 0x39, 0x51);
pub const TEXT: Color32 = Color32::from_rgb(0xe8, 0xec, 0xf6);
pub const MUTED: Color32 = Color32::from_rgb(0xa2, 0xa8, 0xc2);
pub const ACCENT: Color32 = Color32::from_rgb(0xb8, 0xae, 0xff);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x35, 0x2d, 0x59);
pub const OK: Color32 = Color32::from_rgb(0x3d, 0xdc, 0x97);
pub const WARN: Color32 = Color32::from_rgb(0xff, 0xc4, 0x4d);
pub const DANGER: Color32 = Color32::from_rgb(0xff, 0x5c, 0x7a);

/// Installs fonts, spacing, and colors on the egui context.
pub fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style
            .text_styles
            .insert(egui::TextStyle::Heading, FontId::proportional(24.0));
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Small, FontId::proportional(12.0));
        style
            .text_styles
            .insert(egui::TextStyle::Monospace, FontId::monospace(13.0));

        let mut visuals = egui::Visuals::dark();
        visuals.dark_mode = true;
        visuals.panel_fill = BG;
        visuals.window_fill = PANEL;
        visuals.extreme_bg_color = Color32::from_rgb(0x0e, 0x11, 0x17);
        visuals.faint_bg_color = Color32::from_rgb(0x14, 0x18, 0x22);

        visuals.hyperlink_color = ACCENT;
        visuals.warn_fg_color = WARN;
        visuals.error_fg_color = DANGER;
        visuals.window_corner_radius = CornerRadius::same(14);
        visuals.window_stroke = Stroke::new(1.0, BORDER);
        visuals.selection.bg_fill = ACCENT_DIM;
        visuals.selection.stroke = Stroke::new(1.0, ACCENT);

        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = CARD;
        widgets.noninteractive.weak_bg_fill = CARD;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.noninteractive.corner_radius = CornerRadius::same(9);

        widgets.inactive.bg_fill = Color32::from_rgb(0x22, 0x28, 0x36);
        widgets.inactive.weak_bg_fill = CARD;
        widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
        widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.inactive.corner_radius = CornerRadius::same(9);

        widgets.hovered.bg_fill = Color32::from_rgb(0x2b, 0x33, 0x45);
        widgets.hovered.weak_bg_fill = CARD_HOVER;
        widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x35, 0x3e, 0x52));
        widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.hovered.corner_radius = CornerRadius::same(9);

        widgets.active.bg_fill = Color32::from_rgb(0x0c, 0x6e, 0x88);
        widgets.active.weak_bg_fill = ACCENT_DIM;
        widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
        widgets.active.fg_stroke = Stroke::new(1.0, ACCENT);
        widgets.active.corner_radius = CornerRadius::same(9);

        widgets.open.bg_fill = CARD_HOVER;
        widgets.open.weak_bg_fill = CARD_HOVER;
        widgets.open.bg_stroke = Stroke::new(1.0, BORDER);
        widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.open.corner_radius = CornerRadius::same(9);

        style.visuals = visuals;
        style.spacing.item_spacing = Vec2::new(10.0, 10.0);
        style.spacing.button_padding = Vec2::new(14.0, 8.0);
        style.spacing.interact_size = Vec2::new(44.0, 32.0);
        style.spacing.slider_width = 240.0;
        style.animation_time = 0.12;
    });
}

/// Rounded panel used for every settings block.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Small muted caption text.
pub fn hint(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).size(12.0).color(MUTED)
}

/// Section heading inside a card.
pub fn card_title(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text.into()).size(16.0).strong());
}

/// Primary page heading.
pub fn page_header(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).size(32.0).strong().color(TEXT));
    ui.add_space(16.0);
}

pub fn toolbar_title(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).size(26.0).strong().color(TEXT));
}

pub fn primary_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).color(BG).strong()).fill(ACCENT)
}

/// Pill-shaped status label.
pub fn pill(ui: &mut Ui, text: &str, color: Color32) {
    Frame::new()
        .fill(color.gamma_multiply(0.16))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.5)))
        .corner_radius(CornerRadius::same(99))
        .inner_margin(Margin::symmetric(11, 5))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(color));
        });
}

/// Animated on/off switch. Returns the response; use `changed()` to react.
pub fn toggle(ui: &mut Ui, value: &mut bool) -> Response {
    let size = Vec2::new(46.0, 26.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let amount = ui.ctx().animate_bool(response.id, *value);
    let track = if *value {
        ACCENT
    } else {
        Color32::from_rgb(0x2b, 0x32, 0x42)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(13), track);
    let knob_x = rect.left() + 13.0 + (rect.width() - 26.0) * amount;
    let knob = if *value { BG } else { MUTED };
    ui.painter()
        .circle_filled(egui::pos2(knob_x, rect.center().y), 9.5, knob);
    response
}

/// Navigation button with a persistent selected state.
pub fn nav_item(ui: &mut Ui, title: &str, selected: bool) -> Response {
    let text =
        RichText::new(title)
            .size(14.0)
            .strong()
            .color(if selected { ACCENT } else { MUTED });
    let button = egui::Button::new(text).selected(selected);
    ui.add(button)
}

/// Fixed-height drop target.
pub fn drop_zone(ui: &mut Ui, text: &str) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 58.0), Sense::hover());
    let border = if response.hovered() { ACCENT } else { BORDER };
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(10),
        Color32::from_rgb(0x12, 0x16, 0x1f),
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(12.5),
        if response.hovered() { ACCENT } else { MUTED },
    );
    response
}
