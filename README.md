<div align="center">

# Photogenic

**Screenshot tool with an editor for annotations.**

</div>

[![License: GPL-3.0-or-later](https://img.shields.io/badge/License-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Platforms](https://img.shields.io/badge/platforms-linux%20%7C%20windows%20%7C%20macOS-lightgrey)](#installation)

Photogenic captures a region, a window or a screen, then opens the picture for
annotation: arrows, rectangles, text, numbers and crop. A mask replaces what it
covers with invented squares, so that nobody can recover it from the saved
picture. The result goes to the clipboard and to a file.

> **Status:** no release yet. The whole program has only run on simulated Wayland
> desktops, not on a real one.

## What it does

Captures work on Linux with Hyprland, Sway or niri. Elsewhere, Photogenic opens
or pastes a picture and annotates it.

| Command | What it does |
|---|---|
| `photogenic region` | freezes the screen, then keeps the region you draw or the window you click |
| `photogenic window` | captures the active window (Hyprland only, the others do not say where windows are) |
| `photogenic screen` | captures the screen that has the keyboard |
| `photogenic picture.png` | opens a PNG, JPEG or WebP file. The file is not changed |
| `grim - \| photogenic -` | opens the picture that another program sends |
| `photogenic` | opens a window with the last captures |

With `--copy` after a capture command, the picture is copied and saved without
the editor, and a notification says so.

In the editor:

- The bar has seven tools: move, arrow, rectangle, text, number, mask and crop.
  Keys 1 to 7 choose them. An arrow follows the curve of your hand.
- Every object can be moved, changed or deleted until the end. Undo and redo have
  no limit. What was cropped can come back too.
- With the crop tool, Enter keeps the crop and goes back to the tool from before.
  The next Enter ends the work.
- There are eight colours and three thicknesses: click the colour in use to see
  them. On a light ground, a light shape gets a thin dark edge.
- The round button, or Enter, copies the picture, saves it as a new PNG in
  `Pictures/Photogenic` and closes. A right click on it copies or saves without
  closing.
  A file is never replaced, and the copy stays available after the program has
  closed.
- The last five captures lie in the corner as photos. Click one to open it.
- A right click on the picture opens a menu with undo, redo, delete, the list of
  the keys (F1) and close. Everything can be done from the keyboard too.

A click on the program's name opens Preferences: the folder of the captures, the
mouse pointer in captures, the Colony themes, text size, high contrast, a
dyslexia-friendly font, reduced motion, and English or French. Preferences also
show the lines that put Photogenic on the Print Screen key of Hyprland, Sway or
niri, and the file they go to.
Photogenic never changes the configuration of your desktop.

`photogenic --version` and `--help` print and exit. A wrong argument exits with
code 2, a capture that fails without the editor with code 1.

## Installation

There is nothing to install yet, neither in
[Colony](https://github.com/Project-Colony/Colony) nor on the releases page.

### Build from source

```bash
git clone https://github.com/Project-Colony/Photogenic
cd Photogenic
cargo build --release
```

Requires Rust 1.100 or newer. The binary is `target/release/photogenic`
(`photogenic.exe` on Windows).

On Linux you also need a C compiler (gcc or clang), and no development package:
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

No release exists yet. When one does, every asset on its page is signed by the
Project Colony organisation in CI, never on a developer machine, and comes with
three more files:

| File | What it is |
|---|---|
| `<asset>.sig` | an ed25519 signature over the asset, made with the organisation's release key |
| `<asset>.meta` | three lines binding the asset to its file name, its sha256 and the release version |
| `<asset>.meta.sig` | an ed25519 signature over the `.meta` |

The private key is an organisation secret, used only by the shared
[sign-and-publish workflow](https://github.com/Project-Colony/Project-Colony-Resources/blob/main/.github/workflows/sign-and-publish.yml)
in a job that builds nothing; the jobs that compile Photogenic never see it.
Colony checks all three files before it installs or updates Photogenic, and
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

| Data | Stored or sent | Where, and why |
|---|---|---|
| Your captures | stored on this computer | `Pictures/Photogenic` (or the name of that folder in your language), or the folder you choose, one PNG for each. The photos in the corner are made from these files and kept nowhere. The file holds the pixels and nothing about you or the program |
| The copied picture | kept in memory | by a small process without a window, which ends when something else is copied. A clipboard history can keep its own copy |
| Your preferences | stored on this computer | `preferences/preferences.json` in the config folder, with the last tool and colour, written when you change one, open your first picture or close the window, and read at launch |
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
