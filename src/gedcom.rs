//! GEDCOM 5.5.1 import and export (also accepted and produced by Gramps / Gramps Web).

use crate::date::{parse_gedcom, Date};
use crate::model::*;
use crate::types;
use std::collections::HashMap;

#[derive(Debug, Default, Clone)]
struct Node {
    tag: String,
    xref: String,
    value: String,
    children: Vec<Node>,
}

impl Node {
    fn child(&self, t: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.tag == t)
    }
    fn val(&self, t: &str) -> String {
        self.child(t).map(|c| c.full_text()).unwrap_or_default()
    }
    fn all<'a>(&'a self, t: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.children.iter().filter(move |c| c.tag == t)
    }
    /// value with CONT/CONC continuation lines merged
    fn full_text(&self) -> String {
        let mut s = self.value.clone();
        for c in &self.children {
            match c.tag.as_str() {
                "CONT" => {
                    s.push('\n');
                    s.push_str(&c.value);
                }
                "CONC" => s.push_str(&c.value),
                _ => {}
            }
        }
        s
    }
}

fn parse_lines(text: &str) -> Vec<Node> {
    let mut roots: Vec<Node> = vec![];
    let mut stack: Vec<(usize, Node)> = vec![];
    let text = text.trim_start_matches('\u{feff}');
    for raw in text.lines() {
        let line = raw.trim_start();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, ' ');
        let Some(level) = parts.next().and_then(|l| l.parse::<usize>().ok()) else {
            continue;
        };
        let rest = parts.next().unwrap_or("");
        let (xref, rest) = if rest.starts_with('@') {
            match rest[1..].find('@') {
                Some(e) => (rest[1..e + 1].to_string(), rest[e + 2..].trim_start()),
                None => (String::new(), rest),
            }
        } else {
            (String::new(), rest)
        };
        let (tag, value) = match rest.split_once(' ') {
            Some((t, v)) => (t.to_string(), v.to_string()),
            None => (rest.to_string(), String::new()),
        };
        let node = Node {
            tag: tag.to_uppercase(),
            xref,
            value,
            children: vec![],
        };
        while let Some((l, _)) = stack.last() {
            if *l >= level {
                let (_, n) = stack.pop().unwrap();
                if let Some((_, parent)) = stack.last_mut() {
                    parent.children.push(n);
                } else {
                    roots.push(n);
                }
            } else {
                break;
            }
        }
        stack.push((level, node));
    }
    while let Some((_, n)) = stack.pop() {
        if let Some((_, parent)) = stack.last_mut() {
            parent.children.push(n);
        } else {
            roots.push(n);
        }
    }
    roots
}

fn strip_at(v: &str) -> String {
    v.trim().trim_matches('@').to_string()
}

struct Importer {
    db: Database,
    ids: HashMap<String, Handle>,
    place_cache: HashMap<String, Handle>,
}

impl Importer {
    fn handle_for(&mut self, xref: &str) -> Handle {
        if let Some(h) = self.ids.get(xref) {
            return h.clone();
        }
        let h = self.db.new_handle();
        self.ids.insert(xref.to_string(), h.clone());
        h
    }

    fn place(&mut self, node: &Node) -> Option<Handle> {
        let title = node.value.trim().to_string();
        if title.is_empty() {
            return None;
        }
        if let Some(h) = self.place_cache.get(&title) {
            return Some(h.clone());
        }
        let parts: Vec<String> = title
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let (mut lat, mut long) = (String::new(), String::new());
        if let Some(map) = node.child("MAP") {
            lat = gedcom_coord(&map.val("LATI"));
            long = gedcom_coord(&map.val("LONG"));
        }
        // build hierarchy from the right (country) to the left (town)
        let mut parent: Option<Handle> = None;
        let mut key = String::new();
        let n = parts.len();
        for (i, part) in parts.iter().enumerate().rev() {
            key = if key.is_empty() {
                part.clone()
            } else {
                format!("{part}, {key}")
            };
            if let Some(h) = self.place_cache.get(&key) {
                parent = Some(h.clone());
                continue;
            }
            let ptype = match (n - 1 - i, n) {
                (_, 1) => "City",
                (0, _) => "Country",
                (1, x) if x > 3 => "State",
                (2, x) if x > 3 => "County",
                _ => {
                    if i == 0 {
                        "City"
                    } else {
                        "County"
                    }
                }
            };
            let (la, lo) = if i == 0 {
                (lat.as_str(), long.as_str())
            } else {
                ("", "")
            };
            let h = self.db.add_place(part, ptype, la, lo, parent.clone());
            self.place_cache.insert(key.clone(), h.clone());
            parent = Some(h);
        }
        parent
    }

