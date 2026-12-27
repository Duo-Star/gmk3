//! 代码页与 AI 占位页。

use super::super::*;
use super::widgets::draw_placeholder_pane;

/// 代码页右上角的解析错误覆盖层（不可手动关闭，成功应用后自动消失）。
pub(crate) fn draw_code_error_overlay(ui: &egui::Ui, diags: &[Diagnostic], lang: Lang) {
    let dark = ui.ctx().global_style().visuals.dark_mode;
    let pal = crate::gmk3_app::components::colors::palette(dark);
    let anchor = ui.max_rect().right_top() + vec2(-12.0, 12.0);
    let width = (ui.max_rect().width() - 24.0).clamp(200.0, 340.0);
    egui::Area::new(egui::Id::unique("code_error_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(anchor)
        .pivot(egui::Align2::RIGHT_TOP)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(pal.surface)
                .inner_margin(egui::Margin::symmetric(16, 12))
                .corner_radius(egui::CornerRadius::same(12))
                .stroke(egui::Stroke::new(1.0, pal.error))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(70),
                })
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.label(
                        egui::RichText::new(Text::CodeError.text(lang))
                            .size(14.0)
                            .strong()
                            .color(pal.error),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(Text::CodeErrorHint.text(lang))
                            .size(10.5)
                            .color(pal.on_surface_variant),
                    );
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .max_height(200.0)
                        .show(ui, |ui| {
                            for diag in diags {
                                ui.label(
                                    egui::RichText::new(diag.message(lang))
                                        .size(11.5)
                                        .color(pal.on_surface_variant),
                                );
                            }
                        });
                });
        });
}

impl Gmk3App {
    /// 全局页：代码编辑器。失焦自动应用，失败在右上角显示覆盖层。
    pub(crate) fn draw_code_pane(&mut self, ui: &mut egui::Ui) {
        // 每次重新进入代码页（且没有历史错误）时用当前文档规范化文本。
        if !self.ui.code_page.visible {
            self.ui.code_page.visible = true;
            if self.ui.code_page.error.is_none() {
                self.sync_code_text_from_doc();
            }
        }
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(8, 8))
            .show(ui, |ui| {
                self.ui.code_page.highlight.sync(&self.ui.code_page.text);
                let height = ui.available_height().max(1.0);
                let response = egui::ScrollArea::vertical()
                    .id_salt("code_page_scroll")
                    .max_height(height)
                    .min_scrolled_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        crate::gmk3_app::components::code_editor::CodeEditor::new(
                            &mut self.ui.code_page.text,
                            self.ui.code_page.highlight.colors(),
                        )
                        .id_salt("code_page_editor")
                        .desired_rows(1)
                        .min_height(height)
                        .line_numbers(true)
                        .show(ui)
                    })
                    .inner;
                if response.changed() {
                    self.ui.code_page.dirty = true;
                }
                if response.lost_focus() && self.ui.code_page.dirty {
                    self.apply_code_if_dirty();
                }
            });

        if let Some(diags) = &self.ui.code_page.error {
            draw_code_error_overlay(ui, diags, self.runtime.lang);
        }
    }

    /// 全局页占位：AI（待实现）。
    pub(crate) fn draw_ai_pane(&mut self, ui: &mut egui::Ui) {
        draw_placeholder_pane(
            ui,
            Text::Ai.text(self.runtime.lang),
            Text::AiPlaceholder.text(self.runtime.lang),
        );
    }
}

#[cfg(test)]
mod tests {
    use crate::lang::Lang;
    use crate::monkey::gmk::{DiagKind, Diagnostic};

    #[test]
    fn code_error_overlay_renders_headless() {
        let diag = Diagnostic {
            line: 3,
            col: 2,
            kind: DiagKind::UnknownMethod("d_zzz".to_owned()),
        };
        for lang in Lang::ALL {
            let ctx = eframe::egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                eframe::egui::CentralPanel::default().show(ui, |ui| {
                    super::draw_code_error_overlay(ui, std::slice::from_ref(&diag), lang);
                });
            });
            out.drop_without_applying_deltas();
        }
    }
}
