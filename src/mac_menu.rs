//! Native macOS menu bar. Clicks are queued and handled in the next frame.
//! There are deliberately no native Cut/Copy/Paste/Undo shortcuts: AppKit would swallow
//! those keys before egui's text fields see them.

use std::sync::mpsc::{channel, Receiver};

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

pub struct MacMenu {
    // the menu has to stay alive as long as the app
    _menu: Menu,
    events: Receiver<String>,
}

impl MacMenu {
    pub fn install(ctx: &egui::Context) -> Option<Self> {
        let menu = build().map_err(|e| log::warn!("Menüleiste: {e}")).ok()?;
        menu.init_for_nsapp();
        let (tx, events) = channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            let _ = tx.send(e.id.0);
            ctx.request_repaint();
        })));
        Some(Self { _menu: menu, events })
    }

    pub fn drain(&self) -> Vec<String> {
        self.events.try_iter().collect()
    }
}

fn item(id: &str, title: &str, key: Option<(Modifiers, Code)>) -> MenuItem {
    let accel = key.map(|(m, c)| Accelerator::new(m, c));
    MenuItem::with_id(id, title, true, accel)
}

fn build() -> muda::Result<Menu> {
    let cmd = Modifiers::SUPER;
    let sep = PredefinedMenuItem::separator;
    let app = Submenu::with_items(
        crate::APP_NAME,
        true,
        &[
            &PredefinedMenuItem::about(Some("Über Kintree"), None),
            &sep(),
            &PredefinedMenuItem::services(Some("Dienste")),
            &sep(),
            &PredefinedMenuItem::hide(Some("Kintree ausblenden")),
            &PredefinedMenuItem::hide_others(Some("Andere ausblenden")),
            &PredefinedMenuItem::show_all(Some("Alle einblenden")),
            &sep(),
            // not the predefined Quit: that ends the process without saving the app state
            &item("quit", "Kintree beenden", Some((cmd, Code::KeyQ))),
        ],
    )?;
    let file = Submenu::with_items(
        "Ablage",
        true,
        &[
            &item("new_tree", "Neuer Stammbaum …", None),
            &item("new_person", "Neue Person", Some((cmd, Code::KeyN))),
            &item("open", "Öffnen …", Some((cmd, Code::KeyO))),
            &sep(),
            &item("save", "Sichern", Some((cmd, Code::KeyS))),
            &item("save_as", "Sichern unter …", Some((cmd | Modifiers::SHIFT, Code::KeyS))),
            &sep(),
            &item("export_ged", "Als GEDCOM exportieren …", None),
            &item("export_gpkg", "Als Gramps-Paket exportieren …", None),
            &item("export_csv", "Als CSV exportieren …", None),
        ],
    )?;
    let edit = Submenu::with_items(
        "Bearbeiten",
        true,
        &[&item("undo", "Widerrufen", None), &item("redo", "Wiederholen", None)],
    )?;
    let view = Submenu::with_items(
        "Darstellung",
        true,
        &[
            &item("inspector", "Inspektor ein-/ausblenden", Some((cmd | Modifiers::ALT, Code::KeyI))),
            &PredefinedMenuItem::fullscreen(Some("Vollbild")),
        ],
    )?;
    let window = Submenu::with_items(
        "Fenster",
        true,
        &[
            &PredefinedMenuItem::minimize(Some("Im Dock ablegen")),
            &PredefinedMenuItem::maximize(Some("Zoomen")),
        ],
    )?;
    let help = Submenu::with_items("Hilfe", true, &[&item("onboarding", "Einführung", None)])?;
    let menu = Menu::with_items(&[&app, &file, &edit, &view, &window, &help])?;
    window.set_as_windows_menu_for_nsapp();
    help.set_as_help_menu_for_nsapp();
    Ok(menu)
}
