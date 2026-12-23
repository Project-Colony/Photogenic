use super::*;

const SCREEN: Frame = Frame::new(0, 0, 1000, 600);
const DIALOG: Frame = Frame::new(300, 200, 200, 100);
const EDITOR: Frame = Frame::new(100, 100, 600, 400);

/// What a hand without any key has, at 100 %.
const HAND: Held = Held {
    square: false,
    loose: false,
    click: CLICK,
    reach: REACH,
};
const LOOSE: Held = Held {
    loose: true,
    ..HAND
};

fn choice() -> Choice {
    Choice::new(Ground {
        limits: SCREEN,
        screens: vec![SCREEN],
        windows: vec![DIALOG, EDITOR],
    })
}

/// Two screens of different heights, side by side.
fn wide() -> Choice {
    Choice::new(Ground {
        limits: Frame::new(0, 0, 2000, 800),
        screens: vec![Frame::new(1000, 0, 1000, 800), SCREEN],
        windows: Vec::new(),
    })
}

fn at(x: i32, y: i32) -> Pixel {
    Pixel::new(x, y)
}

fn drag(choice: &mut Choice, from: Pixel, to: Pixel, held: Held) -> Option<Frame> {
    choice.move_to(from, held);
    choice.press();
    choice.move_to(to, held);
    choice.release()
}

#[test]
fn a_click_takes_the_highest_window_or_the_screen() {
    let mut choice = choice();
    assert_eq!(choice.frame(), SCREEN, "before the pointer moves");
    for (place, window, index) in [
        (at(350, 250), DIALOG, Some(0)),
        (at(150, 150), EDITOR, Some(1)),
        (at(900, 500), SCREEN, None),
    ] {
        choice.move_to(place, HAND);
        assert_eq!(choice.frame(), window, "lit under the pointer");
        assert_eq!(choice.window(), index);
        let kept = drag(&mut choice, place, place.plus(2, 2), HAND);
        assert_eq!(kept, Some(window));
    }
}

#[test]
fn a_drag_takes_the_pixels_under_both_ends_in_any_direction() {
    let mut choice = choice();
    let region = Some(Frame::new(20, 30, 81, 51));
    assert_eq!(
        drag(&mut choice, at(20, 30), at(100, 80), LOOSE),
        region,
        "the pixel 100 is in it"
    );
    assert_eq!(drag(&mut choice, at(100, 80), at(20, 30), LOOSE), region);
    assert_eq!(
        drag(&mut choice, at(950, 550), at(2000, 2000), LOOSE),
        Some(Frame::new(950, 550, 50, 50)),
        "past the edge of the screen"
    );
    assert_eq!(
        drag(&mut choice, at(20, 10), at(-300, -5), LOOSE),
        Some(Frame::new(0, 0, 21, 11)),
        "before its start"
    );
}

#[test]
fn shift_makes_a_square_that_stays_one_at_the_edge() {
    let square = Held {
        square: true,
        ..HAND
    };
    let mut choice = choice();
    assert_eq!(
        drag(&mut choice, at(109, 100), at(60, 179), square),
        Some(Frame::new(30, 100, 80, 80))
    );
    assert_eq!(
        drag(&mut choice, at(900, 500), at(999, 5000), square),
        Some(Frame::new(900, 500, 100, 100))
    );
}

/// Coming back to the start of a drag must not turn it into a click on the
/// window below.
#[test]
fn a_drag_stays_a_drag() {
    let mut choice = choice();
    choice.move_to(at(350, 250), HAND);
    choice.press();
    choice.move_to(at(400, 280), HAND);
    choice.move_to(at(352, 252), HAND);
    assert!(choice.is_drawing());
    assert_eq!(choice.release(), Some(Frame::new(350, 250, 3, 3)));
}

#[test]
fn nothing_is_kept_without_a_press() {
    let mut choice = choice();
    assert_eq!(choice.release(), None);
    choice.press();
    assert_eq!(choice.release(), None, "the pointer never came");
    choice.move_to(at(5, 5), HAND);
    choice.press();
    choice.move_to(at(50, 50), HAND);
    assert!(choice.cancel());
    assert_eq!(choice.release(), None);
    assert!(!choice.cancel(), "nothing is left to let go of");
}

