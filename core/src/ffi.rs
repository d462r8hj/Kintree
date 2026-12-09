//! JSON call interface for native front ends (WinUI, SwiftUI, GTK).
//!
//! One function, `kt_call`, takes a JSON request `{"cmd": "...", ...arguments}` and returns
//! `{"ok": true, "data": ...}` or `{"ok": false, "error": "..."}`. The returned string must be
//! released with `kt_free`. The open family tree lives in the library (one document per
//! process), together with its undo/redo history. Every command is listed in `docs/core-api.md`.

use crate::date::Date;
use crate::i18n::{self, Lang};
use crate::model::{Database, Gender, Handle, Person};
use crate::{io, sample, tools, types};
use serde_json::{json, Value};
use std::ffi::{c_char, CStr, CString};
use std::sync::Mutex;

const UNDO_LIMIT: usize = 100;

#[derive(Default)]
struct Session {
    db: Database,
    undo: Vec<Database>,
    redo: Vec<Database>,
    dirty: bool,
    file_name: String,
}

impl Session {
    fn snapshot(&mut self) {
        self.undo.push(self.db.clone());
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }
    fn replace(&mut self, db: Database, file_name: String) {
        self.undo.push(std::mem::replace(&mut self.db, db));
        self.redo.clear();
        self.dirty = false;
        self.file_name = file_name;
    }
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

/// Run one command (Rust entry point; `kt_call` wraps it for C).
pub fn call(request: &str) -> String {
    let reply = match serde_json::from_str::<Value>(request) {
        Ok(req) => {
            let mut guard = SESSION.lock().unwrap_or_else(|e| e.into_inner());
            let s = guard.get_or_insert_with(Session::default);
            let cmd = req.get("cmd").and_then(Value::as_str).unwrap_or("").to_string();
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| dispatch(s, &cmd, &req))) {
                Ok(Ok(data)) => json!({ "ok": true, "data": data }),
                Ok(Err(e)) => json!({ "ok": false, "error": e }),
                Err(_) => json!({ "ok": false, "error": format!("internal error in '{cmd}'") }),
            }
        }
        Err(e) => json!({ "ok": false, "error": format!("invalid request: {e}") }),
    };
    reply.to_string()
}

/// C entry point: `request` is UTF-8 JSON; the result must be freed with `kt_free`.
///
/// # Safety
/// `request` must be a valid, NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn kt_call(request: *const c_char) -> *mut c_char {
    let req = if request.is_null() {
        String::new()
    } else {
        CStr::from_ptr(request).to_string_lossy().into_owned()
    };
    let out = call(&req);
    CString::new(out).unwrap_or_else(|_| CString::new("{\"ok\":false,\"error\":\"NUL in reply\"}").unwrap()).into_raw()
}

/// Release a string returned by `kt_call`.
///
/// # Safety
/// `s` must come from `kt_call` and must not be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn kt_free(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

// ---------------------------------------------------------------- helpers

type R = Result<Value, String>;

fn arg<'a>(req: &'a Value, key: &str) -> Result<&'a str, String> {
    req.get(key).and_then(Value::as_str).ok_or_else(|| format!("missing argument '{key}'"))
}
fn opt<'a>(req: &'a Value, key: &str) -> Option<&'a str> {
    req.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}
fn flag(req: &Value, key: &str) -> bool {
    req.get(key).and_then(Value::as_bool).unwrap_or(false)
}
fn num(req: &Value, key: &str, default: usize) -> usize {
    req.get(key).and_then(Value::as_u64).map(|n| n as usize).unwrap_or(default)
}
fn to_value<T: serde::Serialize>(t: &T) -> Value {
    serde_json::to_value(t).unwrap_or(Value::Null)
}
fn person<'a>(db: &'a Database, h: &str) -> Result<&'a Person, String> {
    db.people.get(h).ok_or_else(|| format!("unknown person '{h}'"))
}
fn name_of(p: &Person) -> String {
    let n = p.name.full();
    if n == "Unbenannt" { i18n::tr("Unbenannt").to_string() } else { n }
}
fn gender_code(g: Gender) -> &'static str {
    g.gramps()
}
fn parse_gender(s: Option<&str>) -> Gender {
    match s {
        Some("M") | Some("male") => Gender::Male,
        Some("F") | Some("female") => Gender::Female,
        _ => Gender::Unknown,
    }
}
fn date_value(d: &Date) -> Value {
    json!({ "date": to_value(d), "display": d.display(), "edit": d.edit_text(), "year": d.year(), "sort": d.sort_key() })
}

