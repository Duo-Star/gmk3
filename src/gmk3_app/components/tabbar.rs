// src/gmk3_app/components/tabbar.rs
//! Material 3 主标签栏（primary tabs，纯文字）。
//!
//! 设计要点：
//! - 标签按内容宽度排布，不强行铺满整行；间距按可用宽度自适应收缩；
//! - 选中标签用 `on-surface`，未选用 `on-surface-variant`，底部指示条用 `primary`；
//! - 指示条的左右边缘用 egui 动画值平滑过渡，切换标签时有短促的滑动动画；
//! - 悬停 / 按下使用 M3 状态层（8% / 10%），不改变布局。
//!
//! 参考：<https://m3.material.io/components/tabs/overview>（primary tabs）。

use eframe::egui;
use egui::{Align2, CornerRadius, CursorIcon, FontId, Rect, Sense, Ui, pos2, vec2};

use super::colors::{STATE_HOVER_OPACITY, STATE_PRESSED_OPACITY, palette, with_alpha};

/// 标签栏高度（比 M3 的 48dp 略矮，压缩顶部留白）。
const HEIGHT: f32 = 42.0;
/// 标签文字字号（M3 primary tabs 14sp）。
const FONT_SIZE: f32 = 14.0;
/// 单个标签的左右内边距。
const PAD_X: f32 = 24.0;
/// 空间不足时的最小左右内边距。
const MIN_PAD_X: f32 = 8.0;
/// 标签之间的间距。
const GAP: f32 = 0.0;
/// 空间不足时的最小标签间距。
const MIN_GAP: f32 = 1.0;
/// 底部指示条高度（M3 3dp）。
const INDICATOR_H: f32 = 3.0;
/// 指示条顶部圆角。
const INDICATOR_RADIUS: u8 = 2;
/// 指示条最短长度（短标签也能看清）。
const INDICATOR_MIN_W: f32 = 24.0;
/// 指示条比文字每侧多出的长度。
const INDICATOR_EXTRA: f32 = 9.0;
/// 指示条动画时长（秒）。
const ANIM_TIME: f32 = 0.1;

/// 一排标签的横向度量。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Metrics {
    pad: f32,
    gap: f32,
}

/// 在可用宽度内尽量保留舒适间距；放不下时先收间距，再收内边距。
fn metrics(widths: &[f32], avail: f32) -> Metrics {
    let n = widths.len();
    if n == 0 {
        return Metrics {
            pad: PAD_X,
            gap: GAP,
        };
    }
    let text: f32 = widths.iter().sum();
    let desired = text + n as f32 * 2.0 * PAD_X + (n - 1) as f32 * GAP;
    if desired <= avail {
        return Metrics {
            pad: PAD_X,
            gap: GAP,
        };
    }

    let overflow = desired - avail;
    let gap_room = (GAP - MIN_GAP) * (n - 1) as f32;
    let shrink_gap = overflow.min(gap_room);
    let gap = GAP - shrink_gap / (n - 1).max(1) as f32;

    let rest = (overflow - shrink_gap).max(0.0);
    let pad_room = (PAD_X - MIN_PAD_X) * 2.0 * n as f32;
    let pad = PAD_X - (rest.min(pad_room) / (2.0 * n as f32));

    Metrics { pad, gap }
}

fn text_width(ui: &Ui, text: &str, font: &FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::WHITE)
        .size()
        .x
}

