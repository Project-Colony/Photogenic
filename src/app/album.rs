//! The table of all the photos: which ones are there, which are chosen, and
//! what the keys and the pointer do to them.

use super::keys::Action;
use super::photos::{Developed, develop_one};
use super::{After, App, Message, Sheet, Stage};
use crate::dates;
use crate::engine::album::{Album, Query, stamp};
use crate::engine::bin::{self, BinError, Binned};
use crate::engine::photos::Photo;
use crate::engine::{background, clipboard, open, save, unfinished};
use crate::i18n::{self, t, t_with};
use crate::screens;
use crate::ui::Look;
use crate::ui::contact::Pick;
use crate::ui::rows::Rows;
use colony_ui::ui_font;
use iced::advanced::image::Handle;
use iced::widget::operation::{self, AbsoluteOffset};
use iced::{Task, Vector};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// The scrolled part of the table.
pub const TABLE: &str = "table";
/// The field where a date or a program is typed.
pub const SEARCH: &str = "search";

/// How many photos are read at once.
const AT_ONCE: usize = 4;
/// How often the folders are looked at while the table is open.
const GLANCE: Duration = Duration::from_secs(2);
/// The most names that the question of the bin lists.
const LISTED: usize = 200;

pub struct Table {
    /// It covers the rest. Otherwise it only remembers where it was.
    pub is_open: bool,
    /// `None` until the folders have been read once.
    pub album: Option<Arc<Album>>,
    pub rows: Rows,
    /// The height that is scrolled away, and the one that can be seen.
    pub scroll: f32,
    pub sight: f32,
    /// The photo that the keyboard is on.
    pub cursor: Option<usize>,
    pub chosen: BTreeSet<usize>,
    pub search: Option<Search>,
    prints: HashMap<PathBuf, Print>,
    /// The ones that are being read, as they were in the folder.
    developing: HashSet<PathBuf>,
    /// When something was last added to or taken from each folder.
    stamps: Vec<Option<SystemTime>>,
    /// Only the last glance goes on.
    glances: usize,
    /// How many photos were read, for the tests.
    #[cfg(test)]
    pub developed: usize,
}

/// The photos that are about to go to the bin, once the user has read this.
pub struct ToBin {
    pub paths: Vec<PathBuf>,
    /// The bytes of all of them.
    pub size: u64,
    /// The names of the first ones, and when they were taken.
    pub lines: Vec<[String; 2]>,
    /// One of them is work without a file, which the bin cannot keep.
    pub has_work: bool,
}

impl ToBin {
    /// Read once: a whole folder can be chosen, and the window is drawn again
    /// each time the pointer moves.
    fn new(photos: &[&Photo]) -> Self {
        let lines = photos.iter().take(LISTED).map(|photo| {
            let when = photo.taken.strftime("%d/%m/%Y %H:%M").to_string();
            [screens::table::name_of(photo), when]
        });
        let mut paths = photos.iter().map(|photo| &photo.path);
        Self {
            size: photos.iter().map(|photo| photo.size).sum(),
            lines: lines.collect(),
            paths: paths.clone().cloned().collect(),
            has_work: paths.any(|path| unfinished::is_unfinished(path)),
        }
    }
}

/// A photo as it is drawn on the table.
struct Print {
    /// `None` for a file that cannot be read.
    developed: Option<Developed>,
    /// The file as it was then: another program can write it again.
    modified: SystemTime,
    size: u64,
    /// Pixels for a point of the design.
    unit: f32,
}

#[derive(Default)]
pub struct Search {
    pub text: String,
    /// The photos that answer to it.
    pub found: Vec<usize>,
    /// Which one of them the table shows.
    pub place: usize,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            is_open: false,
            album: None,
            rows: Rows::new(&Album::default(), 0.0, 1.0, 0.0, 0.0),
            scroll: 0.0,
            sight: 0.0,
            cursor: None,
            chosen: BTreeSet::new(),
            search: None,
            prints: HashMap::new(),
            developing: HashSet::new(),
            stamps: Vec::new(),
            glances: 0,
            #[cfg(test)]
            developed: 0,
        }
    }
}

