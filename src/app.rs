use crate::config::{AppConfig, SavedSplitAxis};
use crate::i18n::{Language, Strings};
use crate::loader::{
    ImageLoader, LoadError, Slot, WorkerEvent, build_checkerboard_pixels, folder_display_name,
    is_supported_image, natural_cmp, normalize_folder_key, parse_pasted_paths,
    read_clipboard_paths_os, scan_folder_images,
};
use crate::theme::*;
use crate::updater::{self, UpdateEvent, UpdateState, Updater};
use rune::{
    ClipboardContent, Color, Cx, El, FileDialogOptions, Key, KeyEvent, Label, Pixels, TextEdit,
    Titlebar, Tx, WindowPlacement, col, el, row, text,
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
    pub(crate) thumb: Option<Pixels>,
    pub(crate) thumb_failed: bool,
}

#[derive(Clone)]
pub(crate) struct LoadedFullImage {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) file_size: u64,
    pub(crate) original_size: (u32, u32),
    pub(crate) pixels: Pixels,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StatusError {
    Load(LoadError),
    InvalidClipboard,
}

impl StatusError {
    pub(crate) fn message(&self, t: &Strings) -> String {
        match self {
            StatusError::Load(err) => err.message(t),
            StatusError::InvalidClipboard => t.err_invalid_clipboard.to_string(),
        }
    }
}

#[derive(Default)]
pub(crate) struct SlotState {
    pub(crate) selected_path: Option<PathBuf>,
    pub(crate) loaded: Option<LoadedFullImage>,
    pub(crate) loading: bool,
    pub(crate) pending_gen: u64,
    pub(crate) error: Option<LoadError>,
}

/// Keeps a lightweight snapshot of Slot A before a single-click so that if the user
/// completes a double-click on the same card, we assign B and restore A seamlessly.
pub(crate) struct RecentAClick {
    pub(crate) clicked_path: PathBuf,
    pub(crate) prev_path: Option<PathBuf>,
    pub(crate) prev_loaded: Option<LoadedFullImage>,
    pub(crate) at: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CanvasDragMode {
    None,
    Slider,
    Pan,
}

const UPDATE_CHECK_COOLDOWN: Duration = Duration::from_secs(30);

pub struct SlidrsApp {
    pub(crate) loader: ImageLoader,
    pub(crate) updater: Updater,
    pub(crate) update_state: UpdateState,
    pub(crate) last_update_check: Option<Instant>,
    pub(crate) checker_pixels: Pixels,
    pub(crate) folders: Vec<LibraryFolder>,
    pub(crate) next_folder_color: usize,
    pub(crate) active_folder: Option<PathBuf>,
    pub(crate) last_dialog_dir: Option<PathBuf>,

    pub(crate) library: Vec<LibraryItem>,
    pub(crate) path_to_index: HashMap<PathBuf, usize>,
    pub(crate) thumb_gen: u64,
    pub(crate) search_edit: TextEdit,

    pub(crate) slot_a: SlotState,
    pub(crate) slot_b: SlotState,
    pub(crate) recent_a_click: Option<RecentAClick>,

    pub(crate) split_axis: SplitAxis,
    pub(crate) split_ratio: f32,
    pub(crate) canvas_drag_mode: CanvasDragMode,
    pub(crate) drag_pan_start: [f32; 2],
    pub(crate) canvas_hover_divider: bool,
    pub(crate) canvas_size: [f32; 2],

    pub(crate) zoom: f32,
    pub(crate) pan: [f32; 2],

    pub(crate) show_sidebar: bool,
    pub(crate) show_labels: bool,
    pub(crate) language: Language,
    pub(crate) menu_open: bool,
    pub(crate) language_picker_open: bool,
    pub(crate) auto_hide_bars: bool,
    pub(crate) top_bar_revealed: bool,
    pub(crate) bottom_bar_revealed: bool,
    pub(crate) remember_window: bool,
    pub(crate) remember_folders: bool,
    pub(crate) remember_images: bool,

    pub(crate) saved_window_size: [f32; 2],
    pub(crate) saved_window_pos: Option<[f32; 2]>,
    pub(crate) saved_window_maximized: bool,
    pub(crate) is_fullscreen_cached: bool,
    pub(crate) sidebar_width: f32,
    pub(crate) sidebar_drag_start_w: f32,

