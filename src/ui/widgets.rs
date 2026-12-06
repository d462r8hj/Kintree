//! Small macOS-style building blocks.

use crate::date::Date;
use crate::model::{Gender, Person};
use crate::theme::{self, *};
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, Frame, Margin, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, Ui,
};

/// Rounded white section card with a coloured icon badge in the title (inspector style).
pub fn card<R>(
    ui: &mut Ui,
    icon: &str,
    color: Color32,
    title: &str,
    extra: Option<&str>,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    Frame::new()
        .fill(CARD_BG)
        .corner_radius(CornerRadius::same(R_CARD))
        .stroke(Stroke::new(1.0, Color32::from_black_alpha(14)))
        .shadow(egui::Shadow {
            offset: [0, 1],
            blur: 3,
            spread: 0,
            color: Color32::from_black_alpha(10),
        })
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                icon_badge(ui, icon, color, 18.0);
                ui.label(RichText::new(title).font(semibold(13.0)));
                if let Some(e) = extra {
                    ui.label(RichText::new(e).color(TEXT_2).size(12.0));
                }
            });
            ui.add_space(4.0);
            add(ui)
        })
        .inner
}

/// White glyph on a coloured rounded square, like SF Symbols in macOS settings.
pub fn icon_badge(ui: &mut Ui, icon: &str, color: Color32, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same((size * 0.28) as u8), color);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        regular(size * 0.66),
        Color32::WHITE,
    );
    resp
}

/// Small grey label above an input, like macOS form layouts.
pub fn field_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(11.0).color(TEXT_2));
}

pub fn text_field(ui: &mut Ui, label: &str, value: &mut String, width: f32) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        ui.set_width(width);
        field_label(ui, label);
        changed = ui
            .add(
                egui::TextEdit::singleline(value)
                    .desired_width(width)
                    .margin(Margin::symmetric(6, 3)),
            )
            .changed();
    });
    changed
}

/// Date entry that keeps the typed text while editing and parses on commit.
pub fn date_field(ui: &mut Ui, id: egui::Id, label: &str, date: &mut Date, width: f32) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        ui.set_width(width);
        field_label(ui, label);
        let mut buf: String = ui
            .data_mut(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| date.edit_text());
        let resp = ui.add(
            egui::TextEdit::singleline(&mut buf)
                .id(id.with("te"))
                .desired_width(width)
                .hint_text(crate::i18n::tr("TT.MM.JJJJ"))
                .margin(Margin::symmetric(6, 3)),
        );
        if resp.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, buf.clone()));
        } else {
            ui.data_mut(|d| d.remove::<String>(id));
        }
        if resp.lost_focus() {
            let nd = Date::parse(&buf);
            if &nd != date {
                *date = nd;
                changed = true;
            }
        }
        if !resp.has_focus() && !date.is_empty() && date.modifier != crate::date::DateMod::Exact {
            ui.label(RichText::new(date.display()).size(10.5).color(TEXT_3));
        }
    });
    changed
}

/// Text entry that only reports its value when editing finished.
pub fn commit_field(
    ui: &mut Ui,
    id: egui::Id,
    label: &str,
    current: &str,
    hint: &str,
    width: f32,
) -> Option<String> {
    let mut out = None;
    ui.vertical(|ui| {
        ui.set_width(width);
        if !label.is_empty() {
            field_label(ui, label);
        }
        let mut buf: String = ui
            .data_mut(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| current.to_string());
        let resp = ui.add(
            egui::TextEdit::singleline(&mut buf)
                .id(id.with("te"))
                .desired_width(width)
                .hint_text(hint)
                .margin(Margin::symmetric(6, 3)),
        );
        if resp.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, buf.clone()));
        } else {
            ui.data_mut(|d| d.remove::<String>(id));
        }
        if resp.lost_focus() && buf != current {
            out = Some(buf);
        }
    });
    out
}

