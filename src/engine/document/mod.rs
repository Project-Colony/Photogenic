//! The picture being annotated: the capture, which never changes, the objects
//! on it, the crop, and every state it went through.

pub mod area;
pub mod arrow;
pub mod badge;
pub mod cuts;
pub mod object;
pub mod variants;

use super::geometry::Frame;
use area::Kind;
use arrow::{Arrow, Tie};
use badge::{Badge, Count};
use cuts::{Axis, Cuts};
use iced::{Point, Vector};
use image::RgbaImage;
use object::{Ink, Object, ObjectId, Shape};
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

pub struct Document {
    picture: Arc<RgbaImage>,
    scale: f32,
    /// A shape gets a thin edge where its colour would be lost.
    has_edges: bool,
    /// A torn line shows where a band was taken out.
    has_tears: bool,
    state: State,
    /// The states before each step. Whole states and no limit: a list of
    /// objects is small, and dropping the oldest step could drop a mask.
    past: Vec<State>,
    future: Vec<State>,
    /// The state before the step in progress.
    before: Option<State>,
    /// What the last step repeats, see [`Document::commit_run`].
    run: Option<Run>,
    next_id: ObjectId,
    /// The last state that was copied or saved. `None` when the picture itself
    /// has cost some work, and is nowhere yet.
    kept: Option<State>,
}

/// Small changes of the same kind to the same objects are one step.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Run {
    /// With the arrow keys.
    Move(Vec<ObjectId>),
    /// With the wheel, the number of a badge or the size of a copy.
    Amount(ObjectId),
}

/// Between a badge and the arrow that starts from it, in points.
const BESIDE_BADGE: f32 = 6.0;

#[derive(Debug, Clone, Default, PartialEq)]
struct State {
    /// In drawing order: the last one is above the others.
    objects: Vec<Object>,
    crop: Option<Frame>,
    /// The places of the objects and of the crop are the ones that are shown,
    /// without these bands.
    cuts: Cuts,
    /// What the cuts have taken or made shorter, to give it back with a band.
    aside: Vec<Aside>,
}

/// An object as it was before the cuts, in the pixels of the capture.
#[derive(Debug, Clone, PartialEq)]
struct Aside {
    original: Object,
    /// What can still be seen of it, in the same pixels.
    left: Option<Object>,
}

impl Document {
    /// `scale` is the one of the screen the capture comes from, 1 for a file.
    /// The lines and the letters follow it.
    pub fn new(picture: Arc<RgbaImage>, scale: f32) -> Self {
        Self {
            picture,
            scale,
            has_edges: true,
            has_tears: true,
            state: State::default(),
            past: Vec::new(),
            future: Vec::new(),
            before: None,
            run: None,
            next_id: 1,
            kept: Some(State::default()),
        }
    }

    /// The same with these objects already on it, as they were stored.
    /// `is_kept` when a file has them too: closing loses nothing.
    pub(in crate::engine) fn with_objects(
        picture: Arc<RgbaImage>,
        scale: f32,
        objects: Vec<Object>,
        is_kept: bool,
    ) -> Self {
        let mut document = Self::new(picture, scale);
        let last = objects.iter().map(|object| object.id).max();
        document.next_id = last.map_or(1, |last| last + 1);
        document.state.objects = objects;
        document.follow_badges();
        if is_kept {
            document.kept = Some(document.state.clone());
        }
        document
    }

    /// Starts with this part only, the region or the window that was chosen.
    /// The rest can still be brought back with the crop tool.
    pub fn cropped_to(mut self, frame: Frame) -> Self {
        self.set_crop(Some(frame));
        self.kept = Some(self.state.clone());
        self
    }

    /// Closing it asks first, even when nothing was drawn.
    pub fn with_work(mut self) -> Self {
        self.kept = None;
        self
    }

    /// The capture as it was taken, with what the masks hide and what was cut
    /// out. Only for the renderer: everything else has to go through it.
    pub(super) fn picture(&self) -> &Arc<RgbaImage> {
        &self.picture
    }

    pub fn cuts(&self) -> &Cuts {
        &self.state.cuts
    }

