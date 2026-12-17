//! 桌面操作栏 ribbon 绘制与构造 arm/cancel 接线。

use super::super::*;

impl Gmk3App {
    pub(crate) fn draw_act_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(2.0);
        if let Some(action) = crate::gmk3_app::actions::render::ribbon(
            ui,
            &self.actions,
            self.session.doc.active_monkey(),
            self.runtime.lang,
        ) {
            if self.actions.is_busy() {
                self.cancel_construction();
            } else {
                self.arm_construction(action);
            }
        }
    }
}
