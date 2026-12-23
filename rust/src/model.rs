use proj4rs::{transform::transform, Proj};

pub struct Pt {
    pub p: String,
    pub e: f64,
    pub n: f64,
    pub z: f64,
    pub d: String,
}

pub struct Data {
    pub name: String,
    pub pts: Vec<Pt>,
    pub skipped: usize,
    pub geo: bool,
    /// Columns are P,N,E (otherwise P,E,N).
    pub north_first: bool,
    /// The column order came from the file's header row.
    pub from_header: bool,
    pub bbox: (f64, f64, f64, f64),
}

/// Column order for files without a header row.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Order {
    Auto,
    Penzd,
    Pnezd,
}

/// (coordinates, skipped lines, degrees, north first, taken from header)
type Parsed = (Vec<Pt>, usize, bool, bool, bool);

/// True when the values can only be read as P,N,E. When in doubt the answer is false (P,E,N).
fn detect_north_first<'a>(lines: impl Iterator<Item = &'a str>) -> bool {
    let (mut big, mut lat, mut rows) = (true, true, 0);
    for line in lines {
        let c = split_n(line, delim(line), 4);
        let (Some(a), Some(b)) = (c.get(1).and_then(|v| num(v)), c.get(2).and_then(|v| num(v))) else { continue };
        rows += 1;
        // Projected grids such as UTM: only a northing reaches a million.
        big &= a.abs() >= 1e6 && b.abs() < 1e6;
        // Degrees: only a longitude goes past 90.
        lat &= a.abs() <= 90.0 && b.abs() > 90.0 && b.abs() <= 180.0;
    }
    rows > 0 && (big || lat)
}

pub const CRS_LIST: &[(&str, &str)] = &[
    ("auto", "Auto (WGS84 degrees)"),
    ("EPSG:4326", "WGS84 (EPSG:4326)"),
    ("EPSG:32635", "WGS84 / UTM 35N"),
    ("EPSG:32636", "WGS84 / UTM 36N"),
    ("EPSG:32637", "WGS84 / UTM 37N"),
    ("EPSG:22992", "Egypt 1907 / Red Belt"),
    ("EPSG:22991", "Egypt 1907 / Blue Belt"),
    ("EPSG:22993", "Egypt 1907 / Purple Belt"),
    ("EPSG:22994", "Egypt 1907 / Extended Purple Belt"),
    ("custom", "Custom (EPSG code or PROJ string)"),
];

pub fn wgs84() -> Proj {
    Proj::from_proj_string("+proj=longlat +datum=WGS84 +no_defs").unwrap()
}

fn egypt(lon0: u32, x0: u32, y0: u32) -> String {
    format!("+proj=tmerc +lat_0=30 +lon_0={lon0} +k=1 +x_0={x0} +y_0={y0} +ellps=helmert +towgs84=-130,110,-13,0,0,0,0 +units=m +no_defs")
}

/// None = coordinates are already WGS84 degrees.
pub fn proj_for(crs: &str) -> Result<Option<Proj>, String> {
    let c = crs.trim();
    if c.eq_ignore_ascii_case("auto") || c.eq_ignore_ascii_case("EPSG:4326") || c == "4326" {
        return Ok(None);
    }
    let s = if c.starts_with('+') {
        c.to_string()
    } else {
        let code: u32 = c
            .to_ascii_uppercase()
            .trim_start_matches("EPSG:")
            .parse()
            .map_err(|_| format!("'{c}' is not an EPSG code or PROJ string"))?;
        match code {
            32601..=32660 => format!("+proj=utm +zone={} +datum=WGS84 +units=m +no_defs", code - 32600),
            32701..=32760 => format!("+proj=utm +zone={} +south +datum=WGS84 +units=m +no_defs", code - 32700),
            22991 => egypt(35, 300000, 1100000),
            22992 => egypt(31, 615000, 810000),
            22993 => egypt(27, 700000, 200000),
            22994 => egypt(27, 700000, 1200000),
            3857 => "+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=0 +x_0=0 +y_0=0 +k=1 +units=m +nadgrids=@null +no_defs".into(),
            _ => return Err(format!("EPSG:{code} is not built in. Use UTM (326xx/327xx), Egypt belts, 3857, or paste a PROJ string starting with +proj")),
        }
    };
    Proj::from_proj_string(&s).map(Some).map_err(|e| e.to_string())
}

