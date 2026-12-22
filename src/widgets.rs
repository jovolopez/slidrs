use crate::app::{LibraryItem, SlidrsApp, SlotState, SplitAxis};
use crate::i18n::Strings;
use crate::icons;
use crate::loader::{Slot, format_file_size};
use crate::theme::*;
use crate::updater::UpdateState;
use rune::{
    Anim, Color, Cursor, El, Icon, SurfaceFit, TextEdit, Tx, col, el, icon, row, text, text_input,
};
use std::path::PathBuf;

/// Borderless elevated pill container on the toolbar surface (26pt tall with 3pt inner padding).
pub(crate) fn pill_group(key: &'static str, gap: f32) -> El {
    row()
        .key(key)
        .h(26.0)
        .padding(3.0)
        .gap(gap)
        .items_center()
        .radius(RADIUS_CONTAINER)
        .fill(color_bg_pill())
}

/// Bare toolbar icon button (no pill background, crisp SVG tinted on hover/active).
pub(crate) fn bare_icon_button(
    key: &'static str,
    ic: &'static Icon,
    icon_size: f32,
    size: (f32, f32),
    active: bool,
    enabled: bool,
    tooltip: &'static str,
) -> El {
    let (w, h) = size;
    let fg = if !enabled {
        color_text_disabled()
    } else if active {
        color_text_primary()
    } else {
        color_text_muted()
    };

    let mut glyph = icon(ic, icon_size).color(fg).a11y_hidden();
    if enabled {
        glyph = glyph.group_color(color_text_primary());
    }

    let mut btn = el()
        .key(key)
        .role("button")
        .label(tooltip)
        .help(tooltip)
        .size(w, h)
        .radius(RADIUS_CONTROL)
        .center()
        .child(glyph);

    if enabled {
        btn = btn
            .cursor(Cursor::Pointer)
            .hover_group()
            .hover_fill(color_bg_card_hover().alpha(0.55));
    }
    btn
}

/// Compact toolbar button shown only when a GitHub update is available, downloading,
/// ready to restart, or failed to download.
pub(crate) fn update_toolbar_button(state: &UpdateState, t: &Strings) -> Option<El> {
    match state {
        UpdateState::Available(release) => {
            let tip = t.tip_update_available(&release.tag);
            Some(
                el()
                    .key("update-btn")
                    .role("button")
                    .label(tip.clone())
                    .help(tip)
                    .size(24.0, 26.0)
                    .radius(RADIUS_CONTROL)
                    .fill(rgba(224, 160, 56, 22))
                    .hover_group()
                    .hover_fill(rgba(224, 160, 56, 46))
                    .cursor(Cursor::Pointer)
                    .center()
                    .on_press(|s: &mut SlidrsApp| s.start_update_download())
                    .child(
                        icon(&icons::DOWNLOAD, 14.5)
                            .color(color_accent_b())
                            .group_color(color_text_primary())
                            .a11y_hidden(),
                    ),
            )
        }
        UpdateState::Downloading { release, .. } => {
            let tip = t.tip_update_downloading(&release.tag, state.download_percent());
            let fill_w = match state.download_fraction() {
                Some(frac) => (18.0 * frac).max(2.0),
                None => 6.0,
            };
            let track = el()
                .pin(Some(3.0), None, Some(3.0), Some(2.5))
                .h(2.0)
                .radius(1.0)
                .fill(rgba(224, 160, 56, 52))
                .child(
                    el()
                        .w(fill_w)
                        .h(2.0)
                        .radius(1.0)
                        .fill(color_accent_b()),
                );
            Some(
                el()
                    .key("update-btn")
                    .role("button")
                    .label(tip.clone())
                    .help(tip)
                    .size(24.0, 26.0)
                    .radius(RADIUS_CONTROL)
                    .fill(rgba(224, 160, 56, 16))
                    .center()
                    .child(
                        icon(&icons::DOWNLOAD, 13.5)
                            .color(color_accent_b().alpha(0.75))
                            .offset(0.0, -1.5)
                            .a11y_hidden(),
                    )
                    .child(track),
            )
        }
        UpdateState::ReadyToRestart { release, .. } => {
            let tip = t.tip_update_ready(&release.tag);
            Some(
                el()
                    .key("update-btn")
                    .role("button")
                    .label(tip.clone())
                    .help(tip)
                    .size(24.0, 26.0)
                    .radius(RADIUS_CONTROL)
                    .fill(rgba(224, 160, 56, 36))
                    .border(1.0, rgba(224, 160, 56, 110))
                    .hover_group()
                    .hover_fill(rgba(224, 160, 56, 62))
                    .cursor(Cursor::Pointer)
                    .center()
                    .on_press(|s: &mut SlidrsApp, tx: &mut Tx| {
                        s.apply_update_and_restart(tx);
                    })
                    .child(
                        icon(&icons::REFRESH, 14.5)
                            .color(color_accent_b())
                            .group_color(color_text_primary())
                            .a11y_hidden(),
                    ),
            )
        }
        UpdateState::Failed {
            release: Some(_),
            error,
        } => {
            let tip = t.tip_update_failed(&error.message(t));
            Some(
                el()
                    .key("update-btn")
                    .role("button")
                    .label(tip.clone())
                    .help(tip)
                    .size(24.0, 26.0)
                    .radius(RADIUS_CONTROL)
                    .fill(rgba(248, 113, 113, 22))
                    .hover_group()
                    .hover_fill(rgba(248, 113, 113, 46))
                    .cursor(Cursor::Pointer)
                    .center()
                    .on_press(|s: &mut SlidrsApp| s.start_update_download())
                    .child(
                        icon(&icons::DOWNLOAD, 14.5)
                            .color(color_danger())
                            .group_color(color_text_primary())
                            .a11y_hidden(),
                    ),
            )
        }
        _ => None,
    }
}

