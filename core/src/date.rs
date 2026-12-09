//! Genealogical dates (compatible with Gramps XML and GEDCOM date forms).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum DateMod {
    #[default]
    Exact,
    Before,
    After,
    About,
    /// "between A and B"
    Range,
    /// "from A to B"
    Span,
    /// free text, no parsable value
    Text,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum DateQual {
    #[default]
    Regular,
    Estimated,
    Calculated,
}

/// Year/month/day; 0 means "unknown part".
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub struct Ymd {
    pub y: i32,
    pub m: u8,
    pub d: u8,
}

impl Ymd {
    pub fn new(y: i32, m: u8, d: u8) -> Self {
        Self { y, m, d }
    }
    pub fn is_empty(&self) -> bool {
        self.y == 0 && self.m == 0 && self.d == 0
    }
    /// Gramps form: "1850-03-12", "1850-03", "1850"
    pub fn to_gramps(&self) -> String {
        if self.d != 0 {
            format!("{:04}-{:02}-{:02}", self.y, self.m, self.d)
        } else if self.m != 0 {
            format!("{:04}-{:02}", self.y, self.m)
        } else {
            format!("{:04}", self.y)
        }
    }
    pub fn from_gramps(s: &str) -> Option<Ymd> {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        let (neg, body) = if let Some(rest) = s.strip_prefix('-') {
            (true, rest)
        } else {
            (false, s)
        };
        let mut it = body.split('-');
        let y: i32 = it.next()?.trim().parse().ok()?;
        let m: u8 = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        let d: u8 = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        Some(Ymd {
            y: if neg { -y } else { y },
            m: m.min(12),
            d: d.min(31),
        })
    }
    pub fn display_de(&self) -> String {
        if crate::i18n::is_en() {
            return if self.d != 0 && self.m != 0 {
                format!("{} {} {}", self.d, MONTHS_EN[(self.m - 1) as usize], self.y)
            } else if self.m != 0 {
                format!("{} {}", MONTHS_EN[(self.m - 1) as usize], self.y)
            } else {
                format!("{}", self.y)
            };
        }
        if self.d != 0 && self.m != 0 {
            format!("{}. {} {}", self.d, MONTHS_DE[(self.m - 1) as usize], self.y)
        } else if self.m != 0 {
            format!("{} {}", MONTHS_DE[(self.m - 1) as usize], self.y)
        } else {
            format!("{}", self.y)
        }
    }
    pub fn short_de(&self) -> String {
        if crate::i18n::is_en() {
            let mon = |m: u8| &MONTHS_EN[(m - 1) as usize][..3];
            return if self.d != 0 && self.m != 0 {
                format!("{} {} {}", self.d, mon(self.m), self.y)
            } else if self.m != 0 {
                format!("{} {}", mon(self.m), self.y)
            } else {
                format!("{}", self.y)
            };
        }
        if self.d != 0 && self.m != 0 {
            format!("{:02}.{:02}.{}", self.d, self.m, self.y)
        } else if self.m != 0 {
            format!("{:02}.{}", self.m, self.y)
        } else {
            format!("{}", self.y)
        }
    }
    pub fn to_gedcom(&self) -> String {
        let mut out = String::new();
        if self.d != 0 {
            out.push_str(&format!("{} ", self.d));
        }
        if self.m != 0 {
            out.push_str(GED_MONTHS[(self.m - 1) as usize]);
            out.push(' ');
        }
        out.push_str(&format!("{}", self.y));
        out
    }
    pub fn sort_key(&self) -> i64 {
        self.y as i64 * 10000 + self.m as i64 * 100 + self.d as i64
    }
}

pub const MONTHS_EN: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];

/// Localised month name (1..=12).
pub fn month_name(m: u8) -> &'static str {
    let i = (m.clamp(1, 12) - 1) as usize;
    if crate::i18n::is_en() {
        MONTHS_EN[i]
    } else {
        MONTHS_DE[i]
    }
}

pub const MONTHS_DE: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];
const GED_MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct Date {
    pub modifier: DateMod,
    pub quality: DateQual,
    pub start: Ymd,
    pub stop: Ymd,
    pub text: String,
}

impl Date {
    pub fn exact(y: i32, m: u8, d: u8) -> Self {
        Date {
            start: Ymd::new(y, m, d),
            ..Default::default()
        }
    }
    pub fn about(y: i32) -> Self {
        Date {
            modifier: DateMod::About,
            start: Ymd::new(y, 0, 0),
            ..Default::default()
        }
    }
    pub fn is_empty(&self) -> bool {
        match self.modifier {
            DateMod::Text => self.text.trim().is_empty(),
            _ => self.start.is_empty(),
        }
    }
    pub fn year(&self) -> Option<i32> {
        match self.modifier {
            DateMod::Text => None,
            _ if self.start.y != 0 => Some(self.start.y),
            _ => None,
        }
    }
    pub fn sort_key(&self) -> i64 {
        if self.is_empty() || self.modifier == DateMod::Text {
            i64::MAX
        } else {
            self.start.sort_key()
        }
    }

