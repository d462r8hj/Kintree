//! CPU renderer for egui, used on the web when the browser offers no WebGL
//! (old machines, locked-down or headless browsers). Draws egui's triangle
//! meshes into a pixel buffer that is copied onto a 2D canvas.

use egui::epaint::{textures::TexturesDelta, ClippedPrimitive, Primitive, TextureId};
use egui::Color32;
use std::collections::HashMap;

struct Tex {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>, // premultiplied, 0..1
}

pub struct Raster {
    pub w: usize,
    pub h: usize,
    pub buf: Vec<[f32; 4]>,
    textures: HashMap<TextureId, Tex>,
}

fn c32(c: Color32) -> [f32; 4] {
    [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, c.a() as f32 / 255.0]
}

impl Raster {
    pub fn new() -> Self {
        Self { w: 0, h: 0, buf: vec![], textures: HashMap::new() }
    }

    pub fn resize(&mut self, w: usize, h: usize) {
        if w != self.w || h != self.h {
            self.w = w;
            self.h = h;
            self.buf = vec![[1.0, 1.0, 1.0, 1.0]; w * h];
        }
    }

    pub fn set_textures(&mut self, delta: &TexturesDelta) {
        for (id, deltas) in &delta.set {
            for d in deltas {
                let egui::ImageData::Color(img) = &d.image;
                let [iw, ih] = img.size();
                let pix: Vec<[f32; 4]> = img.pixels().iter().map(|c| c32(*c)).collect();
                match d.pos {
                    None => {
                        self.textures.insert(*id, Tex { w: iw, h: ih, px: pix });
                    }
                    Some([x0, y0]) => {
                        if let Some(t) = self.textures.get_mut(id) {
                            for y in 0..ih {
                                for x in 0..iw {
                                    let (tx, ty) = (x0 + x, y0 + y);
                                    if tx < t.w && ty < t.h {
                                        t.px[ty * t.w + tx] = pix[y * iw + x];
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn free_textures(&mut self, delta: &TexturesDelta) {
        for id in &delta.free {
            self.textures.remove(id);
        }
    }

    pub fn render(&mut self, prims: &[ClippedPrimitive], ppp: f32, clear: Color32) {
        let bg = c32(clear);
        for p in self.buf.iter_mut() {
            *p = bg;
        }
        for cp in prims {
            let Primitive::Mesh(mesh) = &cp.primitive else { continue };
            let clip = cp.clip_rect;
            let cx0 = ((clip.min.x * ppp).round().max(0.0)) as i32;
            let cy0 = ((clip.min.y * ppp).round().max(0.0)) as i32;
            let cx1 = ((clip.max.x * ppp).round().min(self.w as f32)) as i32;
            let cy1 = ((clip.max.y * ppp).round().min(self.h as f32)) as i32;
            if cx0 >= cx1 || cy0 >= cy1 {
                continue;
            }
            let tex = self.textures.get(&mesh.texture_id);
            let w = self.w;
            let buf = &mut self.buf;
            for tri in mesh.indices.chunks_exact(3) {
                let v = [&mesh.vertices[tri[0] as usize], &mesh.vertices[tri[1] as usize], &mesh.vertices[tri[2] as usize]];
                triangle(buf, w, v, ppp, tex, (cx0, cy0, cx1, cy1));
            }
        }
    }

    /// RGBA8 bytes for a 2D canvas.
    pub fn to_rgba8(&self, out: &mut Vec<u8>) {
        out.clear();
        out.reserve(self.buf.len() * 4);
        for p in &self.buf {
            out.push((p[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            out.push((p[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            out.push((p[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            out.push(255);
        }
    }
}

fn triangle(buf: &mut [[f32; 4]], w: usize, v: [&egui::epaint::Vertex; 3], ppp: f32, tex: Option<&Tex>, clip: (i32, i32, i32, i32)) {
    let p: Vec<(f32, f32)> = v.iter().map(|x| (x.pos.x * ppp, x.pos.y * ppp)).collect();
    let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
    if area.abs() < 1e-6 {
        return;
    }
    let minx = p.iter().map(|q| q.0).fold(f32::MAX, f32::min).floor() as i32;
    let maxx = p.iter().map(|q| q.0).fold(f32::MIN, f32::max).ceil() as i32;
    let miny = p.iter().map(|q| q.1).fold(f32::MAX, f32::min).floor() as i32;
    let maxy = p.iter().map(|q| q.1).fold(f32::MIN, f32::max).ceil() as i32;
    let x0 = minx.max(clip.0);
    let x1 = maxx.min(clip.2);
    let y0 = miny.max(clip.1);
    let y1 = maxy.min(clip.3);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let inv = 1.0 / area;
    let cols = [c32(v[0].color), c32(v[1].color), c32(v[2].color)];
    let same_col = v[0].color == v[1].color && v[1].color == v[2].color;
    let same_uv = v[0].uv == v[1].uv && v[1].uv == v[2].uv;
    let sample = |u: f32, w: f32| -> [f32; 4] {
        match tex {
            Some(t) if t.w > 0 && t.h > 0 => {
                let x = ((u * t.w as f32) as isize).clamp(0, t.w as isize - 1) as usize;
                let y = ((w * t.h as f32) as isize).clamp(0, t.h as isize - 1) as usize;
                t.px[y * t.w + x]
            }
            _ => [1.0, 1.0, 1.0, 1.0],
        }
    };
    let solid = if same_col && same_uv {
        let t = sample(v[0].uv.x, v[0].uv.y);
        let c = cols[0];
        Some([t[0] * c[0], t[1] * c[1], t[2] * c[2], t[3] * c[3]])
    } else {
        None
    };
    if let Some(s) = solid {
        if s[3] <= 0.0 && s[0] <= 0.0 && s[1] <= 0.0 && s[2] <= 0.0 {
            return;
        }
    }
    // edge function coefficients: w_i(x,y) = A_i*x + B_i*y + C_i
    let e = |a: (f32, f32), b: (f32, f32)| -> (f32, f32, f32) { (a.1 - b.1, b.0 - a.0, a.0 * b.1 - a.1 * b.0) };
    let e0 = e(p[1], p[2]);
    let e1 = e(p[2], p[0]);
    let e2 = e(p[0], p[1]);
    let sign = if area > 0.0 { 1.0 } else { -1.0 };
    for y in y0..y1 {
        let py = y as f32 + 0.5;
        let mut px = x0 as f32 + 0.5;
        let mut w0 = e0.0 * px + e0.1 * py + e0.2;
        let mut w1 = e1.0 * px + e1.1 * py + e1.2;
        let mut w2 = e2.0 * px + e2.1 * py + e2.2;
        for x in x0..x1 {
            if w0 * sign >= 0.0 && w1 * sign >= 0.0 && w2 * sign >= 0.0 {
                let src = match solid {
                    Some(s) => s,
                    None => {
                        let b0 = w0 * inv;
                        let b1 = w1 * inv;
                        let b2 = w2 * inv;
                        let c = if same_col {
                            cols[0]
                        } else {
                            let mut c = [0.0; 4];
                            for k in 0..4 {
                                c[k] = cols[0][k] * b0 + cols[1][k] * b1 + cols[2][k] * b2;
                            }
                            c
                        };
                        let t = if same_uv {
                            sample(v[0].uv.x, v[0].uv.y)
                        } else {
                            sample(v[0].uv.x * b0 + v[1].uv.x * b1 + v[2].uv.x * b2, v[0].uv.y * b0 + v[1].uv.y * b1 + v[2].uv.y * b2)
                        };
                        [t[0] * c[0], t[1] * c[1], t[2] * c[2], t[3] * c[3]]
                    }
                };
                // premultiplied "over"
                {
                    let d = &mut buf[y as usize * w + x as usize];
                    let ia = 1.0 - src[3];
                    d[0] = src[0] + d[0] * ia;
                    d[1] = src[1] + d[1] * ia;
                    d[2] = src[2] + d[2] * ia;
                    d[3] = src[3] + d[3] * ia;
                }
            }
            w0 += e0.0;
            w1 += e1.0;
            w2 += e2.0;
            px += 1.0;
        }
        let _ = px;
    }
}


impl Default for Raster {
    fn default() -> Self {
        Self::new()
    }
}

/// Render one frame of the app headlessly (used by tests and for previews).
pub fn render_app_frame(ctx: &egui::Context, app: &mut crate::KintreeApp, w: usize, h: usize, raster: &mut Raster, frames: usize) {
    raster.resize(w, h);
    for _ in 0..frames {
        let mut raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32))), ..Default::default() };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.0);
        let out = ctx.run_ui(raw, |ui| app.frame_ui(ui));
        raster.set_textures(&out.textures_delta);
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        raster.render(&prims, out.pixels_per_point, Color32::WHITE);
        raster.free_textures(&out.textures_delta);
    }
}

// ---------------------------------------------------------------- web runner

#[cfg(target_arch = "wasm32")]
pub mod web {
    use super::Raster;
    use crate::KintreeApp;
    use egui::{Event, Key, Modifiers, PointerButton, Pos2};
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen::{Clamped, JsCast};

    /// eframe-compatible storage in the browser's localStorage.
    pub struct LocalStore;

    impl eframe::Storage for LocalStore {
        fn get_string(&self, key: &str) -> Option<String> {
            web_sys::window()?.local_storage().ok()??.get_item(key).ok()?
        }
        fn set_string(&mut self, key: &str, value: String) {
            if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
                let _ = s.set_item(key, &value);
            }
        }
        fn remove_string(&mut self, key: &str) {
            if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
                let _ = s.remove_item(key);
            }
        }
        fn flush(&mut self) {}
    }

    fn set_mods(r: &mut Runner, m: Modifiers) {
        if r.modifiers != m {
            set_mods(r, m);
            r.events.push(Event::ModifiersChanged(m));
        }
    }

    struct Runner {
        ctx: egui::Context,
        app: KintreeApp,
        raster: Raster,
        bytes: Vec<u8>,
        events: Vec<Event>,
        modifiers: Modifiers,
        canvas: web_sys::HtmlCanvasElement,
        c2d: web_sys::CanvasRenderingContext2d,
        repaint: bool,
        next_at: f64,
        last_save: f64,
        start: f64,
    }

    fn now() -> f64 {
        web_sys::window().and_then(|w| w.performance()).map(|p| p.now() / 1000.0).unwrap_or(0.0)
    }

    fn mods(alt: bool, ctrl: bool, shift: bool, meta: bool) -> Modifiers {
        let mac = web_sys::window().and_then(|w| w.navigator().platform().ok()).map(|p| p.to_lowercase().contains("mac")).unwrap_or(false);
        Modifiers { alt, ctrl, shift, mac_cmd: mac && meta, command: if mac { meta } else { ctrl } }
    }

    impl Runner {
        fn frame(&mut self) {
            let w = self.canvas.client_width().max(1) as usize;
            let h = self.canvas.client_height().max(1) as usize;
            if self.canvas.width() as usize != w || self.canvas.height() as usize != h {
                self.canvas.set_width(w as u32);
                self.canvas.set_height(h as u32);
            }
            self.raster.resize(w, h);
            let mut raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32))),
                time: Some(now() - self.start),
                events: std::mem::take(&mut self.events),
                focused: true,
                max_texture_side: Some(8192),
                ..Default::default()
            };
            raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.0);
            let app = &mut self.app;
            let out = self.ctx.run_ui(raw, |ui| app.frame_ui(ui));
            // platform output
            let cursor = match out.platform_output.cursor_icon {
                egui::CursorIcon::PointingHand => "pointer",
                egui::CursorIcon::Text => "text",
                egui::CursorIcon::Grab => "grab",
                egui::CursorIcon::Grabbing => "grabbing",
                egui::CursorIcon::ResizeHorizontal | egui::CursorIcon::ResizeColumn => "col-resize",
                _ => "default",
            };
            let _ = self.canvas.style().set_property("cursor", cursor);
            for c in &out.platform_output.commands {
                match c {
                    egui::OutputCommand::CopyText(t) => {
                        if let Some(w) = web_sys::window() {
                            let _ = w.navigator().clipboard().write_text(t);
                        }
                    }
                    egui::OutputCommand::OpenUrl(u) => {
                        if let Some(w) = web_sys::window() {
                            let _ = w.open_with_url_and_target(&u.url, "_blank");
                        }
                    }
                    _ => {}
                }
            }
            self.raster.set_textures(&out.textures_delta);
            let prims = self.ctx.tessellate(out.shapes, out.pixels_per_point);
            self.raster.render(&prims, out.pixels_per_point, egui::Color32::WHITE);
            self.raster.free_textures(&out.textures_delta);
            self.raster.to_rgba8(&mut self.bytes);
            if let Ok(img) = web_sys::ImageData::new_with_u8_clamped_array_and_sh(Clamped(&self.bytes), w as u32, h as u32) {
                let _ = self.c2d.put_image_data(&img, 0.0, 0.0);
            }
            let delay = out.viewport_output.get(&egui::ViewportId::ROOT).map(|v| v.repaint_delay.as_secs_f64()).unwrap_or(1e9);
            if delay <= 0.0 {
                self.repaint = true;
            } else {
                self.repaint = false;
                self.next_at = if delay < 1e6 { now() + delay } else { f64::INFINITY };
            }
            let t = now();
            if t - self.last_save > 10.0 {
                self.last_save = t;
                eframe::App::save(&mut self.app, &mut LocalStore);
            }
        }
    }

    fn key_from(e: &web_sys::KeyboardEvent) -> Option<Key> {
        let k = e.key();
        Key::from_name(&k).or_else(|| Key::from_name(&k.to_uppercase()))
    }

    pub fn start(canvas: web_sys::HtmlCanvasElement) -> Result<(), JsValue> {
        let c2d: web_sys::CanvasRenderingContext2d = canvas.get_context("2d")?.ok_or("kein 2D-Kontext")?.dyn_into()?;
        let _ = canvas.set_attribute("tabindex", "0");
        let ctx = egui::Context::default();
        let store = LocalStore;
        let app = KintreeApp::new_with(&ctx, Some(&store));
        let runner = Rc::new(RefCell::new(Runner {
            ctx,
            app,
            raster: Raster::new(),
            bytes: vec![],
            events: vec![],
            modifiers: Modifiers::default(),
            canvas: canvas.clone(),
            c2d,
            repaint: true,
            next_at: 0.0,
            last_save: now(),
            start: now(),
        }));
        let window = web_sys::window().ok_or("kein Fenster")?;

        macro_rules! listen {
            ($target:expr, $ev:expr, $ty:ty, $body:expr) => {{
                let r = runner.clone();
                let cb = Closure::<dyn FnMut($ty)>::new(move |e: $ty| {
                    let mut rr = r.borrow_mut();
                    #[allow(clippy::redundant_closure_call)]
                    ($body)(&mut *rr, e);
                    rr.repaint = true;
                });
                $target.add_event_listener_with_callback($ev, cb.as_ref().unchecked_ref())?;
                cb.forget();
            }};
        }

        listen!(canvas, "pointermove", web_sys::PointerEvent, |r: &mut Runner, e: web_sys::PointerEvent| {
            set_mods(r, mods(e.alt_key(), e.ctrl_key(), e.shift_key(), e.meta_key()));
            r.events.push(Event::PointerMoved(Pos2::new(e.offset_x() as f32, e.offset_y() as f32)));
        });
        listen!(canvas, "pointerdown", web_sys::PointerEvent, |r: &mut Runner, e: web_sys::PointerEvent| {
            let _ = r.canvas.focus();
            let _ = r.canvas.set_pointer_capture(e.pointer_id());
            let pos = Pos2::new(e.offset_x() as f32, e.offset_y() as f32);
            let button = match e.button() {
                2 => PointerButton::Secondary,
                1 => PointerButton::Middle,
                _ => PointerButton::Primary,
            };
            set_mods(r, mods(e.alt_key(), e.ctrl_key(), e.shift_key(), e.meta_key()));
            r.events.push(Event::PointerMoved(pos));
            r.events.push(Event::PointerButton { pos, button, pressed: true, modifiers: r.modifiers });
            e.prevent_default();
        });
        listen!(canvas, "pointerup", web_sys::PointerEvent, |r: &mut Runner, e: web_sys::PointerEvent| {
            let pos = Pos2::new(e.offset_x() as f32, e.offset_y() as f32);
            let button = match e.button() {
                2 => PointerButton::Secondary,
                1 => PointerButton::Middle,
                _ => PointerButton::Primary,
            };
            r.events.push(Event::PointerButton { pos, button, pressed: false, modifiers: r.modifiers });
            if e.pointer_type() == "touch" {
                r.events.push(Event::PointerGone);
            }
        });
        listen!(canvas, "pointerleave", web_sys::PointerEvent, |r: &mut Runner, e: web_sys::PointerEvent| {
            if e.pointer_type() == "mouse" {
                r.events.push(Event::PointerGone);
            }
        });
        listen!(canvas, "contextmenu", web_sys::MouseEvent, |_r: &mut Runner, e: web_sys::MouseEvent| {
            e.prevent_default();
        });
        listen!(canvas, "wheel", web_sys::WheelEvent, |r: &mut Runner, e: web_sys::WheelEvent| {
            e.prevent_default();
            set_mods(r, mods(e.alt_key(), e.ctrl_key(), e.shift_key(), e.meta_key()));
            if e.ctrl_key() {
                r.events.push(Event::Zoom((-e.delta_y() as f32 * 0.01).exp()));
            } else {
                let unit = match e.delta_mode() {
                    1 => egui::MouseWheelUnit::Line,
                    2 => egui::MouseWheelUnit::Page,
                    _ => egui::MouseWheelUnit::Point,
                };
                r.events.push(Event::MouseWheel {
                    unit,
                    delta: egui::vec2(-e.delta_x() as f32, -e.delta_y() as f32),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: r.modifiers,
                });
            }
        });
        let doc = window.document().ok_or("kein Dokument")?;
        listen!(doc, "keydown", web_sys::KeyboardEvent, |r: &mut Runner, e: web_sys::KeyboardEvent| {
            let m = mods(e.alt_key(), e.ctrl_key(), e.shift_key(), e.meta_key());
            set_mods(r, m);
            let k = e.key();
            let clipboard_combo = (e.meta_key() || e.ctrl_key()) && matches!(k.to_lowercase().as_str(), "c" | "v" | "x");
            if let Some(key) = key_from(&e) {
                r.events.push(Event::Key { key, physical_key: None, pressed: true, repeat: e.repeat(), modifiers: m });
            }
            if k.chars().count() == 1 && !e.ctrl_key() && !e.meta_key() {
                r.events.push(Event::Text(k.clone()));
            }
            if !clipboard_combo {
                e.prevent_default();
            }
        });
        listen!(doc, "keyup", web_sys::KeyboardEvent, |r: &mut Runner, e: web_sys::KeyboardEvent| {
            let m = mods(e.alt_key(), e.ctrl_key(), e.shift_key(), e.meta_key());
            set_mods(r, m);
            if let Some(key) = key_from(&e) {
                r.events.push(Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: m });
            }
        });
        listen!(doc, "paste", web_sys::ClipboardEvent, |r: &mut Runner, e: web_sys::ClipboardEvent| {
            if let Some(t) = e.clipboard_data().and_then(|d| d.get_data("text").ok()) {
                r.events.push(Event::Paste(t.replace("\r\n", "\n")));
            }
            e.prevent_default();
        });
        listen!(doc, "copy", web_sys::ClipboardEvent, |r: &mut Runner, _e: web_sys::ClipboardEvent| {
            r.events.push(Event::Copy);
        });
        listen!(doc, "cut", web_sys::ClipboardEvent, |r: &mut Runner, _e: web_sys::ClipboardEvent| {
            r.events.push(Event::Cut);
        });
        listen!(window, "resize", web_sys::Event, |_r: &mut Runner, _e: web_sys::Event| {});
        listen!(window, "beforeunload", web_sys::Event, |r: &mut Runner, _e: web_sys::Event| {
            eframe::App::save(&mut r.app, &mut LocalStore);
        });

        // repaint when egui asks from elsewhere (e.g. network callbacks)
        let wake = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        {
            let wake = wake.clone();
            runner.borrow().ctx.set_request_repaint_callback(move |_info| {
                wake.store(true, std::sync::atomic::Ordering::Relaxed);
            });
        }

        // animation loop
        let f: Rc<RefCell<Option<Closure<dyn FnMut()>>>> = Rc::new(RefCell::new(None));
        let g = f.clone();
        let r = runner.clone();
        *g.borrow_mut() = Some(Closure::new(move || {
            {
                let mut rr = r.borrow_mut();
                if wake.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    rr.repaint = true;
                }
                if rr.repaint || now() >= rr.next_at {
                    rr.frame();
                }
            }
            if let Some(w) = web_sys::window() {
                let _ = w.request_animation_frame(f.borrow().as_ref().unwrap().as_ref().unchecked_ref());
            }
        }));
        window.request_animation_frame(g.borrow().as_ref().unwrap().as_ref().unchecked_ref())?;
        Ok(())
    }
}