impl Table {
    pub fn photos(&self) -> &[Photo] {
        self.album.as_ref().map_or(&[], |album| &album.photos)
    }

    /// What the keys and the buttons act on: the chosen photos, or the one that
    /// the keyboard is on.
    pub fn picked(&self) -> Vec<usize> {
        if self.chosen.is_empty() {
            self.cursor.into_iter().collect()
        } else {
            self.chosen.iter().copied().collect()
        }
    }

    pub fn picked_photos(&self) -> Vec<&Photo> {
        let photos = self.photos();
        let picked = self.picked().into_iter();
        picked.filter_map(|place| photos.get(place)).collect()
    }

    /// The picture to draw for a photo, `None` while it is being read.
    pub fn print(&self, place: usize) -> Option<Option<Handle>> {
        let print = self.prints.get(&self.photos().get(place)?.path)?;
        Some(print.developed.as_ref().map(|photo| photo.handle.clone()))
    }

    /// Whether what was drawn on a photo in sight can still be changed.
    pub fn is_changeable(&self, place: usize) -> bool {
        let photo = self.photos().get(place);
        let print = photo.and_then(|photo| self.prints.get(&photo.path));
        let developed = print.and_then(|print| print.developed.as_ref());
        developed.is_some_and(|photo| photo.is_changeable)
    }

    /// Whether a search is for other photos than this one.
    pub fn is_left_out(&self, place: usize) -> bool {
        let search = self.search.as_ref();
        search.is_some_and(|search| {
            !search.text.trim().is_empty() && search.found.binary_search(&place).is_err()
        })
    }

    /// The photos of the parts of the table that can be seen, and of `more` times
    /// that height around them.
    fn in_sight(&self, more: f32) -> std::ops::Range<usize> {
        let around = self.sight * more;
        let (top, bottom) = (self.scroll - around, self.scroll + self.sight + around);
        self.rows.photos_between(top, bottom)
    }

    fn let_go(&mut self) {
        self.chosen.clear();
        self.cursor = None;
    }

    /// The same photos are chosen, wherever they are in the new album.
    fn replace(&mut self, album: Arc<Album>) {
        let places: HashMap<_, _> = album
            .photos
            .iter()
            .enumerate()
            .map(|(place, photo)| (&photo.path, place))
            .collect();
        let old = self.photos();
        let moved = |place: &usize| places.get(&old.get(*place)?.path).copied();
        let chosen = self.chosen.iter().filter_map(moved).collect();
        let cursor = self.cursor.as_ref().map(|cursor| {
            // Its photo is gone: the one that takes its place.
            let last = album.photos.len().saturating_sub(1);
            moved(cursor).unwrap_or((*cursor).min(last))
        });
        (self.chosen, self.cursor) = (chosen, cursor.filter(|_| !album.is_empty()));
        self.album = Some(album);
        self.look_for();
    }

    fn look_for(&mut self) {
        let Some(search) = &self.search else { return };
        let query = Query::read(&search.text);
        let found = query.zip(self.album.as_deref());
        let found = found.map_or_else(Vec::new, |(query, album)| album.find(&query));
        if let Some(search) = &mut self.search {
            search.place = search.place.min(found.len().saturating_sub(1));
            search.found = found;
        }
    }
}

impl App {
    /// Whether the table is what the keys and the pointer are for.
    pub fn is_at_table(&self) -> bool {
        self.table_of_photos.is_open && self.page.is_none() && self.leaving.is_none()
    }

    /// Lays all the photos on the table, over the picture if there is one.
    pub(super) fn open_table(&mut self) -> Task<Message> {
        self.sheet = None;
        self.table_of_photos.is_open = true;
        self.table_of_photos.search = None;
        let read = self.read_table();
        Task::batch([read, self.glance(), self.scroll_table()])
    }