/// Short form of a person for lists, trees and links.
fn summary(db: &Database, p: &Person) -> Value {
    let birth = db.birth(p);
    let death = db.death(p);
    json!({
        "handle": p.handle,
        "id": p.id,
        "name": name_of(p),
        "first": p.name.first,
        "surname": p.name.surname(),
        "sortable": p.name.sortable(),
        "gender": gender_code(p.gender),
        "lifespan": db.lifespan(p),
        "birth": birth.map(|e| e.date.display()).unwrap_or_default(),
        "birth_place": birth.and_then(|e| e.place.as_ref()).map(|h| db.place_title(h)).unwrap_or_default(),
        "death": death.map(|e| e.date.display()).unwrap_or_default(),
        "living": tools::is_living(db, p),
        "private": p.private,
        "home": db.header.home_person.as_deref() == Some(p.handle.as_str()),
    })
}
fn summary_of(db: &Database, h: &Option<Handle>) -> Value {
    h.as_ref().and_then(|h| db.people.get(h)).map(|p| summary(db, p)).unwrap_or(Value::Null)
}

fn event_value(db: &Database, h: &Handle, role: &str) -> Value {
    match db.events.get(h) {
        Some(e) => json!({
            "handle": e.handle,
            "id": e.id,
            "type": e.etype,
            "label": types::event_label(&e.etype),
            "symbol": types::event_symbol(&e.etype),
            "role": role,
            "date": date_value(&e.date),
            "place": e.place,
            "place_title": e.place.as_ref().map(|p| db.place_title(p)).unwrap_or_default(),
            "description": e.description,
            "cause": e.cause,
            "private": e.private,
            "participants": db.event_participants(h),
            "object": to_value(e),
        }),
        None => Value::Null,
    }
}

fn notes_value(db: &Database, hs: &[Handle]) -> Value {
    Value::Array(
        hs.iter()
            .filter_map(|h| db.notes.get(h))
            .map(|n| json!({ "handle": n.handle, "type": n.ntype, "label": types::note_type_label(&n.ntype), "text": n.text }))
            .collect(),
    )
}

/// Everything a person page shows.
fn person_detail(db: &Database, h: &str) -> R {
    let p = person(db, h)?;
    let (father, mother) = db.parents(&p.handle);
    let mut events: Vec<(i64, Value)> = p
        .event_refs
        .iter()
        .map(|r| (db.events.get(&r.hlink).map(|e| e.date.sort_key()).unwrap_or(i64::MAX), event_value(db, &r.hlink, &r.role)))
        .collect();
    events.sort_by_key(|(k, _)| *k);
    let families: Vec<Value> = db
        .partnerships(&p.handle)
        .into_iter()
        .map(|(fam, spouse)| {
            let f = db.families.get(&fam);
            json!({
                "handle": fam,
                "rel_type": f.map(|f| f.rel_type.clone()).unwrap_or_default(),
                "rel_label": f.map(|f| types::rel_label(&f.rel_type)).unwrap_or_default(),
                "spouse": summary_of(db, &spouse),
                "children": f.map(|f| f.children.iter().filter_map(|c| db.people.get(&c.hlink)).map(|c| summary(db, c)).collect::<Vec<_>>()).unwrap_or_default(),
                "events": f.map(|f| f.event_refs.iter().map(|r| event_value(db, &r.hlink, &r.role)).collect::<Vec<_>>()).unwrap_or_default(),
            })
        })
        .collect();
    Ok(json!({
        "summary": summary(db, p),
        "person": to_value(p),
        "father": summary_of(db, &father),
        "mother": summary_of(db, &mother),
        "parent_family": db.main_parent_family(&p.handle),
        "siblings": db.siblings(&p.handle).iter().filter_map(|h| db.people.get(h)).map(|s| summary(db, s)).collect::<Vec<_>>(),
        "families": families,
        "events": events.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
        "notes": notes_value(db, &p.notes),
        "associations": p.associations.iter().map(|a| json!({ "rel": a.rel, "person": summary_of(db, &Some(a.hlink.clone())) })).collect::<Vec<_>>(),
        "tags": p.tags.iter().filter_map(|t| db.tags.get(t)).map(|t| json!({ "handle": t.handle, "name": t.name, "color": t.color })).collect::<Vec<_>>(),
    }))
}

/// Ancestors in Ahnentafel numbering (1 = person, 2 = father, 3 = mother, …).
fn pedigree(db: &Database, h: &str, generations: usize) -> R {
    person(db, h)?;
    let mut out = Vec::new();
    let mut level: Vec<(u64, Option<Handle>)> = vec![(1, Some(h.to_string()))];
    for gen in 0..generations.max(1) {
        let mut next = Vec::new();
        for (n, ph) in &level {
            if let Some(p) = ph.as_ref().and_then(|x| db.people.get(x)) {
                let mut v = summary(db, p);
                v["n"] = json!(n);
                v["generation"] = json!(gen);
                out.push(v);
                let (f, m) = db.parents(&p.handle);
                next.push((n * 2, f));
                next.push((n * 2 + 1, m));
            }
        }
        if next.iter().all(|(_, x)| x.is_none()) {
            break;
        }
        level = next;
    }
    Ok(json!({ "nodes": out }))
}

