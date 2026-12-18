use rune::{Color, El, LineHeightMode, TextStyle};

#[inline]
pub(crate) fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::srgb_u8(r, g, b)
}

#[inline]
pub(crate) fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color::srgba_u8(r, g, b, a)
}

// Pure neutral dark grayscale studio palette (zero blue tint)
pub(crate) fn color_bg_canvas() -> Color { rgb(13, 13, 14) }
pub(crate) fn color_bg_panel() -> Color { rgb(21, 21, 23) }
pub(crate) fn color_bg_group() -> Color { rgb(15, 15, 17) }
pub(crate) fn color_bg_pill() -> Color { rgb(30, 30, 34) }
pub(crate) fn color_bg_card() -> Color { rgb(29, 29, 32) }
pub(crate) fn color_bg_card_hover() -> Color { rgb(42, 42, 47) }
pub(crate) fn color_bg_active_seg() -> Color { rgb(56, 56, 62) }
pub(crate) fn color_border() -> Color { rgb(46, 46, 51) }
pub(crate) fn color_border_soft() -> Color { rgb(35, 35, 39) }
pub(crate) fn color_border_active() -> Color { rgb(84, 84, 92) }
pub(crate) fn color_text_primary() -> Color { rgb(236, 236, 239) }
pub(crate) fn color_text_secondary() -> Color { rgb(184, 184, 190) }
pub(crate) fn color_text_muted() -> Color { rgb(128, 128, 136) }
pub(crate) fn color_text_disabled() -> Color { rgb(74, 74, 80) }

// Neutral light-gray A and muted warm amber B (zero blue)
pub(crate) fn color_accent_a() -> Color { rgb(212, 212, 218) }
pub(crate) fn color_accent_b() -> Color { rgb(224, 160, 56) }
pub(crate) fn color_accent_both() -> Color { rgb(168, 168, 176) }

pub(crate) fn color_danger() -> Color { rgb(248, 113, 113) }
pub(crate) fn color_dark_ink() -> Color { rgb(16, 16, 18) }

pub(crate) const FOLDER_PALETTE_LEN: usize = 6;

pub(crate) fn folder_palette_color(idx: usize) -> Color {
    match idx % FOLDER_PALETTE_LEN {
        0 => rgb(200, 200, 206), // silver
        1 => rgb(148, 148, 156), // slate gray
        2 => rgb(224, 160, 56),  // warm amber
        3 => rgb(112, 112, 120), // dark gray
        4 => rgb(180, 140, 108), // warm taupe
        _ => rgb(156, 172, 164), // muted sage
    }
}

// Consistent crisp corner-radius scale across the whole UI (concentric: 5 - 2px pad = 3)
pub(crate) const RADIUS_CONTAINER: f32 = 5.0;
pub(crate) const RADIUS_CONTROL: f32 = 3.0;
pub(crate) const RADIUS_BADGE: f32 = 2.0;

pub(crate) const TOP_BAR_HEIGHT: f32 = 38.0;
pub(crate) const STATUS_BAR_HEIGHT: f32 = 26.0;

#[inline]
pub(crate) fn font_regular(size: f32) -> TextStyle {
    TextStyle::new(size, 400.0)
}

#[inline]
pub(crate) fn font_medium(size: f32) -> TextStyle {
    TextStyle::new(size, 500.0)
}

#[inline]
pub(crate) fn font_semibold(size: f32) -> TextStyle {
    TextStyle::new(size, 600.0)
}

/// Apply natural font-metric line height (`MetricsRelative(1.0)`) so single-line
/// UI labels, badges, and buttons sit optically centered inside flex containers
/// at both 1x and HiDPI scales instead of inheriting asymmetric half-leading floor.
#[inline]
pub(crate) fn centered_text(el: El, style: TextStyle, color: Color) -> El {
    el.font(style)
        .color(color)
        .line_height_mode(LineHeightMode::FontMetrics)
}
