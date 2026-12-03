// src/gmk3_app/components/select.rs
//! Material 3 风格下拉选择：outline 触发按钮 + 灰色阴影弹层。
//!
//! 下拉项无图标、无选中状态指示；选中结果由调用方处理。

use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, FontId, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::colors::{STATE_HOVER_OPACITY, palette, with_alpha};

/// 触发按钮高度。
const TRIGGER_H: f32 = 34.0;
/// 下拉项高度。
const ITEM_H: f32 = 32.0;
/// 圆角。
const RADIUS: u8 = 8;

/// Material 3 下拉选择。
pub struct M3Select<'a> {
    current: &'a str,
    options: &'a [&'a str],
    width: f32,
}

impl<'a> M3Select<'a> {
    pub fn new(current: &'a str, options: &'a [&'a str]) -> Self {
        Self {
            current,
            options,
            width: 180.0,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(90.0);
        self
    }

    /// 绘制；返回本帧被选中的下标。
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let pal = palette(ui.visuals().dark_mode);
        let font = FontId::proportional(13.0);
        let (rect, response) =
            ui.allocate_exact_size(vec2(self.width, TRIGGER_H), Sense::click());
        if !ui.is_rect_visible(rect) {
            return None;
        }
        let response = response.on_hover_cursor(CursorIcon::PointingHand);

        // 触发按钮：outline 风格
        let painter = ui.painter();
        if response.hovered() {
            painter.rect_filled(
                rect,
                CornerRadius::same(RADIUS),
                with_alpha(pal.primary, STATE_HOVER_OPACITY),
            );
        }
        painter.rect_stroke(
            rect,
            CornerRadius::same(RADIUS),
            Stroke::new(1.0, pal.outline_variant),
            StrokeKind::Inside,
        );
        painter.text(
            pos2(rect.left() + 12.0, rect.center().y),
            Align2::LEFT_CENTER,
            self.current,
            font.clone(),
            pal.on_surface,
        );
        // 自绘下拉箭头
        let cx = rect.right() - 16.0;
        let cy = rect.center().y;
        let arrow = Stroke::new(1.2, pal.on_surface_variant);
        painter.line_segment([pos2(cx - 4.0, cy - 2.0), pos2(cx, cy + 2.0)], arrow);
        painter.line_segment([pos2(cx, cy + 2.0), pos2(cx + 4.0, cy - 2.0)], arrow);

        // 弹层：灰色阴影 + 圆角表面
        let inner_w = self.width - 12.0;
        let frame = egui::Frame::new()
            // 与整体界面背景一致
            .fill(ui.visuals().panel_fill)
            .inner_margin(egui::Margin::symmetric(6, 6))
            .corner_radius(CornerRadius::same(10))
            .stroke(Stroke::new(1.0, with_alpha(pal.outline_variant, 0.7)))
            .shadow(egui::epaint::Shadow {
                offset: [0, 4],
                blur: 12,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(96, 96, 96, 45),
            });

        let mut clicked = None;
        egui::Popup::menu(&response)
            .frame(frame)
            .width(self.width)
            .show(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (i, name) in self.options.iter().enumerate() {
                    let (item_rect, item_resp) =
                        ui.allocate_exact_size(vec2(inner_w, ITEM_H), Sense::click());
                    if item_resp.hovered() {
                        ui.painter().rect_filled(
                            item_rect,
                            CornerRadius::same(6),
                            with_alpha(pal.primary, STATE_HOVER_OPACITY),
                        );
                    }
                    ui.painter().text(
                        pos2(item_rect.left() + 8.0, item_rect.center().y),
                        Align2::LEFT_CENTER,
                        *name,
                        font.clone(),
                        pal.on_surface,
                    );
                    if item_resp.clicked() {
                        clicked = Some(i);
                        ui.close();
                    }
                }
            });

        clicked
    }
}

/// 便捷函数。
pub fn select<'a>(
    ui: &mut Ui,
    current: &'a str,
    options: &'a [&'a str],
) -> Option<usize> {
    M3Select::new(current, options).show(ui)
}

#[cfg(test)]
mod tests {
    use super::M3Select;

    #[test]
    fn select_renders_headless() {
        let ctx = eframe::egui::Context::default();
        let options = ["Gruvbox 夜间", "Gruvbox 日间"];
        let out = ctx.run_ui(Default::default(), |ui| {
            eframe::egui::CentralPanel::default().show(ui, |ui| {
                let clicked = M3Select::new(options[0], &options).width(200.0).show(ui);
                assert!(clicked.is_none());
            });
        });
        out.drop_without_applying_deltas();
    }
}