pub(crate) fn menu_update_row(state: &UpdateState, on_cooldown: bool, t: &Strings) -> El {
    let base = || {
        row()
            .key("menu-update-row")
            .w_full()
            .h(26.0)
            .px(8.0)
            .items_center()
            .justify_between()
            .gap(12.0)
            .radius(RADIUS_CONTROL)
    };

    match state {
        UpdateState::Idle => base()
            .role("button")
            .label(t.menu_check_updates)
            .cursor(Cursor::Pointer)
            .hover_group()
            .hover_fill(color_bg_card_hover())
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            .on_press(|s: &mut SlidrsApp| s.start_update_check(false))
            .child(centered_text(
                text(t.menu_check_updates),
                font_regular(12.0),
                color_text_primary(),
            )),
        UpdateState::Checking { .. } => base()
            .child(centered_text(
                text(t.menu_check_updates),
                font_regular(12.0),
                color_text_secondary(),
            ))
            .child(centered_text(
                text(t.menu_checking_updates),
                font_regular(10.5),
                color_text_muted(),
            )),
        UpdateState::UpToDate => {
            let mut row_el = base()
                .child(centered_text(
                    text(t.menu_check_updates),
                    font_regular(12.0),
                    if on_cooldown {
                        color_text_secondary()
                    } else {
                        color_text_primary()
                    },
                ))
                .child(centered_text(
                    text(t.menu_up_to_date),
                    font_regular(10.5),
                    color_text_muted(),
                ));
            if !on_cooldown {
                row_el = row_el
                    .role("button")
                    .label(t.menu_check_updates)
                    .cursor(Cursor::Pointer)
                    .hover_group()
                    .hover_fill(color_bg_card_hover())
                    .hover_motion(Anim::INSTANT, Anim::INSTANT)
                    .on_press(|s: &mut SlidrsApp| s.start_update_check(false));
            }
            row_el
        }
        UpdateState::Available(release) => base()
            .role("button")
            .label(t.menu_download_update)
            .help(t.tip_update_available(&release.tag))
            .cursor(Cursor::Pointer)
            .hover_group()
            .hover_fill(color_bg_card_hover())
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            .on_press(|s: &mut SlidrsApp| {
                s.start_update_download();
                s.menu_open = false;
                s.language_picker_open = false;
            })
            .child(centered_text(
                text(t.menu_download_update),
                font_regular(12.0),
                color_accent_b(),
            ))
            .child(centered_text(
                text(release.tag.clone()),
                font_medium(10.5),
                color_accent_b(),
            )),
        UpdateState::Downloading { release, .. } => {
            let pct = state
                .download_percent()
                .map(|p| format!("{p}%"))
                .unwrap_or_else(|| "...".to_string());
            base()
                .help(t.tip_update_downloading(&release.tag, state.download_percent()))
                .child(centered_text(
                    text(t.menu_downloading_update),
                    font_regular(12.0),
                    color_text_secondary(),
                ))
                .child(centered_text(
                    text(pct),
                    font_medium(10.5),
                    color_accent_b(),
                ))
        }
        UpdateState::ReadyToRestart { release, .. } => base()
            .role("button")
            .label(t.menu_restart_to_update)
            .help(t.tip_update_ready(&release.tag))
            .cursor(Cursor::Pointer)
            .hover_group()
            .hover_fill(color_bg_card_hover())
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            .on_press(|s: &mut SlidrsApp, tx: &mut Tx| {
                s.apply_update_and_restart(tx);
            })
            .child(centered_text(
                text(t.menu_restart_to_update),
                font_medium(12.0),
                color_accent_b(),
            ))
            .child(centered_text(
                text(release.tag.clone()),
                font_medium(10.5),
                color_accent_b(),
            )),
        UpdateState::Failed { release, error } => {
            let err_msg = error.message(t);
            let has_release = release.is_some();
            let label = if has_release {
                t.menu_download_update
            } else {
                t.menu_check_updates
            };
            base()
                .role("button")
                .label(label)
                .help(err_msg)
                .cursor(Cursor::Pointer)
                .hover_group()
                .hover_fill(color_bg_card_hover())
                .hover_motion(Anim::INSTANT, Anim::INSTANT)
                .on_press(move |s: &mut SlidrsApp| {
                    if has_release {
                        s.start_update_download();
                        s.menu_open = false;
                        s.language_picker_open = false;
                    } else {
                        s.start_update_check(false);
                    }
                })
                .child(centered_text(
                    text(label),
                    font_regular(12.0),
                    color_text_primary(),
                ))
                .child(centered_text(
                    text(t.menu_update_retry),
                    font_regular(10.5),
                    color_danger(),
                ))
        }
    }
}