/// 绘制一排 M3 主标签，返回被点击的标签下标。
///
/// `labels` 为空时返回 `None` 且不分配空间；`selected` 越界时按最后一个标签处理。
pub fn tab_bar(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    labels: &[&str],
    selected: usize,
) -> Option<usize> {
    let n = labels.len();
    if n == 0 {
        return None;
    }
    let selected = selected.min(n - 1);

    let font = FontId::proportional(FONT_SIZE);
    let widths: Vec<f32> = labels
        .iter()
        .map(|label| text_width(ui, label, &font))
        .collect();
    let m = metrics(&widths, ui.available_width());
    let total: f32 = widths.iter().sum::<f32>() + n as f32 * 2.0 * m.pad + (n - 1) as f32 * m.gap;

    let (rect, _) = ui.allocate_exact_size(vec2(total, HEIGHT), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return None;
    }

    // 每个标签的响应矩形。
    let mut cells = Vec::with_capacity(n);
    let mut x = rect.left();
    for w in &widths {
        let cell_w = w + 2.0 * m.pad;
        cells.push(Rect::from_min_size(
            pos2(x, rect.top()),
            vec2(cell_w, HEIGHT),
        ));
        x += cell_w + m.gap;
    }

    let dark = ui.visuals().dark_mode;
    let pal = palette(dark);
    let base = ui.make_persistent_id(id_salt);
    let painter = ui.painter().clone();
    let mut clicked = None;

    for (i, cell) in cells.iter().enumerate() {
        let response = ui
            .interact(*cell, base.with(i), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);

        // M3 状态层：悬停 8% / 按下 10%。
        if response.hovered() || response.is_pointer_button_down_on() {
            let opacity = if response.is_pointer_button_down_on() {
                STATE_PRESSED_OPACITY
            } else {
                STATE_HOVER_OPACITY
            };
            painter.rect_filled(
                cell.shrink2(vec2(4.0, 6.0)),
                CornerRadius::same(8),
                with_alpha(pal.on_surface, opacity),
            );
        }

        let color = if i == selected {
            pal.on_surface
        } else {
            pal.on_surface_variant
        };
        painter.text(
            cell.center(),
            Align2::CENTER_CENTER,
            labels[i],
            font.clone(),
            color,
        );

        if response.clicked() {
            clicked = Some(i);
        }
    }

    // 底部指示条：左右边缘各自动画，切换时同时平移 + 伸缩。
    let cell = cells[selected];
    let ideal = (widths[selected] + 2.0 * INDICATOR_EXTRA).max(INDICATOR_MIN_W);
    let max_w = (cell.width() - 8.0).max(INDICATOR_MIN_W);
    let half = ideal.min(max_w) * 0.5;
    let target_l = cell.center().x - half;
    let target_r = cell.center().x + half;
    let anim = base.with("indicator");
    let left = ui
        .ctx()
        .animate_value_with_time(anim.with("left"), target_l, ANIM_TIME);
    let right = ui
        .ctx()
        .animate_value_with_time(anim.with("right"), target_r, ANIM_TIME);

    painter.rect_filled(
        Rect::from_min_max(
            pos2(left, rect.bottom() - INDICATOR_H),
            pos2(right, rect.bottom()),
        ),
        CornerRadius {
            nw: INDICATOR_RADIUS,
            ne: INDICATOR_RADIUS,
            sw: 0,
            se: 0,
        },
        pal.primary,
    );

    clicked
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn total(widths: &[f32], m: Metrics) -> f32 {
        widths.iter().sum::<f32>()
            + widths.len() as f32 * 2.0 * m.pad
            + (widths.len() - 1) as f32 * m.gap
    }

    #[test]
    fn keeps_comfortable_spacing_when_there_is_room() {
        let widths = [28.0, 28.0, 28.0, 18.0];
        let m = metrics(&widths, 360.0);
        assert_eq!(
            m,
            Metrics {
                pad: PAD_X,
                gap: GAP
            }
        );
        assert!(total(&widths, m) < 360.0, "不铺满整行");
    }

    #[test]
    fn shrinks_gap_then_padding_when_narrow() {
        let widths = [60.0, 60.0, 60.0, 40.0];
        let m = metrics(&widths, 300.0);
        let t = total(&widths, m);
        assert!(m.gap >= MIN_GAP && m.pad >= MIN_PAD_X);
        assert!(m.gap < GAP || m.pad < PAD_X, "确实收缩了");
        assert!(t <= 300.0 + 1e-3, "收缩后应放得下：{t}");
    }

    #[test]
    fn degenerate_inputs_do_not_panic() {
        assert_eq!(
            metrics(&[], 0.0),
            Metrics {
                pad: PAD_X,
                gap: GAP
            }
        );
        let m = metrics(&[1000.0], 10.0);
        assert!(m.pad >= MIN_PAD_X);
        assert!(m.gap >= MIN_GAP);
    }

    #[test]
    fn renders_without_panic() {
        let ctx = egui::Context::default();
        for dark in [false, true] {
            let out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.visuals_mut().dark_mode = dark;
                    let labels = ["图表", "总览", "代码", "AI"];
                    assert_eq!(tab_bar(ui, "tabs", &labels, 1), None);
                });
            });
            out.drop_without_applying_deltas();
        }
    }
}
