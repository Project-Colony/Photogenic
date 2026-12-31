//! Hours of use at random, to find what nobody thought of: what every session
//! has to keep is checked at its end.

use super::*;
use crate::engine::document::object::{Colour, Thickness};
use crate::engine::document::variants::{Trim, Variant, Variants};
use crate::engine::editor::{Editor, Pointer, Tool};
use crate::engine::negative::{SHADES, from_bytes, seal, to_bytes};
use crate::engine::render::{Canvas, flatten, text};
use image::Rgba;

/// Numbers that are the same at each run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }

    fn one_in(&mut self, count: u64) -> bool {
        self.below(count) == 0
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len() as u64) as usize]
    }

    fn pointer(&mut self) -> Pointer {
        Pointer {
            at: Point::new(self.below(460) as f32 - 29.7, self.below(320) as f32 - 29.3),
            pixel: self.one_of(&[1.0, 0.5, 2.0]),
            straight: self.one_in(4),
            from_centre: self.one_in(5),
        }
    }
}

/// A page above a dark window, and something like a photo at the side, which
/// can let the paper through.
fn picture(is_opaque: bool) -> RgbaImage {
    RgbaImage::from_fn(400, 260, |x, y| {
        if x > 300 {
            let alpha = if is_opaque { 255 } else { (x + y) as u8 };
            return Rgba([(x * 3) as u8, (y * 5) as u8, (x ^ y) as u8, alpha]);
        }
        let is_letter = (x / 3 + y / 7) % 3 == 0 && y % 14 < 8;
        let light = if (y < 130) == is_letter { 28 } else { 247 };
        Rgba([light, light, light, 255])
    })
}

fn stroke(editor: &mut Editor, dice: &mut Dice) {
    let mut start = dice.pointer();
    let objects = editor.document().objects();
    if dice.one_in(3) && !objects.is_empty() {
        let object = &objects[dice.below(objects.len() as u64) as usize];
        let area = object.bounds(editor.document().scale());
        start.at = dice.one_of(&[area.position(), area.center()]);
    }
    editor.press(start);
    if editor.typing().is_some() {
        editor.type_text(dice.one_of(&["", "a", "Été là-bas, un peu plus long", "x\ny\n"]));
    }
    for _ in 0..dice.below(5) {
        editor.drag(dice.pointer());
    }
    match dice.below(8) {
        0 => drop(editor.escape()),
        1 => {}
        _ => editor.release(),
    }
}

/// Takes a band out, or a click puts one back.
fn cut(editor: &mut Editor, dice: &mut Dice) {
    let tool = editor.tool();
    editor.set_tool(Tool::Crop);
    editor.set_variant(Variant::Crop(Trim::Band));
    let mut hand = dice.pointer();
    let joins = editor.handles();
    let goes_back = dice.one_in(3) && !joins.is_empty();
    if goes_back {
        hand.at = dice.one_of(&joins).1;
    }
    editor.press(hand);
    if !goes_back {
        for _ in 0..=dice.below(3) {
            let by = |dice: &mut Dice| dice.below(70) as f32 - 35.0;
            hand.at += Vector::new(by(dice), by(dice));
            editor.drag(hand);
        }
    }
    editor.release();
    editor.set_variant(Variant::Crop(Trim::Frame));
    editor.set_tool(tool);
}

fn act(editor: &mut Editor, dice: &mut Dice) {
    match dice.below(24) {
        0..=9 => stroke(editor, dice),
        10..=12 => editor.set_tool(dice.one_of(&Tool::ALL)),
        13 | 14 => editor.step_variant(dice.one_in(2)),
        15 => editor.undo(),
        16 => editor.redo(),
        17 => editor.duplicate(),
        18 => editor.reorder(dice.one_in(2)),
        19 => {
            let colours: Vec<_> = Colour::choices().map(|(_, colour)| colour).collect();
            editor.set_colour(dice.one_of(&colours));
        }
        20 => editor.set_thickness(dice.one_of(&Thickness::ALL)),
        21 => editor.step_amount(dice.one_in(2)),
        22 if dice.one_in(3) => editor.delete_selected(),
        23 if dice.one_in(2) => cut(editor, dice),
        22 => editor.nudge(Vector::new(dice.below(21) as f32 - 10.0, 3.0)),
        _ => editor.double_click(dice.pointer()),
    }
}