    fn note_refs(&mut self, n: &Node) -> Vec<Handle> {
        let mut out = vec![];
        for nn in n.all("NOTE") {
            if nn.value.starts_with('@') {
                out.push(self.handle_for(&strip_at(&nn.value)));
            } else {
                let text = nn.full_text();
                if !text.trim().is_empty() {
                    out.push(self.db.add_note(&text));
                }
            }
        }
        out
    }

    fn citation_refs(&mut self, n: &Node) -> Vec<Handle> {
        let mut out = vec![];
        for s in n.all("SOUR") {
            let src = if s.value.starts_with('@') {
                self.handle_for(&strip_at(&s.value))
            } else {
                let title = s.full_text();
                if title.trim().is_empty() {
                    continue;
                }
                self.db.add_source(&title, "")
            };
            let c = self.db.add_citation(&src, &s.val("PAGE"));
            let notes = self.note_refs(s);
            if let Some(cit) = self.db.citations.get_mut(&c) {
                if let Some(q) = s.child("QUAY") {
                    cit.confidence = q
                        .value
                        .trim()
                        .parse::<u8>()
                        .map(|v| (v + 1).min(4))
                        .unwrap_or(2);
                }
                if let Some(d) = s.child("DATA").and_then(|d| d.child("DATE")) {
                    cit.date = parse_gedcom(&d.value);
                }
                cit.notes = notes;
            }
            out.push(c);
        }
        out
    }

    fn media_refs(&mut self, n: &Node) -> Vec<Handle> {
        let mut out = vec![];
        for o in n.all("OBJE") {
            if o.value.starts_with('@') {
                out.push(self.handle_for(&strip_at(&o.value)));
            } else {
                let file = o.val("FILE");
                if !file.is_empty() {
                    let title = o
                        .child("FILE")
                        .map(|f| f.val("TITL"))
                        .filter(|t| !t.is_empty())
                        .unwrap_or_else(|| o.val("TITL"));
                    out.push(self.db.add_media(&file, &title));
                }
            }
        }
        out
    }

    fn event(&mut self, n: &Node, etype: &str) -> Handle {
        let date = n
            .child("DATE")
            .map(|d| parse_gedcom(&d.value))
            .unwrap_or_default();
        let place = n.child("PLAC").and_then(|p| self.place(p));
        let h = self.db.add_event(etype, date, place);
        let notes = self.note_refs(n);
        let cits = self.citation_refs(n);
        let media = self.media_refs(n);
        let mut desc = n.full_text();
        if desc.trim() == "Y" {
            desc.clear();
        }
        if desc.trim().is_empty() && n.tag != "EVEN" && n.tag != "FACT" {
            desc = n.val("TYPE");
        }
        if let Some(e) = self.db.events.get_mut(&h) {
            e.description = desc.trim().to_string();
            e.cause = n.val("CAUS");
            e.notes = notes;
            e.citations = cits;
            e.media = media;
        }
        h
    }

    fn event_type_of(n: &Node) -> Option<String> {
        if n.tag == "EVEN" || n.tag == "FACT" {
            let t = n.val("TYPE");
            return Some(if t.is_empty() { "Unknown".into() } else { t });
        }
        types::event_from_gedcom(&n.tag).map(|s| s.to_string())
    }
}

fn gedcom_coord(v: &str) -> String {
    let v = v.trim();
    if v.is_empty() {
        return String::new();
    }
    let (sign, num) = match v.chars().next().unwrap() {
        'N' | 'E' | 'n' | 'e' => ("", &v[1..]),
        'S' | 'W' | 's' | 'w' => ("-", &v[1..]),
        _ => ("", v),
    };
    format!("{sign}{num}")
}

pub fn import_bytes(bytes: &[u8]) -> Result<Database, String> {
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(), // Latin-1 fallback
    };
    import_str(&text)
}

