//! Interactive tree: ancestors above, descendants below, on pastel generation
//! "plates", in a flat 2D or an isometric 3D look. Pan, zoom, click, double-click.

use crate::app::KintreeApp;
use crate::model::{Database, Handle};
use crate::theme::{self, *};
use crate::ui::widgets;
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2,
};
use egui_phosphor::regular as ic;
use std::collections::{BTreeMap, HashSet};

pub const CW: f32 = 170.0;
pub const CH: f32 = 72.0;
pub const GAP: f32 = 26.0;
pub const ROW: f32 = 200.0;

pub struct TreeState {
    pub pan: Vec2,
    pub target_pan: Option<Vec2>,
    pub zoom: f32,
    pub iso: bool,
    pub gens_up: usize,
    pub gens_down: usize,
    pub siblings: bool,
    pub recenter: bool,
}

impl Default for TreeState {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            target_pan: None,
            zoom: 0.7,
            iso: true,
            gens_up: 3,
            gens_down: 3,
            siblings: true,
            recenter: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Node {
    pub h: Handle,
    pub gen: i32,
    pub x: f32,
}

#[derive(Clone, Debug)]
pub struct Link {
    pub gen: i32,
    pub parents: Vec<f32>,
    pub children: Vec<f32>,
}

pub struct Layout {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    pub couples: Vec<(i32, f32, f32)>,
}

struct Builder<'a> {
    db: &'a Database,
    nodes: Vec<Node>,
    links: Vec<Link>,
    couples: Vec<(i32, f32, f32)>,
    seen: HashSet<Handle>,
    max_gen: i32,
}

impl<'a> Builder<'a> {
    /// Width a descendant subtree needs.
    fn measure(&self, h: &Handle, gen: i32, seen: &mut HashSet<Handle>) -> f32 {
        if !seen.insert(h.clone()) {
            return CW;
        }
        let parts = self.db.partnerships(h);
        let unit_n = 1 + parts.iter().filter(|(_, p)| p.is_some()).count();
        let unit_w = unit_n as f32 * CW + (unit_n as f32 - 1.0) * GAP;
        if gen >= self.max_gen {
            return unit_w;
        }
        let mut cw = 0.0;
        let mut n = 0;
        for (f, _) in &parts {
            if let Some(fam) = self.db.families.get(f) {
                for c in &fam.children {
                    if self.db.people.contains_key(&c.hlink) {
                        cw += self.measure(&c.hlink, gen + 1, seen);
                        n += 1;
                    }
                }
            }
        }
        if n > 0 {
            cw += (n - 1) as f32 * GAP;
        }
        unit_w.max(cw)
    }

