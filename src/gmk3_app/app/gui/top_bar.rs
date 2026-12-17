//! 顶栏：应用菜单与右侧状态。

use super::super::*;

impl Gmk3App {
    /// 1. 上方栏
    pub(crate) fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(action) = top_menu::top_menu(
                ui,
                self.runtime.lang,
                self.runtime.theme,
                !self.session.history.undo.is_empty(),
                !self.session.history.redo.is_empty(),
            ) {
                self.handle_top_menu(ui.ctx(), action);
            }
        });
    }
}
