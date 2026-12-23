//! A region that is captured again and again while the user scrolls what is in
//! it.
//!
//! There is no window meanwhile: the keyboard and the pointer stay with the page.
//! The corners of the viewfinder are around the region, and a card beside it shows
//! the strip and has two buttons. Nothing is ever drawn inside the region, or it
//! would be in the picture. The same command again ends it too, and is the only way
//! when there is no room for the card.

use crate::capture_lock;
use crate::cli::SCROLL;
use crate::engine::capture::{CaptureError, Live};
use crate::engine::geometry::Frame;
use crate::engine::render::aim::Glass;
use crate::engine::render::guide::{BAR, CARD, Drawn, Guide, Usual};
use crate::engine::scroll::{Missing, Step, Strip};
use crate::i18n::{t, t_with};
use crate::layer::{Corners, Layers, Marks, Place, Seen, Spec, Sticker, Touch};
use crate::screens::places::Places;
use crate::shortcuts;
use crate::trace;
use crate::ui::Look;
use iced::{Point, Rectangle, Size, Vector};
use image::RgbaImage;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// From one picture to the next: 20 in a second at most.
const PACE: Duration = Duration::from_millis(50);
/// The window of the choice, which fades out on some desktops, must not be in the
/// first picture.
const LEAVING: Duration = Duration::from_millis(450);
/// For so many pictures, the page can be on its way: it is not lost yet.
const PATIENCE: u32 = 4;
/// From the region, and from the sides of the screen, to the card, in points.
const APART: f32 = 18.0;

/// A screen, for the card.
#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    pub name: String,
    /// In points.
    pub size: Size,
    /// Pixels in a point.
    pub scale: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// What is captured, in the pixels of the first monitor.
    pub region: Frame,
    /// The one of the region is the first.
    pub monitors: Vec<Monitor>,
}

/// What came out.
pub struct Scrolled {
    pub picture: RgbaImage,
    /// Nothing for a whole page.
    pub missing: Vec<Missing>,
}

/// Where the card goes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Spot {
    /// On the screen of the region, in this room.
    Beside(Rectangle),
    /// The same over the region, before the start.
    Middle,
    /// On another one.
    On(usize),
    Nowhere,
}

/// What the user wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wish {
    GoOn,
    Done,
    Cancel,
    /// Not to cancel after all.
    Keep,
}

impl Plan {
    fn region_in_points(&self) -> Rectangle {
        self.region.to_rectangle() * (1.0 / self.monitors[0].scale)
    }

    /// The first side with enough room for a card whose text is `zoom` times as
    /// large as usual. A card that stands shows the strip, so it comes first.
    fn spot(&self, zoom: f32) -> Spot {
        let screen = Rectangle::with_size(self.monitors[0].size).shrink(APART);
        let region = self.region_in_points();
        let (right, bottom) = (region.x + region.width, region.y + region.height);
        let between = |x: f32, y: f32, right: f32, bottom: f32| {
            let size = Size::new((right - x).max(0.0), (bottom - y).max(0.0));
            Rectangle::new(Point::new(x, y), size)
        };
        let (end_x, end_y) = (screen.x + screen.width, screen.y + screen.height);
        let beside = [
            between(right + APART, screen.y, end_x, end_y),
            between(screen.x, screen.y, region.x - APART, end_y),
        ];
        let along = [
            between(screen.x, bottom + APART, end_x, end_y),
            between(screen.x, screen.y, end_x, region.y - APART),
        ];
        let holds = |size: Size| {
            let size = size * zoom;
            move |room: &Rectangle| room.width >= size.width && room.height >= size.height
        };
        let standing = Size::new(CARD.width, CARD.height * 0.5);
        beside
            .into_iter()
            .chain(along)
            .find(holds(standing))
            .or_else(|| along.into_iter().find(holds(BAR)))
            .map(Spot::Beside)
            .unwrap_or(if self.monitors.len() > 1 {
                Spot::On(1)
            } else {
                Spot::Nowhere
            })
    }
}

/// Where a card of this size lies in its room: near the end of the region, where
/// the new lines come.
fn corner_in(room: Rectangle, card: Size, region: Rectangle) -> Point {
    let along = |wanted: f32, start: f32, length: f32, size: f32| {
        wanted
            .clamp(start, start + (length - size).max(0.0))
            .round()
    };
    let is_at_the_left = room.x + room.width <= region.x;
    let x = if is_at_the_left {
        room.x + room.width - card.width
    } else if room.x >= region.x + region.width {
        room.x
    } else {
        region.x + (region.width - card.width) / 2.0
    };
    let is_above = room.y + room.height <= region.y;
    let y = if is_above {
        room.y + room.height - card.height
    } else {
        region.y + region.height - card.height
    };
    Point::new(
        along(x, room.x, room.width, card.width),
        along(y, room.y, room.height, card.height),
    )
}

