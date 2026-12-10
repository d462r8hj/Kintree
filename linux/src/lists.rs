//! Lists (families, events, places, sources, notes, repositories) with a form for the chosen entry,
//! the tools page and the settings page.

use adw::prelude::*;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use crate::core::{call, doc, keys, t, tf, J};
use crate::util::*;
use crate::{editors, Page, Win};

/// (title, singular, icon)
pub fn kind_info(kind: &str) -> (&'static str, &'static str, &'static str) {
    match kind {
        "families" => ("Familien", "Familie", "system-users-symbolic"),
        "events" => ("Ereignisse", "Ereignis", "x-office-calendar-symbolic"),
        "places" => ("Orte", "Ort", "find-location-symbolic"),
        "sources" => ("Quellen", "Quelle", "folder-documents-symbolic"),
        "notes" => ("Notizen", "Notiz", "text-x-generic-symbolic"),
        _ => ("Archive", "Archiv", "x-office-address-book-symbolic"),
    }
}

type Reader = Box<dyn Fn() -> Value>;

pub struct ListPage {
    w: Rc<Win>,
    kind: String,
    root: adw::ToolbarView,
    title: adw::WindowTitle,
    filter: gtk::SearchEntry,
    list: gtk::ListBox,
    detail: gtk::ScrolledWindow,
    all: RefCell<Vec<(String, String, String)>>,
    shown: RefCell<Vec<String>>,
    selected: RefCell<Option<String>>,
    updating: Cell<bool>,
    read: RefCell<Vec<(String, Reader)>>,
    me: RefCell<Weak<ListPage>>,
}

impl ListPage {
    pub fn new(w: Rc<Win>, kind: &str) -> Rc<Self> {
        let (title_de, singular, _) = kind_info(kind);
        let root = adw::ToolbarView::new();
        let header = adw::HeaderBar::new();
        let title = adw::WindowTitle::new(&t(title_de), "");
        header.set_title_widget(Some(&title));
        let can_add = matches!(kind, "places" | "sources" | "notes" | "repositories");
        let add = icon_button("list-add-symbolic", &format!("{} ({})", tf("{} hinzufügen", &[&t(singular)]), keys("Ctrl+Shift+N")));
        if can_add {
            header.pack_start(&add);
        }
        root.add_top_bar(&header);
        let filter = gtk::SearchEntry::builder().placeholder_text(t("Liste filtern")).margin_start(8).margin_end(8).margin_top(6).build();
        filter.update_property(&[gtk::accessible::Property::Label(&t("Liste filtern"))]);
        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");
        list.update_property(&[gtk::accessible::Property::Label(&t(title_de))]);
        let left = vbox(6);
        left.set_width_request(300);
        left.append(&filter);
        left.append(&gtk::ScrolledWindow::builder().child(&list).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build());
        let detail = gtk::ScrolledWindow::builder().hexpand(true).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
        let body = hbox(0);
        body.append(&left);
        body.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        body.append(&detail);
        root.set_content(Some(&body));
        let page = Rc::new(ListPage {
            w,
            kind: kind.to_string(),
            root,
            title,
            filter,
            list,
            detail,
            all: RefCell::default(),
            shown: RefCell::default(),
            selected: RefCell::default(),
            updating: Cell::new(false),
            read: RefCell::default(),
            me: RefCell::default(),
        });
        *page.me.borrow_mut() = Rc::downgrade(&page);
        {
            let p = Rc::downgrade(&page);
            add.connect_clicked(move |_| {
                if let Some(p) = p.upgrade() {
                    p.add_new();
                }
            });
        }
        {
            let p = Rc::downgrade(&page);
            page.filter.connect_search_changed(move |_| {
                if let Some(p) = p.upgrade() {
                    p.fill();
                }
            });
        }
        {
            let p = Rc::downgrade(&page);
            page.list.connect_row_selected(move |_, row| {
                let (Some(p), Some(row)) = (p.upgrade(), row) else { return };
                if p.updating.get() {
                    return;
                }
                *p.selected.borrow_mut() = p.shown.borrow().get(row.index() as usize).cloned();
                p.show();
            });
        }
        page.refresh();
        page
    }

    fn me(&self) -> Rc<ListPage> {
        self.me.borrow().upgrade().expect("page alive")
    }

