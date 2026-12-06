//! Functions modelled on Gramps' feature set, presented in Kintree's own
//! macOS-style interface: tags, favourites, alternate names, attributes,
//! addresses, citations, repositories, relationship calculator, duplicate
//! merge, clean-up and further reports.

use crate::app::{KintreeApp, Sel, View};
use crate::date::Date;
use crate::model::*;
use crate::theme::*;
use crate::tools;
use crate::types;
use crate::ui::lists::{table, Row, TableEvent};
use crate::ui::widgets::{self, card, panel_frame, text_field};
use egui::{vec2, Color32, CornerRadius, RichText, Sense, Stroke, Ui};
use egui_phosphor::regular as ic;

pub fn tag_color(t: &Tag) -> Color32 {
    let hex = t.color.trim_start_matches('#');
    let comp = |i: usize, w: usize| u8::from_str_radix(hex.get(i * w..i * w + 2).unwrap_or("80"), 16).unwrap_or(128);
    match hex.len() {
        12 => Color32::from_rgb(comp(0, 4), comp(1, 4), comp(2, 4)),
        6 => Color32::from_rgb(comp(0, 2), comp(1, 2), comp(2, 2)),
        _ => Color32::from_rgb(0x8e, 0x8e, 0x93),
    }
}

fn color_to_gramps(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}", c.r(), c.r(), c.g(), c.g(), c.b(), c.b())
}

const TAG_PALETTE: [Color32; 8] = [RED, ORANGE, YELLOW, GREEN, TEAL, ACCENT, PURPLE, PINK];

