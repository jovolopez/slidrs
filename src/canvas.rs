use crate::app::{ComparatorApp, SlotState, SplitAxis};
use crate::theme::*;
use crate::widgets::truncate_str;
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
    TextureHandle, Vec2, pos2, vec2,
};

impl ComparatorApp {
    pub(crate) fn ui_comparison_canvas(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(COLOR_BG_CANVAS))
            .show(ctx, |ui| {
                let has_any = self.slot_a.loaded.is_some()
                    || self.slot_b.loaded.is_some()
                    || self.slot_a.loading
                    || self.slot_b.loading;

                if !has_any {
                    return;
                }

                let canvas_rect = ui.available_rect_before_wrap();
                let response = ui.allocate_rect(canvas_rect, Sense::click_and_drag());

                let ref_aspect = self
                    .slot_a
                    .loaded
                    .as_ref()
                    .or(self.slot_b.loaded.as_ref())
                    .map(|img| {
                        let sz = img.texture.size_vec2();
                        if sz.y > 0.0 { sz.x / sz.y } else { 1.0 }
                    })
                    .unwrap_or(16.0 / 9.0);

                let pad = if self.auto_hide_bars { 4.0 } else { 16.0 };
                let padded = canvas_rect.shrink(pad);
                let base_rect = fit_aspect_rect(padded, ref_aspect);

                // Smooth scroll-wheel zoom centered on cursor
                if response.hovered() {
                    let scroll_delta = ui.input(|i| i.smooth_scroll_delta.y);
                    if scroll_delta.abs() > 0.01 {
                        let old_zoom = self.zoom;
                        let factor = (scroll_delta * 0.0025).exp();
                        let new_zoom = (old_zoom * factor).clamp(0.25, 16.0);
                        if let Some(mouse_pos) = ui.input(|i| i.pointer.hover_pos()) {
                            let rel = mouse_pos - (canvas_rect.center() + self.pan);
                            let ratio = new_zoom / old_zoom;
                            self.pan += rel * (1.0 - ratio);
                        }
                        self.zoom = new_zoom;
                        if (self.zoom - 1.0).abs() < 0.03 && self.zoom < 1.0 {
                            self.zoom = 1.0;
                            self.pan = Vec2::ZERO;
                        }
                    }
                }

                let frame_size = base_rect.size() * self.zoom;
                let frame_center = canvas_rect.center() + self.pan;
                let frame_rect = Rect::from_center_size(frame_center, frame_size);

                let visible_frame = frame_rect.intersect(canvas_rect);
                let slider_bounds = if visible_frame.width() > 20.0 && visible_frame.height() > 20.0
                {
                    visible_frame
                } else {
                    canvas_rect.shrink(16.0)
                };

                let split_coord = match self.split_axis {
                    SplitAxis::HorizontalSwipe => {
                        slider_bounds.min.x + slider_bounds.width() * self.split_ratio
                    }
                    SplitAxis::VerticalSwipe => {
                        slider_bounds.min.y + slider_bounds.height() * self.split_ratio
                    }
                };

                let handle_center = match self.split_axis {
                    SplitAxis::HorizontalSwipe => pos2(split_coord, slider_bounds.center().y),
                    SplitAxis::VerticalSwipe => pos2(slider_bounds.center().x, split_coord),
                };

                let pointer_pos = ui.input(|i| i.pointer.interact_pos());
                let hover_pos = response.hover_pos();

                let axis = self.split_axis;
                let is_near_divider = |p: Pos2| -> bool {
                    let near_handle = p.distance(handle_center) <= 24.0;
                    let near_line = match axis {
                        SplitAxis::HorizontalSwipe => {
                            (p.x - split_coord).abs() <= 14.0
                                && p.y >= slider_bounds.min.y - 10.0
                                && p.y <= slider_bounds.max.y + 10.0
                        }
                        SplitAxis::VerticalSwipe => {
                            (p.y - split_coord).abs() <= 14.0
                                && p.x >= slider_bounds.min.x - 10.0
                                && p.x <= slider_bounds.max.x + 10.0
                        }
                    };
                    near_handle || near_line
                };

                // Double-click resets slider (if on divider) or view zoom/pan (elsewhere)
                if response.double_clicked() {
                    if let Some(p) = pointer_pos {
                        if is_near_divider(p) {
                            self.split_ratio = 0.5;
                        } else {
                            self.reset_view();
                        }
                    }
                }

                let primary_down = ui.input(|i| i.pointer.primary_down());
                let secondary_or_middle_down =
                    ui.input(|i| i.pointer.secondary_down() || i.pointer.middle_down());

                if response.drag_started_by(egui::PointerButton::Primary) {
                    if let Some(p) = pointer_pos {
                        if is_near_divider(p) || self.zoom <= 1.02 {
                            self.dragging_slider = true;
                        }
                    }
                }

                if response.clicked_by(egui::PointerButton::Primary) && self.zoom <= 1.02 {
                    if let Some(p) = pointer_pos {
                        self.update_split_from_pos(p, slider_bounds);
                    }
                }

                if !primary_down {
                    self.dragging_slider = false;
                }

                if self.dragging_slider {
                    if let Some(p) = pointer_pos {
                        self.update_split_from_pos(p, slider_bounds);
                    }
                } else if response.dragged_by(egui::PointerButton::Secondary)
                    || response.dragged_by(egui::PointerButton::Middle)
                    || (response.dragged_by(egui::PointerButton::Primary) && self.zoom > 1.02)
                {
                    self.pan += response.drag_delta();
                }

                if self.dragging_slider || hover_pos.is_some_and(is_near_divider) {
                    let icon = match self.split_axis {
                        SplitAxis::HorizontalSwipe => CursorIcon::ResizeHorizontal,
                        SplitAxis::VerticalSwipe => CursorIcon::ResizeVertical,
                    };
                    ctx.set_cursor_icon(icon);
                } else if secondary_or_middle_down
                    || (response.dragged_by(egui::PointerButton::Primary) && self.zoom > 1.02)
                {
                    ctx.set_cursor_icon(CursorIcon::Grabbing);
                } else if response.hovered() && self.zoom > 1.02 {
                    ctx.set_cursor_icon(CursorIcon::Grab);
                }

                // Recompute split_coord after pointer update for 0-frame lag
                let split_coord = match self.split_axis {
                    SplitAxis::HorizontalSwipe => {
                        slider_bounds.min.x + slider_bounds.width() * self.split_ratio
                    }
                    SplitAxis::VerticalSwipe => {
                        slider_bounds.min.y + slider_bounds.height() * self.split_ratio
                    }
                };
                let handle_center = match self.split_axis {
                    SplitAxis::HorizontalSwipe => pos2(split_coord, slider_bounds.center().y),
                    SplitAxis::VerticalSwipe => pos2(slider_bounds.center().x, split_coord),
                };

                let painter = ui.painter_at(canvas_rect);

                let bg_frame = frame_rect.intersect(canvas_rect);
                if bg_frame.is_positive() {
                    draw_checkerboard(&painter, bg_frame, 12.0);
                }

                let (clip_a, clip_b) = match self.split_axis {
                    SplitAxis::HorizontalSwipe => (
                        Rect::from_min_max(canvas_rect.min, pos2(split_coord, canvas_rect.max.y)),
                        Rect::from_min_max(pos2(split_coord, canvas_rect.min.y), canvas_rect.max),
                    ),
                    SplitAxis::VerticalSwipe => (
                        Rect::from_min_max(canvas_rect.min, pos2(canvas_rect.max.x, split_coord)),
                        Rect::from_min_max(pos2(canvas_rect.min.x, split_coord), canvas_rect.max),
                    ),
                };

                // Image A
                if let Some(img_a) = &self.slot_a.loaded {
                    let sz = img_a.texture.size_vec2();
                    let aspect = if sz.y > 0.0 { sz.x / sz.y } else { 1.0 };
                    let rect_a = fit_aspect_rect(frame_rect, aspect);
                    draw_uv_clipped_image(&painter, &img_a.texture, rect_a, clip_a);
                } else {
                    let msg = self.slot_a.error.as_deref().unwrap_or("Sin imagen A");
                    draw_missing_side_hint(
                        &painter,
                        frame_rect.intersect(clip_a),
                        msg,
                        COLOR_ACCENT_A,
                    );
                }

                // Image B
                if let Some(img_b) = &self.slot_b.loaded {
                    let sz = img_b.texture.size_vec2();
                    let aspect = if sz.y > 0.0 { sz.x / sz.y } else { 1.0 };
                    let rect_b = fit_aspect_rect(frame_rect, aspect);
                    draw_uv_clipped_image(&painter, &img_b.texture, rect_b, clip_b);
                } else {
                    let msg = self.slot_b.error.as_deref().unwrap_or("Sin imagen B");
                    draw_missing_side_hint(
                        &painter,
                        frame_rect.intersect(clip_b),
                        msg,
                        COLOR_ACCENT_B,
                    );
                }

                painter.rect_stroke(
                    frame_rect,
                    CornerRadius::ZERO,
                    stroke(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
                    StrokeKind::Outside,
                );

                let hovered_slider =
                    self.dragging_slider || hover_pos.is_some_and(is_near_divider);
                draw_slider_divider(
                    &painter,
                    self.split_axis,
                    slider_bounds,
                    split_coord,
                    handle_center,
                    hovered_slider,
                    self.dragging_slider,
                );

                if self.show_labels {
                    draw_corner_labels(
                        &painter,
                        canvas_rect,
                        self.split_axis,
                        &self.slot_a,
                        &self.slot_b,
                    );
                }

                if self.slot_a.loading || self.slot_b.loading {
                    let pill = Rect::from_center_size(
                        pos2(canvas_rect.center().x, canvas_rect.min.y + 28.0),
                        vec2(138.0, 26.0),
                    );
                    painter.rect_filled(
                        pill,
                        RADIUS_CONTAINER,
                        Color32::from_rgba_unmultiplied(15, 17, 23, 224),
                    );
                    painter.rect_stroke(
                        pill,
                        RADIUS_CONTAINER,
                        stroke(1.0, COLOR_BORDER),
                        StrokeKind::Inside,
                    );
                    painter.text(
                        pill.center(),
                        egui::Align2::CENTER_CENTER,
                        "Cargando imagen...",
                        FontId::proportional(11.5),
                        Color32::WHITE,
                    );
                }
            });
    }

