//! 构造详情弹窗。

use super::super::super::*;

impl Gmk3App {
    /// 构造详情弹窗：当前占位，后续从方法注册表取词条。
    #[allow(deprecated)] // egui::Id::new：Modal 稳定 ID
    pub(crate) fn draw_construction_details(&mut self, ctx: &egui::Context) {
        let Some(head) = self.ui.construction_details else {
            return;
        };
        let Some(stmt) = self.session.doc.active_monkey().stmt_of(head) else {
            self.ui.construction_details = None;
            return;
        };
        let alias = stmt.method.def().alias(self.runtime.lang).to_owned();
        let method = stmt.method.def().name.to_owned();

        let mut open = true;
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

        let modal = egui::Modal::new(egui::Id::new("construction_details_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(
                    egui::RichText::new(Text::ConstructionDetails.text(self.runtime.lang))
                        .size(20.0)
                        .strong()
                        .color(pal.on_surface),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(alias)
                        .size(14.0)
                        .color(pal.on_surface_variant),
                );
                ui.label(
                    egui::RichText::new(method)
                        .monospace()
                        .size(11.5)
                        .color(pal.on_surface_variant),
                );
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(Text::DetailsPlaceholder.text(self.runtime.lang))
                        .size(13.0)
                        .color(pal.on_surface),
                );
                ui.add_space(16.0);
                use crate::gmk3_app::components::chips::Chip;
                if Chip::new(Text::Confirm.text(self.runtime.lang)).show(ui).clicked() {
                    open = false;
                }
            });

        if modal.should_close() {
            open = false;
        }
        if !open {
            self.ui.construction_details = None;
        }
    }
}