    fn can_add(&self) -> bool {
        matches!(self.kind.as_str(), "places" | "sources" | "notes" | "repositories")
    }

    fn label(&self, o: &Value) -> String {
        let l = o.s("label");
        if !l.is_empty() {
            return l;
        }
        match self.kind.as_str() {
            "notes" => t("(leere Notiz)"),
            "families" => t("Familie"),
            _ => o.s("id"),
        }
    }

    fn sub(&self, o: &Value) -> String {
        let d = doc();
        match self.kind.as_str() {
            "places" => dots(&[d.label("places", &o.s("ptype")), o.s("id")]),
            "notes" => dots(&[d.label("notes", &o.s("ntype")), o.s("id")]),
            "sources" => dots(&[o.s("author"), o.s("id")]),
            "families" => dots(&[d.label("family_relations", &o.s("rel_type")), tf("{} Kinder", &[&o.a("children").len()]), o.s("id")]),
            _ => o.s("id"),
        }
    }

    fn fill(&self) {
        let q = self.filter.text().trim().to_lowercase();
        let all = self.all.borrow();
        let shown: Vec<&(String, String, String)> = all.iter().filter(|(_, l, s)| q.is_empty() || l.to_lowercase().contains(&q) || s.to_lowercase().contains(&q)).collect();
        self.updating.set(true);
        clear_list(&self.list);
        let sel = self.selected.borrow().clone();
        let mut pick = None;
        for (h, l, s) in &shown {
            let row = gtk::ListBoxRow::new();
            let b = vbox(1);
            b.set_margin_top(4);
            b.set_margin_bottom(4);
            b.append(&line(l, &["heading"]));
            if !s.is_empty() {
                b.append(&line(s, &["caption", "dim-label"]));
            }
            row.set_child(Some(&b));
            row.update_property(&[gtk::accessible::Property::Label(&if s.is_empty() { l.clone() } else { format!("{l}, {s}") })]);
            self.list.append(&row);
            if sel.as_deref() == Some(h.as_str()) {
                pick = Some(row);
            }
        }
        *self.shown.borrow_mut() = shown.iter().map(|e| e.0.clone()).collect();
        if let Some(r) = pick {
            self.list.select_row(Some(&r));
        }
        self.updating.set(false);
        self.title.set_subtitle(&if q.is_empty() { all.len().to_string() } else { tf("{} von {}", &[&shown.len(), &all.len()]) });
    }

