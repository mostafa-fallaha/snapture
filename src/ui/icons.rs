use eframe::egui::{
    self, Atom, Button, Color32, Painter, Rect, RichText, Stroke, StrokeKind, Ui, vec2,
};

use crate::{tools::ToolKind, ui::theme};

#[derive(Clone, Copy)]
pub enum Icon {
    Capture,
    Tool(ToolKind),
    Undo,
    Redo,
    Copy,
    Save,
    Scan,
    Fit,
    Image,
}

impl Icon {
    pub fn paint(self, painter: &Painter, rect: Rect, color: Color32) {
        let scale = rect.width().min(rect.height()) / 24.0;
        let origin = rect.center() - vec2(12.0, 12.0) * scale;
        let p = |x, y| origin + vec2(x, y) * scale;
        let stroke = Stroke::new(1.8 * scale, color);
        let path = |points: &[(f32, f32)]| {
            painter.add(egui::Shape::line(
                points.iter().map(|&(x, y)| p(x, y)).collect(),
                stroke,
            ));
        };
        let outline = |x, y, w, h| {
            painter.rect_stroke(
                Rect::from_min_max(p(x, y), p(x + w, y + h)),
                2.0 * scale,
                stroke,
                StrokeKind::Middle,
            );
        };
        match self {
            Self::Capture | Self::Fit | Self::Scan => {
                path(&[(3., 9.), (3., 4.), (8., 4.)]);
                path(&[(16., 4.), (21., 4.), (21., 9.)]);
                path(&[(21., 15.), (21., 20.), (16., 20.)]);
                path(&[(8., 20.), (3., 20.), (3., 15.)]);
                match self {
                    Self::Capture => {
                        painter.circle_stroke(p(12., 12.), 4.5 * scale, stroke);
                        painter.circle_filled(p(12., 12.), 1.6 * scale, color);
                    }
                    Self::Scan => {
                        path(&[(7., 10.), (17., 10.)]);
                        path(&[(7., 14.), (14., 14.)]);
                    }
                    _ => {}
                }
            }
            Self::Tool(ToolKind::Select) => {
                path(&[(5., 3.), (19., 13.), (13., 14.), (10., 21.), (5., 3.)])
            }
            Self::Tool(ToolKind::Pen) => {
                path(&[
                    (4., 20.),
                    (5.5, 14.5),
                    (16.5, 3.5),
                    (20.5, 7.5),
                    (9.5, 18.5),
                    (4., 20.),
                ]);
                path(&[(14., 6.), (18., 10.)]);
            }
            Self::Tool(ToolKind::Highlighter) => {
                path(&[(5., 14.), (15., 4.), (20., 9.), (10., 19.), (5., 14.)]);
                path(&[(6., 15.), (3., 20.), (7., 20.), (9., 18.)]);
            }
            Self::Tool(ToolKind::Rectangle) => outline(3., 5., 18., 14.),
            Self::Tool(ToolKind::Circle) => {
                painter.circle_stroke(p(12., 12.), 8.5 * scale, stroke);
            }
            Self::Tool(ToolKind::Arrow) => {
                path(&[(4., 19.), (20., 4.), (10., 4.)]);
                path(&[(20., 4.), (20., 14.)]);
            }
            Self::Tool(ToolKind::Text) => {
                path(&[(4., 8.), (4., 5.), (20., 5.), (20., 8.)]);
                path(&[(12., 5.), (12., 20.)]);
                path(&[(8., 20.), (16., 20.)]);
            }
            Self::Tool(ToolKind::Crop) => {
                path(&[(6., 2.), (6., 18.), (22., 18.)]);
                path(&[(2., 6.), (18., 6.), (18., 22.)]);
            }
            Self::Undo | Self::Redo => {
                let x = |n| {
                    if matches!(self, Self::Undo) {
                        n
                    } else {
                        24. - n
                    }
                };
                path(&[(x(9.), 4.), (x(4.), 9.), (x(9.), 14.)]);
                path(&[
                    (x(5.), 9.),
                    (x(14.), 9.),
                    (x(18.), 11.),
                    (x(20.), 15.),
                    (x(20.), 20.),
                ]);
            }
            Self::Copy => {
                outline(8., 8., 12., 13.);
                path(&[(15., 5.), (15., 3.), (3., 3.), (3., 16.), (5., 16.)]);
            }
            Self::Save => {
                path(&[(12., 3.), (12., 15.)]);
                path(&[(7., 10.), (12., 15.), (17., 10.)]);
                path(&[(4., 15.), (4., 21.), (20., 21.), (20., 15.)]);
            }
            Self::Image => {
                outline(2.5, 3.5, 19., 17.);
                path(&[(4., 17.), (10., 11.), (13., 14.), (16., 11.), (21., 16.)]);
                painter.circle_filled(p(16., 8.), 1.7 * scale, color);
            }
        }
    }

    pub fn button(self, ui: &mut Ui, label: &str, width: f32, selected: bool) -> egui::Response {
        let id = egui::Id::new("button-glyph");
        let glyph = Atom::custom(id, vec2(17.0, 17.0));
        let caption = RichText::new(label).size(13.0);
        let (button, height) = if matches!(self, Self::Tool(_)) {
            (Button::new((glyph, caption, Atom::grow())), 42.0)
        } else {
            (Button::new((glyph, caption)), theme::CONTROL_HEIGHT)
        };
        let atoms = button
            .selected(selected)
            .min_size(vec2(width, height))
            .atom_ui(ui);
        if let Some(rect) = atoms.rect(id) {
            let color = ui
                .style()
                .interact_selectable(&atoms.response, selected)
                .text_color();
            self.paint(ui.painter(), rect, color);
        }
        atoms
            .response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

pub fn brand(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 9.0, theme::ACCENT);
    Icon::Capture.paint(ui.painter(), rect.shrink(4.0), theme::INK);
    ui.label(
        RichText::new("Snapture")
            .size(23.0)
            .strong()
            .color(theme::TEXT),
    );
}
