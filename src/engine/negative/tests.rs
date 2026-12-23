use super::*;
use crate::engine::document::Document;
use crate::engine::document::area::{Area, Kind};
use crate::engine::document::arrow::{Arrow, Tie};
use crate::engine::document::badge::{Badge, Count};
use crate::engine::document::object::{Colour, Cover, Dress, Ink, Mask, Shape, Text, Thickness};
use crate::engine::geometry::{Frame, between};
use crate::engine::render::{flatten, text};
use iced::Point;
use image::{Rgba, RgbaImage};
use std::sync::Arc;

const RED: Ink = Ink {
    colour: Colour([224, 85, 85]),
    thickness: Thickness::Fine,
};

fn picture(secret: u8) -> RgbaImage {
    RgbaImage::from_fn(300, 200, |x, y| {
        if HIDDEN.contains(x, y) {
            Rgba([secret, secret ^ x as u8, y as u8, 255])
        } else {
            Rgba([(x / 2) as u8, 120, y as u8, 255])
        }
    })
}

/// What the mask of [`with_a_mask`] hides.
const HIDDEN: Frame = Frame::new(20, 20, 60, 30);

fn with_a_mask(secret: u8) -> Document {
    text::load_fonts();
    let mut document = Document::new(Arc::new(picture(secret)), 1.0);
    let mask = Mask {
        area: HIDDEN.to_rectangle(),
        cover: Cover::Squares,
        seed: 7,
    };
    document.add(Shape::Mask(mask), Ink::default());
    document
}

fn badge(x: f32, y: f32) -> Shape {
    Shape::Number(Badge {
        at: Point::new(x, y),
        series: 0,
        count: Count::Digits,
        set: None,
    })
}

fn writing(x: f32, y: f32) -> Shape {
    Shape::Text(Text {
        at: Point::new(x, y),
        content: "Été\nlà".to_string(),
        font: text::font(true),
        dress: Dress::Pill,
        width: Some(90.0),
    })
}

/// A mask, a number with its arrow, a text and a frame, on a cropped picture.
pub fn drawn() -> Document {
    let mut document = with_a_mask(9);
    let first = document.add(badge(120.0, 60.0), RED);
    let arrow = Arrow {
        tie: Some(Tie {
            badge: first,
            reach: 0.0,
        }),
        ..Arrow::straight(Point::new(120.0, 60.0), Point::new(200.0, 150.0))
    };
    document.add(Shape::Arrow(arrow), Ink::default());
    document.add(writing(180.0, 30.0), RED);
    let area = between(Point::new(100.0, 100.0), Point::new(180.0, 170.0));
    document.add(Shape::Area(Area::new(area, Kind::Ellipse)), RED);
    document.set_crop(Some(Frame::new(10, 10, 270, 180)));
    document
}

fn largest_difference(a: &RgbaImage, b: &RgbaImage) -> u8 {
    assert_eq!(a.dimensions(), b.dimensions());
    let pixels = a.as_raw().iter().zip(b.as_raw());
    pixels.map(|(a, b)| a.abs_diff(*b)).max().unwrap()
}

#[test]
fn a_photo_opens_again_with_its_objects_and_looks_the_same() {
    let document = drawn();
    let bytes = to_bytes(&seal(&document)).unwrap();
    let again = from_bytes(&bytes, true).unwrap();

    assert_eq!(again.objects().len(), 4, "all but the mask");
    assert!(!again.has_unkept_work() && !again.can_undo());
    assert_eq!(
        again.frame(),
        Frame::new(0, 0, 270, 180),
        "the crop is final"
    );
    assert!(largest_difference(&flatten(&again), &flatten(&document)) <= SHADES);
    let texts = again
        .objects()
        .iter()
        .find_map(|object| match &object.shape {
            Shape::Text(text) => Some(text.clone()),
            _ => None,
        });
    let kept = texts.unwrap();
    assert_eq!(
        (kept.at, kept.font),
        (Point::new(170.0, 20.0), text::font(true))
    );

    // What was written once is written the same the second time.
    assert!(to_bytes(&seal(&again)).unwrap() == bytes);
}

/// The promise of the masks holds for what is stored too.
#[test]
fn two_secrets_under_the_same_mask_are_stored_as_the_same_bytes() {
    let stored = |secret| {
        let mut document = with_a_mask(secret);
        document.add(badge(150.0, 60.0), RED);
        to_bytes(&seal(&document)).unwrap()
    };
    assert!(stored(0) == stored(255));
    assert!(stored(1) == stored(98));
}

#[test]
fn what_a_mask_covers_does_not_come_back_above_it() {
    let mut document = with_a_mask(3);
    // Below: a text that somebody wrote, then masked, and the first number.
    document.add(badge(150.0, 100.0), RED);
    document.add(writing(200.0, 100.0), RED);
    let secret = Mask {
        area: between(Point::new(195.0, 95.0), Point::new(290.0, 170.0)),
        cover: Cover::Block,
        seed: 1,
    };
    document.add(Shape::Mask(secret), Ink::default());
    document.add(badge(150.0, 160.0), RED);

    let sealed = seal(&document);
    assert_eq!(sealed.objects().len(), 1);
    assert_eq!(
        sealed.number(sealed.objects()[0].id),
        2,
        "it keeps its number"
    );
    assert_eq!(sealed.next_number(0), 3);
    assert!(largest_difference(&flatten(&sealed), &flatten(&document)) <= SHADES);
    let bytes = to_bytes(&sealed).unwrap();
    let line = bytes.split(|byte| *byte == b'\n').next().unwrap();
    assert!(!String::from_utf8_lossy(line).contains("là"));
}

/// The header of a file that something else has changed.
#[test]
fn a_header_that_makes_no_sense_is_refused() {
    let bytes = to_bytes(&seal(&drawn())).unwrap();
    let end = bytes.iter().position(|byte| *byte == b'\n').unwrap();
    let (line, png) = bytes.split_at(end);
    let line = String::from_utf8(line.to_vec()).unwrap();
    let with = |from: &str, to: &str| {
        assert!(line.contains(from), "{from} in {line}");
        let changed = [line.replacen(from, to, 1).as_bytes(), png].concat();
        from_bytes(&changed, true).err()
    };
    assert_eq!(with("\"version\"", "\"version\""), None);
    assert_eq!(
        with("\"version\":1", "\"version\":9"),
        Some(FormError::Newer)
    );
    for (from, to) in [
        ("\"version\":1", "\"version\":\"1\""),
        ("\"scale\":1.0", "\"scale\":-3.0"),
        ("\"id\":2", "\"id\":3"),
        ("\"id\":2", "\"id\":18446744073709551615"),
        ("\"at\":[110.0", "\"at\":[1e30"),
        ("\"width\":90.0", "\"width\":0.0"),
        ("\"ellipse\"", "\"laser\""),
        ("\"size\":[80.0", "\"size\":[-80.0"),
    ] {
        assert_eq!(with(from, to), Some(FormError::Damaged), "{to}");
    }
    for bytes in [&b""[..], b"\n", b"{}", b"{\"version\":1}\n"] {
        assert!(matches!(from_bytes(bytes, true), Err(FormError::Damaged)));
    }
}
