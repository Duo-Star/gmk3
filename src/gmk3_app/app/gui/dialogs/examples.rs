//! 示例选择弹窗辅助。

use super::super::super::*;

/// 示例文件的简介：取第一条非版本头的 `//` 注释。
pub(crate) fn example_summary(text: &str) -> Option<&str> {
    text.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix("//")?.trim();
        (!rest.is_empty() && !rest.starts_with("gmk3 ")).then_some(rest)
    })
}

/// 示例选择行。
pub(crate) fn example_row(
    ui: &mut egui::Ui,
    name: &str,
    summary: Option<&str>,
    pal: &crate::gmk3_app::components::colors::M3Colors,
) -> bool {
    let width = ui.available_width().max(1.0);
    let height = if summary.is_some() { 46.0 } else { 34.0 };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(8),
                crate::gmk3_app::components::colors::with_alpha(pal.primary, 0.08),
            );
        }
        let name_pos = if summary.is_some() {
            egui::pos2(rect.left() + 10.0, rect.top() + 8.0)
        } else {
            egui::pos2(rect.left() + 10.0, rect.center().y)
        };
        ui.painter().text(
            name_pos,
            if summary.is_some() {
                egui::Align2::LEFT_TOP
            } else {
                egui::Align2::LEFT_CENTER
            },
            name,
            egui::FontId::proportional(13.5),
            pal.on_surface,
        );
        if let Some(summary) = summary {
            ui.painter().text(
                egui::pos2(rect.left() + 10.0, rect.top() + 26.0),
                egui::Align2::LEFT_TOP,
                summary,
                egui::FontId::proportional(11.0),
                pal.on_surface_variant,
            );
        }
        ui.painter().text(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            "›",
            egui::FontId::proportional(14.0),
            pal.on_surface_variant,
        );
    }
    response.clicked()
}

impl Gmk3App {
    /// 「加载示例」选择弹窗：列出 examples/ 下自动内嵌的全部示例。
    #[allow(deprecated)] // egui::Id::new：Modal 稳定 ID
    pub(crate) fn draw_examples_picker(&mut self, ctx: &egui::Context) {
        if !self.ui.examples_picker {
            return;
        }
        let mut open = true;
        let mut chosen = None;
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

        let modal = egui::Modal::new(egui::Id::new("examples_picker_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                let width = (ctx.content_rect().width() * 0.85).clamp(300.0, 520.0);
                ui.set_width(width);
                ui.label(
                    egui::RichText::new(Text::LoadExample.text(self.runtime.lang))
                        .size(20.0)
                        .strong()
                        .color(pal.on_surface),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(Text::ExamplesHint.text(self.runtime.lang))
                        .color(pal.on_surface_variant),
                );
                ui.add_space(10.0);

                let max_h = (ctx.content_rect().height() * 0.55).clamp(180.0, 420.0);
                egui::ScrollArea::vertical()
                    .max_height(max_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (i, (name, text)) in EXAMPLES.iter().enumerate() {
                            if example_row(ui, name, example_summary(text), pal) {
                                chosen = Some(i);
                            }
                        }
                    });

                ui.add_space(12.0);
                use crate::gmk3_app::components::chips::Chip;
                if Chip::new(Text::Cancel.text(self.runtime.lang))
                    .show(ui)
                    .clicked()
                {
                    open = false;
                }
            });
        if modal.should_close() {
            open = false;
        }

        if let Some(i) = chosen {
            let rect = ctx.content_rect();
            let is_portrait = rect.height() > rect.width();
            self.queue_command(AppCommand::LoadExample {
                index: i,
                is_portrait,
            });
            open = false;
        }
        if !open {
            self.ui.examples_picker = false;
        }
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn example_summary_uses_first_comment() {
        assert_eq!(
            super::example_summary(
                "// gmk3 0.0.5\n// 布利安桑定理 -- 帕斯卡对偶\nA: d_xy_f_f 0 0\n"
            ),
            Some("布利安桑定理 -- 帕斯卡对偶")
        );
        assert_eq!(super::example_summary("// gmk3 0.0.5\n\n"), None);
        assert_eq!(
            super::example_summary("//\n// 演示根轴\n"),
            Some("演示根轴")
        );
        assert_eq!(super::example_summary("a: d_xy_f_f 0 0\n"), None);
    }
}