    fn show(&self) {
        self.read.borrow_mut().clear();
        let o = self.selected.borrow().clone().and_then(|h| call("get", json!({ "kind": self.kind, "handle": h })).ok());
        let (title_de, singular, icon) = kind_info(&self.kind);
        let Some(o) = o else {
            *self.selected.borrow_mut() = None;
            let empty = if self.all.borrow().is_empty() {
                empty_state(icon, &tf("Noch keine {}", &[&t(title_de)]), &if self.can_add() { t("Mit + oder Strg+Umschalt+N legst du einen neuen Eintrag an.") } else { t("Einträge entstehen beim Bearbeiten von Personen.") })
            } else {
                empty_state(icon, &tf("{} wählen", &[&t(singular)]), &t("Wähle links einen Eintrag, um ihn anzusehen und zu bearbeiten."))
            };
            self.detail.set_child(Some(&empty));
            return;
        };
        let (scroll, page) = scrolled_column(720);
        let head = label(&self.label(&o), &["title-2"]);
        head.set_accessible_role(gtk::AccessibleRole::Heading);
        page.append(&head);
        page.append(&caption(&o.s("id")));
        let group = adw::PreferencesGroup::new();
        group.set_margin_top(12);
        match self.kind.as_str() {
            "places" => {
                group.add(&self.text_in("name", &t("Name"), &o));
                group.add(&self.choice_in("ptype", &t("Art"), "places", &o));
                group.add(&self.text_in("title", &t("Vollständiger Titel (leer: aus Name und übergeordnetem Ort)"), &o));
                group.add(&self.text_in("lat", &t("Breite"), &o));
                group.add(&self.text_in("long", &t("Länge"), &o));
            }
            "sources" => {
                group.add(&self.text_in("title", &t("Titel"), &o));
                group.add(&self.text_in("author", &t("Autor"), &o));
                group.add(&self.text_in("pubinfo", &t("Veröffentlichung"), &o));
                group.add(&self.text_in("abbrev", &t("Kürzel"), &o));
            }
            "notes" => {
                group.add(&self.choice_in("ntype", &t("Art"), "notes", &o));
            }
            "repositories" => {
                group.add(&self.text_in("name", &t("Name"), &o));
                group.add(&self.text_in("rtype", &t("Art"), &o));
            }
            "events" => {
                group.set_title(&doc().label("events", &o.s("etype")));
                group.add(&self.text_in("description", &t("Beschreibung"), &o));
                group.set_description(Some(&t("Datum, Ort und Art bearbeitest du über „Ereignis bearbeiten“.")));
            }
            "families" => {
                group.add(&self.choice_in("rel_type", &t("Beziehung"), "family_relations", &o));
            }
            _ => {}
        }
        let private = adw::SwitchRow::builder().title(t("Privat")).subtitle(t("Wird beim Export ausgelassen")).active(o.b("private")).build();
        {
            let p = private.clone();
            self.read.borrow_mut().push(("private".into(), Box::new(move || json!(p.is_active()))));
        }
        group.add(&private);
        page.append(&group);
        if self.kind == "notes" {
            let view = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).top_margin(10).bottom_margin(10).left_margin(10).right_margin(10).build();
            view.buffer().set_text(&o.s("text"));
            view.update_property(&[gtk::accessible::Property::Label(&t("Text"))]);
            let frame = gtk::ScrolledWindow::builder().child(&view).min_content_height(240).build();
            frame.add_css_class("card");
            frame.set_margin_top(12);
            page.append(&frame);
            let buf = view.buffer();
            self.read.borrow_mut().push(("text".into(), Box::new(move || json!(buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string()))));
        }
        if self.kind == "events" {
            let b = button(&t("Ereignis bearbeiten …"), Some("document-edit-symbolic"), false);
            let (root, h, et) = (self.root.clone(), o.s("handle"), o.s("etype"));
            b.connect_clicked(move |_| {
                if let Ok(ev) = call("event", json!({ "handle": h })) {
                    let family = doc().types("events").iter().find(|x| x.s("value") == et).map(|x| x.b("family")).unwrap_or(false);
                    editors::edit_event(&root, &ev, family);
                }
            });
            b.set_margin_top(12);
            page.append(&b);
        }
        if self.kind == "families" {
            for (key, role) in [("father", "Vater"), ("mother", "Mutter")] {
                let h = o.s(key);
                if !h.is_empty() {
                    page.append(&self.person_link(&h, Some(&t(role))));
                }
            }
            let kids = o.a("children");
            if !kids.is_empty() {
                page.append(&heading(&tf("Kinder ({})", &[&kids.len()])));
                for k in &kids {
                    page.append(&self.person_link(&k.s("hlink"), None));
                }
            }
        }
        let actions = hbox(8);
        actions.set_margin_top(18);
        let apply = button(&t("Übernehmen"), Some("object-select-symbolic"), true);
        let del = button(&t("Löschen"), Some("user-trash-symbolic"), false);
        del.add_css_class("destructive-action");
        {
            let (me, o) = (self.me(), o.clone());
            apply.connect_clicked(move |_| me.apply(&o));
        }
        {
            let me = self.me();
            del.connect_clicked(move |_| {
                me.delete();
            });
        }
        actions.append(&apply);
        actions.append(&del);
        page.append(&actions);
        self.detail.set_child(Some(&scroll));
    }

    fn text_in(&self, key: &str, title: &str, o: &Value) -> adw::EntryRow {
        let r = adw::EntryRow::builder().title(title).text(o.s(key)).build();
        let r2 = r.clone();
        self.read.borrow_mut().push((key.into(), Box::new(move || json!(r2.text().to_string()))));
        r
    }

    fn choice_in(&self, key: &str, title: &str, list: &str, o: &Value) -> adw::ComboRow {
        let opts = doc().types(list);
        let labels: Vec<String> = opts.iter().map(|x| x.s("label")).collect();
        let values: Vec<String> = opts.iter().map(|x| x.s("value")).collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let r = adw::ComboRow::builder().title(title).model(&gtk::StringList::new(&refs)).build();
        if let Some(i) = values.iter().position(|v| *v == o.s(key)) {
            r.set_selected(i as u32);
        }
        let (r2, cur) = (r.clone(), o.s(key));
        self.read.borrow_mut().push((key.into(), Box::new(move || json!(values.get(r2.selected() as usize).cloned().unwrap_or_else(|| cur.clone())))));
        r
    }

    fn person_link(&self, handle: &str, role: Option<&str>) -> gtk::Button {
        let p = doc().person(handle).map(|d| d["summary"].clone()).unwrap_or(Value::Null);
        let name = if p.is_null() { handle.to_string() } else { name_life(&p) };
        let text = match role {
            Some(r) => format!("{r}: {name}"),
            None => name,
        };
        let b = button(&text, Some("avatar-default-symbolic"), false);
        b.add_css_class("flat");
        let (w, h) = (self.w.clone(), handle.to_string());
        b.connect_clicked(move |_| w.open_person(&h));
        b
    }

    fn apply(&self, original: &Value) {
        let mut o = original.clone();
        for (k, read) in self.read.borrow().iter() {
            o[k.as_str()] = read();
        }
        if let Some(m) = o.as_object_mut() {
            m.remove("label");
        }
        if doc().run("update", json!({ "kind": self.kind, "object": o })).is_some() {
            self.w.say(&t("Übernommen"), true);
        }
    }
}