pub(crate) fn segmented_axis_item(
    key: &'static str,
    axis: SplitAxis,
    active: bool,
    tooltip: &'static str,
) -> El {
    let ic = match axis {
        SplitAxis::HorizontalSwipe => &icons::SPLIT_HORIZONTAL,
        SplitAxis::VerticalSwipe => &icons::SPLIT_VERTICAL,
    };
    let bg = if active {
        color_bg_active_seg()
    } else {
        Color::TRANSPARENT
    };
    let fg = if active {
        color_text_primary()
    } else {
        color_text_muted()
    };

    el()
        .key(key)
        .role("button")
        .label(tooltip)
        .help(tooltip)
        .size(26.0, 20.0)
        .radius(RADIUS_CONTROL)
        .center()
        .fill(bg)
        .hover_group()
        .hover_fill(if active {
            color_bg_active_seg()
        } else {
            color_bg_card_hover()
        })
        .cursor(Cursor::Pointer)
        .child(
            icon(ic, 14.0)
                .color(fg)
                .group_color(color_text_primary())
                .a11y_hidden(),
        )
}

pub(crate) fn pill_zoom_icon_btn(
    key: &'static str,
    ic: &'static Icon,
    enabled: bool,
    tooltip: &'static str,
) -> El {
    let fg = if enabled {
        color_text_secondary()
    } else {
        color_text_disabled()
    };
    let mut glyph = icon(ic, 11.0).color(fg).a11y_hidden();
    if enabled {
        glyph = glyph.group_color(color_text_primary());
    }
    let mut btn = el()
        .key(key)
        .role("button")
        .label(tooltip)
        .help(tooltip)
        .size(20.0, 20.0)
        .radius(RADIUS_CONTROL)
        .center()
        .child(glyph);
    if enabled {
        btn = btn
            .cursor(Cursor::Pointer)
            .hover_group()
            .hover_fill(color_bg_card_hover());
    }
    btn
}

