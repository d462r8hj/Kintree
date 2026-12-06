//! Area overview pages and further views modelled on the original's feature
//! set (from the person's screenshots): research assistant, search, author,
//! quiz, gallery, statistics chart, lists, more reports, family book.

use crate::app::{KintreeApp, Mode, Sel, View};
use crate::date::{Date, DateMod};
use crate::i18n::tr;
use crate::model::*;
use crate::tf;
use crate::theme::*;
use crate::types;
use crate::ui::widgets::{self, card, panel_frame};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, RichText, Sense, Stroke, Ui};
use egui_phosphor::regular as ic;
use std::collections::{BTreeMap, HashSet};

#[derive(Default)]
pub struct SearchState {
    pub gender: usize,
    pub first: String,
    pub last: String,
    pub year_from: String,
    pub year_to: String,
    pub place: String,
    pub occupation: String,
    pub living: usize,
}

#[derive(Default)]
pub struct AssistantState {
    pub skipped: HashSet<String>,
    pub current: Option<String>,
    pub a: String,
    pub b: String,
    pub gender: usize,
}

#[derive(Default)]
pub struct QuizState {
    pub seed: u64,
    pub question: Option<(String, Vec<String>, usize, Option<Handle>)>,
    pub answered: Option<usize>,
    pub right: u32,
    pub total: u32,
}

#[derive(Clone)]
enum Question {
    Child { fam: Handle, text: String },
    MarriageDate { fam: Handle, text: String },
    MarriagePlace { fam: Handle, text: String },
    BirthDate { person: Handle, text: String },
    BirthPlace { person: Handle, text: String },
    Parents { person: Handle, text: String },
}

impl Question {
    fn key(&self) -> String {
        match self {
            Question::Child { fam, .. } => format!("child:{fam}"),
            Question::MarriageDate { fam, .. } => format!("mdate:{fam}"),
            Question::MarriagePlace { fam, .. } => format!("mplace:{fam}"),
            Question::BirthDate { person, .. } => crate::tf!("bdate:{}", person),
            Question::BirthPlace { person, .. } => crate::tf!("bplace:{}", person),
            Question::Parents { person, .. } => crate::tf!("parents:{}", person),
        }
    }
    fn text(&self) -> &str {
        match self {
            Question::Child { text, .. }
            | Question::MarriageDate { text, .. }
            | Question::MarriagePlace { text, .. }
            | Question::BirthDate { text, .. }
            | Question::BirthPlace { text, .. }
            | Question::Parents { text, .. } => text,
        }
    }
    fn icon(&self) -> &'static str {
        match self {
            Question::Child { .. } => ic::BABY,
            Question::MarriageDate { .. } | Question::MarriagePlace { .. } => ic::HEART,
            Question::BirthDate { .. } | Question::BirthPlace { .. } => ic::STAR,
            Question::Parents { .. } => ic::USERS,
        }
    }
}

fn birth_suffix(db: &Database, h: &Handle) -> String {
    db.people.get(h).and_then(|p| db.birth(p)).filter(|e| !e.date.is_empty()).map(|e| format!(" ({})", e.date.edit_text())).unwrap_or_default()
}

