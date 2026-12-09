//! Kintree – a genealogy app in Rust + egui, compatible with Gramps / Gramps Web
//! (Gramps XML) and GEDCOM. Runs natively (macOS, Windows, Linux, Android) and on the web.

#![allow(deprecated)]

// UI-free parts live in the kintree-core crate (core/); re-exported so crate::model etc. keep working.
pub use kintree_core::{date, gedcom, gramps_xml, i18n, i18n_en, io, model, sample, tf, tools, types, xmlmini};

pub mod app;
pub mod grampsweb;
#[cfg(target_os = "macos")]
mod mac_menu;
pub mod platform;
pub mod software;
pub mod theme;
pub mod ui;

pub use app::KintreeApp;

pub const APP_NAME: &str = "Kintree";

/// Native window options with the macOS look (transparent, full-size title bar).
#[cfg(not(target_arch = "wasm32"))]
pub fn native_options() -> eframe::NativeOptions {
    let viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_app_id("kintree")
        .with_inner_size([1360.0, 860.0])
        .with_min_inner_size([360.0, 480.0])
        .with_fullsize_content_view(true)
        .with_title_shown(false)
        .with_titlebar_shown(false);
    eframe::NativeOptions {
        viewport,
        ..Default::default()
    }
}

// ---------------------------------------------------------------- web entry

#[cfg(target_arch = "wasm32")]
mod web_entry {
    use wasm_bindgen::prelude::*;
    use wasm_bindgen::JsCast;

    fn has_webgl(document: &web_sys::Document) -> bool {
        let Ok(c) = document.create_element("canvas") else { return false };
        let c: web_sys::HtmlCanvasElement = c.unchecked_into();
        matches!(c.get_context("webgl2"), Ok(Some(_))) || matches!(c.get_context("webgl"), Ok(Some(_)))
    }

    fn fresh_canvas(document: &web_sys::Document) -> web_sys::HtmlCanvasElement {
        let old = document.get_element_by_id("kintree_canvas").unwrap();
        let new: web_sys::HtmlCanvasElement = document.create_element("canvas").unwrap().unchecked_into();
        new.set_id("kintree_canvas");
        let _ = old.replace_with_with_node_1(&new);
        new
    }

    #[wasm_bindgen(start)]
    pub fn start() {
        console_log();
        wasm_bindgen_futures::spawn_local(async {
            let window = web_sys::window().unwrap();
            let document = window.document().unwrap();
            let hash = window.location().hash().unwrap_or_default();
            let force_cpu = hash.contains("renderer=cpu");
            let mut ok = false;
            if !force_cpu && has_webgl(&document) {
                let canvas = document.get_element_by_id("kintree_canvas").unwrap().dyn_into::<web_sys::HtmlCanvasElement>().unwrap();
                let result = eframe::WebRunner::new()
                    .start(canvas, eframe::WebOptions::default(), Box::new(|cc| Ok(Box::new(crate::KintreeApp::new(cc)))))
                    .await;
                match result {
                    Ok(()) => ok = true,
                    Err(e) => log::error!("WebGL-Start fehlgeschlagen: {e:?}"),
                }
            }
            if !ok {
                // CPU fallback (no WebGL available)
                let canvas = fresh_canvas(&document);
                ok = crate::software::web::start(canvas).is_ok();
            }
            if let Some(loading) = document.get_element_by_id("loading") {
                if ok {
                    loading.remove();
                } else {
                    loading.set_inner_html("<p>Die App konnte nicht starten. Bitte einen aktuellen Browser verwenden.</p>");
                }
            }
        });
    }

    fn console_log() {
        std::panic::set_hook(Box::new(|info| {
            web_sys_log(&format!("panic: {info}"));
        }));
    }

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = console, js_name = error)]
        fn web_sys_log(s: &str);
    }
}

// ---------------------------------------------------------------- android entry

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    let mut options = native_options();
    options.android_app = Some(app);
    let _ = eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| Ok(Box::new(KintreeApp::new(cc)))),
    );
}
