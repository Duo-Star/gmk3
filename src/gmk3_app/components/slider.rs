// src/gmk3_app/components/slider.rs
//! Material 2 风格 Slider：细轨道 + 圆形滑块 + 状态层与按压阴影。
//!
//! - 轨道宽度在实例化时指定（不占满整行）；
//! - 可选「基准点」：拖到附近会吸附，并在轨道内用小珠标记（已划过为浅主题色，
//!   未划过为更深的未激活色）；
//! - 右侧数值框可直接编辑（拖动 / 点击键入）。

use std::ops::RangeInclusive;

use eframe::egui;
use egui::{Align2, Color32, CursorIcon, FontId, Response, Sense, Stroke, Ui, pos2, vec2};

use super::colors::{STATE_HOVER_OPACITY, STATE_PRESSED_OPACITY, mix, palette, with_alpha};

/// 行高（pt）。
const HEIGHT: f32 = 24.0;
/// 轨道粗细。
const TRACK: f32 = 4.0;
/// 滑块半径（M2 圆形 thumb）。
const THUMB: f32 = 7.0;
/// 轨道与标签的间距。
const GAP: f32 = 8.0;
/// 右侧数值框宽度。
const VALUE_W: f32 = 52.0;
/// 数值框与标签的间距。
const VALUE_GAP: f32 = 4.0;
/// 基准点吸附半径（屏幕像素）。
const SNAP_PX: f32 = 6.0;

/// Material 2 风格 Slider。
pub struct M3Slider<'a> {
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    width: f32,
    label: Option<&'a str>,
    show_value: bool,
    snap: Option<f32>,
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
            snap: None,
            id_salt: "m3_slider",
        }
    }

    /// 轨道宽度（不含右侧标签 / 数值框），默认 140。
    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(60.0);
        self
    }

    /// 右侧标签文字。
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    /// 是否显示可编辑的数值框（默认显示）。
    pub fn show_value(mut self, show: bool) -> Self {
        self.show_value = show;
        self
    }

    /// 基准点：拖到附近吸附，并在轨道内加小珠标记。
    pub fn snap_to(mut self, value: f32) -> Self {
        self.snap = Some(value);
        self
    }

    /// 控件 ID 盐（同一标签多个实例时用于区分）。
    pub fn id_salt(mut self, id_salt: &'a str) -> Self {
        self.id_salt = id_salt;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let Self {
            value,
            range,
            width,
            label,
            show_value,
            snap,
            id_salt,
        } = self;
        let pal = palette(ui.visuals().dark_mode);
        let font = FontId::proportional(13.0);
        let (min, max) = (*range.start(), *range.end());
        let span = (max - min).max(f32::EPSILON);

        let label_w = label
            .map(|l| {
                ui.painter()
                    .layout_no_wrap(l.to_owned(), font.clone(), Color32::WHITE)
                    .size()
                    .x
            })
            .unwrap_or(0.0);
        let trailing = (if label.is_some() { GAP + label_w } else { 0.0 })
            + if show_value {
                VALUE_GAP + VALUE_W
            } else {
                0.0
            };
        let (rect, _) = ui.allocate_exact_size(vec2(width + trailing, HEIGHT), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return ui.allocate_response(egui::Vec2::ZERO, Sense::hover());
        }

        // 轨道命中区（整行高，便于抓取）
        let track_hit = egui::Rect::from_min_max(
            pos2(rect.left(), rect.top()),
            pos2(rect.left() + width, rect.bottom()),
        );
        let id = ui.scope_id().with((id_salt, label.unwrap_or_default()));
        let mut response = ui.interact(track_hit, id, Sense::click_and_drag());
        let enabled = ui.is_enabled();

        // 拖动 / 点击改值（带基准点吸附）
        if enabled && (response.dragged() || response.clicked()) {
            if let Some(pos) = response.interact_pointer_pos() {
                let t = ((pos.x - track_hit.left()) / track_hit.width()).clamp(0.0, 1.0);
                let mut new = (min + t * span).clamp(min, max);
                if let Some(s) = snap {
                    let eps = span * SNAP_PX / width;
                    if (new - s).abs() <= eps {
                        new = s;
                    }
                }
                if (new - *value).abs() > f32::EPSILON {
                    *value = new;
                    response.mark_changed();
                }
            }
        }

        let t = ((*value - min) / span).clamp(0.0, 1.0);
        let track_rect = egui::Rect::from_center_size(
            pos2(rect.left() + width * 0.5, rect.center().y),
            vec2(width, TRACK),
        );
        let thumb_center = pos2(track_rect.left() + t * track_rect.width(), track_rect.center().y);
        let hovered = response.hovered();
        let pressed = response.is_pointer_button_down_on();

        let active = if enabled {
            pal.primary
        } else {
            with_alpha(pal.on_surface, 0.38)
        };
        let painter = ui.painter();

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

        // 基准点小珠：已划过用浅主题色，未划过用更深的未激活色
        if let Some(s) = snap {
            let st = ((s - min) / span).clamp(0.0, 1.0);
            let sx = track_rect.left() + st * track_rect.width();
            let bead = if *value >= s {
                mix(active, Color32::WHITE, 0.55)
            } else {
                with_alpha(pal.on_surface_variant, 0.8)
            };
            painter.circle_filled(pos2(sx, track_rect.center().y), 1.5, bead);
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
            painter.circle_stroke(
                thumb_center,
                THUMB,
                Stroke::new(0.5, with_alpha(Color32::WHITE, 0.25)),
            );
        }

        // 标签
        let mut x = track_rect.right() + GAP;
        if let Some(label) = label {
            let color = if enabled {
                pal.on_surface
            } else {
                with_alpha(pal.on_surface, 0.38)
            };
            painter.text(
                pos2(x, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                font.clone(),
                color,
            );
            x += label_w + VALUE_GAP;
        }

        // 可编辑数值框：直接复用 M3DragValue（透明底 + 主题色文字 + 底边细线）
        if show_value {
            let value_rect = egui::Rect::from_center_size(
                pos2(x + VALUE_W * 0.5, rect.center().y),
                vec2(VALUE_W, HEIGHT),
            );
            let mut tmp = f64::from(*value);
            let minf = f64::from(min);
            let maxf = f64::from(max);
            // 子 UI 只负责把 DragValue 放到已分配的 value_rect 里；
            // 用 new_child 而不是 scope_builder，避免再次推进父游标。
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(value_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            let r = super::drag_value::M3DragValue::new(&mut tmp)
                .speed(0.01)
                .range(minf..=maxf)
                .show(&mut child);
            if r.changed() {
                *value = tmp as f32;
                response.mark_changed();
            }
        }

        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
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
                    .width(96.0)
                    .label("粗细")
                    .snap_to(1.0)
                    .show(ui);
                assert!(resp.rect.width() > 0.0 && resp.rect.height() > 0.0);
            });
        });
        out.drop_without_applying_deltas();
        assert_eq!(value, 1.25);
    }
}
