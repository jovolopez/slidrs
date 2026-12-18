use crate::app::{CanvasDragMode, SlidrsApp, SlotState, SplitAxis};
use crate::icons;
use crate::theme::*;
use crate::widgets::truncate_str;
use rune::tok::motion;
use rune::{Color, Cursor, Cx, Drag, El, ImageFilter, Phase, PointerButton, el, icon, row, text};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Rect2D {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
}

impl Rect2D {
    pub(crate) fn from_min_max(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self {
            x: x0,
            y: y0,
            w: (x1 - x0).max(0.0),
            h: (y1 - y0).max(0.0),
        }
    }

    pub(crate) fn from_center_size(cx: f32, cy: f32, w: f32, h: f32) -> Self {
        Self {
            x: cx - w * 0.5,
            y: cy - h * 0.5,
            w: w.max(0.0),
            h: h.max(0.0),
        }
    }

    pub(crate) fn max_x(self) -> f32 {
        self.x + self.w
    }

    pub(crate) fn max_y(self) -> f32 {
        self.y + self.h
    }

    pub(crate) fn center_x(self) -> f32 {
        self.x + self.w * 0.5
    }

    pub(crate) fn center_y(self) -> f32 {
        self.y + self.h * 0.5
    }

    pub(crate) fn shrink(self, amount: f32) -> Self {
        Self {
            x: self.x + amount,
            y: self.y + amount,
            w: (self.w - amount * 2.0).max(0.0),
            h: (self.h - amount * 2.0).max(0.0),
        }
    }

    pub(crate) fn intersect(self, other: Self) -> Self {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = self.max_x().min(other.max_x());
        let y1 = self.max_y().min(other.max_y());
        Self::from_min_max(x0, y0, x1, y1)
    }

    pub(crate) fn is_positive(self) -> bool {
        self.w > 0.5 && self.h > 0.5
    }
}

pub(crate) fn fit_aspect_rect(bounds: Rect2D, aspect: f32) -> Rect2D {
    if bounds.w <= 0.0 || bounds.h <= 0.0 || aspect <= 0.0 {
        return bounds;
    }
    let bounds_aspect = bounds.w / bounds.h;
    let (w, h) = if bounds_aspect > aspect {
        (bounds.h * aspect, bounds.h)
    } else {
        (bounds.w, bounds.w / aspect)
    };
    Rect2D::from_center_size(bounds.center_x(), bounds.center_y(), w, h)
}

struct CanvasGeometry {
    canvas_rect: Rect2D,
    frame_rect: Rect2D,
    slider_bounds: Rect2D,
    split_coord: f32,
    handle_center: [f32; 2],
}

impl SlidrsApp {
    fn compute_canvas_geometry(&self, cw: f32, ch: f32) -> CanvasGeometry {
        let canvas_rect = Rect2D {
            x: 0.0,
            y: 0.0,
            w: cw.max(1.0),
            h: ch.max(1.0),
        };
        let ref_aspect = self
            .slot_a
            .loaded
            .as_ref()
            .or(self.slot_b.loaded.as_ref())
            .map(|img| {
                let (w, h) = img.pixels.size();
                if h > 0 { w as f32 / h as f32 } else { 1.0 }
            })
            .unwrap_or(16.0 / 9.0);

        let pad = if self.auto_hide_bars { 6.0 } else { 16.0 };
        let padded = canvas_rect.shrink(pad);
        let base_rect = fit_aspect_rect(padded, ref_aspect);

        let frame_w = base_rect.w * self.zoom;
        let frame_h = base_rect.h * self.zoom;
        let frame_cx = canvas_rect.center_x() + self.pan[0];
        let frame_cy = canvas_rect.center_y() + self.pan[1];
        let frame_rect = Rect2D::from_center_size(frame_cx, frame_cy, frame_w, frame_h);

        let visible_frame = frame_rect.intersect(canvas_rect);
        let slider_bounds = if visible_frame.w > 20.0 && visible_frame.h > 20.0 {
            visible_frame
        } else {
            canvas_rect.shrink(16.0)
        };

        let split_coord = match self.split_axis {
            SplitAxis::HorizontalSwipe => (slider_bounds.x + slider_bounds.w * self.split_ratio).round(),
            SplitAxis::VerticalSwipe => (slider_bounds.y + slider_bounds.h * self.split_ratio).round(),
        };
        let handle_center = match self.split_axis {
            SplitAxis::HorizontalSwipe => [split_coord, slider_bounds.center_y().round()],
            SplitAxis::VerticalSwipe => [slider_bounds.center_x().round(), split_coord],
        };

        CanvasGeometry {
            canvas_rect,
            frame_rect,
            slider_bounds,
            split_coord,
            handle_center,
        }
    }

