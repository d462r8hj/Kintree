//! macOS-like look: colours, fonts, corner radii and spacing as theme tokens.

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke, TextStyle,
};
use std::sync::Arc;

// ---- colour tokens (macOS light appearance) ----
pub const ACCENT: Color32 = Color32::from_rgb(0x00, 0x7a, 0xff); // system blue
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0xe6, 0xf0, 0xff);
pub const TEXT: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 224); // #000000e0
pub const TEXT_2: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 143); // #0000008f
pub const TEXT_3: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 90);
pub const SEPARATOR: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 26); // #0000001a
pub const CONTROL_STROKE: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 28); // #0000001c
pub const WINDOW_BG: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
pub const SIDEBAR_BG: Color32 = Color32::from_rgb(0xec, 0xef, 0xf4);
pub const INSPECTOR_BG: Color32 = Color32::from_rgb(0xf5, 0xf6, 0xf8);
pub const CARD_BG: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
pub const CANVAS_BG: Color32 = Color32::from_rgb(0xf4, 0xf4, 0xf6);
pub const CANVAS_GRID: Color32 = Color32::from_rgb(0xe6, 0xe6, 0xea);
pub const TOOLBAR_BG: Color32 = Color32::from_rgb(0xfb, 0xfb, 0xfc);
pub const ROW_ALT: Color32 = Color32::from_rgb(0xf4, 0xf5, 0xf7);
pub const RED: Color32 = Color32::from_rgb(0xff, 0x3b, 0x30);
pub const GREEN: Color32 = Color32::from_rgb(0x34, 0xc7, 0x59);
pub const ORANGE: Color32 = Color32::from_rgb(0xff, 0x95, 0x00);
pub const PURPLE: Color32 = Color32::from_rgb(0xaf, 0x52, 0xde);
pub const PINK: Color32 = Color32::from_rgb(0xff, 0x2d, 0x55);
pub const TEAL: Color32 = Color32::from_rgb(0x30, 0xb0, 0xc7);
pub const YELLOW: Color32 = Color32::from_rgb(0xff, 0xcc, 0x00);
pub const INDIGO: Color32 = Color32::from_rgb(0x58, 0x56, 0xd6);
pub const LINE_PURPLE: Color32 = Color32::from_rgb(0x9a, 0x2a, 0x9e);
pub const MALE: Color32 = Color32::from_rgb(0x4a, 0x90, 0xe2);
pub const FEMALE: Color32 = Color32::from_rgb(0xe8, 0x5d, 0x9b);
pub const UNKNOWN: Color32 = Color32::from_rgb(0x9a, 0x9a, 0xa2);

/// Pastel plate colours for the generations in the interactive tree
/// (oldest → youngest: green, yellow, orange, pink, magenta, purple, blue).
pub const GENERATION: [Color32; 8] = [
    Color32::from_rgb(0xd9, 0xf5, 0xc8),
    Color32::from_rgb(0xf6, 0xf3, 0xb4),
    Color32::from_rgb(0xfb, 0xdc, 0xbf),
    Color32::from_rgb(0xfb, 0xcf, 0xd8),
    Color32::from_rgb(0xf6, 0xc6, 0xe8),
    Color32::from_rgb(0xe7, 0xc8, 0xf4),
    Color32::from_rgb(0xd3, 0xcc, 0xf7),
    Color32::from_rgb(0xc4, 0xd4, 0xfa),
];

// ---- shape tokens ----
pub const R_CONTROL: u8 = 6;
pub const R_CARD: u8 = 10;
pub const R_PILL: u8 = 255;

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn gender_color(g: crate::model::Gender) -> Color32 {
    match g {
        crate::model::Gender::Male => MALE,
        crate::model::Gender::Female => FEMALE,
        crate::model::Gender::Unknown => UNKNOWN,
    }
}

pub fn generation_color(i: i32) -> Color32 {
    GENERATION[(i.rem_euclid(GENERATION.len() as i32)) as usize]
}

pub fn darken(c: Color32, f: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (c.r() as f32 * f) as u8,
        (c.g() as f32 * f) as u8,
        (c.b() as f32 * f) as u8,
        c.a(),
    )
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "inter".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/Inter-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "inter_semibold".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/Inter-SemiBold.ttf"
        ))),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter".into());
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    let mut semi = vec!["inter_semibold".to_string()];
    semi.extend(
        fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|f| f != "inter"),
    );
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), semi);
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Light);
    ctx.style_mut_of(egui::Theme::Light, |style| {
        use TextStyle::*;
        style.text_styles = [
            (Small, regular(11.0)),
            (Body, regular(13.0)),
            (Button, regular(13.0)),
            (Heading, semibold(17.0)),
            (Monospace, FontId::new(12.0, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.interact_size.y = 24.0;
        style.spacing.window_margin = Margin::same(14);
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.combo_width = 140.0;
        style.spacing.scroll.floating = true;
        style.spacing.scroll.bar_width = 8.0;

        let v = &mut style.visuals;
        v.dark_mode = false;
        v.override_text_color = Some(TEXT);
        v.panel_fill = WINDOW_BG;
        v.window_fill = WINDOW_BG;
        v.extreme_bg_color = Color32::WHITE;
        v.faint_bg_color = ROW_ALT;
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(8);
        v.window_stroke = Stroke::new(1.0, SEPARATOR);
        v.window_shadow = egui::Shadow {
            offset: [0, 8],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(40),
        };
        v.popup_shadow = egui::Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(36),
        };
        v.selection.bg_fill = Color32::from_rgb(0xb3, 0xd7, 0xff);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.hyperlink_color = ACCENT;
        v.text_cursor.stroke = Stroke::new(1.5, ACCENT);

        let cr = CornerRadius::same(R_CONTROL);
        v.widgets.noninteractive.bg_fill = WINDOW_BG;
        v.widgets.noninteractive.weak_bg_fill = WINDOW_BG;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, SEPARATOR);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.noninteractive.corner_radius = cr;

        v.widgets.inactive.bg_fill = Color32::WHITE;
        v.widgets.inactive.weak_bg_fill = Color32::WHITE;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, CONTROL_STROKE);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.inactive.corner_radius = cr;
        v.widgets.inactive.expansion = 0.0;

        v.widgets.hovered.bg_fill = Color32::from_rgb(0xf3, 0xf3, 0xf5);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0xf3, 0xf3, 0xf5);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_black_alpha(40));
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.hovered.corner_radius = cr;
        v.widgets.hovered.expansion = 0.0;

        v.widgets.active.bg_fill = Color32::from_rgb(0xe4, 0xe4, 0xe8);
        v.widgets.active.weak_bg_fill = Color32::from_rgb(0xe4, 0xe4, 0xe8);
        v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_black_alpha(50));
        v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.active.corner_radius = cr;
        v.widgets.active.expansion = 0.0;

        v.widgets.open = v.widgets.active;
    });
}

/// Phosphor icon for an event type (see `types::event_symbol`).
pub fn event_icon(t: &str) -> &'static str {
    use egui_phosphor::regular as i;
    match crate::types::event_symbol(t) {
        "star" => i::STAR,
        "drop" => i::DROP,
        "cross" => i::CROSS,
        "flower" => i::FLOWER_LOTUS,
        "heart" => i::HEART,
        "heart-break" => i::HEART_BREAK,
        "briefcase" => i::BRIEFCASE,
        "house" => i::HOUSE,
        "graduation" => i::GRADUATION_CAP,
        "airplane" => i::AIRPLANE_TILT,
        "shield" => i::SHIELD,
        "list" => i::LIST_NUMBERS,
        _ => i::CALENDAR_BLANK,
    }
}
