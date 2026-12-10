//! Small widget helpers shared by the pages.

use adw::prelude::*;
use serde_json::Value;
use std::rc::Rc;

use crate::core::{t, J};

pub fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    l.set_wrap(true);
    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    for c in classes {
        l.add_css_class(c);
    }
    l
}

/// One line, cut with "…" when too long.
pub fn line(text: &str, classes: &[&str]) -> gtk::Label {
    let l = label(text, classes);
    l.set_wrap(false);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l
}

pub fn caption(text: &str) -> gtk::Label {
    label(text, &["caption", "dim-label"])
}

/// Section heading (a heading for screen readers too).
pub fn heading(text: &str) -> gtk::Label {
    let l = label(text, &["heading"]);
    l.set_margin_top(12);
    l.set_accessible_role(gtk::AccessibleRole::Heading);
    l
}

pub fn vbox(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, spacing)
}

pub fn hbox(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, spacing)
}

pub fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

pub fn icon_button(icon: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icon);
    b.set_tooltip_text(Some(tip));
    b.update_property(&[gtk::accessible::Property::Label(tip)]);
    b.add_css_class("flat");
    b.set_valign(gtk::Align::Center);
    b
}

/// Button with icon and text.
pub fn button(text: &str, icon: Option<&str>, suggested: bool) -> gtk::Button {
    let b = gtk::Button::new();
    match icon {
        Some(i) => b.set_child(Some(&adw::ButtonContent::builder().icon_name(i).label(text).build())),
        None => b.set_label(text),
    }
    if suggested {
        b.add_css_class("suggested-action");
    }
    b.set_halign(gtk::Align::Start);
    b
}

/// Flat button that looks like a link (with an icon).
pub fn link_button(text: &str, icon: &str, click: impl Fn() + 'static) -> gtk::Button {
    let b = button(text, Some(icon), false);
    b.add_css_class("flat");
    b.connect_clicked(move |_| click());
    b
}

/// A boxed list (card with rows).
pub fn boxed_list() -> gtk::ListBox {
    let l = gtk::ListBox::new();
    l.set_selection_mode(gtk::SelectionMode::None);
    l.add_css_class("boxed-list");
    l
}

/// Card around any content.
pub fn card(child: &impl IsA<gtk::Widget>) -> gtk::Box {
    let b = vbox(0);
    b.add_css_class("card");
    child.set_margin_top(12);
    child.set_margin_bottom(12);
    child.set_margin_start(12);
    child.set_margin_end(12);
    b.append(child);
    b
}

pub fn pill(text: &str, accent: bool) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class("pill");
    if accent {
        l.add_css_class("accent");
    }
    l
}

pub fn gender_class(g: &str) -> &'static str {
    match g {
        "M" => "gender-m",
        "F" => "gender-f",
        _ => "gender-u",
    }
}

pub fn avatar(name: &str, gender: &str, size: i32) -> gtk::Label {
    let words: Vec<&str> = name.split_whitespace().collect();
    let first = |w: &str| w.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    let initials = match words.as_slice() {
        [] => "?".to_string(),
        [one] => first(one),
        [a, .., b] => format!("{}{}", first(a), first(b)),
    };
    let l = gtk::Label::new(Some(&initials));
    l.add_css_class("initials");
    l.add_css_class(gender_class(gender));
    l.set_size_request(size, size);
    l.set_valign(gtk::Align::Center);
    l.set_halign(gtk::Align::Center);
    let attrs = gtk::pango::AttrList::new();
    attrs.insert(gtk::pango::AttrSize::new_size_absolute(size * gtk::pango::SCALE * 38 / 100));
    attrs.insert(gtk::pango::AttrInt::new_weight(gtk::pango::Weight::Bold));
    l.set_attributes(Some(&attrs));
    l.set_accessible_role(gtk::AccessibleRole::Presentation);
    l
}

/// A scrolling page column no wider than `width`.
pub fn scrolled_column(width: i32) -> (gtk::ScrolledWindow, gtk::Box) {
    let content = vbox(6);
    content.set_margin_top(12);
    content.set_margin_bottom(32);
    content.set_margin_start(18);
    content.set_margin_end(18);
    let clamp = adw::Clamp::builder().maximum_size(width).child(&content).build();
    let scroll = gtk::ScrolledWindow::builder().child(&clamp).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).hexpand(true).build();
    (scroll, content)
}

pub fn empty_state(icon: &str, title: &str, text: &str) -> adw::StatusPage {
    adw::StatusPage::builder().icon_name(icon).title(title).description(text).vexpand(true).hexpand(true).build()
}

/// Asks a yes/no question; `then` runs on yes.
pub fn ask(parent: &impl IsA<gtk::Widget>, heading: &str, body: &str, yes: &str, destructive: bool, then: impl Fn() + 'static) {
    let d = adw::AlertDialog::new(Some(heading), Some(body));
    d.add_responses(&[("cancel", &t("Abbrechen")), ("yes", yes)]);
    d.set_response_appearance("yes", if destructive { adw::ResponseAppearance::Destructive } else { adw::ResponseAppearance::Suggested });
    d.set_default_response(Some("yes"));
    d.set_close_response("cancel");
    d.connect_response(None, move |_, r| {
        if r == "yes" {
            then();
        }
    });
    d.present(Some(parent));
}