    fn scroll_table(&self) -> Task<Message> {
        let offset = AbsoluteOffset {
            x: 0.0,
            y: self.table_of_photos.scroll,
        };
        operation::scroll_to(TABLE, offset)
    }

    /// Reads the folders again.
    pub(super) fn read_table(&mut self) -> Task<Message> {
        if !self.table_of_photos.is_open {
            return Task::none();
        }
        let folders = self.prefs.captures.folders();
        let works = self.left_behind();
        Task::perform(
            background::run(move || {
                let (mut album, stamps) = Album::read(&folders);
                if !works.is_empty() {
                    album.photos.extend(works.into_iter().filter_map(work));
                    crate::engine::photos::sort(&mut album.photos);
                    album = Album::new(album.photos);
                }
                (Arc::new(album), stamps)
            }),
            |read| {
                let (album, stamps) = read.unzip();
                Message::TableRead(album, stamps.unwrap_or_default())
            },
        )
    }

    pub(super) fn table_read(
        &mut self,
        album: Option<Arc<Album>>,
        stamps: Vec<Option<SystemTime>>,
    ) -> Task<Message> {
        let Some(album) = album else {
            return self.warn(t("table_unreadable").to_string());
        };
        let table = &mut self.table_of_photos;
        let is_first = table.album.is_none();
        table.stamps = stamps;
        if album.is_empty() && matches!(self.stage, Stage::Home { .. }) {
            // The first screen says how to start.
            table.is_open = false;
            table.replace(album);
            // The pile there still has the photos that have just gone.
            return self.load_photos(false);
        }
        table.replace(album);
        if is_first && table.scroll > 0.0 {
            return self.scroll_table();
        }
        Task::none()
    }

    /// Looks at the folders from time to time: another program can add a photo
    /// or take one away.
    fn glance(&mut self) -> Task<Message> {
        self.table_of_photos.glances += 1;
        let number = self.table_of_photos.glances;
        if cfg!(test) {
            // It would never end.
            return Task::none();
        }
        let folders = self.prefs.captures.folders();
        let look = move || {
            std::thread::sleep(GLANCE);
            stamps(&folders)
        };
        Task::perform(background::run(look), move |stamps| {
            Message::Glanced(number, stamps.unwrap_or_default())
        })
    }

    pub(super) fn glanced(
        &mut self,
        number: usize,
        stamps: &[Option<SystemTime>],
    ) -> Task<Message> {
        let table = &self.table_of_photos;
        if number != table.glances || !table.is_open {
            return Task::none();
        }
        let has_changed = table.stamps != stamps;
        let next = self.glance();
        if !has_changed {
            return next;
        }
        Task::batch([self.read_table(), next])
    }

    /// Places the photos for the window as it is, and has the ones in sight
    /// read.
    pub(super) fn settle_table(&mut self, look: &Look) -> Task<Message> {
        if !self.table_of_photos.is_open {
            // A photo that is not shown takes no memory.
            self.table_of_photos.prints.clear();
            return Task::none();
        }
        let places = self.places(look);
        let sight = screens::table::Sight::new(look, &places);
        let table = &mut self.table_of_photos;
        let Some(album) = table.album.clone() else {
            return Task::none();
        };
        let rows = Rows::new(&album, sight.width, sight.unit, sight.dates, sight.below);
        if table.sight == 0.0 {
            table.sight = sight.height;
        }
        let first = table.in_sight(0.0).start;
        let is_new = table.rows != rows;
        let has_moved = is_new && table.scroll > 0.0 && first < album.photos.len();
        table.rows = rows;
        let mut scrolled = Task::none();
        if has_moved {
            // The same photos stay in sight when the window changes.
            table.scroll = table.rows.place(first).y;
            scrolled = self.scroll_table();
        }
        Task::batch([scrolled, self.develop(sight.unit)])
    }

