use crate::config::{AppConfig, SavedSplitAxis};
use crate::loader::{
    ImageLoader, Slot, WorkerEvent, folder_display_name, is_supported_image, natural_cmp,
    normalize_folder_key, parse_pasted_paths, read_clipboard_paths_os, scan_folder_images,
};
use crate::theme::*;
use crate::widgets::load_small_app_icon_texture;
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontId, Id, Key, Pos2, Rect, StrokeKind,
    TextureHandle, TextureOptions, Vec2, pos2, vec2,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitAxis {
    /// Vertical dividing line moving Left <-> Right (Image A left, Image B right)
    HorizontalSwipe,
    /// Horizontal dividing line moving Top <-> Bottom (Image A top, Image B bottom)
    VerticalSwipe,
}

impl SplitAxis {
    pub(crate) fn toggle(&mut self) {
        *self = match self {
            SplitAxis::HorizontalSwipe => SplitAxis::VerticalSwipe,
            SplitAxis::VerticalSwipe => SplitAxis::HorizontalSwipe,
        };
    }
}

pub(crate) struct LibraryFolder {
    pub(crate) key: PathBuf,
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) count: usize,
    pub(crate) color_idx: usize,
}

pub(crate) struct LibraryItem {
    pub(crate) path: PathBuf,
    pub(crate) folder_key: PathBuf,
    pub(crate) folder_name: String,
    pub(crate) folder_color_idx: usize,
    pub(crate) name: String,
    pub(crate) file_size: u64,
    pub(crate) dimensions: Option<(u32, u32)>,
    pub(crate) thumb: Option<TextureHandle>,
    pub(crate) thumb_failed: bool,
}

#[derive(Clone)]
pub(crate) struct LoadedFullImage {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) file_size: u64,
    pub(crate) original_size: (u32, u32),
    pub(crate) texture: TextureHandle,
}

#[derive(Default)]
pub(crate) struct SlotState {
    pub(crate) selected_path: Option<PathBuf>,
    pub(crate) loaded: Option<LoadedFullImage>,
    pub(crate) loading: bool,
    pub(crate) pending_gen: u64,
    pub(crate) error: Option<String>,
}

/// Keeps a lightweight snapshot of Slot A before a single-click so that if the user
/// completes a double-click on the same card, we assign B and restore A seamlessly.
pub(crate) struct RecentAClick {
    pub(crate) clicked_path: PathBuf,
    pub(crate) prev_path: Option<PathBuf>,
    pub(crate) prev_loaded: Option<LoadedFullImage>,
    pub(crate) at: Instant,
}

/// Two-step transition for Windows frameless windows so entering fullscreen from a
/// maximized state clears WS_MAXIMIZE first (preventing Windows from clamping to the
/// taskbar work area) and exiting fullscreen restores maximized mode cleanly.
#[derive(Debug, Clone, Copy)]
pub(crate) enum FullscreenTransition {
    None,
    WaitingUnmaximizeToEnterFs { started: Instant },
    WaitingExitFsToMaximize { started: Instant },
}

pub struct ComparatorApp {
    pub(crate) loader: ImageLoader,
    pub(crate) folders: Vec<LibraryFolder>,
    pub(crate) next_folder_color: usize,
    pub(crate) active_folder: Option<PathBuf>,
    pub(crate) last_dialog_dir: Option<PathBuf>,

    pub(crate) library: Vec<LibraryItem>,
    pub(crate) path_to_index: HashMap<PathBuf, usize>,
    pub(crate) thumb_gen: u64,
    pub(crate) search_query: String,

    pub(crate) slot_a: SlotState,
    pub(crate) slot_b: SlotState,
    pub(crate) recent_a_click: Option<RecentAClick>,

    pub(crate) split_axis: SplitAxis,
    pub(crate) split_ratio: f32,
    pub(crate) dragging_slider: bool,

    pub(crate) zoom: f32,
    pub(crate) pan: Vec2,

    pub(crate) show_sidebar: bool,
    pub(crate) show_labels: bool,
    pub(crate) menu_open: bool,
    pub(crate) menu_anchor: Pos2,
    pub(crate) menu_btn_rect: Rect,
    pub(crate) auto_hide_bars: bool,
    pub(crate) top_bar_revealed: bool,
    pub(crate) bottom_bar_revealed: bool,
    pub(crate) sidebar_actions_x_min: Option<f32>,
    pub(crate) remember_window: bool,
    pub(crate) remember_folders: bool,
    pub(crate) remember_images: bool,
    pub(crate) app_icon_tex: Option<TextureHandle>,
    pub(crate) saved_window_size: Vec2,
    pub(crate) saved_window_pos: Option<Pos2>,
    pub(crate) saved_window_maximized: bool,
    pub(crate) sidebar_width: f32,
    pub(crate) was_maximized_before_fs: bool,
    pub(crate) fs_transition: FullscreenTransition,
    pub(crate) status_error: Option<String>,
}