    /// The whole picture without its cuts, whatever the crop.
    pub fn frame(&self) -> Frame {
        let left = |axis, length| self.state.cuts.left(axis, length);
        Frame::new(
            0,
            0,
            left(Axis::Columns, self.picture.width()),
            left(Axis::Rows, self.picture.height()),
        )
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn has_edges(&self) -> bool {
        self.has_edges
    }

    /// Not a step: it is a preference, and applies to the whole picture.
    pub fn set_edges(&mut self, has_edges: bool) {
        self.has_edges = has_edges;
    }

    pub fn has_tears(&self) -> bool {
        self.has_tears
    }

    /// Not a step either.
    pub fn set_tears(&mut self, has_tears: bool) {
        self.has_tears = has_tears;
    }

    pub fn crop(&self) -> Option<Frame> {
        self.state.crop
    }

    /// The part that is copied and saved.
    pub fn visible(&self) -> Frame {
        self.state.crop.unwrap_or_else(|| self.frame())
    }

    /// The part of the capture that it comes from, with the bands that were cut out
    /// of it.
    pub fn visible_in_the_capture(&self) -> Frame {
        self.cuts().frame_to_original(self.visible())
    }

    pub fn objects(&self) -> &[Object] {
        &self.state.objects
    }

    pub fn object(&self, id: ObjectId) -> Option<&Object> {
        self.state.objects.iter().find(|object| object.id == id)
    }

    /// The badges of a series in the order they were placed, each with its
    /// number. The order of drawing does not count: a badge brought forward
    /// keeps its number. Removing one closes the gap, and undo opens it again.
    fn numbers(&self, series: u32) -> Vec<(ObjectId, usize)> {
        let mut badges: Vec<_> = self
            .badges()
            .map(|(id, badge)| (id, badge, true))
            .chain(self.badges_cut_out().map(|(id, badge)| (id, badge, false)))
            .filter(|(_, badge, _)| badge.series == series)
            .collect();
        badges.sort_unstable_by_key(|(id, ..)| *id);
        let mut next = 1;
        let mut numbers = Vec::with_capacity(badges.len());
        for (id, badge, is_shown) in badges {
            // The one after a badge that was cut out takes the number that this
            // one was given.
            next = badge.set.unwrap_or(next);
            if is_shown {
                numbers.push((id, next));
                next += 1;
            }
        }
        numbers
    }

    fn badges_cut_out(&self) -> impl Iterator<Item = (ObjectId, Badge)> {
        let gone = self.state.aside.iter();
        let gone = gone.filter(|aside| aside.left.is_none());
        gone.filter_map(|aside| match aside.original.shape {
            Shape::Number(badge) => Some((aside.original.id, badge)),
            _ => None,
        })
    }

    fn badges(&self) -> impl Iterator<Item = (ObjectId, Badge)> {
        self.state
            .objects
            .iter()
            .filter_map(|object| match object.shape {
                Shape::Number(badge) => Some((object.id, badge)),
                _ => None,
            })
    }

    pub fn badge(&self, id: ObjectId) -> Option<Badge> {
        self.badges()
            .find(|(badge, _)| *badge == id)
            .map(|(_, badge)| badge)
    }

    /// What a badge shows. 0 for something else.
    pub fn number(&self, id: ObjectId) -> usize {
        self.badge(id)
            .and_then(|badge| {
                let mut numbers = self.numbers(badge.series).into_iter();
                numbers.find(|(badge, _)| *badge == id)
            })
            .map_or(0, |(_, number)| number)
    }

    /// What the next badge of a series will show.
    pub fn next_number(&self, series: u32) -> usize {
        self.numbers(series)
            .last()
            .map_or(1, |(_, number)| number + 1)
    }

    /// The badge that was placed last among the ones counted in this way.
    pub fn last_badge(&self, count: Count) -> Option<Badge> {
        self.badges()
            .filter(|(_, badge)| badge.count == count)
            .max_by_key(|(id, _)| *id)
            .map(|(_, badge)| badge)
    }

    /// A series that has no badge yet.
    pub fn new_series(&self) -> u32 {
        self.badges()
            .chain(self.badges_cut_out())
            .map(|(_, badge)| badge.series + 1)
            .max()
            .unwrap_or(0)
    }

    /// The highest object at `point`, give or take `reach`.
    pub fn object_at(&self, point: Point, reach: f32) -> Option<ObjectId> {
        let hit = |reach| {
            self.state
                .objects
                .iter()
                .rev()
                .find(|object| object.is_at(point, reach, self.scale))
                .map(|object| object.id)
        };
        // An exact hit first: the edge of a large object must not win over a
        // small one right under the pointer.
        hit(0.0).or_else(|| hit(reach))
    }

    /// Also true for a step in progress that has changed something.
    pub fn can_undo(&self) -> bool {
        let is_changing = |before| before != &self.state;
        !self.past.is_empty() || self.before.as_ref().is_some_and(is_changing)
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo(&mut self) {
        self.travel(|document| (&mut document.past, &mut document.future));
    }

    pub fn redo(&mut self) {
        self.travel(|document| (&mut document.future, &mut document.past));
    }

    fn travel(&mut self, way: fn(&mut Self) -> (&mut Vec<State>, &mut Vec<State>)) {
        self.commit();
        self.run = None;
        if let Some(state) = way(self).0.pop() {
            let left = std::mem::replace(&mut self.state, state);
            way(self).1.push(left);
        }
    }

    /// Whether something was drawn or cropped since the last copy or save.
    pub fn has_unkept_work(&self) -> bool {
        self.kept.as_ref() != Some(&self.state)
    }

    /// The same picture as it is now, without its past: what a thread can
    /// finish while the user goes on.
    pub fn snapshot(&self) -> Self {
        Self {
            state: self.state.clone(),
            has_edges: self.has_edges,
            has_tears: self.has_tears,
            next_id: self.next_id,
            kept: self.kept.clone(),
            ..Self::new(self.picture.clone(), self.scale)
        }
    }

    /// The same picture, with its cuts and its crop, and these objects only.
    pub(in crate::engine) fn with_only(&self, objects: Vec<Object>) -> Self {
        let mut document = self.snapshot();
        document.state.objects = objects;
        document.state.aside.clear();
        document.follow_badges();
        document
    }

    /// Whether a mask hides something that can still be seen in `other`, an
    /// earlier [`Self::snapshot`] of the same picture.
    pub fn hides_more_than(&self, other: &Self) -> bool {
        // In the pixels of the capture: one of them can be cut.
        let masks = |document: &Self| -> Vec<Frame> {
            let whole = document.frame();
            let objects = document.objects().iter();
            let masks = objects.filter_map(|object| match &object.shape {
                Shape::Mask(mask) => Some(document.cuts().frame_to_original(mask.frame(whole))),
                _ => None,
            });
            masks.collect()
        };
        let covered = masks(other);
        let visible = other.cuts().frame_to_original(other.visible());
        masks(self).into_iter().any(|mask| {
            let seen = mask.intersection(visible);
            !seen.is_empty() && !covered.iter().any(|mask| mask.holds(seen))
        })
    }

    /// To call once a copy or a save of `finished`, a [`Self::snapshot`], has
    /// worked. It can be the one of another picture, shown in the meantime.
    pub fn mark_kept(&mut self, finished: &Self) {
        if self.has_same_picture(finished) {
            self.kept = Some(finished.state.clone());
        }
    }

    /// Whether `other` is a [`Self::snapshot`] of this one, whatever was drawn
    /// since.
    pub fn has_same_picture(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.picture, &other.picture)
    }

    /// Whether `other`, a [`Self::snapshot`], has the same objects and the same
    /// crop.
    pub fn is_same_work(&self, other: &Self) -> bool {
        self.state == other.state
    }

    /// Opens a step: everything until [`Self::commit`] is undone at once.
    pub(super) fn begin(&mut self) {
        self.commit();
        self.before = Some(self.state.clone());
    }

    /// Closes the step. Nothing is kept of a step that changed nothing.
    pub(super) fn commit(&mut self) {
        if let Some(before) = self.before.take()
            && before != self.state
        {
            self.past.push(before);
            self.future.clear();
            self.run = None;
        }
    }

    /// Closes the step, and joins it to the one before if both repeat the same
    /// small change. Ten presses on an arrow key are one step.
    pub(super) fn commit_run(&mut self, run: Run) {
        let has_changed = self.before.as_ref() != Some(&self.state);
        if self.run.as_ref() == Some(&run) {
            self.before = None;
        } else {
            self.commit();
            self.run = has_changed.then_some(run);
        }
    }

    /// Goes back to where the step began, and stays in it.
    pub(super) fn restart(&mut self) {
        if let Some(before) = &self.before {
            self.state.clone_from(before);
        }
    }

    /// Goes back to where the step began.
    pub(super) fn rollback(&mut self) {
        if let Some(before) = self.before.take() {
            self.state = before;
        }
    }

    pub(super) fn add(&mut self, shape: Shape, ink: Ink) -> ObjectId {
        let id = self.next_id;
        self.next_id += 1;
        self.state.objects.push(Object { id, shape, ink });
        self.follow_badges();
        id
    }

    pub(super) fn change(&mut self, id: ObjectId, change: impl FnOnce(&mut Object)) {
        if let Some(object) = self.state.objects.iter_mut().find(|object| object.id == id) {
            change(object);
            self.follow_badges();
        }
    }

    pub(super) fn remove(&mut self, id: ObjectId) {
        if let Some(Badge {
            series,
            set: Some(number),
            ..
        }) = self.badge(id)
        {
            // The one after it takes its place, and the number it was given.
            let numbers = self.numbers(series);
            let next = numbers.iter().skip_while(|(badge, _)| *badge != id).nth(1);
            if let Some((next, _)) = next {
                self.change_badge(*next, |badge| {
                    badge.set.get_or_insert(number);
                });
            }
        }
        self.state.objects.retain(|object| object.id != id);
        self.follow_badges();
    }

    /// Copies these objects above the others, moved by `by`. A copy of a badge
    /// is the next one of its series.
    pub(super) fn duplicate(&mut self, ids: &[ObjectId], by: Vector) -> Vec<ObjectId> {
        let copied: Vec<_> = self
            .state
            .objects
            .iter()
            .filter(|object| ids.contains(&object.id))
            .map(|object| object.moved(by))
            .collect();
        // A copied arrow follows the copy of its badge, or no badge at all.
        let new_ids: BTreeMap<_, _> = copied
            .iter()
            .map(|object| object.id)
            .zip(self.next_id..)
            .collect();
        self.next_id += copied.len() as ObjectId;
        for mut object in copied {
            object.id = new_ids[&object.id];
            match &mut object.shape {
                Shape::Arrow(arrow) => {
                    if let Some(tie) = &mut arrow.tie {
                        // An unknown badge lets go of its arrow below.
                        tie.badge = new_ids.get(&tie.badge).copied().unwrap_or_default();
                    }
                }
                Shape::Number(badge) => {
                    badge.set =
                        (badge.count == Count::Fixed).then(|| self.next_number(badge.series));
                }
                _ => {}
            }
            self.state.objects.push(object);
        }
        self.follow_badges();
        new_ids.into_values().collect()
    }

    /// Draws these objects after the next one that they touch, or before the
    /// one below: a step that shows nothing would look like a key that does
    /// not work.
    pub(super) fn reorder(&mut self, ids: &[ObjectId], forward: bool) {
        let scale = self.scale;
        // A spotlight is under every object, wherever it is in the list.
        let has_place = |object: &Object| match object.shape {
            Shape::Area(area) => area.kind != Kind::Spotlight,
            _ => true,
        };
        let objects = &mut self.state.objects;
        if !forward {
            objects.reverse();
        }
        for place in (0..objects.len()).rev() {
            if !ids.contains(&objects[place].id) || !has_place(&objects[place]) {
                continue;
            }
            let bounds = objects[place].bounds(scale);
            let next = objects
                .iter()
                .enumerate()
                .skip(place + 1)
                .find(|(_, other)| {
                    !ids.contains(&other.id)
                        && has_place(other)
                        && other.bounds(scale).intersects(&bounds)
                });
            if let Some((next, _)) = next {
                objects[place..=next].rotate_left(1);
            }
        }
        if !forward {
            objects.reverse();
        }
    }

    /// Gives a badge its number. The ones after it go on from there.
    pub(super) fn set_number(&mut self, id: ObjectId, number: usize) {
        self.change_badge(id, |badge| badge.set = None);
        if self.number(id) != number
            || self
                .badge(id)
                .is_some_and(|badge| badge.count == Count::Fixed)
        {
            self.change_badge(id, |badge| badge.set = Some(number));
        }
    }

    /// Counts and writes a whole series in another way.
    pub(super) fn set_count(&mut self, series: u32, count: Count) {
        for (rank, (id, number)) in self.numbers(series).into_iter().enumerate() {
            self.change_badge(id, |badge| {
                badge.set = match count {
                    Count::Fixed => Some(number),
                    // Each kept its own: they follow each other again, from
                    // where the series starts.
                    _ if badge.count == Count::Fixed => {
                        Some(number).filter(|number| rank == 0 && *number != 1)
                    }
                    _ => badge.set,
                };
                badge.count = count;
            });
        }
    }

    fn change_badge(&mut self, id: ObjectId, change: impl FnOnce(&mut Badge)) {
        self.change(id, |object| {
            if let Shape::Number(badge) = &mut object.shape {
                change(badge);
            }
        });
    }

    /// Puts the start of each tied arrow back in the middle of its badge. An
    /// arrow whose badge is gone stays as it was seen.
    fn follow_badges(&mut self) {
        let radius = |object: &Object| object.ink.thickness.badge_radius(self.scale);
        let badges: Vec<_> = self
            .state
            .objects
            .iter()
            .filter_map(|object| match object.shape {
                Shape::Number(badge) => Some((object.id, badge.at, radius(object))),
                _ => None,
            })
            .collect();
        for object in &mut self.state.objects {
            let Shape::Arrow(arrow) = &mut object.shape else {
                continue;
            };
            let Some(tie) = arrow.tie else {
                continue;
            };
            let stroke = object.ink.thickness.stroke(self.scale);
            *arrow = match badges.iter().find(|(badge, ..)| *badge == tie.badge) {
                Some((_, at, radius)) => {
                    let mut arrow = if arrow.from == *at {
                        *arrow
                    } else {
                        arrow.with_ends(*at, arrow.to)
                    };
                    let reach = radius + stroke / 2.0 + BESIDE_BADGE * self.scale;
                    arrow.tie = Some(Tie { reach, ..tie });
                    arrow
                }
                None => Arrow {
                    tie: None,
                    ..arrow.shown()
                },
            };
        }
    }

    /// Keeps only `crop`, or the whole picture again.
    pub(super) fn set_crop(&mut self, crop: Option<Frame>) {
        self.state.crop = crop.filter(|crop| *crop != self.frame());
    }

    /// Takes a band of what is visible out of the picture, from one side to the
    /// other. At the end of what is visible, there is nothing to join: it is a
    /// crop. Something always stays.
    pub(super) fn cut_out(&mut self, axis: Axis, band: Range<u32>) {
        let visible = self.visible();
        let whole = axis.of(visible);
        let band = band.start.max(whole.start)..band.end.min(whole.end);
        if band.is_empty() || band == whole {
            return;
        }
        if band.start == whole.start {
            self.set_crop(Some(axis.cropped(visible, band.end..whole.end)));
        } else if band.end == whole.end {
            self.set_crop(Some(axis.cropped(visible, whole.start..band.start)));
        } else {
            self.set_cuts(self.state.cuts.with(axis, band));
        }
    }

    /// Puts the band behind a join back, with what was drawn on it.
    pub(super) fn put_back(&mut self, axis: Axis, join: usize) {
        self.set_cuts(self.state.cuts.without(axis, join));
    }

    /// Everything goes back to the pixels of the capture, then to its place
    /// without the new bands.
    fn set_cuts(&mut self, cuts: Cuts) {
        let scale = self.scale;
        let old = std::mem::replace(&mut self.state.cuts, cuts);
        let cuts = &self.state.cuts;
        let objects = self.state.objects.iter();
        let mut objects: Vec<_> = objects
            .map(|object| old.to_original(object, scale))
            .collect();
        for aside in std::mem::take(&mut self.state.aside) {
            aside.give_back(&mut objects);
        }
        self.state.objects = objects
            .into_iter()
            .filter_map(|original| {
                let shown = cuts.to_shown(&original, scale);
                let left = shown.as_ref().map(|shown| cuts.to_original(shown, scale));
                if left.as_ref() != Some(&original) {
                    self.state.aside.push(Aside { original, left });
                }
                shown
            })
            .collect();
        let crop = self.state.crop;
        let crop = crop.map(|crop| self.state.cuts.frame_to_shown(old.frame_to_original(crop)));
        self.set_crop(crop);
        self.follow_badges();
    }
}

impl Aside {
    /// Puts the object back as it was in `objects`, unless the user has changed
    /// or deleted what was left of it. Its colour can be another one since.
    fn give_back(self, objects: &mut Vec<Object>) {
        let Some(left) = self.left else {
            // Below the ones that came after it.
            let after = objects
                .iter()
                .position(|object| object.id > self.original.id);
            objects.insert(after.unwrap_or(objects.len()), self.original);
            return;
        };
        let mut objects = objects.iter_mut();
        let Some(now) = objects.find(|object| object.id == left.id) else {
            return;
        };
        let is_untouched = match (&now.shape, &left.shape) {
            (Shape::Mask(now), Shape::Mask(left)) => now.area == left.area,
            (now, left) => now == left,
        };
        if !is_untouched {
            return;
        }
        let ink = now.ink;
        let cover = match &now.shape {
            Shape::Mask(mask) => Some(mask.cover),
            _ => None,
        };
        *now = Object {
            ink,
            ..self.original
        };
        if let (Shape::Mask(mask), Some(cover)) = (&mut now.shape, cover) {
            mask.cover = cover;
        }
    }
}

#[cfg(test)]
mod sessions;

#[cfg(test)]
mod tests {
    use super::area::Area;
    use super::*;
    use crate::engine::geometry::between;