    fn update_split_from_pos(&mut self, pos: Pos2, bounds: Rect) {
        self.split_ratio = match self.split_axis {
            SplitAxis::HorizontalSwipe => {
                ((pos.x - bounds.min.x) / bounds.width().max(1.0)).clamp(0.0, 1.0)
            }
            SplitAxis::VerticalSwipe => {
                ((pos.y - bounds.min.y) / bounds.height().max(1.0)).clamp(0.0, 1.0)
            }
        };
    }
}

fn draw_uv_clipped_image(
    painter: &egui::Painter,
    texture: &TextureHandle,
    img_rect: Rect,
    clip_rect: Rect,
) {
    let draw_rect = img_rect.intersect(clip_rect);
    if !draw_rect.is_positive() || img_rect.width() <= 0.0 || img_rect.height() <= 0.0 {
        return;
    }

    let u0 = (draw_rect.min.x - img_rect.min.x) / img_rect.width();
    let u1 = (draw_rect.max.x - img_rect.min.x) / img_rect.width();
    let v0 = (draw_rect.min.y - img_rect.min.y) / img_rect.height();
    let v1 = (draw_rect.max.y - img_rect.min.y) / img_rect.height();

    painter.image(
        texture.id(),
        draw_rect,
        Rect::from_min_max(pos2(u0, v0), pos2(u1, v1)),
        Color32::WHITE,
    );
}

