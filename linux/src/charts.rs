//! Pedigree chart (boxes are real buttons in a GtkFixed, lines drawn below them) and descendants.

use adw::prelude::*;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

use crate::core::{call, doc, t, tf, J};
use crate::util::*;
use crate::{Page, Win};

/// Line segments of the chart (four points each).
type Segments = Rc<RefCell<Vec<[(f64, f64); 4]>>>;

const BOX_W: f64 = 220.0;
const BOX_H: f64 = 58.0;
const GAP_X: f64 = 56.0;
const GAP_Y: f64 = 12.0;

pub struct PedigreePage {
    w: Rc<Win>,
    root: adw::ToolbarView,
    title: adw::WindowTitle,
    gens: gtk::DropDown,
    scroll: gtk::ScrolledWindow,
    fixed: gtk::Fixed,
    lines: gtk::DrawingArea,
    centre: RefCell<Option<String>>,
    zoom: Cell<f64>,
    drawn_gens: Cell<i64>,
    segments: Segments,
    me: RefCell<Weak<PedigreePage>>,
}

impl PedigreePage {
    pub fn new(w: Rc<Win>) -> Rc<Self> {
        let root = adw::ToolbarView::new();
        let header = adw::HeaderBar::new();
        let title = adw::WindowTitle::new(&t("Ahnentafel"), "");
        header.set_title_widget(Some(&title));
        let labels: Vec<String> = (3..=6).map(|g| tf("{} Generationen", &[&g])).collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let gens = gtk::DropDown::from_strings(&refs);
        gens.set_selected((w.prefs.borrow().generations - 3).clamp(0, 3) as u32);
        gens.update_property(&[gtk::accessible::Property::Label(&t("Generationen"))]);
        header.pack_start(&gens);
        let home = icon_button("go-home-symbolic", &t("Hauptperson"));
        let open = icon_button("avatar-default-symbolic", &t("Personenseite öffnen"));
        let zin = icon_button("zoom-in-symbolic", &format!("{} (Ctrl++)", t("Vergrößern")));
        let zout = icon_button("zoom-out-symbolic", &format!("{} (Ctrl+-)", t("Verkleinern")));
        let fit = icon_button("zoom-fit-best-symbolic", &t("Einpassen"));
        for b in [&fit, &zin, &zout, &open, &home] {
            header.pack_end(b);
        }
        root.add_top_bar(&header);
        let fixed = gtk::Fixed::new();
        let lines = gtk::DrawingArea::new();
        fixed.put(&lines, 0.0, 0.0);
        fixed.set_margin_top(24);
        fixed.set_margin_bottom(24);
        fixed.set_margin_start(24);
        fixed.set_margin_end(24);
        let scroll = gtk::ScrolledWindow::builder().child(&fixed).hexpand(true).vexpand(true).build();
        root.set_content(Some(&scroll));

        let page = Rc::new(PedigreePage {
            w,
            root,
            title,
            gens,
            scroll,
            fixed,
            lines,
            centre: RefCell::default(),
            zoom: Cell::new(1.0),
            drawn_gens: Cell::new(4),
            segments: Rc::default(),
            me: RefCell::default(),
        });
        *page.me.borrow_mut() = Rc::downgrade(&page);
        {
            let segs = page.segments.clone();
            page.lines.set_draw_func(move |area, cr, _, _| {
                let c = area.color();
                cr.set_source_rgba(c.red() as f64, c.green() as f64, c.blue() as f64, 0.45);
                cr.set_line_width(1.5);
                for s in segs.borrow().iter() {
                    cr.move_to(s[0].0, s[0].1);
                    for p in &s[1..] {
                        cr.line_to(p.0, p.1);
                    }
                    let _ = cr.stroke();
                }
            });
        }
        let weak = Rc::downgrade(&page);
        let with = move |f: fn(&PedigreePage)| {
            let weak = weak.clone();
            move |_: &gtk::Button| {
                if let Some(p) = weak.upgrade() {
                    f(&p);
                }
            }
        };
        home.connect_clicked(with(|p| {
            *p.centre.borrow_mut() = doc().home();
            p.draw();
        }));
        open.connect_clicked(with(|p| {
            if let Some(h) = p.centre.borrow().clone() {
                p.w.open_person(&h);
            }
        }));
        zin.connect_clicked(with(|p| p.zoom_by(1.25)));
        zout.connect_clicked(with(|p| p.zoom_by(0.8)));
        fit.connect_clicked(with(|p| p.fit()));
        {
            let weak = Rc::downgrade(&page);
            page.gens.connect_selected_notify(move |d| {
                let Some(p) = weak.upgrade() else { return };
                p.w.prefs.borrow_mut().generations = d.selected() as i64 + 3;
                p.w.prefs.borrow().save();
                p.draw();
                p.fit_soon();
            });
        }
        // pinch to zoom
        let pinch = gtk::GestureZoom::new();
        {
            let weak = Rc::downgrade(&page);
            let start = Rc::new(Cell::new(1.0));
            let s2 = start.clone();
            let w2 = weak.clone();
            pinch.connect_begin(move |_, _| {
                if let Some(p) = w2.upgrade() {
                    s2.set(p.zoom.get());
                }
            });
            pinch.connect_scale_changed(move |_, scale| {
                if let Some(p) = weak.upgrade() {
                    p.set_zoom(start.get() * scale);
                }
            });
        }
        page.scroll.add_controller(pinch);
        {
            let weak = Rc::downgrade(&page);
            page.scroll.connect_map(move |_| {
                if let Some(p) = weak.upgrade() {
                    p.fit_soon();
                }
            });
        }
        page.refresh();
        page.fit_soon();
        page
    }