fn pixels(canvas: &Canvas) -> Vec<&[u8]> {
    canvas
        .tiles()
        .map(|tile| match &tile.handle {
            iced::advanced::image::Handle::Rgba { pixels, .. } => &pixels[..],
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn whatever_is_done_nothing_leaks_and_everything_comes_back() {
    text::load_fonts();
    let (mut masks, mut changeable, mut bands) = (0, 0, 0);
    for seed in 1..=20 {
        let mut dice = Dice(seed * 0x9E37_79B9);
        let scale = dice.one_of(&[1.0, 1.25, 2.0]);
        let document = Document::new(Arc::new(picture(dice.one_in(2))), scale);
        let (ink, variants) = (Ink::default(), Variants::default());
        let mut editor = Editor::new(document, Tool::Mask, ink, variants);
        let mut canvas = Canvas::default();
        for _ in 0..60 {
            act(&mut editor, &mut dice);
            if dice.one_in(8) {
                // The tiles that were kept are the ones that would be painted.
                let (document, mut new) = (editor.document(), Canvas::default());
                canvas.update(document, document.frame(), 1.0);
                new.update(document, document.frame(), 1.0);
                assert!(pixels(&canvas) == pixels(&new), "session {seed}");
            }
        }
        editor.finish_text();
        editor.release();

        let document = editor.document();
        let hidden: Vec<_> = document
            .objects()
            .iter()
            .filter_map(|object| match &object.shape {
                Shape::Mask(mask) => Some(mask.frame(document.frame())),
                _ => None,
            })
            .collect();
        masks += hidden.len();
        bands += Axis::BOTH
            .map(|axis| document.cuts().joins(axis).count())
            .iter()
            .sum::<usize>();
        let mut other = document.snapshot();
        // Everything but what can be seen: the bands that were cut out too.
        let mut picture = (**document.picture()).clone();
        for (x, y, pixel) in picture.enumerate_pixels_mut() {
            *pixel = Rgba([x as u8, 255 - pixel[1], !pixel[2], y as u8]);
        }
        let visible = document.visible();
        for (x, y) in (visible.y..visible.bottom())
            .flat_map(|y| (visible.x..visible.right()).map(move |x| (x, y)))
            .filter(|(x, y)| !hidden.iter().any(|mask| mask.contains(*x, *y)))
        {
            let x = document.cuts().original_pixel(Axis::Columns, x);
            let y = document.cuts().original_pixel(Axis::Rows, y);
            picture.put_pixel(x, y, *document.picture().get_pixel(x, y));
        }
        other.picture = Arc::new(picture);
        let finished = flatten(document);
        assert!(finished == flatten(&other), "session {seed}");

        let stored = [document, &other].map(|document| to_bytes(&seal(document)).unwrap());
        assert!(stored[0] == stored[1], "session {seed}: the negative tells");
        let again = from_bytes(&stored[0], true).unwrap().document;
        let shades = flatten(&again).into_raw().into_iter();
        let shades = shades.zip(finished.as_raw());
        let most = shades.map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(most <= SHADES, "session {seed}: {most} shades");
        changeable += usize::from(!again.objects().is_empty());

        let last = document.state.clone();
        let mut steps = 0;
        while editor.document().can_undo() {
            editor.undo();
            steps += 1;
        }
        assert!(
            editor.document().state == State::default(),
            "session {seed}"
        );
        for _ in 0..steps {
            editor.redo();
        }
        assert!(editor.document().state == last, "session {seed}");
    }
    assert!(masks > 15, "too few masks to prove anything: {masks}");
    assert!(bands > 8, "too few bands to prove anything: {bands}");
    assert!(
        changeable >= 7,
        "photos with something to change: {changeable}"
    );
}
