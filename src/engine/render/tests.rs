use super::*;
use crate::engine::document::area::{Area, Enlarged};
use crate::engine::document::arrow::Arrow;
use crate::engine::document::badge::{Badge, Count};
use crate::engine::document::cuts::Axis;
use crate::engine::document::object::{Mask, Text, Thickness};
use crate::engine::document::variants::{Trim, Variant};
use crate::engine::editor::Tool;
use crate::engine::geometry::between;
use crate::engine::{negative, save};
use iced::Point;
use image::Rgba;

const WHITE: Ink = Ink {
    colour: Colour::WHITE,
    thickness: Thickness::Medium,
};
const RED: Ink = Ink {
    colour: Colour([224, 85, 85]),
    thickness: Thickness::Thick,
};

/// No two neighbours have the same colour, so any shift or blur shows.
fn picture(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        Rgba([(x * 7) as u8, (y * 5) as u8, (x ^ y) as u8, 255])
    })
}

fn document(picture: RgbaImage) -> Document {
    text::load_fonts();
    Document::new(Arc::new(picture), 1.0)
}

fn mask(area: (f32, f32, f32, f32), seed: u64) -> Shape {
    Shape::Mask(Mask {
        area: between(Point::new(area.0, area.1), Point::new(area.2, area.3)),
        cover: Cover::Squares,
        seed,
    })
}

fn text(at: (f32, f32), content: &str) -> Shape {
    dressed(at, content, Dress::Plain)
}

fn dressed(at: (f32, f32), content: &str, dress: Dress) -> Shape {
    Shape::Text(Text {
        at: Point::new(at.0, at.1),
        content: content.to_string(),
        font: text::annotation_font(),
        dress,
        width: None,
    })
}

fn number(x: f32, y: f32) -> Shape {
    Shape::Number(Badge {
        at: Point::new(x, y),
        series: 0,
        count: Count::Digits,
        set: None,
    })
}

fn area(from: (f32, f32), to: (f32, f32), kind: Kind) -> Shape {
    let area = between(Point::new(from.0, from.1), Point::new(to.0, to.1));
    Shape::Area(Area::new(area, kind))
}

/// A call-out with its copy in the middle of `copy`.
fn call_out(from: (f32, f32), to: (f32, f32), copy: (f32, f32), times: u32) -> Shape {
    let Shape::Area(mut area) = area(from, to, Kind::CallOut) else {
        unreachable!("it was made one line above");
    };
    area.copy = Some(Enlarged {
        centre: Point::new(copy.0, copy.1),
        times,
    });
    Shape::Area(area)
}

/// One object of each kind, some of them over a mask, over a tile border and
/// over the edge of the picture.
fn everything(document: &mut Document) {
    document.add(mask((40.0, 40.0, 180.0, 90.0), 1), WHITE);
    document.add(mask((170.4, 60.7, 300.2, 130.0), 2), WHITE);
    document.add(mask((0.0, 380.0, 90.0, 400.0), 3), WHITE);
    let block = Mask {
        cover: Cover::Block,
        ..Mask::new(
            between(Point::new(200.0, 330.0), Point::new(260.0, 350.0)),
            Cover::Block,
        )
    };
    document.add(Shape::Mask(block), RED);
    let arrow = Arrow::curve(
        Point::new(100.0, 60.0),
        Point::new(300.0, 80.0),
        Point::new(330.0, 300.0),
    );
    document.add(Shape::Arrow(arrow), WHITE);
    document.add(area((-10.0, 200.0), (280.0, 390.0), Kind::Outline), RED);
    document.add(text((60.0, 50.0), "Été 🌻\nsur le masque"), RED);
    document.add(number(256.0, 256.0), RED);
    // What reads the picture: a marker over a mask and along another, a copy of
    // the border between two masks, a light that ends in a mask, and an edge
    // that depends on what is under it.
    document.add(area((20.0, 70.0), (320.0, 96.0), Kind::Highlight), RED);
    document.add(area((180.0, 335.0), (330.0, 360.0), Kind::Highlight), WHITE);
    document.add(
        call_out((150.0, 50.0), (200.0, 80.0), (300.0, 180.0), 3),
        WHITE,
    );
    document.add(area((150.0, 30.0), (390.0, 345.0), Kind::Spotlight), WHITE);
    document.add(area((60.0, 60.0), (230.0, 340.0), Kind::Ellipse), WHITE);
    document.add(dressed((30.0, 150.0), "clair", Dress::Outline), RED);
    document.add(dressed((30.0, 370.0), "bas", Dress::Pill), WHITE);
}