/// Returns (lon, lat) in degrees.
pub fn to_wgs84(src: Option<&Proj>, wgs: &Proj, geo: bool, e: f64, n: f64) -> Option<(f64, f64)> {
    match src {
        Some(s) if !geo => {
            let mut p = (e, n);
            transform(s, wgs, &mut p).ok()?;
            Some((p.0.to_degrees(), p.1.to_degrees()))
        }
        _ if e.abs() <= 180.0 && n.abs() <= 90.0 => Some((e, n)),
        _ => None,
    }
}

/// Plan coordinates (e, n) of a WGS84 position.
pub fn from_wgs84(src: Option<&Proj>, wgs: &Proj, geo: bool, lat: f64, lon: f64) -> Option<(f64, f64)> {
    match src {
        Some(s) if !geo => {
            let mut p = (lon.to_radians(), lat.to_radians());
            transform(wgs, s, &mut p).ok()?;
            Some(p)
        }
        _ => Some((lon, lat)),
    }
}

/// One angle in decimal degrees (30.5), DMM (30 30.0 N) or DMS (30°30'00"N).
pub fn angle(s: &str) -> Option<f64> {
    let t = s.trim().to_ascii_uppercase();
    let west = t.contains('S') || t.contains('W');
    let clean: String = t.chars().map(|c| if c.is_ascii_digit() || c == '.' || c == '-' { c } else { ' ' }).collect();
    let v: Vec<f64> = clean.split_whitespace().map(|x| x.parse().ok()).collect::<Option<_>>()?;
    if v.is_empty() || v.len() > 3 || v[1..].iter().any(|x| !(0.0..60.0).contains(x)) {
        return None;
    }
    let mag = v[0].abs() + v.get(1).unwrap_or(&0.0) / 60.0 + v.get(2).unwrap_or(&0.0) / 3600.0;
    Some(if west || t.starts_with('-') { -mag } else { mag })
}

pub enum Typed {
    Degrees { lat: f64, lon: f64, note: String },
    Grid { e: f64, n: f64, note: String },
}

/// "latitude, longitude, note" or, for values beyond degrees, "east, north, note".
pub fn typed(s: &str) -> Option<Typed> {
    let mut it = s.splitn(3, [',', ';']);
    let (a, b) = (it.next()?, it.next()?);
    let note = it.next().unwrap_or("").trim().to_string();
    let (x, y) = (angle(a)?, angle(b)?);
    if x.abs() > 180.0 || y.abs() > 180.0 {
        return Some(Typed::Grid { e: x, n: y, note });
    }
    // Hemisphere letters settle the order when longitude is typed first.
    let swapped = a.to_ascii_uppercase().contains(['E', 'W']) && b.to_ascii_uppercase().contains(['N', 'S']);
    let (lat, lon) = if swapped { (y, x) } else { (x, y) };
    (lat.abs() <= 90.0).then_some(Typed::Degrees { lat, lon, note })
}

fn attr(s: &str, name: &str) -> Option<f64> {
    let i = s.find(&format!("{name}="))? + name.len() + 1;
    let q = s[i..].chars().next()?;
    let rest = &s[i + 1..];
    num(&rest[..rest.find(q)?])
}

/// Waypoints, route points and track points.
fn parse_gpx(s: &str) -> Parsed {
    let (mut out, mut skip) = (Vec::new(), 0);
    for kind in ["wpt", "rtept", "trkpt"] {
        for chunk in s.split(&format!("<{kind}")).skip(1) {
            let Some(end) = chunk.find('>') else { continue };
            let head = &chunk[..end];
            let body = if head.ends_with('/') { "" } else { chunk[end + 1..].split(&format!("</{kind}>")).next().unwrap_or("") };
            match (attr(head, "lon"), attr(head, "lat")) {
                (Some(e), Some(n)) => out.push(Pt {
                    p: tag(body, "name").map(clean).unwrap_or_else(|| (out.len() + 1).to_string()),
                    e,
                    n,
                    z: tag(body, "ele").and_then(num).unwrap_or(0.0),
                    d: tag(body, "desc").map(clean).unwrap_or_default(),
                }),
                _ => skip += 1,
            }
        }
    }
    (out, skip, true, false, true)
}