fn chip(ui: &mut Ui, text: &str, color: Color32, selected: bool) -> egui::Response {
    let font = regular(11.5);
    let g = ui.painter().layout_no_wrap(text.to_string(), font.clone(), TEXT);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 26.0, 22.0), Sense::click());
    let bg = if selected { widgets::lighten(color, 0.55) } else { widgets::lighten(color, 0.82) };
    ui.painter().rect_filled(r, CornerRadius::same(11), if resp.hovered() { widgets::lighten(color, 0.65) } else { bg });
    ui.painter().circle_filled(r.left_center() + vec2(10.0, 0.0), 4.0, color);
    ui.painter().text(r.left_center() + vec2(18.0, 0.0), egui::Align2::LEFT_CENTER, text, font, TEXT);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl KintreeApp {
    // ------------------------------------------------------------ person cards

    pub fn person_tags_card(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(p) = self.db.people.get(h).cloned() else { return };
        let fav = self.db.header.bookmarks.contains(h);
        card(ui, ic::TAG, PINK, crate::i18n::tr("Markierungen & Favorit"), None, |ui| {
            ui.horizontal_wrapped(|ui| {
                let star = if fav { format!("{} {}", ic::STAR, crate::i18n::tr("Favorit")) } else { format!("{} {}", ic::STAR, crate::i18n::tr("Als Favorit")) };
                if ui.add(egui::Button::new(RichText::new(star).size(12.0).color(if fav { ORANGE } else { TEXT_2 }))).clicked() {
                    self.snapshot();
                    if fav {
                        self.db.header.bookmarks.retain(|b| b != h);
                    } else {
                        self.db.header.bookmarks.push(h.clone());
                    }
                }
                for t in &p.tags {
                    if let Some(tag) = self.db.tags.get(t).cloned() {
                        if chip(ui, &format!("{}  ✕", tag.name), tag_color(&tag), true).on_hover_text(crate::i18n::tr("Markierung entfernen")).clicked() {
                            self.snapshot();
                            self.db.people.get_mut(h).unwrap().tags.retain(|x| x != t);
                        }
                    }
                }
                ui.menu_button(RichText::new(format!("{} {}", ic::PLUS, crate::i18n::tr("Markierung"))).size(12.0).color(ACCENT), |ui| {
                    let tags: Vec<Tag> = self.db.tags.values().cloned().collect();
                    for t in tags {
                        if !p.tags.contains(&t.handle) && ui.button(RichText::new(format!("● {}", t.name)).color(tag_color(&t))).clicked() {
                            self.snapshot();
                            self.db.people.get_mut(h).unwrap().tags.push(t.handle.clone());
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button(crate::i18n::tr("Neue Markierung …")).clicked() {
                        self.snapshot();
                        let th = self.new_tag("Neue Markierung");
                        self.db.people.get_mut(h).unwrap().tags.push(th);
                        self.go(View::Tags);
                        ui.close();
                    }
                });
            });
        });
    }

    pub fn new_tag(&mut self, name: &str) -> Handle {
        let handle = self.db.new_handle();
        let c = TAG_PALETTE[self.db.tags.len() % TAG_PALETTE.len()];
        self.db.tags.insert(handle.clone(), Tag { handle: handle.clone(), change: now_ts(), name: name.into(), color: color_to_gramps(c), priority: self.db.tags.len() as i32 });
        handle
    }

    pub fn person_more_card(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(mut p) = self.db.people.get(h).cloned() else { return };
        let mut changed = false;
        let mut structural = false;
        let n = p.alt_names.len() + p.attributes.len() + p.addresses.len();
        let count = format!("({n})");
        card(ui, ic::LIST_PLUS, TEAL, crate::i18n::tr("Weitere Namen, Merkmale & Adressen"), Some(&count), |ui| {
            let fw = ((ui.available_width() - 8.0) / 2.0).floor();
            // alternate names
            if !p.alt_names.is_empty() {
                widgets::field_label(ui, crate::i18n::tr("Weitere Namen"));
            }
            let mut remove_name = None;
            for (i, n) in p.alt_names.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    changed |= text_field(ui, crate::i18n::tr("Vorname"), &mut n.first, fw - 14.0);
                    changed |= text_field(ui, crate::i18n::tr("Nachname"), n.surname_mut(), fw - 14.0);
                    if ui.add(egui::Button::new(RichText::new(ic::TRASH).color(RED)).frame(false)).on_hover_text(crate::i18n::tr("Entfernen")).clicked() {
                        remove_name = Some(i);
                    }
                });
                egui::ComboBox::from_id_salt(("altname", h, i)).width(fw).selected_text(name_type_label(&n.name_type)).show_ui(ui, |ui| {
                    for (t, l) in NAME_TYPES {
                        changed |= ui.selectable_value(&mut n.name_type, t.to_string(), *l).changed();
                    }
                });
            }
            if let Some(i) = remove_name {
                p.alt_names.remove(i);
                structural = true;
            }
            // attributes
            if !p.attributes.is_empty() {
                ui.add_space(4.0);
                widgets::field_label(ui, crate::i18n::tr("Merkmale"));
            }
            let mut remove_attr = None;
            for (i, a) in p.attributes.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt(("attr", h, i)).width(fw - 14.0).selected_text(attr_label(&a.atype)).show_ui(ui, |ui| {
                        for (t, l) in ATTRIBUTE_TYPES {
                            changed |= ui.selectable_value(&mut a.atype, t.to_string(), *l).changed();
                        }
                    });
                    changed |= ui.add(egui::TextEdit::singleline(&mut a.value).desired_width(fw - 14.0)).changed();
                    if ui.add(egui::Button::new(RichText::new(ic::TRASH).color(RED)).frame(false)).clicked() {
                        remove_attr = Some(i);
                    }
                });
            }
            if let Some(i) = remove_attr {
                p.attributes.remove(i);
                structural = true;
            }
            // addresses
            if !p.addresses.is_empty() {
                ui.add_space(4.0);
                widgets::field_label(ui, crate::i18n::tr("Adressen"));
            }
            let mut remove_addr = None;
            for (i, a) in p.addresses.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    changed |= text_field(ui, crate::i18n::tr("Straße"), &mut a.street, fw * 2.0 - 20.0);
                    if ui.add(egui::Button::new(RichText::new(ic::TRASH).color(RED)).frame(false)).clicked() {
                        remove_addr = Some(i);
                    }
                });
                ui.horizontal(|ui| {
                    changed |= text_field(ui, "PLZ", &mut a.postal, 60.0);
                    changed |= text_field(ui, crate::i18n::tr("Ort"), &mut a.city, fw * 2.0 - 76.0);
                });
                ui.horizontal(|ui| {
                    changed |= text_field(ui, crate::i18n::tr("Land"), &mut a.country, fw);
                    changed |= widgets::date_field(ui, ui.scope_id().with(("addrdate", i)), "Zeitraum", &mut a.date, fw);
                });
            }
            if let Some(i) = remove_addr {
                p.addresses.remove(i);
                structural = true;
            }
            ui.horizontal_wrapped(|ui| {
                if ui.add(egui::Button::new(RichText::new(format!("{} {}", ic::PLUS_CIRCLE, crate::i18n::tr("Name"))).color(ACCENT)).frame(false)).clicked() {
                    let mut n = Name::new("", &p.name.surname());
                    n.name_type = crate::i18n::tr("Married Name").into();
                    p.alt_names.push(n);
                    structural = true;
                }
                if ui.add(egui::Button::new(RichText::new(format!("{} {}", ic::PLUS_CIRCLE, crate::i18n::tr("Merkmal"))).color(ACCENT)).frame(false)).clicked() {
                    p.attributes.push(Attribute { atype: "Nationality".into(), value: String::new() });
                    structural = true;
                }
                if ui.add(egui::Button::new(RichText::new(format!("{} {}", ic::PLUS_CIRCLE, crate::i18n::tr("Adresse"))).color(ACCENT)).frame(false)).clicked() {
                    p.addresses.push(Address::default());
                    structural = true;
                }
            });
        });
        if structural {
            self.snapshot();
        }
        if changed || structural {
            p.change = now_ts();
            self.db.people.insert(h.clone(), p);
            self.dirty = true;
        }
    }

    /// Associations (godparents, witnesses, friends …) and web links.
    pub fn person_links_card(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(mut p) = self.db.people.get(h).cloned() else { return };
        let mut changed = false;
        let mut structural = false;
        let n = p.associations.len() + p.urls.len();
        let count = format!("({n})");
        let mut goto: Option<Handle> = None;
        card(ui, ic::LINK, INDIGO, crate::i18n::tr("Verbindungen & Links"), Some(&count), |ui| {
            let w = ui.available_width();
            let mut remove_a = None;
            for (i, a) in p.associations.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let name = self.db.name_of(&a.hlink);
                    if ui.link(widgets::ellipsize(&name, w * 0.45, 6.5)).clicked() {
                        goto = Some(a.hlink.clone());
                    }
                    changed |= ui.add(egui::TextEdit::singleline(&mut a.rel).hint_text(crate::i18n::tr("z. B. Pate")).desired_width(w * 0.4)).changed();
                    if ui.add(egui::Button::new(RichText::new(ic::TRASH).color(RED)).frame(false)).clicked() {
                        remove_a = Some(i);
                    }
                });
            }
            if let Some(i) = remove_a {
                p.associations.remove(i);
                structural = true;
            }
            let mut remove_u = None;
            for (i, u) in p.urls.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(ic::GLOBE).color(INDIGO));
                    changed |= ui.add(egui::TextEdit::singleline(&mut u.href).hint_text("https://").desired_width(w * 0.5)).changed();
                    changed |= ui.add(egui::TextEdit::singleline(&mut u.description).hint_text(crate::i18n::tr("Beschreibung")).desired_width(w * 0.3)).changed();
                    if ui.add(egui::Button::new(RichText::new(ic::TRASH).color(RED)).frame(false)).clicked() {
                        remove_u = Some(i);
                    }
                });
            }
            if let Some(i) = remove_u {
                p.urls.remove(i);
                structural = true;
            }
            ui.horizontal_wrapped(|ui| {
                let mut pick = None;
                egui::ComboBox::from_id_salt(("assoc_add", h)).selected_text(RichText::new(format!("{} {}", ic::PLUS_CIRCLE, crate::i18n::tr("Verbindung"))).color(ACCENT)).height(320.0).show_ui(ui, |ui| {
                    for o in self.db.people_sorted() {
                        if &o.handle != h && ui.selectable_label(false, o.name.sortable()).clicked() {
                            pick = Some(o.handle.clone());
                        }
                    }
                });
                if let Some(x) = pick {
                    p.associations.push(Association { hlink: x, rel: "Pate".into() });
                    structural = true;
                }
                if ui.add(egui::Button::new(RichText::new(format!("{} {}", ic::PLUS_CIRCLE, crate::i18n::tr("Link"))).color(ACCENT)).frame(false)).clicked() {
                    p.urls.push(Url { href: String::new(), utype: "Web Home".into(), description: String::new() });
                    structural = true;
                }
            });
        });
        if structural {
            self.snapshot();
        }
        if changed || structural {
            p.change = now_ts();
            self.db.people.insert(h.clone(), p);
            self.dirty = true;
        }
        if let Some(g) = goto {
            self.select_person(&g);
        }
    }

    // ------------------------------------------------------------ citations & repositories

    pub fn view_citations(&mut self, ui: &mut Ui) {
        ui.label(RichText::new(crate::i18n::tr("Zitate")).font(semibold(22.0)));
        ui.label(RichText::new(crate::tf!("{} Fundstellen in {} Quellen", self.db.citations.len(), self.db.sources.len())).color(TEXT_2));
        ui.add_space(8.0);
        let mut rows: Vec<Row> = self
            .db
            .citations
            .values()
            .map(|c| Row {
                handle: c.handle.clone(),
                icon: (ic::QUOTES, ORANGE),
                cells: vec![
                    c.source.as_ref().and_then(|s| self.db.sources.get(s)).map(|s| s.title.clone()).unwrap_or_else(|| "?".into()),
                    c.page.clone(),
                    types::confidence_label(c.confidence.min(4) as u8).to_string(),
                    c.date.display(),
                    c.id.clone(),
                ],
            })
            .collect();
        rows.sort_by(|a, b| a.cells[0].cmp(&b.cells[0]).then(a.cells[1].cmp(&b.cells[1])));
        let sel = match &self.sel {
            Sel::Citation(h) => Some(h.clone()),
            _ => None,
        };
        if let TableEvent::Click(h) | TableEvent::Double(h) = table(ui, &[(crate::i18n::tr("Quelle"), 3.5), (crate::i18n::tr("Seite / Fundstelle"), 2.5), (crate::i18n::tr("Zuverlässigkeit"), 1.4), (crate::i18n::tr("Datum"), 1.4), ("ID", 0.8)], &rows, sel.as_ref(), self.compact) {
            self.sel = Sel::Citation(h);
            if self.compact {
                self.compact_detail = true;
            }
        }
    }

    pub fn citation_editor(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(mut c) = self.db.citations.get(h).cloned() else { return };
        ui.label(RichText::new(crate::tf!("Zitat {}", c.id)).font(semibold(15.0)));
        let mut changed = false;
        card(ui, ic::QUOTES, ORANGE, crate::i18n::tr("Fundstelle"), None, |ui| {
            let w = ui.available_width();
            widgets::field_label(ui, crate::i18n::tr("Quelle"));
            let cur = c.source.as_ref().and_then(|s| self.db.sources.get(s)).map(|s| s.title.clone()).unwrap_or_else(|| "—".into());
            egui::ComboBox::from_id_salt(("citsrc", h)).width(w).selected_text(widgets::ellipsize(&cur, w - 30.0, 6.5)).show_ui(ui, |ui| {
                for s in self.db.sources.values() {
                    if ui.selectable_label(c.source.as_ref() == Some(&s.handle), &s.title).clicked() {
                        c.source = Some(s.handle.clone());
                        changed = true;
                    }
                }
            });
            changed |= text_field(ui, crate::i18n::tr("Seite / Band / Eintrag"), &mut c.page, w);
            changed |= widgets::date_field(ui, ui.scope_id().with("citdate"), crate::i18n::tr("Datum"), &mut c.date, w);
            widgets::field_label(ui, crate::i18n::tr("Zuverlässigkeit"));
            let mut conf = c.confidence as usize;
            if widgets::segmented(ui, &mut conf, &[crate::i18n::tr("––"), crate::i18n::tr("–"), crate::i18n::tr("○"), crate::i18n::tr("+"), crate::i18n::tr("++")]) {
                c.confidence = conf as u8;
                changed = true;
            }
            ui.label(RichText::new(types::confidence_label(c.confidence.min(4) as u8)).size(11.0).color(TEXT_2));
        });
        if changed {
            c.change = now_ts();
            self.db.citations.insert(h.clone(), c);
            self.dirty = true;
        }
    }

    pub fn view_repositories(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(crate::i18n::tr("Archive")).font(semibold(22.0)));
                ui.label(RichText::new(crate::tf!("{} Archive, Bibliotheken und Sammlungen", self.db.repositories.len())).color(TEXT_2));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::pill(ui, crate::i18n::tr("+ Archiv"), true).clicked() {
                    self.snapshot();
                    let r = self.db.add_repository("Neues Archiv", "Archive");
                    self.sel = Sel::Repository(r);
                }
            });
        });
        ui.add_space(8.0);
        let rows: Vec<Row> = self
            .db
            .repositories
            .values()
            .map(|r| Row {
                handle: r.handle.clone(),
                icon: (ic::BANK, INDIGO),
                cells: vec![r.name.clone(), repo_type_label(&r.rtype), format!("{}", self.db.sources.values().filter(|s| s.repo_refs.iter().any(|x| x.hlink == r.handle)).count()), r.id.clone()],
            })
            .collect();
        let sel = match &self.sel {
            Sel::Repository(h) => Some(h.clone()),
            _ => None,
        };
        if let TableEvent::Click(h) | TableEvent::Double(h) = table(ui, &[(crate::i18n::tr("Name"), 4.0), (crate::i18n::tr("Art"), 1.6), (crate::i18n::tr("Quellen"), 1.0), ("ID", 0.8)], &rows, sel.as_ref(), self.compact) {
            self.sel = Sel::Repository(h);
            if self.compact {
                self.compact_detail = true;
            }
        }
    }

    pub fn repository_editor(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(mut r) = self.db.repositories.get(h).cloned() else { return };
        ui.label(RichText::new(&r.name).font(semibold(15.0)));
        ui.label(RichText::new(crate::tf!("Archiv {}", r.id)).color(TEXT_3).size(11.0));
        let mut changed = false;
        card(ui, ic::BANK, INDIGO, crate::i18n::tr("Archiv"), None, |ui| {
            let w = ui.available_width();
            changed |= text_field(ui, crate::i18n::tr("Name"), &mut r.name, w);
            widgets::field_label(ui, crate::i18n::tr("Art"));
            egui::ComboBox::from_id_salt(("rtype", h)).width(w).selected_text(repo_type_label(&r.rtype)).show_ui(ui, |ui| {
                for (t, l) in REPO_TYPES {
                    changed |= ui.selectable_value(&mut r.rtype, t.to_string(), *l).changed();
                }
            });
        });
        let srcs: Vec<(Handle, String, String)> = self
            .db
            .sources
            .values()
            .filter_map(|s| s.repo_refs.iter().find(|x| &x.hlink == h).map(|x| (s.handle.clone(), s.title.clone(), x.callno.clone())))
            .collect();
        card(ui, ic::BOOKS, INDIGO, crate::i18n::tr("Quellen in diesem Archiv"), None, |ui| {
            for (sh, t, call) in srcs {
                if ui.link(format!("{t}{}", if call.is_empty() { String::new() } else { format!(" · {call}") })).clicked() {
                    self.sel = Sel::Source(sh);
                }
            }
        });
        if changed {
            r.change = now_ts();
            self.db.repositories.insert(h.clone(), r);
            self.dirty = true;
        }
    }

    // ------------------------------------------------------------ tags

    pub fn view_tags(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(crate::i18n::tr("Markierungen")).font(semibold(22.0)));
                ui.label(RichText::new(crate::i18n::tr("Personen farbig markieren und danach filtern")).color(TEXT_2));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::pill(ui, crate::i18n::tr("+ Markierung"), true).clicked() {
                    self.snapshot();
                    self.new_tag("Neue Markierung");
                }
            });
        });
        ui.add_space(10.0);
        let mut tags: Vec<Tag> = self.db.tags.values().cloned().collect();
        tags.sort_by_key(|t| t.priority);
        let mut delete = None;
        for t in tags {
            let count = self.db.people.values().filter(|p| p.tags.contains(&t.handle)).count();
            panel_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let mut c = tag_color(&t);
                    if ui.color_edit_button_srgba(&mut c).changed() {
                        if let Some(tt) = self.db.tags.get_mut(&t.handle) {
                            tt.color = color_to_gramps(c);
                            tt.change = now_ts();
                            self.dirty = true;
                        }
                    }
                    let mut name = t.name.clone();
                    if ui.add(egui::TextEdit::singleline(&mut name).desired_width(220.0)).changed() {
                        if let Some(tt) = self.db.tags.get_mut(&t.handle) {
                            tt.name = name;
                            tt.change = now_ts();
                            self.dirty = true;
                        }
                    }
                    if ui.link(crate::tf!("{} Personen", count)).clicked() {
                        self.tag_filter = Some(t.handle.clone());
                        self.person_filter = 0;
                        self.mode = crate::app::Mode::Edit;
                        self.go(View::Persons);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new(format!("{} {}", ic::TRASH, crate::i18n::tr("Löschen"))).color(RED)).frame(false)).clicked() {
                            delete = Some(t.handle.clone());
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
        if self.db.tags.is_empty() {
            ui.label(RichText::new(crate::i18n::tr("Noch keine Markierungen. Lege eine an und weise sie im Inspektor einer Person zu.")).color(TEXT_2));
        }
        if let Some(d) = delete {
            self.snapshot();
            self.db.tags.remove(&d);
            for p in self.db.people.values_mut() {
                p.tags.retain(|x| x != &d);
            }
            for e in self.db.events.values_mut() {
                e.tags.retain(|x| x != &d);
            }
            for f in self.db.families.values_mut() {
                f.tags.retain(|x| x != &d);
            }
        }
    }

    // ------------------------------------------------------------ tools

    fn person_picker(&mut self, ui: &mut Ui, id: &str, current: &Option<Handle>, w: f32) -> Option<Handle> {
        let mut out = None;
        let label = current.as_ref().map(|h| self.db.name_of(h)).unwrap_or_else(|| crate::i18n::tr("Person wählen …").into());
        egui::ComboBox::from_id_salt(id).width(w).selected_text(label).height(360.0).show_ui(ui, |ui| {
            for p in self.db.people_sorted() {
                if ui.selectable_label(current.as_ref() == Some(&p.handle), format!("{}  {}", p.name.sortable(), self.db.lifespan(p))).clicked() {
                    out = Some(p.handle.clone());
                }
            }
        });
        out
    }

    pub fn view_relationship(&mut self, ui: &mut Ui) {
        widgets::view_title(ui, "Verwandtschaftsrechner", crate::i18n::tr("Wie sind zwei Personen miteinander verwandt?"));
        if self.rel_a.is_none() {
            self.rel_a = self.selected_person();
        }
        if self.rel_b.is_none() {
            self.rel_b = self.db.header.home_person.clone();
        }
        if self.rel_a.is_some() && self.rel_a == self.rel_b {
            let b = self.rel_b.clone().unwrap();
            let (f, m) = self.db.parents(&b);
            self.rel_a = f.or(m).or_else(|| self.db.siblings(&b).first().cloned()).or(self.rel_a.clone());
        }
        let w = (ui.available_width() - 60.0).min(640.0) / 2.0;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                widgets::field_label(ui, crate::i18n::tr("Person A"));
                let cur = self.rel_a.clone();
                if let Some(h) = self.person_picker(ui, "rel_a", &cur, w) {
                    self.rel_a = Some(h);
                }
            });
            if ui.add(egui::Button::new(RichText::new(ic::ARROWS_LEFT_RIGHT).size(16.0)).frame(false)).on_hover_text(crate::i18n::tr("Tauschen")).clicked() {
                std::mem::swap(&mut self.rel_a, &mut self.rel_b);
            }
            ui.vertical(|ui| {
                widgets::field_label(ui, crate::i18n::tr("Person B"));
                let cur = self.rel_b.clone();
                if let Some(h) = self.person_picker(ui, "rel_b", &cur, w) {
                    self.rel_b = Some(h);
                }
            });
        });
        ui.add_space(14.0);
        if let (Some(a), Some(b)) = (self.rel_a.clone(), self.rel_b.clone()) {
            let (text, common) = tools::relationship(&self.db, &a, &b);
            panel_frame().show(ui, |ui| {
                ui.set_width((w * 2.0 + 40.0).min(ui.available_width()));
                ui.label(RichText::new(crate::tf!("{} ist", self.db.name_of(&a))).color(TEXT_2));
                ui.label(RichText::new(&text).font(semibold(24.0)).color(LINE_PURPLE));
                ui.label(RichText::new(crate::tf!("von {}", self.db.name_of(&b))).color(TEXT_2));
                if !common.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new(crate::i18n::tr("Gemeinsame Vorfahren")).size(11.0).color(TEXT_2));
                    for c in common {
                        if ui.link(self.db.name_of(&c)).clicked() {
                            self.select_person(&c);
                        }
                    }
                }
            });
        }
    }

    pub fn view_duplicates(&mut self, ui: &mut Ui) {
        if self.dup_cache.is_none() {
            self.dup_cache = Some(tools::find_duplicates(&self.db));
        }
        let list = self.dup_cache.clone().unwrap_or_default();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(crate::i18n::tr("Duplikate finden")).font(semibold(22.0)));
                ui.label(RichText::new(crate::tf!("{} mögliche doppelte Personen", list.len())).color(TEXT_2));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::pill(ui, &format!("{} {}", ic::ARROWS_CLOCKWISE, crate::i18n::tr("Neu suchen")), false).clicked() {
                    self.dup_cache = None;
                }
            });
        });
        ui.add_space(8.0);
        let mut merge: Option<(Handle, Handle)> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (a, b, score) in &list {
                let (Some(pa), Some(pb)) = (self.db.people.get(a).cloned(), self.db.people.get(b).cloned()) else { continue };
                let (la, lb) = (self.db.lifespan(&pa), self.db.lifespan(&pb));
                panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{score} %")).font(semibold(15.0)).color(if *score >= 80 { ORANGE } else { TEXT_2 }));
                        ui.vertical(|ui| {
                            ui.label(RichText::new(format!("{}  {}  ({})", pa.name.full(), la, pa.id)).size(12.5));
                            ui.label(RichText::new(format!("{}  {}  ({})", pb.name.full(), lb, pb.id)).size(12.5));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::pill(ui, crate::i18n::tr("Zusammenführen"), true).on_hover_text(crate::i18n::tr("Die zweite Person wird in die erste übernommen")).clicked() {
                                merge = Some((a.clone(), b.clone()));
                            }
                            if ui.button(crate::i18n::tr("Vergleichen")).clicked() {
                                self.rel_a = Some(a.clone());
                                self.select_person(a);
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
            if list.is_empty() {
                ui.label(RichText::new(format!("{} {}", ic::CHECK_CIRCLE, crate::i18n::tr("Keine Duplikate gefunden."))).color(GREEN));
            }
        });
        if let Some((a, b)) = merge {
            self.snapshot();
            let name = self.db.name_of(&b);
            tools::merge_persons(&mut self.db, &a, &b);
            self.dup_cache = None;
            self.select_person(&a);
            self.notify(crate::tf!("„{}“ wurde zusammengeführt (⌘Z macht es rückgängig)", name), true);
        }
    }

    pub fn view_cleanup(&mut self, ui: &mut Ui) {
        widgets::view_title(ui, crate::i18n::tr("Aufräumen"), crate::i18n::tr("Nicht mehr verwendete Einträge finden und entfernen"));
        let u = tools::find_unused(&self.db);
        panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width().min(560.0));
            for (label, n, icon, col) in [
                ("Ereignisse ohne Person/Familie", u.events.len(), ic::CALENDAR_DOTS, GREEN),
                ("Orte ohne Ereignis", u.places.len(), ic::MAP_PIN, RED),
                ("Quellen ohne Zitat", u.sources.len(), ic::BOOKS, INDIGO),
                ("Zitate ohne Verweis", u.citations.len(), ic::QUOTES, ORANGE),
                ("Notizen ohne Verweis", u.notes.len(), ic::NOTE, YELLOW),
                ("Medien ohne Verweis", u.media.len(), ic::IMAGES, TEAL),
                ("Archive ohne Quelle", u.repositories.len(), ic::BANK, INDIGO),
                ("Leere Familien", u.families.len(), ic::USERS_THREE, PURPLE),
            ] {
                widgets::list_row(ui, false, false, Some((icon, col)), label, "", &n.to_string());
            }
            ui.add_space(8.0);
            ui.add_enabled_ui(u.total() > 0, |ui| {
                if widgets::pill(ui, &crate::tf!("{} {} Einträge entfernen", ic::BROOM, u.total()), true).clicked() {
                    self.snapshot();
                    tools::remove_unused(&mut self.db, &u);
                    self.notify(crate::i18n::tr("Aufgeräumt (⌘Z macht es rückgängig)"), true);
                }
            });
        });
        ui.add_space(12.0);
        let est = tools::estimate_births(&self.db);
        panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width().min(560.0));
            ui.label(RichText::new(crate::i18n::tr("Fehlende Geburtsjahre schätzen")).font(semibold(14.0)));
            ui.label(RichText::new(crate::i18n::tr("Aus Kindern, Eltern, Partnern, Hochzeit und Tod; eingetragen als „geschätzt um …“.")).size(11.5).color(TEXT_2));
            for (i, (h, y, why)) in est.iter().take(12).enumerate() {
                widgets::list_row(ui, false, i % 2 == 1, Some((ic::CALENDAR_DOTS, ORANGE)), &self.db.name_of(h), why, &format!("um {y}"));
            }
            if est.len() > 12 {
                ui.label(RichText::new(crate::tf!("… und {} weitere", est.len() - 12)).size(11.5).color(TEXT_2));
            }
            ui.add_space(6.0);
            ui.add_enabled_ui(!est.is_empty(), |ui| {
                if widgets::pill(ui, &crate::tf!("{} {} Schätzungen eintragen", ic::MAGIC_WAND, est.len()), true).clicked() {
                    self.snapshot();
                    tools::apply_estimates(&mut self.db, &est);
                    self.notify(crate::i18n::tr("Geschätzte Geburtsjahre eingetragen (⌘Z macht es rückgängig)"), true);
                }
            });
        });
        ui.add_space(12.0);
        panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width().min(560.0));
            ui.label(RichText::new(crate::i18n::tr("Ordnen")).font(semibold(14.0)));
            ui.label(RichText::new(crate::i18n::tr("Kennungen (I0000, F0000 …) neu durchnummerieren und Ereignisse zeitlich sortieren.")).size(11.5).color(TEXT_2));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if widgets::pill(ui, &format!("{} {}", ic::LIST_NUMBERS, crate::i18n::tr("Kennungen neu ordnen")), false).clicked() {
                    self.snapshot();
                    tools::reorder_ids(&mut self.db);
                    self.notify(crate::i18n::tr("Kennungen neu nummeriert"), true);
                }
                if widgets::pill(ui, &format!("{} {}", ic::SORT_ASCENDING, crate::i18n::tr("Ereignisse sortieren")), false).clicked() {
                    self.snapshot();
                    tools::sort_events(&mut self.db);
                    self.notify(crate::i18n::tr("Ereignisse zeitlich sortiert"), true);
                }
            });
        });
    }

    // ------------------------------------------------------------ reports

    pub fn report_frame(&mut self, ui: &mut Ui, title: &str, lines: Vec<(u8, String)>) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).font(semibold(22.0)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::pill(ui, &format!("{} {}", ic::FILE_HTML, crate::i18n::tr("Als HTML sichern")), false).clicked() {
                    let html = report_html(title, &lines);
                    let name = format!("{}.html", title.replace(' ', "_"));
                    match crate::platform::save_file(&name, html.into_bytes()) {
                        Ok((m, _)) => self.notify(m, true),
                        Err(e) if e == "Abgebrochen" => {}
                        Err(e) => self.notify(e, false),
                    }
                }
                if widgets::pill(ui, &format!("{} {}", ic::COPY, crate::i18n::tr("Kopieren")), false).clicked() {
                    let text = lines.iter().map(|(_, t)| t.clone()).collect::<Vec<_>>().join("\n");
                    ui.ctx().copy_text(text);
                    self.notify(crate::i18n::tr("In die Zwischenablage kopiert"), true);
                }
            });
        });
        ui.add_space(8.0);
        let compact = self.compact;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.available_width().min(780.0);
            ui.vertical_centered(|ui| {
                egui::Frame::new()
                    .fill(Color32::WHITE)
                    .corner_radius(CornerRadius::same(2))
                    .shadow(egui::Shadow { offset: [0, 2], blur: 14, spread: 0, color: Color32::from_black_alpha(28) })
                    .inner_margin(egui::Margin::same(if compact { 14 } else { 34 }))
                    .show(ui, |ui| {
                        ui.set_width(w - if compact { 28.0 } else { 68.0 });
                        render_doc_titled(ui, title, &lines);
                    });
            });
            ui.add_space(20.0);
        });
    }

    pub fn short_life(&self, h: &Handle) -> String {
        let Some(p) = self.db.people.get(h) else { return String::new() };
        let mut v = vec![];
        if let Some(b) = self.db.birth(p) {
            v.push(format!("* {}{}", b.date.display(), b.place.as_ref().map(|x| format!(" in {}", self.db.place_title(x))).unwrap_or_default()));
        }
        if let Some(d) = self.db.death(p) {
            v.push(format!("† {}{}", d.date.display(), d.place.as_ref().map(|x| format!(" in {}", self.db.place_title(x))).unwrap_or_default()));
        }
        v.join(", ")
    }

    pub fn view_descendant_report(&mut self, ui: &mut Ui) {
        let Some(root) = self.selected_person().or(self.focus.clone()) else { return };
        let mut lines = vec![(0u8, crate::tf!("Nachkommen von {}", self.db.name_of(&root))), (3u8, "Nummerierung nach d’Aboville (1, 1.1, 1.1.1 …)".to_string())];
        fn walk(app: &KintreeApp, h: &Handle, num: String, depth: usize, out: &mut Vec<(u8, String)>, seen: &mut std::collections::HashSet<Handle>) {
            if depth > 12 || !seen.insert(h.clone()) {
                return;
            }
            let indent = "    ".repeat(depth);
            out.push((2, format!("{indent}{num}  {}  {}", app.db.name_of(h), app.short_life(h))));
            for (f, partner) in app.db.partnerships(h) {
                if let Some(pt) = partner {
                    out.push((3, format!("{indent}      ⚭ {}  {}", app.db.name_of(&pt), app.short_life(&pt))));
                }
                if let Some(fam) = app.db.families.get(&f) {
                    for (i, c) in fam.children.iter().enumerate() {
                        walk(app, &c.hlink, format!("{num}.{}", i + 1), depth + 1, out, seen);
                    }
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        walk(self, &root, "1".into(), 0, &mut lines, &mut seen);
        self.report_frame(ui, "Nachkommenbericht", lines);
    }

    pub fn view_family_report(&mut self, ui: &mut Ui) {
        let Some(h) = self.selected_person().or(self.focus.clone()) else { return };
        let fams = self.db.partnerships(&h);
        let mut lines = vec![(0u8, format!("Familienbericht {}", self.db.name_of(&h)))];
        if fams.is_empty() {
            lines.push((2, crate::i18n::tr("Für diese Person ist keine Familie erfasst.").into()));
        }
        for (f, _) in fams {
            let Some(fam) = self.db.families.get(&f).cloned() else { continue };
            lines.push((1, crate::tf!("Familie {} · {}", fam.id, types::rel_label(&fam.rel_type))));
            for (role, who) in [("Vater / Partner", &fam.father), ("Mutter / Partnerin", &fam.mother)] {
                if let Some(x) = who {
                    lines.push((2, format!("{role}: {}", self.db.name_of(x))));
                    let l = self.short_life(x);
                    if !l.is_empty() {
                        lines.push((3, l));
                    }
                    let (pf, pm) = self.db.parents(x);
                    let par: Vec<String> = [pf, pm].into_iter().flatten().map(|p| self.db.name_of(&p)).collect();
                    if !par.is_empty() {
                        lines.push((3, crate::tf!("Eltern: {}", par.join(" und "))));
                    }
                }
            }
            for r in &fam.event_refs {
                if let Some(e) = self.db.events.get(&r.hlink) {
                    lines.push((2, format!("{}: {}{}", types::event_label(&e.etype), e.date.display(), e.place.as_ref().map(|x| format!(" in {}", self.db.place_title(x))).unwrap_or_default())));
                }
            }
            if !fam.children.is_empty() {
                lines.push((1, crate::tf!("Kinder ({})", fam.children.len())));
                for (i, c) in fam.children.iter().enumerate() {
                    let g = self.db.people.get(&c.hlink).map(|p| p.gender.label()).unwrap_or("");
                    lines.push((2, format!("{}. {} ({g})", i + 1, self.db.name_of(&c.hlink))));
                    let l = self.short_life(&c.hlink);
                    if !l.is_empty() {
                        lines.push((3, l));
                    }
                    for (_, sp) in self.db.partnerships(&c.hlink) {
                        if let Some(sp) = sp {
                            lines.push((3, format!("⚭ {}", self.db.name_of(&sp))));
                        }
                    }
                }
            }
        }
        self.report_frame(ui, "Familienbericht", lines);
    }

    // ------------------------------------------------------------ person list filter

    /// Filter chips above the persons table; returns a predicate result.
    pub fn person_filter_bar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, l) in ["Alle", "Männer", "Frauen", "Lebend", "Verstorben", "Favoriten", "Privat"].iter().enumerate() {
                if chip(ui, l, if i == 0 { ACCENT } else { TEAL }, self.person_filter == i).clicked() {
                    self.person_filter = i;
                }
            }
            if !self.db.tags.is_empty() {
                ui.separator();
                let tags: Vec<Tag> = self.db.tags.values().cloned().collect();
                for t in tags {
                    let sel = self.tag_filter.as_ref() == Some(&t.handle);
                    if chip(ui, &t.name, tag_color(&t), sel).clicked() {
                        self.tag_filter = if sel { None } else { Some(t.handle.clone()) };
                    }
                }
            }
        });
        ui.add_space(6.0);
    }

    pub fn person_matches_filter(&self, p: &Person) -> bool {
        let ok = match self.person_filter {
            1 => p.gender == Gender::Male,
            2 => p.gender == Gender::Female,
            3 => tools::is_living(&self.db, p),
            4 => !tools::is_living(&self.db, p),
            5 => self.db.header.bookmarks.contains(&p.handle),
            6 => p.private,
            _ => true,
        };
        ok && self.tag_filter.as_ref().map(|t| p.tags.contains(t)).unwrap_or(true)
    }
}

