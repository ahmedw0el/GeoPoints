#![allow(deprecated)]
use crate::{dxf, icons, map, model::*, text::rtl, BACK, CTX, EDITED, HOME, INBOX};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Context, FontFamily, FontId, Frame, Id, Layout, Margin, Pos2, Rect, RichText,
    Sense, Shape, Stroke, StrokeKind, Ui,
};
use proj4rs::Proj;
use std::sync::{atomic::Ordering, Arc};

mod field;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Plan,
    Settings,
    About,
    WhatsNew,
    File,
    Review,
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
        Pal { canvas: c(12, 17, 23), bg: c(17, 22, 29), panel: c(24, 30, 38), card: c(31, 38, 48), line: c(50, 61, 75), text: c(221, 228, 235), muted: c(134, 148, 165), accent: c(232, 163, 61), accent2: c(79, 195, 214), on: c(17, 22, 29), grid: a(120, 150, 180, 30), major: a(120, 150, 180, 70) }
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
    f.font_data.insert("ps".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/GoogleSansFlex-Regular.ttf"))));
    f.font_data.insert("psb".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/GoogleSansFlex-Title.ttf"))));
    f.font_data.insert("ar".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/NotoSansArabic-Regular.ttf"))));
    f.families.insert(FontFamily::Proportional, vec!["ps".into(), "ar".into()]);
    f.families.insert(FontFamily::Monospace, vec!["ps".into(), "ar".into()]);
    f.families.insert(bold(), vec!["psb".into(), "ar".into()]);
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
        s.interaction.selectable_labels = false;
    });
}

fn apply_theme(ctx: &Context, dark: bool, p: Pal) {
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
        w.corner_radius = 3.0.into();
    }
    ctx.set_visuals(v);
}

fn icon(pt: &egui::Painter, name: &str, r: Rect, col: Color32) {
    let Some((_, a)) = icons::ICONS.iter().find(|(n, _)| *n == name) else { return };
    let ctx = pt.ctx();
    let id = Id::new(("sym", name));
    let tex = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let img = egui::ColorImage::new([96, 96], a.iter().map(|&v| Color32::from_white_alpha(v)).collect());
        let t = ctx.load_texture(name.to_string(), img, Default::default());
        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    let side = r.width().min(r.height()) * 1.1;
    pt.image(tex.id(), Rect::from_center_size(r.center(), vec2(side, side)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), col);
}

fn icon_btn(ui: &mut Ui, name: &str, size: f32, active: bool, p: Pal) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if ui.is_rect_visible(r) {
        if active || resp.hovered() {
            ui.painter().rect_filled(r, 3.0, if active { p.accent } else { p.bg });
        }
        icon(ui.painter(), name, r.shrink(size * 0.22), if active { p.on } else { p.text });
    }
    resp
}

/// Great-circle distance in metres between two (latitude, longitude) pairs.
fn ground_distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la, lb) = (a.0.to_radians(), b.0.to_radians());
    let h = ((lb - la) / 2.0).sin().powi(2) + la.cos() * lb.cos() * ((b.1 - a.1).to_radians() / 2.0).sin().powi(2);
    2.0 * 6_371_008.8 * h.sqrt().min(1.0).asin()
}

fn distance_text(m: f64, imperial: bool) -> String {
    let (v, unit, big, big_unit) = if imperial { (m / 0.3048, "ft", 5280.0, "mi") } else { (m, "m", 1000.0, "km") };
    if v >= big {
        format!("{:.2} {big_unit}", v / big)
    } else if v < 10.0 {
        format!("{v:.1} {unit}")
    } else {
        format!("{v:.0} {unit}")
    }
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

#[derive(Clone, Copy, Default)]
struct Scroll {
    offset: f32,
    max: f32,
    dragging: bool,
    flinging: bool,
    pass: u64,
    area: Option<Rect>,
    /// Recent (time, finger y) samples of the current drag.
    trail: [(f64, f32); 8],
    count: usize,
}

/// Vertical scroll area: the content follows the finger 1:1, and after release Android's own
/// fling curve (OverScroller, run in Kotlin) moves it. It never scrolls past the content.
fn scroll(ui: &mut Ui, salt: &str, add: impl FnOnce(&mut Ui)) {
    let id = ui.id().with(salt);
    let mut s: Scroll = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let (down, start, delta, vel, decided) = ui.input(|i| (i.pointer.primary_down(), i.pointer.press_origin(), i.pointer.delta().y, i.pointer.velocity().y, i.pointer.is_decidedly_dragging()));
    let ppp = ui.ctx().pixels_per_point();
    let pass = ui.ctx().cumulative_pass_nr();
    // A fling does not survive leaving the page.
    if pass > s.pass + 1 {
        s.flinging = false;
        s.dragging = false;
    }
    s.pass = pass;
    let mut moved = false;
    if down {
        // Touching the screen catches a moving list.
        if s.flinging {
            crate::stop_fling();
            s.flinging = false;
        }
        if decided && start.zip(s.area).is_some_and(|(p, a)| a.contains(p) && ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id())) {
            // Include the distance travelled before the drag was recognised.
            let first = if s.dragging { delta } else { ui.input(|i| i.pointer.interact_pos().map_or(0.0, |p| p.y - start.map_or(p.y, |o| o.y))) };
            s.offset -= first;
            if let Some(q) = ui.input(|i| i.pointer.interact_pos()) {
                if !s.dragging {
                    s.count = 0;
                }
                s.trail[s.count % 8] = (ui.input(|i| i.time), q.y);
                s.count += 1;
            }
            s.dragging = true;
            moved = true;
        }
    } else {
        if s.dragging {
            s.dragging = false;
            // The speed at the end of the swipe (last 50 ms); egui's own average over 100 ms lags behind a flick.
            let now = ui.input(|i| i.time);
            let held = &s.trail[..s.count.min(8)];
            let newest = held.iter().copied().max_by(|a, b| a.0.total_cmp(&b.0));
            let oldest = held.iter().copied().filter(|a| newest.is_some_and(|n| n.0 - a.0 <= 0.05)).min_by(|a, b| a.0.total_cmp(&b.0));
            let vel = match (oldest, newest) {
                (Some(a), Some(b)) if b.0 - a.0 > 0.008 && now - b.0 < 0.06 => (b.1 - a.1) / (b.0 - a.0) as f32,
                _ => vel,
            };
            if vel.abs() > 50.0 {
                s.flinging = crate::start_fling(s.offset * ppp, -vel * ppp, s.max * ppp);
            }
        }
        if s.flinging {
            match crate::fling_step() {
                Some(y) => {
                    s.offset = y / ppp;
                    moved = true;
                    ui.ctx().request_repaint();
                }
                None => s.flinging = false,
            }
        }
    }
    let mut area = egui::ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink([false, false])
        .scroll_source(egui::scroll_area::ScrollSource { drag: egui::scroll_area::DragScroll::Never, ..Default::default() });
    if moved {
        s.offset = s.offset.clamp(0.0, s.max);
        area = area.vertical_scroll_offset(s.offset);
    }
    let out = area.show(ui, add);
    s.offset = out.state.clamped_offset().y;
    s.max = (out.content_size.y - out.inner_rect.height()).max(0.0);
    s.area = Some(out.inner_rect);
    ui.data_mut(|d| d.insert_temp(id, s));
}

/// Read-only file lines. Only the visible rows are drawn, so big files scroll smoothly.
fn lines_view(ui: &mut Ui, text: &str, p: Pal) {
    const H: f32 = 20.0;
    let total = text.lines().count();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), total as f32 * H), Sense::hover());
    let clip = ui.clip_rect();
    let first = ((clip.top() - r.top()) / H).max(0.0) as usize;
    let count = (clip.height() / H) as usize + 2;
    let pa = ui.painter_at(r.intersect(clip));
    for (i, l) in text.lines().enumerate().skip(first).take(count) {
        pa.text(pos2(r.left() + 4.0, r.top() + i as f32 * H), Align2::LEFT_TOP, rtl(&l.replace('\t', "    ")), FontId::new(13.0, FontFamily::Monospace), p.text);
    }
}

fn recent_dir() -> std::path::PathBuf {
    crate::cfg_path().with_file_name("geopoints-recent")
}

/// Newest first.
fn recent_list() -> Vec<String> {
    std::fs::read_to_string(recent_dir().join(".index")).unwrap_or_default().lines().map(String::from).collect()
}

fn recent_add(name: &str, text: &str) -> std::io::Result<()> {
    let dir = recent_dir();
    std::fs::create_dir_all(&dir)?;
    let name = name.replace(['/', '\\', '\n'], "_");
    std::fs::write(dir.join(&name), text)?;
    let mut l = recent_list();
    l.retain(|n| *n != name);
    l.insert(0, name);
    for old in l.split_off(l.len().min(8)) {
        let _ = std::fs::remove_file(dir.join(old));
    }
    std::fs::write(dir.join(".index"), l.join("\n"))
}

const STEPS: &[(&str, f64)] = &[("Auto", 0.0), ("0.1", 0.1), ("0.5", 0.5), ("1", 1.0), ("5", 5.0), ("10", 10.0), ("25", 25.0), ("50", 50.0), ("100", 100.0), ("500", 500.0), ("1000", 1000.0)];
const STYLES: [&str; 3] = ["Lines", "Dots", "Crosses"];
const THEMES: [&str; 7] = ["Classic", "Dynamic", "Ocean", "Forest", "Violet", "Rose", "Custom"];

fn seed(i: usize, hue: f32) -> Color32 {
    let c = Color32::from_rgb;
    match i {
        1 => crate::dynamic_color().map_or(c(103, 80, 164), |v| c((v >> 16) as u8, (v >> 8) as u8, v as u8)),
        2 => c(0, 108, 170),
        3 => c(56, 125, 68),
        4 => c(120, 82, 190),
        5 => c(184, 58, 104),
        6 => egui::ecolor::Hsva::new(hue, 0.75, 0.65, 1.0).into(),
        _ => c(234, 88, 12),
    }
}

