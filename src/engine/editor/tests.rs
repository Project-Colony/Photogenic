use super::*;
use crate::engine::document::area::Area;
use crate::engine::geometry::between;
use crate::engine::render::{flatten, text};
use image::RgbaImage;
use std::sync::Arc;

fn editor(tool: Tool) -> Editor {
    text::load_fonts();
    let picture = Arc::new(RgbaImage::from_pixel(
        800,
        600,
        image::Rgba([120, 130, 140, 255]),
    ));
    let document = Document::new(picture, 1.0);
    Editor::new(document, tool, Ink::default(), Variants::default())
}

fn at(x: f32, y: f32) -> Pointer {
    Pointer {
        at: Point::new(x, y),
        pixel: 1.0,
        straight: false,
        from_centre: false,
    }
}

/// A press, a few moves and a release.
fn stroke(editor: &mut Editor, from: (f32, f32), to: (f32, f32)) {
    editor.press(at(from.0, from.1));
    for step in 1..=10 {
        let share = step as f32 / 10.0;
        editor.drag(at(
            from.0 + (to.0 - from.0) * share,
            from.1 + (to.1 - from.1) * share,
        ));
    }
    editor.release();
}

fn outline(area: iced::Rectangle) -> Shape {
    Shape::Area(Area::new(area, Kind::Outline))
}

fn shapes(editor: &Editor) -> Vec<&Shape> {
    editor
        .document()
        .objects()
        .iter()
        .map(|object| &object.shape)
        .collect()
}

/// For each tool: one gesture is one step, and undo then redo give back the
/// same picture, byte for byte.
#[test]
fn undo_and_redo_give_back_the_same_picture_for_every_tool() {
    let mut editor = editor(Tool::Move);
    let mut pictures = vec![flatten(editor.document())];
    for (index, tool) in Tool::ALL.into_iter().enumerate() {
        editor.set_tool(tool);
        let y = 60.0 * index as f32 + 40.0;
        match tool {
            Tool::Move => continue,
            Tool::Text => {
                editor.press(at(40.0, y));
                editor.release();
                editor.type_text("Bon");
                editor.type_text("Bonjour");
                editor.finish_text();
            }
            Tool::Crop => {
                editor.selection.clear();
                stroke(&mut editor, (20.0, 20.0), (700.0, 500.0));
            }
            _ => stroke(&mut editor, (40.0, y), (400.0, y + 30.0)),
        }
        pictures.push(flatten(editor.document()));
        assert_ne!(
            pictures[pictures.len() - 2],
            pictures[pictures.len() - 1],
            "{tool:?} did nothing"
        );
    }

    for picture in pictures.iter().rev().skip(1) {
        editor.undo();
        assert!(&flatten(editor.document()) == picture);
    }
    assert!(!editor.document().can_undo());
    for picture in &pictures[1..] {
        editor.redo();
        assert!(&flatten(editor.document()) == picture);
    }
}

#[test]
fn a_click_with_a_drawing_tool_draws_nothing() {
    for tool in [Tool::Arrow, Tool::Rectangle, Tool::Mask, Tool::Crop] {
        let mut editor = editor(tool);
        stroke(&mut editor, (100.0, 100.0), (103.0, 102.0));
        assert!(shapes(&editor).is_empty(), "{tool:?}");
        assert_eq!(editor.document().crop(), None);
        assert!(!editor.document().can_undo(), "{tool:?} left an empty step");
    }
}

#[test]
fn the_size_of_a_click_follows_the_zoom() {
    let mut editor = editor(Tool::Rectangle);
    // At 400 %, four pixels of the picture are sixteen points.
    let close = |x| Pointer {
        pixel: 0.25,
        ..at(x, x)
    };
    editor.press(close(10.0));
    editor.drag(close(14.0));
    editor.release();
    assert_eq!(shapes(&editor).len(), 1);
}

#[test]
fn an_object_moves_changes_shape_and_goes() {
    let mut editor = editor(Tool::Rectangle);
    stroke(&mut editor, (100.0, 100.0), (300.0, 200.0));

    // Its handles can be caught at once, without changing tool.
    assert_eq!(
        editor.under(at(300.0, 200.0)),
        Under::Handle(Handle::Side(Grip::BottomRight))
    );
    stroke(&mut editor, (300.0, 200.0), (350.0, 260.0));
    let area = between(Point::new(100.0, 100.0), Point::new(350.0, 260.0));
    assert_eq!(shapes(&editor), [&outline(area)]);

    editor.set_tool(Tool::Move);
    assert_eq!(editor.under(at(160.0, 100.0)), Under::Movable);
    assert_eq!(editor.under(at(160.0, 150.0)), Under::Nothing);
    stroke(&mut editor, (160.0, 100.0), (170.0, 90.0));
    assert_eq!(shapes(&editor), [&outline(area + Vector::new(10.0, -10.0))]);

    for _ in 0..5 {
        editor.nudge(Vector::new(1.0, 0.0));
    }
    editor.undo();
    assert_eq!(
        shapes(&editor),
        [&outline(area + Vector::new(10.0, -10.0))],
        "five presses on a key are one step"
    );

    editor.delete_selected();
    assert!(shapes(&editor).is_empty());
    editor.undo();
    assert_eq!(shapes(&editor).len(), 1);
}

/// Drawing over an object must stay possible: only its handles can be caught.
#[test]
fn a_drawing_tool_draws_over_the_selected_object() {
    let mut editor = editor(Tool::Mask);
    stroke(&mut editor, (100.0, 100.0), (400.0, 300.0));
    stroke(&mut editor, (200.0, 160.0), (300.0, 250.0));
    assert_eq!(shapes(&editor).len(), 2);
}