/// What the masks of [`everything`] and the crop of the test hide.
fn is_hidden(x: u32, y: u32, crop: Option<Frame>) -> bool {
    [
        Frame::new(40, 40, 140, 50),
        Frame::new(170, 60, 131, 70),
        Frame::new(0, 380, 90, 20),
        Frame::new(200, 330, 60, 20),
    ]
    .iter()
    .any(|frame| frame.contains(x, y))
        || crop.is_some_and(|crop| !crop.contains(x, y))
}

/// The promise of the program: what is masked or cropped is nowhere. Two
/// captures that differ only there give the same bytes, in the file, in the
/// small photos, on the screen and in what is kept to change the photo later.
#[test]
fn a_hidden_pixel_changes_nothing_anywhere() {
    for crop in [None, Some(Frame::new(30, 35, 250, 270))] {
        let secrets = [0_u8, 255, 97].map(|secret| {
            let mut picture = picture(400, 400);
            for (x, y, pixel) in picture.enumerate_pixels_mut() {
                if is_hidden(x, y, crop) {
                    *pixel = Rgba([secret, secret.wrapping_mul(3), !secret, 255 - secret / 2]);
                }
            }
            let mut document = document(picture);
            everything(&mut document);
            document.set_crop(crop);

            let finished = flatten(&document);
            let small = image::imageops::thumbnail(&finished, 60, 60);
            // Without a crop, the window shows nothing else than the file.
            let shown = [1.0, 0.3].map(|zoom| {
                let mut canvas = Canvas::default();
                canvas.update(&document, document.visible(), zoom);
                crop.is_none().then(|| pixels_of(&canvas))
            });
            let kept = negative::to_bytes(&negative::seal(&document)).unwrap();
            (save::png(&finished).unwrap(), small, shown, kept)
        });
        assert!(secrets[0] == secrets[1] && secrets[1] == secrets[2]);
    }
}

fn pixels_of(canvas: &Canvas) -> Vec<Vec<u8>> {
    canvas
        .tiles()
        .map(|tile| match &tile.handle {
            Handle::Rgba { pixels, .. } => pixels.to_vec(),
            other => panic!("{other:?}"),
        })
        .collect()
}

/// Puts the tiles of a canvas back together.
fn assembled(canvas: &Canvas, size: (u32, u32)) -> RgbaImage {
    let mut whole = RgbaImage::new(size.0, size.1);
    for tile in canvas.tiles() {
        let Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } = &tile.handle
        else {
            panic!("a tile is made of pixels");
        };
        let tile_picture = RgbaImage::from_raw(*width, *height, pixels.to_vec()).unwrap();
        image::imageops::replace(
            &mut whole,
            &tile_picture,
            tile.frame.x.into(),
            tile.frame.y.into(),
        );
    }
    whole
}

#[test]
fn the_file_and_the_window_have_the_same_pixels() {
    let mut document = document(picture(700, 520));
    everything(&mut document);
    let mut canvas = Canvas::default();
    canvas.update(&document, document.frame(), 1.0);
    assert!(assembled(&canvas, (700, 520)) == flatten(&document));
}

