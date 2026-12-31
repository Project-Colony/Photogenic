<div align="center">

<img src="assets/icons/icon.png" alt="" width="128">

# Photogenic

**Screenshot tool with an editor for annotations.**

</div>

[![License: GPL-3.0-or-later](https://img.shields.io/badge/License-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Colony app](https://img.shields.io/badge/Colony-Graphics-purple)](https://github.com/Project-Colony/Colony)
[![Platforms](https://img.shields.io/badge/platforms-linux%20%7C%20windows%20%7C%20macOS-lightgrey)](#installation)

Photogenic captures a region, a window or a screen, then opens the picture for
annotation: arrows, rectangles, a marker, enlarged details, text, numbers and crop. A
mask replaces what it covers with invented squares, so that nobody can recover it from
the saved picture. The result goes to the clipboard and to a file.

> **Status:** 0.1.0 is the first release. It has had little use on a real desktop so
> far. At each change, the tests draw with every tool in the whole window, without a
> screen, on Linux and Windows. The CI also runs the program on a real Sway: capture,
> copy that stays after the program has closed, countdown. On macOS the tests run after
> each merge. The finished program was run on a Hyprland 0.57.2 without a screen, with
> two monitors, an NVIDIA card and simulated hands: a region over both monitors, a
> monitor at scale 1.6, a window alone, a window in full screen under the editor, the
> buttons of the notification, a table of 3,953 photos, a photo kept on the screen and
> moved to the other monitor, work taken up again after the program was killed, a mouse
> that sends 1,000 moves a second while the processor is busy. Seven pages were scrolled
> there and came out whole: 350 lines of a terminal, a log in nvim, a table of invoices,
> a site in Chromium with a fixed header, a side bar and a footer, a comic of 11,900
> pixels, a chat from its end to its start, a page that goes to the right. Not tried yet:
> niri, HDR, a real game, the file dialogs of the system, pasting into a browser or a
> chat.

![A capture with a masked area, a number and an arrow, the bar of tools and the last captures](assets/screenshots/editor.png)

## Why Photogenic

On a wlroots desktop, a screenshot is usually a command made of
[grim](https://gitlab.freedesktop.org/emersion/grim),
[slurp](https://github.com/emersion/slurp) and an editor such as
[Satty](https://github.com/Satty-org/Satty).

- Photogenic does the three steps in one program. The screen is captured before
  its window opens, so an open menu stays in the picture.
- Blur and pixelation are computed from what they cover, which leaves traces of
  it. The squares of the mask take their tints from the pixels around it. A test
  changes the hidden pixels and checks that the finished picture stays the same, also
  with a marker over a mask and an enlarged copy of one.
- On the Hyprland above, with nothing else running, the frozen screen was shown 75 to
  90 milliseconds after the start and the window drawn in less than 300.
  `PHOTOGENIC_TRACE=1` prints these times on your computer. A capture that the desktop
  never answers is given up after 3 seconds, with a message.

## What it does

Captures work on Linux with Hyprland, Sway or niri. Elsewhere, Photogenic opens
or pastes a picture and annotates it.

| Command | What it does |
|---|---|
| `photogenic region` | freezes every screen, then keeps the region you draw or the window you click |
| `photogenic window` | captures the active window (Hyprland only, the others do not say where windows are) |
| `photogenic window --alone` | the same window without what covers it, as it is at that moment |
| `photogenic screen` | captures the screen that has the keyboard |
| `photogenic again` | captures the same place as last time |
| `photogenic scroll` | captures a page longer than the screen while you scroll it. The same command again ends it |
| `photogenic picture.png` | opens a PNG, JPEG or WebP file. The file is not changed |
| `grim - \| photogenic -` | opens the picture that another program sends |
| `photogenic` | lays all your captures on a table, by day |

While you choose a region:

- A loupe shows the pixels under the pointer, 8 times larger, with their colour. `C`
  copies the colour. The pixel in the middle is always part of the region.
- The region sticks to the edges of the windows when it comes within 6 pixels. Alt
  turns this off. Shift gives a square. Space held moves the whole region.
- A digit, or a click on the size at the top right, opens a field: `1280x720` for an
  exact size, `16:9` for proportions. After a first corner, the size starts there.
- The arrow keys move a pointer by one pixel, by ten with Shift. Enter sets a corner,
  then the other.
- A region can go from one monitor to the next when both have the same scale. The
  editor then opens on the monitor where you let go.
- `R` takes the place of the last capture. `W` takes the window under the pointer
  alone. Shift+W keeps it transparent. `D` lets you choose again in 3 seconds, to
  open a menu first. `S` follows what you choose while you scroll it.

![Choosing a region: the loupe, the size and the rest of the screen in the dark](assets/screenshots/region.png)

### A page longer than the screen

`photogenic scroll`, or `S` while you choose a region, then a click on a window or a
region around the part that scrolls. Scroll at your pace, with the wheel, the keys or
the scroll bar: Photogenic only looks, 20 times a second at most. The corners of the
viewfinder stay around the region. A card beside it shows the page so far, with Done
and Cancel. Nothing is drawn inside the region.

- Going back adds nothing. Going above the place where you started adds what is there.
- A header, a footer or a side bar that stays on the screen is in the picture once, also
  when its words change on the way, like the status line of `less`.
- When Photogenic is not sure that something beside the page is a side bar, it leaves it
  as it is, repeated down the picture. A header that hides over a side bar does that.
- What the page loads late replaces the empty space it had left.
- When the page goes too fast to be followed, the card says so. If you go on, a striped
  band takes the place of the missing part. Going back over it fills it. Photogenic
  cannot see which way a large jump went, so check the order of the parts that a band
  separates.
- Rows that are all identical cannot be told apart. The card then says that it is too
  fast. A number or a date in the region is enough to follow a table.
- The first movement decides between down and to the right.
- When the region leaves no room for the card, it goes to the other monitor. With only
  one monitor, a message says before the start that a capture key ends it. It also shows
  the command that does the same.
- It stops by itself at 40,000 pixels on a side, or 200 million in all.

The strip then opens in the editor, from its top. Closing it without a copy or a file
asks first. So does Cancel on the card. `--copy`, `--output` and `--stdout` work here
too, `--cursor` does not. A rotated monitor is refused. So is a region over two
monitors.

![A page followed while it scrolls, with the card beside it](assets/screenshots/scroll.png)

### Options

These options go after a capture command:

| Option | What it does |
|---|---|
| `--copy` | copies the picture and saves it as Preferences say, without the editor. A notification has a button to annotate it and one to open the folder |
| `--output FILE` | writes this file, without the editor. An existing file is never replaced: the command fails |
| `--stdout` | writes the PNG to standard output, without the editor |
| `--json` | prints the file, the size, the monitor and the program that was captured. The title of a window is never read. For `scroll`, `missing` lists what the page lacks: `gaps`, `rest` when the largest size was reached, `screen` when the monitor stopped answering. Alone, it still opens the editor |
| `--delay SECONDS` | waits from 1 to 60 seconds. The corners of the viewfinder close over the desktop, which stays usable. They are gone before the capture |
| `--cursor` | shows the mouse pointer in the picture |
| `--transparent` | with `window --alone`, keeps what can be seen through |

The status is 0 when everything that the command asked for was done, 1 when a part of
it failed, 2 for a command that makes no sense and 3 when you cancel. A page that was
scrolled and is not whole is still copied or written: the status is 1 and the error
output says what is missing. After a failure
of `region --output FILE`, the editor opens so that the picture is not lost: the status
stays 1 unless you save it as that file.

In the editor:

- The bar has seven tools: move, arrow, rectangle, text, number, mask and crop.
  Keys 1 to 7 choose them. A second press on a tool, or on its key, shows its
  variants. The same key or the arrow keys then go from one to the next. The variant is
  for what you draw next. What you have just drawn keeps its own. To change an
  object, select it first: with the move tool, or by a right click.

  | Tool | Variants |
  |---|---|
  | Arrow | one head, two heads, a line |
  | Rectangle | outline, full, ellipse, marker, spotlight, enlarged detail |
  | Text | with an outline, plain, on a ground of its colour |
  | Number | 1 2 3, a b c, A B C, fixed |
  | Mask | invented squares, a block of colour |
  | Crop | a frame, a band to cut out |

  ![The variants of the rectangle, with an enlarged detail and an arrow tied to a number](assets/screenshots/variants.png)

- An arrow follows the curve of your hand. Shift turns it by steps of 15 degrees, three
  handles change it afterwards. A double click turns it around. With the number
  tool, this works on the arrow you have just pulled.
- A drag from a number pulls an arrow that stays tied to it. When a number is removed,
  the next ones close the gap, except with the fixed variant. The wheel over a number
  changes it. The ones after it follow. In a picture larger than the window, select
  the number first, or the wheel moves the picture.
- Shift+click starts another series of numbers. To go back to an earlier one, click one
  of its numbers. Another way to count also starts a series: after 1 2 3, choosing
  a b c gives an a. Choosing 1 2 3 again gives a 4. To count a series that is there
  in another way, click one of its numbers first.
- The marker goes straight along a line of text. It keeps black letters black and
  white letters white, also when the line goes from a light window to a dark one.
  Everything outside of the spotlights is darker. An enlarged detail is 2 to 6 times
  larger, by the wheel. It moves apart from its frame.
- A text goes to a new line when you pull its side, or once it is as wide as the
  picture. A double click opens it again.
- Every object can be moved, changed or deleted until the end. Shift+click or a frame
  around them selects several. Ctrl+D copies them, Page Up and Page Down change which
  one is above. With another tool than move, only the handles of the selected object
  can be caught, so you can draw over it. Undo and redo have no limit. What was cropped
  can come back too.
- With the crop tool, Enter keeps the crop and goes back to the tool from before.
  The next Enter ends the work. A corner of the viewfinder can be dragged with any
  tool, which crops too.
- The second variant of the crop tool cuts a band out. Drag across the picture, up and
  down or sideways: what you go over leaves. The two halves join under your hand.
  What was drawn on the band goes with it. The rest follows. A torn line marks the
  join, which the variants of the tool and Preferences can turn off. With this tool, a
  click on the round handle of a join puts the band back with its drawings. A band at
  the end of the picture is a crop.
- A picture much longer than the window opens at full width, from its top. The wheel,
  Page Up, Page Down, Home and End go through it. A small view of the whole takes the
  place of the photos: press or drag on it to go somewhere. Files up to 256 MB, 200
  million pixels and 40,000 pixels on a side can be opened.
- There are eight colours and three thicknesses: click the colour in use to see
  them. The wheel over the colours changes the thickness. A shape whose colour would be
  lost on the picture gets a thin edge, which Preferences can turn off. A colour or a
  thickness also changes what is selected, which includes what you have just drawn.
- The bar fades when a stroke comes near it. It goes to the top of the window when it
  would hide the lower edge of the crop. `H` held hides everything but the picture.
- The round button, or Enter, copies the picture, saves it as a new PNG in
  `Pictures/Photogenic` and closes. A right click on it copies or saves without
  closing. A file is never replaced. The copy stays available after the
  program has closed.
- Ctrl+Shift+C saves the picture and copies its file: a file manager pastes the file,
  a terminal its path, a chat the picture.
- Alt+Enter ends the work in the white frame of a photo, with the time or a line that
  you type under it. This photo is what is copied. It is saved next to the plain
  picture as `...-photo.png`.
- The last five captures lie in the corner as photos. Click one to open it. The last
  one of the row says how many there are behind it. It opens the table.
- A right click on the picture opens a menu with undo, redo, close, the list of the
  keys (F1) and what can be done with the object under the pointer. Everything can be
  done from the keyboard too.

![A crop in progress, with its size in the corner](assets/screenshots/crop.png)

### The photos

`photogenic` alone, or `G` in the editor, lays every capture on a dark table, by day,
with the number and the size of each month. Preferences can add other folders, such as
the one of the tool you used before. They are read where they are. The date comes from
the name of the file when it has one, or else from the file itself.

- Type a date or a part of a name to go there: `12/11`, `november`, `firefox`. A date
  starts with the day. The other photos turn pale. The arrow keys go from one match
  to the next. Photogenic only writes the name of the program in its files when
  Preferences ask for it. Most other tools never do.
- Click or Enter opens a photo. Escape and Enter then come back to the table. Ctrl+click,
  Space or the round mark on a photo choose several.
- `C` copies the picture, or the files when there are several.
- Delete lists the chosen photos, then moves them to the bin of your system. Ctrl+Z
  puts them back until the window closes. On Windows, the Recycle Bin does that.

![The table of the photos, with one of them chosen](assets/screenshots/table.png)

What you draw on a photo can be changed again for 30 days: open it from the pile or the
table. Its arrows, texts and numbers are still objects. Under the pointer, such a
photo says "Open and change". Masks, crops and cuts are final. They are in the pixels.
What they hide is not kept with them. An object that a mask covers goes into the pixels,
with the ones that touch it. So does a text that the crop cuts. A sentence says so when
you open the photo again. When another program has changed the file since, the photo opens
flat, with a sentence too. Enter on a photo that you did not change copies it and saves no
second file.

If Photogenic or the desktop stops while you draw, the work waits on top of the pile and
on the table, with a dot, until you log out. This uses the session folder
(`XDG_RUNTIME_DIR`), which only Linux has.

A mask placed on a photo that was already saved, or copied, does not change the first
one. When you finish, Photogenic names the file that still shows what you masked and can
move it to the bin. If you kept it on the screen, it leaves the screen too. A clipboard
history may have kept an earlier copy: Photogenic does not touch it.

`P` on a photo, or a drag out of the open pile, keeps it on the screen: above the
windows, on every workspace, under a game in full screen. Drag it anywhere, also to the
other monitor. The wheel changes its size. A double click opens it. A middle click or
the cross in its corner removes it. `P` again removes it too. There can be eight at a
time. They appear in captures. This works on Hyprland, Sway and niri.

A click on the program's name opens Preferences: the folder of the captures, the
name of the program at the end of the file names, the mouse pointer in captures, the
Colony themes, text size, high contrast, a dyslexia-friendly font, reduced motion,
and English or French. Preferences also show the lines that put Photogenic on the
Print Screen key of Hyprland, Sway or niri, with the file where these lines go. On
Hyprland they first free the key, or the tool that had it would start too. Photogenic
never changes the configuration of your desktop.

Limits of 0.1.0:

- No capture on Windows, macOS, GNOME or KDE Plasma.
- On Hyprland, a game in full screen stays so under the editor. Elsewhere the editor
  can take it out of full screen. `screen --copy` and `window --copy` open no window.
- A region cannot go over two monitors of different scales.
- The keys work once the window of Photogenic is there, about 0.3 seconds after the screen
  has frozen. That takes longer on a very busy computer. What the mouse does before that
  is not lost: a region goes on and a right click cancels.
- A page can only be followed when it moves by whole pixels and shows some of the last
  picture in the next one. A film in the page is not a problem, a page that zooms or
  fades is.
- The colour profile of an opened picture is ignored.

## Installation

### Via Colony (recommended)

Install [Colony](https://github.com/Project-Colony/Colony), open the **Graphics**
category and install Photogenic. Colony checks the signature before it installs, then
brings the updates.

### Direct download

Take the file for your system from the
[latest release](https://github.com/Project-Colony/Photogenic/releases/latest). Each one
comes with a `.sig`, a `.meta` and a `.meta.sig`.

| System | File |
|---|---|
| Linux (x86_64) | `photogenic-linux` |
| Windows (x86_64) | `photogenic-windows.exe` |
| macOS (Apple Silicon) | `photogenic-macos` |
| macOS (Intel) | `photogenic-macos-x86` |

There is no installer. The file for Linux needs glibc 2.39 or newer, which Ubuntu 24.04
and Debian 13 have. On Windows and macOS, Photogenic opens or pastes pictures and
annotates them: the captures are for Linux.

The files are not signed by Apple or Microsoft, so both systems warn at the first start.

- Linux: `chmod +x photogenic-linux && ./photogenic-linux`
- macOS: `chmod +x photogenic-macos`, then
  `xattr -d com.apple.quarantine photogenic-macos` and `./photogenic-macos`. Without the
  second command, macOS 15 blocks the first start until you allow it in **System Settings
  > Privacy & Security > Open Anyway**.
- Windows: if SmartScreen shows "Windows protected your PC", click **More info > Run
  anyway**.

Then put Photogenic on the Print Screen key: the first screen and Preferences show the
lines to copy.

### Build from source

```bash
git clone https://github.com/Project-Colony/Photogenic
cd Photogenic
cargo build --release
```

Requires Rust 1.100 or newer. The binary is `target/release/photogenic`
(`photogenic.exe` on Windows).

On Linux you also need a C compiler (gcc or clang). You need no development package:
Wayland, X11 and the graphics drivers are loaded when the program starts.

Before you open a pull request, run what CI runs:

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

The rest is in the
[contributing guide](https://github.com/Project-Colony/.github/blob/main/CONTRIBUTING.md)
that every Project Colony repository shares.

## Code signing policy

Every asset of a release is signed by the Project Colony organisation in CI, never on
a developer machine. It comes with three more files:

| File | What it is |
|---|---|
| `<asset>.sig` | an ed25519 signature over the asset, made with the organisation's release key |
| `<asset>.meta` | three lines binding the asset to its file name, its sha256 and the release version |
| `<asset>.meta.sig` | an ed25519 signature over the `.meta` |

The private key is an organisation secret, used only by the shared
[sign-and-publish workflow](https://github.com/Project-Colony/Project-Colony-Resources/blob/main/.github/workflows/sign-and-publish.yml)
in a job that builds nothing; the jobs that compile Photogenic never see it.
Colony checks all three files before it installs or updates Photogenic. It
refuses a release older than the one installed. To check a download yourself
with OpenSSL 3 (the same commands work for every asset):

```bash
cat > colony-release.pub <<'EOF'
-----BEGIN PUBLIC KEY-----
MCowBQYDK2VwAyEARNjg3Nn8H6/aBg1unwGjkUTcrdTxERNefVaqU8cFu0s=
-----END PUBLIC KEY-----
EOF
a=photogenic-linux
openssl pkeyutl -verify -pubin -inkey colony-release.pub -rawin -in "$a" -sigfile "$a.sig"
openssl pkeyutl -verify -pubin -inkey colony-release.pub -rawin -in "$a.meta" -sigfile "$a.meta.sig"
cat "$a.meta"     # version=<tag>, asset=<file name>, sha256=<digest>
sha256sum "$a"    # the digest must equal the sha256 line
```

How releases are built, signed and published:
[design/releases.md](https://github.com/Project-Colony/Project-Colony-Resources/blob/main/design/releases.md#5-signing).

## Privacy

Photogenic sends no telemetry, no analytics and no crash reports. It has no
network code and connects to no server.

| Data | Stored or sent | Where and why |
|---|---|---|
| Your captures | stored on this computer | `Pictures/Photogenic` (or the name of that folder in your language), or the folder you choose, one PNG for each. The photos in the corner are made from these files and kept nowhere. The file holds the pixels and nothing about you or the program. What you delete on the table goes to the bin of your system |
| The copied picture | kept in memory | by a small process without a window, which ends when something else is copied. A clipboard history can keep its own copy |
| What can still be changed in a photo | stored on this computer | `negatives` in the data folder, which only you can open. It holds the picture with its masks and its crop, then the list of your arrows, texts and numbers. Written when you save a picture that you drew on, erased after 30 days or beyond 500 MB, or at once from Preferences, where you can also turn it off. When the photo goes to the bin from the table, this waits one day for it to come back, then goes at the next start |
| Work in progress | kept in memory | `photogenic-unfinished-...` in the session folder, in the same form. Erased when you finish or give up. Also erased when you log out |
| Photos kept on the screen | kept in memory | by one small process, which ends with the last photo |
| Your preferences | stored on this computer | `preferences/preferences.json` in the config folder, with the last tool, its variant and the last colour, written when you change one, open your first picture or close the window. Read at launch |
| The place of the last capture | stored on this computer | `last-frame.json` in the data folder: the name of the monitor, its resolution and four numbers. Written when a capture is copied or saved, for `photogenic again` |
| Log | stored on this computer | `photogenic.log` in the data folder: the version, then warnings and errors from the program and its graphics libraries. Each launch starts the file over |

| Platform | Config folder | Data folder |
|---|---|---|
| Linux | `~/.config/Colony/Photogenic/` | `~/.local/share/Colony/Photogenic/` |
| Windows | `%LOCALAPPDATA%\Colony\Photogenic\` | the same |
| macOS | `~/Library/Application Support/Colony/Photogenic/` | the same |

The About category of Preferences shows both paths. Delete the preferences file
to go back to the defaults.

This program will not transfer any information to other networked systems
unless specifically requested by the user or the person installing or operating
it.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
