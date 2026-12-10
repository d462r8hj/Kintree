//! Kintree for Linux: GTK 4 / libadwaita front end on kintree-core.
//!
//! kintree-gtk [file]            open a .gramps, .gpkg or .ged file
//! kintree-gtk --demo            open the example family
//! kintree-gtk --screenshot f    write a PNG of the window and quit; KINTREE_VIEW picks the page
//!                               (people, pedigree, descendants, families, places, tools, settings,
//!                               welcome, edit), KINTREE_LANG the language, KINTREE_CONFIG_DIR the
//!                               settings folder.

mod charts;
mod core;
mod editors;
mod lists;
mod people;
mod util;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use crate::core::{doc, keys, t, tf, Prefs, J};
use crate::util::*;

const APP_ID: &str = "io.github.d462r8hj.Kintree";
const TREE_FILES: [&str; 4] = [".gramps", ".gramps.xml", ".gpkg", ".ged"];

/// A page in the navigation.
pub trait Page {
    fn widget(&self) -> gtk::Widget;
    fn refresh(&self);
    /// F2, Delete, Ctrl+Shift+N on the page; false when the page has nothing to do.
    fn edit(&self) -> bool {
        false
    }
    fn delete(&self) -> bool {
        false
    }
    fn add_new(&self) -> bool {
        false
    }
    fn set_narrow(&self, _narrow: bool) {}
    fn zoom(&self, _factor: f64) -> bool {
        false
    }
    /// Ctrl+F on the page.
    fn focus(&self) {}
}

/// (key, German label, icon)
const VIEWS: [(&str, &str, &str); 3] = [
    ("people", "Personen", "system-users-symbolic"),
    ("pedigree", "Ahnentafel", "view-grid-symbolic"),
    ("descendants", "Nachkommen", "view-list-symbolic"),
];
const LISTS: [&str; 6] = ["families", "events", "places", "sources", "notes", "repositories"];

pub struct Win {
    pub window: adw::ApplicationWindow,
    pub prefs: RefCell<Prefs>,
    pub narrow: Cell<bool>,
    toasts: adw::ToastOverlay,
    main: gtk::Stack,
    split: adw::NavigationSplitView,
    content: adw::NavigationPage,
    pages_stack: gtk::Stack,
    nav: gtk::ListBox,
    nav_keys: RefCell<Vec<String>>,
    search: gtk::SearchEntry,
    menu_button: gtk::MenuButton,
    welcome: gtk::ScrolledWindow,
    pages: RefCell<HashMap<String, Rc<dyn Page>>>,
    stale: RefCell<HashSet<String>>,
    section: RefCell<String>,
    syncing: Cell<bool>,
    close_ok: Cell<bool>,
}

struct Opts {
    demo: bool,
    screenshot: Option<std::path::PathBuf>,
    file: Option<String>,
}

fn main() -> glib::ExitCode {
    let mut opts = Opts { demo: false, screenshot: None, file: None };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--demo" => opts.demo = true,
            "--screenshot" => opts.screenshot = args.next().map(Into::into),
            _ if !a.starts_with('-') => opts.file = Some(a),
            _ => {}
        }
    }
    let app = adw::Application::builder().application_id(APP_ID).flags(gio::ApplicationFlags::NON_UNIQUE).build();
    let opts = Rc::new(opts);
    app.connect_activate(move |app| build(app, opts.clone()));
    app.run_with_args::<&str>(&[])
}

