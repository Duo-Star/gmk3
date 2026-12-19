//! 画布标签（坐标轴刻度 + 对象名）的 egui 绘制适配器。
//!
//! GUI 交互画布与无头 PNG 导出共用同一份实现，保证图面一致。

use eframe::egui;
use egui::pos2;

use crate::canvas::labels::{CanvasLabel, LabelAnchor};

fn label_anchor_to_egui(anchor: LabelAnchor) -> egui::Align2 {
    match anchor {
        LabelAnchor::TopLeft => egui::Align2::LEFT_TOP,
        LabelAnchor::TopCenter => egui::Align2::CENTER_TOP,
        LabelAnchor::TopRight => egui::Align2::RIGHT_TOP,
        LabelAnchor::CenterLeft => egui::Align2::LEFT_CENTER,
        LabelAnchor::CenterCenter => egui::Align2::CENTER_CENTER,
        LabelAnchor::CenterRight => egui::Align2::RIGHT_CENTER,
        LabelAnchor::BottomLeft => egui::Align2::LEFT_BOTTOM,
        LabelAnchor::BottomCenter => egui::Align2::CENTER_BOTTOM,
        LabelAnchor::BottomRight => egui::Align2::RIGHT_BOTTOM,
    }
}

/// 绘制画布标签（坐标轴刻度 + 对象名），锚点在 NDC 坐标。
pub fn draw_canvas_labels(painter: &egui::Painter, rect: egui::Rect, labels: &[CanvasLabel]) {
    let w = rect.width();
    let h = rect.height();
    for label in labels {
        if label.alpha <= 0.001 {
            continue;
        }
        let px = rect.left() + (label.pos_ndc[0] * 0.5 + 0.5) * w + label.offset_pt[0];
        let py = rect.top() + (0.5 - label.pos_ndc[1] * 0.5) * h + label.offset_pt[1];

        let base = egui::Color32::from_rgba_unmultiplied(
            (label.color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (label.color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (label.color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            (label.color[3].clamp(0.0, 1.0) * 255.0).round() as u8,
        );
        let color = base.gamma_multiply(label.alpha);

        painter.text(
            pos2(px, py),
            label_anchor_to_egui(label.anchor),
            &label.text,
            egui::FontId::proportional(label.font_size_pt),
            color,
        );
    }
}
