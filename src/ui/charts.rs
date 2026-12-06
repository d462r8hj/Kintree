//! Charts: ancestor fan, pedigree chart and timeline.

use crate::app::KintreeApp;
use crate::model::Handle;
use crate::theme::{self, *};
use crate::ui::widgets;
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2,
};
use egui_phosphor::regular as ic;

/// Ahnentafel: index 1 = focus, 2n = father, 2n+1 = mother.
pub fn ahnentafel(db: &crate::model::Database, root: &Handle, gens: u32) -> Vec<Option<Handle>> {
    let n = 1usize << gens;
    let mut v = vec![None; n];
    if n > 1 {
        v[1] = Some(root.clone());
    }
    for i in 1..n / 2 {
        if let Some(h) = v[i].clone() {
            let (f, m) = db.parents(&h);
            v[2 * i] = f;
            if 2 * i + 1 < n {
                v[2 * i + 1] = m;
            }
        }
    }
    v
}

impl KintreeApp {
    fn chart_header(&mut self, ui: &mut Ui, rect: Rect, text: &str) {
        ui.painter().text(
            rect.min + vec2(20.0, 18.0),
            Align2::LEFT_TOP,
            text,
            semibold(20.0),
            TEXT,
        );
    }

    pub fn view_fan(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, CANVAS_BG);
        let Some(root) = self.focus.clone() else {
            return;
        };
        self.chart_header(
            ui,
            rect,
            &crate::tf!("Fächerdiagramm · {}", self.db.name_of(&root)),
        );
        let gens = 6u32;
        let tafel = ahnentafel(&self.db, &root, gens);
        let resp = ui.interact(rect, ui.scope_id().with("fan"), Sense::click());
        let r_inner = 46.0;
        // outer radius limited by width (full circle width) and height (fan reaches 30° below centre)
        let outer = ((rect.width() - 40.0) / 2.0).min((rect.height() - 110.0) / 1.5).max(120.0);
        let ring = ((outer - r_inner) / (gens as f32 - 1.0)).max(18.0);
        let center = pos2(rect.center().x, rect.max.y - 24.0 - outer * 0.5);
        let painter = ui.painter_at(rect);
        // total fan angle: 240° opening upwards
        let a0 = (-210.0f32).to_radians();
        let span = 240.0f32.to_radians();
        let hover = resp.hover_pos();
        let mut hovered: Option<Handle> = None;
        for g in 1..gens {
            let count = 1usize << g;
            let r0 = r_inner + (g - 1) as f32 * ring;
            let r1 = r0 + ring - 2.0;
            for k in 0..count {
                let idx = count + k;
                let Some(h) = tafel.get(idx).cloned().flatten() else {
                    continue;
                };
                let Some(p) = self.db.people.get(&h) else {
                    continue;
                };
                let t0 = a0 + span * k as f32 / count as f32 + 0.004;
                let t1 = a0 + span * (k + 1) as f32 / count as f32 - 0.004;
                let steps = (12.0 * (t1 - t0) / 0.3).ceil().max(3.0) as usize;
                let mut pts = vec![];
                for s in 0..=steps {
                    let t = t0 + (t1 - t0) * s as f32 / steps as f32;
                    pts.push(center + Vec2::angled(t) * r1);
                }
                for s in (0..=steps).rev() {
                    let t = t0 + (t1 - t0) * s as f32 / steps as f32;
                    pts.push(center + Vec2::angled(t) * r0);
                }
                let mid_t = (t0 + t1) / 2.0;
                let is_hover = hover.map(|hp| {
                    let d = hp - center;
                    let r = d.length();
                    let mut a = d.angle();
                    while a < a0 {
                        a += std::f32::consts::TAU;
                    }
                    r >= r0 && r <= r1 && a >= t0 && a <= t1
                }) == Some(true);
                if is_hover {
                    hovered = Some(h.clone());
                }
                let base = theme::generation_color(g as i32 + 1);
                let tint = theme::gender_color(p.gender);
                let col = if self.selected_person().as_ref() == Some(&h) {
                    widgets::lighten(ACCENT, 0.55)
                } else if is_hover {
                    widgets::lighten(tint, 0.6)
                } else {
                    base
                };
                // non-convex ring segment: draw as triangle strip via mesh
                let mut mesh = egui::Mesh::default();
                for p in &pts {
                    mesh.colored_vertex(*p, col);
                }
                let n = steps + 1;
                for s in 0..steps {
                    let a = s as u32;
                    let b = (s + 1) as u32;
                    let c = (2 * n - 1 - s) as u32;
                    let d = (2 * n - 2 - s) as u32;
                    mesh.add_triangle(a, b, c);
                    mesh.add_triangle(b, d, c);
                }
                painter.add(Shape::mesh(mesh));
                let mut outline = pts.clone();
                outline.push(pts[0]);
                painter.add(Shape::line(outline, Stroke::new(1.0, Color32::WHITE)));
                // label
                let mid_r = (r0 + r1) / 2.0;
                let pos = center + Vec2::angled(mid_t) * mid_r;
                let arc_len = (t1 - t0) * mid_r;
                if g <= 3 || arc_len > 60.0 {
                    let first = p
                        .name
                        .first
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .to_string();
                    painter.text(
                        pos - vec2(0.0, 7.0),
                        Align2::CENTER_CENTER,
                        widgets::ellipsize(&first, arc_len.min(ring * 1.6), 6.5),
                        semibold(11.0),
                        TEXT,
                    );
                    painter.text(
                        pos + vec2(0.0, 6.0),
                        Align2::CENTER_CENTER,
                        widgets::ellipsize(&p.name.surname(), arc_len.min(ring * 1.6), 6.0),
                        regular(10.0),
                        TEXT_2,
                    );
                } else if g <= 5 {
                    let init: String =
                        [p.name.first.chars().next(), p.name.surname().chars().next()]
                            .iter()
                            .flatten()
                            .collect();
                    painter.text(pos, Align2::CENTER_CENTER, init, regular(9.5), TEXT_2);
                }
            }
        }
        // centre
        if let Some(p) = self.db.people.get(&root) {
            painter.circle_filled(center, r_inner - 2.0, Color32::WHITE);
            painter.circle_stroke(center, r_inner - 2.0, Stroke::new(2.0, LINE_PURPLE));
            widgets::avatar(&painter, center - vec2(0.0, 10.0), 18.0, p);
            painter.text(
                center + vec2(0.0, 18.0),
                Align2::CENTER_CENTER,
                widgets::ellipsize(&p.name.first, 80.0, 6.0),
                semibold(10.5),
                TEXT,
            );
            if let Some(hp) = hover {
                if (hp - center).length() < r_inner {
                    hovered = Some(root.clone());
                }
            }
        }
        if let Some(h) = hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if let Some(p) = self.db.people.get(&h) {
                resp.clone().on_hover_text_at_pointer(format!(
                    "{}\n{}",
                    p.name.full(),
                    self.db.lifespan(p)
                ));
            }
            if resp.double_clicked() {
                self.focus_person(&h);
            } else if resp.clicked() {
                self.select_person(&h);
            }
        }
        painter.text(
            rect.min + vec2(20.0, 46.0),
            Align2::LEFT_TOP,
            "Klick wählt aus, Doppelklick stellt in die Mitte",
            regular(11.5),
            TEXT_2,
        );
    }

    pub fn view_pedigree(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, CANVAS_BG);
        let Some(root) = self.focus.clone() else {
            return;
        };
        self.chart_header(
            ui,
            rect,
            &format!("Vorfahrendiagramm · {}", self.db.name_of(&root)),
        );
        let gens = if self.compact { 3u32 } else { 5u32 };
        let tafel = ahnentafel(&self.db, &root, gens);
        let area = Rect::from_min_max(rect.min + vec2(20.0, 64.0), rect.max - vec2(20.0, 16.0));
        let col_w = area.width() / gens as f32;
        let box_w = (col_w - 26.0).min(220.0);
        let resp = ui.interact(area, ui.scope_id().with("ped"), Sense::click());
        let painter = ui.painter_at(rect);
        let mut centers: Vec<Option<Pos2>> = vec![None; tafel.len()];
        let mut hovered = None;
        for g in 0..gens {
            let count = 1usize << g;
            let slot_h = area.height() / count as f32;
            let box_h = (slot_h - 6.0).clamp(14.0, 50.0);
            for k in 0..count {
                let idx = count + k;
                let Some(h) = tafel.get(idx).cloned().flatten() else {
                    continue;
                };
                let Some(p) = self.db.people.get(&h) else {
                    continue;
                };
                let c = pos2(
                    area.min.x + g as f32 * col_w + box_w / 2.0,
                    area.min.y + slot_h * (k as f32 + 0.5),
                );
                centers[idx] = Some(c);
                let r = Rect::from_center_size(c, vec2(box_w, box_h));
                let hov = resp.hover_pos().map(|hp| r.contains(hp)).unwrap_or(false);
                if hov {
                    hovered = Some(h.clone());
                }
                let sel = self.selected_person().as_ref() == Some(&h);
                painter.rect(
                    r,
                    CornerRadius::same(8),
                    if sel {
                        Color32::from_rgb(0xe8, 0xf1, 0xff)
                    } else if hov {
                        Color32::from_rgb(0xfa, 0xfa, 0xfc)
                    } else {
                        Color32::WHITE
                    },
                    if sel {
                        Stroke::new(2.0, ACCENT)
                    } else {
                        Stroke::new(1.0, Color32::from_black_alpha(22))
                    },
                    egui::StrokeKind::Inside,
                );
                painter.rect_filled(
                    Rect::from_min_size(r.min, vec2(4.0, r.height())),
                    CornerRadius {
                        nw: 8,
                        sw: 8,
                        ne: 0,
                        se: 0,
                    },
                    theme::gender_color(p.gender),
                );
                if box_h >= 34.0 {
                    painter.text(
                        r.min + vec2(12.0, 8.0),
                        Align2::LEFT_TOP,
                        widgets::ellipsize(&p.name.full(), box_w - 20.0, 6.6),
                        semibold(12.0),
                        TEXT,
                    );
                    painter.text(
                        r.min + vec2(12.0, 24.0),
                        Align2::LEFT_TOP,
                        self.db.lifespan(p),
                        regular(11.0),
                        TEXT_2,
                    );
                } else {
                    painter.text(
                        pos2(r.min.x + 10.0, r.center().y),
                        Align2::LEFT_CENTER,
                        widgets::ellipsize(&p.name.full(), box_w - 20.0, 6.0),
                        regular(10.5),
                        TEXT,
                    );
                }
            }
        }
        // connectors
        let stroke = Stroke::new(1.6, LINE_PURPLE);
        for i in 1..tafel.len() / 2 {
            let Some(c) = centers[i] else { continue };
            for j in [2 * i, 2 * i + 1] {
                if let Some(pc) = centers.get(j).cloned().flatten() {
                    let x0 = c.x + box_w / 2.0;
                    let xm = x0 + (col_w - box_w) / 2.0;
                    let x1 = pc.x - box_w / 2.0;
                    painter.add(Shape::line(
                        vec![pos2(x0, c.y), pos2(xm, c.y), pos2(xm, pc.y), pos2(x1, pc.y)],
                        stroke,
                    ));
                }
            }
        }
        if let Some(h) = hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if resp.double_clicked() {
                self.focus_person(&h);
            } else if resp.clicked() {
                self.select_person(&h);
            }
        }
    }

    pub fn view_timeline(&mut self, ui: &mut Ui) {
        let Some(root) = self.focus.clone() else {
            return;
        };
        widgets::view_title(
            ui,
            "Zeitleiste",
            &crate::tf!("Lebensspannen der Familie um {}", self.db.name_of(&root)),
        );
        // collect relatives: ancestors (4 gens), descendants (3 gens), siblings, partners
        let mut set: Vec<Handle> = vec![];
        for h in ahnentafel(&self.db, &root, 5).into_iter().flatten() {
            if !set.contains(&h) {
                set.push(h);
            }
        }
        let mut stack = vec![(root.clone(), 0)];
        while let Some((h, d)) = stack.pop() {
            for (_, p) in self.db.partnerships(&h) {
                if let Some(p) = p {
                    if !set.contains(&p) {
                        set.push(p);
                    }
                }
            }
            if d < 3 {
                for c in self.db.children(&h) {
                    if !set.contains(&c) {
                        set.push(c.clone());
                    }
                    stack.push((c, d + 1));
                }
            }
        }
        for s in self.db.siblings(&root) {
            if !set.contains(&s) {
                set.push(s);
            }
        }
        let current_year = 1970 + (crate::model::now_ts() / 31_556_952) as i32;
        let mut items: Vec<(Handle, i32, i32, bool)> = set
            .iter()
            .filter_map(|h| {
                let p = self.db.people.get(h)?;
                let b = self.db.birth_year(p)?;
                let (d, alive) = match self.db.death_year(p) {
                    Some(d) => (d, false),
                    None if current_year - b < 105 => (current_year, true),
                    None => (b + 60, false),
                };
                Some((h.clone(), b, d.max(b), alive))
            })
            .collect();
        items.sort_by_key(|i| i.1);
        if items.is_empty() {
            ui.label(RichText::new(crate::i18n::tr("Keine Geburtsdaten vorhanden.")).color(TEXT_2));
            return;
        }
        let y0 = items.iter().map(|i| i.1).min().unwrap() / 10 * 10;
        let y1 = (items.iter().map(|i| i.2).max().unwrap() / 10 + 1) * 10;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let w = ui.available_width();
                let label_w = if self.compact { 110.0 } else { 190.0 };
                let chart_w = w - label_w - 10.0;
                let xf = |y: i32| -> f32 { (y - y0) as f32 / (y1 - y0) as f32 * chart_w };
                // axis
                let (ar, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
                let step = if y1 - y0 > 200 {
                    50
                } else if y1 - y0 > 80 {
                    20
                } else {
                    10
                };
                let mut y = y0;
                while y <= y1 {
                    let x = ar.min.x + label_w + xf(y);
                    ui.painter().text(
                        pos2(x, ar.center().y),
                        Align2::CENTER_CENTER,
                        y.to_string(),
                        regular(10.5),
                        TEXT_2,
                    );
                    y += step;
                }
                for (i, (h, b, d, alive)) in items.iter().enumerate() {
                    let Some(p) = self.db.people.get(h) else {
                        continue;
                    };
                    let (rr, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
                    let painter = ui.painter();
                    if i % 2 == 1 {
                        painter.rect_filled(rr, CornerRadius::same(4), ROW_ALT);
                    }
                    let sel = self.selected_person().as_ref() == Some(h);
                    painter.text(
                        pos2(rr.min.x + 6.0, rr.center().y),
                        Align2::LEFT_CENTER,
                        widgets::ellipsize(&p.name.full(), label_w - 10.0, 6.6),
                        if sel { semibold(12.0) } else { regular(12.0) },
                        if sel { ACCENT } else { TEXT },
                    );
                    let bar = Rect::from_min_max(
                        pos2(rr.min.x + label_w + xf(*b), rr.min.y + 6.0),
                        pos2(
                            rr.min.x + label_w + xf(*d).max(xf(*b) + 4.0),
                            rr.max.y - 6.0,
                        ),
                    );
                    let c = theme::gender_color(p.gender);
                    painter.rect_filled(
                        bar,
                        CornerRadius::same(7),
                        if resp.hovered() || sel {
                            c
                        } else {
                            widgets::lighten(c, 0.35)
                        },
                    );
                    let t = if *alive {
                        format!("{b} –")
                    } else {
                        format!("{b} – {d}")
                    };
                    painter.text(
                        pos2(bar.max.x + 6.0, rr.center().y),
                        Align2::LEFT_CENTER,
                        t,
                        regular(10.5),
                        TEXT_2,
                    );
                    if resp.double_clicked() {
                        self.focus_person(h);
                    } else if resp.clicked() {
                        self.select_person(h);
                    }
                }
                // vertical grid
                let _ = ic::CALENDAR;
            });
    }
}