fn load_css() {
    let display = gdk::Display::default().expect("a display");
    let base = gtk::CssProvider::new();
    let own = gtk::CssProvider::new();
    own.load_from_string(include_str!("../data/kintree.css"));
    gtk::style_context_add_provider_for_display(&display, &base, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    gtk::style_context_add_provider_for_display(&display, &own, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
    let style = adw::StyleManager::default();
    let apply = move |s: &adw::StyleManager| {
        base.load_from_string(match (s.is_dark(), s.is_high_contrast()) {
            (false, false) => include_str!("../data/style.css"),
            (true, false) => include_str!("../data/style-dark.css"),
            (false, true) => include_str!("../data/style-hc.css"),
            (true, true) => include_str!("../data/style-hc-dark.css"),
        });
    };
    apply(&style);
    let a2 = apply.clone();
    style.connect_dark_notify(move |s| a2(s));
    style.connect_high_contrast_notify(move |s| apply(s));
}

fn build(app: &adw::Application, opts: Rc<Opts>) {
    load_css();
    let prefs = Prefs::load();
    core::use_lang(&std::env::var("KINTREE_LANG").unwrap_or_else(|_| prefs.lang.clone()));
    doc().reload_types();

    let window = adw::ApplicationWindow::builder().application(app).title("Kintree").default_width(1280).default_height(840).width_request(360).height_request(480).build();
    let toasts = adw::ToastOverlay::new();
    let main = gtk::Stack::new();
    toasts.set_child(Some(&main));
    window.set_content(Some(&toasts));

    // sidebar
    let search = gtk::SearchEntry::builder().placeholder_text(format!("{} ({})", t("Personen suchen"), keys("Ctrl+F"))).margin_start(8).margin_end(8).margin_bottom(6).build();
    search.update_property(&[gtk::accessible::Property::Label(&t("Personen suchen"))]);
    let nav = gtk::ListBox::new();
    nav.add_css_class("navigation-sidebar");
    let side_box = vbox(0);
    side_box.append(&search);
    side_box.append(&gtk::ScrolledWindow::builder().child(&nav).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build());
    let side_view = adw::ToolbarView::new();
    let side_header = adw::HeaderBar::new();
    side_header.set_title_widget(Some(&adw::WindowTitle::new("Kintree", "")));
    let menu_button = gtk::MenuButton::builder().icon_name("open-menu-symbolic").primary(true).tooltip_text(t("Hauptmenü")).build();
    side_header.pack_end(&menu_button);
    let undo = icon_button("edit-undo-symbolic", &format!("{} ({})", t("Rückgängig"), keys("Ctrl+Z")));
    undo.set_action_name(Some("win.undo"));
    side_header.pack_start(&undo);
    side_view.add_top_bar(&side_header);
    side_view.set_content(Some(&side_box));
    let sidebar = adw::NavigationPage::builder().title("Kintree").child(&side_view).build();
    let pages_stack = gtk::Stack::new();
    let content = adw::NavigationPage::builder().title(t("Personen")).child(&pages_stack).build();
    let split = adw::NavigationSplitView::builder().sidebar(&sidebar).content(&content).min_sidebar_width(220.0).max_sidebar_width(280.0).build();
    main.add_named(&split, Some("main"));

    // welcome
    let welcome = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).build();
    let welcome_view = adw::ToolbarView::new();
    welcome_view.add_top_bar(&adw::HeaderBar::new());
    welcome_view.set_content(Some(&welcome));
    main.add_named(&welcome_view, Some("welcome"));

    let w = Rc::new(Win {
        window: window.clone(),
        prefs: RefCell::new(prefs),
        narrow: Cell::new(false),
        toasts,
        main,
        split: split.clone(),
        content,
        pages_stack,
        nav,
        nav_keys: RefCell::default(),
        search,
        menu_button: menu_button.clone(),
        welcome,
        pages: RefCell::default(),
        stale: RefCell::default(),
        section: RefCell::new("people".into()),
        syncing: Cell::new(false),
        close_ok: Cell::new(false),
    });

    // narrow windows: one pane at a time
    let bp = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 760sp").expect("condition"));
    bp.add_setter(&split, "collapsed", Some(&true.to_value()));
    {
        let w2 = w.clone();
        bp.connect_apply(move |_| w2.set_narrow(true));
        let w3 = w.clone();
        bp.connect_unapply(move |_| w3.set_narrow(false));
    }
    window.add_breakpoint(bp);

    {
        let w2 = w.clone();
        w.nav.connect_row_activated(move |_, row| {
            if w2.syncing.get() {
                return;
            }
            if let Some(k) = w2.nav_keys.borrow().get(row.index() as usize).cloned() {
                w2.show_section(&k);
                w2.split.set_show_content(true);
            }
        });
    }
    // search: suggestions, Enter opens the first person
    {
        let w2 = w.clone();
        suggest(
            &w.search,
            |q| doc().list("people", q).iter().take(12).map(|p| (p.s("handle"), name_life(p))).collect(),
            move |handle, _| {
                w2.open_person(handle);
                w2.search.set_text("");
            },
        );
    }
    w.refresh_menu();
    add_actions(&w);

    doc().on_toast({
        let w2 = w.clone();
        move |text, ok| w2.say(text, ok)
    });
    doc().on_changed({
        let w2 = w.clone();
        move || w2.doc_changed()
    });
    doc().on_selection({
        let w2 = w.clone();
        move || {
            let section = w2.section.borrow().clone();
            for k in w2.pages.borrow().keys() {
                if *k != section {
                    w2.stale.borrow_mut().insert(k.clone());
                }
            }
        }
    });

    // drag and drop of tree files
    let drop = gtk::DropTarget::new(gio::File::static_type(), gdk::DragAction::COPY);
    {
        let w2 = w.clone();
        drop.connect_drop(move |_, value, _, _| {
            let Some(path) = value.get::<gio::File>().ok().and_then(|f| f.path()) else { return false };
            let p = path.to_string_lossy().to_string();
            if !TREE_FILES.iter().any(|x| p.to_lowercase().ends_with(x)) {
                w2.say(&t("Bitte eine .gramps-, .gpkg- oder .ged-Datei ablegen."), false);
                return false;
            }
            let w3 = w2.clone();
            w2.confirm_discard(move || w3.open_path(&p, false));
            true
        });
    }
    window.add_controller(drop);

    // ask to save before closing
    {
        let w2 = w.clone();
        window.connect_close_request(move |win| {
            if w2.close_ok.get() || !doc().open.get() || !doc().dirty() {
                return glib::Propagation::Proceed;
            }
            let (w3, win) = (w2.clone(), win.clone());
            w2.confirm_discard(move || {
                w3.close_ok.set(true);
                win.close();
            });
            glib::Propagation::Stop
        });
    }

    // start
    if opts.demo {
        doc().load("sample", Value::Null);
    } else if let Some(f) = &opts.file {
        w.open_path(f, false);
    } else if let Some(last) = w.prefs.borrow().last_file.clone().filter(|f| std::path::Path::new(f).exists()) {
        w.open_path(&last, true);
    }
    w.build_nav();
    if doc().open.get() {
        w.after_open();
    } else {
        w.show_welcome();
    }
    w.update_title();

    window.present();
    w.nav.grab_focus();
    if let Some(png) = opts.screenshot.clone() {
        match std::env::var("KINTREE_VIEW").unwrap_or_default().as_str() {
            "" => {}
            "welcome" => w.show_welcome(),
            "edit" => {
                w.show_section("people");
                w.current().edit();
            }
            v => w.show_section(v),
        }
        let tries = Cell::new(0);
        let win = window.clone();
        let app = app.clone();
        glib::timeout_add_local(Duration::from_millis(1500), move || match screenshot(&win, &png) {
            Ok(()) => {
                println!("wrote {}", png.display());
                app.quit();
                glib::ControlFlow::Break
            }
            Err(e) if tries.get() >= 4 => {
                eprintln!("screenshot failed: {e}");
                app.quit();
                glib::ControlFlow::Break
            }
            Err(_) => {
                tries.set(tries.get() + 1);
                win.queue_draw();
                glib::ControlFlow::Continue
            }
        });
    }
}

impl Win {
    pub fn say(&self, text: &str, ok: bool) {
        let toast = adw::Toast::builder().title(gtk::glib::markup_escape_text(text)).timeout(if ok { 3 } else { 6 }).build();
        self.toasts.add_toast(toast);
    }

    fn set_narrow(&self, narrow: bool) {
        self.narrow.set(narrow);
        for p in self.pages.borrow().values() {
            p.set_narrow(narrow);
        }
    }

    fn menu(&self) -> gio::Menu {
        let m = gio::Menu::new();
        let file = gio::Menu::new();
        file.append(Some(&t("Neuer Stammbaum")), Some("win.new"));
        file.append(Some(&t("Öffnen …")), Some("win.open"));
        let recent = gio::Menu::new();
        for (i, r) in self.prefs.borrow().recent.iter().filter(|r| std::path::Path::new(r).exists()).take(8).enumerate() {
            let name = std::path::Path::new(r).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            recent.append(Some(&name), Some(&format!("win.recent({i})")));
        }
        if recent.n_items() > 0 {
            file.append_submenu(Some(&t("Zuletzt geöffnet")), &recent);
        }
        file.append(Some(&t("Beispiel-Stammbaum öffnen")), Some("win.sample"));
        m.append_section(None, &file);
        let save = gio::Menu::new();
        save.append(Some(&t("Speichern")), Some("win.save"));
        save.append(Some(&t("Speichern unter …")), Some("win.save-as"));
        save.append(Some(&t("Exportieren …")), Some("win.export"));
        m.append_section(None, &save);
        let edit = gio::Menu::new();
        edit.append(Some(&t("Rückgängig")), Some("win.undo"));
        edit.append(Some(&t("Wiederholen")), Some("win.redo"));
        edit.append(Some(&t("Neue Person")), Some("win.add-person"));
        m.append_section(None, &edit);
        let more = gio::Menu::new();
        more.append(Some(&t("Einstellungen")), Some("win.preferences"));
        more.append(Some(&t("Tastenkürzel")), Some("win.shortcuts"));
        more.append(Some(&t("Über Kintree")), Some("win.about"));
        m.append_section(None, &more);
        m
    }

    fn nav_row(icon: &str, text: &str, count: Option<i64>) -> gtk::ListBoxRow {
        let b = hbox(12);
        b.set_margin_top(2);
        b.set_margin_bottom(2);
        b.append(&gtk::Image::from_icon_name(icon));
        let l = line(text, &[]);
        l.set_hexpand(true);
        b.append(&l);
        if let Some(n) = count {
            b.append(&label(&n.to_string(), &["dim-label", "caption", "numeric"]));
        }
        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&b));
        row.update_property(&[gtk::accessible::Property::Label(&match count {
            Some(n) => format!("{text} ({n})"),
            None => text.to_string(),
        })]);
        row
    }

    fn nav_header(text: &str) -> gtk::ListBoxRow {
        let row = gtk::ListBoxRow::builder().selectable(false).activatable(false).build();
        let l = label(text, &["caption-heading", "dim-label"]);
        l.set_margin_top(12);
        l.set_margin_start(6);
        l.set_accessible_role(gtk::AccessibleRole::Heading);
        row.set_child(Some(&l));
        row
    }

    fn build_nav(&self) {
        self.syncing.set(true);
        clear_list(&self.nav);
        let mut keys = Vec::new();
        self.nav.append(&Self::nav_header(&t("Ansichten")));
        keys.push(String::new());
        for (k, l, i) in VIEWS {
            let count = (k == "people").then(|| doc().count("people"));
            self.nav.append(&Self::nav_row(i, &t(l), count));
            keys.push(k.into());
        }
        self.nav.append(&Self::nav_header(&t("Listen")));
        keys.push(String::new());
        for k in LISTS {
            let (l, _, i) = lists::kind_info(k);
            self.nav.append(&Self::nav_row(i, &t(l), Some(doc().count(k))));
            keys.push(k.into());
        }
        self.nav.append(&Self::nav_header(""));
        keys.push(String::new());
        self.nav.append(&Self::nav_row("applications-utilities-symbolic", &t("Werkzeuge"), None));
        keys.push("tools".into());
        self.nav.append(&Self::nav_row("preferences-system-symbolic", &t("Einstellungen"), None));
        keys.push("settings".into());
        *self.nav_keys.borrow_mut() = keys;
        self.select_row(&self.section.borrow().clone());
        self.syncing.set(false);
    }

    fn select_row(&self, key: &str) {
        let i = self.nav_keys.borrow().iter().position(|k| k == key);
        self.syncing.set(true);
        match i.and_then(|i| self.nav.row_at_index(i as i32)) {
            Some(r) => self.nav.select_row(Some(&r)),
            None => self.nav.unselect_all(),
        }
        self.syncing.set(false);
    }

    fn page(self: &Rc<Self>, key: &str) -> Rc<dyn Page> {
        if let Some(p) = self.pages.borrow().get(key) {
            return p.clone();
        }
        let p: Rc<dyn Page> = match key {
            "people" => people::PeoplePage::new(self.clone()),
            "pedigree" => charts::PedigreePage::new(self.clone()),
            "descendants" => charts::DescendantsPage::new(self.clone()),
            "tools" => lists::ToolsPage::new(self.clone()),
            "settings" => lists::SettingsPage::new(self.clone()),
            k => lists::ListPage::new(self.clone(), k),
        };
        self.pages_stack.add_named(&p.widget(), Some(key));
        self.pages.borrow_mut().insert(key.into(), p.clone());
        p
    }

    fn current(self: &Rc<Self>) -> Rc<dyn Page> {
        let k = self.section.borrow().clone();
        self.page(&k)
    }

    pub fn show_section(self: &Rc<Self>, key: &str) {
        if !doc().open.get() && key != "settings" {
            return;
        }
        let valid = VIEWS.iter().any(|v| v.0 == key) || LISTS.contains(&key) || matches!(key, "tools" | "settings");
        if !valid {
            return;
        }
        self.main.set_visible_child_name("main");
        *self.section.borrow_mut() = key.to_string();
        let fresh = !self.pages.borrow().contains_key(key);
        let p = self.page(key);
        if !fresh && self.stale.borrow_mut().remove(key) {
            p.refresh();
        }
        self.pages_stack.set_visible_child_name(key);
        let title = VIEWS.iter().find(|v| v.0 == key).map(|v| v.1).unwrap_or_else(|| match key {
            "tools" => "Werkzeuge",
            "settings" => "Einstellungen",
            k => lists::kind_info(k).0,
        });
        self.content.set_title(&t(title));
        self.select_row(key);
    }

    pub fn select_nav(self: &Rc<Self>, key: &str) {
        self.show_section(key);
        self.split.set_show_content(true);
    }

    /// Show a person on the people page.
    pub fn open_person(self: &Rc<Self>, handle: &str) {
        doc().select(Some(handle.to_string()));
        if *self.section.borrow() != "people" {
            self.select_nav("people");
        } else {
            self.current().refresh();
        }
        self.split.set_show_content(true);
    }

    fn doc_changed(self: &Rc<Self>) {
        let section = self.section.borrow().clone();
        for k in self.pages.borrow().keys() {
            if *k != section {
                self.stale.borrow_mut().insert(k.clone());
            }
        }
        if self.pages.borrow().contains_key(&section) {
            self.current().refresh();
        }
        self.update_title();
        self.build_nav();
    }

    fn update_title(&self) {
        let name = if doc().open.get() { doc().file_name() } else { String::new() };
        let dirty = if doc().open.get() && doc().dirty() { " •" } else { "" };
        self.window.set_title(Some(&if name.is_empty() { "Kintree".to_string() } else { format!("{name}{dirty} – Kintree") }));
    }

    // ---------- files ----------

    fn show_welcome(self: &Rc<Self>) {
        let page = vbox(16);
        page.set_margin_top(48);
        page.set_margin_bottom(48);
        page.set_margin_start(24);
        page.set_margin_end(24);
        let icon = gtk::Image::from_icon_name("system-users-symbolic");
        icon.set_pixel_size(64);
        icon.set_halign(gtk::Align::Start);
        icon.add_css_class("dim-label");
        page.append(&icon);
        let title = label(&t("Willkommen bei Kintree"), &["title-1"]);
        title.set_accessible_role(gtk::AccessibleRole::Heading);
        page.append(&title);
        page.append(&label(&t("Freie Ahnenforschung, kompatibel mit Gramps, Gramps Web und GEDCOM. Deine Daten bleiben in deinen Dateien."), &["dim-label"]));
        let choices = boxed_list();
        let add = |icon: &str, title: &str, text: &str, action: &str| {
            let r = adw::ActionRow::builder().title(title).subtitle(text).activatable(true).build();
            r.add_prefix(&gtk::Image::from_icon_name(icon));
            r.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            r.set_action_name(Some(action));
            choices.append(&r);
        };
        add("document-new-symbolic", &t("Neuer Stammbaum"), &t("Mit einer ersten Person beginnen"), "win.new");
        add("document-open-symbolic", &t("Stammbaum öffnen …"), &t(".gramps, .gpkg oder GEDCOM (.ged)"), "win.open");
        add("system-users-symbolic", &t("Beispiel ansehen"), &t("Familie Brandt über vier Generationen"), "win.sample");
        page.append(&choices);
        let recent: Vec<String> = self.prefs.borrow().recent.iter().filter(|r| std::path::Path::new(r).exists()).take(5).cloned().collect();
        if !recent.is_empty() {
            page.append(&heading(&t("Zuletzt geöffnet")));
            let l = boxed_list();
            for (i, r) in recent.iter().enumerate() {
                let p = std::path::Path::new(r);
                let row = adw::ActionRow::builder()
                    .title(people::esc(&p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()))
                    .subtitle(people::esc(&p.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default()))
                    .activatable(true)
                    .build();
                row.set_action_name(Some("win.recent"));
                row.set_action_target_value(Some(&(i as i32).to_variant()));
                l.append(&row);
            }
            page.append(&l);
        }
        page.append(&caption(&t("Tipp: Dateien lassen sich auch einfach ins Fenster ziehen.")));
        let clamp = adw::Clamp::builder().maximum_size(560).child(&page).build();
        self.welcome.set_child(Some(&clamp));
        self.main.set_visible_child_name("welcome");
    }

    /// Ask before an unsaved tree is replaced; `then` runs when it may go.
    fn confirm_discard(self: &Rc<Self>, then: impl Fn() + 'static) {
        if !doc().open.get() || !doc().dirty() {
            then();
            return;
        }
        let d = adw::AlertDialog::new(Some(&t("Änderungen speichern?")), Some(&tf("„{}“ hat ungesicherte Änderungen.", &[&doc().file_name()])));
        d.add_responses(&[("cancel", &t("Abbrechen")), ("discard", &t("Nicht speichern")), ("save", &t("Speichern"))]);
        d.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        d.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        d.set_default_response(Some("save"));
        d.set_close_response("cancel");
        let w = self.clone();
        let then = Rc::new(then);
        d.connect_response(None, move |_, r| match r {
            "discard" => then(),
            "save" => {
                let then = then.clone();
                w.save(false, move || then());
            }
            _ => {}
        });
        d.present(Some(&self.window));
    }

    fn open_path(self: &Rc<Self>, path: &str, quiet: bool) {
        if !doc().load("open", json!({ "path": path })) {
            if quiet {
                self.prefs.borrow_mut().last_file = None;
            }
            return;
        }
        // only .gramps files are saved back in place; others get "Save as"
        if !doc().path().is_empty() {
            self.prefs.borrow_mut().remember(path);
        } else {
            let mut p = self.prefs.borrow_mut();
            p.recent.retain(|r| r != path);
            p.recent.insert(0, path.to_string());
            p.save();
        }
        self.after_open();
        if !quiet {
            let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            self.say(&tf("„{}“ geöffnet: {} Personen, {} Familien", &[&name, &doc().count("people"), &doc().count("families")]), true);
        }
    }

    fn after_open(self: &Rc<Self>) {
        for (_, p) in self.pages.borrow_mut().drain() {
            self.pages_stack.remove(&p.widget());
        }
        self.stale.borrow_mut().clear();
        self.build_nav();
        self.show_section("people");
        self.update_title();
        self.refresh_menu();
    }

    fn refresh_menu(&self) {
        // the primary menu lists recent files
        self.menu_button.set_menu_model(Some(&self.menu()));
    }

    fn new_tree(self: &Rc<Self>) {
        let w = self.clone();
        self.confirm_discard(move || {
            if doc().load("new", Value::Null) {
                w.after_open();
                if let Some(h) = doc().home() {
                    w.open_person(&h);
                }
                w.current().edit();
            }
        });
    }

    fn open_sample(self: &Rc<Self>) {
        let w = self.clone();
        self.confirm_discard(move || {
            if doc().load("sample", Value::Null) {
                w.after_open();
            }
        });
    }

    fn open_dialog(self: &Rc<Self>) {
        let w = self.clone();
        self.confirm_discard(move || {
            let filter = gtk::FileFilter::new();
            filter.set_name(Some(&t("Stammbäume (.gramps, .gpkg, .ged)")));
            for x in ["*.gramps", "*.gpkg", "*.ged", "*.GED", "*.xml"] {
                filter.add_pattern(x);
            }
            let filters = gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);
            let dialog = gtk::FileDialog::builder().title(t("Stammbaum öffnen …")).filters(&filters).default_filter(&filter).build();
            let w2 = w.clone();
            dialog.open(Some(&w.window), gio::Cancellable::NONE, move |r| {
                if let Some(p) = r.ok().and_then(|f| f.path()) {
                    w2.open_path(&p.to_string_lossy(), false);
                }
            });
        });
    }

    /// Save (in place when possible); `then` runs after a successful save.
    fn save(self: &Rc<Self>, ask: bool, then: impl Fn() + 'static) {
        if !doc().open.get() {
            return;
        }
        let path = doc().path();
        if !ask && !path.is_empty() {
            self.save_to(&path);
            then();
            return;
        }
        let name = if doc().file_name().trim().is_empty() { t("Stammbaum") } else { doc().file_name() };
        let name = name.trim_end_matches(".gramps").to_string();
        let dialog = gtk::FileDialog::builder().title(t("Speichern unter …")).initial_name(format!("{name}.gramps")).build();
        let w = self.clone();
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |r| {
            if let Some(p) = r.ok().and_then(|f| f.path()) {
                let mut p = p.to_string_lossy().to_string();
                if !p.to_lowercase().ends_with(".gramps") {
                    p.push_str(".gramps");
                }
                if w.save_to(&p) {
                    then();
                }
            }
        });
    }

    fn save_to(&self, path: &str) -> bool {
        if doc().run("save", json!({ "path": path })).is_none() {
            return false;
        }
        self.prefs.borrow_mut().remember(path);
        self.update_title();
        self.say(&tf("Gesichert: {}", &[&path]), true);
        true
    }

    fn export(self: &Rc<Self>) {
        if !doc().open.get() {
            return;
        }
        let formats = [("ged", "GEDCOM (.ged)"), ("gramps", "Gramps (.gramps)"), ("gpkg", "Gramps-Paket mit Medien (.gpkg)"), ("xml", "Gramps XML (.gramps.xml)"), ("csv", "Tabelle (.csv)")];
        let labels: Vec<String> = formats.iter().map(|f| t(f.1)).collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let kind = gtk::DropDown::from_strings(&refs);
        kind.update_property(&[gtk::accessible::Property::Label(&t("Format"))]);
        let private = gtk::CheckButton::with_label(&t("Private Einträge weglassen"));
        let living = gtk::CheckButton::with_label(&t("Lebende Personen schützen"));
        living.set_active(true);
        let body = vbox(8);
        body.append(&kind);
        body.append(&private);
        body.append(&living);
        let d = adw::AlertDialog::new(Some(&t("Exportieren")), Some(&t("Gespeichert wird immer der ganze Stammbaum; die Filter gelten nur für den Export.")));
        d.set_extra_child(Some(&body));
        d.add_responses(&[("cancel", &t("Abbrechen")), ("ok", &t("Exportieren …"))]);
        d.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
        d.set_default_response(Some("ok"));
        d.set_close_response("cancel");
        let w = self.clone();
        d.connect_response(None, move |_, r| {
            if r != "ok" {
                return;
            }
            let (value, _) = formats[kind.selected() as usize];
            let ext = doc().types("export").into_iter().find(|e| e.s("value") == value).map(|e| e.s("extension")).unwrap_or_else(|| value.to_string());
            let name = if doc().file_name().trim().is_empty() { t("Stammbaum") } else { doc().file_name() };
            let name = name.trim_end_matches(".gramps").to_string();
            let ext = ext.trim_start_matches('.').to_string();
            let dialog = gtk::FileDialog::builder().title(t("Exportieren …")).initial_name(format!("{name}.{ext}")).build();
            let (w2, p, l) = (w.clone(), private.is_active(), living.is_active());
            dialog.save(Some(&w.window), gio::Cancellable::NONE, move |r| {
                let Some(path) = r.ok().and_then(|f| f.path()) else { return };
                let path = path.to_string_lossy().to_string();
                match core::call("export", json!({ "path": path, "kind": value, "exclude_private": p, "protect_living": l })) {
                    Ok(_) => w2.say(&tf("Exportiert: {}", &[&path]), true),
                    Err(e) => w2.say(&e, false),
                }
            });
        });
        d.present(Some(&self.window));
    }

    fn set_language(self: &Rc<Self>, lang: &str) {
        self.prefs.borrow_mut().lang = lang.to_string();
        self.prefs.borrow().save();
        core::use_lang(lang);
        doc().reload_types();
        for (_, p) in self.pages.borrow_mut().drain() {
            self.pages_stack.remove(&p.widget());
        }
        self.stale.borrow_mut().clear();
        self.search.set_placeholder_text(Some(&format!("{} ({})", t("Personen suchen"), keys("Ctrl+F"))));
        self.build_nav();
        self.refresh_menu();
        self.show_section("settings");
        self.update_title();
    }

    fn shortcuts(&self) {
        let rows = [
            ("Ctrl+N", "Neuer Stammbaum"),
            ("Ctrl+O", "Öffnen …"),
            ("Ctrl+S", "Speichern"),
            ("Ctrl+Shift+S", "Speichern unter …"),
            ("Ctrl+E", "Exportieren …"),
            ("Ctrl+Z", "Rückgängig"),
            ("Ctrl+Shift+Z", "Wiederholen"),
            ("Ctrl+Shift+N", "Neue Person"),
            ("F2", "Bearbeiten …"),
            ("Del", "Löschen"),
            ("Ctrl+F", "Suchen"),
            ("Alt+1 … 9", "Ansicht wechseln"),
            ("Ctrl++ / Ctrl+-", "Vergrößern / Verkleinern"),
            ("F5", "Aktualisieren"),
            ("F11", "Vollbild"),
            ("Ctrl+,", "Einstellungen"),
            ("Ctrl+W", "Fenster schließen"),
            ("Ctrl+?", "Tastenkürzel"),
        ];
        let l = boxed_list();
        for (k, what) in rows {
            let r = adw::ActionRow::builder().title(t(what)).build();
            r.add_suffix(&label(&keys(k), &["dim-label", "monospace"]));
            l.append(&r);
        }
        let d = adw::Dialog::builder().title(t("Tastenkürzel")).content_width(460).content_height(640).build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::new());
        let (scroll, col) = scrolled_column(440);
        col.append(&l);
        view.set_content(Some(&scroll));
        d.set_child(Some(&view));
        d.present(Some(&self.window));
    }

    fn about(&self) {
        let version = core::call("version", Value::Null).map(|v| v.s("version")).unwrap_or_default();
        let a = adw::AboutDialog::builder()
            .application_name("Kintree")
            .application_icon("system-users-symbolic")
            .version(version)
            .comments(t("Freie Ahnenforschung, kompatibel mit Gramps, Gramps Web und GEDCOM."))
            .license_type(gtk::License::MitX11)
            .website("https://github.com/d462r8hj/Kintree")
            .build();
        a.present(Some(&self.window));
    }
}

