//! 帮助 → 版本弹窗。

use super::super::super::*;

impl Gmk3App {
    /// 「帮助 → 版本」弹窗。
    #[allow(deprecated)] // egui::Id::new：Modal 稳定 ID
    pub(crate) fn draw_version_dialog(&mut self, ctx: &egui::Context) {
        if !self.ui.version_dialog {
            return;
        }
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
        let modal = egui::Modal::new(egui::Id::new("version_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(300.0);
                ui.label(
                    egui::RichText::new(Text::MenuVersion.text(self.runtime.lang))
                        .size(20.0)
                        .strong()
                        .color(pal.on_surface),
                );
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("gmk3 2026.12.16 duo")
                        .size(14.0)
                        .color(pal.on_surface_variant),
                );
                ui.add_space(16.0);
                use crate::gmk3_app::components::chips::Chip;
                if Chip::new(Text::Close.text(self.runtime.lang))
                    .show(ui)
                    .clicked()
                {
                    open = false;
                }
            });
        if modal.should_close() {
            open = false;
        }
        if !open {
            self.ui.version_dialog = false;
        }
    }
}
