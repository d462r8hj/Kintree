//! File open/save with native dialogs.
//! Results of opening arrive asynchronously through an `Inbox`.

use std::sync::{Arc, Mutex};

pub type Inbox = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

pub fn new_inbox() -> Inbox {
    Arc::new(Mutex::new(Vec::new()))
}

/// Path chosen in the native open dialog, waiting to be loaded.
static PICKED: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

pub fn take_picked() -> Option<std::path::PathBuf> {
    PICKED.lock().unwrap().take()
}

/// Replace a file safely: keep the previous version as `<name>~`, write a temporary
/// file and rename it over the original.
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

/// Whether file dialogs are available on this platform.
pub fn has_file_dialogs() -> bool {
    cfg!(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "linux"
    ))
}

/// Ask the user for a file (.gramps, .ged, .xml); delivers (file name, bytes) into `inbox`.
pub fn open_file(inbox: Inbox, ctx: egui::Context) {
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    {
        let _ = inbox;
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Stammbaum öffnen")
            .add_filter("Stammbaum-Dateien", &["gramps", "gpkg", "ged", "gedcom", "xml"])
            .add_filter("Alle Dateien", &["*"])
            .pick_file()
        {
            *PICKED.lock().unwrap() = Some(path);
            ctx.request_repaint();
        }
    }
    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "linux"
    )))]
    {
        let _ = (inbox, ctx);
    }
}

/// Save bytes with a save dialog.
/// Returns a user-facing message and, on desktop, the chosen path.
pub fn save_file(
    suggested_name: &str,
    bytes: Vec<u8>,
) -> Result<(String, Option<std::path::PathBuf>), String> {
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    {
        let ext = suggested_name
            .rsplit('.')
            .next()
            .unwrap_or("gramps")
            .to_string();
        let Some(path) = rfd::FileDialog::new()
            .set_title("Stammbaum sichern")
            .set_file_name(suggested_name)
            .add_filter(&ext, &[ext.as_str()])
            .save_file()
        else {
            return Err("Abgebrochen".into());
        };
        std::fs::write(&path, bytes).map_err(|e| crate::tf!("Konnte nicht schreiben: {}", e))?;
        Ok((format!("Gesichert: {}", path.display()), Some(path)))
    }
    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "linux"
    )))]
    {
        let _ = (suggested_name, bytes);
        Err("Auf diesem Gerät bitte über Gramps Web synchronisieren.".into())
    }
}

// ---- tiny base64 (for compact local storage) ----
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut lut = [255u8; 256];
    for (i, c) in B64.iter().enumerate() {
        lut[*c as usize] = i as u8;
    }
    let bytes: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut n = 0u32;
        let mut pad = 0;
        for (i, &c) in chunk.iter().enumerate() {
            let v = if c == b'=' {
                pad += 1;
                0
            } else {
                let v = lut[c as usize];
                if v == 255 {
                    return None;
                }
                v
            };
            n |= (v as u32) << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if pad < 2 && chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 && chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn write_keeps_previous_version() {
        let dir = std::env::temp_dir().join(format!("kintree-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.gramps");
        super::write_replacing(&f, b"one").unwrap();
        super::write_replacing(&f, b"two").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"two");
        assert_eq!(std::fs::read(dir.join("a.gramps~")).unwrap(), b"one");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn b64() {
        for s in [&b""[..], b"a", b"ab", b"abc", b"abcd", b"hello world!"] {
            assert_eq!(super::b64_decode(&super::b64_encode(s)).unwrap(), s);
        }
    }
}