    /// Place a person with partners and descendants starting at x0; returns x of the person.
    fn place_desc(&mut self, h: &Handle, gen: i32, x0: f32) -> (f32, f32) {
        let mut tmp = self.seen.clone();
        let total = self.measure(h, gen, &mut tmp);
        if !self.seen.insert(h.clone()) {
            return (x0 + CW / 2.0, CW);
        }
        let parts = self.db.partnerships(h);
        let partners: Vec<(Handle, Option<Handle>)> = parts.clone();
        let unit_n = 1 + partners.iter().filter(|(_, p)| p.is_some()).count();
        let unit_w = unit_n as f32 * CW + (unit_n as f32 - 1.0) * GAP;
        // children widths
        let mut child_groups: Vec<(f32 /*couple mid*/, Vec<Handle>)> = vec![];
        let ux0 = x0 + (total - unit_w) / 2.0;
        let me_x = ux0 + CW / 2.0;
        self.nodes.push(Node {
            h: h.clone(),
            gen,
            x: me_x,
        });
        let mut k = 1;
        for (f, p) in &partners {
            let mid;
            if let Some(p) = p {
                let px = ux0 + k as f32 * (CW + GAP) + CW / 2.0;
                if self.seen.insert(p.clone()) {
                    self.nodes.push(Node {
                        h: p.clone(),
                        gen,
                        x: px,
                    });
                }
                self.couples.push((gen, me_x, px));
                mid = if k == 1 {
                    (me_x + px) / 2.0
                } else {
                    px - (CW + GAP) / 2.0
                };
                k += 1;
            } else {
                mid = me_x;
            }
            if let Some(fam) = self.db.families.get(f) {
                let kids: Vec<Handle> = fam
                    .children
                    .iter()
                    .map(|c| c.hlink.clone())
                    .filter(|c| self.db.people.contains_key(c))
                    .collect();
                if !kids.is_empty() {
                    child_groups.push((mid, kids));
                }
            }
        }
        if gen < self.max_gen {
            let mut seen2 = self.seen.clone();
            let mut widths = vec![];
            for (_, kids) in &child_groups {
                for c in kids {
                    widths.push(self.measure(c, gen + 1, &mut seen2));
                }
            }
            let n = widths.len();
            let cw: f32 = widths.iter().sum::<f32>() + n.saturating_sub(1) as f32 * GAP;
            let mut cx = x0 + (total - cw) / 2.0;
            for (mid, kids) in child_groups {
                let mut xs = vec![];
                for c in kids {
                    if self.seen.contains(&c) {
                        continue;
                    }
                    let (x, w) = self.place_desc(&c, gen + 1, cx);
                    xs.push(x);
                    cx += w + GAP;
                }
                if !xs.is_empty() {
                    self.links.push(Link {
                        gen,
                        parents: vec![mid],
                        children: xs,
                    });
                }
            }
        }
        (me_x, total)
    }

    fn place_ancestors(&mut self, h: &Handle, x: f32, gen: i32, up: i32) {
        if -gen >= up {
            return;
        }
        let (f, m) = self.db.parents(h);
        if f.is_none() && m.is_none() {
            return;
        }
        let k = -gen + 1; // generation of parents (positive count)
        let d = (CW + GAP) / 2.0 * 2f32.powi(up - k);
        let mut px = vec![];
        if let Some(f) = &f {
            if self.seen.insert(f.clone()) {
                self.nodes.push(Node {
                    h: f.clone(),
                    gen: gen - 1,
                    x: x - d,
                });
                px.push(x - d);
                self.place_ancestors(f, x - d, gen - 1, up);
            }
        }
        if let Some(m) = &m {
            if self.seen.insert(m.clone()) {
                self.nodes.push(Node {
                    h: m.clone(),
                    gen: gen - 1,
                    x: x + d,
                });
                px.push(x + d);
                self.place_ancestors(m, x + d, gen - 1, up);
            }
        }
        if px.len() == 2 {
            self.couples.push((gen - 1, px[0], px[1]));
        }
        if !px.is_empty() {
            let mid = px.iter().sum::<f32>() / px.len() as f32;
            self.links.push(Link {
                gen: gen - 1,
                parents: vec![mid],
                children: vec![x],
            });
        }
    }
}

pub fn layout(db: &Database, focus: &Handle, up: usize, down: usize, siblings: bool) -> Layout {
    let mut b = Builder {
        db,
        nodes: vec![],
        links: vec![],
        couples: vec![],
        seen: HashSet::new(),
        max_gen: down as i32,
    };
    // siblings to the left of the focus
    let sibs: Vec<Handle> = if siblings { db.siblings(focus) } else { vec![] };
    let mut x = 0.0;
    let mut child_xs = vec![];
    for s in &sibs {
        if b.seen.insert(s.clone()) {
            b.nodes.push(Node {
                h: s.clone(),
                gen: 0,
                x: x + CW / 2.0,
            });
            child_xs.push(x + CW / 2.0);
            x += CW + GAP;
        }
    }
    let (fx, _) = b.place_desc(focus, 0, x);
    child_xs.push(fx);
    // ancestors centred above the sibling group
    let (f, m) = db.parents(focus);
    if up > 0 && (f.is_some() || m.is_some()) {
        let group_mid = (child_xs.iter().cloned().fold(f32::MAX, f32::min)
            + child_xs.iter().cloned().fold(f32::MIN, f32::max))
            / 2.0;
        let up = up as i32;
        let d = (CW + GAP) / 2.0 * 2f32.powi(up - 1);
        let mut px = vec![];
        for (p, sx) in [(f, -1.0), (m, 1.0)] {
            if let Some(p) = p {
                if b.seen.insert(p.clone()) {
                    let x = group_mid + sx * d;
                    b.nodes.push(Node {
                        h: p.clone(),
                        gen: -1,
                        x,
                    });
                    px.push(x);
                    b.place_ancestors(&p, x, -1, up);
                }
            }
        }
        if px.len() == 2 {
            b.couples.push((-1, px[0], px[1]));
        }
        if !px.is_empty() {
            let mid = px.iter().sum::<f32>() / px.len() as f32;
            b.links.push(Link {
                gen: -1,
                parents: vec![mid],
                children: child_xs,
            });
        }
    }
    Layout {
        nodes: b.nodes,
        links: b.links,
        couples: b.couples,
    }
}

