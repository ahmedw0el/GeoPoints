#![allow(deprecated)]
use crate::{icons, model::*, BACK, CTX, HOME, INBOX};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Context, FontFamily, FontId, Frame, Id, Layout, Margin, Pos2, Rect, RichText,
    Sense, Shape, Stroke, StrokeKind, Ui,
};
use proj4rs::Proj;
use std::sync::{atomic::Ordering, Arc};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Plan,
    Settings,
    About,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Pan,
    Win,
}

#[derive(Clone, Copy)]
struct Pal {
    canvas: Color32,
    bg: Color32,
    panel: Color32,
    card: Color32,
    line: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    accent2: Color32,
    on: Color32,
    grid: Color32,
    major: Color32,
}

fn pal(dark: bool) -> Pal {
    let c = Color32::from_rgb;
    let a = Color32::from_rgba_unmultiplied;
    if dark {
        Pal { canvas: c(11, 18, 32), bg: c(11, 18, 32), panel: c(17, 24, 39), card: c(21, 30, 48), line: c(36, 48, 68), text: c(229, 231, 235), muted: c(148, 163, 184), accent: c(249, 115, 22), accent2: c(56, 189, 248), on: Color32::WHITE, grid: a(148, 163, 184, 34), major: a(148, 163, 184, 77) }
    } else {
        Pal { canvas: c(248, 250, 252), bg: c(241, 245, 249), panel: c(255, 255, 255), card: c(255, 255, 255), line: c(226, 232, 240), text: c(15, 23, 42), muted: c(100, 116, 139), accent: c(234, 88, 12), accent2: c(3, 105, 161), on: Color32::WHITE, grid: a(71, 85, 105, 36), major: a(71, 85, 105, 82) }
    }
}

fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

fn setup_fonts(ctx: &Context) {
    let mut f = egui::FontDefinitions::default();
    f.font_data.clear();
    f.families.clear();
    f.font_data.insert("ps".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/PublicSans-Regular.ttf"))));
    f.font_data.insert("psb".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/PublicSans-SemiBold.ttf"))));
    f.families.insert(FontFamily::Proportional, vec!["ps".into()]);
    f.families.insert(FontFamily::Monospace, vec!["ps".into()]);
    f.families.insert(bold(), vec!["psb".into()]);
    ctx.set_fonts(f);
    if cfg!(target_os = "android") {
        ctx.tessellation_options_mut(|t| t.feathering = false);
    }
    ctx.global_style_mut(|s| {
        use egui::TextStyle::*;
        s.text_styles.insert(Body, FontId::new(15.0, FontFamily::Proportional));
        s.text_styles.insert(Button, FontId::new(15.0, FontFamily::Proportional));
        s.text_styles.insert(Small, FontId::new(12.5, FontFamily::Proportional));
        s.text_styles.insert(Monospace, FontId::new(13.0, FontFamily::Proportional));
        s.text_styles.insert(Heading, FontId::new(22.0, bold()));
        s.spacing.interact_size.y = 34.0;
        s.spacing.item_spacing = vec2(8.0, 8.0);
    });
}

fn apply_theme(ctx: &Context, dark: bool) {
    let p = pal(dark);
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.bg;
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = p.accent;
    v.hyperlink_color = p.accent2;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    v.widgets.inactive.bg_fill = p.card;
    v.widgets.inactive.weak_bg_fill = p.card;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.line);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive] {
        w.corner_radius = 10.0.into();
    }
    ctx.set_visuals(v);
}

fn icon(pt: &egui::Painter, name: &str, r: Rect, col: Color32) {
    if let Some((_, ls)) = icons::ICONS.iter().find(|(n, _)| *n == name) {
        let s = r.width().min(r.height()) / 24.0;
        let o = r.center() - vec2(12.0 * s, 12.0 * s);
        let st = Stroke::new((1.5 * s).max(1.1), col);
        for l in ls.iter() {
            pt.add(Shape::line(l.chunks_exact(2).map(|c| pos2(o.x + c[0] * s, o.y + c[1] * s)).collect(), st));
        }
    }
}

fn icon_btn(ui: &mut Ui, name: &str, size: f32, active: bool, p: Pal) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if ui.is_rect_visible(r) {
        if active || resp.hovered() {
            ui.painter().rect_filled(r, 9.0, if active { p.accent } else { p.bg });
        }
        icon(ui.painter(), name, r.shrink(size * 0.22), if active { p.on } else { p.text });
    }
    resp
}

fn logo(pt: &egui::Painter, r: Rect) {
    let s = r.width() / 512.0;
    let m = |x: f32, y: f32| pos2(r.min.x + x * s, r.min.y + y * s);
    let navy = Color32::from_rgb(15, 23, 42);
    let sky = Color32::from_rgb(56, 189, 248);
    pt.rect_filled(r, 112.0 * s, navy);
    let q = [m(120.0, 380.0), m(210.0, 240.0), m(310.0, 310.0), m(396.0, 132.0)];
    pt.add(Shape::line(q.to_vec(), Stroke::new(24.0 * s, Color32::from_rgb(249, 115, 22))));
    pt.circle_stroke(q[3], 54.0 * s, Stroke::new(8.0 * s, Color32::from_rgba_unmultiplied(56, 189, 248, 128)));
    for c in q {
        pt.circle_filled(c, 35.0 * s, navy);
        pt.circle_filled(c, 30.0 * s, sky);
    }
}

fn card(p: Pal) -> Frame {
    Frame::new().fill(p.card).stroke(Stroke::new(1.0, p.line)).corner_radius(14.0).inner_margin(14.0)
}

fn section(ui: &mut Ui, t: &str, p: Pal) {
    ui.add_space(14.0);
    ui.label(RichText::new(t.to_uppercase()).font(FontId::new(12.5, bold())).color(p.muted));
}

fn big_btn(ui: &mut Ui, ic: &str, text: &str, p: Pal) -> egui::Response {
    let g = ui.painter().layout_no_wrap(text.to_string(), FontId::new(16.0, bold()), p.on);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 78.0, 48.0), Sense::click());
    let fill = if resp.hovered() { p.accent.gamma_multiply(0.88) } else { p.accent };
    ui.painter().rect_filled(r, 12.0, fill);
    icon(ui.painter(), ic, Rect::from_center_size(pos2(r.min.x + 30.0, r.center().y), vec2(22.0, 22.0)), p.on);
    ui.painter().galley(pos2(r.min.x + 50.0, r.center().y - g.size().y / 2.0), g, p.on);
    resp
}