    /// Reads the photos in sight that are not there yet, a few at a time. The far
    /// ones are forgotten.
    fn develop(&mut self, unit: f32) -> Task<Message> {
        let unit = (unit * self.scale_factor).clamp(0.6, 3.0);
        let font = ui_font();
        let drawer = self.drawer.clone();
        let table = &mut self.table_of_photos;
        let Some(album) = table.album.clone() else {
            return Task::none();
        };
        let near = table.in_sight(1.0);
        let kept: HashSet<_> = album.photos[near.clone()]
            .iter()
            .map(|photo| &photo.path)
            .collect();
        table.prints.retain(|path, _| kept.contains(path));

        let is_there = |photo: &Photo, table: &Table| {
            table.prints.get(&photo.path).is_some_and(|print| {
                (print.modified, print.size, print.unit) == (photo.modified, photo.size, unit)
            })
        };
        let mut tasks = Vec::new();
        for place in table.in_sight(0.0) {
            if table.developing.len() >= AT_ONCE {
                break;
            }
            let photo = &album.photos[place];
            if is_there(photo, table) || !table.developing.insert(photo.path.clone()) {
                continue;
            }
            let photo = photo.clone();
            let read = photo.clone();
            let caption = dates::time(photo.taken);
            let drawer = drawer.clone();
            let work = move || develop_one(&read.path, &caption, font, unit, drawer.as_ref());
            tasks.push(Task::perform(background::run(work), move |developed| {
                Message::Developed(photo.clone(), unit, developed.flatten())
            }));
        }
        Task::batch(tasks)
    }

    pub(super) fn developed(&mut self, photo: Photo, unit: f32, developed: Option<Developed>) {
        let table = &mut self.table_of_photos;
        table.developing.remove(&photo.path);
        #[cfg(test)]
        {
            table.developed += 1;
        }
        let print = Print {
            developed,
            modified: photo.modified,
            size: photo.size,
            unit,
        };
        table.prints.insert(photo.path, print);
    }

    /// Starts to look for a photo with these first letters.
    pub(super) fn start_search(&mut self, letters: &str) -> Task<Message> {
        if self.table_of_photos.search.is_none() {
            self.table_of_photos.search = Some(Search::default());
        }
        let typed = self.type_search(letters.to_string());
        let focus = [
            operation::focus(SEARCH),
            operation::move_cursor_to_end(SEARCH),
        ];
        Task::batch(focus.into_iter().chain([typed]))
    }

    pub(super) fn type_search(&mut self, text: String) -> Task<Message> {
        let table = &mut self.table_of_photos;
        if let Some(search) = &mut table.search {
            (search.text, search.place) = (text, 0);
        }
        table.look_for();
        self.go_to_found()
    }

    /// The table shows the photo that was found.
    fn go_to_found(&mut self) -> Task<Message> {
        let table = &mut self.table_of_photos;
        let found = table
            .search
            .as_ref()
            .and_then(|search| search.found.get(search.place).copied());
        if let Some(photo) = found {
            table.chosen.clear();
            table.cursor = Some(photo);
            return self.show_cursor(true);
        }
        Task::none()
    }

    /// Scrolls to the photo that the keyboard is on. `at_the_top` when it comes
    /// from far away: what follows it is then in sight too.
    fn show_cursor(&mut self, at_the_top: bool) -> Task<Message> {
        const AROUND: f32 = 14.0;
        let table = &mut self.table_of_photos;
        let Some(cursor) = table.cursor else {
            return Task::none();
        };
        let place = table.rows.place(cursor);
        let below = screens::table::under_the_bar(&self.places(&Look::current(self.window)));
        let table = &mut self.table_of_photos;
        let end = table.sight - below - place.height - AROUND;
        let highest = place.y - AROUND;
        let is_in_sight = (highest - end.max(0.0)..=highest).contains(&table.scroll);
        if is_in_sight {
            return Task::none();
        }
        let is_above = table.scroll > highest;
        let last = (table.rows.height - table.sight).max(0.0);
        let to = if at_the_top || is_above {
            // With the name of its month, when it is just above.
            highest - 0.5 * place.height
        } else {
            highest - end
        };
        table.scroll = to.clamp(0.0, last);
        self.scroll_table()
    }