pub const NAME_TYPES: &[(&str, &str)] = &[("Birth Name", "Geburtsname"), ("Married Name", "Ehename"), ("Also Known As", "Auch bekannt als"), ("Unknown", "Unbekannt")];

fn name_type_label(t: &str) -> String {
    if crate::i18n::is_en() {
        return t.to_string();
    }
    NAME_TYPES.iter().find(|x| x.0 == t).map(|x| x.1.to_string()).unwrap_or_else(|| t.to_string())
}

pub const ATTRIBUTE_TYPES: &[(&str, &str)] = &[
    ("Nationality", "Staatsangehörigkeit"),
    ("Description", "Beschreibung"),
    ("Identification Number", "Ausweisnummer"),
    ("Number of Children", "Anzahl Kinder"),
    ("Caste", "Stand"),
    ("Nickname", "Spitzname"),
    ("Occupation", "Beruf"),
    ("Cause", "Ursache"),
    ("Age", "Alter"),
    ("Father Age", "Alter des Vaters"),
    ("Mother Age", "Alter der Mutter"),
    ("Witness", "Zeuge"),
    ("Time", "Uhrzeit"),
];

fn attr_label(t: &str) -> String {
    if crate::i18n::is_en() {
        return t.to_string();
    }
    ATTRIBUTE_TYPES.iter().find(|x| x.0 == t).map(|x| x.1.to_string()).unwrap_or_else(|| t.to_string())
}

