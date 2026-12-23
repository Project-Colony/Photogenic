//! From a press of the pointer to its release: drawing, moving, and pulling a
//! handle.

use super::{Editor, HANDLE_REACH, Handle, Pointer, REACH, SMALLEST, Tool, Under};
use crate::engine::document::area::{Area, Kind};
use crate::engine::document::arrow::{Arrow, Tie, at_a_round_angle};
use crate::engine::document::badge::{Badge, Count};
use crate::engine::document::cuts::Axis;
use crate::engine::document::object::{Mask, Object, ObjectId, Shape};
use crate::engine::geometry::{Frame, Grip, between, squared};
use iced::{Point, Rectangle, Vector};

/// How much further than the other way the hand has to go to cut that way
/// instead.
const TURN: f32 = 1.5;
/// How far inside a text its handles can be caught, in points of the window.
const TEXT_EDGE: f32 = 6.0;

#[derive(Debug, Clone)]
pub(super) enum Gesture {
    Move {
        from: Point,
        /// What moves, and the arrows that follow it, as they were.
        objects: Vec<Object>,
        part: Part,
    },
    ObjectHandle {
        handle: Handle,
        object: Object,
    },
    /// A frame around what is to be selected.
    Select {
        from: Point,
        to: Point,
        kept: Vec<ObjectId>,
    },
    /// The path of the hand so far, from the middle of a badge or from anywhere.
    DrawArrow {
        path: Vec<Point>,
        badge: Option<ObjectId>,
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
    /// A band that is taken out, from where the hand has pressed.
    Cut {
        from: Point,
        to: Point,
        axis: Option<Axis>,
        /// What the hand has pressed, to put its band back.
        join: Option<(Axis, usize)>,
        /// What was visible before.
        limits: Frame,
    },
}

/// The two frames of a call-out move apart from each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Whole,
    Detail,
    Copy,
}