fn format_card(ui: &mut Ui, ic: &str, title: &str, body: &str, p: Pal) {
    card(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
        icon(ui.painter(), ic, r, p.accent);
        ui.label(RichText::new(title).font(FontId::new(16.0, bold())));
        ui.label(RichText::new(body).size(13.0).color(p.muted));
    });
}

const STEPS: &[(&str, f64)] = &[("Auto", 0.0), ("0.1", 0.1), ("0.5", 0.5), ("1", 1.0), ("5", 5.0), ("10", 10.0), ("25", 25.0), ("50", 50.0), ("100", 100.0), ("500", 500.0), ("1000", 1000.0)];
const STYLES: [&str; 3] = ["Lines", "Dots", "Crosses"];
const MARKS: [f32; 4] = [3.0, 4.0, 6.0, 8.0];

const LOG: &[(&str, &str, &[&str])] = &[
    ("v0.7.1", "Startup fix", &[
        "FIXED: the app closed right after the splash screen. Android could not find the Rust functions the app calls (system bar sizes, file picker). The library is now registered with Android at launch, and every call into it is guarded so a failure can no longer close the app.",
        "This same problem was behind files not loading in v0.6."]),
    ("v0.7", "Android fixes", &[
        "FIXED: files could not be added. The app was calling the file picker on the wrong Android object, so nothing happened. It now calls the real activity and shows an error message if the picker cannot open.",
        "NEW: Open with. Tap a TXT, CSV or KML file in any file manager (or use Share) and choose GeoPoints to load it directly.",
        "FIXED: the header and menu icons were drawn under the status bar. The app now draws edge to edge and reads the real system bar, cutout and keyboard sizes, so nothing is covered. Status and navigation bar icons follow the Light or Dark theme.",
        "FIXED: text running off the screen. Long file names are shortened in the header, and changelog, notes and detail text now wrap to the screen width.",
        "Smoother scrolling and dragging: the app is now compiled for speed, and edge smoothing is turned off on phone screens where it is not needed.",
        "Removed the example block from the home screen. The drop-file hint now shows only on Windows."]),
    ("v0.6", "Native Rust app", &[
        "Fully native: the interface is now drawn by Rust (egui, OpenGL). No WebView2, no browser engine, no JavaScript on Windows or Android.",
        "Much smaller and faster to start: one self-contained exe (no WebView2Loader.dll), fonts and icons are built in.",
        "Faster file loading: zero-copy line parser, hand-written KML reader, WGS84 coordinates are computed only for the selected point.",
        "Faster drawing: off-screen points are skipped, points closer than one pixel are merged, the point list is virtualized so huge files stay smooth.",
        "Release build tuned for size and speed: fat LTO, single codegen unit, abort on panic, stripped symbols, subsetted Public Sans fonts.",
        "Coordinate systems now built in: WGS84, any UTM zone (EPSG:326xx / 327xx), Egypt 1907 belts, Web Mercator (3857), or paste any PROJ string in Settings.",
        "Icons are Iconoir, drawn natively as vector strokes.",
        "Android: the app is now a native activity (Rust UI), only a tiny Kotlin class opens Android's file picker."]),
    ("v0.5", "Redesign", &[
        "Splash screen and app logo; the logo is also the exe icon and Android launcher icon.",
        "Public Sans typeface and Iconoir icons throughout.",
        "Home page with Open file button, drop zone, supported format cards and an example line.",
        "Hamburger menu with Home, Plan view, Settings and About.",
        "Settings: Light and Dark mode and a default source CRS that is remembered between sessions.",
        "Simplified plan page: toolbar, plan, point list and selected-point details; display options behind the eye button.",
        "Output CRS and the Civil 3D export button hidden for now (export code is kept in the app).",
        "Changelog moved to About and now covers every version.",
        "Android: native splash, adaptive launcher icon, back button navigation."]),
    ("v0.4", "Android app", &[
        "Android app with the same parsing, WGS84 normalization and plan view.",
        "Touch navigation: one-finger pan, pinch zoom, tap to select a point.",
        "Responsive phone layout."]),
    ("v0.3", "Placement fix and navigation", &[
        "FIXED: points landing in the wrong place. With no header row the parser read East from the point-number column and North from the easting column. Defaults are now P=column 1, E=column 2, N=column 3.",
        "FIXED: elevation was merged into the description. A numeric 4th column is now Z (P,E,N,Z,D); text there stays the description (P,E,N,D). Header names z, elev, elevation, h, height are recognized; KML altitude is read as Z.",
        "Verified against a Civil 3D drawing: all 20 COGO points matched E, N and Z.",
        "DXF points carry Z, new PT_ELEV layer; PENZD CSV exports the real elevation.",
        "Viewer toolbar: pan, zoom window, zoom in/out, zoom extents, zoom to selected, arrow pad, grid toggle.",
        "Keyboard: arrows pan, +/- zoom, E or Home extents, W window, P pan, G grid, Esc cancel.",
        "Grid options: auto or fixed spacing, lines/dots/crosses, major lines every 5th, axis values, marker size, scale bar, north arrow.",
        "Parser unit tests added."]),
    ("v0.2", "Civil 3D output", &[
        "Google Maps removed (no API key needed); offline plan view with pan and zoom.",
        "Export for Civil 3D: DXF (points, numbers, descriptions and line on separate layers) plus a PENZD CSV.",
        "Output CRS selector; changing CRS reloads the file."]),
    ("v0.1", "Initial release", &[
        "Rust desktop app; TXT, CSV and KML import with drag and drop; header row auto-mapping.",
        "WGS84 (EPSG:4326) normalization via proj4rs; source CRS picker with UTM 35N to 37N, Egypt 1907 belts and custom EPSG.",
        "Google Maps view with point markers, popups, connecting line and point list."]),
];

fn load_cfg() -> (bool, String) {
    let t = std::fs::read_to_string(crate::cfg_path()).unwrap_or_default();
    let (mut dark, mut crs) = (true, "auto".to_string());
    for l in t.lines() {
        match l.split_once('=') {
            Some(("theme", v)) => dark = v.trim() != "light",
            Some(("crs", v)) => crs = v.trim().to_string(),
            _ => {}
        }
    }
    (dark, crs)
}

fn save_cfg(dark: bool, crs: &str) {
    let _ = std::fs::write(crate::cfg_path(), format!("theme={}\ncrs={}\n", if dark { "dark" } else { "light" }, crs));
}

