//! The process that shows the photos, and how a window asks it for one.
//!
//! The first one that is started holds a lock and stays. The next ones find it
//! held: they hand their photo over through a socket, and end. Both are in the
//! folder of the session, which only the user can open.

use super::pinned::{Do, Pinned, Screen};
use super::{Answer, MOST, Photo, Request};
use crate::engine::capture;
use crate::engine::open;
use crate::engine::render::{card, text};
use crate::layer::{Layers, Marks, Place, Seen, Spec, Sticker, Touch};
use crate::programs;
use iced::time::Instant;
use image::RgbaImage;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;
use tiny_skia::{FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// The argument that makes Photogenic the process that shows the photos.
pub const SHOWER: &str = "keep-on-screen";

const LOCK: &str = "photogenic-on-screen.lock";
const SOCKET: &str = "photogenic-on-screen.sock";
/// Longer than a large picture takes to be read.
const LIMIT: Duration = Duration::from_secs(10);
/// A screen that is switched off and on again is away for about this long.
const SCREEN_AWAY: Duration = Duration::from_millis(700);

/// How many times larger than it is shown a photo is kept: the wheel can go on
/// for a while before the file is read again.
const TO_GROW: u32 = 2;

/// Shows some photos, or takes them away. Waits for the answer: call it from a
/// thread.
pub fn ask(request: &Request) -> Answer {
    if cfg!(test) {
        // The tests of the window are not Photogenic: they cannot start it.
        return Answer::Shown;
    }
    let asked = || -> io::Result<Answer> {
        let mut shower = Command::new("/proc/self/exe")
            .arg0(env!("CARGO_PKG_NAME"))
            .arg(SHOWER)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .current_dir("/")
            .env_remove("XDG_ACTIVATION_TOKEN")
            .env_remove("DESKTOP_STARTUP_ID")
            .spawn()?;
        let (input, output) = (shower.stdin.take(), shower.stdout.take());
        // An ended process stays in the list of the system until it is read.
        thread::spawn(move || shower.wait());
        let (Some(mut input), Some(output)) = (input, output) else {
            return Err(io::ErrorKind::BrokenPipe.into());
        };
        send(&mut input, request)?;
        drop(input);
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || sender.send(receive(output)));
        let answer = receiver.recv_timeout(LIMIT);
        answer.map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
    };
    asked().unwrap_or_else(|error| {
        tracing::warn!("no photo on the screen: {error}");
        Answer::Failed
    })
}

/// Takes these photos away if they are there. Nothing is started for that.
pub fn take_away(photos: Vec<PathBuf>) {
    let Some(folder) = std::env::var_os("XDG_RUNTIME_DIR").filter(|_| !photos.is_empty()) else {
        return;
    };
    let socket = PathBuf::from(folder).join(SOCKET);
    if socket.exists()
        && let Err(error) = hand_over(&socket, &Request::TakeAway(photos))
    {
        tracing::info!("no photo is on the screen: {error}");
    }
}

fn send(mut to: impl Write, what: &impl serde::Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(what)?;
    line.push(b'\n');
    to.write_all(&line)
}

fn receive<T: serde::de::DeserializeOwned>(from: impl Read) -> io::Result<T> {
    let mut line = Vec::new();
    BufReader::new(from).read_until(b'\n', &mut line)?;
    Ok(serde_json::from_slice(&line)?)
}

/// The other side of [`ask`]. Returns when the last photo is gone, or as soon as
/// another process has taken this one.
pub fn run(input: impl Read, output: impl Write) -> io::Result<()> {
    const TRIES: u32 = 40;
    const PAUSE: Duration = Duration::from_millis(50);
    let request: Request = receive(input)?;
    let folder = std::env::var_os("XDG_RUNTIME_DIR").ok_or(io::ErrorKind::NotFound)?;
    let folder = PathBuf::from(folder);
    for _ in 0..TRIES {
        let lock = File::create(folder.join(LOCK))?;
        if lock.try_lock().is_ok() {
            return show_all(&folder, request, output, lock);
        }
        // It can be about to end, and then this one takes its place.
        match hand_over(&folder.join(SOCKET), &request) {
            Ok(answer) => return send(output, &answer),
            Err(_) => thread::sleep(PAUSE),
        }
    }
    send(output, &Answer::Failed)
}