/// The corners and the card, over the screens.
struct Overlay {
    layers: Layers,
    seen: Receiver<Seen>,
    /// The sheets by their screens, and what is known of each: its size in points
    /// and its pixels in one.
    monitors: Vec<usize>,
    sizes: Vec<Option<(Size, f32)>>,
    /// Where the pointer is.
    pointer: Option<(usize, Point)>,
    /// The sheet of the card, and its buttons in points, with what they mean.
    card: Option<(usize, [(Rectangle, Wish); 2])>,
    look: Look,
}

impl Overlay {
    /// `None` on a desktop that has no such thing.
    fn over(monitors: &[Monitor], shown: Vec<usize>, takes_keys: bool) -> Option<Self> {
        let (sender, seen) = mpsc::channel();
        let specs = shown.iter().map(|index| Spec {
            screen: Some(monitors[*index].name.clone()),
            place: Place::Screen,
            ground: None,
            marks: Marks::default(),
            touch: Touch::Only(Frame::default()),
            takes_keys,
        });
        let layers = Layers::open(specs.collect(), move |seen| {
            let _ = sender.send(seen);
        })?;
        Some(Self {
            layers,
            seen,
            sizes: vec![None; shown.len()],
            look: Look::current(monitors[shown[0]].size),
            monitors: shown,
            pointer: None,
            card: None,
        })
    }

    /// Waits until `end`, or until the user wants something.
    fn listen(&mut self, end: Instant) -> Wish {
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match self.seen.recv_timeout(left) {
                Ok(Seen::Sized(sheet, (width, height), scale)) => {
                    let size = Size::new(width as f32, height as f32);
                    self.sizes[sheet] = Some((size, scale as f32));
                }
                Ok(Seen::Moved(sheet, at)) => self.pointer = Some((sheet, at)),
                Ok(Seen::Pressed) => {
                    if let (Some((sheet, at)), Some((card, buttons))) = (self.pointer, self.card)
                        && sheet == card
                        && let Some((_, wish)) = buttons.iter().find(|(area, _)| area.contains(at))
                    {
                        return *wish;
                    }
                }
                Ok(Seen::Escape) => return Wish::Cancel,
                // The screen is gone: what is there is all there will be.
                Ok(Seen::Closed) => return Wish::Done,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return Wish::GoOn,
                Err(RecvTimeoutError::Disconnected) => {
                    std::thread::sleep(left);
                    return Wish::GoOn;
                }
            }
        }
    }

    /// Shows the corners around the region, and the card.
    fn show(&mut self, plan: &Plan, spot: Spot, guide: &Guide<'_>) {
        for (sheet, monitor) in self.monitors.iter().enumerate() {
            let Some(size) = self.sizes[sheet] else {
                continue;
            };
            let (marks, buttons) = marks(plan, spot, *monitor, size, &self.look, guide);
            if let Some([first, second]) = buttons {
                let wishes = match guide.usual {
                    Usual::First => [Wish::Done, Wish::Cancel],
                    Usual::Second => [Wish::Cancel, Wish::Keep],
                };
                self.card = Some((sheet, [(first, wishes[0]), (second, wishes[1])]));
                let whole = Frame::new(0, 0, size.0.width as u32, size.0.height as u32);
                let touch = Frame::covering(first.union(&second), whole);
                self.layers.touch(sheet, Touch::Only(touch));
            }
            self.layers.show(sheet, marks);
        }
    }
}