#[test]
fn a_picture_without_objects_is_not_touched() {
    let transparent = RgbaImage::from_fn(300, 300, |x, y| {
        Rgba([x as u8, y as u8, 200, (x + y) as u8])
    });
    let mut document = document(transparent.clone());
    assert!(flatten(&document) == transparent);

    let frame = Frame::new(17, 33, 101, 60);
    document.set_crop(Some(frame));
    let cropped = image::imageops::crop_imm(&transparent, 17, 33, 101, 60).to_image();
    assert!(flatten(&document) == cropped);
}

/// The tiles kept from one frame to the next must be the ones that a new
/// canvas would paint.
#[test]
fn a_change_paints_again_every_tile_it_touches_and_no_other() {
    let mut document = document(picture(1000, 600));
    let mut canvas = Canvas::default();
    canvas.update(&document, document.frame(), 1.0);
    let id_of =
        |canvas: &Canvas| -> Vec<_> { canvas.tiles().map(|tile| tile.handle.id()).collect() };
    let changed = |canvas: &mut Canvas, document: &Document| {
        let before = id_of(canvas);
        canvas.update(document, document.frame(), 1.0);
        let mut new = Canvas::default();
        new.update(document, document.frame(), 1.0);
        assert!(pixels_of(canvas) == pixels_of(&new), "an old tile was kept");
        let after = id_of(canvas);
        after.iter().filter(|id| !before.contains(id)).count()
    };

    assert_eq!(changed(&mut canvas, &document), 0);
    let badge = document.add(number(100.0, 100.0), WHITE);
    assert_eq!(changed(&mut canvas, &document), 1);
    let second = document.add(number(900.0, 100.0), WHITE);
    assert_eq!(changed(&mut canvas, &document), 1);
    document.remove(badge);
    assert_eq!(
        changed(&mut canvas, &document),
        2,
        "the other badge is now 1"
    );

    // Two masks side by side: hiding more changes the tints of the first.
    document.add(mask((300.0, 300.0, 340.0, 340.0), 4), WHITE);
    assert_eq!(changed(&mut canvas, &document), 1);
    document.add(mask((340.0, 300.0, 700.0, 340.0), 5), WHITE);
    assert_eq!(changed(&mut canvas, &document), 2);

    let by = iced::Vector::new(-400.0, 330.0);
    document.change(second, |object| *object = object.moved(by));
    assert!(
        changed(&mut canvas, &document) >= 2,
        "where it was and where it is"
    );
    document.set_crop(Some(Frame::new(0, 0, 320, 600)));
    changed(&mut canvas, &document);
    document.set_crop(None);
    changed(&mut canvas, &document);

    // A copy far from its detail follows the mask that comes over the detail.
    document.add(
        call_out((20.0, 400.0), (60.0, 430.0), (880.0, 400.0), 2),
        WHITE,
    );
    assert_eq!(
        changed(&mut canvas, &document),
        4,
        "the frames and the link"
    );
    document.add(mask((30.0, 410.0, 40.0, 420.0), 6), WHITE);
    assert_eq!(changed(&mut canvas, &document), 4);

    // The first light darkens everything, the next one only changes its place.
    document.add(area((20.0, 20.0), (200.0, 200.0), Kind::Spotlight), WHITE);
    assert_eq!(changed(&mut canvas, &document), 12);
    document.add(area((800.0, 20.0), (900.0, 200.0), Kind::Spotlight), WHITE);
    assert_eq!(changed(&mut canvas, &document), 1);

    document.set_edges(false);
    changed(&mut canvas, &document);
}

#[test]
fn only_what_is_shown_is_painted() {
    let document = document(picture(2000, 3000));
    let mut canvas = Canvas::default();
    canvas.update(&document, Frame::new(300, 300, 100, 100), 1.0);
    assert_eq!(canvas.tiles().count(), 1);
    canvas.update(&document, Frame::new(500, 500, 100, 100), 1.0);
    assert_eq!(canvas.tiles().count(), 4);
    // Far away: larger tiles, and few of them.
    canvas.update(&document, document.frame(), 0.2);
    assert_eq!(canvas.reduction, 4);
    assert_eq!(canvas.tiles().count(), 6);
    canvas.update(&document, Frame::default(), 1.0);
    assert_eq!(canvas.tiles().count(), 0);
}

