//! People: list with filter on the left, the person page on the right; one pane at a time when narrow.

use adw::prelude::*;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use crate::core::{doc, keys, t, tf, J};
use crate::util::*;
use crate::{editors, Page, Win};

pub struct PeoplePage {
    w: Rc<Win>,
    root: adw::ToolbarView,
    title: adw::WindowTitle,
    back: gtk::Button,
    actions: gtk::Box,
    filter: gtk::SearchEntry,
    list: gtk::ListBox,
    list_pane: gtk::Box,
    detail: gtk::ScrolledWindow,
    rows: RefCell<Vec<Value>>,
    shown: RefCell<Vec<String>>,
    updating: Cell<bool>,
    narrow: Cell<bool>,
    show_detail: Cell<bool>,
    me: RefCell<Weak<PeoplePage>>,
}

impl PeoplePage {
    pub fn new(w: Rc<Win>) -> Rc<Self> {
        let root = adw::ToolbarView::new();
        let header = adw::HeaderBar::new();
        let title = adw::WindowTitle::new(&t("Personen"), "");
        header.set_title_widget(Some(&title));
        let back = icon_button("go-previous-symbolic", &t("Zurück zur Liste"));
        header.pack_start(&back);
        let actions = hbox(2);
        header.pack_end(&actions);
        root.add_top_bar(&header);

        let filter = gtk::SearchEntry::builder().placeholder_text(t("Liste filtern")).build();
        filter.update_property(&[gtk::accessible::Property::Label(&t("Liste filtern"))]);
        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");
        list.update_property(&[gtk::accessible::Property::Label(&t("Personen"))]);
        let list_pane = vbox(6);
        list_pane.set_width_request(300);
        filter.set_margin_start(8);
        filter.set_margin_end(8);
        filter.set_margin_top(6);
        list_pane.append(&filter);
        list_pane.append(&gtk::ScrolledWindow::builder().child(&list).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build());
        let detail = gtk::ScrolledWindow::builder().hexpand(true).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
        let body = hbox(0);
        body.append(&list_pane);
        body.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        body.append(&detail);
        root.set_content(Some(&body));

        let page = Rc::new(PeoplePage {
            w,
            root,
            title,
            back,
            actions,
            filter,
            list,
            list_pane,
            detail,
            rows: RefCell::default(),
            shown: RefCell::default(),
            updating: Cell::new(false),
            narrow: Cell::new(false),
            show_detail: Cell::new(false),
            me: RefCell::default(),
        });
        *page.me.borrow_mut() = Rc::downgrade(&page);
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
                let Some(h) = p.shown.borrow().get(row.index() as usize).cloned() else { return };
                doc().select(Some(h));
                p.show_detail.set(true);
                p.layout();
                p.show();
            });
        }
        {
            let p = Rc::downgrade(&page);
            page.list.connect_row_activated(move |_, _| {
                if let Some(p) = p.upgrade() {
                    p.edit();
                }
            });
        }
        {
            let p = Rc::downgrade(&page);
            page.back.connect_clicked(move |_| {
                if let Some(p) = p.upgrade() {
                    p.show_detail.set(false);
                    p.layout();
                }
            });
        }
        page.set_narrow(page.w.narrow.get());
        page.refresh();
        page
    }

    fn me(&self) -> Rc<PeoplePage> {
        self.me.borrow().upgrade().expect("page alive")
    }

    fn layout(&self) {
        let narrow = self.narrow.get();
        let detail = self.show_detail.get();
        self.list_pane.set_visible(!narrow || !detail);
        self.detail.set_visible(!narrow || detail);
        self.back.set_visible(narrow && detail);
        self.list_pane.set_hexpand(narrow);
    }

    fn fill(&self) {
        let q = self.filter.text().trim().to_lowercase();
        let rows = self.rows.borrow();
        let shown: Vec<&Value> = rows.iter().filter(|r| q.is_empty() || r.s("name").to_lowercase().contains(&q) || details(r).to_lowercase().contains(&q)).collect();
        self.updating.set(true);
        clear_list(&self.list);
        let sel = doc().selected();
        let mut selected_row = None;
        for r in &shown {
            let row = gtk::ListBoxRow::new();
            let b = hbox(12);
            b.set_margin_top(4);
            b.set_margin_bottom(4);
            b.append(&avatar(&r.s("name"), &r.s("gender"), 36));
            let texts = vbox(1);
            texts.set_hexpand(true);
            texts.set_valign(gtk::Align::Center);
            texts.append(&line(&r.s("name"), &["heading"]));
            let d = details(r);
            if !d.is_empty() {
                texts.append(&line(&d, &["caption", "dim-label"]));
            }
            b.append(&texts);
            if r.b("home") {
                let home = gtk::Image::from_icon_name("go-home-symbolic");
                home.add_css_class("accent");
                home.set_tooltip_text(Some(&t("Hauptperson")));
                b.append(&home);
            }
            row.set_child(Some(&b));
            let spoken = [r.s("name"), d, if r.b("home") { t("Hauptperson") } else { String::new() }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
            row.update_property(&[gtk::accessible::Property::Label(&spoken)]);
            self.list.append(&row);
            if sel.as_deref() == Some(&r.s("handle")) {
                selected_row = Some(row);
            }
        }
        *self.shown.borrow_mut() = shown.iter().map(|r| r.s("handle")).collect();
        if let Some(row) = selected_row {
            self.list.select_row(Some(&row));
        }
        self.updating.set(false);
        let sub = if q.is_empty() { tf("{} Personen", &[&rows.len()]) } else { tf("{} von {}", &[&shown.len(), &rows.len()]) };
        self.title.set_subtitle(&sub);
    }

    // ---------- person page ----------

    fn show(&self) {
        let h = doc().selected();
        let d = h.as_deref().and_then(|h| doc().person(h));
        self.build_actions(d.as_ref());
        let Some(d) = d else {
            self.title.set_title(&t("Personen"));
            self.detail.set_child(Some(&empty_state("avatar-default-symbolic", &t("Keine Person gewählt"), &t("Wähle links eine Person oder lege mit Strg+Umschalt+N eine neue an."))));
            return;
        };
        let h = h.unwrap_or_default();
        let s = d["summary"].clone();
        self.title.set_title(&t("Personen"));
        let (scroll, page) = scrolled_column(900);

        // header
        let head = hbox(16);
        head.append(&avatar(&s.s("name"), &s.s("gender"), 72));
        let col = vbox(4);
        col.set_valign(gtk::Align::Center);
        let name = label(&s.s("name"), &["title-1"]);
        name.set_accessible_role(gtk::AccessibleRole::Heading);
        col.append(&name);
        col.append(&label(&dots(&[s.s("lifespan"), doc().label("genders", &s.s("gender")), s.s("id")]), &["dim-label"]));
        let pills = hbox(6);
        if s.b("home") {
            pills.append(&pill(&t("Hauptperson"), true));
        }
        if s.b("living") {
            pills.append(&pill(&t("Lebt vermutlich"), false));
        }
        if s.b("private") {
            pills.append(&pill(&t("Privat"), false));
        }
        for tag in d.a("tags") {
            pills.append(&pill(&tag.s("name"), false));
        }
        if pills.first_child().is_some() {
            col.append(&pills);
        }
        head.append(&col);
        page.append(&head);

        // events
        page.append(&heading(&t("Ereignisse")));
        let events = d.a("events");
        if events.is_empty() {
            page.append(&caption(&t("Noch keine Ereignisse.")));
        } else {
            let l = boxed_list();
            for e in &events {
                l.append(&self.event_row(e, &h, false));
            }
            page.append(&l);
        }
        let me = self.me();
        page.append(&link_button(&t("Ereignis hinzufügen"), "list-add-symbolic", move || me.add_event()));

        // parents and siblings
        page.append(&heading(&t("Eltern")));
        let parents = flow();
        let mut any = false;
        for (key, role) in [("father", "Vater"), ("mother", "Mutter")] {
            if d[key].is_object() {
                parents.append(&self.person_card(&d[key], Some(&t(role))));
                any = true;
            }
        }
        if any {
            page.append(&parents);
        } else {
            page.append(&caption(&t("Keine Eltern eingetragen.")));
        }
        let add = hbox(8);
        for (key, label_de) in [("father", "Vater hinzufügen"), ("mother", "Mutter hinzufügen")] {
            if !d[key].is_object() {
                let me = self.me();
                add.append(&link_button(&t(label_de), "list-add-symbolic", move || me.add_relative(key)));
            }
        }
        if add.first_child().is_some() {
            page.append(&add);
        }
        let siblings = d.a("siblings");
        if !siblings.is_empty() {
            page.append(&heading(&t("Geschwister")));
            let f = flow();
            for x in &siblings {
                f.append(&self.person_card(x, None));
            }
            page.append(&f);
        }

        // partners and children
        page.append(&heading(&t("Partner und Kinder")));
        let families = d.a("families");
        if families.is_empty() {
            page.append(&caption(&t("Keine Partnerschaften eingetragen.")));
        }
        for fam in &families {
            page.append(&self.family_card(fam));
        }
        let add = hbox(8);
        let me = self.me();
        add.append(&link_button(&t("Partner hinzufügen"), "list-add-symbolic", move || me.add_relative("partner")));
        let me = self.me();
        add.append(&link_button(&t("Geschwister hinzufügen"), "list-add-symbolic", move || me.add_relative("sibling")));
        page.append(&add);

        // notes
        let notes = d.a("notes");
        if !notes.is_empty() {
            page.append(&heading(&t("Notizen")));
            for n in &notes {
                let c = vbox(4);
                c.append(&caption(&n.s("label")));
                c.append(&label(&n.s("text"), &[]));
                page.append(&card(&c));
            }
        }
        let me = self.me();
        let hn = h.clone();
        page.append(&link_button(&t("Notiz hinzufügen"), "text-x-generic-symbolic", move || me.add_note(&hn)));

        let assoc: Vec<Value> = d.a("associations").into_iter().filter(|a| a["person"].is_object()).collect();
        if !assoc.is_empty() {
            page.append(&heading(&t("Beziehungen")));
            let f = flow();
            for a in &assoc {
                f.append(&self.person_card(&a["person"], Some(&a.s("rel"))));
            }
            page.append(&f);
        }
        self.detail.set_child(Some(&scroll));
    }

    fn build_actions(&self, d: Option<&Value>) {
        clear(&self.actions);
        let Some(d) = d else { return };
        let me = self.me();
        let edit = icon_button("document-edit-symbolic", &format!("{} (F2)", t("Bearbeiten")));
        edit.connect_clicked(move |_| {
            me.edit();
        });
        // relatives
        let rel = gtk::MenuButton::builder().icon_name("list-add-symbolic").tooltip_text(t("Verwandte hinzufügen")).build();
        rel.add_css_class("flat");
        rel.update_property(&[gtk::accessible::Property::Label(&t("Verwandte hinzufügen"))]);
        let pop_box = vbox(0);
        let pop = gtk::Popover::new();
        for (kind, label_de) in [("father", "Vater"), ("mother", "Mutter"), ("partner", "Partner"), ("child", "Kind"), ("sibling", "Geschwister")] {
            let b = gtk::Button::with_label(&t(label_de));
            b.add_css_class("flat");
            let (me, pop) = (self.me(), pop.clone());
            b.connect_clicked(move |_| {
                pop.popdown();
                me.add_relative(kind);
            });
            pop_box.append(&b);
        }
        pop.set_child(Some(&pop_box));
        rel.set_popover(Some(&pop));
        let ev = icon_button("x-office-calendar-symbolic", &t("Ereignis hinzufügen"));
        let me = self.me();
        ev.connect_clicked(move |_| me.add_event());
        let tree = icon_button("view-grid-symbolic", &t("Ahnentafel"));
        let w = self.w.clone();
        tree.connect_clicked(move |_| w.select_nav("pedigree"));
        // more
        let more = gtk::MenuButton::builder().icon_name("view-more-symbolic").tooltip_text(t("Weitere Aktionen")).build();
        more.add_css_class("flat");
        let mbox = vbox(0);
        let mpop = gtk::Popover::new();
        let home = gtk::Button::with_label(&t("Als Hauptperson festlegen"));
        home.add_css_class("flat");
        home.set_sensitive(!d["summary"].b("home"));
        let h = d["summary"].s("handle");
        {
            let (w, mpop) = (self.w.clone(), mpop.clone());
            home.connect_clicked(move |_| {
                mpop.popdown();
                doc().run("set_home", json!({ "handle": h }));
                w.say(&t("Hauptperson festgelegt"), true);
            });
        }
        let del = gtk::Button::with_label(&format!("{} ({})", t("Person löschen"), keys("Del")));
        del.add_css_class("flat");
        del.add_css_class("destructive-action");
        {
            let (me, mpop) = (self.me(), mpop.clone());
            del.connect_clicked(move |_| {
                mpop.popdown();
                me.delete();
            });
        }
        mbox.append(&home);
        mbox.append(&del);
        mpop.set_child(Some(&mbox));
        more.set_popover(Some(&mpop));
        for b in [edit.upcast_ref::<gtk::Widget>(), rel.upcast_ref(), ev.upcast_ref(), tree.upcast_ref(), more.upcast_ref()] {
            self.actions.append(b);
        }
    }

    fn event_row(&self, e: &Value, owner: &str, family: bool) -> adw::ActionRow {
        let mut what = e.s("label");
        if !e.s("description").is_empty() {
            what = format!("{what} – {}", e.s("description"));
        }
        let place = dots(&[e["date"].s("display"), e.s("place_title")]);
        let place = if place.is_empty() { t("ohne Datum und Ort") } else { place };
        let row = adw::ActionRow::builder().title(esc(&what)).subtitle(esc(&place)).build();
        row.add_prefix(&gtk::Image::from_icon_name(event_icon(&e.s("symbol"))));
        let edit = icon_button("document-edit-symbolic", &tf("{} bearbeiten", &[&e.s("label")]));
        let remove = icon_button("user-trash-symbolic", &tf("{} entfernen", &[&e.s("label")]));
        {
            let (root, e) = (self.root.clone(), e.clone());
            edit.connect_clicked(move |_| editors::edit_event(&root, &e, family));
        }
        {
            let (root, e, owner) = (self.root.clone(), e.clone(), owner.to_string());
            remove.connect_clicked(move |_| {
                let (e2, owner) = (e.clone(), owner.clone());
                ask(&root, &t("Ereignis entfernen?"), &tf("„{}“ wird entfernt.", &[&e.s("label")]), &t("Entfernen"), true, move || {
                    if family {
                        doc().run("delete", json!({ "kind": "events", "handle": e2.s("handle") }));
                    } else {
                        doc().run("event_remove", json!({ "person": owner, "event": e2.s("handle") }));
                    }
                });
            });
        }
        row.add_suffix(&edit);
        row.add_suffix(&remove);
        row
    }

    /// Clickable card for a related person.
    fn person_card(&self, p: &Value, role: Option<&str>) -> gtk::Button {
        let b = hbox(10);
        b.append(&avatar(&p.s("name"), &p.s("gender"), 32));
        let lines = vbox(1);
        lines.set_valign(gtk::Align::Center);
        lines.append(&line(&p.s("name"), &["heading"]));
        let sub = dots(&[role.unwrap_or_default().to_string(), p.s("lifespan")]);
        if !sub.is_empty() {
            lines.append(&line(&sub, &["caption", "dim-label"]));
        }
        b.append(&lines);
        let button = gtk::Button::builder().child(&b).tooltip_text(t("Personenseite öffnen")).build();
        button.add_css_class("card");
        button.update_property(&[gtk::accessible::Property::Label(&dots(&[p.s("name"), role.unwrap_or_default().to_string(), p.s("lifespan")]).replace(" · ", ", "))]);
        let (w, h) = (self.w.clone(), p.s("handle"));
        button.connect_clicked(move |_| w.open_person(&h));
        button
    }

    fn family_card(&self, fam: &Value) -> gtk::Box {
        let c = vbox(8);
        let fh = fam.s("handle");
        if fam["spouse"].is_object() {
            let f = flow();
            f.append(&self.person_card(&fam["spouse"], Some(&fam.s("rel_label"))));
            c.append(&f);
        } else {
            c.append(&caption(&tf("{} (ohne Partner)", &[&fam.s("rel_label")])));
        }
        let events = fam.a("events");
        if !events.is_empty() {
            let l = boxed_list();
            for e in &events {
                l.append(&self.event_row(e, &fh, true));
            }
            c.append(&l);
        }
        let kids = fam.a("children");
        if !kids.is_empty() {
            c.append(&label(&tf("Kinder ({})", &[&kids.len()]), &["heading"]));
            let f = flow();
            for k in &kids {
                f.append(&self.person_card(k, None));
            }
            c.append(&f);
        }
        let row = hbox(8);
        let (me, fh2) = (self.me(), fh.clone());
        row.append(&link_button(&t("Kind hinzufügen"), "list-add-symbolic", move || me.add_child(&fh2)));
        let root = self.root.clone();
        row.append(&link_button(&t("Familienereignis hinzufügen"), "x-office-calendar-symbolic", move || editors::add_event(&root, &fh, true)));
        c.append(&row);
        let card = card(&c);
        card.set_margin_bottom(8);
        card
    }

    // ---------- actions ----------

    fn add_relative(&self, kind: &str) {
        let Some(sel) = doc().selected() else { return };
        if let Some(d) = doc().run("person_add", json!({ "relative_of": sel, "kind": kind })) {
            self.created(&d["summary"].s("handle"));
        }
    }

    fn add_child(&self, family: &str) {
        if let Some(d) = doc().run("person_add", json!({ "family": family })) {
            self.created(&d["summary"].s("handle"));
        }
    }

    /// A new person exists: show it and open the editor so the name can be typed right away.
    fn created(&self, handle: &str) {
        doc().select(Some(handle.to_string()));
        self.refresh();
        editors::edit_person(&self.root, handle);
    }

    fn add_event(&self) {
        if let Some(h) = doc().selected() {
            editors::add_event(&self.root, &h, false);
        }
    }

    fn add_note(&self, person: &str) {
        let person = person.to_string();
        prompt(&self.root, &t("Notiz hinzufügen"), &t("Text"), &t("Hinzufügen"), true, move |text| {
            doc().run("add", json!({ "kind": "notes", "text": text, "attach_to": person }));
        });
    }
}

