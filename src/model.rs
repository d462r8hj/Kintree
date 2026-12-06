//! Data model, closely following the Gramps object model so that Gramps XML
//! (the native format of Gramps / Gramps Web) can round-trip.

use crate::date::Date;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Handle = String;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum Gender {
    Male,
    Female,
    #[default]
    Unknown,
}

impl Gender {
    pub fn label(&self) -> &'static str {
        crate::i18n::tr(match self {
            Gender::Male => "Männlich",
            Gender::Female => "Weiblich",
            Gender::Unknown => "Unbekannt",
        })
    }
    pub fn gramps(&self) -> &'static str {
        match self {
            Gender::Male => "M",
            Gender::Female => "F",
            Gender::Unknown => "U",
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Surname {
    pub value: String,
    pub prefix: String,
    pub primary: bool,
    pub derivation: String,
    pub connector: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Name {
    pub name_type: String,
    pub first: String,
    pub call: String,
    pub surnames: Vec<Surname>,
    pub title: String,
    pub suffix: String,
    pub nick: String,
    pub date: Date,
}

impl Name {
    pub fn new(first: &str, surname: &str) -> Self {
        Name {
            name_type: "Birth Name".into(),
            first: first.into(),
            surnames: vec![Surname {
                value: surname.into(),
                primary: true,
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    pub fn surname(&self) -> String {
        let s = self
            .surnames
            .iter()
            .find(|s| s.primary)
            .or(self.surnames.first());
        match s {
            Some(s) if !s.prefix.is_empty() => format!("{} {}", s.prefix, s.value),
            Some(s) => s.value.clone(),
            None => String::new(),
        }
    }
    pub fn surname_mut(&mut self) -> &mut String {
        if self.surnames.is_empty() {
            self.surnames.push(Surname {
                primary: true,
                ..Default::default()
            });
        }
        let idx = self.surnames.iter().position(|s| s.primary).unwrap_or(0);
        &mut self.surnames[idx].value
    }
    pub fn full(&self) -> String {
        let mut parts = vec![];
        if !self.title.is_empty() {
            parts.push(self.title.clone());
        }
        if !self.first.is_empty() {
            parts.push(self.first.clone());
        }
        let s = self.surname();
        if !s.is_empty() {
            parts.push(s);
        }
        if !self.suffix.is_empty() {
            parts.push(self.suffix.clone());
        }
        let out = parts.join(" ");
        if out.trim().is_empty() {
            "Unbenannt".into()
        } else {
            out
        }
    }
    /// "Surname, First"
    pub fn sortable(&self) -> String {
        format!("{}, {}", self.surname(), self.first)
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct EventRef {
    pub hlink: Handle,
    pub role: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Address {
    pub date: Date,
    pub street: String,
    pub locality: String,
    pub city: String,
    pub county: String,
    pub state: String,
    pub country: String,
    pub postal: String,
    pub phone: String,
}

impl Address {
    pub fn one_line(&self) -> String {
        [&self.street, &self.postal, &self.city, &self.country].iter().filter(|s| !s.is_empty()).map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Url {
    pub href: String,
    pub utype: String,
    pub description: String,
}

/// Association with another person (Gramps "personref"), e.g. godparent.
#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Association {
    pub hlink: Handle,
    pub rel: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Attribute {
    pub atype: String,
    pub value: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Person {
    pub handle: Handle,
    pub id: String,
    pub change: i64,
    pub private: bool,
    pub gender: Gender,
    pub name: Name,
    pub alt_names: Vec<Name>,
    pub event_refs: Vec<EventRef>,
    pub media: Vec<Handle>,
    pub attributes: Vec<Attribute>,
    #[serde(default)]
    pub addresses: Vec<Address>,
    #[serde(default)]
    pub urls: Vec<Url>,
    #[serde(default)]
    pub associations: Vec<Association>,
    pub child_of: Vec<Handle>,
    pub parent_in: Vec<Handle>,
    pub notes: Vec<Handle>,
    pub citations: Vec<Handle>,
    pub tags: Vec<Handle>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct ChildRef {
    pub hlink: Handle,
    pub frel: String,
    pub mrel: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Family {
    pub handle: Handle,
    pub id: String,
    pub change: i64,
    pub private: bool,
    pub rel_type: String,
    pub father: Option<Handle>,
    pub mother: Option<Handle>,
    pub event_refs: Vec<EventRef>,
    pub media: Vec<Handle>,
    pub children: Vec<ChildRef>,
    pub attributes: Vec<Attribute>,
    pub notes: Vec<Handle>,
    pub citations: Vec<Handle>,
    pub tags: Vec<Handle>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Event {
    pub handle: Handle,
    pub id: String,
    pub change: i64,
    pub private: bool,
    pub etype: String,
    pub date: Date,
    pub place: Option<Handle>,
    pub cause: String,
    pub description: String,
    pub notes: Vec<Handle>,
    pub citations: Vec<Handle>,
    pub media: Vec<Handle>,
    pub tags: Vec<Handle>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Place {
    pub handle: Handle,
    pub id: String,
    pub change: i64,
    pub private: bool,
    pub ptype: String,
    pub title: String,
    pub name: String,
    pub alt_names: Vec<String>,
    pub lat: String,
    pub long: String,
    pub enclosed_by: Vec<Handle>,
    pub notes: Vec<Handle>,
    pub citations: Vec<Handle>,
    pub media: Vec<Handle>,
    pub tags: Vec<Handle>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct RepoRef {
    pub hlink: Handle,
    pub medium: String,
    pub callno: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Source {
    pub handle: Handle,
    pub id: String,
    pub change: i64,
    pub private: bool,
    pub title: String,
    pub author: String,
    pub pubinfo: String,
    pub abbrev: String,
    pub notes: Vec<Handle>,
    pub media: Vec<Handle>,
    pub repo_refs: Vec<RepoRef>,
    pub tags: Vec<Handle>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Citation {
    pub handle: Handle,
    pub id: String,
    pub change: i64,
    pub private: bool,
    pub date: Date,
    pub page: String,
    pub confidence: u8,
    pub source: Option<Handle>,
    pub notes: Vec<Handle>,
    pub media: Vec<Handle>,
    pub tags: Vec<Handle>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Note {
    pub handle: Handle,
    pub id: String,
    pub change: i64,
    pub private: bool,
    pub ntype: String,
    pub text: String,
    pub tags: Vec<Handle>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Media {
    pub handle: Handle,
    pub id: String,
    pub change: i64,
    pub private: bool,
    pub path: String,
    pub mime: String,
    pub desc: String,
    pub date: Date,
    pub notes: Vec<Handle>,
    pub citations: Vec<Handle>,
    pub tags: Vec<Handle>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Repository {
    pub handle: Handle,
    pub id: String,
    pub change: i64,
    pub private: bool,
    pub name: String,
    pub rtype: String,
    pub notes: Vec<Handle>,
    pub tags: Vec<Handle>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Tag {
    pub handle: Handle,
    pub change: i64,
    pub name: String,
    pub color: String,
    pub priority: i32,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Header {
    pub researcher: String,
    pub email: String,
    pub home_person: Option<Handle>,
    pub title: String,
    #[serde(default)]
    pub bookmarks: Vec<Handle>,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub postal: String,
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub phone: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Database {
    pub header: Header,
    pub people: BTreeMap<Handle, Person>,
    pub families: BTreeMap<Handle, Family>,
    pub events: BTreeMap<Handle, Event>,
    pub places: BTreeMap<Handle, Place>,
    pub sources: BTreeMap<Handle, Source>,
    pub citations: BTreeMap<Handle, Citation>,
    pub notes: BTreeMap<Handle, Note>,
    pub media: BTreeMap<Handle, Media>,
    pub repositories: BTreeMap<Handle, Repository>,
    pub tags: BTreeMap<Handle, Tag>,
    #[serde(default)]
    pub seq: u64,
    /// The .gramps file this tree is saved to. Kept here so it follows undo/redo across files.
    #[serde(skip)]
    pub path: Option<std::path::PathBuf>,
}

pub fn now_ts() -> i64 {
    web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Database {
    /// New unique Gramps-style handle ("_" + hex).
    pub fn new_handle(&mut self) -> Handle {
        self.seq += 1;
        let t = web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let mut x = t ^ self.seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        x ^= x >> 33;
        x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
        x ^= x >> 33;
        format!("_{:016x}{:08x}", x, self.seq as u32)
    }

    fn next_id<T>(map: &BTreeMap<Handle, T>, prefix: &str, get: impl Fn(&T) -> &str) -> String {
        let mut max = -1i64;
        for v in map.values() {
            let id = get(v);
            if let Some(n) = id.strip_prefix(prefix) {
                if let Ok(n) = n.parse::<i64>() {
                    max = max.max(n);
                }
            }
        }
        format!("{prefix}{:04}", max + 1)
    }

    pub fn add_person(&mut self, first: &str, surname: &str, gender: Gender) -> Handle {
        let handle = self.new_handle();
        let id = Self::next_id(&self.people, "I", |p| &p.id);
        self.people.insert(
            handle.clone(),
            Person {
                handle: handle.clone(),
                id,
                change: now_ts(),
                gender,
                name: Name::new(first, surname),
                ..Default::default()
            },
        );
        handle
    }

    pub fn add_family(&mut self, father: Option<Handle>, mother: Option<Handle>) -> Handle {
        let handle = self.new_handle();
        let id = Self::next_id(&self.families, "F", |p| &p.id);
        for p in [&father, &mother].into_iter().flatten() {
            if let Some(per) = self.people.get_mut(p) {
                per.parent_in.push(handle.clone());
            }
        }
        self.families.insert(
            handle.clone(),
            Family {
                handle: handle.clone(),
                id,
                change: now_ts(),
                rel_type: "Married".into(),
                father,
                mother,
                ..Default::default()
            },
        );
        handle
    }

    pub fn add_child(&mut self, family: &Handle, child: &Handle) {
        if let Some(f) = self.families.get_mut(family) {
            if !f.children.iter().any(|c| &c.hlink == child) {
                f.children.push(ChildRef {
                    hlink: child.clone(),
                    frel: "Birth".into(),
                    mrel: "Birth".into(),
                });
                f.change = now_ts();
            }
        }
        if let Some(p) = self.people.get_mut(child) {
            if !p.child_of.contains(family) {
                p.child_of.push(family.clone());
            }
        }
    }

    pub fn add_event(&mut self, etype: &str, date: Date, place: Option<Handle>) -> Handle {
        let handle = self.new_handle();
        let id = Self::next_id(&self.events, "E", |p| &p.id);
        self.events.insert(
            handle.clone(),
            Event {
                handle: handle.clone(),
                id,
                change: now_ts(),
                etype: etype.into(),
                date,
                place,
                ..Default::default()
            },
        );
        handle
    }

    pub fn add_person_event(
        &mut self,
        person: &Handle,
        etype: &str,
        date: Date,
        place: Option<Handle>,
    ) -> Handle {
        let e = self.add_event(etype, date, place);
        if let Some(p) = self.people.get_mut(person) {
            p.event_refs.push(EventRef {
                hlink: e.clone(),
                role: "Primary".into(),
            });
        }
        e
    }

    pub fn add_family_event(
        &mut self,
        family: &Handle,
        etype: &str,
        date: Date,
        place: Option<Handle>,
    ) -> Handle {
        let e = self.add_event(etype, date, place);
        if let Some(f) = self.families.get_mut(family) {
            f.event_refs.push(EventRef {
                hlink: e.clone(),
                role: "Family".into(),
            });
        }
        e
    }

    pub fn add_place(
        &mut self,
        name: &str,
        ptype: &str,
        lat: &str,
        long: &str,
        enclosed_by: Option<Handle>,
    ) -> Handle {
        let handle = self.new_handle();
        let id = Self::next_id(&self.places, "P", |p| &p.id);
        self.places.insert(
            handle.clone(),
            Place {
                handle: handle.clone(),
                id,
                change: now_ts(),
                ptype: ptype.into(),
                name: name.into(),
                lat: lat.into(),
                long: long.into(),
                enclosed_by: enclosed_by.into_iter().collect(),
                ..Default::default()
            },
        );
        handle
    }

    pub fn add_note(&mut self, text: &str) -> Handle {
        let handle = self.new_handle();
        let id = Self::next_id(&self.notes, "N", |p| &p.id);
        self.notes.insert(
            handle.clone(),
            Note {
                handle: handle.clone(),
                id,
                change: now_ts(),
                ntype: "General".into(),
                text: text.into(),
                ..Default::default()
            },
        );
        handle
    }

    pub fn add_source(&mut self, title: &str, author: &str) -> Handle {
        let handle = self.new_handle();
        let id = Self::next_id(&self.sources, "S", |p| &p.id);
        self.sources.insert(
            handle.clone(),
            Source {
                handle: handle.clone(),
                id,
                change: now_ts(),
                title: title.into(),
                author: author.into(),
                ..Default::default()
            },
        );
        handle
    }

    pub fn add_citation(&mut self, source: &Handle, page: &str) -> Handle {
        let handle = self.new_handle();
        let id = Self::next_id(&self.citations, "C", |p| &p.id);
        self.citations.insert(
            handle.clone(),
            Citation {
                handle: handle.clone(),
                id,
                change: now_ts(),
                page: page.into(),
                confidence: 2,
                source: Some(source.clone()),
                ..Default::default()
            },
        );
        handle
    }

    pub fn add_repository(&mut self, name: &str, rtype: &str) -> Handle {
        let handle = self.new_handle();
        let id = Self::next_id(&self.repositories, "R", |p| &p.id);
        self.repositories.insert(
            handle.clone(),
            Repository {
                handle: handle.clone(),
                id,
                change: now_ts(),
                name: name.into(),
                rtype: rtype.into(),
                ..Default::default()
            },
        );
        handle
    }

    pub fn add_media(&mut self, path: &str, desc: &str) -> Handle {
        let handle = self.new_handle();
        let id = Self::next_id(&self.media, "O", |p| &p.id);
        let mime = guess_mime(path);
        self.media.insert(
            handle.clone(),
            Media {
                handle: handle.clone(),
                id,
                change: now_ts(),
                path: path.into(),
                mime,
                desc: desc.into(),
                ..Default::default()
            },
        );
        handle
    }

    // ---------- queries ----------

    pub fn name_of(&self, h: &Handle) -> String {
        self.people
            .get(h)
            .map(|p| p.name.full())
            .unwrap_or_else(|| "?".into())
    }

    pub fn person_event(&self, p: &Person, etype: &str) -> Option<&Event> {
        p.event_refs
            .iter()
            .filter(|r| r.role.is_empty() || r.role == "Primary")
            .filter_map(|r| self.events.get(&r.hlink))
            .find(|e| e.etype == etype)
    }

    pub fn birth(&self, p: &Person) -> Option<&Event> {
        self.person_event(p, "Birth")
            .or_else(|| self.person_event(p, "Baptism"))
            .or_else(|| self.person_event(p, "Christening"))
    }

    pub fn death(&self, p: &Person) -> Option<&Event> {
        self.person_event(p, "Death")
            .or_else(|| self.person_event(p, "Burial"))
    }

    pub fn birth_year(&self, p: &Person) -> Option<i32> {
        self.birth(p).and_then(|e| e.date.year())
    }

    pub fn death_year(&self, p: &Person) -> Option<i32> {
        self.death(p).and_then(|e| e.date.year())
    }

    /// "1850 – 1921", "* 1850", "† 1921"
    pub fn lifespan(&self, p: &Person) -> String {
        match (self.birth_year(p), self.death_year(p)) {
            (Some(b), Some(d)) => format!("{b} – {d}"),
            (Some(b), None) => format!("* {b}"),
            (None, Some(d)) => format!("† {d}"),
            _ => String::new(),
        }
    }

    pub fn place_title(&self, h: &Handle) -> String {
        let mut out = vec![];
        let mut cur = self.places.get(h);
        let mut guard = 0;
        while let Some(p) = cur {
            if !p.title.is_empty() && out.is_empty() {
                return p.title.clone();
            }
            out.push(p.name.clone());
            cur = p.enclosed_by.first().and_then(|e| self.places.get(e));
            guard += 1;
            if guard > 12 {
                break;
            }
        }
        out.join(", ")
    }

    pub fn parents(&self, person: &Handle) -> (Option<Handle>, Option<Handle>) {
        let Some(p) = self.people.get(person) else {
            return (None, None);
        };
        for f in &p.child_of {
            if let Some(fam) = self.families.get(f) {
                return (fam.father.clone(), fam.mother.clone());
            }
        }
        (None, None)
    }

    pub fn main_parent_family(&self, person: &Handle) -> Option<Handle> {
        self.people
            .get(person)
            .and_then(|p| p.child_of.first().cloned())
    }

    pub fn spouse_in(&self, fam: &Family, person: &Handle) -> Option<Handle> {
        if fam.father.as_ref() == Some(person) {
            fam.mother.clone()
        } else {
            fam.father.clone()
        }
    }

    /// (family handle, partner) for each family where person is a parent.
    pub fn partnerships(&self, person: &Handle) -> Vec<(Handle, Option<Handle>)> {
        let Some(p) = self.people.get(person) else {
            return vec![];
        };
        p.parent_in
            .iter()
            .filter_map(|f| {
                self.families
                    .get(f)
                    .map(|fam| (f.clone(), self.spouse_in(fam, person)))
            })
            .collect()
    }

    pub fn children(&self, person: &Handle) -> Vec<Handle> {
        let mut out = vec![];
        for (f, _) in self.partnerships(person) {
            if let Some(fam) = self.families.get(&f) {
                for c in &fam.children {
                    if !out.contains(&c.hlink) {
                        out.push(c.hlink.clone());
                    }
                }
            }
        }
        out
    }

    pub fn siblings(&self, person: &Handle) -> Vec<Handle> {
        let mut out = vec![];
        if let Some(p) = self.people.get(person) {
            for f in &p.child_of {
                if let Some(fam) = self.families.get(f) {
                    for c in &fam.children {
                        if &c.hlink != person && !out.contains(&c.hlink) {
                            out.push(c.hlink.clone());
                        }
                    }
                }
            }
        }
        out
    }

    pub fn family_label(&self, f: &Family) -> String {
        let a = f
            .father
            .as_ref()
            .map(|h| self.name_of(h))
            .unwrap_or_else(|| "?".into());
        let b = f
            .mother
            .as_ref()
            .map(|h| self.name_of(h))
            .unwrap_or_else(|| "?".into());
        format!("{a} & {b}")
    }

    pub fn family_event(&self, f: &Family, etype: &str) -> Option<&Event> {
        f.event_refs
            .iter()
            .filter_map(|r| self.events.get(&r.hlink))
            .find(|e| e.etype == etype)
    }

    pub fn people_sorted(&self) -> Vec<&Person> {
        let mut v: Vec<&Person> = self.people.values().collect();
        v.sort_by(|a, b| {
            a.name
                .surname()
                .to_lowercase()
                .cmp(&b.name.surname().to_lowercase())
                .then(
                    a.name
                        .first
                        .to_lowercase()
                        .cmp(&b.name.first.to_lowercase()),
                )
        });
        v
    }

    /// Persons referencing an event (with role).
    pub fn event_participants(&self, e: &Handle) -> Vec<String> {
        let mut out = vec![];
        for p in self.people.values() {
            if p.event_refs.iter().any(|r| &r.hlink == e) {
                out.push(p.name.full());
            }
        }
        for f in self.families.values() {
            if f.event_refs.iter().any(|r| &r.hlink == e) {
                out.push(self.family_label(f));
            }
        }
        out
    }

    /// Removes a person and all references to it.
    pub fn delete_person(&mut self, h: &Handle) {
        if let Some(p) = self.people.remove(h) {
            for f in p.parent_in.iter().chain(p.child_of.iter()) {
                if let Some(fam) = self.families.get_mut(f) {
                    if fam.father.as_ref() == Some(h) {
                        fam.father = None;
                    }
                    if fam.mother.as_ref() == Some(h) {
                        fam.mother = None;
                    }
                    fam.children.retain(|c| &c.hlink != h);
                }
            }
            // remove events only used by this person
            for r in p.event_refs {
                let used = self
                    .people
                    .values()
                    .any(|o| o.event_refs.iter().any(|x| x.hlink == r.hlink))
                    || self
                        .families
                        .values()
                        .any(|o| o.event_refs.iter().any(|x| x.hlink == r.hlink));
                if !used {
                    self.events.remove(&r.hlink);
                }
            }
            // remove empty families
            let empty: Vec<Handle> = self
                .families
                .values()
                .filter(|f| f.father.is_none() && f.mother.is_none() && f.children.is_empty())
                .map(|f| f.handle.clone())
                .collect();
            for f in empty {
                self.families.remove(&f);
            }
            if self.header.home_person.as_ref() == Some(h) {
                self.header.home_person = None;
            }
            for o in self.people.values_mut() {
                o.associations.retain(|a| &a.hlink != h);
            }
            self.header.bookmarks.retain(|b| b != h);
        }
    }

    pub fn delete_event_from_person(&mut self, person: &Handle, event: &Handle) {
        if let Some(p) = self.people.get_mut(person) {
            p.event_refs.retain(|r| &r.hlink != event);
        }
        let used = self
            .people
            .values()
            .any(|o| o.event_refs.iter().any(|x| &x.hlink == event))
            || self
                .families
                .values()
                .any(|o| o.event_refs.iter().any(|x| &x.hlink == event));
        if !used {
            self.events.remove(event);
        }
    }

    /// Find place by exact title/name or create one.
    pub fn place_by_title_or_new(&mut self, title: &str) -> Option<Handle> {
        let t = title.trim();
        if t.is_empty() {
            return None;
        }
        let found = self
            .places
            .values()
            .find(|p| self.place_title(&p.handle) == t || p.name == t)
            .map(|p| p.handle.clone());
        if found.is_some() {
            return found;
        }
        let first = t.split(',').next().unwrap_or(t).trim().to_string();
        let h = self.add_place(&first, "City", "", "", None);
        if t.contains(',') {
            if let Some(p) = self.places.get_mut(&h) {
                p.title = t.to_string();
            }
        }
        Some(h)
    }

    pub fn home_or_first(&self) -> Option<Handle> {
        if let Some(h) = &self.header.home_person {
            if self.people.contains_key(h) {
                return Some(h.clone());
            }
        }
        self.people_sorted().first().map(|p| p.handle.clone())
    }

    /// Repair one-sided links (child_of/parent_in) after import.
    pub fn repair_links(&mut self) {
        let fams: Vec<(Handle, Option<Handle>, Option<Handle>, Vec<Handle>)> = self
            .families
            .values()
            .map(|f| {
                (
                    f.handle.clone(),
                    f.father.clone(),
                    f.mother.clone(),
                    f.children.iter().map(|c| c.hlink.clone()).collect(),
                )
            })
            .collect();
        for (fh, fa, mo, ch) in fams {
            for p in [fa, mo].into_iter().flatten() {
                if let Some(per) = self.people.get_mut(&p) {
                    if !per.parent_in.contains(&fh) {
                        per.parent_in.push(fh.clone());
                    }
                }
            }
            for c in ch {
                if let Some(per) = self.people.get_mut(&c) {
                    if !per.child_of.contains(&fh) {
                        per.child_of.push(fh.clone());
                    }
                }
            }
        }
    }

    /// Number of generations of ancestors (max depth).
    pub fn ancestor_depth(&self, h: &Handle, limit: usize) -> usize {
        if limit == 0 {
            return 0;
        }
        let (f, m) = self.parents(h);
        let a = f
            .map(|x| 1 + self.ancestor_depth(&x, limit - 1))
            .unwrap_or(0);
        let b = m
            .map(|x| 1 + self.ancestor_depth(&x, limit - 1))
            .unwrap_or(0);
        a.max(b)
    }
}

pub fn guess_mime(path: &str) -> String {
    let l = path.to_lowercase();
    if l.ends_with(".jpg") || l.ends_with(".jpeg") {
        "image/jpeg"
    } else if l.ends_with(".png") {
        "image/png"
    } else if l.ends_with(".gif") {
        "image/gif"
    } else if l.ends_with(".pdf") {
        "application/pdf"
    } else if l.ends_with(".tif") || l.ends_with(".tiff") {
        "image/tiff"
    } else {
        "application/octet-stream"
    }
    .into()
}