impl ComparatorApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        initial_args: Vec<PathBuf>,
        cfg: AppConfig,
    ) -> Self {
        apply_studio_theme(&cc.egui_ctx);

        let loader = ImageLoader::new(cc.egui_ctx.clone());
        let saved_folders = cfg.saved_folders;
        let saved_slot_a = cfg.saved_slot_a;
        let saved_slot_b = cfg.saved_slot_b;
        let app_icon_tex = load_small_app_icon_texture(&cc.egui_ctx);
        let saved_window_pos = match (cfg.window_x, cfg.window_y) {
            (Some(x), Some(y)) => Some(pos2(x, y)),
            _ => None,
        };
        let split_axis = match cfg.split_axis {
            SavedSplitAxis::Horizontal => SplitAxis::HorizontalSwipe,
            SavedSplitAxis::Vertical => SplitAxis::VerticalSwipe,
        };

        let mut app = Self {
            loader,
            folders: Vec::new(),
            next_folder_color: 0,
            active_folder: None,
            last_dialog_dir: cfg.last_dialog_dir,

            library: Vec::new(),
            path_to_index: HashMap::new(),
            thumb_gen: 0,
            search_query: String::new(),

            slot_a: SlotState::default(),
            slot_b: SlotState::default(),
            recent_a_click: None,

            split_axis,
            split_ratio: 0.5,
            dragging_slider: false,

            zoom: 1.0,
            pan: Vec2::ZERO,

            show_sidebar: cfg.show_sidebar,
            show_labels: cfg.show_labels,
            menu_open: false,
            menu_anchor: Pos2::ZERO,
            menu_btn_rect: Rect::NOTHING,
            auto_hide_bars: cfg.auto_hide_bars,
            top_bar_revealed: false,
            bottom_bar_revealed: false,
            sidebar_actions_x_min: None,
            remember_window: cfg.remember_window,
            remember_folders: cfg.remember_folders,
            remember_images: cfg.remember_images,
            app_icon_tex,
            saved_window_size: vec2(cfg.window_width, cfg.window_height),
            saved_window_pos,
            saved_window_maximized: cfg.window_maximized,
            sidebar_width: if cfg.remember_window {
                cfg.sidebar_width
            } else {
                282.0
            },
            was_maximized_before_fs: false,
            fs_transition: FullscreenTransition::None,
            status_error: None,
        };

        if !initial_args.is_empty() {
            app.handle_initial_paths(initial_args);
        } else {
            if app.remember_folders && !saved_folders.is_empty() {
                for folder in saved_folders {
                    if folder.is_dir() {
                        app.add_folder(folder, false);
                    }
                }
            }
            let mut restored_any_image = false;
            if app.remember_images {
                if let Some(path_a) = saved_slot_a {
                    if path_a.is_file() {
                        app.assign_slot(Slot::A, path_a);
                        restored_any_image = true;
                    }
                }
                if let Some(path_b) = saved_slot_b {
                    if path_b.is_file() {
                        app.assign_slot(Slot::B, path_b);
                        restored_any_image = true;
                    }
                }
            }
            if !restored_any_image && !app.library.is_empty() {
                app.auto_fill_empty_slots();
            }
        }
        app
    }

    fn build_config(&self) -> AppConfig {
        AppConfig {
            auto_hide_bars: self.auto_hide_bars,
            show_sidebar: self.show_sidebar,
            show_labels: self.show_labels,
            split_axis: match self.split_axis {
                SplitAxis::HorizontalSwipe => SavedSplitAxis::Horizontal,
                SplitAxis::VerticalSwipe => SavedSplitAxis::Vertical,
            },
            remember_window: self.remember_window,
            window_width: self.saved_window_size.x.clamp(680.0, 7680.0),
            window_height: self.saved_window_size.y.clamp(440.0, 4320.0),
            window_x: self.saved_window_pos.map(|p| p.x),
            window_y: self.saved_window_pos.map(|p| p.y),
            window_maximized: self.saved_window_maximized,
            sidebar_width: self.sidebar_width.clamp(220.0, 500.0),
            remember_folders: self.remember_folders,
            saved_folders: if self.remember_folders {
                self.folders.iter().map(|f| f.path.clone()).collect()
            } else {
                Vec::new()
            },
            last_dialog_dir: self.last_dialog_dir.clone(),
            remember_images: self.remember_images,
            saved_slot_a: if self.remember_images {
                self.slot_a.selected_path.clone()
            } else {
                None
            },
            saved_slot_b: if self.remember_images {
                self.slot_b.selected_path.clone()
            } else {
                None
            },
        }
    }

    pub(crate) fn save_config(&self) {
        self.build_config().save();
    }

    fn track_window_geometry(&mut self, ctx: &egui::Context) {
        let (is_max, is_fs, inner_rect, outer_rect) = ctx.input(|i| {
            let vp = i.viewport();
            (
                vp.maximized.unwrap_or(false),
                vp.fullscreen.unwrap_or(false),
                vp.inner_rect,
                vp.outer_rect,
            )
        });

        if !is_fs {
            self.saved_window_maximized = is_max;
            if !is_max {
                if let Some(ir) = inner_rect {
                    if ir.width() >= 680.0 && ir.height() >= 440.0 {
                        self.saved_window_size = ir.size();
                    }
                }
                if let Some(or) = outer_rect {
                    self.saved_window_pos = Some(or.min);
                }
            }
        } else {
            self.saved_window_maximized = self.was_maximized_before_fs;
        }

        if self.show_sidebar {
            if let Some(w) = ctx.memory(|m| m.area_rect(Id::new("library_panel")).map(|r| r.width()))
            {
                if (220.0..=500.0).contains(&w) {
                    self.sidebar_width = w;
                }
            }
        }
    }

    fn handle_initial_paths(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }

        let dirs: Vec<PathBuf> = paths.iter().filter(|p| p.is_dir()).cloned().collect();
        let imgs: Vec<PathBuf> = paths
            .iter()
            .filter(|p| is_supported_image(p))
            .cloned()
            .collect();

        if !dirs.is_empty() {
            for dir in dirs {
                self.add_folder(dir, false);
            }
            self.auto_fill_empty_slots();
            return;
        }

        if !imgs.is_empty() {
            for img in &imgs {
                if let Some(parent) = img.parent() {
                    self.add_folder(parent.to_path_buf(), false);
                }
            }
            self.assign_slot(Slot::A, imgs[0].clone());
            if let Some(second) = imgs.get(1) {
                self.assign_slot(Slot::B, second.clone());
            } else {
                self.auto_fill_empty_slots();
            }
        }
    }

    pub(crate) fn pick_folders_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new().set_title("Agregar carpeta(s) a la librería");
        if let Some(dir) = &self.last_dialog_dir {
            dialog = dialog.set_directory(dir);
        }
        if let Some(picked) = dialog.pick_folders() {
            let mut added_any = false;
            for folder in picked {
                self.last_dialog_dir = Some(folder.clone());
                if self.add_folder(folder, false) {
                    added_any = true;
                }
            }
            if added_any {
                self.auto_fill_empty_slots();
                self.save_config();
            }
        }
    }

    /// Adds a folder to the library (or refreshes it if already added).
    /// Returns true if the folder was scanned successfully.
    fn add_folder(&mut self, folder: PathBuf, focus_folder: bool) -> bool {
        let key = normalize_folder_key(&folder);
        let scanned = match scan_folder_images(&folder) {
            Ok(s) => s,
            Err(err) => {
                self.status_error = Some(err);
                return false;
            }
        };

        self.status_error = None;
        self.last_dialog_dir = Some(folder.clone());

        // Preserve any already-decoded thumbnails for paths in this folder
        let mut preserved_thumbs: HashMap<
            PathBuf,
            (Option<TextureHandle>, Option<(u32, u32)>, bool),
        > = HashMap::new();

        let existing_pos = self.folders.iter().position(|f| f.key == key);
        let color_idx = if let Some(pos) = existing_pos {
            let c_idx = self.folders[pos].color_idx;
            self.folders[pos].count = scanned.len();
            self.folders[pos].path = folder.clone();
            self.library.retain(|item| {
                if item.folder_key == key {
                    preserved_thumbs.insert(
                        item.path.clone(),
                        (item.thumb.clone(), item.dimensions, item.thumb_failed),
                    );
                    false
                } else {
                    true
                }
            });
            c_idx
        } else {
            let c_idx = self.next_folder_color % FOLDER_PALETTE.len();
            self.next_folder_color += 1;
            self.folders.push(LibraryFolder {
                key: key.clone(),
                path: folder.clone(),
                name: folder_display_name(&folder),
                count: scanned.len(),
                color_idx: c_idx,
            });
            c_idx
        };

        let folder_name = folder_display_name(&folder);
        for item in scanned {
            let (thumb, dimensions, thumb_failed) = preserved_thumbs
                .remove(&item.path)
                .unwrap_or((None, None, false));
            self.library.push(LibraryItem {
                path: item.path,
                folder_key: key.clone(),
                folder_name: folder_name.clone(),
                folder_color_idx: color_idx,
                name: item.name,
                file_size: item.file_size,
                dimensions,
                thumb,
                thumb_failed,
            });
        }

        // Keep items grouped cleanly by folder order, naturally sorted within each folder
        let folder_order: HashMap<PathBuf, usize> = self
            .folders
            .iter()
            .enumerate()
            .map(|(i, f)| (f.key.clone(), i))
            .collect();
        self.library.sort_by(|a, b| {
            let fa = folder_order.get(&a.folder_key).copied().unwrap_or(usize::MAX);
            let fb = folder_order.get(&b.folder_key).copied().unwrap_or(usize::MAX);
            fa.cmp(&fb).then_with(|| natural_cmp(&a.name, &b.name))
        });

        self.rebuild_index();
        self.enqueue_missing_thumbnails();

        if focus_folder && self.folders.len() > 1 {
            self.active_folder = Some(key);
        }

        true
    }

    pub(crate) fn remove_folder(&mut self, key: &Path) {
        self.folders.retain(|f| f.key.as_path() != key);
        self.library.retain(|item| item.folder_key.as_path() != key);
        if self.active_folder.as_deref() == Some(key) || self.folders.len() <= 1 {
            self.active_folder = None;
        }
        self.rebuild_index();
        self.enqueue_missing_thumbnails();
        self.save_config();
    }

    pub(crate) fn refresh_all_folders(&mut self) {
        let paths: Vec<PathBuf> = self.folders.iter().map(|f| f.path.clone()).collect();
        for p in paths {
            self.add_folder(p, false);
        }
    }

    fn rebuild_index(&mut self) {
        self.path_to_index.clear();
        for (idx, item) in self.library.iter().enumerate() {
            self.path_to_index.insert(item.path.clone(), idx);
        }
    }

    fn enqueue_missing_thumbnails(&mut self) {
        let missing: Vec<PathBuf> = self
            .library
            .iter()
            .filter(|item| item.thumb.is_none() && !item.thumb_failed)
            .map(|item| item.path.clone())
            .collect();
        if !missing.is_empty() {
            self.thumb_gen = self.loader.start_thumbnail_batch(missing);
        }
    }

    fn auto_fill_empty_slots(&mut self) {
        if self.slot_a.selected_path.is_none() {
            if let Some(first) = self.library.first() {
                self.assign_slot(Slot::A, first.path.clone());
            }
        }
        if self.slot_b.selected_path.is_none() {
            let a_path = self.slot_a.selected_path.as_ref();
            if let Some(second) = self
                .library
                .iter()
                .find(|i| Some(&i.path) != a_path)
                .map(|i| i.path.clone())
            {
                self.assign_slot(Slot::B, second);
            }
        }
    }

    fn clear_slot(&mut self, slot: Slot) {
        let generation = self.loader.cancel_full_slot(slot);
        let state = match slot {
            Slot::A => &mut self.slot_a,
            Slot::B => &mut self.slot_b,
        };
        state.selected_path = None;
        state.loaded = None;
        state.loading = false;
        state.pending_gen = generation;
        state.error = None;
    }

    pub(crate) fn assign_slot(&mut self, slot: Slot, path: PathBuf) {
        let state = match slot {
            Slot::A => &mut self.slot_a,
            Slot::B => &mut self.slot_b,
        };
        if state.selected_path.as_ref() == Some(&path) && (state.loaded.is_some() || state.loading) {
            return;
        }
        let generation = self.loader.request_full_image(slot, path.clone());
        state.selected_path = Some(path);
        state.loading = true;
        state.pending_gen = generation;
        state.error = None;
    }

    pub(crate) fn handle_card_single_click(&mut self, path: PathBuf) {
        self.recent_a_click = Some(RecentAClick {
            clicked_path: path.clone(),
            prev_path: self.slot_a.selected_path.clone(),
            prev_loaded: self.slot_a.loaded.clone(),
            at: Instant::now(),
        });
        self.assign_slot(Slot::A, path);
    }

    pub(crate) fn handle_card_double_click(&mut self, path: PathBuf) {
        // If the first click of this double-click just replaced Slot A, restore A cleanly!
        if let Some(recent) = self.recent_a_click.take() {
            if recent.clicked_path == path && recent.at.elapsed() <= Duration::from_millis(850) {
                match (recent.prev_path, recent.prev_loaded) {
                    (Some(prev_path), Some(prev_loaded)) if prev_loaded.path == prev_path => {
                        let cancelled_gen = self.loader.cancel_full_slot(Slot::A);
                        self.slot_a.selected_path = Some(prev_path);
                        self.slot_a.loaded = Some(prev_loaded);
                        self.slot_a.loading = false;
                        self.slot_a.pending_gen = cancelled_gen;
                        self.slot_a.error = None;
                    }
                    (Some(prev_path), _) => {
                        self.assign_slot(Slot::A, prev_path);
                    }
                    (None, _) => {
                        self.clear_slot(Slot::A);
                    }
                }
            }
        }
        self.assign_slot(Slot::B, path);
    }

    pub(crate) fn swap_slots(&mut self) {
        self.recent_a_click = None;
        std::mem::swap(&mut self.slot_a, &mut self.slot_b);
    }

    pub(crate) fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
    }

    pub(crate) fn filtered_indices(&self) -> Vec<usize> {
        let q = self.search_query.trim().to_ascii_lowercase();
        self.library
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                let folder_ok = self
                    .active_folder
                    .as_ref()
                    .map(|f| &item.folder_key == f)
                    .unwrap_or(true);
                let query_ok = q.is_empty()
                    || item.name.to_ascii_lowercase().contains(&q)
                    || item.folder_name.to_ascii_lowercase().contains(&q);
                folder_ok && query_ok
            })
            .map(|(i, _)| i)
            .collect()
    }

    fn step_slot(&mut self, slot: Slot, delta: isize) {
        let indices = self.filtered_indices();
        if indices.is_empty() {
            return;
        }
        let current_path = match slot {
            Slot::A => self.slot_a.selected_path.as_ref(),
            Slot::B => self.slot_b.selected_path.as_ref(),
        };

        let cur_pos = current_path.and_then(|p| {
            indices
                .iter()
                .position(|&lib_idx| &self.library[lib_idx].path == p)
        });

        let next_pos = match cur_pos {
            Some(pos) => {
                let len = indices.len() as isize;
                ((pos as isize + delta).rem_euclid(len)) as usize
            }
            None => 0,
        };

        let next_path = self.library[indices[next_pos]].path.clone();
        self.assign_slot(slot, next_path);
    }

    fn process_worker_events(&mut self, ctx: &egui::Context) {
        for event in self.loader.poll_events() {
            match event {
                WorkerEvent::ThumbnailReady {
                    generation,
                    path,
                    image,
                    original_size,
                } => {
                    if generation != self.thumb_gen {
                        continue;
                    }
                    if let Some(&idx) = self.path_to_index.get(&path) {
                        if let Some(item) = self.library.get_mut(idx) {
                            let tex_name = format!("thumb_{}_{}", generation, idx);
                            let handle = ctx.load_texture(tex_name, image, TextureOptions::LINEAR);
                            item.thumb = Some(handle);
                            item.dimensions = Some(original_size);
                            item.thumb_failed = false;
                        }
                    }
                }
                WorkerEvent::ThumbnailFailed { generation, path } => {
                    if generation != self.thumb_gen {
                        continue;
                    }
                    if let Some(&idx) = self.path_to_index.get(&path) {
                        if let Some(item) = self.library.get_mut(idx) {
                            item.thumb_failed = true;
                        }
                    }
                }
                WorkerEvent::FullImageReady {
                    slot,
                    generation,
                    path,
                    image,
                    original_size,
                    file_size,
                } => {
                    let state = match slot {
                        Slot::A => &mut self.slot_a,
                        Slot::B => &mut self.slot_b,
                    };
                    if generation != state.pending_gen {
                        continue;
                    }
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("imagen")
                        .to_string();
                    let tex_name = format!("full_{:?}_{}", slot, generation);
                    let texture = ctx.load_texture(tex_name, image, TextureOptions::LINEAR);
                    state.loaded = Some(LoadedFullImage {
                        path: path.clone(),
                        name,
                        file_size,
                        original_size,
                        texture,
                    });
                    state.loading = false;
                    state.error = None;

                    if let Some(&idx) = self.path_to_index.get(&path) {
                        if let Some(item) = self.library.get_mut(idx) {
                            item.dimensions = Some(original_size);
                        }
                    }
                }
                WorkerEvent::FullImageFailed {
                    slot,
                    generation,
                    error,
                } => {
                    let state = match slot {
                        Slot::A => &mut self.slot_a,
                        Slot::B => &mut self.slot_b,
                    };
                    if generation != state.pending_gen {
                        continue;
                    }
                    state.loading = false;
                    state.error = Some(error);
                }
            }
        }
    }

    pub(crate) fn import_paths(&mut self, paths: Vec<PathBuf>) -> bool {
        let dirs: Vec<PathBuf> = paths.iter().filter(|p| p.is_dir()).cloned().collect();
        let imgs: Vec<PathBuf> = paths
            .iter()
            .filter(|p| is_supported_image(p))
            .cloned()
            .collect();

        if !dirs.is_empty() {
            let focus_new = dirs.len() == 1 && !self.folders.is_empty();
            let mut loaded_any = false;
            for dir in dirs {
                if self.add_folder(dir, focus_new) {
                    loaded_any = true;
                }
            }
            if loaded_any {
                self.auto_fill_empty_slots();
                self.save_config();
            }
            return loaded_any;
        }

        if !imgs.is_empty() {
            for img in &imgs {
                if let Some(parent) = img.parent() {
                    let key = normalize_folder_key(parent);
                    if !self.folders.iter().any(|f| f.key == key) {
                        self.add_folder(parent.to_path_buf(), false);
                    }
                }
            }
            if imgs.len() >= 2 {
                self.assign_slot(Slot::A, imgs[0].clone());
                self.assign_slot(Slot::B, imgs[1].clone());
            } else if self.slot_a.selected_path.is_none() {
                self.assign_slot(Slot::A, imgs[0].clone());
            } else {
                self.assign_slot(Slot::B, imgs[0].clone());
            }
            self.status_error = None;
            return true;
        }

        false
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        self.import_paths(dropped);
    }

    fn handle_paste(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }

        let (pasted_texts, ctrl_v_pressed) = ctx.input(|i| {
            let mut texts = Vec::new();
            for ev in &i.events {
                if let egui::Event::Paste(s) = ev {
                    texts.push(s.clone());
                }
            }
            let ctrl_v = (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(Key::V);
            (texts, ctrl_v)
        });

        if !pasted_texts.is_empty() {
            let mut paths = Vec::new();
            for t in &pasted_texts {
                paths.extend(parse_pasted_paths(t));
            }
            if !paths.is_empty() && self.import_paths(paths) {
                return;
            }
            // Fallback to OS clipboard (e.g., Windows Explorer CF_HDROP)
            let (os_paths, _) = read_clipboard_paths_os();
            if !os_paths.is_empty() && self.import_paths(os_paths) {
                return;
            }
            self.status_error =
                Some("No se encontró una carpeta o imagen válida en el portapapeles".into());
            return;
        }

        if ctrl_v_pressed {
            let (os_paths, had_content) = read_clipboard_paths_os();
            if !os_paths.is_empty() {
                self.import_paths(os_paths);
            } else if had_content {
                self.status_error =
                    Some("No se encontró una carpeta o imagen válida en el portapapeles".into());
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let mut toggle_fullscreen = false;
        let mut exit_fullscreen = false;
        let mut pref_changed = false;
        ctx.input(|i| {
            if i.key_pressed(Key::F11) {
                toggle_fullscreen = true;
            }
            if i.key_pressed(Key::Escape) {
                exit_fullscreen = true;
            }
            if i.key_pressed(Key::Space) {
                self.split_axis.toggle();
                pref_changed = true;
            }
            if i.key_pressed(Key::S) || i.key_pressed(Key::X) {
                self.swap_slots();
            }
            if i.key_pressed(Key::R) || i.key_pressed(Key::F) || i.key_pressed(Key::Num0) {
                self.reset_view();
            }
            if i.key_pressed(Key::Num5) {
                self.split_ratio = 0.5;
            }
            if i.key_pressed(Key::Tab) {
                self.show_sidebar = !self.show_sidebar;
                pref_changed = true;
            }
            if i.key_pressed(Key::L) {
                self.show_labels = !self.show_labels;
                pref_changed = true;
            }
            // Arrows step B by default; Shift+Arrows step A
            let target_slot = if i.modifiers.shift { Slot::A } else { Slot::B };
            if i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowDown) {
                self.step_slot(target_slot, 1);
            }
            if i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowUp) {
                self.step_slot(target_slot, -1);
            }
            if i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals) {
                self.zoom = (self.zoom * 1.25).clamp(0.25, 16.0);
            }
            if i.key_pressed(Key::Minus) {
                self.zoom = (self.zoom / 1.25).clamp(0.25, 16.0);
                if (self.zoom - 1.0).abs() < 0.05 {
                    self.reset_view();
                }
            }
        });

        if pref_changed {
            self.save_config();
        }

        if toggle_fullscreen {
            self.toggle_fullscreen(ctx);
        } else if exit_fullscreen {
            if self.menu_open {
                self.menu_open = false;
            } else {
                let is_fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                if is_fs {
                    self.exit_fullscreen(ctx);
                }
            }
        }

        let open_folder_shortcut =
            ctx.input(|i| (i.modifiers.ctrl && i.key_pressed(Key::O)) || i.key_pressed(Key::O));
        if open_folder_shortcut {
            self.pick_folders_dialog();
        }
    }

    pub(crate) fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        let is_fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        if is_fs {
            self.exit_fullscreen(ctx);
        } else {
            self.enter_fullscreen(ctx);
        }
    }

    fn enter_fullscreen(&mut self, ctx: &egui::Context) {
        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if is_max {
            self.was_maximized_before_fs = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
            self.fs_transition = FullscreenTransition::WaitingUnmaximizeToEnterFs {
                started: Instant::now(),
            };
            ctx.request_repaint();
        } else {
            self.was_maximized_before_fs = false;
            self.fs_transition = FullscreenTransition::None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
    }

    fn exit_fullscreen(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        if self.was_maximized_before_fs {
            self.was_maximized_before_fs = false;
            self.fs_transition = FullscreenTransition::WaitingExitFsToMaximize {
                started: Instant::now(),
            };
            ctx.request_repaint();
        } else {
            self.fs_transition = FullscreenTransition::None;
        }
    }

    fn process_fullscreen_transition(&mut self, ctx: &egui::Context) {
        match self.fs_transition {
            FullscreenTransition::None => {}
            FullscreenTransition::WaitingUnmaximizeToEnterFs { started } => {
                let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                if !is_max || started.elapsed() >= Duration::from_millis(250) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
                    self.fs_transition = FullscreenTransition::None;
                } else {
                    ctx.request_repaint();
                }
            }
            FullscreenTransition::WaitingExitFsToMaximize { started } => {
                let is_fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                if !is_fs || started.elapsed() >= Duration::from_millis(250) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                    self.fs_transition = FullscreenTransition::None;
                } else {
                    ctx.request_repaint();
                }
            }
        }
    }

    /// Enables smooth 8-direction window resizing on a frameless window.
    fn handle_frameless_resize(&self, ctx: &egui::Context) {
        if self.dragging_slider {
            return;
        }
        let (is_max, is_fs, hover_pos, primary_pressed) = ctx.input(|i| {
            (
                i.viewport().maximized.unwrap_or(false),
                i.viewport().fullscreen.unwrap_or(false),
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
            )
        });
        if is_max || is_fs {
            return;
        }
        let Some(pos) = hover_pos else {
            return;
        };

        let r = ctx.screen_rect();
        let edge = 5.0_f32;
        let corner = 8.0_f32;

        let on_left = pos.x <= r.min.x + edge;
        let on_right = pos.x >= r.max.x - edge;
        let on_top = pos.y <= r.min.y + edge;
        let on_bottom = pos.y >= r.max.y - edge;

        let near_left = pos.x <= r.min.x + corner;
        let near_right = pos.x >= r.max.x - corner;
        let near_top = pos.y <= r.min.y + corner;
        let near_bottom = pos.y >= r.max.y - corner;

        let dir = if (on_left && near_top) || (on_top && near_left) {
            Some((egui::ResizeDirection::NorthWest, CursorIcon::ResizeNwSe))
        } else if (on_right && near_top) || (on_top && near_right) {
            Some((egui::ResizeDirection::NorthEast, CursorIcon::ResizeNeSw))
        } else if (on_left && near_bottom) || (on_bottom && near_left) {
            Some((egui::ResizeDirection::SouthWest, CursorIcon::ResizeNeSw))
        } else if (on_right && near_bottom) || (on_bottom && near_right) {
            Some((egui::ResizeDirection::SouthEast, CursorIcon::ResizeNwSe))
        } else if on_left {
            Some((egui::ResizeDirection::West, CursorIcon::ResizeHorizontal))
        } else if on_right {
            Some((egui::ResizeDirection::East, CursorIcon::ResizeHorizontal))
        } else if on_top {
            Some((egui::ResizeDirection::North, CursorIcon::ResizeVertical))
        } else if on_bottom {
            Some((egui::ResizeDirection::South, CursorIcon::ResizeVertical))
        } else {
            None
        };

        if let Some((resize_dir, cursor)) = dir {
            ctx.set_cursor_icon(cursor);
            if primary_pressed {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(resize_dir));
            }
        }
    }
}

