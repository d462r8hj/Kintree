//! Files opened from Finder (double-click, "Open with", drop on the Dock icon).
//!
//! AppKit reports them through `application:openURLs:` on the application delegate. The
//! delegate belongs to winit, which casts it back to its own class, so it can't be replaced.
//! Instead the method is added to winit's class, before the event loop starts: the file that
//! launched the app arrives before eframe creates the app.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use objc2::runtime::{AnyObject, Imp, Sel};
use objc2::{ffi, sel};
use objc2_app_kit::NSApplication;
use objc2_foundation::{MainThreadMarker, NSArray, NSURL};

static PENDING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static REPAINT: OnceLock<egui::Context> = OnceLock::new();

unsafe extern "C" fn open_urls(_this: &AnyObject, _cmd: Sel, _app: &NSApplication, urls: &NSArray<NSURL>) {
    log::info!("Öffnen aus dem Finder: {} Datei(en)", urls.len());
    let paths = urls.iter().filter_map(|url| unsafe { url.path() });
    PENDING.lock().unwrap().extend(paths.map(|p| PathBuf::from(p.to_string())));
    if let Some(ctx) = REPAINT.get() {
        ctx.request_repaint();
    }
}

/// Call after the winit event loop exists and before it runs.
pub fn install() {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(mtm);
    let Some(delegate) = (unsafe { app.delegate() }) else {
        log::warn!("Kein App-Delegate: Öffnen aus dem Finder ist nicht verfügbar");
        return;
    };
    // SAFETY: a protocol object is a pointer to an ordinary Objective-C object.
    let object: &AnyObject = unsafe { &*(&*delegate as *const _ as *const AnyObject) };
    let method: unsafe extern "C" fn(&AnyObject, Sel, &NSApplication, &NSArray<NSURL>) = open_urls;
    // SAFETY: the signature matches the type encoding "v@:@@" of application:openURLs:.
    unsafe {
        ffi::class_addMethod(
            object.class() as *const _ as *mut _,
            sel!(application:openURLs:).as_ptr(),
            Some(std::mem::transmute::<_, unsafe extern "C" fn()>(method) as Imp),
            c"v@:@@".as_ptr(),
        );
    }
    // set again so AppKit notices the new method
    app.setDelegate(Some(&delegate));
}

pub fn set_context(ctx: &egui::Context) {
    let _ = REPAINT.set(ctx.clone());
}

/// The most recently opened file since the last call.
pub fn take() -> Option<PathBuf> {
    PENDING.lock().unwrap().drain(..).next_back()
}
