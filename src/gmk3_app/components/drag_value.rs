// src/gmk3_app/components/drag_value.rs
//! Material 风 DragValue：透明底 + 主题色文字 + 较宽松的内边距。
//!
//! 行为完全复用 egui 原生 `DragValue`（拖动改值、点击键入、范围钳制），
//! 只重设视觉：常态无底色，悬停 / 按下用主题色的低透明度状态层，
//! 文字取主题色（默认 `primary`）。

use std::ops::RangeInclusive;

use eframe::egui;
use egui::{Color32, CornerRadius, Response, Stroke, Ui, vec2};

use super::colors::{STATE_HOVER_OPACITY, STATE_PRESSED_OPACITY, palette, with_alpha};

/// Material 风 DragValue。
pub struct M3DragValue<'a> {
    value: &'a mut f64,
    speed: f64,
    range: RangeInclusive<f64>,
    color: Option<Color32>,
}

impl<'a> M3DragValue<'a> {
    pub fn new(value: &'a mut f64) -> Self {
        Self {
            value,
            speed: 0.01,
            range: f64::NEG_INFINITY..=f64::INFINITY,
            color: None,
        }
    }

    /// 拖动灵敏度（越大越快）。
    pub fn speed(mut self, speed: f64) -> Self {
        self.speed = speed;
        self
    }

    /// 取值范围（拖动与键入都钳制）。
    pub fn range(mut self, range: RangeInclusive<f64>) -> Self {
        self.range = range;
        self
    }

    /// 文字颜色（默认主题色 `primary`）。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let dark = ui.visuals().dark_mode;
        let color = self.color.unwrap_or_else(|| palette(dark).primary);
        let hover = with_alpha(color, STATE_HOVER_OPACITY);
        let pressed = with_alpha(color, STATE_PRESSED_OPACITY);

        ui.scope(|ui| {
            {
                let visuals = ui.visuals_mut();
                // 文字统一用强调色（含键入编辑态）
                visuals.override_text_color = Some(color);
                // 常态透明；悬停 / 按下用强调色状态层
                visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
                visuals.widgets.inactive.bg_stroke = Stroke::NONE;
                visuals.widgets.hovered.weak_bg_fill = hover;
                visuals.widgets.hovered.bg_fill = hover;
                visuals.widgets.hovered.bg_stroke = Stroke::NONE;
                visuals.widgets.active.weak_bg_fill = pressed;
                visuals.widgets.active.bg_fill = pressed;
                visuals.widgets.active.bg_stroke = Stroke::NONE;
                for w in [
                    &mut visuals.widgets.inactive,
                    &mut visuals.widgets.hovered,
                    &mut visuals.widgets.active,
                ] {
                    w.corner_radius = CornerRadius::same(6);
                }
            }
            // 内边距略大于原生（原生为 (8, 2)）
            ui.spacing_mut().button_padding = vec2(10.0, 4.0);
            let response = ui.add(
                egui::DragValue::new(self.value)
                    .speed(self.speed)
                    .range(self.range),
            );

            // 底部细线：与文字同色、左右留边距（不是整条下划线）；拖动时加深
            let rect = response.rect;
            let inset = 6.0;
            let y = rect.bottom() - 3.0;
            let line_color = if response.dragged() {
                color
            } else {
                with_alpha(color, 0.45)
            };
            ui.painter().line_segment(
                [
                    egui::pos2(rect.left() + inset, y),
                    egui::pos2(rect.right() - inset, y),
                ],
                Stroke::new(1.0, line_color),
            );
            response
        })
        .inner
    }
}

/// 便捷函数。
pub fn drag_value(ui: &mut Ui, value: &mut f64) -> Response {
    M3DragValue::new(value).show(ui)
}

#[cfg(test)]
mod tests {
    use super::M3DragValue;

    #[test]
    fn drag_value_renders_headless() {
        let ctx = eframe::egui::Context::default();
        let mut value = 0.15;
        let out = ctx.run_ui(Default::default(), |ui| {
            eframe::egui::CentralPanel::default().show(ui, |ui| {
                let resp = M3DragValue::new(&mut value)
                    .speed(0.005)
                    .range(-100.0..=100.0)
                    .show(ui);
                assert!(resp.rect.width() > 0.0 && resp.rect.height() > 0.0);
            });
        });
        out.drop_without_applying_deltas();
        assert_eq!(value, 0.15);
    }
}
