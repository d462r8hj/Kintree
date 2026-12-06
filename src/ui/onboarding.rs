//! First-run onboarding: explore the demo family, open a file, or create the
//! first people and their relationships step by step.

use crate::app::{KintreeApp, Mode, View};
use crate::date::Date;
use crate::model::*;
use crate::theme::*;
use crate::ui::widgets;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, RichText, Sense, Stroke, Ui};
use egui_phosphor::regular as ic;

#[derive(Clone, Default)]
pub struct Draft {
    pub first: String,
    pub last: String,
    pub gender: usize, // 0 unknown, 1 male, 2 female
    pub birth: String,
    pub place: String,
}

impl Draft {
    fn gender(&self) -> Gender {
        match self.gender {
            1 => Gender::Male,
            2 => Gender::Female,
            _ => Gender::Unknown,
        }
    }
    fn is_empty(&self) -> bool {
        self.first.trim().is_empty() && self.last.trim().is_empty()
    }
}

#[derive(Clone, Default)]
pub struct Onboarding {
    pub step: usize,
    pub me: Draft,
    pub father: Draft,
    pub mother: Draft,
    pub partner: Draft,
    pub children: Vec<Draft>,
    pub created: Option<(usize, usize)>,
}

const STEPS: usize = 5; // welcome, you, parents, partner & children, done

fn step_dots(ui: &mut Ui, step: usize) {
    ui.horizontal(|ui| {
        let w = STEPS as f32 * 16.0;
        ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
        for i in 0..STEPS {
            let (r, _) = ui.allocate_exact_size(vec2(16.0, 10.0), Sense::hover());
            let c = if i == step { ACCENT } else if i < step { widgets::lighten(ACCENT, 0.5) } else { Color32::from_black_alpha(30) };
            ui.painter().circle_filled(r.center(), if i == step { 4.0 } else { 3.0 }, c);
        }
    });
}

/// Large choice card on the welcome page.
fn choice(ui: &mut Ui, icon: &str, color: Color32, title: &str, text: &str, w: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 74.0), Sense::click());
    let p = ui.painter();
    let bg = if resp.hovered() { Color32::from_rgb(0xf4, 0xf7, 0xfc) } else { Color32::WHITE };
    p.rect(rect, CornerRadius::same(12), bg, Stroke::new(1.0, if resp.hovered() { widgets::lighten(ACCENT, 0.4) } else { Color32::from_black_alpha(18) }), egui::StrokeKind::Inside);
    let badge = Rect::from_min_size(rect.min + vec2(14.0, 17.0), vec2(40.0, 40.0));
    p.rect_filled(badge, CornerRadius::same(10), color);
    p.text(badge.center(), Align2::CENTER_CENTER, icon, regular(22.0), Color32::WHITE);
    let tx = badge.max.x + 14.0;
    p.text(pos2(tx, rect.min.y + 20.0), Align2::LEFT_TOP, title, semibold(14.0), TEXT);
    let g = p.layout(text.to_string(), regular(12.0), TEXT_2, rect.max.x - tx - 36.0);
    p.galley(pos2(tx, rect.min.y + 39.0), g, TEXT_2);
    p.text(pos2(rect.max.x - 16.0, rect.center().y), Align2::RIGHT_CENTER, ic::CARET_RIGHT, regular(15.0), TEXT_3);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn person_form(ui: &mut Ui, d: &mut Draft, id: &str, w: f32, with_gender: bool, last_label: &str) {
    let fw = ((w - 8.0) / 2.0).floor();
    ui.horizontal(|ui| {
        widgets::text_field(ui, crate::i18n::tr("Vorname(n)"), &mut d.first, fw);
        widgets::text_field(ui, last_label, &mut d.last, fw);
    });
    ui.horizontal(|ui| {
        widgets::text_field(ui, crate::i18n::tr("Geboren (z. B. 12.03.1950 oder 1950)"), &mut d.birth, fw);
        widgets::text_field(ui, crate::i18n::tr("Geburtsort"), &mut d.place, fw);
    });
    if with_gender {
        ui.horizontal(|ui| {
            widgets::field_label(ui, crate::i18n::tr("Geschlecht"));
            let _ = id;
            widgets::segmented(ui, &mut d.gender, &[crate::i18n::tr("Unbekannt"), crate::i18n::tr("Männlich"), crate::i18n::tr("Weiblich")]);
        });
    }
}

