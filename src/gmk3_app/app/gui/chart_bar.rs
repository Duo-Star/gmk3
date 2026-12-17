//! 底部图表栏与全局标签页切换。

use super::super::*;
use super::widgets::chart_tab;

impl Gmk3App {
    /// 底部图表栏（贯穿全宽）：几何图表切换 + 全局标签页。
    pub(crate) fn draw_chart_bar(&mut self, ui: &mut egui::Ui) {
        let mut switch: Option<String> = None;
        let mut new_geom = false;
        let mut geometry_menu: Option<(String, bool)> = None; // (图表名, 是否删除)
        let mut global_pick: Option<GlobalTab> = None;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // 「+」固定在最左侧，与第一个页签之间留一点间距。
            if chart_tab(ui, "+", false, 42.0)
                .on_hover_text(Text::NewGeometry.text(self.runtime.lang))
                .clicked()
            {
                new_geom = true;
            }
            ui.add_space(8.0);

            let names: Vec<String> = self
                .session.doc
                .geometries()
                .iter()
                .map(|g| g.name.clone())
                .collect();
            let active_idx = self.session.doc.active_geometry_index();
            let can_pick_geometry = self.ui.global_tab.is_none();
            for (i, name) in names.iter().enumerate() {
                let selected = can_pick_geometry && active_idx == i;
                let resp = chart_tab(ui, name, selected, 58.0);
                resp.context_menu(|ui| {
                    if ui.button(Text::Rename.text(self.runtime.lang)).clicked() {
                        geometry_menu = Some((name.clone(), false));
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            names.len() > 1,
                            egui::Button::new(Text::Delete.text(self.runtime.lang)),
                        )
                        .clicked()
                    {
                        geometry_menu = Some((name.clone(), true));
                        ui.close();
                    }
                });
                if resp.clicked() {
                    switch = Some(name.clone());
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for tab in GlobalTab::ALL.into_iter().rev() {
                    if chart_tab(ui, tab.label(self.runtime.lang), self.ui.global_tab == Some(tab), 58.0)
                        .clicked()
                    {
                        global_pick = Some(tab);
                    }
                }
            });
        });

        if let Some(name) = switch {
            self.switch_geometry(&name);
        }
        if new_geom {
            self.new_geometry();
        }
        if let Some((name, delete)) = geometry_menu {
            // 代码页可能刚改过图表列表；先落盘再按名字确认。
            self.apply_code_if_dirty();
            if self.session.doc.geometry(&name).is_some() {
                if delete {
                    self.ui.geometry_delete = Some(name);
                } else {
                    self.ui.geometry_rename = Some((name.clone(), name));
                }
            }
        }
        if let Some(tab) = global_pick {
            self.enter_global_tab(tab);
        }
    }
}
