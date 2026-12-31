//! A negative as bytes: one line of JSON with the objects, then the picture as
//! PNG.
//!
//! The JSON has shapes of its own and not the ones of the document, so that a
//! change in the program cannot change by accident what older files mean.

use super::seal::Sealed;
use crate::engine::document::Document;
use crate::engine::document::area::{Area, Enlarged, Kind};
use crate::engine::document::arrow::{Arrow, Heads, Tie};
use crate::engine::document::badge::{Badge, Count};
use crate::engine::document::object::{Dress, Ink, Object, ObjectId, Shape, Text};
use crate::engine::render::text::font;
use crate::engine::{open, save};
use iced::{Point, Rectangle, Size};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io;
use std::sync::Arc;

/// To raise when an older Photogenic could not read what is written.
const VERSION: u32 = 1;
/// Much more than a hand can write, and little enough to be read at once.
const LONGEST_LINE: usize = 8 * 1024 * 1024;
/// No picture is this large. Something further away is not a place.
const FARTHEST: f32 = 1_000_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormError {
    /// A newer Photogenic wrote it.
    Newer,
    Damaged,
}

/// The only part that every version has to understand.
#[derive(Deserialize)]
struct Version {
    version: u32,
}

#[derive(Serialize, Deserialize)]
struct Header {
    version: u32,
    /// Pixels of the picture in one point.
    scale: f32,
    /// Something else was drawn, and is in the picture.
    #[serde(default)]
    laid: bool,
    objects: Vec<Stored>,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    id: ObjectId,
    ink: Ink,
    shape: StoredShape,
}

type Place = [f32; 2];

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum StoredShape {
    Arrow {
        from: Place,
        bend: Place,
        to: Place,
        heads: Heads,
        /// The badge it starts from, and how far from its middle.
        tie: Option<(ObjectId, f32)>,
    },
    Area {
        corner: Place,
        size: Place,
        kind: Kind,
        /// The middle of the enlarged copy, and how many times.
        copy: Option<(Place, u32)>,
    },
    Text {
        at: Place,
        content: String,
        /// In the font for dyslexia.
        dyslexia: bool,
        dress: Dress,
        width: Option<f32>,
    },
    Number {
        at: Place,
        series: u32,
        count: Count,
        set: Option<usize>,
    },
}

pub fn to_bytes(Sealed { document, has_laid }: &Sealed) -> io::Result<Vec<u8>> {
    let header = Header {
        version: VERSION,
        scale: document.scale(),
        laid: *has_laid,
        objects: document.objects().iter().filter_map(stored).collect(),
    };
    let mut bytes = serde_json::to_vec(&header)?;
    bytes.push(b'\n');
    bytes.extend(save::png(document.picture())?);
    Ok(bytes)
}

/// `is_kept` when the photo itself is a file.
pub fn from_bytes(bytes: &[u8], is_kept: bool) -> Result<Sealed, FormError> {
    let first = &bytes[..bytes.len().min(LONGEST_LINE)];
    let end = first.iter().position(|byte| *byte == b'\n');
    let (line, png) = bytes.split_at(end.ok_or(FormError::Damaged)?);
    let damaged = |_| FormError::Damaged;
    let Version { version } = serde_json::from_slice(line).map_err(damaged)?;
    if version > VERSION {
        return Err(FormError::Newer);
    }
    let header: Header = serde_json::from_slice(line).map_err(damaged)?;
    let picture = open::decode(&png[1..]).map_err(|_| FormError::Damaged)?;
    let objects: Option<Vec<_>> = header.objects.into_iter().map(object).collect();
    let objects = objects.ok_or(FormError::Damaged)?;

    let ids: HashSet<_> = objects.iter().map(|object| object.id).collect();
    let is_sound = ids.len() == objects.len()
        && ids.iter().all(|id| *id < ObjectId::from(u32::MAX))
        && (0.1..=20.0).contains(&header.scale);
    if !is_sound {
        return Err(FormError::Damaged);
    }
    Ok(Sealed {
        document: Document::with_objects(Arc::new(picture), header.scale, objects, is_kept),
        has_laid: header.laid,
    })
}

fn stored(object: &Object) -> Option<Stored> {
    let place = |at: Point| [at.x, at.y];
    let shape = match &object.shape {
        Shape::Arrow(arrow) => StoredShape::Arrow {
            from: place(arrow.from),
            bend: place(arrow.bend),
            to: place(arrow.to),
            heads: arrow.heads,
            tie: arrow.tie.map(|tie| (tie.badge, tie.reach)),
        },
        Shape::Area(area) => StoredShape::Area {
            corner: place(area.area.position()),
            size: [area.area.width, area.area.height],
            kind: area.kind,
            copy: area.copy.map(|copy| (place(copy.centre), copy.times)),
        },
        Shape::Text(text) => StoredShape::Text {
            at: place(text.at),
            content: text.content.clone(),
            dyslexia: text.font == font(true),
            dress: text.dress,
            width: text.width,
        },
        Shape::Number(badge) => StoredShape::Number {
            at: place(badge.at),
            series: badge.series,
            count: badge.count,
            set: badge.set,
        },
        // A sealed picture has none: they are in its pixels.
        Shape::Mask(_) => return None,
    };
    Some(Stored {
        id: object.id,
        ink: object.ink,
        shape,
    })
}

/// `None` when a place is nowhere: the file was changed by something else.
fn object(stored: Stored) -> Option<Object> {
    let length = |value: f32| (value.abs() < FARTHEST).then_some(value);
    let place = |[x, y]: Place| Some(Point::new(length(x)?, length(y)?));
    let shape = match stored.shape {
        StoredShape::Arrow {
            from,
            bend,
            to,
            heads,
            tie,
        } => Shape::Arrow(Arrow {
            from: place(from)?,
            bend: place(bend)?,
            to: place(to)?,
            heads,
            tie: match tie {
                Some((badge, reach)) => Some(Tie {
                    badge,
                    reach: length(reach)?,
                }),
                None => None,
            },
        }),
        StoredShape::Area {
            corner,
            size,
            kind,
            copy,
        } => {
            let size = place(size).filter(|size| size.x >= 0.0 && size.y >= 0.0)?;
            let copy = match copy {
                Some((centre, times)) => Some(Enlarged {
                    centre: place(centre)?,
                    times: Some(times).filter(|times| Enlarged::TIMES.contains(times))?,
                }),
                None => None,
            };
            Shape::Area(Area {
                area: Rectangle::new(place(corner)?, Size::new(size.x, size.y)),
                kind,
                copy,
            })
        }
        StoredShape::Text {
            at,
            content,
            dyslexia,
            dress,
            width,
        } => Shape::Text(Text {
            at: place(at)?,
            content,
            font: font(dyslexia),
            dress,
            width: match width {
                Some(width) => Some(length(width).filter(|width| *width > 0.0)?),
                None => None,
            },
        }),
        StoredShape::Number {
            at,
            series,
            count,
            set,
        } => Shape::Number(Badge {
            at: place(at)?,
            series: Some(series).filter(|series| *series < u32::MAX)?,
            count,
            set: match set {
                Some(number) => Some(Some(number).filter(|number| *number < 1_000_000)?),
                None => None,
            },
        }),
    };
    Some(Object {
        id: stored.id,
        shape,
        ink: stored.ink,
    })
}