    fn words() -> [&'static str; 9] {
        if crate::i18n::is_en() {
            ["estimated ", "calculated ", "before", "after", "about", "between", "and", "from", "to"]
        } else {
            ["geschätzt ", "errechnet ", "vor", "nach", "um", "zwischen", "und", "von", "bis"]
        }
    }

    pub fn display(&self) -> String {
        if self.is_empty() {
            return String::new();
        }
        let w = Self::words();
        let q = match self.quality {
            DateQual::Regular => "",
            DateQual::Estimated => w[0],
            DateQual::Calculated => w[1],
        };
        let body = match self.modifier {
            DateMod::Exact => self.start.display_de(),
            DateMod::Before => format!("{} {}", w[2], self.start.display_de()),
            DateMod::After => format!("{} {}", w[3], self.start.display_de()),
            DateMod::About => format!("{} {}", w[4], self.start.display_de()),
            DateMod::Range => format!("{} {} {} {}", w[5], self.start.display_de(), w[6], self.stop.display_de()),
            DateMod::Span => format!("{} {} {} {}", w[7], self.start.display_de(), w[8], self.stop.display_de()),
            DateMod::Text => self.text.clone(),
        };
        format!("{q}{body}")
    }

    /// Compact form used in edit fields; parse(edit_text()) round-trips.
    pub fn edit_text(&self) -> String {
        if self.is_empty() {
            return String::new();
        }
        let w = Self::words();
        let q = match self.quality {
            DateQual::Regular => "",
            DateQual::Estimated => w[0],
            DateQual::Calculated => w[1],
        };
        let body = match self.modifier {
            DateMod::Exact => self.start.short_de(),
            DateMod::Before => format!("{} {}", w[2], self.start.short_de()),
            DateMod::After => format!("{} {}", w[3], self.start.short_de()),
            DateMod::About => format!("{} {}", w[4], self.start.short_de()),
            DateMod::Range => format!("{} {} {} {}", w[5], self.start.short_de(), w[6], self.stop.short_de()),
            DateMod::Span => format!("{} {} {} {}", w[7], self.start.short_de(), w[8], self.stop.short_de()),
            DateMod::Text => self.text.clone(),
        };
        format!("{q}{body}")
    }

    /// Parses German, ISO and GEDCOM-like user input.
    pub fn parse(input: &str) -> Date {
        let raw = input.trim();
        if raw.is_empty() {
            return Date::default();
        }
        let mut s = raw.to_lowercase();
        let mut quality = DateQual::Regular;
        for (p, q) in [
            ("geschätzt ", DateQual::Estimated),
            ("estimated ", DateQual::Estimated),
            ("calculated ", DateQual::Calculated),
            ("est ", DateQual::Estimated),
            ("errechnet ", DateQual::Calculated),
            ("cal ", DateQual::Calculated),
        ] {
            if let Some(r) = s.strip_prefix(p) {
                s = r.trim().to_string();
                quality = q;
            }
        }
        let two = |a: &str, b: &str, m: DateMod| -> Option<Date> {
            Some(Date {
                modifier: m,
                quality,
                start: parse_ymd(a)?,
                stop: parse_ymd(b)?,
                text: String::new(),
            })
        };
        for (pre, mid, m) in [
            ("zwischen ", " und ", DateMod::Range),
            ("bet ", " and ", DateMod::Range),
            ("between ", " and ", DateMod::Range),
            ("von ", " bis ", DateMod::Span),
            ("from ", " to ", DateMod::Span),
        ] {
            if let Some(r) = s.strip_prefix(pre) {
                if let Some((a, b)) = r.split_once(mid) {
                    if let Some(d) = two(a, b, m) {
                        return d;
                    }
                }
            }
        }
        for (pre, m) in [
            ("vor ", DateMod::Before),
            ("bef ", DateMod::Before),
            ("before ", DateMod::Before),
            ("nach ", DateMod::After),
            ("aft ", DateMod::After),
            ("after ", DateMod::After),
            ("um ", DateMod::About),
            ("ca. ", DateMod::About),
            ("ca ", DateMod::About),
            ("etwa ", DateMod::About),
            ("abt ", DateMod::About),
            ("about ", DateMod::About),
        ] {
            if let Some(r) = s.strip_prefix(pre) {
                if let Some(ymd) = parse_ymd(r) {
                    return Date {
                        modifier: m,
                        quality,
                        start: ymd,
                        stop: Ymd::default(),
                        text: String::new(),
                    };
                }
            }
        }
        if let Some(ymd) = parse_ymd(&s) {
            return Date {
                modifier: DateMod::Exact,
                quality,
                start: ymd,
                stop: Ymd::default(),
                text: String::new(),
            };
        }
        Date {
            modifier: DateMod::Text,
            text: raw.to_string(),
            ..Default::default()
        }
    }

