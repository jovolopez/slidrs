use crate::app::{SlidrsApp, SplitAxis};
use crate::i18n::Language;
use crate::icons;
use crate::theme::*;
use crate::updater::effective_version;
use crate::widgets::{
    ThumbCardSpec, add_chip_button, bare_icon_button, compact_add_folder_button, folder_chip,
    menu_language_option, menu_language_row, menu_toggle_row, menu_update_row, pill_group,
    pill_zoom_icon_btn, pill_zoom_label_btn, refresh_icon_button, search_bar, segmented_axis_item,
    slot_status_item, thumbnail_card, truncate_str, update_toolbar_button,
};
use rune::{
    Align, Anim, Cursor, Cx, Drag, El, GridTrack, Phase, ScrollSpec, Side, Spring, Tx, col, el,
    icon, row, text,
};

const AUTO_HIDE_SLIDE: Spring = Spring::new(0.18, 0.0);

impl SlidrsApp {
    pub(crate) fn ui_toolbar_docked(
        &self,
        cx: &mut Cx<SlidrsApp>,
        bar_w: f32,
        is_fullscreen: bool,
    ) -> El {
        self.build_toolbar(cx, "top-toolbar-docked", bar_w, is_fullscreen)
            .w_full()
    }

    pub(crate) fn ui_toolbar_overlay(
        &self,
        cx: &mut Cx<SlidrsApp>,
        sidebar_w: f32,
        win_w: f32,
        is_fullscreen: bool,
    ) -> El {
        let bar_w = (win_w - sidebar_w).max(0.0);
        let offset_y = if self.top_bar_revealed {
            0.0
        } else {
            -(TOP_BAR_HEIGHT + 2.0)
        };

        self.build_toolbar(cx, "top-toolbar-overlay", bar_w, is_fullscreen)
            .pin(Some(sidebar_w), Some(0.0), Some(0.0), None)
            .offset(0.0, offset_y)
            .offset_motion(AUTO_HIDE_SLIDE)
    }