pub(crate) fn pill_zoom_label_btn(
    label: String,
    active: bool,
    enabled: bool,
    tooltip: &'static str,
) -> El {
    let fill = if active && enabled {
        color_bg_active_seg()
    } else {
        Color::TRANSPARENT
    };
    let fg = if !enabled {
        color_text_disabled()
    } else if active {
        color_text_primary()
    } else {
        color_text_secondary()
    };

    let mut lbl = centered_text(text(label), font_medium(11.0), fg);
    if enabled {
        lbl = lbl.group_color(color_text_primary());
    }

    let mut btn = el()
        .key("zoom-reset")
        .role("button")
        .label(tooltip)
        .help(tooltip)
        .size(38.0, 20.0)
        .radius(RADIUS_CONTROL)
        .center()
        .fill(fill)
        .child(lbl);

    if enabled {
        btn = btn
            .cursor(Cursor::Pointer)
            .hover_group()
            .hover_fill(if active {
                color_bg_active_seg()
            } else {
                color_bg_card_hover()
            });
    }
    btn
}

pub(crate) fn menu_toggle_row(
    key: &'static str,
    label: &'static str,
    checked: bool,
    on_toggle: impl Fn(&mut SlidrsApp) + 'static,
) -> El {
    let knob = el()
        .key(format!("{key}-knob"))
        .size(9.0, 9.0)
        .radius(4.5)
        .fill(if checked {
            rgb(18, 18, 20)
        } else {
            color_text_secondary()
        })
        .absolute(if checked { 13.0 } else { 2.0 }, 2.0);

    let switch = el()
        .key(format!("{key}-sw"))
        .size(24.0, 13.0)
        .radius(6.5)
        .fill(if checked {
            color_accent_a()
        } else {
            rgb(52, 52, 58)
        })
        .child(knob);

    row()
        .key(key)
        .role("switch")
        .label(label)
        .checked(checked)
        .w_full()
        .h(28.0)
        .px(8.0)
        .items_center()
        .justify_between()
        .gap(12.0)
        .radius(RADIUS_CONTROL)
        .cursor(Cursor::Pointer)
        .hover_fill(color_bg_card_hover())
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .on_press(on_toggle)
        .child(centered_text(
            text(label),
            font_regular(12.0),
            color_text_primary(),
        ))
        .child(switch)
}

pub(crate) fn menu_language_row(
    label: &'static str,
    current_value: &'static str,
    expanded: bool,
) -> El {
    let val_col = if expanded {
        color_text_primary()
    } else {
        color_text_secondary()
    };

    row()
        .key("menu-language-row")
        .role("button")
        .label(label)
        .w_full()
        .h(28.0)
        .px(8.0)
        .items_center()
        .justify_between()
        .gap(12.0)
        .radius(RADIUS_CONTROL)
        .cursor(Cursor::Pointer)
        .hover_group()
        .hover_fill(color_bg_card_hover())
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .on_press(|s: &mut SlidrsApp| {
            s.language_picker_open = !s.language_picker_open;
        })
        .child(centered_text(
            text(label),
            font_regular(12.0),
            color_text_primary(),
        ))
        .child(
            row()
                .items_center()
                .gap(4.0)
                .child(
                    centered_text(text(current_value), font_regular(11.5), val_col)
                        .group_color(color_text_primary()),
                )
                .child(
                    icon(&icons::CHEVRON_RIGHT, 11.0)
                        .color(val_col)
                        .group_color(color_text_primary())
                        .icon_rotation(if expanded {
                            std::f32::consts::FRAC_PI_2
                        } else {
                            0.0
                        })
                        .a11y_hidden(),
                ),
        )
}

pub(crate) fn menu_language_option(
    key: String,
    name: &'static str,
    selected: bool,
    on_pick: impl Fn(&mut SlidrsApp) + 'static,
) -> El {
    let dot = el()
        .size(5.0, 5.0)
        .radius(2.5)
        .fill(if selected {
            color_accent_a()
        } else {
            Color::TRANSPARENT
        });

    row()
        .key(key)
        .role("button")
        .label(name)
        .w_full()
        .h(24.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(RADIUS_CONTROL)
        .fill(if selected {
            color_bg_card()
        } else {
            Color::TRANSPARENT
        })
        .hover_group()
        .hover_fill(color_bg_card_hover())
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .cursor(Cursor::Pointer)
        .on_press(on_pick)
        .child(dot)
        .child(
            centered_text(
                text(name),
                font_regular(11.5),
                if selected {
                    color_text_primary()
                } else {
                    color_text_secondary()
                },
            )
            .group_color(color_text_primary()),
        )
}

pub(crate) fn compact_add_folder_button(label: &'static str, tooltip: &'static str) -> El {
    row()
        .key("sidebar-open-btn")
        .role("button")
        .label(label)
        .help(tooltip)
        .h(26.0)
        .px(8.0)
        .gap(5.0)
        .items_center()
        .radius(RADIUS_CONTAINER)
        .fill(color_bg_pill())
        .hover_group()
        .hover_fill(color_bg_card_hover())
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut SlidrsApp, tx: &mut Tx| s.open_folders_dialog(tx))
        .child(
            icon(&icons::FOLDER, 13.0)
                .color(color_text_secondary())
                .group_color(color_text_primary())
                .a11y_hidden(),
        )
        .child(
            centered_text(text(label), font_medium(11.0), color_text_secondary())
                .group_color(color_text_primary()),
        )
}

