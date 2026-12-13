// Exercise actual UI layouts without a compositor. RILL_PREVIEW enables CPU snapshots.
use bevy_egui::egui as e;
use std::collections::HashMap;
pub fn capture(name: &str, draw: impl FnMut(&e::Context)) {
    sized(name, 1440, 900, draw)
}
pub fn sized(name: &str, w: u32, h: u32, mut draw: impl FnMut(&e::Context)) {
    let ctx = e::Context::default();
    let mut textures = HashMap::<e::TextureId, e::ColorImage>::new();
    for frame in 0..4 {
        let mut o = ctx.run_ui(
            e::RawInput {
                screen_rect: Some(e::Rect::from_min_size(
                    e::Pos2::ZERO,
                    e::vec2(w as f32, h as f32),
                )),
                time: Some(frame as f64 * 0.3),
                ..Default::default()
            },
            |ui| draw(ui.ctx()),
        );
        for (id, updates) in o.textures_delta.set.drain() {
            for d in updates {
                let e::ImageData::Color(im) = d.image;
                if let Some([x, y]) = d.pos {
                    let dst = textures.get_mut(&id).unwrap();
                    for i in 0..im.height() {
                        let a = (i + y) * dst.width() + x;
                        dst.pixels[a..a + im.width()]
                            .copy_from_slice(&im.pixels[i * im.width()..(i + 1) * im.width()]);
                    }
                } else {
                    textures.insert(id, (*im).clone());
                }
            }
        }
        o.textures_delta.clear();
        if frame != 3 {
            continue;
        }
        let items = ctx.tessellate(o.shapes, o.pixels_per_point);
        assert!(!items.is_empty());
        let Some(dir) = std::env::var_os("RILL_PREVIEW").map(std::path::PathBuf::from) else {
            return;
        };
        let mut img = image::open(dir.join(format!("{name}-background.png")))
            .map(|i| i.to_rgba8())
            .unwrap_or_else(|_| image::RgbaImage::from_pixel(w, h, image::Rgba([22, 24, 27, 255])));
        for item in items {
            let e::epaint::Primitive::Mesh(m) = item.primitive else {
                continue;
            };
            let tex = &textures[&m.texture_id];
            for t in m.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|i| m.vertices[t[i] as usize]);
                let min = a
                    .pos
                    .min(b.pos)
                    .min(c.pos)
                    .max(item.clip_rect.min)
                    .max(e::Pos2::ZERO);
                let max = a
                    .pos
                    .max(b.pos)
                    .max(c.pos)
                    .min(item.clip_rect.max)
                    .min(e::pos2(w as f32, h as f32));
                let cross = |v: e::Vec2, w: e::Vec2| v.x * w.y - v.y * w.x;
                let u = b.pos - a.pos;
                let v = c.pos - a.pos;
                let det = cross(u, v);
                if det.abs() < 1e-6 {
                    continue;
                }
                for y in min.y as u32..max.y.ceil() as u32 {
                    for x in min.x as u32..max.x.ceil() as u32 {
                        let p = e::pos2(x as f32 + 0.5, y as f32 + 0.5) - a.pos;
                        let i = cross(p, v) / det;
                        let j = cross(u, p) / det;
                        if i < 0. || j < 0. || i + j > 1. {
                            continue;
                        }
                        let uv = a.uv + (b.uv - a.uv) * i + (c.uv - a.uv) * j;
                        let sample = |s: f32, n: usize| ((s * n as f32) as usize).min(n - 1);
                        let pixel = tex.pixels
                            [sample(uv.y, tex.height()) * tex.width() + sample(uv.x, tex.width())];
                        let col = |k: usize| {
                            (a.color[k] as f32 * (1. - i - j)
                                + b.color[k] as f32 * i
                                + c.color[k] as f32 * j)
                                * pixel[k] as f32
                                / 255.
                        };
                        let dst = img.get_pixel_mut(x, y);
                        let inv = 1. - col(3) / 255.;
                        for k in 0..3 {
                            dst[k] = (col(k) + dst[k] as f32 * inv).round() as u8;
                        }
                    }
                }
            }
        }
        img.save(dir.join(format!("{name}.png"))).unwrap();
    }
}