/// What is over a monitor of this size in points, with so many pixels in one, and
/// the two buttons in points.
fn marks(
    plan: &Plan,
    spot: Spot,
    monitor: usize,
    (size, pixels): (Size, f32),
    look: &Look,
    guide: &Guide<'_>,
) -> (Marks, Option<[Rectangle; 2]>) {
    let region = plan.region_in_points();
    let is_first = monitor == 0;
    let room = match spot {
        Spot::Beside(room) if is_first => Some(room),
        Spot::Middle => Some(Rectangle::with_size(size).shrink(3.0 * APART)),
        Spot::On(other) if other == monitor => Some(Rectangle::with_size(size).shrink(3.0 * APART)),
        _ => None,
    };
    let mut marks = Marks {
        corners: is_first.then(|| corners(region, size, look, pixels)),
        ..Marks::default()
    };
    let Some(room) = room else {
        return (marks, None);
    };
    let glass: Glass = look.in_pixels(pixels);
    let Drawn {
        picture,
        first,
        second,
    } = guide.draw(room.size(), &glass);
    let card = Size::new(picture.width() as f32, picture.height() as f32) * (1.0 / pixels);
    let corner = match spot {
        Spot::Beside(_) => corner_in(room, card, region),
        Spot::Middle => room.center() - Vector::new(card.width / 2.0, card.height / 2.0),
        // Where the photos lie in the editor.
        Spot::On(_) | Spot::Nowhere => Point::new(
            room.x + room.width - card.width,
            room.y + room.height - card.height,
        ),
    };
    marks.stickers.push(Sticker {
        x: (corner.x * pixels) as i32,
        y: (corner.y * pixels) as i32,
        picture: Arc::new(picture),
    });
    let buttons = [first, second].map(|button| button * (1.0 / pixels) + (corner - Point::ORIGIN));
    (marks, Some(buttons))
}

/// Around the region and outside of it, their dark line too.
fn corners(region: Rectangle, screen: Size, look: &Look, pixels: f32) -> Corners {
    let places = Places::new(screen, look);
    let width = 3.0 * places.unit.max(0.7);
    Corners {
        around: region.expand(width / 2.0 + 2.5) * pixels,
        arm: places.arm * pixels,
        width: width * pixels,
    }
}

/// Follows the page until the user has enough. `None` when it is given up.
pub fn run(plan: &Plan) -> Result<Option<Scrolled>, CaptureError> {
    // A press that came too late for something else.
    capture_lock::is_asked_to_stop();
    let zoom = Look::current(plan.monitors[0].size).in_pixels(1.0).scale;
    let spot = plan.spot(zoom);
    if spot == Spot::Nowhere && !may_start(plan) {
        return Ok(None);
    }
    let shown = match spot {
        Spot::Beside(_) => vec![0],
        Spot::On(other) => vec![0, other],
        Spot::Middle | Spot::Nowhere => Vec::new(),
    };
    let mut overlay = (!shown.is_empty())
        .then(|| Overlay::over(&plan.monitors, shown, false))
        .flatten();
    let ended = follow(plan, spot, overlay.as_mut());
    if let Some(overlay) = overlay {
        overlay.layers.leave();
    }
    ended
}

/// The command is there with its path: somebody who has not bound any key has no
/// other way to end.
fn how_to_end() -> String {
    let command = format!("{} {SCROLL}", shortcuts::program_in_shell());
    t_with("scroll_alone", &[("command", &command)])
}

fn before_the_start(sentence: &str) -> Guide<'_> {
    Guide {
        size: t("scroll_alone_title"),
        sentence,
        is_warning: false,
        first: t("scroll_begin"),
        second: t("scroll_cancel"),
        usual: Usual::First,
        strip: None,
    }
}

/// Nothing can be shown once it has started, so it is said before. False when the
/// user would rather not.
fn may_start(plan: &Plan) -> bool {
    let Some(mut overlay) = Overlay::over(&plan.monitors, vec![0], true) else {
        return true;
    };
    let mut wish = Wish::GoOn;
    let mut is_shown = false;
    while wish == Wish::GoOn {
        wish = overlay.listen(Instant::now() + PACE);
        if !is_shown && overlay.sizes[0].is_some() {
            overlay.show(plan, Spot::Middle, &before_the_start(&how_to_end()));
            is_shown = true;
        }
        if capture_lock::is_asked_to_stop() {
            wish = Wish::Cancel;
        }
    }
    overlay.layers.leave();
    wish == Wish::Done
}

/// What the card says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    Start,
    Going,
    Lost,
    Gap,
    /// Whether all of it can go: there is no way back.
    Sure,
}

impl Word {
    fn key(self) -> &'static str {
        match self {
            Self::Start => "scroll_start",
            Self::Going => "scroll_going",
            Self::Lost => "scroll_lost",
            Self::Gap => "scroll_gap",
            Self::Sure => "scroll_sure",
        }
    }
}

/// What `wish` comes to. A page that has grown is not given up by one press: the
/// question comes first, with the harmless answer under the pointer.
fn once_sure(wish: Wish, is_asked: &mut bool, has_grown: bool) -> Wish {
    match wish {
        Wish::Cancel if has_grown && !*is_asked => {
            *is_asked = true;
            Wish::GoOn
        }
        Wish::Keep => {
            *is_asked = false;
            Wish::GoOn
        }
        wish => wish,
    }
}

