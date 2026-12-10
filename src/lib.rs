//! Kintree – a genealogy app in Rust + egui, compatible with Gramps / Gramps Web
//! (Gramps XML) and GEDCOM. Runs natively on macOS, Windows, Linux and Android.

#![allow(deprecated)]

// UI-free parts live in the kintree-core crate (core/); re-exported so crate::model etc. keep working.
pub use kintree_core::{date, gedcom, gramps_xml, i18n, i18n_en, io, model, sample, tf, tools, types, xmlmini};

pub mod app;
pub mod grampsweb;
#[cfg(target_os = "macos")]
mod mac_menu;
#[cfg(target_os = "macos")]
mod mac_open;
pub mod platform;
pub mod software;
pub mod theme;
pub mod ui;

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

/// Desktop entry point: runs the app until its window is closed.
#[cfg(not(target_os = "android"))]
pub fn run() -> eframe::Result {
    let creator: eframe::AppCreator<'static> = Box::new(|cc| {
        let mut app = KintreeApp::new(cc);
        if let Some(path) = std::env::args_os().nth(1) {
            app.load_path(std::path::Path::new(&path));
        }
        Ok(Box::new(app))
    });

    // macOS needs a hook between creating and running the event loop (see mac_open).
    #[cfg(target_os = "macos")]
    {
        let event_loop = winit::event_loop::EventLoop::<eframe::UserEvent>::with_user_event().build()?;
        mac_open::install();
        let mut app = eframe::create_native(APP_NAME, native_options(), creator, &event_loop);
        event_loop.run_app(&mut app)?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    eframe::run_native(APP_NAME, native_options(), creator)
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
