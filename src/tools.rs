//! Genealogy tools (functionality modelled on what Gramps offers):
//! relationship calculator, duplicate finder + merge, removal of unused
//! objects, "living person" detection, privacy-filtered export copies and CSV.

use crate::model::*;
use std::collections::{HashMap, HashSet, VecDeque};

// ---------------------------------------------------------------- living

/// A person counts as living if no death/burial is known and the birth is
/// less than 110 years ago (or unknown, but children were born recently).
pub fn is_living(db: &Database, p: &Person) -> bool {
    if db.death(p).is_some() {
        return false;
    }
    let now = 1970 + (now_ts() / 31_556_952) as i32;
    if let Some(b) = db.birth_year(p) {
        return now - b < 110;
    }
    for c in db.children(&p.handle) {
        if let Some(cp) = db.people.get(&c) {
            if let Some(cb) = db.birth_year(cp) {
                return now - cb < 90;
            }
        }
    }
    true
}

// ---------------------------------------------------------------- relationship

/// Ancestors with generation distance (BFS, includes the person at 0).
fn ancestors(db: &Database, h: &Handle) -> HashMap<Handle, usize> {
    let mut out = HashMap::new();
    let mut q = VecDeque::new();
    q.push_back((h.clone(), 0usize));
    while let Some((x, d)) = q.pop_front() {
        if out.contains_key(&x) || d > 40 {
            continue;
        }
        out.insert(x.clone(), d);
        if let Some(p) = db.people.get(&x) {
            for f in &p.child_of {
                if let Some(fam) = db.families.get(f) {
                    for par in [&fam.father, &fam.mother].into_iter().flatten() {
                        q.push_back((par.clone(), d + 1));
                    }
                }
            }
        }
    }
    out
}

fn ur(k: usize) -> String {
    if k == 0 {
        String::new()
    } else {
        format!("Ur{}", "ur".repeat(k - 1))
    }
}

fn cap(s: String) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => s,
    }
}

fn gendered(g: Gender, m: &str, f: &str, n: &str) -> String {
    match g {
        Gender::Male => m.to_string(),
        Gender::Female => f.to_string(),
        Gender::Unknown => n.to_string(),
    }
}

/// Describes what `a` is to `b`, e.g. "Großvater", "Cousine 2. Grades".
/// Returns (text, common ancestors).
pub fn relationship(db: &Database, a: &Handle, b: &Handle) -> (String, Vec<Handle>) {
    if a == b {
        return (crate::i18n::tr("dieselbe Person").into(), vec![]);
    }
    let Some(pa) = db.people.get(a) else { return ("?".into(), vec![]) };
    let g = pa.gender;
    // partners
    if db.partnerships(a).iter().any(|(_, p)| p.as_ref() == Some(b)) {
        return (if crate::i18n::is_en() { gendered(g, "Husband / partner", "Wife / partner", "Partner") } else { gendered(g, "Ehemann / Partner", "Ehefrau / Partnerin", "Partner(in)") }, vec![]);
    }
    let anc_a = ancestors(db, a);
    let anc_b = ancestors(db, b);
    let mut best: Option<(usize, usize)> = None;
    let mut common = vec![];
    for (h, da) in &anc_a {
        if let Some(db_) = anc_b.get(h) {
            let s = da + db_;
            match best {
                Some((x, y)) if x + y < s => {}
                Some((x, y)) if x + y == s => {
                    let _ = (x, y);
                    common.push(h.clone());
                }
                _ => {
                    best = Some((*da, *db_));
                    common = vec![h.clone()];
                }
            }
        }
    }
    let Some((da, dbb)) = best else {
        // in-law through partner of b
        for (_, sp) in db.partnerships(b) {
            if let Some(sp) = sp {
                let (t, c) = relationship_blood(db, a, &sp);
                if let Some(t) = t {
                    return (crate::tf!("Angeheiratet: {} des Partners", t), c);
                }
            }
        }
        return (crate::i18n::tr("nicht blutsverwandt (keine gemeinsamen Vorfahren gefunden)").into(), vec![]);
    };
    (name_for(g, da, dbb, common.len() == 1 && da == 1 && dbb == 1), common)
}