#[test]
fn an_edge_that_can_be_seen_attracts_and_alt_frees() {
    let mut choice = choice();
    // From near the corner of the editor to near its other one.
    let (from, to) = (at(96, 105), at(703, 495));
    assert_eq!(drag(&mut choice, from, to, HAND), Some(EDITOR));
    assert_eq!(
        drag(&mut choice, to, from, HAND),
        Some(EDITOR),
        "backwards too"
    );
    assert_eq!(
        drag(&mut choice, from, to, LOOSE),
        Some(Frame::new(96, 105, 608, 391))
    );
    assert_eq!(
        drag(&mut choice, at(92, 92), at(600, 450), HAND),
        Some(Frame::new(92, 92, 509, 359)),
        "too far from any edge"
    );

    // The outside of a window: the region ends where it starts.
    assert_eq!(
        drag(&mut choice, at(20, 150), at(97, 300), HAND),
        Some(Frame::new(20, 150, 80, 151))
    );

    // A window above hides the edge.
    let mut hidden = Choice::new(Ground {
        limits: SCREEN,
        screens: vec![SCREEN],
        windows: vec![Frame::new(50, 50, 300, 300), Frame::new(200, 200, 700, 300)],
    });
    assert_eq!(
        drag(&mut hidden, at(20, 240), at(197, 260), HAND),
        Some(Frame::new(20, 240, 178, 21))
    );
}

#[test]
fn a_small_region_near_an_edge_does_not_vanish() {
    let mut choice = choice();
    // Both sides are within reach of the left edge of the editor.
    let kept = drag(&mut choice, at(98, 300), at(103, 320), HAND);
    assert_eq!(kept, Some(Frame::new(98, 300, 6, 21)));
}

#[test]
fn the_keyboard_alone_draws_a_region_to_the_pixel() {
    let mut choice = choice();
    choice.step(-400, -198);
    assert_eq!(choice.cross(), Some(at(100, 102)));
    assert_eq!(choice.frame(), SCREEN, "its pointer lights no window");
    assert_eq!(choice.enter(), None, "the first corner");
    assert_eq!(choice.frame(), Frame::new(100, 102, 1, 1));
    choice.step(10, 0);
    choice.step(0, 1);
    choice.step(1, 0);
    assert_eq!(choice.aim(), Some(at(111, 103)));
    assert_eq!(choice.frame(), Frame::new(100, 102, 12, 2), "no edge pulls");
    assert_eq!(choice.enter(), Some(Frame::new(100, 102, 12, 2)));

    // The same with Space, from where the hand left the pointer.
    choice.move_to(at(40, 50), HAND);
    assert_eq!(choice.space(), None);
    choice.step(-9000, 5);
    assert_eq!(choice.space(), Some(Frame::new(0, 50, 41, 6)));
}

#[test]
fn enter_without_a_pointer_of_the_keyboard_takes_the_screen() {
    let mut choice = choice();
    choice.move_to(at(350, 250), HAND);
    assert_eq!(choice.enter(), Some(SCREEN));

    choice.next_window(true);
    assert_eq!((choice.frame(), choice.window()), (DIALOG, Some(0)));
    choice.next_window(true);
    choice.next_window(true);
    assert_eq!(choice.frame(), DIALOG, "round");
    choice.next_window(false);
    assert_eq!(choice.enter(), Some(EDITOR));
}

/// A corner set with the keys can be finished with the mouse.
#[test]
fn the_hand_takes_over_from_the_keys() {
    let mut choice = choice();
    choice.step(0, 0);
    assert_eq!(choice.enter(), None);
    choice.move_to(at(540, 340), LOOSE);
    assert_eq!(choice.frame(), Frame::new(500, 300, 41, 41));
    choice.press();
    assert_eq!(choice.release(), Some(Frame::new(500, 300, 41, 41)));
}

