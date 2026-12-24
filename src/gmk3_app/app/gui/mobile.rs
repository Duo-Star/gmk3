//! 竖屏布局：底部栏、BottomSheet、页面 hub 与移动端图表/视图管理。

use super::super::*;
use super::widgets::{geometry_more_button, mobile_page_tab_label};

impl Gmk3App {
    /// 移动端「页面」sheet 中的单行视图控件。
    pub(crate) fn draw_page_row(
        &self,
        ui: &mut egui::Ui,
        geometry_name: &str,
        idx: usize,
        views: &ViewSet,
    ) -> Option<PageRowAction> {
        const ROW_H: f32 = 52.0;
        let Some(view) = views.views.get(idx) else {
            return None;
        };
        let can_close = views.views.len() > 1;
        let active = !self.page_mode()
            && self.session.doc.active_geometry_name() == geometry_name
            && views.active == Some(idx);
        let kind = match view.kind {
            ViewKind::Projective => Text::ViewProjective.text(self.runtime.lang),
            ViewKind::Compact => Text::ViewCompact.text(self.runtime.lang),
        };
        let name = view
            .name
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| kind.to_owned());
        let full_w = ui.available_width();
        let (outer, _) = ui.allocate_exact_size(vec2(full_w, ROW_H), Sense::hover());
        if !ui.is_rect_visible(outer) {
            return None;
        }
        let row = outer.shrink2(vec2(6.0, 0.0));
        let accent = crate::gmk3_app::components::ACCENT;
        let close_rect = egui::Rect::from_center_size(
            egui::pos2(row.right() - 16.0, row.center().y),
            egui::vec2(28.0, 28.0),
        );
        let main_rect =
            egui::Rect::from_min_max(row.min, egui::pos2(close_rect.left(), row.bottom()));

        let main_resp = ui.interact(
            main_rect,
            ui.scope_id().with(("page_main", geometry_name, idx)),
            Sense::click(),
        );
        let close_resp = ui.interact(
            close_rect,
            ui.scope_id().with(("page_close", geometry_name, idx)),
            if can_close {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let close_resp = if can_close {
            close_resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            close_resp
        };

        let painter = ui.painter();
        if active {
            painter.rect_filled(
                row,
                egui::CornerRadius::same(8),
                accent.gamma_multiply(0.25),
            );
        } else if main_resp.hovered() {
            painter.rect_filled(
                row,
                egui::CornerRadius::same(8),
                ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.45),
            );
        }

        let strong = ui.visuals().strong_text_color();
        let weak = ui.visuals().weak_text_color();
        let text_left = row.left() + 12.0;
        painter.text(
            egui::pos2(text_left, row.center().y - 8.0),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(13.5),
            strong,
        );
        painter.text(
            egui::pos2(text_left, row.center().y + 10.0),
            egui::Align2::LEFT_CENTER,
            kind,
            egui::FontId::proportional(10.5),
            weak,
        );

        if can_close && close_resp.hovered() {
            painter.circle_filled(close_rect.center(), 12.0, accent.gamma_multiply(0.12));
        }
        let x_color = if !can_close {
            weak.gamma_multiply(0.35)
        } else if close_resp.hovered() {
            accent
        } else {
            weak
        };
        painter.text(
            close_rect.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            egui::FontId::proportional(17.0),
            x_color,
        );

        let mut action = main_resp.clicked().then_some(PageRowAction::Switch);
        main_resp.context_menu(|ui| {
            if ui.button(Text::Clone.text(self.runtime.lang)).clicked() {
                action = Some(PageRowAction::Clone);
                ui.close();
            }
            if ui.button(Text::Rename.text(self.runtime.lang)).clicked() {
                action = Some(PageRowAction::Rename);
                ui.close();
            }
            if ui
                .add_enabled(can_close, egui::Button::new(Text::Close.text(self.runtime.lang)))
                .clicked()
            {
                action = Some(PageRowAction::Close);
                ui.close();
            }
        });
        if can_close && close_resp.clicked() {
            action = Some(PageRowAction::Close);
        }
        action
    }

