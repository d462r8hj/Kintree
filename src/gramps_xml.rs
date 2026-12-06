//! Gramps XML (".gramps", gzip-compressed or plain) import and export.
//! This is the native exchange format of Gramps and Gramps Web.

use crate::date::{Date, DateMod, DateQual, Ymd};
use crate::model::*;
use crate::xmlmini::{self, escape, Element};
use std::fmt::Write as _;
use std::io::{Read, Write};

pub const DTD_VERSION: &str = "1.7.1";

/// Reads plain or gzip-compressed Gramps XML.
pub fn import_bytes(bytes: &[u8]) -> Result<Database, String> {
    let text = if bytes.len() > 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        let mut d = flate2::read::GzDecoder::new(bytes);
        let mut s = String::new();
        d.read_to_string(&mut s)
            .map_err(|e| format!("Entpacken fehlgeschlagen: {e}"))?;
        s
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    };
    import_str(&text)
}

fn hl(e: &Element) -> String {
    e.attr_or("hlink", "")
}

fn refs(e: &Element, n: &str) -> Vec<Handle> {
    e.children_named(n)
        .map(hl)
        .filter(|h| !h.is_empty())
        .collect()
}

fn common(e: &Element) -> (String, String, i64, bool) {
    (
        e.attr_or("handle", ""),
        e.attr_or("id", ""),
        e.attr("change").and_then(|c| c.parse().ok()).unwrap_or(0),
        e.attr("priv") == Some("1"),
    )
}

fn read_date(e: &Element) -> Date {
    let qual = |el: &Element| match el.attr("quality") {
        Some("estimated") => DateQual::Estimated,
        Some("calculated") => DateQual::Calculated,
        _ => DateQual::Regular,
    };
    if let Some(d) = e.child("dateval") {
        let m = match d.attr("type") {
            Some("before") => DateMod::Before,
            Some("after") => DateMod::After,
            Some("about") => DateMod::About,
            _ => DateMod::Exact,
        };
        if let Some(ymd) = Ymd::from_gramps(d.attr("val").unwrap_or("")) {
            return Date {
                modifier: m,
                quality: qual(d),
                start: ymd,
                stop: Ymd::default(),
                text: String::new(),
            };
        }
    }
    for (tag, m) in [("daterange", DateMod::Range), ("datespan", DateMod::Span)] {
        if let Some(d) = e.child(tag) {
            let a = Ymd::from_gramps(d.attr("start").unwrap_or("")).unwrap_or_default();
            let b = Ymd::from_gramps(d.attr("stop").unwrap_or("")).unwrap_or_default();
            return Date {
                modifier: m,
                quality: qual(d),
                start: a,
                stop: b,
                text: String::new(),
            };
        }
    }
    if let Some(d) = e.child("datestr") {
        let t = d.attr_or("val", "");
        if t.trim().is_empty() {
            return Date::default();
        }
        return Date {
            modifier: DateMod::Text,
            text: t,
            ..Default::default()
        };
    }
    Date::default()
}

fn read_name(e: &Element) -> Name {
    let mut n = Name {
        name_type: e.attr_or("type", "Birth Name"),
        ..Default::default()
    };
    n.first = e.child_text("first");
    n.call = e.child_text("call");
    n.title = e.child_text("title");
    n.suffix = e.child_text("suffix");
    n.nick = e.child_text("nick");
    for s in e.children_named("surname") {
        n.surnames.push(Surname {
            value: s.text.trim().to_string(),
            prefix: s.attr_or("prefix", ""),
            primary: s.attr("prim") != Some("0"),
            derivation: s.attr_or("derivation", ""),
            connector: s.attr_or("connector", ""),
        });
    }
    // Gramps 3.x: <last>
    if n.surnames.is_empty() {
        if let Some(l) = e.child("last") {
            n.surnames.push(Surname {
                value: l.text.trim().to_string(),
                prefix: l.attr_or("prefix", ""),
                primary: true,
                ..Default::default()
            });
        }
    }
    if n.surnames.len() > 1 && n.surnames.iter().filter(|s| s.primary).count() > 1 {
        for (i, s) in n.surnames.iter_mut().enumerate() {
            s.primary = i == 0;
        }
    }
    n.date = read_date(e);
    n
}

fn read_address(a: &Element) -> Address {
    Address {
        date: read_date(a),
        street: a.child_text("street"),
        locality: a.child_text("locality"),
        city: a.child_text("city"),
        county: a.child_text("county"),
        state: a.child_text("state"),
        country: a.child_text("country"),
        postal: a.child_text("postal"),
        phone: a.child_text("phone"),
    }
}