// ---------------------------------------------------------------- projection

const C30: f32 = 0.866_025_4;
const S30: f32 = 0.5;

pub struct Proj {
    pub origin: Pos2,
    pub zoom: f32,
    pub iso: bool,
}

impl Proj {
    pub fn world(&self, x: f32, y: f32) -> Vec2 {
        if self.iso {
            vec2(C30 * (x + y), S30 * (y - x))
        } else {
            vec2(x, y)
        }
    }
    pub fn to_screen(&self, x: f32, y: f32) -> Pos2 {
        self.origin + self.world(x, y) * self.zoom
    }
    pub fn to_world(&self, p: Pos2) -> (f32, f32) {
        let v = (p - self.origin) / self.zoom;
        if self.iso {
            let a = v.x / C30; // x + y
            let b = v.y / S30; // y - x
            ((a - b) / 2.0, (a + b) / 2.0)
        } else {
            (v.x, v.y)
        }
    }
}

fn rounded_rect_points(r: Rect, rad: f32) -> Vec<Pos2> {
    let mut pts = vec![];
    let rad = rad.min(r.width() / 2.0).min(r.height() / 2.0);
    let corners = [
        (pos2(r.max.x - rad, r.min.y + rad), -90.0f32),
        (pos2(r.max.x - rad, r.max.y - rad), 0.0),
        (pos2(r.min.x + rad, r.max.y - rad), 90.0),
        (pos2(r.min.x + rad, r.min.y + rad), 180.0),
    ];
    for (c, start) in corners {
        for i in 0..=4 {
            let a = (start + i as f32 * 22.5).to_radians();
            pts.push(pos2(c.x + rad * a.cos(), c.y + rad * a.sin()));
        }
    }
    pts
}

fn row_y(gen: i32) -> f32 {
    gen as f32 * ROW
}

// ---------------------------------------------------------------- view

