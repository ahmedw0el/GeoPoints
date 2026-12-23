//! Field points (live position, typed, photo, map, recording) and the floating map controls.
use super::*;
use crate::{export, FIX, FIX_INFO, PHOTO};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Sheet {
    None,
    Add,
    Record,
    Layers,
    More,
}

#[derive(Clone, Copy)]
pub(super) struct Rec {
    by_time: bool,
    every: usize,
    last: Option<(f64, f64)>,
    at: f64,
    added: usize,
}

const METRES: [f64; 4] = [5.0, 10.0, 25.0, 50.0];
const SECONDS: [f64; 4] = [5.0, 10.0, 30.0, 60.0];
/// Recorded fixes worse than this (metres) are ignored.
const WORST: f32 = 25.0;

/// Where to add a point.
pub(super) enum At {
    World(f64, f64),
    Plan(f64, f64),
}

/// Latest fix if it is recent: latitude, longitude, accuracy, altitude (0 if unknown).
fn fresh_fix() -> Option<(f64, f64, f32, f64)> {
    let (lat, lon, acc) = (*FIX.lock().unwrap())?;
    match *FIX_INFO.lock().unwrap() {
        Some((alt, t)) if t.elapsed().as_secs() < 10 => Some((lat, lon, acc, if alt.is_finite() { (alt * 1000.0).round() / 1000.0 } else { 0.0 })),
        _ => None,
    }
}

/// A map pin whose tip is at `q`.
pub(super) fn pin(pt: &egui::Painter, q: Pos2, col: Color32) {
    let c = q - vec2(0.0, 24.0);
    pt.circle_filled(q, 4.0, Color32::from_black_alpha(60));
    pt.add(Shape::convex_polygon(vec![q, c + vec2(-10.5, 8.0), c + vec2(10.5, 8.0)], col, Stroke::NONE));
    pt.circle_filled(c, 13.0, col);
    pt.circle_filled(c, 5.0, Color32::WHITE);
}

fn float_btn(ui: &mut Ui, id: &str, ic: &str, at: Pos2, size: f32, fill: Color32, ink: Color32) -> bool {
    let r = Rect::from_center_size(at, vec2(size, size));
    let resp = ui.interact(r, Id::new(("float", id)), Sense::click());
    let round = if resp.is_pointer_button_down_on() { size * 0.22 } else if size > 56.0 { 20.0 } else { size / 2.0 };
    ui.painter().rect_filled(r.translate(vec2(0.0, 2.0)), round, Color32::from_black_alpha(45));
    ui.painter().rect_filled(r, round, fill);
    icon(ui.painter(), ic, r.shrink(size * 0.28), ink);
    resp.clicked()
}

impl App {
    /// The map: of the open file, or of a new empty point list.
    pub(super) fn open_map(&mut self) {
        if self.data.is_none() {
            self.new_points();
        }
        self.page = Page::Plan;
    }

    fn new_points(&mut self) {
        let dir = crate::files_root().join("Documents/GeoPoints");
        let name = (1..).map(|i| format!("field-{i}.txt")).find(|n| !dir.join(n).exists()).unwrap_or_default();
        self.data = Some(Data { name, pts: Vec::new(), skipped: 0, geo: self.proj.is_none(), north_first: false, from_header: true, bbox: (0.0, 0.0, 0.0, 0.0) });
        self.draft = None;
        self.field_file = None;
        self.dxf = None;
        self.sel = None;
        self.sel_wgs = None;
        self.fit = true;
    }