#[test]
fn an_arrow_is_bent_and_turned_by_its_handles() {
    let mut editor = editor(Tool::Arrow);
    stroke(&mut editor, (100.0, 100.0), (300.0, 100.0));
    stroke(&mut editor, (200.0, 100.0), (200.0, 150.0));
    let arrow = |editor: &Editor| match shapes(editor)[..] {
        [Shape::Arrow(arrow)] => *arrow,
        ref other => panic!("{other:?}"),
    };
    assert_eq!(arrow(&editor).middle(), Point::new(200.0, 150.0));

    editor.press(at(300.0, 100.0));
    editor.drag(Pointer {
        straight: true,
        ..at(290.0, 104.0)
    });
    editor.release();
    let end = arrow(&editor).to;
    assert!(
        (end.y - 100.0).abs() < 0.01,
        "back to a round angle: {end:?}"
    );
}

#[test]
fn shift_and_alt_shape_a_rectangle() {
    let mut editor = editor(Tool::Rectangle);
    editor.press(at(200.0, 200.0));
    editor.drag(Pointer {
        straight: true,
        from_centre: true,
        ..at(260.0, 210.0)
    });
    editor.release();
    let square = between(Point::new(140.0, 140.0), Point::new(260.0, 260.0));
    assert_eq!(shapes(&editor), [&outline(square)]);
}

#[test]
fn a_text_is_typed_corrected_and_disappears_when_empty() {
    let mut editor = editor(Tool::Text);
    editor.press(at(100.0, 100.0));
    editor.release();
    let typed = |editor: &Editor| editor.typing().unwrap().1.content.clone();
    assert_eq!(typed(&editor), "");
    editor.type_text("Voil");
    editor.type_text("Voilà");
    editor.press(at(500.0, 500.0));
    editor.release();
    assert!(editor.typing().is_none(), "a press beside it ends the text");
    assert_eq!(shapes(&editor).len(), 1, "and starts no other");

    // Typed again: the same tool, or a double click with the move tool.
    assert_eq!(editor.under(at(110.0, 100.0)), Under::Text);
    editor.set_tool(Tool::Move);
    editor.double_click(at(110.0, 100.0));
    assert_eq!(typed(&editor), "Voilà");
    editor.type_text("  \n");
    editor.finish_text();
    assert!(shapes(&editor).is_empty());
    editor.undo();
    assert!(matches!(shapes(&editor)[..], [Shape::Text(text)] if text.content == "Voilà"));
    editor.undo();
    assert!(shapes(&editor).is_empty() && !editor.document().can_undo());
}

#[test]
fn an_empty_text_leaves_no_step() {
    let mut editor = editor(Tool::Text);
    editor.press(at(100.0, 100.0));
    editor.release();
    editor.set_tool(Tool::Arrow);
    assert!(shapes(&editor).is_empty());
    assert!(!editor.document().can_undo());
}

#[test]
fn colour_and_thickness_apply_to_the_selection_and_to_what_comes() {
    let red = Colour([224, 85, 85]);
    let mut editor = editor(Tool::Rectangle);
    stroke(&mut editor, (100.0, 100.0), (300.0, 200.0));
    editor.set_colour(red);
    editor.set_thickness(Thickness::Thick);
    let ink = Ink {
        colour: red,
        thickness: Thickness::Thick,
    };
    assert_eq!(editor.selected().unwrap().ink, ink);
    editor.undo();
    assert_eq!(editor.selected().unwrap().ink.thickness, Thickness::Medium);
    stroke(&mut editor, (400.0, 400.0), (500.0, 500.0));
    assert_eq!(editor.selected().unwrap().ink, ink);

    editor.set_tool(Tool::Text);
    editor.press(at(50.0, 300.0));
    editor.release();
    editor.type_text("a");
    editor.set_colour(Colour::WHITE);
    editor.type_text("ab");
    editor.finish_text();
    editor.undo();
    assert_eq!(shapes(&editor).len(), 2, "colour and text are one step");
}

/// A mask has no colour of its own, so a choice of colour is not a step.
#[test]
fn a_colour_does_not_change_a_mask() {
    let mut editor = editor(Tool::Mask);
    stroke(&mut editor, (100.0, 100.0), (300.0, 200.0));
    editor.set_colour(Colour([1, 2, 3]));
    editor.undo();
    assert!(shapes(&editor).is_empty());
}

#[test]
fn a_mask_keeps_its_tints_while_it_grows_and_moves() {
    let mut editor = editor(Tool::Mask);
    editor.press(at(100.0, 100.0));
    editor.drag(at(200.0, 200.0));
    let seed = |editor: &Editor| match shapes(editor)[..] {
        [Shape::Mask(mask)] => mask.seed,
        ref other => panic!("{other:?}"),
    };
    let first = seed(&editor);
    editor.drag(at(300.0, 300.0));
    editor.release();
    editor.nudge(Vector::new(10.0, 0.0));
    assert_eq!(seed(&editor), first);
}

#[test]
fn a_crop_is_drawn_moved_pulled_and_removed() {
    let mut editor = editor(Tool::Crop);
    stroke(&mut editor, (100.0, 100.0), (300.0, 200.0));
    let crop = |editor: &Editor| editor.document().crop();
    assert_eq!(crop(&editor), Some(Frame::new(100, 100, 200, 100)));

    stroke(&mut editor, (200.0, 150.0), (900.0, 160.0));
    assert_eq!(
        crop(&editor),
        Some(Frame::new(600, 110, 200, 100)),
        "it stops at the edge and keeps its size"
    );
    stroke(&mut editor, (600.0, 160.0), (700.4, 0.0));
    assert_eq!(crop(&editor), Some(Frame::new(700, 110, 100, 100)));

    editor.reset_crop();
    assert_eq!(crop(&editor), None);
    editor.undo();
    assert_eq!(crop(&editor), Some(Frame::new(700, 110, 100, 100)));

    // The corners of the whole picture can be pulled at once.
    editor.reset_crop();
    stroke(&mut editor, (0.0, 0.0), (50.0, 60.0));
    assert_eq!(crop(&editor), Some(Frame::new(50, 60, 750, 540)));
}

