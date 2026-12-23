use super::*;
use crate::engine::document::area::Area;
use crate::engine::geometry::between;
use crate::engine::render::{flatten, text};
use image::RgbaImage;
use std::sync::Arc;

fn editor(tool: Tool) -> Editor {
    text::load_fonts();
    let picture = Arc::new(RgbaImage::new(800, 600));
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
