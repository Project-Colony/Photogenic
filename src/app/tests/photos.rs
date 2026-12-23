//! What becomes of a photo once it was made: changed again, found again, put in
//! the bin.

use super::*;
use crate::app::photos::Kind as Pile;
use crate::engine::negative::Drawer;
use crate::engine::render::flatten;
use crate::engine::unfinished::left_behind;
use std::fs;

fn document(bench: &Bench) -> &Document {
    bench.app.desk().expect("the editor").editor.document()
}

fn open(bench: &mut Bench, path: &Path) {
    bench.update(Message::OpenPhoto(path.to_path_buf()));
}

fn save(bench: &mut Bench) -> PathBuf {
    bench.update(Message::Finish(Way::Save, After::Stay));
    let (_, path) = bench.app.saved.as_ref().expect("a file");
    path.clone()
}

fn said(bench: &Bench) -> &str {
    bench.app.notice.as_ref().map_or("", |notice| &notice.text)
}

fn mask(bench: &mut Bench) {
    bench.tool(Tool::Mask);
    bench.drag(&[(500.0, 300.0), (560.0, 330.0), (640.0, 360.0)]);
    bench.named(Named::Escape);
}

/// With a drawer for what can be changed later.
fn drawing(folder: &Folder) -> Bench {
    let mut bench = editing(folder);
    bench.app.drawer = Some(Drawer::new(folder.0.join("negatives")));
    bench
}

#[test]
fn a_saved_photo_opens_with_its_arrow_and_its_mask_is_final() {
    with_globals(|| {
        let folder = Folder::new("photo-again");
        let mut bench = drawing(&folder);
        arrow(&mut bench);
        mask(&mut bench);
        let path = save(&mut bench);
        let first = flatten(document(&bench));

        open(&mut bench, &path);
        assert_eq!(bench.objects().len(), 1);
        assert!(matches!(bench.objects()[0].shape, Shape::Arrow(_)));
        assert!(!document(&bench).has_unkept_work() && said(&bench).starts_with("Saved"));
        assert!(flatten(document(&bench)) == first);
        // What is drawn now is one more file, and the first one stays.
        bench.tool(Tool::Number);
        bench.click(800.0, 200.0);
        let second = save(&mut bench);
        assert!(path != second && path.exists());
        open(&mut bench, &second);
        assert_eq!(bench.objects().len(), 2);

        // Turned off, nothing more is kept.
        let mut captures = bench.app.prefs.captures.clone();
        captures.keep_negatives = false;
        bench.update(Message::Captures(captures));
        let third = save(&mut bench);
        open(&mut bench, &third);
        assert!(
            bench.objects().len() == 2,
            "the same bytes as the second one"
        );
        bench.named(Named::Escape);
    });
}

#[test]
fn a_photo_changed_elsewhere_opens_flat_with_a_sentence() {
    with_globals(|| {
        let folder = Folder::new("photo-changed");
        let mut bench = drawing(&folder);
        arrow(&mut bench);
        let path = save(&mut bench);
        blank(50, 40).save(&path).unwrap();
        open(&mut bench, &path);
        assert!(bench.objects().is_empty());
        assert_eq!(document(&bench).frame(), Frame::new(0, 0, 50, 40));
        assert!(said(&bench).contains("Another program has changed"));

        // Everything is erased from Preferences.
        let mut bench = drawing(&folder);
        arrow(&mut bench);
        let path = save(&mut bench);
        bench.update(Message::TogglePreferences);
        assert!(bench.app.drawer_size.unwrap().0 > 0);
        bench.update(Message::EraseNegatives);
        assert_eq!(bench.app.drawer_size, Some((0, 0)));
        bench.update(Message::TogglePreferences);
        open(&mut bench, &path);
        assert!(bench.objects().is_empty());
    });
}

