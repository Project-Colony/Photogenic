//! A document without what its masks and its crop hide.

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

/// The same picture, with the masks and the crop in its pixels. The other
/// objects stay as they are.
///
/// An object that a mask covers has to go into the pixels too, or it would come
/// back above the mask. What is below it goes with it.
pub fn seal(document: &Document) -> Document {
    let finished = flatten(document);
    let sealed = lay(document);
    let is_the_same = sealed.objects().is_empty() || is_close(&flatten(&sealed), &finished);
    if is_the_same {
        return sealed;
    }
    // Better a photo that cannot be changed than one that is not the same.
    tracing::info!("the objects of this photo go into its pixels");
    with_objects(document, finished, Vec::new())
}

fn lay(document: &Document) -> Document {
    let objects = document.objects();
    let below = laid_below(document);
    // The lights are under every object, so they go first.
    let stays = |(place, object): &(usize, &Object)| {
        *place >= below && !is_mask(object) && (below == 0 || !is_light(object))
    };
    let (kept, laid): (Vec<_>, Vec<_>) = objects.iter().enumerate().partition(stays);

    let laid = laid.into_iter().map(|(_, object)| object.clone());
    let mut ground = Document::with_objects(
        document.picture().clone(),
        document.scale(),
        laid.collect(),
        true,
    );
    ground.set_edges(document.has_edges());
    let ground = ground.cropped_to(document.visible());
    let kept = kept.into_iter().map(|(_, object)| object.clone());
    let mut sealed = with_objects(document, flatten(&ground), kept.collect());

    // The numbers count the badges that are left: these go on from the same.
    let mut badges: Vec<_> = sealed
        .objects()
        .iter()
        .filter(|object| matches!(object.shape, Shape::Number(_)))
        .map(|object| object.id)
        .collect();
    badges.sort_unstable();
    for badge in badges {
        let number = document.number(badge);
        if sealed.number(badge) != number {
            sealed.set_number(badge, number);
        }
    }
    sealed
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

/// How many objects go into the pixels, from the first one on: up to the
/// highest mask that covers something. An object above them that touches one of
/// them goes too: it could look different on pixels that have changed.
fn laid_below(document: &Document) -> usize {
    let objects = document.objects();
    let area = |object: &Object| object.bounds(document.scale()).expand(1.0);
    let is_drawn = |object: &&Object| !is_mask(object) && !is_light(object);
    let touches = |object: &Object, others: &[Object]| {
        let mut others = others.iter().filter(is_drawn);
        others.any(|other| area(other).intersects(&area(object)))
    };
    let highest = |of: &dyn Fn(usize, &Object) -> bool| {
        let place = objects
            .iter()
            .enumerate()
            .rposition(|(place, object)| of(place, object));
        place.map_or(0, |place| place + 1)
    };
    let mut below = highest(&|place, object| is_mask(object) && touches(object, &objects[..place]));
    let has_lights = objects.iter().any(is_light);
    loop {
        let next = highest(&|place, object| {
            place >= below
                && is_drawn(&object)
                && (touches(object, &objects[..below])
                    || (below > 0 && has_lights && reads(object)))
        });
        if next <= below {
            return below;
        }
        below = next;
    }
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