#[test]
fn escape_goes_back_one_thing_at_a_time() {
    let mut editor = editor(Tool::Rectangle);
    stroke(&mut editor, (100.0, 100.0), (300.0, 200.0));
    editor.press(at(400.0, 400.0));
    editor.drag(at(500.0, 500.0));
    assert!(editor.is_busy());
    assert!(editor.escape(), "the rectangle being drawn");
    assert_eq!(shapes(&editor).len(), 1);

    editor.set_tool(Tool::Text);
    editor.press(at(50.0, 300.0));
    editor.type_text("gardé");
    assert!(editor.escape(), "the text, which is kept");
    assert_eq!(shapes(&editor).len(), 2);
    assert!(editor.escape(), "the selection");
    assert!(!editor.escape(), "nothing is left to end");
}

#[test]
fn badges_are_placed_with_one_click_each() {
    let mut editor = editor(Tool::Number);
    for x in [100.0, 200.0, 300.0] {
        editor.press(at(x, 100.0));
        editor.release();
    }
    let numbers: Vec<_> = editor
        .document()
        .objects()
        .iter()
        .map(|object| editor.document().number(object.id))
        .collect();
    assert_eq!(numbers, [1, 2, 3]);
    assert_eq!(editor.next_number(), (Count::Digits, 4));
}

fn shift(x: f32, y: f32) -> Pointer {
    Pointer {
        straight: true,
        ..at(x, y)
    }
}

fn numbers(editor: &Editor) -> Vec<String> {
    let document = editor.document();
    document
        .objects()
        .iter()
        .filter_map(|object| {
            let badge = document.badge(object.id)?;
            Some(badge.count.label(document.number(object.id)))
        })
        .collect()
}

fn click(editor: &mut Editor, pointer: Pointer) {
    editor.press(pointer);
    editor.release();
}

/// The first shape of each kind that every variant makes, and back.
#[test]
fn every_variant_is_drawn_and_undone() {
    for tool in Tool::ALL {
        for variant in tool.variants() {
            let mut editor = editor(tool);
            editor.set_variant(*variant);
            assert_eq!(editor.variant(tool), Some(*variant));
            let before = flatten(editor.document());
            stroke(&mut editor, (100.0, 100.0), (260.0, 170.0));
            if editor.typing().is_some() {
                editor.type_text("Voilà");
                editor.finish_text();
            }
            let after = flatten(editor.document());
            assert!(after != before, "{variant:?} did nothing");
            editor.undo();
            assert!(flatten(editor.document()) == before, "{variant:?}");
            assert!(!editor.document().can_undo(), "{variant:?} is one step");
            editor.redo();
            assert!(flatten(editor.document()) == after, "{variant:?}");
        }
    }
}

#[test]
fn a_variant_changes_what_the_user_chose_and_what_comes() {
    let mut editor = editor(Tool::Rectangle);
    stroke(&mut editor, (100.0, 100.0), (300.0, 200.0));
    // A click on its line with the tool that moves, then its own tool again.
    editor.set_tool(Tool::Move);
    click(&mut editor, at(150.0, 100.0));
    editor.set_tool(Tool::Rectangle);
    for variant in Tool::Rectangle.variants().iter().rev() {
        editor.set_variant(*variant);
        let kind = match shapes(&editor)[..] {
            [Shape::Area(area)] => area.kind,
            ref other => panic!("{other:?}"),
        };
        assert_eq!(Variant::Area(kind), *variant);
    }
    // Two steps back: the last two changes.
    editor.undo();
    editor.undo();
    assert!(matches!(shapes(&editor)[..], [Shape::Area(area)] if area.kind == Kind::Ellipse));

    // Each key press goes to the next one, and round.
    editor.escape();
    let all = Tool::Rectangle.variants();
    for expected in all.iter().skip(1).chain(&all[..1]) {
        editor.step_variant(true);
        assert_eq!(editor.variant(Tool::Rectangle), Some(*expected));
    }
    editor.step_variant(false);
    assert_eq!(editor.variant(Tool::Rectangle), all.last().copied());
    // The move tool has none.
    editor.set_tool(Tool::Move);
    editor.step_variant(true);
    assert_eq!(editor.variant(Tool::Move), None);
}

