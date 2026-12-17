use crate::app::{LibraryItem, SlotState, SplitAxis};
use crate::canvas::fit_aspect_rect;
use crate::i18n::Strings;
use crate::loader::{Slot, format_file_size};
use crate::theme::*;
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
    TextureHandle, TextureOptions, pos2, vec2,
};

/// Borderless elevated pill container on the toolbar surface.
/// Uses 3px inner padding (compensating for the removed 1px border) for exact 26px height.
pub(crate) fn pill_group(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(COLOR_BG_PILL)
        .corner_radius(RADIUS_CONTAINER)
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                add_contents(ui);
            });
        });
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WindowBtn {
    Minimize,
    Maximize,
    Close,
}

pub(crate) fn window_caption_button(
    ui: &mut egui::Ui,
    kind: WindowBtn,
    is_maximized: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if resp.hovered() {
            let hover_fill = match kind {
                WindowBtn::Close => Color32::from_rgb(196, 43, 28),
                _ => Color32::from_rgb(38, 38, 43),
            };
            p.rect_filled(rect, CornerRadius::ZERO, hover_fill);
        }

        let fg = if resp.hovered() {
            Color32::WHITE
        } else {
            COLOR_TEXT_SECONDARY
        };
        let cx = rect.center().x.round();
        let cy = rect.center().y.round();

        match kind {
            WindowBtn::Minimize => {
                p.line_segment([pos2(cx - 5.0, cy), pos2(cx + 5.0, cy)], stroke(1.1, fg));
            }
            WindowBtn::Maximize => {
                if !is_maximized {
                    let sq = Rect::from_center_size(pos2(cx, cy), vec2(9.0, 9.0));
                    p.rect_stroke(sq, CornerRadius::ZERO, stroke(1.1, fg), StrokeKind::Inside);
                } else {
                    // Classic Windows overlapping restore squares
                    let front = Rect::from_center_size(pos2(cx - 1.0, cy + 1.0), vec2(7.5, 7.5));
                    p.rect_stroke(front, CornerRadius::ZERO, stroke(1.1, fg), StrokeKind::Inside);
                    let bx0 = front.min.x + 2.0;
                    let by0 = front.min.y - 2.0;
                    let bx1 = front.max.x + 2.0;
                    let by1 = front.max.y - 2.0;
                    p.add(Shape::line(
                        vec![
                            pos2(bx0, front.min.y),
                            pos2(bx0, by0),
                            pos2(bx1, by0),
                            pos2(bx1, by1),
                            pos2(front.max.x, by1),
                        ],
                        stroke(1.1, fg),
                    ));
                }
            }
            WindowBtn::Close => {
                let d = 4.5_f32;
                p.line_segment([pos2(cx - d, cy - d), pos2(cx + d, cy + d)], stroke(1.15, fg));
                p.line_segment([pos2(cx - d, cy + d), pos2(cx + d, cy - d)], stroke(1.15, fg));
            }
        }
    }
    resp
}

pub(crate) fn sidebar_icon_button(ui: &mut egui::Ui, _open: bool) -> egui::Response {
    // Bare icon directly on the toolbar background — no box, no pill, no button fill
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 26.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fg = if resp.hovered() {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_MUTED
        };
        let box_r = Rect::from_center_size(rect.center(), vec2(13.5, 11.0));
        p.rect_stroke(
            box_r,
            CornerRadius::same(2),
            stroke(1.25, fg),
            StrokeKind::Inside,
        );
        let div_x = box_r.min.x + 4.6;
        p.line_segment(
            [pos2(div_x, box_r.min.y), pos2(div_x, box_r.max.y)],
            stroke(1.25, fg),
        );
    }
    resp
}

pub(crate) fn menu_toggle_row(ui: &mut egui::Ui, label: &str, checked: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(rect, RADIUS_CONTROL, COLOR_BG_CARD_HOVER);
    }
    ui.painter().text(
        pos2(rect.min.x + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        COLOR_TEXT_PRIMARY,
    );

    let sw_rect = Rect::from_center_size(
        pos2(rect.max.x - 19.0, rect.center().y),
        vec2(24.0, 13.0),
    );
    let sw_track = if checked {
        COLOR_ACCENT_A
    } else {
        Color32::from_rgb(52, 52, 58)
    };
    ui.painter()
        .rect_filled(sw_rect, CornerRadius::same(7), sw_track);
    let knob_x = if checked {
        sw_rect.max.x - 6.5
    } else {
        sw_rect.min.x + 6.5
    };
    let knob_col = if checked {
        Color32::from_rgb(18, 18, 20)
    } else {
        COLOR_TEXT_SECONDARY
    };
    ui.painter()
        .circle_filled(pos2(knob_x, sw_rect.center().y), 4.5, knob_col);

    resp.clicked()
}