pub(crate) fn refresh_icon_button(tooltip: &'static str) -> El {
    bare_icon_button(
        "sidebar-refresh-btn",
        &icons::REFRESH,
        13.5,
        (24.0, 24.0),
        false,
        true,
        tooltip,
    )
    .on_press(|s: &mut SlidrsApp| s.refresh_all_folders())
}

pub(crate) fn folder_chip(
    key: String,
    label: String,
    dot_color: Option<Color>,
    active: bool,
    removable_key: Option<PathBuf>,
    select_target: Option<Option<PathBuf>>,
    tooltip: String,
) -> El {
    let fill = if active {
        color_bg_active_seg()
    } else {
        color_bg_card()
    };
    let border = if active {
        color_border_active()
    } else {
        color_border_soft()
    };
    let text_col = if active {
        color_text_primary()
    } else {
        color_text_secondary()
    };

    let mut chip = row()
        .key(key.clone())
        .h(22.0)
        .pl(7.0)
        .pr(if removable_key.is_some() { 3.0 } else { 7.0 })
        .gap(5.0)
        .items_center()
        .max_w_full()
        .radius(RADIUS_CONTROL)
        .fill(fill)
        .border(1.0, border)
        .hover_fill(if active {
            color_bg_active_seg()
        } else {
            color_bg_card_hover()
        })
        .cursor(Cursor::Pointer)
        .help(tooltip);

    if let Some(target) = select_target {
        chip = chip.on_press(move |s: &mut SlidrsApp| {
            s.active_folder = target.clone();
        });
    }

    if let Some(dot) = dot_color {
        chip = chip.child(el().size(6.0, 6.0).radius(3.0).fill(dot));
    }

    chip = chip.child(
        centered_text(text(label), font_regular(11.0), text_col).truncate(),
    );

    if let Some(rem_key) = removable_key {
        chip = chip.child(
            el()
                .key(format!("{key}-rm"))
                .role("button")
                .label("Remove folder")
                .size(16.0, 16.0)
                .radius(RADIUS_BADGE)
                .center()
                .cursor(Cursor::Pointer)
                .hover_group()
                .on_press(move |s: &mut SlidrsApp| s.remove_folder(&rem_key))
                .child(
                    icon(&icons::CLOSE, 9.0)
                        .color(color_text_muted())
                        .group_color(color_danger())
                        .a11y_hidden(),
                ),
        );
    }

    chip
}

pub(crate) fn add_chip_button(tooltip: &'static str) -> El {
    el()
        .key("add-folder-chip")
        .role("button")
        .label(tooltip)
        .help(tooltip)
        .size(22.0, 22.0)
        .radius(RADIUS_CONTROL)
        .border(1.0, color_border())
        .center()
        .hover_group()
        .hover_fill(color_bg_card_hover())
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut SlidrsApp, tx: &mut Tx| s.open_folders_dialog(tx))
        .child(
            icon(&icons::PLUS, 11.0)
                .color(color_text_muted())
                .group_color(color_text_primary())
                .a11y_hidden(),
        )
}