    fn document() -> Document {
        Document::new(Arc::new(RgbaImage::new(400, 300)), 1.0)
    }

    fn step(document: &mut Document, change: impl FnOnce(&mut Document)) {
        document.begin();
        change(document);
        document.commit();
    }

    fn badge(at: (f32, f32), series: u32) -> Shape {
        Shape::Number(Badge {
            at: Point::new(at.0, at.1),
            series,
            count: Count::Digits,
            set: None,
        })
    }

    fn number(document: &mut Document) -> ObjectId {
        number_in(document, 0)
    }

    fn number_in(document: &mut Document, series: u32) -> ObjectId {
        let mut id = 0;
        step(document, |document| {
            id = document.add(badge((50.0, 50.0), series), Ink::default());
        });
        id
    }

    fn numbers(document: &Document, series: u32) -> Vec<usize> {
        let numbers = document.numbers(series).into_iter();
        numbers.map(|(_, number)| number).collect()
    }

    #[test]
    fn undo_and_redo_have_no_limit_and_give_back_each_state() {
        let mut document = document();
        let mut states = vec![document.state.clone()];
        for _ in 0..500 {
            number(&mut document);
            states.push(document.state.clone());
        }
        step(&mut document, |document| {
            document.set_crop(Some(Frame::new(5, 5, 50, 50)));
        });
        states.push(document.state.clone());

        for state in states.iter().rev().skip(1) {
            document.undo();
            assert_eq!(&document.state, state);
        }
        assert!(!document.can_undo());
        document.undo();
        for state in &states[1..] {
            document.redo();
            assert_eq!(&document.state, state);
        }
        assert!(!document.can_redo());
    }