    /// Adds a point and saves the list. False if it could not be placed.
    pub(super) fn add_point(&mut self, ctx: &Context, at: At, z: f64, note: &str, show: bool) -> bool {
        if self.data.is_none() {
            self.new_points();
        }
        let Some(d) = &mut self.data else { return false };
        let (e, n) = match at {
            At::Plan(e, n) => (e, n),
            At::World(lat, lon) => {
                let b = d.bbox;
                let degrees = b.0.abs().max(b.1.abs()) <= 180.0 && b.2.abs().max(b.3.abs()) <= 90.0;
                let ok = d.geo || self.proj.is_some() || degrees;
                match ok.then(|| from_wgs84(self.proj.as_ref(), &self.wgs, d.geo, lat, lon)).flatten() {
                    Some(v) => v,
                    None => {
                        self.toast(ctx, "Choose your source CRS in Settings to add this point", true);
                        return false;
                    }
                }
            }
        };
        // 7 decimals of a degree is about 1 cm; grid values keep millimetres.
        let k = if d.geo || (e.abs() <= 180.0 && n.abs() <= 90.0 && self.proj.is_none()) { 1e7 } else { 1e3 };
        let number = d.pts.iter().filter_map(|p| p.p.parse::<u64>().ok()).max().map_or(d.pts.len() as u64 + 1, |m| m + 1);
        d.pts.push(Pt { p: number.to_string(), e: (e * k).round() / k, n: (n * k).round() / k, z, d: note.trim().to_string() });
        d.bbox = bounds(&d.pts);
        let i = d.pts.len() - 1;
        if show {
            self.sel = Some(i);
            (self.cx, self.cy) = (e, n);
            self.update_sel();
        }
        self.persist(ctx);
        true
    }