impl eframe::App for ComparatorApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_config();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_worker_events(ctx);
        self.process_fullscreen_transition(ctx);
        self.track_window_geometry(ctx);
        self.handle_dropped_files(ctx);
        self.handle_paste(ctx);
        self.handle_shortcuts(ctx);
        self.handle_frameless_resize(ctx);

        if !self.auto_hide_bars {
            self.top_bar_revealed = false;
            self.bottom_bar_revealed = false;
            self.ui_toolbar_docked(ctx);
            self.ui_status_bar_docked(ctx);
            self.ui_sidebar(ctx);
            self.ui_comparison_canvas(ctx);
        } else {
            let screen = ctx.screen_rect();
            let hover = ctx.input(|i| i.pointer.hover_pos());
            let sidebar_right = if self.show_sidebar {
                screen.min.x + self.sidebar_width
            } else {
                screen.min.x
            };
            let actions_left = self
                .sidebar_actions_x_min
                .map(|x| x - 6.0)
                .unwrap_or(sidebar_right - 104.0);
            let want_top = self.menu_open
                || (!self.dragging_slider
                    && hover.is_some_and(|p| {
                        if self.top_bar_revealed {
                            p.y <= screen.min.y + 44.0
                        } else if self.show_sidebar && p.x >= actions_left && p.x <= sidebar_right {
                            // Over library header action buttons (Abrir / Reload): only reveal at extreme top edge
                            p.y <= screen.min.y + 3.0
                        } else {
                            // Over left side of library header (LIBRERÍA) or anywhere over the image viewport
                            p.y <= screen.min.y + 24.0
                        }
                    }));
            let want_bottom = !self.dragging_slider
                && hover.is_some_and(|p| {
                    if self.bottom_bar_revealed {
                        p.y >= screen.max.y - 34.0
                    } else if p.x > sidebar_right {
                        p.y >= screen.max.y - 24.0
                    } else {
                        p.y >= screen.max.y - 3.0
                    }
                });
            self.top_bar_revealed = want_top;
            self.bottom_bar_revealed = want_bottom;

            let top_alpha = ctx.animate_bool_with_time(Id::new("auto_hide_top"), want_top, 0.14);
            let bottom_alpha =
                ctx.animate_bool_with_time(Id::new("auto_hide_bottom"), want_bottom, 0.14);

            self.ui_sidebar(ctx);
            self.ui_comparison_canvas(ctx);

            if top_alpha > 0.01 {
                self.ui_toolbar_overlay(ctx, top_alpha);
            }
            if bottom_alpha > 0.01 {
                self.ui_status_bar_overlay(ctx, bottom_alpha);
            }
        }

        self.ui_menu_popup(ctx);

        // Subtle outer border for frameless window when neither maximized nor fullscreen
        let (is_max, is_fs) = ctx.input(|i| {
            (
                i.viewport().maximized.unwrap_or(false),
                i.viewport().fullscreen.unwrap_or(false),
            )
        });
        if !is_max && !is_fs {
            let screen = ctx.screen_rect();
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                Id::new("window_border"),
            ))
            .rect_stroke(
                screen,
                CornerRadius::ZERO,
                stroke(1.0, COLOR_BORDER),
                StrokeKind::Inside,
            );
        }

        let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering_files {
            let screen = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                Id::new("drop_overlay"),
            ));
            painter.rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(12, 12, 14, 195),
            );
            painter.rect_stroke(
                screen.shrink(16.0),
                CornerRadius::same(8),
                stroke(2.0, COLOR_ACCENT_A),
                StrokeKind::Inside,
            );
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                "Soltá carpetas o imágenes para agregar a la librería",
                FontId::proportional(19.0),
                Color32::WHITE,
            );
        }
    }
}

pub fn normalize_cli_paths(args: impl Iterator<Item = String>) -> Vec<PathBuf> {
    args.skip(1)
        .map(PathBuf::from)
        .filter(|p| Path::new(p).exists())
        .collect()
}