pub fn import_str(text: &str) -> Result<Database, String> {
    let roots = parse_lines(text);
    if !roots.iter().any(|r| r.tag == "HEAD") && !roots.iter().any(|r| r.tag == "INDI") {
        return Err("Keine GEDCOM-Datei (HEAD/INDI fehlt)".into());
    }
    let mut im = Importer {
        db: Database::default(),
        ids: HashMap::new(),
        place_cache: HashMap::new(),
    };

    // pass 1: records that others reference
    for r in &roots {
        match r.tag.as_str() {
            "NOTE" if !r.xref.is_empty() => {
                let h = im.handle_for(&r.xref);
                im.db.notes.insert(
                    h.clone(),
                    Note {
                        handle: h,
                        id: r.xref.clone(),
                        change: now_ts(),
                        ntype: "General".into(),
                        text: r.full_text(),
                        ..Default::default()
                    },
                );
            }
            "REPO" => {
                let h = im.handle_for(&r.xref);
                im.db.repositories.insert(
                    h.clone(),
                    Repository {
                        handle: h,
                        id: r.xref.clone(),
                        change: now_ts(),
                        name: r.val("NAME"),
                        rtype: "Library".into(),
                        ..Default::default()
                    },
                );
            }
            "OBJE" => {
                let h = im.handle_for(&r.xref);
                let file = r.child("FILE");
                let path = file.map(|f| f.value.clone()).unwrap_or_default();
                let desc = file
                    .map(|f| f.val("TITL"))
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| r.val("TITL"));
                im.db.media.insert(
                    h.clone(),
                    Media {
                        handle: h,
                        id: r.xref.clone(),
                        change: now_ts(),
                        mime: guess_mime(&path),
                        path,
                        desc,
                        ..Default::default()
                    },
                );
            }
            _ => {}
        }
    }
    for r in &roots {
        if r.tag == "SOUR" {
            let h = im.handle_for(&r.xref);
            let notes = im.note_refs(r);
            let media = im.media_refs(r);
            let repo_refs = r
                .all("REPO")
                .map(|x| RepoRef {
                    hlink: strip_at(&x.value),
                    medium: "Book".into(),
                    callno: x.val("CALN"),
                })
                .collect::<Vec<_>>()
                .into_iter()
                .map(|mut rr| {
                    rr.hlink = im.handle_for(&rr.hlink);
                    rr
                })
                .collect();
            im.db.sources.insert(
                h.clone(),
                Source {
                    handle: h,
                    id: r.xref.clone(),
                    change: now_ts(),
                    title: r.val("TITL"),
                    author: r.val("AUTH"),
                    pubinfo: r.val("PUBL"),
                    abbrev: r.val("ABBR"),
                    notes,
                    media,
                    repo_refs,
                    ..Default::default()
                },
            );
        }
    }
    // pass 2: people
    for r in &roots {
        if r.tag != "INDI" {
            continue;
        }
        let h = im.handle_for(&r.xref);
        let mut names = vec![];
        for n in r.all("NAME") {
            let raw = n.value.clone();
            let mut first;
            let (mut sur, mut suffix) = (String::new(), String::new());
            if let Some(a) = raw.find('/') {
                first = raw[..a].trim().to_string();
                let rest = &raw[a + 1..];
                if let Some(b) = rest.find('/') {
                    sur = rest[..b].trim().to_string();
                    suffix = rest[b + 1..].trim().to_string();
                } else {
                    sur = rest.trim().to_string();
                }
            } else {
                first = raw.trim().to_string();
            }
            if !n.val("GIVN").is_empty() {
                first = n.val("GIVN");
            }
            let surn = n.val("SURN");
            if !surn.is_empty() {
                sur = surn;
            }
            let mut name = Name::new(&first, &sur);
            if let Some(s) = name.surnames.first_mut() {
                s.prefix = n.val("SPFX");
            }
            name.title = n.val("NPFX");
            name.suffix = if n.val("NSFX").is_empty() {
                suffix
            } else {
                n.val("NSFX")
            };
            name.nick = n.val("NICK");
            let t = n.val("TYPE").to_lowercase();
            name.name_type = match t.as_str() {
                "married" => "Married Name",
                "aka" => "Also Known As",
                _ => "Birth Name",
            }
            .into();
            names.push(name);
        }
        let gender = match r.val("SEX").trim() {
            "M" => Gender::Male,
            "F" => Gender::Female,
            _ => Gender::Unknown,
        };
        let mut event_refs = vec![];
        let mut attributes = vec![];
        for c in &r.children {
            if let Some(t) = Importer::event_type_of(c) {
                let e = im.event(c, &t);
                event_refs.push(EventRef {
                    hlink: e,
                    role: "Primary".into(),
                });
            } else if c.tag == "NATI"
                || c.tag == "NCHI"
                || c.tag == "IDNO"
                || c.tag == "SSN"
                || c.tag == "CAST"
                || c.tag == "DSCR"
                || c.tag == "NMR"
            {
                let atype = match c.tag.as_str() {
                    "NATI" => "Nationality",
                    "NCHI" => "Number of Children",
                    "IDNO" => "Identification Number",
                    "SSN" => "Social Security Number",
                    "CAST" => "Caste",
                    "DSCR" => "Description",
                    _ => "Number of Marriages",
                };
                attributes.push(Attribute {
                    atype: atype.into(),
                    value: c.full_text(),
                });
            }
        }
        let child_of: Vec<Handle> = r
            .all("FAMC")
            .map(|f| strip_at(&f.value))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|x| im.handle_for(&x))
            .collect();
        let parent_in: Vec<Handle> = r
            .all("FAMS")
            .map(|f| strip_at(&f.value))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|x| im.handle_for(&x))
            .collect();
        let notes = im.note_refs(r);
        let citations = im.citation_refs(r);
        let media = im.media_refs(r);
        let mut it = names.into_iter();
        let name = it.next().unwrap_or_else(|| Name::new("", ""));
        im.db.people.insert(
            h.clone(),
            Person {
                handle: h,
                id: r.xref.clone(),
                change: now_ts(),
                gender,
                name,
                alt_names: it.collect(),
                event_refs,
                attributes,
                child_of,
                parent_in,
                notes,
                citations,
                media,
                ..Default::default()
            },
        );
    }
    // pass 3: families
    for r in &roots {
        if r.tag != "FAM" {
            continue;
        }
        let h = im.handle_for(&r.xref);
        let father = r
            .child("HUSB")
            .map(|x| strip_at(&x.value))
            .map(|x| im.handle_for(&x));
        let mother = r
            .child("WIFE")
            .map(|x| strip_at(&x.value))
            .map(|x| im.handle_for(&x));
        let mut children = vec![];
        for c in r.all("CHIL") {
            let ch = im.handle_for(&strip_at(&c.value));
            let rel = |t: &str| match c.val(t).to_lowercase().as_str() {
                "adopted" => "Adopted".to_string(),
                "foster" => "Foster".to_string(),
                "stepchild" | "step" => "Stepchild".to_string(),
                _ => "Birth".to_string(),
            };
            children.push(ChildRef {
                hlink: ch,
                frel: rel("_FREL"),
                mrel: rel("_MREL"),
            });
        }
        let mut event_refs = vec![];
        for c in &r.children {
            if let Some(t) = Importer::event_type_of(c) {
                let e = im.event(c, &t);
                event_refs.push(EventRef {
                    hlink: e,
                    role: "Family".into(),
                });
            }
        }
        let rel_type = if event_refs.iter().any(|e| {
            im.db
                .events
                .get(&e.hlink)
                .map(|e| e.etype == "Marriage")
                .unwrap_or(false)
        }) {
            "Married"
        } else {
            "Unknown"
        };
        let notes = im.note_refs(r);
        let citations = im.citation_refs(r);
        let media = im.media_refs(r);
        im.db.families.insert(
            h.clone(),
            Family {
                handle: h,
                id: r.xref.clone(),
                change: now_ts(),
                rel_type: rel_type.into(),
                father,
                mother,
                children,
                event_refs,
                notes,
                citations,
                media,
                ..Default::default()
            },
        );
    }
    // drop dangling references (records missing in file)
    let people: std::collections::HashSet<Handle> = im.db.people.keys().cloned().collect();
    let fams: std::collections::HashSet<Handle> = im.db.families.keys().cloned().collect();
    for p in im.db.people.values_mut() {
        p.child_of.retain(|f| fams.contains(f));
        p.parent_in.retain(|f| fams.contains(f));
    }
    for f in im.db.families.values_mut() {
        if f.father
            .as_ref()
            .map(|x| !people.contains(x))
            .unwrap_or(false)
        {
            f.father = None;
        }
        if f.mother
            .as_ref()
            .map(|x| !people.contains(x))
            .unwrap_or(false)
        {
            f.mother = None;
        }
        f.children.retain(|c| people.contains(&c.hlink));
    }
    // researcher from HEAD/SUBM
    if let Some(subm) = roots.iter().find(|r| r.tag == "SUBM") {
        im.db.header.researcher = subm.val("NAME");
    }
    im.db.repair_links();
    Ok(im.db)
}

