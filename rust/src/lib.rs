mod dxf;
mod export;
mod icons;
mod map;
mod model;
mod text;
mod ui;

use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicI32},
        Mutex, OnceLock,
    },
};

#[cfg(not(target_os = "android"))]
pub(crate) const AGENT: &str = concat!("GeoPoints/", env!("CARGO_PKG_VERSION"));

type Incoming = Result<(String, Vec<u8>), String>;

pub(crate) static INBOX: Mutex<Option<Incoming>> = Mutex::new(None);
pub(crate) static CTX: OnceLock<egui::Context> = OnceLock::new();
pub(crate) static CFG: OnceLock<PathBuf> = OnceLock::new();
/// Text returned by the Android editor: (which field, text).
pub(crate) static EDITED: Mutex<Option<(i32, String)>> = Mutex::new(None);
pub(crate) const EDIT_FILE: i32 = 0;
pub(crate) const EDIT_CRS: i32 = 1;
pub(crate) const EDIT_NAME: i32 = 2;
pub(crate) const EDIT_POINT: i32 = 3;
pub(crate) const EDIT_NOTE: i32 = 4;
/// Location read from a chosen photo: latitude, longitude, altitude, file name.
pub(crate) static PHOTO: Mutex<Option<(f64, f64, f64, String)>> = Mutex::new(None);
/// Altitude of the latest fix (NaN if unknown) and when it arrived.
pub(crate) static FIX_INFO: Mutex<Option<(f64, std::time::Instant)>> = Mutex::new(None);
pub(crate) static BACK: AtomicBool = AtomicBool::new(false);
pub(crate) static HOME: AtomicBool = AtomicBool::new(true);
/// System bar / cutout / keyboard insets in physical pixels: left, top, right, bottom.
pub(crate) static INSETS: [AtomicI32; 4] = [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];

pub(crate) fn dynamic_color() -> Option<i32> {
    #[cfg(target_os = "android")]
    return android::get("dynamicColor").filter(|v| *v != 0);
    #[cfg(not(target_os = "android"))]
    None
}

pub(crate) fn system_dark() -> Option<bool> {
    #[cfg(target_os = "android")]
    return android::get("systemDark").map(|v| v == 1);
    #[cfg(not(target_os = "android"))]
    None
}

