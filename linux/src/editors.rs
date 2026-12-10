//! Edit dialogs: person, event, and the date / place / person fields they use.

use adw::prelude::*;
use serde_json::{json, Value};
use std::rc::Rc;

use crate::core::{call, doc, t, J};
use crate::util::suggest;

/// Dialog with Cancel / confirm in its header bar around a preferences page.
fn form(title: &str, confirm: &str) -> (adw::Dialog, adw::PreferencesPage, gtk::Button) {
    let d = adw::Dialog::builder().title(title).content_width(560).content_height(680).build();
    let header = adw::HeaderBar::builder().show_start_title_buttons(false).show_end_title_buttons(false).build();
    let cancel = gtk::Button::with_label(&t("Abbrechen"));
    let ok = gtk::Button::with_label(confirm);
    ok.add_css_class("suggested-action");
    header.pack_start(&cancel);
    header.pack_end(&ok);
    {
        let d = d.clone();
        cancel.connect_clicked(move |_| {
            d.close();
        });
    }
    let page = adw::PreferencesPage::new();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&page));
    d.set_child(Some(&view));
    d.set_default_widget(Some(&ok));
    (d, page, ok)
}

fn entry(title: &str, value: &str) -> adw::EntryRow {
    adw::EntryRow::builder().title(title).text(value).activates_default(true).build()
}

fn combo(title: &str, options: &[Value], current: &str) -> (adw::ComboRow, Vec<String>) {
    let labels: Vec<String> = options.iter().map(|o| o.s("label")).collect();
    let values: Vec<String> = options.iter().map(|o| o.s("value")).collect();
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let row = adw::ComboRow::builder().title(title).model(&gtk::StringList::new(&refs)).build();
    if let Some(i) = values.iter().position(|v| v == current) {
        row.set_selected(i as u32);
    }
    (row, values)
}

fn chosen(row: &adw::ComboRow, values: &[String], fallback: &str) -> String {
    values.get(row.selected() as usize).cloned().unwrap_or_else(|| fallback.to_string())
}

/// Free-text date; the group's description shows how Kintree reads it ("um 1850", "12.3.1890" …).
pub fn date_row(group: &adw::PreferencesGroup, title: &str, value: &str) -> adw::EntryRow {
    let row = entry(title, value);
    row.set_tooltip_text(Some(&t("z. B. 12.3.1890, um 1850, vor 1900")));
    let (g, title) = (group.clone(), title.to_string());
    let update = move |text: &str| {
        let text = text.trim();
        let desc = if text.is_empty() {
            String::new()
        } else {
            match call("date_parse", json!({ "text": text })) {
                Ok(d) if d["date"].s("modifier") == "Text" => t("Wird als Text gespeichert"),
                Ok(d) => format!("{} → {}", title, d.s("display")),
                Err(_) => String::new(),
            }
        };
        g.set_description(if desc.is_empty() { None } else { Some(&desc) });
    };
    update(value);
    row.connect_changed(move |r| update(&r.text()));
    row
}

/// Place by title, with suggestions from the tree; a new title creates a place.
pub fn place_row(title: &str, value: &str) -> adw::EntryRow {
    let row = entry(title, value);
    row.set_tooltip_text(Some(&t("Ort wählen oder neu eingeben")));
    suggest(
        &row,
        |q| {
            let mut seen = std::collections::HashSet::new();
            doc().list("places", q).iter().map(|p| p.s("label")).filter(|l| !l.is_empty() && seen.insert(l.clone())).take(10).map(|l| (l.clone(), l)).collect()
        },
        |_, _| {},
    );
    row
}

/// Pick a person by name (tools); `chosen` gets the handle (None when the field is cleared).
pub fn person_entry(placeholder: &str, chosen: impl Fn(Option<String>) + 'static) -> gtk::SearchEntry {
    let e = gtk::SearchEntry::builder().placeholder_text(placeholder).hexpand(true).build();
    e.update_property(&[gtk::accessible::Property::Label(placeholder)]);
    let chosen = Rc::new(chosen);
    {
        let c = chosen.clone();
        e.connect_search_changed(move |e| {
            if e.text().trim().is_empty() {
                c(None);
            }
        });
    }
    suggest(
        &e,
        |q| doc().list("people", q).iter().take(12).map(|p| (p.s("handle"), format!("{} {}", p.s("name"), p.s("lifespan")).trim().to_string())).collect(),
        move |handle, _| chosen(Some(handle.to_string())),
    );
    e
}