    pub(crate) file_dragging: bool,
    pub(crate) status_error: Option<StatusError>,
    pub(crate) is_headless_scene: bool,
}

impl SlidrsApp {
    pub fn new(initial_args: Vec<PathBuf>, cfg: AppConfig, headless: bool) -> Self {
        let loader = ImageLoader::new();
        let updater = Updater::new();
        let checker_pixels = build_checkerboard_pixels();
        let saved_folders = cfg.saved_folders;
        let saved_slot_a = cfg.saved_slot_a;
        let saved_slot_b = cfg.saved_slot_b;
        let saved_window_pos = match (cfg.window_x, cfg.window_y) {
            (Some(x), Some(y)) => Some([x, y]),
            _ => None,
        };
        let split_axis = match cfg.split_axis {
            SavedSplitAxis::Horizontal => SplitAxis::HorizontalSwipe,
            SavedSplitAxis::Vertical => SplitAxis::VerticalSwipe,
        };

        let initial_sidebar_w = if cfg.remember_window {
            cfg.sidebar_width.clamp(220.0, 500.0)
        } else {
            282.0
        };

        let mut app = Self {
            loader,
            updater,
            update_state: UpdateState::Idle,
            last_update_check: None,
            checker_pixels,
            folders: Vec::new(),
            next_folder_color: 0,
            active_folder: None,
            last_dialog_dir: cfg.last_dialog_dir,

            library: Vec::new(),
            path_to_index: HashMap::new(),
            thumb_gen: 0,
            search_edit: TextEdit::default(),

            slot_a: SlotState::default(),
            slot_b: SlotState::default(),
            recent_a_click: None,

            split_axis,
            split_ratio: 0.5,
            canvas_drag_mode: CanvasDragMode::None,
            drag_pan_start: [0.0, 0.0],
            canvas_hover_divider: false,
            canvas_size: [900.0, 700.0],

            zoom: 1.0,
            pan: [0.0, 0.0],

            show_sidebar: cfg.show_sidebar,
            show_labels: cfg.show_labels,
            language: cfg.language,
            menu_open: false,
            language_picker_open: false,
            auto_hide_bars: cfg.auto_hide_bars,
            top_bar_revealed: false,
            bottom_bar_revealed: false,
            remember_window: cfg.remember_window,
            remember_folders: cfg.remember_folders,
            remember_images: cfg.remember_images,

            saved_window_size: [cfg.window_width, cfg.window_height],
            saved_window_pos,
            saved_window_maximized: cfg.window_maximized,
            is_fullscreen_cached: false,
            sidebar_width: initial_sidebar_w,
            sidebar_drag_start_w: initial_sidebar_w,

            file_dragging: false,
            status_error: None,
            is_headless_scene: headless,
        };

        if !headless {
            app.apply_caption_labels();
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
                    if let Some(path_a) = saved_slot_a
                        && path_a.is_file()
                    {
                        app.assign_slot(Slot::A, path_a);
                        restored_any_image = true;
                    }
                    if let Some(path_b) = saved_slot_b
                        && path_b.is_file()
                    {
                        app.assign_slot(Slot::B, path_b);
                        restored_any_image = true;
                    }
                }
                if !restored_any_image && !app.library.is_empty() {
                    app.auto_fill_empty_slots();
                }
            }
        }
        app
    }

    pub fn default_headless() -> Self {
        Self::new(Vec::new(), AppConfig::default(), true)
    }

    pub(crate) fn strings(&self) -> &'static Strings {
        self.language.strings()
    }

    pub(crate) fn dragging_slider(&self) -> bool {
        self.canvas_drag_mode == CanvasDragMode::Slider
    }

    pub(crate) fn sidebar_width_bounds(window_w: f32) -> (f32, f32) {
        let min_w = if window_w < 380.0 { 150.0 } else { 200.0 };
        let max_w = (window_w - 170.0).clamp(min_w, 500.0);
        (min_w, max_w)
    }

    pub(crate) fn effective_sidebar_width(&self, window_w: f32) -> f32 {
        if !self.show_sidebar {
            return 0.0;
        }
        let (min_w, max_w) = Self::sidebar_width_bounds(window_w);
        self.sidebar_width.clamp(min_w, max_w)
    }

    fn build_config(&self) -> AppConfig {
        AppConfig {
            language: self.language,
            auto_hide_bars: self.auto_hide_bars,
            show_sidebar: self.show_sidebar,
            show_labels: self.show_labels,
            split_axis: match self.split_axis {
                SplitAxis::HorizontalSwipe => SavedSplitAxis::Horizontal,
                SplitAxis::VerticalSwipe => SavedSplitAxis::Vertical,
            },
            remember_window: self.remember_window,
            window_width: self.saved_window_size[0].clamp(320.0, 7680.0),
            window_height: self.saved_window_size[1].clamp(240.0, 4320.0),
            window_x: self.saved_window_pos.map(|p| p[0]),
            window_y: self.saved_window_pos.map(|p| p[1]),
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
        if self.is_headless_scene {
            return;
        }
        self.build_config().save();
    }

    pub(crate) fn apply_caption_labels(&self) {
        let t = self.strings();
        rune::set_labels(move |label| match label {
            Label::Minimize => Some(t.win_minimize.into()),
            Label::Maximize => Some(t.win_maximize.into()),
            Label::Restore => Some(t.win_restore.into()),
            Label::Close => Some(t.win_close.into()),
            _ => None,
        });
    }

    pub(crate) fn update_placement(&mut self, placement: WindowPlacement) {
        self.is_fullscreen_cached = placement.full_screen;

        if !placement.full_screen {
            self.saved_window_maximized = placement.maximized;
            let rect = placement.restore.or_else(|| {
                (!placement.maximized).then_some((placement.position, placement.content_size))
            });
            if let Some(((x, y), (pw, ph))) = rect {
                let scale = placement.scale.max(0.5) as f32;
                let w = pw as f32 / scale;
                let h = ph as f32 / scale;
                if w >= 320.0 && h >= 240.0 {
                    self.saved_window_size = [w, h];
                }
                self.saved_window_pos = Some([x as f32 / scale, y as f32 / scale]);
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

    pub(crate) fn open_folders_dialog(&self, tx: &mut Tx) {
        let mut options = FileDialogOptions::new();
        options.title = self.strings().dialog_add_folders.to_string();
        options.directory = self.last_dialog_dir.clone();
        tx.open_folders(options, |s: &mut SlidrsApp, result, _| {
            if let Ok(Some(picked)) = result {
                let mut added_any = false;
                for folder in picked {
                    s.last_dialog_dir = Some(folder.clone());
                    if s.add_folder(folder, false) {
                        added_any = true;
                    }
                }
                if added_any {
                    s.auto_fill_empty_slots();
                    s.save_config();
                }
            }
        });
    }

    /// Adds a folder to the library (or refreshes it if already added).
    pub(crate) fn add_folder(&mut self, folder: PathBuf, focus_folder: bool) -> bool {
        let key = normalize_folder_key(&folder);
        let scanned = match scan_folder_images(&folder) {
            Ok(s) => s,
            Err(err) => {
                self.status_error = Some(StatusError::Load(err));
                return false;
            }
        };

        self.status_error = None;
        self.last_dialog_dir = Some(folder.clone());

        type PreservedThumb = (Option<Pixels>, Option<(u32, u32)>, bool);
        let mut preserved_thumbs: HashMap<PathBuf, PreservedThumb> = HashMap::new();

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
            let c_idx = self.next_folder_color % FOLDER_PALETTE_LEN;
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

        let folder_order: HashMap<PathBuf, usize> = self
            .folders
            .iter()
            .enumerate()
            .map(|(i, f)| (f.key.clone(), i))
            .collect();
        self.library.sort_by(|a, b| {
            let fa = folder_order
                .get(&a.folder_key)
                .copied()
                .unwrap_or(usize::MAX);
            let fb = folder_order
                .get(&b.folder_key)
                .copied()
                .unwrap_or(usize::MAX);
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
        if self.slot_a.selected_path.is_none()
            && let Some(first) = self.library.first()
        {
            self.assign_slot(Slot::A, first.path.clone());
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
        if state.selected_path.as_ref() == Some(&path) && (state.loaded.is_some() || state.loading)
        {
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
        if let Some(recent) = self.recent_a_click.take()
            && recent.clicked_path == path
            && recent.at.elapsed() <= Duration::from_millis(850)
        {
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
        self.assign_slot(Slot::B, path);
    }

    pub(crate) fn swap_slots(&mut self) {
        self.recent_a_click = None;
        std::mem::swap(&mut self.slot_a, &mut self.slot_b);
    }

    pub(crate) fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.pan = [0.0, 0.0];
    }

    pub(crate) fn zoom_in(&mut self) {
        self.zoom = (self.zoom * 1.25).clamp(0.25, 16.0);
    }

    pub(crate) fn zoom_out(&mut self) {
        self.zoom = (self.zoom / 1.25).clamp(0.25, 16.0);
        if (self.zoom - 1.0).abs() < 0.05 {
            self.reset_view();
        }
    }

    pub(crate) fn filtered_indices(&self) -> Vec<usize> {
        let q = self.search_edit.text.trim().to_ascii_lowercase();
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

    pub(crate) fn update_check_on_cooldown(&self) -> bool {
        matches!(self.update_state, UpdateState::UpToDate)
            && self
                .last_update_check
                .is_some_and(|t| t.elapsed() < UPDATE_CHECK_COOLDOWN)
    }

    pub(crate) fn start_update_check(&mut self, silent: bool) {
        if matches!(
            self.update_state,
            UpdateState::Checking { .. }
                | UpdateState::Downloading { .. }
                | UpdateState::ReadyToRestart { .. }
        ) {
            return;
        }
        if !silent && self.update_check_on_cooldown() {
            return;
        }
        self.update_state = UpdateState::Checking { silent };
        let delay = if silent {
            Duration::from_millis(1200)
        } else {
            Duration::ZERO
        };
        self.updater.check_for_updates(silent, delay);
    }

    pub(crate) fn start_update_download(&mut self) {
        let release = match &self.update_state {
            UpdateState::Available(r) => r.clone(),
            UpdateState::Failed {
                release: Some(r), ..
            } => r.clone(),
            _ => return,
        };
        let total = (release.asset_size > 0).then_some(release.asset_size);
        self.update_state = UpdateState::Downloading {
            release: release.clone(),
            downloaded: 0,
            total,
        };
        self.updater.start_download(release);
    }

    pub(crate) fn apply_update_and_restart(&mut self, tx: &mut Tx) {
        let (release, staged_path) = match &self.update_state {
            UpdateState::ReadyToRestart {
                release,
                staged_path,
            } => (release.clone(), staged_path.clone()),
            _ => return,
        };
        self.save_config();
        match updater::apply_update_and_spawn(&staged_path) {
            Ok(()) => {
                tx.quit();
            }
            Err(error) => {
                self.update_state = UpdateState::Failed {
                    release: Some(release),
                    error,
                };
            }
        }
    }

    pub(crate) fn process_worker_events(&mut self) -> bool {
        let mut changed = false;

        for event in self.updater.poll_events() {
            match event {
                UpdateEvent::CheckUpToDate => {
                    self.update_state = UpdateState::UpToDate;
                    self.last_update_check = Some(Instant::now());
                    changed = true;
                }
                UpdateEvent::CheckAvailable(release) => {
                    self.update_state = UpdateState::Available(release);
                    self.last_update_check = Some(Instant::now());
                    changed = true;
                }
                UpdateEvent::CheckFailed { error, silent } => {
                    self.last_update_check = None;
                    self.update_state = if silent {
                        UpdateState::Idle
                    } else {
                        UpdateState::Failed {
                            release: None,
                            error,
                        }
                    };
                    changed = true;
                }
                UpdateEvent::DownloadProgress { downloaded, total } => {
                    if let UpdateState::Downloading {
                        downloaded: cur,
                        total: cur_total,
                        ..
                    } = &mut self.update_state
                    {
                        *cur = downloaded;
                        if total.is_some() {
                            *cur_total = total;
                        }
                        changed = true;
                    }
                }
                UpdateEvent::DownloadReady {
                    release,
                    staged_path,
                } => {
                    self.update_state = UpdateState::ReadyToRestart {
                        release,
                        staged_path,
                    };
                    changed = true;
                }
                UpdateEvent::DownloadFailed { release, error } => {
                    self.update_state = UpdateState::Failed {
                        release: Some(release),
                        error,
                    };
                    changed = true;
                }
            }
        }

        let events = self.loader.poll_events();
        if events.is_empty() {
            return changed;
        }
        for event in events {
            match event {
                WorkerEvent::ThumbnailReady {
                    generation,
                    path,
                    pixels,
                    original_size,
                } => {
                    if generation != self.thumb_gen {
                        continue;
                    }
                    if let Some(&idx) = self.path_to_index.get(&path)
                        && let Some(item) = self.library.get_mut(idx)
                    {
                        item.thumb = Some(pixels);
                        item.dimensions = Some(original_size);
                        item.thumb_failed = false;
                        changed = true;
                    }
                }
                WorkerEvent::ThumbnailFailed { generation, path } => {
                    if generation != self.thumb_gen {
                        continue;
                    }
                    if let Some(&idx) = self.path_to_index.get(&path)
                        && let Some(item) = self.library.get_mut(idx)
                    {
                        item.thumb_failed = true;
                        changed = true;
                    }
                }
                WorkerEvent::FullImageReady {
                    slot,
                    generation,
                    path,
                    pixels,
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
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "image".to_string());
                    state.loaded = Some(LoadedFullImage {
                        path: path.clone(),
                        name,
                        file_size,
                        original_size,
                        pixels,
                    });
                    state.loading = false;
                    state.error = None;
                    changed = true;

                    if let Some(&idx) = self.path_to_index.get(&path)
                        && let Some(item) = self.library.get_mut(idx)
                    {
                        item.dimensions = Some(original_size);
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
                    changed = true;
                }
            }
        }
        changed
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

    pub(crate) fn handle_clipboard_paste(&mut self, content: &ClipboardContent) {
        let files = content.files();
        if !files.is_empty() && self.import_paths(files.to_vec()) {
            return;
        }
        let text = content.text();
        if !text.trim().is_empty() {
            let parsed = parse_pasted_paths(text);
            if !parsed.is_empty() && self.import_paths(parsed) {
                return;
            }
        }
        // Fallback to OS clipboard (e.g., Windows Explorer CF_HDROP)
        let (os_paths, had_content) = read_clipboard_paths_os();
        if !os_paths.is_empty() && self.import_paths(os_paths) {
            return;
        }
        if !text.trim().is_empty() || !files.is_empty() || had_content {
            self.status_error = Some(StatusError::InvalidClipboard);
        }
    }

    pub(crate) fn check_search_pasted_path(&mut self) {
        let q = &self.search_edit.text;
        if q.contains('\\') || q.contains('/') || q.contains(':') {
            let pasted = parse_pasted_paths(q);
            if pasted.iter().any(|p| p.is_dir()) {
                self.search_edit = TextEdit::default();
                self.import_paths(pasted);
            }
        }
    }

    pub(crate) fn handle_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        if tx.text_focused() {
            if ev.key == Key::Escape {
                tx.blur();
                return true;
            }
            return false;
        }

        // Ctrl+O / Cmd+O opens folders dialog
        if ev.is_command('o') {
            self.open_folders_dialog(tx);
            return true;
        }
        // Ctrl+V / Cmd+V triggers clipboard paste
        if ev.is_command('v') {
            tx.request_paste();
            return true;
        }

        match &ev.key {
            Key::Function(11) => {
                tx.set_full_screen(!self.is_fullscreen_cached);
                return true;
            }
            Key::Escape => {
                if self.menu_open {
                    self.menu_open = false;
                    self.language_picker_open = false;
                    return true;
                }
                if self.is_fullscreen_cached {
                    tx.set_full_screen(false);
                    return true;
                }
            }
            Key::Tab if !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt => {
                self.show_sidebar = !self.show_sidebar;
                self.save_config();
                return true;
            }
            Key::Right | Key::Down => {
                let target = if ev.mods.shift { Slot::A } else { Slot::B };
                self.step_slot(target, 1);
                return true;
            }
            Key::Left | Key::Up => {
                let target = if ev.mods.shift { Slot::A } else { Slot::B };
                self.step_slot(target, -1);
                return true;
            }
            Key::Text(s) if !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt => {
                match s.as_str() {
                    " " => {
                        self.split_axis.toggle();
                        self.save_config();
                        return true;
                    }
                    "s" | "S" | "x" | "X" => {
                        self.swap_slots();
                        return true;
                    }
                    "r" | "R" | "f" | "F" | "0" => {
                        self.reset_view();
                        return true;
                    }
                    "5" => {
                        self.split_ratio = 0.5;
                        return true;
                    }
                    "l" | "L" => {
                        self.show_labels = !self.show_labels;
                        self.save_config();
                        return true;
                    }
                    "o" | "O" => {
                        self.open_folders_dialog(tx);
                        return true;
                    }
                    "+" | "=" => {
                        self.zoom_in();
                        return true;
                    }
                    "-" => {
                        self.zoom_out();
                        return true;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        false
    }

    pub(crate) fn update_auto_hide_hover(&mut self, wx: f32, wy: f32, win_w: f32, win_h: f32) {
        if !self.auto_hide_bars {
            return;
        }
        let sidebar_right = self.effective_sidebar_width(win_w);
        let want_top = self.menu_open
            || (!self.dragging_slider()
                && if wx < sidebar_right - if self.top_bar_revealed { 4.0 } else { 0.0 } {
                    false
                } else if self.top_bar_revealed {
                    wy <= 44.0
                } else {
                    wy <= 24.0
                });
        let want_bottom = !self.dragging_slider()
            && if self.bottom_bar_revealed {
                wy >= win_h - 34.0
            } else if wx > sidebar_right {
                wy >= win_h - 24.0
            } else {
                wy >= win_h - 3.0
            };
        self.top_bar_revealed = want_top;
        self.bottom_bar_revealed = want_bottom;
    }

    /// Populates the iconic `demo_photos` pair (`photo_01.png` / `photo_02.png`, 800×600)
    /// matching `assets/icon.svg` for deterministic README demo GIF capture.
    #[cfg(feature = "tooling")]
    pub(crate) fn seed_readme_demo_scene(&mut self) {
        self.is_headless_scene = true;
        self.sidebar_width = 228.0;
        self.folders.clear();
        self.library.clear();
        self.path_to_index.clear();

        let folder = PathBuf::from("demo_photos");
        self.folders.push(LibraryFolder {
            key: folder.clone(),
            path: folder.clone(),
            name: "demo_photos".into(),
            count: 2,
            color_idx: 0,
        });

        let demo_dir = std::env::var("SLIDRS_DEMO_DIR")
            .map(PathBuf::from)
            .ok()
            .filter(|p| p.is_dir())
            .unwrap_or_else(|| PathBuf::from("assets/demo_photos"));
        let load_or_gen = |filename: &str, dusk: bool| -> (Pixels, Pixels, u64) {
            let path = demo_dir.join(filename);
            if let Ok(bytes) = std::fs::read(&path)
                && let Ok(img) = image::load_from_memory(&bytes)
            {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let full = Pixels::from_rgba(w, h, rgba.into_raw());
                let thumb_img = img
                    .resize(220, 220, image::imageops::FilterType::Triangle)
                    .to_rgba8();
                let (tw, th) = thumb_img.dimensions();
                let thumb = Pixels::from_rgba(tw, th, thumb_img.into_raw());
                return (full, thumb, bytes.len() as u64);
            }
            (
                make_icon_demo_pixels(800, 600, dusk),
                make_icon_demo_pixels(220, 165, dusk),
                if dusk { 66_560 } else { 75_776 },
            )
        };

        let (img_a_full, img_a_thumb, size_a) = load_or_gen("photo_01.png", false);
        let (img_b_full, img_b_thumb, size_b) = load_or_gen("photo_02.png", true);

        let p_a = folder.join("photo_01.png");
        let p_b = folder.join("photo_02.png");

        self.library = vec![
            LibraryItem {
                path: p_a.clone(),
                folder_key: folder.clone(),
                folder_name: "demo_photos".into(),
                folder_color_idx: 0,
                name: "photo_01.png".into(),
                file_size: size_a,
                dimensions: Some((800, 600)),
                thumb: Some(img_a_thumb),
                thumb_failed: false,
            },
            LibraryItem {
                path: p_b.clone(),
                folder_key: folder,
                folder_name: "demo_photos".into(),
                folder_color_idx: 0,
                name: "photo_02.png".into(),
                file_size: size_b,
                dimensions: Some((800, 600)),
                thumb: Some(img_b_thumb),
                thumb_failed: false,
            },
        ];
        self.rebuild_index();

        self.slot_a = SlotState {
            selected_path: Some(p_a.clone()),
            loaded: Some(LoadedFullImage {
                path: p_a,
                name: "photo_01.png".into(),
                file_size: size_a,
                original_size: (800, 600),
                pixels: img_a_full,
            }),
            loading: false,
            pending_gen: 1,
            error: None,
        };
        self.slot_b = SlotState {
            selected_path: Some(p_b.clone()),
            loaded: Some(LoadedFullImage {
                path: p_b,
                name: "photo_02.png".into(),
                file_size: size_b,
                original_size: (800, 600),
                pixels: img_b_full,
            }),
            loading: false,
            pending_gen: 1,
            error: None,
        };
        self.show_labels = false;
        self.split_axis = SplitAxis::HorizontalSwipe;
        self.split_ratio = 0.5;
    }

    /// Populates synthetic studio comparison images for headless `--snap` / `--tree` visual checks.
    #[cfg(feature = "tooling")]
    pub(crate) fn seed_demo_scene(&mut self) {
        self.is_headless_scene = true;
        self.folders.clear();
        self.library.clear();
        self.path_to_index.clear();

        let folder_a = PathBuf::from("renders_daylight");
        let folder_b = PathBuf::from("renders_dusk");
        self.folders.push(LibraryFolder {
            key: folder_a.clone(),
            path: folder_a.clone(),
            name: "renders_daylight".into(),
            count: 2,
            color_idx: 0,
        });
        self.folders.push(LibraryFolder {
            key: folder_b.clone(),
            path: folder_b.clone(),
            name: "renders_dusk".into(),
            count: 2,
            color_idx: 2,
        });

        let img_a_full = make_demo_studio_pixels(960, 600, false);
        let img_b_full = make_demo_studio_pixels(960, 600, true);
        let img_a_thumb = make_demo_studio_pixels(220, 138, false);
        let img_b_thumb = make_demo_studio_pixels(220, 138, true);
        let img_c_thumb = make_demo_accent_pixels(220, 138, [160, 196, 180], [34, 52, 56]);
        let img_d_thumb = make_demo_accent_pixels(220, 138, [222, 174, 118], [58, 42, 34]);

        let p_a = folder_a.join("studio_daylight_01.png");
        let p_b = folder_b.join("studio_dusk_02.png");
        let p_c = folder_a.join("studio_clay_03.png");
        let p_d = folder_b.join("studio_warm_04.png");

        self.library = vec![
            LibraryItem {
                path: p_a.clone(),
                folder_key: folder_a.clone(),
                folder_name: "renders_daylight".into(),
                folder_color_idx: 0,
                name: "studio_daylight_01.png".into(),
                file_size: 1_840_320,
                dimensions: Some((1920, 1200)),
                thumb: Some(img_a_thumb),
                thumb_failed: false,
            },
            LibraryItem {
                path: p_c.clone(),
                folder_key: folder_a.clone(),
                folder_name: "renders_daylight".into(),
                folder_color_idx: 0,
                name: "studio_clay_03.png".into(),
                file_size: 1_420_000,
                dimensions: Some((1920, 1200)),
                thumb: Some(img_c_thumb),
                thumb_failed: false,
            },
            LibraryItem {
                path: p_b.clone(),
                folder_key: folder_b.clone(),
                folder_name: "renders_dusk".into(),
                folder_color_idx: 2,
                name: "studio_dusk_02.png".into(),
                file_size: 2_195_840,
                dimensions: Some((1920, 1200)),
                thumb: Some(img_b_thumb),
                thumb_failed: false,
            },
            LibraryItem {
                path: p_d.clone(),
                folder_key: folder_b.clone(),
                folder_name: "renders_dusk".into(),
                folder_color_idx: 2,
                name: "studio_warm_04.png".into(),
                file_size: 1_980_440,
                dimensions: Some((1920, 1200)),
                thumb: Some(img_d_thumb),
                thumb_failed: false,
            },
        ];
        self.rebuild_index();

        self.slot_a = SlotState {
            selected_path: Some(p_a.clone()),
            loaded: Some(LoadedFullImage {
                path: p_a,
                name: "studio_daylight_01.png".into(),
                file_size: 1_840_320,
                original_size: (1920, 1200),
                pixels: img_a_full,
            }),
            loading: false,
            pending_gen: 1,
            error: None,
        };
        self.slot_b = SlotState {
            selected_path: Some(p_b.clone()),
            loaded: Some(LoadedFullImage {
                path: p_b,
                name: "studio_dusk_02.png".into(),
                file_size: 2_195_840,
                original_size: (1920, 1200),
                pixels: img_b_full,
            }),
            loading: false,
            pending_gen: 1,
            error: None,
        };
    }
}

pub(crate) fn view(s: &SlidrsApp, cx: &mut Cx<SlidrsApp>) -> El {
    cx.foreground(color_text_primary());
    cx.caption_color(color_text_secondary());
    let (win_w, win_h) = cx.window_size();
    let is_fullscreen = cx.is_full_screen();
    let show_native_controls = !is_fullscreen && (!s.auto_hide_bars || s.top_bar_revealed);
    cx.set_titlebar(Titlebar::new(TOP_BAR_HEIGHT).controls(show_native_controls));
    let sidebar_w = s.effective_sidebar_width(win_w);

    let main_body = if !s.auto_hide_bars {
        // Docked studio layout:
        // Left: full-height resizable sidebar (if open)
        // Right: top toolbar + comparison canvas
        // Bottom: full-width status bar
        let right_col = col()
            .key("right-pane")
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .min_h(0.0)
            .child(s.ui_toolbar_docked(cx, (win_w - sidebar_w).max(0.0), is_fullscreen))
            .child(s.ui_comparison_canvas(cx));

        let mut upper = row()
            .key("upper-workspace")
            .w_full()
            .grow(1.0)
            .min_h(0.0);
        if s.show_sidebar {
            upper = upper.child(s.ui_sidebar(cx, sidebar_w, true));
        }
        upper = upper.child(right_col);

        col()
            .key("docked-shell")
            .w_full()
            .h_full()
            .child(upper)
            .child(s.ui_status_bar_docked(win_w))
    } else {
        // Auto-hide bars layout:
        // Canvas spans full height beside the sidebar; top toolbar and bottom status bar slide in as overlays.
        let mut upper = row()
            .key("autohide-workspace")
            .w_full()
            .h_full()
            .min_h(0.0);
        if s.show_sidebar {
            upper = upper.child(s.ui_sidebar(cx, sidebar_w, s.top_bar_revealed));
        }
        upper = upper.child(s.ui_comparison_canvas(cx));

        el()
            .key("autohide-shell")
            .w_full()
            .h_full()
            .clip_soft(0.0)
            .child(upper)
            .child(s.ui_toolbar_overlay(cx, sidebar_w, win_w, is_fullscreen))
            .child(s.ui_status_bar_overlay(win_w))
    };

    let mut root = el()
        .key("slidrs-root")
        .w_full()
        .h_full()
        .fill(color_bg_canvas())
        .on_pointer_move_local(move |s: &mut SlidrsApp, ev, tx| {
            if s.auto_hide_bars {
                let prev_t = s.top_bar_revealed;
                let prev_b = s.bottom_bar_revealed;
                s.update_auto_hide_hover(ev.x, ev.y, win_w, win_h);
                if s.top_bar_revealed == prev_t && s.bottom_bar_revealed == prev_b {
                    tx.live_only();
                }
            } else {
                tx.live_only();
            }
        })
        .on_drop_files(|s: &mut SlidrsApp, files, _| {
            s.file_dragging = false;
            s.import_paths(files.to_vec());
        })
        .on_paste_content(|s: &mut SlidrsApp, content, _| {
            s.handle_clipboard_paste(content);
        })
        .child(main_body);

    // Anchored menu popup + outside-click scrim
    if s.menu_open {
        root = root
            .child(
                el()
                    .key("menu-backdrop")
                    .anchored_backdrop("menu-btn")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .hover_passes_below()
                    .on_background_press(|s: &mut SlidrsApp| {
                        s.menu_open = false;
                        s.language_picker_open = false;
                    }),
            )
            .child(s.ui_menu_popup());
    }

    // OS file-drop overlay
    if s.file_dragging {
        root = root.child(
            el()
                .key("drop-overlay")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(rgba(12, 12, 14, 195))
                .padding(16.0)
                .child(
                    el()
                        .w_full()
                        .h_full()
                        .radius(8.0)
                        .border(2.0, color_accent_a())
                        .center()
                        .child(
                            text(s.strings().drop_overlay_hint)
                                .font(font_medium(19.0))
                                .color(Color::WHITE),
                        ),
                ),
        );
    }

    root
}

pub fn normalize_cli_paths(args: impl Iterator<Item = String>) -> Vec<PathBuf> {
    args.map(PathBuf::from)
        .filter(|p| Path::new(p).exists())
        .collect()
}

#[cfg(feature = "tooling")]
fn make_icon_demo_pixels(w: u32, h: u32, dusk: bool) -> Pixels {
    let mut data = vec![0u8; (w * h * 4) as usize];
    let (c0, c1, c2, circle_rgb) = if dusk {
        (
            [142.0_f32, 106.0, 87.0],  // #8E6A57
            [91.0_f32, 80.0, 79.0],    // #5B504F
            [40.0_f32, 55.0, 70.0],    // #283746
            [255.0_f32, 140.0, 0.0],   // #FF8C00
        )
    } else {
        (
            [235.0_f32, 220.0, 195.0], // #EBDCC3
            [183.0_f32, 186.0, 180.0], // #B7BAB4
            [129.0_f32, 152.0, 164.0], // #8198A4
            [255.0_f32, 255.0, 255.0], // #FFFFFF
        )
    };
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let radius = h as f32 * 0.25;
    let denom_x = (w.max(2) - 1) as f32;
    let denom_y = (h.max(2) - 1) as f32;

    for y in 0..h {
        let fy = y as f32 / denom_y;
        let dy = y as f32 + 0.5 - cy;
        for x in 0..w {
            let fx = x as f32 / denom_x;
            let t = ((fx + fy) * 0.5).clamp(0.0, 1.0);
            let (a, b, lt) = if t < 0.5 {
                (c0, c1, t * 2.0)
            } else {
                (c1, c2, (t - 0.5) * 2.0)
            };
            let mut r = a[0] + (b[0] - a[0]) * lt;
            let mut g = a[1] + (b[1] - a[1]) * lt;
            let mut bl = a[2] + (b[2] - a[2]) * lt;

            let dx = x as f32 + 0.5 - cx;
            let dist = (dx * dx + dy * dy).sqrt();
            // Smooth 1px anti-aliased edge on the circle
            let cov = (radius + 0.5 - dist).clamp(0.0, 1.0);
            if cov > 0.0 {
                r = r * (1.0 - cov) + circle_rgb[0] * cov;
                g = g * (1.0 - cov) + circle_rgb[1] * cov;
                bl = bl * (1.0 - cov) + circle_rgb[2] * cov;
            }

            let idx = ((y * w + x) * 4) as usize;
            data[idx] = r.round().clamp(0.0, 255.0) as u8;
            data[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
            data[idx + 2] = bl.round().clamp(0.0, 255.0) as u8;
            data[idx + 3] = 255;
        }
    }
    Pixels::from_rgba(w, h, data)
}

#[cfg(feature = "tooling")]
fn make_demo_studio_pixels(w: u32, h: u32, dusk: bool) -> Pixels {
    let mut data = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let fy = y as f32 / (h.max(1) - 1) as f32;
        for x in 0..w {
            let fx = x as f32 / (w.max(1) - 1) as f32;
            let (top, bot) = if dusk {
                ([142.0_f32, 106.0, 87.0], [40.0_f32, 55.0, 70.0])
            } else {
                ([235.0_f32, 220.0, 195.0], [129.0_f32, 152.0, 164.0])
            };
            let mut r = top[0] * (1.0 - fy) + bot[0] * fy;
            let mut g = top[1] * (1.0 - fy) + bot[1] * fy;
            let mut b = top[2] * (1.0 - fy) + bot[2] * fy;

            // Subtle architectural horizon & geometric sphere in the center
            if fy > 0.64 {
                let floor_t = ((fy - 0.64) / 0.36).clamp(0.0, 1.0);
                let shade = if dusk { 0.42 } else { 0.72 } * (1.0 - floor_t * 0.25);
                r *= shade;
                g *= shade;
                b *= shade;
            }
            let cx = 0.5_f32;
            let cy = 0.44_f32;
            let aspect = w as f32 / h.max(1) as f32;
            let dx = (fx - cx) * aspect;
            let dy = fy - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 0.24 {
                let nz = (1.0 - (dist / 0.24).powi(2)).max(0.0).sqrt();
                let light = ((-dx * 0.6 - dy * 0.6 + nz * 0.85) * 0.7 + 0.35).clamp(0.0, 1.2);
                if dusk {
                    r = (232.0 * light).min(255.0);
                    g = (156.0 * light).min(255.0);
                    b = (68.0 * light).min(255.0);
                } else {
                    r = (238.0 * light).min(255.0);
                    g = (240.0 * light).min(255.0);
                    b = (244.0 * light).min(255.0);
                }
            }

            let idx = ((y * w + x) * 4) as usize;
            data[idx] = r.clamp(0.0, 255.0) as u8;
            data[idx + 1] = g.clamp(0.0, 255.0) as u8;
            data[idx + 2] = b.clamp(0.0, 255.0) as u8;
            data[idx + 3] = 255;
        }
    }
    Pixels::from_rgba(w, h, data)
}

#[cfg(feature = "tooling")]
fn make_demo_accent_pixels(w: u32, h: u32, top: [u8; 3], bot: [u8; 3]) -> Pixels {
    let mut data = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let fy = y as f32 / (h.max(1) - 1) as f32;
        let r = (top[0] as f32 * (1.0 - fy) + bot[0] as f32 * fy) as u8;
        let g = (top[1] as f32 * (1.0 - fy) + bot[1] as f32 * fy) as u8;
        let b = (top[2] as f32 * (1.0 - fy) + bot[2] as f32 * fy) as u8;
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            data[idx] = r;
            data[idx + 1] = g;
            data[idx + 2] = b;
            data[idx + 3] = 255;
        }
    }
    Pixels::from_rgba(w, h, data)
}