pub(crate) fn menu_language_row(
    ui: &mut egui::Ui,
    label: &str,
    current_value: &str,
    expanded: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(rect, RADIUS_CONTROL, COLOR_BG_CARD_HOVER);
    }

    let p = ui.painter();
    p.text(
        pos2(rect.min.x + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        COLOR_TEXT_PRIMARY,
    );

    let val_col = if resp.hovered() || expanded {
        COLOR_TEXT_PRIMARY
    } else {
        COLOR_TEXT_SECONDARY
    };
    p.text(
        pos2(rect.max.x - 20.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        current_value,
        FontId::proportional(11.5),
        val_col,
    );

    // Crisp vector chevron (avoids missing-glyph issues across system fonts)
    let cx = rect.max.x - 11.0;
    let cy = rect.center().y;
    let chev_pts = if expanded {
        vec![
            pos2(cx - 3.0, cy - 1.5),
            pos2(cx, cy + 2.0),
            pos2(cx + 3.0, cy - 1.5),
        ]
    } else {
        vec![
            pos2(cx - 1.5, cy - 3.0),
            pos2(cx + 2.0, cy),
            pos2(cx - 1.5, cy + 3.0),
        ]
    };
    p.add(Shape::line(chev_pts, stroke(1.25, val_col)));

    resp.clicked()
}

pub(crate) fn menu_language_option(ui: &mut egui::Ui, name: &str, selected: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(rect, RADIUS_CONTROL, COLOR_BG_CARD_HOVER);
    } else if selected {
        ui.painter()
            .rect_filled(rect, RADIUS_CONTROL, COLOR_BG_CARD);
    }

    let p = ui.painter();
    if selected {
        p.circle_filled(pos2(rect.min.x + 12.0, rect.center().y), 2.5, COLOR_ACCENT_A);
    }
    p.text(
        pos2(rect.min.x + 22.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        FontId::proportional(11.5),
        if selected || resp.hovered() {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_SECONDARY
        },
    );

    resp.clicked()
}

pub(crate) fn menu_icon_button(ui: &mut egui::Ui, open: bool) -> egui::Response {
    // Bare 3-horizontal-line menu icon strictly snapped to integer pixels so all 3 bars
    // have identical 1px height and exact 3px vertical spacing between them.
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 26.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fg = if open || resp.hovered() {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_MUTED
        };
        let x0 = (rect.center().x - 6.0).round();
        let cy = rect.center().y.round();
        for dy in [-4.0_f32, 0.0_f32, 4.0_f32] {
            let bar = Rect::from_min_size(pos2(x0, cy + dy), vec2(12.0, 1.0));
            p.rect_filled(bar, CornerRadius::ZERO, fg);
        }
    }
    resp
}

pub(crate) fn segmented_axis_item(ui: &mut egui::Ui, axis: SplitAxis, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 20.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if active {
            COLOR_BG_ACTIVE_SEG
        } else if resp.hovered() {
            COLOR_BG_CARD_HOVER
        } else {
            Color32::TRANSPARENT
        };
        p.rect_filled(rect, RADIUS_CONTROL, fill);

        let icon_rect = Rect::from_center_size(rect.center(), vec2(12.0, 10.0));
        let fg = if active {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_MUTED
        };

        match axis {
            SplitAxis::HorizontalSwipe => {
                let left_half = Rect::from_min_max(
                    icon_rect.min + vec2(1.0, 1.0),
                    pos2(icon_rect.center().x, icon_rect.max.y - 1.0),
                );
                p.rect_filled(
                    left_half,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(220, 220, 226, if active { 75 } else { 32 }),
                );
                p.rect_stroke(
                    icon_rect,
                    CornerRadius::same(2),
                    stroke(1.15, fg),
                    StrokeKind::Inside,
                );
                p.line_segment(
                    [
                        pos2(icon_rect.center().x, icon_rect.min.y),
                        pos2(icon_rect.center().x, icon_rect.max.y),
                    ],
                    stroke(1.3, fg),
                );
            }
            SplitAxis::VerticalSwipe => {
                let top_half = Rect::from_min_max(
                    icon_rect.min + vec2(1.0, 1.0),
                    pos2(icon_rect.max.x - 1.0, icon_rect.center().y),
                );
                p.rect_filled(
                    top_half,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(220, 220, 226, if active { 75 } else { 32 }),
                );
                p.rect_stroke(
                    icon_rect,
                    CornerRadius::same(2),
                    stroke(1.15, fg),
                    StrokeKind::Inside,
                );
                p.line_segment(
                    [
                        pos2(icon_rect.min.x, icon_rect.center().y),
                        pos2(icon_rect.max.x, icon_rect.center().y),
                    ],
                    stroke(1.3, fg),
                );
            }
        }
    }

    resp
}