fn place_handle(title: &str) -> Value {
    if title.is_empty() {
        return Value::Null;
    }
    call("place_find_or_add", json!({ "title": title })).unwrap_or(Value::Null)
}

fn parsed_date(text: &str) -> Value {
    call("date_parse", json!({ "text": text })).map(|d| d["date"].clone()).unwrap_or(Value::Null)
}

/// Edit names, gender, privacy and – for convenience – birth and death of a person.
pub fn edit_person(parent: &impl IsA<gtk::Widget>, handle: &str) {
    let Some(detail) = doc().person(handle) else { return };
    let p = detail["person"].clone();
    let name = p["name"].clone();
    let surnames = name.a("surnames");
    let primary = surnames.iter().find(|s| s.b("primary")).or(surnames.first()).cloned().unwrap_or(Value::Null);

    let (d, page, ok) = form(&t("Person bearbeiten"), &t("Speichern"));
    let names = adw::PreferencesGroup::builder().title(t("Name")).build();
    let first = entry(&t("Vornamen"), &name.s("first"));
    let call_name = entry(&t("Rufname"), &name.s("call"));
    let prefix = entry(&t("Präfix"), &primary.s("prefix"));
    let surname = entry(&t("Nachname"), &primary.s("value"));
    let title = entry(&t("Titel"), &name.s("title"));
    let suffix = entry(&t("Namenszusatz"), &name.s("suffix"));
    let nick = entry(&t("Spitzname"), &name.s("nick"));
    for r in [&first, &call_name, &prefix, &surname, &title, &suffix, &nick] {
        names.add(r);
    }
    let code = match p.s("gender").as_str() {
        "Male" => "M",
        "Female" => "F",
        _ => "U",
    };
    let (gender, genders) = combo(&t("Geschlecht"), &doc().types("genders"), code);
    names.add(&gender);
    page.add(&names);

    let ev = |kind: &str| detail.a("events").into_iter().find(|e| e.s("type") == kind && matches!(e.s("role").as_str(), "Primary" | ""));
    let (birth, death) = (ev("Birth"), ev("Death"));
    let vital = |title: &str, date: &str, place: &str, e: &Option<Value>| {
        let g = adw::PreferencesGroup::builder().title(title).build();
        let dr = date_row(&g, date, &e.as_ref().map(|e| e["date"].s("edit")).unwrap_or_default());
        let pr = place_row(place, &e.as_ref().map(|e| e.s("place_title")).unwrap_or_default());
        g.add(&dr);
        g.add(&pr);
        page.add(&g);
        (dr, pr)
    };
    let (birth_date, birth_place) = vital(&t("Geburt"), &t("Geboren am"), &t("Geburtsort"), &birth);
    let (death_date, death_place) = vital(&t("Tod"), &t("Gestorben am"), &t("Sterbeort"), &death);

    let more = adw::PreferencesGroup::new();
    let private = adw::SwitchRow::builder().title(t("Privat")).subtitle(t("Wird beim Export ausgelassen")).active(p.b("private")).build();
    more.add(&private);
    page.add(&more);

    let handle = handle.to_string();
    let focus = first.clone();
    {
        let d = d.clone();
        ok.connect_clicked(move |_| {
            let mut p = p.clone();
            let n = &mut p["name"];
            n["first"] = json!(first.text().trim());
            n["call"] = json!(call_name.text().trim());
            n["title"] = json!(title.text().trim());
            n["suffix"] = json!(suffix.text().trim());
            n["nick"] = json!(nick.text().trim());
            let sn = surname.text().trim().to_string();
            let px = prefix.text().trim().to_string();
            let mut list = n.a("surnames");
            if let Some(i) = list.iter().position(|s| s.b("primary")).or(if list.is_empty() { None } else { Some(0) }) {
                list[i]["value"] = json!(sn);
                list[i]["prefix"] = json!(px);
            } else if !sn.is_empty() {
                list.push(json!({ "value": sn, "prefix": px, "primary": true, "derivation": "", "connector": "" }));
            }
            n["surnames"] = Value::Array(list);
            p["gender"] = json!(match chosen(&gender, &genders, "U").as_str() {
                "M" => "Male",
                "F" => "Female",
                _ => "Unknown",
            });
            p["private"] = json!(private.is_active());
            doc().run("update", json!({ "kind": "people", "object": p }));
            save_vital(&handle, "Birth", &birth, &birth_date.text(), &birth_place.text());
            save_vital(&handle, "Death", &death, &death_date.text(), &death_place.text());
            d.close();
        });
    }
    d.present(Some(parent));
    focus.grab_focus();
}

