//! 桌面操作栏 ribbon 绘制与构造 arm/cancel 接线。

use super::super::*;

impl Gmk3App {
    /// 当前操作上下文与生效的一级分类。
    ///
    /// 构造进行中时固定到 armed 操作所属分类；其余情况优先保留用户选择，
    /// 若该分类在新上下文不存在则回退到第一个分类。
    pub(crate) fn action_tab_state(&self) -> (Option<GeoKind>, Option<crate::gmk3_app::actions::ActionTab>) {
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
        ui.add_space(2.0);
        let (_, tab) = self.action_tab_state();
        let tab = tab.unwrap_or(crate::gmk3_app::actions::ActionTab::Construct);
        if let Some(action) = crate::gmk3_app::actions::render::ribbon(
            ui,
            &self.actions,
            self.session.doc.active_monkey(),
            self.runtime.lang,
            tab,
        ) {
            if self.actions.is_busy() {
                self.cancel_construction();
            } else {
                self.arm_construction(action);
            }
        }
    }
}