pub(crate) fn tag_icon_button(ui: &mut egui::Ui, active: bool) -> egui::Response {
    // Bare tag icon directly on the toolbar background (no light pill background)
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 26.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let c = rect.center();
        let fg = if active || resp.hovered() {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_MUTED
        };
        let pts = vec![
            c + vec2(-3.5, -4.8),
            c + vec2(-0.4, -4.8),
            c + vec2(4.8, 0.4),
            c + vec2(0.4, 4.8),
            c + vec2(-4.8, -0.4),
            c + vec2(-4.8, -3.5),
        ];
        p.add(Shape::convex_polygon(pts, fg, Stroke::NONE));
        p.circle_filled(c + vec2(-2.1, -2.1), 1.4, COLOR_BG_PANEL);
    }
    resp
}

pub(crate) fn fullscreen_icon_button(ui: &mut egui::Ui, active: bool) -> egui::Response {
    // Bare fullscreen icon directly on the toolbar background (no light pill background)
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 26.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fg = if active || resp.hovered() {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_MUTED
        };
        // Pixel-snapped 4-corner continuous mitered brackets
        let cx = rect.center().x.round();
        let cy = rect.center().y.round();
        let x0 = cx - 4.5;
        let x1 = cx + 4.5;
        let y0 = cy - 4.0;
        let y1 = cy + 4.0;
        let arm = 3.0_f32;
        let s = stroke(1.4, fg);

        if !active {
            p.add(Shape::line(vec![pos2(x0, y0 + arm), pos2(x0, y0), pos2(x0 + arm, y0)], s));
            p.add(Shape::line(vec![pos2(x1 - arm, y0), pos2(x1, y0), pos2(x1, y0 + arm)], s));
            p.add(Shape::line(vec![pos2(x0, y1 - arm), pos2(x0, y1), pos2(x0 + arm, y1)], s));
            p.add(Shape::line(vec![pos2(x1 - arm, y1), pos2(x1, y1), pos2(x1, y1 - arm)], s));
        } else {
            let ix0 = x0 + arm;
            let ix1 = x1 - arm;
            let iy0 = y0 + arm;
            let iy1 = y1 - arm;
            p.add(Shape::line(vec![pos2(x0, iy0), pos2(ix0, iy0), pos2(ix0, y0)], s));
            p.add(Shape::line(vec![pos2(ix1, y0), pos2(ix1, iy0), pos2(x1, iy0)], s));
            p.add(Shape::line(vec![pos2(x0, iy1), pos2(ix0, iy1), pos2(ix0, y1)], s));
            p.add(Shape::line(vec![pos2(ix1, y1), pos2(ix1, iy1), pos2(x1, iy1)], s));
        }
    }
    resp
}

pub(crate) fn swap_toolbar_button(ui: &mut egui::Ui, enabled: bool) -> egui::Response {
    // Bare swap icon directly on the toolbar background (matches tag / fullscreen icons)
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 26.0), sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fg = if !enabled {
            Color32::from_rgb(68, 68, 74)
        } else if resp.hovered() {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_MUTED
        };

        let c = rect.center();
        let s = stroke(1.35, fg);
        let r = 2.0_f32;

        // Top arrow: short vertical tail on right -> rounded top-right corner -> left-pointing arrowhead
        let mut top_pts = Vec::with_capacity(8);
        top_pts.push(pos2(c.x + 4.8, c.y - 0.3));
        for i in 0..=4 {
            let a = -(i as f32 / 4.0) * std::f32::consts::FRAC_PI_2; // 0 -> -90 deg
            top_pts.push(pos2(c.x + 4.8 - r + r * a.cos(), c.y - 3.1 + r + r * a.sin()));
        }
        top_pts.push(pos2(c.x - 3.0, c.y - 3.1));
        p.add(Shape::line(top_pts, s));
        p.add(Shape::convex_polygon(
            vec![
                pos2(c.x - 5.7, c.y - 3.1),
                pos2(c.x - 2.6, c.y - 5.5),
                pos2(c.x - 2.6, c.y - 0.7),
            ],
            fg,
            Stroke::NONE,
        ));

        // Bottom arrow: short vertical tail on left -> rounded bottom-left corner -> right-pointing arrowhead
        let mut bot_pts = Vec::with_capacity(8);
        bot_pts.push(pos2(c.x - 4.8, c.y + 0.3));
        for i in 0..=4 {
            let a = std::f32::consts::PI - (i as f32 / 4.0) * std::f32::consts::FRAC_PI_2; // 180 -> 90 deg
            bot_pts.push(pos2(c.x - 4.8 + r + r * a.cos(), c.y + 3.1 - r + r * a.sin()));
        }
        bot_pts.push(pos2(c.x + 3.0, c.y + 3.1));
        p.add(Shape::line(bot_pts, s));
        p.add(Shape::convex_polygon(
            vec![
                pos2(c.x + 5.7, c.y + 3.1),
                pos2(c.x + 2.6, c.y + 0.7),
                pos2(c.x + 2.6, c.y + 5.5),
            ],
            fg,
            Stroke::NONE,
        ));
    }
    resp
}

