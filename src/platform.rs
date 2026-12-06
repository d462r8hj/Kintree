//! File open/save for desktop (native dialogs) and web (file input + download).
//! Results of opening arrive asynchronously through an `Inbox`.

use std::sync::{Arc, Mutex};

pub type Inbox = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

pub fn new_inbox() -> Inbox {
    Arc::new(Mutex::new(Vec::new()))
}

/// Path chosen in the native open dialog, waiting to be loaded.
#[cfg(not(target_arch = "wasm32"))]
static PICKED: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

#[cfg(not(target_arch = "wasm32"))]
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
        target_arch = "wasm32",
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
    #[cfg(target_arch = "wasm32")]
    {
        web::open_file(inbox, ctx);
    }
    #[cfg(not(any(
        target_arch = "wasm32",
        target_os = "windows",
        target_os = "macos",
        target_os = "linux"
    )))]
    {
        let _ = (inbox, ctx);
    }
}

/// Save bytes; on desktop with a save dialog, on the web as a download.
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
    #[cfg(target_arch = "wasm32")]
    {
        web::download(suggested_name, &bytes)?;
        Ok((format!("Heruntergeladen: {suggested_name}"), None))
    }
    #[cfg(not(any(
        target_arch = "wasm32",
        target_os = "windows",
        target_os = "macos",
        target_os = "linux"
    )))]
    {
        let _ = (suggested_name, bytes);
        Err("Auf diesem Gerät bitte über Gramps Web synchronisieren.".into())
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::Inbox;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen::JsCast;

    pub fn open_file(inbox: Inbox, ctx: egui::Context) {
        let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        let Ok(el) = doc.create_element("input") else {
            return;
        };
        let input: web_sys::HtmlInputElement = el.unchecked_into();
        input.set_type("file");
        input.set_accept(".gramps,.gpkg,.ged,.gedcom,.xml");
        let input2 = input.clone();
        let onchange = Closure::<dyn FnMut()>::new(move || {
            let Some(files) = input2.files() else { return };
            let Some(file) = files.get(0) else { return };
            let name = file.name();
            let Ok(reader) = web_sys::FileReader::new() else {
                return;
            };
            let reader2 = reader.clone();
            let inbox = inbox.clone();
            let ctx = ctx.clone();
            let onload = Closure::<dyn FnMut()>::new(move || {
                if let Ok(buf) = reader2.result() {
                    let arr = js_sys::Uint8Array::new(&buf);
                    inbox.lock().unwrap().push((name.clone(), arr.to_vec()));
                    ctx.request_repaint();
                }
            });
            reader.set_onload(Some(onload.as_ref().unchecked_ref()));
            onload.forget();
            let _ = reader.read_as_array_buffer(&file);
        });
        input.set_onchange(Some(onchange.as_ref().unchecked_ref()));
        onchange.forget();
        input.click();
    }

    pub fn download(name: &str, bytes: &[u8]) -> Result<(), String> {
        let win = web_sys::window().ok_or("kein Fenster")?;
        let doc = win.document().ok_or("kein Dokument")?;
        let arr = js_sys::Uint8Array::from(bytes);
        let parts = js_sys::Array::new();
        parts.push(&arr.buffer());
        let opts = web_sys::BlobPropertyBag::new();
        opts.set_type("application/octet-stream");
        let blob = web_sys::Blob::new_with_buffer_source_sequence_and_options(&parts, &opts)
            .map_err(|_| "Blob fehlgeschlagen")?;
        let url =
            web_sys::Url::create_object_url_with_blob(&blob).map_err(|_| "URL fehlgeschlagen")?;
        let a: web_sys::HtmlAnchorElement = doc
            .create_element("a")
            .map_err(|_| "a fehlgeschlagen")?
            .unchecked_into();
        a.set_href(&url);
        a.set_download(name);
        a.click();
        let _ = web_sys::Url::revoke_object_url(&url);
        Ok(())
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
