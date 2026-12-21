//! Open map tiles (OpenStreetMap, OpenTopoMap) drawn under the plan.
use eframe::egui::{self, pos2, Color32, Mesh, Painter, Pos2, Rect, Shape, TextureHandle};
use proj4rs::{transform::transform, Proj};
use std::{collections::HashMap, path::PathBuf, time::Duration};

pub const LAYERS: [&str; 3] = ["Off", "Street", "Topographic"];

#[derive(Default)]
pub struct Tiles {
    /// None marks a file that could not be decoded.
    tex: HashMap<PathBuf, Option<TextureHandle>>,
    asked: HashMap<PathBuf, f64>,
}

fn fetch(url: &str, path: &std::path::Path) {
    #[cfg(target_os = "android")]
    crate::android::fetch(url, &path.to_string_lossy());
    #[cfg(not(target_os = "android"))]
    {
        let (url, path) = (url.to_string(), path.to_path_buf());
        std::thread::spawn(move || {
            let part = path.with_extension("part");
            let mut c = std::process::Command::new("curl");
            c.args(["-sfL", "--max-time", "15", "-A", crate::AGENT, "-o"]).arg(&part).arg(url);
            #[cfg(windows)]
            std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
            if c.status().is_ok_and(|s| s.success()) {
                let _ = std::fs::rename(part, path);
            }
        });
    }
}

fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let n = info.color_type.samples();
    let px = buf[..info.buffer_size()]
        .chunks_exact(n)
        .map(|c| if n >= 3 { Color32::from_rgb(c[0], c[1], c[2]) } else { Color32::from_gray(c[0]) })
        .collect();
    Some(egui::ColorImage::new([info.width as usize, info.height as usize], px))
}

impl Tiles {
    fn get(&mut self, ctx: &egui::Context, layer: usize, z: u32, x: u32, y: u32) -> Option<egui::TextureId> {
        let dir = crate::cfg_path().with_file_name("geopoints-tiles").join(format!("{layer}/{z}/{x}"));
        let path = dir.join(format!("{y}.png"));
        if let Some(t) = self.tex.get(&path) {
            return t.as_ref().map(|t| t.id());
        }
        if let Ok(bytes) = std::fs::read(&path) {
            let t = decode(&bytes).map(|img| ctx.load_texture(path.to_string_lossy(), img, egui::TextureOptions::LINEAR));
            let id = t.as_ref().map(|t| t.id());
            self.tex.insert(path, t);
            return id;
        }
        // At most two downloads at a time (tile server policy); retry after 20 s.
        let now = ctx.input(|i| i.time);
        let busy = self.asked.iter().filter(|(p, t)| now - **t < 20.0 && !p.exists()).count();
        if busy < 2 && self.asked.get(&path).is_none_or(|t| now - t >= 20.0) && std::fs::create_dir_all(&dir).is_ok() {
            let host = if layer == 1 { "https://tile.openstreetmap.org" } else { "https://a.tile.opentopomap.org" };
            fetch(&format!("{host}/{z}/{x}/{y}.png"), &path);
            self.asked.insert(path, now);
        }
        ctx.request_repaint_after(Duration::from_millis(200));
        None
    }

    /// `src` is None when the plan is already in degrees. `to_screen` maps plan coordinates.
    pub fn draw(&mut self, painter: &Painter, rect: Rect, layer: usize, src: Option<&Proj>, wgs: &Proj, to_plan: impl Fn(Pos2) -> (f64, f64), to_screen: impl Fn(f64, f64) -> Pos2) {
        if self.tex.len() > 200 {
            self.tex.clear();
        }
        let geo = |p: Pos2| {
            let (e, n) = to_plan(p);
            match src {
                Some(s) => {
                    let mut q = (e, n);
                    transform(s, wgs, &mut q).ok()?;
                    Some((q.0.to_degrees(), q.1.to_degrees()))
                }
                None => Some((e, n)),
            }
        };
        let corners = [rect.left_top(), rect.right_top(), rect.left_bottom(), rect.right_bottom()];
        let Some(c) = corners.into_iter().map(geo).collect::<Option<Vec<_>>>() else { return };
        let (w, e) = c.iter().fold((180f64, -180f64), |a, p| (a.0.min(p.0), a.1.max(p.0)));
        let (s, n) = c.iter().fold((85f64, -85f64), |a, p| (a.0.min(p.1), a.1.max(p.1)));
        let (w, e, s, n) = (w.max(-180.0), e.min(179.999), s.max(-85.0), n.min(85.0));
        if w >= e || s >= n {
            return;
        }
        let max_z = if layer == 1 { 19 } else { 17 };
        let mut z = (360.0 * rect.width() as f64 * 1.5 / ((e - w) * 256.0)).log2().floor().clamp(0.0, max_z as f64) as u32;
        let tx = |lon: f64, z: u32| ((lon + 180.0) / 360.0 * (1u64 << z) as f64) as u32;
        let ty = |lat: f64, z: u32| ((1.0 - lat.to_radians().tan().asinh() / std::f64::consts::PI) / 2.0 * (1u64 << z) as f64) as u32;
        while z > 0 && (tx(e, z) - tx(w, z) + 1) * (ty(s, z) - ty(n, z) + 1) > 40 {
            z -= 1;
        }
        let count = (1u64 << z) as f64;
        for x in tx(w, z)..=tx(e, z) {
            for y in ty(n, z)..=ty(s, z) {
                let Some(id) = self.get(painter.ctx(), layer, z, x, y) else { continue };
                // A small mesh per tile follows the projection's curvature.
                const K: u32 = 4;
                let mut mesh = Mesh::with_texture(id);
                let mut ok = true;
                for j in 0..=K {
                    for i in 0..=K {
                        let (u, v) = (i as f64 / K as f64, j as f64 / K as f64);
                        let lon = (x as f64 + u) / count * 360.0 - 180.0;
                        let lat = (std::f64::consts::PI * (1.0 - 2.0 * (y as f64 + v) / count)).sinh().atan().to_degrees();
                        let plan = match src {
                            Some(p) => {
                                let mut q = (lon.to_radians(), lat.to_radians());
                                ok &= transform(wgs, p, &mut q).is_ok();
                                q
                            }
                            None => (lon, lat),
                        };
                        mesh.vertices.push(egui::epaint::Vertex { pos: to_screen(plan.0, plan.1), uv: pos2(u as f32, v as f32), color: Color32::WHITE });
                    }
                }
                for j in 0..K {
                    for i in 0..K {
                        let a = j * (K + 1) + i;
                        mesh.add_triangle(a, a + 1, a + K + 1);
                        mesh.add_triangle(a + 1, a + K + 2, a + K + 1);
                    }
                }
                if ok {
                    painter.add(Shape::mesh(mesh));
                }
            }
        }
    }
}
