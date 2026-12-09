//! Localisation (German / English). German texts are the keys; the English
//! translations live in `i18n_en.rs`. Missing keys fall back to German.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Lang {
    De,
    En,
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(l: Lang) {
    LANG.store(if l == Lang::En { 1 } else { 0 }, Ordering::Relaxed);
}

thread_local! {
    static OVERRIDE: std::cell::Cell<Option<Lang>> = const { std::cell::Cell::new(None) };
}

/// Run `f` with a language for this thread only (used by tests and exports).
pub fn with_lang<R>(l: Lang, f: impl FnOnce() -> R) -> R {
    let prev = OVERRIDE.with(|o| o.replace(Some(l)));
    let r = f();
    OVERRIDE.with(|o| o.set(prev));
    r
}

pub fn lang() -> Lang {
    if let Some(l) = OVERRIDE.with(|o| o.get()) {
        return l;
    }
    if LANG.load(Ordering::Relaxed) == 1 {
        Lang::En
    } else {
        Lang::De
    }
}

pub fn is_en() -> bool {
    lang() == Lang::En
}

/// Language of the operating system / browser (German if it starts with "de").
pub fn system_lang() -> Lang {
    #[cfg(target_arch = "wasm32")]
    {
        let l = web_sys::window().and_then(|w| w.navigator().language()).unwrap_or_default();
        return if l.to_lowercase().starts_with("de") { Lang::De } else { Lang::En };
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let l = sys_locale().or_else(|| std::env::var("LANG").ok()).unwrap_or_default();
        if l.to_lowercase().starts_with("de") {
            Lang::De
        } else {
            Lang::En
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn sys_locale() -> Option<String> {
    sys_locale::get_locale()
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| crate::i18n_en::EN.iter().cloned().collect())
}

/// Translate a static German text.
pub fn tr(s: &'static str) -> &'static str {
    if is_en() {
        table().get(s).copied().unwrap_or(s)
    } else {
        s
    }
}

/// Translate a runtime string (e.g. a stored type label).
pub fn trs(s: &str) -> String {
    if is_en() {
        table().get(s).map(|x| x.to_string()).unwrap_or_else(|| s.to_string())
    } else {
        s.to_string()
    }
}

/// Fill "{}" placeholders in order.
pub fn fill(t: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(t.len() + 16);
    let mut it = args.iter();
    let mut rest = t;
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        out.push_str(it.next().map(|s| s.as_str()).unwrap_or(""));
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

/// `tf!("{} Personen", n)` – translated format with positional "{}" placeholders.
#[macro_export]
macro_rules! tf {
    ($t:literal $(, $a:expr)* $(,)?) => {
        $crate::i18n::fill($crate::i18n::tr($t), &[$(format!("{}", $a)),*])
    };
}