pub const REPO_TYPES: &[(&str, &str)] = &[
    ("Library", "Bibliothek"),
    ("Cemetery", "Friedhof"),
    ("Church", "Kirche"),
    ("Archive", "Archiv"),
    ("Album", "Album"),
    ("Web site", "Webseite"),
    ("Bookstore", "Buchhandlung"),
    ("Collection", "Sammlung"),
    ("Safe", "Tresor"),
    ("Unknown", "Unbekannt"),
];

fn repo_type_label(t: &str) -> String {
    if crate::i18n::is_en() {
        return t.to_string();
    }
    REPO_TYPES.iter().find(|x| x.0 == t).map(|x| x.1.to_string()).unwrap_or_else(|| t.to_string())
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Document colours (paper reports): steel-blue section bars, dark-blue values.
pub const DOC_BAR: Color32 = Color32::from_rgb(0x3a, 0x6b, 0x8c);
pub const DOC_VALUE: Color32 = Color32::from_rgb(0x1f, 0x4e, 0x6e);

/// Renders report lines: 0 title, 1 section bar, 2 text, 3 small, 4 table row (\t-separated), 5 table header.
pub fn render_doc(ui: &mut Ui, lines: &[(u8, String)]) {
    render_doc_titled(ui, "", lines)
}

/// Like `render_doc`, splitting the title line into report kind and subject.
pub fn render_doc_titled(ui: &mut Ui, kind_title: &str, lines: &[(u8, String)]) {
    let w = ui.available_width();
    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let today = {
            let days = now_ts().div_euclid(86400) + 719468;
            let era = days.div_euclid(146097);
            let doe = days - era * 146097;
            let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
            let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let d = doy - (153 * mp + 2) / 5 + 1;
            let m = if mp < 10 { mp + 3 } else { mp - 9 };
            let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
            format!("{d:02}.{m:02}.{y}")
        };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            ui.label(RichText::new(today).size(11.5).color(DOC_VALUE));
        });
        for (s, t) in lines {
            match s {
                0 => {
                    ui.add_space(10.0);
                    let (kind, rest) = if !kind_title.is_empty() && t.starts_with(kind_title) {
                        (kind_title, t[kind_title.len()..].trim_start_matches(':').trim())
                    } else {
                        let mut parts = t.splitn(2, ' ');
                        (parts.next().unwrap_or("").trim_end_matches(':'), parts.next().unwrap_or(""))
                    };
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(kind.to_uppercase()).font(semibold(22.0)));
                        if !rest.is_empty() {
                            ui.label(RichText::new(rest.to_uppercase()).size(15.0));
                        }
                    });
                    ui.add_space(12.0);
                }
                1 => {
                    ui.add_space(10.0);
                    let (r, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::ZERO, DOC_BAR);
                    ui.painter().text(r.left_center() + vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, t.to_uppercase(), semibold(13.0), Color32::WHITE);
                }
                4 | 5 => {
                    let cells: Vec<&str> = t.split('\t').collect();
                    let n = cells.len().max(1);
                    let cw = w / n as f32;
                    let (r, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
                    let p = ui.painter();
                    for (i, c) in cells.iter().enumerate() {
                        let pos = egui::pos2(r.min.x + i as f32 * cw + 4.0, r.center().y);
                        let txt = widgets::ellipsize(c, cw - 8.0, 6.3);
                        if *s == 5 {
                            p.text(pos, egui::Align2::LEFT_CENTER, txt, semibold(11.5), TEXT);
                        } else {
                            p.text(pos, egui::Align2::LEFT_CENTER, txt, regular(11.5), if i == 0 { TEXT } else { DOC_VALUE });
                        }
                    }
                    p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(if *s == 5 { 1.0 } else { 0.5 }, if *s == 5 { DOC_BAR } else { Color32::from_black_alpha(30) }));
                }
                2 => {
                    ui.label(RichText::new(t).size(13.0).color(DOC_VALUE));
                }
                _ => {
                    ui.label(RichText::new(t).size(11.5).color(TEXT_2));
                }
            }
        }
    });
}

