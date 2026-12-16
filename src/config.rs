use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedSplitAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppConfig {
    pub auto_hide_bars: bool,
    pub show_sidebar: bool,
    pub show_labels: bool,
    pub split_axis: SavedSplitAxis,

    pub remember_window: bool,
    pub window_width: f32,
    pub window_height: f32,
    pub window_x: Option<f32>,
    pub window_y: Option<f32>,
    pub window_maximized: bool,
    pub sidebar_width: f32,

    pub remember_folders: bool,
    pub saved_folders: Vec<PathBuf>,
    pub last_dialog_dir: Option<PathBuf>,

    pub remember_images: bool,
    pub saved_slot_a: Option<PathBuf>,
    pub saved_slot_b: Option<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            auto_hide_bars: false,
            show_sidebar: true,
            show_labels: false,
            split_axis: SavedSplitAxis::Horizontal,

            remember_window: true,
            window_width: 1240.0,
            window_height: 780.0,
            window_x: None,
            window_y: None,
            window_maximized: false,
            sidebar_width: 282.0,

            remember_folders: true,
            saved_folders: Vec::new(),
            last_dialog_dir: None,

            remember_images: true,
            saved_slot_a: None,
            saved_slot_b: None,
        }
    }
}

pub fn config_file_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("comparator").join("config.ini"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            Some(PathBuf::from(xdg).join("comparator").join("config.ini"))
        } else {
            std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join(".config").join("comparator").join("config.ini"))
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let Some(path) = config_file_path() else {
            return Self::default();
        };
        Self::load_from_path(&path)
    }

    pub fn load_from_path(path: &Path) -> Self {
        let Ok(contents) = fs::read_to_string(path) else {
            return Self::default();
        };
        Self::parse(&contents)
    }

    pub fn save(&self) {
        let Some(path) = config_file_path() else {
            return;
        };
        let _ = self.save_to_path(&path);
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let serialized = self.serialize();
        fs::write(path, serialized).map_err(|e| e.to_string())
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        out.push_str("# Comparator configuration\n");
        out.push_str(&format!("auto_hide_bars={}\n", self.auto_hide_bars));
        out.push_str(&format!("show_sidebar={}\n", self.show_sidebar));
        out.push_str(&format!("show_labels={}\n", self.show_labels));
        out.push_str(&format!(
            "split_axis={}\n",
            match self.split_axis {
                SavedSplitAxis::Horizontal => "horizontal",
                SavedSplitAxis::Vertical => "vertical",
            }
        ));

        out.push_str(&format!("remember_window={}\n", self.remember_window));
        if self.remember_window {
            out.push_str(&format!("window_width={:.1}\n", self.window_width));
            out.push_str(&format!("window_height={:.1}\n", self.window_height));
            if let (Some(x), Some(y)) = (self.window_x, self.window_y) {
                out.push_str(&format!("window_x={:.1}\n", x));
                out.push_str(&format!("window_y={:.1}\n", y));
            }
            out.push_str(&format!("window_maximized={}\n", self.window_maximized));
            out.push_str(&format!("sidebar_width={:.1}\n", self.sidebar_width));
        }

        out.push_str(&format!("remember_folders={}\n", self.remember_folders));
        if let Some(dir) = &self.last_dialog_dir {
            if let Some(s) = dir.to_str() {
                out.push_str(&format!("last_dialog_dir={}\n", s));
            }
        }
        if self.remember_folders {
            for folder in &self.saved_folders {
                if let Some(s) = folder.to_str() {
                    out.push_str(&format!("folder={}\n", s));
                }
            }
        }

        out.push_str(&format!("remember_images={}\n", self.remember_images));
        if self.remember_images {
            if let Some(p) = &self.saved_slot_a {
                if let Some(s) = p.to_str() {
                    out.push_str(&format!("slot_a={}\n", s));
                }
            }
            if let Some(p) = &self.saved_slot_b {
                if let Some(s) = p.to_str() {
                    out.push_str(&format!("slot_b={}\n", s));
                }
            }
        }
        out
    }

    pub fn parse(raw: &str) -> Self {
        let mut cfg = Self::default();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((key, val)) = trimmed.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let val = val.trim();
            match key {
                "auto_hide_bars" => {
                    if let Ok(b) = val.parse::<bool>() {
                        cfg.auto_hide_bars = b;
                    }
                }
                "show_sidebar" => {
                    if let Ok(b) = val.parse::<bool>() {
                        cfg.show_sidebar = b;
                    }
                }
                "show_labels" => {
                    if let Ok(b) = val.parse::<bool>() {
                        cfg.show_labels = b;
                    }
                }
                "split_axis" => {
                    cfg.split_axis = match val {
                        "vertical" => SavedSplitAxis::Vertical,
                        _ => SavedSplitAxis::Horizontal,
                    };
                }
                "remember_window" => {
                    if let Ok(b) = val.parse::<bool>() {
                        cfg.remember_window = b;
                    }
                }
                "window_width" => {
                    if let Ok(v) = val.parse::<f32>() {
                        if v.is_finite() {
                            cfg.window_width = v.clamp(320.0, 7680.0);
                        }
                    }
                }
                "window_height" => {
                    if let Ok(v) = val.parse::<f32>() {
                        if v.is_finite() {
                            cfg.window_height = v.clamp(240.0, 4320.0);
                        }
                    }
                }
                "window_x" => {
                    if let Ok(v) = val.parse::<f32>() {
                        if v.is_finite() {
                            cfg.window_x = Some(v);
                        }
                    }
                }
                "window_y" => {
                    if let Ok(v) = val.parse::<f32>() {
                        if v.is_finite() {
                            cfg.window_y = Some(v);
                        }
                    }
                }
                "window_maximized" => {
                    if let Ok(b) = val.parse::<bool>() {
                        cfg.window_maximized = b;
                    }
                }
                "sidebar_width" => {
                    if let Ok(v) = val.parse::<f32>() {
                        if v.is_finite() {
                            cfg.sidebar_width = v.clamp(220.0, 500.0);
                        }
                    }
                }
                "remember_folders" => {
                    if let Ok(b) = val.parse::<bool>() {
                        cfg.remember_folders = b;
                    }
                }
                "last_dialog_dir" if !val.is_empty() => {
                    cfg.last_dialog_dir = Some(PathBuf::from(val));
                }
                "folder" if !val.is_empty() => {
                    cfg.saved_folders.push(PathBuf::from(val));
                }
                "remember_images" => {
                    if let Ok(b) = val.parse::<bool>() {
                        cfg.remember_images = b;
                    }
                }
                "slot_a" if !val.is_empty() => {
                    cfg.saved_slot_a = Some(PathBuf::from(val));
                }
                "slot_b" if !val.is_empty() => {
                    cfg.saved_slot_b = Some(PathBuf::from(val));
                }
                _ => {}
            }
        }
        cfg
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_config_with_window_and_folders() {
        let mut cfg = AppConfig::default();
        cfg.auto_hide_bars = true;
        cfg.show_sidebar = false;
        cfg.show_labels = true;
        cfg.split_axis = SavedSplitAxis::Vertical;
        cfg.remember_window = true;
        cfg.window_width = 1480.0;
        cfg.window_height = 920.0;
        cfg.window_x = Some(120.0);
        cfg.window_y = Some(80.0);
        cfg.window_maximized = true;
        cfg.sidebar_width = 340.0;
        cfg.remember_folders = true;
        cfg.saved_folders = vec![
            PathBuf::from(r"C:\Users\demo\Fotos 1"),
            PathBuf::from(r"D:\Renders\Proyecto=A"),
        ];
        cfg.last_dialog_dir = Some(PathBuf::from(r"C:\Users\demo\Fotos 1"));
        cfg.remember_images = true;
        cfg.saved_slot_a = Some(PathBuf::from(r"C:\Users\demo\Fotos 1\img_a.png"));
        cfg.saved_slot_b = Some(PathBuf::from(r"D:\Renders\Proyecto=A\img_b.webp"));

        let text = cfg.serialize();
        let parsed = AppConfig::parse(&text);
        assert_eq!(parsed, cfg);
    }

    #[test]
    fn disabled_remember_flags_omit_window_and_folders() {
        let mut cfg = AppConfig::default();
        cfg.remember_window = false;
        cfg.window_width = 1600.0;
        cfg.remember_folders = false;
        cfg.saved_folders = vec![PathBuf::from(r"C:\ShouldNotSave")];
        cfg.remember_images = false;
        cfg.saved_slot_a = Some(PathBuf::from(r"C:\ShouldNotSave\a.png"));
        cfg.saved_slot_b = Some(PathBuf::from(r"C:\ShouldNotSave\b.png"));

        let text = cfg.serialize();
        assert!(!text.contains("window_width="));
        assert!(!text.contains("folder="));
        assert!(!text.contains("slot_a="));
        assert!(!text.contains("slot_b="));

        let parsed = AppConfig::parse(&text);
        assert!(!parsed.remember_window);
        assert!(!parsed.remember_folders);
        assert!(!parsed.remember_images);
        assert!(parsed.saved_folders.is_empty());
        assert!(parsed.saved_slot_a.is_none());
        assert!(parsed.saved_slot_b.is_none());
        assert_eq!(parsed.window_width, 1240.0);
    }
}