pub(crate) fn center_split_button(ui: &mut egui::Ui, enabled: bool) -> egui::Response {
    // Bare crosshair center icon directly on the toolbar background (matches tag / fullscreen icons)
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 26.0), sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fg = if !enabled {
            Color32::from_rgb(68, 68, 74)
        } else if resp.hovered() {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_MUTED
        };

        let c = pos2(rect.center().x.round(), rect.center().y.round());
        let ring_r = 4.1_f32;
        let tick_out = 6.2_f32;
        let s = stroke(1.3, fg);

        p.circle_stroke(c, ring_r, s);
        p.circle_filled(c, 1.65, fg);
        p.line_segment([pos2(c.x, c.y - ring_r), pos2(c.x, c.y - tick_out)], s);
        p.line_segment([pos2(c.x, c.y + ring_r), pos2(c.x, c.y + tick_out)], s);
        p.line_segment([pos2(c.x - ring_r, c.y), pos2(c.x - tick_out, c.y)], s);
        p.line_segment([pos2(c.x + ring_r, c.y), pos2(c.x + tick_out, c.y)], s);
    }
    resp
}

pub(crate) fn pill_text_button(
    ui: &mut egui::Ui,
    text: &str,
    active: bool,
    enabled: bool,
    width: f32,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 20.0), sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if active && enabled {
            COLOR_BG_ACTIVE_SEG
        } else if enabled && resp.hovered() {
            COLOR_BG_CARD_HOVER
        } else {
            Color32::TRANSPARENT
        };
        p.rect_filled(rect, RADIUS_CONTROL, fill);
        let fg = if !enabled {
            Color32::from_rgb(74, 74, 80)
        } else if active {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_SECONDARY
        };
        match text {
            "-" => {
                let cx = rect.center().x.round();
                let cy = rect.center().y.round();
                p.rect_filled(
                    Rect::from_min_size(pos2(cx - 3.0, cy), vec2(7.0, 1.0)),
                    CornerRadius::ZERO,
                    fg,
                );
            }
            "+" => {
                let cx = rect.center().x.round();
                let cy = rect.center().y.round();
                p.rect_filled(
                    Rect::from_min_size(pos2(cx - 3.0, cy), vec2(7.0, 1.0)),
                    CornerRadius::ZERO,
                    fg,
                );
                p.rect_filled(
                    Rect::from_min_size(pos2(cx, cy - 3.0), vec2(1.0, 7.0)),
                    CornerRadius::ZERO,
                    fg,
                );
            }
            _ => {
                // Optical center offset compensates font descender space so digits ("100%")
                // have equal top and bottom padding inside the pill.
                p.text(
                    rect.center() + vec2(0.0, -1.0),
                    egui::Align2::CENTER_CENTER,
                    text,
                    FontId::proportional(11.0),
                    fg,
                );
            }
        }
    }
    resp
}

pub(crate) fn compact_add_folder_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let font = FontId::proportional(11.0);
    let pad_x = 8.0_f32;
    let icon_w = 12.5_f32;
    let gap = 5.0_f32;
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), COLOR_TEXT_SECONDARY)
        .size()
        .x;
    let total_w = (pad_x + icon_w + gap + text_w + pad_x).ceil();

    let (rect, resp) = ui.allocate_exact_size(vec2(total_w, 26.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if resp.hovered() {
            COLOR_BG_CARD_HOVER
        } else {
            COLOR_BG_PILL
        };
        p.rect_filled(rect, RADIUS_CONTAINER, fill);

        let fg = if resp.hovered() {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_SECONDARY
        };

        // Larger, softly rounded folder icon (12.5 x 9.4px) with exact pad_x left & right
        let fx = (rect.min.x + pad_x).round() + 0.5;
        let fy = (rect.center().y - 4.75).round() + 0.5;
        let folder_pts = vec![
            pos2(fx + 1.4, fy + 9.4),
            pos2(fx + 0.4, fy + 9.0),
            pos2(fx, fy + 8.0),
            pos2(fx, fy + 1.4),
            pos2(fx + 0.4, fy + 0.4),
            pos2(fx + 1.4, fy),
            pos2(fx + 4.4, fy),
            pos2(fx + 5.2, fy + 0.4),
            pos2(fx + 6.3, fy + 1.9),
            pos2(fx + 11.1, fy + 1.9),
            pos2(fx + 12.1, fy + 2.3),
            pos2(fx + 12.5, fy + 3.3),
            pos2(fx + 12.5, fy + 8.0),
            pos2(fx + 12.1, fy + 9.0),
            pos2(fx + 11.1, fy + 9.4),
        ];
        p.add(Shape::closed_line(folder_pts, stroke(1.2, fg)));

        p.text(
            pos2(rect.min.x + pad_x + icon_w + gap, rect.center().y + 0.3),
            egui::Align2::LEFT_CENTER,
            label,
            font,
            fg,
        );
    }
    resp
}