    /// 移动端「页面」sheet：顶部子标签页 + 各图表视图管理。
    pub(crate) fn draw_pages_panel(&mut self, ui: &mut egui::Ui) {
        use crate::gmk3_app::components::tabbar;

        let tabs = [
            MobilePageTab::Charts,
            MobilePageTab::Overview,
            MobilePageTab::Code,
            MobilePageTab::Ai,
        ];
        let labels: Vec<&str> = tabs
            .iter()
            .map(|tab| mobile_page_tab_label(self.runtime.lang, *tab))
            .collect();
        let selected = tabs
            .iter()
            .position(|tab| *tab == self.ui.mobile_page_tab)
            .unwrap_or(0);
        if let Some(idx) = tabbar::tab_bar(ui, "mobile_page_tabs", &labels, selected) {
            let tab = tabs[idx];
            if self.ui.mobile_page_tab != tab {
                self.apply_code_if_dirty();
                if tab == MobilePageTab::Overview {
                    self.export.request_overview_refresh();
                }
                self.ui.mobile_page_tab = tab;
            }
        }
        // 指示条紧贴下方分割线：分隔线前不留行距，线本身只占 1pt。
        let gap = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add(egui::Separator::default().spacing(1.0));
        ui.spacing_mut().item_spacing.y = gap;

        match self.ui.mobile_page_tab {
            MobilePageTab::Charts => self.draw_mobile_charts(ui),
            MobilePageTab::Overview => self.draw_overview_content(ui),
            MobilePageTab::Code => self.draw_code_pane(ui),
            MobilePageTab::Ai => self.draw_ai_pane(ui),
        }
    }