fn read_attrs(e: &Element, tag: &str) -> Vec<Attribute> {
    e.children_named(tag)
        .map(|a| Attribute {
            atype: a.attr_or("type", ""),
            value: a.attr_or("value", ""),
        })
        .collect()
}

pub fn import_str(text: &str) -> Result<Database, String> {
    let root = xmlmini::parse(text)?;
    if root.name != "database" {
        return Err("Keine Gramps-XML-Datei (Wurzelelement ist nicht <database>)".into());
    }
    let mut db = Database::default();
    if let Some(h) = root.child("header") {
        if let Some(r) = h.child("researcher") {
            db.header.researcher = r.child_text("resname");
            db.header.email = r.child_text("resemail");
            db.header.address = r.child_text("resaddr");
            db.header.city = r.child_text("rescity");
            db.header.postal = r.child_text("respostal");
            db.header.country = r.child_text("rescountry");
            db.header.phone = r.child_text("resphone");
        }
    }
    if let Some(tags) = root.child("tags") {
        for t in tags.children_named("tag") {
            let (handle, _, change, _) = common(t);
            db.tags.insert(
                handle.clone(),
                Tag {
                    handle,
                    change,
                    name: t.attr_or("name", ""),
                    color: t.attr_or("color", ""),
                    priority: t.attr("priority").and_then(|p| p.parse().ok()).unwrap_or(0),
                },
            );
        }
    }
    if let Some(evs) = root.child("events") {
        for e in evs.children_named("event") {
            let (handle, id, change, private) = common(e);
            db.events.insert(
                handle.clone(),
                Event {
                    handle,
                    id,
                    change,
                    private,
                    etype: e.child_text("type"),
                    date: read_date(e),
                    place: e.child("place").map(hl),
                    cause: e.child_text("cause"),
                    description: e.child_text("description"),
                    notes: refs(e, "noteref"),
                    citations: refs(e, "citationref"),
                    media: refs(e, "objref"),
                    tags: refs(e, "tagref"),
                },
            );
        }
    }
    if let Some(people) = root.child("people") {
        db.header.home_person = people.attr("home").map(|s| s.to_string());
        for p in people.children_named("person") {
            let (handle, id, change, private) = common(p);
            let gender = match p.child_text("gender").as_str() {
                "M" => Gender::Male,
                "F" => Gender::Female,
                _ => Gender::Unknown,
            };
            let mut names = p.children_named("name");
            let mut name = Name::default();
            let mut alt_names = vec![];
            let all: Vec<&Element> = names.by_ref().collect();
            let primary_idx = all
                .iter()
                .position(|n| n.attr("alt") != Some("1"))
                .unwrap_or(0);
            for (i, n) in all.iter().enumerate() {
                if i == primary_idx {
                    name = read_name(n);
                } else {
                    alt_names.push(read_name(n));
                }
            }
            db.people.insert(
                handle.clone(),
                Person {
                    handle,
                    id,
                    change,
                    private,
                    gender,
                    name,
                    alt_names,
                    event_refs: p
                        .children_named("eventref")
                        .map(|r| EventRef {
                            hlink: hl(r),
                            role: r.attr_or("role", "Primary"),
                        })
                        .collect(),
                    media: refs(p, "objref"),
                    attributes: read_attrs(p, "attribute"),
                    addresses: p.children_named("address").map(read_address).collect(),
                    urls: p.children_named("url").map(|u| Url { href: u.attr_or("href", ""), utype: u.attr_or("type", ""), description: u.attr_or("description", "") }).collect(),
                    associations: p.children_named("personref").map(|r| Association { hlink: hl(r), rel: r.attr_or("rel", "") }).collect(),
                    child_of: refs(p, "childof"),
                    parent_in: refs(p, "parentin"),
                    notes: refs(p, "noteref"),
                    citations: refs(p, "citationref"),
                    tags: refs(p, "tagref"),
                },
            );
        }
    }
    if let Some(fams) = root.child("families") {
        for f in fams.children_named("family") {
            let (handle, id, change, private) = common(f);
            db.families.insert(
                handle.clone(),
                Family {
                    handle,
                    id,
                    change,
                    private,
                    rel_type: f
                        .child("rel")
                        .map(|r| r.attr_or("type", "Unknown"))
                        .unwrap_or_else(|| "Unknown".into()),
                    father: f.child("father").map(hl),
                    mother: f.child("mother").map(hl),
                    event_refs: f
                        .children_named("eventref")
                        .map(|r| EventRef {
                            hlink: hl(r),
                            role: r.attr_or("role", "Family"),
                        })
                        .collect(),
                    media: refs(f, "objref"),
                    children: f
                        .children_named("childref")
                        .map(|c| ChildRef {
                            hlink: hl(c),
                            frel: c.attr_or("frel", "Birth"),
                            mrel: c.attr_or("mrel", "Birth"),
                        })
                        .collect(),
                    attributes: read_attrs(f, "attribute"),
                    notes: refs(f, "noteref"),
                    citations: refs(f, "citationref"),
                    tags: refs(f, "tagref"),
                },
            );
        }
    }
    if let Some(cits) = root.child("citations") {
        for c in cits.children_named("citation") {
            let (handle, id, change, private) = common(c);
            db.citations.insert(
                handle.clone(),
                Citation {
                    handle,
                    id,
                    change,
                    private,
                    date: read_date(c),
                    page: c.child_text("page"),
                    confidence: c.child_text("confidence").parse().unwrap_or(2),
                    source: c.child("sourceref").map(hl),
                    notes: refs(c, "noteref"),
                    media: refs(c, "objref"),
                    tags: refs(c, "tagref"),
                },
            );
        }
    }
    if let Some(srcs) = root.child("sources") {
        for s in srcs.children_named("source") {
            let (handle, id, change, private) = common(s);
            db.sources.insert(
                handle.clone(),
                Source {
                    handle,
                    id,
                    change,
                    private,
                    title: s.child_text("stitle"),
                    author: s.child_text("sauthor"),
                    pubinfo: s.child_text("spubinfo"),
                    abbrev: s.child_text("sabbrev"),
                    notes: refs(s, "noteref"),
                    media: refs(s, "objref"),
                    repo_refs: s
                        .children_named("reporef")
                        .map(|r| RepoRef {
                            hlink: hl(r),
                            medium: r.attr_or("medium", ""),
                            callno: r.attr_or("callno", ""),
                        })
                        .collect(),
                    tags: refs(s, "tagref"),
                },
            );
        }
    }
    if let Some(places) = root.child("places") {
        for p in places.children_named("placeobj") {
            let (handle, id, change, private) = common(p);
            let pnames: Vec<String> = p
                .children_named("pname")
                .map(|n| n.attr_or("value", ""))
                .collect();
            let title = p.child_text("ptitle");
            let name = pnames
                .first()
                .cloned()
                .unwrap_or_else(|| title.split(',').next().unwrap_or("").trim().to_string());
            let coord = p.child("coord");
            db.places.insert(
                handle.clone(),
                Place {
                    handle,
                    id,
                    change,
                    private,
                    ptype: p.attr_or("type", "Unknown"),
                    title,
                    name,
                    alt_names: pnames.into_iter().skip(1).collect(),
                    lat: coord.map(|c| c.attr_or("lat", "")).unwrap_or_default(),
                    long: coord.map(|c| c.attr_or("long", "")).unwrap_or_default(),
                    enclosed_by: refs(p, "placeref"),
                    notes: refs(p, "noteref"),
                    citations: refs(p, "citationref"),
                    media: refs(p, "objref"),
                    tags: refs(p, "tagref"),
                },
            );
        }
    }
    if let Some(objs) = root.child("objects") {
        for o in objs.children_named("object") {
            let (handle, id, change, private) = common(o);
            let f = o.child("file");
            db.media.insert(
                handle.clone(),
                Media {
                    handle,
                    id,
                    change,
                    private,
                    path: f.map(|f| f.attr_or("src", "")).unwrap_or_default(),
                    mime: f.map(|f| f.attr_or("mime", "")).unwrap_or_default(),
                    desc: f.map(|f| f.attr_or("description", "")).unwrap_or_default(),
                    date: read_date(o),
                    notes: refs(o, "noteref"),
                    citations: refs(o, "citationref"),
                    tags: refs(o, "tagref"),
                },
            );
        }
    }
    if let Some(repos) = root.child("repositories") {
        for r in repos.children_named("repository") {
            let (handle, id, change, private) = common(r);
            db.repositories.insert(
                handle.clone(),
                Repository {
                    handle,
                    id,
                    change,
                    private,
                    name: r.child_text("rname"),
                    rtype: r.child_text("type"),
                    notes: refs(r, "noteref"),
                    tags: refs(r, "tagref"),
                },
            );
        }
    }
    if let Some(notes) = root.child("notes") {
        for n in notes.children_named("note") {
            let (handle, id, change, private) = common(n);
            db.notes.insert(
                handle.clone(),
                Note {
                    handle,
                    id,
                    change,
                    private,
                    ntype: n.attr_or("type", "General"),
                    text: n.child("text").map(|t| t.text.clone()).unwrap_or_default(),
                    tags: refs(n, "tagref"),
                },
            );
        }
    }
    if let Some(bm) = root.child("bookmarks") {
        db.header.bookmarks = bm.children_named("bookmark").filter(|b| b.attr("target").unwrap_or("person") == "person").map(hl).filter(|h| !h.is_empty()).collect();
    }
    db.repair_links();
    db.seq = (db.people.len() + db.events.len() + db.families.len()) as u64;
    Ok(db)
}