impl Page for ListPage {
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn refresh(&self) {
        *self.all.borrow_mut() = doc().list(&self.kind, "").iter().map(|o| (o.s("handle"), self.label(o), self.sub(o))).collect();
        self.fill();
        self.show();
    }
    fn delete(&self) -> bool {
        let Some(h) = self.selected.borrow().clone() else { return false };
        let label = self.all.borrow().iter().find(|e| e.0 == h).map(|e| e.1.clone()).unwrap_or_default();
        let (me, kind) = (self.me(), self.kind.clone());
        ask(&self.root, &t("Eintrag löschen?"), &tf("„{}“ wird gelöscht und überall entfernt, wo er verwendet wird. Mit Strg+Z lässt sich das rückgängig machen.", &[&label]), &t("Löschen"), true, move || {
            doc().run("delete", json!({ "kind": kind, "handle": h }));
            *me.selected.borrow_mut() = None;
            me.refresh();
        });
        true
    }
    fn add_new(&self) -> bool {
        if !self.can_add() {
            return false;
        }
        let (_, singular, _) = kind_info(&self.kind);
        let header = match self.kind.as_str() {
            "notes" => t("Text"),
            "sources" => t("Titel"),
            _ => t("Name"),
        };
        let (me, kind) = (self.me(), self.kind.clone());
        prompt(&self.root, &tf("{} hinzufügen", &[&t(singular)]), &header, &t("Hinzufügen"), self.kind == "notes", move |text| {
            if let Some(o) = doc().run("add", json!({ "kind": kind, "text": text })) {
                *me.selected.borrow_mut() = Some(o.s("handle"));
                me.refresh();
            }
        });
        true
    }
    fn focus(&self) {
        self.filter.grab_focus();
    }
}

// ---------------------------------------------------------------- tools

pub struct ToolsPage {
    root: adw::ToolbarView,
    stats: gtk::FlowBox,
    path: gtk::Label,
}

