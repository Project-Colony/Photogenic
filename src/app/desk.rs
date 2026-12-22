//! A picture on the table: the editor, how the window shows it, and the field
//! for the text being typed.

use crate::engine::document::object::{Object, Shape};
use crate::engine::document::{Document, object::Ink};
use crate::engine::editor::{Editor, Handle, Pointer, Tool, Under};
use crate::engine::geometry::{Frame, Grip};
use crate::engine::render::text::{self, LINE_HEIGHT};
use crate::engine::render::{Canvas, card};
use crate::engine::view::View;
use iced::advanced::image;
use iced::keyboard::Modifiers;
use iced::mouse::Interaction;
use iced::widget::text_editor::{self, Action, Motion};
use iced::{Color, Font, Point, Rectangle, Size, Vector};

/// How the window shows a document, with the tiles that are painted for it.
pub struct Table {
    pub view: View,
    canvas: Canvas,
}

impl Table {
    pub fn new(window: Size, scale_factor: f32, area: Frame) -> Self {
        Self {
            view: View::new(window, scale_factor, area),
            canvas: Canvas::default(),
        }
    }

    /// Paints what changed, or what was not in sight.
    pub fn refresh(&mut self, document: &Document, area: Frame) {
        self.view.set_area(area);
        self.canvas
            .update(document, self.view.shown(), self.view.zoom());
    }

    /// Each tile and its place in the window.
    pub fn tiles(&self) -> Vec<(Rectangle, image::Handle)> {
        self.canvas
            .tiles()
            .map(|tile| (self.view.tile_to_window(tile.frame), tile.handle.clone()))
            .collect()
    }