fn relationship_blood(db: &Database, a: &Handle, b: &Handle) -> (Option<String>, Vec<Handle>) {
    let anc_a = ancestors(db, a);
    let anc_b = ancestors(db, b);
    let mut best: Option<(usize, usize, Handle)> = None;
    for (h, da) in &anc_a {
        if let Some(d2) = anc_b.get(h) {
            if best.as_ref().map(|(x, y, _)| x + y > da + d2).unwrap_or(true) {
                best = Some((*da, *d2, h.clone()));
            }
        }
    }
    match best {
        Some((x, y, h)) => (Some(name_for(db.people[a].gender, x, y, false)), vec![h]),
        None => (None, vec![]),
    }
}

/// a is `da` generations below the common ancestor, b is `db` generations below.
fn ordinal(n: usize) -> String {
    let suf = match (n % 10, n % 100) {
        (1, x) if x != 11 => "st",
        (2, x) if x != 12 => "nd",
        (3, x) if x != 13 => "rd",
        _ => "th",
    };
    format!("{n}{suf}")
}

/// English kinship terms (common usage in English-speaking genealogy).
fn name_for_en(g: Gender, da: usize, db: usize) -> String {
    // 0 → "", 1 → "great-", 2 → "2× great-" …
    let gp = |k: usize| -> String {
        match k {
            0 => String::new(),
            1 => "great-".into(),
            _ => format!("{k}× great-"),
        }
    };
    match (da, db) {
        (0, 1) => gendered(g, "Father", "Mother", "Parent"),
        (0, n) => {
            let pre = gp(n - 2);
            cap(gendered(g, &format!("{pre}grandfather"), &format!("{pre}grandmother"), &format!("{pre}grandparent")))
        }
        (1, 0) => gendered(g, "Son", "Daughter", "Child"),
        (n, 0) => {
            let pre = gp(n - 2);
            cap(gendered(g, &format!("{pre}grandson"), &format!("{pre}granddaughter"), &format!("{pre}grandchild")))
        }
        (1, 1) => gendered(g, "Brother", "Sister", "Sibling"),
        (1, n) => {
            let pre = gp(n - 2);
            cap(gendered(g, &format!("{pre}uncle"), &format!("{pre}aunt"), &format!("{pre}uncle/aunt")))
        }
        (n, 1) => {
            let pre = gp(n - 2);
            cap(gendered(g, &format!("{pre}nephew"), &format!("{pre}niece"), &format!("{pre}nephew/niece")))
        }
        (x, y) => {
            let grade = x.min(y) - 1;
            let removed = x.abs_diff(y);
            let mut s = format!("{} cousin", ordinal(grade));
            if removed == 1 {
                s.push_str(" once removed");
            } else if removed == 2 {
                s.push_str(" twice removed");
            } else if removed > 2 {
                s.push_str(&format!(" {removed}× removed"));
            }
            cap(s)
        }
    }
}

fn name_for(g: Gender, da: usize, db: usize, half: bool) -> String {
    let _ = half;
    if crate::i18n::is_en() {
        return name_for_en(g, da, db);
    }
    match (da, db) {
        (0, 1) => gendered(g, "Vater", "Mutter", "Elternteil"),
        (0, 2) => gendered(g, "Großvater", "Großmutter", "Großelternteil"),
        (0, n) => gendered(g, &cap(format!("{}großvater", ur(n - 2))), &cap(format!("{}großmutter", ur(n - 2))), &format!("Vorfahr ({n}. Generation)")),
        (1, 0) => gendered(g, "Sohn", "Tochter", "Kind"),
        (2, 0) => gendered(g, "Enkel", "Enkelin", "Enkelkind"),
        (n, 0) => gendered(g, &cap(format!("{}enkel", ur(n - 2))), &cap(format!("{}enkelin", ur(n - 2))), &format!("Nachkomme ({n}. Generation)")),
        (1, 1) => gendered(g, "Bruder", "Schwester", "Geschwister"),
        (1, 2) => gendered(g, "Onkel", "Tante", "Onkel/Tante"),
        (1, n) => gendered(g, &cap(format!("{}großonkel", ur(n - 3))), &cap(format!("{}großtante", ur(n - 3))), "Großonkel/-tante"),
        (2, 1) => gendered(g, "Neffe", "Nichte", "Neffe/Nichte"),
        (n, 1) => gendered(g, &cap(format!("{}großneffe", ur(n - 3))), &cap(format!("{}großnichte", ur(n - 3))), "Großneffe/-nichte"),
        (x, y) => {
            let grade = x.min(y) - 1;
            let removed = x.abs_diff(y);
            let base = gendered(g, "Cousin", "Cousine", "Cousin(e)");
            let mut s = if grade == 1 { base } else { format!("{base} {grade}. Grades") };
            if removed > 0 {
                s.push_str(&format!(", {removed}× entfernt"));
            }
            s
        }
    }
}