pub(crate) fn refresh_icon_button(ui: &mut egui::Ui) -> egui::Response {
    // Bare reload icon directly on the sidebar background (no button box or border)
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();

        // Classic browser-style reload icon: smooth 270° clockwise arc (3->6->9->12 o'clock)
        // with a crisp horizontally-aligned right-pointing triangle at 12 o'clock.
        let c = rect.center() + vec2(0.0, 0.5);
        let r = 4.6_f32;
        let fg = if resp.hovered() {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_MUTED
        };
        let steps = 24;
        let start = 0.0_f32; // 3 o'clock
        let end = std::f32::consts::FRAC_PI_2 * 3.0; // 12 o'clock (270 deg clockwise)
        let pts: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let a = start + (end - start) * (i as f32 / steps as f32);
                pos2(c.x + a.cos() * r, c.y + a.sin() * r)
            })
            .collect();
        p.add(Shape::line(pts, stroke(1.3, fg)));

        // Crisp filled triangle pointing straight right at 12 o'clock
        let top_y = c.y - r;
        let arrow = vec![
            pos2(c.x + 3.2, top_y),
            pos2(c.x - 0.3, top_y - 2.6),
            pos2(c.x - 0.3, top_y + 2.6),
        ];
        p.add(Shape::convex_polygon(arrow, fg, Stroke::NONE));
    }
    resp
}

pub(crate) struct ChipOutcome {
    pub(crate) clicked: bool,
    pub(crate) removed: bool,
}

pub(crate) fn folder_chip(
    ui: &mut egui::Ui,
    label: &str,
    dot_color: Option<Color32>,
    active: bool,
    removable: bool,
    tooltip: &str,
) -> ChipOutcome {
    let font = FontId::proportional(11.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, COLOR_TEXT_PRIMARY);
    let dot_w = if dot_color.is_some() { 11.0 } else { 0.0 };
    let close_w = if removable { 15.0 } else { 0.0 };
    let chip_w = (galley.size().x + 14.0 + dot_w + close_w).min(ui.available_width());
    let (rect, resp) = ui.allocate_exact_size(vec2(chip_w, 22.0), Sense::click());

    let close_rect = Rect::from_min_max(
        pos2(rect.max.x - 16.0, rect.min.y + 2.0),
        pos2(rect.max.x - 2.0, rect.max.y - 2.0),
    );
    let hover_pos = ui.input(|i| i.pointer.hover_pos());
    let over_close = removable && hover_pos.is_some_and(|p| close_rect.contains(p));

    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let mut outcome = ChipOutcome {
        clicked: false,
        removed: false,
    };
    if resp.clicked() {
        if removable && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| close_rect.contains(p)) {
            outcome.removed = true;
        } else {
            outcome.clicked = true;
        }
    }

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if active {
            COLOR_BG_ACTIVE_SEG
        } else if resp.hovered() {
            COLOR_BG_CARD_HOVER
        } else {
            COLOR_BG_CARD
        };
        let border = if active {
            COLOR_BORDER_ACTIVE
        } else {
            COLOR_BORDER_SOFT
        };
        p.rect_filled(rect, RADIUS_CONTROL, fill);
        p.rect_stroke(rect, RADIUS_CONTROL, stroke(1.0, border), StrokeKind::Inside);

        let mut x = rect.min.x + 7.0;
        if let Some(dot) = dot_color {
            p.circle_filled(pos2(x + 3.0, rect.center().y), 3.0, dot);
            x += dot_w;
        }

        let text_color = if active {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_SECONDARY
        };
        p.galley(
            pos2(x, rect.center().y - galley.size().y * 0.5),
            galley,
            text_color,
        );

        if removable {
            let x_col = if over_close {
                Color32::from_rgb(248, 113, 113)
            } else {
                COLOR_TEXT_MUTED
            };
            let cc = close_rect.center();
            p.line_segment([cc + vec2(-2.5, -2.5), cc + vec2(2.5, 2.5)], stroke(1.2, x_col));
            p.line_segment([cc + vec2(-2.5, 2.5), cc + vec2(2.5, -2.5)], stroke(1.2, x_col));
        }
    }

    resp.on_hover_text(tooltip);
    outcome
}

