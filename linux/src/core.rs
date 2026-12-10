//! The open family tree as the window sees it: thin layer over the core's JSON commands
//! (`kintree_core::call`, see docs/core-api.md), texts and the app's own settings.

use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Display;
use std::path::PathBuf;
use std::sync::OnceLock;

// ---------------------------------------------------------------- calls

/// Runs one core command. `args` is an object (or null).
pub fn call(cmd: &str, args: Value) -> Result<Value, String> {
    let mut req = if args.is_object() { args } else { json!({}) };
    req["cmd"] = json!(cmd);
    let reply: Value = serde_json::from_str(&kintree_core::call(&req.to_string())).map_err(|e| e.to_string())?;
    if reply["ok"].as_bool() == Some(true) {
        Ok(reply["data"].clone())
    } else {
        Err(reply["error"].as_str().unwrap_or("?").to_string())
    }
}

/// Short accessors for JSON replies.
pub trait J {
    fn s(&self, key: &str) -> String;
    fn b(&self, key: &str) -> bool;
    fn n(&self, key: &str) -> i64;
    fn a(&self, key: &str) -> Vec<Value>;
}

impl J for Value {
    fn s(&self, key: &str) -> String {
        match self.get(key) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => String::new(),
        }
    }
    fn b(&self, key: &str) -> bool {
        self.get(key).and_then(Value::as_bool).unwrap_or(false)
    }
    fn n(&self, key: &str) -> i64 {
        self.get(key).and_then(Value::as_i64).unwrap_or(0)
    }
    fn a(&self, key: &str) -> Vec<Value> {
        self.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
    }
}

// ---------------------------------------------------------------- document

type Listener = Box<dyn Fn()>;
type Toaster = Box<dyn Fn(&str, bool)>;

/// The open tree: info, pickers and the selected person, with change notifications.
#[derive(Default)]
pub struct Doc {
    pub info: RefCell<Value>,
    pub types: RefCell<Value>,
    pub selected: RefCell<Option<String>>,
    pub open: Cell<bool>,
    changed: RefCell<Vec<Listener>>,
    selection: RefCell<Vec<Listener>>,
    toast: RefCell<Option<Toaster>>,
}

thread_local! {
    static DOC: &'static Doc = Box::leak(Box::default());
}

pub fn doc() -> &'static Doc {
    DOC.with(|d| *d)
}

impl Doc {
    pub fn on_changed(&self, f: impl Fn() + 'static) {
        self.changed.borrow_mut().push(Box::new(f));
    }
    pub fn on_selection(&self, f: impl Fn() + 'static) {
        self.selection.borrow_mut().push(Box::new(f));
    }
    pub fn on_toast(&self, f: impl Fn(&str, bool) + 'static) {
        *self.toast.borrow_mut() = Some(Box::new(f));
    }
    pub fn say(&self, text: &str, ok: bool) {
        if let Some(f) = self.toast.borrow().as_ref() {
            f(text, ok);
        }
    }
    fn fire_changed(&self) {
        for f in self.changed.borrow().iter() {
            f();
        }
    }
    fn fire_selection(&self) {
        for f in self.selection.borrow().iter() {
            f();
        }
    }

    pub fn dirty(&self) -> bool {
        self.info.borrow().b("dirty")
    }
    pub fn file_name(&self) -> String {
        self.info.borrow().s("file_name")
    }
    pub fn path(&self) -> String {
        self.info.borrow().s("path")
    }
    pub fn home(&self) -> Option<String> {
        Some(self.info.borrow().s("home")).filter(|h| !h.is_empty())
    }
    pub fn count(&self, kind: &str) -> i64 {
        self.info.borrow()["counts"][kind].as_i64().unwrap_or(0)
    }
    pub fn selected(&self) -> Option<String> {
        self.selected.borrow().clone()
    }
    pub fn types(&self, list: &str) -> Vec<Value> {
        self.types.borrow().a(list)
    }
    /// Label of a value in one of the picker lists.
    pub fn label(&self, list: &str, value: &str) -> String {
        self.types(list).iter().find(|o| o.s("value") == value).map(|o| o.s("label")).unwrap_or_else(|| value.to_string())
    }

    pub fn reload_types(&self) {
        *self.types.borrow_mut() = call("types", Value::Null).unwrap_or_default();
    }

    fn update(&self, info: Option<Value>) {
        let info = match info {
            Some(i) if i.get("counts").is_some() => i,
            _ => call("info", Value::Null).unwrap_or_default(),
        };
        *self.info.borrow_mut() = info;
        let sel = self.selected();
        if sel.as_deref().is_some_and(|h| !exists(h)) || sel.is_none() {
            *self.selected.borrow_mut() = self.home();
        }
    }