fn follow(
    plan: &Plan,
    spot: Spot,
    mut overlay: Option<&mut Overlay>,
) -> Result<Option<Scrolled>, CaptureError> {
    let wait = |end: Instant, overlay: &mut Option<&mut Overlay>| {
        let wish = match overlay {
            Some(overlay) => overlay.listen(end),
            None => {
                std::thread::sleep(end.saturating_duration_since(Instant::now()));
                Wish::GoOn
            }
        };
        if capture_lock::is_asked_to_stop() {
            Wish::Done
        } else {
            wish
        }
    };
    let start = Instant::now() + LEAVING;
    let mut wish = Wish::GoOn;
    while wish == Wish::GoOn && Instant::now() < start {
        wish = wait(start.min(Instant::now() + PACE), &mut overlay);
    }
    if wish == Wish::Cancel {
        return Ok(None);
    }
    let mut live = Live::of(&plan.monitors[0].name, plan.region);
    let mut strip = Strip::new(live.next()?);
    let (first, mut is_asked) = (strip.size(), false);
    let (mut lost, mut word) = (0, Word::Start);
    let mut shown = None;
    let mut cut_short = None;
    let mut count = 1;
    trace::mark("the page is followed");
    while wish == Wish::GoOn {
        let said = if is_asked { Word::Sure } else { word };
        let now = (said, strip.size(), strip.gaps());
        let has_sizes = |overlay: &&mut Overlay| overlay.sizes.iter().all(Option::is_some);
        if let Some(overlay) = overlay.as_deref_mut().filter(has_sizes)
            && shown != Some(now)
        {
            with_guide(&strip, said, |guide| overlay.show(plan, spot, guide));
            shown = Some(now);
        }
        let next = Instant::now() + PACE;
        let step = match live.next() {
            Ok(picture) => {
                count += 1;
                strip.push(picture)
            }
            Err(error) => {
                tracing::warn!("the strip has ended: {error:?}");
                cut_short = Some(Missing::Screen);
                break;
            }
        };
        lost = if step == Step::Lost { lost + 1 } else { 0 };
        word = match step {
            _ if lost >= PATIENCE => Word::Lost,
            Step::Lost => word,
            _ if strip.gaps() > 0 => Word::Gap,
            Step::Still if word == Word::Lost => Word::Going,
            Step::Still => word,
            _ => Word::Going,
        };
        if step == Step::Full {
            cut_short = Some(Missing::Rest);
            break;
        }
        wish = once_sure(
            wait(next, &mut overlay),
            &mut is_asked,
            strip.size() != first,
        );
    }
    trace::mark(&format!("it was seen {count} times"));
    if wish == Wish::Cancel {
        return Ok(None);
    }
    let gaps = (strip.gaps() > 0).then_some(Missing::Gaps);
    Ok(Some(Scrolled {
        missing: cut_short.into_iter().chain(gaps).collect(),
        picture: strip.finish(),
    }))
}