impl KintreeApp {
    pub fn view_tree(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let bar_h = 40.0;
        let canvas = Rect::from_min_max(full.min, pos2(full.max.x, full.max.y - bar_h));
        let bar = Rect::from_min_max(pos2(full.min.x, full.max.y - bar_h), full.max);

        let Some(focus) = self
            .focus
            .clone()
            .filter(|f| self.db.people.contains_key(f))
        else {
            ui.scope_builder(egui::UiBuilder::new().max_rect(canvas), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(canvas.height() * 0.3);
                    ui.label(RichText::new(ic::TREE).size(48.0).color(GREEN));
                    ui.label(RichText::new(crate::i18n::tr("Dein Stammbaum ist noch leer")).font(semibold(17.0)));
                    ui.add_space(8.0);
                    if widgets::pill(ui, crate::i18n::tr("Erste Person anlegen"), true).clicked() {
                        self.add_unrelated_person();
                    }
                    ui.add_space(6.0);
                    if widgets::pill(ui, crate::i18n::tr("Stammbaum öffnen …"), false).clicked() {
                        let ctx = ui.ctx().clone();
                        self.open_dialog(&ctx);
                    }
                });
            });
            return;
        };

        let lay = layout(
            &self.db,
            &focus,
            self.tree.gens_up,
            self.tree.gens_down,
            self.tree.siblings,
        );
        let resp = ui.interact(
            canvas,
            ui.scope_id().with("tree_canvas"),
            Sense::click_and_drag(),
        );
        let painter = ui.painter_at(canvas);
        painter.rect_filled(canvas, 0.0, CANVAS_BG);

        // recenter on focus
        let focus_world = lay
            .nodes
            .iter()
            .find(|n| n.h == focus)
            .map(|n| (n.x, row_y(n.gen)))
            .unwrap_or((0.0, 0.0));
        let proj0 = Proj {
            origin: canvas.center(),
            zoom: self.tree.zoom,
            iso: self.tree.iso,
        };
        if self.tree.recenter {
            self.tree.recenter = false;
            let shift = if self.tree.iso {
                vec2(0.0, 0.0)
            } else {
                vec2(0.0, 40.0)
            };
            self.tree.target_pan =
                Some(-proj0.world(focus_world.0, focus_world.1) * self.tree.zoom + shift);
        }
        if let Some(t) = self.tree.target_pan {
            let d = t - self.tree.pan;
            if d.length() < 1.0 || self.tree.pan == Vec2::ZERO && self.history.len() <= 1 {
                self.tree.pan = t;
                self.tree.target_pan = None;
            } else {
                self.tree.pan += d * 0.25;
                ui.ctx().request_repaint();
            }
        }

        // pan & zoom
        if resp.dragged() {
            self.tree.pan += resp.drag_delta();
            self.tree.target_pan = None;
        }
        if resp.hovered() {
            let (scroll, zoom_delta, pointer) =
                ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
            let mut factor = zoom_delta;
            if scroll.y != 0.0 && zoom_delta == 1.0 {
                factor *= (scroll.y * 0.0018).exp();
            }
            if (factor - 1.0).abs() > 1e-4 {
                let old = self.tree.zoom;
                let new = (old * factor).clamp(0.15, 2.5);
                if let Some(p) = pointer {
                    let rel = p - canvas.center() - self.tree.pan;
                    self.tree.pan -= rel * (new / old - 1.0);
                }
                self.tree.zoom = new;
                self.tree.target_pan = None;
            }
        }
        let proj = Proj {
            origin: canvas.center() + self.tree.pan,
            zoom: self.tree.zoom,
            iso: self.tree.iso,
        };
        let z = self.tree.zoom;

        // grid
        self.draw_grid(&painter, &proj, canvas);

        // plates per generation cluster
        let mut rows: BTreeMap<i32, Vec<&Node>> = BTreeMap::new();
        for n in &lay.nodes {
            rows.entry(n.gen).or_default().push(n);
        }
        let min_gen = rows.keys().next().cloned().unwrap_or(0);
        let thick = 9.0 * z;
        for (gen, nodes) in rows.iter_mut() {
            nodes.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
            let mut clusters: Vec<Vec<&Node>> = vec![];
            for n in nodes.iter() {
                match clusters.last_mut() {
                    Some(c) if n.x - c.last().unwrap().x < CW * 2.6 => c.push(n),
                    _ => clusters.push(vec![n]),
                }
            }
            let gi = *gen - min_gen + (3 - (-min_gen).min(3));
            let col = theme::generation_color(gi);
            for c in clusters {
                let x0 = c.first().unwrap().x - CW / 2.0 - 28.0;
                let x1 = c.last().unwrap().x + CW / 2.0 + 28.0;
                let y = row_y(*gen);
                let r = Rect::from_min_max(
                    pos2(x0, y - CH / 2.0 - 30.0),
                    pos2(x1, y + CH / 2.0 + 34.0),
                );
                self.draw_slab(&painter, &proj, r, 22.0, col, thick);
                // year range label
                let years: Vec<i32> = c
                    .iter()
                    .filter_map(|n| self.db.people.get(&n.h).and_then(|p| self.db.birth_year(p)))
                    .collect();
                if !years.is_empty() && z > 0.3 {
                    let lo = years.iter().min().unwrap();
                    let hi = years.iter().max().unwrap();
                    let label = if lo == hi {
                        format!("{lo}")
                    } else {
                        format!("{lo} – {hi}")
                    };
                    let pos = proj.to_screen(x0 + 16.0, r.max.y - 14.0);
                    painter.text(
                        pos,
                        Align2::LEFT_CENTER,
                        label,
                        semibold(15.0 * z),
                        theme::darken(col, 0.72),
                    );
                }
            }
        }

        // links
        let line = Stroke::new((2.2 * z).clamp(1.0, 3.0), LINE_PURPLE);
        for l in &lay.links {
            let yp = row_y(l.gen) + CH / 2.0;
            let yc = row_y(l.gen + 1) - CH / 2.0;
            let ybar = yp + (yc - yp) * 0.5;
            for &px in &l.parents {
                painter.add(Shape::line(
                    vec![proj.to_screen(px, row_y(l.gen)), proj.to_screen(px, ybar)],
                    line,
                ));
                let lo = l.children.iter().cloned().fold(px, f32::min);
                let hi = l.children.iter().cloned().fold(px, f32::max);
                painter.add(Shape::line(
                    vec![proj.to_screen(lo, ybar), proj.to_screen(hi, ybar)],
                    line,
                ));
            }
            for &cx in &l.children {
                painter.add(Shape::line(
                    vec![proj.to_screen(cx, ybar), proj.to_screen(cx, yc)],
                    line,
                ));
            }
        }
        for &(gen, a, b) in &lay.couples {
            let y = row_y(gen);
            painter.add(Shape::line(
                vec![
                    proj.to_screen(a + CW / 2.0, y),
                    proj.to_screen(b - CW / 2.0, y),
                ],
                line,
            ));
            if z > 0.35 {
                let c = proj.to_screen((a + b) / 2.0, y);
                painter.circle_filled(c, 8.0 * z, Color32::WHITE);
                painter.circle_stroke(c, 8.0 * z, Stroke::new(1.2 * z, LINE_PURPLE));
                painter.text(
                    c,
                    Align2::CENTER_CENTER,
                    ic::INTERSECT,
                    regular(10.0 * z),
                    LINE_PURPLE,
                );
            }
        }

        // hit test
        let hover_world = resp.hover_pos().map(|p| proj.to_world(p));
        let mut hovered: Option<Handle> = None;
        if let Some((wx, wy)) = hover_world {
            for n in &lay.nodes {
                let y = row_y(n.gen);
                if (wx - n.x).abs() <= CW / 2.0 && (wy - y).abs() <= CH / 2.0 + 14.0 {
                    hovered = Some(n.h.clone());
                }
            }
        }

        // cards back-to-front
        let mut order: Vec<&Node> = lay.nodes.iter().collect();
        order.sort_by(|a, b| {
            let pa = proj.to_screen(a.x, row_y(a.gen)).y;
            let pb = proj.to_screen(b.x, row_y(b.gen)).y;
            pa.partial_cmp(&pb).unwrap()
        });
        let selected = self.selected_person();
        for n in order {
            let is_sel = selected.as_ref() == Some(&n.h);
            let is_focus = n.h == focus;
            let is_hover = hovered.as_ref() == Some(&n.h);
            self.draw_card(&painter, &proj, n, is_sel, is_focus, is_hover);
        }

        if let Some(h) = &hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if resp.double_clicked() {
                self.focus_person(h);
            } else if resp.clicked() {
                self.select_person(h);
            }
        }
        if let Some(h) = &hovered {
            if let Some(p) = self.db.people.get(h) {
                let tip = format!("{}\n{}", p.name.full(), self.db.lifespan(p));
                resp.clone().on_hover_text_at_pointer(tip);
            }
        }
        // context menu for adding relatives
        let ctx_target = hovered.clone().or(selected.clone());
        resp.context_menu(|ui| {
            if let Some(h) = ctx_target.clone() {
                ui.label(RichText::new(self.db.name_of(&h)).font(semibold(12.0)));
                ui.separator();
                for (k, label) in [
                    ("father", "Vater hinzufügen"),
                    ("mother", "Mutter hinzufügen"),
                    ("partner", "Partner hinzufügen"),
                    ("child", "Kind hinzufügen"),
                    ("sibling", "Geschwister hinzufügen"),
                ] {
                    if ui.button(label).clicked() {
                        self.add_relative(&h, k);
                        ui.close();
                    }
                }
                ui.separator();
                if ui.button(crate::i18n::tr("Im Mittelpunkt zeigen")).clicked() {
                    self.focus_person(&h);
                    ui.close();
                }
            }
        });

        // bottom bar
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            ui.painter().rect_filled(bar, 0.0, TOOLBAR_BG);
            ui.painter().line_segment(
                [bar.left_top(), bar.right_top()],
                Stroke::new(1.0, SEPARATOR),
            );
            ui.horizontal_centered(|ui| {
                ui.add_space(10.0);
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui
                    .add(egui::Button::new(RichText::new(ic::MINUS).size(13.0)).frame(false))
                    .clicked()
                {
                    self.tree.zoom = (self.tree.zoom / 1.2).max(0.15);
                }
                widgets::mac_slider(
                    ui,
                    &mut self.tree.zoom,
                    0.15..=2.5,
                    if self.compact { 64.0 } else { 100.0 },
                );
                if ui
                    .add(egui::Button::new(RichText::new(ic::PLUS).size(13.0)).frame(false))
                    .clicked()
                {
                    self.tree.zoom = (self.tree.zoom * 1.2).min(2.5);
                }
                if ui
                    .add(egui::Button::new(format!("{} {}", ic::CROSSHAIR, crate::i18n::tr("Zentrieren"))).frame(false))
                    .clicked()
                {
                    self.tree.recenter = true;
                }
                ui.separator();
                let mut mode = if self.tree.iso { 1 } else { 0 };
                if widgets::segmented(ui, &mut mode, &[crate::i18n::tr("2D"), crate::i18n::tr("3D")]) {
                    self.tree.iso = mode == 1;
                    self.tree.recenter = true;
                    self.tree.target_pan = None;
                    self.tree.pan = Vec2::ZERO;
                }
                if !self.compact {
                    ui.separator();
                    ui.label(RichText::new(crate::i18n::tr("Vorfahren")).size(11.5).color(TEXT_2));
                    ui.add(egui::DragValue::new(&mut self.tree.gens_up).range(0..=6));
                    ui.label(RichText::new(crate::i18n::tr("Nachfahren")).size(11.5).color(TEXT_2));
                    ui.add(egui::DragValue::new(&mut self.tree.gens_down).range(0..=6));
                    ui.checkbox(
                        &mut self.tree.siblings,
                        RichText::new(crate::i18n::tr("Geschwister")).size(11.5),
                    );
                }
            });
        });
    }

    fn draw_grid(&self, painter: &egui::Painter, proj: &Proj, canvas: Rect) {
        let step = 60.0;
        if step * proj.zoom < 14.0 {
            return;
        }
        let corners = [
            canvas.left_top(),
            canvas.right_top(),
            canvas.left_bottom(),
            canvas.right_bottom(),
        ]
        .map(|p| proj.to_world(p));
        let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for (x, y) in corners {
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        let stroke = Stroke::new(1.0, CANVAS_GRID);
        let mut x = (x0 / step).floor() * step;
        let mut n = 0;
        while x <= x1 && n < 400 {
            painter.line_segment([proj.to_screen(x, y0), proj.to_screen(x, y1)], stroke);
            x += step;
            n += 1;
        }
        let mut y = (y0 / step).floor() * step;
        while y <= y1 && n < 800 {
            painter.line_segment([proj.to_screen(x0, y), proj.to_screen(x1, y)], stroke);
            y += step;
            n += 1;
        }
    }

    /// Plate/slab with visible thickness in 3D.
    fn draw_slab(
        &self,
        painter: &egui::Painter,
        proj: &Proj,
        r: Rect,
        radius: f32,
        color: Color32,
        thick: f32,
    ) {
        let pts: Vec<Pos2> = rounded_rect_points(r, radius)
            .into_iter()
            .map(|p| proj.to_screen(p.x, p.y))
            .collect();
        if proj.iso {
            let side: Vec<Pos2> = pts.iter().map(|p| *p + vec2(0.0, thick)).collect();
            painter.add(Shape::convex_polygon(
                side.iter().map(|p| *p + vec2(0.0, 3.0)).collect(),
                Color32::from_black_alpha(18),
                Stroke::NONE,
            ));
            painter.add(Shape::convex_polygon(
                side,
                theme::darken(color, 0.86),
                Stroke::NONE,
            ));
            // connect edges so the slab looks solid
            for i in 0..pts.len() {
                let a = pts[i];
                let b = pts[(i + 1) % pts.len()];
                if b.y >= a.y - 0.01 || true {
                    painter.add(Shape::convex_polygon(
                        vec![a, b, b + vec2(0.0, thick), a + vec2(0.0, thick)],
                        theme::darken(color, 0.86),
                        Stroke::NONE,
                    ));
                }
            }
        } else {
            painter.add(Shape::convex_polygon(
                pts.iter().map(|p| *p + vec2(0.0, 2.0)).collect(),
                Color32::from_black_alpha(14),
                Stroke::NONE,
            ));
        }
        painter.add(Shape::convex_polygon(
            pts,
            color,
            Stroke::new(1.0, Color32::from_white_alpha(120)),
        ));
    }

    fn draw_card(
        &self,
        painter: &egui::Painter,
        proj: &Proj,
        n: &Node,
        sel: bool,
        focus: bool,
        hover: bool,
    ) {
        let Some(p) = self.db.people.get(&n.h) else {
            return;
        };
        let z = proj.zoom;
        let y = row_y(n.gen);
        let r = Rect::from_center_size(pos2(n.x, y), vec2(CW, CH));
        let gcol = theme::gender_color(p.gender);
        let name = p.name.full();
        let first = if p.name.first.is_empty() {
            "Unbenannt".to_string()
        } else {
            p.name.first.clone()
        };
        let sur = p.name.surname();
        let life = self.db.lifespan(p);
        if proj.iso {
            // base tile
            let base = widgets::lighten(gcol, if sel { 0.55 } else { 0.78 });
            self.draw_slab(
                painter,
                proj,
                r.shrink(14.0),
                10.0,
                if hover {
                    widgets::lighten(gcol, 0.6)
                } else {
                    base
                },
                5.0 * z,
            );
            if focus {
                // dashed ring around the focus person
                let c = r.center();
                let mut pts = vec![];
                for i in 0..48 {
                    let a = i as f32 / 48.0 * std::f32::consts::TAU;
                    pts.push(proj.to_screen(c.x + a.cos() * CW * 0.62, c.y + a.sin() * CW * 0.62));
                }
                for i in (0..48).step_by(2) {
                    painter.line_segment(
                        [pts[i], pts[(i + 1) % 48]],
                        Stroke::new(2.0 * z, LINE_PURPLE),
                    );
                }
            }
            // standing portrait
            let base_c = proj.to_screen(n.x, y);
            let size = 40.0 * z;
            let portrait =
                Rect::from_center_size(base_c - vec2(0.0, size * 0.55), vec2(size, size));
            painter.rect_filled(
                portrait.translate(vec2(0.0, 3.0 * z)),
                CornerRadius::same((6.0 * z) as u8),
                theme::darken(gcol, 0.7),
            );
            painter.rect_filled(
                portrait,
                CornerRadius::same((6.0 * z) as u8),
                Color32::WHITE,
            );
            let inner = portrait.shrink(3.0 * z);
            painter.rect_filled(
                inner,
                CornerRadius::same((4.0 * z) as u8),
                widgets::lighten(gcol, 0.5),
            );
            let initials: String = [p.name.first.chars().next(), sur.chars().next()]
                .iter()
                .flatten()
                .collect();
            painter.text(
                inner.center(),
                Align2::CENTER_CENTER,
                initials,
                semibold(15.0 * z),
                theme::darken(gcol, 0.65),
            );
            if sel {
                painter.rect_stroke(
                    portrait.expand(2.0 * z),
                    CornerRadius::same((8.0 * z) as u8),
                    Stroke::new(2.5 * z, ACCENT),
                    egui::StrokeKind::Outside,
                );
            }
            if z > 0.3 {
                let ty = portrait.max.y + 4.0 * z;
                painter.text(
                    pos2(base_c.x, ty),
                    Align2::CENTER_TOP,
                    widgets::ellipsize(&first, 150.0, 7.0),
                    semibold(11.5 * z),
                    TEXT,
                );
                painter.text(
                    pos2(base_c.x, ty + 13.0 * z),
                    Align2::CENTER_TOP,
                    widgets::ellipsize(&sur, 150.0, 7.0),
                    regular(10.5 * z),
                    TEXT_2,
                );
                if !life.is_empty() && z > 0.45 {
                    painter.text(
                        pos2(base_c.x, ty + 25.0 * z),
                        Align2::CENTER_TOP,
                        &life,
                        regular(9.5 * z),
                        TEXT_3,
                    );
                }
            }
        } else {
            let sr = Rect::from_min_max(
                proj.to_screen(r.min.x, r.min.y),
                proj.to_screen(r.max.x, r.max.y),
            );
            painter.rect_filled(
                sr.translate(vec2(0.0, 2.0 * z)),
                CornerRadius::same((12.0 * z) as u8),
                Color32::from_black_alpha(18),
            );
            let fill = if sel {
                Color32::from_rgb(0xe8, 0xf1, 0xff)
            } else if hover {
                Color32::from_rgb(0xfa, 0xfa, 0xfc)
            } else {
                Color32::WHITE
            };
            let stroke = if sel {
                Stroke::new(2.0 * z, ACCENT)
            } else if focus {
                Stroke::new(2.0 * z, LINE_PURPLE)
            } else {
                Stroke::new(1.0, Color32::from_black_alpha(20))
            };
            painter.rect(
                sr,
                CornerRadius::same((12.0 * z) as u8),
                fill,
                stroke,
                egui::StrokeKind::Inside,
            );
            // gender stripe
            let stripe = Rect::from_min_size(sr.min, vec2(5.0 * z, sr.height()));
            painter.rect_filled(
                stripe,
                CornerRadius {
                    nw: (12.0 * z) as u8,
                    sw: (12.0 * z) as u8,
                    ne: 0,
                    se: 0,
                },
                gcol,
            );
            let ac = pos2(sr.min.x + 32.0 * z, sr.center().y);
            widgets::avatar(painter, ac, 19.0 * z, p);
            if z > 0.3 {
                let tx = sr.min.x + 58.0 * z;
                let maxw = (sr.max.x - tx) / z;
                painter.text(
                    pos2(tx, sr.min.y + 14.0 * z),
                    Align2::LEFT_TOP,
                    widgets::ellipsize(&first, maxw, 7.0),
                    semibold(12.0 * z),
                    TEXT,
                );
                painter.text(
                    pos2(tx, sr.min.y + 29.0 * z),
                    Align2::LEFT_TOP,
                    widgets::ellipsize(&sur, maxw, 7.0),
                    regular(11.5 * z),
                    TEXT,
                );
                painter.text(
                    pos2(tx, sr.min.y + 46.0 * z),
                    Align2::LEFT_TOP,
                    &life,
                    regular(10.5 * z),
                    TEXT_2,
                );
            }
            let _ = name;
        }
    }
}