pub(crate) fn add_chip_button(ui: &mut egui::Ui) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if resp.hovered() {
            COLOR_BG_CARD_HOVER
        } else {
            Color32::TRANSPARENT
        };
        p.rect_filled(rect, RADIUS_CONTROL, fill);
        p.rect_stroke(
            rect,
            RADIUS_CONTROL,
            stroke(1.0, COLOR_BORDER),
            StrokeKind::Inside,
        );
        let cx = rect.center().x.round();
        let cy = rect.center().y.round();
        let fg = if resp.hovered() {
            COLOR_TEXT_PRIMARY
        } else {
            COLOR_TEXT_MUTED
        };
        p.rect_filled(
            Rect::from_min_size(pos2(cx - 3.0, cy), vec2(7.0, 1.0)),
            CornerRadius::ZERO,
            fg,
        );
        p.rect_filled(
            Rect::from_min_size(pos2(cx, cy - 3.0), vec2(1.0, 7.0)),
            CornerRadius::ZERO,
            fg,
        );
    }
    resp
}

pub(crate) fn draw_search_bar(ui: &mut egui::Ui, query: &mut String, t: &Strings) {
    egui::Frame::new()
        .fill(COLOR_BG_GROUP)
        .stroke(stroke(1.0, COLOR_BORDER_SOFT))
        .corner_radius(RADIUS_CONTAINER)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                // Painted magnifying glass icon (handle clipped cleanly outside the glass)
                let (icon_r, _) = ui.allocate_exact_size(vec2(13.0, 18.0), Sense::hover());
                let p = ui.painter();
                let c = pos2(
                    (icon_r.center().x - 1.0).round() + 0.5,
                    (icon_r.center().y - 1.0).round() + 0.5,
                );
                p.line_segment(
                    [c + vec2(3.0, 3.0), c + vec2(5.7, 5.7)],
                    stroke(1.35, COLOR_TEXT_MUTED),
                );
                p.circle_filled(c, 3.4, COLOR_BG_GROUP);
                p.circle_stroke(c, 4.0, stroke(1.25, COLOR_TEXT_MUTED));

                let clear_w = if query.is_empty() { 0.0 } else { 20.0 };
                let avail = (ui.available_width() - clear_w).max(60.0);
                ui.add(
                    egui::TextEdit::singleline(query)
                        .frame(false)
                        .hint_text(t.search_placeholder)
                        .desired_width(avail),
                );

                if !query.is_empty() {
                    let (cr, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let fg = if resp.hovered() {
                        COLOR_TEXT_PRIMARY
                    } else {
                        COLOR_TEXT_MUTED
                    };
                    let cc = cr.center();
                    ui.painter().line_segment(
                        [cc + vec2(-3.0, -3.0), cc + vec2(3.0, 3.0)],
                        stroke(1.3, fg),
                    );
                    ui.painter().line_segment(
                        [cc + vec2(-3.0, 3.0), cc + vec2(3.0, -3.0)],
                        stroke(1.3, fg),
                    );
                    if resp.on_hover_text(t.tip_clear_filter).clicked() {
                        query.clear();
                    }
                }
            });
        });
}

pub(crate) enum ThumbClick {
    Single,
    Double,
    Direct(Slot),
}

pub(crate) struct ThumbCardSpec {
    pub(crate) card_w: f32,
    pub(crate) thumb_h: f32,
    pub(crate) is_a: bool,
    pub(crate) is_b: bool,
    pub(crate) show_folder_dot: bool,
}