/// Asks for a text; `then` gets it when confirmed and not empty.
pub fn prompt(parent: &impl IsA<gtk::Widget>, heading: &str, placeholder: &str, confirm: &str, multiline: bool, then: impl Fn(String) + 'static) {
    let d = adw::AlertDialog::new(Some(heading), None);
    let read: Rc<dyn Fn() -> String> = if multiline {
        let view = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).top_margin(8).bottom_margin(8).left_margin(8).right_margin(8).build();
        view.update_property(&[gtk::accessible::Property::Label(placeholder)]);
        let frame = gtk::ScrolledWindow::builder().child(&view).min_content_height(160).min_content_width(360).build();
        frame.add_css_class("card");
        d.set_extra_child(Some(&frame));
        let buf = view.buffer();
        Rc::new(move || buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string())
    } else {
        let entry = gtk::Entry::builder().placeholder_text(placeholder).activates_default(true).build();
        d.set_extra_child(Some(&entry));
        Rc::new(move || entry.text().to_string())
    };
    d.add_responses(&[("cancel", &t("Abbrechen")), ("ok", confirm)]);
    d.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("ok"));
    d.set_close_response("cancel");
    d.connect_response(None, move |_, r| {
        let text = read();
        if r == "ok" && !text.trim().is_empty() {
            then(text.trim().to_string());
        }
    });
    d.present(Some(parent));
}

/// Suggestions under an entry while typing. `source` gives (value, label) pairs for the text;
/// `chosen` gets the pair the user picked (click or Enter = first hit).
pub fn suggest(entry: &impl IsA<gtk::Widget>, source: impl Fn(&str) -> Vec<(String, String)> + 'static, chosen: impl Fn(&str, &str) + 'static) {
    let editable = entry.clone().upcast::<gtk::Widget>().dynamic_cast::<gtk::Editable>().expect("an editable");
    let popover = gtk::Popover::builder().autohide(false).has_arrow(false).can_focus(false).halign(gtk::Align::Start).build();
    popover.set_parent(entry.as_ref());
    let list = gtk::ListBox::new();
    list.add_css_class("navigation-sidebar");
    list.set_can_focus(false);
    popover.set_child(Some(&gtk::ScrolledWindow::builder().child(&list).propagate_natural_height(true).max_content_height(320).min_content_width(280).build()));
    let hits: Rc<std::cell::RefCell<Vec<(String, String)>>> = Rc::default();
    let chosen = Rc::new(chosen);
    let silent = Rc::new(std::cell::Cell::new(false));
    let pick = {
        let (editable, popover, chosen, silent) = (editable.clone(), popover.clone(), chosen.clone(), silent.clone());
        Rc::new(move |value: String, text: String| {
            silent.set(true);
            editable.set_text(&text);
            editable.set_position(-1);
            silent.set(false);
            popover.popdown();
            chosen(&value, &text);
        })
    };
    {
        let (hits, pick) = (hits.clone(), pick.clone());
        list.connect_row_activated(move |_, row| {
            if let Some((v, l)) = hits.borrow().get(row.index() as usize).cloned() {
                pick(v, l);
            }
        });
    }
    {
        let (popover, list, hits, silent) = (popover.clone(), list.clone(), hits.clone(), silent.clone());
        editable.connect_changed(move |e| {
            if silent.get() {
                return;
            }
            let q = e.text().trim().to_string();
            let found = if q.is_empty() { Vec::new() } else { source(&q) };
            clear_list(&list);
            for (_, l) in &found {
                let row = gtk::ListBoxRow::new();
                row.set_child(Some(&line(l, &[])));
                list.append(&row);
            }
            let any = !found.is_empty();
            *hits.borrow_mut() = found;
            if any {
                popover.popup();
            } else {
                popover.popdown();
            }
        });
    }
    if let Some(entry) = entry.as_ref().downcast_ref::<gtk::Entry>() {
        let (hits, pick) = (hits.clone(), pick.clone());
        entry.connect_activate(move |_| {
            if let Some((v, l)) = hits.borrow().first().cloned() {
                pick(v, l);
            }
        });
    } else if let Some(entry) = entry.as_ref().downcast_ref::<adw::EntryRow>() {
        let (hits, pick) = (hits.clone(), pick.clone());
        entry.connect_entry_activated(move |_| {
            if let Some((v, l)) = hits.borrow().first().cloned() {
                pick(v, l);
            }
        });
    } else if let Some(entry) = entry.as_ref().downcast_ref::<gtk::SearchEntry>() {
        let (hits, pick) = (hits.clone(), pick.clone());
        entry.connect_activate(move |_| {
            if let Some((v, l)) = hits.borrow().first().cloned() {
                pick(v, l);
            }
        });
    }
    let focus = gtk::EventControllerFocus::new();
    {
        let popover = popover.clone();
        focus.connect_leave(move |_| {
            let p = popover.clone();
            // let a click on a suggestion land first
            gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(200), move || p.popdown());
        });
    }
    entry.add_controller(focus);
    let keys = gtk::EventControllerKey::new();
    {
        let popover = popover.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape && popover.is_visible() {
                popover.popdown();
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
    entry.add_controller(keys);
}

pub fn clear_list(l: &gtk::ListBox) {
    while let Some(c) = l.first_child() {
        l.remove(&c);
    }
}

/// Event symbol from the core → icon.
pub fn event_icon(symbol: &str) -> &'static str {
    match symbol {
        "star" => "starred-symbolic",
        "house" => "go-home-symbolic",
        "list" => "view-list-symbolic",
        _ => "x-office-calendar-symbolic",
    }
}

/// "Name (1850–1920)".
pub fn name_life(p: &Value) -> String {
    if p.s("lifespan").is_empty() {
        p.s("name")
    } else {
        format!("{} ({})", p.s("name"), p.s("lifespan"))
    }
}

/// Joins the non-empty parts with " · ".
pub fn dots(parts: &[String]) -> String {
    parts.iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(" · ")
}