impl KintreeApp {
    pub fn start_onboarding(&mut self) {
        self.onboarding = Some(Onboarding::default());
    }

    pub fn onboarding_ui(&mut self, ctx: &egui::Context) {
        let Some(mut ob) = self.onboarding.take() else { return };
        let mut close = false;
        let screen = ctx.content_rect();
        let w = (screen.width() - 48.0).clamp(280.0, 560.0);
        egui::Modal::new(egui::Id::new("onboarding")).show(ctx, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 8.0;
            match ob.step {
                0 => {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        widgets::language_switch(ui);
                    });
                    ui.vertical_centered(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(r, CornerRadius::same(15), TEAL);
                        p.text(r.center(), Align2::CENTER_CENTER, ic::TREE_STRUCTURE, regular(34.0), Color32::WHITE);
                        ui.label(RichText::new(crate::i18n::tr("Willkommen bei Kintree")).font(semibold(22.0)));
                        ui.label(RichText::new(crate::i18n::tr("Erforsche deine Familiengeschichte – kompatibel mit Gramps und Gramps Web.")).color(TEXT_2));
                    });
                    ui.add_space(8.0);
                    if choice(ui, ic::SPARKLE, ORANGE, crate::i18n::tr("Beispielfamilie erkunden"), crate::i18n::tr("Eine erfundene Familie über sieben Generationen – ideal zum Ausprobieren."), w).clicked() {
                        self.load_sample();
                        self.mode = Mode::Edit;
                        self.go(View::Tree);
                        self.notify(crate::i18n::tr("Klicke auf eine Person, um sie zu bearbeiten – Doppelklick stellt sie in die Mitte."), true);
                        close = true;
                    }
                    if choice(ui, ic::USER_PLUS, ACCENT, crate::i18n::tr("Eigenen Stammbaum beginnen"), crate::i18n::tr("Schritt für Schritt: du, deine Eltern, Partner und Kinder."), w).clicked() {
                        ob.step = 1;
                    }
                    if choice(ui, ic::FOLDER_OPEN, GREEN, crate::i18n::tr("Stammbaum öffnen"), crate::i18n::tr("Gramps (.gramps, .gpkg) oder GEDCOM (.ged) aus einem anderen Programm."), w).clicked() {
                        self.open_dialog(ctx);
                        close = true;
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.link(format!("{} {}", ic::CLOUD, crate::i18n::tr("Mit Gramps Web verbinden"))).clicked() {
                            self.mode = Mode::Publish;
                            self.go(View::GrampsWeb);
                            close = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(crate::i18n::tr("Später")).clicked() {
                                close = true;
                            }
                        });
                    });
                }
                1 => {
                    ui.label(RichText::new(crate::i18n::tr("Wer steht im Mittelpunkt?")).font(semibold(20.0)));
                    ui.label(RichText::new(crate::i18n::tr("Meist bist du das selbst. Von dieser Person aus wächst der Baum.")).color(TEXT_2));
                    person_form(ui, &mut ob.me, "me", w, true, "Nachname");
                }
                2 => {
                    ui.label(RichText::new(crate::i18n::tr("Deine Eltern")).font(semibold(20.0)));
                    ui.label(RichText::new(crate::i18n::tr("Optional – lass Felder leer, wenn du sie noch nicht kennst.")).color(TEXT_2));
                    if ob.father.last.is_empty() && !ob.me.last.is_empty() {
                        ob.father.last = ob.me.last.clone();
                    }
                    ui.label(RichText::new(format!("{} {}", ic::GENDER_MALE, crate::i18n::tr("Vater"))).font(semibold(13.0)).color(MALE));
                    person_form(ui, &mut ob.father, "father", w, false, "Nachname");
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("{} {}", ic::GENDER_FEMALE, crate::i18n::tr("Mutter"))).font(semibold(13.0)).color(FEMALE));
                    person_form(ui, &mut ob.mother, "mother", w, false, "Geburtsname");
                }
                3 => {
                    ui.label(RichText::new(crate::i18n::tr("Partner & Kinder")).font(semibold(20.0)));
                    ui.label(RichText::new(crate::i18n::tr("Auch optional. Weitere Angehörige fügst du später im Baum hinzu.")).color(TEXT_2));
                    ui.label(RichText::new(format!("{} {}", ic::HEART, crate::i18n::tr("Partner(in)"))).font(semibold(13.0)).color(PINK));
                    person_form(ui, &mut ob.partner, "partner", w, false, "Nachname");
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("{} {}", ic::BABY, crate::i18n::tr("Kinder"))).font(semibold(13.0)).color(ORANGE));
                    let fw = ((w - 8.0) / 2.0).floor();
                    let mut remove = None;
                    for (i, c) in ob.children.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            widgets::text_field(ui, crate::i18n::tr("Vorname"), &mut c.first, fw - 14.0);
                            widgets::text_field(ui, crate::i18n::tr("Geboren"), &mut c.birth, fw - 14.0);
                            if ui.add(egui::Button::new(RichText::new(ic::TRASH).color(RED)).frame(false)).clicked() {
                                remove = Some(i);
                            }
                        });
                        widgets::segmented(ui, &mut c.gender, &[crate::i18n::tr("Unbekannt"), crate::i18n::tr("Sohn"), crate::i18n::tr("Tochter")]);
                    }
                    if let Some(i) = remove {
                        ob.children.remove(i);
                    }
                    if ui.add(egui::Button::new(RichText::new(format!("{} {}", ic::PLUS_CIRCLE, crate::i18n::tr("Kind hinzufügen"))).color(ACCENT)).frame(false)).clicked() {
                        ob.children.push(Draft::default());
                    }
                }
                _ => {
                    let (np, nf) = ob.created.unwrap_or((0, 0));
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(ic::CHECK_CIRCLE).size(44.0).color(GREEN));
                        ui.label(RichText::new(crate::i18n::tr("Dein Stammbaum ist angelegt")).font(semibold(20.0)));
                        ui.label(RichText::new(crate::tf!("{} Personen und {} Familien. So geht es weiter:", np, nf)).color(TEXT_2));
                    });
                    ui.add_space(4.0);
                    for (icon, t) in [
                        (ic::CURSOR_CLICK, "Klick auf eine Person zeigt rechts alle Angaben zum Bearbeiten."),
                        (ic::USER_PLUS, "„Vater“, „Mutter“, „Partner“ und „Kind“ im Inspektor fügen Angehörige hinzu."),
                        (ic::FLOPPY_DISK, "Mit ⌘S sicherst du als .gramps – das versteht auch Gramps Web."),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(icon).size(16.0).color(ACCENT));
                            ui.label(RichText::new(t).size(12.5));
                        });
                    }
                }
            }
            // footer navigation for the guided steps
            if ob.step >= 1 {
                ui.add_space(8.0);
                step_dots(ui, ob.step);
                ui.horizontal(|ui| {
                    if ob.step < 4 && ui.button(format!("{} {}", ic::CARET_LEFT, crate::i18n::tr("Zurück"))).clicked() {
                        ob.step -= 1;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        match ob.step {
                            1 => {
                                let ok = !ob.me.is_empty();
                                ui.add_enabled_ui(ok, |ui| {
                                    if widgets::pill(ui, crate::i18n::tr("Weiter"), true).clicked() {
                                        ob.step = 2;
                                    }
                                });
                                if !ok {
                                    ui.label(RichText::new(crate::i18n::tr("Bitte einen Namen eintragen")).size(11.5).color(TEXT_3));
                                }
                            }
                            2 => {
                                if widgets::pill(ui, crate::i18n::tr("Weiter"), true).clicked() {
                                    ob.step = 3;
                                }
                            }
                            3 => {
                                if widgets::pill(ui, &format!("{} {}", ic::TREE_STRUCTURE, crate::i18n::tr("Stammbaum anlegen")), true).clicked() {
                                    ob.created = Some(self.create_from_onboarding(&ob));
                                    ob.step = 4;
                                }
                            }
                            _ => {
                                if widgets::pill(ui, crate::i18n::tr("Zum Stammbaum"), true).clicked() {
                                    close = true;
                                }
                            }
                        }
                    });
                });
                if ob.step == 3 {
                    ui.label(RichText::new(crate::i18n::tr("Der bisher geöffnete Stammbaum wird ersetzt (⌘Z holt ihn zurück).")).size(11.0).color(TEXT_3));
                }
            }
        });
        self.onboarded = true;
        if !close {
            self.onboarding = Some(ob);
        }
    }

    /// Creates the people and relationships entered in the onboarding.
    fn create_from_onboarding(&mut self, ob: &Onboarding) -> (usize, usize) {
        let old = std::mem::take(&mut self.db);
        self.undo.push(old);
        self.redo.clear();
        let add = |app: &mut Self, d: &Draft, g: Gender| -> Option<Handle> {
            if d.is_empty() {
                return None;
            }
            let h = app.db.add_person(d.first.trim(), d.last.trim(), g);
            if !d.birth.trim().is_empty() || !d.place.trim().is_empty() {
                let place = app.db.place_by_title_or_new(&d.place);
                app.db.add_person_event(&h, "Birth", Date::parse(&d.birth), place);
            }
            Some(h)
        };
        let me = add(self, &ob.me, ob.me.gender()).unwrap_or_else(|| self.db.add_person("", "", Gender::Unknown));
        let father = add(self, &ob.father, Gender::Male);
        let mother = add(self, &ob.mother, Gender::Female);
        if father.is_some() || mother.is_some() {
            let f = self.db.add_family(father, mother);
            self.db.add_child(&f, &me);
        }
        let partner_g = match ob.me.gender() {
            Gender::Male => Gender::Female,
            Gender::Female => Gender::Male,
            Gender::Unknown => Gender::Unknown,
        };
        let partner = add(self, &ob.partner, partner_g);
        let kids: Vec<&Draft> = ob.children.iter().filter(|c| !c.first.trim().is_empty()).collect();
        if partner.is_some() || !kids.is_empty() {
            let fam = if ob.me.gender() == Gender::Female {
                self.db.add_family(partner.clone(), Some(me.clone()))
            } else {
                self.db.add_family(Some(me.clone()), partner.clone())
            };
            let child_last = if ob.me.gender() == Gender::Female && !ob.partner.last.trim().is_empty() { ob.partner.last.clone() } else { ob.me.last.clone() };
            for c in kids {
                let mut d = c.clone();
                d.last = child_last.clone();
                if let Some(ch) = add(self, &d, d.gender()) {
                    self.db.add_child(&fam, &ch);
                }
            }
        }
        self.db.header.home_person = Some(me.clone());
        self.file_name = if ob.me.last.trim().is_empty() { crate::i18n::tr("Mein Stammbaum").into() } else { crate::tf!("Familie {}", ob.me.last.trim()) };
        self.dirty = true;
        self.reset_focus();
        self.mode = Mode::Edit;
        self.go(View::Tree);
        self.tree.zoom = 0.9;
        (self.db.people.len(), self.db.families.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn creates_family() {
        let ctx = egui::Context::default();
        let mut app = KintreeApp::new_with(&ctx, None);
        let d = |f: &str, l: &str, b: &str| Draft { first: f.into(), last: l.into(), birth: b.into(), ..Default::default() };
        let mut ob = Onboarding::default();
        ob.me = d("Anna", "Keller", "12.03.1980");
        ob.me.gender = 2;
        ob.me.place = crate::i18n::tr("Köln, Deutschland").into();
        ob.father = d("Hans", "Keller", "1950");
        ob.mother = d("Eva", "Roth", "");
        ob.partner = d("Max", "Sommer", "1979");
        let mut k = d("Lina", "", "2010");
        k.gender = 2;
        ob.children = vec![k];
        let (np, nf) = app.create_from_onboarding(&ob);
        assert_eq!((np, nf), (5, 2));
        let me = app.db.header.home_person.clone().unwrap();
        assert_eq!(app.db.name_of(&me), "Anna Keller");
        let (f, m) = app.db.parents(&me);
        assert_eq!(app.db.name_of(&f.unwrap()), "Hans Keller");
        assert_eq!(app.db.name_of(&m.unwrap()), "Eva Roth");
        let kids = app.db.children(&me);
        assert_eq!(app.db.name_of(&kids[0]), "Lina Sommer");
        assert_eq!(app.db.birth_year(&app.db.people[&me]), Some(1980));
        assert!(!app.undo.is_empty());
    }
}