impl ToolsPage {
    pub fn new(w: Rc<Win>) -> Rc<Self> {
        let root = adw::ToolbarView::new();
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&adw::WindowTitle::new(&t("Werkzeuge"), "")));
        root.add_top_bar(&header);
        let (scroll, page) = scrolled_column(900);
        root.set_content(Some(&scroll));

        page.append(&heading(&t("Überblick")));
        let stats = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).min_children_per_line(2).max_children_per_line(5).row_spacing(12).column_spacing(12).homogeneous(true).build();
        let path = caption("");
        let c = vbox(8);
        c.append(&stats);
        c.append(&path);
        page.append(&card(&c));

        // relationship
        page.append(&heading(&t("Verwandtschaft berechnen")));
        let a: Rc<RefCell<Option<String>>> = Rc::default();
        let b: Rc<RefCell<Option<String>>> = Rc::default();
        let pa = {
            let a = a.clone();
            editors::person_entry(&t("Erste Person"), move |h| *a.borrow_mut() = h)
        };
        let pb = {
            let b = b.clone();
            editors::person_entry(&t("Zweite Person"), move |h| *b.borrow_mut() = h)
        };
        let calc = button(&t("Berechnen"), Some("insert-link-symbolic"), true);
        let row = hbox(8);
        row.append(&pa);
        row.append(&pb);
        row.append(&calc);
        let result = label("", &["heading"]);
        result.set_accessible_role(gtk::AccessibleRole::Status);
        let path_label = label("", &["dim-label"]);
        {
            let (result, path_label) = (result.clone(), path_label.clone());
            calc.connect_clicked(move |_| {
                path_label.set_text("");
                let (Some(x), Some(y)) = (a.borrow().clone(), b.borrow().clone()) else {
                    result.set_text(&t("Bitte zwei Personen wählen."));
                    return;
                };
                match call("relationship", json!({ "a": x, "b": y })) {
                    Ok(r) => {
                        result.set_text(&r.s("text"));
                        let names: Vec<String> = r.a("path").iter().map(|p| p.s("name")).collect();
                        if names.len() > 1 {
                            path_label.set_text(&format!("{} {}", t("Verbindung:"), names.join("  →  ")));
                        }
                    }
                    Err(e) => result.set_text(&e),
                }
            });
        }
        let c = vbox(12);
        c.append(&row);
        c.append(&result);
        c.append(&path_label);
        page.append(&card(&c));

        // duplicates
        page.append(&heading(&t("Mögliche Dubletten")));
        let dup = vbox(6);
        let find = button(&t("Dubletten suchen"), Some("system-search-symbolic"), false);
        {
            let (dup, root) = (dup.clone(), root.clone());
            find.connect_clicked(move |_| show_duplicates(&dup, &root));
        }
        let c = vbox(12);
        c.append(&caption(&t("Sucht Personen mit ähnlichem Namen und passenden Lebensdaten. Beim Zusammenführen bleibt die erste Person erhalten und übernimmt Ereignisse, Familien und Notizen der zweiten.")));
        c.append(&find);
        c.append(&dup);
        page.append(&card(&c));

        // unused
        page.append(&heading(&t("Ungenutzte Einträge")));
        let unused = vbox(6);
        let check = button(&t("Prüfen"), Some("system-search-symbolic"), false);
        {
            let (unused, root) = (unused.clone(), root.clone());
            check.connect_clicked(move |_| show_unused(&unused, &root));
        }
        let c = vbox(12);
        c.append(&caption(&t("Orte, Quellen, Notizen, Ereignisse und Familien, auf die nichts mehr verweist.")));
        c.append(&check);
        c.append(&unused);
        page.append(&card(&c));

        // estimates
        page.append(&heading(&t("Geburtsjahre schätzen")));
        let est = vbox(6);
        let go = button(&t("Vorschläge anzeigen"), Some("x-office-calendar-symbolic"), false);
        {
            let (est, w) = (est.clone(), w.clone());
            go.connect_clicked(move |_| {
                clear(&est);
                let list = call("estimate_births", Value::Null).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
                if list.is_empty() {
                    est.append(&label(&t("Keine Vorschläge – alle Personen haben ein Geburtsdatum oder es fehlen Anhaltspunkte."), &[]));
                    return;
                }
                for e in list.iter().take(200) {
                    est.append(&label(&format!("{}: {} {} – {}", e["person"].s("name"), t("um"), e.n("year"), e.s("reason")), &[]));
                }
                let all = button(&tf("Alle {} übernehmen", &[&list.len()]), Some("object-select-symbolic"), true);
                let (est2, w) = (est.clone(), w.clone());
                all.connect_clicked(move |_| {
                    doc().run("apply_estimates", Value::Null);
                    w.say(&t("Geschätzte Geburtsjahre eingetragen"), true);
                    clear(&est2);
                });
                est.append(&all);
            });
        }
        let c = vbox(12);
        c.append(&caption(&t("Schlägt für Personen ohne Geburtsdatum ein geschätztes Jahr vor – aus Eltern, Kindern, Partnern und Ereignissen.")));
        c.append(&go);
        c.append(&est);
        page.append(&card(&c));

        // maintenance
        page.append(&heading(&t("Pflege")));
        let row = hbox(8);
        let ids = button(&t("IDs neu nummerieren"), None, false);
        let sort = button(&t("Ereignisse chronologisch sortieren"), None, false);
        {
            let w = w.clone();
            ids.connect_clicked(move |_| {
                doc().run("reorder_ids", Value::Null);
                w.say(&t("IDs neu nummeriert"), true);
            });
        }
        {
            let w = w.clone();
            sort.connect_clicked(move |_| {
                doc().run("sort_events", Value::Null);
                w.say(&t("Ereignisse sortiert"), true);
            });
        }
        row.append(&ids);
        row.append(&sort);
        page.append(&card(&row));

        let p = Rc::new(ToolsPage { root, stats, path });
        p.refresh();
        p
    }
}

