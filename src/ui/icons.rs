//! The symbols of the bar, drawn as in the design: lines of the same thickness
//! around a middle point, on a grid of twenty.

use super::look::{Look, mix};
use crate::engine::document::area::Kind;
use crate::engine::document::arrow::Heads;
use crate::engine::document::badge::Count;
use crate::engine::document::object::{Cover, Dress};
use crate::engine::document::variants::{Trim, Variant};
use iced::widget::canvas::{Frame, LineCap, LineJoin, Path, Stroke, Text};
use iced::{Color, Point, Size, Vector, alignment};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Move,
    /// What a tool draws.
    Drawn(Variant),
    /// A badge with its number.
    Number(Count, usize),
    /// The torn line where a band was cut out.
    Tear,
    Check,
    Less,
    More,
    Folder,
    Clipboard,
    Cross,
    Search,
    Help,
    Open,
    Copy,
    Pin,
    Bin,
}

const LINE: f32 = 2.4;
const TEAR: [(f32, f32); 6] = [
    (-10.0, 2.0),
    (-6.0, -2.0),
    (-2.0, 2.0),
    (2.0, -2.0),
    (6.0, 2.0),
    (10.0, -2.0),
];

/// Draws `icon` around `middle`, one unit of the grid being `unit` pixels.
pub fn draw(frame: &mut Frame, look: &Look, icon: Icon, middle: Point, unit: f32, color: Color) {
    frame.with_save(|frame| {
        frame.translate(middle - Point::ORIGIN);
        let mut lines = |width: f32, points: &[&[(f32, f32)]]| {
            let path = Path::new(|path| {
                for line in points {
                    for (index, (x, y)) in line.iter().enumerate() {
                        let point = Point::new(x * unit, y * unit);
                        if index == 0 {
                            path.move_to(point);
                        } else {
                            path.line_to(point);
                        }
                    }
                }
            });
            frame.stroke(&path, line(color, width * unit));
        };
        match icon {
            Icon::Move => lines(
                LINE,
                &[
                    &[(-10.0, 0.0), (10.0, 0.0)],
                    &[(0.0, -10.0), (0.0, 10.0)],
                    &[(-6.0, -4.0), (-10.0, 0.0), (-6.0, 4.0)],
                    &[(6.0, -4.0), (10.0, 0.0), (6.0, 4.0)],
                    &[(-4.0, -6.0), (0.0, -10.0), (4.0, -6.0)],
                    &[(-4.0, 6.0), (0.0, 10.0), (4.0, 6.0)],
                ],
            ),
            Icon::Tear => lines(LINE, &[&TEAR]),
            Icon::Check => lines(4.0, &[&[(-9.0, 0.0), (-3.0, 7.0), (9.0, -7.0)]]),
            Icon::Cross => lines(
                LINE,
                &[&[(-6.0, -6.0), (6.0, 6.0)], &[(6.0, -6.0), (-6.0, 6.0)]],
            ),
            Icon::Folder => lines(
                LINE,
                &[&[
                    (-10.0, 8.0),
                    (-10.0, -7.0),
                    (-3.5, -7.0),
                    (-0.5, -4.0),
                    (10.0, -4.0),
                    (10.0, 8.0),
                    (-10.0, 8.0),
                    (-10.0, 0.0),
                ]],
            ),
            Icon::Clipboard => lines(
                LINE,
                &[
                    &[
                        (-3.0, -8.0),
                        (-8.0, -8.0),
                        (-8.0, 10.0),
                        (8.0, 10.0),
                        (8.0, -8.0),
                        (3.0, -8.0),
                    ],
                    &[
                        (-3.5, -10.0),
                        (3.5, -10.0),
                        (3.5, -6.0),
                        (-3.5, -6.0),
                        (-3.5, -10.0),
                        (3.5, -10.0),
                    ],
                    &[(-3.5, 0.0), (3.5, 0.0)],
                    &[(-3.5, 5.0), (3.5, 5.0)],
                ],
            ),
            Icon::Search => {
                lines(3.0, &[&[(3.6, 3.6), (9.0, 9.0)]]);
                let lens = Path::circle(Point::new(-2.0 * unit, -2.0 * unit), 7.0 * unit);
                frame.stroke(&lens, line(color, LINE * unit));
            }
            Icon::Help => {
                frame.fill_text(Text {
                    content: "?".to_string(),
                    position: Point::ORIGIN,
                    color,
                    size: (24.0 * unit).into(),
                    font: look.typo.bold,
                    align_x: alignment::Horizontal::Center.into(),
                    align_y: alignment::Vertical::Center,
                    ..Text::default()
                });
            }
            // A pencil: the picture goes back to the editor.
            Icon::Open => lines(
                LINE,
                &[
                    &[
                        (-9.0, 9.0),
                        (-7.5, 3.0),
                        (4.5, -9.0),
                        (9.0, -4.5),
                        (-3.0, 7.5),
                        (-9.0, 9.0),
                        (-7.5, 3.0),
                    ],
                    &[(1.5, -6.0), (6.0, -1.5)],
                ],
            ),
            Icon::Copy => lines(
                LINE,
                &[
                    &[
                        (-4.0, -4.0),
                        (9.0, -4.0),
                        (9.0, 9.0),
                        (-4.0, 9.0),
                        (-4.0, -4.0),
                        (9.0, -4.0),
                    ],
                    &[
                        (-8.0, 4.0),
                        (-9.0, 4.0),
                        (-9.0, -9.0),
                        (4.0, -9.0),
                        (4.0, -8.0),
                    ],
                ],
            ),
            Icon::Pin => lines(
                LINE,
                &[
                    &[(-5.0, -9.0), (5.0, -9.0)],
                    &[
                        (-3.5, -9.0),
                        (-3.5, -2.0),
                        (-7.0, 2.0),
                        (7.0, 2.0),
                        (3.5, -2.0),
                        (3.5, -9.0),
                    ],
                    &[(0.0, 2.0), (0.0, 10.0)],
                ],
            ),
            Icon::Bin => lines(
                LINE,
                &[
                    &[(-9.0, -6.0), (9.0, -6.0)],
                    &[(-3.5, -6.0), (-3.5, -9.5), (3.5, -9.5), (3.5, -6.0)],
                    &[(-7.0, -6.0), (-6.0, 9.5), (6.0, 9.5), (7.0, -6.0)],
                    &[(-2.2, -1.5), (-1.8, 5.0)],
                    &[(2.2, -1.5), (1.8, 5.0)],
                ],
            ),
            Icon::Less => lines(LINE, &[&[(-6.0, 0.0), (6.0, 0.0)]]),
            Icon::More => lines(
                LINE,
                &[&[(-6.0, 0.0), (6.0, 0.0)], &[(0.0, -6.0), (0.0, 6.0)]],
            ),
            Icon::Drawn(variant) => drawn(frame, look, variant, unit, color),
            Icon::Number(count, number) => badge(frame, look, count, number, unit, color),
        }
    });
}

