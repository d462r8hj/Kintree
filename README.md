# Kintree

**Kintree** is a free, open-source genealogy app written in Rust with [egui](https://github.com/emilk/egui).
It has a native macOS look and runs on macOS, Windows, Linux, in the browser (WebAssembly) and on Android.
Kintree reads and writes the formats of [Gramps](https://gramps-project.org) and
[Gramps Web](https://www.grampsweb.org): **Gramps XML (`.gramps`)**, **Gramps packages (`.gpkg`)** and **GEDCOM 5.5.1 (`.ged`)**.

The interface is available in **English** and **German** (switch on the overview page or in the welcome screen).

![Interactive tree](docs/tree.png)

| Overview | Fan chart | Kinship report |
|---|---|---|
| ![Overview](docs/overview.png) | ![Fan chart](docs/fan-chart.png) | ![Kinship report](docs/kinship-report.png) |

## Download

An early Windows build (MSI installer or ZIP with `Kintree.exe`, unsigned) is attached to the
[GitHub releases](https://github.com/d462r8hj/Kintree/releases).

## Features

- **Interactive tree** in 2D or 3D with generation plates, pan & zoom, relatives in one click
- **Edit**: people, families, events, places (hierarchy, coordinates), sources, citations, repositories,
  media references, notes, tags, bookmarks, alternate names, attributes, addresses, associations, links, to-dos
- **Charts**: pedigree chart, fan chart, timeline, statistics charts, relationship calculator
- **Views**: map of places, media gallery, family quiz, statistics
- **Reports** (print-style, save as HTML): individual, individual events, family group, kinship, Ahnentafel,
  descendants (d'Aboville), narrative, timeline, on this day, status
- **Lists**: people, marriages, events, facts, places, sources, to-dos, anniversaries, consistency check,
  records, person analysis, tags, surnames
- **Tools**: research assistant (questions about missing data), advanced search, duplicate finder & merge,
  clean-up of unused records, estimated birth years, reorder IDs, sort events, undo/redo
- **Publish**: family website (single HTML file), family book, GEDCOM / Gramps XML / CSV export with privacy
  options (leave out private records, protect living people), sync with a **Gramps Web** server
- Welcome screen with sample data or a guided start for your first people and relationships

## Build

| Platform | Command | Result |
|---|---|---|
| macOS (Apple Silicon + Intel) | `npm run build:mac` | `dist-mac/Kintree.app`, `dist-mac/Kintree.dmg` |
| Windows (egui, portable) | `powershell -ExecutionPolicy Bypass -File build-windows.ps1` (on Windows) | `dist-windows/Kintree-<version>-windows-x64.zip` |
| Windows (native, WinUI 3) | `powershell -ExecutionPolicy Bypass -File windows\build.ps1` (see [windows/README.md](windows/README.md)) | `windows/Kintree/bin/…/Kintree.exe` |
| Windows installer | `powershell -ExecutionPolicy Bypass -File build-msi.ps1` (needs [WiX 5](https://wixtoolset.org)) | `dist-windows/Kintree-<version>-windows-x64.msi` (native app) |
| Linux | `cargo build --release` (on Linux) | `target/release/kintree` |
| Web / mobile browsers | `npm run build:web` | `dist/` (static files) |
| Android | `cargo apk build --release --lib` (Android NDK) | APK |

Requirements: a recent stable Rust toolchain. The web build additionally needs the
`wasm32-unknown-unknown` target and `wasm-bindgen-cli` (installed automatically by `build-web.sh`).
On Linux you need the usual windowing libraries (`libxkbcommon`, `libgtk-3`, `libwayland`, `libxcb`).
iOS is not officially supported by eframe yet; on iPhone and iPad use the web version.

Browsers without WebGL fall back to a built-in CPU renderer.

## Structure

- `core/` – crate `kintree-core`: data model, Gramps XML / `.gpkg` / GEDCOM, dates, relationship terms,
  clean-up tools. No user interface. Native front ends use its JSON interface (`kt_call`, see
  [docs/core-api.md](docs/core-api.md) and `core/include/kintree.h`).
- `src/` – the egui app (all platforms and the web) on top of the core.
- `windows/` – native Windows app (WinUI 3) on the core; the MSI installs this one.

## Tests

```sh
cargo test --workspace
KINTREE_TEST_GRAMPS=path/to/file.gramps KINTREE_TEST_GED=path/to/file.ged cargo test --test real_files
```

The tests cover dates, Gramps XML / GEDCOM / `.gpkg` round trips, relationship terms (German and English),
merging, clean-up, the onboarding and report texts.

## Translations

German texts are the keys; English translations live in `core/src/i18n_en.rs`. Missing entries fall back to German.
Contributions for more languages are welcome.

## License

Kintree is released under the [MIT License](LICENSE).
Bundled third-party assets: the [Inter](https://rsms.me/inter/) font (SIL Open Font License, see
`assets/Inter-LICENSE.txt`) and [Phosphor icons](https://phosphoricons.com) via `egui-phosphor` (MIT).

---

## Deutsch

Kintree ist eine freie Stammbaum-App in Rust mit Mac-Optik. Sie läuft auf macOS, Windows, Linux, im Browser und auf
Android und versteht die Formate von Gramps und Gramps Web (Gramps XML, Gramps-Paket, GEDCOM). Die Oberfläche gibt es
auf Deutsch und Englisch. Bauen: `npm run build:mac` für die Mac-App, `npm run build:web` für die Web-Version,
`cargo build --release` auf Windows und Linux.