fn show_duplicates(dup: &gtk::Box, root: &adw::ToolbarView) {
    clear(dup);
    let pairs = call("duplicates", Value::Null).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
    if pairs.is_empty() {
        dup.append(&label(&t("Keine möglichen Dubletten gefunden."), &[]));
        return;
    }
    dup.append(&caption(&tf("{} mögliche Dubletten", &[&pairs.len()])));
    let l = boxed_list();
    for p in pairs.iter().take(100) {
        let (x, y) = (&p["a"], &p["b"]);
        let r = adw::ActionRow::builder().title(crate::people::esc(&format!("{}  ↔  {}", name_life(x), name_life(y)))).subtitle(tf("Übereinstimmung {} %", &[&p.n("score")])).build();
        let m = gtk::Button::with_label(&t("Zusammenführen"));
        m.set_valign(gtk::Align::Center);
        let (keep, other, name, root, dup) = (x.s("handle"), y.s("handle"), x.s("name"), root.clone(), dup.clone());
        m.connect_clicked(move |_| {
            let (keep, other, root2, dup) = (keep.clone(), other.clone(), root.clone(), dup.clone());
            ask(&root, &t("Personen zusammenführen?"), &tf("Die zweite Person wird in „{}“ übernommen und dann entfernt. Mit Strg+Z lässt sich das rückgängig machen.", &[&name]), &t("Zusammenführen"), false, move || {
                doc().run("merge", json!({ "keep": keep, "other": other }));
                show_duplicates(&dup, &root2);
            });
        });
        r.add_suffix(&m);
        l.append(&r);
    }
    dup.append(&l);
}

fn show_unused(target: &gtk::Box, root: &adw::ToolbarView) {
    clear(target);
    let Ok(u) = call("unused", Value::Null) else { return };
    let total = u.n("total");
    if total == 0 {
        target.append(&label(&t("Alles wird verwendet."), &[]));
        return;
    }
    let parts: Vec<String> = [("events", "Ereignisse"), ("places", "Orte"), ("sources", "Quellen"), ("citations", "Fundstellen"), ("notes", "Notizen"), ("media", "Medien"), ("repositories", "Archive"), ("families", "Familien")]
        .iter()
        .map(|(k, l)| (l, u.a(k).len()))
        .filter(|(_, n)| *n > 0)
        .map(|(l, n)| format!("{}: {n}", t(l)))
        .collect();
    target.append(&label(&tf("{} ungenutzte Einträge – {}", &[&total, &parts.join(", ")]), &[]));
    let b = button(&t("Ungenutzte entfernen"), Some("user-trash-symbolic"), false);
    b.add_css_class("destructive-action");
    let (target2, root2) = (target.clone(), root.clone());
    b.connect_clicked(move |_| {
        let (target, root3) = (target2.clone(), root2.clone());
        ask(&root2, &t("Ungenutzte Einträge entfernen?"), &tf("{} Einträge werden entfernt. Mit Strg+Z lässt sich das rückgängig machen.", &[&total]), &t("Entfernen"), true, move || {
            doc().run("remove_unused", Value::Null);
            show_unused(&target, &root3);
        });
    });
    target.append(&b);
}