#[test]
fn a_reduced_tile_is_the_average_of_the_pixels() {
    let frame = Frame::new(0, 0, 3, 2);
    let pixels = [
        [10, 0, 0, 255],
        [30, 0, 0, 255],
        [7, 8, 9, 255],
        [20, 0, 0, 255],
        [255, 255, 255, 0],
        [7, 8, 9, 255],
    ]
    .concat();
    let (width, height, reduced) = reduce(pixels, frame, 2);
    assert_eq!((width, height), (2, 1));
    assert_eq!(reduced, [[20, 0, 0, 191], [7, 8, 9, 255]].concat());
}

/// iced would put the text above the rectangle and the arrow below the mask.
#[test]
fn the_last_object_drawn_is_above_the_others() {
    let area = between(Point::new(20.0, 20.0), Point::new(180.0, 80.0));
    let line = Shape::Arrow(Arrow::straight(
        Point::new(10.0, 50.0),
        Point::new(190.0, 50.0),
    ));
    let on_the_line = |shapes: [(Shape, Ink); 2]| {
        let mut document = document(RgbaImage::from_pixel(200, 100, Rgba([0, 0, 0, 255])));
        for (shape, ink) in shapes {
            document.add(shape, ink);
        }
        flatten(&document).get_pixel(100, 50).0
    };
    let hidden = Shape::Mask(Mask {
        area,
        cover: Cover::Squares,
        seed: 1,
    });

    let above = on_the_line([(hidden.clone(), WHITE), (line.clone(), WHITE)]);
    assert_eq!(above, [255; 4]);
    let below = on_the_line([(line.clone(), WHITE), (hidden, WHITE)]);
    assert!(below[0] < 20, "the mask covers the arrow: {below:?}");

    let block = || text((60.0, 20.0), "█████");
    let red = [224, 85, 85, 255];
    let thick = Ink {
        thickness: Thickness::Thick,
        ..WHITE
    };
    assert_eq!(on_the_line([(block(), thick), (line.clone(), RED)]), red);
    assert_eq!(on_the_line([(line, RED), (block(), thick)]), [255; 4]);
}

/// White on a white page: without its edge, nobody would see what was drawn.
#[test]
fn a_shape_has_a_dark_edge_only_where_its_colour_would_be_lost() {
    let shapes = || {
        let ends = (Point::new(300.0, 60.0), Point::new(480.0, 240.0));
        [
            area((40.0, 40.0), (260.0, 260.0), Kind::Outline),
            Shape::Arrow(Arrow::straight(ends.0, ends.1)),
            number(400.0, 300.0),
            text((60.0, 300.0), "Texte"),
        ]
    };
    for shape in shapes() {
        let on = |ground: u8| {
            let ground = Rgba([ground, ground, ground, 255]);
            let mut document = document(RgbaImage::from_pixel(520, 400, ground));
            document.add(shape.clone(), WHITE);
            flatten(&document)
        };
        let darkest = on(255).pixels().map(|pixel| pixel[0]).min().unwrap();
        // A digit is dark anyway, and has its own contrast.
        assert!(darkest < 150, "{shape:?} is lost on white: {darkest}");
        assert!(
            on(60).pixels().all(|pixel| pixel[0] >= 60) || matches!(shape, Shape::Number(_)),
            "{shape:?} needs no edge on a dark ground"
        );
    }
}

/// Where two shapes cross, the lower one counts as the ground.
#[test]
fn a_white_shape_shows_on_a_white_one() {
    let mut document = document(RgbaImage::from_pixel(200, 200, Rgba([0, 0, 0, 255])));
    document.add(
        number(100.0, 100.0),
        Ink {
            thickness: Thickness::Thick,
            ..WHITE
        },
    );
    document.add(area((90.0, 118.0), (190.0, 180.0), Kind::Outline), WHITE);
    let finished = flatten(&document);
    let edge = (121..124)
        .map(|y| finished.get_pixel(108, y)[0])
        .min()
        .unwrap();
    assert!(edge < 200, "the line is lost on the badge: {edge}");
}