fn draw_missing_side_hint(painter: &egui::Painter, rect: Rect, text: &str, accent: Color32) {
    if rect.width() < 80.0 || rect.height() < 40.0 {
        return;
    }
    painter.rect_filled(
        rect,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(16, 16, 18, 210),
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        FontId::proportional(13.5),
        accent,
    );
}

fn draw_checkerboard(painter: &egui::Painter, rect: Rect, cell: f32) {
    let c1 = Color32::from_rgb(22, 22, 24);
    let c2 = Color32::from_rgb(30, 30, 33);
    painter.rect_filled(rect, CornerRadius::ZERO, c1);

    let cols = (rect.width() / cell).ceil() as i32;
    let rows = (rect.height() / cell).ceil() as i32;
    if cols * rows > 12_000 {
        return;
    }

    let mut y = rect.min.y;
    let mut row = 0;
    while y < rect.max.y {
        let h = (rect.max.y - y).min(cell);
        let mut x = rect.min.x;
        let mut col = 0;
        while x < rect.max.x {
            if (row + col) % 2 == 1 {
                let w = (rect.max.x - x).min(cell);
                painter.rect_filled(
                    Rect::from_min_size(pos2(x, y), vec2(w, h)),
                    CornerRadius::ZERO,
                    c2,
                );
            }
            x += cell;
            col += 1;
        }
        y += cell;
        row += 1;
    }
}

