//! Slow work away from the window.

use iced::futures::channel::oneshot;
use std::future::Future;

/// Runs `work` on its own thread, for `Task::perform`. iced has few threads
/// for its tasks, and a capture or a large picture would hold one of them.
/// `None` means that `work` panicked.
pub fn run<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> impl Future<Output = Option<T>> + Send {
    let (sender, receiver) = oneshot::channel();
    std::thread::spawn(move || {
        // Nobody waits for the answer any more once the window is closed.
        let _ = sender.send(work());
    });
    async move { receiver.await.ok() }
}