struct Opts {
    line: bool,
    labels: bool,
    desc: bool,
    elev: bool,
    grid: bool,
    axis: bool,
    scale: bool,
    north: bool,
    step: usize,
    style: usize,
    marker: usize,
}

pub struct App {
    page: Page,
    drawer: bool,
    dark: bool,
    applied: Option<bool>,
    crs: String,
    crs_sel: String,
    custom: String,
    proj: Option<Proj>,
    wgs: Proj,
    proj_err: Option<String>,
    data: Option<Data>,
    sel: Option<usize>,
    sel_wgs: Option<(f64, f64)>,
    cx: f64,
    cy: f64,
    sc: f64,
    fit: bool,
    mode: Mode,
    wstart: Option<Pos2>,
    o: Opts,
    show_opts: bool,
    rect: Rect,
    toast: Option<(String, bool, f64)>,
    ins: (f32, f32, f32, f32),
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        let _ = CTX.set(cc.egui_ctx.clone());
        let (dark, crs) = load_cfg();
        let mut a = App {
            page: Page::Home, drawer: false, dark, applied: None, crs: "auto".into(), crs_sel: "auto".into(), custom: String::new(),
            proj: None, wgs: wgs84(), proj_err: None, data: None, sel: None, sel_wgs: None, cx: 0.0, cy: 0.0, sc: 1.0, fit: false,
            mode: Mode::Pan, wstart: None, show_opts: false, rect: Rect::ZERO, toast: None, ins: (0.0, 0.0, 0.0, 0.0),
            o: Opts { line: true, labels: true, desc: false, elev: false, grid: true, axis: true, scale: true, north: true, step: 0, style: 0, marker: 1 },
        };
        a.apply_crs(crs);
        a
    }

    fn apply_crs(&mut self, crs: String) {
        match proj_for(&crs) {
            Ok(p) => {
                self.proj = p;
                self.proj_err = None;
            }
            Err(e) => {
                self.proj = None;
                self.proj_err = Some(e);
            }
        }
        if CRS_LIST.iter().any(|(k, _)| *k == crs) {
            self.crs_sel = crs.clone();
        } else {
            self.crs_sel = "custom".into();
            self.custom = crs.trim_start_matches("EPSG:").to_string();
        }
        self.crs = crs;
        self.update_sel();
    }

    fn update_sel(&mut self) {
        self.sel_wgs = match (&self.data, self.sel) {
            (Some(d), Some(i)) => to_wgs84(self.proj.as_ref(), &self.wgs, d.geo, d.pts[i].e, d.pts[i].n),
            _ => None,
        };
    }

    fn toast(&mut self, ctx: &Context, m: impl Into<String>, err: bool) {
        self.toast = Some((m.into(), err, ctx.input(|i| i.time) + 4.5));
    }

    fn open(&mut self, ctx: &Context, name: String, bytes: Vec<u8>) {
        match load(&name, &bytes) {
            Ok(d) => {
                let not_deg = !d.geo && self.proj.is_none() && (d.bbox.0.abs().max(d.bbox.1.abs()) > 180.0 || d.bbox.2.abs().max(d.bbox.3.abs()) > 90.0);
                self.data = Some(d);
                self.sel = None;
                self.sel_wgs = None;
                self.fit = true;
                self.page = Page::Plan;
                self.drawer = false;
                if not_deg {
                    self.toast(ctx, "Coordinates are not degrees. Choose your source CRS in Settings for WGS84 values.", true);
                }
            }
            Err(e) => self.toast(ctx, e, true),
        }
    }

    fn poll(&mut self, ctx: &Context) {
        let r = INBOX.lock().unwrap().take();
        match r {
            Some(Ok((n, b))) => self.open(ctx, n, b),
            Some(Err(e)) => self.toast(ctx, e, true),
            None => {}
        }
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            crate::read_path(f.path());
        }
        if BACK.swap(false, Ordering::Relaxed) {
            if self.drawer {
                self.drawer = false;
            } else {
                self.page = Page::Home;
            }
        }
    }

    fn header(&mut self, ui: &mut Ui, p: Pal) {
        let title = match self.page {
            Page::Home => "GeoPoints".to_string(),
            Page::Plan => self.data.as_ref().map_or("Plan view".into(), |d| d.name.clone()),
            Page::Settings => "Settings".into(),
            Page::About => "About".into(),
        };
        let (il, it, ir, _) = self.ins;
        egui::Panel::top("hdr")
            .exact_size(54.0 + it)
            .frame(Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin { left: (8.0 + il).min(120.0) as i8, right: (8.0 + ir).min(120.0) as i8, top: it.min(120.0) as i8, bottom: 0 }))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if icon_btn(ui, "menu", 40.0, false, p).clicked() {
                        self.drawer = true;
                    }
                    let right = if self.page == Page::Plan { 48.0 } else { 0.0 };
                    let w = (ui.available_width() - right - 8.0).max(40.0);
                    ui.allocate_ui_with_layout(vec2(w, 40.0), Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(title).font(FontId::new(17.0, bold()))).truncate());
                    });
                    if self.page == Page::Plan && icon_btn(ui, "folder", 40.0, false, p).on_hover_text("Open file").clicked() {
                        crate::pick_file();
                    }
                });
            });
    }

    fn home(&mut self, ui: &mut Ui, p: Pal) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.available_width();
            let cw = (w - 32.0).min(760.0);
            ui.horizontal_top(|ui| {
                ui.add_space(((w - cw) / 2.0).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(cw);
                    ui.add_space(26.0);
                    ui.vertical_centered(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(92.0, 92.0), Sense::hover());
                        logo(ui.painter(), r);
                        ui.add_space(8.0);
                        ui.label(RichText::new("GeoPoints").font(FontId::new(30.0, bold())));
                        ui.label(RichText::new("Plot survey points on a plan from a simple text, CSV or KML file.").color(p.muted));
                        ui.add_space(14.0);
                        if big_btn(ui, "folder", "Open file", p).clicked() {
                            crate::pick_file();
                        }
                        #[cfg(not(target_os = "android"))]
                        {
                            ui.add_space(12.0);
                            let (r, _) = ui.allocate_exact_size(vec2(cw.min(440.0), 54.0), Sense::hover());
                            ui.painter().rect_stroke(r, 12.0, Stroke::new(1.5, p.line), StrokeKind::Inside);
                            icon(ui.painter(), "upload", Rect::from_center_size(pos2(r.min.x + 34.0, r.center().y), vec2(22.0, 22.0)), p.muted);
                            ui.painter().text(pos2(r.min.x + 58.0, r.center().y), Align2::LEFT_CENTER, "or drop a TXT, CSV or KML file here", FontId::new(14.0, FontFamily::Proportional), p.muted);
                        }
                    });
                    section(ui, "Supported formats", p);
                    let items = [
                        ("page", "TXT", "P, E, N, Z, D: point, easting, northing, elevation, description. Comma, semicolon, tab or space separated."),
                        ("table-rows", "CSV", "With or without a header row. Columns such as point, east, north, elev and desc are recognized."),
                        ("map", "KML", "Placemarks and lines exported from Google Earth."),
                    ];
                    if cw >= 620.0 {
                        ui.columns(3, |c| {
                            for (i, it) in items.iter().enumerate() {
                                format_card(&mut c[i], it.0, it.1, it.2, p);
                            }
                        });
                    } else {
                        for it in items {
                            format_card(ui, it.0, it.1, it.2, p);
                        }
                    }
                    ui.add_space(14.0);
                    ui.label(RichText::new("Pick your coordinate system once in Settings. Points are normalized to WGS84 (EPSG:4326).").size(13.0).color(p.muted));
                    ui.add_space(30.0);
                });
            });
        });
    }

    fn settings(&mut self, ui: &mut Ui, p: Pal) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.available_width();
            let cw = (w - 32.0).min(640.0);
            ui.horizontal_top(|ui| {
                ui.add_space(((w - cw) / 2.0).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(cw);
                    section(ui, "Appearance", p);
                    card(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.columns(2, |c| {
                            for (i, (ic, t, dark)) in [("sun-light", "Light", false), ("half-moon", "Dark", true)].into_iter().enumerate() {
                                let on = self.dark == dark;
                                let (r, resp) = c[i].allocate_exact_size(vec2(c[i].available_width(), 46.0), Sense::click());
                                let fill = if on { p.accent } else if resp.hovered() { p.bg } else { p.card };
                                c[i].painter().rect(r, 10.0, fill, Stroke::new(1.0, if on { p.accent } else { p.line }), StrokeKind::Inside);
                                let col = if on { p.on } else { p.text };
                                icon(c[i].painter(), ic, Rect::from_center_size(pos2(r.center().x - 30.0, r.center().y), vec2(22.0, 22.0)), col);
                                c[i].painter().text(pos2(r.center().x - 12.0, r.center().y), Align2::LEFT_CENTER, t, FontId::new(15.0, bold()), col);
                                if resp.clicked() && !on {
                                    self.dark = dark;
                                    save_cfg(self.dark, &self.crs);
                                }
                            }
                        });
                    });
                    section(ui, "Default source coordinate system", p);
                    card(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let cur = CRS_LIST.iter().find(|(k, _)| *k == self.crs_sel).map_or("", |(_, t)| *t);
                        let mut pick: Option<String> = None;
                        egui::ComboBox::from_id_salt("crs").width(ui.available_width()).selected_text(cur).show_ui(ui, |ui| {
                            for (k, t) in CRS_LIST {
                                if ui.selectable_label(self.crs_sel == *k, *t).clicked() {
                                    pick = Some(k.to_string());
                                }
                            }
                        });
                        if let Some(k) = pick {
                            self.crs_sel = k.clone();
                            if k != "custom" {
                                self.apply_crs(k);
                                save_cfg(self.dark, &self.crs);
                            }
                        }
                        if self.crs_sel == "custom" {
                            let r = ui.add(egui::TextEdit::singleline(&mut self.custom).desired_width(f32::INFINITY).hint_text("EPSG code (e.g. 32636) or +proj=... string"));
                            if r.lost_focus() && !self.custom.trim().is_empty() {
                                let c = self.custom.trim().to_string();
                                let c = if c.starts_with('+') { c } else { format!("EPSG:{}", c.trim_start_matches("EPSG:")) };
                                self.apply_crs(c);
                                save_cfg(self.dark, &self.crs);
                            }
                        }
                        if let Some(e) = &self.proj_err {
                            ui.label(RichText::new(e.clone()).size(13.0).color(Color32::from_rgb(239, 68, 68)));
                        }
                        ui.label(RichText::new("Applies to the E / N values of every file you open and is remembered. Auto accepts WGS84 degrees only.").size(13.0).color(p.muted));
                    });
                    ui.add_space(30.0);
                });
            });
        });
    }

    fn about(&mut self, ui: &mut Ui, p: Pal) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.available_width();
            let cw = (w - 32.0).min(700.0);
            ui.horizontal_top(|ui| {
                ui.add_space(((w - cw) / 2.0).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(cw);
                    ui.add_space(24.0);
                    ui.vertical_centered(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
                        logo(ui.painter(), r);
                        ui.label(RichText::new("GeoPoints").font(FontId::new(24.0, bold())));
                        ui.label(RichText::new(format!("Version {VERSION}")).color(p.muted));
                        ui.label(RichText::new("Plot survey points from TXT, CSV or KML files on a plan.").color(p.muted));
                    });
                    section(ui, "Credits", p);
                    card(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("100% Rust: egui for the interface, proj4rs for projections. Typeface: Public Sans. Icons: Iconoir.").color(p.muted));
                    });
                    section(ui, "Changelog", p);
                    for (v, t, items) in LOG {
                        card(p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(*v).font(FontId::new(16.0, bold())));
                                ui.label(RichText::new(*t).color(p.muted));
                            });
                            for i in items.iter() {
                                ui.label(RichText::new(format!("\u{2022}  {i}")).size(13.5).color(p.muted));
                            }
                        });
                        ui.add_space(4.0);
                    }
                    ui.add_space(30.0);
                });
            });
        });
    }

    fn list_ui(&mut self, ui: &mut Ui, p: Pal) {
        let Some(d) = &self.data else { return };
        let (name, n, skipped, sel) = (d.name.clone(), d.pts.len(), d.skipped, self.sel);
        card(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                icon(ui.painter(), "page", r, p.accent);
                ui.vertical(|ui| {
                    ui.label(RichText::new(name).font(FontId::new(15.0, bold())));
                    ui.label(RichText::new(format!("{n} points{} \u{b7} WGS84", if skipped > 0 { format!(" \u{b7} {skipped} skipped") } else { String::new() })).size(13.0).color(p.muted));
                });
            });
        });
        card(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            match sel {
                Some(i) => {
                    let pt = &d.pts[i];
                    ui.label(RichText::new(format!("Point {}", pt.p)).font(FontId::new(15.0, bold())).color(p.accent));
                    egui::Grid::new("sel").num_columns(2).spacing([12.0, 3.0]).show(ui, |ui| {
                        let wg = match self.sel_wgs {
                            Some((lo, la)) => format!("{la:.7}, {lo:.7}"),
                            None => "set source CRS in Settings".into(),
                        };
                        for (k, v) in [("Easting", pt.e.to_string()), ("Northing", pt.n.to_string()), ("Elevation", pt.z.to_string()), ("Description", if pt.d.is_empty() { "-".into() } else { pt.d.clone() }), ("WGS84", wg)] {
                            ui.label(RichText::new(k).size(13.0).color(p.muted));
                            ui.add(egui::Label::new(RichText::new(v).size(13.0)).wrap());
                            ui.end_row();
                        }
                    });
                }
                None => {
                    ui.label(RichText::new("Tap or click a point to see its details.").size(13.0).color(p.muted));
                }
            }
        });
        let mut clicked = None;
        let rh = 46.0;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, rh, n, |ui, range| {
            for i in range {
                let pt = &d.pts[i];
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), rh - 4.0), Sense::click());
                let pa = ui.painter_at(r);
                if sel == Some(i) || resp.hovered() {
                    pa.rect(r, 10.0, p.card, Stroke::new(1.0, if sel == Some(i) { p.accent } else { p.line }), StrokeKind::Inside);
                }
                pa.text(r.min + vec2(10.0, 5.0), Align2::LEFT_TOP, &pt.p, FontId::new(14.5, bold()), p.accent);
                let off = 14.0 + pt.p.len() as f32 * 8.0;
                pa.text(r.min + vec2(off, 5.0), Align2::LEFT_TOP, &pt.d, FontId::new(14.0, FontFamily::Proportional), p.text);
                pa.text(r.min + vec2(10.0, 24.0), Align2::LEFT_TOP, format!("{}, {}", pt.e, pt.n), FontId::new(12.0, FontFamily::Proportional), p.muted);
                if resp.clicked() {
                    clicked = Some(i);
                }
            }
        });
        if let Some(i) = clicked {
            self.sel = Some(i);
            self.update_sel();
            if let Some(d) = &self.data {
                self.cx = d.pts[i].e;
                self.cy = d.pts[i].n;
            }
        }
    }

    fn fit_to(&mut self, rect: Rect) {
        if let Some(d) = &self.data {
            let b = d.bbox;
            self.cx = (b.0 + b.1) / 2.0;
            self.cy = (b.2 + b.3) / 2.0;
            let (dx, dy) = ((b.1 - b.0).max(1e-9), (b.3 - b.2).max(1e-9));
            self.sc = ((rect.width() as f64 / dx).min(rect.height() as f64 / dy) * 0.8).clamp(1e-9, 1e12);
            if d.pts.len() == 1 {
                self.sc = 1.0;
            }
        }
    }

    fn zoom_at(&mut self, f: f64, pos: Pos2, rect: Rect) {
        let c = rect.center();
        let (ox, oy) = ((pos.x - c.x) as f64, (pos.y - c.y) as f64);
        let (wx, wy) = (self.cx + ox / self.sc, self.cy - oy / self.sc);
        self.sc = (self.sc * f).clamp(1e-9, 1e12);
        self.cx = wx - ox / self.sc;
        self.cy = wy + oy / self.sc;
    }

    fn pick_at(&mut self, pos: Pos2, rect: Rect) {
        let c = rect.center();
        let (cx, cy, sc) = (self.cx, self.cy, self.sc);
        let mut best = (22.0f32 * 22.0, None);
        if let Some(d) = &self.data {
            for (i, pt) in d.pts.iter().enumerate() {
                let q = pos2(c.x + ((pt.e - cx) * sc) as f32, c.y - ((pt.n - cy) * sc) as f32);
                let dd = (q.x - pos.x).powi(2) + (q.y - pos.y).powi(2);
                if dd < best.0 {
                    best = (dd, Some(i));
                }
            }
        }
        self.sel = best.1;
        self.update_sel();
    }

    fn canvas(&mut self, ui: &mut Ui, p: Pal) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = resp.rect;
        self.rect = rect;
        painter.rect_filled(rect, 0.0, p.canvas);
        if self.fit {
            self.fit_to(rect);
            self.fit = false;
        }
        match self.mode {
            Mode::Pan => {
                if resp.dragged() {
                    let dl = resp.drag_delta();
                    self.cx -= dl.x as f64 / self.sc;
                    self.cy += dl.y as f64 / self.sc;
                }
                if resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        self.pick_at(pos, rect);
                    }
                }
            }
            Mode::Win => {
                if resp.drag_started() {
                    self.wstart = resp.interact_pointer_pos();
                }
                if let (Some(a), true) = (self.wstart, resp.dragged()) {
                    if let Some(b) = resp.interact_pointer_pos() {
                        painter.rect_stroke(Rect::from_two_pos(a, b), 0.0, Stroke::new(1.5, p.accent), StrokeKind::Inside);
                    }
                }
                if resp.drag_stopped() {
                    if let (Some(a), Some(b)) = (self.wstart.take(), resp.interact_pointer_pos()) {
                        let r = Rect::from_two_pos(a, b);
                        if r.width() > 6.0 && r.height() > 6.0 {
                            let c = rect.center();
                            let rc = r.center();
                            self.cx += (rc.x - c.x) as f64 / self.sc;
                            self.cy -= (rc.y - c.y) as f64 / self.sc;
                            let f = (rect.width() / r.width()).min(rect.height() / r.height()) as f64 * 0.95;
                            self.sc = (self.sc * f).clamp(1e-9, 1e12);
                        }
                        self.mode = Mode::Pan;
                    }
                }
            }
        }
        if resp.double_clicked() {
            self.fit = true;
        }
        if resp.hovered() || resp.dragged() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let f = (scroll * 0.0016).exp() as f64 * pinch as f64;
            if (f - 1.0).abs() > 1e-6 {
                let pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
                self.zoom_at(f, pos, rect);
            }
        }
        let Some(d) = &self.data else { return };
        let (cx, cy, sc) = (self.cx, self.cy, self.sc);
        let c = rect.center();
        let tx = |e: f64, n: f64| pos2(c.x + ((e - cx) * sc) as f32, c.y - ((n - cy) * sc) as f32);
        // grid
        if self.o.grid {
            let want = STEPS[self.o.step].1;
            let mut s = want;
            if s <= 0.0 || s * sc < 8.0 {
                let raw = 45.0 / sc;
                let pw = 10f64.powf(raw.log10().floor());
                let f = raw / pw;
                s = pw * if f <= 1.0 { 1.0 } else if f <= 2.0 { 2.0 } else if f <= 5.0 { 5.0 } else { 10.0 };
            }
            let (x0, x1) = (cx - rect.width() as f64 / 2.0 / sc, cx + rect.width() as f64 / 2.0 / sc);
            let (y0, y1) = (cy - rect.height() as f64 / 2.0 / sc, cy + rect.height() as f64 / 2.0 / sc);
            let (ix0, ix1, iy0, iy1) = ((x0 / s).ceil() as i64, (x1 / s).floor() as i64, (y0 / s).ceil() as i64, (y1 / s).floor() as i64);
            if ix1 - ix0 < 500 && iy1 - iy0 < 500 {
                let dec = (-s.log10().floor() as i32 + 0).max(0) as usize;
                let xs = |i: i64| c.x + ((i as f64 * s - cx) * sc) as f32;
                let ys = |j: i64| c.y - ((j as f64 * s - cy) * sc) as f32;
                match self.o.style {
                    0 => {
                        for i in ix0..=ix1 {
                            let x = xs(i).round() + 0.5;
                            painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, if i % 5 == 0 { p.major } else { p.grid }));
                        }
                        for j in iy0..=iy1 {
                            let y = ys(j).round() + 0.5;
                            painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, if j % 5 == 0 { p.major } else { p.grid }));
                        }
                    }
                    st if (ix1 - ix0 + 1) * (iy1 - iy0 + 1) < 40000 => {
                        let mut v = Vec::new();
                        for i in ix0..=ix1 {
                            for j in iy0..=iy1 {
                                let q = pos2(xs(i), ys(j));
                                if st == 1 {
                                    v.push(Shape::rect_filled(Rect::from_center_size(q, vec2(2.0, 2.0)), 0.0, p.major));
                                } else {
                                    v.push(Shape::line_segment([q - vec2(3.0, 0.0), q + vec2(4.0, 0.0)], Stroke::new(1.0, p.major)));
                                    v.push(Shape::line_segment([q - vec2(0.0, 3.0), q + vec2(0.0, 4.0)], Stroke::new(1.0, p.major)));
                                }
                            }
                        }
                        painter.extend(v);
                    }
                    _ => {}
                }
                if self.o.axis {
                    let font = FontId::new(11.0, FontFamily::Proportional);
                    let k = ((90.0 / (s * sc)).ceil() as i64).max(1);
                    for i in ix0..=ix1 {
                        if i % k == 0 {
                            painter.text(pos2(xs(i) + 3.0, rect.bottom() - 6.0), Align2::LEFT_BOTTOM, format!("{:.*}", dec, i as f64 * s), font.clone(), p.muted);
                        }
                    }
                    for j in iy0..=iy1 {
                        if j % k == 0 {
                            painter.text(pos2(rect.left() + 6.0, ys(j) - 2.0), Align2::LEFT_BOTTOM, format!("{:.*}", dec, j as f64 * s), font.clone(), p.muted);
                        }
                    }
                }
            }
        }
        // line (decimated to ~1px) and markers
        let vis = rect.expand(60.0);
        if self.o.line && d.pts.len() > 1 {
            let mut v: Vec<Pos2> = Vec::with_capacity(d.pts.len().min(20000));
            let mut last = pos2(f32::MAX, f32::MAX);
            for pt in &d.pts {
                let q = tx(pt.e, pt.n);
                if (q.x - last.x).abs() >= 0.7 || (q.y - last.y).abs() >= 0.7 {
                    v.push(q);
                    last = q;
                }
            }
            painter.add(Shape::line(v, Stroke::new(2.0, p.accent)));
        }
        let r = MARKS[self.o.marker];
        let font = FontId::new(12.0, FontFamily::Proportional);
        let (mut drawn, mut labels) = (Vec::new(), 0);
        let mut last = pos2(f32::MAX, f32::MAX);
        for (i, pt) in d.pts.iter().enumerate() {
            let q = tx(pt.e, pt.n);
            if !vis.contains(q) || ((q.x - last.x).abs() < 0.7 && (q.y - last.y).abs() < 0.7 && Some(i) != self.sel) {
                continue;
            }
            last = q;
            drawn.push(Shape::circle_filled(q, r, p.accent2));
            if self.o.labels && labels < 1500 && sc * 1.0 > 0.0 {
                let mut t = pt.p.clone();
                if self.o.desc && !pt.d.is_empty() {
                    t.push_str("  ");
                    t.push_str(&pt.d);
                }
                if self.o.elev && pt.z != 0.0 {
                    t.push_str(&format!("  z={}", pt.z));
                }
                painter.text(q + vec2(r + 3.0, -r - 1.0), Align2::LEFT_BOTTOM, t, font.clone(), p.text);
                labels += 1;
            }
        }
        painter.extend(drawn);
        if let Some(i) = self.sel {
            let q = tx(d.pts[i].e, d.pts[i].n);
            painter.circle_filled(q, r + 3.0, Color32::from_rgb(244, 63, 94));
            painter.circle_stroke(q, r + 7.0, Stroke::new(1.5, Color32::from_rgb(244, 63, 94)));
        }
        // scale bar, north arrow, cursor readout
        if self.o.scale {
            let raw = 120.0 / sc;
            let pw = 10f64.powf(raw.log10().floor());
            let f = raw / pw;
            let l = pw * if f <= 1.0 { 1.0 } else if f <= 2.0 { 2.0 } else if f <= 5.0 { 5.0 } else { 10.0 };
            let w = (l * sc) as f32;
            let (x, y) = (rect.right() - 24.0 - w, rect.bottom() - 30.0);
            let st = Stroke::new(2.0, p.text);
            painter.add(Shape::line(vec![pos2(x, y - 5.0), pos2(x, y), pos2(x + w, y), pos2(x + w, y - 5.0)], st));
            painter.text(pos2(x + w / 2.0, y - 7.0), Align2::CENTER_BOTTOM, format!("{l}"), FontId::new(11.0, FontFamily::Proportional), p.text);
        }
        if self.o.north {
            let (x, y) = (rect.right() - 34.0, rect.top() + 80.0);
            painter.add(Shape::convex_polygon(vec![pos2(x, y - 22.0), pos2(x - 8.0, y + 8.0), pos2(x, y + 2.0), pos2(x + 8.0, y + 8.0)], p.text, Stroke::NONE));
            painter.text(pos2(x, y - 26.0), Align2::CENTER_BOTTOM, "N", FontId::new(12.0, bold()), p.text);
        }
        if let Some(h) = resp.hover_pos() {
            painter.text(rect.left_bottom() + vec2(10.0, -8.0), Align2::LEFT_BOTTOM, format!("E {:.3}   N {:.3}", cx + (h.x - c.x) as f64 / sc, cy - (h.y - c.y) as f64 / sc), FontId::new(12.0, FontFamily::Proportional), p.muted);
        }
    }

    fn toolbar(&mut self, ctx: &Context, p: Pal) {
        let r = self.rect;
        if r.width() < 10.0 {
            return;
        }
        egui::Area::new(Id::new("tb")).order(egui::Order::Middle).fixed_pos(r.min + vec2(10.0, 10.0)).show(ctx, |ui| {
            Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).corner_radius(12.0).inner_margin(4.0).show(ui, |ui| {
                ui.set_max_width((r.width() - 28.0).max(120.0));
                ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                ui.horizontal_wrapped(|ui| {
                    let sz = 38.0;
                    if icon_btn(ui, "drag-hand-gesture", sz, self.mode == Mode::Pan, p).on_hover_text("Pan (P)").clicked() {
                        self.mode = Mode::Pan;
                    }
                    if icon_btn(ui, "select-window", sz, self.mode == Mode::Win, p).on_hover_text("Zoom window (W)").clicked() {
                        self.mode = if self.mode == Mode::Win { Mode::Pan } else { Mode::Win };
                    }
                    if icon_btn(ui, "zoom-in", sz, false, p).on_hover_text("Zoom in (+)").clicked() {
                        self.sc *= 1.4;
                    }
                    if icon_btn(ui, "zoom-out", sz, false, p).on_hover_text("Zoom out (-)").clicked() {
                        self.sc /= 1.4;
                    }
                    if icon_btn(ui, "expand", sz, false, p).on_hover_text("Zoom extents (E / Home)").clicked() {
                        self.fit = true;
                    }
                    if icon_btn(ui, "map-pin", sz, false, p).on_hover_text("Zoom to selected").clicked() {
                        if let (Some(i), Some(d)) = (self.sel, &self.data) {
                            self.cx = d.pts[i].e;
                            self.cy = d.pts[i].n;
                            self.sc = (self.sc * 4.0).clamp(1e-9, 1e12);
                        }
                    }
                    let (w, h) = (r.width() as f64 / self.sc * 0.25, r.height() as f64 / self.sc * 0.25);
                    if icon_btn(ui, "nav-arrow-left", sz, false, p).clicked() {
                        self.cx -= w;
                    }
                    if icon_btn(ui, "nav-arrow-up", sz, false, p).clicked() {
                        self.cy += h;
                    }
                    if icon_btn(ui, "nav-arrow-down", sz, false, p).clicked() {
                        self.cy -= h;
                    }
                    if icon_btn(ui, "nav-arrow-right", sz, false, p).clicked() {
                        self.cx += w;
                    }
                    if icon_btn(ui, "view-grid", sz, self.o.grid, p).on_hover_text("Grid (G)").clicked() {
                        self.o.grid = !self.o.grid;
                    }
                    if icon_btn(ui, "eye", sz, self.show_opts, p).on_hover_text("Display options").clicked() {
                        self.show_opts = !self.show_opts;
                    }
                });
            });
        });
        if self.show_opts {
            egui::Area::new(Id::new("opts")).order(egui::Order::Middle).fixed_pos(r.min + vec2(10.0, 62.0 + if r.width() < 560.0 { 44.0 } else { 0.0 })).show(ctx, |ui| {
                Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).corner_radius(14.0).inner_margin(12.0).show(ui, |ui| {
                    ui.set_width(250.0f32.min((r.width() - 40.0).max(160.0)));
                    ui.columns(2, |c| {
                        c[0].checkbox(&mut self.o.line, "Line");
                        c[1].checkbox(&mut self.o.labels, "Labels");
                        c[0].checkbox(&mut self.o.desc, "Description");
                        c[1].checkbox(&mut self.o.elev, "Elevation");
                        c[0].checkbox(&mut self.o.grid, "Grid");
                        c[1].checkbox(&mut self.o.axis, "Axis values");
                        c[0].checkbox(&mut self.o.scale, "Scale bar");
                        c[1].checkbox(&mut self.o.north, "North arrow");
                    });
                    ui.add_space(6.0);
                    egui::ComboBox::from_label("Grid spacing").selected_text(STEPS[self.o.step].0).show_ui(ui, |ui| {
                        for (i, (t, _)) in STEPS.iter().enumerate() {
                            ui.selectable_value(&mut self.o.step, i, *t);
                        }
                    });
                    egui::ComboBox::from_label("Grid style").selected_text(STYLES[self.o.style]).show_ui(ui, |ui| {
                        for (i, t) in STYLES.iter().enumerate() {
                            ui.selectable_value(&mut self.o.style, i, *t);
                        }
                    });
                    egui::ComboBox::from_label("Marker size").selected_text(format!("{}", MARKS[self.o.marker])).show_ui(ui, |ui| {
                        for (i, t) in MARKS.iter().enumerate() {
                            ui.selectable_value(&mut self.o.marker, i, format!("{t}"));
                        }
                    });
                });
            });
        }
    }

    fn drawer_ui(&mut self, ctx: &Context, p: Pal) {
        if !self.drawer {
            return;
        }
        let screen = ctx.content_rect();
        egui::Area::new(Id::new("scrim")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(150));
            if resp.clicked() {
                self.drawer = false;
            }
        });
        let w = 280.0f32.min(screen.width() * 0.84);
        egui::Area::new(Id::new("drawer")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin { left: (12.0 + self.ins.0).min(120.0) as i8, right: 12, top: (12.0 + self.ins.1).min(120.0) as i8, bottom: (12.0 + self.ins.3).min(120.0) as i8 }).show(ui, |ui| {
                ui.set_width(w - 24.0);
                ui.set_min_height(screen.height() - 24.0 - self.ins.1 - self.ins.3);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                    logo(ui.painter(), r);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("GeoPoints").font(FontId::new(18.0, bold())));
                        ui.label(RichText::new(format!("v{VERSION}")).size(13.0).color(p.muted));
                    });
                });
                ui.add_space(14.0);
                let mut items = vec![(Page::Home, "home", "Home")];
                if self.data.is_some() {
                    items.push((Page::Plan, "map-pin", "Plan view"));
                }
                items.push((Page::Settings, "settings", "Settings"));
                items.push((Page::About, "info-circle", "About"));
                for (pg, ic, t) in items {
                    let on = self.page == pg;
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
                    if on || resp.hovered() {
                        ui.painter().rect_filled(r, 10.0, p.bg);
                    }
                    let col = if on { p.accent } else { p.text };
                    icon(ui.painter(), ic, Rect::from_center_size(pos2(r.min.x + 24.0, r.center().y), vec2(22.0, 22.0)), col);
                    ui.painter().text(pos2(r.min.x + 48.0, r.center().y), Align2::LEFT_CENTER, t, FontId::new(15.0, if on { bold() } else { FontFamily::Proportional }), col);
                    if resp.clicked() {
                        self.page = pg;
                        self.drawer = false;
                    }
                }
            });
        });
    }

    fn overlays(&mut self, ctx: &Context, p: Pal) {
        let now = ctx.input(|i| i.time);
        if let Some((m, err, until)) = self.toast.clone() {
            if now < until {
                let screen = ctx.content_rect();
                egui::Area::new(Id::new("toast")).order(egui::Order::Tooltip).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -22.0 - self.ins.3)).show(ctx, |ui| {
                    ui.set_max_width(screen.width() * 0.9);
                    Frame::new().fill(if err { Color32::from_rgb(220, 38, 38) } else { p.text }).corner_radius(12.0).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                        ui.label(RichText::new(m).color(if err { Color32::WHITE } else { p.bg }));
                    });
                });
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            } else {
                self.toast = None;
            }
        }
        if now < 1.9 {
            let screen = ctx.content_rect();
            let a = if now < 1.4 { 1.0 } else { ((1.9 - now) / 0.5) as f32 };
            egui::Area::new(Id::new("splash")).order(egui::Order::Tooltip).fixed_pos(screen.min).show(ctx, |ui| {
                ui.set_opacity(a.clamp(0.0, 1.0));
                let (r, _) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(r, 0.0, Color32::from_rgb(15, 23, 42));
                let pop = (0.6 + 0.4 * (now / 0.6).min(1.0)) as f32;
                let s = 120.0 * pop;
                logo(ui.painter(), Rect::from_center_size(r.center() - vec2(0.0, 24.0), vec2(s, s)));
                ui.painter().text(r.center() + vec2(0.0, 62.0), Align2::CENTER_CENTER, "GeoPoints", FontId::new(28.0, bold()), Color32::from_rgb(229, 231, 235));
                ui.painter().text(r.center() + vec2(0.0, 92.0), Align2::CENTER_CENTER, "Survey points on a plan", FontId::new(15.0, FontFamily::Proportional), Color32::from_rgb(148, 163, 184));
            });
            ctx.request_repaint();
        }
    }

    fn keys(&mut self, ctx: &Context) {
        if self.page != Page::Plan || ctx.egui_wants_keyboard_input() {
            return;
        }
        use egui::Key::*;
        let (w, h) = (self.rect.width() as f64 / self.sc * 0.15, self.rect.height() as f64 / self.sc * 0.15);
        ctx.input(|i| {
            if i.key_pressed(ArrowLeft) { self.cx -= w; }
            if i.key_pressed(ArrowRight) { self.cx += w; }
            if i.key_pressed(ArrowUp) { self.cy += h; }
            if i.key_pressed(ArrowDown) { self.cy -= h; }
            if i.key_pressed(Plus) || i.key_pressed(Equals) { self.sc *= 1.3; }
            if i.key_pressed(Minus) { self.sc /= 1.3; }
            if i.key_pressed(E) || i.key_pressed(Home) { self.fit = true; }
            if i.key_pressed(W) { self.mode = Mode::Win; }
            if i.key_pressed(P) || i.key_pressed(Escape) { self.mode = Mode::Pan; self.show_opts = false; }
            if i.key_pressed(G) { self.o.grid = !self.o.grid; }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.applied != Some(self.dark) {
            apply_theme(&ctx, self.dark);
            crate::set_bars(!self.dark);
            self.applied = Some(self.dark);
        }
        let ppp = ctx.pixels_per_point().max(0.5);
        let g = |i: usize| crate::INSETS[i].load(Ordering::Relaxed).max(0) as f32 / ppp;
        self.ins = (g(0), g(1), g(2), g(3));
        self.poll(&ctx);
        self.keys(&ctx);
        let p = pal(self.dark);
        self.header(ui, p);
        let (il, _, ir, ib) = self.ins;
        if ib > 0.5 {
            egui::Panel::bottom("ib").exact_size(ib).frame(Frame::NONE.fill(p.panel)).show(ui, |_| {});
        }
        if il > 0.5 {
            egui::Panel::left("il").exact_size(il).frame(Frame::NONE.fill(p.panel)).show(ui, |_| {});
        }
        if ir > 0.5 {
            egui::Panel::right("ir").exact_size(ir).frame(Frame::NONE.fill(p.panel)).show(ui, |_| {});
        }
        egui::CentralPanel::default().frame(Frame::new().fill(p.bg)).show(ui, |ui| match self.page {
            Page::Home => self.home(ui, p),
            Page::Settings => self.settings(ui, p),
            Page::About => self.about(ui, p),
            Page::Plan => {
                if self.data.is_none() {
                    self.page = Page::Home;
                    return;
                }
                if ui.available_width() > 820.0 {
                    egui::Panel::left("pn").exact_size(330.0).frame(Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).inner_margin(10.0)).show(ui, |ui| self.list_ui(ui, p));
                } else {
                    let h = ui.available_height() * 0.42;
                    egui::Panel::bottom("pn").exact_size(h).frame(Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).inner_margin(10.0)).show(ui, |ui| self.list_ui(ui, p));
                }
                egui::CentralPanel::default().frame(Frame::NONE).show(ui, |ui| self.canvas(ui, p));
                self.toolbar(&ctx, p);
            }
        });
        self.drawer_ui(&ctx, p);
        self.overlays(&ctx, p);
        HOME.store(self.page == Page::Home && !self.drawer, Ordering::Relaxed);
    }
}