    #[test]
    fn a_new_step_ends_the_redo_and_an_empty_one_does_not() {
        let mut document = document();
        number(&mut document);
        document.undo();

        step(&mut document, |_| {});
        assert!(document.can_redo(), "nothing was changed");

        number(&mut document);
        assert!(!document.can_redo());
    }

    #[test]
    fn badges_close_the_gap_and_undo_opens_it_again() {
        let mut document = document();
        let ids: Vec<_> = (0..4).map(|_| number(&mut document)).collect();
        assert_eq!(numbers(&document, 0), [1, 2, 3, 4]);

        step(&mut document, |document| document.remove(ids[1]));
        assert_eq!(numbers(&document, 0), [1, 2, 3]);
        assert_eq!(document.number(ids[3]), 3);
        assert_eq!(document.next_number(0), 4);

        document.undo();
        assert_eq!(numbers(&document, 0), [1, 2, 3, 4]);
        document.undo();
        assert_eq!(document.next_number(0), 4);
        document.redo();
        document.redo();
        assert_eq!(numbers(&document, 0), [1, 2, 3]);
    }

    #[test]
    fn two_series_count_apart() {
        let mut document = document();
        let first = number(&mut document);
        assert_eq!(document.new_series(), 1);
        for series in [1, 0, 1] {
            number_in(&mut document, series);
        }
        assert_eq!(numbers(&document, 0), [1, 2]);
        assert_eq!(numbers(&document, 1), [1, 2]);
        step(&mut document, |document| document.remove(first));
        assert_eq!(numbers(&document, 0), [1]);
        assert_eq!(numbers(&document, 1), [1, 2]);
        document.undo();
        assert_eq!(numbers(&document, 0), [1, 2]);
        assert_eq!(document.new_series(), 2);
    }

