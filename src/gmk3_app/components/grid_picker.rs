// src/gmk3_app/components/grid_picker.rs
//! 画布网格类型选择器：5 个互斥的纯矢量图标按钮。
//!
//! 替代旧的下拉选择框，顺序与 `GridMode::ALL` 一致：
//! 空白 / 主要网格 / 主要和次要网格 / 点状网格 / 正三角网格。
//! 选中项以主题色圆形淡底 + 主题色图标表示，未选中项为弱化中性色；
//! 悬停有状态层与文字提示，点击只切换单选，不修改其他画布属性。

use eframe::egui::{
    Color32, CornerRadius, CursorIcon, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    pos2, vec2,
};

use super::colors::{STATE_HOVER_OPACITY, STATE_PRESSED_OPACITY, palette, with_alpha};
use crate::canvas::plotter::GridMode;
use crate::i18n;
use crate::lang::Lang;

const BUTTON_SIZE: f32 = 38.0;
const ICON_SIZE: f32 = 20.0;
const ICON_HALF: f32 = ICON_SIZE * 0.5;

/// 绘制网格类型图标按钮组；返回本帧选择是否发生变化。
pub fn grid_mode_picker(ui: &mut Ui, current: &mut GridMode, lang: Lang) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for mode in GridMode::ALL {
            let response = grid_mode_button(ui, mode, *current == mode, lang);
            if response.clicked() && *current != mode {
                *current = mode;
                changed = true;
            }
        }
    });
    changed
}

fn grid_mode_button(ui: &mut Ui, mode: GridMode, selected: bool, lang: Lang) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(BUTTON_SIZE, BUTTON_SIZE), Sense::click());
    let response = response.on_hover_text(i18n::grid_mode(lang, mode));
    if !ui.is_rect_visible(rect) {
        return response;
    }

    let pal = palette(ui.visuals().dark_mode);
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let painter = ui.painter();

    // 选中：主题色淡圆形底；未选中悬停/按下：M3 状态层。
    if selected {
        painter.circle_filled(rect.center(), 17.5, with_alpha(pal.primary, 0.14));
    }
    if pressed || hovered {
        let opacity = if pressed {
            STATE_PRESSED_OPACITY
        } else {
            STATE_HOVER_OPACITY
        };
        painter.circle_filled(
            rect.center(),
            17.5,
            with_alpha(
                if selected {
                    pal.primary
                } else {
                    pal.on_surface
                },
                opacity,
            ),
        );
    }

    let color = if selected {
        pal.primary
    } else {
        with_alpha(pal.on_surface_variant, 0.78)
    };
    let icon_rect = Rect::from_center_size(rect.center(), vec2(ICON_SIZE, ICON_SIZE));
    draw_grid_icon(painter, icon_rect, mode, color);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// 在 icon_rect 内绘制对应网格模式的 20×20 纯矢量图标。
fn draw_grid_icon(painter: &Painter, icon_rect: Rect, mode: GridMode, color: Color32) {
    let c = icon_rect.center();
    match mode {
        GridMode::Off => {
            // 空白：简单方框图标，表示不绘网格。
            let box_rect = Rect::from_center_size(c, vec2(16.0, 16.0));
            painter.rect_stroke(
                box_rect,
                CornerRadius::same(1),
                Stroke::new(1.4, color),
                StrokeKind::Inside,
            );
        }
        GridMode::Major => {
            // 主要网格：粗一点的 3×3 线网。
            let stroke = Stroke::new(1.35, color);
            for off in [-6.0, 0.0, 6.0] {
                painter.line_segment(
                    [pos2(c.x + off, c.y - 7.0), pos2(c.x + off, c.y + 7.0)],
                    stroke,
                );
                painter.line_segment(
                    [pos2(c.x - 7.0, c.y + off), pos2(c.x + 7.0, c.y + off)],
                    stroke,
                );
            }
        }
        GridMode::Full => {
            // 主要和次要网格：5×5 密网，次要线（±3）弱化为更细淡的线。
            let major = Stroke::new(1.25, color);
            let minor = Stroke::new(0.95, color.gamma_multiply(0.55));
            for off in [-6.0, 0.0, 6.0] {
                painter.line_segment(
                    [pos2(c.x + off, c.y - 7.0), pos2(c.x + off, c.y + 7.0)],
                    major,
                );
                painter.line_segment(
                    [pos2(c.x - 7.0, c.y + off), pos2(c.x + 7.0, c.y + off)],
                    major,
                );
            }
            for off in [-3.0, 3.0] {
                painter.line_segment(
                    [pos2(c.x + off, c.y - 7.0), pos2(c.x + off, c.y + 7.0)],
                    minor,
                );
                painter.line_segment(
                    [pos2(c.x - 7.0, c.y + off), pos2(c.x + 7.0, c.y + off)],
                    minor,
                );
            }
        }
        GridMode::Dots => {
            // 点状网格：3×3 主要网格交点圆点。
            for y in [-6.0, 0.0, 6.0] {
                for x in [-6.0, 0.0, 6.0] {
                    painter.circle_filled(pos2(c.x + x, c.y + y), 1.45, color);
                }
            }
        }
        GridMode::Triangle => {
            // 正三角网格：竖线 + 两族 ±30° 斜线（与画布实际线族一致），裁切到图标框内。
            let clip = painter.with_clip_rect(icon_rect);
            let stroke = Stroke::new(1.05, color);
            for off in [-6.0, 0.0, 6.0] {
                clip.line_segment(
                    [
                        pos2(c.x + off, icon_rect.top()),
                        pos2(c.x + off, icon_rect.bottom()),
                    ],
                    stroke,
                );
            }
            let sqrt3 = 3.0_f32.sqrt();
            let h = 6.0;
            for n in -1..=1 {
                let c_off = 2.0 * (n as f32) * h;
                // 两族斜线：√3·y ∓ x = 2n·h，在图标左右边界采样后用 clip 裁切。
                let x0 = -ICON_HALF;
                let x1 = ICON_HALF;
                let y0 = (x0 + c_off) / sqrt3;
                let y1 = (x1 + c_off) / sqrt3;
                clip.line_segment([pos2(c.x + x0, c.y + y0), pos2(c.x + x1, c.y + y1)], stroke);
                let y0 = (-x0 + c_off) / sqrt3;
                let y1 = (-x1 + c_off) / sqrt3;
                clip.line_segment([pos2(c.x + x0, c.y + y0), pos2(c.x + x1, c.y + y1)], stroke);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_picker_renders_headless() {
        let ctx = eframe::egui::Context::default();
        let mut mode = GridMode::Full;
        let out = ctx.run_ui(Default::default(), |ui| {
            eframe::egui::CentralPanel::default().show(ui, |ui| {
                let changed = grid_mode_picker(ui, &mut mode, Lang::Zh);
                assert!(!changed);
            });
        });
        out.drop_without_applying_deltas();
    }
}