fn drawn(frame: &mut Frame, look: &Look, variant: Variant, unit: f32, color: Color) {
    let pale = color.scale_alpha(0.47);
    // Cut out of a full shape: the glass, or the disc of the tool in use.
    let ground = if color == look.accent_ink {
        look.accent
    } else {
        look.glass
    };
    let cut = Color {
        a: color.a,
        ..mix(ground, Color::BLACK, 0.1)
    };
    let at = |x: f32, y: f32| Point::new(x * unit, y * unit);
    let block = |frame: &mut Frame, (x, y): (f32, f32), (width, height): (f32, f32), color| {
        let size = Size::new(width * unit, height * unit);
        frame.fill_rectangle(at(x, y), size, color);
    };
    let outline = |frame: &mut Frame, points: &[(f32, f32)], width: f32, color: Color| {
        let path = Path::new(|path| {
            for (index, (x, y)) in points.iter().enumerate() {
                if index == 0 {
                    path.move_to(at(*x, *y));
                } else {
                    path.line_to(at(*x, *y));
                }
            }
        });
        frame.stroke(&path, line(color, width * unit));
    };
    // Drawn over its first side again, so that its corners are all round.
    let box_of =
        |frame: &mut Frame, (left, top): (f32, f32), (right, bottom): (f32, f32), width| {
            let corners = [
                (left, top),
                (right, top),
                (right, bottom),
                (left, bottom),
                (left, top),
                (right, top),
            ];
            outline(frame, &corners, width, color);
        };
    let letter = |frame: &mut Frame, width: f32, color: Color| {
        // One line, or a pale one would be darker where two cross.
        let line = [(-7.0, -7.0), (7.0, -7.0), (0.0, -7.0), (0.0, 8.0)];
        outline(frame, &line, width, color);
    };
    match variant {
        Variant::Arrow(heads) => {
            outline(frame, &[(-8.0, 8.0), (8.0, -8.0)], LINE, color);
            if matches!(heads, Heads::End | Heads::Start | Heads::Both) {
                outline(frame, &[(1.0, -8.0), (8.0, -8.0), (8.0, -1.0)], LINE, color);
            }
            if heads == Heads::Both {
                outline(frame, &[(-1.0, 8.0), (-8.0, 8.0), (-8.0, 1.0)], LINE, color);
            }
        }
        Variant::Area(Kind::Outline) => box_of(frame, (-8.0, -6.0), (8.0, 6.0), LINE),
        Variant::Area(Kind::Full) => {
            block(frame, (-8.0, -6.0), (16.0, 12.0), color);
            box_of(frame, (-8.0, -6.0), (8.0, 6.0), LINE);
        }
        Variant::Area(Kind::Ellipse) => {
            let ellipse = ellipse_of(Vector::new(9.0, 6.6), 0.0, unit);
            frame.stroke(&ellipse, line(color, LINE * unit));
        }
        Variant::Area(Kind::Highlight) => {
            // A line of text with its colour, between two others.
            block(frame, (-10.0, -4.6), (20.0, 9.2), color);
            outline(frame, &[(-6.5, 0.0), (6.5, 0.0)], LINE, cut);
            outline(frame, &[(-8.0, -8.6), (8.0, -8.6)], 1.5, pale);
            outline(frame, &[(-8.0, 8.6), (3.0, 8.6)], 1.5, pale);
        }
        Variant::Area(Kind::Spotlight) => {
            // A lamp, its beam, and what it lights.
            let beam = Path::new(|path| {
                path.move_to(at(-3.0, -8.5));
                path.line_to(at(3.0, -8.5));
                path.line_to(at(9.5, 5.5));
                path.line_to(at(-9.5, 5.5));
                path.close();
            });
            frame.fill(&beam, pale);
            outline(frame, &[(-3.0, -8.5), (3.0, -8.5)], 3.4, color);
            frame.fill(&ellipse_of(Vector::new(9.8, 3.8), 5.5, unit), color);
        }
        Variant::Area(Kind::CallOut) => {
            box_of(frame, (-10.0, 4.0), (-5.0, 8.0), 1.8);
            outline(frame, &[(-5.0, 4.0), (-2.0, 1.8)], 1.8, color);
            box_of(frame, (-2.0, -8.5), (10.0, 1.8), LINE);
        }
        Variant::Text(Dress::Plain) => letter(frame, LINE, color),
        Variant::Text(Dress::Outline) => {
            letter(frame, 6.6, pale);
            letter(frame, LINE, color);
        }
        Variant::Text(Dress::Pill) => {
            let size = Size::new(22.0 * unit, 18.0 * unit);
            let pill = Path::rounded_rectangle(at(-11.0, -9.0), size, (5.0 * unit).into());
            frame.fill(&pill, color);
            outline(frame, &[(-4.6, -4.4), (4.6, -4.4)], LINE, cut);
            outline(frame, &[(0.0, -4.4), (0.0, 5.0)], LINE, cut);
        }
        Variant::Number(count) => {
            let number = if count == Count::Fixed { 4 } else { 1 };
            badge(frame, look, count, number, unit, color);
        }
        Variant::Mask(Cover::Squares) => {
            for (corner, color) in [
                ((-9.0, -9.0), pale),
                ((0.0, -9.0), color),
                ((-9.0, 0.0), color),
                ((0.0, 0.0), pale),
            ] {
                block(frame, corner, (9.0, 9.0), color);
            }
        }
        Variant::Crop(Trim::Frame) => {
            outline(frame, &[(-5.0, -9.0), (-5.0, 5.0), (9.0, 5.0)], LINE, color);
            outline(frame, &[(-9.0, -5.0), (5.0, -5.0), (5.0, 9.0)], LINE, color);
        }
        Variant::Crop(Trim::Band) => {
            // Two halves that come together, and the tear between them.
            outline(
                frame,
                &[(-8.0, -5.5), (-8.0, -9.5), (8.0, -9.5), (8.0, -5.5)],
                LINE,
                color,
            );
            outline(
                frame,
                &[(-8.0, 5.5), (-8.0, 9.5), (8.0, 9.5), (8.0, 5.5)],
                LINE,
                color,
            );
            outline(frame, &TEAR, 1.9, color);
        }
        Variant::Mask(Cover::Block) => block(frame, (-10.0, -5.0), (20.0, 10.0), color),
    }
}