pub(crate) fn search_bar(edit: &TextEdit, t: &Strings) -> El {
    let has_text = !edit.text.is_empty();

    let mut bar = row()
        .key("sidebar-search-bar")
        .w_full()
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .radius(RADIUS_CONTAINER)
        .fill(color_bg_group())
        .border(1.0, color_border_soft())
        .child(
            icon(&icons::SEARCH, 13.0)
                .color(color_text_muted())
                .a11y_hidden(),
        )
        .child(
            text_input(edit, font_regular(11.5))
                .key("sidebar-search-input")
                .label(t.search_placeholder)
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(color_text_primary())
                .placeholder(t.search_placeholder, color_text_muted())
                .caret(color_accent_a(), rgba(160, 160, 170, 75))
                .on_edit(|s: &mut SlidrsApp| &mut s.search_edit)
                .on_input_change(|s: &mut SlidrsApp, _| s.check_search_pasted_path()),
        );

    if has_text {
        bar = bar.child(
            el()
                .key("sidebar-search-clear")
                .role("button")
                .label(t.tip_clear_filter)
                .help(t.tip_clear_filter)
                .size(16.0, 16.0)
                .radius(RADIUS_BADGE)
                .center()
                .cursor(Cursor::Pointer)
                .hover_group()
                .on_press(|s: &mut SlidrsApp| {
                    s.search_edit = TextEdit::default();
                })
                .child(
                    icon(&icons::CLOSE, 10.0)
                        .color(color_text_muted())
                        .group_color(color_text_primary())
                        .a11y_hidden(),
                ),
        );
    }

    bar
}

pub(crate) struct ThumbCardSpec {
    pub(crate) thumb_h: f32,
    pub(crate) is_a: bool,
    pub(crate) is_b: bool,
    pub(crate) show_folder_dot: bool,
}

pub(crate) fn thumbnail_card(item: &LibraryItem, spec: ThumbCardSpec, t: &Strings) -> El {
    let ThumbCardSpec {
        thumb_h,
        is_a,
        is_b,
        show_folder_dot,
    } = spec;
    let key_base = format!("thumb-{}", item.path.to_string_lossy());
    let path_single = item.path.clone();
    let path_double = item.path.clone();
    let path_right = item.path.clone();
    let path_a = item.path.clone();
    let path_b = item.path.clone();

    let (border_w, border_col, hover_border_col) = match (is_a, is_b) {
        (true, true) => (1.8, color_accent_both(), color_accent_both()),
        (true, false) => (1.8, color_accent_a(), color_accent_a()),
        (false, true) => (1.8, color_accent_b(), color_accent_b()),
        (false, false) => (1.0, color_border_soft(), color_border_active()),
    };

    // Thumbnail preview area
    let mut thumb_box = el()
        .w_full()
        .h(thumb_h)
        .radius(RADIUS_CONTROL)
        .fill(color_bg_canvas())
        .clip_rounded(RADIUS_CONTROL)
        .center();

    if let Some(pixels) = &item.thumb {
        thumb_box = thumb_box.child(
            el()
                .w_full()
                .h_full()
                .padding(1.0)
                .child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit)),
        );
    } else if item.thumb_failed {
        thumb_box = thumb_box.child(
            text(t.thumb_error)
                .font(font_regular(11.0))
                .color(rgb(239, 68, 68)),
        );
    } else {
        thumb_box = thumb_box.child(
            text("...")
                .font(font_regular(12.0))
                .color(color_text_muted()),
        );
    }

    // Active A/B badges pinned top-left of thumbnail
    if is_a || is_b {
        let mut badges = row().absolute(5.0, 5.0).gap(3.0).items_center();
        if is_a {
            badges = badges.child(
                el()
                    .size(19.0, 17.0)
                    .radius(RADIUS_BADGE)
                    .fill(color_accent_a())
                    .center()
                    .child(centered_text(text("A"), font_semibold(10.5), color_dark_ink())),
            );
        }
        if is_b {
            badges = badges.child(
                el()
                    .size(19.0, 17.0)
                    .radius(RADIUS_BADGE)
                    .fill(color_accent_b())
                    .center()
                    .child(centered_text(text("B"), font_semibold(10.5), color_dark_ink())),
            );
        }
        thumb_box = thumb_box.child(badges);
    }

    // Folder identity dot pinned top-right when viewing "All" across multiple folders
    if show_folder_dot {
        thumb_box = thumb_box.child(
            el()
                .pin(None, Some(5.0), Some(5.0), None)
                .size(9.0, 9.0)
                .radius(4.5)
                .fill(rgba(13, 15, 19, 200))
                .center()
                .child(
                    el()
                        .size(6.0, 6.0)
                        .radius(3.0)
                        .fill(folder_palette_color(item.folder_color_idx)),
                ),
        );
    }

    // Mini quick-assign A/B buttons (always visible when active, revealed cleanly via group_opacity on hover)
    let quick_btns_rest_opacity = if is_a || is_b { 1.0 } else { 0.0 };
    let mini_a = quick_assign_btn(
        format!("{key_base}-a"),
        Slot::A,
        is_a,
        color_accent_a(),
        rgba(212, 212, 218, 190),
        path_a,
    );
    let mini_b = quick_assign_btn(
        format!("{key_base}-b"),
        Slot::B,
        is_b,
        color_accent_b(),
        rgba(224, 160, 56, 200),
        path_b,
    );

    let quick_pair = row()
        .gap(3.0)
        .items_center()
        .group_opacity(quick_btns_rest_opacity, 1.0)
        .child(mini_a)
        .child(mini_b);

    let footer = row()
        .w_full()
        .min_w(0.0)
        .h(25.0)
        .px(2.0)
        .gap(4.0)
        .items_center()
        .child(
            centered_text(text(item.name.clone()), font_regular(11.0), color_text_secondary())
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(quick_pair);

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

    col()
        .key(key_base)
        .w_full()
        .min_w(0.0)
        .pt(4.0)
        .px(4.0)
        .radius(RADIUS_CONTAINER)
        .fill(color_bg_card())
        .border(border_w, border_col)
        .hover_group()
        .hover_fill(color_bg_card_hover())
        .hover_border(hover_border_col)
        .cursor(Cursor::Pointer)
        .help(tip)
        .on_press(move |s: &mut SlidrsApp| {
            s.handle_card_single_click(path_single.clone());
        })
        .on_double_press(move |s: &mut SlidrsApp| {
            s.handle_card_double_click(path_double.clone());
        })
        .on_secondary_press(move |s: &mut SlidrsApp, _, _| {
            s.recent_a_click = None;
            s.assign_slot(Slot::B, path_right.clone());
        })
        .child(thumb_box)
        .child(footer)
}

