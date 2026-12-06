// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    env_logger::init();
    eframe::run_native(
        kintree::APP_NAME,
        kintree::native_options(),
        Box::new(|cc| {
            let mut app = kintree::KintreeApp::new(cc);
            if let Some(path) = std::env::args_os().nth(1) {
                app.load_path(std::path::Path::new(&path));
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {}
