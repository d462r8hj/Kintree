# Backlog – Kintree

Work that has to be done on a particular machine. Clone the repository there, start Claude Code in the
project folder and say **“Work through the Linux tasks in BACKLOG.md”**. Tick off what is done and commit,
so the other machines see the state. Tracking issue: #5.

```sh
git clone git@github.com:d462r8hj/Kintree.git && cd Kintree
```

## State (9 Dec 2026)

| Part | State |
|---|---|
| Core `core/` (`kintree-core`): model, Gramps XML / gpkg / GEDCOM, tools, JSON interface `kt_call` | ✅ PR #6 (issue #1) – merge first |
| egui app `src/` (all platforms, web, Android) | ✅ on the core; Linux build fixed (L0) |
| Windows: WinUI 3 `windows/Kintree` | ✅ PR #7 (issue #2) – the reference for the other native apps |
| macOS: SwiftUI `macos/` | ✅ first version (11 Dec 2026): `macos/build.sh` → `dist-mac/swiftui/Kintree.app` (universal); open: DMG, decide whether it replaces the egui app on the Mac (issue #3) |
| Linux: GTK 4 + libadwaita `linux/` | ✅ first version (11 Dec 2026), checked on the Steam Deck; open: L9, L11, L12 |

For every native front end:
- Talk to the core only through its API: in Rust directly (`kintree_core::call(json)` or the modules), from
  other languages through `kt_call` / `kt_free` (`core/include/kintree.h`). All commands: `docs/core-api.md`.
  If a front end needs something new, add it to `core/src/ffi.rs`, document it and keep the egui app working.
- German texts are the keys; English comes from `core/src/i18n_en.rs`, texts only one front end shows from its
  own file (Windows: `windows/Kintree/Strings/windows.json`, checked by `windows/tools/check-strings.py`).
- Feature and shortcut list to match: `windows/README.md`.

---

## 🐧 Linux (GTK 4 + libadwaita) – issue #4

Goal: a GNOME-style app (GNOME HIG) on the shared core that replaces the egui window on Linux. Rust with
`gtk4-rs` + `libadwaita` (optionally Relm4), so the core is linked as a normal crate, no C interface needed.

Requirements (Arch): `sudo pacman -S rust gtk4 libadwaita pkgconf flatpak-builder`
(Debian/Ubuntu: `libgtk-4-dev libadwaita-1-dev pkg-config`; Fedora: `gtk4-devel libadwaita-devel`).

- [x] **L0 CI and egui on Linux:** the `desktop (ubuntu-latest)` job fails with “The platform you're compiling
      for is not supported by winit”: `eframe` is used with `default-features = false`, so neither the `x11`
      nor the `wayland` feature of winit is on. Add `"wayland", "x11"` to the eframe features for Linux in
      `Cargo.toml`, check `cargo test --workspace` and `cargo build --release` on Linux, and that the CI job
      turns green. (Was left alone on Windows on purpose.)
- [x] **L1 Skeleton:** new workspace member `linux/` (crate `kintree-gtk`, binary `kintree-gtk`) depending on
      `kintree-core`; `AdwApplication` with app id `io.github.d462r8hj.Kintree`, `AdwApplicationWindow` with
      `AdwToolbarView` + `AdwHeaderBar`, window title = file name (• when changed), `AdwToastOverlay` for
      messages. Welcome as `AdwStatusPage` (New tree, Open …, Look at the example, recent files).
- [x] **L2 Navigation and people:** `AdwNavigationSplitView`: sidebar with views (People, Pedigree,
      Descendants), lists (Families, Events, Places, Sources, Notes, Repositories) and Tools; content
      “People” as a nested split view: `GtkListView` with `GtkSearchEntry` filter, person page as boxed
      lists / `AdwPreferencesGroup` (events, parents, siblings, partners and children, notes). Collapses to one
      pane on narrow windows (`AdwBreakpoint`).
- [x] **L3 Editing:** `AdwDialog` for a person (`AdwEntryRow` for names, `AdwComboRow` gender, birth/death date
      and place, private switch), event dialog (type, free-text date with the preview from `date_parse`,
      place with completion), add relatives (father, mother, partner, child, sibling), delete with
      `AdwAlertDialog`; undo/redo through the core.
- [x] **L4 Files:** `GtkFileDialog` (goes through the portals, also in Flatpak) for open, save, save as,
      export (format + “leave out private” / “protect living”); drag and drop of .gramps/.gpkg/.ged; recent
      files; ask to save on close (`close-request`).
- [x] **L5 Charts:** pedigree with 3–6 generations: boxes as `GtkButton`s in a `GtkFixed` inside a
      `GtkScrolledWindow` (keyboard and Orca work like on Windows), lines drawn by a `GtkDrawingArea` below,
      zoom with Ctrl+Plus/Minus and pinch (`GtkGestureZoom`). Descendants as `GtkTreeListModel` + `GtkListView`.
- [x] **L6 Lists, tools, preferences:** list pages with forms; tools (relationship, duplicates + merge,
      unused entries, birth-year estimates, renumber IDs, sort events); `AdwPreferencesDialog` (language,
      researcher/e-mail). Colour scheme and accent follow the desktop (`AdwStyleManager`), no own switch needed.
- [x] **L7 GNOME shortcuts:** Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S, Ctrl+E, Ctrl+Z / Ctrl+Shift+Z (GNOME
      redo), Ctrl+F, Ctrl+Shift+N new person, F2, Delete, Alt+1…9 views, Ctrl+W close, Ctrl+Q quit, Ctrl+,
      preferences, F10 primary menu, Ctrl+? shortcuts dialog (`AdwShortcutsDialog` / `GtkShortcutsWindow`),
      F11 full screen. Shortcuts must not fire while typing in an entry.
- [x] **L8 Texts:** same pattern as Windows: German keys, English from `core/src/i18n_en.rs` plus
      `linux/strings/linux.json`; a check script like `windows/tools/check-strings.py`.
- [ ] **L9 Accessibility and display:** walk through with Orca (names of list rows and chart boxes, headings),
      keyboard only, HiDPI and fractional scaling, high contrast, Wayland and X11, GNOME and KDE Plasma.
- [x] **L10 Test mode:** `kintree-gtk --demo` and `--screenshot <file>` with `KINTREE_VIEW`, `KINTREE_LANG`,
      `KINTREE_CONFIG_DIR` (as on Windows), so screens can be checked without clicking.
- [ ] **L11 Packaging:** Flatpak manifest (`org.gnome.Platform`, portals instead of file system access,
      `flatpak-cargo-generator` → `cargo-sources.json`), `.desktop`, icon, metainfo with screenshots, MIME
      types for `.gramps`, `.gpkg`, `.ged`; optional AUR `PKGBUILD`. Release step in the build scripts.
- State of the GTK app (11 Dec 2026): all of L1–L8 and L10 work in a first version. Deviations: the
  descendants are nested expanders instead of a `GtkTreeListModel`; the shortcuts dialog is an `AdwDialog`
  with a list; preferences are a page in the navigation (Ctrl+, opens it); the chart scales box width and
  gaps, box height stays (text must fit). Linux-only texts: `linux/strings/linux.json`, the Windows table is
  shared; the test `texts_are_translated` replaces a check script.
- [ ] **L12 Decision:** compare with the egui app on GNOME and KDE; decide whether the GTK app replaces egui on
      Linux (egui stays for web, Android and as a portable build) and note the decision here and in issue #4.

Not needed in the first version (as on Windows): reports, publishing, Gramps Web sync, media, citations on a
person, linking existing people, fan chart and timeline – they come once the core offers them.