    pub(super) fn pick(&mut self, photo: usize, pick: Pick) -> Task<Message> {
        let table = &mut self.table_of_photos;
        match pick {
            Pick::Open => {
                table.cursor = Some(photo);
                return self.open_picked();
            }
            Pick::Toggle => {
                if table.chosen.is_empty()
                    && let Some(cursor) = table.cursor.filter(|cursor| *cursor != photo)
                {
                    // The keyboard was on it: the user sees a ring around it.
                    table.chosen.insert(cursor);
                }
                if !table.chosen.remove(&photo) {
                    table.chosen.insert(photo);
                }
            }
            Pick::Until => {
                let from = table.cursor.unwrap_or(photo);
                table.chosen.extend(from.min(photo)..=from.max(photo));
            }
            Pick::Ask => {
                if !table.chosen.contains(&photo) {
                    table.chosen = BTreeSet::from([photo]);
                }
            }
        }
        table.cursor = Some(photo);
        Task::none()
    }

    fn open_picked(&mut self) -> Task<Message> {
        let table = &self.table_of_photos;
        let photo = table.cursor.and_then(|cursor| table.photos().get(cursor));
        match photo.map(|photo| photo.path.clone()) {
            Some(path) => self.leave(After::Open(path)),
            None => Task::none(),
        }
    }

    pub(super) fn act_on_table(&mut self, action: Action) -> Task<Message> {
        let has_picture = self.desk().is_some();
        let table = &mut self.table_of_photos;
        let count = table.photos().len();
        match action {
            Action::Escape => {
                if table.search.take().is_some() {
                    return Task::none();
                }
                if !table.chosen.is_empty() || table.cursor.is_some() {
                    table.let_go();
                    return Task::none();
                }
                return self.leave_table();
            }
            Action::Album if has_picture => return self.leave_table(),
            Action::Accept if table.search.take().is_none() => return self.open_picked(),
            Action::Step(way) => {
                if let Some(search) = &mut table.search {
                    // From one of the photos that were found to the next.
                    let last = search.found.len().saturating_sub(1);
                    search.place = if way.x + way.y > 0.0 {
                        (search.place + 1).min(last)
                    } else {
                        search.place.saturating_sub(1)
                    };
                    return self.go_to_found();
                }
                return self.step_on_table(way, count);
            }
            Action::Reorder(is_up) => {
                let page = table.sight - table.rows.place(0).height;
                let last = (table.rows.height - table.sight).max(0.0);
                let by = if is_up { -page } else { page };
                table.scroll = (table.scroll + by.min(last)).clamp(0.0, last);
                if table.cursor.is_some() {
                    table.cursor = Some(table.in_sight(0.0).start.min(count.max(1) - 1));
                }
                return self.scroll_table();
            }
            Action::End(is_last) => {
                table.cursor = (count > 0).then_some(if is_last { count - 1 } else { 0 });
                return self.show_cursor(false);
            }
            Action::Space => {
                if let Some(cursor) = table.cursor
                    && !table.chosen.remove(&cursor)
                {
                    table.chosen.insert(cursor);
                }
            }
            Action::SelectAll => table.chosen = (0..count).collect(),
            Action::Search => return self.start_search(""),
            // The key alone is the one that copies a colour in a capture.
            Action::Copy | Action::CopyColour => return self.copy_picked(false),
            Action::CopyFile => return self.copy_picked(true),
            Action::Keep => return self.keep_picked(),
            Action::Delete => {
                let picked = table.picked_photos();
                if !picked.is_empty() {
                    self.sheet = Some(Sheet::Bin(Arc::new(ToBin::new(&picked))));
                }
            }
            Action::Undo => return self.put_back(),
            Action::Help => self.sheet = Some(Sheet::Help),
            Action::New => return self.capture(),
            _ => {}
        }
        Task::none()
    }

