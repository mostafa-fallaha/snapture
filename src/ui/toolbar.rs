use std::ops::RangeInclusive;

use eframe::egui::{self, Align, Button, Layout, RichText, Stroke, Ui, color_picker, vec2};

use crate::{
    model::{
        overlay::OverlayObject,
        types::{FillStyle, RgbaColor, ShapeStyle},
    },
    tools::ToolKind,
    ui::{icons::Icon, theme},
};

const CURATED_COLORS: [(&str, RgbaColor); 7] = [
    ("Red", RgbaColor::from_rgba(255, 59, 48, 255)),
    ("Orange", RgbaColor::from_rgba(255, 149, 0, 255)),
    ("Yellow", RgbaColor::from_rgba(255, 214, 10, 255)),
    ("Green", RgbaColor::from_rgba(52, 199, 89, 255)),
    ("Cyan", RgbaColor::from_rgba(90, 200, 250, 255)),
    ("Blue", RgbaColor::from_rgba(10, 132, 255, 255)),
    ("White", RgbaColor::from_rgba(245, 247, 250, 255)),
];

#[derive(Default)]
pub struct ToolbarOutput {
    pub tool_change: Option<ToolKind>,
    pub selected_shape_style: Option<ShapeStyle>,
    pub delete_selected: bool,
    pub commit_crop: bool,
    pub cancel_crop: bool,
}

pub fn show(
    ui: &mut Ui,
    active_tool: ToolKind,
    color: &mut RgbaColor,
    new_shape_fill: &mut FillStyle,
    stroke_thickness: &mut f32,
    highlighter_thickness: &mut f32,
    highlighter_alpha: &mut u8,
    text_size: &mut f32,
    selected_overlay: Option<&OverlayObject>,
    has_pending_crop: bool,
) -> ToolbarOutput {
    let mut output = ToolbarOutput::default();
    let original_style = selected_overlay.and_then(OverlayObject::shape_style);
    let mut selected_style = original_style.cloned();

    theme::section_heading(ui, "Toolbox");
    let width = (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
    for row in ToolKind::ALL.chunks(2) {
        ui.horizontal(|ui| {
            for &tool in row {
                if Icon::Tool(tool)
                    .button(ui, tool.label(), width, active_tool == tool)
                    .clicked()
                {
                    output.tool_change = Some(tool);
                }
            }
        });
    }

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(5.0);
    let heading = if selected_style.is_some() {
        "Shape settings".into()
    } else {
        format!("{} settings", active_tool.label())
    };
    if !matches!(active_tool, ToolKind::Select | ToolKind::Crop)
        || has_pending_crop
        || selected_style.is_some()
    {
        theme::section_heading(ui, &heading);
    }
    if let Some(style) = &mut selected_style {
        palette(ui, &mut style.stroke.color);
        slider(
            ui,
            "Thickness",
            &mut style.stroke.thickness,
            1.0..=24.0,
            "px",
        );
        fill_controls(ui, &mut style.fill);
    } else if !matches!(active_tool, ToolKind::Select | ToolKind::Crop) {
        palette(ui, color);
        match active_tool {
            ToolKind::Text => {
                slider(ui, "Text size", text_size, 10.0..=96.0, "pt");
            }
            ToolKind::Highlighter => {
                slider(ui, "Thickness", highlighter_thickness, 10.0..=34.0, "px");
                opacity(ui, highlighter_alpha);
            }
            _ => {
                slider(ui, "Thickness", stroke_thickness, 1.0..=24.0, "px");
            }
        }
        if matches!(active_tool, ToolKind::Rectangle | ToolKind::Circle) {
            fill_controls(ui, new_shape_fill);
        }
    }

    if active_tool == ToolKind::Select {
        if selected_overlay.is_some() {
            output.delete_selected = ui
                .add(Button::new(
                    RichText::new("Delete selection").color(theme::DANGER),
                ))
                .on_hover_text("Delete selected object (Delete)")
                .clicked();
        } else {
            ui.label(RichText::new("Click an annotation to select it.").color(theme::TEXT_MUTED));
        }
    }
    if has_pending_crop {
        ui.label(RichText::new("Drag the handles to resize the crop.").color(theme::TEXT_MUTED));
        ui.horizontal(|ui| {
            output.commit_crop = ui
                .scope(|ui| {
                    theme::primary(ui);
                    ui.button("Apply crop")
                        .on_hover_text("Apply crop (Enter)")
                        .clicked()
                })
                .inner;
            output.cancel_crop = ui
                .button("Cancel")
                .on_hover_text("Cancel crop (Esc)")
                .clicked();
        });
    }
    if selected_style.as_ref() != original_style {
        output.selected_shape_style = selected_style;
    }
    output
}

fn palette(ui: &mut Ui, color: &mut RgbaColor) {
    ui.horizontal(|ui| {
        ui.label("Color");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().interact_size = vec2(24.0, 22.0);
            let mut custom = color.to_egui();
            if color_picker::color_edit_button_srgba(ui, &mut custom, color_picker::Alpha::Opaque)
                .on_hover_text("Choose a custom color")
                .changed()
            {
                *color = custom.into();
            }
            ui.label(theme::readout(format!(
                "#{:02X}{:02X}{:02X}",
                color.r, color.g, color.b
            )));
        });
    });
    ui.horizontal(|ui| {
        let gaps = (CURATED_COLORS.len() - 1) as f32;
        ui.spacing_mut().item_spacing.x =
            ((ui.available_width() - 24.0 * CURATED_COLORS.len() as f32) / gaps).max(0.0);
        for (name, swatch) in CURATED_COLORS {
            let selected = *color == swatch;
            let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::RadioButton,
                    ui.is_enabled(),
                    selected,
                    name,
                )
            });
            if response.clicked() {
                *color = swatch;
            }
            ui.painter()
                .circle_filled(rect.center(), 8.0, swatch.to_egui());
            if selected || response.hovered() || response.has_focus() {
                ui.painter().circle_stroke(
                    rect.center(),
                    11.0,
                    Stroke::new(
                        1.5_f32,
                        if selected {
                            theme::TEXT
                        } else {
                            theme::TEXT_MUTED
                        },
                    ),
                );
            }
            response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(name);
        }
    });
}

fn slider(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: RangeInclusive<f32>,
    unit: &str,
) -> egui::Response {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(theme::readout(format!("{value:.0} {unit}")));
        });
    });
    theme::slider(ui, value, range, ui.available_width())
}

fn opacity(ui: &mut Ui, alpha: &mut u8) {
    let mut percent = f32::from(*alpha) / 255.0 * 100.0;
    if slider(ui, "Opacity", &mut percent, 0.0..=100.0, "%").changed() {
        *alpha = (percent / 100.0 * 255.0).round() as u8;
    }
}

fn fill_controls(ui: &mut Ui, fill: &mut FillStyle) {
    ui.horizontal(|ui| {
        ui.checkbox(&mut fill.enabled, "Shape fill");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_enabled_ui(fill.enabled, |ui| {
                ui.spacing_mut().interact_size = vec2(24.0, 22.0);
                let mut rgb = [fill.color.r, fill.color.g, fill.color.b];
                if color_picker::color_edit_button_srgb(ui, &mut rgb)
                    .on_hover_text("Fill color")
                    .changed()
                {
                    let [r, g, b] = rgb;
                    fill.color = RgbaColor::from_rgba(r, g, b, fill.color.a);
                }
            });
        });
    });
    if fill.enabled {
        opacity(ui, &mut fill.color.a);
    }
}
