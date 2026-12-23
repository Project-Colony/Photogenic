//! `PHOTOGENIC_TRACE=1` prints when each stage of a capture ends, to find what
//! makes it slow.

use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

struct Trace {
    start: Instant,
    last: Mutex<Instant>,
}

static TRACE: OnceLock<Option<Trace>> = OnceLock::new();

/// To call first of all: the times are counted from here.
pub fn start() {
    let wanted = std::env::var_os("PHOTOGENIC_TRACE").is_some_and(|value| value != "0");
    let now = Instant::now();
    let _ = TRACE.set(wanted.then(|| Trace {
        start: now,
        last: Mutex::new(now),
    }));
}

/// Says that `stage` has ended: how long after the start, and after the stage
/// before it, whatever the thread.
pub fn mark(stage: &str) {
    let Some(Some(trace)) = TRACE.get() else {
        return;
    };
    let now = Instant::now();
    let mut last = trace.last.lock().unwrap_or_else(PoisonError::into_inner);
    let milliseconds = |from: Instant| now.saturating_duration_since(from).as_secs_f64() * 1000.0;
    eprintln!(
        "{:>8.1} ms {:>+8.1}  {stage}",
        milliseconds(trace.start),
        milliseconds(*last)
    );
    *last = now;
}