/// Each variant is a tool of its own: choosing the next one must not undo the
/// work of the last one.
#[test]
fn a_variant_chosen_after_a_drawing_is_for_the_next_one() {
    let mut editor = editor(Tool::Rectangle);
    let kinds = |editor: &Editor| -> Vec<_> {
        let areas = shapes(editor).into_iter().filter_map(|shape| match shape {
            Shape::Area(area) => Some(area.kind),
            _ => None,
        });
        areas.collect()
    };
    stroke(&mut editor, (100.0, 100.0), (300.0, 200.0));
    editor.set_variant(Variant::Area(Kind::Outline));
    assert!(editor.selected().is_some(), "nothing changed");
    // By the keys, through every variant on the way.
    for _ in 0..3 {
        editor.step_variant(true);
    }
    assert_eq!(
        editor.variant_in_use(),
        Some(Variant::Area(Kind::Highlight))
    );
    stroke(&mut editor, (100.0, 300.0), (300.0, 300.0));
    assert_eq!(kinds(&editor), [Kind::Outline, Kind::Highlight]);
    editor.undo();
    editor.undo();
    assert!(!editor.document().can_undo(), "one step for each drawing");
    editor.redo();
    editor.redo();

    // The tool that moves and back is not a choice either, nor is the colour of
    // another tool for it.
    editor.set_variant(Variant::Area(Kind::Outline));
    stroke(&mut editor, (100.0, 400.0), (300.0, 500.0));
    editor.set_tool(Tool::Move);
    assert!(editor.selected().is_some(), "it can be moved at once");
    editor.set_tool(Tool::Arrow);
    editor.set_colour(Colour::GREEN);
    editor.set_tool(Tool::Rectangle);
    editor.set_variant(Variant::Area(Kind::Spotlight));
    assert_eq!(kinds(&editor)[2], Kind::Outline);
    let green = |object: &Object| object.ink.colour == Colour::GREEN;
    assert!(!editor.document().objects().iter().any(green));

    // A right click on it is one.
    editor.set_variant(Variant::Area(Kind::Outline));
    stroke(&mut editor, (500.0, 400.0), (700.0, 500.0));
    editor.select_at(at(600.0, 400.0));
    editor.set_variant(Variant::Area(Kind::Ellipse));
    assert_eq!(kinds(&editor)[3], Kind::Ellipse);

    // A text keeps changing while it is typed, and not after.
    editor.set_tool(Tool::Text);
    click(&mut editor, at(500.0, 100.0));
    editor.type_text("ici");
    editor.set_variant(Variant::Text(Dress::Pill));
    editor.finish_text();
    editor.set_variant(Variant::Text(Dress::Plain));
    let dress = |editor: &Editor| match shapes(editor).last() {
        Some(Shape::Text(text)) => text.dress,
        other => panic!("{other:?}"),
    };
    assert_eq!(dress(&editor), Dress::Pill);
}

/// The bar shows the selected object, and the arrow keys start from it.
#[test]
fn the_variant_and_the_ink_in_use_are_the_ones_of_what_is_selected() {
    let red = Colour([224, 85, 85]);
    let mut editor = editor(Tool::Rectangle);
    editor.set_variant(Variant::Area(Kind::Ellipse));
    editor.set_colour(red);
    stroke(&mut editor, (100.0, 100.0), (300.0, 200.0));
    editor.escape();
    editor.set_variant(Variant::Area(Kind::Outline));
    editor.set_colour(Colour::GREEN);
    editor.select_at(at(200.0, 100.0));
    assert_eq!(editor.variant_in_use(), Some(Variant::Area(Kind::Ellipse)));
    assert_eq!(editor.ink().colour, red);
    let next = editor.variant(Tool::Rectangle);
    assert_eq!(next, Some(Variant::Area(Kind::Outline)));
    editor.step_variant(true);
    assert_eq!(
        editor.variant_in_use(),
        Some(Variant::Area(Kind::Highlight))
    );
    // Another tool only shows its own variants.
    editor.set_tool(Tool::Arrow);
    assert_eq!(editor.variant_in_use(), Some(Variant::Arrow(Heads::End)));

    // A spotlight has no colour: the one that comes shows.
    editor.set_tool(Tool::Rectangle);
    editor.escape();
    editor.set_colour(Colour::GREEN);
    editor.set_variant(Variant::Area(Kind::Spotlight));
    stroke(&mut editor, (400.0, 100.0), (500.0, 200.0));
    assert_eq!(editor.ink().colour, Colour::GREEN);
    // An arrow that was turned around is still one with one head.
    editor.set_tool(Tool::Arrow);
    stroke(&mut editor, (100.0, 400.0), (300.0, 400.0));
    editor.double_click(at(150.0, 400.0));
    assert_eq!(editor.variant_in_use(), Some(Variant::Arrow(Heads::End)));
}

#[test]
fn a_double_click_turns_an_arrow_and_opens_a_text() {
    let mut editor = editor(Tool::Arrow);
    stroke(&mut editor, (100.0, 100.0), (300.0, 100.0));
    let twice = |editor: &mut Editor, pointer: Pointer| {
        click(editor, pointer);
        editor.press(pointer);
        editor.double_click(pointer);
        editor.release();
    };
    let heads = |editor: &Editor| match shapes(editor)[0] {
        Shape::Arrow(arrow) => arrow.heads,
        other => panic!("{other:?}"),
    };
    twice(&mut editor, at(150.0, 100.0));
    assert_eq!((heads(&editor), shapes(&editor).len()), (Heads::Start, 1));
    // On the handle in its middle too.
    twice(&mut editor, at(200.0, 100.0));
    assert_eq!(heads(&editor), Heads::End);
    editor.undo();
    editor.undo();
    editor.undo();
    assert!(shapes(&editor).is_empty(), "three steps in all");

    editor.set_tool(Tool::Text);
    click(&mut editor, at(100.0, 300.0));
    editor.type_text("ici");
    editor.finish_text();
    editor.set_tool(Tool::Rectangle);
    twice(&mut editor, at(120.0, 300.0));
    assert!(editor.typing().is_some());
}

