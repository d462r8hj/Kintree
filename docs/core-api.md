# Kintree core – JSON interface

`core/` (crate `kintree-core`) holds everything that is not user interface: the data model (close to the
Gramps object model), Gramps XML / `.gpkg` / GEDCOM import and export, dates, relationship terms and the
clean-up tools. The egui app uses it as a Rust library. Native front ends (WinUI, SwiftUI, GTK) call it
through two C functions (`core/include/kintree.h`):

```c
char *kt_call(const char *request_json);   // {"cmd": "...", ...} -> {"ok": true, "data": ...} | {"ok": false, "error": "..."}
void  kt_free(char *reply);
```

Build: `cargo build -p kintree-core --release` → `kintree_core.dll` (Windows), `libkintree_core.a`
(macOS/iOS, static), `libkintree_core.so` (Linux).

The library keeps **one open tree per process** with undo/redo (100 steps). Every changing command takes an
undo snapshot and marks the document as changed (`dirty`). Texts in replies (labels, error messages) follow
the language chosen with `set_lang`.

## Objects

Objects are returned exactly as the Rust model serialises them (`core/src/model.rs`): field names such as
`handle`, `id`, `change`, `private`, `name.first`, `name.surnames[]`, `event_refs[]`, `etype`, `date`,
`place`. To edit, take an object from `get` / `person`, change fields and send it back with `update`.
`kind` is one of `people`, `families`, `events`, `places`, `sources`, `citations`, `notes`, `media`,
`repositories`, `tags`.

A **person summary** (used in lists, trees and links) has `handle`, `id`, `name`, `first`, `surname`,
`sortable`, `gender` (`M`/`F`/`U`), `lifespan`, `birth`, `birth_place`, `death`, `living`, `private`, `home`.

A **date** reply has `date` (the model value), `display`, `edit` (text for an input field), `year`, `sort`.

## Commands

| cmd | arguments | data |
|---|---|---|
| `version` | – | `{version, api}` |
| `set_lang` | `lang`: `de`/`en` (empty: system language) | the language set |
| `tr` | `text` (German) | translated text |
| `types` | – | translated pickers: `events`, `family_relations`, `places`, `notes`, `confidence`, `genders`, `export` |
| `info` | – | `{file_name, path, dirty, can_undo, can_redo, home, header, counts}` |
| `new` | – | new tree with one empty person; `info` |
| `sample` | – | example family; `info` |
| `open` | `path` (.gramps, .gramps.xml, .gpkg, .ged) | `info` |
| `save` | `path` (optional once the tree has a .gramps file) | `info`; keeps the old file as `name~` |
| `export` | `path`, `kind` (`gramps`, `xml`, `ged`, `gpkg`, `csv`), `exclude_private`, `protect_living` | path |
| `undo`, `redo` | – | `info` |
| `header_update` | `header` | `info` |
| `set_home` | `handle` | – |
| `person` | `handle` | `{summary, person, father, mother, parent_family, siblings, families[{handle, rel_type, rel_label, spouse, children, events}], events, notes, associations, tags}` |
| `person_add` | `first`, `surname`, `gender`; optional `relative_of` + `kind` (`father`, `mother`, `partner`, `child`, `sibling`), or `family` (new child of that family) | like `person` |
| `pedigree` | `handle`, `generations` (default 4) | `{nodes: [summary + n (Ahnentafel number), generation]}` |
| `descendants` | `handle`, `generations` (default 3) | summary with nested `families[{handle, spouse, children}]` |
| `relationship` | `a`, `b` | `{text, path: [summary]}` |
| `event_add` | `owner` (person or family), `type`, `date` (free text), `place` (title, created if new) or `place_handle` | event |
| `event` | `handle` | event (with `date`, `place_title`, `symbol`, `participants`, `object`) |
| `event_remove` | `person`, `event` | – |
| `date_parse` | `text` | date |
| `place_find_or_add` | `title` | place handle |
| `list` | `kind`, `query` (optional filter) | people: summaries sorted by name; others: objects with `label`, sorted |
| `get` | `kind`, `handle` | object with `label` |
| `update` | `kind`, `object` | handle |
| `delete` | `kind`, `handle` | – (references to it are removed) |
| `add` | `kind`, `text` (name / title / note text / path), kind-specific `author`, `source`, `type`, `enclosed_by`, `description`, `father`, `mother`, `surname`, `gender`; optional `attach_to` (handle) | the new object |
| `add_child` | `family`, `child` | – |
| `duplicates` | – | `[{a, b, score}]` |
| `merge` | `keep`, `other` | – |
| `unused` / `remove_unused` | – | `{total, events, places, sources, citations, notes, media, repositories, families}` |
| `estimate_births` | – | `[{person, handle, year, reason}]` |
| `apply_estimates` | `handles` (optional subset) | number applied |
| `reorder_ids`, `sort_events` | – | – |

Events in replies carry `symbol`, a neutral name from `types::event_symbol` (`star`, `drop`, `cross`, `flower`, `heart`,
`heart-break`, `briefcase`, `house`, `graduation`, `airplane`, `shield`, `list`, `calendar`) that each
front end maps to its own icon set.

## Not in the core yet

Reports (`src/ui/reports.rs`), publishing (`src/ui/publish.rs`) and the Gramps Web sync
(`src/grampsweb.rs`, uses `ehttp`) still live in the egui app; they move in a later step.
