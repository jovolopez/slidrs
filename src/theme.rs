use eframe::egui::{self, Color32, CornerRadius, Stroke};

// Pure neutral dark grayscale studio palette (zero blue tint)
pub(crate) const COLOR_BG_CANVAS: Color32 = Color32::from_rgb(13, 13, 14);
pub(crate) const COLOR_BG_PANEL: Color32 = Color32::from_rgb(21, 21, 23);
pub(crate) const COLOR_BG_GROUP: Color32 = Color32::from_rgb(15, 15, 17);
pub(crate) const COLOR_BG_PILL: Color32 = Color32::from_rgb(30, 30, 34);
pub(crate) const COLOR_BG_CARD: Color32 = Color32::from_rgb(29, 29, 32);
pub(crate) const COLOR_BG_CARD_HOVER: Color32 = Color32::from_rgb(42, 42, 47);
pub(crate) const COLOR_BG_ACTIVE_SEG: Color32 = Color32::from_rgb(56, 56, 62);
pub(crate) const COLOR_BORDER: Color32 = Color32::from_rgb(46, 46, 51);
pub(crate) const COLOR_BORDER_SOFT: Color32 = Color32::from_rgb(35, 35, 39);
pub(crate) const COLOR_BORDER_ACTIVE: Color32 = Color32::from_rgb(84, 84, 92);
pub(crate) const COLOR_TEXT_PRIMARY: Color32 = Color32::from_rgb(236, 236, 239);
pub(crate) const COLOR_TEXT_SECONDARY: Color32 = Color32::from_rgb(184, 184, 190);
pub(crate) const COLOR_TEXT_MUTED: Color32 = Color32::from_rgb(128, 128, 136);

// Neutral light-gray A and muted warm amber B (zero blue)
pub(crate) const COLOR_ACCENT_A: Color32 = Color32::from_rgb(212, 212, 218);
pub(crate) const COLOR_ACCENT_B: Color32 = Color32::from_rgb(224, 160, 56);
pub(crate) const COLOR_ACCENT_BOTH: Color32 = Color32::from_rgb(168, 168, 176);

// Subtle folder identity dots when browsing multiple folders (grayscale + muted tones)
pub(crate) const FOLDER_PALETTE: &[Color32] = &[
    Color32::from_rgb(200, 200, 206), // silver
    Color32::from_rgb(148, 148, 156), // slate gray
    Color32::from_rgb(224, 160, 56),  // warm amber
    Color32::from_rgb(112, 112, 120), // dark gray
    Color32::from_rgb(180, 140, 108), // warm taupe
    Color32::from_rgb(156, 172, 164), // muted sage
];

// Consistent crisp corner-radius scale across the whole UI (concentric: 5 - 2px pad = 3)
pub(crate) const RADIUS_CONTAINER: CornerRadius = CornerRadius::same(5);
pub(crate) const RADIUS_CONTROL: CornerRadius = CornerRadius::same(3);
pub(crate) const RADIUS_BADGE: CornerRadius = CornerRadius::same(2);

pub(crate) fn stroke(width: f32, color: Color32) -> Stroke {
    Stroke::new(width, color)
}

pub(crate) fn apply_studio_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = COLOR_BG_PANEL;
    visuals.panel_fill = COLOR_BG_PANEL;
    visuals.extreme_bg_color = COLOR_BG_GROUP;
    visuals.faint_bg_color = COLOR_BG_CARD;
    visuals.widgets.noninteractive.bg_fill = COLOR_BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = stroke(1.0, COLOR_BORDER_SOFT);
    visuals.widgets.inactive.bg_fill = COLOR_BG_CARD;
    visuals.widgets.inactive.bg_stroke = stroke(1.0, COLOR_BORDER);
    visuals.widgets.hovered.bg_fill = COLOR_BG_CARD_HOVER;
    visuals.widgets.hovered.bg_stroke = stroke(1.0, COLOR_BORDER_ACTIVE);
    visuals.widgets.active.bg_fill = COLOR_BG_ACTIVE_SEG;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(160, 160, 170, 65);
    visuals.selection.stroke = stroke(1.0, COLOR_BORDER_ACTIVE);
    ctx.set_visuals(visuals);
}