fn quick_assign_btn(
    key: String,
    slot: Slot,
    active: bool,
    accent: Color,
    hover_accent: Color,
    path: PathBuf,
) -> El {
    let (badge, a11y_label) = match slot {
        Slot::A => ("A", "Assign A"),
        Slot::B => ("B", "Assign B"),
    };
    el()
        .key(key)
        .role("button")
        .label(a11y_label)
        .size(17.0, 17.0)
        .radius(RADIUS_BADGE)
        .center()
        .fill(if active { accent } else { rgb(46, 46, 52) })
        .hover_fill(if active { accent } else { hover_accent })
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut SlidrsApp| {
            s.recent_a_click = None;
            s.assign_slot(slot, path.clone());
        })
        .child(centered_text(
            text(badge),
            font_semibold(9.5),
            if active {
                color_dark_ink()
            } else {
                color_text_muted()
            },
        ))
}

pub(crate) fn slot_status_item(
    key: &'static str,
    label: &'static str,
    color: Color,
    state: &SlotState,
    show_meta: bool,
    max_name_chars: usize,
    t: &Strings,
) -> El {
    let badge = el()
        .size(16.0, 16.0)
        .radius(RADIUS_BADGE)
        .fill(color)
        .center()
        .child(centered_text(text(label), font_semibold(9.5), color_dark_ink()));

    let info_el = if let Some(err) = &state.error {
        let msg = err.message(t);
        centered_text(text(truncate_str(&msg, max_name_chars)), font_regular(11.0), color_danger())
            .help(msg)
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
        let tip = format!(
            "{}\n{}x{} px · {}",
            img.path.display(),
            img.original_size.0,
            img.original_size.1,
            format_file_size(img.file_size)
        );
        centered_text(text(info), font_regular(11.0), color_text_secondary()).help(tip)
    } else if state.loading {
        centered_text(text(t.status_loading), font_regular(11.0), color_text_muted())
    } else {
        centered_text(text(t.status_empty), font_regular(11.0), color_text_muted())
    };

    row()
        .key(key)
        .items_center()
        .gap(6.0)
        .child(badge)
        .child(info_el)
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