// ---------------------------------------------------------------- export

struct W {
    s: String,
}

impl W {
    fn line(&mut self, depth: usize, text: &str) {
        for _ in 0..depth {
            self.s.push_str("  ");
        }
        self.s.push_str(text);
        self.s.push('\n');
    }
    fn text_el(&mut self, depth: usize, tag: &str, v: &str) {
        if !v.is_empty() {
            self.line(depth, &format!("<{tag}>{}</{tag}>", escape(v)));
        }
    }
    fn refs(&mut self, depth: usize, tag: &str, v: &[Handle]) {
        for h in v {
            self.line(depth, &format!("<{tag} hlink=\"{}\"/>", escape(h)));
        }
    }
    fn date(&mut self, depth: usize, d: &Date) {
        if d.is_empty() {
            return;
        }
        let q = match d.quality {
            DateQual::Regular => String::new(),
            DateQual::Estimated => " quality=\"estimated\"".into(),
            DateQual::Calculated => " quality=\"calculated\"".into(),
        };
        let l = match d.modifier {
            DateMod::Exact => format!("<dateval val=\"{}\"{q}/>", d.start.to_gramps()),
            DateMod::Before => format!(
                "<dateval val=\"{}\" type=\"before\"{q}/>",
                d.start.to_gramps()
            ),
            DateMod::After => format!(
                "<dateval val=\"{}\" type=\"after\"{q}/>",
                d.start.to_gramps()
            ),
            DateMod::About => format!(
                "<dateval val=\"{}\" type=\"about\"{q}/>",
                d.start.to_gramps()
            ),
            DateMod::Range => format!(
                "<daterange start=\"{}\" stop=\"{}\"{q}/>",
                d.start.to_gramps(),
                d.stop.to_gramps()
            ),
            DateMod::Span => format!(
                "<datespan start=\"{}\" stop=\"{}\"{q}/>",
                d.start.to_gramps(),
                d.stop.to_gramps()
            ),
            DateMod::Text => format!("<datestr val=\"{}\"/>", escape(&d.text)),
        };
        self.line(depth, &l);
    }
    fn open(
        &mut self,
        depth: usize,
        tag: &str,
        handle: &str,
        change: i64,
        id: &str,
        private: bool,
        extra: &str,
    ) {
        let mut a = format!("<{tag} handle=\"{}\" change=\"{}\"", escape(handle), change);
        if !id.is_empty() {
            let _ = write!(a, " id=\"{}\"", escape(id));
        }
        if private {
            a.push_str(" priv=\"1\"");
        }
        a.push_str(extra);
        a.push('>');
        self.line(depth, &a);
    }
    fn name(&mut self, depth: usize, n: &Name, alt: bool) {
        let mut a = format!(
            "<name type=\"{}\"",
            escape(if n.name_type.is_empty() {
                "Birth Name"
            } else {
                &n.name_type
            })
        );
        if alt {
            a.push_str(" alt=\"1\"");
        }
        a.push('>');
        self.line(depth, &a);
        self.text_el(depth + 1, "first", &n.first);
        self.text_el(depth + 1, "call", &n.call);
        for s in &n.surnames {
            let mut at = String::new();
            if !s.prefix.is_empty() {
                let _ = write!(at, " prefix=\"{}\"", escape(&s.prefix));
            }
            if !s.primary {
                at.push_str(" prim=\"0\"");
            }
            if !s.derivation.is_empty() {
                let _ = write!(at, " derivation=\"{}\"", escape(&s.derivation));
            }
            if !s.connector.is_empty() {
                let _ = write!(at, " connector=\"{}\"", escape(&s.connector));
            }
            self.line(
                depth + 1,
                &format!("<surname{at}>{}</surname>", escape(&s.value)),
            );
        }
        self.text_el(depth + 1, "suffix", &n.suffix);
        self.text_el(depth + 1, "title", &n.title);
        self.text_el(depth + 1, "nick", &n.nick);
        self.date(depth + 1, &n.date);
        self.line(depth, "</name>");
    }
    fn attrs(&mut self, depth: usize, v: &[Attribute]) {
        for a in v {
            self.line(
                depth,
                &format!(
                    "<attribute type=\"{}\" value=\"{}\"/>",
                    escape(&a.atype),
                    escape(&a.value)
                ),
            );
        }
    }
}

