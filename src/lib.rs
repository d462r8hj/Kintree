//! Kintree – a genealogy app in Rust + egui, compatible with Gramps / Gramps Web
//! (Gramps XML) and GEDCOM. Runs natively on macOS, Windows, Linux and Android.

#![allow(deprecated)]

pub mod app;
pub mod date;
pub mod gedcom;
pub mod gramps_xml;
pub mod grampsweb;
pub mod i18n;
pub mod i18n_en;
#[cfg(target_os = "macos")]
mod mac_menu;
pub mod model;
pub mod platform;
pub mod sample;
pub mod software;
pub mod theme;
pub mod tools;
pub mod types;
pub mod ui;
pub mod xmlmini;

pub use app::KintreeApp;

pub const APP_NAME: &str = "Kintree";

/// Native window options with the macOS look (transparent, full-size title bar).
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
