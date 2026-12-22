//! The seven tools: what a press, a move and a release of the pointer do to
//! the document.
//!
//! The window sends places of the picture and shows the document again after
//! each call. It never changes the document by itself, so every change goes
//! through undo.

use super::document::Document;
use super::document::arrow::{Arrow, at_a_round_angle};
use super::document::object::{Colour, Ink, Mask, Object, ObjectId, Shape, Text, Thickness};
use super::geometry::{Frame, Grip, between, squared};
use super::render::text::{LINE_HEIGHT, annotation_font};
use iced::{Point, Rectangle, Vector};
use serde::{Deserialize, Serialize};

/// Anything smaller, in points of the window, was not meant to be drawn.
const SMALLEST: f32 = 8.0;
/// How far from an object the pointer can be to catch it, in points of the
/// window.
const REACH: f32 = 6.0;
/// The same for the handles, which are small.
const HANDLE_REACH: f32 = 12.0;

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
}

/// The pointer, over the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointer {
    pub at: Point,
    /// Pixels of the picture in one point of the window, from
    /// `View::distance_in_picture(1.0)`.
    pub pixel: f32,
    /// Shift: a square, or an arrow at a round angle.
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

#[derive(Debug, Clone)]
enum Gesture {
    MoveObject {
        from: Point,
        object: Object,
    },
    ObjectHandle {
        handle: Handle,
        object: Object,
    },
    /// The path of the hand so far.
    DrawArrow {
        path: Vec<Point>,
        drawn: Option<ObjectId>,
    },
    /// A rectangle or a mask.
    DrawArea {
        from: Point,
        drawn: Option<ObjectId>,
    },
    MoveCrop {
        from: Point,
        crop: Frame,
    },
    CropHandle {
        grip: Grip,
        crop: Frame,
    },
    DrawCrop {
        from: Point,
        before: Option<Frame>,
    },
}

pub struct Editor {
    document: Document,
    tool: Tool,
    ink: Ink,
    selected: Option<ObjectId>,
    typing: Option<ObjectId>,
    gesture: Option<Gesture>,
    /// The tool and the crop from before the crop tool.
    before_crop: (Tool, Option<Frame>),
}

