//! List views (persons, families, events, places, sources, media, notes) in a
//! macOS table style with striped rows.

use crate::app::{KintreeApp, Sel};
use crate::model::*;
use crate::theme::*;
use crate::types;
use crate::ui::widgets;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, RichText, Sense, Stroke, Ui};
use egui_phosphor::regular as ic;

pub struct Row {
    pub handle: Handle,
    pub icon: (&'static str, Color32),
    pub cells: Vec<String>,
}

pub enum TableEvent {
    None,
    Click(Handle),
    Double(Handle),
}

/// Striped table with column fractions; returns click events.
pub fn table(
    ui: &mut Ui,
    cols: &[(&str, f32)],
    rows: &[Row],
    selected: Option<&Handle>,
    compact: bool,
) -> TableEvent {
    let mut ev = TableEvent::None;
    let cols: Vec<(&str, f32)> = if compact {
        cols.iter().take(2).cloned().collect()
    } else {
        cols.to_vec()
    };
    let total: f32 = cols.iter().map(|c| c.1).sum();
    let w = ui.available_width();
    // header
    let (hr, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
    let p = ui.painter();
    let mut x = hr.min.x + 34.0;
    let usable = w - 40.0;
    for (name, f) in &cols {
        p.text(
            pos2(x, hr.center().y),
            Align2::LEFT_CENTER,
            *name,
            semibold(11.5),
            TEXT_2,
        );
        x += usable * f / total;
    }
    p.line_segment(
        [hr.left_bottom(), hr.right_bottom()],
        Stroke::new(1.0, SEPARATOR),
    );
    let row_h = 26.0;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, row_h, rows.len(), |ui, range| {
            for i in range {
                let r = &rows[i];
                let (rect, resp) = ui.allocate_exact_size(vec2(w, row_h), Sense::click());
                let sel = selected == Some(&r.handle);
                let p = ui.painter();
                if sel {
                    p.rect_filled(rect, CornerRadius::same(R_CONTROL), ACCENT);
                } else if resp.hovered() {
                    p.rect_filled(
                        rect,
                        CornerRadius::same(R_CONTROL),
                        Color32::from_black_alpha(9),
                    );
                } else if i % 2 == 1 {
                    p.rect_filled(rect, CornerRadius::same(R_CONTROL), ROW_ALT);
                }
                let fg = if sel { Color32::WHITE } else { TEXT };
                let fg2 = if sel {
                    Color32::from_white_alpha(220)
                } else {
                    TEXT_2
                };
                p.text(
                    pos2(rect.min.x + 16.0, rect.center().y),
                    Align2::CENTER_CENTER,
                    r.icon.0,
                    regular(14.0),
                    if sel { Color32::WHITE } else { r.icon.1 },
                );
                let mut x = rect.min.x + 34.0;
                for (ci, (_, f)) in cols.iter().enumerate() {
                    let cw = usable * f / total;
                    let text = r.cells.get(ci).cloned().unwrap_or_default();
                    p.text(
                        pos2(x, rect.center().y),
                        Align2::LEFT_CENTER,
                        widgets::ellipsize(&text, cw - 8.0, 6.6),
                        regular(12.5),
                        if ci == 0 { fg } else { fg2 },
                    );
                    x += cw;
                }
                if resp.double_clicked() {
                    ev = TableEvent::Double(r.handle.clone());
                } else if resp.clicked() {
                    ev = TableEvent::Click(r.handle.clone());
                }
            }
        });
    ev
}

fn header_bar(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    search: &mut String,
    add_label: Option<&str>,
) -> bool {
    let mut add = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(title).font(semibold(22.0)));
            ui.label(RichText::new(subtitle).color(TEXT_2));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(l) = add_label {
                if widgets::pill(ui, l, true).clicked() {
                    add = true;
                }
            }
            let w = (ui.available_width() * 0.6).clamp(120.0, 260.0);
            widgets::search_field(ui, search, "Filtern", w);
        });
    });
    ui.add_space(8.0);
    add
}

