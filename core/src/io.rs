//! Reading and writing family-tree files, independent of any user interface.

use crate::model::Database;
use crate::{gedcom, gramps_xml, tools};

/// Open the bytes of a .gramps (gzip or plain XML), .gpkg or GEDCOM file. `name` is only used to
/// recognise the format.
pub fn import_any(name: &str, bytes: &[u8]) -> Result<Database, String> {
    let lower = name.to_lowercase();
    let is_ged = lower.ends_with(".ged")
        || lower.ends_with(".gedcom")
        || bytes.starts_with(b"0 HEAD")
        || bytes.starts_with(b"\xef\xbb\xbf0 HEAD");
    if lower.ends_with(".gpkg") {
        gramps_xml::import_gpkg(bytes)
    } else if is_ged {
        gedcom::import_bytes(bytes)
    } else {
        gramps_xml::import_bytes(bytes)
    }
}

/// File name without the family-tree extensions, used as the document title.
pub fn display_name(file_name: &str) -> String {
    let mut n = file_name;
    for ext in [".gz", ".gramps", ".xml", ".gpkg", ".gedcom", ".ged"] {
        if n.to_lowercase().ends_with(ext) {
            n = &n[..n.len() - ext.len()];
        }
    }
    n.to_string()
}

/// Export formats: "gramps" (gzip XML, the native format), "xml", "ged", "gpkg", "csv".
pub const EXPORT_KINDS: &[(&str, &str)] = &[
    ("gramps", "gramps"),
    ("xml", "gramps.xml"),
    ("ged", "ged"),
    ("gpkg", "gpkg"),
    ("csv", "csv"),
];

/// Bytes of an export; with `exclude_private` / `protect_living` the privacy filters apply.
pub fn export_bytes(db: &Database, kind: &str, exclude_private: bool, protect_living: bool) -> Vec<u8> {
    let filtered;
    let db = if exclude_private || protect_living {
        filtered = tools::filtered_copy(db, exclude_private, protect_living);
        &filtered
    } else {
        db
    };
    match kind {
        "ged" => gedcom::export_string(db).into_bytes(),
        "xml" => gramps_xml::export_string(db).into_bytes(),
        "csv" => tools::export_csv(db).into_bytes(),
        "gpkg" => gramps_xml::export_gpkg(db),
        _ => gramps_xml::export_gz(db),
    }
}

/// Replace a file safely: keep the previous version as `<name>~`, write a temporary
/// file and rename it over the original. (On the web there is no file system; the call then fails.)
pub fn write_replacing(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let with_suffix = |suffix: &str| {
        let mut p = path.as_os_str().to_owned();
        p.push(suffix);
        std::path::PathBuf::from(p)
    };
    if path.exists() {
        std::fs::copy(path, with_suffix("~"))?;
    }
    let tmp = with_suffix(".tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}
