//! A picture on the table: the editor, how the window shows it, and the field
//! for the text being typed.

use crate::engine::document::Document;
use crate::engine::document::cuts::Axis;
use crate::engine::document::object::{ObjectId, Shape};
use crate::engine::editor::{Editor, Handle, Pointer, Tool, Under};
use crate::engine::geometry::{Frame, Grip};
use crate::engine::render::text::{self, LINE_HEIGHT};
use crate::engine::render::{Canvas, card};
use crate::engine::view::View;
use crate::preferences::Prefs;
use crate::screens::places::Places;
use crate::ui::viewfinder::Knob;
use iced::advanced::image;
use iced::keyboard::Modifiers;
use iced::mouse::Interaction;
use iced::widget::text::Wrapping;
use iced::widget::text_editor::{self, Action, Motion};
use iced::{Color, Font, Point, Rectangle, Size, Vector};

/// How the window shows a document, with the tiles that are painted for it.
pub struct Table {
    pub view: View,
    canvas: Canvas,
    /// The whole picture, when the window shows a small part of it.
    small: Canvas,
}

impl Table {
    pub fn new(window: Size, scale_factor: f32, area: Frame) -> Self {
        Self {
            view: View::new(window, scale_factor, area),
            canvas: Canvas::default(),
            small: Canvas::default(),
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

    /// Paints the small view of `area` for a place of this size, in points.
    pub fn refresh_small(&mut self, document: &Document, area: Frame, place: Size) {
        let zoom = place.width * self.view.scale_factor() / area.width.max(1) as f32;
        self.small.update(document, area, zoom);
    }

    /// The tiles of the small view of `area`, in a place of the window.
    pub fn small_tiles(&self, area: Frame, place: Rectangle) -> Vec<(Rectangle, image::Handle)> {
        let ratio = place.width / area.width.max(1) as f32;
        let corner = area.to_rectangle().position() - Point::ORIGIN;
        let tiles = self.small.tiles().map(|tile| {
            let frame = tile.frame.to_rectangle() - corner;
            let at = place.position() + (frame.position() - Point::ORIGIN) * ratio;
            (
                Rectangle::new(at, frame.size() * ratio),
                tile.handle.clone(),
            )
        });
        tiles.collect()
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
    /// The small view of a picture that is much larger than the window.
    pub small: Option<Small>,
}

/// The whole of `area` in a small photo, by its places in the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Small {
    pub area: Frame,
    pub paper: Rectangle,
    pub picture: Rectangle,
}

impl Desk {
    pub fn new(mut document: Document, prefs: &Prefs, table: Table) -> Self {
        document.set_edges(prefs.edges);
        document.set_tears(prefs.tears);
        let mut desk = Self {
            editor: Editor::new(document, prefs.tool, prefs.ink, prefs.variants),
            table,
            field: None,
            held: None,
            small: None,
        };
        desk.refresh();
        desk
    }

    /// The part of the picture to show: with the crop tool, everything, so
    /// that what was cut can come back.
    pub fn area(&self) -> Frame {
        let document = self.editor.document();
        if self.editor.is_cropping() {
            document.frame()
        } else {
            document.visible()
        }
    }

    /// Brings the window up to date with the document. True when a text has
    /// just been opened, which wants the keyboard.
    pub fn refresh(&mut self) -> bool {
        if self.editor.is_closing() {
            self.table.view.hold();
        } else {
            self.table.view.let_go();
        }
        self.table.refresh(self.editor.document(), self.area());
        let is_typing = self.editor.typing().is_some();
        if is_typing == self.field.is_some() {
            return false;
        }
        self.field = self.editor.typing().map(|(_, text)| {
            let mut field = text_editor::Content::with_text(&text.content);
            field.perform(Action::Move(Motion::DocumentEnd));
            field
        });
        is_typing
    }

    /// Shows the small view when it is of use, once the hand has let go: the
    /// picture under it is painted again in one time.
    pub fn refresh_small(&mut self, places: &Places) {
        if self.editor.is_busy() || self.editor.typing().is_some() {
            return;
        }
        let area = self.area();
        let is_wanted = places.shows_pile && self.table.view.is_a_small_part();
        self.small = is_wanted.then(|| {
            let (paper, picture) = places.small_view(area.to_rectangle().size());
            self.table
                .refresh_small(self.editor.document(), area, picture.size());
            Small {
                area,
                paper,
                picture,
            }
        });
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
        self.editor.show_crop();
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
            Under::Handle(Handle::Join(..)) => Interaction::Pointer,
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

    /// A line around each selected object that nothing else shows as such, and
    /// the frame that selects.
    pub fn outlines(&self) -> Vec<Rectangle> {
        let view = &self.table.view;
        let frame = self.editor.selecting().map(|area| self.to_window(area));
        let is_alone = self.editor.selected().is_some();
        self.editor
            .selection()
            .filter(|object| !is_alone || matches!(object.shape, Shape::Text(_) | Shape::Number(_)))
            .map(|object| object.bounds(self.editor.document().scale()))
            // A text without a letter has nothing to go around.
            .filter(|bounds| bounds.width > view.distance_in_picture(4.0))
            .map(|bounds| self.to_window(bounds).expand(AROUND_OBJECT))
            .chain(frame)
            .collect()
    }

    /// Where the selected objects are in the window.
    /// And the handle of each join, which gives a band back.
    pub fn areas_in_use(&self) -> Vec<Rectangle> {
        const HANDLE: f32 = 32.0;
        let scale = self.editor.document().scale();
        let selected = self.editor.selection();
        let selected = selected.map(|object| self.to_window(object.bounds(scale)));
        let joins = self.knobs().into_iter().filter_map(|knob| match knob {
            Knob::Apart(at, _) => Some(Rectangle::new(
                at - Vector::new(HANDLE, HANDLE) * 0.5,
                Size::new(HANDLE, HANDLE),
            )),
            _ => None,
        });
        selected.chain(joins).collect()
    }

    /// The handles of the selected object.
    pub fn knobs(&self) -> Vec<Knob> {
        let is_text = matches!(
            self.editor.selected().map(|object| &object.shape),
            Some(Shape::Text(_))
        );
        let handles = self.editor.handles().into_iter();
        handles
            .map(|(handle, at)| {
                let at = self.table.view.to_window(at);
                // The ones of a text are on the line around it.
                let aside = match handle {
                    Handle::Side(Grip::Left) if is_text => -AROUND_OBJECT,
                    Handle::Side(Grip::Right) if is_text => AROUND_OBJECT,
                    Handle::Join(Axis::Rows, _) => {
                        return Knob::Apart(at, Vector::new(0.0, 1.0));
                    }
                    Handle::Join(Axis::Columns, _) => {
                        return Knob::Apart(at, Vector::new(1.0, 0.0));
                    }
                    _ => 0.0,
                };
                Knob::Round(at + Vector::new(aside, 0.0))
            })
            .collect()
    }

    fn to_window(&self, area: Rectangle) -> Rectangle {
        let view = &self.table.view;
        let ratio = 1.0 / view.distance_in_picture(1.0);
        Rectangle::new(view.to_window(area.position()), area.size() * ratio)
    }

    /// The object that takes the wheel at a place of the window: a badge for its
    /// number, a call-out for its size.
    pub fn amount_at(&self, at: Point) -> Option<ObjectId> {
        let is_free = self.table.view.shown() == self.area();
        self.editor
            .amount_at(self.pointer(at, Modifiers::empty()), is_free)
    }

    /// Where the field and its caret go, over the letters of the picture.
    pub fn typing(&self) -> Option<Typing> {
        let ((object, text), field) = (self.editor.typing()?, self.field.as_ref()?);
        let scale = self.editor.document().scale();
        let thickness = object.ink.thickness;
        let ratio = 1.0 / self.table.view.distance_in_picture(1.0);
        let size = thickness.text_size(scale) * ratio;
        let lines = text::measure(text, thickness, scale) * ratio;
        let at = self.table.view.to_window(text.at);

        let cursor = field.cursor().position;
        let caret = text::caret(text, thickness, scale, (cursor.line, cursor.column)) * ratio;
        let caret = Rectangle::new(at + caret, Size::new(2.0, size * LINE_HEIGHT));
        let (width, wrapping) = match text.width {
            // A hair more: the same letters have to fit once they are smaller.
            Some(_) => (lines.width + size * 0.02, Wrapping::WordOrGlyph),
            // Room for the next letter, so that the line does not move.
            None => (lines.width + size * 2.0, Wrapping::None),
        };
        Some(Typing {
            at,
            width,
            wrapping,
            height: lines.height,
            size,
            font: text.font,
            caret,
        })
    }
}

/// From an object to the line around it, in points of the window.
const AROUND_OBJECT: f32 = 5.0;

pub struct Typing {
    pub at: Point,
    pub width: f32,
    pub wrapping: Wrapping,
    pub height: f32,
    pub size: f32,
    pub font: Font,
    pub caret: Rectangle,
}

/// What the photos need around them, in points of the design.
pub const PHOTO_MARGIN: f32 = card::MARGIN as f32;
