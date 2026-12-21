use crate::i18n::Strings;
use image::imageops::FilterType;
use rune::{Pixels, Waker};
use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "ico",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    A,
    B,
}

#[derive(Debug, Clone)]
pub struct ScannedImage {
    pub path: PathBuf,
    pub name: String,
    pub file_size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    ReadFolder(String),
    OpenFile(String),
    UnrecognizedFormat(String),
    DecodeImage(String),
}

impl LoadError {
    pub fn message(&self, t: &Strings) -> String {
        match self {
            LoadError::ReadFolder(e) => t.err_read_folder(e),
            LoadError::OpenFile(e) => t.err_open_file(e),
            LoadError::UnrecognizedFormat(e) => t.err_unrecognized_format(e),
            LoadError::DecodeImage(e) => t.err_decode_image(e),
        }
    }
}

pub enum WorkerEvent {
    ThumbnailReady {
        generation: u64,
        path: PathBuf,
        pixels: Pixels,
        original_size: (u32, u32),
    },
    ThumbnailFailed {
        generation: u64,
        path: PathBuf,
    },
    FullImageReady {
        slot: Slot,
        generation: u64,
        path: PathBuf,
        pixels: Pixels,
        original_size: (u32, u32),
        file_size: u64,
    },
    FullImageFailed {
        slot: Slot,
        generation: u64,
        error: LoadError,
    },
}

struct FullLoadRequest {
    slot: Slot,
    generation: u64,
    path: PathBuf,
}

struct ThumbBatchRequest {
    generation: u64,
    paths: Vec<PathBuf>,
}

pub struct ImageLoader {
    full_tx: mpsc::Sender<FullLoadRequest>,
    thumb_tx: mpsc::Sender<ThumbBatchRequest>,
    event_rx: mpsc::Receiver<WorkerEvent>,
    waker: Arc<Mutex<Option<Waker>>>,
    thumb_generation: Arc<AtomicU64>,
    full_gen_a: Arc<AtomicU64>,
    full_gen_b: Arc<AtomicU64>,
}

fn wake_ui(slot: &Arc<Mutex<Option<Waker>>>) {
    if let Ok(guard) = slot.lock()
        && let Some(waker) = guard.as_ref()
    {
        waker();
    }
}