// ---------------------------------------------------------------- duplicates

fn norm(s: &str) -> String {
    s.to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
        .replace("ph", "f")
        .replace("th", "t")
        .replace("dt", "t")
        .replace('y', "i")
        .replace('c', "k")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Candidate duplicate pairs with a score 0..100.
pub fn find_duplicates(db: &Database) -> Vec<(Handle, Handle, u32)> {
    let mut groups: HashMap<String, Vec<&Person>> = HashMap::new();
    for p in db.people.values() {
        let key = norm(&p.name.surname());
        groups.entry(key).or_default().push(p);
    }
    let mut out = vec![];
    for list in groups.values() {
        for i in 0..list.len() {
            for j in i + 1..list.len() {
                let (a, b) = (list[i], list[j]);
                if a.gender != b.gender && a.gender != Gender::Unknown && b.gender != Gender::Unknown {
                    continue;
                }
                let fa = norm(&a.name.first);
                let fb = norm(&b.name.first);
                if fa.is_empty() || fb.is_empty() {
                    continue;
                }
                let first_a = fa.get(..fa.len().min(4)).unwrap_or("");
                let first_b = fb.get(..fb.len().min(4)).unwrap_or("");
                if first_a != first_b {
                    continue;
                }
                let mut score = 50u32;
                if fa == fb {
                    score += 20;
                }
                match (db.birth_year(a), db.birth_year(b)) {
                    (Some(x), Some(y)) if (x - y).abs() <= 1 => score += 25,
                    (Some(x), Some(y)) if (x - y).abs() <= 5 => score += 10,
                    (Some(_), Some(_)) => continue,
                    _ => {}
                }
                if db.parents(&a.handle) == db.parents(&b.handle) && db.parents(&a.handle) != (None, None) {
                    score += 15;
                }
                out.push((a.handle.clone(), b.handle.clone(), score.min(100)));
            }
        }
    }
    out.sort_by(|x, y| y.2.cmp(&x.2));
    out
}

/// Merges `other` into `keep` (like Gramps "Personen zusammenführen").
pub fn merge_persons(db: &mut Database, keep: &Handle, other: &Handle) {
    if keep == other {
        return;
    }
    let Some(o) = db.people.get(other).cloned() else { return };
    // relink families
    for f in db.families.values_mut() {
        if f.father.as_ref() == Some(other) {
            f.father = Some(keep.clone());
        }
        if f.mother.as_ref() == Some(other) {
            f.mother = Some(keep.clone());
        }
        let mut seen = HashSet::new();
        for c in f.children.iter_mut() {
            if &c.hlink == other {
                c.hlink = keep.clone();
            }
        }
        f.children.retain(|c| seen.insert(c.hlink.clone()));
    }
    if let Some(k) = db.people.get_mut(keep) {
        if o.name.full() != k.name.full() {
            let mut n = o.name.clone();
            n.name_type = "Also Known As".into();
            k.alt_names.push(n);
        }
        for n in o.alt_names {
            if !k.alt_names.contains(&n) {
                k.alt_names.push(n);
            }
        }
        if k.gender == Gender::Unknown {
            k.gender = o.gender;
        }
        fn add<T: PartialEq + Clone>(v: &mut Vec<T>, more: &[T]) {
            for m in more {
                if !v.contains(m) {
                    v.push(m.clone());
                }
            }
        }
        add(&mut k.event_refs, &o.event_refs);
        add(&mut k.media, &o.media);
        add(&mut k.attributes, &o.attributes);
        add(&mut k.addresses, &o.addresses);
        add(&mut k.urls, &o.urls);
        add(&mut k.associations, &o.associations);
        add(&mut k.child_of, &o.child_of);
        add(&mut k.parent_in, &o.parent_in);
        add(&mut k.notes, &o.notes);
        add(&mut k.citations, &o.citations);
        add(&mut k.tags, &o.tags);
        k.change = now_ts();
    }
    db.people.remove(other);
    if db.header.home_person.as_ref() == Some(other) {
        db.header.home_person = Some(keep.clone());
    }
    db.header.bookmarks.retain(|b| b != other);
    // drop duplicate birth events of the same type & date
    if let Some(k) = db.people.get(keep).cloned() {
        let mut seen: HashSet<(String, String)> = HashSet::new();
        let mut keep_refs = vec![];
        for r in &k.event_refs {
            if let Some(e) = db.events.get(&r.hlink) {
                let key = (e.etype.clone(), e.date.edit_text());
                if (e.etype == "Birth" || e.etype == "Death") && !seen.insert(key) {
                    continue;
                }
            }
            keep_refs.push(r.clone());
        }
        db.people.get_mut(keep).unwrap().event_refs = keep_refs;
    }
    // remove families that became identical duplicates
    db.repair_links();
}

// ---------------------------------------------------------------- unused objects

#[derive(Default, Debug)]
pub struct Unused {
    pub events: Vec<Handle>,
    pub places: Vec<Handle>,
    pub sources: Vec<Handle>,
    pub citations: Vec<Handle>,
    pub notes: Vec<Handle>,
    pub media: Vec<Handle>,
    pub repositories: Vec<Handle>,
    pub families: Vec<Handle>,
}

impl Unused {
    pub fn total(&self) -> usize {
        self.events.len() + self.places.len() + self.sources.len() + self.citations.len() + self.notes.len() + self.media.len() + self.repositories.len() + self.families.len()
    }
}

pub fn find_unused(db: &Database) -> Unused {
    let mut used_events = HashSet::new();
    let mut used_notes = HashSet::new();
    let mut used_cits = HashSet::new();
    let mut used_media = HashSet::new();
    let mut used_places = HashSet::new();
    for p in db.people.values() {
        used_events.extend(p.event_refs.iter().map(|r| r.hlink.clone()));
        used_notes.extend(p.notes.iter().cloned());
        used_cits.extend(p.citations.iter().cloned());
        used_media.extend(p.media.iter().cloned());
    }
    for f in db.families.values() {
        used_events.extend(f.event_refs.iter().map(|r| r.hlink.clone()));
        used_notes.extend(f.notes.iter().cloned());
        used_cits.extend(f.citations.iter().cloned());
        used_media.extend(f.media.iter().cloned());
    }
    for e in db.events.values().filter(|e| used_events.contains(&e.handle)) {
        used_notes.extend(e.notes.iter().cloned());
        used_cits.extend(e.citations.iter().cloned());
        used_media.extend(e.media.iter().cloned());
        if let Some(p) = &e.place {
            used_places.insert(p.clone());
        }
    }
    // enclosing places of used places stay
    let mut stack: Vec<Handle> = used_places.iter().cloned().collect();
    while let Some(h) = stack.pop() {
        if let Some(p) = db.places.get(&h) {
            for e in &p.enclosed_by {
                if used_places.insert(e.clone()) {
                    stack.push(e.clone());
                }
            }
        }
    }
    for p in db.places.values().filter(|p| used_places.contains(&p.handle)) {
        used_notes.extend(p.notes.iter().cloned());
        used_cits.extend(p.citations.iter().cloned());
    }
    let mut used_sources = HashSet::new();
    for c in db.citations.values().filter(|c| used_cits.contains(&c.handle)) {
        used_notes.extend(c.notes.iter().cloned());
        if let Some(s) = &c.source {
            used_sources.insert(s.clone());
        }
    }
    let mut used_repos = HashSet::new();
    for s in db.sources.values().filter(|s| used_sources.contains(&s.handle)) {
        used_notes.extend(s.notes.iter().cloned());
        used_repos.extend(s.repo_refs.iter().map(|r| r.hlink.clone()));
    }
    for m in db.media.values().filter(|m| used_media.contains(&m.handle)) {
        used_notes.extend(m.notes.iter().cloned());
    }
    Unused {
        events: db.events.keys().filter(|h| !used_events.contains(*h)).cloned().collect(),
        places: db.places.keys().filter(|h| !used_places.contains(*h)).cloned().collect(),
        sources: db.sources.keys().filter(|h| !used_sources.contains(*h)).cloned().collect(),
        citations: db.citations.keys().filter(|h| !used_cits.contains(*h)).cloned().collect(),
        notes: db.notes.keys().filter(|h| !used_notes.contains(*h)).cloned().collect(),
        media: db.media.keys().filter(|h| !used_media.contains(*h)).cloned().collect(),
        repositories: db.repositories.keys().filter(|h| !used_repos.contains(*h)).cloned().collect(),
        families: db.families.values().filter(|f| f.father.is_none() && f.mother.is_none() && f.children.is_empty()).map(|f| f.handle.clone()).collect(),
    }
}

pub fn remove_unused(db: &mut Database, u: &Unused) {
    for h in &u.events {
        db.events.remove(h);
    }
    for h in &u.places {
        db.places.remove(h);
    }
    for h in &u.sources {
        db.sources.remove(h);
    }
    for h in &u.citations {
        db.citations.remove(h);
    }
    for h in &u.notes {
        db.notes.remove(h);
    }
    for h in &u.media {
        db.media.remove(h);
    }
    for h in &u.repositories {
        db.repositories.remove(h);
    }
    for h in &u.families {
        db.families.remove(h);
    }
    for p in db.people.values_mut() {
        p.parent_in.retain(|f| !u.families.contains(f));
        p.child_of.retain(|f| !u.families.contains(f));
    }
}

// ---------------------------------------------------------------- export filters

/// Copy for export: optionally drop private records and restrict living people
/// (name → "Lebend", events/notes/media removed), as Gramps' export options do.
pub fn filtered_copy(db: &Database, exclude_private: bool, protect_living: bool) -> Database {
    let mut out = db.clone();
    if exclude_private {
        let private_people: Vec<Handle> = out.people.values().filter(|p| p.private).map(|p| p.handle.clone()).collect();
        for h in private_people {
            out.delete_person(&h);
        }
        out.events.retain(|_, e| !e.private);
        out.notes.retain(|_, n| !n.private);
        out.sources.retain(|_, s| !s.private);
        out.citations.retain(|_, c| !c.private);
        out.media.retain(|_, m| !m.private);
        out.places.retain(|_, p| !p.private);
        out.repositories.retain(|_, r| !r.private);
        out.families.retain(|_, f| !f.private);
        let ev: HashSet<Handle> = out.events.keys().cloned().collect();
        let notes: HashSet<Handle> = out.notes.keys().cloned().collect();
        let cits: HashSet<Handle> = out.citations.keys().cloned().collect();
        let media: HashSet<Handle> = out.media.keys().cloned().collect();
        let fams: HashSet<Handle> = out.families.keys().cloned().collect();
        let places: HashSet<Handle> = out.places.keys().cloned().collect();
        for p in out.people.values_mut() {
            p.event_refs.retain(|r| ev.contains(&r.hlink));
            p.notes.retain(|n| notes.contains(n));
            p.citations.retain(|c| cits.contains(c));
            p.media.retain(|m| media.contains(m));
            p.parent_in.retain(|f| fams.contains(f));
            p.child_of.retain(|f| fams.contains(f));
        }
        for f in out.families.values_mut() {
            f.event_refs.retain(|r| ev.contains(&r.hlink));
            f.notes.retain(|n| notes.contains(n));
            f.citations.retain(|c| cits.contains(c));
            f.media.retain(|m| media.contains(m));
        }
        for e in out.events.values_mut() {
            if e.place.as_ref().map(|p| !places.contains(p)).unwrap_or(false) {
                e.place = None;
            }
            e.notes.retain(|n| notes.contains(n));
            e.citations.retain(|c| cits.contains(c));
        }
    }
    if protect_living {
        let living: Vec<Handle> = out.people.values().filter(|p| is_living(db, p)).map(|p| p.handle.clone()).collect();
        for h in living {
            let refs = out.people[&h].event_refs.clone();
            for r in refs {
                out.delete_event_from_person(&h, &r.hlink);
            }
            let p = out.people.get_mut(&h).unwrap();
            p.name.first = "Lebend".into();
            p.name.call.clear();
            p.name.nick.clear();
            p.alt_names.clear();
            p.notes.clear();
            p.media.clear();
            p.attributes.clear();
            p.addresses.clear();
        }
        let ids: HashSet<Handle> = out.notes.keys().cloned().collect();
        let _ = ids;
    }
    out
}

// ---------------------------------------------------------------- CSV

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// CSV in the column layout of the Gramps CSV format (people, marriages, families).
pub fn export_csv(db: &Database) -> String {
    let mut s = String::new();
    s.push_str("Person,Surname,Given,Call,Suffix,Prefix,Title,Gender,Birth date,Birth place,Birth source,Baptism date,Baptism place,Baptism source,Death date,Death place,Death source,Burial date,Burial place,Burial source,Occupation,Note\n");
    let ev = |p: &Person, t: &str| -> (String, String, String) {
        match db.person_event(p, t) {
            Some(e) => (
                e.date.edit_text(),
                e.place.as_ref().map(|h| db.place_title(h)).unwrap_or_default(),
                e.citations.first().and_then(|c| db.citations.get(c)).and_then(|c| c.source.as_ref()).and_then(|s| db.sources.get(s)).map(|s| s.title.clone()).unwrap_or_default(),
            ),
            None => Default::default(),
        }
    };
    for p in db.people_sorted() {
        let g = match p.gender {
            Gender::Male => "male",
            Gender::Female => "female",
            Gender::Unknown => "unknown",
        };
        let mut cols = vec![format!("[{}]", p.id), p.name.surname(), p.name.first.clone(), p.name.call.clone(), p.name.suffix.clone(), String::new(), p.name.title.clone(), g.into()];
        for t in ["Birth", "Baptism", "Death", "Burial"] {
            let (d, pl, so) = ev(p, t);
            cols.extend([d, pl, so]);
        }
        cols.push(db.person_event(p, "Occupation").map(|e| e.description.clone()).unwrap_or_default());
        cols.push(p.notes.first().and_then(|n| db.notes.get(n)).map(|n| n.text.clone()).unwrap_or_default());
        s.push_str(&cols.iter().map(|c| csv_field(c)).collect::<Vec<_>>().join(","));
        s.push('\n');
    }
    s.push_str("\nMarriage,Husband,Wife,Date,Place,Source,Note\n");
    for f in db.families.values() {
        let id = |h: &Option<Handle>| h.as_ref().and_then(|h| db.people.get(h)).map(|p| format!("[{}]", p.id)).unwrap_or_default();
        let m = db.family_event(f, "Marriage");
        let cols = [
            format!("[{}]", f.id),
            id(&f.father),
            id(&f.mother),
            m.map(|e| e.date.edit_text()).unwrap_or_default(),
            m.and_then(|e| e.place.as_ref()).map(|h| db.place_title(h)).unwrap_or_default(),
            String::new(),
            f.notes.first().and_then(|n| db.notes.get(n)).map(|n| n.text.clone()).unwrap_or_default(),
        ];
        s.push_str(&cols.iter().map(|c| csv_field(c)).collect::<Vec<_>>().join(","));
        s.push('\n');
    }
    s.push_str("\nFamily,Child\n");
    for f in db.families.values() {
        for c in &f.children {
            if let Some(p) = db.people.get(&c.hlink) {
                s.push_str(&format!("[{}],[{}]\n", f.id, p.id));
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    fn by_name(db: &Database, first: &str) -> Handle {
        db.people.values().find(|p| p.name.first == first).unwrap().handle.clone()
    }
    #[test]
    fn relationships() {
        let db = crate::sample::sample_database();
        let thomas = by_name(&db, "Thomas");
        let peter = by_name(&db, "Peter");
        let heinrich = by_name(&db, "Heinrich");
        let julia = by_name(&db, "Julia");
        let lena = by_name(&db, "Lena");
        let ursula = by_name(&db, "Ursula");
        let ludwig = by_name(&db, "Ludwig");
        assert_eq!(relationship(&db, &peter, &thomas).0, "Vater");
        assert_eq!(relationship(&db, &heinrich, &thomas).0, "Großvater");
        assert_eq!(relationship(&db, &ludwig, &thomas).0, "Urgroßvater");
        assert_eq!(relationship(&db, &julia, &thomas).0, "Schwester");
        assert_eq!(relationship(&db, &lena, &julia).0, "Nichte");
        assert_eq!(relationship(&db, &ursula, &thomas).0, "Tante");
        assert_eq!(relationship(&db, &thomas, &lena).0, "Vater");
    }
    #[test]
    fn relationships_en() {
        let db = crate::sample::sample_database();
        let thomas = by_name(&db, "Thomas");
        let ludwig = by_name(&db, "Ludwig");
        let lena = by_name(&db, "Lena");
        let julia = by_name(&db, "Julia");
        let (a, b) = crate::i18n::with_lang(crate::i18n::Lang::En, || (relationship(&db, &ludwig, &thomas).0, relationship(&db, &lena, &julia).0));
        assert_eq!(a, "Great-grandfather");
        assert_eq!(b, "Niece");
        assert_eq!(super::name_for_en(Gender::Male, 3, 2), "1st cousin once removed");
        assert_eq!(super::name_for_en(Gender::Female, 0, 5), "3× great-grandmother");
    }

    #[test]
    fn merge_and_unused() {
        let mut db = crate::sample::sample_database();
        let thomas = by_name(&db, "Thomas");
        let dup = db.add_person("Thomas", "Brandt", Gender::Male);
        db.add_person_event(&dup, "Birth", crate::date::Date::exact(1978, 4, 21), None);
        let d = find_duplicates(&db);
        assert!(d.iter().any(|(a, b, _)| (a == &thomas && b == &dup) || (a == &dup && b == &thomas)));
        let n = db.people.len();
        merge_persons(&mut db, &thomas, &dup);
        assert_eq!(db.people.len(), n - 1);
        let u = find_unused(&db);
        remove_unused(&mut db, &u);
        assert_eq!(find_unused(&db).total(), 0);
        let csv = export_csv(&db);
        assert!(csv.contains("Brandt"));
        let f = filtered_copy(&db, true, true);
        assert!(f.people.values().any(|p| p.name.first == "Lebend"));
    }
}

// ---------------------------------------------------------------- estimated dates

/// Persons without birth data and an estimated birth year (from children,
/// parents, partners or marriage), like Gramps' "Calculate Estimated Dates".
pub fn estimate_births(db: &Database) -> Vec<(Handle, i32, String)> {
    let mut out = vec![];
    for p in db.people.values() {
        if db.birth(p).is_some() {
            continue;
        }
        let mut cands: Vec<(i32, String)> = vec![];
        let kids: Vec<i32> = db.children(&p.handle).iter().filter_map(|c| db.people.get(c)).filter_map(|c| db.birth_year(c)).collect();
        if let Some(k) = kids.iter().min() {
            cands.push((k - 28, "ältestes Kind".into()));
        }
        let (f, m) = db.parents(&p.handle);
        let pys: Vec<i32> = [f, m].into_iter().flatten().filter_map(|h| db.people.get(&h)).filter_map(|x| db.birth_year(x)).collect();
        if let Some(y) = pys.iter().max() {
            cands.push((y + 28, "Eltern".into()));
        }
        for (fam, sp) in db.partnerships(&p.handle) {
            if let Some(y) = sp.as_ref().and_then(|s| db.people.get(s)).and_then(|s| db.birth_year(s)) {
                cands.push((y, "Partner".into()));
            }
            if let Some(y) = db.families.get(&fam).and_then(|f| db.family_event(f, "Marriage")).and_then(|e| e.date.year()) {
                cands.push((y - 25, "Hochzeit".into()));
            }
        }
        if let Some(d) = db.death_year(p) {
            cands.push((d - 65, "Tod".into()));
        }
        if let Some((y, why)) = cands.first().cloned() {
            let avg = cands.iter().map(|c| c.0).sum::<i32>() / cands.len() as i32;
            let _ = y;
            out.push((p.handle.clone(), avg, if cands.len() > 1 { format!("aus {} Angaben", cands.len()) } else { format!("aus {why}") }));
        }
    }
    out
}

pub fn apply_estimates(db: &mut Database, est: &[(Handle, i32, String)]) {
    for (h, y, _) in est {
        let mut d = crate::date::Date::about(*y);
        d.quality = crate::date::DateQual::Estimated;
        db.add_person_event(h, "Birth", d, None);
    }
}

#[cfg(test)]
mod est_tests {
    #[test]
    fn estimates() {
        let mut db = crate::sample::sample_database();
        let h = db.add_person("Test", "Brandt", crate::model::Gender::Male);
        let thomas = db.people.values().find(|p| p.name.first == "Thomas").unwrap().handle.clone();
        let f = db.main_parent_family(&thomas).unwrap();
        let _ = f;
        let fam = db.add_family(Some(h.clone()), None);
        db.add_child(&fam, &thomas);
        let e = super::estimate_births(&db);
        let mine = e.iter().find(|x| x.0 == h).unwrap();
        assert_eq!(mine.1, 1978 - 28);
        super::apply_estimates(&mut db, &e);
        assert!(super::estimate_births(&db).is_empty());
    }
}

// ---------------------------------------------------------------- reorder IDs / sort events

/// Renumbers Gramps IDs (I0000, F0000, E0000 …) in a tidy order, like Gramps' "Reorder IDs".
pub fn reorder_ids(db: &mut Database) {
    let people: Vec<Handle> = db.people_sorted().iter().map(|p| p.handle.clone()).collect();
    for (i, h) in people.iter().enumerate() {
        db.people.get_mut(h).unwrap().id = format!("I{i:04}");
    }
    fn renum<T>(map: &mut std::collections::BTreeMap<Handle, T>, prefix: &str, key: impl Fn(&T) -> String, set: impl Fn(&mut T, String)) {
        let mut hs: Vec<(String, Handle)> = map.iter().map(|(h, v)| (key(v), h.clone())).collect();
        hs.sort();
        for (i, (_, h)) in hs.iter().enumerate() {
            set(map.get_mut(h).unwrap(), format!("{prefix}{i:04}"));
        }
    }
    let sort_keys: HashMap<Handle, String> = db.events.values().map(|e| (e.handle.clone(), format!("{:020}{}", e.date.sort_key().min(99_999_999_999), e.id))).collect();
    renum(&mut db.events, "E", |e| sort_keys[&e.handle].clone(), |e, id| e.id = id);
    let fam_keys: HashMap<Handle, String> = db.families.values().map(|f| (f.handle.clone(), db.family_label(f))).collect();
    renum(&mut db.families, "F", |f| fam_keys[&f.handle].clone(), |f, id| f.id = id);
    let place_keys: HashMap<Handle, String> = db.places.keys().map(|h| (h.clone(), db.place_title(h))).collect();
    renum(&mut db.places, "P", |p| place_keys[&p.handle].clone(), |p, id| p.id = id);
    renum(&mut db.sources, "S", |s| s.title.clone(), |s, id| s.id = id);
    renum(&mut db.citations, "C", |c| format!("{:?}{}", c.source, c.page), |c, id| c.id = id);
    renum(&mut db.notes, "N", |n| n.id.clone(), |n, id| n.id = id);
    renum(&mut db.media, "O", |m| m.path.clone(), |m, id| m.id = id);
    renum(&mut db.repositories, "R", |r| r.name.clone(), |r, id| r.id = id);
}

/// Sorts each person's and family's events chronologically (Gramps "Sort Events").
pub fn sort_events(db: &mut Database) {
    let keys: HashMap<Handle, i64> = db.events.values().map(|e| (e.handle.clone(), e.date.sort_key())).collect();
    for p in db.people.values_mut() {
        p.event_refs.sort_by_key(|r| keys.get(&r.hlink).cloned().unwrap_or(i64::MAX));
    }
    for f in db.families.values_mut() {
        f.event_refs.sort_by_key(|r| keys.get(&r.hlink).cloned().unwrap_or(i64::MAX));
    }
}

#[cfg(test)]
mod reorder_tests {
    #[test]
    fn reorder() {
        let mut db = crate::sample::sample_database();
        super::reorder_ids(&mut db);
        super::sort_events(&mut db);
        let ids: std::collections::HashSet<String> = db.people.values().map(|p| p.id.clone()).collect();
        assert_eq!(ids.len(), db.people.len());
        assert!(db.people.values().any(|p| p.id == "I0000"));
    }
}