pub fn bounds(pts: &[Pt]) -> (f64, f64, f64, f64) {
    if pts.is_empty() {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let mut b = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in pts {
        b.0 = b.0.min(p.e);
        b.1 = b.1.max(p.e);
        b.2 = b.2.min(p.n);
        b.3 = b.3.max(p.n);
    }
    b
}

/// The text file that field points are saved to; `load` reads it back.
pub fn to_text(d: &Data) -> String {
    let safe = |s: &str| s.replace([',', '\n', '\r'], ";");
    let mut out = String::from(if d.geo { "P,Lon,Lat,Z,D\n" } else { "P,E,N,Z,D\n" });
    for p in &d.pts {
        out.push_str(&format!("{},{},{},{},{}\n", safe(&p.p), p.e, p.n, p.z, safe(&p.d)));
    }
    out
}

fn num(s: &str) -> Option<f64> {
    s.trim().parse().ok()
}

fn delim(line: &str) -> Option<char> {
    [',', ';', '\t'].into_iter().find(|d| line.contains(*d))
}

fn split_n(line: &str, dl: Option<char>, n: usize) -> Vec<&str> {
    if let Some(d) = dl {
        return line.splitn(n, d).map(|s| s.trim().trim_matches('"')).collect();
    }
    let mut out = Vec::new();
    let mut rest = line;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        if out.len() + 1 >= n {
            out.push(rest.trim_end());
            break;
        }
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        out.push(&rest[..end]);
        rest = &rest[end..];
    }
    out
}

fn find(h: &[&str], keys: &[&str]) -> Option<usize> {
    // "Northing (m)" and "E[m]" count as "Northing" and "E".
    h.iter().position(|c| {
        let c = c.split(['(', '[']).next().unwrap_or("").trim();
        keys.iter().any(|k| c.eq_ignore_ascii_case(k))
    })
}

fn parse_text(s: &str, order: Order) -> Parsed {
    let mut out = Vec::with_capacity(s.len() / 30);
    let mut skip = 0;
    let (mut ip, mut ie, mut inn) = (Some(0usize), 1usize, 2usize);
    let (mut iz, mut id) = (None::<usize>, None::<usize>);
    let (mut hdr, mut geo, mut first) = (false, false, true);
    let mut from_header = false;
    let rows = || s.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    let north_first = match order {
        Order::Auto => detect_north_first(rows()),
        o => o == Order::Pnezd,
    };
    if north_first {
        (ie, inn) = (2, 1);
    }
    for line in rows() {
        let dl = delim(line);
        if first {
            first = false;
            let h = split_n(line, dl, usize::MAX);
            if h.iter().all(|c| num(c).is_none()) {
                hdr = true;
                ip = find(&h, &["p", "point", "id", "name", "no", "pt", "number"]);
                let east = find(&h, &["e", "east", "easting", "x", "lon", "lng", "long", "longitude"]);
                let north = find(&h, &["n", "north", "northing", "y", "lat", "latitude"]);
                from_header = east.is_some() || north.is_some();
                // If the header names only one of the two, the other is the remaining coordinate column.
                let other = |i: usize| if i == 1 { 2 } else { 1 };
                (ie, inn) = match (east, north) {
                    (Some(e), Some(n)) => (e, n),
                    (Some(e), None) => (e, other(e)),
                    (None, Some(n)) => (other(n), n),
                    (None, None) => (ie, inn),
                };
                iz = find(&h, &["z", "elev", "elevation", "h", "height", "alt"]);
                id = find(&h, &["d", "desc", "description", "code", "note", "notes"]);
                geo = h.get(ie).map_or(false, |c| ["lon", "lng", "long", "longitude"].iter().any(|k| c.eq_ignore_ascii_case(k)));
                continue;
            }
        }
        let (c, z, d);
        if hdr {
            c = split_n(line, dl, usize::MAX);
            z = iz.and_then(|i| c.get(i)).and_then(|v| num(v)).unwrap_or(0.0);
            d = id.and_then(|i| c.get(i)).copied().unwrap_or("");
        } else {
            c = split_n(line, dl, 5);
            match c.get(3).and_then(|v| num(v)) {
                Some(v) => {
                    z = v;
                    d = c.get(4).copied().unwrap_or("");
                }
                None => {
                    z = 0.0;
                    d = if c.len() > 3 { split_n(line, dl, 4).get(3).copied().unwrap_or("") } else { "" };
                }
            }
        }
        match (c.get(ie).and_then(|v| num(v)), c.get(inn).and_then(|v| num(v))) {
            (Some(e), Some(n)) => out.push(Pt {
                p: ip.and_then(|i| c.get(i)).map_or_else(|| (out.len() + 1).to_string(), |v| v.to_string()),
                e,
                n,
                z,
                d: d.to_string(),
            }),
            _ => skip += 1,
        }
    }
    let north_first = if from_header { inn < ie } else { north_first };
    (out, skip, geo, north_first, from_header)
}