pub(crate) fn has_files() -> bool {
    #[cfg(target_os = "android")]
    {
        // Asking Android is slow, and this is called on every frame: remember it for a second.
        static LAST: Mutex<Option<(std::time::Instant, bool)>> = Mutex::new(None);
        let mut last = LAST.lock().unwrap();
        match *last {
            Some((t, v)) if t.elapsed().as_secs() < 1 => v,
            _ => {
                let v = android::get("hasFiles") == Some(1);
                *last = Some((std::time::Instant::now(), v));
                v
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    true
}

pub(crate) fn ask_files() {
    #[cfg(target_os = "android")]
    android::get("askFiles");
}

pub(crate) fn files_root() -> PathBuf {
    if cfg!(target_os = "android") {
        "/storage/emulated/0".into()
    } else {
        std::env::var_os("HOME").map_or_else(|| ".".into(), PathBuf::from)
    }
}

/// Latest fix: latitude, longitude, accuracy in metres.
pub(crate) static FIX: Mutex<Option<(f64, f64, f32)>> = Mutex::new(None);

pub(crate) fn location_state() -> i32 {
    #[cfg(target_os = "android")]
    return android::get("locationState").unwrap_or(0);
    #[cfg(not(target_os = "android"))]
    1
}

pub(crate) fn ask_location() {
    #[cfg(target_os = "android")]
    android::get("askLocation");
}

#[allow(unused_variables)]
pub(crate) fn share(p: &Path) {
    #[cfg(target_os = "android")]
    android::share(&p.to_string_lossy());
}

pub(crate) fn pick_photo() {
    #[cfg(target_os = "android")]
    android::get("openPhoto");
}

#[allow(unused_variables)]
pub(crate) fn keep_awake(on: bool) {
    #[cfg(target_os = "android")]
    android::call_bool("keepAwake", on);
}

pub(crate) fn open_system() {
    #[cfg(target_os = "android")]
    android::get("openSystem");
}

#[allow(unused_variables)]
/// Edits the file text in place; `r` is in physical pixels. Save posts EDIT_FILE.
#[allow(unused_variables)]
pub(crate) fn edit_inline(r: eframe::egui::Rect, text: &str, dark: bool) {
    #[cfg(target_os = "android")]
    android::edit_inline(r, text, dark);
}

/// Sends the app to the background, as Back does on the home screen.
pub(crate) fn leave_app() {
    #[cfg(target_os = "android")]
    android::leave();
}

#[allow(unused_variables)]
pub(crate) fn set_bars(light: bool) {
    #[cfg(target_os = "android")]
    android::call_bool("setLightBars", light);
}

#[allow(unused_variables)]
pub(crate) fn edit_text(kind: i32, title: &str, text: &str, single_line: bool, dark: bool) {
    #[cfg(target_os = "android")]
    android::edit(kind, title, text, single_line, dark);
}

/// Starts a fling; positions are in physical pixels. False where there is none (desktop).
#[allow(unused_variables)]
pub(crate) fn start_fling(y: f32, velocity: f32, max: f32) -> bool {
    #[cfg(target_os = "android")]
    return android::fling(y as i32, velocity as i32, max as i32);
    #[cfg(not(target_os = "android"))]
    false
}

/// Current fling position, or None once it has finished.
pub(crate) fn fling_step() -> Option<f32> {
    #[cfg(target_os = "android")]
    return android::fling_step();
    #[cfg(not(target_os = "android"))]
    None
}

pub(crate) fn stop_fling() {
    #[cfg(target_os = "android")]
    android::stop_fling();
}

pub(crate) fn post(r: Incoming) {
    *INBOX.lock().unwrap() = Some(r);
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}

pub(crate) fn read_path(p: &Path) {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    post(std::fs::read(p).map(|b| (name, b)).map_err(|e| e.to_string()));
}

pub(crate) fn cfg_path() -> PathBuf {
    CFG.get().cloned().unwrap_or_else(|| {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("geopoints.cfg")))
            .unwrap_or_else(|| "geopoints.cfg".into())
    })
}

#[cfg(not(target_os = "android"))]
pub(crate) fn pick_file() {
    std::thread::spawn(|| {
        if let Some(f) = rfd::FileDialog::new()
            .add_filter("Points (TXT, CSV, KML, GPX)", &["txt", "csv", "kml", "gpx", "xyz", "pts"])
            .add_filter("DXF drawing", &["dxf"])
            .add_filter("All files", &["*"])
            .pick_file()
        {
            read_path(&f);
        }
    });
}

#[cfg(target_os = "android")]
pub(crate) fn pick_file() {
    android::pick();
}

#[cfg(not(target_os = "android"))]
pub fn run_desktop() {
    let icon = egui::IconData { rgba: include_bytes!("../assets/icon64.rgba").to_vec(), width: 64, height: 64 };
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("GeoPoints")
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([360.0, 480.0])
            .with_icon(icon),
        ..Default::default()
    };
    let _ = eframe::run_native("GeoPoints", opts, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))));
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
    if let Some(p) = app.internal_data_path() {
        let _ = CFG.set(p.join("geopoints.cfg"));
    }
    let _ = android::APP.set(app.clone());
    let opts = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    let _ = eframe::run_native("GeoPoints", opts, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))));
}

#[cfg(target_os = "android")]
pub(crate) mod android {
    use jni::{
        objects::{JByteArray, JObject, JString, JValue},
        sys::{jboolean, jint},
        JNIEnv, JavaVM,
    };
    use std::sync::{atomic::Ordering, OnceLock};

    pub static APP: OnceLock<android_activity::AndroidApp> = OnceLock::new();

    fn call(method: &str, sig: &str, args: &[JValue]) -> Result<i32, String> {
        let app = APP.get().ok_or("app not ready")?;
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(|e| e.to_string())?;
        // Stays attached: flinging calls in here every frame.
        let mut env = vm.attach_current_thread_permanently().map_err(|e| e.to_string())?;
        let act = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
        let r = env.call_method(&act, method, sig, args);
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        // Zero for void methods.
        r.map(|v| v.i().unwrap_or(0)).map_err(|e| e.to_string())
    }

