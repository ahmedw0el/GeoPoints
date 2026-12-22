//! Minimal ASCII DXF reader for drawing a background under the points.
use std::collections::{BTreeMap, HashMap};

pub struct Item {
    pub layer: usize,
    /// AutoCAD colour index, already resolved from the layer.
    pub color: u8,
    /// A single vertex is a point entity.
    pub pts: Vec<(f64, f64)>,
    /// Text and its height in drawing units, placed at the first vertex.
    pub text: Option<(String, f64)>,
    pub bbox: (f64, f64, f64, f64),
}

pub struct Drawing {
    /// Name and visibility.
    pub layers: Vec<(String, bool)>,
    pub items: Vec<Item>,
    /// Entity types that were not drawn, with their counts.
    pub skipped: BTreeMap<String, usize>,
}

impl Drawing {
    /// (min e, max e, min n, max n) of the visible layers.
    pub fn bbox(&self) -> Option<(f64, f64, f64, f64)> {
        self.items.iter().filter(|i| self.layers[i.layer].1).map(|i| i.bbox).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1), a.2.min(b.2), a.3.max(b.3)))
    }
}

type Tags<'a> = [(i32, &'a str)];

fn num(t: &Tags, code: i32) -> Option<f64> {
    t.iter().find(|p| p.0 == code)?.1.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn string<'a>(t: &Tags<'a>, code: i32) -> Option<&'a str> {
    t.iter().find(|p| p.0 == code).map(|p| p.1)
}

fn xy(t: &Tags, x: i32) -> Option<(f64, f64)> {
    Some((num(t, x)?, num(t, x + 10)?))
}

fn arc(c: (f64, f64), r: f64, from: f64, sweep: f64) -> Vec<(f64, f64)> {
    let n = ((sweep.abs() / std::f64::consts::TAU * 72.0).ceil() as usize).max(2);
    (0..=n).map(|i| {
        let a = from + sweep * i as f64 / n as f64;
        (c.0 + r * a.cos(), c.1 + r * a.sin())
    }).collect()
}

/// Polyline vertices with bulges (tan of a quarter of the arc angle) to a plain path.
fn path(v: &[((f64, f64), f64)], closed: bool) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = v.first().map(|p| p.0).into_iter().collect();
    let segments = if closed { v.len() } else { v.len().saturating_sub(1) };
    for i in 0..segments {
        let ((a, bulge), b) = (v[i], v[(i + 1) % v.len()].0);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        if bulge.abs() > 1e-9 && (dx != 0.0 || dy != 0.0) {
            let k = (1.0 - bulge * bulge) / (4.0 * bulge);
            let c = ((a.0 + b.0) / 2.0 - dy * k, (a.1 + b.1) / 2.0 + dx * k);
            let pts = arc(c, (a.0 - c.0).hypot(a.1 - c.1), (a.1 - c.1).atan2(a.0 - c.0), 4.0 * bulge.atan());
            out.extend_from_slice(&pts[1..pts.len() - 1]);
        }
        out.push(b);
    }
    out
}

/// Drops MTEXT formatting codes.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut c = s.chars();
    while let Some(x) = c.next() {
        match x {
            '{' | '}' => {}
            '\\' => match c.next() {
                Some('P') => out.push(' '),
                Some(e @ ('\\' | '{' | '}')) => out.push(e),
                Some('L' | 'l' | 'O' | 'o' | 'K' | 'k') | None => {}
                Some(_) => {
                    c.by_ref().find(|&y| y == ';');
                }
            },
            _ => out.push(x),
        }
    }
    out.replace("%%d", "\u{b0}").replace("%%p", "\u{b1}").replace("%%c", "\u{2300}")
}

struct Builder {
    d: Drawing,
    ids: HashMap<String, usize>,
    colors: HashMap<String, u8>,
}

impl Builder {
    fn add(&mut self, head: &Tags, mut pts: Vec<(f64, f64)>, text: Option<(String, f64)>) {
        // Entities mirrored by a downward extrusion direction.
        if num(head, 230).is_some_and(|z| z < 0.0) {
            pts.iter_mut().for_each(|p| p.0 = -p.0);
        }
        let Some(&first) = pts.first() else { return };
        let bbox = pts.iter().fold((first.0, first.0, first.1, first.1), |b, p| (b.0.min(p.0), b.1.max(p.0), b.2.min(p.1), b.3.max(p.1)));
        let name = string(head, 8).unwrap_or("0");
        let layer = *self.ids.entry(name.to_string()).or_insert_with(|| {
            self.d.layers.push((name.to_string(), true));
            self.d.layers.len() - 1
        });
        let color = match num(head, 62) {
            Some(c) if (1.0..=255.0).contains(&c) => c as u8,
            _ => self.colors.get(name).copied().unwrap_or(7),
        };
        self.d.items.push(Item { layer, color, pts, text, bbox });
    }
}

