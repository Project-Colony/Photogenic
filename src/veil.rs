//! The frozen screens, shown before the window of iced is there and beside it.
//!
//! A window takes a quarter of a second to come. The picture of the screen is
//! there long before: it is laid over the desktop at once, so that nothing
//! moves any more, and leaves when the window shows the same thing. The other
//! screens keep theirs as long as the user chooses, for a region can go from
//! one to the next.

use crate::app::choosing::Choosing;
use crate::engine::capture::Capture;
use crate::layer::{Corners, Layers, Marks, Place, Seen, Spec, Touch};
use crate::screens::places::Places;
use crate::ui::Look;
use iced::futures::channel::mpsc::{UnboundedReceiver, unbounded};
use iced::time::{Duration, Instant};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The screen where the window opens comes first in a capture.
const WINDOW: usize = 0;
/// A desktop can make a new window appear little by little. The picture above
/// hides that.
const SETTLING: Duration = Duration::from_millis(200);

pub struct Veil {
    layers: Layers,
    /// How many screens have a sheet.
    screens: usize,
    /// The screen of the window, and whether its sheet still stands for it.
    window: usize,
    is_over_the_window: bool,
    /// When the window drew its first picture.
    since: Option<Instant>,
    marks: Vec<Marks>,
    /// How many things have happened on the sheets that were not taken yet.
    waiting: Arc<AtomicUsize>,
}

impl Veil {
    /// Covers the screen in use, or all of them when the user has to choose.
    /// The second part is what happens on the sheets. `None` on a desktop that
    /// has no such thing.
    pub fn over(capture: &Capture, is_choice: bool) -> Option<(Self, UnboundedReceiver<Seen>)> {
        let screens = if is_choice { capture.screens.len() } else { 1 };
        let marks: Vec<_> = capture.screens[..screens]
            .iter()
            .enumerate()
            .map(|(index, screen)| {
                let points = screen.place.size();
                let places = Places::new(points, &Look::current(points));
                let is_first = is_choice && index == WINDOW;
                Marks {
                    // The answer to the key, before the pointer has moved.
                    corners: is_first.then(|| Corners {
                        around: places.inside * screen.scale,
                        arm: places.arm * screen.scale,
                        width: 3.0 * places.unit.max(0.7) * screen.scale,
                    }),
                    ..Marks::default()
                }
            })
            .collect();
        let specs = capture.screens.iter().zip(&marks);
        let specs = specs.map(|(screen, marks)| Spec {
            screen: Some(screen.name.clone()),
            place: Place::Screen,
            ground: Some(screen.picture.clone()),
            marks: marks.clone(),
            touch: Touch::Everything,
            // Hyprland would give them back to the window from before once this sheet
            // leaves, and not to the one of Photogenic.
            takes_keys: false,
        });
        let (sender, seen) = unbounded();
        let waiting = Arc::new(AtomicUsize::new(0));
        let counted = waiting.clone();
        let layers = Layers::open(specs.collect(), move |seen| {
            counted.fetch_add(1, Ordering::Relaxed);
            // Nobody listens any more once the window is closed.
            let _ = sender.unbounded_send(seen);
        })?;
        let veil = Self {
            layers,
            screens,
            window: WINDOW,
            is_over_the_window: true,
            since: None,
            marks,
            waiting,
        };
        Some((veil, seen))
    }

    /// To ask once for each thing that has happened: whether there is another one
    /// behind it.
    pub fn has_more(&self) -> bool {
        self.waiting.fetch_sub(1, Ordering::Relaxed) > 1
    }

    /// The same marks on every sheet as in the window.
    pub fn follow(&mut self, choosing: &Choosing) {
        let first = usize::from(!self.is_over_the_window);
        for screen in first..self.screens {
            let marks = choosing.marks(screen);
            if marks != self.marks[screen] {
                self.layers.show(screen, marks.clone());
                self.marks[screen] = marks;
            }
        }
    }

    /// The window has drawn itself. Its sheet leaves a moment later, but not
    /// from under a button that is held: the desktop would lose the rest of
    /// the movement.
    pub fn uncover(&mut self, now: Instant, is_held: bool) {
        let since = *self.since.get_or_insert(now);
        if self.is_over_the_window && !is_held && now.duration_since(since) >= SETTLING {
            self.layers.lift(self.window);
            self.is_over_the_window = false;
        }
    }

    /// The choice is over. Only one sheet stays, for the window that comes to
    /// this screen: the one that is there, or a new one.
    pub fn stay_on(&mut self, screen: usize) {
        if screen != self.window {
            (self.window, self.is_over_the_window, self.since) = (screen, true, None);
        }
        for other in (0..self.screens).filter(|other| *other != screen) {
            self.layers.lift(other);
        }
    }

    pub fn is_over_the_window(&self) -> bool {
        self.is_over_the_window
    }
}