/// macOS segmented control.
pub fn segmented(ui: &mut Ui, selected: &mut usize, items: &[&str]) -> bool {
    let mut changed = false;
    let h = 24.0;
    let font = regular(12.0);
    let widths: Vec<f32> = items
        .iter()
        .map(|t| {
            ui.painter()
                .layout_no_wrap(t.to_string(), font.clone(), TEXT)
                .size()
                .x
                + 22.0
        })
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, h), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::same(7), Color32::from_black_alpha(14));
    let mut x = rect.min.x + 2.0;
    for (i, t) in items.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, rect.min.y + 2.0), vec2(widths[i], h - 4.0));
        let resp = ui.interact(r, ui.scope_id().with(("seg", i, *t)), Sense::click());
        if i == *selected {
            p.rect(
                r,
                CornerRadius::same(5),
                Color32::WHITE,
                Stroke::new(0.5, Color32::from_black_alpha(20)),
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            p.rect_filled(r, CornerRadius::same(5), Color32::from_black_alpha(8));
        }
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            *t,
            if i == *selected {
                semibold(12.0)
            } else {
                font.clone()
            },
            TEXT,
        );
        if resp.clicked() && *selected != i {
            *selected = i;
            changed = true;
        }
        x += widths[i];
    }
    changed
}

/// Rounded "pill" button; filled = accent background.
pub fn pill(ui: &mut Ui, text: &str, filled: bool) -> Response {
    let font = semibold(12.5);
    let g = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    let size = vec2(g.size().x + 26.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (bg, fg) = if filled {
        (
            if resp.hovered() {
                theme::darken(ACCENT, 0.9)
            } else {
                ACCENT
            },
            Color32::WHITE,
        )
    } else {
        (
            if resp.hovered() {
                Color32::from_rgb(0xdd, 0xe9, 0xfb)
            } else {
                Color32::from_rgb(0xe9, 0xf1, 0xfd)
            },
            ACCENT,
        )
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(R_PILL), bg);
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Square action tile with coloured icon and caption (inspector "Aktionen").
pub fn action_tile(ui: &mut Ui, icon: &str, label: &str, color: Color32, width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 54.0), Sense::click());
    let p = ui.painter();
    let bg = if resp.hovered() {
        Color32::from_rgb(0xf0, 0xf2, 0xf6)
    } else {
        Color32::from_rgb(0xf7, 0xf8, 0xfa)
    };
    p.rect(
        rect,
        CornerRadius::same(8),
        bg,
        Stroke::new(1.0, Color32::from_black_alpha(12)),
        StrokeKind::Inside,
    );
    p.text(
        rect.center_top() + vec2(0.0, 18.0),
        Align2::CENTER_CENTER,
        icon,
        regular(20.0),
        color,
    );
    let g = p.layout(label.to_string(), regular(10.5), TEXT_2, width - 6.0);
    let gp = pos2(rect.center().x - g.size().x / 2.0, rect.min.y + 32.0);
    p.galley(gp, g, TEXT_2);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Round avatar with initials, tinted by gender.
pub fn avatar(painter: &egui::Painter, center: egui::Pos2, radius: f32, person: &Person) {
    let c = theme::gender_color(person.gender);
    painter.circle_filled(center, radius, lighten(c, 0.55));
    painter.circle_stroke(center, radius, Stroke::new((radius * 0.08).max(1.0), c));
    let initials: String = [
        person.name.first.chars().next(),
        person.name.surname().chars().next(),
    ]
    .iter()
    .flatten()
    .collect();
    painter.text(
        center,
        Align2::CENTER_CENTER,
        initials,
        semibold(radius * 0.8),
        theme::darken(c, 0.7),
    );
}

pub fn lighten(c: Color32, f: f32) -> Color32 {
    let l = |v: u8| (v as f32 + (255.0 - v as f32) * f) as u8;
    Color32::from_rgb(l(c.r()), l(c.g()), l(c.b()))
}

pub fn gender_icon(g: Gender) -> &'static str {
    use egui_phosphor::regular as i;
    match g {
        Gender::Male => i::GENDER_MALE,
        Gender::Female => i::GENDER_FEMALE,
        Gender::Unknown => i::GENDER_NEUTER,
    }
}