    #[test]
    fn a_number_set_by_hand_carries_the_ones_after_it() {
        let mut document = document();
        let ids: Vec<_> = (0..4).map(|_| number(&mut document)).collect();
        document.set_number(ids[1], 5);
        assert_eq!(numbers(&document, 0), [1, 5, 6, 7]);
        // The one that takes its place takes its number too.
        step(&mut document, |document| document.remove(ids[1]));
        assert_eq!(numbers(&document, 0), [1, 5, 6]);
        // Back to its natural number, it follows the others again.
        document.set_number(ids[2], 2);
        assert_eq!(document.badge(ids[2]).unwrap().set, None);
    }

    #[test]
    fn fixed_numbers_leave_a_gap_until_they_follow_each_other_again() {
        let mut document = document();
        let ids: Vec<_> = (0..4).map(|_| number(&mut document)).collect();
        document.set_number(ids[0], 3);
        document.set_count(0, Count::Fixed);
        step(&mut document, |document| document.remove(ids[1]));
        assert_eq!(numbers(&document, 0), [3, 5, 6]);
        document.set_number(ids[2], 9);
        assert_eq!(numbers(&document, 0), [3, 9, 6]);
        document.set_count(0, Count::Capital);
        assert_eq!(numbers(&document, 0), [3, 4, 5]);
    }

