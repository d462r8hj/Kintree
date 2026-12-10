//! Features named in the store description and screenshots of the original
//! (research tasks, change history, web research, narrative / records /
//! marriage reports, family website) – built in Kintree's own way.

use crate::app::{KintreeApp, Sel};
use crate::date::DateMod;
use crate::model::*;
use crate::theme::*;
use crate::types;
use crate::ui::widgets::{self, card, panel_frame};
use egui::{RichText, Ui};
use egui_phosphor::regular as ic;

pub const TODO_TYPE: &str = "To Do";
const DONE_TAG: &str = "Erledigt";

fn ago(ts: i64) -> String {
    let d = (now_ts() - ts).max(0);
    match d {
        0..=59 => "gerade eben".into(),
        60..=3599 => format!("vor {} Min.", d / 60),
        3600..=86_399 => format!("vor {} Std.", d / 3600),
        86_400..=2_591_999 => format!("vor {} Tagen", d / 86_400),
        _ => {
            let days = d / 86_400;
            if days > 365 {
                format!("vor {} Jahren", days / 365)
            } else {
                format!("vor {} Monaten", days / 30)
            }
        }
    }
}

fn cap_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn pronoun(g: Gender) -> (&'static str, &'static str, &'static str) {
    match g {
        Gender::Male => ("Er", "Sohn", "sein"),
        Gender::Female => ("Sie", "Tochter", "ihr"),
        Gender::Unknown => ("Die Person", "Kind", "das"),
    }
}

fn date_phrase(d: &crate::date::Date) -> String {
    if d.is_empty() {
        return String::new();
    }
    match d.modifier {
        DateMod::Exact if d.start.d != 0 => format!(" am {}", d.display()),
        DateMod::Exact => format!(" {}", if d.start.m != 0 { format!("im {}", d.display()) } else { format!("im Jahr {}", d.display()) }),
        DateMod::Text => format!(" ({})", d.display()),
        _ => format!(" {}", d.display()),
    }
}

impl KintreeApp {
    fn done_tag(&mut self) -> Handle {
        if let Some(t) = self.db.tags.values().find(|t| t.name == DONE_TAG) {
            return t.handle.clone();
        }
        self.new_tag(DONE_TAG)
    }

    // ------------------------------------------------------------ to-dos