impl ImageLoader {
    pub fn new() -> Self {
        let (full_tx, full_rx) = mpsc::channel::<FullLoadRequest>();
        let (thumb_tx, thumb_rx) = mpsc::channel::<ThumbBatchRequest>();
        let (event_tx, event_rx) = mpsc::channel::<WorkerEvent>();

        let waker: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));
        let thumb_generation = Arc::new(AtomicU64::new(0));
        let full_gen_a = Arc::new(AtomicU64::new(0));
        let full_gen_b = Arc::new(AtomicU64::new(0));

        // High-priority thread for full-resolution comparison images
        {
            let event_tx = event_tx.clone();
            let waker = Arc::clone(&waker);
            let full_gen_a = Arc::clone(&full_gen_a);
            let full_gen_b = Arc::clone(&full_gen_b);
            thread::Builder::new()
                .name("full-image-loader".into())
                .spawn(move || {
                    while let Ok(first_req) = full_rx.recv() {
                        // Coalesce burst clicks: keep only the latest request per slot
                        let mut latest_a: Option<FullLoadRequest> = None;
                        let mut latest_b: Option<FullLoadRequest> = None;

                        match first_req.slot {
                            Slot::A => latest_a = Some(first_req),
                            Slot::B => latest_b = Some(first_req),
                        }

                        while let Ok(req) = full_rx.try_recv() {
                            match req.slot {
                                Slot::A => latest_a = Some(req),
                                Slot::B => latest_b = Some(req),
                            }
                        }

                        for req in latest_a.into_iter().chain(latest_b) {
                            let current_gen = match req.slot {
                                Slot::A => full_gen_a.load(AtomicOrdering::Relaxed),
                                Slot::B => full_gen_b.load(AtomicOrdering::Relaxed),
                            };
                            if req.generation < current_gen {
                                continue;
                            }

                            let file_size = fs::metadata(&req.path).map(|m| m.len()).unwrap_or(0);
                            match load_pixels_capped(&req.path, MAX_GPU_DIM) {
                                Ok((pixels, original_size)) => {
                                    let _ = event_tx.send(WorkerEvent::FullImageReady {
                                        slot: req.slot,
                                        generation: req.generation,
                                        path: req.path,
                                        pixels,
                                        original_size,
                                        file_size,
                                    });
                                }
                                Err(err) => {
                                    let _ = event_tx.send(WorkerEvent::FullImageFailed {
                                        slot: req.slot,
                                        generation: req.generation,
                                        error: err,
                                    });
                                }
                            }
                            wake_ui(&waker);
                        }
                    }
                })
                .expect("failed to spawn full image loader thread");
        }

        // Background thread for library thumbnails
        {
            let event_tx = event_tx.clone();
            let waker = Arc::clone(&waker);
            let thumb_generation = Arc::clone(&thumb_generation);
            thread::Builder::new()
                .name("thumbnail-loader".into())
                .spawn(move || {
                    while let Ok(mut batch) = thumb_rx.recv() {
                        // Skip superseded folder scans immediately
                        while let Ok(newer) = thumb_rx.try_recv() {
                            batch = newer;
                        }

                        for path in batch.paths {
                            if thumb_generation.load(AtomicOrdering::Relaxed) != batch.generation {
                                break;
                            }

                            match load_pixels_capped(&path, 220) {
                                Ok((pixels, original_size)) => {
                                    if thumb_generation.load(AtomicOrdering::Relaxed)
                                        != batch.generation
                                    {
                                        break;
                                    }
                                    let _ = event_tx.send(WorkerEvent::ThumbnailReady {
                                        generation: batch.generation,
                                        path,
                                        pixels,
                                        original_size,
                                    });
                                    wake_ui(&waker);
                                }
                                Err(_) => {
                                    if thumb_generation.load(AtomicOrdering::Relaxed)
                                        != batch.generation
                                    {
                                        break;
                                    }
                                    let _ = event_tx.send(WorkerEvent::ThumbnailFailed {
                                        generation: batch.generation,
                                        path,
                                    });
                                    wake_ui(&waker);
                                }
                            }
                        }
                    }
                })
                .expect("failed to spawn thumbnail loader thread");
        }

        Self {
            full_tx,
            thumb_tx,
            event_rx,
            waker,
            thumb_generation,
            full_gen_a,
            full_gen_b,
        }
    }

    pub fn attach_waker(&self, w: Waker) {
        if let Ok(mut guard) = self.waker.lock() {
            *guard = Some(w);
        }
        wake_ui(&self.waker);
    }

    pub fn start_thumbnail_batch(&self, paths: Vec<PathBuf>) -> u64 {
        let next_gen = self.thumb_generation.fetch_add(1, AtomicOrdering::Relaxed) + 1;
        let _ = self.thumb_tx.send(ThumbBatchRequest {
            generation: next_gen,
            paths,
        });
        next_gen
    }

    pub fn request_full_image(&self, slot: Slot, path: PathBuf) -> u64 {
        let gen_counter = match slot {
            Slot::A => &self.full_gen_a,
            Slot::B => &self.full_gen_b,
        };
        let next_gen = gen_counter.fetch_add(1, AtomicOrdering::Relaxed) + 1;
        let _ = self.full_tx.send(FullLoadRequest {
            slot,
            generation: next_gen,
            path,
        });
        next_gen
    }

    pub fn cancel_full_slot(&self, slot: Slot) -> u64 {
        let gen_counter = match slot {
            Slot::A => &self.full_gen_a,
            Slot::B => &self.full_gen_b,
        };
        gen_counter.fetch_add(1, AtomicOrdering::Relaxed) + 1
    }

    pub fn poll_events(&self) -> Vec<WorkerEvent> {
        let mut events = Vec::new();
        while let Ok(ev) = self.event_rx.try_recv() {
            events.push(ev);
        }
        events
    }
}

pub fn is_supported_image(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .map(|ext| SUPPORTED_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
            .unwrap_or(false)
}

pub fn folder_display_name(folder: &Path) -> String {
    folder
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| folder.display().to_string())
}

pub fn normalize_folder_key(folder: &Path) -> PathBuf {
    fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf())
}

