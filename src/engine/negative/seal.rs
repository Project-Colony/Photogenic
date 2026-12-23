//! A document without what its masks and its crop hide.

use super::touch::{Traces, has_words_out_of};
use crate::engine::document::Document;
use crate::engine::document::area::Kind;
use crate::engine::document::object::{Object, Shape};
use crate::engine::render::flatten;
use iced::Vector;
use image::RgbaImage;
use std::sync::Arc;

/// Two pictures of the same objects can differ by this much on the smooth edge
/// of a line, when it is painted from another corner. It is a few pixels, that
/// nobody sees; an object that is missing or elsewhere differs by more.
pub const SHADES: u8 = 64;

/// A picture that keeps nothing of what is hidden in it.
pub struct Sealed {
    pub document: Document,
    /// Something that was drawn, and that can be seen, went into the pixels.
    pub has_laid: bool,
}

/// The same picture, with the masks and the crop in its pixels. The other
/// objects stay as they are, but for these:
///
/// - What the crop has left outside is not there any more.
/// - What a mask covers goes into the pixels too, or it would come back above the
///   mask. So does a text that the crop cuts: its words would tell the rest.
/// - What touches one of those goes with it, or it could end up on the wrong side
///   of it.
pub fn seal(document: &Document) -> Sealed {
    let finished = flatten(document);
    let sealed = lay(document);
    let is_the_same =
        sealed.document.objects().is_empty() || is_close(&flatten(&sealed.document), &finished);
    if is_the_same {
        return sealed;
    }
    // Better a photo that cannot be changed than one that is not the same.
    tracing::info!("the objects of this photo go into its pixels");
    Sealed {
        document: with_objects(document, finished, Vec::new()),
        has_laid: true,
    }
}

fn lay(document: &Document) -> Sealed {
    let fates = fates(document);
    let of = |fate: Fate| -> Vec<Object> {
        let objects = document.objects().iter().zip(&fates);
        objects
            .filter(|(_, other)| **other == fate)
            .map(|(object, _)| object.clone())
            .collect()
    };
    let mut ground = Document::with_objects(
        document.picture().clone(),
        document.scale(),
        of(Fate::Laid),
        true,
    );
    ground.set_edges(document.has_edges());
    count_the_same(&mut ground, document);
    let ground = ground.cropped_to(document.visible());
    let mut sealed = with_objects(document, flatten(&ground), of(Fate::Stays));
    count_the_same(&mut sealed, document);
    Sealed {
        document: sealed,
        has_laid: ground.objects().iter().any(is_drawn),
    }
}

/// The numbers count the badges that are left: these keep the ones of `whole`.
fn count_the_same(document: &mut Document, whole: &Document) {
    let objects = document.objects().iter();
    let mut badges: Vec<_> = objects
        .filter(|object| matches!(object.shape, Shape::Number(_)))
        .map(|object| object.id)
        .collect();
    badges.sort_unstable();
    for badge in badges {
        let number = whole.number(badge);
        if document.number(badge) != number {
            document.set_number(badge, number);
        }
    }
}

fn is_mask(object: &Object) -> bool {
    matches!(object.shape, Shape::Mask(_))
}

fn is_light(object: &Object) -> bool {
    matches!(&object.shape, Shape::Area(area) if area.kind == Kind::Spotlight)
}

/// Whether it shows again, or reads, what is in the picture somewhere.
fn reads(object: &Object) -> bool {
    let kinds = [Kind::CallOut, Kind::Highlight];
    matches!(&object.shape, Shape::Area(area) if kinds.contains(&area.kind))
}

/// Not a mask, which hides, nor a light, which lies under every object.
fn is_drawn(object: &Object) -> bool {
    !is_mask(object) && !is_light(object)
}

/// What becomes of an object.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fate {
    Stays,
    /// It goes into the pixels.
    Laid,
    /// The crop has left it outside.
    Gone,
}

fn fates(document: &Document) -> Vec<Fate> {
    let (objects, scale) = (document.objects(), document.scale());
    let visible = document.visible().to_rectangle();
    let is_cropped = document.visible() != document.frame();
    let masks: Vec<_> = objects
        .iter()
        .enumerate()
        .filter_map(|(place, object)| match &object.shape {
            Shape::Mask(mask) => Some((place, mask.frame(document.frame()).to_rectangle())),
            _ => None,
        })
        .collect();
    let traces: Vec<_> = objects
        .iter()
        .map(|object| is_drawn(object).then(|| Traces::of(object, scale)))
        .collect();
    let mut fates: Vec<_> = objects
        .iter()
        .zip(&traces)
        .enumerate()
        .map(|(place, (object, traces))| {
            let Some(traces) = traces else {
                return if is_mask(object) {
                    Fate::Laid
                } else {
                    Fate::Stays
                };
            };
            if !traces.are_in(visible) {
                return Fate::Gone;
            }
            let mut above = masks.iter().filter(|(mask, _)| *mask > place);
            let is_covered = above.any(|(_, mask)| traces.are_in(*mask));
            if is_covered || is_cropped && has_words_out_of(object, scale, visible) {
                Fate::Laid
            } else {
                Fate::Stays
            }
        })
        .collect();

    let laid = |fates: &[Fate]| -> Vec<&Traces> {
        let laid = traces.iter().zip(fates);
        let laid = laid.filter(|(_, fate)| **fate == Fate::Laid);
        laid.filter_map(|(traces, _)| traces.as_ref()).collect()
    };
    let mut new = laid(&fates);
    if new.is_empty() {
        return fates;
    }
    // The lights are under what goes into the pixels, so they go too. What reads
    // the picture without them would then see it in the dark.
    let has_lights = objects.iter().any(is_light);
    for (object, fate) in objects.iter().zip(&mut fates) {
        if is_light(object) || has_lights && reads(object) && *fate == Fate::Stays {
            *fate = Fate::Laid;
        }
    }
    new = laid(&fates);
    // Then all that touches them, and what touches that.
    while !new.is_empty() {
        let mut next = Vec::new();
        for (traces, fate) in traces.iter().zip(&mut fates) {
            if let Some(traces) = traces
                && *fate == Fate::Stays
                && new
                    .iter()
                    .any(|laid| traces.touch(laid) || traces.show_again(laid))
            {
                *fate = Fate::Laid;
                next.push(traces);
            }
        }
        new = next;
    }
    fates
}

/// `objects` on `picture`, which is the visible part of `document`.
fn with_objects(document: &Document, picture: RgbaImage, objects: Vec<Object>) -> Document {
    let corner = document.visible().to_rectangle().position();
    let by = Vector::new(-corner.x, -corner.y);
    let objects = objects.iter().map(|object| object.moved(by)).collect();
    let mut sealed = Document::with_objects(Arc::new(picture), document.scale(), objects, true);
    sealed.set_edges(document.has_edges());
    sealed
}

fn is_close(a: &RgbaImage, b: &RgbaImage) -> bool {
    a.dimensions() == b.dimensions()
        && a.as_raw()
            .iter()
            .zip(b.as_raw())
            .all(|(a, b)| a.abs_diff(*b) <= SHADES)
}
