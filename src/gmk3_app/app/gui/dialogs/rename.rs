//! 视图 / 图表重命名与图表删除确认弹窗。

use super::super::super::*;

impl Gmk3App {
    /// 标签页重命名弹窗。
    #[allow(deprecated)]
    pub(crate) fn draw_view_rename(&mut self, ctx: &egui::Context) {
        let Some((geometry, idx, mut name)) = self.ui.view_rename.take() else {
            return;
        };
        let exists = self
            .session
            .doc
            .geometry(&geometry)
            .is_some_and(|g| idx < g.views.views.len());
        if !exists {
            return;
        }
        let mut open = true;
        let mut confirm = false;
        let lang = self.runtime.lang;
        let dark = ctx.global_style().visuals.dark_mode;
        let pal = crate::gmk3_app::components::colors::palette(dark);
        let frame = egui::Frame::new()
            .fill(pal.surface)
            .inner_margin(egui::Margin::symmetric(20, 18))
            .corner_radius(egui::CornerRadius::same(16))
            .stroke(egui::Stroke::new(
                1.0,
                crate::gmk3_app::components::colors::with_alpha(pal.outline_variant, 0.6),
            ));
        let modal = egui::Modal::new(egui::Id::new("view_rename_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(320.0);
                ui.label(
                    egui::RichText::new(Text::Rename.text(lang))
                        .size(18.0)
                        .strong(),
                );
                ui.add_space(8.0);
                ui.label(Text::ViewName.text(lang));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .desired_width(f32::INFINITY)
                        .hint_text(Text::ViewName.text(lang)),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    confirm = true;
                }
                ui.add_space(12.0);
                use crate::gmk3_app::components::chips::Chip;
                ui.horizontal(|ui| {
                    if Chip::new(Text::Confirm.text(lang)).show(ui).clicked() {
                        confirm = true;
                    }
                    if Chip::new(Text::Cancel.text(lang)).show(ui).clicked() {
                        open = false;
                    }
                });
            });
        if modal.should_close() {
            open = false;
        }
        if confirm {
            let before = self.session.doc.clone();
            self.rename_view_in(&geometry, idx, &name);
            self.record_document_edit_to(before, "重命名视图", geometry.clone(), geometry);
        } else if open {
            self.ui.view_rename = Some((geometry, idx, name));
        }
    }

    /// 图表重命名弹窗。
    #[allow(deprecated)]
    pub(crate) fn draw_geometry_rename(&mut self, ctx: &egui::Context) {
        let Some((old_name, mut name)) = self.ui.geometry_rename.take() else {
            return;
        };
        if self.session.doc.geometry(&old_name).is_none() {
            return;
        }
        let mut open = true;
        let mut confirm = false;
        let lang = self.runtime.lang;
        let dark = ctx.global_style().visuals.dark_mode;
        let pal = crate::gmk3_app::components::colors::palette(dark);
        let frame = egui::Frame::new()
            .fill(pal.surface)
            .inner_margin(egui::Margin::symmetric(20, 18))
            .corner_radius(egui::CornerRadius::same(16))
            .stroke(egui::Stroke::new(
                1.0,
                crate::gmk3_app::components::colors::with_alpha(pal.outline_variant, 0.6),
            ));
        let modal = egui::Modal::new(egui::Id::new("geometry_rename_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(320.0);
                ui.label(
                    egui::RichText::new(Text::RenameGeometry.text(lang))
                        .size(18.0)
                        .strong(),
                );
                ui.add_space(8.0);
                ui.label(Text::GeometryName.text(lang));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .desired_width(f32::INFINITY)
                        .hint_text(Text::GeometryName.text(lang)),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    confirm = true;
                }
                ui.add_space(12.0);
                use crate::gmk3_app::components::chips::Chip;
                ui.horizontal(|ui| {
                    if Chip::new(Text::Confirm.text(lang)).show(ui).clicked() {
                        confirm = true;
                    }
                    if Chip::new(Text::Cancel.text(lang)).show(ui).clicked() {
                        open = false;
                    }
                });
            });
        if modal.should_close() {
            open = false;
        }
        if confirm {
            let before = self.session.doc.clone();
            let new_name = name.trim().to_owned();
            match self.session.doc.rename_geometry(&old_name, &name) {
                Ok(()) => {
                    self.reset_code_page();
                    self.record_document_edit_to(before, "重命名图表", old_name, new_name);
                }
                Err(_) => {
                    self.ui.geometry_rename = Some((old_name, name));
                }
            }
        } else if open {
            self.ui.geometry_rename = Some((old_name, name));
        }
    }

    /// 图表删除确认弹窗。
    #[allow(deprecated)]
    pub(crate) fn draw_geometry_delete(&mut self, ctx: &egui::Context) {
        let Some(name) = self.ui.geometry_delete.take() else {
            return;
        };
        let Some(view_count) = self
            .session
            .doc
            .geometry(&name)
            .map(|g| g.views.views.len())
        else {
            return;
        };
        let mut open = true;
        let mut confirmed = false;
        let lang = self.runtime.lang;
        let dark = ctx.global_style().visuals.dark_mode;
        let pal = crate::gmk3_app::components::colors::palette(dark);
        let frame = egui::Frame::new()
            .fill(pal.surface)
            .inner_margin(egui::Margin::symmetric(20, 18))
            .corner_radius(egui::CornerRadius::same(16))
            .stroke(egui::Stroke::new(
                1.0,
                crate::gmk3_app::components::colors::with_alpha(pal.outline_variant, 0.6),
            ));
        let modal = egui::Modal::new(egui::Id::new("geometry_delete_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(340.0);
                ui.label(
                    egui::RichText::new(Text::DeleteGeometry.text(lang))
                        .size(18.0)
                        .strong(),
                );
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(i18n::delete_geometry_hint(lang, &name, view_count))
                        .color(pal.on_surface_variant),
                );
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    use crate::gmk3_app::components::chips::{Chip, ChipStyle};
                    if Chip::new(Text::Cancel.text(lang)).show(ui).clicked() {
                        open = false;
                    }
                    if Chip::new(Text::Delete.text(lang))
                        .style(ChipStyle::Filled)
                        .color(pal.error)
                        .show(ui)
                        .clicked()
                    {
                        confirmed = true;
                        open = false;
                    }
                });
            });
        if modal.should_close() {
            open = false;
        }
        if confirmed {
            let before = self.session.doc.clone();
            let _ = self.session.doc.remove_geometry(&name);
            let redo_geometry = self.session.doc.active_geometry_name().to_owned();
            self.record_document_edit_to(before, "删除图表", name.clone(), redo_geometry);
            self.cancel_view_anim();
            self.reset_action_manager();
            self.ui.delete_confirm = None;
            self.ui.comment_edit = None;
            self.ui.literal_edit = None;
            self.ui.drag = None;
            self.ui.global_tab = None;
        } else if !open {
            self.ui.geometry_delete = None;
        } else {
            // 弹窗仍打开：把目标放回去，否则下一帧就自己消失了。
            self.ui.geometry_delete = Some(name);
        }
    }
}