/// Letters with several accents go above their line, and under it.
#[test]
fn a_tall_letter_is_whole_on_the_border_of_two_tiles() {
    let drawn_at = |y: f32| {
        let mut document = document(RgbaImage::from_pixel(300, 400, Rgba([60, 60, 60, 255])));
        document.add(
            text((40.0, y), "A\u{301}\u{302}\u{303}\u{308} g\u{323}\u{331}"),
            WHITE,
        );
        let finished = flatten(&document);
        image::imageops::crop_imm(&finished, 0, y as u32 - 60, 300, 140).to_image()
    };
    assert!(drawn_at(257.0) == drawn_at(120.0));
}

#[test]
fn an_emoji_keeps_its_colours_where_the_system_has_one() {
    let mut document = document(RgbaImage::from_pixel(100, 60, Rgba([0, 0, 0, 255])));
    document.add(text((10.0, 10.0), "🌻"), WHITE);
    let picture = flatten(&document);
    let drawn = picture.pixels().filter(|pixel| pixel[0] > 60).count();
    let coloured = picture
        .pixels()
        .filter(|pixel| pixel[0].abs_diff(pixel[2]) > 60)
        .count();
    let scene = Scene::new(&document, &source_of(&document), &Scene::default());
    let Marks::Drawing(drawing) = &*scene.items[0].marks else {
        panic!("a text is made of letters");
    };
    if drawing
        .glyphs
        .iter()
        .any(|glyph| matches!(glyph.ink, text::GlyphInk::Coloured(_)))
    {
        assert!(coloured > 50, "{coloured} coloured pixels out of {drawn}");
    }
}

/// Half of a white page and half of a dark one, with lines of letters.
fn two_pages() -> RgbaImage {
    RgbaImage::from_fn(220, 120, |x, y| {
        let is_letter = y % 20 >= 12 && x % 7 < 4 && x % 49 > 6;
        let light = if (x < 110) == is_letter { 30 } else { 245 };
        Rgba([light, light, light, 255])
    })
}

/// How each variant looks, compared with a picture that somebody has looked at.
/// To make them again after a change that is wanted:
/// `PHOTOGENIC_REFERENCES=src/engine/render/references cargo test references`
#[test]
fn every_variant_looks_like_its_reference() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src/engine/render/references");
    let new = std::env::var_os("PHOTOGENIC_REFERENCES").map(std::path::PathBuf::from);
    for tool in Tool::ALL {
        for (rank, variant) in tool.variants().iter().enumerate() {
            let mut document = document(two_pages());
            let shape = match *variant {
                Variant::Crop(trim) => {
                    match trim {
                        Trim::Frame => document.set_crop(Some(Frame::new(30, 20, 150, 70))),
                        Trim::Band => document.cut_out(Axis::Rows, 34..77),
                    }
                    area((60.0, 30.0), (110.0, 60.0), Kind::Outline)
                }
                Variant::Arrow(heads) => Shape::Arrow(Arrow {
                    heads,
                    ..Arrow::curve(
                        Point::new(30.0, 90.0),
                        Point::new(90.0, 10.0),
                        Point::new(185.0, 80.0),
                    )
                }),
                Variant::Area(Kind::CallOut) => {
                    call_out((20.0, 48.0), (60.0, 72.0), (150.0, 60.0), 3)
                }
                Variant::Area(kind) => area((50.0, 28.0), (170.0, 92.0), kind),
                Variant::Text(dress) => dressed((36.0, 32.0), "Gâché", dress),
                Variant::Number(count) => Shape::Number(Badge {
                    at: Point::new(110.0, 60.0),
                    series: 0,
                    count,
                    set: Some(28),
                }),
                Variant::Mask(cover) => Shape::Mask(Mask {
                    area: between(Point::new(50.0, 40.0), Point::new(170.0, 84.0)),
                    cover,
                    seed: 11,
                }),
            };
            document.add(shape, RED);
            let seen = flatten(&document);
            let name = format!("{tool:?}-{rank}.png").to_lowercase();
            if let Some(folder) = &new {
                seen.save(folder.join(name)).unwrap();
                continue;
            }
            let wanted = std::fs::read(std::path::Path::new(folder).join(&name)).unwrap();
            let wanted = image::load_from_memory(&wanted).unwrap().into_rgba8();
            // Another processor can round the edge of a line in another way.
            let is_far = |(a, b): (&Rgba<u8>, &Rgba<u8>)| {
                a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 24)
            };
            let far = seen
                .pixels()
                .zip(wanted.pixels())
                .filter(|both| is_far(*both));
            let far = far.count();
            assert!(far <= 40, "{variant:?}: {far} pixels are not as in {name}");
        }
    }
}

