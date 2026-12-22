//! Lightweight, zero-dependency, compile-time checked internationalization (i18n).
//!
//! # Adding a new language
//! 1. Create `src/i18n/<code>.rs` exporting `pub(super) const STRINGS: Strings = Strings { ... };`
//!    (copy `en.rs` as a template — the Rust compiler guarantees every key is translated).
//! 2. Register the module (`mod <code>;`) and add a variant to [`Language`], [`Language::ALL`],
//!    [`Language::code`], [`Language::native_name`], and [`Language::strings`].
//! 3. Run `cargo test` to verify code round-trips and non-empty strings.

mod en;
mod es;

use std::path::Path;

/// Supported UI languages.
///
/// English (`En`) is the default language. Each language provides an exhaustive
/// [`Strings`] table verified at compile time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    En,
    Es,
}

impl Language {
    /// All languages available in the UI selector, in display order.
    pub const ALL: &'static [Language] = &[Language::En, Language::Es];

    /// Canonical BCP-47 / ISO 639-1 language code used for config persistence.
    pub const fn code(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Es => "es",
        }
    }

    /// Endonym (language name in its own script) displayed in the language picker
    /// so users can always recognize their language regardless of the active locale.
    pub const fn native_name(self) -> &'static str {
        match self {
            Language::En => "English",
            Language::Es => "Español",
        }
    }

    /// Parses a language code or locale tag (e.g. `"en"`, `"en-US"`, `"es_AR"`).
    pub fn from_code(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let primary = trimmed
            .split(['-', '_'])
            .next()
            .unwrap_or(trimmed)
            .to_ascii_lowercase();

        Self::ALL
            .iter()
            .copied()
            .find(|lang| lang.code() == primary.as_str())
    }

    /// Returns the static translation table for this language.
    pub const fn strings(self) -> &'static Strings {
        match self {
            Language::En => &en::STRINGS,
            Language::Es => &es::STRINGS,
        }
    }
}

/// Exhaustive set of user-facing strings for a single language.
///
/// Intentionally does not implement `Default` so every new key must be translated
/// in every language module at compile time.
#[derive(Debug, Clone, Copy)]
pub struct Strings {
    // Window caption buttons
    pub win_minimize: &'static str,
    pub win_maximize: &'static str,
    pub win_restore: &'static str,
    pub win_close: &'static str,

    // Toolbar tooltips
    pub tip_toggle_library: &'static str,
    pub tip_menu: &'static str,
    pub tip_slider_horizontal: &'static str,
    pub tip_slider_vertical: &'static str,
    pub tip_swap_images: &'static str,
    pub tip_center_slider: &'static str,
    pub tip_zoom_out: &'static str,
    pub tip_zoom_reset: &'static str,
    pub tip_zoom_in: &'static str,
    pub tip_toggle_labels: &'static str,
    pub tip_fullscreen_enter: &'static str,
    pub tip_fullscreen_exit: &'static str,

    // Menu popup
    pub menu_version: &'static str,
    pub menu_check_updates: &'static str,
    pub menu_checking_updates: &'static str,
    pub menu_up_to_date: &'static str,
    pub menu_download_update: &'static str,
    pub menu_downloading_update: &'static str,
    pub menu_restart_to_update: &'static str,
    pub menu_update_retry: &'static str,
    pub menu_auto_hide_bars: &'static str,
    pub menu_remember_window: &'static str,
    pub menu_remember_folders: &'static str,
    pub menu_remember_images: &'static str,
    pub menu_language: &'static str,

    // Updater tooltips & errors
    pub tip_update_available_prefix: &'static str,
    pub tip_update_click_download: &'static str,
    pub tip_update_downloading_prefix: &'static str,
    pub tip_update_ready_word: &'static str,
    pub tip_update_click_restart: &'static str,
    pub tip_update_failed_prefix: &'static str,
    pub tip_update_click_retry: &'static str,
    pub err_update_network_prefix: &'static str,
    pub err_update_download_prefix: &'static str,
    pub err_update_checksum: &'static str,
    pub err_update_no_asset: &'static str,
    pub err_update_install_prefix: &'static str,

