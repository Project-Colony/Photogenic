//! The picture being annotated: the capture, which never changes, the objects
//! on it, the crop, and every state it went through.

pub mod arrow;
pub mod object;

use super::geometry::Frame;
use iced::Point;
use image::RgbaImage;
use object::{Ink, Object, ObjectId, Shape};
use std::sync::Arc;

pub struct Document {
    picture: Arc<RgbaImage>,
    scale: f32,
    state: State,
    /// The states before each step. Whole states and no limit: a list of
    /// objects is small, and dropping the oldest step could drop a mask.
    past: Vec<State>,
    future: Vec<State>,
    /// The state before the step in progress.
    before: Option<State>,
    /// What the last step repeats, see [`Document::commit_run`].
    run: Option<ObjectId>,
    next_id: ObjectId,
    /// The last state that was copied or saved.
    kept: State,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct State {
    /// In drawing order: the last one is above the others.
    objects: Vec<Object>,
    crop: Option<Frame>,
}

impl Document {
    /// `scale` is the one of the screen the capture comes from, 1 for a file.
    /// The lines and the letters follow it.
    pub fn new(picture: Arc<RgbaImage>, scale: f32) -> Self {
        Self {
            picture,
            scale,
            state: State::default(),
            past: Vec::new(),
            future: Vec::new(),
            before: None,
            run: None,
            next_id: 1,
            kept: State::default(),
        }
    }

    /// Starts with this part only, the region or the window that was chosen.
    /// The rest can still be brought back with the crop tool.
    pub fn cropped_to(mut self, frame: Frame) -> Self {
        self.set_crop(Some(frame));
        self.kept = self.state.clone();
        self
    }

    /// The capture as it was taken, with what the masks hide. Only for the
    /// renderer: everything else has to go through it.
    pub(super) fn picture(&self) -> &Arc<RgbaImage> {
        &self.picture
    }

    /// The whole picture, whatever the crop.
    pub fn frame(&self) -> Frame {
        Frame::new(0, 0, self.picture.width(), self.picture.height())
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn crop(&self) -> Option<Frame> {
        self.state.crop
    }

    /// The part that is copied and saved.
    pub fn visible(&self) -> Frame {
        self.state.crop.unwrap_or_else(|| self.frame())
    }

    pub fn objects(&self) -> &[Object] {
        &self.state.objects
    }

    pub fn object(&self, id: ObjectId) -> Option<&Object> {
        self.state.objects.iter().find(|object| object.id == id)
    }

    /// What a badge shows. The badges are counted in the order they were
    /// placed, so removing one closes the gap and undo opens it again.
    pub fn number(&self, id: ObjectId) -> usize {
        self.state
            .objects
            .iter()
            .filter(|object| object.id <= id && matches!(object.shape, Shape::Number(_)))
            .count()
    }

    /// What the next badge will show.
    pub fn next_number(&self) -> usize {
        self.number(ObjectId::MAX) + 1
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
        self.state != self.kept
    }

    /// The same picture as it is now, without its past: what a thread can
    /// finish while the user goes on.
    pub fn snapshot(&self) -> Self {
        Self {
            state: self.state.clone(),
            ..Self::new(self.picture.clone(), self.scale)
        }
    }

    /// To call once a copy or a save of `finished`, a [`Self::snapshot`], has
    /// worked. It can be the one of another picture, shown in the meantime.
    pub fn mark_kept(&mut self, finished: &Self) {
        if Arc::ptr_eq(&self.picture, &finished.picture) {
            self.kept = finished.state.clone();
        }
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
    /// small move of `id`. Ten presses on an arrow key are one step.
    pub(super) fn commit_run(&mut self, id: ObjectId) {
        if self.run == Some(id) {
            self.before = None;
        } else {
            self.commit();
            self.run = Some(id);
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
        id
    }

    pub(super) fn object_mut(&mut self, id: ObjectId) -> Option<&mut Object> {
        self.state.objects.iter_mut().find(|object| object.id == id)
    }

    pub(super) fn remove(&mut self, id: ObjectId) {
        self.state.objects.retain(|object| object.id != id);
    }

    /// Keeps only `crop`, or the whole picture again.
    pub(super) fn set_crop(&mut self, crop: Option<Frame>) {
        self.state.crop = crop.filter(|crop| *crop != self.frame());
    }
}

#[cfg(test)]
mod tests {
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

    fn number(document: &mut Document) -> ObjectId {
        let mut id = 0;
        step(document, |document| {
            id = document.add(Shape::Number(Point::new(50.0, 50.0)), Ink::default());
        });
        id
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
        let numbers = |document: &Document| -> Vec<_> {
            ids.iter()
                .filter(|id| document.object(**id).is_some())
                .map(|id| document.number(*id))
                .collect()
        };
        assert_eq!(numbers(&document), [1, 2, 3, 4]);

        step(&mut document, |document| document.remove(ids[1]));
        assert_eq!(numbers(&document), [1, 2, 3]);
        assert_eq!(document.next_number(), 4);

        document.undo();
        assert_eq!(numbers(&document), [1, 2, 3, 4]);
        document.undo();
        assert_eq!(document.next_number(), 4);
    }

    #[test]
    fn small_moves_of_one_object_are_one_step() {
        let mut document = document();
        let (first, second) = (number(&mut document), number(&mut document));
        let start = document.state.clone();
        let nudge = |document: &mut Document, id| {
            document.begin();
            let object = document.object_mut(id).unwrap();
            *object = object.moved(iced::Vector::new(1.0, 0.0));
            document.commit_run(id);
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
        let below = document.add(Shape::Rectangle(area), Ink::default());
        let badge = document.add(Shape::Number(Point::new(100.0, 50.0)), Ink::default());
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