    pub fn view_todos(&mut self, ui: &mut Ui) {
        let done_tag = self.db.tags.values().find(|t| t.name == DONE_TAG).map(|t| t.handle.clone());
        let mut todos: Vec<Note> = self.db.notes.values().filter(|n| n.ntype == TODO_TYPE).cloned().collect();
        todos.sort_by_key(|n| (done_tag.as_ref().map(|t| n.tags.contains(t)).unwrap_or(false), -n.change));
        let open = todos.iter().filter(|n| !done_tag.as_ref().map(|t| n.tags.contains(t)).unwrap_or(false)).count();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(crate::i18n::tr("Aufgaben")).font(semibold(22.0)));
                ui.label(RichText::new(crate::tf!("{} offen · {} erledigt – gespeichert als Gramps-Notizen vom Typ „To Do“", open, todos.len() - open)).color(TEXT_2));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let target = self.selected_person();
                let label = match &target {
                    Some(h) => crate::tf!("+ Aufgabe zu {}", self.db.people.get(h).map(|p| p.name.first.clone()).unwrap_or_default()),
                    None => "+ Aufgabe".into(),
                };
                if widgets::pill(ui, &label, true).clicked() {
                    self.snapshot();
                    let n = self.db.add_note("Neue Aufgabe");
                    self.db.notes.get_mut(&n).unwrap().ntype = TODO_TYPE.into();
                    if let Some(h) = target {
                        self.db.people.get_mut(&h).unwrap().notes.push(n);
                    }
                }
            });
        });
        ui.add_space(8.0);
        let mut toggle: Option<(Handle, bool)> = None;
        let mut delete: Option<Handle> = None;
        let mut goto: Option<Handle> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for n in &todos {
                let done = done_tag.as_ref().map(|t| n.tags.contains(t)).unwrap_or(false);
                let owner = self.db.people.values().find(|p| p.notes.contains(&n.handle)).map(|p| (p.handle.clone(), p.name.full()));
                panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let mut d = done;
                        if ui.checkbox(&mut d, "").changed() {
                            toggle = Some((n.handle.clone(), d));
                        }
                        ui.vertical(|ui| {
                            let mut t = n.text.clone();
                            let te = egui::TextEdit::singleline(&mut t).desired_width(ui.available_width() - 40.0).frame(egui::Frame::NONE).text_color(if done { TEXT_3 } else { TEXT });
                            if ui.add(te).changed() {
                                if let Some(nn) = self.db.notes.get_mut(&n.handle) {
                                    nn.text = t;
                                    nn.change = now_ts();
                                    self.dirty = true;
                                }
                            }
                            ui.horizontal(|ui| {
                                if let Some((h, name)) = &owner {
                                    if ui.link(RichText::new(crate::tf!("{} {}", ic::USER, name)).size(11.5)).clicked() {
                                        goto = Some(h.clone());
                                    }
                                }
                                ui.label(RichText::new(ago(n.change)).size(11.0).color(TEXT_3));
                            });
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new(ic::TRASH).color(RED)).frame(false)).clicked() {
                                delete = Some(n.handle.clone());
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
            if todos.is_empty() {
                ui.label(RichText::new(crate::i18n::tr("Noch keine Aufgaben. Notiere hier offene Recherchen, z. B. „Taufeintrag im Kirchenbuch suchen“.")).color(TEXT_2));
            }
        });
        if let Some((h, d)) = toggle {
            let tag = self.done_tag();
            if let Some(n) = self.db.notes.get_mut(&h) {
                n.tags.retain(|t| t != &tag);
                if d {
                    n.tags.push(tag);
                }
                n.change = now_ts();
                self.dirty = true;
            }
        }
        if let Some(h) = delete {
            self.snapshot();
            self.db.notes.remove(&h);
            for p in self.db.people.values_mut() {
                p.notes.retain(|x| x != &h);
            }
        }
        if let Some(h) = goto {
            self.select_person(&h);
        }
    }

    // ------------------------------------------------------------ change history

    pub fn view_changes(&mut self, ui: &mut Ui) {
        widgets::view_title(ui, crate::i18n::tr("Änderungen"), crate::i18n::tr("Zuletzt bearbeitete Einträge, neueste zuerst"));
        let mut items: Vec<(i64, &'static str, egui::Color32, String, String, Sel)> = vec![];
        for p in self.db.people.values() {
            items.push((p.change, widgets::gender_icon(p.gender), gender_color(p.gender), p.name.full(), "Person".into(), Sel::Person(p.handle.clone())));
        }
        for f in self.db.families.values() {
            items.push((f.change, ic::USERS_THREE, PURPLE, self.db.family_label(f), "Familie".into(), Sel::Family(f.handle.clone())));
        }
        for e in self.db.events.values() {
            items.push((e.change, crate::theme::event_icon(&e.etype), GREEN, format!("{} {}", types::event_label(&e.etype), e.date.display()), self.db.event_participants(&e.handle).join(", "), Sel::Event(e.handle.clone())));
        }
        for p in self.db.places.values() {
            items.push((p.change, ic::MAP_PIN, RED, self.db.place_title(&p.handle), crate::i18n::tr("Ort").into(), Sel::Place(p.handle.clone())));
        }
        for s in self.db.sources.values() {
            items.push((s.change, ic::BOOKS, INDIGO, s.title.clone(), "Quelle".into(), Sel::Source(s.handle.clone())));
        }
        for n in self.db.notes.values() {
            items.push((n.change, ic::NOTE, YELLOW, n.text.lines().next().unwrap_or("").to_string(), types::note_type_label(&n.ntype), Sel::Note(n.handle.clone())));
        }
        items.sort_by_key(|i| -i.0);
        items.truncate(300);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (i, (ts, icon, col, title, sub, sel)) in items.into_iter().enumerate() {
                let selected = self.sel == sel;
                if widgets::list_row(ui, selected, i % 2 == 1, Some((icon, col)), &title, &sub, &ago(ts)).clicked() {
                    match &sel {
                        Sel::Person(h) => self.select_person(h),
                        _ => {
                            self.sel = sel.clone();
                            if self.compact {
                                self.compact_detail = true;
                            }
                        }
                    }
                }
            }
        });
    }

    // ------------------------------------------------------------ web research

    pub fn web_research_card(&mut self, ui: &mut Ui, h: &Handle) {
        let Some(p) = self.db.people.get(h) else { return };
        let first = p.name.first.clone();
        let last = p.name.surname();
        if first.is_empty() && last.is_empty() {
            return;
        }
        let by = self.db.birth_year(p).map(|y| y.to_string()).unwrap_or_default();
        let enc = |s: &str| -> String {
            s.bytes()
                .map(|b| match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
                    b' ' => "+".into(),
                    _ => format!("%{b:02X}"),
                })
                .collect()
        };
        let (f, l, y) = (enc(&first), enc(&last), enc(&by));
        let full = enc(&format!("{first} {last}"));
        let links = [
            ("FamilySearch", format!("https://www.familysearch.org/search/record/results?q.givenName={f}&q.surname={l}&q.birthLikeDate.from={y}&q.birthLikeDate.to={y}")),
            ("Geneanet", format!("https://www.geneanet.org/fonds/individus/?nom={l}&prenom={f}")),
            ("MyHeritage", format!("https://www.myheritage.de/research?formId=master&formMode=1&action=query&qname=Name+fn.{f}+ln.{l}")),
            ("Find a Grave", format!("https://www.findagrave.com/memorial/search?firstname={f}&lastname={l}&birthyear={y}")),
            ("GenWiki", format!("https://wiki.genealogy.net/index.php?search={l}")),
            ("Web-Suche", format!("https://duckduckgo.com/?q=%22{full}%22+{y}+Genealogie")),
        ];
        card(ui, ic::GLOBE_SIMPLE, TEAL, crate::i18n::tr("Web-Recherche"), None, |ui| {
            ui.label(RichText::new(crate::i18n::tr("Öffnet bekannte Genealogie-Portale mit Name und Geburtsjahr dieser Person.")).size(11.5).color(TEXT_2));
            ui.horizontal_wrapped(|ui| {
                for (name, url) in links {
                    if ui.button(crate::tf!("{} {}", ic::ARROW_SQUARE_OUT, name)).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    }
                }
            });
        });
    }

    // ------------------------------------------------------------ narrative report

    /// English narrative report.
    fn narrative_en(&self, h: &Handle) -> Vec<(u8, String)> {
        let mut out = vec![];
        let Some(p) = self.db.people.get(h) else { return out };
        let name = p.name.full();
        let (he, his, kind) = match p.gender {
            Gender::Male => ("He", "his", "son"),
            Gender::Female => ("She", "her", "daughter"),
            Gender::Unknown => ("They", "their", "child"),
        };
        let on = |d: &crate::date::Date| -> String {
            if d.is_empty() {
                String::new()
            } else if d.modifier == DateMod::Exact && d.start.d != 0 {
                format!(" on {}", d.display())
            } else if d.modifier == DateMod::Exact {
                format!(" in {}", d.display())
            } else {
                format!(" {}", d.display())
            }
        };
        let at = |pl: &Option<Handle>| pl.as_ref().map(|x| format!(" in {}", self.db.place_title(x))).unwrap_or_default();
        out.push((0, crate::tf!("Narrative report: {}", name)));
        let mut para = match self.db.person_event(p, "Birth") {
            Some(b) => crate::tf!("{} was born{}{}. ", name, on(&b.date), at(&b.place)),
            None => crate::tf!("Nothing is known about the birth of {}. ", name),
        };
        let (f, m) = self.db.parents(h);
        match (f, m) {
            (Some(f), Some(m)) => para.push_str(&crate::tf!("{} is the {} of {} and {}. ", he, kind, self.db.name_of(&f), self.db.name_of(&m))),
            (Some(x), None) | (None, Some(x)) => para.push_str(&format!("A known parent is {}. ", self.db.name_of(&x))),
            _ => {}
        }
        if let Some(b) = self.db.person_event(p, "Baptism") {
            para.push_str(&format!("{he} was baptised{}{}. ", on(&b.date), at(&b.place)));
        }
        if let Some(o) = self.db.person_event(p, "Occupation").filter(|o| !o.description.is_empty()) {
            para.push_str(&format!("{he} worked as {}. ", o.description));
        }
        let sibs = self.db.siblings(h);
        if !sibs.is_empty() {
            para.push_str(&format!("{he} had {} sibling(s): {}. ", sibs.len(), sibs.iter().map(|s| self.db.name_of(s)).collect::<Vec<_>>().join(", ")));
        }
        out.push((2, para));
        for (fam_h, partner) in self.db.partnerships(h) {
            let Some(fam) = self.db.families.get(&fam_h) else { continue };
            let mut t = String::new();
            if let Some(pt) = &partner {
                match self.db.family_event(fam, "Marriage") {
                    Some(mar) => t.push_str(&format!("{he} married {}{}{}. ", self.db.name_of(pt), on(&mar.date), at(&mar.place))),
                    None => t.push_str(&format!("{he} lived with {}. ", self.db.name_of(pt))),
                }
            }
            if !fam.children.is_empty() {
                let names: Vec<String> = fam
                    .children
                    .iter()
                    .map(|c| {
                        let y = self.db.people.get(&c.hlink).and_then(|cp| self.db.birth_year(cp)).map(|y| format!(" ({y})")).unwrap_or_default();
                        format!("{}{y}", self.db.name_of(&c.hlink))
                    })
                    .collect();
                t.push_str(&format!("{} {} children: {}. ", if partner.is_some() { "They had" } else { "Known" }, names.len(), names.join(", ")));
            }
            if !t.is_empty() {
                out.push((2, t));
            }
        }
        if let Some(d) = self.db.person_event(p, "Death") {
            let mut t = format!("{he} died{}{}", on(&d.date), at(&d.place));
            if let (Some(b), Some(dy)) = (self.db.birth_year(p), d.date.year()) {
                t.push_str(&format!(" at about {} years of age", dy - b));
            }
            t.push('.');
            if let Some(bu) = self.db.person_event(p, "Burial") {
                t.push_str(&format!(" {} burial took place{}{}.", cap_first(his), on(&bu.date), at(&bu.place)));
            }
            out.push((2, t));
        }
        for n in p.notes.iter().filter_map(|n| self.db.notes.get(n)).filter(|n| n.ntype != TODO_TYPE) {
            out.push((2, n.text.clone()));
        }
        out
    }

    pub fn narrative(&self, h: &Handle) -> Vec<(u8, String)> {
        if crate::i18n::is_en() {
            return self.narrative_en(h);
        }
        let mut out = vec![];
        let Some(p) = self.db.people.get(h) else { return out };
        let name = p.name.full();
        let (er, kind, _sein) = pronoun(p.gender);
        out.push((0, crate::tf!("Erzählbericht: {}", name)));
        let mut para = String::new();
        if let Some(b) = self.db.person_event(p, "Birth") {
            para.push_str(&crate::tf!("{} wurde{}", name, date_phrase(&b.date)));
            if let Some(pl) = &b.place {
                para.push_str(&format!(" in {}", self.db.place_title(pl)));
            }
            para.push_str(" geboren. ");
        } else {
            para.push_str(&crate::tf!("Über die Geburt von {} ist nichts bekannt. ", name));
        }
        let (f, m) = self.db.parents(h);
        match (f, m) {
            (Some(f), Some(m)) => para.push_str(&crate::tf!("{} ist {} {} von {} und {}. ", er, if p.gender == Gender::Unknown { "ein" } else if p.gender == Gender::Male { "der" } else { "die" }, kind, self.db.name_of(&f), self.db.name_of(&m))),
            (Some(x), None) | (None, Some(x)) => para.push_str(&crate::tf!("Als Elternteil ist {} bekannt. ", self.db.name_of(&x))),
            _ => {}
        }
        if let Some(b) = self.db.person_event(p, "Baptism") {
            para.push_str(&crate::tf!("{} wurde{} getauft", er, date_phrase(&b.date)));
            if let Some(pl) = &b.place {
                para.push_str(&format!(" in {}", self.db.place_title(pl)));
            }
            para.push_str(". ");
        }
        if let Some(o) = self.db.person_event(p, "Occupation").filter(|o| !o.description.is_empty()) {
            para.push_str(&crate::tf!("{} arbeitete als {}. ", er, o.description));
        }
        let sibs = self.db.siblings(h);
        if !sibs.is_empty() {
            para.push_str(&format!("{er} hatte {} Geschwister: {}. ", sibs.len(), sibs.iter().map(|s| self.db.name_of(s)).collect::<Vec<_>>().join(", ")));
        }
        out.push((2, para));
        for (fam_h, partner) in self.db.partnerships(h) {
            let Some(fam) = self.db.families.get(&fam_h) else { continue };
            let mut t = String::new();
            if let Some(pt) = &partner {
                t.push_str(&format!("{er} "));
                match self.db.family_event(fam, "Marriage") {
                    Some(mar) => {
                        t.push_str(&format!("heiratete{} ", date_phrase(&mar.date)));
                        if let Some(pl) = &mar.place {
                            t.push_str(&format!("in {} ", self.db.place_title(pl)));
                        }
                        t.push_str(&format!("{}. ", self.db.name_of(pt)));
                    }
                    None => t.push_str(&crate::tf!("lebte mit {} zusammen. ", self.db.name_of(pt))),
                }
            }
            if !fam.children.is_empty() {
                let names: Vec<String> = fam.children.iter().map(|c| {
                    let y = self.db.people.get(&c.hlink).and_then(|cp| self.db.birth_year(cp)).map(|y| format!(" ({y})")).unwrap_or_default();
                    format!("{}{y}", self.db.name_of(&c.hlink))
                }).collect();
                if partner.is_some() {
                    t.push_str(&crate::tf!("Aus dieser Verbindung stammen {} Kinder: {}. ", names.len(), names.join(", ")));
                } else {
                    t.push_str(&crate::tf!("Kinder: {}. ", names.join(", ")));
                }
            }
            if !t.is_empty() {
                out.push((2, t));
            }
        }
        if let Some(d) = self.db.person_event(p, "Death") {
            let mut t = format!("{er} starb{}", date_phrase(&d.date));
            if let Some(pl) = &d.place {
                t.push_str(&format!(" in {}", self.db.place_title(pl)));
            }
            if let (Some(b), Some(dy)) = (self.db.birth_year(p), d.date.year()) {
                t.push_str(&crate::tf!(" im Alter von etwa {} Jahren", dy - b));
            }
            t.push('.');
            if let Some(bu) = self.db.person_event(p, "Burial") {
                t.push_str(&crate::tf!(" Beerdigt wurde {}{}", er.to_lowercase().replace("die person", "die Person"), date_phrase(&bu.date)));
                if let Some(pl) = &bu.place {
                    t.push_str(&format!(" in {}", self.db.place_title(pl)));
                }
                t.push('.');
            }
            out.push((2, t));
        }
        for n in p.notes.iter().filter_map(|n| self.db.notes.get(n)).filter(|n| n.ntype != TODO_TYPE) {
            out.push((2, n.text.clone()));
        }
        out
    }

    pub fn view_narrative_report(&mut self, ui: &mut Ui) {
        let Some(h) = self.selected_person().or(self.focus.clone()) else { return };
        let mut lines = self.narrative(&h);
        let (f, m) = self.db.parents(&h);
        for par in [f, m].into_iter().flatten() {
            let mut sub = self.narrative(&par);
            if !sub.is_empty() {
                sub[0] = (1, format!("Elternteil: {}", self.db.name_of(&par)));
                lines.extend(sub);
            }
        }
        self.report_frame(ui, "Erzählbericht", lines);
    }

    // ------------------------------------------------------------ records ("Besonderheiten")

    pub fn view_records_report(&mut self, ui: &mut Ui) {
        let db = &self.db;
        let mut lines = vec![(0u8, crate::i18n::tr("Besonderheiten im Stammbaum").to_string())];
        let ages: Vec<(i32, Handle)> = db.people.values().filter_map(|p| Some((db.death_year(p)? - db.birth_year(p)?, p.handle.clone()))).filter(|a| a.0 >= 0 && a.0 < 125).collect();
        let mut by_age = ages.clone();
        by_age.sort_by(|a, b| b.0.cmp(&a.0));
        lines.push((1, crate::i18n::tr("Höchstes erreichtes Alter").into()));
        for (a, h) in by_age.iter().take(5) {
            lines.push((2, crate::tf!("{} – {} Jahre", db.name_of(h), a)));
        }
        let mut kids: Vec<(usize, Handle)> = db.families.values().map(|f| (f.children.len(), f.handle.clone())).filter(|k| k.0 > 0).collect();
        kids.sort_by(|a, b| b.0.cmp(&a.0));
        lines.push((1, crate::i18n::tr("Meiste Kinder").into()));
        for (n, f) in kids.iter().take(5) {
            lines.push((2, crate::tf!("{} – {} Kinder", db.family_label(&db.families[f]), n)));
        }
        let mut marriages: Vec<(i32, String)> = vec![];
        for f in db.families.values() {
            let Some(my) = db.family_event(f, "Marriage").and_then(|e| e.date.year()) else { continue };
            let end = [&f.father, &f.mother].iter().filter_map(|x| x.as_ref().and_then(|h| db.people.get(h)).and_then(|p| db.death_year(p))).min();
            if let Some(e) = end {
                marriages.push((e - my, db.family_label(f)));
            }
        }
        marriages.sort_by(|a, b| b.0.cmp(&a.0));
        lines.push((1, crate::i18n::tr("Längste Ehen").into()));
        for (y, l) in marriages.iter().take(5) {
            lines.push((2, format!("{l} – {y} Jahre")));
        }
        let mut young: Vec<(i32, String)> = vec![];
        for f in db.families.values() {
            for c in &f.children {
                let Some(cy) = db.people.get(&c.hlink).and_then(|p| db.birth_year(p)) else { continue };
                for par in [&f.father, &f.mother].into_iter().flatten() {
                    if let Some(py) = db.people.get(par).and_then(|p| db.birth_year(p)) {
                        young.push((cy - py, crate::tf!("{} bei Geburt von {}", db.name_of(par), db.name_of(&c.hlink))));
                    }
                }
            }
        }
        young.sort_by_key(|y| y.0);
        lines.push((1, crate::i18n::tr("Jüngste Eltern").into()));
        for (a, t) in young.iter().filter(|y| y.0 > 0).take(5) {
            lines.push((2, crate::tf!("{} – {} Jahre", t, a)));
        }
        lines.push((1, crate::i18n::tr("Älteste Eltern").into()));
        for (a, t) in young.iter().rev().take(5) {
            lines.push((2, crate::tf!("{} – {} Jahre", t, a)));
        }
        let mut oldest: Vec<(i64, Handle)> = db.people.values().filter_map(|p| db.birth(p).map(|e| (e.date.sort_key(), p.handle.clone()))).filter(|x| x.0 != i64::MAX).collect();
        oldest.sort();
        lines.push((1, crate::i18n::tr("Früheste Geburten").into()));
        for (_, h) in oldest.iter().take(5) {
            lines.push((2, format!("{}  {}", db.name_of(h), self.short_life(h))));
        }
        self.report_frame(ui, "Besonderheiten", lines);
    }

    // ------------------------------------------------------------ marriage list

    pub fn view_marriage_list(&mut self, ui: &mut Ui) {
        let mut rows: Vec<(i64, String, String, String)> = self
            .db
            .families
            .values()
            .filter_map(|f| {
                let m = self.db.family_event(f, "Marriage")?;
                Some((m.date.sort_key(), m.date.display(), self.db.family_label(f), m.place.as_ref().map(|p| self.db.place_title(p)).unwrap_or_default()))
            })
            .collect();
        rows.sort();
        let mut lines = vec![(0u8, crate::i18n::tr("Heiratsliste").to_string()), (3u8, format!("{} Hochzeiten, zeitlich sortiert", rows.len()))];
        for (_, d, who, pl) in rows {
            lines.push((2, format!("{d}   {who}{}", if pl.is_empty() { String::new() } else { format!(" · {pl}") })));
        }
        self.report_frame(ui, "Heiratsliste", lines);
    }

    // ------------------------------------------------------------ family website

    /// One self-contained HTML page with surname index and a section per person.
    pub fn website_html(&self, protect_living: bool) -> String {
        let db = if protect_living { crate::tools::filtered_copy(&self.db, true, true) } else { self.db.clone() };
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let anchor = |h: &Handle| format!("p{}", db.people.get(h).map(|p| p.id.clone()).unwrap_or_default());
        let link = |h: &Handle| format!("<a href=\"#{}\">{}</a>", anchor(h), esc(&db.name_of(h)));
        let title = if self.file_name.is_empty() { crate::i18n::tr("Stammbaum").to_string() } else { self.file_name.clone() };
        let mut s = format!(
            "<!DOCTYPE html><html lang=\"de\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{t}</title><style>\
body{{font-family:-apple-system,Helvetica,Arial,sans-serif;margin:0;color:#1d1d1f;background:#f5f6f8}}header{{background:linear-gradient(135deg,#5ad1b0,#1f8f8a);color:#fff;padding:36px 24px}}\
header h1{{margin:0;font-size:32px}}main{{max-width:860px;margin:0 auto;padding:16px}}section{{background:#fff;border-radius:12px;padding:16px 20px;margin:12px 0;box-shadow:0 1px 3px rgba(0,0,0,.08)}}\
h2{{margin:0 0 4px;font-size:20px}}.s{{color:#6e6e73;font-size:14px}}a{{color:#007aff;text-decoration:none}}.idx a{{display:inline-block;margin:2px 10px 2px 0}}ul{{padding-left:18px}}</style></head><body>\
<header><h1>{t}</h1><div>{n} Personen · {f} Familien</div></header><main>",
            t = esc(&title),
            n = db.people.len(),
            f = db.families.len()
        );
        // surname index
        let mut by_sur: std::collections::BTreeMap<String, Vec<Handle>> = std::collections::BTreeMap::new();
        for p in db.people_sorted() {
            by_sur.entry(p.name.surname()).or_default().push(p.handle.clone());
        }
        s.push_str("<section><h2>Familiennamen</h2><div class=\"idx\">");
        for (sur, hs) in &by_sur {
            s.push_str(&format!("<p><b>{}</b> ({}): {}</p>", esc(if sur.is_empty() { "–" } else { sur }), hs.len(), hs.iter().map(|h| link(h)).collect::<Vec<_>>().join(", ")));
        }
        s.push_str("</div></section>");
        for p in db.people_sorted() {
            s.push_str(&format!("<section id=\"{}\"><h2>{}</h2><div class=\"s\">{}</div><ul>", anchor(&p.handle), esc(&p.name.full()), esc(&db.lifespan(p))));
            let mut evs: Vec<&Event> = p.event_refs.iter().filter_map(|r| db.events.get(&r.hlink)).collect();
            evs.sort_by_key(|e| e.date.sort_key());
            for e in evs {
                s.push_str(&format!(
                    "<li>{}: {}{}{}</li>",
                    esc(&types::event_label(&e.etype)),
                    esc(&e.date.display()),
                    e.place.as_ref().map(|pl| format!(", {}", esc(&db.place_title(pl)))).unwrap_or_default(),
                    if e.description.is_empty() { String::new() } else { format!(" – {}", esc(&e.description)) }
                ));
            }
            let (f, m) = db.parents(&p.handle);
            let par: Vec<String> = [f, m].into_iter().flatten().map(|x| link(&x)).collect();
            if !par.is_empty() {
                s.push_str(&format!("<li>Eltern: {}</li>", par.join(" und ")));
            }
            for (fam, pt) in db.partnerships(&p.handle) {
                if let Some(pt) = pt {
                    s.push_str(&format!("<li>Partner: {}</li>", link(&pt)));
                }
                if let Some(fam) = db.families.get(&fam) {
                    if !fam.children.is_empty() {
                        s.push_str(&format!("<li>Kinder: {}</li>", fam.children.iter().map(|c| link(&c.hlink)).collect::<Vec<_>>().join(", ")));
                    }
                }
            }
            s.push_str("</ul>");
            for n in p.notes.iter().filter_map(|n| db.notes.get(n)).filter(|n| n.ntype != TODO_TYPE) {
                s.push_str(&format!("<p>{}</p>", esc(&n.text)));
            }
            s.push_str("</section>");
        }
        s.push_str("<p class=\"s\" style=\"text-align:center\">Erstellt mit Kintree</p></main></body></html>\n");
        s
    }

    pub fn export_website(&mut self) {
        let html = self.website_html(true);
        let base = if self.file_name.trim().is_empty() { crate::i18n::tr("Stammbaum").to_string() } else { self.file_name.replace(['/', '\\', ':'], "_") };
        match crate::platform::save_file(&format!("{base} – Website.html"), html.into_bytes()) {
            Ok((m, _)) => self.notify(m, true),
            Err(e) if e == "Abgebrochen" => {}
            Err(e) => self.notify(e, false),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn narrative_and_site() {
        let ctx = egui::Context::default();
        let mut app = crate::KintreeApp::new_with(&ctx, None);
        app.load_sample();
        let thomas = app.db.people.values().find(|p| p.name.first == "Thomas").unwrap().handle.clone();
        // German is checked explicitly: the app picks the system language, which is English on CI.
        let (n, site) = crate::i18n::with_lang(crate::i18n::Lang::De, || (app.narrative(&thomas), app.website_html(true)));
        let text: String = n.iter().map(|l| l.1.clone()).collect::<Vec<_>>().join(" ");
        assert!(text.contains("Thomas Brandt wurde am 21. April 1978 in Hamburg"), "{text}");
        assert!(text.contains("Peter Brandt und Renate Vogel"), "{text}");
        assert!(site.contains("Familiennamen"));
        assert!(site.contains("Lebend"));
        let en = crate::i18n::with_lang(crate::i18n::Lang::En, || app.narrative(&thomas));
        let text: String = en.iter().map(|l| l.1.clone()).collect::<Vec<_>>().join(" ");
        assert!(text.contains("Thomas Brandt was born on 21 April 1978 in Hamburg"), "{text}");
    }
}
