# Kintree for Windows (WinUI 3)

Native Windows app on the shared Rust core (`core/`, called through `kintree_core.dll`, see
[docs/core-api.md](../docs/core-api.md)). Fluent design with Mica, a menu bar like other Windows document
apps, NavigationView, the Windows file dialogs and the usual shortcuts.

## Build

Requirements: Rust (MSVC), .NET 8 SDK. Visual Studio is not needed.

```powershell
powershell -ExecutionPolicy Bypass -File windows\build.ps1             # core DLL + app (Release, x64)
powershell -ExecutionPolicy Bypass -File windows\build.ps1 -Publish    # self-contained folder in target\winui-publish
powershell -ExecutionPolicy Bypass -File build-msi.ps1                 # installer (needs WiX 5)
```

## What it does

- **People:** list with filter and the person page next to it (one pane at a time in narrow windows):
  events, parents, siblings, partners and children, notes, associations. Edit names, gender, birth and death
  in one dialog; add father, mother, partner, child or sibling; add, edit and remove events (free-text dates
  with a live preview, places with suggestions).
- **Pedigree:** ancestors over 3–6 generations on a zoomable chart; every box is a button (Tab, screen readers).
- **Descendants:** tree view per partnership.
- **Lists:** families, events, places, sources, notes and repositories with a form to edit them.
- **Tools:** overview, relationship calculator, duplicates and merging, unused entries, birth-year estimates,
  renumbering IDs, sorting events.
- **Files:** opens .gramps, .gpkg and GEDCOM, saves .gramps (keeps the previous version as `name~`), exports
  GEDCOM, Gramps XML, .gpkg and CSV with the privacy filters; drag and drop; recent files; asks to save before
  closing.
- English / German (texts from `core/src/i18n_en.rs` plus `Kintree/Strings/windows.json`), light / dark /
  high contrast, settings in `%APPDATA%\Kintree\windows.json`.

## Shortcuts

| Keys | Action |
|---|---|
| Ctrl+N / Ctrl+O / Ctrl+S / Ctrl+Shift+S | New tree / open / save / save as |
| Ctrl+E | Export |
| Ctrl+Z / Ctrl+Y | Undo / redo (in text fields they act on the text) |
| Ctrl+Shift+N | New person (on the list pages: new entry) |
| F2 / Del | Edit / delete the selected person or entry |
| Ctrl+F | Search people |
| Ctrl+1 … 9 | Switch view |
| Ctrl+Plus / Ctrl+Minus | Zoom the pedigree chart |
| F5 / F11 / F1 | Refresh / full screen / list of shortcuts |

## Testing

`Kintree.exe --demo` opens the example family. `Kintree.exe --screenshot out.png` writes a picture of the window
and exits; `KINTREE_VIEW` picks the page (`people`, `pedigree`, `descendants`, `families`, `events`, `places`,
`sources`, `notes`, `repositories`, `tools`, `settings`, `welcome`), `KINTREE_LANG` (`de`/`en`) and
`KINTREE_THEME` (`Light`/`Dark`) the language and theme, `KINTREE_CONFIG_DIR` a separate settings folder.
`python windows/tools/check-strings.py` lists texts without an English translation.

## Not yet

Reports, publishing, Gramps Web sync, media, sources/citations on a person, linking existing people as
parents or partners, and the fan chart and timeline are still only in the egui app.