pub(crate) fn draw_thumbnail_card(
    ui: &mut egui::Ui,
    item: &LibraryItem,
    spec: ThumbCardSpec,
    t: &Strings,
) -> Option<ThumbClick> {
    let ThumbCardSpec {
        card_w,
        thumb_h,
        is_a,
        is_b,
        show_folder_dot,
    } = spec;
    let footer_h = 25.0;
    let total_h = thumb_h + footer_h;
    let (card_rect, card_resp) = ui.allocate_exact_size(vec2(card_w, total_h), Sense::click());
    if card_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let btn_size = vec2(17.0, 17.0);
    let btn_b_rect = Rect::from_min_size(
        pos2(
            card_rect.max.x - 4.0 - btn_size.x,
            card_rect.max.y - footer_h + 4.0,
        ),
        btn_size,
    );
    let btn_a_rect = Rect::from_min_size(
        pos2(btn_b_rect.min.x - 3.0 - btn_size.x, btn_b_rect.min.y),
        btn_size,
    );

    let hover_pos = ui.input(|i| i.pointer.hover_pos());
    let over_a = hover_pos.is_some_and(|p| btn_a_rect.contains(p));
    let over_b = hover_pos.is_some_and(|p| btn_b_rect.contains(p));
    let show_quick_btns = card_resp.hovered() || is_a || is_b;

    let mut action: Option<ThumbClick> = None;

    if card_resp.double_clicked_by(egui::PointerButton::Primary) {
        let on_mini = ui
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| btn_a_rect.contains(p) || btn_b_rect.contains(p));
        if !on_mini {
            action = Some(ThumbClick::Double);
        }
    } else if card_resp.clicked_by(egui::PointerButton::Primary) {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            if btn_a_rect.contains(pos) {
                action = Some(ThumbClick::Direct(Slot::A));
            } else if btn_b_rect.contains(pos) {
                action = Some(ThumbClick::Direct(Slot::B));
            } else {
                action = Some(ThumbClick::Single);
            }
        } else {
            action = Some(ThumbClick::Single);
        }
    } else if card_resp.clicked_by(egui::PointerButton::Secondary) {
        action = Some(ThumbClick::Direct(Slot::B));
    }

    if ui.is_rect_visible(card_rect) {
        let p = ui.painter();
        let bg = if card_resp.hovered() {
            COLOR_BG_CARD_HOVER
        } else {
            COLOR_BG_CARD
        };
        p.rect_filled(card_rect, RADIUS_CONTAINER, bg);

        let thumb_box = Rect::from_min_size(
            card_rect.min + vec2(4.0, 4.0),
            vec2(card_w - 8.0, thumb_h - 4.0),
        );
        p.rect_filled(thumb_box, RADIUS_CONTROL, COLOR_BG_CANVAS);

        if let Some(tex) = &item.thumb {
            let sz = tex.size_vec2();
            let aspect = if sz.y > 0.0 { sz.x / sz.y } else { 1.0 };
            let draw_rect = fit_aspect_rect(thumb_box.shrink(1.0), aspect);
            p.image(
                tex.id(),
                draw_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else if item.thumb_failed {
            p.text(
                thumb_box.center(),
                egui::Align2::CENTER_CENTER,
                t.thumb_error,
                FontId::proportional(11.0),
                Color32::from_rgb(239, 68, 68),
            );
        } else {
            p.text(
                thumb_box.center(),
                egui::Align2::CENTER_CENTER,
                "...",
                FontId::proportional(12.0),
                COLOR_TEXT_MUTED,
            );
        }

        // Top-left active badges on thumbnail
        let mut badge_x = thumb_box.min.x + 5.0;
        let badge_y = thumb_box.min.y + 5.0;
        if is_a {
            let r = Rect::from_min_size(pos2(badge_x, badge_y), vec2(19.0, 17.0));
            p.rect_filled(r, RADIUS_BADGE, COLOR_ACCENT_A);
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "A",
                FontId::proportional(11.0),
                Color32::from_rgb(16, 16, 18),
            );
            badge_x += 22.0;
        }
        if is_b {
            let r = Rect::from_min_size(pos2(badge_x, badge_y), vec2(19.0, 17.0));
            p.rect_filled(r, RADIUS_BADGE, COLOR_ACCENT_B);
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "B",
                FontId::proportional(11.0),
                Color32::from_rgb(18, 18, 22),
            );
        }

        // Folder identity dot in top-right when viewing "Todas" across multiple folders
        if show_folder_dot {
            let dot_c = pos2(thumb_box.max.x - 8.0, thumb_box.min.y + 8.0);
            p.circle_filled(dot_c, 4.5, Color32::from_rgba_unmultiplied(13, 15, 19, 200));
            p.circle_filled(dot_c, 3.0, FOLDER_PALETTE[item.folder_color_idx]);
        }

        // Footer filename
        let right_edge = if show_quick_btns {
            btn_a_rect.min.x - 4.0
        } else {
            card_rect.max.x - 6.0
        };
        let name_max_w = (right_edge - card_rect.min.x - 6.0).max(24.0);
        let approx_chars = (name_max_w / 6.1).floor().max(4.0) as usize;
        let display_name = truncate_str(&item.name, approx_chars);
        p.text(
            pos2(card_rect.min.x + 6.0, card_rect.max.y - footer_h * 0.5),
            egui::Align2::LEFT_CENTER,
            display_name,
            FontId::proportional(11.0),
            COLOR_TEXT_SECONDARY,
        );

        // Quick-assign mini A / B buttons (shown on hover or when active to keep grid clean)
        if show_quick_btns {
            let a_fill = if is_a {
                COLOR_ACCENT_A
            } else if over_a {
                Color32::from_rgba_unmultiplied(212, 212, 218, 170)
            } else {
                Color32::from_rgb(46, 46, 52)
            };
            p.rect_filled(btn_a_rect, RADIUS_BADGE, a_fill);
            p.text(
                btn_a_rect.center(),
                egui::Align2::CENTER_CENTER,
                "A",
                FontId::proportional(10.0),
                if is_a || over_a {
                    Color32::from_rgb(16, 16, 18)
                } else {
                    COLOR_TEXT_MUTED
                },
            );

            let b_fill = if is_b {
                COLOR_ACCENT_B
            } else if over_b {
                Color32::from_rgba_unmultiplied(224, 160, 56, 185)
            } else {
                Color32::from_rgb(46, 46, 52)
            };
            p.rect_filled(btn_b_rect, RADIUS_BADGE, b_fill);
            p.text(
                btn_b_rect.center(),
                egui::Align2::CENTER_CENTER,
                "B",
                FontId::proportional(10.0),
                if is_b || over_b {
                    Color32::from_rgb(16, 16, 18)
                } else {
                    COLOR_TEXT_MUTED
                },
            );
        }

        let border_stroke = match (is_a, is_b) {
            (true, true) => stroke(1.8, COLOR_ACCENT_BOTH),
            (true, false) => stroke(1.8, COLOR_ACCENT_A),
            (false, true) => stroke(1.8, COLOR_ACCENT_B),
            (false, false) => {
                if card_resp.hovered() {
                    stroke(1.0, COLOR_BORDER_ACTIVE)
                } else {
                    stroke(1.0, COLOR_BORDER_SOFT)
                }
            }
        };
        p.rect_stroke(
            card_rect,
            RADIUS_CONTAINER,
            border_stroke,
            StrokeKind::Inside,
        );
    }

    let dim_line = item
        .dimensions
        .map(|(w, h)| format!("{}x{} px  ·  ", w, h))
        .unwrap_or_default();
    let tip = t.thumb_tooltip(
        &item.name,
        &item.folder_name,
        &dim_line,
        &format_file_size(item.file_size),
    );
    card_resp.on_hover_text(tip);

    action
}