    fn is_near_divider_in(&self, x: f32, y: f32, geom: &CanvasGeometry) -> bool {
        let dx = x - geom.handle_center[0];
        let dy = y - geom.handle_center[1];
        let near_handle = (dx * dx + dy * dy).sqrt() <= 24.0;
        let near_line = match self.split_axis {
            SplitAxis::HorizontalSwipe => {
                (x - geom.split_coord).abs() <= 14.0
                    && y >= geom.slider_bounds.y - 10.0
                    && y <= geom.slider_bounds.max_y() + 10.0
            }
            SplitAxis::VerticalSwipe => {
                (y - geom.split_coord).abs() <= 14.0
                    && x >= geom.slider_bounds.x - 10.0
                    && x <= geom.slider_bounds.max_x() + 10.0
            }
        };
        near_handle || near_line
    }

    fn update_split_from_xy(&mut self, x: f32, y: f32, bounds: Rect2D) {
        self.split_ratio = match self.split_axis {
            SplitAxis::HorizontalSwipe => ((x - bounds.x) / bounds.w.max(1.0)).clamp(0.0, 1.0),
            SplitAxis::VerticalSwipe => ((y - bounds.y) / bounds.h.max(1.0)).clamp(0.0, 1.0),
        };
    }

    pub(crate) fn ui_comparison_canvas(&self, cx: &mut Cx<SlidrsApp>) -> El {
        let has_any = self.slot_a.loaded.is_some()
            || self.slot_b.loaded.is_some()
            || self.slot_a.loading
            || self.slot_b.loading;

        // Derive exact current-frame canvas size directly from window size so rapid resizes
        // never lag 1 frame behind via previous-frame `cx.layout_size(...)`.
        let (win_w, win_h) = cx.window_size();
        let cw = (win_w - self.effective_sidebar_width(win_w)).max(1.0);
        let ch = if self.auto_hide_bars {
            win_h.max(1.0)
        } else {
            (win_h - TOP_BAR_HEIGHT - STATUS_BAR_HEIGHT).max(1.0)
        };

        if !has_any {
            return el()
                .key("comparison-canvas")
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .w_full()
                .h_full()
                .fill(color_bg_canvas())
                .on_layout(|s: &mut SlidrsApp, rect| {
                    s.canvas_size = [rect[2], rect[3]];
                });
        }

        let geom = self.compute_canvas_geometry(cw, ch);
        let CanvasGeometry {
            canvas_rect,
            frame_rect,
            slider_bounds,
            split_coord,
            handle_center,
        } = geom;

        let cursor = if self.dragging_slider() || self.canvas_hover_divider {
            match self.split_axis {
                SplitAxis::HorizontalSwipe => Cursor::ResizeEw,
                SplitAxis::VerticalSwipe => Cursor::ResizeNs,
            }
        } else if self.canvas_drag_mode == CanvasDragMode::Pan {
            Cursor::Grabbing
        } else if self.zoom > 1.02 {
            Cursor::Grab
        } else {
            Cursor::Default
        };

        let mut root = el()
            .key("comparison-canvas")
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .w_full()
            .h_full()
            .fill(color_bg_canvas())
            .clip_soft(0.0)
            .cursor(cursor)
            .pointer_buttons([PointerButton::Secondary, PointerButton::Middle])
            .on_layout(|s: &mut SlidrsApp, rect| {
                s.canvas_size = [rect[2], rect[3]];
            })
            .on_hover_change(|s: &mut SlidrsApp, hovered, tx| {
                if !hovered && s.canvas_hover_divider {
                    s.canvas_hover_divider = false;
                } else {
                    tx.live_only();
                }
            })
            .on_pointer_move_local(|s: &mut SlidrsApp, ev, tx| {
                let geom = s.compute_canvas_geometry(s.canvas_size[0], s.canvas_size[1]);
                let near = s.is_near_divider_in(ev.x, ev.y, &geom);
                if near != s.canvas_hover_divider {
                    s.canvas_hover_divider = near;
                } else {
                    tx.live_only();
                }
            })
            .on_wheel(|s: &mut SlidrsApp, ev, _| {
                let delta = ev.unrouted_dy.unwrap_or(ev.dy);
                if delta.abs() <= 0.01 {
                    return false;
                }
                let old_zoom = s.zoom;
                let factor = (delta * 0.0025).exp();
                let new_zoom = (old_zoom * factor).clamp(0.25, 16.0);
                let cx = s.canvas_size[0] * 0.5 + s.pan[0];
                let cy = s.canvas_size[1] * 0.5 + s.pan[1];
                let rel_x = ev.x - cx;
                let rel_y = ev.y - cy;
                let ratio = new_zoom / old_zoom;
                s.pan[0] += rel_x * (1.0 - ratio);
                s.pan[1] += rel_y * (1.0 - ratio);
                s.zoom = new_zoom;
                if (s.zoom - 1.0).abs() < 0.03 && s.zoom < 1.0 {
                    s.reset_view();
                }
                true
            })
            .on_drag(|s: &mut SlidrsApp, d: &mut Drag, tx| {
                let geom = s.compute_canvas_geometry(d.w.max(1.0), d.h.max(1.0));
                match d.phase {
                    Phase::Down => {
                        let btn = tx.button();
                        if d.clicks >= 2 && btn == PointerButton::Primary {
                            if s.is_near_divider_in(d.x, d.y, &geom) {
                                s.split_ratio = 0.5;
                            } else {
                                s.reset_view();
                            }
                            s.canvas_drag_mode = CanvasDragMode::None;
                            return;
                        }
                        if btn == PointerButton::Primary {
                            if s.is_near_divider_in(d.x, d.y, &geom) || s.zoom <= 1.02 {
                                s.canvas_drag_mode = CanvasDragMode::Slider;
                                s.update_split_from_xy(d.x, d.y, geom.slider_bounds);
                            } else {
                                s.canvas_drag_mode = CanvasDragMode::Pan;
                                s.drag_pan_start = s.pan;
                            }
                        } else {
                            s.canvas_drag_mode = CanvasDragMode::Pan;
                            s.drag_pan_start = s.pan;
                        }
                    }
                    Phase::Move => match s.canvas_drag_mode {
                        CanvasDragMode::Slider => {
                            s.update_split_from_xy(d.x, d.y, geom.slider_bounds);
                        }
                        CanvasDragMode::Pan => {
                            s.pan = [s.drag_pan_start[0] + d.dx, s.drag_pan_start[1] + d.dy];
                        }
                        CanvasDragMode::None => {}
                    },
                    Phase::Up => {
                        s.canvas_drag_mode = CanvasDragMode::None;
                    }
                }
            });

        // Tiled checkerboard behind the visible image frame
        let bg_frame = frame_rect.intersect(canvas_rect);
        if bg_frame.is_positive() {
            root = root.child(
                el()
                    .key("canvas-checkerboard")
                    .absolute(bg_frame.x, bg_frame.y)
                    .size(bg_frame.w, bg_frame.h)
                    .pixels_tile(&self.checker_pixels, [24.0, 24.0])
                    .image_filter(ImageFilter::Nearest),
            );
        }

        let (clip_a, clip_b) = match self.split_axis {
            SplitAxis::HorizontalSwipe => (
                Rect2D::from_min_max(0.0, 0.0, split_coord, canvas_rect.h),
                Rect2D::from_min_max(split_coord, 0.0, canvas_rect.w, canvas_rect.h),
            ),
            SplitAxis::VerticalSwipe => (
                Rect2D::from_min_max(0.0, 0.0, canvas_rect.w, split_coord),
                Rect2D::from_min_max(0.0, split_coord, canvas_rect.w, canvas_rect.h),
            ),
        };

        let t = self.strings();
        let img_filter = if self.zoom >= 4.0 {
            ImageFilter::Nearest
        } else {
            ImageFilter::Linear
        };

        // Clipped sides A & B
        if clip_a.is_positive() {
            root = root.child(build_clipped_side(
                SideSpec {
                    clip_key: "canvas-clip-a",
                    img_key: "canvas-img-a",
                    missing_key: "missing-a",
                    clip: clip_a,
                    frame_rect,
                    img_filter,
                    empty_msg: t.canvas_no_image_a,
                    accent: color_accent_a(),
                },
                &self.slot_a,
                t,
            ));
        }

        if clip_b.is_positive() {
            root = root.child(build_clipped_side(
                SideSpec {
                    clip_key: "canvas-clip-b",
                    img_key: "canvas-img-b",
                    missing_key: "missing-b",
                    clip: clip_b,
                    frame_rect,
                    img_filter,
                    empty_msg: t.canvas_no_image_b,
                    accent: color_accent_b(),
                },
                &self.slot_b,
                t,
            ));
        }

        // Subtle outer hairline framing the image bounds
        root = root.child(
            el()
                .key("canvas-frame-outline")
                .absolute(frame_rect.x, frame_rect.y)
                .size(frame_rect.w, frame_rect.h)
                .border(1.0, rgba(255, 255, 255, 24)),
        );

        // Split divider line + frosted glass handle with SVG arrows
        let hovered_slider = self.dragging_slider() || self.canvas_hover_divider;
        root = root.child(build_slider_divider(
            self.split_axis,
            slider_bounds,
            split_coord,
            handle_center,
            hovered_slider,
            self.dragging_slider(),
        ));

        // Optional floating corner labels A / B
        if self.show_labels {
            let top_offset = if self.auto_hide_bars && self.top_bar_revealed {
                TOP_BAR_HEIGHT + 12.0
            } else {
                12.0
            };
            let bottom_offset = if self.auto_hide_bars && self.bottom_bar_revealed {
                STATUS_BAR_HEIGHT + 12.0
            } else {
                12.0
            };
            root = add_corner_labels(
                root,
                self.split_axis,
                &self.slot_a,
                &self.slot_b,
                top_offset,
                bottom_offset,
            );
        }

        // Loading pill
        if self.slot_a.loading || self.slot_b.loading {
            root = root.child(
                row()
                    .key("canvas-loading-wrap")
                    .pin(Some(0.0), Some(16.0), Some(0.0), None)
                    .justify_center()
                    .child(
                        el()
                            .h(26.0)
                            .px(14.0)
                            .radius(RADIUS_CONTAINER)
                            .fill(rgba(15, 17, 23, 224))
                            .border(1.0, color_border())
                            .center()
                            .child(centered_text(
                                text(t.canvas_loading_image),
                                font_medium(11.5),
                                Color::WHITE,
                            )),
                    ),
            );
        }

        root
    }
}

