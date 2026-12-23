//! 顶栏：应用菜单与右侧操作分类 tab。

use super::super::*;
use super::widgets::chart_tab;

impl Gmk3App {
    /// 1. 上方栏
    pub(crate) fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        let (ctx, active) = self.action_tab_state();
        let tabs = crate::gmk3_app::actions::layout::tabs_for(ctx);
        let screen = ui.ctx().content_rect();
        let is_portrait = screen.height() > screen.width();
        let show_tabs = !is_portrait && !self.page_mode() && !tabs.is_empty();
        let busy = self.actions.is_busy();
        let mut picked = None;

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
            if show_tabs {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for tab in tabs.iter().rev() {
                        let selected = active == Some(*tab);
                        if chart_tab(ui, tab.label(self.runtime.lang), selected, 58.0).clicked()
                            && !busy
                        {
                            picked = Some(*tab);
                        }
                    }
                });
            }
        });
        if let Some(tab) = picked {
            self.ui.action_tab = Some(tab);
        }
    }
}