fn head(ui: &mut Ui, t: &str, p: Pal) {
    ui.add_space(22.0);
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(RichText::new(t).font(FontId::new(17.0, bold())).color(p.accent));
    });
    ui.add_space(8.0);
}

/// Corners of an item in a grouped list: large outside, small between items.
fn corners(first: bool, last: bool) -> egui::CornerRadius {
    let (t, b) = (if first { 24 } else { 4 }, if last { 24 } else { 4 });
    egui::CornerRadius { nw: t, ne: t, sw: b, se: b }
}

fn group(p: Pal, first: bool, last: bool) -> Frame {
    Frame::new().fill(p.card).corner_radius(corners(first, last)).inner_margin(16.0)
}

/// Connected button group: the selected segment becomes fully round.
fn segmented(ui: &mut Ui, items: &[&str], sel: usize, p: Pal) -> Option<usize> {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
    let w = r.width() / items.len() as f32;
    let mut out = None;
    for (i, t) in items.iter().enumerate() {
        let c = Rect::from_min_size(pos2(r.min.x + i as f32 * w, r.min.y), vec2(w - 3.0, 48.0));
        let on = i == sel;
        if ui.interact(c, ui.id().with((items[0], i)), Sense::click()).clicked() {
            out = Some(i);
        }
        ui.painter().rect_filled(c, if on { 24.0 } else { 8.0 }, if on { p.accent } else { p.bg });
        ui.painter().text(c.center(), Align2::CENTER_CENTER, *t, FontId::new(15.0, bold()), if on { p.on } else { p.text });
    }
    out
}

#[derive(Clone, Copy)]
enum Tail {
    None,
    Chevron,
    Switch(bool),
}

#[allow(clippy::too_many_arguments)]
fn row(ui: &mut Ui, ic: &str, title: &str, sub: &str, tail: Tail, first: bool, last: bool, p: Pal) -> bool {
    let w = ui.available_width();
    let right = match tail {
        Tail::None => 16.0,
        Tail::Chevron => 48.0,
        Tail::Switch(_) => 80.0,
    };
    let g = ui.painter().layout(sub.to_owned(), FontId::new(13.0, FontFamily::Proportional), p.muted, w - 72.0 - right);
    let h = (g.size().y + 50.0).max(72.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let pt = ui.painter();
    let down = !matches!(tail, Tail::None) && resp.is_pointer_button_down_on();
    pt.rect_filled(r, if down { corners(true, true) } else { corners(first, last) }, p.card);
    let c = pos2(r.min.x + 36.0, r.center().y);
    pt.circle_filled(c, 20.0, p.card.lerp_to_gamma(p.muted, 0.14));
    icon(pt, ic, Rect::from_center_size(c, vec2(20.0, 20.0)), p.accent);
    let x = r.min.x + 72.0;
    let top = r.center().y - (22.0 + g.size().y) / 2.0;
    pt.text(pos2(x, top + 10.0), Align2::LEFT_CENTER, title, FontId::new(16.0, bold()), p.text);
    pt.galley(pos2(x, top + 22.0), g, p.muted);
    match tail {
        Tail::None => {}
        Tail::Chevron => icon(pt, "chevron", Rect::from_center_size(r.right_center() - vec2(24.0, 0.0), vec2(18.0, 18.0)), p.muted),
        Tail::Switch(on) => {
            let s = Rect::from_center_size(r.right_center() - vec2(42.0, 0.0), vec2(52.0, 32.0));
            pt.rect(s, 16.0, if on { p.accent } else { p.bg }, Stroke::new(2.0, if on { p.accent } else { p.muted }), StrokeKind::Inside);
            pt.circle_filled(pos2(if on { s.max.x - 16.0 } else { s.min.x + 16.0 }, s.center().y), if on { 12.0 } else { 8.0 }, if on { p.on } else { p.muted });
        }
    }
    resp.clicked()
}

/// Miniature of the app in the chosen colors.
fn preview(ui: &mut Ui, p: Pal) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 130.0), Sense::hover());
    let pt = ui.painter();
    pt.rect(r, 18.0, p.bg, Stroke::new(1.0, p.line), StrokeKind::Inside);
    pt.text(r.min + vec2(16.0, 20.0), Align2::LEFT_CENTER, "Preview", FontId::new(15.0, bold()), p.text);
    for (i, w) in [0.7, 0.5].into_iter().enumerate() {
        pt.rect_filled(Rect::from_min_size(r.min + vec2(12.0, 38.0 + i as f32 * 26.0), vec2(r.width() * w, 20.0)), 8.0, p.card);
    }
    pt.circle_filled(r.right_bottom() - vec2(30.0, 50.0), 17.0, p.accent);
    for i in 0..3 {
        let c = pos2(r.min.x + r.width() * (i as f32 + 0.5) / 3.0, r.max.y - 15.0);
        pt.rect_filled(Rect::from_center_size(c, vec2(if i == 2 { 44.0 } else { 14.0 }, 14.0)), 7.0, if i == 2 { p.accent } else { p.muted });
    }
}

/// Folders first, then point files; hidden entries are skipped.
fn list_dir(dir: &std::path::Path) -> Vec<(String, bool)> {
    let mut v: Vec<(String, bool)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path().is_dir()))
        .filter(|(n, folder)| {
            let ext = n.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            !n.starts_with('.') && (*folder || ["txt", "csv", "kml", "gpx", "xyz", "pts"].contains(&ext.as_str()))
        })
        .collect();
    v.sort_by_key(|(n, folder)| (!*folder, n.to_lowercase()));
    v
}

fn file_row(ui: &mut Ui, name: &str, folder: bool, p: Pal) -> bool {
    let full = ui.available_width();
    let (area, resp) = ui.allocate_exact_size(vec2(full, 52.0), Sense::click());
    if !ui.is_rect_visible(area) {
        return false;
    }
    let r = area.shrink2(vec2(12.0, 0.0));
    let pt = ui.painter_at(r);
    pt.rect(r, 12.0, p.card, Stroke::new(1.0, p.line), StrokeKind::Inside);
    icon(&pt, if folder { "folder" } else { "page" }, Rect::from_center_size(pos2(r.min.x + 26.0, r.center().y), vec2(22.0, 22.0)), if folder { p.muted } else { p.accent });
    let label = if folder { format!("{name}/") } else { name.to_string() };
    pt.text(pos2(r.min.x + 50.0, r.center().y), Align2::LEFT_CENTER, rtl(&label), FontId::new(15.0, FontFamily::Proportional), p.text);
    resp.clicked()
}

#[derive(Clone, Copy)]
enum Act {
    Open,
    Edit,
    Delete,
    Share,
}

/// MD3 list item with an overflow menu.
fn list_item(ui: &mut Ui, ic: &str, name: &str, p: Pal) -> Option<Act> {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::click());
    if !ui.is_rect_visible(r) {
        return None;
    }
    let pt = ui.painter_at(r);
    if resp.hovered() {
        pt.rect_filled(r, 0.0, p.card);
    }
    pt.circle_filled(pos2(r.min.x + 36.0, r.center().y), 20.0, p.card);
    icon(&pt, ic, Rect::from_center_size(pos2(r.min.x + 36.0, r.center().y), vec2(22.0, 22.0)), p.accent);
    let text = pt.with_clip_rect(r.with_max_x(r.max.x - 56.0));
    let kind = format!("{} file", name.rsplit('.').next().unwrap_or("").to_uppercase());
    text.text(pos2(r.min.x + 72.0, r.center().y - 10.0), Align2::LEFT_CENTER, rtl(name), FontId::new(16.0, FontFamily::Proportional), p.text);
    text.text(pos2(r.min.x + 72.0, r.center().y + 12.0), Align2::LEFT_CENTER, kind, FontId::new(13.0, FontFamily::Proportional), p.muted);
    pt.line_segment([pos2(r.min.x + 72.0, r.max.y - 0.5), pos2(r.max.x, r.max.y - 0.5)], Stroke::new(1.0, p.line));
    let more = Rect::from_center_size(pos2(r.max.x - 28.0, r.center().y), vec2(48.0, 48.0));
    let menu = ui.interact(more, resp.id.with("more"), Sense::click());
    icon(ui.painter(), "more", more.shrink(13.0), p.muted);
    let mut out = resp.clicked().then_some(Act::Open);
    egui::Popup::menu(&menu).show(|ui| {
        ui.set_min_width(160.0);
        for (ic, label, a) in [("edit", "Edit", Act::Edit), ("delete", "Delete", Act::Delete), ("share", "Share", Act::Share)] {
            let (r, resp) = ui.allocate_exact_size(vec2(160.0, 48.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, 8.0, p.bg);
            }
            icon(ui.painter(), ic, Rect::from_center_size(pos2(r.min.x + 24.0, r.center().y), vec2(20.0, 20.0)), p.text);
            ui.painter().text(pos2(r.min.x + 48.0, r.center().y), Align2::LEFT_CENTER, label, FontId::new(15.0, FontFamily::Proportional), p.text);
            if resp.clicked() {
                out = Some(a);
                ui.close();
            }
        }
    });
    out
}

const MARKS: [f32; 4] = [3.0, 4.0, 6.0, 8.0];