#[test]
fn a_dark_shape_on_its_own_colour_gets_a_light_edge_and_the_preference_is_kept() {
    let red = Rgba([224, 85, 85, 255]);
    let brightest = |has_edges| {
        let mut document = document(RgbaImage::from_pixel(200, 100, red));
        document.set_edges(has_edges);
        document.add(area((40.0, 30.0), (160.0, 70.0), Kind::Outline), RED);
        let light = |pixel: &Rgba<u8>| pixel[1];
        flatten(&document).pixels().map(light).max().unwrap()
    };
    assert!(brightest(true) > 170, "red on red is lost");
    assert!(brightest(false) < 90);
}

/// Half of an edge would look like a fault: it goes all around the shape, or it
/// is not there.
#[test]
fn a_light_edge_goes_all_around_or_not_at_all() {
    let on = |red_until: u32| {
        let ground = RgbaImage::from_fn(300, 100, |x, _| {
            Rgba(if x < red_until {
                [224, 85, 85, 255]
            } else {
                [20, 20, 30, 255]
            })
        });
        let mut document = document(ground);
        document.add(area((40.0, 30.0), (260.0, 70.0), Kind::Full), RED);
        let finished = flatten(&document);
        // The most blue along its left side, then along its right side.
        let along = |columns: std::ops::Range<u32>| {
            let seen = columns.map(|x| finished.get_pixel(x, 50)[2]);
            seen.max().unwrap()
        };
        [along(28..42), along(258..272)]
    };
    let [left, right] = on(150);
    assert!(left > 150 && right > 150, "{left} {right}");
    assert_eq!(on(0), [85, 85], "nothing to separate it from");
    assert_eq!(on(48), [85, 85], "a small part is not worth one");
}

/// The order of the objects holds for what changes the picture too.
#[test]
fn a_marker_colours_what_is_below_it_and_nothing_above() {
    let block = || area((20.0, 20.0), (180.0, 80.0), Kind::Full);
    let marker = || area((60.0, 30.0), (140.0, 70.0), Kind::Highlight);
    let at_the_middle = |shapes: [Shape; 2]| {
        let mut document = document(RgbaImage::from_pixel(200, 100, Rgba([255; 4])));
        for shape in shapes {
            document.add(shape, WHITE);
        }
        flatten(&document).get_pixel(100, 50).0
    };
    let [red, _, blue, _] = at_the_middle([block(), marker()]);
    assert!(red > 240 && blue < 160, "marked: {red} {blue}");
    assert_eq!(at_the_middle([marker(), block()]), [255; 4]);
}