impl Page for PeoplePage {
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn refresh(&self) {
        *self.rows.borrow_mut() = doc().list("people", "");
        self.fill();
        self.show();
    }
    fn set_narrow(&self, narrow: bool) {
        self.narrow.set(narrow);
        self.layout();
    }
    fn edit(&self) -> bool {
        let Some(h) = doc().selected() else { return false };
        editors::edit_person(&self.root, &h);
        true
    }
    fn delete(&self) -> bool {
        let Some(h) = doc().selected() else { return false };
        let name = doc().person(&h).map(|d| d["summary"].s("name")).unwrap_or_default();
        let me = self.me();
        ask(&self.root, &t("Person löschen?"), &tf("„{}“ und ihre Ereignisse werden aus dem Stammbaum entfernt. Mit Strg+Z lässt sich das rückgängig machen.", &[&name]), &t("Löschen"), true, move || {
            doc().run("delete", json!({ "kind": "people", "handle": h }));
            doc().select(doc().home());
            me.refresh();
        });
        true
    }
    fn focus(&self) {
        self.filter.grab_focus();
    }
}

fn details(r: &Value) -> String {
    dots(&[r.s("lifespan"), r.s("birth_place")])
}

fn flow() -> gtk::FlowBox {
    let f = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).min_children_per_line(1).max_children_per_line(3).column_spacing(8).row_spacing(8).homogeneous(true).build();
    f.set_focusable(false);
    f
}

pub fn esc(s: &str) -> String {
    gtk::glib::markup_escape_text(s).to_string()
}