    /// 移动端「图表」子页：按图表分组列出视图，可新建/克隆/重命名/关闭/删除图表。
    pub(crate) fn draw_mobile_charts(&mut self, ui: &mut egui::Ui) {
        use crate::gmk3_app::components::chips::{Chip, ChipStyle};

        let mut action: Option<(String, usize, PageRowAction)> = None;
        let mut add_view: Option<(String, ViewKind)> = None;
        let mut geometry_menu: Option<(String, bool)> = None; // (name, delete)
        let mut add_geometry = false;

        let geoms: Vec<(String, usize, usize)> = self
            .session.doc
            .geometries()
            .iter()
            .map(|g| (g.name.clone(), g.monkey.len(), g.views.views.len()))
            .collect();

        for (gname, count, nviews) in geoms {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&gname).strong().size(16.0));
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(i18n::objects_count(self.runtime.lang, count))
                        .size(12.0)
                        .color(ui.visuals().weak_text_color()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(2.0);
                    let menu = geometry_more_button(ui, GEOMETRY_ROW_HEIGHT);
                    egui::Popup::menu(&menu).show(|ui| {
                        if ui.button(Text::Rename.text(self.runtime.lang)).clicked() {
                            geometry_menu = Some((gname.clone(), false));
                            ui.close();
                        }
                        if ui.button(Text::AddViewProjective.text(self.runtime.lang)).clicked() {
                            add_view = Some((gname.clone(), ViewKind::Projective));
                            ui.close();
                        }
                        if ui.button(Text::AddViewCompact.text(self.runtime.lang)).clicked() {
                            add_view = Some((gname.clone(), ViewKind::Compact));
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                self.session.doc.geometries().len() > 1,
                                egui::Button::new(Text::Delete.text(self.runtime.lang)),
                            )
                            .clicked()
                        {
                            geometry_menu = Some((gname.clone(), true));
                            ui.close();
                        }
                    });
                });
            });
            for idx in 0..nviews {
                let views = &self.session.doc.geometry(&gname).map(|g| &g.views);
                if let Some(views) = views {
                    if let Some(a) = self.draw_page_row(ui, &gname, idx, views) {
                        action = Some((gname.clone(), idx, a));
                    }
                }
            }
            ui.separator();
        }

        ui.add_space(4.0);
        if Chip::new(Text::NewGeometry.text(self.runtime.lang))
            .style(ChipStyle::Tonal)
            .show(ui)
            .clicked()
        {
            add_geometry = true;
        }

        if let Some((gname, idx, a)) = action {
            match a {
                PageRowAction::Switch => {
                    self.open_view(&gname, idx);
                    self.ui.mobile_active_tab = None;
                }
                PageRowAction::Clone => self.clone_view_in(&gname, idx),
                PageRowAction::Rename => {
                    let current = self
                        .session.doc
                        .geometry(&gname)
                        .and_then(|g| g.views.views.get(idx))
                        .and_then(|v| v.name.clone())
                        .unwrap_or_default();
                    self.ui.view_rename = Some((gname, idx, current));
                }
                PageRowAction::Close => self.close_view_in(&gname, idx),
            }
        }
        if let Some((gname, kind)) = add_view {
            self.add_view_to(&gname, kind);
            self.ui.mobile_active_tab = None;
        }
        if let Some((name, delete)) = geometry_menu {
            if delete {
                self.ui.geometry_delete = Some(name);
            } else {
                self.ui.geometry_rename = Some((name.clone(), name));
            }
        }
        if add_geometry {
            self.new_geometry();
            self.ui.mobile_active_tab = None;
        }
    }

    pub(crate) fn draw_mobile_bottom_md3_bar(&mut self, ui: &mut egui::Ui) {
        let accent = crate::gmk3_app::components::ACCENT;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let tab_w = (ui.available_width() / 4.0).max(1.0);
            let tab_h = 56.0; // 适配“上胶囊图标 + 下文字标签”的高度

            for tab in MobileTab::ALL {
                let label = tab.label(self.runtime.lang);
                let is_active = self.ui.mobile_active_tab == Some(tab);
                let (rect, resp) = ui.allocate_exact_size(vec2(tab_w, tab_h), Sense::click());

                if ui.is_rect_visible(rect) {
                    // 1. 胶囊指示器与内容配色
                    let (pill_bg, content_color) = if is_active {
                        (accent.gamma_multiply(0.20), accent)
                    } else if resp.hovered() {
                        (
                            ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.5),
                            ui.visuals().strong_text_color(),
                        )
                    } else {
                        (Color32::TRANSPARENT, ui.visuals().text_color())
                    };

                    // 2. 绘制上方圆角胶囊背景
                    let pill_size = vec2((tab_w - 16.0).clamp(36.0, 56.0), 28.0);
                    let pill_center = rect.center_top() + vec2(0.0, 19.0);
                    let pill_rect = egui::Rect::from_center_size(pill_center, pill_size);

                    if pill_bg != Color32::TRANSPARENT {
                        ui.painter()
                            .rect_filled(pill_rect, CornerRadius::same(14), pill_bg);
                    }

                    // 3. 调用矢量图标绘制函数（替代原来的文字图标）
                    draw_tab_icon(ui.painter(), pill_center, tab, content_color);

                    // 4. 在胶囊下方绘制导航文字
                    let text_pos = rect.center_bottom() - vec2(0.0, 10.0);
                    ui.painter().text(
                        text_pos,
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional(11.5),
                        content_color,
                    );
                }

                // 5. 点击展开/再次点击收起逻辑
                if resp.clicked() {
                    // 关闭 / 切换 sheet 前，先把代码页的未应用修改落盘。
                    self.apply_code_if_dirty();
                    if self.ui.mobile_active_tab == Some(tab) {
                        self.ui.mobile_active_tab = None;
                    } else {
                        if self.ui.mobile_active_tab.is_some() {
                            self.ui.mobile_switch_anim = 0.0;
                        }
                        if tab == MobileTab::Pages
                            && self.ui.mobile_page_tab == MobilePageTab::Overview
                        {
                            self.export.request_overview_refresh();
                        }
                        self.ui.mobile_active_tab = Some(tab);
                        self.ui.mobile_last_tab = Some(tab);
                    }
                }
            }
        });
    }

    pub(crate) fn compute_mobile_sheet_geometry(
        &mut self,
        ctx: &egui::Context,
        screen_rect: egui::Rect,
        top_bar_bottom: f32,
        bottom_bar_top: f32,
    ) -> Option<(egui::Rect, f32, f32, f32, f32)> {
        let open_t = ctx.animate_bool_with_time(
            egui::Id::unique("mobile_sheet_open"),
            self.ui.mobile_active_tab.is_some(),
            0.20,
        );

        if self.ui.mobile_switch_anim < 1.0 {
            let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.05);
            self.ui.mobile_switch_anim = (self.ui.mobile_switch_anim + dt / 0.14).min(1.0);
            ctx.request_repaint();
        }

        if open_t <= 0.001 && self.ui.mobile_active_tab.is_none() {
            self.ui.mobile_last_tab = None;
            return None;
        }

        let ease = open_t * open_t * (3.0 - 2.0 * open_t);
        let max_h = (bottom_bar_top - top_bar_bottom - 12.0).max(96.0);
        let min_h = 96.0_f32.min(max_h);
        let target_h = (self.ui.mobile_sheet_ratio * screen_rect.height()).clamp(min_h, max_h);
        let cur_h = (target_h * ease).max(1.0);

        let rect = egui::Rect::from_min_size(
            pos2(screen_rect.left(), bottom_bar_top - cur_h),
            vec2(screen_rect.width(), cur_h),
        );
        Some((rect, ease, target_h, min_h, max_h))
    }

    /// 竖屏操作页顶部分类下拉按钮（右上角）。
    fn draw_mobile_action_header(&mut self, ui: &mut egui::Ui) {
        use crate::gmk3_app::actions::{ActionTab, layout};
        use crate::gmk3_app::components::chips::{Chip, ChipStyle};
        let (ctx, active) = self.action_tab_state();
        let tabs = layout::tabs_for(ctx);
        let Some(active) = active else {
            return;
        };
        let lang = self.runtime.lang;
        let busy = self.actions.is_busy();
        let mut picked: Option<ActionTab> = None;
        let width = ui.available_width();
        let slot_h = crate::gmk3_app::actions::render::MOBILE_HEADER_HEIGHT;
        ui.allocate_ui_with_layout(
            vec2(width, slot_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_min_size(vec2(width, slot_h));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(2.0);
                    let resp = Chip::new(active.label(lang))
                        .style(ChipStyle::Tonal)
                        .trailing("▾")
                        .enabled(!busy)
                        .show(ui);
                    if !busy {
                    use crate::gmk3_app::components::colors::{
                        STATE_HOVER_OPACITY, palette, with_alpha,
                    };
                    const MENU_W: f32 = 148.0;
                    const ITEM_H: f32 = 36.0;
                    let dark = ui.visuals().dark_mode;
                    let pal = palette(dark);
                    let frame = egui::Frame::new()
                        .fill(pal.surface_container_low)
                        .inner_margin(egui::Margin::symmetric(6, 6))
                        .corner_radius(egui::CornerRadius::same(10))
                        .stroke(egui::Stroke::new(
                            1.0,
                            with_alpha(pal.outline_variant, 0.7),
                        ))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 4],
                            blur: 12,
                            spread: 0,
                            color: egui::Color32::from_rgba_unmultiplied(
                                0,
                                0,
                                0,
                                if dark { 80 } else { 28 },
                            ),
                        });
                    egui::Popup::menu(&resp)
                        .frame(frame)
                        .show(|ui| {
                            ui.set_min_width(MENU_W);
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for tab in tabs {
                                let selected = *tab == active;
                                let (rect, item) = ui.allocate_exact_size(
                                    egui::vec2(MENU_W, ITEM_H),
                                    egui::Sense::click(),
                                );
                                let item = item.on_hover_cursor(egui::CursorIcon::PointingHand);
                                if selected {
                                    ui.painter().rect_filled(
                                        rect,
                                        egui::CornerRadius::same(8),
                                        pal.primary_container,
                                    );
                                } else if item.hovered() {
                                    ui.painter().rect_filled(
                                        rect,
                                        egui::CornerRadius::same(8),
                                        with_alpha(pal.primary, STATE_HOVER_OPACITY),
                                    );
                                }
                                let color = if selected {
                                    pal.on_primary_container
                                } else {
                                    pal.on_surface
                                };
                                ui.painter().text(
                                    egui::pos2(rect.left() + 12.0, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    tab.label(lang),
                                    egui::FontId::proportional(13.5),
                                    color,
                                );
                                if selected {
                                    ui.painter().text(
                                        egui::pos2(rect.right() - 12.0, rect.center().y),
                                        egui::Align2::RIGHT_CENTER,
                                        "✓",
                                        egui::FontId::proportional(13.5),
                                        color,
                                    );
                                }
                                if item.clicked() {
                                    picked = Some(*tab);
                                    ui.close();
                                }
                            }
                        });
                    }
                });
            },
        );
        if let Some(tab) = picked {
            self.ui.action_tab = Some(tab);
        }
    }

    pub(crate) fn draw_mobile_sheet(
        &mut self,
        ctx: &egui::Context,
        screen_rect: egui::Rect,
        geom: (egui::Rect, f32, f32, f32, f32),
    ) {
        let Some(tab) = self.ui.mobile_last_tab else {
            return;
        };
        let (rect, ease, target_h, min_h, max_h) = geom;

        egui::Area::new(egui::Id::unique("mobile_bottom_sheet"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(rect);
                ui.set_opacity(ease);

                let border_color = ui.visuals().widgets.noninteractive.bg_stroke.color;
                let frame = egui::Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .corner_radius(CornerRadius {
                        nw: 14,
                        ne: 14,
                        sw: 0,
                        se: 0,
                    })
                    .stroke(Stroke::new(1.0, border_color))
                    .inner_margin(egui::Margin::symmetric(12, 6));

                frame.show(ui, |ui| {
                    let inner_w = (rect.width() - 24.0).max(0.0);
                    let inner_h = (rect.height() - 12.0).max(0.0);
                    ui.set_min_size(vec2(inner_w, inner_h));
                    ui.set_max_size(vec2(inner_w, inner_h));

                    // 上边缘拖拽调节高度把手
                    let (handle_rect, handle_resp) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::drag());

                    if handle_resp.hovered() || handle_resp.dragged() {
                        ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
                    }
                    if handle_resp.dragged() {
                        let new_h = (target_h - handle_resp.drag_delta().y).clamp(min_h, max_h);
                        self.ui.mobile_sheet_ratio =
                            (new_h / screen_rect.height().max(1.0)).clamp(0.10, 0.90);
                    }

                    if ui.is_rect_visible(handle_rect) {
                        let pill_color = if handle_resp.dragged() || handle_resp.hovered() {
                            ui.visuals().strong_text_color().gamma_multiply(0.75)
                        } else {
                            ui.visuals().text_color().gamma_multiply(0.35)
                        };
                        let pill =
                            egui::Rect::from_center_size(handle_rect.center(), vec2(38.0, 4.0));
                        ui.painter()
                            .rect_filled(pill, CornerRadius::same(2), pill_color);
                    }

                    ui.separator();

                    // 顶部头槽：竖屏端待定区与分类下拉二选一，且高度相同。
                    // 构造中显示待定条（所有非页面 tab）；空闲时操作 tab 显示分类下拉。
                    if tab != MobileTab::Pages {
                        if self.actions.is_busy() {
                            let resp = crate::gmk3_app::actions::render::pending_bar(
                                ui,
                                &mut self.actions,
                                self.session.doc.active_monkey_mut(),
                                self.runtime.lang,
                                true,
                                self.ui.pending_point,
                            );
                            if resp.cancel {
                                self.cancel_construction();
                            } else {
                                self.finish_construction_if_done();
                            }
                            if let Some(method) = resp.wiki_method {
                                self.open_method_wiki(method);
                            }
                            ui.separator();
                        } else if tab == MobileTab::Act {
                            self.draw_mobile_action_header(ui);
                            ui.separator();
                        }
                    }

                    // 切换栏目时的轻微淡入上浮过渡
                    let sw = self.ui.mobile_switch_anim;
                    let sw_ease = 1.0 - (1.0 - sw).powi(3);
                    ui.set_opacity(ease * sw_ease);
                    let y_shift = (1.0 - sw_ease) * 10.0;
                    if y_shift > 0.01 {
                        ui.add_space(y_shift);
                    }

                    // 对象列表 / 属性栏自带纵向滚动；其余栏目套一层纵向滚动
                    match tab {
                        MobileTab::Objects => self.draw_object_list(ui),
                        MobileTab::Properties => self.draw_properties_panel(ui),
                        MobileTab::Act => {
                            let (_, active_tab) = self.action_tab_state();
                            if let Some(active_tab) = active_tab {
                                let avail_h = ui.available_height().max(0.0);
                                let mut picked = None;
                                egui::ScrollArea::vertical()
                                    .max_height(avail_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        picked =
                                            crate::gmk3_app::actions::render::mobile_actions(
                                                ui,
                                                &self.actions,
                                                self.session.doc.active_monkey(),
                                                self.runtime.lang,
                                                active_tab,
                                            );
                                    });
                                if let Some(action) = picked {
                                    if self.actions.is_busy() {
                                        self.cancel_construction();
                                    } else {
                                        self.arm_construction(action);
                                    }
                                }
                            } else {
                                ui.label(
                                    egui::RichText::new(Text::ActEmpty.text(self.runtime.lang))
                                        .weak(),
                                );
                            }
                        }
                        other => {
                            let avail_h = ui.available_height().max(0.0);
                            egui::ScrollArea::vertical()
                                .max_height(avail_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| match other {
                                    MobileTab::Pages => self.draw_pages_panel(ui),
                                    _ => {}
                                });
                        }
                    }
                });
            });
    }
}