// ---------------------------------------------------------------- export

struct Out {
    s: String,
}

impl Out {
    fn line(&mut self, level: usize, tag: &str, value: &str) {
        let mut lines = value.split('\n');
        let first = lines.next().unwrap_or("");
        self.chunked(level, tag, first);
        for l in lines {
            self.chunked(level + 1, "CONT", l);
        }
    }
    fn chunked(&mut self, level: usize, tag: &str, v: &str) {
        let v = v.trim_end_matches('\r');
        let chars: Vec<char> = v.chars().collect();
        let mut i = 0;
        let mut first = true;
        loop {
            let end = (i + 200).min(chars.len());
            let part: String = chars[i..end].iter().collect();
            let (lv, t) = if first {
                (level, tag)
            } else {
                (level + 1, "CONC")
            };
            if part.is_empty() && first {
                self.s.push_str(&format!("{lv} {t}\n"));
            } else if !part.is_empty() {
                self.s.push_str(&format!("{lv} {t} {part}\n"));
            }
            first = false;
            i = end;
            if i >= chars.len() {
                break;
            }
        }
    }
    fn raw(&mut self, s: &str) {
        self.s.push_str(s);
        self.s.push('\n');
    }
}

fn xref(prefix: &str, id: &str, handle: &str) -> String {
    let clean: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if clean.is_empty() {
        format!(
            "{prefix}{}",
            handle
                .trim_start_matches('_')
                .chars()
                .take(12)
                .collect::<String>()
        )
    } else {
        clean
    }
}