    fn step_on_table(&mut self, way: Vector, count: usize) -> Task<Message> {
        if count == 0 {
            return Task::none();
        }
        // Shift, which makes the arrow keys go ten times further elsewhere.
        let is_choosing = way.x.abs().max(way.y.abs()) > 1.0;
        let table = &mut self.table_of_photos;
        let Some(cursor) = table.cursor else {
            // The first one that can be seen.
            table.cursor = Some(table.in_sight(0.0).start.min(count - 1));
            return self.show_cursor(false);
        };
        let next = table.rows.beside(cursor, count, way);
        if is_choosing {
            table.chosen.extend(cursor.min(next)..=cursor.max(next));
        }
        table.cursor = Some(next);
        self.show_cursor(false)
    }

    /// Back to the picture under the table, or out.
    fn leave_table(&mut self) -> Task<Message> {
        if self.desk().is_none() {
            return self.leave(After::Close);
        }
        self.table_of_photos.is_open = false;
        self.load_photos(false)
    }

    /// One photo is copied as a picture, unless its file is wanted. Several are
    /// always files.
    fn copy_picked(&mut self, as_files: bool) -> Task<Message> {
        let picked = self.table_of_photos.picked_photos().into_iter();
        let (works, paths): (Vec<_>, Vec<_>) = picked
            .map(|photo| photo.path.clone())
            .partition(|path| unfinished::is_unfinished(path));
        if paths.is_empty() {
            let is_work = !works.is_empty();
            return if is_work {
                self.warn(t("work_not_finished").to_string())
            } else {
                Task::none()
            };
        }
        let said = match &paths[..] {
            [_] if !as_files => t("copied").to_string(),
            [path] => t_with("file_copied", &[("path", &super::short(path))]),
            paths => {
                let count = dates::count(paths.len(), i18n::locale());
                t_with("files_copied", &[("count", &count)])
            }
        };
        let work = move || copy(&paths, as_files);
        Task::perform(background::run(work), move |answer| {
            Message::PhotosCopied(
                answer.unwrap_or_else(|| Err(t("copy_failed").into())),
                said.clone(),
            )
        })
    }

    /// The user has read the list and said yes.
    pub(super) fn put_in_bin(&mut self, asked: Arc<ToBin>) -> Task<Message> {
        self.sheet = None;
        let drawer = self.drawer.clone();
        let work = move || {
            let (works, photos): (Vec<_>, Vec<_>) = asked
                .paths
                .iter()
                .partition(|path| unfinished::is_unfinished(path));
            for work in works {
                unfinished::discard(work);
            }
            let moved = photos.into_iter().map(|photo| {
                let mark = drawer.as_ref().map(|drawer| (drawer, drawer.mark(photo)));
                let binned = bin::put_in(photo)?;
                if let Some((drawer, mark)) = mark {
                    drawer.set_aside(&mark);
                }
                Ok(binned)
            });
            moved.collect::<Vec<_>>()
        };
        Task::perform(background::run(work), |moved| {
            Message::Binned(moved.unwrap_or_default())
        })
    }