fn tag<'a>(s: &'a str, t: &str) -> Option<&'a str> {
    let open = format!("<{t}>");
    let i = s.find(&open)? + open.len();
    let j = s[i..].find(&format!("</{t}>"))? + i;
    Some(&s[i..j])
}

fn clean(s: &str) -> String {
    s.trim()
        .replace("<![CDATA[", "")
        .replace("]]>", "")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
        .trim()
        .to_string()
}

fn parse_kml(s: &str) -> Parsed {
    let (mut out, mut skip) = (Vec::new(), 0);
    for pm in s.split("<Placemark").skip(1) {
        let pm = pm.split("</Placemark>").next().unwrap_or("");
        let name = tag(pm, "name").map(clean).unwrap_or_default();
        let desc = tag(pm, "description").map(clean).unwrap_or_default();
        let co = tag(pm, "coordinates").unwrap_or("");
        let n = co.split_whitespace().count();
        for (i, c) in co.split_whitespace().enumerate() {
            let mut it = c.split(',');
            match (it.next().and_then(num), it.next().and_then(num)) {
                (Some(e), Some(nn)) => out.push(Pt {
                    p: if n > 1 { format!("{name}-{}", i + 1) } else { name.clone() },
                    e,
                    n: nn,
                    z: it.next().and_then(num).unwrap_or(0.0),
                    d: desc.clone(),
                }),
                _ => skip += 1,
            }
        }
    }
    (out, skip, true, false, true)
}