impl Editor {
    pub fn new(document: Document, tool: Tool, ink: Ink) -> Self {
        Self {
            before_crop: (Tool::default(), document.crop()),
            document,
            tool,
            ink,
            selected: None,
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

    pub fn tool(&self) -> Tool {
        self.tool
    }

    pub fn ink(&self) -> Ink {
        self.ink
    }

    pub fn selected(&self) -> Option<&Object> {
        self.document.object(self.selected?)
    }

    /// The text being typed. The window lays its field over it.
    pub fn typing(&self) -> Option<&Text> {
        match &self.document.object(self.typing?)?.shape {
            Shape::Text(text) => Some(text),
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
            self.selected = None;
            if self.tool != Tool::Crop {
                self.before_crop = (self.tool, self.document.crop());
            }
        }
        self.tool = tool;
    }

    /// Whether the crop tool has cut something that was not accepted yet.
    pub fn has_new_crop(&self) -> bool {
        self.tool == Tool::Crop && self.document.crop() != self.before_crop.1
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

    /// For the selected object, and for the next ones.
    pub fn set_colour(&mut self, colour: Colour) {
        self.ink.colour = colour;
        self.change_ink(|ink| ink.colour = colour);
    }

    /// For the selected object, and for the next ones.
    pub fn set_thickness(&mut self, thickness: Thickness) {
        self.ink.thickness = thickness;
        self.change_ink(|ink| ink.thickness = thickness);
    }

    fn change_ink(&mut self, change: impl FnOnce(&mut Ink)) {
        self.release();
        let target = self.typing.or(self.selected);
        // A text being typed has its own step, still open.
        if self.typing.is_none() {
            self.document.begin();
        }
        if let Some(object) = target.and_then(|id| self.document.object_mut(id))
            && !matches!(object.shape, Shape::Mask(_))
        {
            change(&mut object.ink);
        }
        if self.typing.is_none() {
            self.document.commit();
        }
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

    fn drop_lost_selection(&mut self) {
        self.selected = self
            .selected
            .filter(|id| self.document.object(*id).is_some());
    }

    /// Chooses what is under the pointer, whatever the tool. What was chosen
    /// stays when nothing is there.
    pub fn select_at(&mut self, pointer: Pointer) {
        if self.typing.is_none() && self.tool != Tool::Crop {
            let below = self.document.object_at(pointer.at, REACH * pointer.pixel);
            self.selected = below.or(self.selected);
        }
    }

    pub fn delete_selected(&mut self) {
        self.stop();
        if let Some(id) = self.selected.take() {
            self.document.begin();
            self.document.remove(id);
            self.document.commit();
        }
    }

    /// Moves the selected object by whole pixels, with the arrow keys.
    pub fn nudge(&mut self, by: Vector) {
        self.stop();
        if let Some(id) = self.selected {
            self.document.begin();
            if let Some(object) = self.document.object_mut(id) {
                *object = object.moved(by);
            }
            self.document.commit_run(id);
        }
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
        self.selected.take().is_some()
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

    pub fn under(&self, pointer: Pointer) -> Under {
        if let Some(handle) = self.handle_at(pointer) {
            return Under::Handle(handle);
        }
        if self.tool == Tool::Crop {
            return match self.document.crop() {
                Some(crop) if crop.to_rectangle().contains(pointer.at) => Under::Movable,
                _ => Under::Nothing,
            };
        }
        let below = self
            .document
            .object_at(pointer.at, REACH * pointer.pixel)
            .and_then(|id| self.document.object(id));
        match (self.tool, below.map(|object| &object.shape)) {
            (Tool::Move, Some(_)) => Under::Movable,
            (Tool::Text, Some(Shape::Text(_))) => Under::Text,
            _ => Under::Nothing,
        }
    }

    /// The handles to draw, on the selected object or on the crop.
    pub fn handles(&self) -> Vec<(Handle, Point)> {
        let sides = |area: Rectangle| {
            Grip::ALL
                .into_iter()
                .map(|grip| (Handle::Side(grip), grip.place(area)))
                .collect()
        };
        if self.tool == Tool::Crop {
            return sides(self.document.visible().to_rectangle());
        }
        match self.selected().map(|object| &object.shape) {
            Some(Shape::Arrow(arrow)) => vec![
                (Handle::ArrowEnd, arrow.to),
                (Handle::ArrowStart, arrow.from),
                (Handle::ArrowBend, arrow.middle()),
            ],
            Some(Shape::Rectangle(area)) => sides(*area),
            Some(Shape::Mask(mask)) => sides(mask.area),
            _ => Vec::new(),
        }
    }

    fn handle_at(&self, pointer: Pointer) -> Option<Handle> {
        self.handles()
            .into_iter()
            .map(|(handle, place)| (handle, place.distance(pointer.at)))
            .filter(|(_, distance)| *distance <= HANDLE_REACH * pointer.pixel)
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(handle, _)| handle)
    }

    pub fn press(&mut self, pointer: Pointer) {
        // A press beside a text being typed only ends it.
        if self.typing.is_some() {
            self.finish_text();
            return;
        }
        self.release();

        // The handles of the selected object can be caught with any tool. The
        // object itself only with the move tool, or nothing could be drawn
        // above it.
        let handle = self.handle_at(pointer);
        self.document.begin();
        if let Some(handle) = handle {
            self.gesture = match (handle, self.selected()) {
                (_, Some(object)) => Some(Gesture::ObjectHandle {
                    handle,
                    object: object.clone(),
                }),
                (Handle::Side(grip), None) => Some(Gesture::CropHandle {
                    grip,
                    crop: self.document.visible(),
                }),
                _ => None,
            };
            return;
        }

        let from = pointer.at;
        let below = self.document.object_at(from, REACH * pointer.pixel);
        match self.tool {
            Tool::Move => {
                self.selected = below;
                self.gesture = self.selected().map(|object| Gesture::MoveObject {
                    from,
                    object: object.clone(),
                });
            }
            Tool::Arrow => {
                self.selected = None;
                self.gesture = Some(Gesture::DrawArrow {
                    path: vec![from],
                    drawn: None,
                });
            }
            Tool::Rectangle | Tool::Mask => {
                self.selected = None;
                self.gesture = Some(Gesture::DrawArea { from, drawn: None });
            }
            Tool::Number => {
                let id = self.document.add(Shape::Number(from), self.ink);
                self.selected = Some(id);
                self.gesture = self.selected().map(|object| Gesture::MoveObject {
                    from,
                    object: object.clone(),
                });
            }
            Tool::Text => self.type_at(from, below),
            Tool::Crop => {
                self.gesture = Some(match self.document.crop() {
                    Some(crop) if crop.to_rectangle().contains(from) => {
                        Gesture::MoveCrop { from, crop }
                    }
                    before => Gesture::DrawCrop { from, before },
                });
            }
        }
    }

    pub fn drag(&mut self, pointer: Pointer) {
        let Some(mut gesture) = self.gesture.take() else {
            return;
        };
        let smallest = SMALLEST * pointer.pixel;
        match &mut gesture {
            Gesture::MoveObject { from, object } => {
                let moved = object.moved(pointer.at - *from);
                self.replace(moved);
            }
            Gesture::ObjectHandle { handle, object } => {
                self.replace(pulled(object, *handle, pointer));
            }
            Gesture::DrawArrow { path, drawn } => {
                path.push(pointer.at);
                let from = path[0];
                let arrow = if pointer.straight {
                    Some(Arrow::straight(from, at_a_round_angle(from, pointer.at)))
                } else {
                    Arrow::along(path)
                };
                let shape = arrow
                    .filter(|arrow| arrow.from.distance(arrow.to) >= smallest)
                    .map(Shape::Arrow);
                self.draw(drawn, shape);
            }
            Gesture::DrawArea { from, drawn } => {
                let to = if pointer.straight {
                    squared(*from, pointer.at)
                } else {
                    pointer.at
                };
                let opposite = if pointer.from_centre {
                    *from - (to - *from)
                } else {
                    *from
                };
                let area = between(opposite, to);
                let is_large_enough = area.width.max(area.height) >= smallest;
                let shape = is_large_enough.then(|| {
                    // The mask keeps its tints while it grows.
                    let seed = drawn
                        .and_then(|id| self.document.object(id))
                        .and_then(|object| match &object.shape {
                            Shape::Mask(mask) => Some(mask.seed),
                            _ => None,
                        });
                    match (self.tool, seed) {
                        (Tool::Mask, Some(seed)) => Shape::Mask(Mask { area, seed }),
                        (Tool::Mask, None) => Shape::Mask(Mask::new(area)),
                        _ => Shape::Rectangle(area),
                    }
                });
                self.draw(drawn, shape);
            }
            Gesture::MoveCrop { from, crop } => {
                self.document.set_crop(Some(shifted(
                    *crop,
                    pointer.at - *from,
                    self.document.frame(),
                )));
            }
            Gesture::CropHandle { grip, crop } => {
                let area = grip.resize(crop.to_rectangle(), pointer.at, pointer.straight);
                self.crop_to(area);
            }
            Gesture::DrawCrop { from, before } => {
                let to = if pointer.straight {
                    squared(*from, pointer.at)
                } else {
                    pointer.at
                };
                let area = between(*from, to);
                if area.width.min(area.height) >= smallest {
                    self.crop_to(area);
                } else {
                    self.document.set_crop(*before);
                }
            }
        }
        self.gesture = Some(gesture);
    }

    /// Ends the gesture as one step.
    pub fn release(&mut self) {
        if self.gesture.take().is_some() {
            self.document.commit();
        }
    }

    /// With the move tool, opens a text again.
    pub fn double_click(&mut self, pointer: Pointer) {
        let below = self
            .document
            .object_at(pointer.at, REACH * pointer.pixel)
            .and_then(|id| self.document.object(id));
        if self.tool == Tool::Move
            && let Some(object) = below
            && matches!(object.shape, Shape::Text(_))
        {
            let id = object.id;
            self.release();
            self.document.begin();
            self.type_at(pointer.at, Some(id));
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
            };
            self.document.add(Shape::Text(text), self.ink)
        });
        self.selected = Some(id);
        self.typing = Some(id);
    }

    /// The whole content of the field, after each key. A text that reaches the
    /// edge of the picture moves back: what is outside would be missing from
    /// the file, and typed blind.
    pub fn type_text(&mut self, content: &str) {
        let (visible, scale) = (
            self.document.visible().to_rectangle(),
            self.document.scale(),
        );
        if let Some(object) = self.typing.and_then(|id| self.document.object_mut(id)) {
            if let Shape::Text(text) = &mut object.shape {
                content.clone_into(&mut text.content);
            }
            let size = object.bounds(scale).size();
            if let Shape::Text(text) = &mut object.shape {
                let last = |start: f32, length: f32, size: f32| start + (length - size).max(0.0);
                text.at.x = text.at.x.min(last(visible.x, visible.width, size.width));
                text.at.y = text.at.y.min(last(visible.y, visible.height, size.height));
            }
        }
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

    fn replace(&mut self, new: Object) {
        if let Some(object) = self.document.object_mut(new.id) {
            *object = new;
        }
    }

    /// Shows the object being drawn, or takes it away while it is too small.
    fn draw(&mut self, drawn: &mut Option<ObjectId>, shape: Option<Shape>) {
        match (*drawn, shape) {
            (Some(id), Some(shape)) => {
                if let Some(object) = self.document.object_mut(id) {
                    object.shape = shape;
                }
            }
            (Some(id), None) => {
                self.document.remove(id);
                *drawn = None;
            }
            (None, Some(shape)) => *drawn = Some(self.document.add(shape, self.ink)),
            (None, None) => {}
        }
        self.selected = *drawn;
    }

    /// A crop always keeps one pixel at least.
    fn crop_to(&mut self, area: Rectangle) {
        let frame = Frame::covering(area, self.document.frame());
        if !frame.is_empty() {
            self.document.set_crop(Some(frame));
        }
    }
}

/// `object` once `handle` is under the pointer.
fn pulled(object: &Object, handle: Handle, pointer: Pointer) -> Object {
    let mut object = object.clone();
    let to = |from| {
        if pointer.straight {
            at_a_round_angle(from, pointer.at)
        } else {
            pointer.at
        }
    };
    match (&mut object.shape, handle) {
        (Shape::Arrow(arrow), Handle::ArrowStart) => {
            *arrow = arrow.with_ends(to(arrow.to), arrow.to);
        }
        (Shape::Arrow(arrow), Handle::ArrowEnd) => {
            *arrow = arrow.with_ends(arrow.from, to(arrow.from));
        }
        (Shape::Arrow(arrow), Handle::ArrowBend) => *arrow = arrow.bent_through(pointer.at),
        (Shape::Rectangle(area), Handle::Side(grip)) => {
            *area = grip.resize(*area, pointer.at, pointer.straight);
        }
        (Shape::Mask(mask), Handle::Side(grip)) => {
            mask.area = grip.resize(mask.area, pointer.at, pointer.straight);
        }
        _ => {}
    }
    object
}

/// `crop` moved by whole pixels, and kept whole inside the picture.
fn shifted(crop: Frame, by: Vector, picture: Frame) -> Frame {
    let along = |start: u32, by: f32, length: u32, limit: u32| {
        (start as f32 + by)
            .round()
            .clamp(0.0, (limit - length) as f32) as u32
    };
    Frame {
        x: along(crop.x, by.x, crop.width, picture.width),
        y: along(crop.y, by.y, crop.height, picture.height),
        ..crop
    }
}

#[cfg(test)]
mod tests;
