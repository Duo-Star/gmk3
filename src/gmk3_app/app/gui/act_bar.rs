//! 桌面操作栏 ribbon 绘制与构造 arm/cancel 接线。

use super::super::*;

impl Gmk3App {
    /// 当前操作上下文与生效的一级分类。
    ///
    /// 构造进行中时固定到 armed 操作所属分类；其余情况优先保留用户选择，
    /// 若该分类在新上下文不存在则回退到第一个分类。
    pub(crate) fn action_tab_state(
        &self,
    ) -> (Option<GeoKind>, Option<crate::gmk3_app::actions::ActionTab>) {
        let ctx = self
            .actions
            .selected()
            .and_then(|id| self.session.doc.active_monkey().kind_of(id));
        let tabs = crate::gmk3_app::actions::layout::tabs_for(ctx);
        if tabs.is_empty() {
            return (ctx, None);
        }
        if let Some(action) = self.actions.armed_action() {
            let forced = crate::gmk3_app::actions::layout::action_tab(ctx, action);
            if tabs.contains(&forced) {
                return (ctx, Some(forced));
            }
        }
        let tab = self
            .ui
            .action_tab
            .filter(|t| tabs.contains(t))
            .unwrap_or(tabs[0]);
        (ctx, Some(tab))
    }

    pub(crate) fn draw_act_bar(&mut self, ui: &mut egui::Ui) {
        use crate::gmk3_app::actions::ActionTab;
        use crate::gmk3_app::actions::render::{self, category_divider, category_tabs};

        let (ctx, active) = self.action_tab_state();
        let tabs = crate::gmk3_app::actions::layout::tabs_for(ctx);
        let lang = self.runtime.lang;
        let busy = self.actions.is_busy();
        let row_h = render::RIBBON_H;
        let full_w = ui.available_width();
        let mut picked_tab = None;
        let mut clicked = None;

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let ribbon_w = if let Some(active_tab) = active {
                picked_tab = category_tabs(ui, tabs, active_tab, lang, busy, row_h);
                category_divider(ui, row_h);
                ui.add_space(8.0);
                (full_w - render::CAT_W - 1.0 - 8.0).max(1.0)
            } else {
                ui.add_space(8.0);
                (full_w - 8.0).max(1.0)
            };
            ui.allocate_ui_with_layout(
                vec2(ribbon_w, row_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    clicked = render::ribbon(
                        ui,
                        &self.actions,
                        self.session.doc.active_monkey(),
                        lang,
                        active.unwrap_or(ActionTab::Construct),
                    );
                },
            );
        });

        if let Some(tab) = picked_tab {
            self.ui.action_tab = Some(tab);
        }
        if let Some(action) = clicked {
            if self.actions.is_busy() {
                self.queue_command(AppCommand::CancelConstruction);
            } else {
                self.queue_command(AppCommand::ArmConstruction(action));
            }
        }
    }
}
