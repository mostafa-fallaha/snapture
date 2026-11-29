use std::{cell::Cell, path::Path, rc::Rc};

use eframe::egui::{self, Align2, Color32, Event, PointerButton, Pos2, Rect, pos2, vec2};
use image::RgbaImage;

use crate::{
    error::{AppResult, SnaptureError},
    ui::{icons::Icon, theme},
};

pub fn select_region(source: &Path) -> AppResult<Option<RgbaImage>> {
    let image = image::ImageReader::open(source)?
        .with_guessed_format()?
        .decode()?
        .into_rgba8();
    let result = Rc::new(Cell::new(None));
    let selected = Rc::clone(&result);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Snapture region picker")
            .with_decorations(false)
            .with_fullscreen(true),
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "Snapture region picker",
        options,
        Box::new(move |_| {
            Ok(Box::new(Picker {
                image,
                texture: None,
                anchor: None,
                selected,
            }))
        }),
    )
    .map_err(|e| SnaptureError::Message(format!("could not open region picker: {e}")))?;
    Ok(result.take())
}

struct Picker {
    image: RgbaImage,
    texture: Option<egui::TextureHandle>,
    anchor: Option<Pos2>,
    selected: Rc<Cell<Option<RgbaImage>>>,
}

fn pixel_region(
    frame: Rect,
    start: Pos2,
    end: Pos2,
    size: (u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    let region = Rect::from_two_pos(start, end).intersect(frame);
    if !frame.is_positive() || !region.is_positive() {
        return None;
    }
    let scale = vec2(
        size.0 as f32 / frame.width(),
        size.1 as f32 / frame.height(),
    );
    let low = (region.min - frame.min) * scale;
    let high = (region.max - frame.min) * scale;
    let x = low.x.floor() as u32;
    let y = low.y.floor() as u32;
    let right = (high.x.ceil() as u32).min(size.0);
    let bottom = (high.y.ceil() as u32).min(size.1);
    (right > x && bottom > y).then(|| (x, y, right - x, bottom - y))
}

impl eframe::App for Picker {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let size = self.image.dimensions();
        let texture = self.texture.get_or_insert_with(|| {
            let limit = ctx.input(|i| i.max_texture_side) as u32;
            let preview;
            let pixels = if size.0.max(size.1) > limit {
                let ratio = limit as f64 / size.0.max(size.1) as f64;
                preview = image::imageops::thumbnail(
                    &self.image,
                    ((size.0 as f64 * ratio).round() as u32).max(1),
                    ((size.1 as f64 * ratio).round() as u32).max(1),
                );
                &preview
            } else {
                &self.image
            };
            ctx.load_texture(
                "Frozen desktop",
                egui::ColorImage::from_rgba_unmultiplied(
                    [pixels.width() as usize, pixels.height() as usize],
                    pixels.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            )
        });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                let dimensions = vec2(size.0 as f32, size.1 as f32);
                let scale = (screen.width() / dimensions.x).min(screen.height() / dimensions.y);
                let frame = Rect::from_center_size(screen.center(), dimensions * scale);
                let painter = ui.painter();
                let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
                painter.image(texture.id(), frame, uv, Color32::from_gray(165));
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                let region = ui.input(|i| {
                    for event in &i.events {
                        if let Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            ..
                        } = event
                        {
                            if *pressed {
                                self.anchor = frame.contains(*pos).then_some(*pos);
                            } else if let Some(start) = self.anchor.take()
                                && let Some((x, y, w, h)) = pixel_region(frame, start, *pos, size)
                            {
                                return Some((x, y, w, h));
                            }
                        }
                    }
                    None
                });
                if let Some((x, y, w, h)) = region {
                    self.selected.set(Some(
                        image::imageops::crop_imm(&self.image, x, y, w, h).to_image(),
                    ));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                let instruction = if let Some(start) = self.anchor
                    && let Some(end) = ctx.pointer_latest_pos()
                {
                    let selection = Rect::from_two_pos(start, frame.clamp(end));
                    painter.with_clip_rect(selection).image(
                        texture.id(),
                        frame,
                        uv,
                        Color32::WHITE,
                    );
                    painter.rect_stroke(
                        selection,
                        0.,
                        (1.5_f32, theme::ACCENT),
                        egui::StrokeKind::Inside,
                    );
                    pixel_region(frame, start, end, size)
                        .map(|(_, _, w, h)| format!("{w} × {h} px    ·    Release to capture"))
                        .unwrap_or_else(|| "Drag to select a region".into())
                } else {
                    "Drag to capture    ·    Esc to cancel".into()
                };
                let text = painter.layout_no_wrap(
                    instruction,
                    egui::FontId::proportional(14.0),
                    theme::TEXT,
                );
                let badge = Align2::CENTER_TOP.anchor_size(
                    screen.center_top() + vec2(0.0, 20.0),
                    text.size() + vec2(52.0, 18.0),
                );
                painter.rect_filled(badge, 12.0, theme::PANEL_BG);
                painter.rect_stroke(
                    badge,
                    12.0,
                    (1.0_f32, theme::BORDER_STRONG),
                    egui::StrokeKind::Inside,
                );
                let mark = Rect::from_center_size(
                    pos2(badge.left() + 20.0, badge.center().y),
                    vec2(20.0, 20.0),
                );
                Icon::Capture.paint(painter, mark, theme::ACCENT);
                painter.galley(
                    pos2(badge.left() + 38.0, badge.center().y - text.size().y * 0.5),
                    text,
                    theme::TEXT,
                );
            });
    }
}