    /// What is seen in `area` of the window: the average brightness, from 0 to
    /// 1, and how much it varies. `ground` is what is around the picture.
    pub fn tone(&self, area: Rectangle, ground: Color) -> Tone {
        const ACROSS: u8 = 14;
        const DOWN: u8 = 5;
        let shown = self.view.shown().to_rectangle();
        let share = |step: u8, steps: u8| (f32::from(step) + 0.5) / f32::from(steps);
        let samples: Vec<f32> = (0..DOWN)
            .flat_map(|y| (0..ACROSS).map(move |x| (x, y)))
            .map(|(x, y)| {
                let at = Point::new(
                    area.x + area.width * share(x, ACROSS),
                    area.y + area.height * share(y, DOWN),
                );
                let at = self.view.to_picture(at);
                let seen = shown
                    .contains(at)
                    .then(|| self.canvas.colour_at(at))
                    .flatten()
                    .map_or(ground, |[red, green, blue, alpha]| {
                        let over = Color::from_rgb8(red, green, blue);
                        crate::ui::look::mix(ground, over, f32::from(alpha) / 255.0)
                    });
                seen.relative_luminance()
            })
            .collect();
        let count = samples.len() as f32;
        let brightness = samples.iter().sum::<f32>() / count;
        let variance = samples
            .iter()
            .map(|sample| (sample - brightness).powi(2))
            .sum::<f32>()
            / count;
        Tone {
            brightness,
            uneven: variance.sqrt(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    pub brightness: f32,
    pub uneven: f32,
}

pub struct Desk {
    pub editor: Editor,
    pub table: Table,
    /// The field that receives the keys of the text being typed.
    pub field: Option<text_editor::Content>,
    /// From the pointer to the corner of the crop that it drags, in pixels of
    /// the picture: a corner of the viewfinder is not on the corner it moves.
    held: Option<Vector>,
}

impl Desk {
    pub fn new(document: Document, tool: Tool, ink: Ink, table: Table) -> Self {
        let mut desk = Self {
            editor: Editor::new(document, tool, ink),
            table,
            field: None,
            held: None,
        };
        desk.refresh();
        desk
    }

    /// The part of the picture to show: with the crop tool, everything, so
    /// that what was cut can come back.
    pub fn area(&self) -> Frame {
        let document = self.editor.document();
        if self.editor.tool() == Tool::Crop {
            document.frame()
        } else {
            document.visible()
        }
    }

    /// Brings the window up to date with the document. True when a text has
    /// just been opened, which wants the keyboard.
    pub fn refresh(&mut self) -> bool {
        self.table.refresh(self.editor.document(), self.area());
        let is_typing = self.editor.typing().is_some();
        if is_typing == self.field.is_some() {
            return false;
        }
        self.field = self.editor.typing().map(|text| {
            let mut field = text_editor::Content::with_text(&text.content);
            field.perform(Action::Move(Motion::DocumentEnd));
            field
        });
        is_typing
    }

    pub fn type_in(&mut self, action: Action) {
        if let Some(field) = &mut self.field {
            field.perform(action);
            self.editor.type_text(&field.text());
        }
    }

    pub fn pointer(&self, at: Point, modifiers: Modifiers) -> Pointer {
        let view = &self.table.view;
        Pointer {
            at: view.to_picture(at) + self.held.unwrap_or(Vector::ZERO),
            pixel: view.distance_in_picture(1.0),
            straight: modifiers.shift(),
            from_centre: modifiers.alt(),
        }
    }

    /// Takes the crop by the corner that a corner of the viewfinder stands for.
    pub fn catch_corner(&mut self, corner: Grip, at: Point, modifiers: Modifiers) {
        self.editor.set_tool(Tool::Crop);
        // The tool shows again what was cut, which can move the picture under
        // the pointer. That comes first, or the crop would follow the move.
        self.table.refresh(self.editor.document(), self.area());
        let area = self.editor.document().visible().to_rectangle();
        self.held = Some(corner.place(area) - self.table.view.to_picture(at));
        let pointer = self.pointer(at, modifiers);
        self.editor.press(pointer);
    }

    pub fn release(&mut self) {
        self.editor.release();
        self.held = None;
    }

    /// The mouse pointer for what a press would do.
    pub fn interaction(&self, at: Point) -> Interaction {
        let pointer = self.pointer(at, Modifiers::empty());
        if self.editor.typing().is_some() {
            return Interaction::Idle;
        }
        match self.editor.under(pointer) {
            Under::Handle(Handle::Side(grip)) => match grip {
                Grip::TopLeft | Grip::BottomRight => Interaction::ResizingDiagonallyDown,
                Grip::TopRight | Grip::BottomLeft => Interaction::ResizingDiagonallyUp,
                Grip::Top | Grip::Bottom => Interaction::ResizingVertically,
                Grip::Left | Grip::Right => Interaction::ResizingHorizontally,
            },
            Under::Handle(_) | Under::Movable if self.editor.is_busy() => Interaction::Grabbing,
            Under::Handle(_) | Under::Movable => Interaction::Grab,
            Under::Text => Interaction::Text,
            Under::Nothing => match self.editor.tool() {
                Tool::Move => Interaction::Idle,
                Tool::Text => Interaction::Text,
                _ => Interaction::Crosshair,
            },
        }
    }

    /// A line around the selected object when it has no handles.
    pub fn outline(&self) -> Option<Rectangle> {
        let object = self.editor.selected()?;
        match object.shape {
            Shape::Text(_) | Shape::Number(_) => {
                let bounds = self.bounds(object);
                let is_new = bounds.width < 4.0;
                (!is_new).then(|| bounds.expand(5.0))
            }
            _ => None,
        }
    }

    fn bounds(&self, object: &Object) -> Rectangle {
        let view = &self.table.view;
        let bounds = object.bounds(self.editor.document().scale());
        let ratio = 1.0 / view.distance_in_picture(1.0);
        Rectangle::new(view.to_window(bounds.position()), bounds.size() * ratio)
    }

    /// Where the field and its caret go, over the letters of the picture.
    pub fn typing(&self) -> Option<Typing> {
        let (text, field) = (self.editor.typing()?, self.field.as_ref()?);
        let object = self.editor.selected()?;
        let document = self.editor.document();
        let view = &self.table.view;
        let ratio = 1.0 / view.distance_in_picture(1.0);
        let size = object.ink.thickness.text_size(document.scale()) * ratio;
        let bounds = self.bounds(object);

        let cursor = field.cursor().position;
        let line = field.line(cursor.line);
        let before = line
            .as_ref()
            .and_then(|line| line.text.get(..cursor.column))
            .unwrap_or_default();
        let mut start = text.clone();
        before.clone_into(&mut start.content);
        let along = if before.is_empty() {
            0.0
        } else {
            text::measure(&start, object.ink.thickness, document.scale()).width * ratio
        };
        let height = size * LINE_HEIGHT;
        let caret = Rectangle::new(
            bounds.position() + Vector::new(along, cursor.line as f32 * height),
            Size::new(2.0, height),
        );
        Some(Typing {
            at: bounds.position(),
            // Room for the next letter, so that the line does not move.
            width: bounds.width + size * 2.0,
            height: bounds.height,
            size,
            font: text.font,
            caret,
        })
    }
}

pub struct Typing {
    pub at: Point,
    pub width: f32,
    pub height: f32,
    pub size: f32,
    pub font: Font,
    pub caret: Rectangle,
}

/// The size of the photos of the pile, in their own pixels.
pub const PHOTO_SCALE: u32 = 3;
/// What the photos need around them, in points of the design.
pub const PHOTO_MARGIN: f32 = card::MARGIN as f32;