    fn tied(document: &mut Document, badge: ObjectId, to: (f32, f32)) -> ObjectId {
        let start = document.badge(badge).unwrap().at;
        let arrow = Arrow {
            tie: Some(Tie { badge, reach: 0.0 }),
            ..Arrow::straight(start, Point::new(to.0, to.1))
        };
        document.add(Shape::Arrow(arrow), Ink::default())
    }

    fn arrow(document: &Document, id: ObjectId) -> Arrow {
        match document.object(id).unwrap().shape {
            Shape::Arrow(arrow) => arrow,
            ref other => panic!("{other:?}"),
        }
    }

    #[test]
    fn an_arrow_follows_its_badge_and_outlives_it() {
        let mut document = document();
        let first = document.add(badge((50.0, 50.0), 0), Ink::default());
        let id = tied(&mut document, first, (250.0, 50.0));
        // Radius 20, half a line of 6, and the gap.
        assert!((arrow(&document, id).shown().from.x - 79.0).abs() < 0.1);

        document.change(first, |object| {
            *object = object.moved(Vector::new(0.0, 100.0))
        });
        let moved = arrow(&document, id);
        assert_eq!(
            (moved.from, moved.to),
            (Point::new(50.0, 150.0), Point::new(250.0, 50.0))
        );

        let seen = moved.shown();
        document.remove(first);
        let left = arrow(&document, id);
        assert_eq!((left.from, left.tie), (seen.from, None));
    }

