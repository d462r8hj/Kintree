//! Overview, statistics, reports and lists.

use crate::app::{KintreeApp, View};
use crate::date::DateMod;
use crate::model::*;
use crate::theme::{self, *};
use crate::types;
use crate::ui::charts::ahnentafel;
use crate::ui::widgets::{self, panel_frame, stat_tile};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, RichText, Sense, Ui};
use egui_phosphor::regular as ic;
use std::collections::BTreeMap;

fn tiles_per_row(w: f32, min: f32) -> usize {
    ((w + 10.0) / (min + 10.0)).floor().max(1.0) as usize
}

impl KintreeApp {
    pub fn view_overview(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(r, CornerRadius::same(15), TEAL);
                    p.rect_filled(
                        Rect::from_min_max(r.min, pos2(r.max.x, r.center().y)),
                        CornerRadius {
                            nw: 15,
                            ne: 15,
                            sw: 0,
                            se: 0,
                        },
                        Color32::from_rgb(0x48, 0xc6, 0xe0),
                    );
                    p.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        ic::TREE,
                        regular(38.0),
                        Color32::WHITE,
                    );
                    ui.vertical(|ui| {
                        let mut t = self.file_name.clone();
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut t)
                                .font(semibold(24.0))
                                .frame(egui::Frame::NONE)
                                .desired_width(ui.available_width() - 10.0),
                        );
                        if resp.changed() {
                            self.file_name = t;
                            self.dirty = true;
                        }
                        let home = self
                            .db
                            .header
                            .home_person
                            .as_ref()
                            .map(|h| self.db.name_of(h))
                            .unwrap_or_else(|| "—".into());
                        ui.label(RichText::new(crate::tf!("Stammperson: {}", home)).color(TEXT_2));
                    });
                });
                ui.add_space(14.0);
                let w = ui.available_width();
                let per = tiles_per_row(w, 150.0);
                let tw = ((w - (per as f32 - 1.0) * 10.0) / per as f32).floor();
                let tiles: Vec<(&str, Color32, String, &str, View)> = vec![
                    (
                        ic::USER,
                        ACCENT,
                        self.db.people.len().to_string(),
                        "Personen",
                        View::Persons,
                    ),
                    (
                        ic::USERS_THREE,
                        PURPLE,
                        self.db.families.len().to_string(),
                        "Familien",
                        View::Families,
                    ),
                    (
                        ic::CALENDAR_DOTS,
                        GREEN,
                        self.db.events.len().to_string(),
                        "Ereignisse",
                        View::Events,
                    ),
                    (
                        ic::MAP_PIN,
                        RED,
                        self.db.places.len().to_string(),
                        "Orte",
                        View::Places,
                    ),
                    (
                        ic::BOOKS,
                        INDIGO,
                        self.db.sources.len().to_string(),
                        "Quellen",
                        View::Sources,
                    ),
                    (
                        ic::IMAGES,
                        TEAL,
                        self.db.media.len().to_string(),
                        "Medien",
                        View::Media,
                    ),
                ];
                for row in tiles.chunks(per) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for (icon, col, v, l, view) in row {
                            if stat_tile(ui, icon, *col, v, l, tw)
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.go(*view);
                            }
                        }
                    });
                    ui.add_space(10.0);
                }
                ui.add_space(6.0);
                let half = if self.compact { w } else { (w - 12.0) / 2.0 };
                let quick = |ui: &mut Ui, this: &mut Self| {
                    panel_frame().show(ui, |ui| {
                        ui.set_width(half - 24.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(crate::i18n::tr("Schnellzugriff")).font(semibold(14.0)));
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if widgets::pill(
                                    ui,
                                    &format!("{} {}", ic::USER_PLUS, crate::i18n::tr("Neue Person")),
                                    true,
                                )
                                .clicked()
                                {
                                    this.add_unrelated_person();
                                }
                                if widgets::pill(
                                    ui,
                                    &format!("{} {}", ic::FOLDER_OPEN, crate::i18n::tr("Öffnen …")),
                                    false,
                                )
                                .clicked()
                                {
                                    let ctx = ui.ctx().clone();
                                    this.open_dialog(&ctx);
                                }
                                if widgets::pill(ui, &format!("{} {}", ic::FLOPPY_DISK, crate::i18n::tr("Sichern")), false)
                                    .clicked()
                                {
                                    this.export("gramps");
                                }
                                if widgets::pill(ui, &format!("{} {}", ic::CLOUD, crate::i18n::tr("Gramps Web")), false)
                                    .clicked()
                                {
                                    this.mode = crate::app::Mode::Publish;
                                    this.go(View::GrampsWeb);
                                }
                                if widgets::pill(
                                    ui,
                                    &format!("{} {}", ic::FILE_PLUS, crate::i18n::tr("Neuer Stammbaum")),
                                    false,
                                )
                                .clicked()
                                {
                                    this.confirm_new = true;
                                }
                                if widgets::pill(
                                    ui,
                                    &format!("{} {}", ic::SPARKLE, crate::i18n::tr("Beispielfamilie")),
                                    false,
                                )
                                .clicked()
                                {
                                    this.load_sample();
                                }
                                if widgets::pill(ui, &format!("{} {}", ic::COMPASS, crate::i18n::tr("Einführung")), false).clicked() {
                                    this.start_onboarding();
                                }
                            });
                        });
                    });
                };
                let recent = |ui: &mut Ui, this: &mut Self| {
                    panel_frame().show(ui, |ui| {
                        ui.set_width(half - 24.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(crate::i18n::tr("Zuletzt geändert")).font(semibold(14.0)));
                            ui.add_space(4.0);
                            let mut v: Vec<&Person> = this.db.people.values().collect();
                            v.sort_by_key(|p| -p.change);
                            let items: Vec<(Handle, String, String, Gender)> = v
                                .iter()
                                .take(8)
                                .map(|p| {
                                    (
                                        p.handle.clone(),
                                        p.name.full(),
                                        this.db.lifespan(p),
                                        p.gender,
                                    )
                                })
                                .collect();
                            for (i, (h, n, l, g)) in items.iter().enumerate() {
                                if widgets::list_row(
                                    ui,
                                    false,
                                    i % 2 == 1,
                                    Some((widgets::gender_icon(*g), gender_color(*g))),
                                    n,
                                    "",
                                    l,
                                )
                                .clicked()
                                {
                                    this.select_person(h);
                                    this.focus_person(h);
                                    this.go(View::Tree);
                                }
                            }
                        });
                    });
                };
                if self.compact {
                    quick(ui, self);
                    ui.add_space(10.0);
                    recent(ui, self);
                } else {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        quick(ui, self);
                        recent(ui, self);
                    });
                }
            });
    }

    pub fn view_stats(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                widgets::view_title(ui, crate::i18n::tr("Statistiken"), crate::i18n::tr("Zahlen und Verteilungen im Stammbaum"));
                let w = ui.available_width();
                let (m, f, u) = self
                    .db
                    .people
                    .values()
                    .fold((0, 0, 0), |acc, p| match p.gender {
                        Gender::Male => (acc.0 + 1, acc.1, acc.2),
                        Gender::Female => (acc.0, acc.1 + 1, acc.2),
                        Gender::Unknown => (acc.0, acc.1, acc.2 + 1),
                    });
                let lifespans: Vec<i32> = self
                    .db
                    .people
                    .values()
                    .filter_map(|p| Some(self.db.death_year(p)? - self.db.birth_year(p)?))
                    .filter(|v| *v >= 0 && *v < 120)
                    .collect();
                let avg = if lifespans.is_empty() {
                    0.0
                } else {
                    lifespans.iter().sum::<i32>() as f32 / lifespans.len() as f32
                };
                let years: Vec<i32> = self
                    .db
                    .people
                    .values()
                    .filter_map(|p| self.db.birth_year(p))
                    .collect();
                let per = tiles_per_row(w, 150.0);
                let tw = ((w - (per as f32 - 1.0) * 10.0) / per as f32).floor();
                let tiles = vec![
                    (
                        ic::USER,
                        ACCENT,
                        self.db.people.len().to_string(),
                        "Personen",
                    ),
                    (ic::GENDER_MALE, MALE, m.to_string(), "Männer"),
                    (ic::GENDER_FEMALE, FEMALE, f.to_string(), "Frauen"),
                    (
                        ic::HOURGLASS,
                        ORANGE,
                        if avg > 0.0 {
                            format!("{avg:.1} J.")
                        } else {
                            "–".into()
                        },
                        "Ø Lebensalter",
                    ),
                    (
                        ic::CALENDAR,
                        GREEN,
                        years
                            .iter()
                            .min()
                            .map(|y| y.to_string())
                            .unwrap_or("–".into()),
                        "Früheste Geburt",
                    ),
                    (
                        ic::TREE_STRUCTURE,
                        TEAL,
                        self.focus
                            .as_ref()
                            .map(|h| (self.db.ancestor_depth(h, 30) + 1).to_string())
                            .unwrap_or("–".into()),
                        "Generationen",
                    ),
                ];
                for row in tiles.chunks(per) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for (i, c, v, l) in row {
                            stat_tile(ui, i, *c, v, l, tw);
                        }
                    });
                    ui.add_space(10.0);
                }
                // gender bar
                panel_frame().show(ui, |ui| {
                    ui.set_width(w - 24.0);
                    ui.label(RichText::new(crate::i18n::tr("Geschlechterverteilung")).font(semibold(14.0)));
                    let total = (m + f + u).max(1) as f32;
                    let (r, _) = ui.allocate_exact_size(vec2(w - 24.0, 18.0), Sense::hover());
                    let mut x = r.min.x;
                    for (n, c) in [(m, MALE), (f, FEMALE), (u, UNKNOWN)] {
                        let ww = r.width() * n as f32 / total;
                        if ww > 0.0 {
                            ui.painter().rect_filled(
                                Rect::from_min_size(pos2(x, r.min.y), vec2(ww, r.height())),
                                CornerRadius::same(4),
                                c,
                            );
                        }
                        x += ww;
                    }
                    ui.label(
                        RichText::new(crate::tf!("{} männlich · {} weiblich · {} unbekannt", m, f, u))
                            .size(11.5)
                            .color(TEXT_2),
                    );
                });
                ui.add_space(10.0);
                // births per decade
                let mut dec: BTreeMap<i32, usize> = BTreeMap::new();
                for y in &years {
                    *dec.entry(y.div_euclid(10) * 10).or_default() += 1;
                }
                panel_frame().show(ui, |ui| {
                    ui.set_width(w - 24.0);
                    ui.label(RichText::new(crate::i18n::tr("Geburten pro Jahrzehnt")).font(semibold(14.0)));
                    if dec.is_empty() {
                        ui.label(RichText::new(crate::i18n::tr("Keine Geburtsdaten")).color(TEXT_2));
                        return;
                    }
                    let (lo, hi) = (*dec.keys().next().unwrap(), *dec.keys().last().unwrap());
                    let n = ((hi - lo) / 10 + 1) as usize;
                    let maxv = *dec.values().max().unwrap() as f32;
                    let (r, _) = ui.allocate_exact_size(vec2(w - 24.0, 150.0), Sense::hover());
                    let bw = r.width() / n as f32;
                    let p = ui.painter();
                    for i in 0..n {
                        let d = lo + i as i32 * 10;
                        let v = *dec.get(&d).unwrap_or(&0) as f32;
                        let h = (r.height() - 22.0) * v / maxv;
                        let br = Rect::from_min_max(
                            pos2(r.min.x + i as f32 * bw + bw * 0.15, r.max.y - 18.0 - h),
                            pos2(r.min.x + (i as f32 + 0.85) * bw, r.max.y - 18.0),
                        );
                        p.rect_filled(
                            br,
                            CornerRadius::same(3),
                            theme::generation_color(i as i32 + 3),
                        );
                        p.rect_stroke(
                            br,
                            CornerRadius::same(3),
                            egui::Stroke::new(
                                1.0,
                                theme::darken(theme::generation_color(i as i32 + 3), 0.8),
                            ),
                            egui::StrokeKind::Inside,
                        );
                        if n <= 30 || i % 2 == 0 {
                            p.text(
                                pos2(br.center().x, r.max.y - 8.0),
                                Align2::CENTER_CENTER,
                                format!("{d}"),
                                regular(9.5),
                                TEXT_2,
                            );
                        }
                        if v > 0.0 && bw > 18.0 {
                            p.text(
                                pos2(br.center().x, br.min.y - 7.0),
                                Align2::CENTER_CENTER,
                                format!("{}", v as usize),
                                regular(9.5),
                                TEXT_2,
                            );
                        }
                    }
                });
                ui.add_space(10.0);
                // top places
                let mut place_count: BTreeMap<String, usize> = BTreeMap::new();
                for e in self.db.events.values() {
                    if let Some(p) = &e.place {
                        *place_count.entry(self.db.place_title(p)).or_default() += 1;
                    }
                }
                let mut pc: Vec<(String, usize)> = place_count.into_iter().collect();
                pc.sort_by(|a, b| b.1.cmp(&a.1));
                panel_frame().show(ui, |ui| {
                    ui.set_width(w - 24.0);
                    ui.label(RichText::new(crate::i18n::tr("Häufigste Orte")).font(semibold(14.0)));
                    for (i, (name, n)) in pc.iter().take(10).enumerate() {
                        widgets::list_row(
                            ui,
                            false,
                            i % 2 == 1,
                            Some((ic::MAP_PIN, RED)),
                            name,
                            "",
                            &crate::tf!("{} Ereignisse", n),
                        );
                    }
                });
            });
    }

    fn report_text(&self, h: &Handle) -> Vec<(u8, String)> {
        // (style, text): 0 title, 1 heading, 2 body, 3 small
        let mut out = vec![];
        let Some(p) = self.db.people.get(h) else {
            return out;
        };
        out.push((0, p.name.full()));
        out.push((3, format!("{} · ID {}", p.gender.label(), p.id)));
        let ev_line = |e: &Event| -> String {
            let mut s = format!(
                "{}: {}",
                types::event_label(&e.etype),
                if e.date.is_empty() {
                    crate::i18n::tr("Datum unbekannt").into()
                } else {
                    e.date.display()
                }
            );
            if let Some(pl) = &e.place {
                s.push_str(&format!(" in {}", self.db.place_title(pl)));
            }
            if !e.description.is_empty() {
                s.push_str(&format!(" ({})", e.description));
            }
            s
        };
        out.push((1, crate::i18n::tr("Lebensdaten").into()));
        let mut evs: Vec<&Event> = p
            .event_refs
            .iter()
            .filter_map(|r| self.db.events.get(&r.hlink))
            .collect();
        evs.sort_by_key(|e| e.date.sort_key());
        if evs.is_empty() {
            out.push((2, crate::i18n::tr("Keine Ereignisse erfasst.").into()));
        }
        for e in evs {
            out.push((2, ev_line(e)));
        }
        let (f, m) = self.db.parents(h);
        out.push((1, crate::i18n::tr("Eltern").into()));
        if f.is_none() && m.is_none() {
            out.push((2, crate::i18n::tr("Unbekannt").into()));
        }
        for (l, x) in [("Vater", f), ("Mutter", m)] {
            if let Some(x) = x {
                let pp = &self.db.people[&x];
                out.push((
                    2,
                    format!("{l}: {} ({})", pp.name.full(), self.db.lifespan(pp)),
                ));
            }
        }
        for (fam_h, partner) in self.db.partnerships(h) {
            let fam = &self.db.families[&fam_h];
            out.push((
                1,
                format!("Partnerschaft ({})", types::rel_label(&fam.rel_type)),
            ));
            if let Some(pt) = partner {
                let pp = &self.db.people[&pt];
                out.push((
                    2,
                    crate::tf!("mit {} ({})", pp.name.full(), self.db.lifespan(pp)),
                ));
            }
            for r in &fam.event_refs {
                if let Some(e) = self.db.events.get(&r.hlink) {
                    out.push((2, ev_line(e)));
                }
            }
            for (i, c) in fam.children.iter().enumerate() {
                if let Some(cp) = self.db.people.get(&c.hlink) {
                    out.push((
                        2,
                        crate::tf!("{}. Kind: {} ({})", i + 1, cp.name.full(), self.db.lifespan(cp)),
                    ));
                }
            }
        }
        let notes: Vec<&Note> = p
            .notes
            .iter()
            .filter_map(|n| self.db.notes.get(n))
            .collect();
        if !notes.is_empty() {
            out.push((1, crate::i18n::tr("Notizen").into()));
            for n in notes {
                out.push((2, n.text.clone()));
            }
        }
        let mut srcs = vec![];
        for c in p.citations.iter().chain(
            p.event_refs
                .iter()
                .filter_map(|r| self.db.events.get(&r.hlink))
                .flat_map(|e| e.citations.iter()),
        ) {
            if let Some(cit) = self.db.citations.get(c) {
                if let Some(s) = cit.source.as_ref().and_then(|s| self.db.sources.get(s)) {
                    srcs.push(format!(
                        "{}{}",
                        s.title,
                        if cit.page.is_empty() {
                            String::new()
                        } else {
                            format!(", {}", cit.page)
                        }
                    ));
                }
            }
        }
        if !srcs.is_empty() {
            out.push((1, crate::i18n::tr("Quellen").into()));
            for s in srcs {
                out.push((3, s));
            }
        }
        out
    }

    pub fn view_person_report(&mut self, ui: &mut Ui) {
        let Some(h) = self.selected_person().or(self.focus.clone()) else {
            return;
        };
        let lines = self.report_text(&h);
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::i18n::tr("Personenbericht")).font(semibold(22.0)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::pill(ui, &format!("{} {}", ic::COPY, crate::i18n::tr("Als Text kopieren")), false).clicked() {
                    let text = lines
                        .iter()
                        .map(|(s, t)| {
                            if *s == 1 {
                                format!("\n{}\n", t.to_uppercase())
                            } else {
                                t.clone()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    ui.ctx().copy_text(text);
                    self.notify(crate::i18n::tr("Bericht in die Zwischenablage kopiert"), true);
                }
            });
        });
        ui.add_space(8.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let w = ui.available_width().min(720.0);
                ui.vertical_centered(|ui| {
                    egui::Frame::new()
                        .fill(Color32::WHITE)
                        .corner_radius(CornerRadius::same(4))
                        .shadow(egui::Shadow {
                            offset: [0, 2],
                            blur: 12,
                            spread: 0,
                            color: Color32::from_black_alpha(30),
                        })
                        .inner_margin(egui::Margin::same(if self.compact { 16 } else { 40 }))
                        .show(ui, |ui| {
                            ui.set_width(w - if self.compact { 32.0 } else { 80.0 });
                            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                for (s, t) in &lines {
                                    match s {
                                        0 => {
                                            ui.label(RichText::new(t).font(semibold(26.0)));
                                        }
                                        1 => {
                                            ui.add_space(10.0);
                                            ui.label(
                                                RichText::new(t)
                                                    .font(semibold(15.0))
                                                    .color(LINE_PURPLE),
                                            );
                                            ui.separator();
                                        }
                                        2 => {
                                            ui.label(RichText::new(t).size(13.0));
                                        }
                                        _ => {
                                            ui.label(RichText::new(t).size(11.5).color(TEXT_2));
                                        }
                                    }
                                }
                            });
                        });
                });
            });
    }

    pub fn view_ahnenliste(&mut self, ui: &mut Ui) {
        let Some(root) = self.focus.clone() else {
            return;
        };
        widgets::view_title(
            ui,
            "Ahnenliste",
            &crate::tf!("Vorfahren von {} mit Kekulé-Nummern", self.db.name_of(&root)),
        );
        let tafel = ahnentafel(&self.db, &root, 8);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut gen = 0;
                let mut row = 0;
                for (i, h) in tafel.iter().enumerate().skip(1) {
                    let g = (usize::BITS - i.leading_zeros() - 1) as usize;
                    let Some(h) = h else { continue };
                    let Some(p) = self.db.people.get(h) else {
                        continue;
                    };
                    if g != gen || i == 1 {
                        gen = g;
                        ui.add_space(6.0);
                        let title = match g {
                            0 => crate::i18n::tr("Proband").to_string(),
                            1 => crate::i18n::tr("Eltern").to_string(),
                            2 => crate::i18n::tr("Großeltern").to_string(),
                            3 => crate::i18n::tr("Urgroßeltern").to_string(),
                            n => format!("{}. Generation", n + 1),
                        };
                        ui.label(RichText::new(title).font(semibold(14.0)).color(LINE_PURPLE));
                    }
                    let mut sub = vec![];
                    if let Some(b) = self.db.birth(p) {
                        sub.push(format!(
                            "* {}{}",
                            b.date.display(),
                            b.place
                                .as_ref()
                                .map(|x| format!(", {}", self.db.place_title(x)))
                                .unwrap_or_default()
                        ));
                    }
                    if let Some(d) = self.db.death(p) {
                        sub.push(format!(
                            "† {}{}",
                            d.date.display(),
                            d.place
                                .as_ref()
                                .map(|x| format!(", {}", self.db.place_title(x)))
                                .unwrap_or_default()
                        ));
                    }
                    let r = widgets::list_row(
                        ui,
                        self.selected_person().as_ref() == Some(h),
                        row % 2 == 1,
                        Some((widgets::gender_icon(p.gender), gender_color(p.gender))),
                        &format!("{i}. {}", p.name.full()),
                        &sub.join("   "),
                        "",
                    );
                    row += 1;
                    if r.double_clicked() {
                        self.focus_person(h);
                    } else if r.clicked() {
                        self.select_person(h);
                    }
                }
            });
    }

    pub fn view_surnames(&mut self, ui: &mut Ui) {
        widgets::view_title(
            ui,
            "Familiennamen",
            "Alle Nachnamen mit Anzahl und Zeitraum",
        );
        let mut map: BTreeMap<String, (usize, i32, i32)> = BTreeMap::new();
        for p in self.db.people.values() {
            let s = p.name.surname();
            let s = if s.is_empty() {
                "(ohne Nachnamen)".to_string()
            } else {
                s
            };
            let e = map.entry(s).or_insert((0, i32::MAX, i32::MIN));
            e.0 += 1;
            if let Some(y) = self.db.birth_year(p) {
                e.1 = e.1.min(y);
                e.2 = e.2.max(y);
            }
        }
        let mut v: Vec<(String, (usize, i32, i32))> = map.into_iter().collect();
        v.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then(a.0.cmp(&b.0)));
        let maxn = v.first().map(|x| x.1 .0).unwrap_or(1) as f32;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let w = ui.available_width();
                for (i, (name, (n, lo, hi))) in v.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
                    let p = ui.painter();
                    if resp.hovered() {
                        p.rect_filled(r, CornerRadius::same(6), Color32::from_black_alpha(9));
                    } else if i % 2 == 1 {
                        p.rect_filled(r, CornerRadius::same(6), ROW_ALT);
                    }
                    p.text(
                        pos2(r.min.x + 10.0, r.center().y),
                        Align2::LEFT_CENTER,
                        name,
                        semibold(12.5),
                        TEXT,
                    );
                    let bx = r.min.x + w * 0.35;
                    let bw = (w * 0.4) * *n as f32 / maxn;
                    p.rect_filled(
                        Rect::from_min_size(pos2(bx, r.min.y + 8.0), vec2(bw.max(3.0), 12.0)),
                        CornerRadius::same(6),
                        widgets::lighten(LINE_PURPLE, 0.45),
                    );
                    p.text(
                        pos2(bx + bw + 6.0, r.center().y),
                        Align2::LEFT_CENTER,
                        n.to_string(),
                        regular(11.5),
                        TEXT_2,
                    );
                    if *lo != i32::MAX {
                        p.text(
                            pos2(r.max.x - 10.0, r.center().y),
                            Align2::RIGHT_CENTER,
                            if lo == hi {
                                lo.to_string()
                            } else {
                                format!("{lo} – {hi}")
                            },
                            regular(11.5),
                            TEXT_2,
                        );
                    }
                    if resp.clicked() {
                        self.list_search = name.clone();
                        self.go(View::Persons);
                        self.mode = crate::app::Mode::Edit;
                    }
                }
            });
    }

    pub fn view_anniversaries(&mut self, ui: &mut Ui) {
        widgets::view_title(
            ui,
            "Jahrestage",
            "Geburtstage und Hochzeitstage nach Monat (exakte Daten)",
        );
        let mut by_month: BTreeMap<u8, Vec<(u8, String, i32, Option<Handle>)>> = BTreeMap::new();
        for p in self.db.people.values() {
            if let Some(b) = self.db.person_event(p, "Birth") {
                if b.date.modifier == DateMod::Exact && b.date.start.m > 0 && b.date.start.d > 0 {
                    by_month.entry(b.date.start.m).or_default().push((
                        b.date.start.d,
                        format!("{} {} Geburtstag", ic::CAKE, p.name.full()),
                        b.date.start.y,
                        Some(p.handle.clone()),
                    ));
                }
            }
        }
        for f in self.db.families.values() {
            if let Some(m) = self.db.family_event(f, "Marriage") {
                if m.date.modifier == DateMod::Exact && m.date.start.m > 0 && m.date.start.d > 0 {
                    by_month.entry(m.date.start.m).or_default().push((
                        m.date.start.d,
                        format!("{} {} Hochzeitstag", ic::HEART, self.db.family_label(f)),
                        m.date.start.y,
                        f.father.clone().or(f.mother.clone()),
                    ));
                }
            }
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (m, mut items) in by_month {
                    items.sort_by_key(|i| i.0);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(crate::date::MONTHS_DE[(m - 1) as usize])
                            .font(semibold(15.0))
                            .color(LINE_PURPLE),
                    );
                    for (i, (d, text, y, h)) in items.iter().enumerate() {
                        let r = widgets::list_row(
                            ui,
                            false,
                            i % 2 == 1,
                            None,
                            &format!("{d:>2}.  {text}"),
                            "",
                            &format!("seit {y}"),
                        );
                        if r.clicked() {
                            if let Some(h) = h {
                                self.select_person(h);
                            }
                        }
                    }
                }
            });
    }

    pub fn plausibility_issues(&self) -> Vec<(Handle, String)> {
        let mut out = vec![];
        for p in self.db.people.values() {
            let b = self.db.birth_year(p);
            let d = self.db.death_year(p);
            if let (Some(b), Some(d)) = (b, d) {
                if d < b {
                    out.push((p.handle.clone(), crate::tf!("Tod ({}) vor der Geburt ({})", d, b)));
                } else if d - b > 110 {
                    out.push((
                        p.handle.clone(),
                        crate::tf!("Sehr hohes Alter: {} Jahre", d - b),
                    ));
                }
            }
            if p.name.first.trim().is_empty() {
                out.push((p.handle.clone(), crate::i18n::tr("Vorname fehlt").into()));
            }
            if p.gender == Gender::Unknown {
                out.push((p.handle.clone(), crate::i18n::tr("Geschlecht unbekannt").into()));
            }
            if b.is_none() {
                out.push((p.handle.clone(), crate::i18n::tr("Kein Geburtsdatum").into()));
            }
            let (f, m) = self.db.parents(&p.handle);
            for (role, par) in [("Vater", f), ("Mutter", m)] {
                if let (Some(par), Some(cb)) = (par, b) {
                    if let Some(pp) = self.db.people.get(&par) {
                        if let Some(pb) = self.db.birth_year(pp) {
                            let age = cb - pb;
                            if age < 13 {
                                out.push((
                                    p.handle.clone(),
                                    crate::tf!("{} bei Geburt erst {} Jahre alt", role, age),
                                ));
                            } else if age > 70 && role == "Mutter" || age > 90 {
                                out.push((
                                    p.handle.clone(),
                                    crate::tf!("{} bei Geburt schon {} Jahre alt", role, age),
                                ));
                            }
                        }
                        if let Some(pd) = self.db.death_year(pp) {
                            if cb > pd + 1 {
                                out.push((
                                    p.handle.clone(),
                                    crate::tf!("Geboren {}, {} Jahre nach dem Tod von {}", cb, cb - pd, role),
                                ));
                            }
                        }
                    }
                }
            }
        }
        out
    }

    pub fn view_plausibility(&mut self, ui: &mut Ui) {
        let issues = self.plausibility_issues();
        widgets::view_title(
            ui,
            "Plausibilitätsprüfung",
            &crate::tf!("{} Hinweise gefunden", issues.len()),
        );
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, (h, msg)) in issues.iter().enumerate() {
                    let serious = msg.contains("vor der Geburt")
                        || msg.contains("nach dem Tod")
                        || msg.contains("erst");
                    let r = widgets::list_row(
                        ui,
                        self.selected_person().as_ref() == Some(h),
                        i % 2 == 1,
                        Some((
                            if serious { ic::WARNING } else { ic::INFO },
                            if serious { ORANGE } else { ACCENT },
                        )),
                        &self.db.name_of(h),
                        msg,
                        "",
                    );
                    if r.clicked() {
                        self.select_person(h);
                    }
                }
                if issues.is_empty() {
                    ui.label(
                        RichText::new(format!("{} {}", ic::CHECK_CIRCLE, crate::i18n::tr("Alles plausibel!")))
                            .color(GREEN)
                            .size(15.0),
                    );
                }
            });
    }
}