/// Overview tile.
fn tile(ui: &mut Ui, size: f32, icon: &str, title: &str, sub: &str, color: Color32) -> egui::Response {
    let big = size > 120.0;
    let h = if big { size * 1.08 } else { size };
    let (r, resp) = ui.allocate_exact_size(vec2(size, h), Sense::click());
    let p = ui.painter();
    let lift = if resp.hovered() { 2.0 } else { 0.0 };
    let rr = r.translate(vec2(0.0, -lift));
    p.rect_filled(rr.translate(vec2(0.0, 3.0)), CornerRadius::same(16), Color32::from_black_alpha(10));
    p.rect(rr, CornerRadius::same(16), Color32::WHITE, Stroke::new(1.0, Color32::from_black_alpha(10)), egui::StrokeKind::Inside);
    p.text(pos2(rr.center().x, rr.min.y + size * 0.38), Align2::CENTER_CENTER, icon, regular(size * if big { 0.40 } else { 0.36 }), color);
    let ty = rr.max.y - if big { 46.0 } else { 34.0 };
    let g = p.layout(title.to_string(), regular(if big { 14.0 } else { 11.0 }), color, size - 14.0);
    let gx = rr.center().x - g.size().x / 2.0;
    let gh = g.size().y;
    p.galley(pos2(gx, ty), g, color);
    if !sub.is_empty() {
        p.text(pos2(rr.center().x, ty + gh + 6.0), Align2::CENTER_CENTER, sub, regular(if big { 11.5 } else { 10.0 }), widgets::lighten(color, 0.35));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn civil_today() -> (i32, u8, u8) {
    let days = now_ts().div_euclid(86400) + 719468;
    let era = days.div_euclid(146097);
    let doe = days - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
    let y = (yoe + era * 400) as i32 + if m <= 2 { 1 } else { 0 };
    (y, m, d)
}

impl KintreeApp {
    pub fn view_count(&self, v: View) -> String {
        let n = |k: usize, many: &'static str| format!("{k} {}", tr(many));
        match v {
            View::Persons | View::PersonList => n(self.db.people.len(), "Personen"),
            View::Families => n(self.db.families.len(), "Familien"),
            View::Events | View::EventList => n(self.db.events.len(), "Ereignisse"),
            View::Places | View::PlaceList => n(self.db.places.len(), "Orte"),
            View::Sources | View::SourceList => n(self.db.sources.len(), "Quellen"),
            View::Citations => n(self.db.citations.len(), "Zitate"),
            View::Repositories => n(self.db.repositories.len(), "Archive"),
            View::Media | View::Gallery => n(self.db.media.len(), "Medien"),
            View::Notes => n(self.db.notes.len(), "Notizen"),
            View::Tags | View::TagList => n(self.db.tags.len(), "Markierungen"),
            View::Todos | View::TodoList => n(self.db.notes.values().filter(|x| x.ntype == crate::ui::more_features::TODO_TYPE).count(), "Aufgaben"),
            _ => String::new(),
        }
    }

    pub fn view_home(&mut self, ui: &mut Ui) {
        let mode = self.mode;
        let color = mode.color();
        let rect = ui.max_rect();
        let top = widgets::lighten(color, 0.93);
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(rect.left_top(), Color32::WHITE);
        mesh.colored_vertex(rect.right_top(), Color32::WHITE);
        mesh.colored_vertex(rect.right_bottom(), top);
        mesh.colored_vertex(rect.left_bottom(), top);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(egui::Shape::mesh(mesh));
        let views: Vec<View> = mode.views().iter().cloned().filter(|v| *v != View::Home).collect();
        let compact = self.compact;
        let mut clicked = None;
        let mut intro = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(if compact { 10.0 } else { 26.0 });
                ui.label(RichText::new(tr(mode.label())).font(semibold(if compact { 40.0 } else { 64.0 })).color(color));
                ui.add_space(if compact { 10.0 } else { 26.0 });
            });
            let w = ui.available_width();
            let gap = 14.0;
            let big_n = views.len().min(5);
            let big = if compact { ((w - 30.0 - gap) / 2.0).min(150.0) } else { (((w - 40.0) - gap * (big_n as f32 - 1.0)) / big_n.max(1) as f32).clamp(110.0, 150.0) };
            let small = if compact { ((w - 30.0 - 2.0 * gap) / 3.0).min(108.0) } else { (big * 0.72).max(96.0) };
            let mut rows: Vec<(bool, Vec<View>)> = vec![];
            let per_big = (((w - 20.0) + gap) / (big + gap)).floor().max(1.0) as usize;
            for c in views[..big_n].chunks(per_big) {
                rows.push((true, c.to_vec()));
            }
            let per_small = ((((w - 20.0) + gap) / (small + gap)).floor().max(1.0) as usize).min(7);
            for c in views[big_n..].chunks(per_small) {
                rows.push((false, c.to_vec()));
            }
            for (is_big, row) in rows {
                let sz = if is_big { big } else { small };
                let total = row.len() as f32 * sz + (row.len() as f32 - 1.0) * gap;
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                    ui.spacing_mut().item_spacing.x = gap;
                    for v in &row {
                        if tile(ui, sz, v.icon(), tr(v.title()), &self.view_count(*v), color).clicked() {
                            clicked = Some(*v);
                        }
                    }
                });
                ui.add_space(gap);
            }
            if mode == Mode::Edit {
                ui.vertical_centered(|ui| {
                    if ui.link(format!("{} {}", ic::COMPASS, tr("Einführung anzeigen"))).clicked() {
                        intro = true;
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - 190.0) / 2.0).max(0.0));
                    widgets::language_switch(ui);
                });
            }
        });
        if intro {
            self.start_onboarding();
        }
        if let Some(v) = clicked {
            self.go(v);
        }
    }

    pub fn relatives_tab(&mut self, ui: &mut Ui) {
        let Some(h) = self.selected_person().or(self.focus.clone()) else { return };
        let (f, m) = self.db.parents(&h);
        let kids = self.db.children(&h);
        let grandkids: Vec<Handle> = kids.iter().flat_map(|k| self.db.children(k)).collect();
        let gp: Vec<Handle> = [f.clone(), m.clone()]
            .into_iter()
            .flatten()
            .flat_map(|x| {
                let (a, b) = self.db.parents(&x);
                [a, b].into_iter().flatten().collect::<Vec<_>>()
            })
            .collect();
        let groups: Vec<(&'static str, Vec<Handle>)> = vec![
            ("Fokussierte Person", vec![h.clone()]),
            ("Eltern", [f, m].into_iter().flatten().collect()),
            ("Partner", self.db.partnerships(&h).into_iter().filter_map(|x| x.1).collect()),
            ("Brüder & Schwestern", self.db.siblings(&h)),
            ("Kinder", kids),
            ("Enkel", grandkids),
            ("Großeltern", gp),
        ];
        let mut target: Option<(Handle, bool)> = None;
        let sel = self.selected_person();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (title, list) in groups {
                if list.is_empty() {
                    continue;
                }
                ui.add_space(4.0);
                ui.label(RichText::new(tr(title)).font(semibold(12.0)).color(ACCENT));
                for (i, x) in list.iter().enumerate() {
                    let Some(p) = self.db.people.get(x) else { continue };
                    let r = widgets::list_row(ui, sel.as_ref() == Some(x) && title != "Fokussierte Person", i % 2 == 1, Some((widgets::gender_icon(p.gender), gender_color(p.gender))), &p.name.full(), &self.db.lifespan(p), "");
                    if r.double_clicked() {
                        target = Some((x.clone(), true));
                    } else if r.clicked() {
                        target = Some((x.clone(), false));
                    }
                }
            }
        });
        if let Some((x, focus)) = target {
            if focus {
                self.focus_person(&x);
            } else {
                self.select_person(&x);
            }
        }
    }

    fn questions(&self) -> Vec<Question> {
        let db = &self.db;
        let mut q = vec![];
        for f in db.families.values() {
            let (Some(a), Some(b)) = (&f.father, &f.mother) else { continue };
            let an = format!("{}{}", db.name_of(a), birth_suffix(db, a));
            let bn = format!("{}{}", db.name_of(b), birth_suffix(db, b));
            if f.children.is_empty() {
                q.push(Question::Child { fam: f.handle.clone(), text: tf!("Hat oder hatte {} und {} ein Kind?", an, bn) });
            }
            match db.family_event(f, "Marriage") {
                None => {
                    if f.rel_type == "Married" {
                        q.push(Question::MarriageDate { fam: f.handle.clone(), text: tf!("Wann heirateten {} und {}?", an, bn) });
                    }
                }
                Some(e) => {
                    if e.date.is_empty() {
                        q.push(Question::MarriageDate { fam: f.handle.clone(), text: tf!("Wann heirateten {} und {}?", an, bn) });
                    }
                    if e.place.is_none() {
                        q.push(Question::MarriagePlace { fam: f.handle.clone(), text: tf!("An welchem Ort heirateten {} und {}?", an, bn) });
                    }
                }
            }
        }
        for p in db.people_sorted() {
            let name = p.name.full();
            match db.person_event(p, "Birth") {
                None => q.push(Question::BirthDate { person: p.handle.clone(), text: tf!("Wann wurde {} geboren?", name) }),
                Some(e) => {
                    if e.date.is_empty() {
                        q.push(Question::BirthDate { person: p.handle.clone(), text: tf!("Wann wurde {} geboren?", name) });
                    }
                    if e.place.is_none() {
                        q.push(Question::BirthPlace { person: p.handle.clone(), text: tf!("Wo wurde {} geboren?", name) });
                    }
                }
            }
            if p.child_of.is_empty() {
                q.push(Question::Parents { person: p.handle.clone(), text: tf!("Wer sind die Eltern von {}?", name) });
            }
        }
        q.retain(|x| !self.assistant.skipped.contains(&x.key()));
        q
    }

    pub fn view_assistant(&mut self, ui: &mut Ui) {
        let qs = self.questions();
        let cur = self.assistant.current.clone().and_then(|k| qs.iter().find(|q| q.key() == k).cloned()).or_else(|| qs.first().cloned());
        widgets::view_title(ui, tr("Rechercheassistent"), &tf!("{} offene Fragen zu fehlenden Angaben", qs.len()));
        let Some(q) = cur else {
            ui.label(RichText::new(format!("{} {}", ic::CHECK_CIRCLE, tr("Keine offenen Fragen – sehr gut!"))).color(GREEN).size(15.0));
            return;
        };
        if self.assistant.current.as_deref() != Some(q.key().as_str()) {
            self.assistant.current = Some(q.key());
            self.assistant.a.clear();
            self.assistant.b.clear();
            self.assistant.gender = 0;
            match &q {
                Question::Child { fam, .. } => {
                    self.assistant.b = self.db.families.get(fam).and_then(|f| f.father.clone()).and_then(|x| self.db.people.get(&x)).map(|p| p.name.surname()).unwrap_or_default();
                }
                Question::Parents { person, .. } => {
                    self.assistant.b = self.db.people.get(person).map(|p| p.name.surname()).unwrap_or_default();
                }
                _ => {}
            }
        }
        let mut answer: Option<bool> = None;
        panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(q.icon()).size(22.0).color(ACCENT));
                ui.label(RichText::new(q.text()).font(semibold(17.0)));
            });
            ui.add_space(6.0);
            let w = ui.available_width().min(520.0);
            let st = &mut self.assistant;
            match &q {
                Question::Child { .. } => {
                    widgets::text_field(ui, tr("Vorname"), &mut st.a, w);
                    widgets::text_field(ui, tr("Nachname bei Geburt"), &mut st.b, w);
                    widgets::field_label(ui, tr("Geschlecht"));
                    widgets::segmented(ui, &mut st.gender, &[tr("Unbekannt"), tr("Männlich"), tr("Weiblich")]);
                }
                Question::MarriageDate { .. } | Question::BirthDate { .. } => {
                    widgets::text_field(ui, tr("Datum (z. B. 12.03.1950, um 1850)"), &mut st.a, w);
                }
                Question::MarriagePlace { .. } | Question::BirthPlace { .. } => {
                    widgets::text_field(ui, tr("Ort, Region, Land"), &mut st.a, w);
                }
                Question::Parents { .. } => {
                    widgets::text_field(ui, tr("Vorname des Vaters"), &mut st.a, w);
                    widgets::text_field(ui, tr("Nachname"), &mut st.b, w);
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if widgets::pill(ui, "OK", true).clicked() {
                    answer = Some(true);
                }
                if ui.button(tr("Später")).clicked() || ui.button(tr("Nein")).clicked() || ui.button(tr("Nicht bekannt")).clicked() {
                    answer = Some(false);
                }
            });
        });
        match answer {
            Some(true) => {
                let (a, b, g) = (self.assistant.a.trim().to_string(), self.assistant.b.trim().to_string(), self.assistant.gender);
                if !a.is_empty() {
                    self.snapshot();
                    match &q {
                        Question::Child { fam, .. } => {
                            let gender = [Gender::Unknown, Gender::Male, Gender::Female][g.min(2)];
                            let c = self.db.add_person(&a, &b, gender);
                            self.db.add_child(fam, &c);
                        }
                        Question::MarriageDate { fam, .. } => {
                            let f = self.db.families[fam].clone();
                            match self.db.family_event(&f, "Marriage").map(|e| e.handle.clone()) {
                                Some(e) => self.db.events.get_mut(&e).unwrap().date = Date::parse(&a),
                                None => {
                                    self.db.add_family_event(fam, "Marriage", Date::parse(&a), None);
                                }
                            }
                        }
                        Question::MarriagePlace { fam, .. } => {
                            let f = self.db.families[fam].clone();
                            let pl = self.db.place_by_title_or_new(&a);
                            if let Some(e) = self.db.family_event(&f, "Marriage").map(|e| e.handle.clone()) {
                                self.db.events.get_mut(&e).unwrap().place = pl;
                            }
                        }
                        Question::BirthDate { person, .. } => {
                            let p = self.db.people[person].clone();
                            match self.db.person_event(&p, "Birth").map(|e| e.handle.clone()) {
                                Some(e) => self.db.events.get_mut(&e).unwrap().date = Date::parse(&a),
                                None => {
                                    self.db.add_person_event(person, "Birth", Date::parse(&a), None);
                                }
                            }
                        }
                        Question::BirthPlace { person, .. } => {
                            let p = self.db.people[person].clone();
                            let pl = self.db.place_by_title_or_new(&a);
                            if let Some(e) = self.db.person_event(&p, "Birth").map(|e| e.handle.clone()) {
                                self.db.events.get_mut(&e).unwrap().place = pl;
                            }
                        }
                        Question::Parents { person, .. } => {
                            let fa = self.db.add_person(&a, &b, Gender::Male);
                            let fam = self.db.add_family(Some(fa), None);
                            self.db.add_child(&fam, person);
                        }
                    }
                    self.notify(tr("Gespeichert"), true);
                }
                self.assistant.skipped.insert(q.key());
                self.assistant.current = None;
            }
            Some(false) => {
                self.assistant.skipped.insert(q.key());
                self.assistant.current = None;
            }
            None => {}
        }
        ui.add_space(10.0);
        ui.label(RichText::new(tr("Frageliste")).font(semibold(13.0)));
        let qs = self.questions();
        let mut pick = None;
        let cur_key = self.assistant.current.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 26.0, qs.len(), |ui, range| {
            for i in range {
                let x = &qs[i];
                let sel = cur_key.as_deref() == Some(x.key().as_str());
                if widgets::list_row(ui, sel, i % 2 == 1, Some((x.icon(), ACCENT)), x.text(), "", "").clicked() {
                    pick = Some(x.key());
                }
            }
        });
        if pick.is_some() {
            self.assistant.current = pick;
        }
    }

    pub fn view_search(&mut self, ui: &mut Ui) {
        widgets::view_title(ui, tr("Datenbanksuche"), tr("Personen nach mehreren Merkmalen suchen"));
        let fw = ((ui.available_width() - 30.0) / 4.0).clamp(110.0, 200.0);
        panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let s = &mut self.search_state;
            ui.horizontal_wrapped(|ui| {
                widgets::text_field(ui, tr("Vorname enthält"), &mut s.first, fw);
                widgets::text_field(ui, tr("Nachname enthält"), &mut s.last, fw);
                widgets::text_field(ui, tr("Geboren ab Jahr"), &mut s.year_from, fw * 0.6);
                widgets::text_field(ui, tr("bis Jahr"), &mut s.year_to, fw * 0.6);
                widgets::text_field(ui, tr("Ort enthält"), &mut s.place, fw);
                widgets::text_field(ui, tr("Beruf enthält"), &mut s.occupation, fw);
            });
            ui.horizontal(|ui| {
                widgets::field_label(ui, tr("Geschlecht"));
                widgets::segmented(ui, &mut s.gender, &[tr("Alle"), tr("Männlich"), tr("Weiblich")]);
                ui.add_space(12.0);
                widgets::segmented(ui, &mut s.living, &[tr("Alle"), tr("Lebend"), tr("Verstorben")]);
            });
        });
        ui.add_space(8.0);
        let s = &self.search_state;
        let (yf, yt) = (s.year_from.trim().parse::<i32>().ok(), s.year_to.trim().parse::<i32>().ok());
        let (fq, lq, pq, oq) = (s.first.to_lowercase(), s.last.to_lowercase(), s.place.to_lowercase(), s.occupation.to_lowercase());
        let (sg, sl) = (s.gender, s.living);
        let rows: Vec<crate::ui::lists::Row> = self
            .db
            .people_sorted()
            .into_iter()
            .filter(|p| {
                let by = self.db.birth_year(p);
                let places: Vec<String> = p.event_refs.iter().filter_map(|r| self.db.events.get(&r.hlink)).filter_map(|e| e.place.as_ref()).map(|pl| self.db.place_title(pl).to_lowercase()).collect();
                (fq.is_empty() || p.name.first.to_lowercase().contains(&fq))
                    && (lq.is_empty() || p.name.surname().to_lowercase().contains(&lq))
                    && yf.map(|y| by.map(|b| b >= y).unwrap_or(false)).unwrap_or(true)
                    && yt.map(|y| by.map(|b| b <= y).unwrap_or(false)).unwrap_or(true)
                    && (pq.is_empty() || places.iter().any(|x| x.contains(&pq)))
                    && (oq.is_empty() || self.db.person_event(p, "Occupation").map(|e| e.description.to_lowercase().contains(&oq)).unwrap_or(false))
                    && match sg {
                        1 => p.gender == Gender::Male,
                        2 => p.gender == Gender::Female,
                        _ => true,
                    }
                    && match sl {
                        1 => crate::tools::is_living(&self.db, p),
                        2 => !crate::tools::is_living(&self.db, p),
                        _ => true,
                    }
            })
            .map(|p| {
                let b = self.db.birth(p);
                crate::ui::lists::Row {
                    handle: p.handle.clone(),
                    icon: (widgets::gender_icon(p.gender), gender_color(p.gender)),
                    cells: vec![
                        p.name.first.clone(),
                        p.name.surname(),
                        b.map(|e| e.date.display()).unwrap_or_default(),
                        b.and_then(|e| e.place.as_ref()).map(|x| self.db.place_title(x)).unwrap_or_default(),
                    ],
                }
            })
            .collect();
        ui.label(RichText::new(tf!("Ergebnisse ({})", rows.len())).font(semibold(13.0)));
        let sel = self.selected_person();
        match crate::ui::lists::table(ui, &[(tr("Vorname"), 2.0), (tr("Nachname"), 2.0), (tr("Geburt"), 1.6), (tr("Geburtsort"), 2.6)], &rows, sel.as_ref(), self.compact) {
            crate::ui::lists::TableEvent::Click(h) => self.select_person(&h),
            crate::ui::lists::TableEvent::Double(h) => self.focus_person(&h),
            _ => {}
        }
    }

    pub fn view_author(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(ic::PEN_NIB).size(40.0).color(ACCENT));
                ui.label(RichText::new(tr("Über den Autor dieses Stammbaumes")).font(semibold(26.0)));
            });
            ui.add_space(10.0);
            let mut changed = false;
            let w = ui.available_width().min(620.0);
            let hw = ((w - 32.0) / 2.0).floor();
            let h = &mut self.db.header;
            card(ui, ic::USER, GREEN, tr("Autorenname & Adresse"), None, |ui| {
                ui.set_max_width(w);
                changed |= widgets::text_field(ui, tr("Name"), &mut h.researcher, w - 20.0);
                changed |= widgets::text_field(ui, tr("Straße"), &mut h.address, w - 20.0);
                ui.horizontal(|ui| {
                    changed |= widgets::text_field(ui, tr("PLZ"), &mut h.postal, 80.0);
                    changed |= widgets::text_field(ui, tr("Ort"), &mut h.city, hw * 2.0 - 96.0);
                });
                ui.horizontal(|ui| {
                    changed |= widgets::text_field(ui, tr("Land"), &mut h.country, hw);
                    changed |= widgets::text_field(ui, tr("Telefon"), &mut h.phone, hw);
                });
                changed |= widgets::text_field(ui, tr("E-Mail"), &mut h.email, w - 20.0);
            });
            ui.label(RichText::new(tr("Diese Angaben werden als „Researcher“ in Gramps-XML und als Einsender (SUBM) in GEDCOM gespeichert.")).size(11.5).color(TEXT_2));
            if changed {
                self.dirty = true;
            }
        });
    }

    fn rnd(&mut self) -> usize {
        self.quiz.seed = self.quiz.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407 ^ (now_ts() as u64));
        (self.quiz.seed >> 33) as usize
    }

    fn next_question(&mut self) {
        let handles: Vec<Handle> = self.db.people.keys().cloned().collect();
        if handles.len() < 4 {
            self.quiz.question = None;
            return;
        }
        for _ in 0..80 {
            let i = self.rnd() % handles.len();
            let kind = self.rnd() % 3;
            let p = self.db.people[&handles[i]].clone();
            let (q, right, pool): (String, Option<String>, Vec<String>) = match kind {
                0 => {
                    let r = self.db.person_event(&p, "Death").and_then(|e| e.place.clone()).map(|h| self.db.place_title(&h));
                    (tf!("Wo starb {}?", p.name.full()), r, self.db.places.keys().map(|h| self.db.place_title(h)).collect())
                }
                1 => {
                    let r = self.db.birth_year(&p).map(|y| y.to_string());
                    let ys: Vec<String> = r
                        .as_ref()
                        .map(|y| {
                            let y: i32 = y.parse().unwrap_or(1900);
                            vec![(y - 7).to_string(), (y + 5).to_string(), (y + 13).to_string(), (y - 2).to_string()]
                        })
                        .unwrap_or_default();
                    (tf!("In welchem Jahr wurde {} geboren?", p.name.full()), r, ys)
                }
                _ => {
                    let r = self.db.parents(&p.handle).0.map(|h| self.db.name_of(&h));
                    (tf!("Wer ist der Vater von {}?", p.name.full()), r, self.db.people.values().filter(|x| x.gender == Gender::Male).map(|x| x.name.full()).collect())
                }
            };
            let Some(right) = right else { continue };
            let mut opts = vec![right.clone()];
            let mut guard = 0;
            while opts.len() < 3 && guard < 50 && !pool.is_empty() {
                let k = self.rnd() % pool.len();
                let c = pool[k].clone();
                if !opts.contains(&c) {
                    opts.push(c);
                }
                guard += 1;
            }
            if opts.len() < 3 {
                continue;
            }
            let shift = self.rnd() % 3;
            opts.rotate_left(shift);
            let idx = opts.iter().position(|o| o == &right).unwrap();
            self.quiz.question = Some((q, opts, idx, Some(p.handle.clone())));
            self.quiz.answered = None;
            return;
        }
        self.quiz.question = None;
    }

    pub fn view_quiz(&mut self, ui: &mut Ui) {
        if self.quiz.question.is_none() {
            self.next_question();
        }
        let Some((q, opts, right, who)) = self.quiz.question.clone() else {
            ui.label(RichText::new(tr("Für ein Quiz werden mehr Personen mit Daten benötigt.")).color(TEXT_2));
            return;
        };
        let mut next = false;
        let mut goto = None;
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            ui.label(RichText::new(tr("Familienquiz")).font(semibold(15.0)).color(GREEN));
            ui.add_space(10.0);
            panel_frame().show(ui, |ui| {
                ui.set_width(ui.available_width().min(560.0));
                ui.vertical_centered(|ui| {
                    ui.add_space(16.0);
                    ui.label(RichText::new(&q).font(semibold(22.0)));
                    ui.add_space(16.0);
                });
                for (i, o) in opts.iter().enumerate() {
                    let state = self.quiz.answered;
                    let (mark, col) = match state {
                        Some(_) if i == right => (ic::CHECK_CIRCLE, GREEN),
                        Some(a) if a == i => (ic::X_CIRCLE, RED),
                        _ => (ic::SQUARE, TEXT),
                    };
                    let r = ui.add(egui::Button::new(RichText::new(format!("{mark}  {o}")).size(15.0).color(col)).frame(false));
                    if r.clicked() && state.is_none() {
                        self.quiz.answered = Some(i);
                        self.quiz.total += 1;
                        if i == right {
                            self.quiz.right += 1;
                        }
                    }
                    ui.add_space(6.0);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if self.quiz.answered.is_some() && widgets::pill(ui, tr("Nächste Frage"), true).clicked() {
                        next = true;
                    }
                    if let Some(h) = &who {
                        if self.quiz.answered.is_some() && ui.link(tr("Person ansehen")).clicked() {
                            goto = Some(h.clone());
                        }
                    }
                });
            });
            ui.add_space(10.0);
            ui.label(RichText::new(tf!("Sie haben {} von {} Fragen korrekt beantwortet", self.quiz.right, self.quiz.total)).color(TEXT_2));
        });
        if next {
            self.next_question();
        }
        if let Some(h) = goto {
            self.select_person(&h);
        }
    }

    pub fn view_gallery(&mut self, ui: &mut Ui) {
        widgets::view_title(ui, tr("Mediengalerie"), &self.view_count(View::Media));
        let media: Vec<Media> = self.db.media.values().cloned().collect();
        if media.is_empty() {
            ui.label(RichText::new(tr("Noch keine Medien. Medien werden als Verweis auf Bild- oder Dokumentdateien gespeichert.")).color(TEXT_2));
            return;
        }
        let w = ui.available_width();
        let tw = 150.0;
        let per = ((w + 12.0) / (tw + 12.0)).floor().max(1.0) as usize;
        let mut pick = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for row in media.chunks(per) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for m in row {
                        let (r, resp) = ui.allocate_exact_size(vec2(tw, 150.0), Sense::click());
                        let p = ui.painter();
                        let img = Rect::from_min_size(r.min, vec2(tw, 110.0));
                        p.rect_filled(img, CornerRadius::same(8), widgets::lighten(TEAL, if resp.hovered() { 0.7 } else { 0.82 }));
                        let icon = if m.mime.starts_with("image") { ic::IMAGE } else { ic::FILE_TEXT };
                        p.text(img.center(), Align2::CENTER_CENTER, icon, regular(38.0), TEAL);
                        let users: Vec<String> = self.db.people.values().filter(|x| x.media.contains(&m.handle)).map(|x| x.name.full()).collect();
                        let title = if m.desc.is_empty() { m.path.rsplit('/').next().unwrap_or("").to_string() } else { m.desc.clone() };
                        p.text(pos2(r.center().x, r.min.y + 122.0), Align2::CENTER_CENTER, widgets::ellipsize(&title, tw, 6.3), semibold(11.0), TEXT);
                        p.text(pos2(r.center().x, r.min.y + 138.0), Align2::CENTER_CENTER, widgets::ellipsize(&users.join(", "), tw, 5.8), regular(10.0), TEXT_2);
                        if resp.on_hover_text(&m.path).clicked() {
                            pick = Some(m.handle.clone());
                        }
                    }
                });
                ui.add_space(10.0);
            }
        });
        if let Some(h) = pick {
            self.sel = Sel::Media(h);
        }
    }

    fn stats_data(&self) -> Vec<(String, f32)> {
        let db = &self.db;
        let hist = |vals: Vec<i32>, step: i32, max: i32| -> Vec<(String, f32)> {
            let mut out = vec![];
            let mut b = 0;
            while b < max {
                let n = vals.iter().filter(|v| **v >= b && **v < b + step).count();
                out.push((format!("{}–{}", b, b + step - 1), n as f32));
                b += step;
            }
            out
        };
        match self.stats_kind {
            0 => hist(db.people.values().filter_map(|p| Some(db.death_year(p)? - db.birth_year(p)?)).filter(|a| *a >= 0).collect(), 5, 105),
            1 => {
                let mut v = vec![];
                for f in db.families.values() {
                    if let Some(my) = db.family_event(f, "Marriage").and_then(|e| e.date.year()) {
                        for x in [&f.father, &f.mother].into_iter().flatten() {
                            if let Some(by) = db.people.get(x).and_then(|p| db.birth_year(p)) {
                                v.push(my - by);
                            }
                        }
                    }
                }
                hist(v.into_iter().filter(|a| *a > 0).collect(), 5, 70)
            }
            2 => {
                let mut v = vec![];
                for f in db.families.values() {
                    for c in &f.children {
                        let Some(cy) = db.people.get(&c.hlink).and_then(|p| db.birth_year(p)) else { continue };
                        for x in [&f.father, &f.mother].into_iter().flatten() {
                            if let Some(by) = db.people.get(x).and_then(|p| db.birth_year(p)) {
                                v.push(cy - by);
                            }
                        }
                    }
                }
                hist(v.into_iter().filter(|a| *a > 0).collect(), 5, 70)
            }
            3 => {
                let mut m: BTreeMap<usize, usize> = BTreeMap::new();
                for f in db.families.values() {
                    *m.entry(f.children.len()).or_default() += 1;
                }
                m.into_iter().map(|(k, v)| (k.to_string(), v as f32)).collect()
            }
            4 => {
                let mut m = [0usize; 12];
                for p in db.people.values() {
                    if let Some(e) = db.person_event(p, "Birth") {
                        if e.date.modifier != DateMod::Text && e.date.start.m > 0 {
                            m[(e.date.start.m - 1) as usize] += 1;
                        }
                    }
                }
                m.iter().enumerate().map(|(i, n)| (crate::date::month_name(i as u8 + 1).chars().take(3).collect(), *n as f32)).collect()
            }
            5 => {
                let mut m: BTreeMap<String, usize> = BTreeMap::new();
                for p in db.people.values() {
                    if let Some(f) = p.name.first.split_whitespace().next() {
                        *m.entry(f.to_string()).or_default() += 1;
                    }
                }
                let mut v: Vec<(String, usize)> = m.into_iter().collect();
                v.sort_by(|a, b| b.1.cmp(&a.1));
                v.into_iter().take(15).map(|(k, n)| (k, n as f32)).collect()
            }
            _ => {
                let mut m: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
                for p in db.people.values() {
                    if let (Some(b), Some(d)) = (db.birth_year(p), db.death_year(p)) {
                        if d >= b {
                            m.entry(b.div_euclid(100) * 100).or_default().push(d - b);
                        }
                    }
                }
                m.into_iter().map(|(c, v)| (format!("{c}"), v.iter().sum::<i32>() as f32 / v.len() as f32)).collect()
            }
        }
    }

    pub fn view_stats_chart(&mut self, ui: &mut Ui) {
        const KINDS: [&str; 7] = ["Alter bei Tod", "Alter bei Hochzeit", "Alter der Eltern bei Geburt", "Kinder pro Familie", "Geburten pro Monat", "Häufigste Vornamen", "Lebenserwartung pro Jahrhundert"];
        let data = self.stats_data();
        let w = ui.available_width();
        let side = if self.compact { 0.0 } else { 230.0 };
        let mut pick = None;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(w - side - 10.0);
                ui.vertical_centered(|ui| {
                    ui.add_space(10.0);
                    ui.label(RichText::new(tr(KINDS[self.stats_kind])).font(semibold(24.0)));
                });
                let (r, _) = ui.allocate_exact_size(vec2(w - side - 20.0, 360.0), Sense::hover());
                let p = ui.painter();
                let maxv = data.iter().map(|d| d.1).fold(1.0f32, f32::max);
                let n = data.len().max(1);
                let chart = Rect::from_min_max(r.min + vec2(36.0, 10.0), r.max - vec2(10.0, 40.0));
                for k in 0..=4 {
                    let y = chart.max.y - chart.height() * k as f32 / 4.0;
                    p.line_segment([pos2(chart.min.x, y), pos2(chart.max.x, y)], Stroke::new(1.0, Color32::from_black_alpha(18)));
                    p.text(pos2(chart.min.x - 6.0, y), Align2::RIGHT_CENTER, format!("{:.0}", maxv * k as f32 / 4.0), regular(10.0), TEXT_2);
                }
                let bw = chart.width() / n as f32;
                for (i, (label, v)) in data.iter().enumerate() {
                    let h = chart.height() * v / maxv;
                    let br = Rect::from_min_max(pos2(chart.min.x + i as f32 * bw + bw * 0.15, chart.max.y - h), pos2(chart.min.x + (i as f32 + 0.85) * bw, chart.max.y));
                    let c = if i % 2 == 0 { Color32::from_rgb(0xa9, 0xc4, 0xf5) } else { Color32::from_rgb(0xf5, 0xc4, 0xa9) };
                    p.rect_filled(br, CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, c);
                    if n <= 24 || i % 2 == 0 {
                        p.text(pos2(br.center().x, chart.max.y + 12.0), Align2::CENTER_CENTER, widgets::ellipsize(label, bw.max(30.0), 5.5), regular(9.5), TEXT_2);
                    }
                }
            });
            if side > 0.0 {
                ui.vertical(|ui| {
                    ui.set_width(side);
                    for (i, k) in KINDS.iter().enumerate() {
                        if widgets::list_row(ui, self.stats_kind == i, false, Some((ic::CHART_BAR, TEAL)), tr(k), "", "").clicked() {
                            pick = Some(i);
                        }
                    }
                });
            }
        });
        if self.compact {
            egui::ComboBox::from_id_salt("statkind").selected_text(tr(KINDS[self.stats_kind])).show_ui(ui, |ui| {
                for (i, k) in KINDS.iter().enumerate() {
                    if ui.selectable_label(self.stats_kind == i, tr(k)).clicked() {
                        pick = Some(i);
                    }
                }
            });
        }
        if let Some(i) = pick {
            self.stats_kind = i;
        }
    }

    fn age_at(&self, p: &Person, d: &Date) -> String {
        match (self.db.birth_year(p), d.year()) {
            (Some(b), Some(y)) if y >= b => format!("{}", y - b),
            _ => String::new(),
        }
    }

    pub fn view_person_list(&mut self, ui: &mut Ui) {
        let mut lines = vec![(0u8, tr("Personenliste").to_string())];
        let mut cur = String::from("\u{0}");
        for p in self.db.people_sorted() {
            let s = p.name.surname();
            if s != cur {
                cur = s.clone();
                lines.push((1, if s.is_empty() { tr("Personen ohne Nachnamen").to_string() } else { s }));
                lines.push((5, format!("{}\t{}\t{}\t{}", tr("Name"), tr("Geburtsdatum"), tr("Geburtsort"), tr("Tod"))));
            }
            let b = self.db.birth(p);
            lines.push((4, format!("{}\t{}\t{}\t{}", p.name.full(), b.map(|e| e.date.edit_text()).unwrap_or_default(), b.and_then(|e| e.place.as_ref()).map(|x| self.db.place_title(x)).unwrap_or_default(), self.db.death(p).map(|e| e.date.edit_text()).unwrap_or_default())));
        }
        self.report_frame(ui, tr("Personenliste"), lines);
    }

    pub fn view_event_list(&mut self, ui: &mut Ui) {
        let mut evs: Vec<&Event> = self.db.events.values().filter(|e| e.date.year().is_some()).collect();
        evs.sort_by_key(|e| e.date.sort_key());
        let mut lines = vec![(0u8, tr("Ereignisliste").to_string())];
        let mut dec = i32::MIN;
        for e in evs {
            let y = e.date.year().unwrap_or(0);
            let d = y.div_euclid(10) * 10;
            if d != dec {
                dec = d;
                lines.push((1, format!("{d} – {}", d + 9)));
                lines.push((5, format!("{}\t{}\t{}\t{}", tr("Datum"), tr("Art"), tr("Person"), tr("Ort"))));
            }
            lines.push((4, format!("{}\t{}\t{}\t{}", e.date.edit_text(), types::event_label(&e.etype), self.db.event_participants(&e.handle).join(", "), e.place.as_ref().map(|x| self.db.place_title(x)).unwrap_or_default())));
        }
        self.report_frame(ui, tr("Ereignisliste"), lines);
    }

    pub fn view_fact_list(&mut self, ui: &mut Ui) {
        let mut m: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for p in self.db.people.values() {
            for a in &p.attributes {
                m.entry(a.atype.clone()).or_default().push((a.value.clone(), p.name.full()));
            }
        }
        let mut lines = vec![(0u8, tr("Faktenliste").to_string())];
        if m.is_empty() {
            lines.push((2, tr("Keine Fakten (Merkmale) erfasst.").to_string()));
        }
        for (k, v) in m {
            lines.push((1, crate::i18n::trs(&k)));
            lines.push((5, format!("{}\t{}", tr("Wert"), tr("Person"))));
            for (val, who) in v {
                lines.push((4, format!("{val}\t{who}")));
            }
        }
        self.report_frame(ui, tr("Faktenliste"), lines);
    }

    pub fn view_place_list(&mut self, ui: &mut Ui) {
        let mut by_country: BTreeMap<String, Vec<(i64, String, String, String, String)>> = BTreeMap::new();
        for e in self.db.events.values() {
            let Some(pl) = &e.place else { continue };
            let title = self.db.place_title(pl);
            let country = title.rsplit(',').next().unwrap_or("").trim().to_string();
            by_country.entry(country).or_default().push((e.date.sort_key(), title, e.date.edit_text(), types::event_label(&e.etype), self.db.event_participants(&e.handle).join(", ")));
        }
        let mut lines = vec![(0u8, tr("Orteliste").to_string())];
        for (c, mut v) in by_country {
            v.sort();
            lines.push((1, if c.is_empty() { tr("Ohne Land").to_string() } else { c }));
            lines.push((5, format!("{}\t{}\t{}\t{}", tr("Ort"), tr("Datum"), tr("Art"), tr("Person"))));
            for (_, t, d, a, w) in v {
                lines.push((4, format!("{t}\t{d}\t{a}\t{w}")));
            }
        }
        self.report_frame(ui, tr("Orteliste"), lines);
    }

    pub fn view_source_list(&mut self, ui: &mut Ui) {
        let mut lines = vec![(0u8, tr("Quellenliste").to_string())];
        for s in self.db.sources.values() {
            lines.push((1, s.title.clone()));
            if !s.author.is_empty() {
                lines.push((3, tf!("Autor: {}", s.author)));
            }
            for c in self.db.citations.values().filter(|c| c.source.as_ref() == Some(&s.handle)) {
                let mut users = vec![];
                for p in self.db.people.values().filter(|p| p.citations.contains(&c.handle)) {
                    users.push(p.name.full());
                }
                for e in self.db.events.values().filter(|e| e.citations.contains(&c.handle)) {
                    users.push(format!("{} ({})", types::event_label(&e.etype), self.db.event_participants(&e.handle).join(", ")));
                }
                lines.push((4, format!("{}\t{}", if c.page.is_empty() { "–".into() } else { c.page.clone() }, users.join("; "))));
            }
        }
        self.report_frame(ui, tr("Quellenliste"), lines);
    }

    pub fn view_todo_list(&mut self, ui: &mut Ui) {
        let mut lines = vec![(0u8, tr("Aufgabenliste").to_string())];
        let todos: Vec<&Note> = self.db.notes.values().filter(|n| n.ntype == crate::ui::more_features::TODO_TYPE).collect();
        if todos.is_empty() {
            lines.push((2, tr("Es wurden noch keine Aufgaben in diesem Stammbaum eingetragen.").to_string()));
        } else {
            lines.push((5, format!("{}\t{}", tr("Aufgabe"), tr("Person"))));
        }
        for n in todos {
            let who = self.db.people.values().find(|p| p.notes.contains(&n.handle)).map(|p| p.name.full()).unwrap_or_default();
            lines.push((4, format!("{}\t{who}", n.text.lines().next().unwrap_or(""))));
        }
        self.report_frame(ui, tr("Aufgabenliste"), lines);
    }

    pub fn view_tag_list(&mut self, ui: &mut Ui) {
        let mut lines = vec![(0u8, tr("Etiketten").to_string())];
        for t in self.db.tags.values() {
            lines.push((1, t.name.clone()));
            for p in self.db.people.values().filter(|p| p.tags.contains(&t.handle)) {
                lines.push((4, format!("{}\t{}", p.name.full(), self.db.lifespan(p))));
            }
        }
        if self.db.tags.is_empty() {
            lines.push((2, tr("Keine Markierungen vorhanden.").to_string()));
        }
        self.report_frame(ui, tr("Etiketten"), lines);
    }

    pub fn view_analysis(&mut self, ui: &mut Ui) {
        let mut lines = vec![(0u8, tr("Personenanalyse").to_string())];
        for (etype, title) in [("Occupation", "Berufe"), ("Education", "Ausbildung"), ("Religion", "Religion"), ("Emigration", "Auswanderung"), ("Immigration", "Einwanderung"), ("Military Service", "Militärdienst")] {
            let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for p in self.db.people.values() {
                for r in &p.event_refs {
                    if let Some(e) = self.db.events.get(&r.hlink).filter(|e| e.etype == etype) {
                        let key = if e.description.is_empty() { e.place.as_ref().map(|x| self.db.place_title(x)).unwrap_or_else(|| "–".into()) } else { e.description.clone() };
                        m.entry(key).or_default().push(p.name.full());
                    }
                }
            }
            if m.is_empty() {
                continue;
            }
            lines.push((1, tr(title).to_string()));
            for (k, v) in m {
                lines.push((4, format!("{k}\t{}", v.join(", "))));
            }
        }
        let causes: Vec<(String, String)> = self.db.people.values().filter_map(|p| self.db.person_event(p, "Death").filter(|e| !e.cause.is_empty()).map(|e| (e.cause.clone(), p.name.full()))).collect();
        if !causes.is_empty() {
            lines.push((1, tr("Todesursachen").to_string()));
            for (c, w) in causes {
                lines.push((4, format!("{c}\t{w}")));
            }
        }
        if lines.len() == 1 {
            lines.push((2, tr("Noch keine Berufe, Ausbildungen oder Religionen erfasst.").to_string()));
        }
        self.report_frame(ui, tr("Personenanalyse"), lines);
    }

    pub fn view_event_report(&mut self, ui: &mut Ui) {
        let Some(h) = self.selected_person().or(self.focus.clone()) else { return };
        let p = self.db.people[&h].clone();
        let mut who: Vec<(Handle, String)> = vec![(h.clone(), tr("Person selbst").to_string())];
        let (f, m) = self.db.parents(&h);
        for x in [f, m].into_iter().flatten().chain(self.db.siblings(&h)).chain(self.db.children(&h)) {
            let rel = crate::tools::relationship(&self.db, &x, &h).0;
            who.push((x, rel));
        }
        for (_, sp) in self.db.partnerships(&h) {
            if let Some(sp) = sp {
                who.push((sp, tr("Partner").to_string()));
            }
        }
        let mut rows: Vec<(i64, String)> = vec![];
        for (x, rel) in who {
            let Some(xp) = self.db.people.get(&x) else { continue };
            for r in &xp.event_refs {
                let Some(e) = self.db.events.get(&r.hlink) else { continue };
                if e.date.is_empty() {
                    continue;
                }
                rows.push((e.date.sort_key(), format!("{}\t{}\t{}\t{}\t{rel}", self.age_at(&p, &e.date), e.date.edit_text(), types::event_label(&e.etype), xp.name.full())));
            }
        }
        rows.sort_by_key(|r| r.0);
        let mut lines = vec![(0u8, format!("{} {}", tr("Personenereignis-Bericht"), p.name.full()))];
        lines.push((5, format!("{}\t{}\t{}\t{}\t{}", tr("Alter"), tr("Datum"), tr("Ereignis"), tr("Person"), tr("Beziehung"))));
        lines.extend(rows.into_iter().map(|r| (4u8, r.1)));
        self.report_frame(ui, tr("Personenereignis-Bericht"), lines);
    }

    pub fn view_relatives_report(&mut self, ui: &mut Ui) {
        let Some(h) = self.selected_person().or(self.focus.clone()) else { return };
        let db = &self.db;
        let mut lines = vec![(0u8, format!("{} {}", tr("Verwandtschafts-Bericht"), db.name_of(&h)))];
        let mut seen: HashSet<Handle> = HashSet::new();
        seen.insert(h.clone());
        let (f, m) = db.parents(&h);
        let kids = db.children(&h);
        let aunts: Vec<Handle> = [f.clone(), m.clone()].into_iter().flatten().flat_map(|x| db.siblings(&x)).collect();
        let gp: Vec<Handle> = [f.clone(), m.clone()]
            .into_iter()
            .flatten()
            .flat_map(|x| {
                let (a, b) = db.parents(&x);
                [a, b].into_iter().flatten().collect::<Vec<_>>()
            })
            .collect();
        let sections: Vec<(&'static str, Vec<Handle>)> = vec![
            ("Partner", db.partnerships(&h).into_iter().filter_map(|x| x.1).collect()),
            ("Eltern", [f, m].into_iter().flatten().collect()),
            ("Geschwister", db.siblings(&h)),
            ("Kinder", kids.clone()),
            ("Enkel", kids.iter().flat_map(|k| db.children(k)).collect()),
            ("Großeltern", gp),
            ("Onkel & Tanten", aunts.clone()),
            ("Cousins & Cousinen", aunts.iter().flat_map(|a| db.children(a)).collect()),
            ("Neffen & Nichten", db.siblings(&h).iter().flat_map(|s| db.children(s)).collect()),
        ];
        for (title, list) in sections {
            let list: Vec<Handle> = list.into_iter().filter(|x| seen.insert(x.clone())).collect();
            if list.is_empty() {
                continue;
            }
            lines.push((1, tr(title).to_string()));
            lines.push((5, format!("{}\t{}\t{}\t{}", tr("Person"), tr("Verwandtschaft"), tr("Geburtsdatum"), tr("Geburtsort"))));
            for x in list {
                let Some(p) = db.people.get(&x) else { continue };
                let b = db.birth(p);
                lines.push((4, format!("{}\t{}\t{}\t{}", p.name.full(), crate::tools::relationship(db, &x, &h).0, b.map(|e| e.date.edit_text()).unwrap_or_default(), b.and_then(|e| e.place.as_ref()).map(|pl| db.place_title(pl)).unwrap_or_default())));
            }
        }
        self.report_frame(ui, tr("Verwandtschafts-Bericht"), lines);
    }

    pub fn view_timeline_report(&mut self, ui: &mut Ui) {
        let Some(h) = self.selected_person().or(self.focus.clone()) else { return };
        let p = self.db.people[&h].clone();
        let (from, to) = (self.db.birth_year(&p).unwrap_or(i32::MIN), self.db.death_year(&p).unwrap_or(i32::MAX));
        let mut circle: Vec<Handle> = vec![h.clone()];
        let (f, m) = self.db.parents(&h);
        circle.extend([f, m].into_iter().flatten());
        circle.extend(self.db.siblings(&h));
        circle.extend(self.db.partnerships(&h).into_iter().filter_map(|x| x.1));
        circle.extend(self.db.children(&h));
        let mut rows: Vec<(i64, String)> = vec![];
        for x in &circle {
            let Some(xp) = self.db.people.get(x) else { continue };
            for r in &xp.event_refs {
                let Some(e) = self.db.events.get(&r.hlink) else { continue };
                let Some(y) = e.date.year() else { continue };
                if y < from || y > to {
                    continue;
                }
                let rel = if x == &h { String::new() } else { format!(" ({})", crate::tools::relationship(&self.db, x, &h).0) };
                rows.push((e.date.sort_key(), format!("{y}\t{}\t{}{rel}\t{}\t{}", types::event_label(&e.etype), xp.name.full(), e.date.edit_text(), self.age_at(&p, &e.date))));
            }
        }
        rows.sort_by_key(|r| r.0);
        let mut lines = vec![(0u8, format!("{} {}", tr("Zeitlinien-Bericht"), p.name.full()))];
        lines.push((5, format!("{}\t{}\t{}\t{}\t{}", tr("Jahr"), tr("Ereignis"), tr("Person"), tr("Datum"), tr("Alter"))));
        lines.extend(rows.into_iter().map(|r| (4u8, r.1)));
        self.report_frame(ui, tr("Zeitlinien-Bericht"), lines);
    }

    pub fn view_today_report(&mut self, ui: &mut Ui) {
        let (year, mo, d) = civil_today();
        let mut lines = vec![(0u8, format!("{} {}", tr("Heute-Bericht"), crate::date::Ymd::new(year, mo, d).display_de()))];
        let mut found = vec![];
        for e in self.db.events.values() {
            if e.date.modifier == DateMod::Exact && e.date.start.m == mo && e.date.start.d == d {
                found.push((e.date.start.y, format!("{}\t{}\t{}\t{}", e.date.start.y, types::event_label(&e.etype), self.db.event_participants(&e.handle).join(", "), tf!("vor {} Jahren", year - e.date.start.y))));
            }
        }
        found.sort();
        if found.is_empty() {
            lines.push((2, tr("An diesem Datum gibt es keine Personen- oder Familienereignisse.").to_string()));
        } else {
            lines.push((5, format!("{}\t{}\t{}\t{}", tr("Jahr"), tr("Ereignis"), tr("Person"), tr("Jubiläum"))));
            lines.extend(found.into_iter().map(|f| (4u8, f.1)));
        }
        self.report_frame(ui, tr("Heute-Bericht"), lines);
    }

    pub fn view_status_report(&mut self, ui: &mut Ui) {
        let db = &self.db;
        let mut lines = vec![(0u8, tr("Status-Bericht").to_string())];
        lines.push((1, tr("Überblick").to_string()));
        let males = db.people.values().filter(|p| p.gender == Gender::Male).count();
        let females = db.people.values().filter(|p| p.gender == Gender::Female).count();
        let living = db.people.values().filter(|p| crate::tools::is_living(db, p)).count();
        for (k, v) in [
            (tr("Personen"), db.people.len()),
            (tr("Männer"), males),
            (tr("Frauen"), females),
            (tr("Lebend"), living),
            (tr("Familien"), db.families.len()),
            (tr("Ereignisse"), db.events.len()),
            (tr("Orte"), db.places.len()),
            (tr("Quellen"), db.sources.len()),
            (tr("Zitate"), db.citations.len()),
            (tr("Medien"), db.media.len()),
            (tr("Notizen"), db.notes.len()),
        ] {
            lines.push((4, format!("{k}\t{v}")));
        }
        lines.push((1, tr("Personeninformationen").to_string()));
        if let Some((_, p)) = db.people.values().filter_map(|p| db.birth(p).map(|e| (e.date.sort_key(), p))).filter(|x| x.0 != i64::MAX).min_by_key(|x| x.0) {
            lines.push((4, format!("{}\t{}  {}", tr("Älteste erfasste Person"), p.name.full(), db.lifespan(p))));
        }
        let unrelated = db.people.values().filter(|p| p.child_of.is_empty() && p.parent_in.is_empty()).count();
        lines.push((4, format!("{}\t{unrelated}", tr("Nicht verbundene Personen"))));
        let surnames: HashSet<String> = db.people.values().map(|p| p.name.surname()).collect();
        lines.push((4, format!("{}\t{}", tr("Verschiedene Nachnamen"), surnames.len())));
        lines.push((1, tr("Anzahl von Ereignissen").to_string()));
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for e in db.events.values() {
            *counts.entry(types::event_label(&e.etype)).or_default() += 1;
        }
        let mut c: Vec<(String, usize)> = counts.into_iter().collect();
        c.sort_by(|a, b| b.1.cmp(&a.1));
        lines.push((5, format!("{}\t{}", tr("Ereignis"), tr("Anzahl"))));
        for (k, v) in c {
            lines.push((4, format!("{k}\t{v}")));
        }
        self.report_frame(ui, tr("Status-Bericht"), lines);
    }

    pub fn view_book(&mut self, ui: &mut Ui) {
        widgets::view_title(ui, tr("Familienstammbaum-Buch"), tr("Ein Buch mit Erzählungen zu den Vorfahren als HTML-Datei (zum Drucken oder als PDF sichern)"));
        let styles: [(&'static str, Color32); 5] = [("Schwarz & Weiß", Color32::from_rgb(0x22, 0x22, 0x22)), ("Modern", ACCENT), ("Wald", Color32::from_rgb(0x2e, 0x7d, 0x5b)), ("Magenta", Color32::from_rgb(0xa8, 0x1e, 0x5d)), ("Minimal", Color32::from_rgb(0x8e, 0x8e, 0x93))];
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            for (i, (name, c)) in styles.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(120.0, 172.0), Sense::click());
                let p = ui.painter();
                let sel = self.book_style == i;
                p.rect(Rect::from_min_size(r.min, vec2(120.0, 150.0)), CornerRadius::same(4), Color32::WHITE, Stroke::new(if sel { 3.0 } else { 1.0 }, if sel { ACCENT } else { Color32::from_black_alpha(30) }), egui::StrokeKind::Inside);
                p.rect_filled(Rect::from_min_size(r.min + vec2(10.0, 14.0), vec2(100.0, 6.0)), CornerRadius::ZERO, *c);
                p.text(r.min + vec2(60.0, 50.0), Align2::CENTER_CENTER, widgets::ellipsize(&self.file_name, 100.0, 5.5), semibold(10.0), *c);
                p.text(r.min + vec2(60.0, 66.0), Align2::CENTER_CENTER, tr("Familienchronik"), regular(9.0), TEXT_2);
                p.text(r.center_bottom() - vec2(0.0, 8.0), Align2::CENTER_CENTER, tr(name), regular(11.5), TEXT);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            self.book_style = i;
        }
        ui.add_space(10.0);
        if widgets::pill(ui, &format!("{} {}", ic::BOOK_OPEN, tr("Buch erstellen")), true).clicked() {
            let html = self.book_html(styles[self.book_style].1);
            let base = if self.file_name.trim().is_empty() { crate::i18n::tr("Stammbaum").to_string() } else { self.file_name.replace(['/', '\\', ':'], "_") };
            match crate::platform::save_file(&format!("{base} – {}.html", tr("Familienbuch")), html.into_bytes()) {
                Ok((m, _)) => self.notify(m, true),
                Err(e) if e == "Abgebrochen" => {}
                Err(e) => self.notify(e, false),
            }
        }
        ui.label(RichText::new(tr("Lebende Personen werden im Buch ausgelassen.")).size(11.5).color(TEXT_2));
    }

    fn book_html(&self, color: Color32) -> String {
        let hex = format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b());
        let root = self.focus.clone().or_else(|| self.db.home_or_first());
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let mut body = format!("<section class=\"cover\"><h1>{}</h1><p>{}</p></section>", esc(&self.file_name), esc(tr("Familienchronik")));
        if let Some(root) = root {
            let tafel = crate::ui::charts::ahnentafel(&self.db, &root, 5);
            for (i, h) in tafel.iter().enumerate().skip(1) {
                let Some(h) = h else { continue };
                if self.db.people.get(h).map(|p| crate::tools::is_living(&self.db, p)).unwrap_or(false) {
                    continue;
                }
                body.push_str(&format!("<section><h2>{}. {}</h2>", i, esc(&self.db.name_of(h))));
                for (lvl, t) in self.narrative(h).iter().skip(1) {
                    if *lvl == 1 {
                        body.push_str(&format!("<h3>{}</h3>", esc(t)));
                    } else {
                        body.push_str(&format!("<p>{}</p>", esc(t)));
                    }
                }
                body.push_str("</section>");
            }
        }
        format!(
            "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{t}</title><style>body{{font-family:Georgia,serif;max-width:720px;margin:40px auto;color:#222;line-height:1.55}}.cover{{text-align:center;padding:120px 0;border-top:8px solid {c};page-break-after:always}}.cover h1{{font-size:44px;color:{c}}}h2{{color:{c};border-bottom:2px solid {c};padding-bottom:4px;margin-top:40px}}section{{page-break-inside:avoid}}</style></head><body>{b}<p style=\"text-align:center;color:#888\">Kintree</p></body></html>",
            t = esc(&self.file_name),
            c = hex,
            b = body
        )
    }

    pub fn view_website(&mut self, ui: &mut Ui) {
        widgets::view_title(ui, tr("Webseiten"), tr("Eine Familien-Webseite mit Namensverzeichnis und allen Personen"));
        let mut go = false;
        panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width().min(560.0));
            ui.label(RichText::new(tr("Die Webseite ist eine einzelne HTML-Datei, die du überall hochladen oder verschicken kannst. Lebende Personen werden automatisch geschützt.")).color(TEXT_2));
            ui.add_space(8.0);
            if widgets::pill(ui, &format!("{} {}", ic::GLOBE, tr("Webseite erstellen")), true).clicked() {
                go = true;
            }
        });
        if go {
            self.export_website();
        }
    }
}
