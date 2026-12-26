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
    underline: bool,
    padding: egui::Vec2,
    width: Option<f32>,
    formatter: Option<fn(f64) -> String>,
    /// 进入文本编辑态时使用的格式（未设置则沿用 `formatter`）。
    /// 用于「常态紧凑显示、编辑时显示完整精度」的数值 chip。
    edit_formatter: Option<fn(f64) -> String>,
    parser: Option<fn(&str) -> Option<f64>>,
}

impl<'a> M3DragValue<'a> {
    pub fn new(value: &'a mut f64) -> Self {
        Self {
            value,
            speed: 0.01,
            range: f64::NEG_INFINITY..=f64::INFINITY,
            color: None,
            underline: true,
            padding: vec2(10.0, 4.0),
            width: None,
            formatter: None,
            edit_formatter: None,
            parser: None,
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

    /// 是否绘制底部细线（嵌进 chip 时关掉）。
    pub fn underline(mut self, on: bool) -> Self {
        self.underline = on;
        self
    }

    /// 内边距。
    pub fn padding(mut self, padding: egui::Vec2) -> Self {
        self.padding = padding;
        self
    }

    /// 固定宽度（`None` = 按内容自适应）。
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// 自定义显示格式。
    pub fn formatter(mut self, formatter: fn(f64) -> String) -> Self {
        self.formatter = Some(formatter);
        self
    }

    /// 文本编辑态使用的格式（预览/拖动仍用 `formatter`）。
    pub fn edit_formatter(mut self, formatter: fn(f64) -> String) -> Self {
        self.edit_formatter = Some(formatter);
        self
    }

    /// 自定义文本解析。
    pub fn parser(mut self, parser: fn(&str) -> Option<f64>) -> Self {
        self.parser = Some(parser);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let Self {
            value,
            speed,
            range,
            color,
            underline,
            padding,
            width,
            formatter,
            edit_formatter,
            parser,
        } = self;
        let dark = ui.visuals().dark_mode;
        let color = color.unwrap_or_else(|| palette(dark).primary);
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
            ui.spacing_mut().button_padding = padding;
            let mut build_in = move |ui: &mut Ui| -> Response {
                // DragValue 内部使用当前 ui 的 next_auto_id 作为焦点 id；
                // 在同一个 ui 上先取这个 id 判断是否已进入键盘编辑态，切换显示/编辑格式。
                let drag_id = ui.next_auto_id();
                let editing = edit_formatter.is_some() && ui.memory(|m| m.has_focus(drag_id));
                let mut drag = egui::DragValue::new(&mut *value)
                    .speed(speed)
                    .range(range.clone());
                if let Some(display_fmt) = formatter {
                    if let Some(edit_fmt) = edit_formatter {
                        drag = drag.custom_formatter(move |v, _| {
                            if editing {
                                edit_fmt(v)
                            } else {
                                display_fmt(v)
                            }
                        });
                    } else {
                        drag = drag.custom_formatter(move |v, _| display_fmt(v));
                    }
                } else if let Some(edit_fmt) = edit_formatter {
                    drag = drag.custom_formatter(move |v, _| edit_fmt(v));
                }
                if let Some(parser) = parser {
                    drag = drag.custom_parser(move |text| parser(text));
                }
                ui.add(drag)
            };
            let response = match width {
                Some(width) => {
                    let main_dir = ui.layout().main_dir();
                    let height = ui.available_height();
                    ui.allocate_ui_with_layout(
                        vec2(width, height),
                        egui::Layout::centered_and_justified(main_dir),
                        |ui| build_in(ui),
                    )
                    .inner
                }
                None => build_in(ui),
            };

            if underline {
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
            }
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