#[test]
fn work_that_was_cut_waits_on_top_of_the_pile() {
    with_globals(|| {
        let folder = Folder::new("photo-cut");
        let session = Folder::new("photo-session");
        let with_session = |mut bench: Bench| {
            bench.app.session_folder = Some(session.0.clone());
            bench
        };
        let files = || fs::read_dir(&session.0).unwrap().count();
        let mut bench = with_session(editing(&folder));
        assert_eq!(files(), 0, "nothing was drawn");
        arrow(&mut bench);
        assert_eq!(files(), 2, "the work and its lock");
        assert!(left_behind(&session.0).is_empty(), "it goes on");
        let expected = flatten(document(&bench));
        // The program stops: its lock goes with it.
        drop(bench);

        let mut app = App::new(prefs(&folder));
        app.session_folder = Some(session.0.clone());
        let load = app.load_photos(false);
        let mut bench = Bench::new(app);
        bench.run(load);
        assert_eq!(bench.app.photos[0].kind, Pile::Unfinished);
        let work = bench.app.photos[0].path.clone();
        open(&mut bench, &work);
        assert_eq!(bench.objects().len(), 1);
        assert!(flatten(document(&bench)) == expected);
        assert!(bench.app.photos.is_empty(), "it is on the table");
        assert!(!work.exists() && files() == 2, "written again by this one");

        // Closing asks, as for any other work. Given up, nothing stays.
        bench.command("w");
        assert!(asks_about_work(&bench));
        bench.update(Message::Discard(After::Close));
        assert!(bench.has_ended);
        assert_eq!(files(), 0);
    });
}

#[test]
fn work_that_is_saved_or_taken_back_leaves_nothing_in_the_session() {
    with_globals(|| {
        let folder = Folder::new("photo-kept");
        let session = Folder::new("photo-kept-session");
        let files = || fs::read_dir(&session.0).unwrap().count();
        let mut bench = editing(&folder);
        bench.app.session_folder = Some(session.0.clone());
        arrow(&mut bench);
        assert_eq!(files(), 2);
        bench.command("z");
        assert_eq!(files(), 0);
        arrow(&mut bench);
        save(&mut bench);
        assert_eq!(files(), 0);
    });
}

#[cfg(target_os = "linux")]
#[test]
fn a_mask_on_a_saved_photo_asks_about_the_first_file() {
    with_globals(|| {
        let folder = Folder::new("photo-first");
        let mut bench = drawing(&folder);
        arrow(&mut bench);
        let first = save(&mut bench);
        bench.command("w");
        assert!(bench.has_ended, "nothing is hidden, so nothing is asked");
        bench.has_ended = false;

        mask(&mut bench);
        bench.named(Named::Enter);
        let Some(Sheet::Leftover(leftover)) = &bench.app.sheet else {
            panic!("the first file still shows what is masked");
        };
        assert_eq!(leftover.files, vec![first.clone()]);
        assert!(!leftover.was_copied && leftover.way == Some(Way::Done));
        bench.named(Named::Escape);
        assert!(first.exists() && bench.app.sheet.is_none());

        // Saved in between: closing asks too.
        let second = save(&mut bench);
        bench.command("w");
        assert!(matches!(bench.app.sheet, Some(Sheet::Leftover(_))));
        bench.named(Named::Enter);
        assert!(bench.has_ended && !first.exists() && second.exists());
        // Nor can it come back with what can be changed in it.
        let kept = fs::read_dir(folder.0.join("negatives")).unwrap().count();
        assert_eq!(kept, 1);
    });
}

#[test]
fn an_opened_photo_is_the_first_one_too_and_the_question_comes_once() {
    with_globals(|| {
        let folder = Folder::new("photo-opened");
        let path = folder.0.join("opened.png");
        blank(1160, 560).save(&path).unwrap();
        let mut bench = editing(&folder);
        open(&mut bench, &path);
        mask(&mut bench);
        save(&mut bench);
        bench.command("w");
        assert!(matches!(bench.app.sheet, Some(Sheet::Leftover(_))));
        bench.update(Message::AnswerLeftover(false));
        assert!(bench.has_ended && path.exists());
        bench.has_ended = false;
        bench.command("w");
        assert!(bench.has_ended, "it was answered");
    });
}

/// `count` tiny captures, one each hour, named after their time.
fn shots(folder: &Folder, count: i64) {
    let bytes = crate::engine::save::png(&RgbaImage::new(3, 2)).unwrap();
    let start = jiff::civil::date(2026, 12, 22).at(23, 0, 0, 0);
    for hours in 0..count {
        let time = start - jiff::Span::new().hours(hours);
        let program = ["firefox", "kitty", "code"][(hours % 3) as usize];
        let name = format!("{}-{program}.png", time.strftime("%Y-%m-%d-%H%M%S"));
        fs::write(folder.0.join(name), &bytes).unwrap();
    }
}