thread_local! {
    static SEL_COLOR: std::cell::Cell<Color32> = const { std::cell::Cell::new(ACCENT) };
}

/// Selection colour for list rows (the sidebar uses the area colour).
pub fn set_selection_color(c: Color32) {
    SEL_COLOR.with(|s| s.set(c));
}

/// One row in a sidebar/list: icon, title, subtitle, optional trailing text.
pub fn list_row(
    ui: &mut Ui,
    selected: bool,
    striped: bool,
    icon: Option<(&str, Color32)>,
    title: &str,
    subtitle: &str,
    trailing: &str,
) -> Response {
    let h = if subtitle.is_empty() { 26.0 } else { 38.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, CornerRadius::same(R_CONTROL), SEL_COLOR.with(|s| s.get()));
    } else if resp.hovered() {
        p.rect_filled(
            rect,
            CornerRadius::same(R_CONTROL),
            Color32::from_black_alpha(10),
        );
    } else if striped {
        p.rect_filled(rect, CornerRadius::same(R_CONTROL), ROW_ALT);
    }
    let fg = if selected { Color32::WHITE } else { TEXT };
    let fg2 = if selected {
        Color32::from_white_alpha(210)
    } else {
        TEXT_2
    };
    let mut x = rect.min.x + 8.0;
    if let Some((ic, col)) = icon {
        p.text(
            pos2(x + 9.0, rect.center().y),
            Align2::CENTER_CENTER,
            ic,
            regular(16.0),
            if selected { Color32::WHITE } else { col },
        );
        x += 26.0;
    }
    let trailing_w = if trailing.is_empty() {
        0.0
    } else {
        p.layout_no_wrap(trailing.to_string(), regular(11.5), fg2)
            .size()
            .x
            + 10.0
    };
    let max_w = rect.max.x - x - trailing_w - 6.0;
    if subtitle.is_empty() {
        let g = p.layout_no_wrap(title.to_string(), regular(13.0), fg);
        let g = if g.size().x > max_w {
            p.layout(
                ellipsize(title, max_w, 7.0),
                regular(13.0),
                fg,
                f32::INFINITY,
            )
        } else {
            g
        };
        p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
    } else {
        p.text(
            pos2(x, rect.min.y + 5.0),
            Align2::LEFT_TOP,
            ellipsize(title, max_w, 7.0),
            regular(13.0),
            fg,
        );
        p.text(
            pos2(x, rect.min.y + 21.0),
            Align2::LEFT_TOP,
            ellipsize(subtitle, max_w, 6.0),
            regular(11.0),
            fg2,
        );
    }
    if !trailing.is_empty() {
        p.text(
            pos2(rect.max.x - 8.0, rect.center().y),
            Align2::RIGHT_CENTER,
            trailing,
            regular(11.5),
            fg2,
        );
    }
    resp
}

/// Cheap width-based ellipsis (avg glyph width estimate).
pub fn ellipsize(s: &str, max_w: f32, glyph_w: f32) -> String {
    let max_chars = (max_w / glyph_w).max(3.0) as usize;
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let t: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{t}…")
    }
}

/// Section title in central views.
pub fn view_title(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(title).font(semibold(22.0)));
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).color(TEXT_2));
    }
    ui.add_space(8.0);
}

/// Rounded search field with magnifier.
pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    Frame::new()
        .fill(Color32::WHITE)
        .corner_radius(CornerRadius::same(R_CONTROL))
        .stroke(Stroke::new(1.0, CONTROL_STROKE))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.set_width(width - 14.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(
                    RichText::new(egui_phosphor::regular::MAGNIFYING_GLASS)
                        .color(TEXT_2)
                        .size(13.0),
                );
                let r = ui.add(
                    egui::TextEdit::singleline(text)
                        .hint_text(hint)
                        .frame(Frame::NONE)
                        .desired_width(ui.available_width() - 18.0),
                );
                if !text.is_empty()
                    && ui
                        .add(
                            egui::Button::new(
                                RichText::new(egui_phosphor::regular::X_CIRCLE).color(TEXT_3),
                            )
                            .frame(false),
                        )
                        .clicked()
                {
                    text.clear();
                }
                r
            })
            .inner
        })
        .inner
}