pub fn export_string(db: &Database) -> String {
    let mut w = W {
        s: String::with_capacity(64 * 1024),
    };
    w.line(0, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
    w.line(
        0,
        &format!("<!DOCTYPE database PUBLIC \"-//Gramps//DTD Gramps XML {DTD_VERSION}//EN\""),
    );
    w.line(
        0,
        &format!("\"http://gramps-project.org/xml/{DTD_VERSION}/grampsxml.dtd\">"),
    );
    w.line(
        0,
        &format!("<database xmlns=\"http://gramps-project.org/xml/{DTD_VERSION}/\">"),
    );
    w.line(1, "<header>");
    let today = today_iso();
    w.line(2, &format!("<created date=\"{today}\" version=\"5.2.0\"/>"));
    w.line(2, "<researcher>");
    w.text_el(3, "resname", &db.header.researcher);
    w.text_el(3, "resaddr", &db.header.address);
    w.text_el(3, "rescity", &db.header.city);
    w.text_el(3, "rescountry", &db.header.country);
    w.text_el(3, "respostal", &db.header.postal);
    w.text_el(3, "resphone", &db.header.phone);
    w.text_el(3, "resemail", &db.header.email);
    w.line(2, "</researcher>");
    w.line(1, "</header>");

    if !db.tags.is_empty() {
        w.line(1, "<tags>");
        for t in db.tags.values() {
            w.line(
                2,
                &format!(
                    "<tag handle=\"{}\" change=\"{}\" name=\"{}\" color=\"{}\" priority=\"{}\"/>",
                    escape(&t.handle),
                    t.change,
                    escape(&t.name),
                    escape(if t.color.is_empty() {
                        "#000000000000"
                    } else {
                        &t.color
                    }),
                    t.priority
                ),
            );
        }
        w.line(1, "</tags>");
    }

    if !db.events.is_empty() {
        w.line(1, "<events>");
        for e in db.events.values() {
            w.open(2, "event", &e.handle, e.change, &e.id, e.private, "");
            w.text_el(3, "type", &e.etype);
            w.date(3, &e.date);
            if let Some(p) = &e.place {
                w.line(3, &format!("<place hlink=\"{}\"/>", escape(p)));
            }
            w.text_el(3, "cause", &e.cause);
            w.text_el(3, "description", &e.description);
            w.refs(3, "noteref", &e.notes);
            w.refs(3, "citationref", &e.citations);
            w.refs(3, "objref", &e.media);
            w.refs(3, "tagref", &e.tags);
            w.line(2, "</event>");
        }
        w.line(1, "</events>");
    }

    if !db.people.is_empty() {
        let home = db
            .header
            .home_person
            .as_ref()
            .filter(|h| db.people.contains_key(*h));
        match home {
            Some(h) => w.line(1, &format!("<people home=\"{}\">", escape(h))),
            None => w.line(1, "<people>"),
        }
        for p in db.people.values() {
            w.open(2, "person", &p.handle, p.change, &p.id, p.private, "");
            w.line(3, &format!("<gender>{}</gender>", p.gender.gramps()));
            w.name(3, &p.name, false);
            for n in &p.alt_names {
                w.name(3, n, true);
            }
            for r in &p.event_refs {
                let role = if r.role.is_empty() {
                    "Primary"
                } else {
                    &r.role
                };
                w.line(
                    3,
                    &format!(
                        "<eventref hlink=\"{}\" role=\"{}\"/>",
                        escape(&r.hlink),
                        escape(role)
                    ),
                );
            }
            w.refs(3, "objref", &p.media);
            for a in &p.addresses {
                w.line(3, "<address>");
                w.date(4, &a.date);
                for (t, v) in [("street", &a.street), ("locality", &a.locality), ("city", &a.city), ("county", &a.county), ("state", &a.state), ("country", &a.country), ("postal", &a.postal), ("phone", &a.phone)] {
                    w.text_el(4, t, v);
                }
                w.line(3, "</address>");
            }
            w.attrs(3, &p.attributes);
            for u in &p.urls {
                w.line(3, &format!("<url href=\"{}\" type=\"{}\" description=\"{}\"/>", escape(&u.href), escape(if u.utype.is_empty() { "Web Home" } else { &u.utype }), escape(&u.description)));
            }
            w.refs(3, "childof", &p.child_of);
            w.refs(3, "parentin", &p.parent_in);
            for a in &p.associations {
                w.line(3, &format!("<personref hlink=\"{}\" rel=\"{}\"/>", escape(&a.hlink), escape(&a.rel)));
            }
            w.refs(3, "noteref", &p.notes);
            w.refs(3, "citationref", &p.citations);
            w.refs(3, "tagref", &p.tags);
            w.line(2, "</person>");
        }
        w.line(1, "</people>");
    }

    if !db.families.is_empty() {
        w.line(1, "<families>");
        for f in db.families.values() {
            w.open(2, "family", &f.handle, f.change, &f.id, f.private, "");
            w.line(
                3,
                &format!(
                    "<rel type=\"{}\"/>",
                    escape(if f.rel_type.is_empty() {
                        "Unknown"
                    } else {
                        &f.rel_type
                    })
                ),
            );
            if let Some(h) = &f.father {
                w.line(3, &format!("<father hlink=\"{}\"/>", escape(h)));
            }
            if let Some(h) = &f.mother {
                w.line(3, &format!("<mother hlink=\"{}\"/>", escape(h)));
            }
            for r in &f.event_refs {
                let role = if r.role.is_empty() { "Family" } else { &r.role };
                w.line(
                    3,
                    &format!(
                        "<eventref hlink=\"{}\" role=\"{}\"/>",
                        escape(&r.hlink),
                        escape(role)
                    ),
                );
            }
            w.refs(3, "objref", &f.media);
            for c in &f.children {
                let mut a = format!("<childref hlink=\"{}\"", escape(&c.hlink));
                if !c.mrel.is_empty() && c.mrel != "Birth" {
                    let _ = write!(a, " mrel=\"{}\"", escape(&c.mrel));
                }
                if !c.frel.is_empty() && c.frel != "Birth" {
                    let _ = write!(a, " frel=\"{}\"", escape(&c.frel));
                }
                a.push_str("/>");
                w.line(3, &a);
            }
            w.attrs(3, &f.attributes);
            w.refs(3, "noteref", &f.notes);
            w.refs(3, "citationref", &f.citations);
            w.refs(3, "tagref", &f.tags);
            w.line(2, "</family>");
        }
        w.line(1, "</families>");
    }

    if !db.citations.is_empty() {
        w.line(1, "<citations>");
        for c in db.citations.values() {
            w.open(2, "citation", &c.handle, c.change, &c.id, c.private, "");
            w.date(3, &c.date);
            w.text_el(3, "page", &c.page);
            w.line(
                3,
                &format!("<confidence>{}</confidence>", c.confidence.min(4)),
            );
            w.refs(3, "noteref", &c.notes);
            w.refs(3, "objref", &c.media);
            if let Some(s) = &c.source {
                w.line(3, &format!("<sourceref hlink=\"{}\"/>", escape(s)));
            }
            w.refs(3, "tagref", &c.tags);
            w.line(2, "</citation>");
        }
        w.line(1, "</citations>");
    }

    if !db.sources.is_empty() {
        w.line(1, "<sources>");
        for s in db.sources.values() {
            w.open(2, "source", &s.handle, s.change, &s.id, s.private, "");
            w.text_el(3, "stitle", &s.title);
            w.text_el(3, "sauthor", &s.author);
            w.text_el(3, "spubinfo", &s.pubinfo);
            w.text_el(3, "sabbrev", &s.abbrev);
            w.refs(3, "noteref", &s.notes);
            w.refs(3, "objref", &s.media);
            for r in &s.repo_refs {
                let mut a = format!("<reporef hlink=\"{}\"", escape(&r.hlink));
                if !r.callno.is_empty() {
                    let _ = write!(a, " callno=\"{}\"", escape(&r.callno));
                }
                let _ = write!(
                    a,
                    " medium=\"{}\"/>",
                    escape(if r.medium.is_empty() {
                        "Book"
                    } else {
                        &r.medium
                    })
                );
                w.line(3, &a);
            }
            w.refs(3, "tagref", &s.tags);
            w.line(2, "</source>");
        }
        w.line(1, "</sources>");
    }

    if !db.places.is_empty() {
        w.line(1, "<places>");
        for p in db.places.values() {
            let extra = format!(
                " type=\"{}\"",
                escape(if p.ptype.is_empty() {
                    "Unknown"
                } else {
                    &p.ptype
                })
            );
            w.open(2, "placeobj", &p.handle, p.change, &p.id, p.private, &extra);
            w.text_el(3, "ptitle", &p.title);
            w.line(3, &format!("<pname value=\"{}\"/>", escape(&p.name)));
            for a in &p.alt_names {
                w.line(3, &format!("<pname value=\"{}\"/>", escape(a)));
            }
            if !p.lat.is_empty() || !p.long.is_empty() {
                w.line(
                    3,
                    &format!(
                        "<coord long=\"{}\" lat=\"{}\"/>",
                        escape(&p.long),
                        escape(&p.lat)
                    ),
                );
            }
            w.refs(3, "placeref", &p.enclosed_by);
            w.refs(3, "objref", &p.media);
            w.refs(3, "noteref", &p.notes);
            w.refs(3, "citationref", &p.citations);
            w.refs(3, "tagref", &p.tags);
            w.line(2, "</placeobj>");
        }
        w.line(1, "</places>");
    }

    if !db.media.is_empty() {
        w.line(1, "<objects>");
        for m in db.media.values() {
            w.open(2, "object", &m.handle, m.change, &m.id, m.private, "");
            w.line(
                3,
                &format!(
                    "<file src=\"{}\" mime=\"{}\" description=\"{}\"/>",
                    escape(&m.path),
                    escape(&m.mime),
                    escape(&m.desc)
                ),
            );
            w.refs(3, "noteref", &m.notes);
            w.date(3, &m.date);
            w.refs(3, "citationref", &m.citations);
            w.refs(3, "tagref", &m.tags);
            w.line(2, "</object>");
        }
        w.line(1, "</objects>");
    }

    if !db.repositories.is_empty() {
        w.line(1, "<repositories>");
        for r in db.repositories.values() {
            w.open(2, "repository", &r.handle, r.change, &r.id, r.private, "");
            w.text_el(3, "rname", &r.name);
            w.text_el(
                3,
                "type",
                if r.rtype.is_empty() {
                    "Library"
                } else {
                    &r.rtype
                },
            );
            w.refs(3, "noteref", &r.notes);
            w.refs(3, "tagref", &r.tags);
            w.line(2, "</repository>");
        }
        w.line(1, "</repositories>");
    }

    if !db.notes.is_empty() {
        w.line(1, "<notes>");
        for n in db.notes.values() {
            let extra = format!(
                " type=\"{}\"",
                escape(if n.ntype.is_empty() {
                    "General"
                } else {
                    &n.ntype
                })
            );
            w.open(2, "note", &n.handle, n.change, &n.id, n.private, &extra);
            // note text must not get indentation added
            w.s.push_str(&format!("      <text>{}</text>\n", escape(&n.text)));
            w.refs(3, "tagref", &n.tags);
            w.line(2, "</note>");
        }
        w.line(1, "</notes>");
    }
    let bms: Vec<&Handle> = db.header.bookmarks.iter().filter(|h| db.people.contains_key(*h)).collect();
    if !bms.is_empty() {
        w.line(1, "<bookmarks>");
        for b in bms {
            w.line(2, &format!("<bookmark target=\"person\" hlink=\"{}\"/>", escape(b)));
        }
        w.line(1, "</bookmarks>");
    }
    w.line(0, "</database>");
    w.s
}

/// Gzip-compressed Gramps XML, as written by Gramps ("*.gramps").
pub fn export_gz(db: &Database) -> Vec<u8> {
    let xml = export_string(db);
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = enc.write_all(xml.as_bytes());
    enc.finish().unwrap_or_default()
}

fn today_iso() -> String {
    let secs = now_ts();
    let days = secs.div_euclid(86400);
    // civil from days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_sample() {
        let db = crate::sample::sample_database();
        let xml = export_string(&db);
        let back = import_str(&xml).unwrap();
        assert_eq!(back.people.len(), db.people.len());
        assert_eq!(back.families.len(), db.families.len());
        assert_eq!(back.events.len(), db.events.len());
        for (h, p) in &db.people {
            assert_eq!(&back.people[h], p);
        }
        for (h, e) in &db.events {
            assert_eq!(&back.events[h], e);
        }
        for (h, e) in &db.places {
            assert_eq!(&back.places[h], e);
        }
        for (h, e) in &db.notes {
            assert_eq!(&back.notes[h], e);
        }
        let gz = export_gz(&db);
        let back2 = import_bytes(&gz).unwrap();
        assert_eq!(back2.people.len(), db.people.len());
    }
}