    pub fn to_gedcom(&self) -> String {
        let q = match self.quality {
            DateQual::Regular => "",
            DateQual::Estimated => "EST ",
            DateQual::Calculated => "CAL ",
        };
        match self.modifier {
            DateMod::Exact => format!("{q}{}", self.start.to_gedcom()),
            DateMod::Before => format!("BEF {}", self.start.to_gedcom()),
            DateMod::After => format!("AFT {}", self.start.to_gedcom()),
            DateMod::About => format!("ABT {}", self.start.to_gedcom()),
            DateMod::Range => format!(
                "BET {} AND {}",
                self.start.to_gedcom(),
                self.stop.to_gedcom()
            ),
            DateMod::Span => format!(
                "FROM {} TO {}",
                self.start.to_gedcom(),
                self.stop.to_gedcom()
            ),
            DateMod::Text => format!("({})", self.text),
        }
    }
}

fn month_from_name(s: &str) -> Option<u8> {
    let s = s.trim_end_matches('.');
    let names: [&[&str]; 12] = [
        &["jan", "januar", "january", "jänner"],
        &["feb", "februar", "february"],
        &["mar", "mär", "märz", "march", "maerz"],
        &["apr", "april"],
        &["may", "mai"],
        &["jun", "juni", "june"],
        &["jul", "juli", "july"],
        &["aug", "august"],
        &["sep", "sept", "september"],
        &["oct", "okt", "oktober", "october"],
        &["nov", "november"],
        &["dec", "dez", "dezember", "december"],
    ];
    for (i, list) in names.iter().enumerate() {
        if list.contains(&s) {
            return Some(i as u8 + 1);
        }
    }
    None
}

/// "12.03.1850", "3.1850", "1850", "1850-03-12", "12 MAR 1850", "12. März 1850", "MAR 1850"
pub fn parse_ymd(s: &str) -> Option<Ymd> {
    let s = s.trim().to_lowercase();
    if s.is_empty() {
        return None;
    }
    let valid = |y: i32, m: u8, d: u8| m <= 12 && d <= 31 && y != 0;
    // ISO
    if s.contains('-') && !s.starts_with('-') {
        let p: Vec<&str> = s.split('-').collect();
        if p[0].len() >= 3 {
            let y = p[0].parse().ok()?;
            let m = p.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
            let d = p.get(2).and_then(|v| v.parse().ok()).unwrap_or(0);
            return valid(y, m, d).then_some(Ymd::new(y, m, d));
        }
    }
    // dotted / slashed numbers
    if s.chars()
        .all(|c| c.is_ascii_digit() || c == '.' || c == '/')
    {
        let p: Vec<&str> = s.split(['.', '/']).filter(|x| !x.is_empty()).collect();
        return match p.len() {
            1 => {
                let y = p[0].parse().ok()?;
                valid(y, 0, 0).then_some(Ymd::new(y, 0, 0))
            }
            2 => {
                let m = p[0].parse().ok()?;
                let y = p[1].parse().ok()?;
                valid(y, m, 0).then_some(Ymd::new(y, m, 0))
            }
            3 => {
                let d = p[0].parse().ok()?;
                let m = p[1].parse().ok()?;
                let y = p[2].parse().ok()?;
                valid(y, m, d).then_some(Ymd::new(y, m, d))
            }
            _ => None,
        };
    }
    // words: "12 mar 1850", "12. märz 1850", "märz 1850"
    let p: Vec<&str> = s.split_whitespace().collect();
    match p.len() {
        2 => {
            let m = month_from_name(p[0])?;
            let y = p[1].parse().ok()?;
            valid(y, m, 0).then_some(Ymd::new(y, m, 0))
        }
        3 => {
            let d = p[0].trim_end_matches('.').parse().ok()?;
            let m = month_from_name(p[1])?;
            let y = p[2].parse().ok()?;
            valid(y, m, d).then_some(Ymd::new(y, m, d))
        }
        _ => None,
    }
}

/// Parses a GEDCOM DATE value.
pub fn parse_gedcom(s: &str) -> Date {
    let t = s.trim();
    if t.starts_with('(') && t.ends_with(')') {
        return Date {
            modifier: DateMod::Text,
            text: t[1..t.len() - 1].to_string(),
            ..Default::default()
        };
    }
    let up = t.to_uppercase();
    let (q, rest) = if let Some(r) = up.strip_prefix("EST ") {
        (DateQual::Estimated, r.to_string())
    } else if let Some(r) = up.strip_prefix("CAL ") {
        (DateQual::Calculated, r.to_string())
    } else {
        (DateQual::Regular, up.clone())
    };
    let mut d = Date::parse(&rest);
    if d.modifier == DateMod::Text {
        d.text = t.to_string();
    } else if q != DateQual::Regular {
        d.quality = q;
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        for s in [
            "12.03.1850",
            "um 1850",
            "vor 03.1901",
            "zwischen 1850 und 1860",
            "von 1900 bis 1910",
            "geschätzt 1820",
        ] {
            let d = Date::parse(s);
            assert_ne!(d.modifier, DateMod::Text, "{s}");
            assert_eq!(Date::parse(&d.edit_text()), d);
            assert_eq!(parse_gedcom(&d.to_gedcom()), d, "{s}");
        }
        assert_eq!(Date::parse("12 MAR 1850").start, Ymd::new(1850, 3, 12));
        assert_eq!(Ymd::from_gramps("1850-03").unwrap(), Ymd::new(1850, 3, 0));
    }
}
