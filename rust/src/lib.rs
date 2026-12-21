mod export;
mod icons;
mod model;
mod ui;

use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Mutex, OnceLock},
};

type Incoming = Result<(String, Vec<u8>), String>;

pub(crate) static INBOX: Mutex<Option<Incoming>> = Mutex::new(None);
pub(crate) static CTX: OnceLock<egui::Context> = OnceLock::new();
pub(crate) static CFG: OnceLock<PathBuf> = OnceLock::new();
pub(crate) static BACK: AtomicBool = AtomicBool::new(false);
pub(crate) static HOME: AtomicBool = AtomicBool::new(true);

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
            .add_filter("Points (TXT, CSV, KML)", &["txt", "csv", "kml", "xyz", "pts"])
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
    let opts = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    let _ = eframe::run_native("GeoPoints", opts, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))));
}

#[cfg(target_os = "android")]
mod android {
    use jni::{
        objects::{JByteArray, JObject, JString},
        sys::jboolean,
        JNIEnv, JavaVM,
    };
    use std::sync::atomic::Ordering;

    pub fn pick() {
        let c = ndk_context::android_context();
        let Ok(vm) = (unsafe { JavaVM::from_raw(c.vm().cast()) }) else { return };
        let Ok(mut env) = vm.attach_current_thread() else { return };
        let act = unsafe { JObject::from_raw(c.context().cast()) };
        let _ = env.call_method(&act, "openPicker", "()V", &[]);
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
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