/// Tile with big number (statistics/overview).
pub fn stat_tile(
    ui: &mut Ui,
    icon: &str,
    color: Color32,
    value: &str,
    label: &str,
    width: f32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 78.0), Sense::click());
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(R_CARD),
        if resp.hovered() {
            Color32::from_rgb(0xfa, 0xfb, 0xfd)
        } else {
            CARD_BG
        },
        Stroke::new(1.0, Color32::from_black_alpha(14)),
        StrokeKind::Inside,
    );
    let b = Rect::from_min_size(rect.min + vec2(12.0, 12.0), vec2(22.0, 22.0));
    p.rect_filled(b, CornerRadius::same(6), color);
    p.text(
        b.center(),
        Align2::CENTER_CENTER,
        icon,
        regular(14.0),
        Color32::WHITE,
    );
    p.text(
        pos2(rect.min.x + 12.0, rect.max.y - 30.0),
        Align2::LEFT_CENTER,
        value,
        semibold(20.0),
        TEXT,
    );
    p.text(
        pos2(rect.min.x + 12.0, rect.max.y - 12.0),
        Align2::LEFT_CENTER,
        label,
        regular(11.5),
        TEXT_2,
    );
    resp
}

/// Light rounded container for central content blocks.
pub fn panel_frame() -> Frame {
    Frame::new()
        .fill(CARD_BG)
        .corner_radius(CornerRadius::same(R_CARD))
        .stroke(Stroke::new(1.0, Color32::from_black_alpha(14)))
        .inner_margin(Margin::same(12))
}

/// macOS-style slider: thin grey track, blue fill, white round knob.
pub fn mac_slider(
    ui: &mut Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    width: f32,
) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click_and_drag());
    let (lo, hi) = (*range.start(), *range.end());
    if let Some(p) = resp.interact_pointer_pos() {
        if resp.dragged() || resp.clicked() {
            let t = ((p.x - rect.min.x - 7.0) / (rect.width() - 14.0)).clamp(0.0, 1.0);
            *value = lo + t * (hi - lo);
            resp.mark_changed();
        }
    }
    let t = ((*value - lo) / (hi - lo)).clamp(0.0, 1.0);
    let x = rect.min.x + 7.0 + t * (rect.width() - 14.0);
    let cy = rect.center().y;
    let p = ui.painter();
    let track = Rect::from_min_max(
        pos2(rect.min.x + 2.0, cy - 2.0),
        pos2(rect.max.x - 2.0, cy + 2.0),
    );
    p.rect_filled(track, CornerRadius::same(2), Color32::from_black_alpha(30));
    p.rect_filled(
        Rect::from_min_max(track.min, pos2(x, track.max.y)),
        CornerRadius::same(2),
        ACCENT,
    );
    p.circle_filled(pos2(x, cy + 1.0), 7.5, Color32::from_black_alpha(35));
    p.circle_filled(pos2(x, cy), 7.0, Color32::WHITE);
    p.circle_stroke(
        pos2(x, cy),
        7.0,
        Stroke::new(0.5, Color32::from_black_alpha(40)),
    );
    resp
}

/// Small language switch (Deutsch / English).
pub fn language_switch(ui: &mut Ui) -> bool {
    let mut i = if crate::i18n::is_en() { 1 } else { 0 };
    ui.label(RichText::new(egui_phosphor::regular::GLOBE).color(TEXT_2));
    if segmented(ui, &mut i, &[crate::i18n::tr("Deutsch"), crate::i18n::tr("English")]) {
        crate::i18n::set_lang(if i == 1 { crate::i18n::Lang::En } else { crate::i18n::Lang::De });
        return true;
    }
    false
}