/// True while a text field has the keyboard focus (then Delete and Ctrl+Z belong to it).
fn typing(window: &adw::ApplicationWindow) -> bool {
    gtk::prelude::GtkWindowExt::focus(window).is_some_and(|f| f.is::<gtk::Text>() || f.is::<gtk::TextView>() || f.is::<gtk::Editable>())
}

type Handler = Box<dyn Fn(&Rc<Win>)>;

fn add_actions(w: &Rc<Win>) {
    let app = w.window.application().expect("an application");
    let action = |name: &str, accels: &[&str], f: Handler| {
        let a = gio::SimpleAction::new(name, None);
        let w2 = w.clone();
        a.connect_activate(move |_, _| f(&w2));
        w.window.add_action(&a);
        if !accels.is_empty() {
            app.set_accels_for_action(&format!("win.{name}"), accels);
        }
    };
    let open_only = |f: fn(&Rc<Win>)| -> Handler {
        Box::new(move |w: &Rc<Win>| {
            if doc().open.get() {
                f(w)
            }
        })
    };
    action("new", &["<Control>n"], Box::new(|w| w.new_tree()));
    action("open", &["<Control>o"], Box::new(|w| w.open_dialog()));
    action("sample", &[], Box::new(|w| w.open_sample()));
    action("save", &["<Control>s"], Box::new(|w| w.save(false, || {})));
    action("save-as", &["<Control><Shift>s"], Box::new(|w| w.save(true, || {})));
    action("export", &["<Control>e"], Box::new(|w| w.export()));
    action("undo", &["<Control>z"], Box::new(|w| {
        if !typing(&w.window) {
            doc().undo()
        }
    }));
    action("redo", &["<Control><Shift>z", "<Control>y"], Box::new(|w| {
        if !typing(&w.window) {
            doc().redo()
        }
    }));
    action("add-person", &["<Control><Shift>n"], open_only(|w| {
        let section = w.section.borrow().clone();
        if section != "people" && w.current().add_new() {
            return;
        }
        if let Some(d) = doc().run("person_add", json!({})) {
            w.open_person(&d["summary"].s("handle"));
            w.current().edit();
        }
    }));
    action("edit", &["F2"], open_only(|w| {
        w.current().edit();
    }));
    action("delete", &["Delete"], open_only(|w| {
        if !typing(&w.window) {
            w.current().delete();
        }
    }));
    action("search", &["<Control>f"], open_only(|w| {
        let section = w.section.borrow().clone();
        if matches!(section.as_str(), "people" | "families" | "events" | "places" | "sources" | "notes" | "repositories") {
            w.current().focus();
        } else {
            w.split.set_show_content(false);
            w.search.grab_focus();
        }
    }));
    action("reload", &["F5"], open_only(|w| w.current().refresh()));
    action("fullscreen", &["F11"], Box::new(|w| w.window.set_fullscreened(!w.window.is_fullscreen())));
    action("preferences", &["<Control>comma"], Box::new(|w| w.select_nav("settings")));
    action("shortcuts", &["<Control>question", "F1"], Box::new(|w| w.shortcuts()));
    action("about", &[], Box::new(|w| w.about()));
    action("close", &["<Control>w", "<Control>q"], Box::new(|w| w.window.close()));
    action("zoom-in", &["<Control>plus", "<Control>equal", "<Control>KP_Add"], open_only(|w| {
        w.current().zoom(1.25);
    }));
    action("zoom-out", &["<Control>minus", "<Control>KP_Subtract"], open_only(|w| {
        w.current().zoom(0.8);
    }));
    let all: Vec<&str> = VIEWS.iter().map(|v| v.0).chain(LISTS).collect();
    for (i, key) in all.into_iter().enumerate().take(9) {
        let key = key.to_string();
        let a = gio::SimpleAction::new(&format!("view-{}", i + 1), None);
        let w2 = w.clone();
        a.connect_activate(move |_, _| w2.select_nav(&key));
        w.window.add_action(&a);
        app.set_accels_for_action(&format!("win.view-{}", i + 1), &[&format!("<Alt>{}", i + 1)]);
    }
    let recent = gio::SimpleAction::new("recent", Some(glib::VariantTy::INT32));
    {
        let w2 = w.clone();
        recent.connect_activate(move |_, v| {
            let i = v.and_then(|v| v.get::<i32>()).unwrap_or(0) as usize;
            let list: Vec<String> = w2.prefs.borrow().recent.iter().filter(|r| std::path::Path::new(r).exists()).cloned().collect();
            if let Some(p) = list.get(i).cloned() {
                let w3 = w2.clone();
                w2.confirm_discard(move || w3.open_path(&p, false));
            }
        });
    }
    w.window.add_action(&recent);
}