impl KintreeApp {
    pub fn view_persons(&mut self, ui: &mut Ui) {
        let mut q = self.list_search.clone();
        let add = header_bar(ui, crate::i18n::tr("Personen"),
            &crate::tf!("{} Personen im Stammbaum", self.db.people.len()),
            &mut q,
            Some("+ Person"),
        );
        if q != self.list_search {
            self.list_search = q.clone();
            self.search = q.clone();
        }
        if add {
            self.add_unrelated_person();
        }
        self.person_filter_bar(ui);
        let ql = q.to_lowercase();
        let rows: Vec<Row> = self
            .db
            .people_sorted()
            .into_iter()
            .filter(|p| self.person_matches_filter(p))
            .filter(|p| {
                ql.is_empty()
                    || p.name.full().to_lowercase().contains(&ql)
                    || p.id.to_lowercase() == ql
            })
            .map(|p| {
                let b = self.db.birth(p);
                let d = self.db.death(p);
                Row {
                    handle: p.handle.clone(),
                    icon: (widgets::gender_icon(p.gender), gender_color(p.gender)),
                    cells: vec![
                        p.name.sortable(),
                        b.map(|e| e.date.display()).unwrap_or_default(),
                        b.and_then(|e| e.place.as_ref())
                            .map(|h| self.db.place_title(h))
                            .unwrap_or_default(),
                        d.map(|e| e.date.display()).unwrap_or_default(),
                        p.id.clone(),
                    ],
                }
            })
            .collect();
        let sel = self.selected_person();
        match table(
            ui,
            &[
                (crate::i18n::tr("Name"), 3.0),
                (crate::i18n::tr("Geburt"), 2.0),
                (crate::i18n::tr("Geburtsort"), 2.5),
                (crate::i18n::tr("Tod"), 2.0),
                ("ID", 1.0),
            ],
            &rows,
            sel.as_ref(),
            self.compact,
        ) {
            TableEvent::Click(h) => self.select_person(&h),
            TableEvent::Double(h) => {
                self.focus_person(&h);
                self.go(crate::app::View::Tree);
            }
            TableEvent::None => {}
        }
    }

    pub fn view_families(&mut self, ui: &mut Ui) {
        let mut q = self.list_search.clone();
        let add = header_bar(ui, crate::i18n::tr("Familien"),
            &crate::tf!("{} Familien", self.db.families.len()),
            &mut q,
            Some("+ Familie"),
        );
        self.list_search = q.clone();
        if add {
            self.snapshot();
            let f = self.db.add_family(None, None);
            self.sel = Sel::Family(f);
        }
        let ql = q.to_lowercase();
        let mut rows: Vec<Row> = self
            .db
            .families
            .values()
            .map(|f| {
                let m = self.db.family_event(f, "Marriage");
                Row {
                    handle: f.handle.clone(),
                    icon: (ic::USERS_THREE, PURPLE),
                    cells: vec![
                        self.db.family_label(f),
                        types::rel_label(&f.rel_type),
                        m.map(|e| e.date.display()).unwrap_or_default(),
                        format!("{}", f.children.len()),
                        f.id.clone(),
                    ],
                }
            })
            .filter(|r| ql.is_empty() || r.cells[0].to_lowercase().contains(&ql))
            .collect();
        rows.sort_by(|a, b| a.cells[0].cmp(&b.cells[0]));
        let sel = match &self.sel {
            Sel::Family(h) => Some(h.clone()),
            _ => None,
        };
        match table(
            ui,
            &[
                (crate::i18n::tr("Partner"), 4.0),
                (crate::i18n::tr("Beziehung"), 1.6),
                (crate::i18n::tr("Hochzeit"), 2.0),
                (crate::i18n::tr("Kinder"), 0.8),
                ("ID", 0.9),
            ],
            &rows,
            sel.as_ref(),
            self.compact,
        ) {
            TableEvent::Click(h) | TableEvent::Double(h) => {
                self.sel = Sel::Family(h);
                if self.compact {
                    self.compact_detail = true;
                }
            }
            TableEvent::None => {}
        }
    }

