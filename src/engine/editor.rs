//! The seven tools: what a press, a move and a release of the pointer do to
//! the document.
//!
//! The window sends places of the picture and shows the document again after
//! each call. It never changes the document by itself, so every change goes
//! through undo.

mod gesture;
mod selection;

use super::document::Document;
use super::document::area::{Enlarged, Kind};
use super::document::badge::Count;
use super::document::cuts::Axis;
use super::document::object::{
    Colour, Cover, Dress, Ink, Object, ObjectId, Shape, Text, Thickness,
};
use super::document::variants::{Trim, Variant, Variants};
use super::document::{Run, arrow::Heads};
use super::geometry::{Frame, Grip};
use super::render::text::{self, LINE_HEIGHT, annotation_font};
use gesture::Gesture;
use iced::{Point, Vector};
use serde::{Deserialize, Serialize};

/// Anything smaller, in points of the window, was not meant to be drawn.
const SMALLEST: f32 = 8.0;
/// How far from an object the pointer can be to catch it, in points of the
/// window.
const REACH: f32 = 6.0;
/// The same for the handles, which are small.
const HANDLE_REACH: f32 = 12.0;
/// The highest number that the wheel gives to a badge: three digits fit in it.
const LAST_NUMBER: usize = 999;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Move,
    #[default]
    Arrow,
    Rectangle,
    Text,
    Number,
    Mask,
    Crop,
}

impl Tool {
    /// In the order of the bar, which is also the one of the keys 1 to 7.
    pub const ALL: [Self; 7] = [
        Self::Move,
        Self::Arrow,
        Self::Rectangle,
        Self::Text,
        Self::Number,
        Self::Mask,
        Self::Crop,
    ];

    /// What a second press on the tool offers, the usual one first.
    pub fn variants(self) -> &'static [Variant] {
        match self {
            Self::Move => &[],
            Self::Crop => &[Variant::Crop(Trim::Frame), Variant::Crop(Trim::Band)],
            Self::Arrow => &[
                Variant::Arrow(Heads::End),
                Variant::Arrow(Heads::Both),
                Variant::Arrow(Heads::None),
            ],
            Self::Rectangle => &[
                Variant::Area(Kind::Outline),
                Variant::Area(Kind::Full),
                Variant::Area(Kind::Ellipse),
                Variant::Area(Kind::Highlight),
                Variant::Area(Kind::Spotlight),
                Variant::Area(Kind::CallOut),
            ],
            Self::Text => &[
                Variant::Text(Dress::Outline),
                Variant::Text(Dress::Plain),
                Variant::Text(Dress::Pill),
            ],
            Self::Number => &[
                Variant::Number(Count::Digits),
                Variant::Number(Count::Small),
                Variant::Number(Count::Capital),
                Variant::Number(Count::Fixed),
            ],
            Self::Mask => &[Variant::Mask(Cover::Squares), Variant::Mask(Cover::Block)],
        }
    }
}

/// The pointer, over the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointer {
    pub at: Point,
    /// Pixels of the picture in one point of the window, from
    /// `View::distance_in_picture(1.0)`.
    pub pixel: f32,
    /// Shift: a square, an arrow at a round angle, one more object, another
    /// series.
    pub straight: bool,
    /// Alt: a rectangle grows from its centre.
    pub from_centre: bool,
}

/// A place where the selected object, or the crop, can be caught.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    Side(Grip),
    ArrowStart,
    ArrowBend,
    ArrowEnd,
    /// The enlarged copy of a call-out.
    Copy,
    /// Where a band was cut out, counted from the start. A click puts it back.
    Join(Axis, usize),
}

/// What a press would do at a place. The window shows a pointer for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    Handle(Handle),
    /// Something that would move.
    Movable,
    /// A text that would be typed again.
    Text,
    /// Nothing there: the tool draws, or nothing happens with the move tool.
    Nothing,
}