    fn build_toolbar(
        &self,
        cx: &mut Cx<SlidrsApp>,
        key: &'static str,
        bar_w: f32,
        is_fullscreen: bool,
    ) -> El {
        let t = self.strings();
        let insets = cx.chrome_insets();
        let leading_pad = if !self.show_sidebar && insets.leading > 0.0 {
            insets.leading + 8.0
        } else {
            10.0
        };
        let caption_w = if is_fullscreen { 0.0 } else { insets.trailing };
        let avail_w = (bar_w - caption_w - leading_pad - 10.0).max(0.0);

        // Progressive priority hiding so controls NEVER collide with caption buttons (— □ ×)
        let has_update_btn = self.update_state.show_toolbar_button();
        let update_extra_w = if has_update_btn { 28.0 } else { 0.0 };
        let show_menu_btn = avail_w >= 66.0;
        let show_axis_pill = avail_w >= 134.0;
        let show_swap_pill = avail_w >= 196.0;
        let show_update_btn = has_update_btn && avail_w >= 165.0;
        let show_right_icons = avail_w >= 250.0 + update_extra_w;
        let show_zoom_pill = avail_w >= 346.0 + update_extra_w;

        let has_images =
            self.slot_a.selected_path.is_some() || self.slot_b.selected_path.is_some();

        let mut left_controls = row()
            .key("toolbar-left")
            .h_full()
            .pl(leading_pad)
            .gap(6.0)
            .items_center()
            .child(
                bare_icon_button(
                    "sidebar-btn",
                    &icons::SIDEBAR,
                    15.0,
                    (24.0, 26.0),
                    self.show_sidebar,
                    true,
                    t.tip_toggle_library,
                )
                .on_press(|s: &mut SlidrsApp| {
                    s.show_sidebar = !s.show_sidebar;
                    s.save_config();
                }),
            );

        if show_menu_btn {
            left_controls = left_controls.child(
                bare_icon_button(
                    "menu-btn",
                    &icons::MENU,
                    15.0,
                    (24.0, 26.0),
                    self.menu_open,
                    true,
                    t.tip_menu,
                )
                .on_press(|s: &mut SlidrsApp| {
                    s.menu_open = !s.menu_open;
                    if !s.menu_open {
                        s.language_picker_open = false;
                    }
                }),
            );
        }

        if show_axis_pill {
            left_controls = left_controls.child(
                pill_group("axis-pill", 2.0)
                    .child(
                        segmented_axis_item(
                            "axis-h",
                            SplitAxis::HorizontalSwipe,
                            self.split_axis == SplitAxis::HorizontalSwipe,
                            t.tip_slider_horizontal,
                        )
                        .on_press(|s: &mut SlidrsApp| {
                            s.split_axis = SplitAxis::HorizontalSwipe;
                            s.save_config();
                        }),
                    )
                    .child(
                        segmented_axis_item(
                            "axis-v",
                            SplitAxis::VerticalSwipe,
                            self.split_axis == SplitAxis::VerticalSwipe,
                            t.tip_slider_vertical,
                        )
                        .on_press(|s: &mut SlidrsApp| {
                            s.split_axis = SplitAxis::VerticalSwipe;
                            s.save_config();
                        }),
                    ),
            );
        }

        if show_swap_pill {
            let mut swap_btn = bare_icon_button(
                "swap-btn",
                &icons::SWAP,
                14.0,
                (24.0, 26.0),
                false,
                has_images,
                t.tip_swap_images,
            );
            if has_images {
                swap_btn = swap_btn.on_press(|s: &mut SlidrsApp| s.swap_slots());
            }

            let mut center_btn = bare_icon_button(
                "center-btn",
                &icons::CENTER_SPLIT,
                14.5,
                (24.0, 26.0),
                false,
                has_images,
                t.tip_center_slider,
            );
            if has_images {
                center_btn = center_btn.on_press(|s: &mut SlidrsApp| s.split_ratio = 0.5);
            }

            left_controls = left_controls.child(
                row()
                    .ml(4.0)
                    .gap(2.0)
                    .items_center()
                    .child(swap_btn)
                    .child(center_btn),
            );
        }

        // Middle flexible draggable titlebar strip
        let mut middle_drag = el()
            .key("titlebar-drag-middle")
            .grow(1.0)
            .min_w(8.0)
            .h_full();
        if !is_fullscreen {
            middle_drag = middle_drag.window_drag();
        }

        let mut right_controls = row()
            .key("toolbar-right")
            .h_full()
            .pr(10.0)
            .gap(10.0)
            .items_center();

        if show_zoom_pill {
            let is_fit =
                (self.zoom - 1.0).abs() < 0.01 && self.pan[0] == 0.0 && self.pan[1] == 0.0;
            let zoom_label = format!("{:.0}%", self.zoom * 100.0);

            let mut zoom_out =
                pill_zoom_icon_btn("zoom-out", &icons::MINUS, has_images, t.tip_zoom_out);
            let mut zoom_reset =
                pill_zoom_label_btn(zoom_label, !is_fit, has_images, t.tip_zoom_reset);
            let mut zoom_in =
                pill_zoom_icon_btn("zoom-in", &icons::PLUS, has_images, t.tip_zoom_in);

            if has_images {
                zoom_out = zoom_out.on_press(|s: &mut SlidrsApp| s.zoom_out());
                zoom_reset = zoom_reset.on_press(|s: &mut SlidrsApp| s.reset_view());
                zoom_in = zoom_in.on_press(|s: &mut SlidrsApp| s.zoom_in());
            }

            right_controls = right_controls.child(
                pill_group("zoom-pill", 1.0)
                    .child(zoom_out)
                    .child(zoom_reset)
                    .child(zoom_in),
            );
        }

        if show_right_icons || show_update_btn {
            let mut right_icons = row().gap(2.0).items_center();

            if show_right_icons {
                let fs_icon = if is_fullscreen {
                    &icons::FULLSCREEN_EXIT
                } else {
                    &icons::FULLSCREEN_ENTER
                };
                let fs_tip = if is_fullscreen {
                    t.tip_fullscreen_exit
                } else {
                    t.tip_fullscreen_enter
                };

                right_icons = right_icons
                    .child(
                        bare_icon_button(
                            "labels-btn",
                            &icons::TAG,
                            14.0,
                            (24.0, 26.0),
                            self.show_labels,
                            true,
                            t.tip_toggle_labels,
                        )
                        .on_press(|s: &mut SlidrsApp| {
                            s.show_labels = !s.show_labels;
                            s.save_config();
                        }),
                    )
                    .child(
                        bare_icon_button(
                            "fullscreen-btn",
                            fs_icon,
                            16.0,
                            (24.0, 26.0),
                            is_fullscreen,
                            true,
                            fs_tip,
                        )
                        .on_press(move |_: &mut SlidrsApp, tx: &mut Tx| {
                            tx.set_full_screen(!is_fullscreen);
                        }),
                    );
            }

            if show_update_btn
                && let Some(btn) = update_toolbar_button(&self.update_state, t)
            {
                right_icons = right_icons.child(btn);
            }

            right_controls = right_controls.child(right_icons);
        }

        let mut bar = row()
            .key(key)
            .h(TOP_BAR_HEIGHT)
            .items_center()
            .fill(color_bg_panel())
            .border_sides([0.0, 0.0, 1.0, 0.0], color_border_soft())
            .child(left_controls)
            .child(middle_drag)
            .child(right_controls);

        // Reserve exact trailing inset for Rune's native Windows caption buttons (46pt × 3 = 138pt,
        // with native Snap Layouts on maximize and clean corner clipping).
        if caption_w > 0.0 {
            let divider = el().size(1.0, 16.0).fill(color_border_soft());
            let native_caps_spacer = el().key("window-captions-spacer").w(caption_w).h_full();
            bar = bar.child(divider).child(native_caps_spacer);
        }

        bar
    }