pub fn report_html(title: &str, lines: &[(u8, String)]) -> String {
    let mut h = format!(
        "<!DOCTYPE html><html lang=\"de\"><head><meta charset=\"utf-8\"><title>{}</title><style>body{{font-family:-apple-system,Helvetica,Arial,sans-serif;max-width:760px;margin:40px auto;color:#1d1d1f;line-height:1.45}}h1{{font-size:26px}}h2{{font-size:14px;color:#fff;background:#3a6b8c;padding:5px 8px;margin-top:22px;text-transform:uppercase}}td,th{{border-bottom:1px solid #ddd;padding:3px 6px;text-align:left;font-size:13px}}table{{border-collapse:collapse;width:100%}}p{{margin:2px 0;white-space:pre-wrap}}.s{{color:#6e6e73;font-size:13px}}</style></head><body>\n",
        esc(title)
    );
    for (s, t) in lines {
        match s {
            0 => h.push_str(&format!("<h1>{}</h1>\n", esc(t))),
            1 => h.push_str(&format!("<h2>{}</h2>\n", esc(t))),
            2 => h.push_str(&format!("<p>{}</p>\n", esc(t))),
            4 => h.push_str(&format!("<table><tr>{}</tr></table>\n", t.split('\t').map(|c| format!("<td>{}</td>", esc(c))).collect::<String>())),
            5 => h.push_str(&format!("<table><tr>{}</tr></table>\n", t.split('\t').map(|c| format!("<th>{}</th>", esc(c))).collect::<String>())),
            _ => h.push_str(&format!("<p class=\"s\">{}</p>\n", esc(t))),
        }
    }
    h.push_str("<p class=\"s\" style=\"margin-top:30px\">Erstellt mit Kintree</p></body></html>\n");
    h
}

#[allow(dead_code)]
fn _unused(_: Date) {}
