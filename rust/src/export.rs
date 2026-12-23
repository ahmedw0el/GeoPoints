#![allow(dead_code)]
use crate::model::Pt;

fn dtxt(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .map(|c| if c.is_ascii() { c.to_string() } else { format!("\\U+{:04X}", c as u32) })
        .collect()
}

fn g(o: &mut String, c: i32, v: impl std::fmt::Display) {
    o.push_str(&format!("{c}\n{v}\n"));
}

pub fn dxf(pts: &[Pt]) -> String {
    let mut o = String::new();
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in pts {
        x0 = x0.min(p.e);
        x1 = x1.max(p.e);
        y0 = y0.min(p.n);
        y1 = y1.max(p.n);
    }
    let ext = (x1 - x0).max(y1 - y0);
    let h = if ext > 0.0 { ext / 150.0 } else { 1.0 };
    g(&mut o, 0, "SECTION");
    g(&mut o, 2, "HEADER");
    g(&mut o, 9, "$ACADVER");
    g(&mut o, 1, "AC1009");
    g(&mut o, 9, "$PDMODE");
    g(&mut o, 70, 35);
    g(&mut o, 9, "$PDSIZE");
    g(&mut o, 40, h);
    g(&mut o, 0, "ENDSEC");
    g(&mut o, 0, "SECTION");
    g(&mut o, 2, "TABLES");
    g(&mut o, 0, "TABLE");
    g(&mut o, 2, "LTYPE");
    g(&mut o, 70, 1);
    g(&mut o, 0, "LTYPE");
    g(&mut o, 2, "CONTINUOUS");
    g(&mut o, 70, 0);
    g(&mut o, 3, "Solid line");
    g(&mut o, 72, 65);
    g(&mut o, 73, 0);
    g(&mut o, 40, 0.0);
    g(&mut o, 0, "ENDTAB");
    g(&mut o, 0, "TABLE");
    g(&mut o, 2, "LAYER");
    g(&mut o, 70, 5);
    for (n, c) in [("PT_POINTS", 1), ("PT_NUM", 3), ("PT_DESC", 7), ("PT_ELEV", 5), ("PT_LINE", 2)] {
        g(&mut o, 0, "LAYER");
        g(&mut o, 2, n);
        g(&mut o, 70, 0);
        g(&mut o, 62, c);
        g(&mut o, 6, "CONTINUOUS");
    }
    g(&mut o, 0, "ENDTAB");
    g(&mut o, 0, "ENDSEC");
    g(&mut o, 0, "SECTION");
    g(&mut o, 2, "ENTITIES");
    for p in pts {
        g(&mut o, 0, "POINT");
        g(&mut o, 8, "PT_POINTS");
        g(&mut o, 10, p.e);
        g(&mut o, 20, p.n);
        g(&mut o, 30, p.z);
        g(&mut o, 0, "TEXT");
        g(&mut o, 8, "PT_NUM");
        g(&mut o, 10, p.e + h * 0.6);
        g(&mut o, 20, p.n + h * 0.6);
        g(&mut o, 30, 0.0);
        g(&mut o, 40, h);
        g(&mut o, 1, dtxt(&p.p));
        if !p.d.trim().is_empty() {
            g(&mut o, 0, "TEXT");
            g(&mut o, 8, "PT_DESC");
            g(&mut o, 10, p.e + h * 0.6);
            g(&mut o, 20, p.n - h * 1.6);
            g(&mut o, 30, 0.0);
            g(&mut o, 40, h);
            g(&mut o, 1, dtxt(&p.d));
        }
        if p.z != 0.0 {
            g(&mut o, 0, "TEXT");
            g(&mut o, 8, "PT_ELEV");
            g(&mut o, 10, p.e + h * 0.6);
            g(&mut o, 20, p.n - h * 3.2);
            g(&mut o, 30, 0.0);
            g(&mut o, 40, h);
            g(&mut o, 1, format!("{:.3}", p.z));
        }
    }
    if pts.len() > 1 {
        g(&mut o, 0, "POLYLINE");
        g(&mut o, 8, "PT_LINE");
        g(&mut o, 66, 1);
        g(&mut o, 10, 0.0);
        g(&mut o, 20, 0.0);
        g(&mut o, 30, 0.0);
        g(&mut o, 70, 0);
        for p in pts {
            g(&mut o, 0, "VERTEX");
            g(&mut o, 8, "PT_LINE");
            g(&mut o, 10, p.e);
            g(&mut o, 20, p.n);
            g(&mut o, 30, 0.0);
        }
        g(&mut o, 0, "SEQEND");
        g(&mut o, 8, "PT_LINE");
    }
    g(&mut o, 0, "ENDSEC");
    g(&mut o, 0, "EOF");
    o
}

pub fn penzd(pts: &[Pt]) -> String {
    let cl = |s: &str| s.replace([',', '\r', '\n'], " ");
    pts.iter()
        .map(|p| format!("{},{},{},{},{}\n", cl(&p.p), p.e, p.n, p.z, cl(&p.d)))
        .collect()
}


fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// `ll` holds (longitude, latitude) for each point.
pub fn csv(pts: &[Pt], ll: &[(f64, f64)]) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut o = String::from("Point,Latitude,Longitude,East,North,Z,Description\n");
    for (p, (lon, lat)) in pts.iter().zip(ll) {
        o.push_str(&format!("{},{lat:.8},{lon:.8},{},{},{},{}\n", q(&p.p), p.e, p.n, p.z, q(&p.d)));
    }
    o
}

pub fn kml(pts: &[Pt], ll: &[(f64, f64)]) -> String {
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<kml xmlns=\"http://www.opengis.net/kml/2.2\"><Document>\n");
    for (p, (lon, lat)) in pts.iter().zip(ll) {
        o.push_str(&format!("<Placemark><name>{}</name><description>{}</description><Point><coordinates>{lon:.8},{lat:.8},{}</coordinates></Point></Placemark>\n", xml(&p.p), xml(&p.d), p.z));
    }
    o + "</Document></kml>\n"
}

pub fn gpx(pts: &[Pt], ll: &[(f64, f64)]) -> String {
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gpx version=\"1.1\" creator=\"GeoPoints\" xmlns=\"http://www.topografix.com/GPX/1/1\">\n");
    for (p, (lon, lat)) in pts.iter().zip(ll) {
        o.push_str(&format!("<wpt lat=\"{lat:.8}\" lon=\"{lon:.8}\"><ele>{}</ele><name>{}</name><desc>{}</desc></wpt>\n", p.z, xml(&p.p), xml(&p.d)));
    }
    o + "</gpx>\n"
}
