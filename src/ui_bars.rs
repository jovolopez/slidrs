use crate::app::{ComparatorApp, SplitAxis};
use crate::loader::{Slot, parse_pasted_paths};
use crate::theme::*;
use crate::widgets::{
    ThumbClick, WindowBtn, add_chip_button, compact_add_folder_button, draw_search_bar,
    draw_slot_status, draw_thumbnail_card, folder_chip, fullscreen_icon_button, menu_icon_button,
    menu_toggle_row, pill_group, pill_text_button, refresh_icon_button, segmented_axis_item,
    sidebar_icon_button, swap_toolbar_button, tag_icon_button, truncate_str, window_caption_button,
};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Id, Layout, Rect, Sense, Vec2, pos2, vec2,
};
use std::path::PathBuf;

impl ComparatorApp {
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

    pub(crate) fn ui_toolbar_overlay(&mut self, ctx: &egui::Context, alpha: f32) {
        let screen = ctx.screen_rect();
        let bar_rect = Rect::from_min_size(screen.min, vec2(screen.width(), 38.0));

        egui::Area::new(Id::new("floating_top_toolbar"))
            .order(egui::Order::Foreground)
            .fixed_pos(bar_rect.min)
            .interactable(alpha > 0.2)
            .show(ctx, |ui| {
                ui.set_clip_rect(bar_rect);
                ui.multiply_opacity(alpha);

                // Exact same solid bar appearance as the normal docked toolbar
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
                    self.draw_toolbar_contents(ctx, ui, bar_rect);
                });
            });
    }

    fn draw_toolbar_contents(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, bar_rect: Rect) {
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
                        .on_hover_text("Minimizar")
                        .clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                    if window_caption_button(ui, WindowBtn::Maximize, is_maximized)
                        .on_hover_text(if is_maximized {
                            "Restaurar"
                        } else {
                            "Maximizar"
                        })
                        .clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                    }
                    if window_caption_button(ui, WindowBtn::Close, is_maximized)
                        .on_hover_text("Cerrar")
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

        ui.allocate_new_ui(
            egui::UiBuilder::new()
                .max_rect(controls_rect)
                .layout(Layout::left_to_right(Align::Min)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                // LEFT: Bare sidebar icon + bare 3-line menu icon
                if sidebar_icon_button(ui, self.show_sidebar)
                    .on_hover_text("Mostrar u ocultar librería (Tab)")
                    .clicked()
                {
                    self.show_sidebar = !self.show_sidebar;
                    self.save_config();
                }

                let menu_resp = menu_icon_button(ui, self.menu_open).on_hover_text("Menú");
                self.menu_btn_rect = menu_resp.rect;
                self.menu_anchor = menu_resp.rect.left_bottom() + vec2(0.0, 6.0);
                if menu_resp.clicked() {
                    self.menu_open = !self.menu_open;
                }

                // Slider orientation (icon-only + descriptive hover tooltips)
                pill_group(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;

                    if segmented_axis_item(
                        ui,
                        SplitAxis::HorizontalSwipe,
                        self.split_axis == SplitAxis::HorizontalSwipe,
                    )
                    .on_hover_text(
                        "Slider horizontal — Comparar Izquierda / Derecha (Espacio)",
                    )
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
                    .on_hover_text("Slider vertical — Comparar Arriba / Abajo (Espacio)")
                    .clicked()
                    {
                        self.split_axis = SplitAxis::VerticalSwipe;
                        self.save_config();
                    }
                });

                // Swap & 50% reset
                let has_images =
                    self.slot_a.selected_path.is_some() || self.slot_b.selected_path.is_some();
                pill_group(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;

                    if swap_toolbar_button(ui, has_images)
                        .on_hover_text("Invertir imagen A y B (S)")
                        .clicked()
                    {
                        self.swap_slots();
                    }

                    if pill_text_button(ui, "50%", false, has_images, 30.0)
                        .on_hover_text("Centrar slider al 50% (5)")
                        .clicked()
                    {
                        self.split_ratio = 0.5;
                    }
                });

                // MIDDLE: Draggable titlebar zone (drag to move, double-click to maximize)
                // Zoom pill (84) + 10px gap + tight bare tag/fullscreen pair (22 + 2 + 22 = 46) = 140px
                let right_pills_w = 84.0 + 10.0 + 46.0;
                let drag_w = (ui.available_width() - right_pills_w - 6.0).max(16.0);
                let (_drag_rect, drag_resp) =
                    ui.allocate_exact_size(vec2(drag_w, 26.0), Sense::click_and_drag());
                if !is_fullscreen {
                    if drag_resp.double_clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                    } else if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                }

                // RIGHT: Compact Zoom pill (- 100% +), small breathing gap, then tight bare Labels & Fullscreen pair
                pill_group(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 1.0;

                    if pill_text_button(ui, "-", false, has_images, 20.0)
                        .on_hover_text("Alejar (-)")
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
                        .on_hover_text("Restablecer zoom al 100% (R / 0)")
                        .clicked()
                    {
                        self.reset_view();
                    }

                    if pill_text_button(ui, "+", false, has_images, 20.0)
                        .on_hover_text("Acercar (+)")
                        .clicked()
                    {
                        self.zoom = (self.zoom * 1.25).clamp(0.25, 16.0);
                    }
                });

                ui.add_space(4.0); // total 10px separation from zoom pill

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;

                    if tag_icon_button(ui, self.show_labels)
                        .on_hover_text("Mostrar u ocultar etiquetas A y B (L)")
                        .clicked()
                    {
                        self.show_labels = !self.show_labels;
                        self.save_config();
                    }

                    if fullscreen_icon_button(ui, is_fullscreen)
                        .on_hover_text(if is_fullscreen {
                            "Salir de pantalla completa (F11 / Esc)"
                        } else {
                            "Pantalla completa (F11)"
                        })
                        .clicked()
                    {
                        self.toggle_fullscreen(ctx);
                    }
                });
            },
        );
    }

    pub(crate) fn ui_menu_popup(&mut self, ctx: &egui::Context) {
        if !self.menu_open {
            return;
        }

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
                        ui.set_width(244.0);
                        ui.spacing_mut().item_spacing.y = 2.0;

                        // 1. Versión (con ícono de la app a la izquierda de v0.1)
                        let (ver_rect, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
                        ui.painter().text(
                            pos2(ver_rect.min.x + 8.0, ver_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            "Versión",
                            FontId::proportional(11.5),
                            COLOR_TEXT_MUTED,
                        );
                        let ver_galley = ui.painter().layout_no_wrap(
                            "comparator v0.1".to_string(),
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

                        // 2. Buscar actualizaciones (aún no desarrollado)
                        let (upd_rect, upd_resp) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                        ui.painter().text(
                            pos2(upd_rect.min.x + 8.0, upd_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            "Buscar actualizaciones",
                            FontId::proportional(12.0),
                            Color32::from_rgb(98, 98, 106),
                        );
                        ui.painter().text(
                            pos2(upd_rect.max.x - 8.0, upd_rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            "Pronto",
                            FontId::proportional(10.0),
                            Color32::from_rgb(86, 86, 94),
                        );
                        upd_resp.on_hover_text("Aún no desarrollado");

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

                        // 3. Ocultar barras automáticamente
                        if menu_toggle_row(
                            ui,
                            "Ocultar barras automáticamente",
                            self.auto_hide_bars,
                        ) {
                            self.auto_hide_bars = !self.auto_hide_bars;
                            if self.auto_hide_bars {
                                self.top_bar_revealed = true;
                            }
                            self.save_config();
                        }

                        // 4. Recordar tamaño de ventana
                        if menu_toggle_row(
                            ui,
                            "Recordar tamaño de ventana",
                            self.remember_window,
                        ) {
                            self.remember_window = !self.remember_window;
                            self.save_config();
                        }

                        // 5. Recordar carpetas
                        if menu_toggle_row(ui, "Recordar carpetas", self.remember_folders) {
                            self.remember_folders = !self.remember_folders;
                            self.save_config();
                        }

                        // 6. Recordar imágenes
                        if menu_toggle_row(ui, "Recordar imágenes", self.remember_images) {
                            self.remember_images = !self.remember_images;
                            self.save_config();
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
        }
    }

    pub(crate) fn ui_sidebar(&mut self, ctx: &egui::Context) {
        if !self.show_sidebar {
            self.sidebar_actions_x_min = None;
            return;
        }

        egui::SidePanel::left("library_panel")
            .resizable(true)
            .show_separator_line(true)
            .default_width(self.sidebar_width)
            .width_range(220.0..=500.0)
            .frame(
                egui::Frame::new()
                    .fill(COLOR_BG_PANEL)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ctx, |ui| {
                // Header: Section title + image count + compact actions, strictly vertically centered
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 22.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.label(
                            egui::RichText::new("LIBRERÍA")
                                .size(11.0)
                                .strong()
                                .color(COLOR_TEXT_MUTED),
                        );
                        if !self.library.is_empty() {
                            let badge_text = format!("{}", self.library.len());
                            egui::Frame::new()
                                .fill(COLOR_BG_GROUP)
                                .corner_radius(RADIUS_CONTAINER)
                                .inner_margin(egui::Margin::symmetric(5, 0))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(badge_text)
                                            .size(10.5)
                                            .color(COLOR_TEXT_SECONDARY),
                                    );
                                });
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let mut actions_left = f32::INFINITY;

                            if !self.folders.is_empty() {
                                let refresh_resp = refresh_icon_button(ui)
                                    .on_hover_text("Recargar todas las carpetas");
                                actions_left = actions_left.min(refresh_resp.rect.min.x);
                                if refresh_resp.clicked() {
                                    self.refresh_all_folders();
                                }
                            }

                            let add_resp = compact_add_folder_button(ui)
                                .on_hover_text("Agregar otra carpeta a la librería (O)");
                            actions_left = actions_left.min(add_resp.rect.min.x);
                            if add_resp.clicked() {
                                self.pick_folders_dialog();
                            }

                            self.sidebar_actions_x_min = actions_left.is_finite().then_some(actions_left);
                        });
                    },
                );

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
                                    let label = format!("Todas ({})", self.library.len());
                                    if folder_chip(
                                        ui,
                                        &label,
                                        None,
                                        all_active,
                                        false,
                                        "Mostrar imágenes de todas las carpetas",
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
                                    let tip = format!(
                                        "{}\n{} imágenes\nClic para filtrar · x para quitar",
                                        folder.path.display(),
                                        folder.count
                                    );
                                    let res = folder_chip(ui, &label, dot, is_active, true, &tip);
                                    if res.removed {
                                        remove_key = Some(folder.key.clone());
                                    } else if res.clicked && self.folders.len() > 1 {
                                        select_folder = Some(Some(folder.key.clone()));
                                    }
                                }

                                // Subtle inline "+" chip to add another folder effortlessly
                                if add_chip_button(ui)
                                    .on_hover_text("Agregar otra carpeta")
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
                draw_search_bar(ui, &mut self.search_query);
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
                            egui::RichText::new("No se encontraron imágenes.")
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
                            egui::RichText::new("Sin resultados para el filtro.")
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
                                        card_w,
                                        thumb_h,
                                        is_a,
                                        is_b,
                                        show_folder_dots,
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

    pub(crate) fn ui_status_bar_overlay(&self, ctx: &egui::Context, alpha: f32) {
        let screen = ctx.screen_rect();
        let bar_h = 26.0_f32;
        let bar_rect = Rect::from_min_size(
            pos2(screen.min.x, screen.max.y - bar_h),
            vec2(screen.width(), bar_h),
        );

        egui::Area::new(Id::new("floating_bottom_bar"))
            .order(egui::Order::Foreground)
            .fixed_pos(bar_rect.min)
            .interactable(alpha > 0.2)
            .show(ctx, |ui| {
                ui.set_clip_rect(bar_rect);
                ui.multiply_opacity(alpha);

                // Exact same solid bar appearance as the normal docked status bar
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
                    self.draw_status_bar_contents(ui);
                });
            });
    }

    fn draw_status_bar_contents(&self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            draw_slot_status(ui, "A", COLOR_ACCENT_A, &self.slot_a);

            ui.label(egui::RichText::new("|").size(11.0).color(COLOR_BORDER));

            draw_slot_status(ui, "B", COLOR_ACCENT_B, &self.slot_b);

            if let (Some(a), Some(b)) = (&self.slot_a.loaded, &self.slot_b.loaded) {
                if a.original_size != b.original_size {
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
                                egui::RichText::new("Distinta res.")
                                    .size(10.5)
                                    .color(COLOR_ACCENT_B),
                            );
                        });
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(err) = &self.status_error {
                    ui.label(
                        egui::RichText::new(err)
                            .size(11.0)
                            .color(Color32::from_rgb(248, 113, 113)),
                    );
                } else {
                    ui.label(
                        egui::RichText::new(format!("División {:.0}%", self.split_ratio * 100.0))
                            .size(11.0)
                            .color(COLOR_TEXT_MUTED),
                    );
                }
            });
        });
    }
}