/// An ellipse `down` from the middle.
fn ellipse_of(radii: Vector, down: f32, unit: f32) -> Path {
    Path::new(|path| {
        path.ellipse(iced::widget::canvas::path::arc::Elliptical {
            center: Point::new(0.0, down * unit),
            radii: radii * unit,
            rotation: iced::Radians(0.0),
            start_angle: iced::Radians(0.0),
            end_angle: iced::Radians(std::f32::consts::TAU),
        });
    })
}

fn badge(frame: &mut Frame, look: &Look, count: Count, number: usize, unit: f32, color: Color) {
    let circle = Path::circle(Point::ORIGIN, 10.0 * unit);
    frame.stroke(&circle, line(color, LINE * unit));
    let label = count.label(number);
    let size = [13.0, 10.5, 8.0][label.len().clamp(1, 3) - 1] * unit;
    frame.fill_text(Text {
        content: label,
        position: Point::ORIGIN + Vector::new(0.0, 0.3 * unit),
        color,
        size: size.into(),
        font: look.typo.bold,
        align_x: alignment::Horizontal::Center.into(),
        align_y: alignment::Vertical::Center,
        ..Text::default()
    });
    if count == Count::Fixed {
        // A pin: it stays.
        let pin = Path::circle(Point::new(8.4 * unit, -8.4 * unit), 3.4 * unit);
        frame.fill(&pin, color);
    }
}

fn line<'a>(color: Color, width: f32) -> Stroke<'a> {
    Stroke::default()
        .with_color(color)
        .with_width(width)
        .with_line_cap(LineCap::Round)
        .with_line_join(LineJoin::Round)
}
