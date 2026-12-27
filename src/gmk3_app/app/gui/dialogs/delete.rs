//! 删除确认弹窗辅助绘制。

use super::super::super::*;

impl Gmk3App {
    /// 删除确认弹窗（Material 风格）：圆角表面、破坏性配色标签、Chips 按钮。
    #[allow(deprecated)] // egui::Id::new：Modal 稳定 ID
    pub(crate) fn draw_delete_confirm(&mut self, ctx: &egui::Context) {
        let Some(id) = self.ui.delete_confirm else {
            return;
        };
        let preview = self
            .session
            .doc
            .active_monkey()
            .remove_preview_ids(id)
            .unwrap_or_default();
        let mut open = true;
        let mut confirmed = false;

        let dark = ctx.global_style().visuals.dark_mode;
        let pal = crate::gmk3_app::components::colors::palette(dark);
        let frame = egui::Frame::new()
            .fill(pal.surface)
            .inner_margin(egui::Margin::symmetric(20, 18))
            .corner_radius(egui::CornerRadius::same(16))
            .stroke(egui::Stroke::new(
                1.0,
                crate::gmk3_app::components::colors::with_alpha(pal.outline_variant, 0.6),
            ))
            .shadow(egui::epaint::Shadow {
                offset: [0, 10],
                blur: 30,
                spread: 0,
                color: egui::Color32::from_black_alpha(80),
            });

        egui::Modal::new(egui::Id::new("delete_confirm_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(340.0);
                ui.label(
                    egui::RichText::new(Text::DeleteTitle.text(self.runtime.lang))
                        .size(20.0)
                        .strong()
                        .color(pal.on_surface),
                );
                ui.add_space(4.0);
                if preview.len() <= 1 {
                    ui.label(
                        egui::RichText::new(Text::DeleteNoDeps.text(self.runtime.lang))
                            .color(pal.on_surface_variant),
                    );
                } else {
                    ui.label(
                        egui::RichText::new(i18n::delete_dependents(
                            self.runtime.lang,
                            preview.len(),
                        ))
                        .color(pal.on_surface_variant),
                    );
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .max_height(180.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                let monkey = self.session.doc.active_monkey();
                                for oid in &preview {
                                    let spec = Self::telescope_spec(
                                        monkey,
                                        &self.actions,
                                        self.runtime.lang,
                                        *oid,
                                        dark,
                                    );
                                    let _ = crate::gmk3_app::telescope::telescope(ui, &spec);
                                }
                            });
                        });
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    use crate::gmk3_app::components::chips::{Chip, ChipStyle};
                    if Chip::new(Text::Cancel.text(self.runtime.lang))
                        .show(ui)
                        .clicked()
                    {
                        open = false;
                    }
                    if Chip::new(Text::Delete.text(self.runtime.lang))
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

        if confirmed {
            self.ui.delete_confirm = None;
            self.queue_command(AppCommand::DeleteObject(id));
        } else if !open {
            self.ui.delete_confirm = None;
        }
    }
}