fn at_table(folder: &Folder) -> Bench {
    let mut app = App::new(prefs(folder));
    let begun = app.begin(Start::Home);
    let mut bench = Bench::new(app);
    bench.run(begun);
    bench
}

fn name_of(bench: &Bench, place: usize) -> String {
    let photo = &bench.app.table_of_photos.photos()[place];
    photo
        .path
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn ten_thousand_photos_only_cost_the_ones_in_sight() {
    with_globals(|| {
        let folder = Folder::new("table-many");
        shots(&folder, 10_000);
        let mut bench = at_table(&folder);
        let table = &bench.app.table_of_photos;
        assert_eq!(table.photos().len(), 10_000);
        let in_sight = |table: &album::Table| {
            let (top, end) = (table.scroll, table.scroll + table.sight);
            table.rows.photos_between(top, end)
        };
        let first = in_sight(table);
        assert!((5..60).contains(&first.len()), "{first:?}");
        assert_eq!(table.developed, first.len());

        // To the oldest one: nothing in between is read.
        bench.named(Named::End);
        let table = &bench.app.table_of_photos;
        let last = in_sight(table);
        assert!(last.end == 10_000 && table.cursor == Some(9_999));
        assert_eq!(table.developed, first.len() + last.len());
        assert!(last.clone().all(|photo| table.print(photo).is_some()));
        assert!(table.print(0).is_none(), "far away, it is forgotten");
        bench.named(Named::PageUp);
        assert!(bench.app.table_of_photos.scroll > 0.0);
    });
}

#[test]
fn a_date_or_a_program_is_typed_directly() {
    with_globals(|| {
        let folder = Folder::new("table-type");
        shots(&folder, 1_200);
        let mut bench = at_table(&folder);
        // On a French keyboard, these digits need Shift, and "/" too.
        bench.key(Key::Character("&".into()), Code::Digit1, Some("&"));
        let search = bench.app.table_of_photos.search.as_ref().unwrap();
        assert_eq!(search.text, "1");
        bench.write("2/11");
        let table = &bench.app.table_of_photos;
        assert_eq!(table.search.as_ref().unwrap().text, "12/11");
        assert_eq!(table.search.as_ref().unwrap().found.len(), 24);
        let cursor = table.cursor.unwrap();
        assert!(name_of(&bench, cursor).starts_with("2026-11-12-23"));
        let place = table.rows.place(cursor);
        assert!((table.scroll..table.scroll + 300.0).contains(&place.y));

        // Down goes to the next one that was found. Enter closes the field, then
        // opens the photo.
        bench.named(Named::ArrowDown);
        assert_eq!(bench.app.table_of_photos.cursor, Some(cursor + 1));
        bench.named(Named::Enter);
        assert!(bench.app.table_of_photos.search.is_none());
        bench.named(Named::Enter);
        assert_eq!(document(&bench).frame(), Frame::new(0, 0, 3, 2));
        // Escape goes back to the table, at the same place.
        bench.named(Named::Escape);
        assert!(bench.app.is_at_table() && !bench.has_ended);
        assert_eq!(bench.app.table_of_photos.cursor, Some(cursor + 1));

        bench.named(Named::Escape);
        bench.write("code");
        let table = &bench.app.table_of_photos;
        assert!(name_of(&bench, table.cursor.unwrap()).ends_with("code"));
        // Escape leaves the field, then the photo, then the window.
        for has_ended in [false, false, true] {
            assert!(!bench.has_ended);
            bench.named(Named::Escape);
            assert_eq!(bench.has_ended, has_ended);
        }
    });
}

#[test]
fn photos_are_chosen_with_the_mouse_and_the_keys() {
    with_globals(|| {
        let folder = Folder::new("table-choose");
        shots(&folder, 40);
        let mut bench = at_table(&folder);
        let chosen = |bench: &Bench| -> Vec<_> {
            let table = &bench.app.table_of_photos;
            table.chosen.iter().copied().collect()
        };
        // The middle of a photo in the window, or its round mark.
        let click = |bench: &mut Bench, photo: usize, on_mark: bool| {
            let look = Look::current(bench.app.window);
            let places = bench.app.places(&look);
            let place = bench.app.table_of_photos.rows.place(photo);
            let at = if on_mark {
                Point::new(place.x + 18.0, place.y + 18.0)
            } else {
                place.center()
            };
            let (x, y) = (at.x + places.header_side, at.y + places.header * 2.0);
            bench.click(x, y);
        };
        click(&mut bench, 1, true);
        assert_eq!(chosen(&bench), [1]);
        bench.hold(Modifiers::COMMAND);
        click(&mut bench, 3, false);
        bench.hold(Modifiers::SHIFT);
        click(&mut bench, 5, false);
        bench.hold(Modifiers::empty());
        assert_eq!(chosen(&bench), [1, 3, 4, 5]);
        bench.command("a");
        assert_eq!(chosen(&bench).len(), 40);
        bench.named(Named::Escape);
        assert!(chosen(&bench).is_empty() && !bench.has_ended);

        bench.named(Named::ArrowRight);
        assert_eq!(bench.app.table_of_photos.cursor, Some(0));
        bench.hold(Modifiers::SHIFT);
        bench.named(Named::ArrowRight);
        bench.named(Named::ArrowRight);
        bench.hold(Modifiers::empty());
        assert_eq!(chosen(&bench), [0, 1, 2]);
        bench.named(Named::Space);
        assert_eq!(chosen(&bench), [0, 1]);
        // A plain click opens the photo.
        click(&mut bench, 2, false);
        assert!(!bench.app.is_at_table() && bench.app.desk().is_some());
    });
}

#[cfg(target_os = "linux")]
#[test]
fn chosen_photos_go_to_the_bin_after_a_list_and_come_back() {
    with_globals(|| {
        let folder = Folder::new("table-bin");
        shots(&folder, 9);
        let count = || fs::read_dir(&folder.0).unwrap().count();
        let mut bench = at_table(&folder);
        bench.named(Named::ArrowRight);
        bench.named(Named::Space);
        bench.named(Named::ArrowRight);
        bench.named(Named::Space);
        bench.named(Named::Delete);
        let Some(Sheet::Bin(paths)) = &bench.app.sheet else {
            panic!("nothing goes without a question");
        };
        assert_eq!((paths.len(), count()), (2, 9));
        bench.named(Named::Escape);
        assert_eq!(count(), 9);
        bench.named(Named::Delete);
        bench.named(Named::Enter);
        assert_eq!(count(), 7);
        assert_eq!(bench.app.table_of_photos.photos().len(), 7);
        assert!(said(&bench).contains("Ctrl+Z"), "{}", said(&bench));
        bench.command("z");
        assert_eq!((count(), said(&bench)), (9, "2 photos are back."));
        assert_eq!(bench.app.table_of_photos.photos().len(), 9);
        bench.command("z");
        assert_eq!(count(), 9);
    });
}

#[test]
fn a_file_that_goes_or_changes_while_the_table_is_open_does_not_surprise() {
    with_globals(|| {
        let folder = Folder::new("table-gone");
        shots(&folder, 6);
        let mut bench = at_table(&folder);
        bench.named(Named::ArrowRight);
        bench.named(Named::ArrowRight);
        let path = |bench: &Bench, place: usize| {
            let photos = bench.app.table_of_photos.photos();
            photos[place].path.clone()
        };
        // Opened when it has just gone: a sentence, and the table without it.
        fs::remove_file(path(&bench, 1)).unwrap();
        bench.named(Named::Enter);
        assert!(bench.app.is_at_table() && said(&bench).contains("no longer there"));
        assert_eq!(bench.app.table_of_photos.photos().len(), 5);
        assert_eq!(bench.app.table_of_photos.cursor, Some(1));

        // Another program writes over one: it is read again.
        let before = bench.app.table_of_photos.developed;
        blank(30, 20).save(path(&bench, 0)).unwrap();
        fs::write(folder.0.join("new.txt"), "").unwrap();
        let number = usize::MAX;
        bench.update(Message::Glanced(number, Vec::new()));
        assert_eq!(bench.app.table_of_photos.developed, before, "an old glance");
        bench.update(Message::Glanced(1, Vec::new()));
        assert_eq!(bench.app.table_of_photos.developed, before + 1);

        // The last ones go: the first screen comes back.
        for place in 0..5 {
            fs::remove_file(path(&bench, place)).unwrap();
        }
        bench.update(Message::Glanced(2, Vec::new()));
        assert!(!bench.app.is_at_table() && !bench.has_ended);
    });
}

#[test]
fn the_table_has_the_photos_of_another_folder_too() {
    with_globals(|| {
        let (own, other) = (Folder::new("table-own"), Folder::new("table-other"));
        shots(&own, 3);
        blank(9, 9).save(other.0.join("z.png")).unwrap();
        let mut bench = at_table(&own);
        bench.update(Message::TogglePreferences);
        for _ in 0..2 {
            bench.update(Message::FolderAdded(Some(other.0.clone())));
        }
        assert_eq!(bench.app.prefs.captures.others, vec![other.0.clone()]);
        bench.update(Message::TogglePreferences);
        assert_eq!(bench.app.table_of_photos.photos().len(), 4);
        // Read in place: nothing was added there.
        assert_eq!(fs::read_dir(&other.0).unwrap().count(), 1);
    });
}

#[test]
fn the_table_lies_over_the_picture_which_stays_as_it_was() {
    with_globals(|| {
        let folder = Folder::new("table-over");
        shots(&folder, 7);
        let mut bench = editing(&folder);
        arrow(&mut bench);
        bench.write("g");
        assert!(bench.app.is_at_table());
        bench.write("g");
        assert!(
            bench.app.table_of_photos.search.is_some(),
            "a letter to find"
        );
        for _ in 0..3 {
            // The field, the photo that was found, the table.
            assert!(bench.app.is_at_table());
            bench.named(Named::Escape);
        }
        assert!(!bench.app.is_at_table());
        assert_eq!(bench.objects().len(), 1);
        // Another photo asks first.
        bench.write("g");
        bench.named(Named::ArrowRight);
        bench.named(Named::Enter);
        assert!(asks_about_work(&bench));
    });
}

#[cfg(target_os = "linux")]
#[test]
fn a_photo_is_taken_out_of_the_row_to_stay_on_the_screen() {
    with_globals(|| {
        let folder = Folder::new("pile-out");
        shots(&folder, 7);
        let mut bench = with_photos(&folder, App::new(prefs(&folder)));
        bench.point_at(1040.0, 440.0);
        bench.settle();
        bench.settle();
        let row = 560.0 - 90.0;
        bench.drag_without_release(&[(1040.0, row), (900.0, 300.0), (600.0, 200.0)]);
        assert!(bench.app.notice.is_none());
        // Back in the row, nothing happens.
        bench.point_at(1000.0, row);
        bench.button(mouse::Button::Left, false);
        assert!(bench.app.notice.is_none() && bench.app.desk().is_none());
        bench.drag(&[(1040.0, row), (900.0, 300.0), (600.0, 200.0)]);
        assert!(
            said(&bench).starts_with("On the screen"),
            "{}",
            said(&bench)
        );

        // The last one of the row opens the table instead.
        bench.settle();
        bench.app.notice = None;
        bench.point_at(1040.0, row);
        bench.settle();
        bench.settle();
        let more = bench.app.photos.last().unwrap().kind;
        assert_eq!(more, Pile::AndMore(7));
        bench.click(1040.0 - 4.0 * 174.0, row);
        assert!(bench.app.is_at_table());
    });
}

#[test]
fn alt_and_enter_send_the_picture_in_its_white_frame() {
    with_globals(|| {
        let folder = Folder::new("as-photo");
        let mut bench = editing(&folder);
        arrow(&mut bench);
        let frame = |bench: &mut Bench| {
            bench.hold(Modifiers::ALT);
            bench.named(Named::Enter);
            bench.hold(Modifiers::empty());
            assert!(matches!(bench.app.sheet, Some(Sheet::Photo)));
        };
        frame(&mut bench);
        let framed = bench.app.framed.as_ref().unwrap();
        assert!(framed.photo.is_some());
        assert_eq!(framed.caption.split(':').count(), 2, "the time");
        bench.named(Named::Escape);
        assert!(bench.app.sheet.is_none() && bench.objects().len() == 1);

        // The field has the keyboard, and its words are selected.
        frame(&mut bench);
        bench.write("Mat");
        assert_eq!(bench.app.framed.as_ref().unwrap().caption, "Mat");
        bench.update(Message::TypeCaption("x".repeat(500)));
        assert_eq!(bench.app.framed.as_ref().unwrap().caption.len(), 60);

        let photo = Way::Photo("Mat".to_string());
        let wanted = bench.app.wanted(photo, document(&bench)).unwrap();
        assert_eq!(wanted.copy, Some(Copied::Picture));
        assert_eq!(wanted.photo.unwrap().words, "Mat");
        assert!(matches!(wanted.save, Some(Destination::Folder { .. })));
    });
}