    fn me(&self) -> Rc<PedigreePage> {
        self.me.borrow().upgrade().expect("page alive")
    }

    fn set_zoom(&self, z: f64) {
        let z = z.clamp(0.6, 1.8);
        if (z - self.zoom.get()).abs() > 0.001 {
            self.zoom.set(z);
            self.draw();
        }
    }

    fn zoom_by(&self, f: f64) {
        self.set_zoom(self.zoom.get() * f);
    }

    /// Size of the whole chart at zoom 1.
    fn extent(&self) -> (f64, f64) {
        let g = self.drawn_gens.get().max(1) as f64;
        (g * (BOX_W + GAP_X), 2f64.powf(g - 1.0) * (BOX_H + GAP_Y))
    }

    fn fit(&self) {
        let (vw, vh) = (self.scroll.width() as f64 - 56.0, self.scroll.height() as f64 - 56.0);
        if vw <= 0.0 || vh <= 0.0 {
            return;
        }
        let (cw, ch) = self.extent();
        // boxes keep their height (text must fit), so only the width decides
        let _ = (vh, ch);
        self.set_zoom((vw / cw).clamp(0.8, 1.0));
    }

    /// Fit once the page has its size.
    fn fit_soon(&self) {
        let weak = Rc::downgrade(&self.me());
        let tries = Cell::new(0);
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
            let Some(p) = weak.upgrade() else { return gtk::glib::ControlFlow::Break };
            tries.set(tries.get() + 1);
            if p.scroll.width() > 100 || tries.get() > 20 {
                p.fit();
                return gtk::glib::ControlFlow::Break;
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    fn draw(&self) {
        // remove the boxes, keep the line layer
        let mut child = self.fixed.first_child();
        while let Some(c) = child {
            child = c.next_sibling();
            if c != self.lines.clone().upcast::<gtk::Widget>() {
                self.fixed.remove(&c);
            }
        }
        self.segments.borrow_mut().clear();
        let Some(centre) = self.centre.borrow().clone() else {
            self.title.set_title(&t("Ahnentafel"));
            self.lines.queue_draw();
            return;
        };
        let gens = self.gens.selected() as i64 + 3;
        let Ok(data) = call("pedigree", json!({ "handle": centre, "generations": gens })) else { return };
        let nodes: BTreeMap<i64, Value> = data.a("nodes").into_iter().map(|n| (n.n("n"), n)).collect();
        let root_name = nodes.get(&1).map(|n| n.s("name")).unwrap_or_default();
        self.title.set_title(&tf("Vorfahren von {}", &[&root_name]));
        self.title.set_subtitle(&tf("{} Generationen", &[&gens]));

        let z = self.zoom.get();
        let (bw, bh, gx, gy) = (BOX_W * z, BOX_H, GAP_X * z, GAP_Y * z);
        let max_gen = nodes.values().map(|n| n.n("generation")).max().unwrap_or(0);
        self.drawn_gens.set(max_gen + 1);
        let height = (1i64 << max_gen) as f64 * (bh + gy);
        let width = (max_gen + 1) as f64 * (bw + gx);
        self.lines.set_content_width(width as i32);
        self.lines.set_content_height(height as i32);
        let pos = |n: i64, gen: i64| {
            let index = n - (1 << gen);
            let band = height / (1i64 << gen) as f64;
            (gen as f64 * (bw + gx), index as f64 * band + band / 2.0 - bh / 2.0)
        };
        let mut segs = Vec::new();
        for (&n, node) in &nodes {
            let gen = node.n("generation");
            let (x, y) = pos(n, gen);
            for parent in [n * 2, n * 2 + 1] {
                if !nodes.contains_key(&parent) {
                    continue;
                }
                let (px, py) = pos(parent, gen + 1);
                let mid = x + bw + gx / 2.0;
                segs.push([(x + bw, y + bh / 2.0), (mid, y + bh / 2.0), (mid, py + bh / 2.0), (px, py + bh / 2.0)]);
            }
        }
        *self.segments.borrow_mut() = segs;
        self.lines.queue_draw();
        for (&n, node) in &nodes {
            let (x, y) = pos(n, node.n("generation"));
            let b = self.person_box(node, n == 1, &role(n), bw, bh);
            self.fixed.put(&b, x, y);
        }
    }

    fn person_box(&self, p: &Value, root: bool, role: &str, w: f64, h: f64) -> gtk::Button {
        let content = hbox(10);
        let stripe = gtk::Box::new(gtk::Orientation::Vertical, 0);
        stripe.add_css_class("stripe");
        stripe.add_css_class(gender_class(&p.s("gender")));
        content.append(&stripe);
        let texts = vbox(1);
        texts.set_valign(gtk::Align::Center);
        texts.append(&line(&p.s("name"), &["heading"]));
        if !p.s("lifespan").is_empty() {
            texts.append(&line(&p.s("lifespan"), &["caption"]));
        }
        content.append(&texts);
        let b = gtk::Button::builder().child(&content).width_request(w as i32).height_request(h as i32).build();
        b.add_css_class("person-box");
        if root {
            b.add_css_class("suggested-action");
        } else {
            b.add_css_class("card");
        }
        b.set_tooltip_text(Some(&if root { t("Doppelklick: Personenseite öffnen") } else { t("Klick: in die Mitte holen · Doppelklick: Personenseite") }));
        b.update_property(&[gtk::accessible::Property::Label(&[role.to_string(), p.s("name"), p.s("lifespan")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "))]);
        let h = p.s("handle");
        {
            let (me, h) = (self.me(), h.clone());
            b.connect_clicked(move |_| {
                if me.centre.borrow().as_deref() != Some(&h) {
                    *me.centre.borrow_mut() = Some(h.clone());
                    doc().select(Some(h.clone()));
                    let me = me.clone();
                    // rebuild after the click has finished
                    gtk::glib::idle_add_local_once(move || me.draw());
                }
            });
        }
        let double = gtk::GestureClick::new();
        double.set_propagation_phase(gtk::PropagationPhase::Capture);
        {
            let (w, h) = (self.w.clone(), h.clone());
            double.connect_pressed(move |_, n, _, _| {
                if n == 2 {
                    w.open_person(&h);
                }
            });
        }
        b.add_controller(double);
        // context menu
        let right = gtk::GestureClick::builder().button(3).build();
        {
            let (me, h, b2) = (self.me(), h, b.clone());
            right.connect_pressed(move |_, _, _, _| {
                let pop = gtk::Popover::new();
                let col = vbox(0);
                let centre = gtk::Button::with_label(&t("In die Mitte holen"));
                let open = gtk::Button::with_label(&t("Personenseite öffnen"));
                for x in [&centre, &open] {
                    x.add_css_class("flat");
                    col.append(x);
                }
                {
                    let (me, h, pop) = (me.clone(), h.clone(), pop.clone());
                    centre.connect_clicked(move |_| {
                        pop.popdown();
                        *me.centre.borrow_mut() = Some(h.clone());
                        doc().select(Some(h.clone()));
                        let me = me.clone();
                        gtk::glib::idle_add_local_once(move || me.draw());
                    });
                }
                {
                    let (w, h, pop) = (me.w.clone(), h.clone(), pop.clone());
                    open.connect_clicked(move |_| {
                        pop.popdown();
                        w.open_person(&h);
                    });
                }
                pop.set_child(Some(&col));
                pop.set_parent(&b2);
                pop.connect_closed(|p| {
                    let p = p.clone();
                    gtk::glib::idle_add_local_once(move || p.unparent());
                });
                pop.popup();
            });
        }
        b.add_controller(right);
        b
    }
}

/// Relation to the person in the centre, for screen readers.
fn role(n: i64) -> String {
    if n == 1 {
        return String::new();
    }
    let gen = 63 - n.leading_zeros() as i64;
    let female = n % 2 == 1;
    match gen {
        1 => t(if female { "Mutter" } else { "Vater" }),
        2 => t(if female { "Großmutter" } else { "Großvater" }),
        3 => t(if female { "Urgroßmutter" } else { "Urgroßvater" }),
        _ => tf("Vorfahr in Generation {}", &[&gen]),
    }
}

impl Page for PedigreePage {
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn refresh(&self) {
        *self.centre.borrow_mut() = doc().selected().or_else(|| doc().home());
        self.draw();
    }
    fn zoom(&self, factor: f64) -> bool {
        self.zoom_by(factor);
        true
    }
}

// ---------------------------------------------------------------- descendants

pub struct DescendantsPage {
    w: Rc<Win>,
    root: adw::ToolbarView,
    title: adw::WindowTitle,
    body: gtk::Box,
}

impl DescendantsPage {
    pub fn new(w: Rc<Win>) -> Rc<Self> {
        let root = adw::ToolbarView::new();
        let header = adw::HeaderBar::new();
        let title = adw::WindowTitle::new(&t("Nachkommen"), "");
        header.set_title_widget(Some(&title));
        root.add_top_bar(&header);
        let (scroll, col) = scrolled_column(900);
        col.append(&caption(&t("Eintrag wählen, um die Personenseite zu öffnen.")));
        let body = vbox(2);
        col.append(&body);
        root.set_content(Some(&scroll));
        let page = Rc::new(DescendantsPage { w, root, title, body });
        page.refresh();
        page
    }

    fn node(&self, p: &Value, depth: usize) -> gtk::Box {
        let b = vbox(2);
        let person = gtk::Button::builder().child(&line(&name_life(p), &["heading"])).halign(gtk::Align::Start).tooltip_text(t("Personenseite öffnen")).build();
        person.add_css_class("flat");
        let (w, h) = (self.w.clone(), p.s("handle"));
        person.connect_clicked(move |_| w.open_person(&h));
        b.append(&person);
        for fam in p.a("families") {
            let kids = fam.a("children");
            let spouse = fam["spouse"].is_object().then(|| fam["spouse"].clone());
            if kids.is_empty() && spouse.is_none() {
                continue;
            }
            let label = match &spouse {
                Some(s) => tf("mit {}", &[&name_life(s)]),
                None => t("Partner unbekannt"),
            };
            let exp = gtk::Expander::builder().label(&label).expanded(depth < 2).build();
            exp.set_margin_start(18);
            let inner = vbox(2);
            inner.set_margin_start(18);
            for k in &kids {
                inner.append(&self.node(k, depth + 1));
            }
            if kids.is_empty() {
                inner.append(&caption(&t("Keine Kinder eingetragen.")));
            }
            exp.set_child(Some(&inner));
            b.append(&exp);
        }
        b
    }
}

impl Page for DescendantsPage {
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn refresh(&self) {
        clear(&self.body);
        let Some(h) = doc().selected().or_else(|| doc().home()) else { return };
        let Ok(data) = call("descendants", json!({ "handle": h, "generations": 8 })) else { return };
        self.title.set_title(&tf("Nachkommen von {}", &[&data.s("name")]));
        self.body.append(&self.node(&data, 0));
    }
}
