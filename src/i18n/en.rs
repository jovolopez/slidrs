use super::Strings;

pub(super) const STRINGS: Strings = Strings {
    // Window caption buttons
    win_minimize: "Minimize",
    win_maximize: "Maximize",
    win_restore: "Restore",
    win_close: "Close",

    // Toolbar tooltips
    tip_toggle_library: "Show or hide library (Tab)",
    tip_menu: "Menu",
    tip_slider_horizontal: "Horizontal slider (Space)",
    tip_slider_vertical: "Vertical slider (Space)",
    tip_swap_images: "Swap images A and B (S)",
    tip_center_slider: "Center slider at 50% (5)",
    tip_zoom_out: "Zoom out (-)",
    tip_zoom_reset: "Reset zoom to 100% (R / 0)",
    tip_zoom_in: "Zoom in (+)",
    tip_toggle_labels: "Show or hide A/B labels (L)",
    tip_fullscreen_enter: "Fullscreen (F11)",
    tip_fullscreen_exit: "Exit fullscreen (F11 / Esc)",

    // Menu popup
    menu_version: "Version",
    menu_check_updates: "Check for updates",
    menu_coming_soon: "Soon",
    menu_not_implemented: "Not yet implemented",
    menu_auto_hide_bars: "Auto-hide bars",
    menu_remember_window: "Remember window size",
    menu_remember_folders: "Remember folders",
    menu_remember_images: "Remember images",
    menu_language: "Language",

    // Sidebar / Library
    sidebar_library: "LIBRARY",
    btn_open: "Open",
    tip_add_folder_shortcut: "Add another folder to library (O)",
    tip_reload_folders: "Reload all folders",
    chip_all: "All",
    tip_show_all_folders: "Show images from all folders",
    tip_add_another_folder: "Add another folder",
    folder_count_one: "image",
    folder_count_many: "images",
    folder_chip_hint: "Click to filter · x to remove",
    search_placeholder: "Filter images...",
    tip_clear_filter: "Clear filter",
    empty_no_images: "No images found.",
    empty_no_filter_results: "No results match the filter.",
    thumb_error: "Error",
    thumb_folder_label: "Folder",

    // Canvas
    canvas_no_image_a: "No image A",
    canvas_no_image_b: "No image B",
    canvas_loading_image: "Loading image...",

    // Status bar
    status_loading: "Loading...",
    status_empty: "Empty",
    status_diff_res: "Diff. res.",
    status_split: "Split",

    // Dialogs, drag-and-drop, clipboard, and errors
    dialog_add_folders: "Add folder(s) to library",
    drop_overlay_hint: "Drop folders or images to add to library",
    err_invalid_clipboard: "No valid folder or image found in clipboard",
    err_read_folder_prefix: "Could not read folder",
    err_open_file_prefix: "Failed to open file",
    err_unrecognized_format_prefix: "Unrecognized format",
    err_decode_image_prefix: "Failed to decode image",
};
