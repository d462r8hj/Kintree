# Design-Gap: Kintree

Abgleich mit dem gemeinsamen Designsystem (`~/Projects/DesignSystem`, Quelle `tokens/tokens.json`, Übersicht `out/TOKENS.md`). Stand 09.12.2026. Hier steht nur, was sich ändern müsste. Code ist noch nicht umgebaut.

**Akzent-Set:** `standard` (Blau).

## Ist-Stand

| Bereich | Heute | Designsystem |
|---|---|---|
| Oberflächen | egui 0.38 (`main`), WinUI 3 im Zweig `windows-winui`, Kern-Aufteilung im Zweig `core-split` | SwiftUI (Mac/iPhone), WinUI 3, GTK 4; egui nur Übergang |
| Erscheinung | **nur hell**: `theme.rs` erzwingt `egui::Theme::Light` | hell, dunkel und „Kontrast erhöhen“, folgt dem System |
| Akzent | System-Blau `#007AFF`, `ACCENT_SOFT #E6F0FF` | `accent #2563EB` / `#3B82F6`, `link`, `accentStrong`; Auswahl = Akzent mit 13 % bzw. 28 % Deckkraft |
| Neutrale Farben | macOS-artig: Text als Schwarz mit Alpha (`#000000E0` …), Flächen `#FFFFFF`, `#ECEFF4`, `#F4F4F6` … | Schiefer-Töne `canvas`, `card`, `sidebar`, `hover`, `fill`, `border`; Text in drei Stufen mit festen Werten (kontrastgeprüft) |
| Signalfarben | Apple-Systemfarben `RED #FF3B30`, `GREEN #34C759`, `ORANGE`, `PURPLE`, `PINK`, `TEAL`, `YELLOW`, `INDIGO` | `positive`, `negative`, `warning`, `neutral` und 8 Diagrammfarben, alle mit Dunkelvariante |
| Fachfarben | `MALE #4A90E2`, `FEMALE #E85D9B`, `UNKNOWN`, `GENERATION[8]` (Pastellplatten), `LINE_PURPLE` | bleiben App-eigen, brauchen aber Dunkelvarianten und Kontrastprüfung |
| Schrift | Inter Regular/SemiBold mitgeliefert; Body 13, Small 11, Heading 17 semibold | gleiche Größen (`body` 13, `caption` 10, `subheadline` 11, `title2` 17). Inter darf für egui bleiben. |
| Radien | `R_CONTROL 6`, `R_CARD 10`, Fenster 12, Menü 8 | `inset 6`, `control 8`, `card 12` |
| Abstände | `item_spacing 8×6`, `window_margin 14` | 4-pt-Raster; Karten 16, Abschnitte 12/8/4 |
| Schatten | Fenster 28 px Unschärfe, Popups 16 px | flach; nur leichter Schatten für schwebende Fenster |
| Symbole | egui-phosphor (17 Verwendungen) | gleiche Bibliothek; Namen über `design_system_icons.rs` |
| WinUI-Zweig | nur `XamlControlsResources`, Mica; feste Farben (`#B0577A`, `#4A7FB0`, `#7A7F87`), Schriftgrößen 13/16/40, Radien 8/18 | `DesignSystem.xaml` einbinden, `Ds…Brush`/`Ds…TextBlockStyle`/`DsRadius…` verwenden |

## Was sich ändern müsste

### egui (Übergang, `main`)
1. `out/egui/design_system.rs` und `design_system_icons.rs` als Module übernehmen. `theme::install` setzt dann Schriften (Inter über `add_font_families`) und ruft `design_system::apply(ctx, AccentSet::Standard)` auf.
2. Die Farbkonstanten in `theme.rs` durch `design_system::palette(ctx)` und `accent(ctx)` ersetzen. Betroffen sind 25 direkte `Color32::from_rgb`-Stellen in `src/ui/*` plus alle Verwendungen von `theme::…`-Konstanten (vor allem `widgets.rs`, `charts.rs`, `gramps_features.rs`).
3. `set_theme(Light)` entfernen und **Dunkelmodus** einführen. Das ist der größte Posten. Jede Ansicht muss geprüft werden, besonders die Baumansicht (Plattenfarben, Linien auf `CANVAS_BG`/`CANVAS_GRID`).
4. Fachfarben als App-Tokens mit Hell- und Dunkelwert anlegen: Geschlecht, Generationen und Linien. Text auf den Pastellplatten muss 4,5:1 erreichen. Bedeutung nicht nur über Farbe: Geschlecht zusätzlich über Symbol oder Text.
5. Radien auf 6/8/12 vereinheitlichen und den großen Fensterschatten entfernen.

### WinUI 3 (Zweig `windows-winui`)
1. Den Zweig zuerst nach `main` holen (siehe BACKLOG), danach `DesignSystem.xaml` nach `XamlControlsResources` einbinden.
2. Feste Hex-Farben und Schriftgrößen durch `{ThemeResource Ds…Brush}` und `Ds…TextBlockStyle` ersetzen. Radius 18 entfällt. Symbole über `DsIcon…` statt eigener Glyph-Codes.
3. Hell, dunkel und Kontrastdesign prüfen. Mica bleibt.

### SwiftUI (neu)
- Beim Neubau von Anfang an `DesignSystem.swift` nutzen. Hauptspalten flach (`dsFlatSection`), Nebenansichten mit `dsCard`, Symbole über `DS.Icon`.

### GTK 4 (neu)
- Beim Neubau `out/gtk/*.css` als Ressourcen einbinden und die Klassen `ds-*` nutzen. Für Symbole ohne passenden Adwaita-Namen (in `TOKENS.md` mit `*` markiert) eigene Symbole mitliefern.

## Reihenfolge
1. `core-split` und `windows-winui` mergen.
2. egui auf Tokens umstellen, zunächst nur hell und ohne sichtbare Änderung der Struktur.
3. Dunkelmodus in egui und WinUI.
4. SwiftUI- und GTK-Oberfläche direkt auf dem Designsystem aufbauen.

## Offene Fragen
- Sollen die Geschlechterfarben (Blau/Rosa) bleiben, oder werden sie neutraler, etwa über die Diagrammfarben?
- Bleiben die Pastellplatten der Generationen (MacFamilyTree-Anmutung) im Dunkelmodus farbig oder werden sie gedämpft?
