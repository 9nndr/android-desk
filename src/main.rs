#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adb;
mod config;
mod counter;
mod embedded;
mod icons;
mod lumina;
mod model;
mod scrcpy;
mod tools;
mod ui;
mod whatsnew;
mod worker;

use anyhow::Result;
use clap::Parser;
use config::load_config;
use ui::AndroidDeskApp;
use worker::BackendHandle;

#[derive(Debug, Parser)]
#[command(
    name = "android-desk",
    version,
    about = "Open-source DeX-style Android desktop workspace built in Rust (scrcpy 3.x + ADB)"
)]
struct Cli {
    /// Check detected ADB and scrcpy binaries and print connected devices, then exit.
    #[arg(long)]
    check: bool,
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // A software OpenGL (Mesa llvmpipe) shipped beside the exe has to be the one that answers
    // the very first GL call, otherwise the driver that cannot do 3.3 wins by default.
    #[cfg(windows)]
    preload_bundled_opengl();
    let cli = Cli::parse();
    let cfg = load_config();

    if cli.check {
        let detected = tools::detect_tools(cfg.adb_override.as_deref(), cfg.scrcpy_override.as_deref());
        println!(
            "ADB: {} ({})",
            detected
                .adb_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "not found".to_string()),
            detected.adb_version.as_deref().unwrap_or("n/a")
        );
        println!(
            "scrcpy: {} ({}, virtual-displays={})",
            detected
                .scrcpy_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "not found".to_string()),
            detected.scrcpy_version.as_deref().unwrap_or("n/a"),
            detected.scrcpy_supports_vd
        );
        if let Some(srv) = &detected.scrcpy_server_path {
            println!("scrcpy-server: {}", srv.display());
        }
        if let Some(adb_path) = &detected.adb_path {
            match adb::list_devices(adb_path) {
                Ok(devs) if devs.is_empty() => println!("Devices: none attached"),
                Ok(devs) => {
                    println!("Devices ({}):", devs.len());
                    for d in devs {
                        println!(
                            "  - {} [{}] {} ({})",
                            d.serial,
                            d.transport.label(),
                            d.model,
                            d.state.label()
                        );
                    }
                }
                Err(e) => println!("Devices: error ({e})"),
            }
        }
        return Ok(());
    }

    counter::start(
        "android-desk",
        env!("CARGO_PKG_VERSION").to_string(),
        config::config_path().with_file_name("device-count.json"),
        || load_config().count_device,
    );
    let backend = BackendHandle::spawn(cfg);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Android Desk")
        .with_app_id("android-desk")
        .with_decorations(false)
        .with_inner_size([1200.0, 780.0])
        .with_min_inner_size([880.0, 580.0]);
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let outcome = eframe::run_native(
        "Android Desk",
        native_options,
        Box::new(move |cc| Ok(Box::new(AndroidDeskApp::new(cc, backend)))),
    );

    match outcome {
        Ok(()) => Ok(()),
        Err(err) => {
            let detail = format!("eframe failed: {err}");
            let log_path = write_startup_error(&detail);
            show_startup_error(&detail, log_path.as_deref());
            Err(anyhow::anyhow!(detail))
        }
    }
}

/// Load the copy of opengl32.dll that sits next to the executable, by absolute path.
#[cfg(windows)]
fn preload_bundled_opengl() {
    let dir = match std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
    {
        Some(dir) => dir,
        None => return,
    };
    let dll = dir.join("opengl32.dll");
    if dll.is_file() {
        let wide: Vec<u16> = dll
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            LoadLibraryW(wide.as_ptr());
        }
    }
}

/// Write a startup failure next to the executable and in the config folder, so a window that
/// never appears still leaves something to read. The program is built as a GUI binary: with no
/// console and no dialog, a failure is otherwise completely silent.
fn write_startup_error(detail: &str) -> Option<std::path::PathBuf> {
    use std::io::Write;

    let mut targets: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            targets.push(dir.join("android-desk-error.txt"));
        }
    }
    if let Some(dir) = dirs::config_dir() {
        targets.push(dir.join("android-desk").join("startup-error.txt"));
    }

    let mut written: Option<std::path::PathBuf> = None;
    for path in targets {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut file) = std::fs::File::create(&path) {
            let _ = writeln!(file, "{detail}");
            let _ = writeln!(
                file,
                "os: {} {}",
                std::env::consts::OS,
                std::env::consts::ARCH
            );
            if written.is_none() {
                written = Some(path);
            }
        }
    }
    written
}

#[cfg(windows)]
fn show_startup_error(detail: &str, log_path: Option<&std::path::Path>) {
    let body = match log_path {
        Some(path) => format!(
            "تعذر فتح البرنامج.\n\nالتفاصيل محفوظة في الملف:\n{}\n\n{}",
            path.display(),
            detail
        ),
        None => format!("تعذر فتح البرنامج.\n\n{detail}"),
    };
    let title = "Android Desk";
    let body_wide: Vec<u16> = body.encode_utf16().chain(std::iter::once(0)).collect();
    let title_wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body_wide.as_ptr(),
            title_wide.as_ptr(),
            0x0000_0010,
        );
    }
}

#[cfg(not(windows))]
fn show_startup_error(detail: &str, log_path: Option<&std::path::Path>) {
    eprintln!("{detail}");
    if let Some(path) = log_path {
        eprintln!("details: {}", path.display());
    }
}

#[cfg(windows)]
unsafe extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut core::ffi::c_void;
    fn MessageBoxW(
        window: *mut core::ffi::c_void,
        text: *const u16,
        caption: *const u16,
        flags: u32,
    ) -> i32;
}

fn load_window_icon() -> Option<egui::IconData> {
    const ICON_PNG: &[u8] = include_bytes!("../assets/android-desk-256.png");
    let img = image::load_from_memory_with_format(ICON_PNG, image::ImageFormat::Png).ok()?;
    let rgba = img.to_rgba8();
    Some(egui::IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}