#[test]
fn the_lights_add_up_and_leave_the_annotations_bright() {
    let grey = Rgba([200, 200, 200, 255]);
    let mut document = document(RgbaImage::from_pixel(300, 100, grey));
    document.add(area((10.0, 10.0), (160.0, 90.0), Kind::Full), WHITE);
    document.add(mask((250.0, 40.0, 290.0, 80.0), 3), WHITE);
    let mut seen = vec![];
    for (from, to) in [
        ((100.0, 20.0), (180.0, 80.0)),
        ((150.0, 10.0), (220.0, 90.0)),
    ] {
        document.add(area(from, to, Kind::Spotlight), WHITE);
        seen.push(flatten(&document));
    }
    let light = |picture: &RgbaImage, x| picture.get_pixel(x, 50)[0];
    assert_eq!(light(&seen[0], 50), 255, "drawn, so not darker");
    assert_eq!(light(&seen[0], 175), 200);
    assert!(light(&seen[0], 210) < 90);
    assert_eq!(light(&seen[1], 210), 200);
    assert_eq!(
        light(&seen[1], 240),
        light(&seen[0], 240),
        "not twice as dark"
    );
    assert!(
        light(&seen[1], 270) < 100,
        "a mask is a part of the picture"
    );
}

/// `PHOTOGENIC_PICTURES=folder`: a picture to look at, close to the mock-up,
/// and the time it takes to follow a hand.
#[test]
#[ignore = "writes pictures"]
fn pictures() {
    let folder = std::path::PathBuf::from(std::env::var_os("PHOTOGENIC_PICTURES").unwrap());
    let sky = RgbaImage::from_fn(1920, 1080, |x, y| {
        let part = y as f32 / 1080.0;
        let mix = |from: f32, to: f32| (from + (to - from) * part) as u8;
        let letters = (150..160).contains(&(y % 40)) || (300..500).contains(&x) && y % 9 < 4;
        if letters {
            Rgba([20, 20, 30, 255])
        } else {
            Rgba([mix(32.0, 243.0), mix(48.0, 199.0), mix(79.0, 138.0), 255])
        }
    });
    let mut document = document(sky);
    document.add(mask((281.0, 215.0, 598.0, 294.0), 5), WHITE);
    let green = Ink {
        colour: Colour([0x21, 0xa0, 0x4d]),
        thickness: Thickness::Thick,
    };
    document.add(number(877.0, 265.0), green);
    let curve = Arrow::curve(
        Point::new(927.0, 278.0),
        Point::new(1076.0, 298.0),
        Point::new(1185.0, 404.0),
    );
    document.add(Shape::Arrow(curve), RED);
    for (index, thickness) in Thickness::ALL.into_iter().enumerate() {
        let y = 500.0 + index as f32 * 120.0;
        let ink = Ink { thickness, ..WHITE };
        document.add(text((100.0, y), "Été à Liège, œuvre 🌻\nligne 2"), ink);
        let frame = area((700.0, y), (900.0, y + 80.0), Kind::Outline);
        document.add(frame, Ink { thickness, ..RED });
        document.add(number(960.0, y + 40.0), ink);
        let line = Arrow::straight(Point::new(1020.0, y + 70.0), Point::new(1300.0, y));
        document.add(Shape::Arrow(line), ink);
    }

    let start = std::time::Instant::now();
    let finished = flatten(&document);
    println!("flatten: {:?}", start.elapsed());
    let start = std::time::Instant::now();
    let png = save::png(&finished).unwrap();
    println!("png: {:?}, {} bytes", start.elapsed(), png.len());
    save::write_new(&folder.join("everything.png"), &png).unwrap();
    let start = std::time::Instant::now();
    let kept = negative::to_bytes(&negative::seal(&document)).unwrap();
    println!("negative: {:?}, {} bytes", start.elapsed(), kept.len());

    let mut canvas = Canvas::default();
    let start = std::time::Instant::now();
    canvas.update(&document, document.frame(), 1.0);
    println!("first tiles: {:?}", start.elapsed());
    let arrow = document.add(Shape::Arrow(curve), WHITE);
    let start = std::time::Instant::now();
    for step in 0..100 {
        let to = Point::new(300.0 + step as f32 * 10.0, 900.0 - step as f32 * 5.0);
        let shape = Shape::Arrow(curve.with_ends(Point::new(100.0, 100.0), to));
        document.change(arrow, |object| object.shape = shape);
        canvas.update(&document, document.frame(), 1.0);
    }
    println!("one move of a long arrow: {:?}", start.elapsed() / 100);
    document.remove(arrow);

    for kind in [Kind::Highlight, Kind::CallOut, Kind::Spotlight] {
        let zone = document.add(
            call_out((100.0, 100.0), (400.0, 200.0), (900.0, 500.0), 3),
            RED,
        );
        let start = std::time::Instant::now();
        for step in 0..50 {
            document.change(zone, |object| {
                *object = object.moved(iced::Vector::new(7.0, 3.0 + step as f32 / 50.0));
                if let Shape::Area(area) = &mut object.shape {
                    area.kind = kind;
                }
            });
            canvas.update(&document, document.frame(), 1.0);
        }
        println!("one move of a {kind:?}: {:?}", start.elapsed() / 50);
        document.remove(zone);
    }
    // The most there is to do: a whole large screen.
    let large = RgbaImage::from_fn(3840, 2160, |x, y| {
        Rgba([(x / 16) as u8, (y / 9) as u8, (x / 8 * y / 8) as u8, 255])
    });
    let mut document = self::document(large);
    let copy = call_out((100.0, 100.0), (1300.0, 800.0), (1900.0, 1060.0), 3);
    let frame = area((100.0, 100.0), (3700.0, 2000.0), Kind::Full);
    for (name, shape) in [("call-out", copy), ("rectangle", frame)] {
        let zone = document.add(shape, RED);
        canvas.update(&document, document.frame(), 1.0);
        let start = std::time::Instant::now();
        for _ in 0..20 {
            document.change(zone, |object| {
                *object = object.moved(iced::Vector::new(1.0, 1.0))
            });
            canvas.update(&document, document.frame(), 1.0);
        }
        println!(
            "a {name} on a whole large screen: {:?}",
            start.elapsed() / 20
        );
        document.remove(zone);
    }
}

