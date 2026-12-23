//! The symbols of the bar, drawn as in the design: lines of the same thickness
//! around a middle point, on a grid of twenty.

use super::look::Look;
use iced::widget::canvas::{Frame, LineCap, LineJoin, Path, Stroke, Text};
use iced::{Color, Point, Size, Vector, alignment};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Move,
    Arrow,
    Rectangle,
    Text,
    /// With the number that the next badge will have.
    Number(usize),
    Mask,
    Crop,
    Check,
    Folder,
    Clipboard,
    Cross,
}

const LINE: f32 = 2.4;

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
            Icon::Arrow => lines(
                LINE,
                &[
                    &[(-8.0, 8.0), (8.0, -8.0)],
                    &[(1.0, -8.0), (8.0, -8.0), (8.0, -1.0)],
                ],
            ),
            Icon::Rectangle => lines(
                LINE,
                &[&[
                    (-8.0, -6.0),
                    (8.0, -6.0),
                    (8.0, 6.0),
                    (-8.0, 6.0),
                    (-8.0, -6.0),
                    (8.0, -6.0),
                ]],
            ),
            Icon::Text => lines(
                LINE,
                &[&[(-7.0, -7.0), (7.0, -7.0)], &[(0.0, -7.0), (0.0, 8.0)]],
            ),
            Icon::Crop => lines(
                LINE,
                &[
                    &[(-5.0, -9.0), (-5.0, 5.0), (9.0, 5.0)],
                    &[(-9.0, -5.0), (5.0, -5.0), (5.0, 9.0)],
                ],
            ),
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
            Icon::Mask => {
                let pale = color.scale_alpha(0.47);
                for (x, y, color) in [
                    (-9.0, -9.0, pale),
                    (0.0, -9.0, color),
                    (-9.0, 0.0, color),
                    (0.0, 0.0, pale),
                ] {
                    let at = Point::new(x * unit, y * unit);
                    frame.fill_rectangle(at, Size::new(9.0 * unit, 9.0 * unit), color);
                }
            }
            Icon::Number(number) => {
                let circle = Path::circle(Point::ORIGIN, 10.0 * unit);
                frame.stroke(&circle, line(color, LINE * unit));
                let digits = number.to_string();
                let size = [13.0, 10.5, 8.0][digits.len().clamp(1, 3) - 1] * unit;
                frame.fill_text(Text {
                    content: digits,
                    position: Point::ORIGIN + Vector::new(0.0, 0.3 * unit),
                    color,
                    size: size.into(),
                    font: look.typo.bold,
                    align_x: alignment::Horizontal::Center.into(),
                    align_y: alignment::Vertical::Center,
                    ..Text::default()
                });
            }
        }
    });
}

fn line<'a>(color: Color, width: f32) -> Stroke<'a> {
    Stroke::default()
        .with_color(color)
        .with_width(width)
        .with_line_cap(LineCap::Round)
        .with_line_join(LineJoin::Round)
}
