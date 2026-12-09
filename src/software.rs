//! CPU renderer for egui, used for headless previews and tests. Draws egui's triangle
//! meshes into a pixel buffer.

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