fn screenshot(window: &adw::ApplicationWindow, png: &std::path::Path) -> Result<(), String> {
    // an open dialog is not part of the window's own picture: take the dialog then
    let widget: gtk::Widget = match window.visible_dialog() {
        Some(d) => d.child().ok_or("empty dialog")?,
        None => window.clone().upcast(),
    };
    let (w, h) = (widget.width() as f64, widget.height() as f64);
    let paintable = gtk::WidgetPaintable::new(Some(&widget));
    let snapshot = gtk::Snapshot::new();
    paintable.snapshot(&snapshot, w, h);
    let node = snapshot.to_node().ok_or("nothing rendered")?;
    let renderer = window.native().and_then(|n| n.renderer()).ok_or("no renderer")?;
    renderer.render_texture(&node, None).save_to_png(png).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    /// Every German text the GTK app shows has an English translation.
    #[test]
    fn texts_are_translated() {
        let mut keys: Vec<String> = Vec::new();
        for file in ["main.rs", "people.rs", "editors.rs", "charts.rs", "lists.rs", "util.rs"] {
            let src = std::fs::read_to_string(format!("{}/src/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
            for pat in ["t(\"", "tf(\""] {
                for (i, _) in src.match_indices(pat) {
                    if src[..i].chars().last().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let rest = &src[i + pat.len()..];
                    if let Some(end) = rest.find('"') {
                        keys.push(rest[..end].to_string());
                    }
                }
            }
        }
        // texts from tables
        for (_, l, _) in super::VIEWS {
            keys.push(l.into());
        }
        for k in super::LISTS {
            let (a, b, _) = super::lists::kind_info(k);
            keys.push(a.into());
            keys.push(b.into());
        }
        for k in [
            "Vater", "Mutter", "Partner", "Kind", "Geschwister", "Vater hinzufügen", "Mutter hinzufügen", "Großvater", "Großmutter", "Urgroßvater", "Urgroßmutter", "Fundstellen", "Medien",
            "GEDCOM (.ged)", "Gramps (.gramps)", "Gramps-Paket mit Medien (.gpkg)", "Gramps XML (.gramps.xml)", "Tabelle (.csv)", "Neuer Stammbaum", "Öffnen …", "Speichern", "Speichern unter …",
            "Exportieren …", "Rückgängig", "Wiederholen", "Neue Person", "Bearbeiten …", "Löschen", "Suchen", "Ansicht wechseln", "Vergrößern / Verkleinern", "Aktualisieren", "Vollbild",
            "Einstellungen", "Fenster schließen", "Tastenkürzel",
        ] {
            keys.push(k.into());
        }
        keys.sort();
        keys.dedup();
        let missing: Vec<&String> = keys.iter().filter(|k| !k.is_empty() && !super::core::known(k)).collect();
        assert!(missing.is_empty(), "{} texts without English translation:\n{}", missing.len(), missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n"));
    }
}
