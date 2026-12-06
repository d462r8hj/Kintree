//! Import/export and the Gramps Web connection.

use crate::app::KintreeApp;
use crate::theme::*;
use crate::ui::widgets::{self, card, panel_frame};
use egui::{RichText, Ui};
use egui_phosphor::regular as ic;

impl KintreeApp {
    pub fn view_export(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            widgets::view_title(ui, "Import & Export", crate::i18n::tr("Dateiformate, die Gramps und Gramps Web direkt verstehen"));
            let w = ui.available_width().min(760.0);
            ui.set_max_width(w);
            card(ui, ic::FILE_ARROW_UP, ACCENT, crate::i18n::tr("Exportieren"), None, |ui| {
                ui.label(RichText::new(crate::i18n::tr("Gramps XML (.gramps) ist das Originalformat von Gramps und Gramps Web – es enthält alle Daten. GEDCOM (.ged) ist das Austauschformat für fast alle anderen Stammbaum-Programme.")).color(TEXT_2).size(12.0));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if widgets::pill(ui, &format!("{} {}", ic::FILE_ZIP, crate::i18n::tr("Gramps XML (.gramps)")), true).clicked() {
                        self.export("gramps");
                    }
                    if widgets::pill(ui, &format!("{} {}", ic::FILE_TEXT, crate::i18n::tr("GEDCOM 5.5.1 (.ged)")), false).clicked() {
                        self.export("ged");
                    }
                    if widgets::pill(ui, &format!("{} {}", ic::FILE_CODE, crate::i18n::tr("Gramps XML unkomprimiert")), false).clicked() {
                        self.export("xml");
                    }
                    if widgets::pill(ui, &format!("{} {}", ic::PACKAGE, crate::i18n::tr("Gramps-Paket (.gpkg)")), false).clicked() {
                        self.export("gpkg");
                    }
                    if widgets::pill(ui, &format!("{} {}", ic::GLOBE, crate::i18n::tr("Familien-Website (HTML)")), false).on_hover_text(crate::i18n::tr("Eine Webseite mit Namensverzeichnis und allen Personen – lebende Personen werden geschützt")).clicked() {
                        self.export_website();
                    }
                    if widgets::pill(ui, &format!("{} {}", ic::TABLE, crate::i18n::tr("CSV-Tabelle")), false).clicked() {
                        self.export("csv");
                    }
                });
                ui.add_space(6.0);
                ui.label(RichText::new(crate::i18n::tr("Optionen für die Weitergabe")).size(11.0).color(TEXT_2));
                ui.checkbox(&mut self.exp_private, crate::i18n::tr("Als privat markierte Einträge weglassen"));
                ui.checkbox(&mut self.exp_living, crate::i18n::tr("Lebende Personen schützen (Vorname „Lebend“, keine Daten)"));
            });
            ui.add_space(10.0);
            card(ui, ic::FILE_ARROW_DOWN, GREEN, crate::i18n::tr("Importieren"), None, |ui| {
                ui.label(RichText::new(crate::i18n::tr("Öffnet .gramps (auch aus Gramps Web exportiert), Gramps-XML und GEDCOM-Dateien. Der aktuelle Stammbaum wird ersetzt (⌘Z holt ihn zurück).")).color(TEXT_2).size(12.0));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if widgets::pill(ui, &format!("{} {}", ic::FOLDER_OPEN, crate::i18n::tr("Datei öffnen …")), true).clicked() {
                        let ctx = ui.ctx().clone();
                        self.open_dialog(&ctx);
                    }
                    if widgets::pill(ui, &format!("{} {}", ic::SPARKLE, crate::i18n::tr("Beispielfamilie laden")), false).clicked() {
                        self.load_sample();
                    }
                    if widgets::pill(ui, &format!("{} {}", ic::FILE_PLUS, crate::i18n::tr("Neuer, leerer Stammbaum")), false).clicked() {
                        self.confirm_new = true;
                    }
                });
            });
            ui.add_space(10.0);
            panel_frame().show(ui, |ui| {
                ui.set_width(w - 24.0);
                ui.label(RichText::new(crate::i18n::tr("Was übertragen wird")).font(semibold(13.0)));
                for line in [
                    "Personen mit allen Namen, Geschlecht, Ereignissen, Attributen, Notizen, Quellen, Medien-Verweisen und Markierungen",
                    "Familien mit Beziehungsart, Kindern (inkl. Adoptiv-/Stiefverhältnis) und Familienereignissen",
                    "Orte mit Hierarchie (Stadt → Land) und Koordinaten, Quellen mit Archiven und Zitaten",
                    "Kennungen (I0001 …) und interne Gramps-Handles bleiben erhalten, damit Gramps Web dieselben Datensätze wiedererkennt",
                ] {
                    ui.label(RichText::new(format!("{}  {line}", ic::CHECK)).size(12.0).color(TEXT_2));
                }
            });
        });
    }

    pub fn view_grampsweb(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            widgets::view_title(ui, "Gramps Web", crate::i18n::tr("Mit einem eigenen Gramps-Web-Server abgleichen"));
            let w = ui.available_width().min(640.0);
            ui.set_max_width(w);
            card(ui, ic::CLOUD, ACCENT, crate::i18n::tr("Server"), None, |ui| {
                let fw = ui.available_width();
                widgets::text_field(ui, crate::i18n::tr("Adresse"), &mut self.gw.settings.url, fw);
                if self.gw.token.is_none() {
                    let hw = ((fw - 8.0) / 2.0).floor();
                    ui.horizontal(|ui| {
                        widgets::text_field(ui, crate::i18n::tr("Benutzername"), &mut self.gw.settings.user, hw);
                        ui.vertical(|ui| {
                            ui.set_width(hw);
                            widgets::field_label(ui, crate::i18n::tr("Passwort"));
                            ui.add(egui::TextEdit::singleline(&mut self.gw.password).password(true).desired_width(hw).margin(egui::Margin::symmetric(6, 3)));
                        });
                    });
                    ui.add_space(4.0);
                    let ready = !self.gw.settings.url.trim().is_empty() && !self.gw.settings.user.trim().is_empty() && !self.gw.password.is_empty() && !self.gw.busy;
                    ui.add_enabled_ui(ready, |ui| {
                        if widgets::pill(ui, &format!("{} {}", ic::SIGN_IN, crate::i18n::tr("Anmelden")), true).clicked() {
                            self.gw.login(&ctx);
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(crate::tf!("{} Angemeldet als {}", ic::CHECK_CIRCLE, self.gw.logged_in_as)).color(GREEN));
                        if ui.button(crate::i18n::tr("Abmelden")).clicked() {
                            self.gw.logout();
                        }
                    });
                }
            });
            ui.add_space(10.0);
            let logged = self.gw.token.is_some();
            card(ui, ic::ARROWS_CLOCKWISE, GREEN, crate::i18n::tr("Abgleich"), None, |ui| {
                ui.add_enabled_ui(logged && !self.gw.busy, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if widgets::pill(ui, &format!("{} {}", ic::CLOUD_ARROW_DOWN, crate::i18n::tr("Vom Server laden")), true).clicked() {
                            self.gw.download(&ctx, false);
                        }
                        if widgets::pill(ui, &format!("{} {}", ic::CLOUD_ARROW_UP, crate::i18n::tr("Auf Server hochladen")), false).clicked() {
                            let bytes = crate::gramps_xml::export_gz(&self.db);
                            self.gw.upload(&ctx, bytes);
                        }
                    });
                });
                ui.label(RichText::new(crate::i18n::tr("Laden ersetzt den Stammbaum hier durch den des Servers. Hochladen importiert diesen Stammbaum in den Server-Stammbaum (Gramps fügt Datensätze hinzu – für einen sauberen Abgleich einen leeren Server-Stammbaum verwenden).")).size(11.5).color(TEXT_2));
                if self.gw.busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(crate::i18n::tr("Bitte warten …")).color(TEXT_2));
                    });
                }
            });
            ui.add_space(10.0);
            if !self.gw.log.is_empty() {
                panel_frame().show(ui, |ui| {
                    ui.set_width(w - 24.0);
                    ui.label(RichText::new(crate::i18n::tr("Protokoll")).font(semibold(13.0)));
                    for (ok, l) in self.gw.log.iter().rev().take(12) {
                        ui.label(RichText::new(format!("{} {l}", if *ok { ic::DOT_OUTLINE } else { ic::WARNING })).size(12.0).color(if *ok { TEXT_2 } else { RED }));
                    }
                });
                ui.add_space(10.0);
            }
            panel_frame().show(ui, |ui| {
                ui.set_width(w - 24.0);
                ui.label(RichText::new(crate::i18n::tr("Hinweise")).font(semibold(13.0)));
                ui.label(RichText::new(crate::i18n::tr("• Benötigt wird ein Konto mit Bearbeitungsrechten („Editor“ oder höher) für das Hochladen.")).size(12.0).color(TEXT_2));
                ui.label(RichText::new(crate::i18n::tr("• In der Browser-Version muss der Server diese Seite zulassen (Einstellung CORS_ORIGINS in Gramps Web).")).size(12.0).color(TEXT_2));
                ui.label(RichText::new(crate::i18n::tr("• Das Passwort wird nicht gespeichert, nur Adresse und Benutzername.")).size(12.0).color(TEXT_2));
            });
        });
    }
}