    pub fn view_events(&mut self, ui: &mut Ui) {
        let mut q = self.list_search.clone();
        header_bar(ui, crate::i18n::tr("Ereignisse"),
            &crate::tf!("{} Ereignisse", self.db.events.len()),
            &mut q,
            None,
        );
        self.list_search = q.clone();
        let ql = q.to_lowercase();
        let mut evs: Vec<&Event> = self.db.events.values().collect();
        evs.sort_by_key(|e| e.date.sort_key());
        let rows: Vec<Row> = evs
            .into_iter()
            .map(|e| Row {
                handle: e.handle.clone(),
                icon: (crate::theme::event_icon(&e.etype), GREEN),
                cells: vec![
                    types::event_label(&e.etype),
                    e.date.display(),
                    e.place
                        .as_ref()
                        .map(|h| self.db.place_title(h))
                        .unwrap_or_default(),
                    self.db.event_participants(&e.handle).join(", "),
                    e.description.clone(),
                ],
            })
            .filter(|r| ql.is_empty() || r.cells.iter().any(|c| c.to_lowercase().contains(&ql)))
            .collect();
        let sel = match &self.sel {
            Sel::Event(h) => Some(h.clone()),
            _ => None,
        };
        if let TableEvent::Click(h) | TableEvent::Double(h) = table(
            ui,
            &[
                (crate::i18n::tr("Art"), 1.5),
                (crate::i18n::tr("Datum"), 1.8),
                (crate::i18n::tr("Ort"), 2.5),
                (crate::i18n::tr("Beteiligte"), 3.0),
                (crate::i18n::tr("Beschreibung"), 2.0),
            ],
            &rows,
            sel.as_ref(),
            self.compact,
        ) {
            self.sel = Sel::Event(h);
            if self.compact {
                self.compact_detail = true;
            }
        }
    }

    pub fn view_places(&mut self, ui: &mut Ui) {
        let mut q = self.list_search.clone();
        let add = header_bar(ui, crate::i18n::tr("Orte"),
            &crate::tf!("{} Orte", self.db.places.len()),
            &mut q,
            Some("+ Ort"),
        );
        self.list_search = q.clone();
        if add {
            self.snapshot();
            let h = self.db.add_place("Neuer Ort", "City", "", "", None);
            self.sel = Sel::Place(h);
        }
        let ql = q.to_lowercase();
        let mut rows: Vec<Row> = self
            .db
            .places
            .values()
            .map(|p| {
                let n = self
                    .db
                    .events
                    .values()
                    .filter(|e| e.place.as_ref() == Some(&p.handle))
                    .count();
                Row {
                    handle: p.handle.clone(),
                    icon: (ic::MAP_PIN, RED),
                    cells: vec![
                        self.db.place_title(&p.handle),
                        types::place_type_label(&p.ptype),
                        if p.lat.is_empty() {
                            String::new()
                        } else {
                            format!("{}, {}", p.lat, p.long)
                        },
                        format!("{n}"),
                        p.id.clone(),
                    ],
                }
            })
            .filter(|r| ql.is_empty() || r.cells[0].to_lowercase().contains(&ql))
            .collect();
        rows.sort_by(|a, b| a.cells[0].cmp(&b.cells[0]));
        let sel = match &self.sel {
            Sel::Place(h) => Some(h.clone()),
            _ => None,
        };
        if let TableEvent::Click(h) | TableEvent::Double(h) = table(
            ui,
            &[
                (crate::i18n::tr("Ort"), 4.0),
                (crate::i18n::tr("Art"), 1.4),
                (crate::i18n::tr("Koordinaten"), 2.0),
                (crate::i18n::tr("Ereignisse"), 1.0),
                ("ID", 0.9),
            ],
            &rows,
            sel.as_ref(),
            self.compact,
        ) {
            self.sel = Sel::Place(h);
            if self.compact {
                self.compact_detail = true;
            }
        }
    }

