//! Gramps type names (stored in files, English) with German labels and GEDCOM tags.

/// (Gramps event type, German label, GEDCOM tag, is family event)
pub const EVENT_TYPES: &[(&str, &str, &str, bool)] = &[
    ("Birth", "Geburt", "BIRT", false),
    ("Baptism", "Taufe", "BAPM", false),
    ("Christening", "Kindstaufe", "CHR", false),
    ("Death", "Tod", "DEAT", false),
    ("Burial", "Beerdigung", "BURI", false),
    ("Cremation", "Einäscherung", "CREM", false),
    ("Occupation", "Beruf", "OCCU", false),
    ("Residence", "Wohnort", "RESI", false),
    ("Education", "Ausbildung", "EDUC", false),
    ("Graduation", "Abschluss", "GRAD", false),
    ("Degree", "Akademischer Grad", "_DEG", false),
    ("Confirmation", "Konfirmation", "CONF", false),
    ("First Communion", "Erstkommunion", "FCOM", false),
    ("Religion", "Religion", "RELI", false),
    ("Emigration", "Auswanderung", "EMIG", false),
    ("Immigration", "Einwanderung", "IMMI", false),
    ("Naturalization", "Einbürgerung", "NATU", false),
    ("Census", "Volkszählung", "CENS", false),
    ("Military Service", "Militärdienst", "_MILT", false),
    ("Retirement", "Ruhestand", "RETI", false),
    ("Will", "Testament", "WILL", false),
    ("Probate", "Testamentseröffnung", "PROB", false),
    ("Adopted", "Adoption", "ADOP", false),
    ("Ordination", "Ordination", "ORDN", false),
    ("Nobility Title", "Adelstitel", "TITL", false),
    ("Property", "Besitz", "PROP", false),
    ("Cause Of Death", "Todesursache", "_CAUS", false),
    ("Medical Information", "Medizinische Info", "_MDCL", false),
    ("Marriage", "Hochzeit", "MARR", true),
    ("Engagement", "Verlobung", "ENGA", true),
    ("Marriage Banns", "Aufgebot", "MARB", true),
    ("Marriage Contract", "Ehevertrag", "MARC", true),
    ("Marriage License", "Eheerlaubnis", "MARL", true),
    ("Marriage Settlement", "Ehevereinbarung", "MARS", true),
    ("Divorce", "Scheidung", "DIV", true),
    ("Divorce Filing", "Scheidungsantrag", "DIVF", true),
    ("Annulment", "Annullierung", "ANUL", true),
    ("Alternate Marriage", "Weitere Heirat", "_AMAR", true),
];

pub fn event_label(t: &str) -> String {
    if crate::i18n::is_en() {
        return t.to_string();
    }
    EVENT_TYPES
        .iter()
        .find(|e| e.0 == t)
        .map(|e| e.1.to_string())
        .unwrap_or_else(|| t.to_string())
}

pub fn event_gedcom_tag(t: &str) -> Option<&'static str> {
    EVENT_TYPES
        .iter()
        .find(|e| e.0 == t)
        .map(|e| e.2)
        .filter(|t| !t.starts_with('_'))
}

pub fn event_from_gedcom(tag: &str) -> Option<&'static str> {
    EVENT_TYPES.iter().find(|e| e.2 == tag).map(|e| e.0)
}

/// Neutral symbol name for an event type; each front end maps it to its own icon set
/// (egui: Phosphor, WinUI: Segoe Fluent Icons, macOS: SF Symbols).
pub fn event_symbol(t: &str) -> &'static str {
    match t {
        "Birth" => "star",
        "Baptism" | "Christening" => "drop",
        "Death" => "cross",
        "Burial" | "Cremation" => "flower",
        "Marriage" | "Engagement" | "Alternate Marriage" => "heart",
        "Divorce" | "Annulment" | "Divorce Filing" => "heart-break",
        "Occupation" => "briefcase",
        "Residence" => "house",
        "Education" | "Graduation" | "Degree" => "graduation",
        "Emigration" | "Immigration" | "Naturalization" => "airplane",
        "Military Service" => "shield",
        "Census" => "list",
        _ => "calendar",
    }
}

pub const FAMILY_REL_TYPES: &[(&str, &str)] = &[
    ("Married", "Verheiratet"),
    ("Unmarried", "Unverheiratet"),
    ("Civil Union", "Eingetragene Partnerschaft"),
    ("Unknown", "Unbekannt"),
];

pub fn rel_label(t: &str) -> String {
    if crate::i18n::is_en() {
        return t.to_string();
    }
    FAMILY_REL_TYPES
        .iter()
        .find(|e| e.0 == t)
        .map(|e| e.1.to_string())
        .unwrap_or_else(|| t.to_string())
}

pub const PLACE_TYPES: &[(&str, &str)] = &[
    ("Country", "Land"),
    ("State", "Bundesland"),
    ("County", "Landkreis"),
    ("City", "Stadt"),
    ("Town", "Ort"),
    ("Village", "Dorf"),
    ("Parish", "Pfarrei"),
    ("Municipality", "Gemeinde"),
    ("District", "Bezirk"),
    ("Region", "Region"),
    ("Province", "Provinz"),
    ("Hamlet", "Weiler"),
    ("Farm", "Hof"),
    ("Building", "Gebäude"),
    ("Street", "Straße"),
    ("Unknown", "Unbekannt"),
];

pub fn place_type_label(t: &str) -> String {
    if crate::i18n::is_en() {
        return t.to_string();
    }
    PLACE_TYPES
        .iter()
        .find(|e| e.0 == t)
        .map(|e| e.1.to_string())
        .unwrap_or_else(|| t.to_string())
}

pub const NOTE_TYPES: &[(&str, &str)] = &[
    ("General", "Allgemein"),
    ("Research", "Recherche"),
    ("Transcript", "Abschrift"),
    ("Person Note", "Personennotiz"),
    ("Family Note", "Familiennotiz"),
    ("Event Note", "Ereignisnotiz"),
    ("Source Note", "Quellennotiz"),
    ("Citation", "Zitat"),
];

pub fn note_type_label(t: &str) -> String {
    if crate::i18n::is_en() {
        return t.to_string();
    }
    NOTE_TYPES
        .iter()
        .find(|e| e.0 == t)
        .map(|e| e.1.to_string())
        .unwrap_or_else(|| t.to_string())
}

pub const CONFIDENCE: [&str; 5] = ["Sehr gering", "Gering", "Normal", "Hoch", "Sehr hoch"];

/// Localised confidence label (Gramps 0..=4).
pub fn confidence_label(c: u8) -> &'static str {
    crate::i18n::tr(CONFIDENCE[c.min(4) as usize])
}