/// Hyprland releases every button when a window appears, and says nothing of
/// the hand that still holds one.
#[test]
fn a_drag_cut_by_the_desktop_goes_on_until_a_click() {
    let mut choice = choice();
    choice.move_to(at(20, 20), LOOSE);
    choice.press();
    choice.move_to(at(60, 60), LOOSE);
    choice.go_on_alone();
    assert_eq!(choice.release(), None, "the button is no longer known");
    choice.move_to(at(119, 69), LOOSE);
    assert_eq!(choice.frame(), Frame::new(20, 20, 100, 50));
    choice.press();
    assert_eq!(choice.release(), Some(Frame::new(20, 20, 100, 50)));
}

/// The stroke is cut when the hand has hardly left: a second click there is not
/// a region of one pixel.
#[test]
fn a_click_back_where_the_stroke_was_cut_takes_the_window() {
    let mut choice = choice();
    choice.move_to(at(350, 250), HAND);
    choice.press();
    choice.go_on_alone();
    assert_eq!(
        choice.release(),
        Some(DIALOG),
        "a click has nothing to go on"
    );

    choice.press();
    choice.move_to(at(360, 250), HAND);
    choice.go_on_alone();
    assert!(choice.is_drawing());
    choice.move_to(at(351, 250), HAND);
    assert_eq!((choice.frame(), choice.window()), (DIALOG, Some(0)));
    choice.press();
    assert_eq!(choice.release(), Some(DIALOG));

    // Escape lets go of it, wherever the hand is.
    choice.press();
    choice.move_to(at(360, 250), HAND);
    choice.go_on_alone();
    choice.move_to(at(350, 250), HAND);
    assert!(choice.cancel());

    // The keys are exact: two pixels are two pixels.
    choice.press();
    choice.move_to(at(360, 250), HAND);
    choice.go_on_alone();
    choice.move_to(at(350, 250), HAND);
    choice.step(1, 0);
    assert_eq!(choice.enter(), Some(Frame::new(350, 250, 2, 1)));
}

#[test]
fn a_size_typed_after_the_first_corner_starts_there() {
    let sized = |from: Pixel, steps: &[(i32, i32)]| {
        let mut choice = choice();
        choice.move_to(from, LOOSE);
        choice.space();
        for (x, y) in steps {
            choice.step(*x, *y);
        }
        choice.set_shape(Shape::Size(101, 50));
        choice
    };
    for (from, step, expected) in [
        ((200, 150), (1, 0), (200, 150)),
        // Towards the other side, the corner is the last pixel.
        ((200, 150), (-1, -1), (100, 101)),
        // Whole, as near as the edge allows.
        ((950, 590), (1, 1), (899, 550)),
        ((30, 20), (-1, -1), (0, 0)),
    ] {
        let mut choice = sized(at(from.0, from.1), &[step]);
        let frame = Frame::new(expected.0, expected.1, 101, 50);
        assert_eq!(choice.frame(), frame, "{from:?} {step:?}");
        assert!(!choice.is_drawing() && choice.window().is_none());
        assert_eq!(choice.enter(), Some(frame));
    }

    // The arrows move it now, at once.
    let mut choice = sized(at(200, 150), &[(1, 0)]);
    choice.step(-10, 1);
    assert_eq!(choice.space(), Some(Frame::new(190, 151, 101, 50)));

    // Proportions and nothing at all leave the corner where it is.
    let mut choice = choice_from(at(200, 150));
    choice.set_shape(Shape::Ratio(2, 1));
    choice.step(99, 0);
    assert_eq!(choice.frame(), Frame::new(200, 150, 100, 50));
    choice.set_shape(Shape::Free);
    assert_eq!(choice.enter(), Some(Frame::new(200, 150, 100, 1)));
}

fn choice_from(corner: Pixel) -> Choice {
    let mut choice = choice();
    choice.move_to(corner, LOOSE);
    choice.space();
    choice
}

