//! Kintree core – everything that is not user interface: the data model (close to the Gramps object
//! model), Gramps XML / gpkg / GEDCOM import and export, genealogical dates, relationship terms and
//! the clean-up tools. The egui app uses it as a Rust library; native front ends (WinUI, SwiftUI,
//! GTK) call it through the JSON interface in [`ffi`] (`kt_call` / `kt_free`, see `include/kintree.h`).

pub mod date;
pub mod edit;
pub mod ffi;
pub mod io;
pub mod gedcom;
pub mod gramps_xml;
pub mod i18n;
pub mod i18n_en;
pub mod model;
pub mod sample;
pub mod tools;
pub mod types;
pub mod xmlmini;

pub use ffi::{call, kt_call, kt_free};