pub fn export_string(db: &Database) -> String {
    let mut o = Out {
        s: String::with_capacity(64 * 1024),
    };
    let px: HashMap<&str, String> = db
        .people
        .values()
        .map(|p| (p.handle.as_str(), xref("I", &p.id, &p.handle)))
        .collect();
    let fx: HashMap<&str, String> = db
        .families
        .values()
        .map(|f| (f.handle.as_str(), xref("F", &f.id, &f.handle)))
        .collect();
    let sx: HashMap<&str, String> = db
        .sources
        .values()
        .map(|s| (s.handle.as_str(), xref("S", &s.id, &s.handle)))
        .collect();
    let nx: HashMap<&str, String> = db
        .notes
        .values()
        .map(|n| (n.handle.as_str(), xref("N", &n.id, &n.handle)))
        .collect();
    let rx: HashMap<&str, String> = db
        .repositories
        .values()
        .map(|r| (r.handle.as_str(), xref("R", &r.id, &r.handle)))
        .collect();
    let ox: HashMap<&str, String> = db
        .media
        .values()
        .map(|m| (m.handle.as_str(), xref("O", &m.id, &m.handle)))
        .collect();

    o.raw("0 HEAD");
    o.raw("1 SOUR KINTREE");
    o.raw("2 NAME Kintree");
    o.raw(&format!("2 VERS {}", env!("CARGO_PKG_VERSION")));
    o.raw("1 SUBM @SUBM@");
    o.raw("1 GEDC");
    o.raw("2 VERS 5.5.1");
    o.raw("2 FORM LINEAGE-LINKED");
    o.raw("1 CHAR UTF-8");
    o.raw("1 LANG German");
    o.raw("0 @SUBM@ SUBM");
    o.line(
        1,
        "NAME",
        if db.header.researcher.is_empty() {
            "Unbekannt"
        } else {
            &db.header.researcher
        },
    );

    let place_text = |h: &Option<Handle>| h.as_ref().map(|h| db.place_title(h)).unwrap_or_default();
    let write_refs =
        |o: &mut Out, level: usize, notes: &[Handle], cits: &[Handle], media: &[Handle]| {
            for n in notes {
                if let Some(x) = nx.get(n.as_str()) {
                    o.raw(&format!("{level} NOTE @{x}@"));
                }
            }
            for c in cits {
                if let Some(cit) = db.citations.get(c) {
                    if let Some(x) = cit.source.as_ref().and_then(|s| sx.get(s.as_str())) {
                        o.raw(&format!("{level} SOUR @{x}@"));
                        if !cit.page.is_empty() {
                            o.line(level + 1, "PAGE", &cit.page);
                        }
                        o.raw(&format!(
                            "{} QUAY {}",
                            level + 1,
                            cit.confidence.saturating_sub(1).min(3)
                        ));
                        if !cit.date.is_empty() {
                            o.raw(&format!("{} DATA", level + 1));
                            o.line(level + 2, "DATE", &cit.date.to_gedcom());
                        }
                    }
                }
            }
            for m in media {
                if let Some(x) = ox.get(m.as_str()) {
                    o.raw(&format!("{level} OBJE @{x}@"));
                }
            }
        };
    let write_event = |o: &mut Out, e: &Event| {
        match types::event_gedcom_tag(&e.etype) {
            Some(tag)
                if tag == "OCCU"
                    || tag == "RELI"
                    || tag == "EDUC"
                    || tag == "TITL"
                    || tag == "PROP" =>
            {
                o.line(1, tag, &e.description)
            }
            Some(tag) => {
                if e.description.is_empty() && e.date.is_empty() && e.place.is_none() {
                    o.raw(&format!("1 {tag} Y"));
                } else {
                    o.raw(&format!("1 {tag}"));
                    if !e.description.is_empty() {
                        o.line(2, "TYPE", &e.description);
                    }
                }
            }
            None => {
                o.line(1, "EVEN", &e.description);
                o.line(2, "TYPE", &types::event_label(&e.etype));
            }
        }
        if !e.date.is_empty() {
            o.line(2, "DATE", &e.date.to_gedcom());
        }
        let pt = place_text(&e.place);
        if !pt.is_empty() {
            o.line(2, "PLAC", &pt);
            if let Some(p) = e.place.as_ref().and_then(|h| db.places.get(h)) {
                if !p.lat.is_empty() && !p.long.is_empty() {
                    o.raw("3 MAP");
                    o.raw(&format!("4 LATI {}", to_ged_coord(&p.lat, 'N', 'S')));
                    o.raw(&format!("4 LONG {}", to_ged_coord(&p.long, 'E', 'W')));
                }
            }
        }
        if !e.cause.is_empty() {
            o.line(2, "CAUS", &e.cause);
        }
        write_refs(o, 2, &e.notes, &e.citations, &e.media);
    };

    for p in db.people_sorted() {
        o.raw(&format!("0 @{}@ INDI", px[p.handle.as_str()]));
        for (i, n) in std::iter::once(&p.name)
            .chain(p.alt_names.iter())
            .enumerate()
        {
            let suffix = if n.suffix.is_empty() {
                String::new()
            } else {
                format!(" {}", n.suffix)
            };
            o.line(
                1,
                "NAME",
                &format!("{} /{}/{}", n.first, n.surname(), suffix)
                    .trim()
                    .to_string(),
            );
            if !n.first.is_empty() {
                o.line(2, "GIVN", &n.first);
            }
            if let Some(s) = n.surnames.iter().find(|s| s.primary).or(n.surnames.first()) {
                if !s.prefix.is_empty() {
                    o.line(2, "SPFX", &s.prefix);
                }
                if !s.value.is_empty() {
                    o.line(2, "SURN", &s.value);
                }
            }
            if !n.title.is_empty() {
                o.line(2, "NPFX", &n.title);
            }
            if !n.suffix.is_empty() {
                o.line(2, "NSFX", &n.suffix);
            }
            if !n.nick.is_empty() {
                o.line(2, "NICK", &n.nick);
            }
            if i > 0 {
                let t = match n.name_type.as_str() {
                    "Married Name" => "married",
                    "Also Known As" => "aka",
                    _ => "birth",
                };
                o.line(2, "TYPE", t);
            }
        }
        o.raw(&format!(
            "1 SEX {}",
            match p.gender {
                Gender::Male => "M",
                Gender::Female => "F",
                Gender::Unknown => "U",
            }
        ));
        for r in &p.event_refs {
            if let Some(e) = db.events.get(&r.hlink) {
                write_event(&mut o, e);
            }
        }
        for f in &p.child_of {
            if let Some(x) = fx.get(f.as_str()) {
                o.raw(&format!("1 FAMC @{x}@"));
            }
        }
        for f in &p.parent_in {
            if let Some(x) = fx.get(f.as_str()) {
                o.raw(&format!("1 FAMS @{x}@"));
            }
        }
        write_refs(&mut o, 1, &p.notes, &p.citations, &p.media);
    }
    for f in db.families.values() {
        o.raw(&format!("0 @{}@ FAM", fx[f.handle.as_str()]));
        if let Some(x) = f.father.as_ref().and_then(|h| px.get(h.as_str())) {
            o.raw(&format!("1 HUSB @{x}@"));
        }
        if let Some(x) = f.mother.as_ref().and_then(|h| px.get(h.as_str())) {
            o.raw(&format!("1 WIFE @{x}@"));
        }
        for c in &f.children {
            if let Some(x) = px.get(c.hlink.as_str()) {
                o.raw(&format!("1 CHIL @{x}@"));
                if c.frel != "Birth" && !c.frel.is_empty() {
                    o.line(2, "_FREL", &c.frel);
                }
                if c.mrel != "Birth" && !c.mrel.is_empty() {
                    o.line(2, "_MREL", &c.mrel);
                }
            }
        }
        for r in &f.event_refs {
            if let Some(e) = db.events.get(&r.hlink) {
                write_event(&mut o, e);
            }
        }
        write_refs(&mut o, 1, &f.notes, &f.citations, &f.media);
    }
    for s in db.sources.values() {
        o.raw(&format!("0 @{}@ SOUR", sx[s.handle.as_str()]));
        if !s.title.is_empty() {
            o.line(1, "TITL", &s.title);
        }
        if !s.author.is_empty() {
            o.line(1, "AUTH", &s.author);
        }
        if !s.pubinfo.is_empty() {
            o.line(1, "PUBL", &s.pubinfo);
        }
        if !s.abbrev.is_empty() {
            o.line(1, "ABBR", &s.abbrev);
        }
        for r in &s.repo_refs {
            if let Some(x) = rx.get(r.hlink.as_str()) {
                o.raw(&format!("1 REPO @{x}@"));
                if !r.callno.is_empty() {
                    o.line(2, "CALN", &r.callno);
                }
            }
        }
        write_refs(&mut o, 1, &s.notes, &[], &s.media);
    }
    for r in db.repositories.values() {
        o.raw(&format!("0 @{}@ REPO", rx[r.handle.as_str()]));
        o.line(1, "NAME", &r.name);
    }
    for m in db.media.values() {
        o.raw(&format!("0 @{}@ OBJE", ox[m.handle.as_str()]));
        o.line(1, "FILE", &m.path);
        let form = m.path.rsplit('.').next().unwrap_or("").to_lowercase();
        if !form.is_empty() {
            o.line(2, "FORM", &form);
        }
        if !m.desc.is_empty() {
            o.line(2, "TITL", &m.desc);
        }
    }
    for n in db.notes.values() {
        let x = &nx[n.handle.as_str()];
        let mut lines = n.text.split('\n');
        let first = lines.next().unwrap_or("");
        o.chunked(0, &format!("@{x}@ NOTE"), first);
        for l in lines {
            o.chunked(1, "CONT", l);
        }
    }
    o.raw("0 TRLR");
    o.s
}