/// Descendants as a nested tree.
fn descendants(db: &Database, h: &str, depth: usize) -> Value {
    let Some(p) = db.people.get(h) else { return Value::Null };
    let mut v = summary(db, p);
    if depth > 0 {
        v["families"] = Value::Array(
            db.partnerships(&p.handle)
                .into_iter()
                .map(|(fam, spouse)| {
                    let kids = db
                        .families
                        .get(&fam)
                        .map(|f| f.children.iter().map(|c| descendants(db, &c.hlink, depth - 1)).filter(|c| !c.is_null()).collect())
                        .unwrap_or_default();
                    json!({ "handle": fam, "spouse": summary_of(db, &spouse), "children": Value::Array(kids) })
                })
                .collect(),
        );
    }
    v
}

fn counts(db: &Database) -> Value {
    json!({
        "people": db.people.len(), "families": db.families.len(), "events": db.events.len(),
        "places": db.places.len(), "sources": db.sources.len(), "citations": db.citations.len(),
        "notes": db.notes.len(), "media": db.media.len(), "repositories": db.repositories.len(),
        "tags": db.tags.len(),
    })
}

fn info(s: &Session) -> Value {
    json!({
        "file_name": s.file_name,
        "path": s.db.path.as_ref().map(|p| p.display().to_string()),
        "dirty": s.dirty,
        "can_undo": !s.undo.is_empty(),
        "can_redo": !s.redo.is_empty(),
        "home": s.db.home_or_first(),
        "header": to_value(&s.db.header),
        "counts": counts(&s.db),
    })
}