fn hand_over(socket: &Path, request: &Request) -> io::Result<Answer> {
    let stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(LIMIT))?;
    send(&stream, request)?;
    receive(&stream)
}

enum Event {
    Asked(Request, UnixStream),
    Seen(usize, Seen),
}

fn show_all(folder: &Path, first: Request, output: impl Write, lock: File) -> io::Result<()> {
    let socket = folder.join(SOCKET);
    // Left by one that was stopped: the lock says that nobody listens to it.
    let _ = fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket)?;
    let (sender, events) = mpsc::channel();
    let asked = sender.clone();
    thread::spawn(move || {
        for stream in listener.incoming().filter_map(Result::ok) {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
            if let Ok(request) = receive(&stream)
                && asked.send(Event::Asked(request, stream)).is_err()
            {
                return;
            }
        }
    });

    let mut wall = Wall {
        photos: Vec::new(),
        count: 0,
        events: sender,
    };
    let answer = wall.ask(first);
    send(output, &answer)?;
    while !wall.photos.is_empty() {
        let Ok(event) = events.recv() else { break };
        match event {
            Event::Asked(request, stream) => {
                let answer = wall.ask(request);
                // The window that has asked can have closed since.
                let _ = send(&stream, &answer);
            }
            Event::Seen(id, seen) => wall.see(id, seen),
        }
    }
    let _ = fs::remove_file(&socket);
    drop(lock);
    Ok(())
}

struct Wall {
    photos: Vec<Hung>,
    count: usize,
    events: Sender<Event>,
}

/// A photo on the wall.
struct Hung {
    id: usize,
    photo: Photo,
    dyslexia: bool,
    /// Its place in the corner, kept for it also when it is elsewhere.
    rank: usize,
    /// Smaller than the file: this process stays for hours, with several of them.
    picture: RgbaImage,
    /// The file has more pixels than `picture`.
    can_be_read_again: bool,
    pinned: Pinned,
    layers: Layers,
    /// The photo in its frame, as it was drawn last, and how.
    drawn: Option<((u32, u32), Arc<RgbaImage>)>,
}

impl Wall {
    fn ask(&mut self, request: Request) -> Answer {
        match request {
            Request::Switch { photos, dyslexia } => self.switch(photos, dyslexia),
            Request::Lay {
                photo,
                dyslexia,
                at,
            } => self.lay_at(photo, dyslexia, at),
            Request::TakeAway(paths) => {
                self.photos.retain(|hung| !paths.contains(&hung.photo.path));
                Answer::TakenAway
            }
        }
    }

    fn place_of(&self, photo: &Path) -> Option<usize> {
        self.photos.iter().position(|hung| hung.photo.path == photo)
    }

    fn switch(&mut self, photos: Vec<Photo>, dyslexia: bool) -> Answer {
        let (here, new): (Vec<_>, Vec<_>) = photos
            .into_iter()
            .partition(|photo| self.place_of(&photo.path).is_some());
        if new.is_empty() {
            // Not by their captions: what was "today" yesterday is not any more.
            let is_one = |hung: &Hung| here.iter().any(|photo| photo.path == hung.photo.path);
            self.photos.retain(|hung| !is_one(hung));
            return Answer::TakenAway;
        }
        if self.photos.len() + new.len() > MOST {
            return Answer::Full;
        }
        let screens = capture::screens();
        if screens.is_empty() {
            return Answer::NotHere;
        }
        let answers: Vec<_> = new
            .into_iter()
            .map(|photo| self.hang(photo, dyslexia, None, &screens))
            .collect();
        let problem = answers.into_iter().find(|answer| *answer != Answer::Shown);
        problem.unwrap_or(Answer::Shown)
    }

    fn lay_at(&mut self, photo: Photo, dyslexia: bool, at: (f32, f32)) -> Answer {
        let screens = capture::screens();
        if screens.is_empty() {
            return Answer::NotHere;
        }
        if let Some(place) = self.place_of(&photo.path) {
            self.photos[place].pinned.lay(at, screens);
            return if self.lay_again(place) {
                Answer::Shown
            } else {
                Answer::NotHere
            };
        }
        if self.photos.len() == MOST {
            return Answer::Full;
        }
        self.hang(photo, dyslexia, Some(at), &screens)
    }

