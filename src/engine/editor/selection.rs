//! What is selected, and what is done to all of it at once.

use super::{Editor, Pointer, REACH, Tool};
use crate::engine::document::Run;
use crate::engine::document::object::{Object, ObjectId, Shape};
use iced::{Rectangle, Vector};

/// From an object to its copy, in points.
const BESIDE: f32 = 16.0;

impl Editor {
    /// The selected object, when there is only one.
    pub fn selected(&self) -> Option<&Object> {
        match self.selection[..] {
            [id] => self.document.object(id),
            _ => None,
        }
    }

    pub fn selection(&self) -> impl Iterator<Item = &Object> {
        self.selection
            .iter()
            .filter_map(|id| self.document.object(*id))
    }

    /// Selects what the user asked for.
    pub(super) fn choose(&mut self, ids: Vec<ObjectId>) {
        self.selection = ids;
        self.is_chosen = true;
    }

    pub(super) fn is_selected_arrow(&self, id: Option<ObjectId>) -> bool {
        self.selected()
            .is_some_and(|object| Some(object.id) == id && matches!(object.shape, Shape::Arrow(_)))
    }

    pub(super) fn drop_lost_selection(&mut self) {
        self.selection
            .retain(|id| self.document.object(*id).is_some());
    }

    /// Chooses what is under the pointer, whatever the tool. What was chosen
    /// stays when nothing is there, or when this is a part of it.
    pub fn select_at(&mut self, pointer: Pointer) {
        if self.typing.is_some() || self.tool == Tool::Crop {
            return;
        }
        let below = self.document.object_at(pointer.at, REACH * pointer.pixel);
        match below {
            Some(below) if !self.selection.contains(&below) => self.choose(vec![below]),
            Some(_) => self.is_chosen = true,
            None => {}
        }
    }

    /// Everything, with the tool that moves it.
    pub fn select_all(&mut self) {
        self.set_tool(Tool::Move);
        let all = self.document.objects().iter();
        self.choose(all.map(|object| object.id).collect());
    }

    /// Everything that is whole in `area`, and what was selected before.
    pub(super) fn select_in(&mut self, area: Rectangle, kept: &[ObjectId]) {
        let scale = self.document.scale();
        let inside = self
            .document
            .objects()
            .iter()
            .filter(|object| object.bounds(scale).is_within(&area))
            .map(|object| object.id)
            .filter(|id| !kept.contains(id));
        self.choose(kept.iter().copied().chain(inside).collect());
    }

    pub fn delete_selected(&mut self) {
        self.stop();
        self.document.begin();
        for id in std::mem::take(&mut self.selection) {
            self.document.remove(id);
        }
        self.document.commit();
    }

    /// Moves what is selected by whole pixels, with the arrow keys.
    pub fn nudge(&mut self, by: Vector) {
        self.stop();
        if self.selection.is_empty() {
            return;
        }
        self.document.begin();
        for id in &self.selection {
            self.document
                .change(*id, |object| *object = object.moved(by));
        }
        self.document.commit_run(Run::Move(self.selection.clone()));
    }

    /// A copy of what is selected, a little lower, which is selected instead.
    pub fn duplicate(&mut self) {
        self.stop();
        if self.selection.is_empty() {
            return;
        }
        let by = BESIDE * self.document.scale();
        self.document.begin();
        let copies = self
            .document
            .duplicate(&self.selection, Vector::new(by, by));
        self.choose(copies);
        self.document.commit();
    }

    /// Draws what is selected above the next object, or below the one before.
    pub fn reorder(&mut self, forward: bool) {
        self.stop();
        self.document.begin();
        self.document.reorder(&self.selection, forward);
        self.document.commit();
    }
}
