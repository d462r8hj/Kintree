//! Connection to a Gramps Web server (Gramps Web API): log in, download the
//! tree as Gramps XML and upload (import) the local tree.
//!
//! Endpoints used (Gramps Web API):
//!   POST /api/token/                          -> access token
//!   GET|POST /api/exporters/gramps/file       -> file, or a background task
//!   GET /api/tasks/<id>                       -> task status
//!   GET /api/exporters/gramps/file/processed/<name>
//!   POST /api/importers/gramps/file           -> import (adds to the server tree)

use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub enum Msg {
    Info(String),
    Error(String),
    LoggedIn {
        access: String,
        user: String,
    },
    Downloaded(Vec<u8>),
    Uploaded(String),
    /// background task to poll, with what to do when it finished
    Task {
        url: String,
        purpose: Purpose,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Export,
    Import,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Settings {
    pub url: String,
    pub user: String,
}

pub struct GrampsWeb {
    pub settings: Settings,
    pub password: String,
    pub token: Option<String>,
    pub logged_in_as: String,
    pub busy: bool,
    pub log: Vec<(bool, String)>,
    pub inbox: Arc<Mutex<Vec<Msg>>>,
    pub poll: Option<(String, Purpose, f64, u32)>,
}

impl GrampsWeb {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            password: String::new(),
            token: None,
            logged_in_as: String::new(),
            busy: false,
            log: vec![],
            inbox: Arc::new(Mutex::new(vec![])),
            poll: None,
        }
    }

    fn base(&self) -> String {
        let mut u = self.settings.url.trim().trim_end_matches('/').to_string();
        if !u.is_empty() && !u.starts_with("http://") && !u.starts_with("https://") {
            u = format!("https://{u}");
        }
        u.trim_end_matches("/api").to_string()
    }

    fn send(
        &self,
        req: ehttp::Request,
        ctx: &egui::Context,
        handler: impl 'static + Send + FnOnce(ehttp::Response) -> Msg,
    ) {
        let inbox = self.inbox.clone();
        let ctx = ctx.clone();
        ehttp::fetch(req, move |res| {
            let msg = match res {
                Ok(r) => handler(r),
                Err(e) => Msg::Error(crate::tf!("Verbindung fehlgeschlagen: {}. Ist die Adresse richtig und erlaubt der Server den Zugriff (CORS)?", e)),
            };
            inbox.lock().unwrap().push(msg);
            ctx.request_repaint();
        });
    }

    fn authed(&self, mut req: ehttp::Request) -> ehttp::Request {
        if let Some(t) = &self.token {
            req.headers.insert("Authorization", format!("Bearer {t}"));
        }
        req
    }

    pub fn login(&mut self, ctx: &egui::Context) {
        let url = format!("{}/api/token/", self.base());
        let body =
            serde_json::json!({"username": self.settings.user.trim(), "password": self.password});
        let Ok(req) = ehttp::Request::post_json(&url, &body) else {
            return;
        };
        self.busy = true;
        self.log
            .push((true, crate::tf!("Anmelden bei {} …", self.base())));
        let user = self.settings.user.clone();
        self.send(req, ctx, move |r| {
            if !r.ok {
                return Msg::Error(format!(
                    "Anmeldung fehlgeschlagen ({} {})",
                    r.status, r.status_text
                ));
            }
            match r.json::<serde_json::Value>() {
                Ok(v) => match v.get("access_token").and_then(|t| t.as_str()) {
                    Some(t) => Msg::LoggedIn {
                        access: t.to_string(),
                        user,
                    },
                    None => Msg::Error("Antwort enthielt kein Zugangs-Token".into()),
                },
                Err(e) => Msg::Error(format!("Unerwartete Antwort: {e}")),
            }
        });
    }

    pub fn download(&mut self, ctx: &egui::Context, use_post: bool) {
        let url = format!("{}/api/exporters/gramps/file", self.base());
        let req = if use_post {
            ehttp::Request::post(&url, vec![])
        } else {
            ehttp::Request::get(&url)
        };
        let req = self.authed(req);
        self.busy = true;
        self.log
            .push((true, "Stammbaum wird vom Server exportiert …".into()));
        let base = self.base();
        let ctx2 = ctx.clone();
        let inbox = self.inbox.clone();
        let retry_with_post = !use_post;
        self.send(req, ctx, move |r| {
            if (r.status == 405 || r.status == 404) && retry_with_post {
                inbox.lock().unwrap().push(Msg::Info(
                    "Server erwartet einen Export-Auftrag, versuche erneut …".into(),
                ));
                let _ = ctx2;
                return Msg::Task {
                    url: String::from("__retry_post__"),
                    purpose: Purpose::Export,
                };
            }
            handle_export_response(&base, r)
        });
    }

    fn fetch_processed(&mut self, ctx: &egui::Context, url: String) {
        let req = self.authed(ehttp::Request::get(&url));
        let base = self.base();
        self.send(req, ctx, move |r| handle_export_response(&base, r));
    }

    pub fn upload(&mut self, ctx: &egui::Context, gramps_gz: Vec<u8>) {
        let url = format!("{}/api/importers/gramps/file", self.base());
        let mut req = ehttp::Request::post(&url, gramps_gz);
        req.headers
            .insert("Content-Type", "application/octet-stream");
        let req = self.authed(req);
        self.busy = true;
        self.log.push((true, "Stammbaum wird hochgeladen …".into()));
        let base = self.base();
        self.send(req, ctx, move |r| {
            if !r.ok {
                return Msg::Error(crate::tf!("Hochladen fehlgeschlagen ({} {}). Hat das Konto Bearbeitungsrechte?", r.status, r.status_text));
            }
            if let Ok(v) = r.json::<serde_json::Value>() {
                if let Some(t) = task_url(&base, &v) {
                    return Msg::Task {
                        url: t,
                        purpose: Purpose::Import,
                    };
                }
            }
            Msg::Uploaded("Import auf dem Server abgeschlossen.".into())
        });
    }

    /// Process incoming messages; returns downloaded Gramps file bytes if any.
    pub fn pump(&mut self, ctx: &egui::Context) -> Option<Vec<u8>> {
        let msgs: Vec<Msg> = std::mem::take(&mut *self.inbox.lock().unwrap());
        let mut result = None;
        for m in msgs {
            match m {
                Msg::Info(s) => self.log.push((true, s)),
                Msg::Error(s) => {
                    self.busy = false;
                    self.poll = None;
                    self.log.push((false, s));
                }
                Msg::LoggedIn { access, user } => {
                    self.busy = false;
                    self.token = Some(access);
                    self.logged_in_as = user;
                    self.password.clear();
                    self.log.push((true, "Angemeldet.".into()));
                }
                Msg::Downloaded(b) => {
                    self.busy = false;
                    self.poll = None;
                    self.log
                        .push((true, format!("Heruntergeladen ({} kB).", b.len() / 1024)));
                    result = Some(b);
                }
                Msg::Uploaded(s) => {
                    self.busy = false;
                    self.poll = None;
                    self.log.push((true, s));
                }
                Msg::Task { url, purpose } => {
                    if url == "__retry_post__" {
                        self.download(ctx, true);
                    } else if url.contains("/processed/") {
                        self.fetch_processed(ctx, url);
                    } else {
                        let now = ctx.input(|i| i.time);
                        let n = self.poll.as_ref().map(|p| p.3).unwrap_or(0);
                        self.poll = Some((
                            url.trim_end_matches("#wait").to_string(),
                            purpose,
                            now + 1.0,
                            n,
                        ));
                    }
                }
            }
        }
        // poll background task
        if let Some((url, purpose, at, n)) = self.poll.clone() {
            let now = ctx.input(|i| i.time);
            if now >= at {
                if n > 120 {
                    self.poll = None;
                    self.busy = false;
                    self.log
                        .push((false, "Der Server-Auftrag dauert zu lange.".into()));
                } else {
                    self.poll = Some((url.clone(), purpose, f64::INFINITY, n + 1));
                    let req = self.authed(ehttp::Request::get(&url));
                    let base = self.base();
                    let inbox = self.inbox.clone();
                    let ctx2 = ctx.clone();
                    let url2 = url.clone();
                    ehttp::fetch(req, move |res| {
                        let msg = match res {
                            Ok(r) if r.ok => match r.json::<serde_json::Value>() {
                                Ok(v) => {
                                    let state = v
                                        .get("state")
                                        .and_then(|s| s.as_str())
                                        .unwrap_or("")
                                        .to_uppercase();
                                    match state.as_str() {
                                        "SUCCESS" => match purpose {
                                            Purpose::Import => Msg::Uploaded("Import auf dem Server abgeschlossen.".into()),
                                            Purpose::Export => match processed_url(&base, &v) {
                                                Some(u) => Msg::Task { url: u, purpose },
                                                None => Msg::Error("Export fertig, aber keine Datei-Adresse erhalten.".into()),
                                            },
                                        },
                                        "FAILURE" | "REVOKED" => Msg::Error(crate::tf!("Server-Auftrag fehlgeschlagen: {}", v.get("info").map(|i| i.to_string()).unwrap_or_default())),
                                        _ => Msg::Task { url: format!("{url2}#wait"), purpose },
                                    }
                                }
                                Err(e) => Msg::Error(format!("Unerwartete Antwort: {e}")),
                            },
                            Ok(r) => {
                                Msg::Error(crate::tf!("Auftragsstatus nicht abrufbar ({})", r.status))
                            }
                            Err(e) => Msg::Error(crate::tf!("Verbindung fehlgeschlagen: {}", e)),
                        };
                        inbox.lock().unwrap().push(msg);
                        ctx2.request_repaint();
                    });
                }
            } else if at.is_finite() {
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
        result
    }

    pub fn logout(&mut self) {
        self.token = None;
        self.logged_in_as.clear();
        self.log.push((true, "Abgemeldet.".into()));
    }
}

fn is_gramps_bytes(b: &[u8]) -> bool {
    (b.len() > 2 && b[0] == 0x1f && b[1] == 0x8b)
        || b.starts_with(b"<?xml")
        || b.starts_with(b"\xef\xbb\xbf<?xml")
}

fn task_url(base: &str, v: &serde_json::Value) -> Option<String> {
    let t = v.get("task")?;
    if let Some(h) = t.get("href").and_then(|h| h.as_str()) {
        return Some(abs(base, h));
    }
    t.get("id")
        .and_then(|i| i.as_str())
        .map(|id| format!("{base}/api/tasks/{id}"))
}

fn processed_url(base: &str, v: &serde_json::Value) -> Option<String> {
    // look into result/result_object for "url" or "file_name"
    let mut stack = vec![v.clone()];
    while let Some(x) = stack.pop() {
        match &x {
            serde_json::Value::Object(m) => {
                if let Some(u) = m.get("url").and_then(|u| u.as_str()) {
                    return Some(abs(base, u));
                }
                if let Some(f) = m.get("file_name").and_then(|u| u.as_str()) {
                    return Some(format!("{base}/api/exporters/gramps/file/processed/{f}"));
                }
                for (_, val) in m {
                    stack.push(val.clone());
                }
            }
            serde_json::Value::String(s) if s.starts_with('{') => {
                if let Ok(p) = serde_json::from_str::<serde_json::Value>(s) {
                    stack.push(p);
                }
            }
            _ => {}
        }
    }
    None
}

fn abs(base: &str, path: &str) -> String {
    if path.starts_with("http") {
        path.to_string()
    } else {
        format!(
            "{base}{}",
            if path.starts_with('/') {
                path.to_string()
            } else {
                format!("/{path}")
            }
        )
    }
}

fn handle_export_response(base: &str, r: ehttp::Response) -> Msg {
    if !r.ok {
        return Msg::Error(format!(
            "Export fehlgeschlagen ({} {})",
            r.status, r.status_text
        ));
    }
    if is_gramps_bytes(&r.bytes) {
        return Msg::Downloaded(r.bytes);
    }
    if let Ok(v) = r.json::<serde_json::Value>() {
        if let Some(t) = task_url(base, &v) {
            return Msg::Task {
                url: t,
                purpose: Purpose::Export,
            };
        }
        if let Some(u) = processed_url(base, &v) {
            return Msg::Task {
                url: u,
                purpose: Purpose::Export,
            };
        }
    }
    Msg::Error("Der Server lieferte keine Gramps-Datei.".into())
}