    fn hang(
        &mut self,
        photo: Photo,
        dyslexia: bool,
        at: Option<(f32, f32)>,
        screens: &[Screen],
    ) -> Answer {
        let Ok(picture) = open::file(&photo.path) else {
            return Answer::Unreadable;
        };
        // The first place in the corner that is free.
        let is_free = |rank: &usize| self.photos.iter().all(|hung| hung.rank != *rank);
        let rank = (0..MOST).find(is_free).unwrap_or_default();
        let is_hyprland = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some();
        let screens = screens.to_vec();
        let pinned = Pinned::new(picture.dimensions(), screens, at, rank, is_hyprland);
        self.count += 1;
        let id = self.count;
        let Some(layers) = lay(id, &pinned, &self.events) else {
            return Answer::NotHere;
        };
        let (picture, can_be_read_again) = kept(picture, pinned.inside(1));
        self.photos.push(Hung {
            id,
            photo,
            dyslexia,
            rank,
            picture,
            can_be_read_again,
            pinned,
            layers,
            drawn: None,
        });
        Answer::Shown
    }

    fn see(&mut self, id: usize, seen: Seen) {
        // An event of a surface that has just left.
        let Some(place) = self.photos.iter().position(|hung| hung.id == id) else {
            return;
        };
        let hung = &mut self.photos[place];
        match seen {
            Seen::Sized(_, _, scale) => {
                hung.pinned.scale = scale;
                hung.paint();
                return;
            }
            Seen::Closed => {
                thread::sleep(SCREEN_AWAY);
                let screens = capture::screens();
                if screens.is_empty() {
                    self.photos.remove(place);
                } else {
                    hung.pinned.set_screens(screens);
                    let _ = self.lay_again(place);
                }
                return;
            }
            _ => {}
        }
        match hung.pinned.see(seen, Instant::now()) {
            Do::Nothing => {}
            Do::Move => hung.layers.put(0, hung.pinned.part()),
            Do::Paint => {
                hung.layers.put(0, hung.pinned.part());
                hung.paint();
            }
            Do::ChangeScreen => drop(self.lay_again(place)),
            Do::OpenInEditor => {
                let program = programs::photogenic()
                    .arg("--")
                    .arg(&hung.photo.path)
                    .spawn();
                if let Ok(mut program) = program {
                    thread::spawn(move || program.wait());
                }
            }
            Do::Remove => drop(self.photos.remove(place)),
        }
    }

    /// On another screen, or on the same one that has come back. False when the
    /// desktop has no place for it any more: it is gone.
    fn lay_again(&mut self, place: usize) -> bool {
        self.count += 1;
        let hung = &mut self.photos[place];
        // What the old surface still says is not for the new one.
        hung.id = self.count;
        let layers = lay(hung.id, &hung.pinned, &self.events);
        let is_there = layers.is_some();
        match layers {
            Some(layers) => hung.layers = layers,
            None => drop(self.photos.remove(place)),
        }
        is_there
    }
}

/// `picture` as it is kept when `inside` of it is shown, and whether it is
/// smaller than it was.
fn kept(picture: RgbaImage, (width, height): (u32, u32)) -> (RgbaImage, bool) {
    let (width, height) = (width * TO_GROW, height * TO_GROW);
    if width >= picture.width() || height >= picture.height() {
        return (picture, false);
    }
    let small = image::imageops::thumbnail(&picture, width, height);
    (small, true)
}

/// An empty surface: the picture comes once the desktop has said how many pixels
/// it wants.
fn lay(id: usize, pinned: &Pinned, events: &Sender<Event>) -> Option<Layers> {
    let events = events.clone();
    let spec = Spec {
        screen: Some(pinned.screen().to_string()),
        place: Place::Part(pinned.part()),
        ground: None,
        marks: Marks::default(),
        touch: Touch::Everything,
        takes_keys: false,
    };
    Layers::open(vec![spec], move |seen| {
        let _ = events.send(Event::Seen(id, seen));
    })
}