    pub fn view_sources(&mut self, ui: &mut Ui) {
        let mut q = self.list_search.clone();
        let add = header_bar(ui, crate::i18n::tr("Quellen"),
            &crate::tf!("{} Quellen, {} Zitate", self.db.sources.len(), self.db.citations.len()),
            &mut q,
            Some("+ Quelle"),
        );
        self.list_search = q.clone();
        if add {
            self.snapshot();
            let h = self.db.add_source("Neue Quelle", "");
            self.sel = Sel::Source(h);
        }
        let ql = q.to_lowercase();
        let rows: Vec<Row> = self
            .db
            .sources
            .values()
            .map(|s| Row {
                handle: s.handle.clone(),
                icon: (ic::BOOKS, INDIGO),
                cells: vec![
                    s.title.clone(),
                    s.author.clone(),
                    format!(
                        "{}",
                        self.db
                            .citations
                            .values()
                            .filter(|c| c.source.as_ref() == Some(&s.handle))
                            .count()
                    ),
                    s.id.clone(),
                ],
            })
            .filter(|r| ql.is_empty() || r.cells.iter().any(|c| c.to_lowercase().contains(&ql)))
            .collect();
        let sel = match &self.sel {
            Sel::Source(h) => Some(h.clone()),
            _ => None,
        };
        if let TableEvent::Click(h) | TableEvent::Double(h) = table(
            ui,
            &[(crate::i18n::tr("Titel"), 4.0), (crate::i18n::tr("Autor"), 2.5), (crate::i18n::tr("Zitate"), 0.9), ("ID", 0.9)],
            &rows,
            sel.as_ref(),
            self.compact,
        ) {
            self.sel = Sel::Source(h);
            if self.compact {
                self.compact_detail = true;
            }
        }
    }

    pub fn view_media(&mut self, ui: &mut Ui) {
        let mut q = self.list_search.clone();
        header_bar(ui, crate::i18n::tr("Medien"),
            &crate::tf!("{} Medien", self.db.media.len()),
            &mut q,
            None,
        );
        self.list_search = q.clone();
        let ql = q.to_lowercase();
        let rows: Vec<Row> = self
            .db
            .media
            .values()
            .map(|m| Row {
                handle: m.handle.clone(),
                icon: (
                    if m.mime.starts_with("image") {
                        ic::IMAGE
                    } else {
                        ic::FILE
                    },
                    TEAL,
                ),
                cells: vec![
                    if m.desc.is_empty() {
                        m.path.clone()
                    } else {
                        m.desc.clone()
                    },
                    m.path.clone(),
                    m.mime.clone(),
                    m.id.clone(),
                ],
            })
            .filter(|r| ql.is_empty() || r.cells.iter().any(|c| c.to_lowercase().contains(&ql)))
            .collect();
        let sel = match &self.sel {
            Sel::Media(h) => Some(h.clone()),
            _ => None,
        };
        if let TableEvent::Click(h) | TableEvent::Double(h) = table(
            ui,
            &[
                (crate::i18n::tr("Beschreibung"), 3.0),
                (crate::i18n::tr("Datei"), 3.0),
                (crate::i18n::tr("Typ"), 1.4),
                ("ID", 0.9),
            ],
            &rows,
            sel.as_ref(),
            self.compact,
        ) {
            self.sel = Sel::Media(h);
            if self.compact {
                self.compact_detail = true;
            }
        }
    }

    pub fn view_notes(&mut self, ui: &mut Ui) {
        let mut q = self.list_search.clone();
        header_bar(ui, crate::i18n::tr("Notizen"),
            &crate::tf!("{} Notizen", self.db.notes.len()),
            &mut q,
            None,
        );
        self.list_search = q.clone();
        let ql = q.to_lowercase();
        let rows: Vec<Row> = self
            .db
            .notes
            .values()
            .map(|n| Row {
                handle: n.handle.clone(),
                icon: (ic::NOTE, YELLOW),
                cells: vec![
                    n.text.lines().next().unwrap_or("").to_string(),
                    types::note_type_label(&n.ntype),
                    n.id.clone(),
                ],
            })
            .filter(|r| ql.is_empty() || r.cells[0].to_lowercase().contains(&ql))
            .collect();
        let sel = match &self.sel {
            Sel::Note(h) => Some(h.clone()),
            _ => None,
        };
        if let TableEvent::Click(h) | TableEvent::Double(h) = table(
            ui,
            &[(crate::i18n::tr("Text"), 5.0), (crate::i18n::tr("Art"), 1.5), ("ID", 0.9)],
            &rows,
            sel.as_ref(),
            self.compact,
        ) {
            self.sel = Sel::Note(h);
            if self.compact {
                self.compact_detail = true;
            }
        }
    }
}