/// Gives `show` what the card has to say.
fn with_guide<T>(strip: &Strip, word: Word, show: impl FnOnce(&Guide<'_>) -> T) -> T {
    let (width, height) = strip.size();
    let size = [
        ("width", &*width.to_string()),
        ("height", &*height.to_string()),
    ];
    let (first, second, usual) = match word {
        Word::Sure => ("scroll_drop", "scroll_keep", Usual::Second),
        _ => ("scroll_done", "scroll_cancel", Usual::First),
    };
    show(&Guide {
        size: &t_with("size", &size),
        sentence: t(word.key()),
        is_warning: matches!(word, Word::Lost | Word::Gap),
        first: t(first),
        second: t(second),
        usual,
        strip: Some(&|width, height| strip.small(width, height)),
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::app::tests::with_globals;

    fn monitor(name: &str, width: f32, height: f32, scale: f32) -> Monitor {
        Monitor {
            name: name.to_string(),
            size: Size::new(width, height),
            scale,
        }
    }

    fn plan(region: Frame, monitors: Vec<Monitor>) -> Plan {
        Plan { region, monitors }
    }

    /// The card is never in the picture, whatever the region.
    #[test]
    fn a_card_has_its_place_beside_the_region_or_none() {
        with_globals(|| {
            for scale in [1.0, 1.5, 2.0] {
                let screen = monitor("A", 2560.0 / scale, 1440.0 / scale, scale);
                for (x, y) in (0..12).flat_map(|x| (0..8).map(move |y| (x * 200, y * 170))) {
                    for (width, height) in [(700, 500), (2560, 1440), (300, 1440)] {
                        let region = Frame::new(x, y, width.min(2560 - x), height.min(1440 - y));
                        let plan = plan(region, vec![screen.clone()]);
                        let area = plan.region_in_points();
                        let Spot::Beside(room) = plan.spot(1.0) else {
                            continue;
                        };
                        assert!(room.intersection(&area).is_none(), "{region:?} {room:?}");
                        let size = Size::new(CARD.width.min(room.width), room.height.min(200.0));
                        let card = Rectangle::new(corner_in(room, size, area), size);
                        assert!(card.is_within(&room.expand(1.0)), "{region:?} {card:?}");
                    }
                }
            }
        });
    }

    #[test]
    fn the_card_goes_to_the_other_screen_when_the_region_takes_all_the_room() {
        let (one, two) = (
            monitor("A", 1920.0, 1080.0, 1.0),
            monitor("B", 1280.0, 720.0, 2.0),
        );
        let whole = Frame::new(0, 0, 1920, 1080);
        let both = plan(whole, vec![one.clone(), two]);
        assert_eq!(both.spot(1.0), Spot::On(1));
        assert_eq!(plan(whole, vec![one.clone()]).spot(1.0), Spot::Nowhere);
        // A window with only a little above it: the card lies there.
        let low = plan(Frame::new(0, 100, 1920, 980), vec![one.clone()]);
        assert!(matches!(low.spot(1.0), Spot::Beside(room) if room.height < 90.0));
        // Larger letters need more.
        assert_eq!(low.spot(1.6), Spot::Nowhere);
        // Beside a page, at its right first.
        let page = plan(Frame::new(400, 0, 900, 1080), vec![one]);
        assert!(matches!(page.spot(1.0), Spot::Beside(room) if room.x > 1300.0));
    }

    /// The screen while it scrolls, over this picture of it, for the pictures to
    /// look at.
    pub fn seen(plan: &Plan, monitor: usize, strip: Option<&Strip>, word: Word) -> Marks {
        let screen = &plan.monitors[monitor];
        let look = Look::current(plan.monitors[0].size);
        let size = (screen.size, screen.scale);
        let zoom = look.in_pixels(1.0).scale;
        let marks = |spot, guide: &Guide<'_>| marks(plan, spot, monitor, size, &look, guide).0;
        match strip {
            Some(strip) => with_guide(strip, word, |guide| marks(plan.spot(zoom), guide)),
            None => {
                let command = "/home/ada/.local/share/colony/apps/Photogenic/photogenic scroll";
                let said = t_with("scroll_alone", &[("command", command)]);
                marks(Spot::Middle, &before_the_start(&said))
            }
        }
    }

    /// A double click on Cancel changes nothing.
    #[test]
    fn a_page_is_given_up_after_a_question() {
        let mut is_asked = false;
        assert_eq!(once_sure(Wish::Cancel, &mut is_asked, true), Wish::GoOn);
        assert!(is_asked);
        assert_eq!(once_sure(Wish::Keep, &mut is_asked, true), Wish::GoOn);
        assert!(!is_asked);
        once_sure(Wish::Cancel, &mut is_asked, true);
        assert_eq!(once_sure(Wish::GoOn, &mut is_asked, true), Wish::GoOn);
        assert!(is_asked, "it waits for an answer");
        assert_eq!(once_sure(Wish::Cancel, &mut is_asked, true), Wish::Cancel);
        // Nothing would be lost.
        let mut is_asked = false;
        assert_eq!(once_sure(Wish::Cancel, &mut is_asked, false), Wish::Cancel);
    }

    /// Not even their dark line.
    #[test]
    fn the_corners_are_outside_of_the_region() {
        with_globals(|| {
            for (scale, pixels) in [(1.0, 1.0), (1.5, 2.0), (2.0, 2.0)] {
                let size = Size::new(900.0, 700.0);
                let plan = plan(
                    Frame::new(211, 97, 603, 411),
                    vec![monitor("A", 900.0, 700.0, scale)],
                );
                let region = plan.region_in_points();
                let marks = Marks {
                    corners: Some(corners(region, size, &Look::current(size), pixels)),
                    ..Marks::default()
                };
                let width = (size.width * pixels) as u32;
                let whole = Frame::new(0, 0, width, (size.height * pixels) as u32);
                let picture = crate::layer::paint(None, width, &marks, 0..whole.height);
                let inside = Frame::covering(region * pixels, whole);
                let is_drawn = |x: u32, y: u32| picture[((y * width + x) * 4 + 3) as usize] > 0;
                let mut drawn = 0;
                for (x, y) in (0..whole.height).flat_map(|y| (0..width).map(move |x| (x, y))) {
                    drawn += u32::from(is_drawn(x, y));
                    assert!(!(is_drawn(x, y) && inside.contains(x, y)), "{x}, {y}");
                }
                assert!(drawn > 500, "the corners can be seen: {drawn}");
            }
        });
    }

    /// Follows the region of a fake desktop, in a process of its own.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "started by the test below, on a fake desktop"]
    fn follow_here() {
        let plan = plan(REGION, vec![monitor("A", 700.0, 320.0, 1.0)]);
        let strip = run(&plan).unwrap().expect("a strip");
        assert_eq!(strip.missing, []);
        let file = std::env::var_os("PHOTOGENIC_STRIP").unwrap();
        strip.picture.save(file).unwrap();
    }

    #[cfg(target_os = "linux")]
    const REGION: Frame = Frame::new(60, 40, 300, 240);

    /// The page moves on the screen, and the same command again ends it.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_page_is_followed_on_the_screen_until_the_command_comes_again() {
        use crate::fake_desktop::{Clipboard, DISPLAY, Event, FakeDesktop, FakeScreen};
        use crate::preferences::tests::Folder;
        use image::Rgba;
        use image::imageops::{crop_imm, replace};

        let page = RgbaImage::from_fn(300, 900, |x, y| {
            // Lines of letters, each its own.
            let letter = (x / 6 + 1) * (y / 14 + 3) * 26_543 % 1009;
            let is_ink = y % 14 < 9 && x % 6 < 4 && letter % 7 < 3;
            Rgba(if is_ink {
                [40, 40, 60, 255]
            } else {
                [250, 250, 250, 255]
            })
        });
        let screen = |top: u32| {
            let mut screen = RgbaImage::from_pixel(700, 320, Rgba([70, 90, 120, 255]));
            let part = crop_imm(&page, 0, top, REGION.width, REGION.height).to_image();
            replace(&mut screen, &part, REGION.x.into(), REGION.y.into());
            screen
        };
        let folder = Folder::new("follow");
        let monitor = FakeScreen {
            name: "A",
            frame: screen(0),
            transform: wayland_server::protocol::wl_output::Transform::Normal,
            x: 0,
            y: 0,
            width: 700,
            height: 320,
            is_stuck: false,
        };
        let desktop = FakeDesktop::start(&folder.0, vec![monitor], Clipboard::Empty);
        let file = folder.0.join("strip.png");
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "--nocapture"])
            .arg("scrolling::tests::follow_here")
            .env("XDG_RUNTIME_DIR", &desktop.runtime)
            .env("WAYLAND_DISPLAY", DISPLAY)
            .env("PHOTOGENIC_STRIP", &file)
            .spawn()
            .unwrap();
        let captures = || {
            let state = desktop.state.lock().unwrap();
            state
                .events
                .iter()
                .filter(|event| **event == Event::Captured)
                .count()
        };
        // Each place is seen at least once: the picture after the next one was
        // asked for after the change.
        let wait_for_two_more = || {
            let start = (Instant::now(), captures());
            while captures() < start.1 + 2 {
                assert!(start.0.elapsed() < Duration::from_secs(20), "no picture");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        wait_for_two_more();
        let start = (Instant::now(), captures());
        for top in [60, 150, 90, 210, 330, 420] {
            desktop.show(0, screen(top));
            wait_for_two_more();
        }
        let pace = start.0.elapsed().as_secs_f32() / (captures() - start.1) as f32;
        assert!(pace > 0.045, "twenty pictures in a second at most: {pace}");
        std::fs::write(desktop.runtime.join("photogenic-capture.stop"), "").unwrap();
        assert!(child.wait().unwrap().success());
        let strip = image::open(file).unwrap().into_rgba8();
        assert_eq!(strip.dimensions(), (300, 420 + 240));
        assert!(strip == crop_imm(&page, 0, 0, 300, 660).to_image());
        // The corners and the card were shown, then taken away.
        let events = desktop.state.lock().unwrap().events.clone();
        assert!(events.contains(&Event::Laid(700, 320)));
    }
}
