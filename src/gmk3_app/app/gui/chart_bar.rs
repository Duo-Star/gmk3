//! 底部图表栏与全局标签页切换。

use super::super::*;
use super::widgets::{PanelToggle, chart_tab, panel_toggle};

impl Gmk3App {
    /// 底部图表栏（贯穿全宽）：几何图表切换 + 全局标签页。
    pub(crate) fn draw_chart_bar(&mut self, ui: &mut egui::Ui) {
        let mut switch: Option<String> = None;
        let mut new_geom = false;
        let mut geometry_menu: Option<(String, bool)> = None; // (图表名, 是否删除)
        let mut global_pick: Option<GlobalTab> = None;
        let mut toggle: Option<PanelToggle> = None;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // 最左侧：操作栏 / 对象栏 / 属性栏显隐二态切换按钮。
            let lang = self.runtime.lang;
            let panels = [
                (
                    PanelToggle::ActionBar,
                    Text::PanelActionBar.text(lang),
                    self.session.doc.show_action_bar,
                ),
                (
                    PanelToggle::ObjectList,
                    Text::PanelObjectList.text(lang),
                    self.session.doc.show_object_list,
                ),
                (
                    PanelToggle::Properties,
                    Text::PanelProperties.text(lang),
                    self.session.doc.show_properties,
                ),
            ];
            for (kind, name, visible) in panels {
                if panel_toggle(ui, kind, visible)
                    .on_hover_text(i18n::panel_toggle_hint(lang, name, visible))
                    .clicked()
                {
                    toggle = Some(kind);
                }
            }
            ui.add_space(8.0);

            let names: Vec<String> = self
                .session
                .doc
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

            // 「+」紧挨最后一个几何图表标签右侧。
            if chart_tab(ui, "+", false, 42.0)
                .on_hover_text(Text::NewGeometry.text(lang))
                .clicked()
            {
                new_geom = true;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for tab in GlobalTab::ALL.into_iter().rev() {
                    if chart_tab(
                        ui,
                        tab.label(self.runtime.lang),
                        self.ui.global_tab == Some(tab),
                        58.0,
                    )
                    .clicked()
                    {
                        global_pick = Some(tab);
                    }
                }
            });
        });

        if let Some(name) = switch {
            self.queue_switch_geometry(&name);
        }
        if new_geom {
            self.queue_new_geometry();
        }
        if let Some(kind) = toggle {
            // 代码页未应用修改先落盘，切换后同步代码文本。
            self.apply_code_if_dirty();
            let doc = &mut self.session.doc;
            match kind {
                PanelToggle::ActionBar => doc.show_action_bar = !doc.show_action_bar,
                PanelToggle::ObjectList => doc.show_object_list = !doc.show_object_list,
                PanelToggle::Properties => doc.show_properties = !doc.show_properties,
            }
            if self.code_page_visible()
                && !self.ui.code_page.dirty
                && self.ui.code_page.error.is_none()
            {
                self.sync_code_text_from_doc();
            }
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