/// What the longest picture costs, to read in a release build.
#[test]
#[ignore = "prints times and memory"]
fn the_longest_picture() {
    let peak = || {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let line = status.lines().find(|line| line.starts_with("VmHWM"));
        line.map_or(String::new(), |line| line[6..].trim().to_string())
    };
    let timed = |name: &str, work: &mut dyn FnMut()| {
        let start = std::time::Instant::now();
        work();
        println!("{name}: {:?}, {} at most", start.elapsed(), peak());
    };
    let mut document = document(picture(2560, 40_000));
    document.add(area((300.0, 900.0), (900.0, 1300.0), Kind::Outline), RED);
    let whole = document.frame();
    let window = Frame::new(0, 0, 2560, 1440);
    let (mut canvas, mut small) = (Canvas::default(), Canvas::default());
    timed("the window", &mut || canvas.update(&document, window, 1.0));
    timed("the small view", &mut || {
        small.update(&document, whole, 0.02)
    });
    document.add(number(500.0, 1000.0), RED);
    timed("the window again", &mut || {
        canvas.update(&document, window, 1.0)
    });
    timed("the small view again", &mut || {
        small.update(&document, whole, 0.02)
    });
    timed("a band that closes", &mut || {
        document.begin();
        for row in 600..620 {
            document.restart();
            document.cut_out(Axis::Rows, 500..row);
            canvas.update(&document, window, 1.0);
        }
    });
    let mut finished = RgbaImage::new(1, 1);
    timed("flatten", &mut || finished = flatten(&document));
    timed("the file", &mut || drop(save::png(&finished).unwrap()));
    finished = RgbaImage::new(1, 1);
    timed("the work in progress", &mut || {
        drop(negative::to_bytes(&negative::seal(&document)).unwrap());
    });
    drop(finished);
}