fn to_ged_coord(v: &str, pos: char, neg: char) -> String {
    let v = v.trim();
    if let Some(r) = v.strip_prefix('-') {
        format!("{neg}{r}")
    } else if v.starts_with(['N', 'S', 'E', 'W']) {
        v.to_string()
    } else {
        format!("{pos}{v}")
    }
}

#[allow(dead_code)]
pub fn date_for_tests(s: &str) -> Date {
    parse_gedcom(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_sample() {
        let db = crate::sample::sample_database();
        let ged = export_string(&db);
        let back = import_str(&ged).unwrap();
        assert_eq!(back.people.len(), db.people.len());
        assert_eq!(back.families.len(), db.families.len());
        let names: std::collections::BTreeSet<String> =
            db.people.values().map(|p| p.name.full()).collect();
        let names2: std::collections::BTreeSet<String> =
            back.people.values().map(|p| p.name.full()).collect();
        assert_eq!(names, names2);
        // relations survive
        for p in db.people.values() {
            let q = back.people.values().find(|q| q.id == p.id).unwrap();
            assert_eq!(
                db.children(&p.handle).len(),
                back.children(&q.handle).len(),
                "{}",
                p.name.full()
            );
            assert_eq!(
                db.birth(p).map(|e| e.date.clone()),
                back.birth(q).map(|e| e.date.clone())
            );
        }
    }
}