    pub(super) fn are_binned(&mut self, moved: Vec<Result<Binned, BinError>>) -> Task<Message> {
        let (binned, problems) = sorted(moved);
        self.table_of_photos.let_go();
        let count = dates::count(binned.len(), i18n::locale());
        let said = match binned.len() {
            0 => None,
            1 => Some(t("binned_one").to_string()),
            _ => Some(t_with("binned", &[("count", &count)])),
        };
        let undo = screens::command("key_z");
        let undo = bin::CAN_PUT_BACK.then(|| t_with("binned_undo", &[("keys", &undo)]));
        if !binned.is_empty() {
            self.binned.push(binned);
        }
        let read = self.read_table();
        let told = match (said, &problems[..]) {
            (Some(said), []) => {
                let words: Vec<_> = [said].into_iter().chain(undo).collect();
                self.say(words.join(" "))
            }
            (None, []) => Task::none(),
            (said, problems) => {
                let words = problems.iter().cloned().chain(said);
                self.warn(words.collect::<Vec<_>>().join("\n"))
            }
        };
        Task::batch([read, told])
    }

    /// The last photos that went to the bin come back.
    pub(super) fn put_back(&mut self) -> Task<Message> {
        if !bin::CAN_PUT_BACK {
            return self.say(t("put_back_elsewhere").to_string());
        }
        let Some(last) = self.binned.pop() else {
            return Task::none();
        };
        let drawer = self.drawer.clone();
        let work = move || {
            let back = last.iter().map(|binned| {
                let back = bin::put_back(binned)?;
                if let Some(drawer) = &drawer {
                    drawer.bring_back(&drawer.mark(&back));
                }
                Ok(back)
            });
            back.collect::<Vec<Result<PathBuf, BinError>>>()
        };
        Task::perform(background::run(work), |back| {
            Message::PutBack(back.unwrap_or_default())
        })
    }

    pub(super) fn are_back(&mut self, back: Vec<Result<PathBuf, BinError>>) -> Task<Message> {
        let (back, problems) = sorted(back);
        let has_closed = !self.table_of_photos.is_open && matches!(self.stage, Stage::Home { .. });
        let read = if has_closed {
            // It was empty. They are on it again.
            self.open_table()
        } else {
            self.read_table()
        };
        let count = dates::count(back.len(), i18n::locale());
        let said = match back.len() {
            0 => None,
            1 => Some(t("back_one").to_string()),
            _ => Some(t_with("back", &[("count", &count)])),
        };
        let told = if problems.is_empty() {
            said.map_or_else(Task::none, |said| self.say(said))
        } else {
            self.warn(
                problems
                    .into_iter()
                    .chain(said)
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        };
        Task::batch([read, told])
    }
}

/// What worked, and the sentences for what did not.
fn sorted<T>(done: Vec<Result<T, BinError>>) -> (Vec<T>, Vec<String>) {
    let mut worked = Vec::new();
    let mut problems = Vec::new();
    for each in done {
        match each {
            Ok(done) => worked.push(done),
            Err(problem) => problems.push(problem.message()),
        }
    }
    // The same disk refuses them all for the same reason.
    const TOLD: usize = 3;
    if problems.len() > TOLD {
        let more = problems.len() - TOLD;
        problems.truncate(TOLD);
        problems.push(t_with("and_more", &[("count", &more.to_string())]));
    }
    (worked, problems)
}

fn stamps(folders: &[PathBuf]) -> Vec<Option<SystemTime>> {
    let folders = folders.iter();
    folders.map(|folder| stamp(folder)).collect()
}

/// Unfinished work has its place among the photos, at the time it stopped.
fn work(path: PathBuf) -> Option<Photo> {
    let details = path.metadata().ok()?;
    let modified = details.modified().ok()?;
    Some(Photo {
        taken: crate::engine::photos::local(modified)?,
        size: details.len(),
        modified,
        path,
    })
}

fn copy(paths: &[PathBuf], as_files: bool) -> Result<(), String> {
    let copied = match paths {
        [path] if !as_files => {
            let picture = open::file(path).map_err(|problem| problem.message())?;
            let png = save::png(&picture).map_err(|_| t("copy_failed").to_string())?;
            clipboard::copy(&clipboard::Copy::Picture(&png))
        }
        paths => clipboard::copy(&clipboard::Copy::Files { paths, png: None }),
    };
    copied.map(drop).map_err(|problem| problem.message())
}