const LOG: &[(&str, &str, &[&str])] = &[
    ("v0.19", "New map, field points and smoother scrolling", &[
        "New map look: sharper street maps (light and dark), satellite imagery, topographic and plan-only views.",
        "Floating map buttons replace the bottom toolbar. Pinch to zoom; other tools are under the three dots.",
        "Coarser map tiles show while sharp ones load, and degree files are no longer squashed north to south.",
        "Add points from your live position, by typing coordinates (decimal, DMS or DMM), from a photo's location, or by long-pressing the map.",
        "Record points automatically every few metres or seconds while GeoPoints stays open.",
        "Added points are saved to Documents/GeoPoints. Your original file is not changed.",
        "Edit a point's note or delete it from its card.",
        "Open GPX files. Export points as CSV, KML or GPX.",
        "FIXED: repeated swipes now build up speed, and a quick flick keeps its speed.",
        "FIXED: long file lists no longer draw rows that are off screen.",
        "Faster release build of the app.",
    ]),
    ("v0.18", "New Settings look", &[
        "Google Sans Flex typeface.",
        "Settings uses Material 3 grouped lists with a new App information section: What's New, About and Version.",
    ]),
    ("v0.17", "Recent list, file menu and new icons", &[
        "The top bar on Home shows Recent on the left, without the logo and app name.",
        "The + button is now a Material 3 Expressive floating action button.",
        "Icons are Material Symbols Rounded, filled on the selected tab.",
        "Recent files are a list view.",
        "Each file has a menu with Edit, Delete and Share, in Recent and in File.",
    ]),
    ("v0.16", "Refresh rate, new files and fixes", &[
        "Uses the screen's highest refresh rate (90, 120 Hz and above).",
        "The + button creates a new text file to type points in. Name it and tap Save: it goes to Documents/GeoPoints.",
        "Removed the map from Home, and the Plan view, Points review and Other locations buttons from File.",
        "File tab has a Back button inside folders.",
        "Plan view draws a thin line from your location to the selected point.",
        "FIXED: scrolling the coordinate system list also scrolled Settings.",
        "FIXED: the splash screen blinked.",
    ]),
    ("v0.15", "About", &[
        "About now shows: Designed by Eng. Ahmed Wael.",
    ]),
    ("v0.14", "Map on Home", &[
        "Home opens on a live map that follows your position, with an accuracy circle.",
        "Drag to pan, pinch or use + and - to zoom, tap the pin to return to your position.",
        "Switch between Street and Topographic. Recent files are in the Recent tab.",
        "Replaces the My location card.",
    ]),
    ("v0.13", "Live location", &[
        "Asks for location permission from the My location card on Home.",
        "Home shows live latitude, longitude and accuracy, plus E / N when a coordinate system is set.",
        "Plan view shows your position as a blue dot, with a button to centre on it.",
        "Location updates stop when the app is in the background.",
    ]),
    ("v0.12", "Phone files in the File tab", &[
        "The File tab lists your phone's folders and point files (TXT, CSV, KML, XYZ, PTS). Tap to open.",
        "Asks for file access: All files access on Android 11 and later, storage permission on Android 10.",
        "Back goes up one folder. Other locations opens the system picker for SD cards and Drive.",
    ]),
    ("v0.11", "Navigation bar and new Settings", &[
        "The menu button and sidebar are replaced by a bottom bar: Home, File and Settings.",
        "File tab: open a file, then go to Plan view or Points review.",
        "Settings redesigned in Material 3 Expressive, with Defaults, Appearance and Other.",
        "Mode: System, Light or Dark. AMOLED mode for pure black.",
        "App themes: Classic, Dynamic (Android 12+), Ocean, Forest, Violet, Rose and Custom hue, with a live preview.",
        "Other: Android app info, Reset all settings, and About. What's new now lives in About.",
    ]),
    ("v0.10", "Scrolling, editing and column order", &[
        "Scrolling follows your finger, with Android's own fling. The scroll speed setting is removed.",
        "FIXED: the file text could not be edited on Android. Edit text opens Android's own editor.",
        "P N E Z D files: choose the column order on Points review. UTM and many degree files are detected automatically.",
        "The custom coordinate system can now be typed on Android."]),
    ("v0.9", "Maps and Arabic", &[
        "Street and topographic map layers (needs internet and a source CRS).",
        "Arabic text, including Windows-1256 files.",
        "Black or white plan background.",
        "New home screen, scroll speed setting, no more scrolling past the end."]),
    ("v0.8", "Review and compact plan", &[
        "Review and edit a file before opening it; recent files on the home screen.",
        "Full-screen plan with a collapsible bottom toolbar and a point info popup.",
        "Line and labels are off by default; labels no longer overlap.",
        "Fixed the menu button, faster touch scrolling."]),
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

fn cfg_set(key: &str, v: impl std::fmt::Display) {
    let t = std::fs::read_to_string(crate::cfg_path()).unwrap_or_default();
    let mut l: Vec<String> = t.lines().filter(|l| l.split_once('=').is_some_and(|(k, _)| k != key)).map(String::from).collect();
    l.push(format!("{key}={v}"));
    let _ = std::fs::write(crate::cfg_path(), l.join("\n"));
}

fn cfg_num(key: &str, default: f32) -> f32 {
    let t = std::fs::read_to_string(crate::cfg_path()).unwrap_or_default();
    t.lines().find_map(|l| l.split_once('=').filter(|(k, _)| *k == key)?.1.trim().parse().ok()).unwrap_or(default)
}

fn save_cfg(dark: bool, crs: &str) {
    cfg_set("theme", if dark { "dark" } else { "light" });
    cfg_set("crs", crs);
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
    tm: usize,
    col: usize,
    hue: f32,
    amoled: bool,
    confirm: bool,
    saved_as: Option<std::path::PathBuf>,
    /// File awaiting delete confirmation, and whether it is a recent copy.
    doomed: Option<(std::path::PathBuf, bool)>,
    /// Time of the first frame.
    splash: Option<f64>,
    dir: std::path::PathBuf,
    files: Option<Vec<(String, bool)>>,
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
    pinching: bool,
    card_h: f32,
    /// 0 is metric, 1 is imperial.
    units: usize,
    dxf: Option<dxf::Drawing>,
    /// The picker was opened from the Add DXF button.
    adding_dxf: bool,
    dxf_panel: bool,
    /// Open the in-place editor on the next review frame.
    edit_now: bool,
    toast: Option<(String, bool, f64)>,
    draft: Option<(String, String)>,
    recent: Vec<String>,
    order: Order,
    preview: Option<String>,
    back: usize,
    layer: usize,
    tiles: map::Tiles,
    ins: (f32, f32, f32, f32),
    /// Screen stretch of north over east (degree plans only).
    ky: f64,
    /// Long-pressed spot waiting to be added (plan coordinates).
    pending: Option<(f64, f64)>,
    /// Where added points are saved.
    field_file: Option<std::path::PathBuf>,
    sheet: field::Sheet,
    rec: Option<field::Rec>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        let _ = CTX.set(cc.egui_ctx.clone());
        let (dark, crs) = load_cfg();
        let mut a = App {
            page: Page::Home, tm: cfg_num("mode", if std::fs::read_to_string(crate::cfg_path()).unwrap_or_default().contains("theme=light") { 1.0 } else { 0.0 }) as usize % 3, col: cfg_num("color", 0.0) as usize % 7, hue: cfg_num("hue", 0.55), amoled: cfg_num("amoled", 0.0) > 0.5, confirm: false, saved_as: None, doomed: None, splash: None, dir: crate::files_root(), files: None, dark, applied: None, crs: "auto".into(), crs_sel: "auto".into(), custom: String::new(),
            proj: None, wgs: wgs84(), proj_err: None, data: None, sel: None, sel_wgs: None, cx: 0.0, cy: 0.0, sc: 1.0, fit: false,
            mode: Mode::Pan, wstart: None, show_opts: false, rect: Rect::ZERO, pinching: false, card_h: 0.0, dxf: None, adding_dxf: false, dxf_panel: false, units: cfg_num("units", 0.0) as usize % 2, edit_now: false, toast: None, draft: None, recent: recent_list(), order: [Order::Auto, Order::Penzd, Order::Pnezd][cfg_num("order", 0.0) as usize % 3], preview: None, back: cfg_num("back", 0.0) as usize % 3, layer: cfg_num("layer", 1.0) as usize % map::LAYERS.len(), tiles: Default::default(), ins: (0.0, 0.0, 0.0, 0.0), ky: 1.0, pending: None, field_file: None, sheet: field::Sheet::None, rec: None,
            o: Opts { line: false, labels: false, desc: false, elev: false, grid: true, axis: false, scale: false, north: true, step: 0, style: 0, marker: 1 },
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

    fn apply_custom(&mut self) {
        let c = self.custom.trim().to_string();
        if c.is_empty() {
            return;
        }
        let c = if c.starts_with('+') { c } else { format!("EPSG:{}", c.trim_start_matches("EPSG:")) };
        self.apply_crs(c);
        save_cfg(self.dark, &self.crs);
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

    fn review(&mut self, name: String, bytes: Vec<u8>) {
        self.draft = Some((name, crate::text::decode(&bytes)));
        self.saved_as = None;
        self.preview = None;
        self.page = Page::Review;
    }

    fn open(&mut self, ctx: &Context) {
        let Some((name, text)) = &self.draft else { return };
        match load(name, text.as_bytes(), self.order) {
            Ok(d) => {
                let skipped = d.skipped;
                let saved = recent_add(name, text);
                self.recent = recent_list();
                let not_deg = !d.geo && self.proj.is_none() && (d.bbox.0.abs().max(d.bbox.1.abs()) > 180.0 || d.bbox.2.abs().max(d.bbox.3.abs()) > 90.0);
                self.data = Some(d);
                self.field_file = None;
                self.dxf = None;
                self.dxf_panel = false;
                self.sel = None;
                self.sel_wgs = None;
                self.pending = None;
                self.sheet = field::Sheet::None;
                self.stop_recording();
                self.fit = true;
                self.page = Page::Plan;
                if let Err(e) = saved {
                    self.toast(ctx, format!("Could not save to recent files: {e}"), true);
                } else if skipped > 0 {
                    self.toast(ctx, format!("{skipped} lines skipped. Check them in Points review."), true);
                } else if not_deg {
                    self.toast(ctx, "Coordinates are not degrees. Choose your source CRS in Settings for WGS84 values.", true);
                }
            }
            Err(e) => self.toast(ctx, e, true),
        }
    }

    fn poll(&mut self, ctx: &Context) {
        let r = INBOX.lock().unwrap().take();
        match r {
            Some(Ok((n, b))) => {
                let is_dxf = n.to_ascii_lowercase().ends_with(".dxf");
                if std::mem::take(&mut self.adding_dxf) && !is_dxf {
                    self.toast(ctx, "Choose a .dxf file", true);
                } else if is_dxf {
                    self.add_dxf(ctx, &b);
                } else {
                    self.review(n, b);
                }
            }
            Some(Err(e)) => self.toast(ctx, e, true),
            None => {}
        }
        let edited = EDITED.lock().unwrap().take();
        match edited {
            Some((crate::EDIT_FILE, t)) => {
                if let Some((_, text)) = &mut self.draft {
                    *text = t;
                    self.preview = None;
                }
                self.save_draft(ctx);
            }
            Some((crate::EDIT_NAME, t)) => {
                if let Some((name, _)) = &mut self.draft {
                    if !t.trim().is_empty() {
                        *name = t.trim().to_string();
                        self.preview = None;
                    }
                }
            }
            Some((crate::EDIT_POINT, t)) => self.typed_point(ctx, &t),
            Some((crate::EDIT_NOTE, t)) => self.set_note(ctx, &t),
            Some((crate::EDIT_CRS, t)) => {
                self.custom = t.trim().to_string();
                self.apply_custom();
            }
            _ => {}
        }
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            crate::read_path(f.path());
        }
        // NativeActivity delivers Back (button or edge swipe) as a key press.
        self.field_poll(ctx);
        let key = ctx.input(|i| i.key_pressed(egui::Key::BrowserBack));
        if BACK.swap(false, Ordering::Relaxed) | key {
            if self.page == Page::Plan && (self.sheet != field::Sheet::None || self.pending.is_some()) {
                self.sheet = field::Sheet::None;
                self.pending = None;
            } else if self.dxf_panel && self.page == Page::Plan {
                self.dxf_panel = false;
            } else if self.confirm {
                self.confirm = false;
            } else if self.page == Page::File && self.dir != crate::files_root() {
                self.dir.pop();
                self.files = None;
            } else if matches!(self.page, Page::About | Page::WhatsNew) {
                self.page = Page::Settings;
            } else if self.sel.is_some() && self.page == Page::Plan {
                self.sel = None;
            } else if self.page == Page::Home {
                crate::leave_app();
            } else {
                self.page = Page::Home;
            }
        }
    }

    fn header(&mut self, ui: &mut Ui, p: Pal) {
        let title = match self.page {
            Page::Home => "Recent".to_string(),
            Page::Plan => self.data.as_ref().map_or("Plan view".into(), |d| d.name.clone()),
            Page::Settings => "Settings".into(),
            Page::About => "About".into(),
            Page::WhatsNew => "What's New".into(),
            Page::Review => "Points review".into(),
            Page::File => "File".into(),
        };
        let (il, it, ir, _) = self.ins;
        egui::Panel::top("hdr")
            .exact_size(54.0 + it)
            .frame(Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin { left: (8.0 + il).min(120.0) as i8, right: (8.0 + ir).min(120.0) as i8, top: it.min(120.0) as i8, bottom: 0 }))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if self.page == Page::Plan {
                        let w = (ui.available_width() - 8.0).max(40.0);
                        let (r, resp) = ui.allocate_exact_size(vec2(w, 40.0), Sense::click());
                        let g = ui.painter().layout(rtl(&title), FontId::new(16.0, bold()), p.text, f32::INFINITY);
                        let tw = g.size().x.min(w - 44.0);
                        let chip = Rect::from_min_size(r.min, vec2(tw + 44.0, 40.0));
                        ui.painter().rect(chip, 10.0, p.card, Stroke::new(1.0, p.line), StrokeKind::Inside);
                        icon(ui.painter(), "list", Rect::from_center_size(pos2(chip.min.x + 18.0, r.center().y), vec2(20.0, 20.0)), p.accent);
                        ui.painter_at(chip.shrink2(vec2(6.0, 0.0))).galley(pos2(chip.min.x + 34.0, r.center().y - g.size().y / 2.0), g, p.text);
                        if resp.on_hover_text("Points review").clicked() && self.draft.is_some() {
                            self.page = Page::Review;
                        }
                    } else {
                        if matches!(self.page, Page::About | Page::WhatsNew) || self.page == Page::File && self.dir != crate::files_root() {
                            let (r, resp) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::click());
                            icon(ui.painter(), "back", r.shrink(10.0), p.text);
                            if resp.on_hover_text("Back").clicked() {
                                if self.page == Page::File {
                                    self.dir.pop();
                                    self.files = None;
                                } else {
                                    self.page = Page::Settings;
                                }
                                ui.ctx().request_repaint();
                            }
                        }
                        ui.add(egui::Label::new(RichText::new(rtl(&title)).font(FontId::new(if self.page == Page::File { 17.0 } else { 24.0 }, bold()))).truncate());
                    }
                });
            });
    }

    /// The fix in plan coordinates (source CRS, or degrees).
    fn my_plan_pos(&self, geo: bool) -> Option<(f64, f64)> {
        let (lat, lon, _) = (*crate::FIX.lock().unwrap())?;
        match &self.proj {
            Some(s) if !geo => {
                let mut q = (lon.to_radians(), lat.to_radians());
                proj4rs::transform::transform(&self.wgs, s, &mut q).ok()?;
                Some(q)
            }
            _ => Some((lon, lat)),
        }
    }

    fn new_file(&mut self) {
        let dir = crate::files_root().join("Documents/GeoPoints");
        let name = (1..).map(|i| format!("points-{i}.txt")).find(|n| !dir.join(n).exists()).unwrap_or_default();
        self.draft = Some((name, String::new()));
        self.saved_as = None;
        self.preview = None;
        self.page = Page::Review;
        self.edit_now = true;
    }

    fn save_draft(&mut self, ctx: &Context) {
        let Some((name, text)) = self.draft.clone() else { return };
        if !crate::has_files() {
            crate::ask_files();
            self.toast(ctx, "Allow file access, then tap Save again", true);
            return;
        }
        let mut name = name.trim().replace(['/', '\\'], "-");
        if !name.contains('.') {
            name.push_str(".txt");
        }
        let dir = crate::files_root().join("Documents/GeoPoints");
        let own = self.saved_as.clone().filter(|p| p.file_name().is_some_and(|n| n == name.as_str()));
        let path = own.clone().unwrap_or_else(|| dir.join(&name));
        if own.is_none() && path.exists() {
            self.toast(ctx, "A file with that name exists. Choose another name.", true);
            return;
        }
        match std::fs::create_dir_all(path.parent().unwrap_or(&dir)).and_then(|_| std::fs::write(&path, &text)) {
            Ok(()) => {
                self.saved_as = Some(path.clone());
                let _ = recent_add(&name, &text);
                self.recent = recent_list();
                self.files = None;
                self.toast(ctx, format!("Saved to {}", path.display()), false);
                if let Some(d) = &mut self.draft {
                    d.0 = name;
                }
            }
            Err(e) => self.toast(ctx, format!("Could not save: {e}"), true),
        }
    }

    /// Blue dot on the plan and the line to the selected point.
    fn my_dot(&mut self, ui: &mut Ui) {
        let Some(geo) = self.data.as_ref().map(|d| d.geo) else { return };
        let r = self.rect;
        let at = self.my_plan_pos(geo);
        let blue = Color32::from_rgb(37, 99, 235);
        // Without a CRS, only degree files share coordinates with the fix.
        let at = at.filter(|_| geo || self.proj.is_some() || self.data.as_ref().is_some_and(|d| d.bbox.0.abs().max(d.bbox.1.abs()) <= 180.0 && d.bbox.2.abs().max(d.bbox.3.abs()) <= 90.0));
        let target = self.sel.and_then(|i| self.data.as_ref()?.pts.get(i).map(|q| (q.e, q.n)));
        let screen = |e: f64, n: f64| r.center() + vec2(((e - self.cx) * self.sc) as f32, (-(n - self.cy) * self.sc * self.ky) as f32);
        if let (Some((e, n)), Some((te, tn))) = (at, target) {
            let (from, to) = (screen(e, n), screen(te, tn));
            let pt = ui.painter_at(r);
            pt.line_segment([from, to], Stroke::new(1.5, blue));
            let fix = *crate::FIX.lock().unwrap();
            if let (Some((lat, lon, _)), Some((plon, plat))) = (fix, self.sel_wgs) {
                // Label the middle of the part of the line that is on screen and clear of the point card.
                let mut free = r.shrink(24.0);
                if !self.show_opts {
                    free.max.y = (free.max.y - self.card_h).max(free.min.y);
                }
                let d = to - from;
                let (mut t0, mut t1) = (0.0f32, 1.0f32);
                for (start, step, lo, hi) in [(from.x, d.x, free.min.x, free.max.x), (from.y, d.y, free.min.y, free.max.y)] {
                    if step.abs() > 1e-3 {
                        let (a, b) = ((lo - start) / step, (hi - start) / step);
                        t0 = t0.max(a.min(b));
                        t1 = t1.min(a.max(b));
                    }
                }
                let mid = if t0 <= t1 { from + d * ((t0 + t1) / 2.0) } else { free.center() };
                let text = distance_text(ground_distance((lat, lon), (plat, plon)), self.units == 1);
                let g = pt.layout_no_wrap(text, FontId::new(13.0, bold()), Color32::WHITE);
                let bg = Rect::from_center_size(mid, g.size() + vec2(14.0, 8.0));
                pt.rect_filled(bg, 3.0, blue);
                pt.galley(bg.center() - g.size() / 2.0, g, Color32::WHITE);
            }
        }
        if let Some((e, n)) = at {
            let s = r.center() + vec2(((e - self.cx) * self.sc) as f32, (-(n - self.cy) * self.sc * self.ky) as f32);
            let pt = ui.painter_at(r);
            pt.circle_filled(s, 18.0, Color32::from_rgba_unmultiplied(37, 99, 235, 50));
            pt.circle(s, 7.0, blue, Stroke::new(2.5, Color32::WHITE));
        }
    }

    fn home(&mut self, ui: &mut Ui, p: Pal) {
        let full = ui.available_rect_before_wrap();
        if self.recent.is_empty() {
            let c = ui.available_rect_before_wrap().center();
            icon(ui.painter(), "page", Rect::from_center_size(c - vec2(0.0, 40.0), vec2(72.0, 72.0)), p.line);
            ui.painter().text(c + vec2(0.0, 20.0), Align2::CENTER_CENTER, "No recent files", FontId::new(17.0, bold()), p.muted);
            ui.painter().text(c + vec2(0.0, 46.0), Align2::CENTER_CENTER, "Tap + to create a file", FontId::new(14.0, FontFamily::Proportional), p.muted);
        } else {
            let mut pick = None;
            scroll(ui, "home", |ui| {
                for n in &self.recent {
                    if let Some(a) = list_item(ui, "page", n, p) {
                        pick = Some((a, n.clone()));
                    }
                }
                ui.add_space(112.0);
            });
            if let Some((a, n)) = pick {
                self.file_action(ui.ctx(), a, recent_dir().join(n), true);
            }
        }
        let fab = Rect::from_center_size(full.right_bottom() - vec2(56.0, 56.0), vec2(80.0, 80.0));
        let resp = ui.interact(fab, Id::new("fab"), Sense::click()).on_hover_text("New file");
        ui.painter().rect_filled(fab, if resp.is_pointer_button_down_on() { 28.0 } else { 20.0 }, p.accent);
        icon(ui.painter(), "add", fab.shrink(24.0), p.on);
        if resp.clicked() {
            self.new_file();
        }
        let b = Rect::from_center_size(fab.center_top() - vec2(0.0, 40.0), vec2(56.0, 56.0));
        let map = ui.interact(b, Id::new("fab-map"), Sense::click()).on_hover_text("Map");
        ui.painter().rect_filled(b, if map.is_pointer_button_down_on() { 28.0 } else { 16.0 }, p.card.lerp_to_gamma(p.accent, 0.22));
        icon(ui.painter(), "map", b.shrink(16.0), p.accent);
        if map.clicked() {
            self.open_map();
        }
        self.confirm_delete(ui.ctx(), p);
    }

    fn settings(&mut self, ui: &mut Ui, p: Pal) {
        scroll(ui, "settings", |ui| {
            let w = ui.available_width();
            let cw = (w - 32.0).min(640.0);
            ui.horizontal_top(|ui| {
                ui.add_space(((w - cw) / 2.0).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(cw);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    head(ui, "Defaults", p);
                    group(p, true, true).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Source coordinate system").font(FontId::new(16.0, bold())));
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
                            if cfg!(target_os = "android") {
                                if ui.button(if self.custom.is_empty() { "Enter EPSG code or +proj string" } else { &self.custom }).clicked() {
                                    crate::edit_text(crate::EDIT_CRS, "Coordinate system", &self.custom, true, self.dark);
                                }
                            } else if ui.text_edit_singleline(&mut self.custom).lost_focus() {
                                self.apply_custom();
                            }
                        }
                        if let Some(e) = &self.proj_err {
                            ui.colored_label(Color32::from_rgb(239, 68, 68), e);
                        }
                    });
                    ui.add_space(3.0);
                    group(p, true, true).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Units").font(FontId::new(16.0, bold())));
                        if let Some(i) = segmented(ui, &["Metric", "Imperial"], self.units, p) {
                            self.units = i;
                            cfg_set("units", i);
                        }
                    });
                    head(ui, "Appearance", p);
                    group(p, true, false).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        preview(ui, p);
                        ui.add_space(12.0);
                        ui.label("Mode");
                        if let Some(i) = segmented(ui, &["System", "Light", "Dark"], self.tm, p) {
                            self.tm = i;
                            cfg_set("mode", i);
                        }
                    });
                    group(p, false, false).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(format!("App theme: {}", THEMES[self.col]));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                            for i in 0..THEMES.len() {
                                let on = self.col == i;
                                let (r, resp) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
                                ui.painter().rect_filled(r, if on { 14.0 } else { 24.0 }, seed(i, self.hue));
                                if on {
                                    ui.painter().circle_filled(r.center(), 7.0, Color32::WHITE);
                                }
                                if resp.on_hover_text(THEMES[i]).clicked() {
                                    self.col = i;
                                    self.applied = None;
                                    cfg_set("color", i);
                                }
                            }
                        });
                        if self.col == 6 {
                            ui.spacing_mut().slider_width = ui.available_width() - 60.0;
                            if ui.add(egui::Slider::new(&mut self.hue, 0.0..=1.0).show_value(false).text("Hue")).changed() {
                                self.applied = None;
                                cfg_set("hue", self.hue);
                            }
                        }
                    });
                    group(p, false, false).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label("Plan background");
                        if let Some(i) = segmented(ui, &["CAD", "Black", "White"], self.back, p) {
                            self.back = i;
                            cfg_set("back", i);
                        }
                    });
                    if row(ui, "settings", "AMOLED mode", "Pure black in dark mode", Tail::Switch(self.amoled), false, true, p) {
                        self.amoled = !self.amoled;
                        self.applied = None;
                        cfg_set("amoled", self.amoled as u8);
                    }
                    head(ui, "Other", p);
                    if row(ui, "phone", "System", "Android app info and permissions", Tail::Chevron, true, false, p) {
                        crate::open_system();
                    }
                    if row(ui, "restore", "Reset all settings", "Recent files are kept", Tail::Chevron, false, true, p) {
                        self.confirm = true;
                    }
                    head(ui, "App information", p);
                    if row(ui, "sparkle", "What's New", &format!("See the latest features and fixes in v{VERSION}"), Tail::Chevron, true, false, p) {
                        self.page = Page::WhatsNew;
                    }
                    if row(ui, "help", "About", "Developed by Eng. Ahmed Wael", Tail::Chevron, false, false, p) {
                        self.page = Page::About;
                    }
                    row(ui, "info", "Version", &format!("v{VERSION}"), Tail::None, false, true, p);
                    ui.add_space(24.0);
                });
            });
        });
        if self.confirm {
            egui::Window::new("Reset all settings?").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.confirm = false;
                    }
                    if ui.button("Reset").clicked() {
                        let _ = std::fs::remove_file(crate::cfg_path());
                        (self.tm, self.col, self.hue, self.amoled, self.back, self.layer, self.order) = (0, 0, 0.55, false, 0, 1, Order::Auto);
                        self.units = 0;
                        self.crs_sel = "auto".into();
                        self.custom.clear();
                        self.apply_crs("auto".into());
                        self.applied = None;
                        self.confirm = false;
                    }
                });
            });
        }
    }

    fn file_page(&mut self, ui: &mut Ui, p: Pal) {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            ui.set_max_width(ui.available_width().min(560.0));
            if !crate::has_files() {
                self.files = None;
                ui.add_space(32.0);
                ui.label("Allow file access to see your phone's files here.");
                if big_btn(ui, "page", "Allow file access", p).clicked() {
                    crate::ask_files();
                }
                return;
            }
        });
        if crate::has_files() {
            let root = crate::files_root();
            let at = self.dir.strip_prefix(&root).map_or(String::new(), |d| d.display().to_string());
            ui.add(egui::Label::new(RichText::new(rtl(&format!("Phone storage/{at}"))).color(p.muted)).truncate());
            let dir = &self.dir;
            let list = self.files.get_or_insert_with(|| list_dir(dir));
            let mut tap = None;
            let mut act = None;
            scroll(ui, "files", |ui| {
                for (n, folder) in list.iter() {
                    if *folder {
                        if file_row(ui, n, true, p) {
                            tap = Some(n.clone());
                        }
                    } else if let Some(a) = list_item(ui, "page", n, p) {
                        act = Some((a, n.clone()));
                    }
                }
                if list.is_empty() {
                    ui.label("No folders or point files here.");
                }
            });
            if let Some(n) = tap {
                self.dir.push(n);
                self.files = None;
            }
            if let Some((a, n)) = act {
                let path = self.dir.join(n);
                self.file_action(ui.ctx(), a, path, false);
            }
        }
        self.confirm_delete(ui.ctx(), p);
    }

    fn file_action(&mut self, ctx: &Context, a: Act, path: std::path::PathBuf, recent: bool) {
        match a {
            Act::Open => crate::read_path(&path),
            Act::Share => crate::share(&path),
            Act::Delete => self.doomed = Some((path, recent)),
            Act::Edit => match std::fs::read(&path) {
                Ok(bytes) => {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let text = crate::text::decode(&bytes);
                    // Save writes back to the phone file; a recent copy only if the saved file still matches it.
                    let saved = crate::files_root().join("Documents/GeoPoints").join(&name);
                    self.saved_as = if !recent {
                        Some(path)
                    } else {
                        std::fs::read(&saved).is_ok_and(|b| b == bytes).then_some(saved)
                    };
                    self.edit_now = true;
                    self.draft = Some((name, text));
                    self.preview = None;
                    self.page = Page::Review;
                }
                Err(e) => self.toast(ctx, format!("Could not open: {e}"), true),
            },
        }
        ctx.request_repaint();
    }

    fn confirm_delete(&mut self, ctx: &Context, _p: Pal) {
        let Some((path, recent)) = self.doomed.clone() else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let note = if recent { "Removes it from Recent. The file on your phone is kept." } else { "Deletes it from your phone. This cannot be undone." };
        egui::Window::new("Delete file?").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            ui.label(rtl(&name));
            ui.label(note);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    self.doomed = None;
                }
                if ui.button("Delete").clicked() {
                    self.doomed = None;
                    if let Err(e) = std::fs::remove_file(&path) {
                        self.toast(ui.ctx(), format!("Could not delete: {e}"), true);
                    } else if recent {
                        let rest: Vec<String> = recent_list().into_iter().filter(|n| *n != name).collect();
                        let _ = std::fs::write(recent_dir().join(".index"), rest.join("\n"));
                        self.recent = recent_list();
                    }
                    self.files = None;
                }
            });
        });
    }

    fn nav(&mut self, ui: &mut Ui, p: Pal) {
        let ib = self.ins.3;
        egui::Panel::bottom("nav").exact_size(72.0 + ib).frame(Frame::new().fill(p.panel)).show(ui, |ui| {
            let r = ui.max_rect();
            let w = r.width().min(600.0) / 3.0;
            let x = r.center().x - 1.5 * w;
            for (i, (pg, ic, t)) in [(Page::Home, "home", "Home"), (Page::File, "page", "File"), (Page::Settings, "settings", "Settings")].into_iter().enumerate() {
                let c = Rect::from_min_size(pos2(x + i as f32 * w, r.min.y), vec2(w, 72.0));
                let on = match self.page {
                    Page::Plan | Page::Review => pg == Page::File,
                    Page::About | Page::WhatsNew => pg == Page::Settings,
                    x => x == pg,
                };
                let resp = ui.interact(c, Id::new(("nav", i)), Sense::click());
                let grow = ui.ctx().animate_bool(Id::new(("pill", i)), on);
                let at = pos2(c.center().x, c.min.y + 26.0);
                if on {
                    ui.painter().rect_filled(Rect::from_center_size(at, vec2(32.0 + 32.0 * grow, 32.0)), 16.0, p.bg.lerp_to_gamma(p.accent, 0.3));
                }
                let filled = format!("{ic}-fill");
                icon(ui.painter(), if on { &filled } else { ic }, Rect::from_center_size(at, vec2(22.0, 22.0)), if on { p.text } else { p.muted });
                ui.painter().text(at + vec2(0.0, 30.0), Align2::CENTER_CENTER, t, FontId::new(12.5, if on { bold() } else { FontFamily::Proportional }), if on { p.text } else { p.muted });
                if resp.clicked() {
                    self.page = pg;
                    self.files = None;
                }
            }
        });
    }

    fn about(&mut self, ui: &mut Ui, p: Pal) {
        scroll(ui, "about", |ui| {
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
                        ui.label(RichText::new("Developed by Eng. Ahmed Wael").font(FontId::new(15.0, bold())).color(p.accent));
                        ui.label(RichText::new("Plot survey points on a plan from a simple text, CSV or KML file.").color(p.muted));
                        ui.label(RichText::new("Pick your coordinate system once in Settings. Points are normalized to WGS84 (EPSG:4326).").size(13.0).color(p.muted));
                    });
                    section(ui, "Credits", p);
                    card(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("100% Rust: egui for the interface, proj4rs for projections. Typeface: Google Sans Flex. Icons: Material Symbols.").color(p.muted));
                    });
                    ui.add_space(30.0);
                });
            });
        });
    }

    fn whats_new(&mut self, ui: &mut Ui, p: Pal) {
        scroll(ui, "whatsnew", |ui| {
            let w = ui.available_width();
            let cw = (w - 32.0).min(700.0);
            ui.horizontal_top(|ui| {
                ui.add_space(((w - cw) / 2.0).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(cw);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.add_space(16.0);
                    for (i, (v, t, items)) in LOG.iter().enumerate() {
                        group(p, i == 0, i + 1 == LOG.len()).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(*v).font(FontId::new(16.0, bold())).color(p.accent));
                            ui.label(RichText::new(*t).font(FontId::new(15.0, bold())));
                            for i in items.iter() {
                                ui.label(RichText::new(format!("\u{2022}  {i}")).size(13.5).color(p.muted));
                            }
                        });
                    }
                    ui.add_space(30.0);
                });
            });
        });
    }

    /// How the draft will be read: column order and the first point.
    fn describe(&self) -> (String, bool) {
        let Some((name, text)) = &self.draft else { return (String::new(), false) };
        match load(name, text.as_bytes(), self.order) {
            Ok(d) => {
                let pt = &d.pts[0];
                let (n, e) = (format!("North {}", pt.n), format!("East {}", pt.e));
                let (a, b) = if d.north_first { (n, e) } else { (e, n) };
                let by = if d.from_header { " (from header)" } else { "" };
                (format!("Point {}:  {a},  {b}{by}", rtl(&pt.p)), d.from_header)
            }
            Err(e) => (e, false),
        }
    }

    fn review_ui(&mut self, ui: &mut Ui, p: Pal) {
        let ctx = ui.ctx().clone();
        let Some((name, _)) = &self.draft else {
            self.page = Page::Home;
            return;
        };
        let name = name.clone();
        if self.preview.is_none() {
            let (t, header) = self.describe();
            self.preview = Some(format!("{}{t}", if header { "H" } else { "-" }));
        }
        let preview = self.preview.clone().unwrap_or_default();
        let (header, preview) = (preview.starts_with('H'), preview[1..].to_string());
        let kml = name.to_ascii_lowercase().ends_with(".kml");
        let mut go = false;
        let mut save = false;
        let mut renamed = name.clone();
        Frame::new().inner_margin(12.0).show(ui, |ui| {
            ui.horizontal(|ui| {
                go = big_btn(ui, "check", "Open", p).clicked();
                if cfg!(target_os = "android") && ui.add_sized(vec2(96.0, 48.0), egui::Button::new(RichText::new("Edit text").font(FontId::new(15.0, bold())))).clicked() {
                    self.edit_now = true;
                }
                save = ui.add_sized(vec2(80.0, 48.0), egui::Button::new(RichText::new("Save").font(FontId::new(15.0, bold())))).clicked();
            });
            if cfg!(target_os = "android") {
                if ui.add(egui::Button::new(format!("File name: {name}")).wrap().min_size(vec2(ui.available_width(), 40.0))).clicked() {
                    crate::edit_text(crate::EDIT_NAME, "File name", &name, true, self.dark);
                }
            } else {
                ui.add(egui::TextEdit::singleline(&mut renamed).desired_width(f32::INFINITY));
            }
            if !kml {
                if !header {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Columns").color(p.muted));
                        for (i, (o, t)) in [(Order::Auto, "Auto"), (Order::Penzd, "P E N Z D"), (Order::Pnezd, "P N E Z D")].into_iter().enumerate() {
                            if ui.selectable_value(&mut self.order, o, t).clicked() {
                                cfg_set("order", i);
                                self.preview = None;
                            }
                        }
                    });
                }
                ui.label(RichText::new(preview).size(13.0).color(p.accent2));
            }
            ui.add_space(4.0);
            if cfg!(target_os = "android") {
                // The editor covers exactly the area the text is shown in.
                if std::mem::take(&mut self.edit_now) {
                    if let Some((_, text)) = &self.draft {
                        let r = ui.available_rect_before_wrap() * ui.ctx().pixels_per_point();
                        crate::edit_inline(r, text, self.dark);
                    }
                }
                scroll(ui, "review", |ui| {
                    if let Some((_, text)) = &self.draft {
                        lines_view(ui, text, p);
                    }
                });
            } else {
                let mut changed = false;
                scroll(ui, "review", |ui| {
                    if let Some((_, text)) = &mut self.draft {
                        // Very large text would stall the editor on every frame.
                        if text.len() <= 300_000 {
                            changed = ui.add(egui::TextEdit::multiline(text).code_editor().desired_width(f32::INFINITY).desired_rows(20)).changed();
                        } else {
                            lines_view(ui, text, p);
                        }
                    }
                });
                if changed {
                    self.preview = None;
                }
            }
        });
        if renamed != name {
            if let Some(d) = &mut self.draft {
                d.0 = renamed;
            }
        }
        if save {
            self.save_draft(&ctx);
        }
        if go {
            self.open(&ctx);
        }
    }

    fn popup(&mut self, ctx: &Context, p: Pal) {
        let (Some(i), Some(d)) = (self.sel, &self.data) else { return };
        let Some(pt) = d.pts.get(i) else { return };
        let w = (self.rect.width() - 116.0).clamp(160.0, 240.0);
        let max_h = (self.rect.height() - 40.0).max(80.0);
        let (mut close, mut note, mut delete) = (false, false, false);
        let area = egui::Area::new(Id::new("pt")).order(egui::Order::Middle).pivot(Align2::CENTER_BOTTOM).fixed_pos(self.rect.left_bottom() + vec2(12.0 + w / 2.0 + 10.0, -24.0)).show(ctx, |ui| {
            card(p).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 1.0);
                ui.spacing_mut().interact_size.y = 16.0;
                ui.set_width(w);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Point {}", pt.p)).font(FontId::new(14.0, bold())).color(p.accent));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| close = icon_btn(ui, "xmark", 24.0, false, p).clicked());
                });
                let wg = match self.sel_wgs {
                    Some((lo, la)) => format!("{la:.7}, {lo:.7}"),
                    None => "set source CRS in Settings".into(),
                };
                egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                    for (k, v) in [("E", pt.e.to_string()), ("N", pt.n.to_string()), ("Z", pt.z.to_string()), ("Desc", if pt.d.is_empty() { "-".into() } else { rtl(&pt.d) }), ("WGS84", wg)] {
                        ui.horizontal_top(|ui| {
                            ui.allocate_ui_with_layout(vec2(44.0, 14.0), Layout::left_to_right(Align::Min), |ui| {
                                ui.set_min_width(44.0);
                                ui.label(RichText::new(k).size(12.0).color(p.muted));
                            });
                            ui.add(egui::Label::new(RichText::new(v).size(12.0)).wrap());
                        });
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = 32.0;
                    note = cfg!(target_os = "android") && ui.button("Edit note").clicked();
                    delete = ui.button("Delete").clicked();
                });
            });
        });
        self.card_h = area.response.rect.height();
        if note {
            let old = pt.d.clone();
            crate::edit_text(crate::EDIT_NOTE, "Note", &old, true, self.dark);
        }
        if delete {
            self.delete_point(ctx, i);
        }
        if close {
            self.sel = None;
        }
    }

    fn add_dxf(&mut self, ctx: &Context, bytes: &[u8]) {
        let Some(points) = self.data.as_ref().map(|d| d.bbox) else {
            self.toast(ctx, "Open a points file first, then add the DXF", true);
            return;
        };
        match dxf::parse(bytes) {
            Ok(d) => {
                let skipped: usize = d.skipped.values().sum();
                let kinds = d.skipped.keys().cloned().collect::<Vec<_>>().join(", ");
                // Far apart means more than ten times the size of the points away.
                let reach = 10.0 * (points.1 - points.0).max(points.3 - points.2).max(if self.data.as_ref().is_some_and(|d| d.geo) { 0.01 } else { 100.0 });
                let far = d.bbox().is_some_and(|b| b.0 > points.1 + reach || b.1 < points.0 - reach || b.2 > points.3 + reach || b.3 < points.2 - reach);
                self.dxf = Some(d);
                self.page = Page::Plan;
                self.fit = true;
                if far {
                    self.toast(ctx, "The DXF is far from your points. Check that both use the same coordinates.", true);
                } else if skipped > 0 {
                    self.toast(ctx, format!("DXF added. Not drawn: {skipped} ({kinds})"), true);
                } else {
                    self.toast(ctx, "DXF added", false);
                }
            }
            Err(e) => self.toast(ctx, e, true),
        }
    }

    fn draw_dxf(&self, painter: &egui::Painter, rect: Rect, p: Pal, tx: impl Fn(f64, f64) -> Pos2) {
        let Some(d) = &self.dxf else { return };
        let light = |c: Color32| 0.3 * c.r() as f32 + 0.59 * c.g() as f32 + 0.11 * c.b() as f32;
        let mut shapes = Vec::new();
        for it in d.items.iter().filter(|i| d.layers[i.layer].1) {
            let (a, b) = (tx(it.bbox.0, it.bbox.3), tx(it.bbox.1, it.bbox.2));
            if !rect.expand(200.0).intersects(Rect::from_min_max(a, b)) {
                continue;
            }
            // Colours that would vanish into the background are drawn in the text colour.
            let col = dxf::aci(it.color).map(|(r, g, b)| Color32::from_rgb(r, g, b)).filter(|c| (light(*c) - light(p.canvas)).abs() > 60.0).unwrap_or(p.text);
            let q = tx(it.pts[0].0, it.pts[0].1);
            if let Some((s, h)) = &it.text {
                let size = (h * self.sc) as f32;
                if size >= 6.0 {
                    painter.text(q, Align2::LEFT_BOTTOM, rtl(s), FontId::new(size.min(60.0), FontFamily::Proportional), col);
                }
            } else if it.pts.len() == 1 {
                shapes.push(Shape::circle_filled(q, 1.5, col));
            } else {
                shapes.push(Shape::line(it.pts.iter().map(|v| tx(v.0, v.1)).collect(), Stroke::new(1.0, col)));
            }
        }
        painter.extend(shapes);
    }

    /// Layer switches for the loaded DXF.
    fn dxf_layers(&mut self, ctx: &Context, p: Pal) {
        if !self.dxf_panel {
            return;
        }
        let r = self.rect;
        let Some(d) = &mut self.dxf else { return };
        let (mut replace, mut remove) = (false, false);
        egui::Area::new(Id::new("dxf")).order(egui::Order::Foreground).pivot(Align2::LEFT_BOTTOM).fixed_pos(r.left_bottom() + vec2(10.0, -10.0)).show(ctx, |ui| {
            Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).corner_radius(6.0).inner_margin(10.0).show(ui, |ui| {
                ui.set_width(220.0f32.min(r.width() - 90.0));
                ui.label(RichText::new("DXF layers").font(FontId::new(14.0, bold())));
                egui::ScrollArea::vertical().max_height((r.height() - 120.0).clamp(60.0, 260.0)).show(ui, |ui| {
                    for (name, on) in &mut d.layers {
                        ui.checkbox(on, rtl(name));
                    }
                });
                ui.horizontal(|ui| {
                    replace = ui.button("Replace").clicked();
                    remove = ui.button("Remove DXF").clicked();
                });
            });
        });
        if replace {
            self.dxf_panel = false;
            self.adding_dxf = true;
            crate::pick_file();
        }
        if remove {
            self.dxf = None;
            self.dxf_panel = false;
            self.fit = true;
        }
    }

    fn fit_to(&mut self, rect: Rect) {
        let Some(d) = &self.data else { return };
        let empty = d.pts.is_empty() && self.dxf.is_none();
        let geo = d.geo;
        if empty {
            // A new collection opens on your position, else on Cairo, about 600 m across.
            let (lat, lon) = crate::FIX.lock().unwrap().map_or((30.0444, 31.2357), |f| (f.0, f.1));
            let at = from_wgs84(self.proj.as_ref(), &self.wgs, geo, lat, lon).unwrap_or((lon, lat));
            (self.cx, self.cy) = at;
            self.ky = if geo { 1.0 / lat.to_radians().cos().max(0.2) } else { 1.0 };
            self.sc = rect.width() as f64 / if geo { 0.006 } else { 600.0 };
            return;
        }
        let mut b = if d.pts.is_empty() { self.dxf.as_ref().and_then(|x| x.bbox()).unwrap_or_default() } else { d.bbox };
        if let Some(x) = self.dxf.as_ref().and_then(|d| d.bbox()) {
            b = (b.0.min(x.0), b.1.max(x.1), b.2.min(x.2), b.3.max(x.3));
        }
        self.cx = (b.0 + b.1) / 2.0;
        self.cy = (b.2 + b.3) / 2.0;
        self.ky = if geo && self.cy.abs() <= 90.0 { 1.0 / self.cy.to_radians().cos().max(0.2) } else { 1.0 };
        let (dx, dy) = ((b.1 - b.0).max(1e-9), (b.3 - b.2).max(1e-9) * self.ky);
        self.sc = ((rect.width() as f64 / dx).min(rect.height() as f64 / dy) * 0.7).clamp(1e-9, 1e12);
        if d.pts.len() == 1 && self.dxf.is_none() {
            self.sc = rect.width() as f64 / if geo { 0.003 } else { 300.0 };
        }
    }

    fn zoom_at(&mut self, f: f64, pos: Pos2, rect: Rect) {
        let c = rect.center();
        let (ox, oy) = ((pos.x - c.x) as f64, (pos.y - c.y) as f64);
        let (wx, wy) = (self.cx + ox / self.sc, self.cy - oy / (self.sc * self.ky));
        self.sc = (self.sc * f).clamp(1e-9, 1e12);
        self.cx = wx - ox / self.sc;
        self.cy = wy + oy / (self.sc * self.ky);
    }

    fn pick_at(&mut self, pos: Pos2, rect: Rect) {
        let c = rect.center();
        let (cx, cy, sc) = (self.cx, self.cy, self.sc);
        let mut best = (22.0f32 * 22.0, None);
        if let Some(d) = &self.data {
            for (i, pt) in d.pts.iter().enumerate() {
                let q = pos2(c.x + ((pt.e - cx) * sc) as f32, c.y - ((pt.n - cy) * sc * self.ky) as f32);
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
        let p = match self.back {
            1 => Pal { canvas: Color32::BLACK, ..pal(true) },
            2 => Pal { canvas: Color32::WHITE, ..pal(false) },
            _ if !self.dark => Pal { accent: p.accent, ..pal(true) },
            _ => p,
        };
        painter.rect_filled(rect, 0.0, p.canvas);
        if self.fit {
            self.fit_to(rect);
            self.fit = false;
        }
        // Two fingers zoom and pan; the lifted pinch must not also drag or tap.
        let multi = ui.input(|i| i.multi_touch()).filter(|m| rect.contains(m.start_pos));
        if let Some(m) = multi {
            self.pinching = true;
            self.wstart = None;
            self.zoom_at(m.zoom_delta as f64, m.center_pos, rect);
            self.cx -= m.translation_delta.x as f64 / self.sc;
            self.cy += m.translation_delta.y as f64 / (self.sc * self.ky);
        } else if !ui.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            self.pinching = false;
        }
        match self.mode {
            _ if self.pinching => {}
            Mode::Pan => {
                if resp.long_touched() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let c = rect.center();
                        self.pending = Some((self.cx + (pos.x - c.x) as f64 / self.sc, self.cy - (pos.y - c.y) as f64 / (self.sc * self.ky)));
                        self.sel = None;
                        self.sheet = field::Sheet::None;
                    }
                }
                if resp.dragged() {
                    let dl = resp.drag_delta();
                    self.cx -= dl.x as f64 / self.sc;
                    self.cy += dl.y as f64 / (self.sc * self.ky);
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
                            self.cy -= (rc.y - c.y) as f64 / (self.sc * self.ky);
                            let f = (rect.width() / r.width()).min(rect.height() / r.height()) as f64 * 0.95;
                            self.sc = (self.sc * f).clamp(1e-9, 1e12);
                        }
                        self.mode = Mode::Pan;
                    }
                }
            }
        }
        if resp.double_clicked() && !self.pinching {
            self.fit = true;
        }
        if !self.pinching && (resp.hovered() || resp.dragged()) {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let f = (scroll * 0.0016).exp() as f64 * pinch as f64;
            if (f - 1.0).abs() > 1e-6 {
                let pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
                self.zoom_at(f, pos, rect);
            }
        }
        let Some(d) = &self.data else { return };
        let (cx, cy, sc, ky) = (self.cx, self.cy, self.sc, self.ky);
        let c = rect.center();
        let tx = |e: f64, n: f64| pos2(c.x + ((e - cx) * sc) as f32, c.y - ((n - cy) * sc * ky) as f32);
        // map
        let mut p = p;
        let src = if d.geo { None } else { self.proj.as_ref() };
        let degrees = d.geo || d.bbox.0.abs().max(d.bbox.1.abs()) <= 180.0 && d.bbox.2.abs().max(d.bbox.3.abs()) <= 90.0;
        let mapped = self.layer > 0 && (src.is_some() || degrees);
        if mapped {
            let to_plan = |q: Pos2| (cx + (q.x - c.x) as f64 / sc, cy - (q.y - c.y) as f64 / (sc * ky));
            let night = self.dark && self.layer == 1;
            // Shown where tiles have not arrived (loading or offline).
            painter.rect_filled(rect, 0.0, if night { Color32::from_rgb(27, 29, 32) } else { Color32::from_rgb(236, 234, 229) });
            self.tiles.draw(&painter, rect, self.layer, night, src, &self.wgs, to_plan, tx);
            // Ink that reads on the tiles underneath.
            p = Pal { accent: p.accent, ..pal(night || self.layer == 2) };
            let g = painter.layout_no_wrap(map::credit(self.layer).into(), FontId::new(9.5, FontFamily::Proportional), p.text);
            let at = rect.left_bottom() + vec2(6.0, -g.size().y - 5.0);
            painter.rect_filled(Rect::from_min_size(at, g.size()).expand(2.0), 4.0, p.panel.gamma_multiply(0.8));
            painter.galley(at, g, p.text);
        }
        // grid
        if self.o.grid && !mapped {
            let want = STEPS[self.o.step].1;
            let mut s = want;
            if s <= 0.0 || s * sc < 8.0 {
                let raw = 45.0 / sc;
                let pw = 10f64.powf(raw.log10().floor());
                let f = raw / pw;
                s = pw * if f <= 1.0 { 1.0 } else if f <= 2.0 { 2.0 } else if f <= 5.0 { 5.0 } else { 10.0 };
            }
            let (x0, x1) = (cx - rect.width() as f64 / 2.0 / sc, cx + rect.width() as f64 / 2.0 / sc);
            let (y0, y1) = (cy - rect.height() as f64 / 2.0 / (sc * ky), cy + rect.height() as f64 / 2.0 / (sc * ky));
            let (ix0, ix1, iy0, iy1) = ((x0 / s).ceil() as i64, (x1 / s).floor() as i64, (y0 / s).ceil() as i64, (y1 / s).floor() as i64);
            if ix1 - ix0 < 500 && iy1 - iy0 < 500 {
                let dec = (-s.log10().floor() as i32 + 0).max(0) as usize;
                let xs = |i: i64| c.x + ((i as f64 * s - cx) * sc) as f32;
                let ys = |j: i64| c.y - ((j as f64 * s - cy) * sc * ky) as f32;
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
        self.draw_dxf(&painter, rect, p, tx);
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
            painter.add(Shape::line(v.clone(), Stroke::new(6.0, Color32::WHITE)));
            painter.add(Shape::line(v, Stroke::new(3.0, p.accent)));
        }
        let r = MARKS[self.o.marker];
        let size = (rect.width() / 34.0).clamp(10.0, 14.0);
        let font = FontId::new(size, FontFamily::Proportional);
        let (mut drawn, mut labels) = (Vec::new(), 0);
        let mut used = std::collections::HashSet::new();
        let mut last = pos2(f32::MAX, f32::MAX);
        for (i, pt) in d.pts.iter().enumerate() {
            let q = tx(pt.e, pt.n);
            if !vis.contains(q) || ((q.x - last.x).abs() < 0.7 && (q.y - last.y).abs() < 0.7 && Some(i) != self.sel) {
                continue;
            }
            last = q;
            drawn.push(Shape::circle_filled(q, r + 2.0, Color32::WHITE));
            drawn.push(Shape::circle_filled(q, r, p.accent));
            if self.o.labels && labels < 600 && rect.contains(q) {
                let mut t = pt.p.clone();
                if self.o.desc && !pt.d.is_empty() {
                    t.push_str("  ");
                    t.push_str(&pt.d);
                }
                if self.o.elev && pt.z != 0.0 {
                    t.push_str(&format!("  z={}", pt.z));
                }
                // Skip a label whose screen cells are already taken.
                let at = q + vec2(r + 3.0, -r - 1.0);
                let width = t.chars().count() as f32 * size * 0.6;
                let cells: Vec<(i32, i32)> = ((at.x / 8.0) as i32..=((at.x + width) / 8.0) as i32).flat_map(|x| (((at.y - size) / 8.0) as i32..=(at.y / 8.0) as i32).map(move |y| (x, y))).collect();
                if cells.iter().all(|c| !used.contains(c)) {
                    used.extend(cells);
                    let g = painter.layout_no_wrap(rtl(&t), font.clone(), p.text);
                    let bg = Rect::from_min_size(at - vec2(0.0, g.size().y), g.size()).expand2(vec2(5.0, 2.0));
                    painter.rect_filled(bg, 8.0, p.panel.gamma_multiply(0.9));
                    painter.galley(at - vec2(0.0, g.size().y), g, p.text);
                    labels += 1;
                }
            }
        }
        painter.extend(drawn);
        if let Some(q) = self.sel.and_then(|i| d.pts.get(i)).map(|q| tx(q.e, q.n)) {
            field::pin(&painter, q, p.accent);
        }
        if let Some((e, n)) = self.pending {
            field::pin(&painter, tx(e, n), Color32::from_rgb(37, 99, 235));
        }
        // scale bar, north arrow, cursor readout
        if self.o.scale {
            let raw = 120.0 / sc;
            let pw = 10f64.powf(raw.log10().floor());
            let f = raw / pw;
            let l = pw * if f <= 1.0 { 1.0 } else if f <= 2.0 { 2.0 } else if f <= 5.0 { 5.0 } else { 10.0 };
            let w = (l * sc) as f32;
            let (x, y) = (rect.left() + 12.0, rect.bottom() - 34.0);
            let st = Stroke::new(2.0, p.text);
            painter.add(Shape::line(vec![pos2(x, y - 5.0), pos2(x, y), pos2(x + w, y), pos2(x + w, y - 5.0)], st));
            painter.text(pos2(x + w / 2.0, y - 7.0), Align2::CENTER_BOTTOM, format!("{l}"), FontId::new(11.0, FontFamily::Proportional), p.text);
        }
        if self.o.north {
            let (x, y) = (rect.left() + 26.0, rect.top() + 46.0);
            painter.add(Shape::convex_polygon(vec![pos2(x, y - 22.0), pos2(x - 8.0, y + 8.0), pos2(x, y + 2.0), pos2(x + 8.0, y + 8.0)], p.text, Stroke::NONE));
            painter.text(pos2(x, y - 26.0), Align2::CENTER_BOTTOM, "N", FontId::new(12.0, bold()), p.text);
        }
        
    }

    fn options(&mut self, ctx: &Context, p: Pal) {
        let r = self.rect;
        if self.show_opts {
            egui::Area::new(Id::new("opts")).order(egui::Order::Middle).pivot(Align2::RIGHT_BOTTOM).fixed_pos(r.max - vec2(84.0, 16.0)).show(ctx, |ui| {
                Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).corner_radius(14.0).inner_margin(12.0).show(ui, |ui| {
                    ui.set_width(250.0f32.min((r.width() - 120.0).max(160.0)));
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

    fn overlays(&mut self, ctx: &Context, p: Pal) {
        let now = ctx.input(|i| i.time);
        if let Some((m, err, until)) = self.toast.clone() {
            if now < until {
                let screen = ctx.content_rect();
                egui::Area::new(Id::new("toast")).order(egui::Order::Tooltip).anchor(Align2::CENTER_TOP, vec2(0.0, 66.0 + self.ins.1)).show(ctx, |ui| {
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
        let t = now - *self.splash.get_or_insert(now);
        if t < 1.2 {
            let r = ctx.content_rect();
            let mut pt = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("splash")));
            pt.set_opacity(((1.2 - t) / 0.3).clamp(0.0, 1.0) as f32);
            pt.rect_filled(r, 0.0, Color32::from_rgb(15, 23, 42));
            logo(&pt, Rect::from_center_size(r.center(), vec2(128.0, 128.0)));
            pt.text(r.center() + vec2(0.0, 96.0), Align2::CENTER_CENTER, "GeoPoints", FontId::new(28.0, bold()), Color32::from_rgb(229, 231, 235));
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
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        Color32::from_rgb(15, 23, 42).to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.dark = match self.tm { 1 => false, 2 => true, _ => crate::system_dark().unwrap_or_else(|| ctx.system_theme() != Some(egui::Theme::Light)) };
        let mut p = pal(self.dark);
        if self.col != 0 {
            let c = seed(self.col, self.hue);
            p.accent = if self.dark { c.lerp_to_gamma(Color32::WHITE, 0.2) } else { c };
            let base = if self.dark { Color32::from_rgb(18, 18, 20) } else { Color32::WHITE };
            let t = |k: f32| base.lerp_to_gamma(c, k);
            (p.bg, p.canvas, p.panel, p.card, p.line) = (t(0.05), t(0.05), t(0.09), t(0.14), t(0.24));
        }
        if self.amoled && self.dark {
            (p.bg, p.canvas, p.panel) = (Color32::BLACK, Color32::BLACK, Color32::BLACK);
        }
        if self.applied != Some(self.dark) {
            apply_theme(&ctx, self.dark, p);
            crate::set_bars(!self.dark);
            self.applied = Some(self.dark);
        }
        let ppp = ctx.pixels_per_point().max(0.5);
        let g = |i: usize| crate::INSETS[i].load(Ordering::Relaxed).max(0) as f32 / ppp;
        self.ins = (g(0), g(1), g(2), g(3));
        self.poll(&ctx);
        self.keys(&ctx);
        let before = self.page;
        self.header(ui, p);
        let (il, _, ir, _) = self.ins;
        self.nav(ui, p);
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
            Page::WhatsNew => self.whats_new(ui, p),
            Page::File => self.file_page(ui, p),
            Page::Plan => {
                if self.data.is_none() {
                    self.page = Page::Home;
                    return;
                }
                egui::CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
                    self.canvas(ui, p);
                    self.my_dot(ui);
                    self.map_controls(ui, p);
                });
                self.dxf_layers(&ctx, p);
                if self.show_opts {
                    self.options(&ctx, p);
                } else {
                    self.popup(&ctx, p);
                }
                self.sheets(&ctx, p);
            }
            Page::Review => self.review_ui(ui, p),
        });
        self.overlays(&ctx, p);
        HOME.store(self.page == Page::Home, Ordering::Relaxed);
        if before != self.page {
            ctx.request_repaint();
        }
        // Keeps the screen live after returning from the Android file picker.
        if cfg!(target_os = "android") {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}