    /// Writes the points to Documents/GeoPoints; an opened file is copied, never overwritten.
    fn persist(&mut self, ctx: &Context) {
        let Some(d) = &self.data else { return };
        let dir = crate::files_root().join("Documents/GeoPoints");
        let path = self.field_file.clone().unwrap_or_else(|| {
            let stem = d.name.rsplit_once('.').map_or(d.name.as_str(), |s| s.0);
            let base = if stem.starts_with("field-") || stem.ends_with("-field") { stem.to_string() } else { format!("{stem}-field") };
            (1..).map(|i| dir.join(if i == 1 { format!("{base}.txt") } else { format!("{base}-{i}.txt") })).find(|p| !p.exists()).unwrap_or_default()
        });
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let text = to_text(d);
        // The private Recent copy is written even before file access is allowed.
        let _ = recent_add(&name, &text);
        self.recent = recent_list();
        self.draft = Some((name.clone(), text.clone()));
        self.preview = None;
        if let Some(d) = &mut self.data {
            d.name = name;
        }
        if !crate::has_files() {
            crate::ask_files();
            self.toast(ctx, "Allow file access to save points to Documents/GeoPoints", true);
            return;
        }
        match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text)) {
            Ok(()) => {
                self.saved_as = Some(path.clone());
                self.field_file = Some(path);
                self.files = None;
            }
            Err(e) => self.toast(ctx, format!("Could not save: {e}"), true),
        }
    }

    pub(super) fn delete_point(&mut self, ctx: &Context, i: usize) {
        let Some(d) = &mut self.data else { return };
        if i >= d.pts.len() {
            return;
        }
        d.pts.remove(i);
        d.bbox = bounds(&d.pts);
        self.sel = None;
        self.sel_wgs = None;
        self.persist(ctx);
    }

    pub(super) fn set_note(&mut self, ctx: &Context, text: &str) {
        let Some(p) = self.sel.and_then(|i| self.data.as_mut()?.pts.get_mut(i)) else { return };
        p.d = text.trim().to_string();
        self.persist(ctx);
    }

    pub(super) fn typed_point(&mut self, ctx: &Context, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        match typed(text) {
            Some(Typed::Degrees { lat, lon, note }) => {
                self.add_point(ctx, At::World(lat, lon), 0.0, &note, true);
            }
            Some(Typed::Grid { e, n, note }) => {
                let grid = self.proj.is_some() && self.data.as_ref().is_none_or(|d| !d.geo);
                if grid {
                    self.add_point(ctx, At::Plan(e, n), 0.0, &note, true);
                } else {
                    self.toast(ctx, "For East, North values choose your source CRS in Settings", true);
                }
            }
            None => self.toast(ctx, "Use: latitude, longitude, note", true),
        }
    }

    fn capture(&mut self, ctx: &Context) {
        match fresh_fix() {
            Some((lat, lon, acc, alt)) => {
                if self.add_point(ctx, At::World(lat, lon), alt, "", true) {
                    self.toast(ctx, format!("Point added, accuracy \u{b1}{acc:.0} m"), acc > WORST);
                }
            }
            None if crate::location_state() != 1 => crate::ask_location(),
            None => self.toast(ctx, "Waiting for your position\u{2026}", false),
        }
    }

    pub(super) fn stop_recording(&mut self) {
        if self.rec.take().is_some() {
            crate::keep_awake(false);
        }
    }

    /// Photo results and automatic recording.
    pub(super) fn field_poll(&mut self, ctx: &Context) {
        let photo = PHOTO.lock().unwrap().take();
        if let Some((lat, lon, alt, name)) = photo {
            if lat.is_finite() && lon.is_finite() {
                if self.add_point(ctx, At::World(lat, lon), if alt.is_finite() { alt } else { 0.0 }, &name, true) {
                    self.page = Page::Plan;
                }
            } else {
                self.toast(ctx, "That photo has no location, or Android removed it", true);
            }
        }
        let Some(mut r) = self.rec else { return };
        let Some((lat, lon, acc, alt)) = fresh_fix() else { return };
        let now = ctx.input(|i| i.time);
        let due = match r.last {
            None => true,
            Some(_) if r.by_time => now - r.at >= SECONDS[r.every],
            Some(last) => ground_distance(last, (lat, lon)) >= METRES[r.every],
        };
        if due && acc <= WORST && self.add_point(ctx, At::World(lat, lon), alt, "track", false) {
            (r.last, r.at, r.added) = (Some((lat, lon)), now, r.added + 1);
            self.rec = Some(r);
        }
    }

    fn export_points(&mut self, ctx: &Context, ext: &str) {
        let Some(d) = self.data.as_ref().filter(|d| !d.pts.is_empty()) else {
            self.toast(ctx, "No points to export", true);
            return;
        };
        let Some(ll) = d.pts.iter().map(|p| to_wgs84(self.proj.as_ref(), &self.wgs, d.geo, p.e, p.n)).collect::<Option<Vec<_>>>() else {
            self.toast(ctx, "Choose your source CRS in Settings to export", true);
            return;
        };
        if !crate::has_files() {
            crate::ask_files();
            return;
        }
        let text = match ext {
            "csv" => export::csv(&d.pts, &ll),
            "kml" => export::kml(&d.pts, &ll),
            _ => export::gpx(&d.pts, &ll),
        };
        let dir = crate::files_root().join("Documents/GeoPoints/export");
        let stem = d.name.rsplit_once('.').map_or(d.name.as_str(), |s| s.0);
        let path = dir.join(format!("{stem}.{ext}"));
        match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text)) {
            Ok(()) => {
                self.files = None;
                self.toast(ctx, format!("Saved to {}", path.display()), false);
                crate::share(&path);
            }
            Err(e) => self.toast(ctx, format!("Could not export: {e}"), true),
        }
    }

    pub(super) fn map_controls(&mut self, ui: &mut Ui, p: Pal) {
        let r = self.rect;
        let tonal = p.panel;
        let x = r.max.x - 44.0;
        let add = pos2(x, r.max.y - 48.0);
        if float_btn(ui, "add", "add", add, 64.0, p.accent, p.on) {
            self.sheet = Sheet::Add;
            self.pending = None;
            self.show_opts = false;
        }
        let step = |i: f32| add - vec2(0.0, 26.0 + 58.0 * i);
        if float_btn(ui, "me", "map-pin", step(1.0), 48.0, tonal, Color32::from_rgb(37, 99, 235)) {
            let geo = self.data.as_ref().is_some_and(|d| d.geo);
            match self.my_plan_pos(geo) {
                Some((e, n)) => (self.cx, self.cy) = (e, n),
                None if crate::location_state() != 1 => crate::ask_location(),
                None => self.toast(ui.ctx(), "Waiting for your position\u{2026}", false),
            }
        }
        if float_btn(ui, "fit", "expand", step(2.0), 48.0, tonal, p.text) {
            self.fit = true;
        }
        if float_btn(ui, "layers", "map", step(3.0), 48.0, tonal, p.text) {
            self.sheet = Sheet::Layers;
            self.show_opts = false;
        }
        if float_btn(ui, "more", "more", step(4.0), 48.0, tonal, p.text) {
            self.sheet = Sheet::More;
            self.show_opts = false;
        }
        if self.show_opts && float_btn(ui, "close", "xmark", step(5.0), 48.0, p.accent, p.on) {
            self.show_opts = false;
        }
        if let Some(rec) = self.rec {
            let text = format!("Recording  \u{b7}  {} points  \u{b7}  Stop", rec.added);
            let g = ui.painter().layout_no_wrap(text, FontId::new(14.0, bold()), Color32::WHITE);
            let chip = Rect::from_center_size(pos2(r.center().x, r.min.y + 30.0), vec2(g.size().x + 32.0, 40.0));
            ui.painter().rect_filled(chip, 20.0, Color32::from_rgb(220, 38, 38));
            ui.painter().galley(chip.center() - g.size() / 2.0, g, Color32::WHITE);
            if ui.interact(chip, Id::new("rec-chip"), Sense::click()).clicked() {
                self.stop_recording();
            }
        }
    }

    pub(super) fn sheets(&mut self, ctx: &Context, p: Pal) {
        let r = self.rect;
        if let Some((e, n)) = self.pending {
            let w = (r.width() - 24.0).min(420.0);
            egui::Area::new(Id::new("pending")).order(egui::Order::Foreground).pivot(Align2::CENTER_BOTTOM).fixed_pos(r.center_bottom() - vec2(0.0, 12.0)).show(ctx, |ui| {
                card(p).corner_radius(24.0).show(ui, |ui| {
                    ui.set_width(w - 30.0);
                    ui.label(RichText::new("Add a point here?").font(FontId::new(16.0, bold())));
                    ui.horizontal(|ui| {
                        if big_btn(ui, "check", "Add", p).clicked() {
                            self.pending = None;
                            self.add_point(ui.ctx(), At::Plan(e, n), 0.0, "", true);
                        }
                        if ui.add_sized(vec2(96.0, 48.0), egui::Button::new("Cancel")).clicked() {
                            self.pending = None;
                        }
                    });
                });
            });
        }
        if self.sheet == Sheet::None {
            return;
        }
        let was = self.sheet;
        // The tap that opened the sheet must not close it.
        let id = Id::new("sheet-shown");
        let pass = ctx.cumulative_pass_nr();
        let opened = ctx.data(|d| d.get_temp::<u64>(id)).is_none_or(|last| pass > last + 1);
        ctx.data_mut(|d| d.insert_temp(id, pass));
        let w = r.width().min(560.0);
        let area = egui::Area::new(Id::new("sheet")).order(egui::Order::Foreground).pivot(Align2::CENTER_BOTTOM).fixed_pos(r.center_bottom()).show(ctx, |ui| {
            Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).corner_radius(egui::CornerRadius { nw: 28, ne: 28, sw: 0, se: 0 }).inner_margin(12.0).show(ui, |ui| {
                ui.set_width(w - 26.0);
                ui.spacing_mut().item_spacing.y = 3.0;
                let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
                ui.painter().rect_filled(Rect::from_center_size(bar.center_top() + vec2(0.0, 3.0), vec2(36.0, 4.0)), 2.0, p.muted);
                egui::ScrollArea::vertical().max_height((r.height() - 90.0).max(120.0)).show(ui, |ui| match was {
                    Sheet::Add => self.add_sheet(ui, p),
                    Sheet::Record => self.record_sheet(ui, p),
                    Sheet::Layers => self.layer_sheet(ui, p),
                    Sheet::More => self.more_sheet(ui, p),
                    Sheet::None => {}
                });
            });
        });
        // A tap outside closes the sheet.
        let outside = ctx.input(|i| i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|q| !area.response.rect.contains(q)));
        if outside && self.sheet == was && !opened {
            self.sheet = Sheet::None;
        }
    }

    fn add_sheet(&mut self, ui: &mut Ui, p: Pal) {
        let fix = fresh_fix().map_or("Waiting for your position".to_string(), |f| format!("Accuracy \u{b1}{:.0} m", f.2));
        if row(ui, "map-pin", "My location", &fix, Tail::Chevron, true, false, p) {
            self.sheet = Sheet::None;
            self.capture(ui.ctx());
        }
        if row(ui, "drag-hand-gesture", "Record while moving", "Every few metres or seconds", Tail::Chevron, false, false, p) {
            self.sheet = Sheet::Record;
        }
        if cfg!(target_os = "android") {
            if row(ui, "edit", "Type coordinates", "Decimal, DMS, DMM or East, North", Tail::Chevron, false, false, p) {
                self.sheet = Sheet::None;
                crate::edit_text(crate::EDIT_POINT, "Lat, Lon, Note", "", true, self.dark);
            }
            if row(ui, "page", "From a photo", "Uses the location stored in the picture", Tail::Chevron, false, false, p) {
                self.sheet = Sheet::None;
                crate::pick_photo();
            }
        }
        row(ui, "select-window", "Pick on the map", "Long-press the spot", Tail::None, false, true, p);
    }

    fn record_sheet(&mut self, ui: &mut Ui, p: Pal) {
        let mut r = self.rec.unwrap_or(Rec { by_time: cfg_num("rec_time", 0.0) > 0.5, every: cfg_num("rec_every", 1.0) as usize % 4, last: None, at: 0.0, added: 0 });
        ui.label(RichText::new("Record while moving").font(FontId::new(17.0, bold())));
        ui.add_space(6.0);
        if let Some(i) = segmented(ui, &["By distance", "By time"], r.by_time as usize, p) {
            r.by_time = i == 1;
            cfg_set("rec_time", i);
            if self.rec.is_some() {
                self.rec = Some(r);
            }
        }
        let steps: &[&str] = if r.by_time { &["5 s", "10 s", "30 s", "60 s"] } else { &["5 m", "10 m", "25 m", "50 m"] };
        if let Some(i) = segmented(ui, steps, r.every, p) {
            r.every = i;
            cfg_set("rec_every", i);
            if self.rec.is_some() {
                self.rec = Some(r);
            }
        }
        ui.label(RichText::new("Keep GeoPoints open. The screen stays on while recording.").size(13.0).color(p.muted));
        ui.add_space(6.0);
        let on = self.rec.is_some();
        if big_btn(ui, if on { "xmark" } else { "check" }, if on { "Stop" } else { "Start" }, p).clicked() {
            self.sheet = Sheet::None;
            if on {
                self.stop_recording();
            } else {
                if crate::location_state() != 1 {
                    crate::ask_location();
                }
                self.rec = Some(r);
                crate::keep_awake(true);
            }
        }
    }

    fn layer_sheet(&mut self, ui: &mut Ui, p: Pal) {
        let n = map::LAYERS.len();
        for (i, name) in map::LAYERS.iter().enumerate() {
            let sub = ["Grid, no internet needed", "Light or dark with the app", "Aerial imagery", "Contours and terrain"][i];
            let ic = if self.layer == i { "check" } else { "map" };
            if row(ui, ic, name, sub, Tail::None, i == 0, i + 1 == n, p) {
                self.layer = i;
                cfg_set("layer", i);
                self.sheet = Sheet::None;
            }
        }
    }

    fn more_sheet(&mut self, ui: &mut Ui, p: Pal) {
        if row(ui, "eye", "Display options", "Line, labels, grid, scale bar", Tail::Chevron, true, false, p) {
            self.sheet = Sheet::None;
            self.show_opts = true;
        }
        if row(ui, "select-window", "Zoom to a window", "Drag a box on the map", Tail::Chevron, false, false, p) {
            self.sheet = Sheet::None;
            self.mode = Mode::Win;
        }
        if row(ui, "page", "DXF drawing", "Add one, or choose its layers", Tail::Chevron, false, false, p) {
            self.sheet = Sheet::None;
            if self.dxf.is_some() {
                self.dxf_panel = true;
            } else {
                self.adding_dxf = true;
                crate::pick_file();
            }
        }
        ui.label("Export and share");
        if let Some(i) = segmented(ui, &["CSV", "KML", "GPX"], usize::MAX, p) {
            self.sheet = Sheet::None;
            self.export_points(ui.ctx(), ["csv", "kml", "gpx"][i]);
        }
        if row(ui, "add", "New point list", "Start an empty field file", Tail::Chevron, true, true, p) {
            self.sheet = Sheet::None;
            self.stop_recording();
            self.new_points();
        }
    }
}
