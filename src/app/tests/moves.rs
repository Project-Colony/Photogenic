//! A mouse that sends a thousand moves a second, to a window that is late.

use super::*;

const MANY: usize = 2000;

fn moved(x: f32, y: f32) -> Event {
    let position = Point::new(x, y);
    Event::Mouse(mouse::Event::CursorMoved { position })
}

/// Places of a half circle, from the left to the right.
fn arch(from: Point, to: Point) -> impl Iterator<Item = Point> {
    (0..=MANY).map(move |step| {
        let turned = std::f32::consts::PI * step as f32 / MANY as f32;
        let (middle, half) = ((from.x + to.x) / 2.0, (to.x - from.x) / 2.0);
        Point::new(middle - half * turned.cos(), from.y - half * turned.sin())
    })
}

fn pressed(key: Named) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(key),
        modified_key: Key::Named(key),
        physical_key: Physical::Code(Code::F24),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: None,
        repeat: false,
    })
}

const LEFT: mouse::Button = mouse::Button::Left;

#[test]
fn a_key_after_two_thousand_moves_is_never_lost() {
    with_globals(|| {
        let folder = Folder::new("app-moves-key");
        let moves = |y: f32| (0..MANY).map(move |x| moved(200.0 + x as f32 / 4.0, y));

        // While choosing, without a button and in the middle of a region.
        let mut bench = choosing(&folder);
        let before = bench.app.settles;
        let events: Vec<_> = moves(200.0).chain([pressed(Named::Escape)]).collect();
        bench.send_all(&events);
        assert!(bench.has_ended, "Escape has closed the capture");
        let settles = bench.app.settles - before;
        assert!(settles <= 4, "{settles} pictures were made for one");

        let mut bench = choosing(&folder);
        bench.point_at(200.0, 200.0);
        let press = Event::Mouse(mouse::Event::ButtonPressed(LEFT));
        let events: Vec<_> = [press].into_iter().chain(moves(400.0)).collect();
        bench.send_all(&events);
        bench.send_all(&[pressed(Named::Escape)]);
        assert!(!bench.has_ended, "the first Escape lets go of the region");
        bench.send_all(&[pressed(Named::Escape)]);
        assert!(bench.has_ended);

        // On the table of the photos, with the wheel.
        let mut bench = choosing(&folder);
        bench.point_at(500.0, 300.0);
        let turn = Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Lines { x: 0.0, y: -0.1 },
        });
        let events: Vec<_> = vec![turn; MANY];
        bench.send_all(&events);
        bench.send_all(&[pressed(Named::Enter)]);
        assert!(bench.app.desk().is_some(), "Enter has kept the screen");
    });
}

#[test]
fn a_stroke_of_two_thousand_moves_is_drawn_once_and_keeps_its_curve() {
    with_globals(|| {
        let folder = Folder::new("app-moves-stroke");
        let mut bench = editing(&folder);
        bench.tool(Tool::Arrow);
        let (from, to) = (Point::new(300.0, 400.0), Point::new(700.0, 400.0));
        bench.point_at(from.x, from.y);
        let before = bench.app.settles;
        let press = Event::Mouse(mouse::Event::ButtonPressed(LEFT));
        let release = Event::Mouse(mouse::Event::ButtonReleased(LEFT));
        let path = arch(from, to).map(|at| moved(at.x, at.y));
        let events: Vec<_> = [press].into_iter().chain(path).chain([release]).collect();
        bench.cursor = mouse::Cursor::Available(from);
        bench.send_all(&events);
        let settles = bench.app.settles - before;
        assert!(settles <= 6, "{settles} pictures were made for one");

        let [object] = bench.objects() else {
            panic!("{:?}", bench.objects());
        };
        // The hand went 200 points above the line between the two ends.
        let bounds = object.bounds(1.0);
        assert!(bounds.height > 120.0, "{bounds:?} has lost its curve");
        bench.command("z");
        assert!(bench.objects().is_empty(), "one step to undo");
    });
}