#[test]
fn a_size_typed_during_a_drag_is_the_one_that_is_kept() {
    let mut choice = choice();
    choice.move_to(at(200, 150), LOOSE);
    choice.press();
    choice.move_to(at(260, 170), LOOSE);
    choice.set_shape(Shape::Size(100, 50));
    assert_eq!(choice.frame(), Frame::new(200, 150, 100, 50));
    // The hand moves the frame from where it is, and so do the arrows.
    choice.move_to(at(270, 165), LOOSE);
    assert_eq!(choice.frame(), Frame::new(210, 145, 100, 50));
    choice.step(1, 0);
    assert!(!choice.is_drawing());
    assert_eq!(choice.release(), Some(Frame::new(211, 145, 100, 50)));
}

#[test]
fn space_moves_the_region_and_arrows_its_corner_during_a_drag() {
    let mut choice = choice();
    choice.move_to(at(200, 100), LOOSE);
    choice.press();
    choice.move_to(at(299, 149), LOOSE);
    assert_eq!(choice.space(), None);
    choice.move_to(at(309, 169), LOOSE);
    assert_eq!(choice.frame(), Frame::new(210, 120, 100, 50));
    // It stops at the edge, whole.
    choice.move_to(at(2000, 169), LOOSE);
    assert_eq!(choice.frame(), Frame::new(900, 120, 100, 50));
    choice.put_down();
    choice.move_to(at(1990, 171), LOOSE);
    assert_eq!(
        choice.frame(),
        Frame::new(900, 120, 90, 52),
        "the corner goes on from where it is"
    );
    choice.step(-1, 0);
    choice.step(-1, 0);
    assert_eq!(choice.frame(), Frame::new(900, 120, 88, 52));
    choice.move_to(at(1990, 172), LOOSE);
    assert_eq!(choice.frame(), Frame::new(900, 120, 88, 53), "it is kept");
    assert_eq!(choice.release(), Some(Frame::new(900, 120, 88, 53)));

    // Nothing of it stays for the next drag.
    let next = drag(&mut choice, at(10, 10), at(19, 19), LOOSE);
    assert_eq!(next, Some(Frame::new(10, 10, 10, 10)));
}

#[test]
fn a_typed_size_follows_the_pointer_and_sticks_to_edges() {
    let mut choice = choice();
    choice.set_shape(Shape::Size(200, 100));
    assert_eq!(choice.frame(), Frame::new(400, 250, 200, 100), "centred");
    choice.move_to(at(800, 80), HAND);
    assert_eq!(choice.frame(), Frame::new(700, 30, 200, 100));
    choice.move_to(at(203, 148), HAND);
    assert_eq!(choice.frame(), Frame::new(100, 100, 200, 100));
    choice.move_to(at(990, 590), HAND);
    assert_eq!(choice.frame(), Frame::new(800, 500, 200, 100), "whole");
    choice.press();
    choice.move_to(at(900, 560), HAND);
    assert!(!choice.is_drawing());
    assert_eq!(choice.release(), Some(Frame::new(800, 500, 200, 100)));

    choice.set_shape(Shape::Ratio(2, 1));
    let kept = drag(&mut choice, at(10, 10), at(109, 11), HAND);
    assert_eq!(kept, Some(Frame::new(10, 10, 100, 50)));
}

#[test]
fn a_region_goes_across_two_screens() {
    let mut choice = wide();
    assert_eq!(choice.enter(), Some(Frame::new(1000, 0, 1000, 800)));
    let kept = drag(&mut choice, at(900, 100), at(1199, 699), HAND);
    assert_eq!(kept, Some(Frame::new(900, 100, 300, 600)));

    // With the keys alone, and each screen can be lit.
    choice.light_screen(1).unwrap();
    assert_eq!(choice.enter(), Some(SCREEN));
    assert!(choice.light_screen(2).is_none());
    choice.move_to(at(1005, 50), HAND);
    choice.space();
    choice.step(-10, 0);
    assert_eq!(choice.space(), Some(Frame::new(995, 50, 11, 1)));

    // The line between the screens attracts too.
    let kept = drag(&mut choice, at(1003, 10), at(1500, 300), HAND);
    assert_eq!(kept, Some(Frame::new(1000, 10, 501, 291)));
}