    pub(crate) fn ui_menu_popup(&self) -> El {
        let t = self.strings();

        let version_row = row()
            .w_full()
            .h(24.0)
            .px(8.0)
            .items_center()
            .justify_between()
            .child(centered_text(
                text(t.menu_version),
                font_regular(11.5),
                color_text_muted(),
            ))
            .child(
                row()
                    .items_center()
                    .gap(5.0)
                    .child(icon(&icons::APP_LOGO, 13.0).a11y_hidden())
                    .child(centered_text(
                        text(format!("slidrs v{}", effective_version())),
                        font_regular(11.5),
                        color_text_secondary(),
                    )),
            );

        let updates_row = menu_update_row(&self.update_state, self.update_check_on_cooldown(), t);

        let sep = || {
            el().w_full()
                .h(1.0)
                .my(3.0)
                .px(4.0)
                .child(el().w_full().h(1.0).fill(color_border_soft()))
        };

        let mut menu_col = col()
            .key("app-menu-popup")
            .anchored("menu-btn", Side::Bottom, Align::Start, 6.0)
            .anchored_round()
            .min_w(252.0)
            .max_w(340.0)
            .padding(5.0)
            .gap(2.0)
            .radius(RADIUS_CONTAINER)
            .fill(color_bg_panel())
            .border(1.0, color_border())
            .shadow(6.0, 18.0, rgba(0, 0, 0, 140))
            .hover_motion_within(Anim::INSTANT, Anim::INSTANT)
            .on_escape(|s: &mut SlidrsApp, _| {
                s.menu_open = false;
                s.language_picker_open = false;
            })
            .child(version_row)
            .child(updates_row)
            .child(sep())
            .child(menu_toggle_row(
                "toggle-autohide",
                t.menu_auto_hide_bars,
                self.auto_hide_bars,
                |s| {
                    s.auto_hide_bars = !s.auto_hide_bars;
                    if s.auto_hide_bars {
                        s.top_bar_revealed = true;
                    }
                    s.save_config();
                },
            ))
            .child(menu_toggle_row(
                "toggle-remember-win",
                t.menu_remember_window,
                self.remember_window,
                |s| {
                    s.remember_window = !s.remember_window;
                    s.save_config();
                },
            ))
            .child(menu_toggle_row(
                "toggle-remember-folders",
                t.menu_remember_folders,
                self.remember_folders,
                |s| {
                    s.remember_folders = !s.remember_folders;
                    s.save_config();
                },
            ))
            .child(menu_toggle_row(
                "toggle-remember-images",
                t.menu_remember_images,
                self.remember_images,
                |s| {
                    s.remember_images = !s.remember_images;
                    s.save_config();
                },
            ))
            .child(sep())
            .child(menu_language_row(
                t.menu_language,
                self.language.native_name(),
                self.language_picker_open,
            ));

        if self.language_picker_open {
            let mut list = col()
                .key("lang-picker-list")
                .w_full()
                .max_h(160.0)
                .padding(3.0)
                .gap(2.0)
                .radius(RADIUS_CONTROL)
                .fill(color_bg_group())
                .border(1.0, color_border_soft())
                .scroll(ScrollSpec::default());

            for &lang in Language::ALL {
                let selected = lang == self.language;
                list = list.child(menu_language_option(
                    format!("lang-opt-{}", lang.code()),
                    lang.native_name(),
                    selected,
                    move |s| {
                        if lang != s.language {
                            s.language = lang;
                            s.apply_caption_labels();
                            s.save_config();
                        }
                        s.language_picker_open = false;
                    },
                ));
            }
            menu_col = menu_col.child(list);
        }

        menu_col
    }