pub(crate) fn draw_slot_status(
    ui: &mut egui::Ui,
    label: &str,
    color: Color32,
    state: &SlotState,
    show_meta: bool,
    max_name_chars: usize,
    t: &Strings,
) {
    let (dot_rect, _) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::hover());
    ui.painter()
        .rect_filled(dot_rect, RADIUS_BADGE, color);
    ui.painter().text(
        dot_rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(10.0),
        Color32::from_rgb(16, 16, 18),
    );

    if let Some(err) = &state.error {
        let msg = err.message(t);
        ui.label(
            egui::RichText::new(truncate_str(&msg, max_name_chars))
                .size(11.0)
                .color(Color32::from_rgb(248, 113, 113)),
        )
        .on_hover_text(msg);
    } else if let Some(img) = &state.loaded {
        let info = if show_meta {
            format!(
                "{} ({}x{}, {})",
                truncate_str(&img.name, max_name_chars),
                img.original_size.0,
                img.original_size.1,
                format_file_size(img.file_size)
            )
        } else {
            truncate_str(&img.name, max_name_chars)
        };
        ui.label(
            egui::RichText::new(info)
                .size(11.0)
                .color(COLOR_TEXT_SECONDARY),
        )
        .on_hover_text(format!(
            "{}\n{}x{} px · {}",
            img.path.display(),
            img.original_size.0,
            img.original_size.1,
            format_file_size(img.file_size)
        ));
    } else if state.loading {
        ui.label(
            egui::RichText::new(t.status_loading)
                .size(11.0)
                .color(COLOR_TEXT_MUTED),
        );
    } else {
        ui.label(
            egui::RichText::new(t.status_empty)
                .size(11.0)
                .color(COLOR_TEXT_MUTED),
        );
    }
}

pub(crate) fn truncate_str(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    if max_chars <= 3 {
        return s.chars().take(max_chars).collect();
    }
    let mut out: String = s.chars().take(max_chars - 3).collect();
    out.push_str("...");
    out
}

pub(crate) fn load_small_app_icon_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    const ICON_PNG: &[u8] = include_bytes!("../assets/icon_256.png");
    let img = image::load_from_memory_with_format(ICON_PNG, image::ImageFormat::Png).ok()?;
    let small = img.resize_exact(32, 32, image::imageops::FilterType::Lanczos3).to_rgba8();
    let (w, h) = small.dimensions();
    let color_image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], small.as_raw());
    Some(ctx.load_texture("app_icon_menu", color_image, TextureOptions::LINEAR))
}