fn draw_slider_divider(
    painter: &egui::Painter,
    axis: SplitAxis,
    bounds: Rect,
    split_coord: f32,
    handle_center: Pos2,
    hovered: bool,
    dragging: bool,
) {
    let radius = if dragging {
        13.0
    } else if hovered {
        12.4
    } else {
        11.5
    };

    // Split divider line cleanly around the translucent handle so it never cuts across the center
    let line_shadow = stroke(2.0, Color32::from_rgba_unmultiplied(0, 0, 0, 75));
    let line_fg = stroke(
        if dragging || hovered { 1.4 } else { 1.0 },
        Color32::from_rgba_unmultiplied(255, 255, 255, 230),
    );
    match axis {
        SplitAxis::HorizontalSwipe => {
            if handle_center.y - radius > bounds.min.y {
                let seg = [
                    pos2(split_coord, bounds.min.y),
                    pos2(split_coord, handle_center.y - radius),
                ];
                painter.line_segment(seg, line_shadow);
                painter.line_segment(seg, line_fg);
            }
            if handle_center.y + radius < bounds.max.y {
                let seg = [
                    pos2(split_coord, handle_center.y + radius),
                    pos2(split_coord, bounds.max.y),
                ];
                painter.line_segment(seg, line_shadow);
                painter.line_segment(seg, line_fg);
            }
        }
        SplitAxis::VerticalSwipe => {
            if handle_center.x - radius > bounds.min.x {
                let seg = [
                    pos2(bounds.min.x, split_coord),
                    pos2(handle_center.x - radius, split_coord),
                ];
                painter.line_segment(seg, line_shadow);
                painter.line_segment(seg, line_fg);
            }
            if handle_center.x + radius < bounds.max.x {
                let seg = [
                    pos2(handle_center.x + radius, split_coord),
                    pos2(bounds.max.x, split_coord),
                ];
                painter.line_segment(seg, line_shadow);
                painter.line_segment(seg, line_fg);
            }
        }
    }

    // Subtle dark outer halo ring (no opaque disc behind the circle so translucency stays clear)
    painter.circle_stroke(
        handle_center,
        radius + 0.8,
        stroke(1.8, Color32::from_rgba_unmultiplied(0, 0, 0, 65)),
    );

    // Translucent frosted dark glass fill
    let fill = if dragging {
        Color32::from_rgba_unmultiplied(24, 24, 27, 145)
    } else if hovered {
        Color32::from_rgba_unmultiplied(20, 20, 23, 120)
    } else {
        Color32::from_rgba_unmultiplied(18, 18, 20, 90)
    };
    painter.circle_filled(handle_center, radius, fill);
    painter.circle_stroke(
        handle_center,
        radius,
        stroke(
            if dragging || hovered { 1.4 } else { 1.15 },
            Color32::from_rgba_unmultiplied(255, 255, 255, 225),
        ),
    );

    let arrow_col = Color32::from_rgba_unmultiplied(255, 255, 255, 235);
    match axis {
        SplitAxis::HorizontalSwipe => {
            let l_tip = handle_center + vec2(-5.8, 0.0);
            let l_top = handle_center + vec2(-2.0, -3.0);
            let l_bot = handle_center + vec2(-2.0, 3.0);
            painter.add(Shape::convex_polygon(
                vec![l_tip, l_top, l_bot],
                arrow_col,
                Stroke::NONE,
            ));

            let r_tip = handle_center + vec2(5.8, 0.0);
            let r_top = handle_center + vec2(2.0, -3.0);
            let r_bot = handle_center + vec2(2.0, 3.0);
            painter.add(Shape::convex_polygon(
                vec![r_tip, r_top, r_bot],
                arrow_col,
                Stroke::NONE,
            ));
        }
        SplitAxis::VerticalSwipe => {
            let u_tip = handle_center + vec2(0.0, -5.8);
            let u_l = handle_center + vec2(-3.0, -2.0);
            let u_r = handle_center + vec2(3.0, -2.0);
            painter.add(Shape::convex_polygon(
                vec![u_tip, u_l, u_r],
                arrow_col,
                Stroke::NONE,
            ));

            let d_tip = handle_center + vec2(0.0, 5.8);
            let d_l = handle_center + vec2(-3.0, 2.0);
            let d_r = handle_center + vec2(3.0, 2.0);
            painter.add(Shape::convex_polygon(
                vec![d_tip, d_l, d_r],
                arrow_col,
                Stroke::NONE,
            ));
        }
    }
}