pub fn load(name: &str, bytes: &[u8], order: Order) -> Result<Data, String> {
    let text = crate::text::decode(bytes);
    let text = text.trim_start_matches('\u{feff}');
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let (pts, skipped, geo, north_first, from_header) = match ext.as_str() {
        "kml" => parse_kml(text),
        "gpx" => parse_gpx(text),
        _ => parse_text(text, order),
    };
    if pts.is_empty() {
        return Err("No points found in this file".into());
    }
    let b = bounds(&pts);
    Ok(Data { name: name.to_string(), pts, skipped, geo, north_first, from_header, bbox: b })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn angles() {
        assert!((angle("30°30'36\"N").unwrap() - 30.51).abs() < 1e-9);
        assert!((angle("31 15.0 W").unwrap() + 31.25).abs() < 1e-9);
        assert_eq!(angle("-2.17403"), Some(-2.17403));
        assert!(angle("30 75").is_none());
        assert!(matches!(typed("41.40338, 2.17403, a,b"), Some(Typed::Degrees { lat, .. }) if lat == 41.40338));
        assert!(matches!(typed("31.2 E, 30.1 N"), Some(Typed::Degrees { lat, .. }) if lat == 30.1));
        assert!(matches!(typed("634351.5, 816019"), Some(Typed::Grid { .. })));
        assert!(typed("hello, 2").is_none());
    }
    #[test]
    fn gpx_and_saved_text() {
        let mut d = load("a.gpx", b"<gpx><wpt lat=\"30\" lon=\"31\"><ele>5</ele><name>A</name></wpt><trk><trkseg><trkpt lon='31.5' lat='30.5'/></trkseg></trk></gpx>", Order::Auto).unwrap();
        assert_eq!((d.pts.len(), d.pts[0].e, d.pts[0].z, d.pts[1].n), (2, 31.0, 5.0, 30.5));
        d.pts[0].d = "x, y".into();
        let back = load("f.txt", to_text(&d).as_bytes(), Order::Auto).unwrap();
        assert!(back.geo);
        assert_eq!((back.pts[0].e, back.pts[0].n, back.pts[0].d.as_str()), (31.0, 30.0, "x; y"));
    }
    #[test]
    fn penzd() {
        let d = load("a.txt", b"1,634351.571,816019.198,18.226,AS,x\n", Order::Auto).unwrap();
        let p = &d.pts[0];
        assert_eq!((p.p.as_str(), p.e, p.n, p.z, p.d.as_str()), ("1", 634351.571, 816019.198, 18.226, "AS,x"));
    }
    #[test]
    fn pend_and_ws() {
        let d = load("a.txt", b"1,10,20,Great Pyramid\n2 11 21 Sphinx head\n3 12 22 5.5 desc here", Order::Auto).unwrap();
        assert_eq!((d.pts[0].e, d.pts[0].z, d.pts[0].d.as_str()), (10.0, 0.0, "Great Pyramid"));
        assert_eq!((d.pts[1].n, d.pts[1].d.as_str()), (21.0, "Sphinx head"));
        assert_eq!((d.pts[2].z, d.pts[2].d.as_str()), (5.5, "desc here"));
    }
    #[test]
    fn header() {
        let d = load("a.csv", b"P,N,E,Z,D\n1,200,100,5,abc", Order::Auto).unwrap();
        assert_eq!((d.pts[0].e, d.pts[0].n, d.pts[0].z, d.pts[0].d.as_str()), (100.0, 200.0, 5.0, "abc"));
    }
    #[test]
    fn kml() {
        let d = load("a.kml", b"<kml><Placemark><name>A</name><description><![CDATA[hi]]></description><Point><coordinates>31.1,29.9,10</coordinates></Point></Placemark></kml>", Order::Auto).unwrap();
        assert_eq!((d.pts[0].p.as_str(), d.pts[0].e, d.pts[0].n, d.pts[0].z, d.pts[0].d.as_str()), ("A", 31.1, 29.9, 10.0, "hi"));
    }
    #[test]
    fn utm_roundtrip_egypt() {
        let w = wgs84();
        let s = proj_for("EPSG:32636").unwrap();
        let (lon, lat) = to_wgs84(s.as_ref(), &w, false, 320140.0, 3318000.0).unwrap();
        assert!((lon - 31.13).abs() < 0.05 && (lat - 29.98).abs() < 0.05, "{lon} {lat}");
        assert!(proj_for("EPSG:22992").unwrap().is_some());
    }
    #[test]
    fn pnezd() {
        let txt = b"1,816019.198,634351.571,18.226,AS\n";
        // Egypt belt values look alike, so the chosen order decides.
        let d = load("a.txt", txt, Order::Pnezd).unwrap();
        assert_eq!((d.pts[0].e, d.pts[0].n, d.north_first), (634351.571, 816019.198, true));
        let d = load("a.txt", txt, Order::Auto).unwrap();
        assert!(!d.north_first);
    }
    #[test]
    fn auto_order() {
        let utm = load("a.txt", b"1,3318000,320140,5\n2 3318010 320150 6", Order::Auto).unwrap();
        assert_eq!((utm.pts[0].e, utm.pts[0].n), (320140.0, 3318000.0));
        let utm = load("a.txt", b"1,320140,3318000,5", Order::Auto).unwrap();
        assert_eq!((utm.pts[0].e, utm.pts[0].n), (320140.0, 3318000.0));
        let deg = load("a.txt", b"1,29.9,131.1", Order::Auto).unwrap();
        assert_eq!((deg.pts[0].e, deg.pts[0].n), (131.1, 29.9));
    }
    #[test]
    fn header_beats_choice() {
        let d = load("a.csv", b"P,Northing (m),Easting (m),Z\n1,200,100,5", Order::Penzd).unwrap();
        assert_eq!((d.pts[0].e, d.pts[0].n, d.from_header, d.north_first), (100.0, 200.0, true, true));
    }
}
