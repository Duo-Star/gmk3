// src/gmk3_app/components/checkbox.rs
//! Material 3 风格复选框：18dp 圆角方框 + 打钩动画 + 状态层与按压阴影。

use eframe::egui;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Response, Sense, Stroke, StrokeKind, Ui,
    pos2, vec2,
};

use super::colors::{
    STATE_HOVER_OPACITY, STATE_PRESSED_OPACITY, palette, with_alpha,
};

/// 方框边长（M3 18dp）。
const BOX: f32 = 18.0;
/// 方框与文字的间距。
const GAP: f32 = 8.0;
/// 行高。
const HEIGHT: f32 = 24.0;
/// 方框圆角（M3 2dp）。
const RADIUS: u8 = 2;
/// 打钩动画时长（秒）。
const ANIM_SECS: f32 = 0.16;

/// Material 3 复选框。
pub struct M3Checkbox<'a> {
    checked: &'a mut bool,
    label: &'a str,
    enabled: bool,
}

impl<'a> M3Checkbox<'a> {
    pub fn new(checked: &'a mut bool, label: &'a str) -> Self {
        Self {
            checked,
            label,
            enabled: true,
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let pal = palette(ui.visuals().dark_mode);
        let font = FontId::proportional(14.0);
        let text_w = ui
            .painter()
            .layout_no_wrap(self.label.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x;
        let (rect, mut response) =
            ui.allocate_exact_size(vec2(BOX + GAP + text_w, HEIGHT), Sense::click());
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let enabled = self.enabled && ui.is_enabled();
        if enabled && response.clicked() {
            *self.checked = !*self.checked;
            response.mark_changed();
        }

        let t = ui
            .ctx()
            .animate_bool_with_time(response.id.with("check"), *self.checked, ANIM_SECS);
        let pressed = response.is_pointer_button_down_on();
        let hovered = response.hovered();

        let box_rect = egui::Rect::from_min_size(
            pos2(rect.left(), rect.center().y - BOX * 0.5),
            vec2(BOX, BOX),
        );
        let painter = ui.painter();

        // 按压阴影：两层低透明度圆角矩形，营造轻微投影
        if enabled && pressed {
            painter.rect_filled(
                box_rect.expand(3.0).translate(vec2(0.0, 1.0)),
                CornerRadius::same(6),
                Color32::from_black_alpha(12),
            );
            painter.rect_filled(
                box_rect.expand(1.5).translate(vec2(0.0, 0.5)),
                CornerRadius::same(4),
                Color32::from_black_alpha(18),
            );
        }

        // 状态层（M3：40dp 圆形，选中时用 primary，未选中用 on-surface）
        let layer_color = if *self.checked { pal.primary } else { pal.on_surface };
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
            painter.circle_filled(
                box_rect.center(),
                18.0,
                with_alpha(layer_color, alpha),
            );
        }

        // 方框：选中时填充 primary，未选中时描边
        if t > 0.001 {
            painter.rect_filled(
                box_rect,
                CornerRadius::same(RADIUS),
                with_alpha(pal.primary, t * if enabled { 1.0 } else { 0.38 }),
            );
        }
        if t < 0.999 {
            painter.rect_stroke(
                box_rect,
                CornerRadius::same(RADIUS),
                Stroke::new(
                    2.0,
                    with_alpha(
                        pal.on_surface_variant,
                        (1.0 - t) * if enabled { 1.0 } else { 0.38 },
                    ),
                ),
                StrokeKind::Inside,
            );
        }

        // 打钩：按进度描边（左中 → 底点 → 右上）
        if t > 0.001 {
            let p0 = pos2(box_rect.left() + BOX * 0.26, box_rect.top() + BOX * 0.52);
            let p1 = pos2(box_rect.left() + BOX * 0.44, box_rect.top() + BOX * 0.71);
            let p2 = pos2(box_rect.left() + BOX * 0.75, box_rect.top() + BOX * 0.31);
            let stroke = Stroke::new(
                2.0,
                with_alpha(pal.on_primary, if enabled { 1.0 } else { 0.5 }),
            );
            draw_progress_polyline(painter, &[p0, p1, p2], t, stroke);
        }

        // 文字
        let text_color = if enabled {
            pal.on_surface
        } else {
            with_alpha(pal.on_surface, 0.38)
        };
        painter.text(
            pos2(box_rect.right() + GAP, rect.center().y),
            Align2::LEFT_CENTER,
            self.label,
            font,
            text_color,
        );

        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

/// 按进度绘制折线（0..=1）。
fn draw_progress_polyline(
    painter: &egui::Painter,
    points: &[egui::Pos2],
    progress: f32,
    stroke: Stroke,
) {
    let total: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut remaining = total * progress.clamp(0.0, 1.0);
    for w in points.windows(2) {
        if remaining <= 0.0 {
            break;
        }
        let seg = w[0].distance(w[1]);
        if seg <= f32::EPSILON {
            continue;
        }
        if remaining >= seg {
            painter.line_segment([w[0], w[1]], stroke);
            remaining -= seg;
        } else {
            let p = w[0] + (w[1] - w[0]) * (remaining / seg);
            painter.line_segment([w[0], p], stroke);
            break;
        }
    }
}

/// 便捷函数。
pub fn checkbox(ui: &mut Ui, checked: &mut bool, label: &str) -> Response {
    M3Checkbox::new(checked, label).show(ui)
}

#[cfg(test)]
mod tests {
    use super::M3Checkbox;

    #[test]
    fn checkbox_renders_headless() {
        let ctx = eframe::egui::Context::default();
        let mut checked = false;
        let out = ctx.run_ui(Default::default(), |ui| {
            eframe::egui::CentralPanel::default().show(ui, |ui| {
                let resp = M3Checkbox::new(&mut checked, "显示坐标轴").show(ui);
                assert!(resp.rect.width() > 0.0 && resp.rect.height() > 0.0);
            });
        });
        out.drop_without_applying_deltas();
        assert!(!checked);
    }
}