pub fn parse(bytes: &[u8]) -> Result<Drawing, String> {
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return Err("Binary DXF is not supported. Save it as ASCII DXF.".into());
    }
    let text = crate::text::decode(bytes);
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    let mut tags = Vec::new();
    while let (Some(c), Some(v)) = (lines.next(), lines.next()) {
        let Ok(code) = c.trim().parse::<i32>() else { return Err("This is not a readable DXF file".into()) };
        tags.push((code, v.trim()));
    }
    let mut b = Builder { d: Drawing { layers: Vec::new(), items: Vec::new(), skipped: BTreeMap::new() }, ids: HashMap::new(), colors: HashMap::new() };
    // Each record starts with a code 0 tag.
    let starts: Vec<usize> = (0..tags.len()).filter(|&i| tags[i].0 == 0).collect();
    let mut section = "";
    // An open old-style POLYLINE: its tags, vertices and whether it is closed.
    let mut poly: Option<(usize, usize, Vec<((f64, f64), f64)>, bool)> = None;
    for (k, &i) in starts.iter().enumerate() {
        let end = starts.get(k + 1).copied().unwrap_or(tags.len());
        let (kind, t) = (tags[i].1, &tags[i + 1..end]);
        match kind {
            "SECTION" => section = string(t, 2).unwrap_or(""),
            "ENDSEC" => section = "",
            "LAYER" if section == "TABLES" => {
                if let (Some(n), Some(c)) = (string(t, 2), num(t, 62)) {
                    // A negative colour only means the layer is switched off.
                    b.colors.insert(n.to_string(), c.abs().clamp(1.0, 255.0) as u8);
                }
            }
            _ if section != "ENTITIES" || num(t, 67) == Some(1.0) => {}
            "LINE" => {
                if let (Some(a), Some(z)) = (xy(t, 10), xy(t, 11)) {
                    // LINE ends are world coordinates, so extrusion does not apply.
                    let head: Vec<_> = t.iter().copied().filter(|p| p.0 != 230).collect();
                    b.add(&head, vec![a, z], None);
                }
            }
            "POINT" => b.add(t, xy(t, 10).into_iter().collect(), None),
            "CIRCLE" | "ARC" => {
                if let (Some(c), Some(r)) = (xy(t, 10), num(t, 40)) {
                    let (from, mut sweep) = (num(t, 50).unwrap_or(0.0), 360.0);
                    if kind == "ARC" {
                        sweep = (num(t, 51).unwrap_or(360.0) - from).rem_euclid(360.0);
                    }
                    let from = if kind == "ARC" { from } else { 0.0 };
                    b.add(t, arc(c, r, from.to_radians(), sweep.to_radians()), None);
                }
            }
            "LWPOLYLINE" => {
                let mut v: Vec<((f64, f64), f64)> = Vec::new();
                for &(code, val) in t {
                    let Ok(n) = val.parse::<f64>() else { continue };
                    match (code, v.last_mut()) {
                        (10, _) => v.push(((n, 0.0), 0.0)),
                        (20, Some(p)) => p.0 .1 = n,
                        (42, Some(p)) => p.1 = n,
                        _ => {}
                    }
                }
                b.add(t, path(&v, num(t, 70).unwrap_or(0.0) as i64 & 1 != 0), None);
            }
            "POLYLINE" => {
                let flags = num(t, 70).unwrap_or(0.0) as i64;
                // Meshes are not outlines.
                if flags & (16 | 64) != 0 {
                    *b.d.skipped.entry("MESH".into()).or_default() += 1;
                } else {
                    poly = Some((i + 1, end, Vec::new(), flags & 1 != 0));
                }
            }
            "VERTEX" => {
                if let (Some(p), Some(q)) = (poly.as_mut(), xy(t, 10)) {
                    p.2.push((q, num(t, 42).unwrap_or(0.0)));
                }
            }
            "SEQEND" => {
                if let Some((from, to, v, closed)) = poly.take() {
                    b.add(&tags[from..to], path(&v, closed), None);
                }
            }
            "TEXT" | "MTEXT" => {
                if let Some(at) = xy(t, 10) {
                    let s: String = t.iter().filter(|p| p.0 == 3).chain(t.iter().filter(|p| p.0 == 1)).map(|p| p.1).collect();
                    b.add(t, vec![at], Some((plain(&s), num(t, 40).unwrap_or(1.0))));
                }
            }
            other => *b.d.skipped.entry(other.to_string()).or_default() += 1,
        }
    }
    if b.d.items.is_empty() {
        return Err("No drawable lines, arcs, points or text in this DXF".into());
    }
    Ok(b.d)
}

/// RGB for an AutoCAD colour index; 7 (black or white) is left to the caller.
pub fn aci(c: u8) -> Option<(u8, u8, u8)> {
    Some(match c {
        1 => (255, 0, 0),
        2 => (255, 255, 0),
        3 => (0, 255, 0),
        4 => (0, 255, 255),
        5 => (0, 0, 255),
        6 => (255, 0, 255),
        7 => return None,
        8 => (128, 128, 128),
        9 => (192, 192, 192),
        250..=255 => {
            let g = 60 + (c - 250) * 35;
            (g, g, g)
        }
        _ => {
            // Indices 10..249 step through the hues in tens, darkening within each ten.
            let h = ((c.saturating_sub(10)) / 10) as f32 / 4.0;
            let v = [255.0, 165.0, 127.0, 76.0, 38.0][((c % 10) / 2) as usize];
            let low = if c % 2 == 1 { v / 2.0 } else { 0.0 };
            let f = |n: f32| {
                let k = (n + h) % 6.0;
                (v - (v - low) * k.min(4.0 - k).clamp(0.0, 1.0)) as u8
            };
            (f(5.0), f(3.0), f(1.0))
        }
    })
}
