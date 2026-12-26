# Working on PrintCraft

## Layout

PrintCraft is one Rust crate with two programs:

| Program | Source | What it is |
|---|---|---|
| `printcraft` | `src/main.rs` | The app (egui / eframe). Also the browser version. |
| `printcraft-web` | `src/bin/printcraft-web.rs` | The Google Images window (desktop only; see below). |

Main parts of `src/`:

| File | Contents |
|---|---|
| `app.rs` | The app state, tabs, undo, and every action (`Act`) |
| `chrome.rs`, `modern.rs` | Menus, toolbars, tool panel (Classic layout) and the Modern layout |
| `canvas.rs` | The page: drawing, selecting, moving, rulers and guidelines |
| `dialogs.rs`, `windows.rs` | Pop-up windows (pictures, headlines, photo editor, print, settings...) |
| `model.rs`, `kinds.rs` | The design (`.pcraft` is this as JSON) and the project kinds and paper sizes |
| `raster.rs`, `effects.rs`, `export.rs` | Drawing a design to pixels, effects, PDF / picture output and printing |
| `fonts.rs`, `online.rs`, `ai.rs` | Fonts, online fonts and pictures, optional AI pictures |
| `photo.rs`, `photo_editor.rs` | Photo changes (crop, color, effects, cut-outs) and the Photo Editor window |
| `update.rs` | Update checker: finds the release file matching this install, downloads, checks the SHA-256, installs |
| `templates.rs` | Ready-made designs (built in code; see `--design-sheet` below) |
| `calendar.rs` | Calendar maker: dates, US holidays, month grids |
| `merge.rs` | Address merge fields («Name», «Address»…) filled in per person when printing |
| `report.rs` | Report a Problem or Suggest an Idea: fills in a GitHub issue form (field ids match `.github/ISSUE_TEMPLATE`) |
| `widgets.rs` | Shared controls; `widgets::slider` / `widgets::number` add mouse-wheel and arrow-key control |
| `legacy/` | Readers for older project files (`.sig` and siblings) and `.CDT` art packs |
| `platform.rs` | Everything that differs between the desktop and browser versions |

Numbers and rules (paper sheets, effects, fold layouts) are in
[DESIGN.md](DESIGN.md); the older file formats in [FORMATS.md](FORMATS.md);
plans in [ROADMAP.md](ROADMAP.md).

## Building

```sh
cargo build --release
cargo test
```

Linux needs the development packages for the window and the web engine:

- Fedora: `sudo dnf install gtk3-devel webkit2gtk4.1-devel libxkbcommon-devel`
- Debian / Ubuntu: `sudo apt install libgtk-3-dev libwebkit2gtk-4.1-dev libxkbcommon-dev`