struct SideSpec<'a> {
    clip_key: &'static str,
    img_key: &'static str,
    missing_key: &'static str,
    clip: Rect2D,
    frame_rect: Rect2D,
    img_filter: ImageFilter,
    empty_msg: &'a str,
    accent: Color,
}

fn build_clipped_side(spec: SideSpec<'_>, slot: &SlotState, t: &crate::i18n::Strings) -> El {
    let SideSpec {
        clip_key,
        img_key,
        missing_key,
        clip,
        frame_rect,
        img_filter,
        empty_msg,
        accent,
    } = spec;
    let mut side = el()
        .key(clip_key)
        .absolute(clip.x, clip.y)
        .size(clip.w, clip.h)
        .clip_soft(0.0);

    if let Some(img) = &slot.loaded {
        let (w, h) = img.pixels.size();
        let aspect = if h > 0 { w as f32 / h as f32 } else { 1.0 };
        let rect = fit_aspect_rect(frame_rect, aspect);
        side = side.child(
            el()
                .key(img_key)
                .absolute(rect.x - clip.x, rect.y - clip.y)
                .size(rect.w, rect.h)
                .pixels(&img.pixels)
                .image_filter(img_filter),
        );
    } else {
        let hint_rect = frame_rect.intersect(clip);
        if hint_rect.w >= 80.0 && hint_rect.h >= 40.0 {
            let err_msg = slot.error.as_ref().map(|e| e.message(t));
            let msg = err_msg.as_deref().unwrap_or(empty_msg);
            side = side.child(missing_side_hint(
                missing_key,
                hint_rect.x - clip.x,
                hint_rect.y - clip.y,
                hint_rect.w,
                hint_rect.h,
                msg,
                accent,
            ));
        }
    }
    side
}