/// What the wheel changes on an object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Amount {
    /// The number of a badge, as it is written.
    Number(String),
    /// How many times a call-out enlarges.
    Times(u32),
}

pub struct Editor {
    document: Document,
    tool: Tool,
    ink: Ink,
    variants: Variants,
    /// In the order they were chosen.
    selection: Vec<ObjectId>,
    /// Whether the user chose what is selected. An object that was just drawn is
    /// selected too, but the variant that is chosen next is not for it.
    is_chosen: bool,
    typing: Option<ObjectId>,
    gesture: Option<Gesture>,
    /// The tool and the crop from before the crop tool.
    before_crop: (Tool, Option<Frame>),
}

impl Editor {
    pub fn new(document: Document, tool: Tool, ink: Ink, variants: Variants) -> Self {
        Self {
            before_crop: (Tool::default(), document.crop()),
            document,
            tool,
            ink,
            variants,
            selection: Vec::new(),
            is_chosen: false,
            typing: None,
            gesture: None,
        }
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    /// To call once a copy or a save of `finished` has worked.
    pub fn mark_kept(&mut self, finished: &Document) {
        self.document.mark_kept(finished);
    }

    pub fn set_edges(&mut self, has_edges: bool) {
        self.document.set_edges(has_edges);
    }

    pub fn set_tears(&mut self, has_tears: bool) {
        self.document.set_tears(has_tears);
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// The colour and the thickness to show: the ones of the only selected
    /// object, or of the next one.
    pub fn ink(&self) -> Ink {
        let object = self.selected();
        Ink {
            colour: object
                .filter(|object| object.has_colour())
                .map_or(self.ink.colour, |object| object.ink.colour),
            thickness: object
                .filter(|object| object.has_thickness())
                .map_or(self.ink.thickness, |object| object.ink.thickness),
        }
    }

    pub fn variants(&self) -> Variants {
        self.variants
    }

    /// The variant of `tool` that the next object will have.
    pub fn variant(&self, tool: Tool) -> Option<Variant> {
        Some(match tool {
            Tool::Move => return None,
            Tool::Crop => Variant::Crop(self.variants.crop),
            Tool::Arrow => Variant::Arrow(self.variants.arrow),
            Tool::Rectangle => Variant::Area(self.variants.area),
            Tool::Text => Variant::Text(self.variants.text),
            Tool::Number => Variant::Number(self.next_number().0),
            Tool::Mask => Variant::Mask(self.variants.mask),
        })
    }

    /// The variant to show for the tool in use: the one of the only selected
    /// object that it could have drawn, or of the next one.
    pub fn variant_in_use(&self) -> Option<Variant> {
        let selected = self.selected().map(|object| Variant::of(&object.shape));
        selected
            .filter(|variant| self.tool.variants().contains(variant))
            .or_else(|| self.variant(self.tool))
    }

    /// The text being typed. The window lays its field over it.
    pub fn typing(&self) -> Option<(&Object, &Text)> {
        let object = self.document.object(self.typing?)?;
        match &object.shape {
            Shape::Text(text) => Some((object, text)),
            _ => None,
        }
    }

    /// Whether the pointer is drawing or moving something.
    pub fn is_busy(&self) -> bool {
        self.gesture.is_some()
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.stop();
        if tool == Tool::Crop {
            self.selection.clear();
            if self.tool != Tool::Crop {
                self.before_crop = (self.tool, self.document.crop());
            }
        } else if tool != self.tool && tool != Tool::Move && !self.is_chosen {
            // The colour that comes is for what this tool will draw.
            self.selection.clear();
        }
        self.tool = tool;
    }

    /// Whether the frame of the crop is shown, with what it leaves outside.
    pub fn is_cropping(&self) -> bool {
        self.tool == Tool::Crop && self.variants.crop == Trim::Frame
    }

    /// Whether the tool in use takes bands out.
    pub fn is_cutting(&self) -> bool {
        self.tool == Tool::Crop && self.variants.crop == Trim::Band
    }

    /// Takes the crop tool with its frame, whatever its variant.
    pub fn show_crop(&mut self) {
        self.set_tool(Tool::Crop);
        self.set_variant(Variant::Crop(Trim::Frame));
    }

    /// Whether the crop tool has cut something that was not accepted yet.
    pub fn has_new_crop(&self) -> bool {
        self.is_cropping() && self.document.crop() != self.before_crop.1
    }

    /// Ends the crop, and goes back to the tool from before. False when there
    /// was nothing to end.
    pub fn accept_crop(&mut self) -> bool {
        self.stop();
        let is_new = self.has_new_crop();
        if is_new {
            self.set_tool(self.before_crop.0);
        }
        is_new
    }

    /// For the selected objects, and for the next ones.
    pub fn set_colour(&mut self, colour: Colour) {
        self.ink.colour = colour;
        self.change_all(|object| {
            if object.has_colour() {
                object.ink.colour = colour;
            }
        });
    }

    /// For the selected objects, and for the next ones.
    pub fn set_thickness(&mut self, thickness: Thickness) {
        self.ink.thickness = thickness;
        self.change_all(|object| {
            if object.has_thickness() {
                object.ink.thickness = thickness;
            }
        });
    }

    /// For the next objects, and for the selected ones of the same tool. The
    /// variants of a tool draw very different things: an object that nobody chose
    /// keeps its own, and is let go.
    pub fn set_variant(&mut self, variant: Variant) {
        self.release();
        if let Variant::Crop(_) = variant {
            self.before_crop.1 = self.document.crop();
        }
        if !self.is_chosen && self.typing.is_none() && self.variant_in_use() != Some(variant) {
            self.selection.clear();
        }
        self.variants.set(variant);
        let (visible, gap) = (self.document.visible(), self.gap());
        self.change_all(|object| match (&mut object.shape, variant) {
            // An arrow that was turned around stays so.
            (Shape::Arrow(arrow), Variant::Arrow(Heads::End)) if arrow.heads == Heads::Start => {}
            (Shape::Arrow(arrow), Variant::Arrow(heads)) => arrow.heads = heads,
            (Shape::Area(area), Variant::Area(kind)) => {
                area.kind = kind;
                if kind == Kind::CallOut && area.copy.is_none() {
                    *area = area.with_copy_beside(visible, gap);
                }
            }
            (Shape::Text(text), Variant::Text(dress)) => text.dress = dress,
            (Shape::Mask(mask), Variant::Mask(cover)) => mask.cover = cover,
            _ => {}
        });
        if let Variant::Number(count) = variant {
            // A list with two ways to count would not be one.
            let chosen = self.selection().filter_map(|object| self.badge_of(object));
            let series: Vec<_> = chosen.map(|badge| badge.series).collect();
            self.as_a_step(|document| {
                for series in series {
                    document.set_count(series, count);
                }
            });
        }
    }

    /// The next variant of the tool in use, or the one before.
    pub fn step_variant(&mut self, forward: bool) {
        let all = self.tool.variants();
        let now = self.variant_in_use();
        let place = all.iter().position(|variant| Some(*variant) == now);
        let Some(count) = (!all.is_empty()).then_some(all.len()) else {
            return;
        };
        let step = if forward { 1 } else { count - 1 };
        self.set_variant(all[(place.unwrap_or(0) + step) % count]);
    }

    /// Between a detail and its enlarged copy.
    fn gap(&self) -> f32 {
        36.0 * self.document.scale()
    }

    /// Changes what is selected, or the text being typed, as one step.
    fn change_all(&mut self, change: impl Fn(&mut Object)) {
        self.release();
        let targets = match self.typing {
            Some(typed) => vec![typed],
            None => self.selection.clone(),
        };
        self.as_a_step(|document| {
            for id in targets {
                document.change(id, &change);
            }
        });
    }

    /// A text being typed has its own step, still open: the change joins it.
    fn as_a_step(&mut self, change: impl FnOnce(&mut Document)) {
        let is_alone = self.typing.is_none();
        if is_alone {
            self.document.begin();
        }
        change(&mut self.document);
        if is_alone {
            self.document.commit();
        }
    }

    /// The number or the enlargement of the only selected object. An arrow that
    /// was pulled from a badge stands for it.
    pub fn amount(&self) -> Option<Amount> {
        self.with_amount().and_then(|object| self.amount_of(object))
    }

    fn with_amount(&self) -> Option<&Object> {
        let object = self.selected()?;
        match &object.shape {
            Shape::Arrow(arrow) => self.document.object(arrow.tie?.badge),
            _ => Some(object),
        }
    }

    fn amount_of(&self, object: &Object) -> Option<Amount> {
        match &object.shape {
            Shape::Number(badge) => {
                let number = self.document.number(object.id);
                Some(Amount::Number(badge.count.label(number)))
            }
            Shape::Area(area) if area.kind == Kind::CallOut => {
                area.copy.map(|copy| Amount::Times(copy.times))
            }
            _ => None,
        }
    }

    /// Changes the amount of the selected object by one.
    pub fn step_amount(&mut self, more: bool) {
        if let Some(id) = self.with_amount().map(|object| object.id) {
            self.step_amount_of(id, more);
        }
    }

    pub fn step_amount_of(&mut self, id: ObjectId, more: bool) {
        self.stop();
        self.document.begin();
        let number = self.document.number(id);
        if number > 0 {
            let number = if more { number + 1 } else { number - 1 };
            self.document.set_number(id, number.clamp(1, LAST_NUMBER));
        }
        self.document.change(id, |object| {
            if let Shape::Area(area) = &mut object.shape
                && let Some(copy) = &mut area.copy
            {
                let times = if more { copy.times + 1 } else { copy.times - 1 };
                copy.times = times.clamp(*Enlarged::TIMES.start(), *Enlarged::TIMES.end());
            }
        });
        self.document.commit_run(Run::Amount(id));
    }

    /// The badge or the call-out that takes the wheel at a place. `is_free`
    /// says that the picture does not move under the wheel. Otherwise only a
    /// selected object takes it, or going down a long page would change each
    /// number on the way.
    pub fn amount_at(&self, pointer: Pointer, is_free: bool) -> Option<ObjectId> {
        if self.tool == Tool::Crop || self.is_busy() || self.typing.is_some() {
            return None;
        }
        self.document
            .object_at(pointer.at, REACH * pointer.pixel)
            .filter(|id| is_free || self.selection.contains(id))
            .filter(|id| {
                let object = self.document.object(*id);
                object.is_some_and(|object| self.amount_of(object).is_some())
            })
    }

    pub fn undo(&mut self) {
        self.stop();
        self.document.undo();
        self.drop_lost_selection();
    }

    pub fn redo(&mut self) {
        self.stop();
        self.document.redo();
        self.drop_lost_selection();
    }

    /// Escape: ends what is in progress, then the selection. False when there
    /// was nothing to end, which lets the window close.
    pub fn escape(&mut self) -> bool {
        if self.gesture.take().is_some() {
            self.document.rollback();
            self.drop_lost_selection();
            return true;
        }
        if self.typing.is_some() {
            self.finish_text();
            return true;
        }
        let had_selection = !self.selection.is_empty();
        self.selection.clear();
        had_selection
    }

    /// Shows the whole picture again.
    pub fn reset_crop(&mut self) {
        self.stop();
        self.document.begin();
        self.document.set_crop(None);
        self.document.commit();
    }

    /// Ends the gesture and the text, and keeps both.
    fn stop(&mut self) {
        self.release();
        self.finish_text();
    }

    /// With a tool that draws by a drag, a double click changes what is there:
    /// it opens a text again and turns an arrow around. A click with the number
    /// tool places a badge, except on the arrow that was just pulled.
    pub fn double_click(&mut self, pointer: Pointer) {
        let below = self.document.object_at(pointer.at, REACH * pointer.pixel);
        let can_change = match self.tool {
            Tool::Move | Tool::Arrow | Tool::Rectangle | Tool::Mask => true,
            Tool::Number => self.is_selected_arrow(below),
            Tool::Text | Tool::Crop => false,
        };
        let Some(object) = below
            .filter(|_| can_change)
            .and_then(|id| self.document.object(id))
        else {
            return;
        };
        let id = object.id;
        match object.shape {
            Shape::Text(_) => {
                self.release();
                self.document.begin();
                self.type_at(pointer.at, Some(id));
            }
            Shape::Arrow(_) => {
                self.release();
                self.document.begin();
                self.document.change(id, |object| {
                    if let Shape::Arrow(arrow) = &mut object.shape {
                        *arrow = arrow.turned();
                    }
                });
                self.document.commit();
                self.choose(vec![id]);
            }
            _ => {}
        }
    }

    /// Opens the text `below`, or a new one with its first line at `at`. The
    /// step stays open until the text is finished.
    fn type_at(&mut self, at: Point, below: Option<ObjectId>) {
        let existing = below.filter(|id| {
            self.document
                .object(*id)
                .is_some_and(|object| matches!(object.shape, Shape::Text(_)))
        });
        let id = existing.unwrap_or_else(|| {
            let size = self.ink.thickness.text_size(self.document.scale());
            let text = Text {
                at: at - Vector::new(0.0, size * LINE_HEIGHT / 2.0),
                content: String::new(),
                font: annotation_font(),
                dress: self.variants.text,
                width: None,
            };
            self.document.add(Shape::Text(text), self.ink)
        });
        self.selection = vec![id];
        self.is_chosen = existing.is_some();
        self.typing = Some(id);
    }

    /// The whole content of the field, after each key. A text that reaches the
    /// edge of the picture moves back, and goes to a new line once it is as wide
    /// as the picture: what is outside would be missing from the file, and typed
    /// blind.
    pub fn type_text(&mut self, content: &str) {
        let Some(id) = self.typing else {
            return;
        };
        let (visible, scale) = (
            self.document.visible().to_rectangle(),
            self.document.scale(),
        );
        self.document.change(id, |object| {
            let size = object.ink.thickness.text_size(scale);
            let Shape::Text(text) = &mut object.shape else {
                return;
            };
            let padding = text.dress.padding(size);
            let room = (visible.width - 2.0 * padding.width).max(size);
            content.clone_into(&mut text.content);
            if text.width == Some(room) {
                // It was cut by the picture, which a shorter text does not need.
                text.width = None;
            }
            if text::measure(text, object.ink.thickness, scale).width > room {
                text.width = Some(room);
            }
            let size = text::measure(text, object.ink.thickness, scale);
            let last = |start: f32, length: f32, size: f32, padding: f32| {
                start + (length - size - 2.0 * padding).max(0.0) + padding
            };
            let x = last(visible.x, visible.width, size.width, padding.width);
            let y = last(visible.y, visible.height, size.height, padding.height);
            text.at = Point::new(text.at.x.min(x), text.at.y.min(y));
        });
    }

    /// Keeps the text as one step. An empty one is removed.
    pub fn finish_text(&mut self) {
        let Some(id) = self.typing.take() else {
            return;
        };
        let is_empty = self.document.object(id).is_none_or(
            |object| matches!(&object.shape, Shape::Text(text) if text.content.trim().is_empty()),
        );
        if is_empty {
            self.document.remove(id);
            self.drop_lost_selection();
        }
        self.document.commit();
    }
}

#[cfg(test)]
mod tests;