#[test]
fn a_drag_from_a_badge_pulls_an_arrow_that_stays_attached() {
    let mut editor = editor(Tool::Number);
    stroke(&mut editor, (100.0, 100.0), (300.0, 100.0));
    let arrow = |editor: &Editor| match shapes(editor)[..] {
        [Shape::Number(_), Shape::Arrow(arrow), ..] => *arrow,
        ref other => panic!("{other:?}"),
    };
    assert!(arrow(&editor).tie.is_some());
    // The arrow is selected, and its badge can still be counted up.
    editor.step_amount(true);
    assert_eq!(editor.amount(), Some(Amount::Number("2".to_string())));
    editor.step_amount(false);
    assert_eq!(arrow(&editor).to, Point::new(300.0, 100.0));
    // The next badge goes on.
    click(&mut editor, at(500.0, 100.0));
    assert_eq!(numbers(&editor), ["1", "2"]);

    // From a badge that is there, just beside the start of its first arrow: no
    // other badge, and this arrow stays as it is.
    click(&mut editor, at(200.0, 100.0));
    editor.undo();
    editor.set_tool(Tool::Move);
    click(&mut editor, at(200.0, 100.0));
    editor.set_tool(Tool::Number);
    let first = arrow(&editor);
    assert!(first.shown().from.distance(Point::new(118.0, 100.0)) < HANDLE_REACH);
    stroke(&mut editor, (118.0, 100.0), (118.0, 300.0));
    assert_eq!(arrow(&editor), first);
    assert_eq!(shapes(&editor).len(), 4);
    // An arrow that ends on another badge leaves it free too.
    editor.undo();
    stroke(&mut editor, (100.0, 100.0), (100.0, 300.0));
    assert_eq!(numbers(&editor), ["1", "2"]);
    assert_eq!(shapes(&editor).len(), 4);
    // Too short: only the badge is selected.
    editor.press(at(500.0, 100.0));
    editor.drag(at(560.0, 100.0));
    editor.drag(at(504.0, 100.0));
    editor.release();
    assert_eq!(shapes(&editor).len(), 4);
    assert!(matches!(editor.selected().unwrap().shape, Shape::Number(_)));

    editor.set_tool(Tool::Move);
    editor.escape();
    // Right over the end of its arrow, where the arrow has no length.
    editor.press(at(100.0, 100.0));
    for x in [200.0, 300.0, 340.0, 100.0, 100.0] {
        editor.drag(at(x, if x == 340.0 { 180.0 } else { 100.0 }));
    }
    editor.drag(at(120.0, 140.0));
    editor.release();
    let moved = arrow(&editor);
    assert_eq!((moved.from, moved.to.x), (Point::new(120.0, 140.0), 300.0));
    editor.undo();
    assert_eq!(arrow(&editor).from, Point::new(100.0, 100.0));

    // Its start can be taken away, and then the badge goes without it.
    click(&mut editor, at(200.0, 100.0));
    let start = arrow(&editor).shown().from;
    stroke(&mut editor, (start.x, start.y), (160.0, 200.0));
    assert_eq!(arrow(&editor).tie, None);
}

#[test]
fn a_double_click_turns_the_arrow_that_was_just_pulled() {
    let mut editor = editor(Tool::Number);
    stroke(&mut editor, (100.0, 100.0), (400.0, 100.0));
    let on_the_line = at(200.0, 100.0);
    click(&mut editor, on_the_line);
    editor.press(on_the_line);
    editor.double_click(on_the_line);
    editor.release();
    assert_eq!(numbers(&editor), ["1"], "no badge on it");
    assert!(matches!(
        shapes(&editor)[..],
        [_, Shape::Arrow(arrow)] if arrow.heads == Heads::Start && arrow.tie.is_some()
    ));
    // Once it is let go, a click there is a number like anywhere else.
    editor.escape();
    click(&mut editor, on_the_line);
    assert_eq!(numbers(&editor), ["1", "2"]);
}

#[test]
fn another_way_to_count_starts_a_list_and_leaves_the_one_that_is_there() {
    let mut editor = editor(Tool::Number);
    for x in [100.0, 200.0, 300.0] {
        click(&mut editor, at(x, 100.0));
    }
    editor.set_variant(Variant::Number(Count::Small));
    assert_eq!(numbers(&editor), ["1", "2", "3"]);
    assert_eq!(editor.next_number(), (Count::Small, 1));
    click(&mut editor, at(100.0, 200.0));
    click(&mut editor, at(200.0, 200.0));
    assert_eq!(numbers(&editor), ["1", "2", "3", "a", "b"]);

    // Back to digits: the list with digits goes on.
    editor.set_variant(Variant::Number(Count::Digits));
    assert_eq!(editor.next_number(), (Count::Digits, 4));
    click(&mut editor, at(400.0, 100.0));
    assert_eq!(numbers(&editor), ["1", "2", "3", "a", "b", "4"]);

    // A list that was chosen by one of its badges changes as a whole.
    click(&mut editor, at(100.0, 200.0));
    assert_eq!(editor.variant_in_use(), Some(Variant::Number(Count::Small)));
    editor.set_variant(Variant::Number(Count::Capital));
    assert_eq!(numbers(&editor), ["1", "2", "3", "A", "B", "4"]);
    click(&mut editor, at(300.0, 200.0));
    click(&mut editor, at(400.0, 200.0));
    assert_eq!(numbers(&editor)[6..], ["C", "D"]);
}

#[test]
fn shift_starts_another_series_and_a_selected_badge_goes_on_with_its_own() {
    let mut editor = editor(Tool::Number);
    click(&mut editor, at(100.0, 100.0));
    click(&mut editor, at(200.0, 100.0));
    click(&mut editor, shift(100.0, 300.0));
    click(&mut editor, at(200.0, 300.0));
    assert_eq!(numbers(&editor), ["1", "2", "1", "2"]);

    // A press on a badge of the first series goes back to it.
    click(&mut editor, at(200.0, 100.0));
    assert_eq!(editor.next_number(), (Count::Digits, 3));
    click(&mut editor, at(300.0, 100.0));
    assert_eq!(numbers(&editor), ["1", "2", "1", "2", "3"]);
    click(&mut editor, at(300.0, 300.0));
    assert_eq!(numbers(&editor)[5], "4", "and stays with it");

    click(&mut editor, at(100.0, 100.0));
    editor.set_variant(Variant::Number(Count::Fixed));
    assert_eq!(editor.next_number(), (Count::Fixed, 5));
    editor.set_tool(Tool::Move);
    click(&mut editor, at(100.0, 100.0));
    editor.delete_selected();
    assert_eq!(
        numbers(&editor),
        ["2", "1", "2", "3", "4"],
        "each keeps its own"
    );
    editor.undo();
    assert_eq!(numbers(&editor), ["1", "2", "1", "2", "3", "4"]);
}