    #[test]
    fn a_copy_of_a_badge_is_the_next_one_and_keeps_its_own_arrow() {
        let mut document = document();
        let first = document.add(badge((50.0, 50.0), 0), Ink::default());
        let line = tied(&mut document, first, (250.0, 50.0));
        let by = Vector::new(16.0, 16.0);
        let copies = document.duplicate(&[first, line], by);
        assert_eq!(document.number(copies[0]), 2);
        assert_eq!(arrow(&document, copies[1]).tie.unwrap().badge, copies[0]);
        assert_eq!(arrow(&document, copies[1]).from, Point::new(66.0, 66.0));

        // Without its badge, a copied arrow is free.
        let alone = document.duplicate(&[line], by);
        assert_eq!(arrow(&document, alone[0]).tie, None);
    }

    #[test]
    fn an_object_goes_over_the_next_one_that_it_touches() {
        let mut document = document();
        let mut area = |x: f32| {
            let area = between(Point::new(x, 10.0), Point::new(x + 60.0, 50.0));
            let shape = Shape::Area(Area::new(area, Kind::Full));
            document.add(shape, Ink::default())
        };
        let [a, far, b, c] = [area(10.0), area(300.0), area(30.0), area(50.0)];
        let order = |document: &Document| -> Vec<_> {
            document.objects().iter().map(|object| object.id).collect()
        };
        document.reorder(&[a], true);
        assert_eq!(order(&document), [far, b, a, c]);
        document.reorder(&[a], true);
        assert_eq!(order(&document), [far, b, c, a]);
        document.reorder(&[a], true);
        assert_eq!(order(&document), [far, b, c, a], "already above");
        // Two at once keep their order.
        document.reorder(&[a, c], false);
        assert_eq!(order(&document), [far, c, a, b]);
        // A light over them has no place among them.
        let light = between(Point::ORIGIN, Point::new(200.0, 60.0));
        let light = Shape::Area(Area::new(light, Kind::Spotlight));
        let light = document.add(light, Ink::default());
        document.reorder(&[b, light], true);
        assert_eq!(order(&document), [far, c, a, b, light]);
    }

