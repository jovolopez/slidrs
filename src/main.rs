#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod canvas;
mod config;
mod i18n;
mod icons;
mod loader;
mod theme;
mod ui_bars;
mod updater;
mod widgets;

#[cfg(feature = "tooling")]
use app::SplitAxis;
#[cfg(feature = "tooling")]
use updater::{ReleaseInfo, UpdateState};
use app::{SlidrsApp, normalize_cli_paths, view};
use config::AppConfig;
use rune::{App, AppSpec, ColorScheme, ResizeSync, Titlebar, Tx, WindowPlacement};
use theme::TOP_BAR_HEIGHT;

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon_256.png");

fn main() {
    let headless = rune::is_headless();
    if !headless {
        let _ = rune::set_app_icon(APP_ICON_PNG.to_vec());
        updater::cleanup_old_binary();
    }

    let saved_config = if headless {
        AppConfig::default()
    } else {
        AppConfig::load()
    };

    let initial_size = if saved_config.remember_window {
        (saved_config.window_width, saved_config.window_height)
    } else {
        (1240.0, 780.0)
    };

    let saved_placement = if !headless && saved_config.remember_window {
        saved_config.window_x.zip(saved_config.window_y).map(|(x, y)| {
            WindowPlacement {
                position: (x.round() as i32, y.round() as i32),
                content_size: (
                    saved_config.window_width.round() as u32,
                    saved_config.window_height.round() as u32,
                ),
                scale: 1.0,
                maximized: saved_config.window_maximized,
                full_screen: false,
                restore: None,
                ..WindowPlacement::default()
            }
        })
    } else {
        None
    };

    let spec = AppSpec::<SlidrsApp> {
        min_size: Some((320.0, 240.0)),
        setup: Some(|s, waker| {
            s.loader.attach_waker(waker.clone());
            s.updater.attach_waker(waker);
            if !s.is_headless_scene {
                s.start_update_check(true);
            }
        }),
        poll: Some(|s, _clock, _tx| s.process_worker_events()),
        on_key: Some(|s, ev, tx| s.handle_key(ev, tx)),
        #[cfg(feature = "tooling")]
        scenes: &[
            ("demo", |s: &mut SlidrsApp| {
                s.seed_readme_demo_scene();
            }),
            ("empty", |s: &mut SlidrsApp| {
                s.is_headless_scene = true;
            }),
            ("compared", |s: &mut SlidrsApp| {
                s.seed_demo_scene();
                s.show_labels = true;
                s.split_ratio = 0.52;
            }),
            ("compared-vertical", |s: &mut SlidrsApp| {
                s.seed_demo_scene();
                s.split_axis = SplitAxis::VerticalSwipe;
                s.show_labels = true;
                s.split_ratio = 0.48;
            }),
            ("menu", |s: &mut SlidrsApp| {
                s.seed_demo_scene();
                s.menu_open = true;
                s.language_picker_open = true;
            }),
            ("autohide", |s: &mut SlidrsApp| {
                s.seed_demo_scene();
                s.auto_hide_bars = true;
                s.top_bar_revealed = true;
                s.bottom_bar_revealed = true;
                s.show_labels = true;
            }),
            ("update-available", |s: &mut SlidrsApp| {
                s.seed_demo_scene();
                s.update_state = UpdateState::Available(ReleaseInfo {
                    tag: "v0.3.0".into(),
                    asset_name: "slidrs-v0.3.0-windows-x64.exe".into(),
                    download_url: String::new(),
                    asset_size: 16_000_000,
                    checksums_url: None,
                });
            }),
            ("update-downloading", |s: &mut SlidrsApp| {
                s.seed_demo_scene();
                s.update_state = UpdateState::Downloading {
                    release: ReleaseInfo {
                        tag: "v0.3.0".into(),
                        asset_name: "slidrs-v0.3.0-windows-x64.exe".into(),
                        download_url: String::new(),
                        asset_size: 16_000_000,
                        checksums_url: None,
                    },
                    downloaded: 10_400_000,
                    total: Some(16_000_000),
                };
            }),
            ("update-ready", |s: &mut SlidrsApp| {
                s.seed_demo_scene();
                s.update_state = UpdateState::ReadyToRestart {
                    release: ReleaseInfo {
                        tag: "v0.3.0".into(),
                        asset_name: "slidrs-v0.3.0-windows-x64.exe".into(),
                        download_url: String::new(),
                        asset_size: 16_000_000,
                        checksums_url: None,
                    },
                    staged_path: std::path::PathBuf::from("slidrs-v0.3.0.exe"),
                };
            }),
        ],
        ..AppSpec::new("slidrs", initial_size, SlidrsApp::default_headless, view)
    };

    let mut app = App::new(spec)
        .color_scheme(ColorScheme::Dark)
        .titlebar(Titlebar::new(TOP_BAR_HEIGHT))
        .resize_sync(ResizeSync::On)
        .on_file_drag(|s: &mut SlidrsApp, over: bool, _: &mut Tx| {
            s.file_dragging = over;
        })
        .on_placement(|s: &mut SlidrsApp, placement: WindowPlacement, _: &mut Tx| {
            s.update_placement(placement);
            false
        })
        .on_close(|s: &mut SlidrsApp, _: &mut Tx| {
            s.save_config();
        });

    if !headless {
        let initial_paths = normalize_cli_paths(rune::extra_args().iter().cloned());
        app = app.init(move || SlidrsApp::new(initial_paths, saved_config, false));
        if let Some(placement) = saved_placement {
            app = app.window_placement(placement);
        }
    }

    app.run();
}
