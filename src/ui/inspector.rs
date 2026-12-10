//! Right-hand inspector: edit the selected person (or family, event, place, …).

use crate::app::{KintreeApp, Sel};
use crate::date::Date;
use crate::model::*;
use crate::theme::*;
use crate::types;
use crate::ui::widgets::{self, card, commit_field, date_field, text_field};
use egui::{vec2, Color32, RichText, Sense, Ui};
use egui_phosphor::regular as ic;

impl KintreeApp {
    pub fn inspector(&mut self, ui: &mut Ui) {
        if matches!(self.sel, Sel::Person(_)) || matches!(self.sel, Sel::None) {
            ui.horizontal(|ui| {
                let w = ui.available_width();
                let seg_w = 250.0;
                ui.add_space(((w - seg_w) / 2.0).max(0.0));
                widgets::segmented(
                    ui,
                    &mut self.inspector_tab,
                    &[crate::i18n::tr("Bearbeiten"), crate::i18n::tr("Personen"), crate::i18n::tr("Verwandte")],
                );
            });
            ui.add_space(8.0);
        }
        if self.inspector_tab == 1 && matches!(self.sel, Sel::Person(_) | Sel::None) {
            self.all_persons_picker(ui);
            return;
        }
        if self.inspector_tab == 2 && matches!(self.sel, Sel::Person(_) | Sel::None) {
            self.relatives_tab(ui);
            return;
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                match self.sel.clone() {
                    Sel::Person(h) => self.person_editor(ui, &h),
                    Sel::Family(h) => self.family_editor(ui, &h),
                    Sel::Event(h) => self.event_editor(ui, &h),
                    Sel::Place(h) => self.place_editor(ui, &h),
                    Sel::Source(h) => self.source_editor(ui, &h),
                    Sel::Note(h) => self.note_editor(ui, &h),
                    Sel::Media(h) => self.media_editor(ui, &h),
                Sel::Citation(h) => self.citation_editor(ui, &h),
                Sel::Repository(h) => self.repository_editor(ui, &h),
                    Sel::None => {
                        ui.label(RichText::new(crate::i18n::tr("Nichts ausgewählt")).color(TEXT_2));
                    }
                }
            });
    }

    fn all_persons_picker(&mut self, ui: &mut Ui) {
        widgets::search_field(ui, &mut self.list_search, crate::i18n::tr("Personen filtern"),
            ui.available_width(),
        );
        ui.add_space(6.0);
        let q = self.list_search.to_lowercase();
        let rows: Vec<(Handle, String, String, Gender)> = self
            .db
            .people_sorted()
            .into_iter()
            .filter(|p| {
                q.is_empty()
                    || p.name.full().to_lowercase().contains(&q)
                    || p.id.to_lowercase() == q
            })
            .map(|p| {
                (
                    p.handle.clone(),
                    p.name.sortable(),
                    self.db.lifespan(p),
                    p.gender,
                )
            })
            .collect();
        let sel = self.selected_person();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, 38.0, rows.len(), |ui, range| {
                for i in range {
                    let (h, name, life, g) = &rows[i];
                    let r = widgets::list_row(
                        ui,
                        sel.as_ref() == Some(h),
                        i % 2 == 1,
                        Some((widgets::gender_icon(*g), crate::theme::gender_color(*g))),
                        name,
                        life,
                        "",
                    );
                    if r.clicked() {
                        self.select_person(h);
                    }
                    if r.double_clicked() {
                        self.focus_person(h);
                        self.inspector_tab = 0;
                    }
                }
            });
    }

    fn person_editor(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(p) = self.db.people.get(h).cloned() else {
            return;
        };
        let w = ui.available_width();
        // header
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
            widgets::avatar(ui.painter(), r.center(), 25.0, &p);
            ui.vertical(|ui| {
                ui.label(RichText::new(p.name.full()).font(semibold(15.0)));
                let mut sub = self.db.lifespan(&p);
                if let Some(occ) = self
                    .db
                    .person_event(&p, "Occupation")
                    .map(|e| e.description.clone())
                    .filter(|d| !d.is_empty())
                {
                    if !sub.is_empty() {
                        sub.push_str(" · ");
                    }
                    sub.push_str(&occ);
                }
                ui.label(RichText::new(sub).color(TEXT_2).size(12.0));
                ui.label(
                    RichText::new(format!("ID {}", p.id))
                        .color(TEXT_3)
                        .size(11.0),
                );
            });
        });

        // actions
        card(ui, ic::LIGHTNING, ACCENT, crate::i18n::tr("Aktionen"), None, |ui| {
            let tw = ((ui.available_width() - 16.0) / 3.0).floor();
            ui.horizontal(|ui| {
                if widgets::action_tile(ui, ic::USER_PLUS, crate::i18n::tr("Vater"), MALE, tw).clicked() {
                    self.add_relative(h, "father");
                }
                if widgets::action_tile(ui, ic::USER_PLUS, crate::i18n::tr("Mutter"), FEMALE, tw).clicked() {
                    self.add_relative(h, "mother");
                }
                if widgets::action_tile(ui, ic::HEART, crate::i18n::tr("Partner"), PINK, tw).clicked() {
                    self.add_relative(h, "partner");
                }
            });
            ui.horizontal(|ui| {
                if widgets::action_tile(ui, ic::BABY, crate::i18n::tr("Kind"), ORANGE, tw).clicked() {
                    self.add_relative(h, "child");
                }
                if widgets::action_tile(ui, ic::TREE_STRUCTURE, crate::i18n::tr("Im Baum zeigen"), GREEN, tw)
                    .clicked()
                {
                    self.focus_person(h);
                    self.go(crate::app::View::Tree);
                }
                if widgets::action_tile(ui, ic::PROHIBIT, crate::i18n::tr("Person löschen"), RED, tw).clicked() {
                    self.confirm_delete = Some(h.clone());
                }
            });
            let is_home = self.db.header.home_person.as_ref() == Some(h);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !is_home,
                        egui::Button::new(
                            RichText::new(format!("{} {}", ic::HOUSE_LINE, crate::i18n::tr("Als Stammperson festlegen")))
                                .size(12.0),
                        ),
                    )
                    .clicked()
                {
                    self.snapshot();
                    self.db.header.home_person = Some(h.clone());
                }
                if is_home {
                    ui.label(
                        RichText::new(format!("{} {}", ic::HOUSE_LINE, crate::i18n::tr("Stammperson")))
                            .size(11.5)
                            .color(TEXT_2),
                    );
                }
            });
        });

        self.person_tags_card(ui, h);

        // name & gender
        let mut changed = false;
        let mut np = p.clone();
        card(ui, ic::IDENTIFICATION_CARD, ORANGE, crate::i18n::tr("Name & Geschlecht"),
            None,
            |ui| {
                let fw = ((ui.available_width() - 8.0) / 2.0).floor();
                ui.horizontal(|ui| {
                    changed |= text_field(ui, crate::i18n::tr("Vorname(n)"), &mut np.name.first, fw);
                    changed |= text_field(ui, crate::i18n::tr("Nachname"), np.name.surname_mut(), fw);
                });
                ui.horizontal(|ui| {
                    changed |= text_field(ui, crate::i18n::tr("Rufname"), &mut np.name.call, fw);
                    changed |= text_field(ui, crate::i18n::tr("Titel"), &mut np.name.title, fw);
                });
                ui.horizontal(|ui| {
                    changed |= text_field(ui, crate::i18n::tr("Namenszusatz"), &mut np.name.suffix, fw);
                    ui.vertical(|ui| {
                        ui.set_width(fw);
                        widgets::field_label(ui, crate::i18n::tr("Geschlecht"));
                        egui::ComboBox::from_id_salt(("gender", h))
                            .width(fw)
                            .selected_text(format!(
                                "{} {}",
                                widgets::gender_icon(np.gender),
                                np.gender.label()
                            ))
                            .show_ui(ui, |ui| {
                                for g in [Gender::Male, Gender::Female, Gender::Unknown] {
                                    if ui
                                        .selectable_value(
                                            &mut np.gender,
                                            g,
                                            format!("{} {}", widgets::gender_icon(g), g.label()),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                    });
                });
                ui.horizontal(|ui| {
                    changed |= text_field(ui, crate::i18n::tr("Spitzname"), &mut np.name.nick, fw);
                    ui.vertical(|ui| {
                        ui.set_width(fw);
                        widgets::field_label(ui, crate::i18n::tr("Privat"));
                        changed |= ui
                            .checkbox(&mut np.private, crate::i18n::tr("Nicht veröffentlichen"))
                            .changed();
                    });
                });
            },
        );
        if changed {
            np.change = now_ts();
            self.db.people.insert(h.clone(), np);
            self.dirty = true;
        }

        // events
        let evs: Vec<(EventRef, Event)> = p
            .event_refs
            .iter()
            .filter_map(|r| self.db.events.get(&r.hlink).map(|e| (r.clone(), e.clone())))
            .collect();
        let count = format!("({})", evs.len());
        card(ui, ic::CALENDAR_DOTS, GREEN, crate::i18n::tr("Ereignisse"),
            Some(&count),
            |ui| {
                let mut sorted = evs.clone();
                sorted.sort_by_key(|(_, e)| e.date.sort_key());
                for (i, (r, e)) in sorted.iter().enumerate() {
                    if i > 0 {
                        ui.separator();
                    }
                    self.event_inline(ui, e, Some(h), &r.role);
                }
                ui.add_space(2.0);
                ui.menu_button(
                    RichText::new(format!("{} {}", ic::PLUS_CIRCLE, crate::i18n::tr("Ereignis hinzufügen"))).color(ACCENT),
                    |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(320.0)
                            .show(ui, |ui| {
                                for (t, label, _, fam) in types::EVENT_TYPES {
                                    if *fam {
                                        continue;
                                    }
                                    if ui
                                        .button(format!("{} {}", crate::theme::event_icon(t), label))
                                        .clicked()
                                    {
                                        self.snapshot();
                                        self.db.add_person_event(h, t, Date::default(), None);
                                        ui.close();
                                    }
                                }
                            });
                    },
                );
            },
        );

        // family
        card(ui, ic::USERS_THREE, PURPLE, crate::i18n::tr("Familie"), None, |ui| {
            let (f, m) = self.db.parents(h);
            ui.label(RichText::new(crate::i18n::tr("Eltern")).size(11.0).color(TEXT_2));
            let mut any = false;
            for x in [f, m].into_iter().flatten() {
                any = true;
                self.person_link(ui, &x);
            }
            if !any {
                ui.label(
                    RichText::new(crate::i18n::tr("Keine Eltern erfasst"))
                        .color(TEXT_3)
                        .size(12.0),
                );
            }
            for (fam_h, partner) in self.db.partnerships(h) {
                let Some(fam) = self.db.families.get(&fam_h).cloned() else {
                    continue;
                };
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Partnerschaft · {}",
                            types::rel_label(&fam.rel_type)
                        ))
                        .size(11.0)
                        .color(TEXT_2),
                    );
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(ic::PENCIL_SIMPLE).size(11.0).color(ACCENT),
                            )
                            .frame(false),
                        )
                        .on_hover_text(crate::i18n::tr("Familie bearbeiten"))
                        .clicked()
                    {
                        self.sel = Sel::Family(fam_h.clone());
                    }
                });
                if let Some(pt) = partner {
                    self.person_link(ui, &pt);
                }
                if let Some(m) = self.db.family_event(&fam, "Marriage") {
                    let mut t = format!("{} {}", ic::HEART, m.date.display());
                    if let Some(pl) = &m.place {
                        t.push_str(&format!(" · {}", self.db.place_title(pl)));
                    }
                    ui.label(RichText::new(t).size(11.5).color(TEXT_2));
                }
                if !fam.children.is_empty() {
                    ui.label(
                        RichText::new(crate::tf!("Kinder ({})", fam.children.len()))
                            .size(11.0)
                            .color(TEXT_2),
                    );
                    for c in &fam.children {
                        self.person_link(ui, &c.hlink);
                    }
                }
            }
            let sibs = self.db.siblings(h);
            if !sibs.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(crate::tf!("Geschwister ({})", sibs.len()))
                        .size(11.0)
                        .color(TEXT_2),
                );
                for s in sibs {
                    self.person_link(ui, &s);
                }
            }
        });

        self.person_more_card(ui, h);
        self.person_links_card(ui, h);
        self.web_research_card(ui, h);

        // notes
        let notes: Vec<Note> = p
            .notes
            .iter()
            .filter_map(|n| self.db.notes.get(n).cloned())
            .collect();
        let nc = format!("({})", notes.len());
        card(ui, ic::NOTE, YELLOW, crate::i18n::tr("Notizen"), Some(&nc), |ui| {
            for n in notes {
                let mut t = n.text.clone();
                let r = ui.add(
                    egui::TextEdit::multiline(&mut t)
                        .desired_rows(2)
                        .desired_width(ui.available_width()),
                );
                if r.changed() {
                    if let Some(nn) = self.db.notes.get_mut(&n.handle) {
                        nn.text = t;
                        nn.change = now_ts();
                        self.dirty = true;
                    }
                }
            }
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(format!("{} {}", ic::PLUS_CIRCLE, crate::i18n::tr("Notiz hinzufügen")))
                            .color(ACCENT),
                    )
                    .frame(false),
                )
                .clicked()
            {
                self.snapshot();
                let n = self.db.add_note("");
                if let Some(n2) = self.db.notes.get_mut(&n) {
                    n2.ntype = "Person Note".into();
                }
                self.db.people.get_mut(h).unwrap().notes.push(n);
            }
        });

        // sources
        let cits: Vec<Citation> = p
            .citations
            .iter()
            .filter_map(|c| self.db.citations.get(c).cloned())
            .collect();
        let cc = format!("({})", cits.len());
        card(ui, ic::BOOKS, INDIGO, crate::i18n::tr("Quellen"), Some(&cc), |ui| {
            for c in &cits {
                let title = c
                    .source
                    .as_ref()
                    .and_then(|s| self.db.sources.get(s))
                    .map(|s| s.title.clone())
                    .unwrap_or_else(|| "?".into());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(ic::BOOK_OPEN).color(INDIGO));
                    if ui.link(widgets::ellipsize(&title, w - 80.0, 6.5)).clicked() {
                        if let Some(s) = &c.source {
                            self.sel = Sel::Source(s.clone());
                        }
                    }
                });
                if !c.page.is_empty() {
                    ui.label(
                        RichText::new(format!("    {}", c.page))
                            .size(11.5)
                            .color(TEXT_2),
                    );
                }
            }
            if !self.db.sources.is_empty() {
                ui.menu_button(
                    RichText::new(format!("{} {}", ic::PLUS_CIRCLE, crate::i18n::tr("Quelle zitieren"))).color(ACCENT),
                    |ui| {
                        let list: Vec<(Handle, String)> = self
                            .db
                            .sources
                            .values()
                            .map(|s| (s.handle.clone(), s.title.clone()))
                            .collect();
                        egui::ScrollArea::vertical()
                            .max_height(300.0)
                            .show(ui, |ui| {
                                for (sh, t) in list {
                                    if ui.button(t).clicked() {
                                        self.snapshot();
                                        let c = self.db.add_citation(&sh, "");
                                        self.db.people.get_mut(h).unwrap().citations.push(c);
                                        ui.close();
                                    }
                                }
                            });
                    },
                );
            }
        });

        // media
        if !p.media.is_empty() {
            let mc = format!("({})", p.media.len());
            card(ui, ic::IMAGES, TEAL, crate::i18n::tr("Medien"), Some(&mc), |ui| {
                for m in &p.media {
                    if let Some(me) = self.db.media.get(m) {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(ic::IMAGE).color(TEAL));
                            ui.vertical(|ui| {
                                ui.label(if me.desc.is_empty() {
                                    me.path.clone()
                                } else {
                                    me.desc.clone()
                                });
                                ui.label(RichText::new(&me.path).size(10.5).color(TEXT_3));
                            });
                        });
                    }
                }
            });
        }
        ui.add_space(20.0);
    }

    fn person_link(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(p) = self.db.people.get(h) else {
            return;
        };
        let label = format!("{}  {}", p.name.full(), self.db.lifespan(p));
        let g = p.gender;
        let r = ui.horizontal(|ui| {
            ui.label(RichText::new(widgets::gender_icon(g)).color(crate::theme::gender_color(g)));
            ui.add(egui::Label::new(RichText::new(label).color(ACCENT)).sense(Sense::click()))
        });
        let resp = r.inner.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.double_clicked() {
            self.focus_person(h);
        } else if resp.clicked() {
            self.select_person(h);
        }
    }

    /// Compact event editor used inside the person/family inspector.
    fn event_inline(&mut self, ui: &mut Ui, e: &Event, owner: Option<&Handle>, role: &str) {
        let id = ui.scope_id().with(("ev", &e.handle));
        let fw = ((ui.available_width() - 34.0) / 2.0).floor();
        let mut ne = e.clone();
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(crate::theme::event_icon(&e.etype))
                    .size(16.0)
                    .color(GREEN),
            );
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(fw);
                        widgets::field_label(ui, crate::i18n::tr("Art"));
                        egui::ComboBox::from_id_salt(id.with("type"))
                            .width(fw)
                            .selected_text(types::event_label(&ne.etype))
                            .show_ui(ui, |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(280.0)
                                    .show(ui, |ui| {
                                        for (t, label, _, _) in types::EVENT_TYPES {
                                            if ui
                                                .selectable_value(
                                                    &mut ne.etype,
                                                    t.to_string(),
                                                    *label,
                                                )
                                                .changed()
                                            {
                                                changed = true;
                                            }
                                        }
                                    });
                            });
                    });
                    changed |= date_field(ui, id.with("date"), crate::i18n::tr("Datum"), &mut ne.date, fw);
                });
                let place_title = ne
                    .place
                    .as_ref()
                    .map(|p| self.db.place_title(p))
                    .unwrap_or_default();
                if let Some(t) = commit_field(ui, id.with("place"), crate::i18n::tr("Ort"), &place_title, crate::i18n::tr("Ort, Region, Land"),
                    fw * 2.0 + 8.0,
                ) {
                    let ph = self.db.place_by_title_or_new(&t);
                    ne.place = ph;
                    changed = true;
                }
                let desc_label = if ne.etype == "Occupation" {
                    "Beruf"
                } else {
                    "Beschreibung"
                };
                changed |= text_field(ui, desc_label, &mut ne.description, fw * 2.0 + 8.0);
                ui.horizontal(|ui| {
                    if role != "Primary" && role != "Family" && !role.is_empty() {
                        ui.label(
                            RichText::new(crate::tf!("Rolle: {}", role))
                                .size(11.0)
                                .color(TEXT_3),
                        );
                    }
                    if !ne.citations.is_empty() {
                        ui.label(
                            RichText::new(crate::tf!("{} {} Quelle(n)", ic::BOOKS, ne.citations.len()))
                            .size(11.0)
                            .color(INDIGO),
                        );
                    }
                    if let Some(o) = owner {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!("{} {}", ic::TRASH, crate::i18n::tr("Entfernen")))
                                        .size(11.0)
                                        .color(RED),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            self.snapshot();
                            if self.db.people.contains_key(o) {
                                self.db.delete_event_from_person(o, &e.handle);
                            } else if let Some(f) = self.db.families.get_mut(o) {
                                f.event_refs.retain(|r| r.hlink != e.handle);
                            }
                        }
                    }
                });
            });
        });
        if changed && self.db.events.contains_key(&e.handle) {
            ne.change = now_ts();
            self.db.events.insert(e.handle.clone(), ne);
            self.dirty = true;
        }
    }

    fn family_editor(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(f) = self.db.families.get(h).cloned() else {
            return;
        };
        ui.label(RichText::new(self.db.family_label(&f)).font(semibold(15.0)));
        ui.label(
            RichText::new(crate::tf!("Familie {}", f.id))
                .color(TEXT_3)
                .size(11.0),
        );
        let mut nf = f.clone();
        let mut changed = false;
        card(ui, ic::USERS_THREE, PURPLE, crate::i18n::tr("Familie"), None, |ui| {
            widgets::field_label(ui, crate::i18n::tr("Beziehung"));
            egui::ComboBox::from_id_salt(("rel", h))
                .selected_text(types::rel_label(&nf.rel_type))
                .show_ui(ui, |ui| {
                    for (t, l) in types::FAMILY_REL_TYPES {
                        changed |= ui
                            .selectable_value(&mut nf.rel_type, t.to_string(), *l)
                            .changed();
                    }
                });
            for (label, who) in [
                ("Vater / Partner 1", f.father.clone()),
                ("Mutter / Partner 2", f.mother.clone()),
            ] {
                widgets::field_label(ui, label);
                match who {
                    Some(p) => self.person_link(ui, &p),
                    None => {
                        ui.label(RichText::new("—").color(TEXT_3));
                    }
                }
            }
            widgets::field_label(ui, &crate::tf!("Kinder ({})", f.children.len()));
            for c in &f.children {
                self.person_link(ui, &c.hlink);
            }
        });
        if changed {
            nf.change = now_ts();
            self.db.families.insert(h.clone(), nf);
            self.dirty = true;
        }
        let evs: Vec<Event> = f
            .event_refs
            .iter()
            .filter_map(|r| self.db.events.get(&r.hlink).cloned())
            .collect();
        card(ui, ic::CALENDAR_DOTS, GREEN, crate::i18n::tr("Ereignisse"), None, |ui| {
            for e in &evs {
                self.event_inline(ui, e, Some(h), "Family");
                ui.separator();
            }
            ui.menu_button(
                RichText::new(format!("{} {}", ic::PLUS_CIRCLE, crate::i18n::tr("Ereignis hinzufügen"))).color(ACCENT),
                |ui| {
                    for (t, label, _, fam) in types::EVENT_TYPES {
                        if *fam
                            && ui
                                .button(format!("{} {}", crate::theme::event_icon(t), label))
                                .clicked()
                        {
                            self.snapshot();
                            self.db.add_family_event(h, t, Date::default(), None);
                            ui.close();
                        }
                    }
                },
            );
        });
    }

    fn event_editor(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(e) = self.db.events.get(h).cloned() else {
            return;
        };
        ui.label(
            RichText::new(format!(
                "{} {}",
                crate::theme::event_icon(&e.etype),
                types::event_label(&e.etype)
            ))
            .font(semibold(15.0)),
        );
        ui.label(
            RichText::new(crate::tf!("Ereignis {}", e.id))
                .color(TEXT_3)
                .size(11.0),
        );
        card(ui, ic::CALENDAR_DOTS, GREEN, crate::i18n::tr("Ereignis"), None, |ui| {
            self.event_inline(ui, &e, None, "");
        });
        let who = self.db.event_participants(h);
        card(ui, ic::USERS, PURPLE, crate::i18n::tr("Beteiligte"), None, |ui| {
            for w in who {
                ui.label(w);
            }
        });
    }

    fn place_editor(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(p) = self.db.places.get(h).cloned() else {
            return;
        };
        ui.label(RichText::new(self.db.place_title(h)).font(semibold(15.0)));
        ui.label(
            RichText::new(crate::tf!("Ort {}", p.id))
                .color(TEXT_3)
                .size(11.0),
        );
        let mut np = p.clone();
        let mut changed = false;
        card(ui, ic::MAP_PIN, RED, crate::i18n::tr("Ort"), None, |ui| {
            let fw = ((ui.available_width() - 8.0) / 2.0).floor();
            changed |= text_field(ui, crate::i18n::tr("Name"), &mut np.name, fw * 2.0 + 8.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(fw);
                    widgets::field_label(ui, crate::i18n::tr("Art"));
                    egui::ComboBox::from_id_salt(("ptype", h))
                        .width(fw)
                        .selected_text(types::place_type_label(&np.ptype))
                        .show_ui(ui, |ui| {
                            for (t, l) in types::PLACE_TYPES {
                                changed |= ui
                                    .selectable_value(&mut np.ptype, t.to_string(), *l)
                                    .changed();
                            }
                        });
                });
                ui.vertical(|ui| {
                    ui.set_width(fw);
                    widgets::field_label(ui, crate::i18n::tr("Liegt in"));
                    let cur = np
                        .enclosed_by
                        .first()
                        .map(|e| self.db.place_title(e))
                        .unwrap_or_else(|| "—".into());
                    let mut choice: Option<Option<Handle>> = None;
                    egui::ComboBox::from_id_salt(("encl", h))
                        .width(fw)
                        .selected_text(widgets::ellipsize(&cur, fw - 20.0, 6.5))
                        .show_ui(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(280.0)
                                .show(ui, |ui| {
                                    if ui
                                        .selectable_label(np.enclosed_by.is_empty(), "—")
                                        .clicked()
                                    {
                                        choice = Some(None);
                                    }
                                    let mut all: Vec<(Handle, String)> = self
                                        .db
                                        .places
                                        .values()
                                        .filter(|x| &x.handle != h)
                                        .map(|x| (x.handle.clone(), self.db.place_title(&x.handle)))
                                        .collect();
                                    all.sort_by(|a, b| a.1.cmp(&b.1));
                                    for (ph, t) in all {
                                        if ui
                                            .selectable_label(
                                                np.enclosed_by.first() == Some(&ph),
                                                t,
                                            )
                                            .clicked()
                                        {
                                            choice = Some(Some(ph));
                                        }
                                    }
                                });
                        });
                    if let Some(c) = choice {
                        np.enclosed_by = c.into_iter().collect();
                        changed = true;
                    }
                });
            });
            ui.horizontal(|ui| {
                changed |= text_field(ui, crate::i18n::tr("Breitengrad"), &mut np.lat, fw);
                changed |= text_field(ui, crate::i18n::tr("Längengrad"), &mut np.long, fw);
            });
            changed |= text_field(
                ui,
                "Vollständiger Titel (optional)",
                &mut np.title,
                fw * 2.0 + 8.0,
            );
        });
        if changed {
            np.change = now_ts();
            self.db.places.insert(h.clone(), np);
            self.dirty = true;
        }
        let evs: Vec<Event> = self
            .db
            .events
            .values()
            .filter(|e| e.place.as_ref() == Some(h))
            .cloned()
            .collect();
        let c = format!("({})", evs.len());
        card(ui, ic::CALENDAR_DOTS, GREEN, crate::i18n::tr("Ereignisse an diesem Ort"),
            Some(&c),
            |ui| {
                for e in evs.iter().take(60) {
                    let who = self.db.event_participants(&e.handle).join(", ");
                    ui.label(
                        RichText::new(format!(
                            "{} {} · {}",
                            types::event_label(&e.etype),
                            e.date.display(),
                            who
                        ))
                        .size(12.0),
                    );
                }
            },
        );
    }

    fn source_editor(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(s) = self.db.sources.get(h).cloned() else {
            return;
        };
        ui.label(RichText::new(&s.title).font(semibold(15.0)));
        ui.label(
            RichText::new(crate::tf!("Quelle {}", s.id))
                .color(TEXT_3)
                .size(11.0),
        );
        let mut ns = s.clone();
        let mut changed = false;
        card(ui, ic::BOOKS, INDIGO, crate::i18n::tr("Quelle"), None, |ui| {
            let w = ui.available_width();
            changed |= text_field(ui, crate::i18n::tr("Titel"), &mut ns.title, w);
            changed |= text_field(ui, crate::i18n::tr("Autor"), &mut ns.author, w);
            changed |= text_field(ui, crate::i18n::tr("Veröffentlichung"), &mut ns.pubinfo, w);
            changed |= text_field(ui, crate::i18n::tr("Kurztitel"), &mut ns.abbrev, w);
            for r in &ns.repo_refs {
                if let Some(repo) = self.db.repositories.get(&r.hlink) {
                    ui.label(
                        RichText::new(format!(
                            "{} {} {}",
                            ic::BANK,
                            repo.name,
                            if r.callno.is_empty() {
                                String::new()
                            } else {
                                format!("· {}", r.callno)
                            }
                        ))
                        .size(12.0)
                        .color(TEXT_2),
                    );
                }
            }
        });
        if changed {
            ns.change = now_ts();
            self.db.sources.insert(h.clone(), ns);
            self.dirty = true;
        }
        let cits: Vec<Citation> = self
            .db
            .citations
            .values()
            .filter(|c| c.source.as_ref() == Some(h))
            .cloned()
            .collect();
        let c = format!("({})", cits.len());
        card(ui, ic::QUOTES, ORANGE, crate::i18n::tr("Zitate"), Some(&c), |ui| {
            for cit in cits {
                let mut users = vec![];
                for p in self.db.people.values() {
                    if p.citations.contains(&cit.handle) {
                        users.push(p.name.full());
                    }
                }
                for e in self.db.events.values() {
                    if e.citations.contains(&cit.handle) {
                        users.push(format!(
                            "{} ({})",
                            types::event_label(&e.etype),
                            self.db.event_participants(&e.handle).join(", ")
                        ));
                    }
                }
                for f in self.db.families.values() {
                    if f.citations.contains(&cit.handle) {
                        users.push(self.db.family_label(f));
                    }
                }
                ui.label(
                    RichText::new(format!(
                        "{} {}",
                        if cit.page.is_empty() {
                            "—"
                        } else {
                            &cit.page
                        },
                        if users.is_empty() {
                            String::new()
                        } else {
                            format!("→ {}", users.join("; "))
                        }
                    ))
                    .size(12.0),
                );
                ui.label(
                    RichText::new(crate::tf!("Zuverlässigkeit: {}", types::confidence_label(cit.confidence.min(4) as u8)))
                    .size(10.5)
                    .color(TEXT_3),
                );
            }
        });
    }

    fn note_editor(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(n) = self.db.notes.get(h).cloned() else {
            return;
        };
        ui.label(RichText::new(format!("Notiz {}", n.id)).font(semibold(15.0)));
        ui.label(
            RichText::new(types::note_type_label(&n.ntype))
                .color(TEXT_3)
                .size(11.0),
        );
        card(ui, ic::NOTE, YELLOW, crate::i18n::tr("Text"), None, |ui| {
            let mut t = n.text.clone();
            if ui
                .add(
                    egui::TextEdit::multiline(&mut t)
                        .desired_rows(10)
                        .desired_width(ui.available_width()),
                )
                .changed()
            {
                if let Some(nn) = self.db.notes.get_mut(h) {
                    nn.text = t;
                    nn.change = now_ts();
                    self.dirty = true;
                }
            }
        });
    }

    fn media_editor(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(m) = self.db.media.get(h).cloned() else {
            return;
        };
        ui.label(
            RichText::new(if m.desc.is_empty() { &m.path } else { &m.desc }).font(semibold(15.0)),
        );
        ui.label(
            RichText::new(format!("Medium {}", m.id))
                .color(TEXT_3)
                .size(11.0),
        );
        let mut nm = m.clone();
        let mut changed = false;
        card(ui, ic::IMAGES, TEAL, crate::i18n::tr("Medium"), None, |ui| {
            let w = ui.available_width();
            changed |= text_field(ui, crate::i18n::tr("Beschreibung"), &mut nm.desc, w);
            changed |= text_field(ui, crate::i18n::tr("Datei / Pfad"), &mut nm.path, w);
            changed |= text_field(ui, crate::i18n::tr("Typ (MIME)"), &mut nm.mime, w);
            ui.label(RichText::new(crate::i18n::tr("Bilddateien bleiben am ursprünglichen Ort; gespeichert wird der Verweis (wie in Gramps).")).size(10.5).color(TEXT_3));
        });
        if changed {
            nm.change = now_ts();
            self.db.media.insert(h.clone(), nm);
            self.dirty = true;
        }
        let _ = Color32::WHITE;
    }
}
