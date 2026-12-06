//! Simple offline map: places with coordinates on a projected grid.
//! (No map tiles are downloaded; outlines are approximate.)

use crate::app::{KintreeApp, Sel};
use crate::model::Handle;
use crate::theme::*;
use crate::ui::widgets;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

#[derive(Default)]
pub struct MapState {
    pub pan: Vec2,
    pub zoom: f32,
    pub fitted: bool,
}

fn parse_coord(s: &str) -> Option<f32> {
    let t = s.trim().replace(',', ".");
    if t.is_empty() {
        return None;
    }
    let (sign, body) = match t.chars().last() {
        Some('S') | Some('W') => (-1.0, t[..t.len() - 1].trim().to_string()),
        Some('N') | Some('E') => (1.0, t[..t.len() - 1].trim().to_string()),
        _ => (1.0, t.clone()),
    };
    let body = body.trim_start_matches(['N', 'E']).to_string();
    let (sign, body) = if let Some(b) = body.strip_prefix(['S', 'W']) {
        (-sign, b.to_string())
    } else {
        (sign, body)
    };
    body.parse::<f32>().ok().map(|v| v * sign)
}

/// Web-Mercator-like projection (degrees → unit plane).
fn project(lat: f32, lon: f32) -> Vec2 {
    let lat = lat.clamp(-85.0, 85.0).to_radians();
    vec2(
        lon / 360.0,
        -(std::f32::consts::FRAC_PI_4 + lat / 2.0).tan().ln() / std::f32::consts::TAU,
    )
}