/// Parses one or more filesystem paths from pasted clipboard text.
/// Supports double/single quotes (Windows "Copy as path"), file:// URIs,
/// and newline-separated path lists.
pub fn parse_pasted_paths(raw: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let unquoted = trimmed
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| trimmed.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            .unwrap_or(trimmed)
            .trim();
        if unquoted.is_empty() {
            continue;
        }

        let normalized = if let Some(uri_rest) = unquoted
            .strip_prefix("file:///")
            .or_else(|| unquoted.strip_prefix("FILE:///"))
        {
            let decoded = percent_decode_simple(uri_rest);
            if cfg!(windows) {
                decoded.replace('/', "\\")
            } else {
                format!("/{decoded}")
            }
        } else {
            unquoted.to_string()
        };

        let candidate = PathBuf::from(normalized);
        if candidate.exists() {
            out.push(candidate);
        }
    }
    out
}

fn percent_decode_simple(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Reads copied folders/files from the Windows clipboard (both Explorer Ctrl+C CF_HDROP
/// and text paths CF_UNICODETEXT).
#[cfg(target_os = "windows")]
pub fn read_clipboard_paths_os() -> (Vec<PathBuf>, bool) {
    use std::ffi::{OsString, c_void};
    use std::os::windows::ffi::OsStringExt;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd_new_owner: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn GetClipboardData(u_format: u32) -> *mut c_void;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn DragQueryFileW(
            hdrop: *mut c_void,
            i_file: u32,
            lpsz_file: *mut u16,
            cch: u32,
        ) -> u32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalLock(hmem: *mut c_void) -> *const c_void;
        fn GlobalUnlock(hmem: *mut c_void) -> i32;
    }

    const CF_UNICODETEXT: u32 = 13;
    const CF_HDROP: u32 = 15;

    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return (Vec::new(), false);
        }

        // 1. Explorer Ctrl+C (CF_HDROP)
        let hdrop = GetClipboardData(CF_HDROP);
        if !hdrop.is_null() {
            let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, std::ptr::null_mut(), 0);
            let mut paths = Vec::with_capacity(count as usize);
            for idx in 0..count {
                let len = DragQueryFileW(hdrop, idx, std::ptr::null_mut(), 0);
                if len > 0 {
                    let mut buf = vec![0u16; (len + 1) as usize];
                    let copied = DragQueryFileW(hdrop, idx, buf.as_mut_ptr(), len + 1);
                    if copied > 0 {
                        let os = OsString::from_wide(&buf[..copied as usize]);
                        let p = PathBuf::from(os);
                        if p.exists() {
                            paths.push(p);
                        }
                    }
                }
            }
            CloseClipboard();
            return (paths, true);
        }

        // 2. Plain text path (CF_UNICODETEXT)
        let htext = GetClipboardData(CF_UNICODETEXT);
        if !htext.is_null() {
            let ptr = GlobalLock(htext) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let text = String::from_utf16_lossy(slice);
                GlobalUnlock(htext);
                CloseClipboard();
                return (parse_pasted_paths(&text), !text.trim().is_empty());
            }
        }

        CloseClipboard();
        (Vec::new(), false)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn read_clipboard_paths_os() -> (Vec<PathBuf>, bool) {
    (Vec::new(), false)
}

pub fn scan_folder_images(folder: &Path) -> Result<Vec<ScannedImage>, LoadError> {
    let entries = fs::read_dir(folder).map_err(|e| LoadError::ReadFolder(e.to_string()))?;
    let mut images = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !is_supported_image(&path) {
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "image".to_string());
        let file_size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        images.push(ScannedImage {
            path,
            name,
            file_size,
        });
    }

    images.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    Ok(images)
}

/// Cap extreme textures safely for GPU max texture size (e.g., > 8192px).
const MAX_GPU_DIM: u32 = 8192;

fn load_pixels_capped(path: &Path, max_dim: u32) -> Result<(Pixels, (u32, u32)), LoadError> {
    let reader = image::ImageReader::open(path)
        .map_err(|e| LoadError::OpenFile(e.to_string()))?
        .with_guessed_format()
        .map_err(|e| LoadError::UnrecognizedFormat(e.to_string()))?;
    let img = reader
        .decode()
        .map_err(|e| LoadError::DecodeImage(e.to_string()))?;

    let original_size = (img.width(), img.height());
    let img = if img.width() > max_dim || img.height() > max_dim {
        img.resize(max_dim, max_dim, FilterType::Triangle)
    } else {
        img
    };

    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let pixels = Pixels::from_rgba(w, h, rgba.into_raw());
    Ok((pixels, original_size))
}

