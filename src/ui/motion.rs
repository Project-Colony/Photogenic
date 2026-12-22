//! Movements of the window. All of them are immediate when the user asks for
//! reduced motion.

use colony_ui::effects_enabled;
use iced::Rectangle;
use iced::time::{Duration, Instant};

/// What can be somewhere between two values.
pub trait Between: Copy + PartialEq {
    fn between(from: Self, to: Self, share: f32) -> Self;
}

impl Between for f32 {
    fn between(from: Self, to: Self, share: f32) -> Self {
        from + (to - from) * share
    }
}

impl Between for Rectangle {
    fn between(from: Self, to: Self, share: f32) -> Self {
        let along = |from, to| f32::between(from, to, share);
        Self {
            x: along(from.x, to.x),
            y: along(from.y, to.y),
            width: along(from.width, to.width),
            height: along(from.height, to.height),
        }
    }
}

/// A value that goes to its next one without a jump.
#[derive(Debug, Clone, Copy)]
pub struct Glide<T> {
    from: T,
    to: T,
    since: Option<Instant>,
    duration: Duration,
}

impl<T: Between> Glide<T> {
    pub const fn new(value: T, duration: Duration) -> Self {
        Self {
            from: value,
            to: value,
            since: None,
            duration,
        }
    }

    pub fn go(&mut self, to: T, now: Instant) {
        if self.to != to {
            self.from = self.value(now);
            self.to = to;
            self.since = effects_enabled().then_some(now);
        }
    }

    /// Goes there at once: for what follows the hand.
    pub fn jump(&mut self, to: T) {
        self.from = to;
        self.to = to;
        self.since = None;
    }

    pub fn target(&self) -> T {
        self.to
    }

    pub fn value(&self, now: Instant) -> T {
        let Some(since) = self.since else {
            return self.to;
        };
        let time = now.saturating_duration_since(since).as_secs_f32();
        let share = time / self.duration.as_secs_f32();
        if share >= 1.0 {
            return self.to;
        }
        // Quick at first, then slower.
        T::between(self.from, self.to, 1.0 - (1.0 - share).powi(3))
    }

    pub fn is_moving(&self, now: Instant) -> bool {
        self.since
            .is_some_and(|since| now.saturating_duration_since(since) < self.duration)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::with_globals;

    #[test]
    fn a_glide_turns_back_from_where_it_is() {
        with_globals(|| {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut glide = Glide::new(0.0, Duration::from_millis(100));
            glide.go(1.0, start);
            let half = glide.value(at(50));
            assert!((0.5..1.0).contains(&half));

            glide.go(0.0, at(50));
            assert_eq!(glide.value(at(50)), half);
            assert_eq!(glide.value(at(200)), 0.0);
            assert!(!glide.is_moving(at(200)));

            colony_ui::motion::set_reduced_motion(true);
            glide.go(1.0, at(300));
            assert_eq!(glide.value(at(300)), 1.0);
            assert!(!glide.is_moving(at(300)));
        });
    }
}
