use std::{cell::Cell, path::Path, rc::Rc};

use eframe::egui::{self, Align2, Color32, Event, PointerButton, Pos2, Rect, pos2, vec2};
use image::{RgbaImage, math::Rect as ImageRect};

use super::displays::{DesktopLayout, DisplaySelection};

use crate::{
    error::{AppResult, SnaptureError},
    ui::{icons::Icon, theme},
};

const CAPTURE_INSTRUCTION: &str = "Drag to capture    ·    Esc to cancel";
const CAPTURE_OVERLAY_FONT: egui::FontId = egui::FontId::proportional(14.0);

pub(super) fn select_region(
    source: &Path,
    layout: Option<&DesktopLayout>,
) -> AppResult<Option<RgbaImage>> {
    let mut image = image::ImageReader::open(source)?
        .with_guessed_format()?
        .decode()?
        .into_rgba8();
    let (displays, can_capture_full_screen) =
        match layout.and_then(|layout| layout.selection(image.dimensions())) {
            Some(DisplaySelection::FullImage) => (Vec::new(), true),
            Some(DisplaySelection::AtPointer(region)) => {
                image = crop_display(&image, region);
                (Vec::new(), true)
            }
            Some(DisplaySelection::Choose(displays)) => (displays, false),
            None => (Vec::new(), false),
        };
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
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            Ok(Box::new(Picker {
                image,
                displays,
                can_capture_full_screen,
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
    displays: Vec<ImageRect>,
    can_capture_full_screen: bool,
    texture: Option<egui::TextureHandle>,
    anchor: Option<Pos2>,
    selected: Rc<Cell<Option<RgbaImage>>>,
}

fn crop_display(image: &RgbaImage, region: ImageRect) -> RgbaImage {
    image::imageops::crop_imm(image, region.x, region.y, region.width, region.height).to_image()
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
        if self.image.is_empty() {
            return;
        }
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
        let texture = texture.id();

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                let dimensions = vec2(size.0 as f32, size.1 as f32);
                let scale = (screen.width() / dimensions.x).min(screen.height() / dimensions.y);
                let frame = Rect::from_center_size(screen.center(), dimensions * scale);
                let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
                if !self.displays.is_empty() {
                    if let Some(display) =
                        choose_display(ui, screen, frame, scale, texture, &self.displays)
                    {
                        self.image = crop_display(&self.image, display);
                        self.texture = None;
                        self.displays.clear();
                        self.can_capture_full_screen = true;
                        ctx.request_repaint();
                    }
                    return;
                }

                ui.painter()
                    .image(texture, frame, uv, Color32::from_gray(165));
                let overlay_top = screen.center_top() + vec2(0.0, 20.0);
                let full_screen_button = (self.can_capture_full_screen && self.anchor.is_none())
                    .then(|| show_capture_overlay(ui, overlay_top));
                if full_screen_button
                    .as_ref()
                    .is_some_and(egui::Response::clicked)
                {
                    self.selected.set(Some(std::mem::take(&mut self.image)));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }

                let button_contains = |pos| {
                    full_screen_button
                        .as_ref()
                        .is_some_and(|button| button.rect.contains(pos))
                };
                if self.anchor.is_some()
                    || (ui.rect_contains_pointer(frame)
                        && !full_screen_button
                            .as_ref()
                            .is_some_and(egui::Response::hovered))
                {
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                }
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
                                self.anchor = (frame.contains(*pos) && !button_contains(*pos))
                                    .then_some(*pos);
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
                if full_screen_button.is_some() {
                    return;
                }
                let painter = ui.painter();
                if let Some(start) = self.anchor
                    && let Some(end) = ctx.pointer_latest_pos()
                {
                    let selection = Rect::from_two_pos(start, frame.clamp(end));
                    painter
                        .with_clip_rect(selection)
                        .image(texture, frame, uv, Color32::WHITE);
                    painter.rect_stroke(
                        selection,
                        0.,
                        (1.5_f32, theme::ACCENT),
                        egui::StrokeKind::Inside,
                    );
                    let instruction = pixel_region(frame, start, end, size)
                        .map(|(_, _, w, h)| format!("{w} × {h} px    ·    Release to capture"))
                        .unwrap_or_else(|| "Drag to select a region".into());
                    paint_instruction(painter, overlay_top, instruction);
                } else {
                    paint_instruction(painter, overlay_top, CAPTURE_INSTRUCTION.into());
                    if self.can_capture_full_screen && self.anchor.is_none() {
                        ctx.request_repaint();
                    }
                }
            });
    }
}

fn choose_display(
    ui: &egui::Ui,
    screen: Rect,
    frame: Rect,
    scale: f32,
    texture: egui::TextureId,
    displays: &[ImageRect],
) -> Option<ImageRect> {
    let painter = ui.painter();
    let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
    let mut selected = None;
    for (index, &display) in displays.iter().enumerate() {
        let rect = Rect::from_min_size(
            frame.min + vec2(display.x as f32, display.y as f32) * scale,
            vec2(display.width as f32, display.height as f32) * scale,
        );
        let label = format!("Display {}", index + 1);
        let response = ui.interact(rect, ui.id().with(index), egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &label));
        let active = response.hovered() || response.has_focus();
        painter.with_clip_rect(rect).image(
            texture,
            frame,
            uv,
            if active {
                Color32::WHITE
            } else {
                Color32::from_gray(165)
            },
        );
        let border = if active {
            theme::ACCENT
        } else {
            theme::BORDER_STRONG
        };
        painter.rect_stroke(rect, 0.0, (2.0, border), egui::StrokeKind::Inside);
        let text = painter.layout_no_wrap(label, egui::FontId::proportional(16.0), theme::TEXT);
        let badge = Rect::from_center_size(rect.center(), text.size() + vec2(24.0, 12.0));
        painter.rect_filled(badge, 8.0, theme::PANEL_BG);
        painter.galley(rect.center() - text.size() * 0.5, text, theme::TEXT);

        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            selected = Some(display);
        }
    }
    paint_instruction(
        painter,
        screen.center_top() + vec2(0.0, 20.0),
        "Choose a display    ·    Esc to cancel".into(),
    );
    selected
}