    pub(crate) fn ui_sidebar(
        &self,
        cx: &mut Cx<SlidrsApp>,
        sidebar_w: f32,
        top_bar_visible: bool,
    ) -> El {
        let t = self.strings();
        let is_fullscreen = cx.is_full_screen();
        let inner_w = (sidebar_w - 20.0).max(0.0);
        let show_title = inner_w >= 164.0;

        // Header aligned vertically with the 38pt top toolbar right next to it
        let mut left_hdr = row()
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .gap(6.0)
            .items_center();
        if !is_fullscreen {
            left_hdr = left_hdr.window_drag();
        }
        if show_title {
            left_hdr = left_hdr.child(centered_text(
                text(t.sidebar_library),
                font_semibold(11.0),
                color_text_muted(),
            ));
        }
        if !self.library.is_empty() {
            left_hdr = left_hdr.child(
                el()
                    .px(6.0)
                    .py(1.5)
                    .radius(RADIUS_CONTAINER)
                    .fill(color_bg_group())
                    .center()
                    .child(centered_text(
                        text(format!("{}", self.library.len())),
                        font_medium(10.5),
                        color_text_secondary(),
                    )),
            );
        }

        let mut right_hdr = row().gap(4.0).items_center();
        if !self.folders.is_empty() {
            right_hdr = right_hdr.child(refresh_icon_button(t.tip_reload_folders));
        }
        right_hdr = right_hdr.child(compact_add_folder_button(
            t.btn_open,
            t.tip_add_folder_shortcut,
        ));

        let header = row()
            .key("sidebar-header")
            .w_full()
            .h(TOP_BAR_HEIGHT)
            .px(10.0)
            .items_center()
            .gap(6.0)
            .child(left_hdr)
            .child(right_hdr);

        let mut body = col()
            .key("sidebar-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .px(10.0)
            .pb(10.0)
            .gap(7.0);

        // Multi-folder chips bar
        if !self.folders.is_empty() {
            let mut chips = row()
                .key("folder-chips-box")
                .w_full()
                .padding(5.0)
                .gap(4.0)
                .flex_wrap()
                .items_center()
                .radius(RADIUS_CONTAINER)
                .fill(color_bg_group())
                .border(1.0, color_border_soft());

            if self.folders.len() > 1 {
                let all_active = self.active_folder.is_none();
                chips = chips.child(folder_chip(
                    "chip-all".into(),
                    t.all_folders_chip(self.library.len()),
                    None,
                    all_active,
                    None,
                    Some(None),
                    t.tip_show_all_folders.to_string(),
                ));
            }

            for folder in &self.folders {
                let is_active = self.active_folder.as_ref() == Some(&folder.key)
                    || (self.folders.len() == 1 && self.active_folder.is_none());
                let dot = if self.folders.len() > 1 {
                    Some(folder_palette_color(folder.color_idx))
                } else {
                    None
                };
                let label = format!("{} ({})", truncate_str(&folder.name, 16), folder.count);
                let tip = t.folder_chip_tooltip(&folder.path, folder.count);
                let select_target = if self.folders.len() > 1 {
                    Some(Some(folder.key.clone()))
                } else {
                    None
                };
                chips = chips.child(folder_chip(
                    format!("chip-{}", folder.key.to_string_lossy()),
                    label,
                    dot,
                    is_active,
                    Some(folder.key.clone()),
                    select_target,
                    tip,
                ));
            }

            chips = chips.child(add_chip_button(t.tip_add_another_folder));
            body = body.child(chips);
        }

        // Integrated search bar
        body = body.child(search_bar(&self.search_edit, t));

        // Thumbnail Grid or empty state
        if !self.folders.is_empty() {
            let filtered = self.filtered_indices();
            if self.library.is_empty() {
                body = body.child(
                    col()
                        .w_full()
                        .pt(20.0)
                        .gap(4.0)
                        .items_center()
                        .child(
                            text(t.empty_no_images)
                                .font(font_regular(12.5))
                                .color(color_text_muted()),
                        )
                        .child(
                            text("PNG, JPG, WebP, BMP, GIF, TIFF")
                                .font(font_regular(11.0))
                                .color(rgb(95, 102, 118)),
                        ),
                );
            } else if filtered.is_empty() {
                body = body.child(
                    col()
                        .w_full()
                        .pt(20.0)
                        .items_center()
                        .child(
                            text(t.empty_no_filter_results)
                                .font(font_regular(12.5))
                                .color(color_text_muted()),
                        ),
                );
            } else {
                let cols = if inner_w >= 370.0 {
                    3
                } else if inner_w >= 200.0 {
                    2
                } else {
                    1
                };
                let spacing = 8.0_f32;
                let card_w = ((inner_w - spacing * (cols as f32 - 1.0)) / cols as f32).max(92.0);
                let thumb_h = (card_w * 0.72).clamp(66.0, 128.0);
                let show_folder_dots = self.folders.len() > 1 && self.active_folder.is_none();

                let tracks = vec![GridTrack::new(0.0, 1.0); cols];
                let mut grid = el()
                    .key("thumbnail-grid")
                    .w_full()
                    .min_w(0.0)
                    .grid_columns(&tracks)
                    .gap(spacing);

                for idx in filtered {
                    let item = &self.library[idx];
                    let is_a = self.slot_a.selected_path.as_ref() == Some(&item.path);
                    let is_b = self.slot_b.selected_path.as_ref() == Some(&item.path);
                    grid = grid.child(thumbnail_card(
                        item,
                        ThumbCardSpec {
                            thumb_h,
                            is_a,
                            is_b,
                            show_folder_dot: show_folder_dots,
                        },
                        t,
                    ));
                }

                body = body.child(
                    col()
                        .key("thumbnail-scroll")
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .child(grid),
                );
            }
        }

        // Seamless right-edge separator + interactive resize drag handle
        let top_join = if top_bar_visible { TOP_BAR_HEIGHT } else { 0.0 };
        let win_w = cx.window_width();
        let resize_handle = el()
            .key("sidebar-resize-handle")
            .pin(None, Some(0.0), Some(-2.0), Some(0.0))
            .w(5.0)
            .cursor(Cursor::ResizeColumn)
            .on_drag(move |s: &mut SlidrsApp, d: &mut Drag, _| match d.phase {
                Phase::Down => {
                    s.sidebar_drag_start_w = s.effective_sidebar_width(win_w);
                }
                Phase::Move => {
                    let (min_w, max_w) = SlidrsApp::sidebar_width_bounds(win_w);
                    s.sidebar_width = (s.sidebar_drag_start_w + d.dx).clamp(min_w, max_w);
                }
                Phase::Up => {
                    s.save_config();
                }
            });

        let sep_line = el()
            .key("sidebar-right-sep")
            .pin(None, Some(top_join), Some(0.0), Some(0.0))
            .w(1.0)
            .fill(color_border_soft());

        col()
            .key("library-sidebar")
            .w(sidebar_w)
            .h_full()
            .min_h(0.0)
            .fill(color_bg_panel())
            .child(header)
            .child(body)
            .child(sep_line)
            .child(resize_handle)
    }

    pub(crate) fn ui_status_bar_docked(&self, win_w: f32) -> El {
        self.build_status_bar("status-bar-docked", win_w).w_full()
    }

    pub(crate) fn ui_status_bar_overlay(&self, win_w: f32) -> El {
        let offset_y = if self.bottom_bar_revealed {
            0.0
        } else {
            STATUS_BAR_HEIGHT + 2.0
        };

        self.build_status_bar("status-bar-overlay", win_w)
            .pin(Some(0.0), None, Some(0.0), Some(0.0))
            .offset(0.0, offset_y)
            .offset_motion(AUTO_HIDE_SLIDE)
    }

    fn build_status_bar(&self, key: &'static str, bar_w: f32) -> El {
        let t = self.strings();
        let avail_w = (bar_w - 24.0).max(0.0);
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

        let mut left = row()
            .items_center()
            .gap(6.0)
            .child(slot_status_item(
                "status-slot-a",
                "A",
                color_accent_a(),
                &self.slot_a,
                show_meta,
                max_name_chars,
                t,
            ))
            .child(centered_text(text("|"), font_regular(11.0), color_border()))
            .child(slot_status_item(
                "status-slot-b",
                "B",
                color_accent_b(),
                &self.slot_b,
                show_meta,
                max_name_chars,
                t,
            ));

        if show_res_badge
            && let (Some(a), Some(b)) = (&self.slot_a.loaded, &self.slot_b.loaded)
            && a.original_size != b.original_size
        {
            left = left.child(
                el()
                    .px(5.0)
                    .py(1.0)
                    .radius(RADIUS_CONTROL)
                    .fill(rgba(245, 158, 11, 28))
                    .border(1.0, rgba(245, 158, 11, 90))
                    .child(centered_text(
                        text(t.status_diff_res),
                        font_medium(10.5),
                        color_accent_b(),
                    )),
            );
        }

        let right = if let Some(err) = &self.status_error {
            let msg = err.message(t);
            centered_text(
                text(truncate_str(&msg, max_name_chars + 10)),
                font_regular(11.0),
                color_danger(),
            )
            .help(msg)
        } else {
            let div_text = if short_div {
                format!("{:.0}%", self.split_ratio * 100.0)
            } else {
                t.split_ratio_label(self.split_ratio * 100.0)
            };
            centered_text(text(div_text), font_regular(11.0), color_text_muted())
        };

        row()
            .key(key)
            .h(STATUS_BAR_HEIGHT)
            .px(12.0)
            .items_center()
            .justify_between()
            .fill(color_bg_panel())
            .border_sides([1.0, 0.0, 0.0, 0.0], color_border_soft())
            .child(left)
            .child(right)
    }
}