fn missing_side_hint(
    key: &'static str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    msg: &str,
    accent: Color,
) -> El {
    el()
        .key(key)
        .absolute(x, y)
        .size(w, h)
        .fill(rgba(16, 16, 18, 210))
        .center()
        .child(text(msg.to_string()).font(font_medium(13.5)).color(accent))
}

fn build_slider_divider(
    axis: SplitAxis,
    bounds: Rect2D,
    split_coord: f32,
    handle_center: [f32; 2],
    hovered: bool,
    dragging: bool,
) -> El {
    // Even integer diameters (24 -> 26) paired with an even 14pt icon keep the
    // arrows pixel-centered both at rest and while hovered/dragged.
    let radius = if dragging || hovered { 13.0 } else { 12.0 };
    let line_w = if dragging || hovered { 1.5 } else { 1.0 };
    let line_col = rgba(255, 255, 255, 230);
    let line_shadow = rgba(0, 0, 0, 90);

    let mut group = el()
        .key("slider-divider-group")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));

    match axis {
        SplitAxis::HorizontalSwipe => {
            let top_len = (handle_center[1] - radius - bounds.y).max(0.0);
            if top_len > 0.5 {
                group = group.child(
                    el()
                        .key("slider-line-top")
                        .absolute(split_coord - line_w * 0.5, bounds.y)
                        .size(line_w, top_len)
                        .fill(line_col)
                        .shadow(0.0, 2.0, line_shadow),
                );
            }
            let bot_y = handle_center[1] + radius;
            let bot_len = (bounds.max_y() - bot_y).max(0.0);
            if bot_len > 0.5 {
                group = group.child(
                    el()
                        .key("slider-line-bot")
                        .absolute(split_coord - line_w * 0.5, bot_y)
                        .size(line_w, bot_len)
                        .fill(line_col)
                        .shadow(0.0, 2.0, line_shadow),
                );
            }
        }
        SplitAxis::VerticalSwipe => {
            let left_len = (handle_center[0] - radius - bounds.x).max(0.0);
            if left_len > 0.5 {
                group = group.child(
                    el()
                        .key("slider-line-left")
                        .absolute(bounds.x, split_coord - line_w * 0.5)
                        .size(left_len, line_w)
                        .fill(line_col)
                        .shadow(0.0, 2.0, line_shadow),
                );
            }
            let right_x = handle_center[0] + radius;
            let right_len = (bounds.max_x() - right_x).max(0.0);
            if right_len > 0.5 {
                group = group.child(
                    el()
                        .key("slider-line-right")
                        .absolute(right_x, split_coord - line_w * 0.5)
                        .size(right_len, line_w)
                        .fill(line_col)
                        .shadow(0.0, 2.0, line_shadow),
                );
            }
        }
    }

    let handle_fill = if dragging {
        rgba(24, 24, 27, 155)
    } else if hovered {
        rgba(20, 20, 23, 130)
    } else {
        rgba(18, 18, 20, 100)
    };
    let handle_border = if dragging || hovered { 1.5 } else { 1.0 };
    let handle_icon = match axis {
        SplitAxis::HorizontalSwipe => &icons::HANDLE_HORIZONTAL,
        SplitAxis::VerticalSwipe => &icons::HANDLE_VERTICAL,
    };

    let d = radius * 2.0;
    let handle = el()
        .key("slider-handle")
        .absolute(handle_center[0] - radius, handle_center[1] - radius)
        .size(d, d)
        .radius(radius)
        .backdrop_blur(8.0)
        .fill(handle_fill)
        .border(handle_border, rgba(255, 255, 255, 225))
        .shadow(0.0, 3.0, rgba(0, 0, 0, 95))
        .center()
        .child(
            icon(handle_icon, 14.0)
                .color(rgba(255, 255, 255, 238))
                .a11y_hidden(),
        );

    group.child(handle)
}