fn show_capture_overlay(ui: &mut egui::Ui, top_center: Pos2) -> egui::Response {
    let button_width = 96.0;
    let gap = 8.0;
    let badge = paint_instruction(
        ui.painter(),
        top_center - vec2((button_width + gap) / 2.0, 0.0),
        CAPTURE_INSTRUCTION.into(),
    );
    let rect = Rect::from_min_size(
        badge.right_top() + vec2(gap, 0.0),
        vec2(button_width, badge.height()),
    );
    let label = egui::RichText::new("Full screen").font(CAPTURE_OVERLAY_FONT);
    let button = egui::Button::new(label).corner_radius(12);
    ui.scope(|ui| {
        let style = &mut ui.visuals_mut().widgets.inactive;
        style.weak_bg_fill = theme::PANEL_BG;
        style.bg_stroke = egui::Stroke::new(1.0_f32, theme::BORDER_STRONG);
        ui.place(rect, button)
    })
    .inner
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn paint_instruction(painter: &egui::Painter, top_center: Pos2, instruction: String) -> Rect {
    let text = painter.layout_no_wrap(instruction, CAPTURE_OVERLAY_FONT, theme::TEXT);
    let badge = Align2::CENTER_TOP.anchor_size(top_center, text.size() + vec2(52.0, 18.0));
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
    badge
}

#[cfg(test)]
mod tests {
    use eframe::App as _;
    use image::Rgba;

    use super::*;

    #[test]
    fn choosing_a_display_limits_the_next_capture_to_that_display() {
        for full_screen in [false, true] {
            let image = capture_from_chosen_display(full_screen);
            if full_screen {
                assert_eq!(image.dimensions(), (100, 100));
            } else {
                assert_eq!(image.dimensions(), (90, 20));
            }
            assert!(image.pixels().all(|pixel| *pixel == Rgba([0, 0, 255, 255])));
        }
    }

    fn capture_from_chosen_display(full_screen: bool) -> RgbaImage {
        let first_display = Rgba([255, 0, 0, 255]);
        let second_display = Rgba([0, 0, 255, 255]);
        let selected = Rc::new(Cell::new(None));
        let mut picker = Picker {
            image: RgbaImage::from_fn(200, 100, |x, _| {
                if x < 100 {
                    first_display
                } else {
                    second_display
                }
            }),
            displays: [0, 100]
                .map(|x| ImageRect {
                    x,
                    y: 0,
                    width: 100,
                    height: 100,
                })
                .to_vec(),
            can_capture_full_screen: false,
            texture: None,
            anchor: None,
            selected: Rc::clone(&selected),
        };
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut render = |events| render_frame(&ctx, &mut picker, events);

        let display = pos2(300., 200.);
        render(vec![Event::PointerMoved(display)]);
        render(vec![button(display, true)]);
        render(vec![button(display, false)]);
        assert!(selected.take().is_none());

        let full_screen_button = pos2(330., 36.);
        render(vec![Event::PointerMoved(full_screen_button)]);
        render(vec![button(full_screen_button, true)]);
        if full_screen {
            render(vec![button(full_screen_button, false)]);
        } else {
            let start = pos2(40., 180.);
            let end = pos2(420., 260.);
            render(vec![Event::PointerMoved(start), button(start, false)]);
            assert!(selected.take().is_none());
            render(vec![button(start, true)]);
            render(vec![Event::PointerMoved(end), button(end, false)]);
        }
        selected.take().unwrap()
    }

    #[test]
    fn unmapped_image_still_allows_cancelling_without_a_capture() {
        let mut picker = Picker {
            image: RgbaImage::from_pixel(100, 100, Rgba([255, 0, 0, 255])),
            displays: Vec::new(),
            can_capture_full_screen: false,
            texture: None,
            anchor: None,
            selected: Rc::new(Cell::new(None)),
        };
        let ctx = egui::Context::default();
        let full_screen_button = pos2(330., 36.);
        render_frame(
            &ctx,
            &mut picker,
            vec![Event::PointerMoved(full_screen_button)],
        );
        render_frame(&ctx, &mut picker, vec![button(full_screen_button, true)]);
        let output = render_frame(&ctx, &mut picker, vec![button(full_screen_button, false)]);
        assert!(
            !output.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .contains(&egui::ViewportCommand::Close)
        );

        let output = render_frame(
            &ctx,
            &mut picker,
            vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(
            output.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .contains(&egui::ViewportCommand::Close)
        );
        assert!(picker.selected.take().is_none());
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn render_frame(
        ctx: &egui::Context,
        picker: &mut Picker,
        events: Vec<Event>,
    ) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400., 400.))),
                events,
                ..Default::default()
            },
            |ctx| picker.update(ctx, &mut eframe::Frame::_new_kittest()),
        )
    }
}
