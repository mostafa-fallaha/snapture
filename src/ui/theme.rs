use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, Shadow, Stroke, vec2};

pub const APP_BG: Color32 = Color32::from_rgb(20, 21, 24);
pub const PANEL_BG: Color32 = Color32::from_rgb(31, 32, 35);
pub const SECTION_BG: Color32 = Color32::from_rgb(40, 41, 45);
pub const SECTION_BG_HOVER: Color32 = Color32::from_rgb(53, 53, 58);
pub const INPUT_BG: Color32 = Color32::from_rgb(24, 25, 28);
pub const BORDER: Color32 = Color32::from_rgb(59, 60, 65);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(91, 91, 98);
pub const TEXT: Color32 = Color32::from_rgb(245, 242, 236);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(176, 175, 177);
pub const ACCENT: Color32 = Color32::from_rgb(253, 185, 82);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(255, 205, 129);
pub const ACCENT_ACTIVE: Color32 = Color32::from_rgb(211, 146, 57);
pub const SUCCESS: Color32 = Color32::from_rgb(84, 182, 130);
pub const DANGER: Color32 = Color32::from_rgb(204, 92, 92);

pub const INK: Color32 = Color32::from_rgb(38, 30, 18);
pub const GRID: Color32 = Color32::from_rgb(51, 52, 56);

pub const CONTROL_HEIGHT: f32 = 34.0;

pub fn apply(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.button_padding = vec2(11.0, 6.0);
    style.spacing.interact_size = vec2(40.0, CONTROL_HEIGHT);
    style.spacing.slider_width = 122.0;
    style.spacing.text_edit_width = 220.0;
    style.spacing.window_margin = Margin::same(12);

    let visuals = &mut style.visuals;
    *visuals = egui::Visuals::dark();
    visuals.override_text_color = None;
    visuals.weak_text_color = Some(TEXT_MUTED);
    visuals.panel_fill = APP_BG;
    visuals.faint_bg_color = PANEL_BG;
    visuals.extreme_bg_color = INPUT_BG;
    visuals.text_edit_bg_color = Some(INPUT_BG);
    visuals.code_bg_color = INPUT_BG;
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.window_shadow = Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
    visuals.window_fill = PANEL_BG;
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.popup_shadow = Shadow {
        offset: [0, 8],
        blur: 22,
        spread: 0,
        color: Color32::from_black_alpha(96),
    };
    visuals.selection.bg_fill =
        Color32::from_rgba_unmultiplied(ACCENT.r(), ACCENT.g(), ACCENT.b(), 52);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.hyperlink_color = ACCENT_HOVER;
    visuals.warn_fg_color = Color32::from_rgb(232, 168, 84);
    visuals.error_fg_color = DANGER;
    visuals.button_frame = true;
    visuals.slider_trailing_fill = true;
    visuals.handle_shape = egui::style::HandleShape::Circle;

    visuals.widgets.noninteractive.bg_fill = PANEL_BG;
    visuals.widgets.noninteractive.weak_bg_fill = PANEL_BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(10);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);

    visuals.widgets.inactive.bg_fill = SECTION_BG;
    visuals.widgets.inactive.weak_bg_fill = SECTION_BG;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);

    visuals.widgets.hovered.bg_fill = SECTION_BG_HOVER;
    visuals.widgets.hovered.weak_bg_fill = SECTION_BG_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);

    visuals.widgets.active.bg_fill = SECTION_BG_HOVER;
    visuals.widgets.active.weak_bg_fill = SECTION_BG_HOVER;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_HOVER);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT);

    visuals.widgets.open = visuals.widgets.active;

    ctx.set_style(style);
}

pub fn topbar_frame() -> Frame {
    Frame::new()
        .fill(PANEL_BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .inner_margin(Margin::symmetric(18, 13))
}

pub fn sidebar_frame() -> Frame {
    Frame::new()
        .fill(PANEL_BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .inner_margin(Margin::same(16))
}

pub fn central_frame() -> Frame {
    Frame::new().fill(APP_BG).inner_margin(Margin::same(16))
}

pub fn readout(value: impl Into<String>) -> egui::RichText {
    egui::RichText::new(value)
        .monospace()
        .size(11.5)
        .color(TEXT_MUTED)
}

pub fn section_heading(ui: &mut egui::Ui, title: &str) {
    ui.label(egui::RichText::new(title).size(16.0).strong().color(TEXT));
    ui.add_space(3.0);
}

pub fn primary(ui: &mut egui::Ui) {
    let widgets = &mut ui.visuals_mut().widgets;
    for (style, fill) in [
        (&mut widgets.inactive, ACCENT),
        (&mut widgets.hovered, ACCENT_HOVER),
        (&mut widgets.active, ACCENT_ACTIVE),
    ] {
        style.bg_fill = fill;
        style.weak_bg_fill = fill;
        style.bg_stroke = Stroke::new(1.0_f32, fill);
        style.fg_stroke.color = INK;
    }
}

pub fn slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    width: f32,
) -> egui::Response {
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = width;
        ui.spacing_mut().interact_size.y = 20.0;
        ui.visuals_mut().selection.bg_fill = ACCENT_ACTIVE;
        ui.spacing_mut().slider_rail_height = 5.0;
        ui.visuals_mut().widgets.inactive.bg_fill = BORDER;
        ui.visuals_mut().widgets.inactive.fg_stroke = Stroke::new(1.5_f32, ACCENT_HOVER);
        ui.add(
            egui::Slider::new(value, range)
                .show_value(false)
                .clamping(egui::SliderClamping::Edits),
        )
    })
    .inner
}

pub fn floating_frame() -> Frame {
    Frame::new()
        .fill(PANEL_BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
        .shadow(Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(92),
        })
}