    // Sidebar / Library
    pub sidebar_library: &'static str,
    pub btn_open: &'static str,
    pub tip_add_folder_shortcut: &'static str,
    pub tip_reload_folders: &'static str,
    pub chip_all: &'static str,
    pub tip_show_all_folders: &'static str,
    pub tip_add_another_folder: &'static str,
    pub folder_count_one: &'static str,
    pub folder_count_many: &'static str,
    pub folder_chip_hint: &'static str,
    pub search_placeholder: &'static str,
    pub tip_clear_filter: &'static str,
    pub empty_no_images: &'static str,
    pub empty_no_filter_results: &'static str,
    pub thumb_error: &'static str,
    pub thumb_folder_label: &'static str,

    // Canvas
    pub canvas_no_image_a: &'static str,
    pub canvas_no_image_b: &'static str,
    pub canvas_loading_image: &'static str,

    // Status bar
    pub status_loading: &'static str,
    pub status_empty: &'static str,
    pub status_diff_res: &'static str,
    pub status_split: &'static str,

    // Dialogs, drag-and-drop, clipboard, and errors
    pub dialog_add_folders: &'static str,
    pub drop_overlay_hint: &'static str,
    pub err_invalid_clipboard: &'static str,
    pub err_read_folder_prefix: &'static str,
    pub err_open_file_prefix: &'static str,
    pub err_unrecognized_format_prefix: &'static str,
    pub err_decode_image_prefix: &'static str,
}

impl Strings {
    pub fn all_folders_chip(&self, count: usize) -> String {
        format!("{} ({count})", self.chip_all)
    }

    pub fn folder_chip_tooltip(&self, path: &Path, count: usize) -> String {
        let noun = if count == 1 {
            self.folder_count_one
        } else {
            self.folder_count_many
        };
        format!("{}\n{count} {noun}\n{}", path.display(), self.folder_chip_hint)
    }

    pub fn thumb_tooltip(
        &self,
        name: &str,
        folder_name: &str,
        dim_line: &str,
        file_size: &str,
    ) -> String {
        format!(
            "{name}\n{}: {folder_name}\n{dim_line}{file_size}",
            self.thumb_folder_label
        )
    }

    pub fn split_ratio_label(&self, percent: f32) -> String {
        format!("{} {:.0}%", self.status_split, percent)
    }

    pub fn err_read_folder(&self, detail: &str) -> String {
        format!("{}: {detail}", self.err_read_folder_prefix)
    }

    pub fn err_open_file(&self, detail: &str) -> String {
        format!("{}: {detail}", self.err_open_file_prefix)
    }

    pub fn err_unrecognized_format(&self, detail: &str) -> String {
        format!("{}: {detail}", self.err_unrecognized_format_prefix)
    }

    pub fn err_decode_image(&self, detail: &str) -> String {
        format!("{}: {detail}", self.err_decode_image_prefix)
    }

    pub fn tip_update_available(&self, version: &str) -> String {
        format!(
            "{}: {version} — {}",
            self.tip_update_available_prefix, self.tip_update_click_download
        )
    }

    pub fn tip_update_downloading(&self, version: &str, percent: Option<u8>) -> String {
        match percent {
            Some(pct) => format!("{} {version} ({pct}%)...", self.tip_update_downloading_prefix),
            None => format!("{} {version}...", self.tip_update_downloading_prefix),
        }
    }

    pub fn tip_update_ready(&self, version: &str) -> String {
        format!(
            "{version} {} — {}",
            self.tip_update_ready_word, self.tip_update_click_restart
        )
    }

    pub fn tip_update_failed(&self, detail: &str) -> String {
        format!(
            "{}: {detail}\n{}",
            self.tip_update_failed_prefix, self.tip_update_click_retry
        )
    }

    pub fn err_update_network(&self, detail: &str) -> String {
        format!("{}: {detail}", self.err_update_network_prefix)
    }

    pub fn err_update_download(&self, detail: &str) -> String {
        format!("{}: {detail}", self.err_update_download_prefix)
    }

