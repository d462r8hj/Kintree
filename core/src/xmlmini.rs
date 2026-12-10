//! A tiny, dependency-free XML reader producing a DOM. Good enough for
//! Gramps XML (elements, attributes, text, entities, CDATA, comments).

#[derive(Debug, Default, Clone)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Element>,
    pub text: String,
}

impl Element {
    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(a, _)| a == k)
            .map(|(_, v)| v.as_str())
    }
    pub fn attr_or(&self, k: &str, d: &str) -> String {
        self.attr(k).unwrap_or(d).to_string()
    }
    pub fn child(&self, n: &str) -> Option<&Element> {
        self.children.iter().find(|c| c.name == n)
    }
    pub fn children_named<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.children.iter().filter(move |c| c.name == n)
    }
    pub fn child_text(&self, n: &str) -> String {
        self.child(n)
            .map(|c| c.text.trim().to_string())
            .unwrap_or_default()
    }
}

fn local(name: &str) -> String {
    match name.rsplit_once(':') {
        Some((_, l)) => l.to_string(),
        None => name.to_string(),
    }
}

pub fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if let Some(end) = rest.find(';') {
            let ent = &rest[1..end];
            let rep = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(c) = rep {
                out.push(c);
                rest = &rest[end + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &rest[1..];
    }
    out.push_str(rest);
    out
}

pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\n' && c != '\t' && c != '\r' => {}
            c => o.push(c),
        }
    }
    o
}

pub fn parse(src: &str) -> Result<Element, String> {
    let b = src.as_bytes();
    let mut i = 0usize;
    let mut stack: Vec<Element> = vec![Element {
        name: "#document".into(),
        ..Default::default()
    }];
    let n = b.len();
    while i < n {
        if b[i] == b'<' {
            if src[i..].starts_with("<!--") {
                let e = src[i..].find("-->").ok_or("Kommentar nicht geschlossen")?;
                i += e + 3;
            } else if src[i..].starts_with("<![CDATA[") {
                let e = src[i..].find("]]>").ok_or("CDATA nicht geschlossen")?;
                let txt = &src[i + 9..i + e];
                stack.last_mut().unwrap().text.push_str(txt);
                i += e + 3;
            } else if src[i..].starts_with("<?") {
                let e = src[i..].find("?>").ok_or("Anweisung nicht geschlossen")?;
                i += e + 2;
            } else if src[i..].starts_with("<!") {
                // DOCTYPE (possibly with internal subset)
                let mut depth = 0;
                let mut j = i;
                while j < n {
                    match b[j] {
                        b'[' => depth += 1,
                        b']' => depth -= 1,
                        b'>' if depth <= 0 => break,
                        _ => {}
                    }
                    j += 1;
                }
                i = j + 1;
            } else if src[i..].starts_with("</") {
                let e = src[i..].find('>').ok_or("Endtag nicht geschlossen")?;
                let name = local(src[i + 2..i + e].trim());
                i += e + 1;
                if stack.len() < 2 {
                    return Err(format!("Unerwartetes Endtag </{name}>"));
                }
                let el = stack.pop().unwrap();
                if el.name != name {
                    return Err(format!("Endtag </{name}> passt nicht zu <{}>", el.name));
                }
                stack.last_mut().unwrap().children.push(el);
            } else {
                // start tag
                let mut j = i + 1;
                let mut quote: Option<u8> = None;
                while j < n {
                    let c = b[j];
                    match quote {
                        Some(q) if c == q => quote = None,
                        Some(_) => {}
                        None if c == b'"' || c == b'\'' => quote = Some(c),
                        None if c == b'>' => break,
                        None => {}
                    }
                    j += 1;
                }
                if j >= n {
                    return Err("Starttag nicht geschlossen".into());
                }
                let mut inner = &src[i + 1..j];
                let self_close = inner.ends_with('/');
                if self_close {
                    inner = &inner[..inner.len() - 1];
                }
                let el = parse_tag(inner);
                i = j + 1;
                if self_close {
                    stack.last_mut().unwrap().children.push(el);
                } else {
                    stack.push(el);
                }
            }
        } else {
            let e = src[i..].find('<').map(|x| i + x).unwrap_or(n);
            let txt = &src[i..e];
            if stack.len() > 1 {
                stack
                    .last_mut()
                    .unwrap()
                    .text
                    .push_str(&decode_entities(txt));
            }
            i = e;
        }
    }
    if stack.len() != 1 {
        return Err(format!(
            "Element <{}> nicht geschlossen",
            stack.last().unwrap().name
        ));
    }
    let doc = stack.pop().unwrap();
    doc.children
        .into_iter()
        .next()
        .ok_or_else(|| "Leeres Dokument".to_string())
}

fn parse_tag(inner: &str) -> Element {
    let inner = inner.trim();
    let name_end = inner
        .find(|c: char| c.is_whitespace())
        .unwrap_or(inner.len());
    let mut el = Element {
        name: local(&inner[..name_end]),
        ..Default::default()
    };
    let mut rest = inner[name_end..].trim_start();
    while !rest.is_empty() {
        let Some(eq) = rest.find('=') else { break };
        let key = rest[..eq].trim().to_string();
        rest = rest[eq + 1..].trim_start();
        let Some(q) = rest.chars().next() else { break };
        if q != '"' && q != '\'' {
            break;
        }
        let Some(end) = rest[1..].find(q) else { break };
        let val = decode_entities(&rest[1..1 + end]);
        if !key.starts_with("xmlns") {
            el.attrs.push((local(&key), val));
        }
        rest = rest[end + 2..].trim_start();
    }
    el
}

#[cfg(test)]
mod tests {
    #[test]
    fn basic() {
        let d = super::parse("<?xml version=\"1.0\"?><!DOCTYPE x PUBLIC \"a\" \"b\"><x a='1 &amp; 2'><y>T&lt;t</y><z/><!-- c --></x>").unwrap();
        assert_eq!(d.name, "x");
        assert_eq!(d.attr("a"), Some("1 & 2"));
        assert_eq!(d.child_text("y"), "T<t");
        assert!(d.child("z").is_some());
    }
}