#[test]
fn the_wheel_counts_and_enlarges_in_one_step() {
    let mut editor = editor(Tool::Number);
    for x in [100.0, 200.0, 300.0] {
        click(&mut editor, at(x, 100.0));
    }
    let on_the_second = at(200.0, 100.0);
    let id = editor.amount_at(on_the_second, true).unwrap();
    for _ in 0..3 {
        editor.step_amount_of(id, true);
    }
    assert_eq!(numbers(&editor), ["1", "5", "6"]);
    editor.undo();
    assert_eq!(numbers(&editor), ["1", "2", "3"]);
    for _ in 0..9 {
        editor.step_amount_of(id, false);
    }
    assert_eq!(numbers(&editor), ["1", "1", "2"], "never under 1");
    // A page that moves under the wheel: only what is selected takes it.
    assert_eq!(editor.amount_at(on_the_second, false), None);
    assert!(editor.amount_at(at(300.0, 100.0), false).is_some());
    assert_eq!(editor.amount_at(at(500.0, 400.0), true), None);

    // At the limit, a notch is not a step to undo.
    editor.set_tool(Tool::Rectangle);
    editor.set_variant(Variant::Area(Kind::CallOut));
    stroke(&mut editor, (100.0, 300.0), (160.0, 340.0));
    assert_eq!(editor.amount(), Some(Amount::Times(3)));
    for _ in 0..9 {
        editor.step_amount(true);
    }
    assert_eq!(editor.amount(), Some(Amount::Times(6)));
    editor.undo();
    assert_eq!(editor.amount(), Some(Amount::Times(3)));
}

#[test]
fn the_detail_and_its_copy_move_apart() {
    let mut editor = editor(Tool::Rectangle);
    editor.set_variant(Variant::Area(Kind::CallOut));
    stroke(&mut editor, (100.0, 100.0), (160.0, 140.0));
    let area = |editor: &Editor| match shapes(editor)[..] {
        [Shape::Area(area)] => *area,
        ref other => panic!("{other:?}"),
    };
    let first = area(&editor);
    let copy = first.enlarged().unwrap();
    assert!(copy.intersection(&first.area).is_none());

    // The copy has a handle in its middle, with the tool that has drawn it.
    let middle = copy.center();
    stroke(
        &mut editor,
        (middle.x, middle.y),
        (middle.x, middle.y + 90.0),
    );
    let second = area(&editor);
    assert_eq!(second.area, first.area);
    assert_eq!(second.enlarged().unwrap().y, copy.y + 90.0);

    editor.set_tool(Tool::Move);
    editor.escape();
    // By the line of the detail, away from its handles.
    stroke(&mut editor, (115.0, 100.0), (115.0, 160.0));
    let third = area(&editor);
    assert_eq!(third.area.y, 160.0);
    assert_eq!(third.copy, second.copy);
    // The arrow keys move both.
    editor.nudge(Vector::new(5.0, 0.0));
    let fourth = area(&editor);
    assert_eq!(fourth.area.x, third.area.x + 5.0);
    assert_eq!(
        fourth.copy.unwrap().centre.x,
        third.copy.unwrap().centre.x + 5.0
    );
}

#[test]
fn a_marker_goes_straight_along_a_line_and_covers_several() {
    let mut editor = editor(Tool::Rectangle);
    editor.set_variant(Variant::Area(Kind::Highlight));
    let area = |editor: &Editor| match shapes(editor).last() {
        Some(Shape::Area(area)) => area.area,
        other => panic!("{other:?}"),
    };
    // A hand that goes down by 12 pixels on its way.
    stroke(&mut editor, (100.0, 100.0), (400.0, 112.0));
    let line = Thickness::Medium.marker(1.0);
    assert_eq!(
        area(&editor),
        between(
            Point::new(100.0, 100.0 - line / 2.0),
            Point::new(400.0, 100.0 + line / 2.0),
        )
    );
    stroke(&mut editor, (500.0, 200.0), (100.0, 300.0));
    assert_eq!(
        area(&editor),
        between(Point::new(100.0, 200.0), Point::new(500.0, 300.0))
    );
}