// ---------------------------------------------------------------- Gramps package (.gpkg)

/// Reads a Gramps package (.gpkg: gzip-compressed tar with data.gramps and media files).
pub fn import_gpkg(bytes: &[u8]) -> Result<Database, String> {
    let mut tar = Vec::new();
    flate2::read::GzDecoder::new(bytes).read_to_end(&mut tar).map_err(|e| format!("Paket nicht lesbar: {e}"))?;
    let mut off = 0;
    while off + 512 <= tar.len() {
        let h = &tar[off..off + 512];
        if h.iter().all(|b| *b == 0) {
            break;
        }
        let name = String::from_utf8_lossy(&h[0..100]).trim_end_matches('\0').to_string();
        let size_str = String::from_utf8_lossy(&h[124..136]).trim_matches(|c: char| c == '\0' || c == ' ').to_string();
        let size = usize::from_str_radix(&size_str, 8).unwrap_or(0);
        let start = off + 512;
        let end = (start + size).min(tar.len());
        if name.ends_with(".gramps") || name.ends_with(".xml") {
            return import_bytes(&tar[start..end]);
        }
        off = start + size.div_ceil(512) * 512;
    }
    Err("Im Paket wurde keine data.gramps gefunden".into())
}

/// Writes a Gramps package (.gpkg) containing data.gramps (media files stay referenced by path).
pub fn export_gpkg(db: &Database) -> Vec<u8> {
    let data = export_gz(db);
    let mut tar = vec![0u8; 512];
    let name = b"data.gramps";
    tar[..name.len()].copy_from_slice(name);
    tar[100..108].copy_from_slice(b"0000644\0");
    tar[108..116].copy_from_slice(b"0000000\0");
    tar[116..124].copy_from_slice(b"0000000\0");
    tar[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
    tar[136..148].copy_from_slice(format!("{:011o}\0", now_ts().max(0)).as_bytes());
    tar[156] = b'0';
    tar[257..263].copy_from_slice(b"ustar\0");
    tar[263..265].copy_from_slice(b"00");
    tar[148..156].copy_from_slice(b"        ");
    let sum: u32 = tar[..512].iter().map(|b| *b as u32).sum();
    tar[148..156].copy_from_slice(format!("{:06o}\0 ", sum).as_bytes());
    tar.extend_from_slice(&data);
    tar.resize(512 + data.len().div_ceil(512) * 512 + 1024, 0);
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = enc.write_all(&tar);
    enc.finish().unwrap_or_default()
}

#[cfg(test)]
mod gpkg_tests {
    #[test]
    fn links_roundtrip() {
        let mut db = crate::sample::sample_database();
        let hs: Vec<crate::model::Handle> = db.people.keys().take(2).cloned().collect();
        let p = db.people.get_mut(&hs[0]).unwrap();
        p.associations.push(crate::model::Association { hlink: hs[1].clone(), rel: "Pate".into() });
        p.urls.push(crate::model::Url { href: "https://example.org".into(), utype: "Web Home".into(), description: "Seite".into() });
        p.addresses.push(crate::model::Address { city: "Köln".into(), ..Default::default() });
        db.header.bookmarks.push(hs[1].clone());
        let back = super::import_str(&super::export_string(&db)).unwrap();
        assert_eq!(back.people[&hs[0]], db.people[&hs[0]]);
        assert_eq!(back.header.bookmarks, db.header.bookmarks);
    }

    #[test]
    fn gpkg_roundtrip() {
        let db = crate::sample::sample_database();
        let back = super::import_gpkg(&super::export_gpkg(&db)).unwrap();
        assert_eq!(back.people.len(), db.people.len());
    }
}