impl KintreeApp {
    pub fn view_map(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(0xd7, 0xe9, 0xf7));
        let pts: Vec<(Handle, String, Vec2, usize)> = self
            .db
            .places
            .values()
            .filter_map(|p| {
                let la = parse_coord(&p.lat)?;
                let lo = parse_coord(&p.long)?;
                let n = self
                    .db
                    .events
                    .values()
                    .filter(|e| e.place.as_ref() == Some(&p.handle))
                    .count();
                Some((p.handle.clone(), p.name.clone(), project(la, lo), n))
            })
            .collect();
        let resp = ui.interact(rect, ui.scope_id().with("map"), Sense::click_and_drag());
        if pts.is_empty() {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Keine Orte mit Koordinaten vorhanden",
                semibold(15.0),
                TEXT_2,
            );
            return;
        }
        // only places that have events, for fitting
        let used: Vec<&(Handle, String, Vec2, usize)> = pts.iter().filter(|p| p.3 > 0).collect();
        let fit_set: Vec<Vec2> = if used.is_empty() {
            pts.iter().map(|p| p.2).collect()
        } else {
            used.iter().map(|p| p.2).collect()
        };
        if !self.map_view.fitted || self.map_view.zoom <= 0.0 {
            let (mut a, mut b) = (vec2(f32::MAX, f32::MAX), vec2(f32::MIN, f32::MIN));
            for p in &fit_set {
                a = a.min(*p);
                b = b.max(*p);
            }
            let size = (b - a).max(vec2(0.002, 0.002));
            let z = ((rect.width() - 120.0) / size.x).min((rect.height() - 120.0) / size.y);
            self.map_view.zoom = z.min(200000.0);
            self.map_view.pan = -((a + b) / 2.0) * self.map_view.zoom;
            self.map_view.fitted = true;
        }
        if resp.dragged() {
            self.map_view.pan += resp.drag_delta();
        }
        if resp.hovered() {
            let (scroll, zd, hp) = ui.input(|i| {
                (
                    i.smooth_scroll_delta.y,
                    i.zoom_delta(),
                    i.pointer.hover_pos(),
                )
            });
            let f = zd * (scroll * 0.002).exp();
            if (f - 1.0).abs() > 1e-4 {
                if let Some(hp) = hp {
                    let rel = hp - rect.center() - self.map_view.pan;
                    self.map_view.pan -= rel * (f - 1.0);
                }
                self.map_view.zoom *= f;
            }
        }
        let to_screen =
            |v: Vec2| -> Pos2 { rect.center() + self.map_view.pan + v * self.map_view.zoom };
        // graticule
        let grid = Stroke::new(1.0, Color32::from_white_alpha(140));
        let deg_step = if self.map_view.zoom > 3000.0 {
            1.0
        } else if self.map_view.zoom > 600.0 {
            5.0
        } else {
            15.0
        };
        let mut lon = -180.0;
        while lon <= 180.0 {
            let a = to_screen(project(-80.0, lon));
            let b = to_screen(project(80.0, lon));
            if a.x > rect.min.x - 5.0 && a.x < rect.max.x + 5.0 {
                painter.line_segment([a, b], grid);
                painter.text(
                    pos2(a.x + 3.0, rect.max.y - 14.0),
                    Align2::LEFT_CENTER,
                    format!("{lon}°"),
                    regular(9.5),
                    TEXT_3,
                );
            }
            lon += deg_step;
        }
        let mut lat = -80.0;
        while lat <= 80.0 {
            let a = to_screen(project(lat, -180.0));
            let b = to_screen(project(lat, 180.0));
            if a.y > rect.min.y - 5.0 && a.y < rect.max.y + 5.0 {
                painter.line_segment([a, b], grid);
                painter.text(
                    pos2(rect.min.x + 6.0, a.y - 7.0),
                    Align2::LEFT_CENTER,
                    format!("{lat}°"),
                    regular(9.5),
                    TEXT_3,
                );
            }
            lat += deg_step;
        }
        // markers
        let mut hovered: Option<Handle> = None;
        let sel_place = match &self.sel {
            Sel::Place(h) => Some(h.clone()),
            _ => None,
        };
        let mut sorted = pts.clone();
        sorted.sort_by_key(|p| p.3);
        for (h, name, v, n) in &sorted {
            let s = to_screen(*v);
            if !rect.expand(20.0).contains(s) {
                continue;
            }
            let r = 5.0 + (*n as f32).sqrt() * 2.2;
            let hov = resp
                .hover_pos()
                .map(|hp| (hp - s).length() < r + 3.0)
                .unwrap_or(false);
            if hov {
                hovered = Some(h.clone());
            }
            let sel = sel_place.as_ref() == Some(h);
            let col = if *n == 0 {
                Color32::from_rgb(0x8e, 0x8e, 0x93)
            } else {
                RED
            };
            painter.circle_filled(s + vec2(0.0, 1.5), r, Color32::from_black_alpha(40));
            painter.circle_filled(s, r, if sel { ACCENT } else { col });
            painter.circle_stroke(s, r, Stroke::new(2.0, Color32::WHITE));
            if *n > 0 || hov || sel {
                let lab = if *n > 0 {
                    crate::tf!("{} ({})", name, n)
                } else {
                    name.clone()
                };
                let g = painter.layout_no_wrap(lab, semibold(11.0), TEXT);
                let lr = Rect::from_min_size(
                    s + vec2(r + 4.0, -g.size().y / 2.0 - 2.0),
                    g.size() + vec2(8.0, 4.0),
                );
                painter.rect_filled(lr, CornerRadius::same(5), Color32::from_white_alpha(225));
                painter.galley(lr.min + vec2(4.0, 2.0), g, TEXT);
            }
        }
        painter.rect_filled(
            Rect::from_min_size(rect.min + vec2(14.0, 14.0), vec2(310.0, 46.0)),
            CornerRadius::same(10),
            Color32::from_white_alpha(230),
        );
        painter.text(
            rect.min + vec2(26.0, 22.0),
            Align2::LEFT_TOP,
            "Karte der Orte",
            semibold(14.0),
            TEXT,
        );
        painter.text(
            rect.min + vec2(26.0, 40.0),
            Align2::LEFT_TOP,
            "Punktgröße = Anzahl Ereignisse · ziehen & zoomen",
            regular(11.0),
            TEXT_2,
        );
        if let Some(h) = hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.sel = Sel::Place(h);
                if self.compact {
                    self.compact_detail = true;
                }
            }
        }
        let _ = widgets::lighten;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn coords() {
        assert_eq!(super::parse_coord("48.5"), Some(48.5));
        assert_eq!(super::parse_coord("-9.1"), Some(-9.1));
        assert_eq!(super::parse_coord("N50.1"), Some(50.1));
        assert_eq!(super::parse_coord("W3.0"), Some(-3.0));
    }
}
