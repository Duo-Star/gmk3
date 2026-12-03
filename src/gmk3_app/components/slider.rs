// src/gmk3_app/components/slider.rs
//! Material 2 风格 Slider：细轨道 + 圆形滑块 + 状态层与按压阴影。
//!
//! 轨道宽度在实例化时指定（不占满整行）；可选标签与数值显示在轨道右侧。

use std::ops::RangeInclusive;

use eframe::egui;
use egui::{Align2, Color32, CursorIcon, FontId, Response, Sense, Stroke, Ui, pos2, vec2};

use super::colors::{STATE_HOVER_OPACITY, STATE_PRESSED_OPACITY, palette, with_alpha};

/// 行高（pt）。
const HEIGHT: f32 = 24.0;
/// 轨道粗细。
const TRACK: f32 = 4.0;
/// 滑块半径（M2 圆形 thumb）。
const THUMB: f32 = 7.0;
/// 轨道与标签的间距。
const GAP: f32 = 10.0;

/// Material 2 风格 Slider。
pub struct M3Slider<'a> {
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    width: f32,
    label: Option<&'a str>,
    show_value: bool,
    id_salt: &'a str,
}

impl<'a> M3Slider<'a> {
    pub fn new(value: &'a mut f32, range: RangeInclusive<f32>) -> Self {
        Self {
            value,
            range,
            width: 140.0,
            label: None,
            show_value: true,
            id_salt: "m3_slider",
        }
    }

    /// 轨道宽度（不含标签），默认 140。
    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(60.0);
        self
    }

    /// 右侧标签文字。
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    /// 是否在标签后显示当前数值（默认显示）。
    pub fn show_value(mut self, show: bool) -> Self {
        self.show_value = show;
        self
    }

    /// 控件 ID 盐（同一标签多个实例时用于区分）。
    pub fn id_salt(mut self, id_salt: &'a str) -> Self {
        self.id_salt = id_salt;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let pal = palette(ui.visuals().dark_mode);
        let font = FontId::proportional(13.0);

        let value_text = if self.show_value {
            format_trimmed(*self.value)
        } else {
            String::new()
        };
        let label_w = self
            .label
            .map(|l| ui.painter().layout_no_wrap(l.to_owned(), font.clone(), Color32::WHITE).size().x)
            .unwrap_or(0.0);
        let value_w = if self.show_value {
            ui.painter()
                .layout_no_wrap(value_text.clone(), font.clone(), Color32::WHITE)
                .size()
                .x
        } else {
            0.0
        };
        let trailing = if self.label.is_some() || self.show_value {
            GAP + label_w + if self.show_value { 6.0 + value_w } else { 0.0 }
        } else {
            0.0
        };
        let (rect, _) =
            ui.allocate_exact_size(vec2(self.width + trailing, HEIGHT), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return ui.allocate_response(egui::Vec2::ZERO, Sense::hover());
        }

        // 轨道命中区（整行高，便于抓取）
        let track_hit = egui::Rect::from_min_max(
            pos2(rect.left(), rect.top()),
            pos2(rect.left() + self.width, rect.bottom()),
        );
        let id = ui
            .scope_id()
            .with((self.id_salt, self.label.unwrap_or_default()));
        let mut response = ui.interact(track_hit, id, Sense::click_and_drag());
        let enabled = ui.is_enabled();

        let (min, max) = (*self.range.start(), *self.range.end());
        let span = (max - min).max(f32::EPSILON);
        if enabled && (response.dragged() || response.clicked()) {
            if let Some(pos) = response.interact_pointer_pos() {
                let t = ((pos.x - track_hit.left()) / track_hit.width()).clamp(0.0, 1.0);
                let new = (min + t * span).clamp(min, max);
                if (new - *self.value).abs() > f32::EPSILON {
                    *self.value = new;
                    response.mark_changed();
                }
            }
        }

        let t = ((*self.value - min) / span).clamp(0.0, 1.0);
        let track_rect = egui::Rect::from_center_size(
            pos2(rect.left() + self.width * 0.5, rect.center().y),
            vec2(self.width, TRACK),
        );
        let thumb_center = pos2(track_rect.left() + t * track_rect.width(), track_rect.center().y);
        let hovered = response.hovered();
        let pressed = response.is_pointer_button_down_on();

        let painter = ui.painter();
        let active = if enabled { pal.primary } else { with_alpha(pal.on_surface, 0.38) };

        // 轨道：未填充段 + 已填充段
        painter.rect_filled(
            track_rect,
            egui::CornerRadius::same(2),
            if enabled {
                with_alpha(pal.on_surface_variant, 0.35)
            } else {
                with_alpha(pal.on_surface, 0.12)
            },
        );
        if t > 0.0 {
            painter.rect_filled(
                egui::Rect::from_min_size(track_rect.min, vec2(track_rect.width() * t, TRACK)),
                egui::CornerRadius::same(2),
                active,
            );
        }

        // 状态层（悬停 8% / 按下 10%）
        let layer_alpha = if !enabled {
            None
        } else if pressed {
            Some(STATE_PRESSED_OPACITY)
        } else if hovered {
            Some(STATE_HOVER_OPACITY)
        } else {
            None
        };
        if let Some(alpha) = layer_alpha {
            painter.circle_filled(thumb_center, THUMB + 6.0, with_alpha(pal.primary, alpha));
        }

        // 按压阴影：滑块下方的柔和投影
        if enabled && pressed {
            painter.circle_filled(
                thumb_center + vec2(0.0, 1.0),
                THUMB + 2.0,
                Color32::from_black_alpha(22),
            );
            painter.circle_filled(
                thumb_center + vec2(0.0, 0.5),
                THUMB + 1.0,
                Color32::from_black_alpha(14),
            );
        }

        // 滑块
        painter.circle_filled(thumb_center, THUMB, active);
        if enabled {
            painter.circle_stroke(thumb_center, THUMB, Stroke::new(0.5, with_alpha(Color32::WHITE, 0.25)));
        }

        // 标签与数值
        let mut x = track_rect.right() + GAP;
        if let Some(label) = self.label {
            let color = if enabled {
                pal.on_surface
            } else {
                with_alpha(pal.on_surface, 0.38)
            };
            painter.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, label, font.clone(), color);
            x += label_w + 6.0;
        }
        if self.show_value {
            painter.text(
                pos2(x, rect.center().y),
                Align2::LEFT_CENTER,
                value_text,
                font,
                if enabled { active } else { with_alpha(active, 0.5) },
            );
        }

        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

/// 数值显示：两位小数并去掉尾随零。
fn format_trimmed(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_owned()
    } else {
        s.to_owned()
    }
}

/// 便捷函数。
pub fn slider(ui: &mut Ui, value: &mut f32, range: RangeInclusive<f32>) -> Response {
    M3Slider::new(value, range).show(ui)
}

#[cfg(test)]
mod tests {
    use super::M3Slider;

    #[test]
    fn slider_renders_headless() {
        let ctx = eframe::egui::Context::default();
        let mut value = 1.25_f32;
        let out = ctx.run_ui(Default::default(), |ui| {
            eframe::egui::CentralPanel::default().show(ui, |ui| {
                let resp = M3Slider::new(&mut value, 0.75..=3.0)
                    .width(150.0)
                    .label("粗细")
                    .show(ui);
                assert!(resp.rect.width() > 0.0 && resp.rect.height() > 0.0);
            });
        });
        out.drop_without_applying_deltas();
        assert_eq!(value, 1.25);
    }
}
