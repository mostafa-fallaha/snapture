use eframe::egui::{self, Align, Layout, RichText, Ui, vec2};

use crate::ui::{
    icons::{self, Icon},
    theme,
};

#[derive(Default)]
pub struct TopbarOutput {
    pub save_clicked: bool,
    pub copy_clicked: bool,
    pub extract_text_clicked: bool,
    pub undo_clicked: bool,
    pub redo_clicked: bool,
}

pub fn show(
    ui: &mut Ui,
    can_undo: bool,
    can_redo: bool,
    extracting: bool,
    saving: bool,
) -> TopbarOutput {
    let mut output = TopbarOutput::default();
    ui.horizontal(|ui| {
        icons::brand(ui);
        ui.add_space(14.0);
        ui.separator();
        ui.add_space(6.0);
        output.undo_clicked = ui
            .add_enabled_ui(can_undo, |ui| {
                Icon::Undo
                    .button(ui, "Undo", 0.0, false)
                    .on_hover_text("Undo (Ctrl+Z)")
                    .clicked()
            })
            .inner;
        output.redo_clicked = ui
            .add_enabled_ui(can_redo, |ui| {
                Icon::Redo
                    .button(ui, "Redo", 0.0, false)
                    .on_hover_text("Redo (Ctrl+Y)")
                    .clicked()
            })
            .inner;

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            output.save_clicked = ui
                .add_enabled_ui(!saving, |ui| {
                    theme::primary(ui);
                    Icon::Save
                        .button(
                            ui,
                            if saving { "Saving…" } else { "Save PNG" },
                            105.0,
                            false,
                        )
                        .on_hover_text("Save PNG (Ctrl+S)")
                        .clicked()
                })
                .inner;
            output.copy_clicked = Icon::Copy
                .button(ui, "Copy", 0.0, false)
                .on_hover_text("Copy image (Ctrl+C)")
                .clicked();
            output.extract_text_clicked = ui
                .add_enabled_ui(!extracting, |ui| {
                    Icon::Scan
                        .button(
                            ui,
                            if extracting {
                                "Extracting…"
                            } else {
                                "Extract text"
                            },
                            0.0,
                            false,
                        )
                        .on_hover_text("Extract text from the image or crop selection")
                        .clicked()
                })
                .inner;
        });
    });
    output
}

pub fn status(ui: &mut Ui, message: &str, busy: bool, count: usize) {
    ui.horizontal(|ui| {
        if busy {
            ui.add(egui::Spinner::new().size(12.0).color(theme::ACCENT));
        } else {
            let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), egui::Sense::hover());
            ui.painter()
                .circle_filled(rect.center(), 3.0, theme::TEXT_MUTED);
        }
        ui.allocate_ui_with_layout(
            vec2((ui.available_width() - 145.0).max(0.0), 18.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.add(
                    egui::Label::new(RichText::new(message).size(12.0).color(theme::TEXT_MUTED))
                        .truncate(),
                )
                .on_hover_text(message);
            },
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let unit = if count == 1 {
                "annotation"
            } else {
                "annotations"
            };
            ui.label(theme::readout(format!("{count} {unit}")));
        });
    });
}

pub fn document_bar(
    ui: &mut Ui,
    name: &str,
    dimensions: [u32; 2],
    zoom: &mut f32,
    zoom_range: std::ops::RangeInclusive<f32>,
) -> bool {
    let mut fit = false;
    ui.horizontal(|ui| {
        let (tile, _) = ui.allocate_exact_size(vec2(36.0, 36.0), egui::Sense::hover());
        ui.painter().rect_filled(tile, 8.0, theme::SECTION_BG);
        Icon::Image.paint(ui.painter(), tile.shrink(8.0), theme::TEXT_MUTED);
        let title_width = (ui.available_width() - 274.0).max(60.0);
        ui.allocate_ui_with_layout(
            vec2(title_width, 38.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(egui::Label::new(RichText::new(name).size(16.0).strong()).truncate())
                    .on_hover_text(name);
                ui.label(theme::readout(format!(
                    "{} × {} px",
                    dimensions[0], dimensions[1]
                )));
            },
        );

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            fit = Icon::Fit
                .button(ui, "Fit", 0.0, false)
                .on_hover_text("Fit image to canvas")
                .clicked();
            ui.separator();
            ui.label(theme::readout(format!("{zoom:.2}×")))
                .on_hover_text("Zoom relative to fit");
            theme::slider(ui, zoom, zoom_range, 96.0).on_hover_text("Zoom (Ctrl+scroll)");
        });
    });
    fit
}