    #[test]
    fn small_moves_of_one_object_are_one_step() {
        let mut document = document();
        let (first, second) = (number(&mut document), number(&mut document));
        let start = document.state.clone();
        let nudge = |document: &mut Document, id| {
            document.begin();
            document.change(id, |object| *object = object.moved(Vector::new(1.0, 0.0)));
            document.commit_run(Run::Move(vec![id]));
        };
        for id in [first, first, first, second, second] {
            nudge(&mut document, id);
        }

        document.undo();
        document.undo();
        assert_eq!(document.state, start);
    }

    #[test]
    fn work_is_kept_once_it_was_copied_or_saved() {
        let mut document = document();
        assert!(!document.has_unkept_work(), "nothing was drawn");
        number(&mut document);
        assert!(document.has_unkept_work());
        let finished = document.snapshot();
        document.mark_kept(&finished);
        assert!(!document.has_unkept_work());
        number(&mut document);
        document.mark_kept(&finished);
        assert!(
            document.has_unkept_work(),
            "what was drawn while the copy was made is not in it"
        );
        document.undo();
        assert!(!document.has_unkept_work());
        document.undo();
        assert!(document.has_unkept_work());
    }

    #[test]
    fn the_highest_object_is_caught_and_an_exact_hit_wins() {
        let mut document = document();
        let area = between(Point::new(10.0, 10.0), Point::new(100.0, 100.0));
        let below = document.add(Shape::Area(Area::new(area, Kind::Outline)), Ink::default());
        let badge = document.add(badge((100.0, 50.0), 0), Ink::default());
        assert_eq!(
            document.object_at(Point::new(100.0, 50.0), 6.0),
            Some(badge)
        );
        assert_eq!(document.object_at(Point::new(10.0, 50.0), 6.0), Some(below));

        // 24 pixels from the badge, whose radius is 20: only its margin.
        assert_eq!(
            document.object_at(Point::new(100.0, 74.0), 6.0),
            Some(below)
        );
        assert_eq!(document.object_at(Point::new(300.0, 250.0), 6.0), None);
    }

    #[test]
    fn a_chosen_region_is_not_work_to_keep_and_not_a_step() {
        let region = Frame::new(10, 10, 50, 40);
        let document = document().cropped_to(region);
        assert_eq!(document.visible(), region);
        assert!(!document.has_unkept_work() && !document.can_undo());
    }

    #[test]
    fn a_crop_of_the_whole_picture_is_no_crop() {
        let mut document = document();
        document.set_crop(Some(document.frame()));
        assert_eq!(document.crop(), None);
        assert_eq!(document.visible(), Frame::new(0, 0, 400, 300));
    }
}