impl Hung {
    fn paint(&mut self) {
        let scale = self.pinned.scale;
        let inside = self.pinned.inside(scale);
        if self.can_be_read_again && inside.0 > self.picture.width() {
            self.read_again(inside);
        }
        if self.drawn.as_ref().is_none_or(|(size, _)| *size != inside) {
            let photo = photo(
                &self.picture,
                inside,
                self.pinned.unit(scale),
                &self.photo.caption,
                self.dyslexia,
            );
            self.drawn = Some((inside, Arc::new(photo)));
        }
        let mut stickers = Vec::new();
        if let Some((_, photo)) = &self.drawn {
            stickers.push(Sticker {
                x: 0,
                y: 0,
                picture: photo.clone(),
            });
        }
        if self.pinned.is_pointed_at {
            let cross = self.pinned.cross();
            let pixels = |points: f32| (points * scale as f32).round();
            stickers.push(Sticker {
                x: pixels(cross.x) as i32,
                y: pixels(cross.y) as i32,
                picture: button(pixels(cross.width) as u32),
            });
        }
        let marks = Marks {
            stickers,
            ..Marks::default()
        };
        self.layers.show(0, marks);
    }

    /// The hand makes the photo larger than what is kept of it. When its file is
    /// gone, or is another picture now, what is kept has to do.
    fn read_again(&mut self, inside: (u32, u32)) {
        let whole = open::file(&self.photo.path).ok();
        let whole = whole.filter(|picture| self.pinned.is_for(picture.dimensions()));
        match whole {
            Some(whole) => (self.picture, self.can_be_read_again) = kept(whole, inside),
            None => self.can_be_read_again = false,
        }
    }
}

/// The photo in its frame, its picture `inside` pixels large.
fn photo(
    picture: &RgbaImage,
    inside: (u32, u32),
    unit: f32,
    caption: &str,
    dyslexia: bool,
) -> RgbaImage {
    static FONTS: OnceLock<()> = OnceLock::new();
    FONTS.get_or_init(text::load_fonts);
    let (width, height) = inside;
    let is_smaller = width < picture.width();
    let resized = if is_smaller {
        image::imageops::thumbnail(picture, width, height)
    } else {
        // Larger than it is: its pixels stay squares.
        image::imageops::resize(picture, width, height, image::imageops::FilterType::Nearest)
    };
    let font = text::caption_font(dyslexia);
    card::card(&resized, caption, font, unit)
}

/// The same picture for every photo, as long as the size does not change.
fn button(side: u32) -> Arc<RgbaImage> {
    static LAST: std::sync::Mutex<Option<Arc<RgbaImage>>> = std::sync::Mutex::new(None);
    let mut last = LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let kept = last.take().filter(|kept| kept.width() == side);
    last.insert(kept.unwrap_or_else(|| Arc::new(cross(side))))
        .clone()
}

/// A cross on dark glass.
fn cross(side: u32) -> RgbaImage {
    let mut map = Pixmap::new(side.max(1), side.max(1)).expect("a button has a size");
    let side = map.width() as f32;
    let mut paint = Paint::default();
    paint.set_color_rgba8(20, 24, 22, 220);
    let whole = Transform::identity();
    if let Some(disc) = PathBuilder::from_circle(side / 2.0, side / 2.0, side / 2.0) {
        map.fill_path(&disc, &paint, FillRule::Winding, whole, None);
    }
    let (near, far) = (side * 0.34, side * 0.66);
    let mut lines = PathBuilder::new();
    for (from, to) in [((near, near), (far, far)), ((far, near), (near, far))] {
        lines.move_to(from.0, from.1);
        lines.line_to(to.0, to.1);
    }
    let line = Stroke {
        width: (side * 0.09).max(1.5),
        line_cap: LineCap::Round,
        ..Stroke::default()
    };
    paint.set_color_rgba8(255, 255, 255, 255);
    if let Some(lines) = lines.finish() {
        map.stroke_path(&lines, &paint, &line, whole, None);
    }
    let pixels = map.pixels().iter().flat_map(|pixel| {
        let color = pixel.demultiply();
        [color.red(), color.green(), color.blue(), color.alpha()]
    });
    RgbaImage::from_raw(map.width(), map.height(), pixels.collect()).expect("the same size")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_is_kept_as_large_as_it_can_soon_be_shown() {
        let large = || RgbaImage::new(2560, 1440);
        let (picture, can_be_read_again) = kept(large(), (380, 214));
        assert_eq!(picture.dimensions(), (760, 428));
        assert!(can_be_read_again);
        // Nearly whole on the screen: reduced, it would not be sharp any more.
        let (picture, can_be_read_again) = kept(large(), (1600, 900));
        assert_eq!(picture.dimensions(), (2560, 1440));
        assert!(!can_be_read_again);
    }
}