### Browser version

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
trunk serve web/index.html            # http://127.0.0.1:8080, rebuilds on change
trunk build web/index.html --release  # static site in web/dist
```

In the browser, opening a file uses an upload button and saving downloads
the file. Settings are kept in the browser. Printing downloads a PDF to
print from. These need the desktop app: content packs, My Art, the Google
Images window, AI pictures and choosing a printer.
`src/platform.rs` holds both versions of each of these.

### Android app

`android/` is a small app with one screen: a web view showing the browser
version, which is packed inside. `MainActivity.java` serves it its files and
does what a web page can't (saving, printing, files from other apps, the Back
button). The page's side is `PrintCraftApp` in `web/index.html`, and the
app's side is `in_app()` in `src/platform.rs`.

```sh
android/build.sh            # a test app; installs beside the real one
android/build.sh release    # the real one
```

It needs the Android SDK (`ANDROID_HOME`) and Java 17 or newer. A release is
signed when `android/keystore.properties` is there (`storeFile`,
`storePassword`, `keyAlias`, `keyPassword`; git ignores it) and comes out
unsigned otherwise. The release workflow makes that file from the secrets
`PRINTCRAFT_KEYSTORE_BASE64` and `PRINTCRAFT_KEYSTORE_PASSWORD`, and stops if
the app isn't signed with PrintCraft's key. The version comes from
`Cargo.toml`.

### Windows from Linux or macOS

`scripts/build-windows.sh` makes a portable Windows x86_64 zip with
[cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild) (Zig 0.13 on
the `PATH` or in `.tools/`, plus `rustup target add x86_64-pc-windows-gnu`).
Without a Windows resource compiler the `.exe` has no icon; the release
builds on GitHub have one.

### Releases

Pushing a tag like `v0.1.0` runs `.github/workflows/release.yml`, which builds
Linux (x86_64, arm64: `.deb`, `.rpm`, `.flatpak`, `.AppImage`, `.tar.gz`), Windows
(x86_64: `.msi`, setup `.exe`, portable `.zip`; arm64: setup `.exe`, portable
`.zip`), macOS (one universal `.dmg` and `.app.zip`), Android (`.apk`) and the
web version, and attaches them to a GitHub release. `.github/workflows/pages.yml` publishes the
web version to GitHub Pages on the same tag. Keep `version` in `Cargo.toml`
in step with the tag.

Flatpak locally (uses the GNOME runtime, which includes WebKitGTK):

```sh
flatpak-builder --user --install-deps-from=flathub --install build-flatpak packaging/flatpak/org.printcraft.PrintCraft.yml
flatpak run org.printcraft.PrintCraft
```

## The Google Images window

Google only answers real web browsers (a direct request gets "turn on
JavaScript"), so the search runs in `printcraft-web`, which uses the
computer's own web engine through [tao](https://github.com/tauri-apps/tao)
and [wry](https://github.com/tauri-apps/wry): WebKitGTK on Linux, WebView2 on
Windows, WebKit on macOS. It adds a "+ Add to my project" button over
pictures and writes each pick as a line of JSON on standard output;
PrintCraft reads it and adds the picture (`data:` addresses are decoded, web
addresses downloaded). Cookies (consent, robot check) are kept in
PrintCraft's data folder under `web/`.

The main program doesn't link the web engine. If the companion is missing or
can't start, the search opens in the browser instead and PrintCraft watches
the clipboard for a copied picture. Ship `printcraft-web` beside
`printcraft` (every release package does). Self-test:
`PRINTCRAFT_WEB_SELFTEST=1 printcraft-web <address>`.

## Checking the look

`printcraft --screenshot out.png` opens a sample design, saves a picture of
the window and quits. Switches (environment variables):

| Variable | Values |
|---|---|
| `PRINTCRAFT_SAMPLE` | `card` (a 3-page card), `calendar` (a filled month), `lines` (every line style and flourish), `blends` (gradients and tables), `paragraphs` (line spacing and indents); otherwise a poster |
| `PRINTCRAFT_LAYOUT` | `modern` or `touch` |
| `PRINTCRAFT_FRAMES` | frames to draw before the picture is taken, when something has to download first |
| `PRINTCRAFT_SIZE` | the window's size, such as `390x844` (phone-sized windows get the phone layout, `phone.rs`) |
| `PRINTCRAFT_SHEET` | phone layout: opens the `add`, `text`, `photos`, `design`, `more` or `project` sheet |
| `PRINTCRAFT_TOUCH` | `1`: the touch layout at any size, as on a tablet |
| `PRINTCRAFT_TOOL` | phone layout: opens a tool's panel (`font`, `color`, `more`...) for what's selected; `PRINTCRAFT_OPEN=ring` shows the ring |
| `PRINTCRAFT_PAGES` | `legacy` (one page at a time) or `tiled` (side by side) |
| `PRINTCRAFT_LOOK` | `dark` |
| `PRINTCRAFT_DRAWER` | Modern layout: opens rail drawer N (0 Design … 8 All Tools) |
| `PRINTCRAFT_ACCENT` | `teal` (the default), `berry`, `blue` or `plum` |
| `PRINTCRAFT_RULERS` | `1`: the touch layout's rulers, with two guidelines |
| `PRINTCRAFT_PROJECTS` | how many projects are open |
| `PRINTCRAFT_TABS` | presses Tab N times (to check the keyboard focus ring) |
| `PRINTCRAFT_OPEN` | `google` (the Pictures window), `new` / `new-calendar` (New Project), `pagesetup`, `report`, `update` (a real check), `update-found` (a made-up new version), `missing-fonts` (the offer to get a design's fonts), `save`, `quit` and `recover` (the questions about unsaved work), `settings[:<section>]` (0 Look … 6 Troubleshooting), `drop-choice` (a picture dropped onto a picture), `components` (every control in the current style), `color:<0|1|2>` (the color chooser on its Swatches, Custom or Goes with tab), `table` and `table-typing` (with the `blends` sample: a table with cells chosen, or being typed in), `typing` (the first text box being typed in), `tool:<words>` (runs the first tool or menu item whose name has those words, e.g. `tool:address book`), `welcome` (the start window), or `photo:<tool>[:<cut-out tool>]` (the Photo Editor on a made-up photo; tools 0 crop … 5 cut out, 6 touch up; cut-out tool 0 starts with a heart shape, 2 with a magic-wand pick; touch up starts with the blue ball touched out, zoomed in with `photo:6:2`) |

A check picture never changes anything outside the app: settings aren't
saved, and web pages, folders, file pickers, printers and the clipboard are
left alone (`platform::DRY_RUN`).

### The test sweep

`cargo test sweep -- --ignored --nocapture --test-threads=1` runs the whole
app without a window (`src/sweep.rs`, a few minutes):

- **every click**: each tool and menu item with nothing selected and with
  each kind of item selected; in every window that opens, each button,
  chip, switch and tab is clicked in turn (each from a fresh start) and
  text is typed into each field. Crashes fail it. It also lists buttons
  that overlap or reach off the screen, and Cancel/Close/Done/OK buttons
  that leave their window open; items in scrolling lists show up there
  too, so read those notes with screenshots at hand.
- **layout** (`cargo test sweep_layout -- --ignored --nocapture`, no
  clicking, so it's quick): opens every window, including each step of
  updating and windows with long names, on a big and a small screen, and
  fails if words or buttons overlap.
- **every look**: each tool's window in both looks, with every accent, in
  both layouts.
- **Tab**: with a window open, Tab stays inside it.
- **the bar over the selection**: its buttons answer a mouse click, and
  windows cover it, in both layouts.
- **tables**: click, type, Tab, Shift+click, merge, undo and drag a line,
  in both layouts.
- **the phone layout**: at three phone sizes, every sheet opens and closes,
  nothing overlaps, and adding and typing work.
- **the phone's tools** (`phone_tools.rs`), upright and sideways: every tool for every kind of item
  fits, overlaps nothing and closes.
- **the phone's windows**: every window, as a panel, at four phone and four tablet sizes:
  nothing hangs off or overlaps, and it swipes away. `SWEEP_ONLY=0` to `7`
  checks one size, to run them side by side.
- **rulers for fingers**: a tap adds a guideline, a finger slides it, its ×
  removes it.
- **many projects**: 2 to 12 tabs never cover each other or the saved
  note, and a phone's list of projects switches and closes them.
- **the phone's Photo Editor**: one finger touches up, two zoom.
- **the phone's Borders**: a border goes on the page as it's chosen, and
  each choice undoes in one step.
- **touch**: on the phone layout, tap, drag, lasso, pinch, two-finger move,
  the ring (`ring.rs`), swiping menus away, and typing
  with the on-screen keyboard up.
- **Online Fonts** (`sweep_online_fonts`, needs the internet): the whole
  list scrolls, and previews load at its end and in a search.
- **the Gradient window**: changes show on the page and undo in one step.
- **Touch Up and zoom**: in the Photo Editor, a drag paints one touch-up
  (the right button doesn't), Ctrl + scroll zooms, and a right-button drag
  moves around.

`SWEEP_ONLY=<words>` limits the clicking to tools whose names have those
words; `SWEEP_VERBOSE=1` prints each click. The sweep finds controls the
way screen readers do, so drawn controls need `widgets::named`. It points
home, settings and data at a scratch folder and turns on
`platform::DRY_RUN` and `OFFLINE`, so it never touches real settings,
pictures, printers or the internet.

The color pairs in `theme.rs`'s contrast test cover both looks and every
accent; add a pair there when a new combination of colors appears.

`printcraft --design-sheet out.png` draws every ready-made design on one
picture, for checking them after a change.

`printcraft --export <project> <out.pdf|out.png>` converts without a window,
which is handy for checking how an older project file is read.

## Graphics and starting up

`gfx.rs` chooses how the window is drawn. Windows never uses Vulkan (an older
Intel driver crashed the whole program while Vulkan started): Direct3D 12,
then OpenGL, then software (WARP) when there's no usable graphics chip. A
`graphics-starting` note is written in the data folder just before the window
opens and removed after three frames; a start that finds it switches to
software drawing and saves that. On Windows a watcher process starts the
real one and relaunches it with software drawing if it exits before drawing,
so the first start already recovers. Everything is logged to `startup.log`,
which problem reports attach.

| Variable | Effect |
|---|---|
| `PRINTCRAFT_GRAPHICS` | `software` or `auto`, overriding Settings (and skipping the watcher) |
| `WGPU_BACKEND` | `dx12`, `gl`, `vulkan`, `metal`: which backends to try |
| `PRINTCRAFT_TEST_CRASH` | abort just before the window opens in automatic mode (tests the recovery) |
| `PRINTCRAFT_TEST_QUIT` | close as soon as the window is up |
| `PRINTCRAFT_PRINT_TO_FILE` | Windows: send a printout to this file instead of paper (used with `printcraft --print-test "Microsoft Print to PDF"`) |

Windows builds link the C runtime statically (`.cargo/config.toml`), so they
don't need the Visual C++ Redistributable; CI checks this.

## Updates

`update::detect` works out how the running copy was installed (Windows
setup/MSI/portable, macOS app, AppImage, Flatpak, .deb, .rpm, tarball) and
`Release::asset_for` picks the release file with the same package type and
processor, using the names from `.github/scripts/release-names.sh`; keep the
two in step. Downloads go to the Downloads folder and are checked against the
`sha256:` digest GitHub lists for each release file. The Flatpak installs its
update through `flatpak-spawn --host` (the manifest allows
`org.freedesktop.Flatpak`).

## Ruler guidelines and pages

Guidelines are stored per page in the `.pcraft` file (`guides`) and never
drawn when printing or exporting. Click a ruler to add one; drag its marker
along the ruler (1/16-inch steps); remove it with its ×, Delete, or by
dragging the marker more than about 40 points off the ruler. Items snap to
them. Rulers mark down to 1/16 inch when the marks are at least 5 points
apart.

Every page is shown in the workspace (in a list, or side by side); Settings >
Pages > Legacy Pages shows one page at a time with page buttons along the
bottom. Pressing on another page makes it the page being edited; the rulers
and guidelines follow it.

## Private test files

Keep real projects and art collections in `corpus/` (ignored by git). Don't
commit anyone's projects or purchased art; describe file contents in issues
instead.
