use crate::app::{SlidrsApp, SplitAxis};
use crate::i18n::Language;
use crate::loader::{Slot, parse_pasted_paths};
use crate::theme::*;
use crate::widgets::{
    ThumbCardSpec, ThumbClick, WindowBtn, add_chip_button, center_split_button,
    compact_add_folder_button, draw_search_bar, draw_slot_status, draw_thumbnail_card, folder_chip,
    fullscreen_icon_button, menu_icon_button, menu_language_option, menu_language_row,
    menu_toggle_row, pill_group, pill_text_button, refresh_icon_button, segmented_axis_item,
    sidebar_icon_button, swap_toolbar_button, tag_icon_button, truncate_str, window_caption_button,
};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Id, Layout, Rect, Sense, Vec2, pos2, vec2,
};
use std::path::PathBuf;

impl SlidrsApp {
    pub(crate) fn ui_toolbar_docked(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_toolbar")
            .show_separator_line(true)
            .frame(
                egui::Frame::new()
                    .fill(COLOR_BG_PANEL)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ctx, |ui| {
                let bar_rect = ui.allocate_space(vec2(ui.available_width(), 38.0)).1;
                self.draw_toolbar_contents(ctx, ui, bar_rect);
            });
    }

    pub(crate) fn ui_toolbar_overlay(&mut self, ctx: &egui::Context, progress: f32) {
        let screen = ctx.screen_rect();
        let bar_h = 38.0_f32;
        let left_x = if self.show_sidebar {
            screen.min.x + self.live_sidebar_width
        } else {
            screen.min.x
        };
        let slide_y = (screen.min.y - bar_h * (1.0 - progress)).round();
        let bar_rect = Rect::from_min_size(
            pos2(left_x, slide_y),
            vec2((screen.max.x - left_x).max(0.0), bar_h),
        );
        let visible_clip = bar_rect.intersect(screen);
        if !visible_clip.is_positive() {
            return;
        }

        egui::Area::new(Id::new("floating_top_toolbar"))
            .order(egui::Order::Foreground)
            .constrain(false)
            .fixed_pos(bar_rect.min)
            .interactable(progress > 0.15)
            .show(ctx, |ui| {
                ui.set_clip_rect(visible_clip);

                // Solid 100%-opaque bar sliding cleanly as one unit (no alpha-stacking ghost pills)
                ui.painter()
                    .rect_filled(bar_rect, CornerRadius::ZERO, COLOR_BG_PANEL);
                ui.painter().line_segment(
                    [
                        pos2(bar_rect.min.x, bar_rect.max.y - 0.5),
                        pos2(bar_rect.max.x, bar_rect.max.y - 0.5),
                    ],
                    stroke(1.0, COLOR_BORDER_SOFT),
                );

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar_rect), |ui| {
                    ui.set_clip_rect(visible_clip);
                    self.draw_toolbar_contents(ctx, ui, bar_rect);
                });
            });
    }

    fn draw_toolbar_contents(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, bar_rect: Rect) {
        let t = self.strings();
        let is_fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        // Window caption buttons (flush top-right, full bar height) when not fullscreen
        let caption_w = if is_fullscreen { 0.0 } else { 114.0 };
        if !is_fullscreen {
            let cap_rect = Rect::from_min_max(
                pos2(bar_rect.max.x - caption_w, bar_rect.min.y),
                bar_rect.max,
            );
            ui.allocate_new_ui(
                egui::UiBuilder::new()
                    .max_rect(cap_rect)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;

                    if window_caption_button(ui, WindowBtn::Minimize, is_maximized)
                        .on_hover_text(t.win_minimize)
                        .clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                    if window_caption_button(ui, WindowBtn::Maximize, is_maximized)
                        .on_hover_text(if is_maximized {
                            t.win_restore
                        } else {
                            t.win_maximize
                        })
                        .clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                    }
                    if window_caption_button(ui, WindowBtn::Close, is_maximized)
                        .on_hover_text(t.win_close)
                        .clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                },
            );
        }

        // Controls strip centered vertically (y = bar.min.y + 6 .. + 32, exact 26px height)
        let right_edge = if is_fullscreen {
            bar_rect.max.x - 10.0
        } else {
            bar_rect.max.x - caption_w - 10.0
        };
        let controls_rect = Rect::from_min_max(
            pos2(bar_rect.min.x + 10.0, bar_rect.min.y + 6.0),
            pos2(right_edge, bar_rect.min.y + 32.0),
        );

        // Subtle vertical divider between utility pills and Windows caption buttons
        if !is_fullscreen {
            let div_x = bar_rect.max.x - caption_w - 1.0;
            ui.painter().line_segment(
                [
                    pos2(div_x, bar_rect.center().y - 8.0),
                    pos2(div_x, bar_rect.center().y + 8.0),
                ],
                stroke(1.0, COLOR_BORDER_SOFT),
            );
        }

        let avail_w = controls_rect.width();
        // Progressive priority hiding so controls NEVER collide with caption buttons (— □ ×)
        let show_menu_btn = avail_w >= 66.0;
        let show_axis_pill = avail_w >= 134.0;
        let show_swap_pill = avail_w >= 196.0;
        let show_right_icons = avail_w >= 250.0;
        let show_zoom_pill = avail_w >= 346.0;
        if !show_menu_btn {
            self.menu_open = false;
            self.language_picker_open = false;
        }

        let parent_clip = ui.clip_rect();
        let mut middle_drag_x: Option<(f32, f32)> = None;
        ui.allocate_new_ui(
            egui::UiBuilder::new()
                .max_rect(controls_rect)
                .layout(Layout::left_to_right(Align::Min)),
            |ui| {
                ui.set_clip_rect(controls_rect.intersect(parent_clip));
                ui.spacing_mut().item_spacing.x = 6.0;

                // LEFT: Bare sidebar icon + bare 3-line menu icon
                if sidebar_icon_button(ui, self.show_sidebar)
                    .on_hover_text(t.tip_toggle_library)
                    .clicked()
                {
                    self.show_sidebar = !self.show_sidebar;
                    self.save_config();
                }

                if show_menu_btn {
                    let menu_resp = menu_icon_button(ui, self.menu_open).on_hover_text(t.tip_menu);
                    self.menu_btn_rect = menu_resp.rect;
                    self.menu_anchor = menu_resp.rect.left_bottom() + vec2(0.0, 6.0);
                    if menu_resp.clicked() {
                        self.menu_open = !self.menu_open;
                        if !self.menu_open {
                            self.language_picker_open = false;
                        }
                    }
                }

                // Slider orientation (icon-only + descriptive hover tooltips)
                if show_axis_pill {
                    pill_group(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;

                        if segmented_axis_item(
                            ui,
                            SplitAxis::HorizontalSwipe,
                            self.split_axis == SplitAxis::HorizontalSwipe,
                        )
                        .on_hover_text(t.tip_slider_horizontal)
                        .clicked()
                        {
                            self.split_axis = SplitAxis::HorizontalSwipe;
                            self.save_config();
                        }

                        if segmented_axis_item(
                            ui,
                            SplitAxis::VerticalSwipe,
                            self.split_axis == SplitAxis::VerticalSwipe,
                        )
                        .on_hover_text(t.tip_slider_vertical)
                        .clicked()
                        {
                            self.split_axis = SplitAxis::VerticalSwipe;
                            self.save_config();
                        }
                    });
                }

                // Swap & 50% center (bare icons matching tag / fullscreen pair on the right)
                let has_images =
                    self.slot_a.selected_path.is_some() || self.slot_b.selected_path.is_some();
                if show_swap_pill {
                    ui.add_space(4.0); // clean separation from [◧|⬓] pill, mirroring right side
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;

                        if swap_toolbar_button(ui, has_images)
                            .on_hover_text(t.tip_swap_images)
                            .clicked()
                        {
                            self.swap_slots();
                        }

                        if center_split_button(ui, has_images)
                            .on_hover_text(t.tip_center_slider)
                            .clicked()
                        {
                            self.split_ratio = 0.5;
                        }
                    });
                }

                // MIDDLE: Reserve space for draggable titlebar zone (interacted full-height below)
                let right_pills_w = match (show_zoom_pill, show_right_icons) {
                    (true, true) => 84.0 + 16.0 + 46.0,
                    (false, true) => 46.0,
                    _ => 0.0,
                };
                let right_gap = if right_pills_w > 0.0 { 6.0 } else { 0.0 };
                let drag_w = (ui.available_width() - right_pills_w - right_gap).max(8.0);
                let (drag_slot, _) = ui.allocate_exact_size(vec2(drag_w, 26.0), Sense::hover());
                middle_drag_x = Some((drag_slot.min.x, drag_slot.max.x));

                // RIGHT: Compact Zoom pill (- 100% +), small breathing gap, then tight bare Labels & Fullscreen pair
                if show_zoom_pill {
                    pill_group(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 1.0;

                        if pill_text_button(ui, "-", false, has_images, 20.0)
                            .on_hover_text(t.tip_zoom_out)
                            .clicked()
                        {
                            self.zoom = (self.zoom / 1.25).clamp(0.25, 16.0);
                            if (self.zoom - 1.0).abs() < 0.05 {
                                self.reset_view();
                            }
                        }

                        let is_fit = (self.zoom - 1.0).abs() < 0.01 && self.pan == Vec2::ZERO;
                        let zoom_label = format!("{:.0}%", self.zoom * 100.0);
                        if pill_text_button(ui, &zoom_label, !is_fit, has_images, 36.0)
                            .on_hover_text(t.tip_zoom_reset)
                            .clicked()
                        {
                            self.reset_view();
                        }

                        if pill_text_button(ui, "+", false, has_images, 20.0)
                            .on_hover_text(t.tip_zoom_in)
                            .clicked()
                        {
                            self.zoom = (self.zoom * 1.25).clamp(0.25, 16.0);
                        }
                    });

                    ui.add_space(4.0); // total 10px separation from zoom pill
                }

                if show_right_icons {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;

                        if tag_icon_button(ui, self.show_labels)
                            .on_hover_text(t.tip_toggle_labels)
                            .clicked()
                        {
                            self.show_labels = !self.show_labels;
                            self.save_config();
                        }

                        if fullscreen_icon_button(ui, is_fullscreen)
                            .on_hover_text(if is_fullscreen {
                                t.tip_fullscreen_exit
                            } else {
                                t.tip_fullscreen_enter
                            })
                            .clicked()
                        {
                            self.toggle_fullscreen(ctx);
                        }
                    });
                }
            },
        );

        // Full-height titlebar drag zones (reaches y = 0 when maximized so Fitts's-Law top-edge drag works!)
        if !is_fullscreen {
            let drag_top_y = if is_maximized {
                bar_rect.min.y
            } else {
                bar_rect.min.y + 5.0
            };
            if let Some((min_x, max_x)) = middle_drag_x {
                let full_drag_rect =
                    Rect::from_min_max(pos2(min_x, drag_top_y), pos2(max_x, bar_rect.max.y));
                let drag_resp = ui.interact(
                    full_drag_rect,
                    ui.id().with("titlebar_drag_full"),
                    Sense::click_and_drag(),
                );
                if drag_resp.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                } else if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
            }

            // When maximized, the 6px margin strip above toolbar pills also drags/restores the window
            if is_maximized {
                let top_strip = Rect::from_min_max(
                    bar_rect.min,
                    pos2(bar_rect.max.x - caption_w, bar_rect.min.y + 6.0),
                );
                let strip_resp = ui.interact(
                    top_strip,
                    ui.id().with("titlebar_top_edge_drag"),
                    Sense::click_and_drag(),
                );
                if strip_resp.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                } else if strip_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
            }
        }
    }

    pub(crate) fn ui_menu_popup(&mut self, ctx: &egui::Context) {
        if !self.menu_open {
            return;
        }

        let t = self.strings();
        let area_resp = egui::Area::new(Id::new("app_menu_popup"))
            .order(egui::Order::Tooltip)
            .fixed_pos(self.menu_anchor)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(COLOR_BG_PANEL)
                    .stroke(stroke(1.0, COLOR_BORDER))
                    .corner_radius(RADIUS_CONTAINER)
                    .inner_margin(egui::Margin::same(5))
                    .shadow(egui::Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
                    })
                    .show(ui, |ui| {
                        // Compute menu width dynamically so longer translations never collide with controls
                        let row_font = FontId::proportional(12.0);
                        let toggle_labels = [
                            t.menu_auto_hide_bars,
                            t.menu_remember_window,
                            t.menu_remember_folders,
                            t.menu_remember_images,
                        ];
                        let max_toggle_w = toggle_labels
                            .iter()
                            .map(|lbl| {
                                ui.painter()
                                    .layout_no_wrap((*lbl).to_string(), row_font.clone(), COLOR_TEXT_PRIMARY)
                                    .size()
                                    .x
                            })
                            .fold(0.0_f32, f32::max);
                        let menu_w = (max_toggle_w + 54.0).clamp(244.0, 340.0);
                        ui.set_width(menu_w);
                        ui.spacing_mut().item_spacing.y = 2.0;

                        // 1. Version (with app icon left of v0.1)
                        let (ver_rect, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
                        ui.painter().text(
                            pos2(ver_rect.min.x + 8.0, ver_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            t.menu_version,
                            FontId::proportional(11.5),
                            COLOR_TEXT_MUTED,
                        );
                        let ver_galley = ui.painter().layout_no_wrap(
                            "slidrs v0.1".to_string(),
                            FontId::proportional(11.5),
                            COLOR_TEXT_SECONDARY,
                        );
                        let ver_size = ver_galley.size();
                        let ver_right = ver_rect.max.x - 8.0;
                        ui.painter().galley(
                            pos2(ver_right - ver_size.x, ver_rect.center().y - ver_size.y * 0.5),
                            ver_galley,
                            COLOR_TEXT_SECONDARY,
                        );
                        if let Some(icon_tex) = &self.app_icon_tex {
                            let icon_size = 13.0_f32;
                            let icon_rect = Rect::from_min_size(
                                pos2(
                                    (ver_right - ver_size.x - 5.0 - icon_size).round(),
                                    (ver_rect.center().y - icon_size * 0.5).round(),
                                ),
                                vec2(icon_size, icon_size),
                            );
                            ui.painter().image(
                                icon_tex.id(),
                                icon_rect,
                                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }

                        // 2. Check for updates (not yet implemented)
                        let (upd_rect, upd_resp) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                        ui.painter().text(
                            pos2(upd_rect.min.x + 8.0, upd_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            t.menu_check_updates,
                            FontId::proportional(12.0),
                            Color32::from_rgb(98, 98, 106),
                        );
                        ui.painter().text(
                            pos2(upd_rect.max.x - 8.0, upd_rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            t.menu_coming_soon,
                            FontId::proportional(10.0),
                            Color32::from_rgb(86, 86, 94),
                        );
                        upd_resp.on_hover_text(t.menu_not_implemented);

                        // Thin divider
                        let (sep_rect, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 7.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                pos2(sep_rect.min.x + 4.0, sep_rect.center().y),
                                pos2(sep_rect.max.x - 4.0, sep_rect.center().y),
                            ],
                            stroke(1.0, COLOR_BORDER_SOFT),
                        );

                        // 3. Auto-hide bars
                        if menu_toggle_row(ui, t.menu_auto_hide_bars, self.auto_hide_bars) {
                            self.auto_hide_bars = !self.auto_hide_bars;
                            if self.auto_hide_bars {
                                self.top_bar_revealed = true;
                            }
                            self.save_config();
                        }

                        // 4. Remember window size
                        if menu_toggle_row(ui, t.menu_remember_window, self.remember_window) {
                            self.remember_window = !self.remember_window;
                            self.save_config();
                        }

                        // 5. Remember folders
                        if menu_toggle_row(ui, t.menu_remember_folders, self.remember_folders) {
                            self.remember_folders = !self.remember_folders;
                            self.save_config();
                        }

                        // 6. Remember images
                        if menu_toggle_row(ui, t.menu_remember_images, self.remember_images) {
                            self.remember_images = !self.remember_images;
                            self.save_config();
                        }

                        // Thin divider before Language selector
                        let (sep2_rect, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 7.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                pos2(sep2_rect.min.x + 4.0, sep2_rect.center().y),
                                pos2(sep2_rect.max.x - 4.0, sep2_rect.center().y),
                            ],
                            stroke(1.0, COLOR_BORDER_SOFT),
                        );

                        // 7. Language picker (automatically lists all registered Language::ALL entries)
                        if menu_language_row(
                            ui,
                            t.menu_language,
                            self.language.native_name(),
                            self.language_picker_open,
                        ) {
                            self.language_picker_open = !self.language_picker_open;
                        }

                        if self.language_picker_open {
                            let mut chosen: Option<Language> = None;
                            egui::Frame::new()
                                .fill(COLOR_BG_GROUP)
                                .stroke(stroke(1.0, COLOR_BORDER_SOFT))
                                .corner_radius(RADIUS_CONTROL)
                                .inner_margin(egui::Margin::same(3))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    egui::ScrollArea::vertical()
                                        .max_height(160.0)
                                        .auto_shrink([false, true])
                                        .show(ui, |ui| {
                                            for &lang in Language::ALL {
                                                let selected = lang == self.language;
                                                if menu_language_option(
                                                    ui,
                                                    lang.native_name(),
                                                    selected,
                                                ) {
                                                    chosen = Some(lang);
                                                }
                                            }
                                        });
                                });
                            if let Some(lang) = chosen {
                                if lang != self.language {
                                    self.language = lang;
                                    self.save_config();
                                }
                                self.language_picker_open = false;
                            }
                        }
                    });
            });

        // Close popup when clicking outside both the menu and the hamburger trigger button
        let clicked_outside = ctx.input(|i| {
            if !i.pointer.any_pressed() {
                return false;
            }
            match i.pointer.interact_pos() {
                Some(pos) => {
                    !area_resp.response.rect.contains(pos) && !self.menu_btn_rect.contains(pos)
                }
                None => false,
            }
        });
        if clicked_outside {
            self.menu_open = false;
            self.language_picker_open = false;
        }
    }

    pub(crate) fn ui_sidebar(&mut self, ctx: &egui::Context, top_bar_progress: f32) {
        if !self.show_sidebar {
            return;
        }

        let t = self.strings();
        let screen_w = ctx.screen_rect().width();
        let min_sidebar_w = if screen_w < 380.0 { 150.0 } else { 200.0 };
        // Always reserve at least 170px for the top bar so caption buttons (— □ ×) + ◫ never clip
        let max_sidebar_w = (screen_w - 170.0).clamp(min_sidebar_w, 500.0);
        let is_fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        let panel_resp = egui::SidePanel::left("library_panel")
            .resizable(true)
            .show_separator_line(false)
            .default_width(self.sidebar_width.clamp(min_sidebar_w, max_sidebar_w))
            .width_range(min_sidebar_w..=max_sidebar_w)
            .frame(
                egui::Frame::new()
                    .fill(COLOR_BG_PANEL)
                    .inner_margin(egui::Margin {
                        left: 10,
                        right: 10,
                        top: 6,
                        bottom: 10,
                    }),
            )
            .show(ctx, |ui| {
                // Header aligned vertically with the 38px top bar right next to it (y = 6..32, center = 19)
                let show_title = ui.available_width() >= 164.0;
                let mut actions_left_x = f32::INFINITY;
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 26.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        if show_title {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(t.sidebar_library)
                                        .size(11.0)
                                        .strong()
                                        .color(COLOR_TEXT_MUTED),
                                )
                                .selectable(false),
                            );
                        }
                        if !self.library.is_empty() {
                            let badge_text = format!("{}", self.library.len());
                            egui::Frame::new()
                                .fill(COLOR_BG_GROUP)
                                .corner_radius(RADIUS_CONTAINER)
                                .inner_margin(egui::Margin::symmetric(5, 0))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(badge_text)
                                                .size(10.5)
                                                .color(COLOR_TEXT_SECONDARY),
                                        )
                                        .selectable(false),
                                    );
                                });
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;

                            let add_resp = compact_add_folder_button(ui, t.btn_open)
                                .on_hover_text(t.tip_add_folder_shortcut);
                            actions_left_x = actions_left_x.min(add_resp.rect.min.x);
                            if add_resp.clicked() {
                                self.pick_folders_dialog();
                            }

                            if !self.folders.is_empty() {
                                let refresh_resp = refresh_icon_button(ui)
                                    .on_hover_text(t.tip_reload_folders);
                                actions_left_x = actions_left_x.min(refresh_resp.rect.min.x);
                                if refresh_resp.clicked() {
                                    self.refresh_all_folders();
                                }
                            }
                        });
                    },
                );

                // Entire left header area (LIBRERÍA + count badge + empty gap) acts as a draggable
                // titlebar extension with standard arrow pointer (stops cleanly before Abrir / ↻).
                if !is_fullscreen {
                    let screen = ctx.screen_rect();
                    let top_y = if is_maximized {
                        screen.min.y
                    } else {
                        screen.min.y + 5.0
                    };
                    let drag_right_x = if actions_left_x.is_finite() {
                        (actions_left_x - 4.0).max(screen.min.x)
                    } else {
                        screen.min.x + self.live_sidebar_width
                    };
                    if drag_right_x > screen.min.x + 8.0 {
                        let drag_left_x = if is_maximized {
                            screen.min.x
                        } else {
                            screen.min.x + 5.0
                        };
                        let header_drag_rect = Rect::from_min_max(
                            pos2(drag_left_x, top_y),
                            pos2(drag_right_x, screen.min.y + 38.0),
                        );
                        let drag_resp = ui.interact(
                            header_drag_rect,
                            ui.id().with("sidebar_header_drag"),
                            Sense::click_and_drag(),
                        );
                        if drag_resp.double_clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                        } else if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }
                    }

                    // When maximized, the top 6px strip above Abrir / ↻ also drags/restores
                    if is_maximized {
                        let sidebar_top_strip = Rect::from_min_max(
                            pos2(drag_right_x, screen.min.y),
                            pos2(screen.min.x + self.live_sidebar_width, screen.min.y + 6.0),
                        );
                        if sidebar_top_strip.width() > 2.0 {
                            let strip_resp = ui.interact(
                                sidebar_top_strip,
                                ui.id().with("sidebar_top_edge_drag"),
                                Sense::click_and_drag(),
                            );
                            if strip_resp.double_clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                            } else if strip_resp.drag_started_by(egui::PointerButton::Primary) {
                                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                            }
                        }
                    }
                }

                // Multi-folder chips bar
                if !self.folders.is_empty() {
                    ui.add_space(7.0);
                    let mut remove_key: Option<PathBuf> = None;
                    let mut select_folder: Option<Option<PathBuf>> = None;
                    let mut want_add = false;

                    egui::Frame::new()
                        .fill(COLOR_BG_GROUP)
                        .stroke(stroke(1.0, COLOR_BORDER_SOFT))
                        .corner_radius(RADIUS_CONTAINER)
                        .inner_margin(egui::Margin::same(5))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);

                                if self.folders.len() > 1 {
                                    let all_active = self.active_folder.is_none();
                                    let label = t.all_folders_chip(self.library.len());
                                    if folder_chip(
                                        ui,
                                        &label,
                                        None,
                                        all_active,
                                        false,
                                        t.tip_show_all_folders,
                                    )
                                    .clicked
                                    {
                                        select_folder = Some(None);
                                    }
                                }

                                for folder in &self.folders {
                                    let is_active = self.active_folder.as_ref() == Some(&folder.key)
                                        || (self.folders.len() == 1 && self.active_folder.is_none());
                                    let dot = if self.folders.len() > 1 {
                                        Some(FOLDER_PALETTE[folder.color_idx])
                                    } else {
                                        None
                                    };
                                    let label =
                                        format!("{} ({})", truncate_str(&folder.name, 16), folder.count);
                                    let tip = t.folder_chip_tooltip(&folder.path, folder.count);
                                    let res = folder_chip(ui, &label, dot, is_active, true, &tip);
                                    if res.removed {
                                        remove_key = Some(folder.key.clone());
                                    } else if res.clicked && self.folders.len() > 1 {
                                        select_folder = Some(Some(folder.key.clone()));
                                    }
                                }

                                // Subtle inline "+" chip to add another folder effortlessly
                                if add_chip_button(ui)
                                    .on_hover_text(t.tip_add_another_folder)
                                    .clicked()
                                {
                                    want_add = true;
                                }
                            });
                        });

                    if let Some(target) = select_folder {
                        self.active_folder = target;
                    }
                    if let Some(key) = remove_key {
                        self.remove_folder(&key);
                    }
                    if want_add {
                        self.pick_folders_dialog();
                    }
                }

                ui.add_space(7.0);

                // Integrated search bar (also accepts pasting a full folder path directly)
                draw_search_bar(ui, &mut self.search_query, t);
                if self.search_query.contains('\\')
                    || self.search_query.contains('/')
                    || self.search_query.contains(':')
                {
                    let pasted = parse_pasted_paths(&self.search_query);
                    if pasted.iter().any(|p| p.is_dir()) {
                        self.search_query.clear();
                        self.import_paths(pasted);
                    }
                }

                ui.add_space(7.0);

                if self.folders.is_empty() {
                    return;
                }

                let filtered = self.filtered_indices();
                if self.library.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(t.empty_no_images)
                                .color(COLOR_TEXT_MUTED)
                                .size(12.5),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("PNG, JPG, WebP, BMP, GIF, TIFF")
                                .color(Color32::from_rgb(95, 102, 118))
                                .size(11.0),
                        );
                    });
                    return;
                }

                if filtered.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(t.empty_no_filter_results)
                                .color(COLOR_TEXT_MUTED)
                                .size(12.5),
                        );
                    });
                    return;
                }

                // Thumbnail Grid
                enum CardAction {
                    SingleClick(PathBuf),
                    DoubleClick(PathBuf),
                    DirectSlot(Slot, PathBuf),
                }

                let mut pending_action: Option<CardAction> = None;
                let selected_a = self.slot_a.selected_path.clone();
                let selected_b = self.slot_b.selected_path.clone();
                let show_folder_dots = self.folders.len() > 1 && self.active_folder.is_none();

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let avail_w = ui.available_width();
                        let spacing = 8.0;
                        let cols = if avail_w >= 370.0 {
                            3
                        } else if avail_w >= 200.0 {
                            2
                        } else {
                            1
                        };
                        let card_w = ((avail_w - spacing * (cols as f32 - 1.0)) / cols as f32)
                            .floor()
                            .max(92.0);
                        let thumb_h = (card_w * 0.72).clamp(66.0, 128.0);

                        for chunk in filtered.chunks(cols) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = spacing;
                                for &idx in chunk {
                                    let item = &self.library[idx];
                                    let is_a = selected_a.as_ref() == Some(&item.path);
                                    let is_b = selected_b.as_ref() == Some(&item.path);

                                    match draw_thumbnail_card(
                                        ui,
                                        item,
                                        ThumbCardSpec {
                                            card_w,
                                            thumb_h,
                                            is_a,
                                            is_b,
                                            show_folder_dot: show_folder_dots,
                                        },
                                        t,
                                    ) {
                                        Some(ThumbClick::Single) => {
                                            pending_action =
                                                Some(CardAction::SingleClick(item.path.clone()));
                                        }
                                        Some(ThumbClick::Double) => {
                                            pending_action =
                                                Some(CardAction::DoubleClick(item.path.clone()));
                                        }
                                        Some(ThumbClick::Direct(slot)) => {
                                            pending_action = Some(CardAction::DirectSlot(
                                                slot,
                                                item.path.clone(),
                                            ));
                                        }
                                        None => {}
                                    }
                                }
                            });
                            ui.add_space(spacing);
                        }
                    });

                if let Some(action) = pending_action {
                    match action {
                        CardAction::SingleClick(path) => self.handle_card_single_click(path),
                        CardAction::DoubleClick(path) => self.handle_card_double_click(path),
                        CardAction::DirectSlot(slot, path) => {
                            self.recent_a_click = None;
                            self.assign_slot(slot, path);
                        }
                    }
                }
            });

        // Keep live_sidebar_width in sync every frame (including mini-window compaction),
        // and only persist sidebar_width when the window isn't temporarily squishing it.
        let panel_rect = panel_resp.response.rect;
        if (140.0..=500.0).contains(&panel_rect.width()) {
            self.live_sidebar_width = panel_rect.width();
            if screen_w >= 540.0 && (220.0..=500.0).contains(&panel_rect.width()) {
                self.sidebar_width = panel_rect.width();
            }
        }

        // Seamless right-edge separator: starts at the exact bottom edge of the top bar
        // (0px when hidden -> 38px when fully revealed), keeping the L-shaped join seamless.
        let sep_x = panel_rect.max.x - 0.5;
        let top_join_y =
            (panel_rect.min.y + (38.0 * top_bar_progress).round()).min(panel_rect.max.y);
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            Id::new("sidebar_seamless_sep"),
        ));
        painter.line_segment(
            [pos2(sep_x, top_join_y), pos2(sep_x, panel_rect.max.y)],
            stroke(1.0, COLOR_BORDER_SOFT),
        );
    }

    pub(crate) fn ui_status_bar_docked(&self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .show_separator_line(true)
            .frame(
                egui::Frame::new()
                    .fill(COLOR_BG_PANEL)
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(ctx, |ui| {
                self.draw_status_bar_contents(ui);
            });
    }

    pub(crate) fn ui_status_bar_overlay(&self, ctx: &egui::Context, progress: f32) {
        let screen = ctx.screen_rect();
        let bar_h = 26.0_f32;
        let slide_y = (screen.max.y - bar_h * progress).round();
        let bar_rect = Rect::from_min_size(
            pos2(screen.min.x, slide_y),
            vec2(screen.width(), bar_h),
        );
        let visible_clip = bar_rect.intersect(screen);
        if !visible_clip.is_positive() {
            return;
        }

        egui::Area::new(Id::new("floating_bottom_bar"))
            .order(egui::Order::Foreground)
            .constrain(false)
            .fixed_pos(bar_rect.min)
            .interactable(progress > 0.5)
            .show(ctx, |ui| {
                ui.set_clip_rect(visible_clip);

                // Solid 100%-opaque status bar sliding cleanly up from the bottom edge
                ui.painter()
                    .rect_filled(bar_rect, CornerRadius::ZERO, COLOR_BG_PANEL);
                ui.painter().line_segment(
                    [
                        pos2(bar_rect.min.x, bar_rect.min.y + 0.5),
                        pos2(bar_rect.max.x, bar_rect.min.y + 0.5),
                    ],
                    stroke(1.0, COLOR_BORDER_SOFT),
                );

                let inner = bar_rect.shrink2(vec2(12.0, 4.0));
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.set_clip_rect(inner.intersect(visible_clip));
                    self.draw_status_bar_contents(ui);
                });
            });
    }

    fn draw_status_bar_contents(&self, ui: &mut egui::Ui) {
        let t = self.strings();
        let avail_w = ui.available_width();
        let show_meta = avail_w >= 620.0;
        let show_res_badge = avail_w >= 540.0;
        let short_div = avail_w < 430.0;
        let max_name_chars = if avail_w >= 720.0 {
            22
        } else if avail_w >= 500.0 {
            16
        } else if avail_w >= 380.0 {
            12
        } else {
            9
        };

        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            draw_slot_status(
                ui,
                "A",
                COLOR_ACCENT_A,
                &self.slot_a,
                show_meta,
                max_name_chars,
                t,
            );

            ui.label(egui::RichText::new("|").size(11.0).color(COLOR_BORDER));

            draw_slot_status(
                ui,
                "B",
                COLOR_ACCENT_B,
                &self.slot_b,
                show_meta,
                max_name_chars,
                t,
            );

            if show_res_badge
                && let (Some(a), Some(b)) = (&self.slot_a.loaded, &self.slot_b.loaded)
                    && a.original_size != b.original_size {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(245, 158, 11, 28))
                            .stroke(stroke(
                                1.0,
                                Color32::from_rgba_unmultiplied(245, 158, 11, 90),
                            ))
                            .corner_radius(RADIUS_CONTROL)
                            .inner_margin(egui::Margin::symmetric(5, 0))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(t.status_diff_res)
                                        .size(10.5)
                                        .color(COLOR_ACCENT_B),
                                );
                            });
                    }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(err) = &self.status_error {
                    let msg = err.message(t);
                    ui.label(
                        egui::RichText::new(truncate_str(&msg, max_name_chars + 10))
                            .size(11.0)
                            .color(Color32::from_rgb(248, 113, 113)),
                    )
                    .on_hover_text(msg);
                } else {
                    let div_text = if short_div {
                        format!("{:.0}%", self.split_ratio * 100.0)
                    } else {
                        t.split_ratio_label(self.split_ratio * 100.0)
                    };
                    ui.label(
                        egui::RichText::new(div_text)
                            .size(11.0)
                            .color(COLOR_TEXT_MUTED),
                    );
                }
            });
        });
    }
}