/// Builds a tiny 2×2 RGBA checkerboard texture for tiled transparency backdrop.
pub fn build_checkerboard_pixels() -> Pixels {
    let c1: [u8; 4] = [22, 22, 24, 255];
    let c2: [u8; 4] = [30, 30, 33, 255];
    let mut data = Vec::with_capacity(16);
    data.extend_from_slice(&c1);
    data.extend_from_slice(&c2);
    data.extend_from_slice(&c2);
    data.extend_from_slice(&c1);
    Pixels::from_rgba(2, 2, data)
}

/// Natural case-insensitive filename comparison so img2.png < img10.png.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();

    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(&ac), Some(&bc)) if ac.is_ascii_digit() && bc.is_ascii_digit() => {
                let mut an = String::new();
                while let Some(&c) = ai.peek() {
                    if c.is_ascii_digit() {
                        an.push(c);
                        ai.next();
                    } else {
                        break;
                    }
                }
                let mut bn = String::new();
                while let Some(&c) = bi.peek() {
                    if c.is_ascii_digit() {
                        bn.push(c);
                        bi.next();
                    } else {
                        break;
                    }
                }

                let a_trim = an.trim_start_matches('0');
                let b_trim = bn.trim_start_matches('0');
                let num_ord = a_trim
                    .len()
                    .cmp(&b_trim.len())
                    .then_with(|| a_trim.cmp(b_trim));
                if num_ord != Ordering::Equal {
                    return num_ord;
                }
                let len_ord = an.len().cmp(&bn.len());
                if len_ord != Ordering::Equal {
                    return len_ord;
                }
            }
            (Some(_), Some(_)) => {
                let ac = ai.next().unwrap().to_ascii_lowercase();
                let bc = bi.next().unwrap().to_ascii_lowercase();
                if ac != bc {
                    return ac.cmp(&bc);
                }
            }
        }
    }
}

pub fn format_file_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;

    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn natural_sort_orders_numbers_intuitively() {
        let mut names = vec!["img10.png", "img2.png", "img1.png", "IMG20.png", "a.jpg"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            names,
            vec!["a.jpg", "img1.png", "img2.png", "img10.png", "IMG20.png"]
        );
    }

    #[test]
    fn format_file_size_human_readable() {
        assert_eq!(format_file_size(512), "512 B");
        assert_eq!(format_file_size(2048), "2 KB");
        assert_eq!(format_file_size(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn scan_and_load_images_from_temp_folder() {
        let dir = std::env::temp_dir().join("slidrs_rune_unit_test_imgs");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let img_a = RgbaImage::from_pixel(64, 32, Rgba([255, 0, 0, 255]));
        let img_b = RgbaImage::from_pixel(400, 300, Rgba([0, 128, 255, 255]));
        let path_a = dir.join("frame2.png");
        let path_b = dir.join("frame10.png");
        let path_txt = dir.join("notes.txt");

        img_a.save(&path_a).unwrap();
        img_b.save(&path_b).unwrap();
        fs::write(&path_txt, "ignore me").unwrap();

        let scanned = scan_folder_images(&dir).unwrap();
        assert_eq!(scanned.len(), 2);
        assert_eq!(scanned[0].name, "frame2.png");
        assert_eq!(scanned[1].name, "frame10.png");

        let (full, orig) = load_pixels_capped(&path_a, MAX_GPU_DIM).unwrap();
        assert_eq!(orig, (64, 32));
        assert_eq!(full.size(), (64, 32));

        let (thumb, orig_b) = load_pixels_capped(&path_b, 200).unwrap();
        assert_eq!(orig_b, (400, 300));
        let (tw, th) = thumb.size();
        assert!(tw <= 200 && th <= 200);

        assert_eq!(folder_display_name(&dir), "slidrs_rune_unit_test_imgs");
        assert_eq!(
            normalize_folder_key(&dir),
            normalize_folder_key(&dir.join("."))
        );

        let quoted = format!("  \"{}\"  \n  '{}'  ", dir.display(), path_a.display());
        let parsed = parse_pasted_paths(&quoted);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0], dir);
        assert_eq!(parsed[1], path_a);

        let uri = format!("file:///{}", dir.display().to_string().replace('\\', "/"));
        let parsed_uri = parse_pasted_paths(&uri);
        assert_eq!(parsed_uri.len(), 1);
        assert_eq!(
            normalize_folder_key(&parsed_uri[0]),
            normalize_folder_key(&dir)
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