/// Create, change or leave the birth / death event from the quick fields.
fn save_vital(person: &str, kind: &str, existing: &Option<Value>, date: &str, place: &str) {
    let (date, place) = (date.trim(), place.trim());
    let Some(e) = existing else {
        if !date.is_empty() || !place.is_empty() {
            doc().run("event_add", json!({ "owner": person, "type": kind, "date": date, "place": place }));
        }
        return;
    };
    if e["date"].s("edit") == date && e.s("place_title") == place {
        return;
    }
    let mut obj = e["object"].clone();
    obj["date"] = parsed_date(date);
    obj["place"] = place_handle(place);
    doc().run("update", json!({ "kind": "events", "object": obj }));
}

fn event_types(family: bool, keep: &str) -> Vec<Value> {
    doc().types("events").into_iter().filter(|t| t.b("family") == family || t.s("value") == keep).collect()
}

/// Edit one event (type, date, place, description, cause, private).
pub fn edit_event(parent: &impl IsA<gtk::Widget>, ev: &Value, family: bool) {
    let obj = ev["object"].clone();
    let (d, page, ok) = form(&t("Ereignis bearbeiten"), &t("Speichern"));
    let g = adw::PreferencesGroup::new();
    let (kind, kinds) = combo(&t("Art"), &event_types(family, &obj.s("etype")), &obj.s("etype"));
    g.add(&kind);
    let date = date_row(&g, &t("Datum"), &ev["date"].s("edit"));
    let place = place_row(&t("Ort"), &ev.s("place_title"));
    let desc = entry(&t("Beschreibung"), &obj.s("description"));
    let cause = entry(&t("Ursache"), &obj.s("cause"));
    for r in [&date, &place, &desc, &cause] {
        g.add(r);
    }
    let private = adw::SwitchRow::builder().title(t("Privat")).active(obj.b("private")).build();
    g.add(&private);
    page.add(&g);
    let focus = date.clone();
    {
        let d = d.clone();
        ok.connect_clicked(move |_| {
            let mut o = obj.clone();
            o["etype"] = json!(chosen(&kind, &kinds, &obj.s("etype")));
            o["date"] = parsed_date(date.text().trim());
            o["place"] = place_handle(place.text().trim());
            o["description"] = json!(desc.text().trim());
            o["cause"] = json!(cause.text().trim());
            o["private"] = json!(private.is_active());
            doc().run("update", json!({ "kind": "events", "object": o }));
            d.close();
        });
    }
    d.present(Some(parent));
    focus.grab_focus();
}

/// New event for a person or family.
pub fn add_event(parent: &impl IsA<gtk::Widget>, owner: &str, family: bool) {
    let (d, page, ok) = form(&t("Ereignis hinzufügen"), &t("Hinzufügen"));
    let g = adw::PreferencesGroup::new();
    let (kind, kinds) = combo(&t("Art"), &event_types(family, ""), if family { "Marriage" } else { "Birth" });
    g.add(&kind);
    let date = date_row(&g, &t("Datum"), "");
    let place = place_row(&t("Ort"), "");
    let desc = entry(&t("Beschreibung"), "");
    for r in [&date, &place, &desc] {
        g.add(r);
    }
    page.add(&g);
    let owner = owner.to_string();
    let focus = date.clone();
    {
        let d = d.clone();
        ok.connect_clicked(move |_| {
            let data = doc().run("event_add", json!({ "owner": owner, "type": chosen(&kind, &kinds, "Birth"), "date": date.text().trim(), "place": place.text().trim() }));
            let text = desc.text().trim().to_string();
            if let Some(data) = data.filter(|_| !text.is_empty()) {
                let mut o = data["object"].clone();
                o["description"] = json!(text);
                doc().run("update", json!({ "kind": "events", "object": o }));
            }
            d.close();
        });
    }
    d.present(Some(parent));
    focus.grab_focus();
}