    pub fn share(path: &str) {
        let Some(app) = APP.get() else { return };
        let Ok(vm) = (unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }) else { return };
        let Ok(mut env) = vm.attach_current_thread_permanently() else { return };
        let Ok(s) = env.new_string(path) else { return };
        let _ = call("share", "(Ljava/lang/String;)V", &[JValue::Object(&s)]);
    }

    pub fn get(method: &str) -> Option<i32> {
        call(method, "()I", &[]).ok()
    }

    pub fn fling(y: i32, velocity: i32, max: i32) -> bool {
        call("fling", "(III)V", &[JValue::Int(y), JValue::Int(velocity), JValue::Int(max)]).is_ok()
    }

    pub fn fling_step() -> Option<f32> {
        call("flingStep", "()I", &[]).ok().filter(|y| *y >= 0).map(|y| y as f32)
    }

    pub fn stop_fling() {
        let _ = call("stopFling", "()V", &[]);
    }

    pub fn edit(kind: i32, title: &str, text: &str, single_line: bool, dark: bool) {
        let Some(app) = APP.get() else { return };
        let Ok(vm) = (unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }) else { return };
        let Ok(mut env) = vm.attach_current_thread() else { return };
        let r = env.with_local_frame(8, |env| -> Result<(), jni::errors::Error> {
            let (h, t) = (env.new_string(title)?, env.new_string(text)?);
            let act = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
            let args = [JValue::Int(kind), JValue::Object(&h), JValue::Object(&t), JValue::Bool(single_line as jboolean), JValue::Bool(dark as jboolean)];
            env.call_method(&act, "editText", "(ILjava/lang/String;Ljava/lang/String;ZZ)V", &args)?;
            Ok(())
        });
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        if let Err(e) = r {
            crate::post(Err(format!("Cannot open the editor: {e}")));
        }
    }

    pub fn pick() {
        if let Err(e) = call("openPicker", "()V", &[]) {
            crate::post(Err(format!("Cannot open the file picker: {e}")));
        }
    }

    pub fn fetch(url: &str, path: &str) {
        let Some(app) = APP.get() else { return };
        let Ok(vm) = (unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }) else { return };
        let Ok(mut env) = vm.attach_current_thread() else { return };
        // Local strings are released with the frame.
        let _ = env.with_local_frame(8, |env| -> Result<(), jni::errors::Error> {
            let (u, p) = (env.new_string(url)?, env.new_string(path)?);
            let act = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
            env.call_method(&act, "fetchTile", "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&u), JValue::Object(&p)])?;
            Ok(())
        });
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
    }

    pub fn edit_inline(r: eframe::egui::Rect, text: &str, dark: bool) {
        let Some(app) = APP.get() else { return };
        let Ok(vm) = (unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }) else { return };
        let Ok(mut env) = vm.attach_current_thread() else { return };
        let res = env.with_local_frame(8, |env| -> Result<(), jni::errors::Error> {
            let t = env.new_string(text)?;
            let act = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
            let args = [JValue::Int(r.left() as i32), JValue::Int(r.top() as i32), JValue::Int(r.width() as i32), JValue::Int(r.height() as i32), JValue::Object(&t), JValue::Bool(dark as jboolean)];
            env.call_method(&act, "editInline", "(IIIILjava/lang/String;Z)V", &args)?;
            Ok(())
        });
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        if let Err(e) = res {
            crate::post(Err(format!("Cannot open the editor: {e}")));
        }
    }

    pub fn leave() {
        let _ = call("moveTaskToBack", "(Z)Z", &[JValue::Bool(1)]);
    }

    pub fn call_bool(method: &str, v: bool) {
        let _ = call(method, "(Z)V", &[JValue::Bool(v as jboolean)]);
    }

    #[no_mangle]
    pub extern "system" fn Java_com_geopoints_MainActivity_nativeFile(mut env: JNIEnv, _this: JObject, name: JString, data: JByteArray) {
        let n: String = env.get_string(&name).map(|s| s.into()).unwrap_or_default();
        match env.convert_byte_array(&data) {
            Ok(b) => crate::post(Ok((n, b))),
            Err(e) => crate::post(Err(e.to_string())),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_com_geopoints_MainActivity_nativeEdited(mut env: JNIEnv, _this: JObject, kind: jint, text: JString) {
        let Ok(t) = env.get_string(&text).map(String::from) else { return };
        *crate::EDITED.lock().unwrap() = Some((kind, t));
        if let Some(c) = crate::CTX.get() {
            c.request_repaint();
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_com_geopoints_MainActivity_nativeInsets(_env: JNIEnv, _this: JObject, l: jint, t: jint, r: jint, b: jint) {
        for (i, v) in [l, t, r, b].into_iter().enumerate() {
            crate::INSETS[i].store(v, Ordering::Relaxed);
        }
        if let Some(c) = crate::CTX.get() {
            c.request_repaint();
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_com_geopoints_MainActivity_nativeLocation(_env: JNIEnv, _this: JObject, lat: f64, lon: f64, acc: f32, alt: f64) {
        *crate::FIX_INFO.lock().unwrap() = Some((alt, std::time::Instant::now()));
        *crate::FIX.lock().unwrap() = Some((lat, lon, acc));
        if let Some(c) = crate::CTX.get() {
            c.request_repaint();
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_com_geopoints_MainActivity_nativePhoto(mut env: JNIEnv, _this: JObject, lat: f64, lon: f64, alt: f64, name: JString) {
        let n: String = env.get_string(&name).map(|s| s.into()).unwrap_or_default();
        *crate::PHOTO.lock().unwrap() = Some((lat, lon, alt, n));
        if let Some(c) = crate::CTX.get() {
            c.request_repaint();
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_com_geopoints_MainActivity_nativeBack(_env: JNIEnv, _this: JObject) -> jboolean {
        if crate::HOME.load(Ordering::Relaxed) {
            return 0;
        }
        crate::BACK.store(true, Ordering::Relaxed);
        if let Some(c) = crate::CTX.get() {
            c.request_repaint();
        }
        1
    }
}