impl Editor {
    pub fn under(&self, pointer: Pointer) -> Under {
        if let Some(handle) = self.handle_at(pointer) {
            return Under::Handle(handle);
        }
        if self.tool == Tool::Crop {
            return match self.document.crop().filter(|_| self.is_cropping()) {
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

    /// The handles to draw, on the only selected object or on the crop.
    pub fn handles(&self) -> Vec<(Handle, Point)> {
        let sides = |area: Rectangle| {
            Grip::ALL
                .into_iter()
                .map(|grip| (Handle::Side(grip), grip.place(area)))
                .collect()
        };
        if self.is_cropping() {
            return sides(self.document.visible().to_rectangle());
        }
        if self.is_cutting() {
            return self.joins();
        }
        let Some(object) = self.selected().filter(|_| self.typing.is_none()) else {
            return Vec::new();
        };
        match &object.shape {
            Shape::Arrow(arrow) => vec![
                (Handle::ArrowEnd, arrow.to),
                (Handle::ArrowStart, arrow.shown().from),
                (Handle::ArrowBend, arrow.middle()),
            ],
            Shape::Area(area) => {
                let mut handles: Vec<_> = sides(area.area);
                let copy = area.enlarged();
                handles.extend(copy.map(|copy| (Handle::Copy, copy.center())));
                handles
            }
            Shape::Mask(mask) => sides(mask.area),
            Shape::Text(_) => {
                let bounds = object.bounds(self.document.scale());
                [Grip::Left, Grip::Right]
                    .map(|grip| (Handle::Side(grip), grip.place(bounds)))
                    .into()
            }
            Shape::Number(_) => Vec::new(),
        }
    }

    /// In the middle of each line where a band was cut out.
    fn joins(&self) -> Vec<(Handle, Point)> {
        let visible = self.document.visible();
        let middle = visible.to_rectangle().center();
        let of = |axis: Axis| {
            let joins = self.document.cuts().joins(axis).enumerate();
            // At the edge there is only one half.
            let seen = axis.of(visible);
            let is_seen = move |join: u32| seen.start < join && join < seen.end;
            joins
                .filter(move |(_, join)| is_seen(*join))
                .map(move |(index, join)| {
                    let at = match axis {
                        Axis::Rows => Point::new(middle.x, join as f32),
                        Axis::Columns => Point::new(join as f32, middle.y),
                    };
                    (Handle::Join(axis, index), at)
                })
        };
        Axis::BOTH.into_iter().flat_map(of).collect()
    }

    /// A band is closing under the hand.
    pub fn is_closing(&self) -> bool {
        matches!(self.gesture, Some(Gesture::Cut { .. }))
    }

    /// Where the hand can go: over the whole of what a band closes.
    pub fn limits(&self) -> Frame {
        match self.gesture {
            Some(Gesture::Cut { limits, .. }) => limits,
            _ if self.is_cropping() => self.document.frame(),
            _ => self.document.visible(),
        }
    }

    /// How many rows or columns the hand is taking out, and where they were.
    pub fn closing(&self) -> Option<(Axis, u32, Point)> {
        let Some(Gesture::Cut {
            from,
            to,
            axis,
            limits,
            ..
        }) = &self.gesture
        else {
            return None;
        };
        let axis = (*axis)?;
        let length = |frame| axis.of(frame).end - axis.of(frame).start;
        let gone = length(*limits) - length(self.document.visible());
        let join = match axis {
            Axis::Rows => Point::new(from.x, from.y.min(to.y)),
            Axis::Columns => Point::new(from.x.min(to.x), from.y),
        };
        (gone > 0).then_some((axis, gone, join))
    }

    fn handle_at(&self, pointer: Pointer) -> Option<Handle> {
        // The ones of a text leave its first and its last letters free.
        let is_in_text = self.selected().is_some_and(|object| {
            let bounds = object.bounds(self.document.scale());
            let inside = bounds.shrink(TEXT_EDGE * pointer.pixel);
            matches!(object.shape, Shape::Text(_)) && inside.contains(pointer.at)
        });
        if is_in_text && self.tool != Tool::Crop || self.is_in_a_badge(pointer.at) {
            return None;
        }
        self.handles()
            .into_iter()
            .map(|(handle, place)| (handle, place.distance(pointer.at)))
            .filter(|(_, distance)| *distance <= HANDLE_REACH * pointer.pixel)
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(handle, _)| handle)
    }

    /// Whether a press is for a badge and not for the selected arrow, whose ends
    /// can be very close to it: the one that the arrow starts from, or any one
    /// with the tool that pulls arrows from them.
    fn is_in_a_badge(&self, at: Point) -> bool {
        let Some(Shape::Arrow(arrow)) = self.selected().map(|object| &object.shape) else {
            return false;
        };
        let own = arrow.tie.map(|tie| tie.badge);
        let mut badges = self.document.objects().iter().filter(|object| {
            matches!(object.shape, Shape::Number(_))
                && (self.tool == Tool::Number || own == Some(object.id))
        });
        badges.any(|badge| badge.is_at(at, 0.0, self.document.scale()))
    }

    /// The frame that is drawn to select what is in it.
    pub fn selecting(&self) -> Option<Rectangle> {
        match &self.gesture {
            Some(Gesture::Select { from, to, .. }) => Some(between(*from, *to)),
            _ => None,
        }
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
                (Handle::Copy, Some(object)) => Some(Gesture::Move {
                    from: pointer.at,
                    objects: vec![object.clone()],
                    part: Part::Copy,
                }),
                (_, Some(object)) => Some(Gesture::ObjectHandle {
                    handle,
                    object: object.clone(),
                }),
                (Handle::Join(axis, join), _) => Some(Gesture::Cut {
                    from: pointer.at,
                    to: pointer.at,
                    axis: None,
                    join: Some((axis, join)),
                    limits: self.document.visible(),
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
            Tool::Move => self.press_to_move(pointer, below),
            Tool::Arrow => {
                self.selection.clear();
                self.gesture = Some(Gesture::DrawArrow {
                    path: vec![from],
                    badge: None,
                    drawn: None,
                });
            }
            Tool::Rectangle | Tool::Mask => {
                self.selection.clear();
                self.gesture = Some(Gesture::DrawArea { from, drawn: None });
            }
            Tool::Number => self.press_a_badge(pointer, below),
            Tool::Text => self.type_at(from, below),
            Tool::Crop if self.is_cutting() => {
                self.gesture = Some(Gesture::Cut {
                    from,
                    to: from,
                    axis: None,
                    join: None,
                    limits: self.document.visible(),
                });
            }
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

    /// With Shift, the object under the pointer joins the selection or leaves
    /// it.
    fn press_to_move(&mut self, pointer: Pointer, below: Option<ObjectId>) {
        let is_more = pointer.straight;
        let Some(below) = below else {
            if !is_more {
                self.selection.clear();
            }
            self.gesture = Some(Gesture::Select {
                from: pointer.at,
                to: pointer.at,
                kept: self.selection.clone(),
            });
            return;
        };
        match self.selection.iter().position(|id| *id == below) {
            Some(place) if is_more => {
                self.selection.remove(place);
                self.is_chosen = true;
                return;
            }
            Some(_) => {}
            None if is_more => self.selection.push(below),
            None => self.selection = vec![below],
        }
        self.is_chosen = true;
        let part = match self.selected().map(|object| &object.shape) {
            Some(Shape::Area(area)) if area.kind == Kind::CallOut => {
                if area.is_on_copy(pointer.at, REACH * pointer.pixel) {
                    Part::Copy
                } else {
                    Part::Detail
                }
            }
            _ => Part::Whole,
        };
        let follows = |object: &Object| match &object.shape {
            Shape::Arrow(arrow) => arrow
                .tie
                .is_some_and(|tie| self.selection.contains(&tie.badge)),
            _ => false,
        };
        let objects = self.document.objects().iter();
        self.gesture = Some(Gesture::Move {
            from: pointer.at,
            objects: objects
                .filter(|object| self.selection.contains(&object.id) || follows(object))
                .cloned()
                .collect(),
            part,
        });
    }

    /// A badge where there is none, then the arrow that a drag pulls from it.
    /// With Shift, it is the first one of another series.
    fn press_a_badge(&mut self, pointer: Pointer, below: Option<ObjectId>) {
        if self.is_selected_arrow(below) {
            // For a double click, which turns it around.
            return;
        }
        let existing = below.and_then(|id| Some((id, self.document.badge(id)?)));
        let (id, badge) = existing.unwrap_or_else(|| {
            let badge = self.next_badge(pointer.at, pointer.straight);
            (self.document.add(Shape::Number(badge), self.ink), badge)
        });
        self.selection = vec![id];
        self.is_chosen = existing.is_some();
        // The next one goes on in the same way.
        self.variants.number = badge.count;
        let at = badge.at;
        self.gesture = Some(Gesture::DrawArrow {
            path: vec![at],
            badge: Some(id),
            drawn: None,
        });
    }

    fn next_badge(&self, at: Point, is_new_series: bool) -> Badge {
        let (count, last) = self.series_in_use();
        let series = last
            .filter(|_| !is_new_series)
            .unwrap_or_else(|| self.document.new_series());
        let is_fixed = count == Count::Fixed;
        Badge {
            at,
            series,
            count,
            set: is_fixed.then(|| self.document.next_number(series)),
        }
    }

    /// A badge, or the one that an arrow was pulled from.
    pub(super) fn badge_of(&self, object: &Object) -> Option<Badge> {
        match &object.shape {
            Shape::Number(badge) => Some(*badge),
            Shape::Arrow(arrow) => self.document.badge(arrow.tie?.badge),
            _ => None,
        }
    }

    /// How the next badge is counted, and the series it goes on with: the one of
    /// the selected badge, or the last one that is counted in the way in use.
    /// `None` starts another series.
    fn series_in_use(&self) -> (Count, Option<u32>) {
        let selected = self.selected().and_then(|object| self.badge_of(object));
        if let Some(badge) = selected {
            return (badge.count, Some(badge.series));
        }
        let count = self.variants.number;
        let last = self.document.last_badge(count);
        (count, last.map(|badge| badge.series))
    }

    /// The number of the next badge, and how it is written.
    pub fn next_number(&self) -> (Count, usize) {
        let (count, series) = self.series_in_use();
        let number = series.map_or(1, |series| self.document.next_number(series));
        (count, number)
    }

    pub fn drag(&mut self, pointer: Pointer) {
        let Some(mut gesture) = self.gesture.take() else {
            return;
        };
        let smallest = SMALLEST * pointer.pixel;
        match &mut gesture {
            Gesture::Move {
                from,
                objects,
                part,
            } => {
                let by = pointer.at - *from;
                // The arrows that follow a badge start again from where they
                // were, or each move would bend them a little more.
                for object in objects.iter() {
                    self.replace(object.clone());
                }
                for object in objects.iter() {
                    if self.selection.contains(&object.id) {
                        self.replace(moved_part(object, *part, by));
                    }
                }
            }
            Gesture::Select { from, to, kept } => {
                *to = pointer.at;
                self.select_in(between(*from, *to), kept);
            }
            Gesture::ObjectHandle { handle, object } => {
                self.replace(pulled(object, *handle, pointer, self.document.scale()));
            }
            Gesture::DrawArrow { path, badge, drawn } => {
                path.push(pointer.at);
                let shape = self.arrow_along(path, *badge, pointer);
                self.draw(drawn, shape);
                // Back on its badge, there is no arrow: the badge is selected.
                if let (None, Some(badge)) = (&drawn, badge) {
                    self.selection = vec![*badge];
                }
            }
            Gesture::DrawArea { from, drawn } => {
                let shape = self.area_from(*from, *drawn, pointer);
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
            Gesture::Cut { from, to, axis, .. } => {
                *to = pointer.at;
                let by = pointer.at - *from;
                let (across, down) = (by.x.abs(), by.y.abs());
                *axis = match *axis {
                    _ if across.max(down) < smallest => None,
                    Some(Axis::Rows) if across <= down * TURN => Some(Axis::Rows),
                    Some(Axis::Columns) if down <= across * TURN => Some(Axis::Columns),
                    _ if across > down => Some(Axis::Columns),
                    _ => Some(Axis::Rows),
                };
                self.document.restart();
                if let Some(axis) = *axis {
                    let ends = [*from, pointer.at].map(|point| axis.along(point).round().max(0.0));
                    let band = ends[0].min(ends[1]) as u32..ends[0].max(ends[1]) as u32;
                    self.document.cut_out(axis, band);
                }
            }
        }
        self.gesture = Some(gesture);
    }

    /// The clean arrow that the path of the hand stands for. `None` while it is
    /// too short.
    fn arrow_along(
        &self,
        path: &[Point],
        badge: Option<ObjectId>,
        pointer: Pointer,
    ) -> Option<Shape> {
        let from = path[0];
        let mut arrow = if pointer.straight {
            Arrow::straight(from, at_a_round_angle(from, pointer.at))
        } else {
            Arrow::along(path)?
        };
        let mut hidden = 0.0;
        if let Some(badge) = badge {
            let object = self.document.object(badge)?;
            hidden = object.ink.thickness.badge_radius(self.document.scale());
            // The document sets how far it reaches.
            arrow.tie = Some(Tie {
                badge,
                reach: hidden,
            });
            hidden *= 1.5;
        }
        arrow.heads = self.variants.arrow;
        let is_long_enough = from.distance(arrow.to) >= hidden + SMALLEST * pointer.pixel;
        is_long_enough.then_some(Shape::Arrow(arrow))
    }

    /// What a drag from `from` draws. `None` while it is too small.
    fn area_from(&self, from: Point, drawn: Option<ObjectId>, pointer: Pointer) -> Option<Shape> {
        let is_mask = self.tool == Tool::Mask;
        let to = if pointer.straight {
            squared(from, pointer.at)
        } else {
            pointer.at
        };
        let opposite = if pointer.from_centre {
            from - (to - from)
        } else {
            from
        };
        let mut area = between(opposite, to);
        if area.width.max(area.height) < SMALLEST * pointer.pixel {
            return None;
        }
        if is_mask {
            let drawn = drawn.and_then(|id| self.document.object(id));
            // The mask keeps its tints while it grows.
            return Some(Shape::Mask(match drawn.map(|object| &object.shape) {
                Some(Shape::Mask(mask)) => Mask {
                    area,
                    ..mask.clone()
                },
                _ => Mask::new(area, self.variants.mask),
            }));
        }
        let kind = match self.variants.area {
            // The copy comes with the release: until then, it would jump from
            // one side to the other.
            Kind::CallOut => Kind::Outline,
            Kind::Highlight => {
                area = self.line_of_text(area, from);
                Kind::Highlight
            }
            kind => kind,
        };
        Some(Shape::Area(Area::new(area, kind)))
    }

    /// A marker goes straight along a line of text, whatever the hand does.
    /// Over several lines, it covers what the hand goes around.
    fn line_of_text(&self, area: Rectangle, from: Point) -> Rectangle {
        let line = self.ink.thickness.marker(self.document.scale());
        if area.height > line {
            return area;
        }
        Rectangle {
            y: from.y - line / 2.0,
            height: line,
            ..area
        }
    }

    /// Ends the gesture as one step.
    pub fn release(&mut self) {
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        if let Gesture::DrawArea {
            drawn: Some(id), ..
        } = gesture
            && self.tool == Tool::Rectangle
            && self.variants.area == Kind::CallOut
        {
            let (visible, gap) = (self.document.visible(), self.gap());
            self.document.change(id, |object| {
                if let Shape::Area(area) = &mut object.shape {
                    area.kind = Kind::CallOut;
                    *area = area.with_copy_beside(visible, gap);
                }
            });
        }
        if let Gesture::Cut {
            axis: None,
            join: Some((axis, join)),
            ..
        } = gesture
        {
            self.document.put_back(axis, join);
        }
        self.document.commit();
    }

    fn replace(&mut self, new: Object) {
        self.document.change(new.id, |object| *object = new);
    }

    /// Shows the object being drawn, or takes it away while it is too small.
    fn draw(&mut self, drawn: &mut Option<ObjectId>, shape: Option<Shape>) {
        match (*drawn, shape) {
            (Some(id), Some(shape)) => {
                self.document.change(id, |object| object.shape = shape);
            }
            (Some(id), None) => {
                self.document.remove(id);
                *drawn = None;
            }
            (None, Some(shape)) => *drawn = Some(self.document.add(shape, self.ink)),
            (None, None) => {}
        }
        self.selection = drawn.iter().copied().collect();
        self.is_chosen &= drawn.is_none();
    }

    /// A crop always keeps one pixel at least.
    fn crop_to(&mut self, area: Rectangle) {
        let frame = Frame::covering(area, self.document.frame());
        if !frame.is_empty() {
            self.document.set_crop(Some(frame));
        }
    }
}

fn moved_part(object: &Object, part: Part, by: Vector) -> Object {
    let mut object = object.clone();
    match (&mut object.shape, part) {
        (Shape::Area(area), Part::Copy) => {
            if let Some(copy) = &mut area.copy {
                copy.centre += by;
            }
        }
        (Shape::Area(area), Part::Detail) => area.area = area.area + by,
        _ => object = object.moved(by),
    }
    object
}

/// `object` once `handle` is under the pointer.
fn pulled(object: &Object, handle: Handle, pointer: Pointer, scale: f32) -> Object {
    let mut object = object.clone();
    let bounds = object.bounds(scale);
    let letters = object.ink.thickness.text_size(scale);
    let to = |from| {
        if pointer.straight {
            at_a_round_angle(from, pointer.at)
        } else {
            pointer.at
        }
    };
    match (&mut object.shape, handle) {
        (Shape::Arrow(arrow), Handle::ArrowStart) => {
            // It leaves its badge, from where it was seen.
            let seen = Arrow {
                tie: None,
                ..arrow.shown()
            };
            *arrow = seen.with_ends(to(seen.to), seen.to);
        }
        (Shape::Arrow(arrow), Handle::ArrowEnd) => {
            *arrow = arrow.with_ends(arrow.from, to(arrow.from));
        }
        (Shape::Arrow(arrow), Handle::ArrowBend) => *arrow = arrow.bent_through(pointer.at),
        (Shape::Area(area), Handle::Side(grip)) => {
            area.area = grip.resize(area.area, pointer.at, pointer.straight);
        }
        (Shape::Mask(mask), Handle::Side(grip)) => {
            mask.area = grip.resize(mask.area, pointer.at, pointer.straight);
        }
        (Shape::Text(text), Handle::Side(grip)) => {
            // The width of the lines. A side does not go past the other one.
            let padding = text.dress.padding(letters).width;
            let width = if grip == Grip::Left {
                bounds.x + bounds.width - pointer.at.x
            } else {
                pointer.at.x - bounds.x
            };
            let width = (width - 2.0 * padding).max(letters * 1.5);
            if grip == Grip::Left {
                text.at.x = bounds.x + bounds.width - padding - width;
            }
            text.width = Some(width);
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
