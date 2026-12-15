#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod canvas;
mod config;
mod loader;
mod theme;
mod ui_bars;
mod widgets;

use app::{ComparatorApp, normalize_cli_paths};
use config::AppConfig;
use eframe::egui;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    let initial_paths = normalize_cli_paths(std::env::args());
    let saved_config = AppConfig::load();

    let icon = build_app_icon();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Comparador de Imágenes")
        .with_min_inner_size([680.0, 440.0])
        .with_decorations(false)
        .with_drag_and_drop(true)
        .with_icon(Arc::new(icon));

    if saved_config.remember_window {
        viewport = viewport.with_inner_size([saved_config.window_width, saved_config.window_height]);
        if let (Some(x), Some(y)) = (saved_config.window_x, saved_config.window_y) {
            if is_position_on_virtual_screen(x, y, saved_config.window_width, saved_config.window_height) {
                viewport = viewport.with_position([x, y]);
            }
        }
        if saved_config.window_maximized {
            viewport = viewport.with_maximized(true);
        }
    } else {
        viewport = viewport.with_inner_size([1240.0, 780.0]);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Comparador de Imágenes",
        options,
        Box::new(move |cc| {
            apply_windows_titlebar_color(cc);
            Ok(Box::new(ComparatorApp::new(cc, initial_paths, saved_config)))
        }),
    )
}

#[cfg(target_os = "windows")]
fn is_position_on_virtual_screen(x: f32, y: f32, w: f32, h: f32) -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetSystemMetrics(n_index: i32) -> i32;
    }
    const SM_XVIRTUALSCREEN: i32 = 76;
    const SM_YVIRTUALSCREEN: i32 = 77;
    const SM_CXVIRTUALSCREEN: i32 = 78;
    const SM_CYVIRTUALSCREEN: i32 = 79;

    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN) as f32;
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN) as f32;
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN) as f32;
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN) as f32;
        if vw <= 0.0 || vh <= 0.0 {
            return true;
        }
        // Require at least 100px of the window to overlap the virtual desktop
        x + w > vx + 100.0 && x < vx + vw - 100.0 && y + h > vy + 60.0 && y < vy + vh - 60.0
    }
}

#[cfg(not(target_os = "windows"))]
fn is_position_on_virtual_screen(_x: f32, _y: f32, _w: f32, _h: f32) -> bool {
    true
}

#[cfg(target_os = "windows")]
fn apply_windows_titlebar_color(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::c_void;

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            dw_attribute: u32,
            pv_attribute: *const c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    if let Ok(handle) = cc.window_handle() {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = win32.hwnd.get() as *mut c_void;
            const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
            const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
            const DWMWA_BORDER_COLOR: u32 = 34;
            const DWMWCP_ROUND: u32 = 2;

            let dark_mode: u32 = 1;
            let corner_pref: u32 = DWMWCP_ROUND;
            // Subtle dark border matching COLOR_BORDER = rgb(46, 46, 51) -> 0x00BBGGRR
            let border_color: u32 = (51 << 16) | (46 << 8) | 46;

            unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    (&dark_mode as *const u32).cast(),
                    std::mem::size_of::<u32>() as u32,
                );
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&corner_pref as *const u32).cast(),
                    std::mem::size_of::<u32>() as u32,
                );
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_BORDER_COLOR,
                    (&border_color as *const u32).cast(),
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_windows_titlebar_color(_cc: &eframe::CreationContext<'_>) {}

/// Loads the official 256x256 RGBA app icon (rendered from `assets/icon.svg`).
fn build_app_icon() -> egui::IconData {
    const ICON_PNG: &[u8] = include_bytes!("../assets/icon_256.png");
    let img = image::load_from_memory_with_format(ICON_PNG, image::ImageFormat::Png)
        .expect("embedded icon_256.png must be valid PNG")
        .to_rgba8();
    let (width, height) = img.dimensions();
    egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    }
}