#[test]
fn several_objects_are_chosen_changed_and_copied_together() {
    let red = Colour([224, 85, 85]);
    let mut editor = editor(Tool::Rectangle);
    for x in [100.0, 300.0, 500.0] {
        stroke(&mut editor, (x, 100.0), (x + 100.0, 200.0));
    }
    editor.set_tool(Tool::Mask);
    stroke(&mut editor, (100.0, 400.0), (200.0, 500.0));
    editor.set_tool(Tool::Move);
    editor.escape();
    let count = |editor: &Editor| editor.selection().count();

    // A frame takes what is whole in it, and shows it on its way.
    editor.press(at(60.0, 60.0));
    editor.drag(at(450.0, 250.0));
    assert_eq!(count(&editor), 2);
    assert!(editor.selecting().is_some() && editor.handles().is_empty());
    editor.drag(at(350.0, 250.0));
    assert_eq!(count(&editor), 1, "the second one is no longer whole in it");
    editor.release();
    assert!(editor.selecting().is_none());
    let steps = editor.document().can_redo();
    assert!(!steps, "choosing is not a step");

    // Shift adds, and takes away.
    click(&mut editor, shift(300.0, 150.0));
    click(&mut editor, shift(150.0, 450.0));
    assert_eq!(count(&editor), 3);
    click(&mut editor, shift(150.0, 450.0));
    assert_eq!(count(&editor), 2);
    editor.press(shift(400.0, 300.0));
    editor.drag(shift(620.0, 40.0));
    editor.release();
    assert_eq!(count(&editor), 3, "a frame with Shift adds to them");

    editor.set_colour(red);
    let coloured = |editor: &Editor| {
        let objects = editor.document().objects().iter();
        objects.filter(|object| object.ink.colour == red).count()
    };
    assert_eq!(coloured(&editor), 3);
    editor.undo();
    assert_eq!(coloured(&editor), 0, "one step for all of them");
    editor.redo();

    // A press on one of them moves them all.
    let left = |editor: &Editor| -> Vec<f32> {
        let shapes = shapes(editor).into_iter();
        shapes
            .filter_map(|shape| match shape {
                Shape::Area(area) => Some(area.area.x),
                _ => None,
            })
            .collect()
    };
    stroke(&mut editor, (300.0, 150.0), (310.0, 150.0));
    assert_eq!(left(&editor), [110.0, 310.0, 510.0]);
    editor.nudge(Vector::new(-10.0, 0.0));
    editor.duplicate();
    assert_eq!(left(&editor), [100.0, 300.0, 500.0, 116.0, 316.0, 516.0]);
    assert_eq!(count(&editor), 3, "the copies are selected");
    editor.delete_selected();
    assert_eq!(left(&editor), [100.0, 300.0, 500.0]);
    editor.undo();
    editor.undo();
    assert_eq!(left(&editor).len(), 3);

    editor.select_all();
    assert_eq!(count(&editor), 4);
    assert!(editor.selected().is_none());
    // Nothing selected: nothing to copy, and no step.
    editor.escape();
    editor.redo();
    editor.duplicate();
    editor.reorder(true);
    assert_eq!(shapes(&editor).len(), 7);
}

#[test]
fn a_text_is_cut_by_its_side_and_by_the_picture() {
    let mut editor = editor(Tool::Text);
    click(&mut editor, at(100.0, 100.0));
    editor.type_text("un deux trois quatre");
    editor.finish_text();
    let text = |editor: &Editor| match shapes(editor)[..] {
        [Shape::Text(text)] => text.clone(),
        ref other => panic!("{other:?}"),
    };
    let bounds = |editor: &Editor| editor.document().objects()[0].bounds(1.0);
    let before = bounds(&editor);
    let right = before.x + before.width;
    stroke(
        &mut editor,
        (right + 4.0, before.center_y()),
        (right - 100.0, 130.0),
    );
    let cut = bounds(&editor);
    assert_eq!(cut.height, before.height * 2.0);
    assert!((cut.width - (before.width - 100.0)).abs() < 0.1);

    // By the left side, the right one stays.
    let (left, right) = (cut.x, cut.x + cut.width);
    stroke(
        &mut editor,
        (left - 4.0, cut.center_y()),
        (left + 60.0, 130.0),
    );
    let cut = bounds(&editor);
    assert!((cut.x + cut.width - right).abs() < 0.1 && cut.x > left + 59.0);
    // A side does not go past the other one.
    stroke(&mut editor, (cut.x - 4.0, cut.center_y()), (790.0, 130.0));
    assert!(text(&editor).width.unwrap() > 20.0);
    for _ in 0..3 {
        editor.undo();
    }
    assert_eq!(bounds(&editor), before);

    // As wide as the picture, it goes to a new line by itself.
    editor.double_click(at(120.0, 100.0));
    click(&mut editor, at(120.0, 100.0));
    editor.type_text(&"mot ".repeat(30));
    let all = bounds(&editor);
    assert!(all.x >= 0.0 && all.x + all.width <= 800.5, "{all:?}");
    assert!(all.height > before.height * 2.0);
    editor.type_text("mot");
    let letters = bounds(&editor).width;
    assert!(
        letters < 100.0,
        "a shorter one lets go of the width: {letters}"
    );
}

/// Only its own steps: a preference is not one.
#[test]
fn the_edges_are_not_a_step() {
    let mut editor = editor(Tool::Arrow);
    editor.set_edges(false);
    assert!(!editor.document().can_undo() && !editor.document().has_unkept_work());
    assert!(!editor.document().snapshot().has_edges());
}

fn cutting() -> Editor {
    let mut editor = editor(Tool::Crop);
    editor.set_variant(Variant::Crop(Trim::Band));
    editor
}

fn tops(editor: &Editor) -> Vec<f32> {
    let objects = editor.document().objects().iter();
    objects.map(|object| object.bounds(1.0).y).collect()
}