fn draw_corner_labels(
    painter: &egui::Painter,
    canvas_rect: Rect,
    axis: SplitAxis,
    slot_a: &SlotState,
    slot_b: &SlotState,
) {
    let margin = 12.0;

    if let Some(img_a) = &slot_a.loaded {
        let text = format!(
            "A  {}  ·  {}x{}",
            truncate_str(&img_a.name, 26),
            img_a.original_size.0,
            img_a.original_size.1
        );
        draw_floating_pill(
            painter,
            pos2(canvas_rect.min.x + margin, canvas_rect.min.y + margin),
            egui::Align2::LEFT_TOP,
            &text,
            COLOR_ACCENT_A,
        );
    }

    if let Some(img_b) = &slot_b.loaded {
        let text = format!(
            "B  {}  ·  {}x{}",
            truncate_str(&img_b.name, 26),
            img_b.original_size.0,
            img_b.original_size.1
        );
        match axis {
            SplitAxis::HorizontalSwipe => {
                draw_floating_pill(
                    painter,
                    pos2(canvas_rect.max.x - margin, canvas_rect.min.y + margin),
                    egui::Align2::RIGHT_TOP,
                    &text,
                    COLOR_ACCENT_B,
                );
            }
            SplitAxis::VerticalSwipe => {
                draw_floating_pill(
                    painter,
                    pos2(canvas_rect.min.x + margin, canvas_rect.max.y - margin),
                    egui::Align2::LEFT_BOTTOM,
                    &text,
                    COLOR_ACCENT_B,
                );
            }
        }
    }
}

fn draw_floating_pill(
    painter: &egui::Painter,
    anchor: Pos2,
    align: egui::Align2,
    text: &str,
    accent: Color32,
) {
    let font = FontId::proportional(11.5);
    let galley = painter.layout_no_wrap(text.to_string(), font, COLOR_TEXT_PRIMARY);
    let pad_x = 10.0;
    let pad_y = 5.0;
    let dot_space = 10.0;
    let size = vec2(
        galley.size().x + pad_x * 2.0 + dot_space,
        galley.size().y + pad_y * 2.0,
    );
    let rect = align.anchor_size(anchor, size);

    painter.rect_filled(
        rect,
        RADIUS_CONTAINER,
        Color32::from_rgba_unmultiplied(16, 16, 18, 210),
    );
    painter.rect_stroke(
        rect,
        RADIUS_CONTAINER,
        stroke(
            1.0,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 140),
        ),
        StrokeKind::Inside,
    );

    painter.circle_filled(
        pos2(rect.min.x + pad_x + 2.0, rect.center().y),
        3.3,
        accent,
    );
    painter.galley(
        pos2(rect.min.x + pad_x + dot_space, rect.min.y + pad_y),
        galley,
        COLOR_TEXT_PRIMARY,
    );
}

pub(crate) fn fit_aspect_rect(bounds: Rect, aspect: f32) -> Rect {
    if bounds.width() <= 0.0 || bounds.height() <= 0.0 || aspect <= 0.0 {
        return bounds;
    }
    let bounds_aspect = bounds.width() / bounds.height();
    let size = if bounds_aspect > aspect {
        vec2(bounds.height() * aspect, bounds.height())
    } else {
        vec2(bounds.width(), bounds.width() / aspect)
    };
    Rect::from_center_size(bounds.center(), size)
}