    /// Runs a changing command and refreshes; errors become a toast.
    pub fn run(&self, cmd: &str, args: Value) -> Option<Value> {
        match call(cmd, args) {
            Ok(data) => {
                self.update(None);
                self.fire_changed();
                Some(data)
            }
            Err(e) => {
                self.say(&e, false);
                None
            }
        }
    }

    /// new, sample or open: the tree is replaced.
    pub fn load(&self, cmd: &str, args: Value) -> bool {
        match call(cmd, args) {
            Ok(info) => {
                self.update(Some(info));
                self.open.set(true);
                *self.selected.borrow_mut() = self.home();
                self.fire_changed();
                self.fire_selection();
                true
            }
            Err(e) => {
                self.say(&e, false);
                false
            }
        }
    }

    pub fn select(&self, handle: Option<String>) {
        if handle == self.selected() {
            return;
        }
        *self.selected.borrow_mut() = handle;
        self.fire_selection();
    }

    pub fn person(&self, handle: &str) -> Option<Value> {
        call("person", json!({ "handle": handle })).ok()
    }

    pub fn list(&self, kind: &str, query: &str) -> Vec<Value> {
        call("list", json!({ "kind": kind, "query": query })).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
    }

    pub fn undo(&self) {
        if self.info.borrow().b("can_undo") {
            self.run("undo", Value::Null);
        }
    }
    pub fn redo(&self) {
        if self.info.borrow().b("can_redo") {
            self.run("redo", Value::Null);
        }
    }
}

fn exists(handle: &str) -> bool {
    call("get", json!({ "kind": "people", "handle": handle })).is_ok()
}

// ---------------------------------------------------------------- texts

thread_local! {
    static ENGLISH: Cell<bool> = const { Cell::new(false) };
}

/// Texts only the desktop apps show: the Windows app's table (shared) and the Linux app's own.
fn extra() -> &'static HashMap<String, String> {
    static E: OnceLock<HashMap<String, String>> = OnceLock::new();
    E.get_or_init(|| {
        let mut m: HashMap<String, String> = serde_json::from_str(include_str!("../../windows/Kintree/Strings/windows.json")).unwrap_or_default();
        let linux: HashMap<String, String> = serde_json::from_str(include_str!("../strings/linux.json")).unwrap_or_default();
        m.extend(linux);
        m
    })
}

/// "" = like the system, "de" or "en".
pub fn use_lang(choice: &str) {
    let en = match choice {
        "en" => true,
        "de" => false,
        _ => kintree_core::i18n::system_lang() == kintree_core::i18n::Lang::En,
    };
    ENGLISH.with(|e| e.set(en));
    let _ = call("set_lang", json!({ "lang": if en { "en" } else { "de" } }));
}

pub fn english() -> bool {
    ENGLISH.with(|e| e.get())
}

/// Translate a German text.
pub fn t(de: &str) -> String {
    if !english() || de.is_empty() {
        return de.to_string();
    }
    if let Some(en) = extra().get(de) {
        return en.clone();
    }
    kintree_core::i18n::trs(de)
}

/// Translate and fill "{}" placeholders in order.
pub fn tf(de: &str, args: &[&dyn Display]) -> String {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    kintree_core::i18n::fill(&t(de), &args)
}

/// Is there an English text for this German key? (for the test)
#[cfg(test)]
pub fn known(de: &str) -> bool {
    extra().contains_key(de) || kintree_core::i18n::with_lang(kintree_core::i18n::Lang::En, || kintree_core::i18n::trs(de) != de)
}

/// Shortcut text in the current language.
pub fn keys(s: &str) -> String {
    if english() {
        s.replace("Entf", "Del")
    } else {
        s.replace("Ctrl", "Strg").replace("Shift", "Umschalt").replace("Del", "Entf")
    }
}

// ---------------------------------------------------------------- settings

/// Settings of the Linux app: ~/.config/kintree/gtk.json (KINTREE_CONFIG_DIR overrides the folder, for tests).
#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
#[serde(default)]
pub struct Prefs {
    pub lang: String,
    pub last_file: Option<String>,
    pub recent: Vec<String>,
    pub generations: i64,
}

fn prefs_path() -> PathBuf {
    let dir = std::env::var("KINTREE_CONFIG_DIR")
        .ok()
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| gtk::glib::user_config_dir().join("kintree"));
    dir.join("gtk.json")
}

impl Prefs {
    pub fn load() -> Prefs {
        let mut p: Prefs = std::fs::read_to_string(prefs_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        if !(3..=6).contains(&p.generations) {
            p.generations = 4;
        }
        p
    }
    pub fn save(&self) {
        let path = prefs_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, s);
        }
    }
    pub fn remember(&mut self, path: &str) {
        self.last_file = Some(path.to_string());
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_string());
        self.recent.truncate(8);
        self.save();
    }
}
