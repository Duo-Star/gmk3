//! 竖屏布局：底部栏、BottomSheet、页面 hub 与移动端图表/视图管理。

use super::super::*;
use super::widgets::mobile_page_tab_label;

impl Gmk3App {
    /// 移动端「页面」sheet：顶部子标签页；视图/图表切换与管理都走总览页。
    pub(crate) fn draw_pages_panel(&mut self, ui: &mut egui::Ui) {
        use crate::gmk3_app::components::tabbar;

        let tabs = [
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
            MobilePageTab::Overview => self.draw_mobile_overview_content(ui),
            MobilePageTab::Code => self.draw_code_pane(ui),
            MobilePageTab::Ai => self.draw_ai_pane(ui),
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

    /// 竖屏操作页顶部上下文头槽（固定高度单行）：左侧上下文标题 + 右侧分类按钮。
    fn draw_mobile_action_header(&mut self, ui: &mut egui::Ui) {
        use crate::gmk3_app::actions::{ActionTab, layout};
        use crate::gmk3_app::components::chips::Chip;
        let (ctx, active) = self.action_tab_state();
        let tabs = layout::tabs_for(ctx);
        let Some(active) = active else {
            return;
        };
        let lang = self.runtime.lang;
        let selected_name = self
            .actions
            .selected()
            .map(|id| self.session.doc.active_monkey().name_of(id).to_owned());
        let title = match (ctx, selected_name.as_deref()) {
            (Some(kind), Some(name)) => i18n::act_for_object(lang, i18n::kind(lang, kind), name),
            _ => Text::ActTabConstruct.text(lang).to_owned(),
        };

        let width = ui.available_width();
        let slot_h = crate::gmk3_app::actions::render::MOBILE_HEADER_HEIGHT;
        let (rect, _) = ui.allocate_exact_size(vec2(width, slot_h), Sense::hover());
        if width <= 0.0 {
            return;
        }
        let dark = ui.visuals().dark_mode;
        let pal = crate::gmk3_app::components::colors::palette(dark);

        // 先按分类按钮实际宽度预留右侧空间，标题裁剪在左侧不重叠。
        let chips_width: f32 = {
            let text_width = |text: &str| {
                ui.painter()
                    .layout_no_wrap(
                        text.to_owned(),
                        egui::FontId::proportional(13.0),
                        egui::Color32::WHITE,
                    )
                    .size()
                    .x
            };
            let widths = tabs
                .iter()
                .map(|tab| text_width(tab.label(lang)) + 2.0 * 12.0)
                .sum::<f32>();
            widths + 6.0 * tabs.len().saturating_sub(1) as f32
        };
        let chips_rect = egui::Rect::from_min_max(
            pos2(rect.left() + 2.0, rect.top()),
            pos2(rect.right() - 2.0, rect.bottom()),
        );

        // 左侧：上下文标题（如「构造」或「对「直线 l1」」），与右侧分类同一行垂直居中。
        let title_right = (rect.right() - 2.0 - chips_width - 8.0).max(rect.left() + 2.0);
        let title_rect = egui::Rect::from_min_max(
            pos2(rect.left() + 2.0, rect.top()),
            pos2(title_right, rect.bottom()),
        );
        let painter = ui.painter().with_clip_rect(title_rect);
        painter.text(
            pos2(rect.left() + 2.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            title,
            egui::FontId::proportional(16.0),
            pal.on_surface,
        );

        // 右侧：水平铺开紧凑 M3 filter chips（选中项 secondary-container 底、无对勾）。
        let mut chips = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("mobile_action_header_chips")
                .max_rect(chips_rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        chips.set_clip_rect(chips_rect);
        chips.spacing_mut().item_spacing.x = 6.0;
        let mut picked: Option<ActionTab> = None;
        for tab in tabs.iter().rev() {
            let selected = *tab == active;
            let resp = Chip::new(tab.label(lang))
                .compact()
                .selected(selected)
                .checkmark(false)
                .show(&mut chips);
            if resp.clicked() && !selected {
                picked = Some(*tab);
            }
        }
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
                    .inner_margin(egui::Margin {
                        left: 12,
                        right: 12,
                        top: 3,
                        bottom: 6,
                    });

                frame.show(ui, |ui| {
                    let inner_w = (rect.width() - 24.0).max(0.0);
                    let inner_h = (rect.height() - 9.0).max(0.0);
                    ui.set_min_size(vec2(inner_w, inner_h));
                    ui.set_max_size(vec2(inner_w, inner_h));
                    let content_gap = ui.spacing().item_spacing.y;
                    ui.spacing_mut().item_spacing.y = 0.0;

                    // 上边缘拖拽调节高度把手：压缩高度，让提手更贴近下方内容
                    let (handle_rect, handle_resp) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::drag());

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

                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing.y = content_gap;
                        // 顶部头槽：竖屏端待定区与上下文/分类头二选一，且高度相同。
                        // 构造中显示待定条（所有非页面 tab）；空闲时操作 tab 显示标题 + 分类按钮。
                        if tab != MobileTab::Pages {
                            if self.actions.is_busy() {
                                let resp = crate::gmk3_app::actions::render::pending_bar(
                                    ui,
                                    &mut self.actions,
                                    self.session.doc.active_monkey(),
                                    self.runtime.lang,
                                    true,
                                    self.ui.pending_point,
                                );
                                if resp.cancel {
                                    self.queue_command(AppCommand::CancelConstruction);
                                } else if resp.commit {
                                    self.queue_command(AppCommand::ConstructionCommit);
                                } else if let Some(slot) = resp.rewind {
                                    self.queue_command(AppCommand::ConstructionRewind(slot));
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
                                            self.queue_command(AppCommand::CancelConstruction);
                                        } else {
                                            self.queue_command(AppCommand::ArmConstruction(action));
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

                        // 竖屏总览右下角 MD2 浮动圆形按钮：新建图表并打开（不收起 sheet）。
                        if tab == MobileTab::Pages
                            && self.ui.mobile_page_tab == MobilePageTab::Overview
                        {
                            self.draw_mobile_overview_fab(ui);
                        }
                    });
                });
            });
    }

    /// 移动端总览右下角的 MD2 风格浮动圆形按钮：新建图表并打开。
    fn draw_mobile_overview_fab(&mut self, ui: &mut egui::Ui) {
        use crate::gmk3_app::components::colors::{palette, with_alpha};

        let inner = ui.max_rect();
        let center = egui::pos2(inner.right() - 44.0, inner.bottom() - 44.0);
        let fab_rect = egui::Rect::from_center_size(center, vec2(56.0, 56.0));
        let resp = ui
            .interact(
                fab_rect,
                ui.make_persistent_id("mobile_overview_new_geometry_fab"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(Text::NewGeometry.text(self.runtime.lang));
        if ui.is_rect_visible(fab_rect) {
            let dark = ui.visuals().dark_mode;
            let pal = palette(dark);
            let painter = ui.painter();
            // 阴影偏向右下角，并降低不透明度，保持轻量层次。
            let base = Color32::from_black_alpha(if dark { 64 } else { 24 });
            painter.circle_filled(center + vec2(4.0, 4.0), 28.0, base.gamma_multiply(0.55));
            painter.circle_filled(center + vec2(2.0, 2.0), 28.0, base);
            let pressed = resp.is_pointer_button_down_on();
            let bg = if pressed {
                pal.primary.gamma_multiply(0.88)
            } else {
                pal.primary
            };
            painter.circle_filled(center, 28.0, bg);
            if resp.hovered() {
                let overlay = if pressed { 0.16 } else { 0.08 };
                painter.circle_filled(center, 28.0, with_alpha(pal.on_primary, overlay));
            }
            let arm = 9.0;
            let stroke = Stroke::new(2.4, pal.on_primary);
            painter.line_segment(
                [
                    egui::pos2(center.x - arm, center.y),
                    egui::pos2(center.x + arm, center.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(center.x, center.y - arm),
                    egui::pos2(center.x, center.y + arm),
                ],
                stroke,
            );
        }
        if resp.clicked() {
            self.queue_new_geometry();
        }
    }
}