/// A label for any object, as lists show it.
fn label(db: &Database, kind: &str, v: &Value) -> String {
    let st = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    match kind {
        "families" => db.families.get(&st("handle")).map(|f| db.family_label(f)).unwrap_or_default(),
        "events" => format!("{} {}", types::event_label(&st("etype")), db.events.get(&st("handle")).map(|e| e.date.display()).unwrap_or_default()).trim().to_string(),
        "places" => db.place_title(&st("handle")),
        "sources" => st("title"),
        "citations" => {
            let src = v.get("source").and_then(Value::as_str).and_then(|h| db.sources.get(h)).map(|s| s.title.clone()).unwrap_or_default();
            [src, st("page")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ")
        }
        "notes" => st("text").lines().next().unwrap_or("").chars().take(80).collect(),
        "media" => if st("desc").is_empty() { st("path") } else { st("desc") },
        "repositories" | "tags" => st("name"),
        _ => String::new(),
    }
}

macro_rules! by_kind {
    ($db:expr, $kind:expr, |$map:ident| $body:expr) => {
        match $kind {
            "people" => { let $map = &mut $db.people; $body }
            "families" => { let $map = &mut $db.families; $body }
            "events" => { let $map = &mut $db.events; $body }
            "places" => { let $map = &mut $db.places; $body }
            "sources" => { let $map = &mut $db.sources; $body }
            "citations" => { let $map = &mut $db.citations; $body }
            "notes" => { let $map = &mut $db.notes; $body }
            "media" => { let $map = &mut $db.media; $body }
            "repositories" => { let $map = &mut $db.repositories; $body }
            "tags" => { let $map = &mut $db.tags; $body }
            k => Err(format!("unknown kind '{k}'")),
        }
    };
}

fn list(db: &mut Database, kind: &str, query: &str) -> R {
    let q = query.to_lowercase();
    if kind == "people" {
        let rows: Vec<Value> = db
            .people_sorted()
            .into_iter()
            .map(|p| summary(db, p))
            .filter(|v| q.is_empty() || v.to_string().to_lowercase().contains(&q))
            .collect();
        return Ok(Value::Array(rows));
    }
    let all: Vec<Value> = by_kind!(db, kind, |m| Ok::<Vec<Value>, String>(m.values().map(to_value).collect()))?;
    let mut rows: Vec<Value> = all
        .into_iter()
        .map(|mut v| {
            v["label"] = json!(label(db, kind, &v));
            v
        })
        .filter(|v| q.is_empty() || v["label"].as_str().unwrap_or("").to_lowercase().contains(&q) || v.to_string().to_lowercase().contains(&q))
        .collect();
    rows.sort_by_key(|v| v["label"].as_str().unwrap_or("").to_lowercase());
    Ok(Value::Array(rows))
}

fn object(db: &mut Database, kind: &str, h: &str) -> R {
    let v: Option<Value> = by_kind!(db, kind, |m| Ok::<Option<Value>, String>(m.get(h).map(to_value)))?;
    let mut v = v.ok_or_else(|| format!("unknown {kind} '{h}'"))?;
    v["label"] = json!(label(db, kind, &v));
    Ok(v)
}

/// Replace an object with the edited version the front end sends back.
fn update(db: &mut Database, kind: &str, obj: &Value) -> R {
    let h = obj.get("handle").and_then(Value::as_str).ok_or("object without handle")?.to_string();
    let now = crate::model::now_ts();
    by_kind!(db, kind, |m| {
        if !m.contains_key(&h) {
            return Err(format!("unknown {kind} '{h}'"));
        }
        let mut new = serde_json::from_value(obj.clone()).map_err(|e| format!("invalid {kind}: {e}"))?;
        set_change(&mut new, now);
        m.insert(h.clone(), new);
        Ok(())
    })?;
    Ok(json!(h))
}

trait Changed {
    fn set(&mut self, ts: i64);
}
macro_rules! changed {
    ($($t:ty),*) => { $(impl Changed for $t { fn set(&mut self, ts: i64) { self.change = ts; } })* };
}
changed!(
    crate::model::Person, crate::model::Family, crate::model::Event, crate::model::Place, crate::model::Source,
    crate::model::Citation, crate::model::Note, crate::model::Media, crate::model::Repository, crate::model::Tag
);
fn set_change<T: Changed>(t: &mut T, ts: i64) {
    t.set(ts);
}

fn delete(db: &mut Database, kind: &str, h: &str) -> R {
    match kind {
        "people" => {
            person(db, h)?;
            db.delete_person(&h.to_string());
        }
        _ => {
            let removed: bool = by_kind!(db, kind, |m| Ok::<bool, String>(m.remove(h).is_some()))?;
            if !removed {
                return Err(format!("unknown {kind} '{h}'"));
            }
            unlink(db, h);
        }
    }
    db.repair_links();
    Ok(Value::Null)
}

/// Remove references to a deleted object everywhere.
fn unlink(db: &mut Database, h: &str) {
    let drop = |v: &mut Vec<Handle>| v.retain(|x| x != h);
    for p in db.people.values_mut() {
        p.event_refs.retain(|r| r.hlink != h);
        p.associations.retain(|a| a.hlink != h);
        p.parent_in.retain(|x| x != h);
        p.child_of.retain(|x| x != h);
        for v in [&mut p.media, &mut p.notes, &mut p.citations, &mut p.tags] {
            drop(v);
        }
    }
    for f in db.families.values_mut() {
        f.event_refs.retain(|r| r.hlink != h);
        f.children.retain(|c| c.hlink != h);
        for v in [&mut f.media, &mut f.notes, &mut f.citations, &mut f.tags] {
            drop(v);
        }
    }
    for e in db.events.values_mut() {
        if e.place.as_deref() == Some(h) {
            e.place = None;
        }
        for v in [&mut e.notes, &mut e.citations, &mut e.media, &mut e.tags] {
            drop(v);
        }
    }
    for p in db.places.values_mut() {
        for v in [&mut p.enclosed_by, &mut p.notes, &mut p.citations, &mut p.media, &mut p.tags] {
            drop(v);
        }
    }
    for s in db.sources.values_mut() {
        s.repo_refs.retain(|r| r.hlink != h);
        for v in [&mut s.notes, &mut s.media, &mut s.tags] {
            drop(v);
        }
    }
    for c in db.citations.values_mut() {
        if c.source.as_deref() == Some(h) {
            c.source = None;
        }
        for v in [&mut c.notes, &mut c.media, &mut c.tags] {
            drop(v);
        }
    }
    for m in db.media.values_mut() {
        for v in [&mut m.notes, &mut m.citations, &mut m.tags] {
            drop(v);
        }
    }
    for r in db.repositories.values_mut() {
        for v in [&mut r.notes, &mut r.tags] {
            drop(v);
        }
    }
    for n in db.notes.values_mut() {
        drop(&mut n.tags);
    }
    if db.header.home_person.as_deref() == Some(h) {
        db.header.home_person = None;
    }
    db.header.bookmarks.retain(|x| x != h);
}

/// Translated type lists for pickers.
fn type_lists() -> Value {
    let pairs = |l: &[(&str, &str)], f: fn(&str) -> String| -> Value {
        Value::Array(l.iter().map(|(k, _)| json!({ "value": k, "label": f(k) })).collect())
    };
    json!({
        "events": types::EVENT_TYPES.iter().map(|(k, _, _, fam)| json!({ "value": k, "label": types::event_label(k), "family": fam })).collect::<Vec<_>>(),
        "family_relations": pairs(types::FAMILY_REL_TYPES, types::rel_label),
        "places": pairs(types::PLACE_TYPES, types::place_type_label),
        "notes": pairs(types::NOTE_TYPES, types::note_type_label),
        "confidence": (0..5u8).map(|c| json!({ "value": c, "label": i18n::tr(types::confidence_label(c)) })).collect::<Vec<_>>(),
        "genders": [
            { "value": "M", "label": Gender::Male.label() },
            { "value": "F", "label": Gender::Female.label() },
            { "value": "U", "label": Gender::Unknown.label() },
        ],
        "export": io::EXPORT_KINDS.iter().map(|(k, ext)| json!({ "value": k, "extension": ext })).collect::<Vec<_>>(),
    })
}

fn unused_value(u: &tools::Unused) -> Value {
    json!({
        "total": u.total(),
        "events": u.events, "places": u.places, "sources": u.sources, "citations": u.citations,
        "notes": u.notes, "media": u.media, "repositories": u.repositories, "families": u.families,
    })
}

// ---------------------------------------------------------------- commands

fn dispatch(s: &mut Session, cmd: &str, req: &Value) -> R {
    match cmd {
        "version" => Ok(json!({ "version": env!("CARGO_PKG_VERSION"), "api": 1 })),
        "set_lang" => {
            let l = match opt(req, "lang") {
                Some(l) if l.to_lowercase().starts_with("de") => Lang::De,
                Some(_) => Lang::En,
                None => i18n::system_lang(),
            };
            i18n::set_lang(l);
            Ok(json!(if l == Lang::De { "de" } else { "en" }))
        }
        "tr" => Ok(json!(i18n::trs(arg(req, "text")?))),
        "types" => Ok(type_lists()),

        // ---- document
        "info" => Ok(info(s)),
        "new" => {
            let mut db = Database::default();
            let h = db.add_person("", "", Gender::Unknown);
            db.header.home_person = Some(h);
            s.replace(db, i18n::tr("Neuer Stammbaum").to_string());
            Ok(info(s))
        }
        "sample" => {
            s.replace(sample::sample_database(), i18n::tr("Familie Brandt (Beispiel)").to_string());
            Ok(info(s))
        }
        "open" => {
            let path = std::path::PathBuf::from(arg(req, "path")?);
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let bytes = std::fs::read(&path).map_err(|e| crate::tf!("Konnte „{}“ nicht öffnen: {}", name, e))?;
            let mut db = io::import_any(&name, &bytes).map_err(|e| crate::tf!("Konnte „{}“ nicht öffnen: {}", name, e))?;
            if name.to_lowercase().ends_with(".gramps") {
                db.path = Some(path.clone());
            }
            s.replace(db, io::display_name(&name));
            Ok(info(s))
        }
        "save" => {
            let path = match opt(req, "path") {
                Some(p) => std::path::PathBuf::from(p),
                None => s.db.path.clone().ok_or("no file yet: pass 'path'")?,
            };
            io::write_replacing(&path, &io::export_bytes(&s.db, "gramps", false, false))
                .map_err(|e| crate::tf!("Konnte nicht sichern: {}", e))?;
            if let Some(stem) = path.file_name() {
                s.file_name = io::display_name(&stem.to_string_lossy());
            }
            s.db.path = Some(path);
            s.dirty = false;
            Ok(info(s))
        }
        "export" => {
            let path = arg(req, "path")?;
            let kind = opt(req, "kind").unwrap_or("gramps");
            let bytes = io::export_bytes(&s.db, kind, flag(req, "exclude_private"), flag(req, "protect_living"));
            std::fs::write(path, bytes).map_err(|e| e.to_string())?;
            Ok(json!(path))
        }
        "undo" => {
            let prev = s.undo.pop().ok_or("nothing to undo")?;
            s.redo.push(std::mem::replace(&mut s.db, prev));
            s.dirty = true;
            Ok(info(s))
        }
        "redo" => {
            let next = s.redo.pop().ok_or("nothing to redo")?;
            s.undo.push(std::mem::replace(&mut s.db, next));
            s.dirty = true;
            Ok(info(s))
        }
        "header_update" => {
            let header = serde_json::from_value(req.get("header").cloned().unwrap_or_default()).map_err(|e| e.to_string())?;
            s.snapshot();
            s.db.header = header;
            Ok(info(s))
        }
        "set_home" => {
            let h = arg(req, "handle")?;
            person(&s.db, h)?;
            s.snapshot();
            s.db.header.home_person = Some(h.to_string());
            Ok(Value::Null)
        }

        // ---- people
        "person" => person_detail(&s.db, arg(req, "handle")?),
        "person_add" => {
            s.snapshot();
            let h = match (opt(req, "family"), opt(req, "relative_of")) {
                (Some(fam), _) => {
                    // new child of this family, with the father's surname
                    let f = s.db.families.get(fam).cloned().ok_or_else(|| format!("unknown family '{fam}'"))?;
                    let sur = f.father.as_ref().and_then(|h| s.db.people.get(h)).map(|p| p.name.surname()).unwrap_or_default();
                    let n = s.db.add_person("", &sur, Gender::Unknown);
                    s.db.add_child(&fam.to_string(), &n);
                    n
                }
                (None, Some(of)) => {
                    let kind = opt(req, "kind").unwrap_or("child");
                    s.db.add_relative(&of.to_string(), kind).ok_or_else(|| format!("unknown person '{of}'"))?
                }
                (None, None) => s.db.add_person(opt(req, "first").unwrap_or(""), opt(req, "surname").unwrap_or(""), parse_gender(opt(req, "gender"))),
            };
            if opt(req, "relative_of").is_some() || opt(req, "family").is_some() {
                let p = s.db.people.get_mut(&h).unwrap();
                if let Some(first) = opt(req, "first") {
                    p.name.first = first.to_string();
                }
                if let Some(sur) = opt(req, "surname") {
                    *p.name.surname_mut() = sur.to_string();
                }
                if opt(req, "gender").is_some() {
                    p.gender = parse_gender(opt(req, "gender"));
                }
            }
            if s.db.header.home_person.is_none() {
                s.db.header.home_person = Some(h.clone());
            }
            person_detail(&s.db, &h)
        }
        "pedigree" => pedigree(&s.db, arg(req, "handle")?, num(req, "generations", 4)),
        "descendants" => {
            let h = arg(req, "handle")?;
            person(&s.db, h)?;
            Ok(descendants(&s.db, h, num(req, "generations", 3)))
        }
        "relationship" => {
            let (a, b) = (arg(req, "a")?, arg(req, "b")?);
            person(&s.db, a)?;
            person(&s.db, b)?;
            let (text, path) = tools::relationship(&s.db, &a.to_string(), &b.to_string());
            Ok(json!({ "text": text, "path": path.iter().filter_map(|h| s.db.people.get(h)).map(|p| summary(&s.db, p)).collect::<Vec<_>>() }))
        }

        // ---- events
        "event_add" => {
            let owner = arg(req, "owner")?.to_string();
            let etype = opt(req, "type").unwrap_or("Birth");
            let date = Date::parse(opt(req, "date").unwrap_or(""));
            let is_person = s.db.people.contains_key(&owner);
            if !is_person && !s.db.families.contains_key(&owner) {
                return Err(format!("unknown person or family '{owner}'"));
            }
            s.snapshot();
            let place = match (opt(req, "place_handle"), opt(req, "place")) {
                (Some(h), _) => Some(h.to_string()),
                (None, Some(t)) => s.db.place_by_title_or_new(t),
                _ => None,
            };
            let h = if is_person {
                s.db.add_person_event(&owner, etype, date, place)
            } else {
                s.db.add_family_event(&owner, etype, date, place)
            };
            Ok(event_value(&s.db, &h, ""))
        }
        "event" => {
            let h = arg(req, "handle")?.to_string();
            if !s.db.events.contains_key(&h) {
                return Err(format!("unknown event '{h}'"));
            }
            Ok(event_value(&s.db, &h, ""))
        }
        "event_remove" => {
            let (p, e) = (arg(req, "person")?.to_string(), arg(req, "event")?.to_string());
            person(&s.db, &p)?;
            s.snapshot();
            s.db.delete_event_from_person(&p, &e);
            Ok(Value::Null)
        }
        "date_parse" => Ok(date_value(&Date::parse(arg(req, "text")?))),
        "place_find_or_add" => {
            s.snapshot();
            Ok(json!(s.db.place_by_title_or_new(arg(req, "title")?)))
        }

        // ---- generic objects (people, families, events, places, sources, citations, notes, media, repositories, tags)
        "list" => list(&mut s.db, arg(req, "kind")?, opt(req, "query").unwrap_or("")),
        "get" => object(&mut s.db, arg(req, "kind")?, arg(req, "handle")?),
        "update" => {
            let obj = req.get("object").ok_or("missing argument 'object'")?;
            let kind = arg(req, "kind")?;
            s.snapshot();
            let r = update(&mut s.db, kind, obj);
            if r.is_err() {
                s.db = s.undo.pop().unwrap_or_default();
            }
            r
        }
        "delete" => {
            let (kind, h) = (arg(req, "kind")?, arg(req, "handle")?);
            s.snapshot();
            let r = delete(&mut s.db, kind, h);
            if r.is_err() {
                s.db = s.undo.pop().unwrap_or_default();
            }
            r
        }
        "add" => {
            let kind = arg(req, "kind")?;
            let text = opt(req, "text").unwrap_or("");
            s.snapshot();
            let h = match kind {
                "notes" => s.db.add_note(text),
                "sources" => s.db.add_source(text, opt(req, "author").unwrap_or("")),
                "citations" => s.db.add_citation(&arg(req, "source")?.to_string(), text),
                "places" => s.db.add_place(text, opt(req, "type").unwrap_or("City"), "", "", opt(req, "enclosed_by").map(String::from)),
                "repositories" => s.db.add_repository(text, opt(req, "type").unwrap_or("Library")),
                "media" => s.db.add_media(text, opt(req, "description").unwrap_or("")),
                "families" => s.db.add_family(opt(req, "father").map(String::from), opt(req, "mother").map(String::from)),
                "people" => s.db.add_person(text, opt(req, "surname").unwrap_or(""), parse_gender(opt(req, "gender"))),
                k => {
                    s.undo.pop();
                    return Err(format!("cannot add '{k}'"));
                }
            };
            // optionally attach the new note / citation / media to an object
            if let Some(to) = opt(req, "attach_to") {
                attach(&mut s.db, kind, &h, to);
            }
            object(&mut s.db, kind, &h)
        }
        "add_child" => {
            let (f, c) = (arg(req, "family")?.to_string(), arg(req, "child")?.to_string());
            s.snapshot();
            s.db.add_child(&f, &c);
            Ok(Value::Null)
        }

        // ---- tools
        "duplicates" => Ok(Value::Array(
            tools::find_duplicates(&s.db)
                .into_iter()
                .filter_map(|(a, b, score)| Some(json!({ "a": summary(&s.db, s.db.people.get(&a)?), "b": summary(&s.db, s.db.people.get(&b)?), "score": score })))
                .collect(),
        )),
        "merge" => {
            let (keep, other) = (arg(req, "keep")?.to_string(), arg(req, "other")?.to_string());
            person(&s.db, &keep)?;
            person(&s.db, &other)?;
            s.snapshot();
            tools::merge_persons(&mut s.db, &keep, &other);
            Ok(Value::Null)
        }
        "unused" => Ok(unused_value(&tools::find_unused(&s.db))),
        "remove_unused" => {
            let u = tools::find_unused(&s.db);
            s.snapshot();
            tools::remove_unused(&mut s.db, &u);
            Ok(unused_value(&u))
        }
        "estimate_births" => Ok(Value::Array(
            tools::estimate_births(&s.db)
                .into_iter()
                .map(|(h, y, why)| json!({ "person": summary_of(&s.db, &Some(h.clone())), "handle": h, "year": y, "reason": why }))
                .collect(),
        )),
        "apply_estimates" => {
            let est = tools::estimate_births(&s.db);
            let only: Option<Vec<String>> = req.get("handles").and_then(|v| serde_json::from_value(v.clone()).ok());
            let est: Vec<_> = est.into_iter().filter(|(h, _, _)| only.as_ref().map(|o| o.contains(h)).unwrap_or(true)).collect();
            s.snapshot();
            tools::apply_estimates(&mut s.db, &est);
            Ok(json!(est.len()))
        }
        "reorder_ids" => {
            s.snapshot();
            tools::reorder_ids(&mut s.db);
            Ok(Value::Null)
        }
        "sort_events" => {
            s.snapshot();
            tools::sort_events(&mut s.db);
            Ok(Value::Null)
        }
        "" => Err("missing 'cmd'".into()),
        other => Err(format!("unknown command '{other}'")),
    }
}

/// Link a new note, citation, media object or tag to an existing object.
fn attach(db: &mut Database, kind: &str, new: &Handle, to: &str) {
    fn push(v: &mut Vec<Handle>, h: &Handle) {
        if !v.contains(h) {
            v.push(h.clone());
        }
    }
    macro_rules! on {
        ($obj:expr) => {{
            let o = $obj;
            match kind {
                "notes" => push(&mut o.notes, new),
                "tags" => push(&mut o.tags, new),
                _ => {}
            }
        }};
    }
    macro_rules! on_full {
        ($obj:expr) => {{
            let o = $obj;
            match kind {
                "notes" => push(&mut o.notes, new),
                "citations" => push(&mut o.citations, new),
                "media" => push(&mut o.media, new),
                "tags" => push(&mut o.tags, new),
                _ => {}
            }
        }};
    }
    if let Some(o) = db.people.get_mut(to) {
        on_full!(o)
    } else if let Some(o) = db.families.get_mut(to) {
        on_full!(o)
    } else if let Some(o) = db.events.get_mut(to) {
        on_full!(o)
    } else if let Some(o) = db.places.get_mut(to) {
        on_full!(o)
    } else if let Some(o) = db.sources.get_mut(to) {
        match kind {
            "notes" => push(&mut o.notes, new),
            "media" => push(&mut o.media, new),
            "tags" => push(&mut o.tags, new),
            _ => {}
        }
    } else if let Some(o) = db.citations.get_mut(to) {
        match kind {
            "notes" => push(&mut o.notes, new),
            "media" => push(&mut o.media, new),
            "tags" => push(&mut o.tags, new),
            _ => {}
        }
    } else if let Some(o) = db.repositories.get_mut(to) {
        on!(o)
    }
}

#[cfg(test)]
mod tests {
    use super::call;
    use serde_json::Value;

    fn ok(req: &str) -> Value {
        let v: Value = serde_json::from_str(&call(req)).unwrap();
        assert_eq!(v["ok"], true, "{req} -> {v}");
        v["data"].clone()
    }

    #[test]
    fn json_interface_round_trip() {
        // one test, because the document is shared by the whole process
        let info = ok(r#"{"cmd":"sample"}"#);
        assert!(info["counts"]["people"].as_u64().unwrap() > 5);
        let home = info["home"].as_str().unwrap().to_string();

        let people = ok(r#"{"cmd":"list","kind":"people"}"#);
        assert_eq!(people.as_array().unwrap().len() as u64, info["counts"]["people"].as_u64().unwrap());

        let detail = ok(&format!(r#"{{"cmd":"person","handle":"{home}"}}"#));
        assert_eq!(detail["summary"]["handle"], home.as_str());

        let ped = ok(&format!(r#"{{"cmd":"pedigree","handle":"{home}","generations":3}}"#));
        assert!(!ped["nodes"].as_array().unwrap().is_empty());

        // add a child, rename it, undo both
        let child = ok(&format!(r#"{{"cmd":"person_add","relative_of":"{home}","kind":"child","first":"Testkind"}}"#));
        let ch = child["summary"]["handle"].as_str().unwrap().to_string();
        assert_eq!(child["summary"]["first"], "Testkind");
        let mut p = child["person"].clone();
        p["name"]["first"] = "Umbenannt".into();
        ok(&format!(r#"{{"cmd":"update","kind":"people","object":{p}}}"#));
        assert_eq!(ok(&format!(r#"{{"cmd":"person","handle":"{ch}"}}"#))["summary"]["first"], "Umbenannt");
        let e = ok(&format!(r#"{{"cmd":"event_add","owner":"{ch}","type":"Birth","date":"12.3.1990","place":"Testort"}}"#));
        assert_eq!(e["date"]["year"], 1990);
        // three changes (add, rename, event) – three steps back
        ok(r#"{"cmd":"undo"}"#);
        ok(r#"{"cmd":"undo"}"#);
        let after = ok(r#"{"cmd":"undo"}"#);
        assert_eq!(after["counts"]["people"], info["counts"]["people"]);
        assert_eq!(after["counts"]["events"], info["counts"]["events"]);
        assert_eq!(ok(r#"{"cmd":"redo"}"#)["counts"]["people"].as_u64(), info["counts"]["people"].as_u64().map(|n| n + 1));
        ok(r#"{"cmd":"undo"}"#);

        // errors come back as JSON
        let bad: Value = serde_json::from_str(&call(r#"{"cmd":"person","handle":"nope"}"#)).unwrap();
        assert_eq!(bad["ok"], false);

        // save / open round trip
        let dir = std::env::temp_dir().join(format!("kintree-ffi-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("t.gramps");
        let fs = f.display().to_string().replace('\\', "\\\\");
        ok(&format!(r#"{{"cmd":"save","path":"{fs}"}}"#));
        let reopened = ok(&format!(r#"{{"cmd":"open","path":"{fs}"}}"#));
        assert_eq!(reopened["counts"]["people"], info["counts"]["people"]);
        assert_eq!(reopened["dirty"], false);
        let ged = dir.join("t.ged").display().to_string().replace('\\', "\\\\");
        ok(&format!(r#"{{"cmd":"export","kind":"ged","path":"{ged}","protect_living":true}}"#));
        std::fs::remove_dir_all(&dir).ok();

        ok(r#"{"cmd":"types"}"#);
        ok(r#"{"cmd":"duplicates"}"#);
        ok(r#"{"cmd":"unused"}"#);
    }
}