impl Page for ToolsPage {
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn refresh(&self) {
        while let Some(c) = self.stats.first_child() {
            self.stats.remove(&c);
        }
        for (kind, l) in [("people", "Personen"), ("families", "Familien"), ("events", "Ereignisse"), ("places", "Orte"), ("sources", "Quellen"), ("citations", "Fundstellen"), ("notes", "Notizen"), ("media", "Medien"), ("repositories", "Archive")] {
            let n = doc().count(kind);
            let cell = vbox(0);
            cell.append(&label(&n.to_string(), &["stat-number"]));
            cell.append(&caption(&t(l)));
            cell.update_property(&[gtk::accessible::Property::Label(&format!("{}: {n}", t(l)))]);
            self.stats.append(&cell);
        }
        self.path.set_text(&doc().path());
        self.path.set_visible(!doc().path().is_empty());
    }
}

// ---------------------------------------------------------------- settings

pub struct SettingsPage {
    w: Rc<Win>,
    root: adw::ToolbarView,
}

impl SettingsPage {
    pub fn new(w: Rc<Win>) -> Rc<Self> {
        let root = adw::ToolbarView::new();
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&adw::WindowTitle::new(&t("Einstellungen"), "")));
        root.add_top_bar(&header);
        let p = Rc::new(SettingsPage { w, root });
        p.refresh();
        p
    }
}

impl Page for SettingsPage {
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn refresh(&self) {
        let page = adw::PreferencesPage::new();
        let look = adw::PreferencesGroup::builder().title(t("Darstellung")).build();
        let langs = [("", t("Wie das System")), ("de", "Deutsch".to_string()), ("en", "English".to_string())];
        let refs: Vec<&str> = langs.iter().map(|l| l.1.as_str()).collect();
        let lang = adw::ComboRow::builder().title(t("Sprache")).subtitle(t("Sprache der Oberfläche und der Berichte")).model(&gtk::StringList::new(&refs)).build();
        let cur = self.w.prefs.borrow().lang.clone();
        lang.set_selected(langs.iter().position(|l| l.0 == cur).unwrap_or(0) as u32);
        {
            let w = self.w.clone();
            lang.connect_selected_notify(move |r| {
                let v = langs[r.selected() as usize].0;
                if v != w.prefs.borrow().lang {
                    let w = w.clone();
                    // rebuild after the drop-down has closed
                    gtk::glib::idle_add_local_once(move || w.set_language(v));
                }
            });
        }
        look.add(&lang);
        look.set_description(Some(&t("Hell und dunkel folgen der Einstellung des Systems.")));
        page.add(&look);

        if doc().open.get() {
            let tree = adw::PreferencesGroup::builder().title(t("Stammbaum")).description(t("Steht in exportierten Dateien als Bearbeiter")).build();
            let header = doc().info.borrow()["header"].clone();
            let name = adw::EntryRow::builder().title(t("Forscher")).text(header.s("researcher")).build();
            let email = adw::EntryRow::builder().title(t("E-Mail")).text(header.s("email")).input_purpose(gtk::InputPurpose::Email).build();
            tree.add(&name);
            tree.add(&email);
            let apply = gtk::Button::with_label(&t("Übernehmen"));
            apply.set_valign(gtk::Align::Center);
            apply.add_css_class("suggested-action");
            {
                let w = self.w.clone();
                apply.connect_clicked(move |_| {
                    let mut h = if header.is_object() { header.clone() } else { json!({}) };
                    h["researcher"] = json!(name.text().trim());
                    h["email"] = json!(email.text().trim());
                    if doc().run("header_update", json!({ "header": h })).is_some() {
                        w.say(&t("Übernommen"), true);
                    }
                });
            }
            tree.set_header_suffix(Some(&apply));
            page.add(&tree);
        }

        let about = adw::PreferencesGroup::builder().title(t("Info")).build();
        let version = call("version", Value::Null).map(|v| v.s("version")).unwrap_or_default();
        let row = adw::ActionRow::builder().title("Kintree").subtitle(tf("Version {} · MIT-Lizenz · kompatibel mit Gramps und GEDCOM", &[&version])).build();
        let link = gtk::LinkButton::with_label("https://github.com/d462r8hj/Kintree", "github.com/d462r8hj/Kintree");
        link.set_valign(gtk::Align::Center);
        row.add_suffix(&link);
        about.add(&row);
        page.add(&about);
        self.root.set_content(Some(&page));
    }
}