/// Three bands, one click to put the middle one back, and as many steps back.
#[test]
fn a_band_goes_with_what_is_on_it_and_the_rest_follows() {
    let mut editor = editor(Tool::Number);
    for y in [100.0, 250.0, 400.0, 500.0] {
        editor.press(at(300.0, y));
        editor.release();
    }
    let whole = flatten(editor.document());
    let start = tops(&editor);
    editor.set_tool(Tool::Crop);
    editor.set_variant(Variant::Crop(Trim::Band));
    // Down, then up: the way of the hand does not count.
    stroke(&mut editor, (400.0, 200.0), (410.0, 300.0));
    assert_eq!(editor.document().visible(), Frame::new(0, 0, 800, 500));
    assert_eq!(tops(&editor), [80.0, 280.0, 380.0]);
    let numbers: Vec<_> = editor.document().objects().iter().collect();
    let numbers: Vec<_> = numbers
        .iter()
        .map(|object| editor.document().number(object.id))
        .collect();
    assert_eq!(numbers, [1, 2, 3], "the gap is closed");
    stroke(&mut editor, (100.0, 350.0), (100.0, 330.0));
    assert_eq!(tops(&editor), [80.0, 280.0, 360.0]);
    stroke(&mut editor, (500.0, 90.0), (640.0, 95.0));
    assert_eq!(editor.document().frame(), Frame::new(0, 0, 660, 480));

    // The first join is at 200.
    let knob = (330.0, 200.0);
    assert!(matches!(
        editor.under(at(knob.0, knob.1)),
        Under::Handle(Handle::Join(Axis::Rows, 0))
    ));
    editor.press(at(knob.0, knob.1));
    editor.release();
    assert_eq!(tops(&editor), [80.0, 230.0, 380.0, 460.0]);
    assert_eq!(editor.document().visible(), Frame::new(0, 0, 660, 580));

    for _ in 0..4 {
        editor.undo();
    }
    assert_eq!(tops(&editor), start);
    assert!(flatten(editor.document()) == whole);
    for _ in 0..4 {
        editor.redo();
    }
    assert_eq!(tops(&editor), [80.0, 230.0, 380.0, 460.0]);
}

#[test]
fn a_band_that_comes_back_gives_back_what_it_had_made_shorter() {
    let mut editor = editor(Tool::Rectangle);
    stroke(&mut editor, (100.0, 100.0), (300.0, 280.0));
    editor.set_tool(Tool::Mask);
    stroke(&mut editor, (400.0, 220.0), (600.0, 500.0));
    let before = editor.document().objects().to_vec();
    editor.set_tool(Tool::Crop);
    editor.set_variant(Variant::Crop(Trim::Band));
    stroke(&mut editor, (50.0, 200.0), (50.0, 300.0));
    let heights = |editor: &Editor| -> Vec<_> {
        let objects = editor.document().objects().iter();
        objects
            .map(|object| match &object.shape {
                Shape::Area(area) => area.area.height,
                Shape::Mask(mask) => mask.area.height,
                other => panic!("{other:?}"),
            })
            .collect()
    };
    assert_eq!(heights(&editor), [100.0, 200.0]);
    editor.press(at(400.0, 200.0));
    editor.release();
    assert_eq!(editor.document().objects(), before);

    // What the user has changed since stays as it is.
    editor.undo();
    editor.set_tool(Tool::Move);
    editor.select_at(at(100.0, 150.0));
    editor.nudge(iced::Vector::new(5.0, 0.0));
    editor.set_tool(Tool::Crop);
    editor.press(at(400.0, 200.0));
    editor.release();
    assert_eq!(heights(&editor), [100.0, 280.0]);
}

#[test]
fn a_band_at_the_end_is_a_crop_and_something_always_stays() {
    let mut editor = cutting();
    stroke(&mut editor, (300.0, 450.0), (300.0, 900.0));
    assert!(editor.document().cuts().is_empty());
    assert_eq!(editor.document().crop(), Some(Frame::new(0, 0, 800, 450)));
    // From one end to the other.
    stroke(&mut editor, (300.0, 0.0), (300.0, 700.0));
    assert_eq!(editor.document().visible(), Frame::new(0, 0, 800, 450));
    // A hand that does not move, and one that gives up.
    editor.press(at(300.0, 200.0));
    editor.release();
    editor.press(at(300.0, 200.0));
    editor.drag(at(300.0, 260.0));
    assert_eq!(editor.closing().map(|(_, count, _)| count), Some(60));
    assert!(editor.escape());
    assert!(editor.document().cuts().is_empty());
    editor.undo();
    assert!(!editor.document().can_undo(), "one step in all");
}

/// Inside the region that was captured, and with what is around it.
#[test]
fn a_crop_follows_the_bands() {
    text::load_fonts();
    let picture = Arc::new(RgbaImage::new(800, 600));
    let document = Document::new(picture, 1.0).cropped_to(Frame::new(100, 100, 500, 400));
    let mut editor = Editor::new(document, Tool::Crop, Ink::default(), Variants::default());
    editor.set_variant(Variant::Crop(Trim::Band));
    stroke(&mut editor, (300.0, 200.0), (300.0, 250.0));
    stroke(&mut editor, (300.0, 300.0), (400.0, 300.0));
    let document = editor.document();
    assert_eq!(document.visible(), Frame::new(100, 100, 400, 350));
    assert_eq!(document.frame(), Frame::new(0, 0, 700, 550));
    editor.set_variant(Variant::Crop(Trim::Frame));
    assert!(!editor.has_new_crop());
    editor.reset_crop();
    assert_eq!(editor.document().visible(), Frame::new(0, 0, 700, 550));
}

#[test]
fn a_mask_drawn_before_a_band_hides_nothing_new_in_an_earlier_photo() {
    let mut editor = editor(Tool::Mask);
    stroke(&mut editor, (100.0, 100.0), (300.0, 280.0));
    let first = editor.document().snapshot();
    editor.set_tool(Tool::Crop);
    editor.set_variant(Variant::Crop(Trim::Band));
    stroke(&mut editor, (50.0, 200.0), (50.0, 400.0));
    assert!(!editor.document().hides_more_than(&first));
    // Over the join, one hides the band too, which the first photo shows.
    editor.set_tool(Tool::Mask);
    stroke(&mut editor, (500.0, 150.0), (600.0, 250.0));
    assert!(editor.document().hides_more_than(&first));
}