    pub fn err_update_install(&self, detail: &str) -> String {
        format!("{}: {detail}", self.err_update_install_prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_language_is_english() {
        assert_eq!(Language::default(), Language::En);
    }

    #[test]
    fn all_languages_round_trip_codes() {
        for &lang in Language::ALL {
            assert!(!lang.code().is_empty());
            assert!(!lang.native_name().is_empty());
            assert_eq!(Language::from_code(lang.code()), Some(lang));
            assert_eq!(
                Language::from_code(&lang.code().to_ascii_uppercase()),
                Some(lang)
            );
        }
    }

    #[test]
    fn parses_regional_locale_tags_and_rejects_unknown() {
        assert_eq!(Language::from_code("en-US"), Some(Language::En));
        assert_eq!(Language::from_code("en_GB"), Some(Language::En));
        assert_eq!(Language::from_code("es-AR"), Some(Language::Es));
        assert_eq!(Language::from_code("es_ES"), Some(Language::Es));
        assert_eq!(Language::from_code("  es  "), Some(Language::Es));
        assert_eq!(Language::from_code(""), None);
        assert_eq!(Language::from_code("zz"), None);
    }

    #[test]
    fn no_translation_string_is_empty() {
        for &lang in Language::ALL {
            let s = lang.strings();
            let all_fields = [
                s.win_minimize,
                s.win_maximize,
                s.win_restore,
                s.win_close,
                s.tip_toggle_library,
                s.tip_menu,
                s.tip_slider_horizontal,
                s.tip_slider_vertical,
                s.tip_swap_images,
                s.tip_center_slider,
                s.tip_zoom_out,
                s.tip_zoom_reset,
                s.tip_zoom_in,
                s.tip_toggle_labels,
                s.tip_fullscreen_enter,
                s.tip_fullscreen_exit,
                s.menu_version,
                s.menu_check_updates,
                s.menu_checking_updates,
                s.menu_up_to_date,
                s.menu_download_update,
                s.menu_downloading_update,
                s.menu_restart_to_update,
                s.menu_update_retry,
                s.menu_auto_hide_bars,
                s.menu_remember_window,
                s.menu_remember_folders,
                s.menu_remember_images,
                s.menu_language,
                s.tip_update_available_prefix,
                s.tip_update_click_download,
                s.tip_update_downloading_prefix,
                s.tip_update_ready_word,
                s.tip_update_click_restart,
                s.tip_update_failed_prefix,
                s.tip_update_click_retry,
                s.err_update_network_prefix,
                s.err_update_download_prefix,
                s.err_update_checksum,
                s.err_update_no_asset,
                s.err_update_install_prefix,
                s.sidebar_library,
                s.btn_open,
                s.tip_add_folder_shortcut,
                s.tip_reload_folders,
                s.chip_all,
                s.tip_show_all_folders,
                s.tip_add_another_folder,
                s.folder_count_one,
                s.folder_count_many,
                s.folder_chip_hint,
                s.search_placeholder,
                s.tip_clear_filter,
                s.empty_no_images,
                s.empty_no_filter_results,
                s.thumb_error,
                s.thumb_folder_label,
                s.canvas_no_image_a,
                s.canvas_no_image_b,
                s.canvas_loading_image,
                s.status_loading,
                s.status_empty,
                s.status_diff_res,
                s.status_split,
                s.dialog_add_folders,
                s.drop_overlay_hint,
                s.err_invalid_clipboard,
                s.err_read_folder_prefix,
                s.err_open_file_prefix,
                s.err_unrecognized_format_prefix,
                s.err_decode_image_prefix,
            ];
            for field in all_fields {
                assert!(
                    !field.trim().is_empty(),
                    "empty translation found in language {:?}",
                    lang
                );
            }
        }
    }

    #[test]
    fn pluralizes_folder_tooltip_counts() {
        let p = Path::new("/tmp/photos");
        assert!(Language::En.strings().folder_chip_tooltip(p, 1).contains("1 image\n"));
        assert!(Language::En.strings().folder_chip_tooltip(p, 3).contains("3 images\n"));
        assert!(Language::Es.strings().folder_chip_tooltip(p, 1).contains("1 imagen\n"));
        assert!(Language::Es.strings().folder_chip_tooltip(p, 3).contains("3 imágenes\n"));
    }
}