fn add_corner_labels(
    mut root: El,
    axis: SplitAxis,
    slot_a: &SlotState,
    slot_b: &SlotState,
    top_margin: f32,
    bottom_margin: f32,
) -> El {
    let margin_x = 12.0;

    if let Some(img_a) = &slot_a.loaded {
        let label = format!(
            "A  {}  ·  {}x{}",
            truncate_str(&img_a.name, 26),
            img_a.original_size.0,
            img_a.original_size.1
        );
        root = root.child(
            floating_label_pill("corner-label-a", label, color_accent_a())
                .pin(Some(margin_x), Some(top_margin), None, None)
                .motion(motion::SNAPPY),
        );
    }

    if let Some(img_b) = &slot_b.loaded {
        let label = format!(
            "B  {}  ·  {}x{}",
            truncate_str(&img_b.name, 26),
            img_b.original_size.0,
            img_b.original_size.1
        );
        let pill = floating_label_pill("corner-label-b", label, color_accent_b());
        let positioned = match axis {
            SplitAxis::HorizontalSwipe => pill
                .pin(None, Some(top_margin), Some(margin_x), None)
                .motion(motion::SNAPPY),
            SplitAxis::VerticalSwipe => pill
                .pin(Some(margin_x), None, None, Some(bottom_margin))
                .motion(motion::SNAPPY),
        };
        root = root.child(positioned);
    }

    root
}

fn floating_label_pill(key: &'static str, label: String, accent: Color) -> El {
    let border_col = Color { a: 0.55, ..accent };
    row()
        .key(key)
        .px(10.0)
        .py(5.0)
        .gap(7.0)
        .items_center()
        .radius(RADIUS_CONTAINER)
        .fill(rgba(16, 16, 18, 215))
        .border(1.0, border_col)
        .child(el().size(6.5, 6.5).radius(3.25).fill(accent))
        .child(centered_text(
            text(label),
            font_medium(11.5),
            color_text_primary(),
        ))
}
