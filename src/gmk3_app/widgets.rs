// src/gmk3_app/widgets.rs
//! 自定 UI 组件：移动端底栏图标、画布标签绘制、桌面端工具栏按钮。

use crate::i18n::Text;
use crate::lang::Lang;
use eframe::egui;
use egui::{Button, Color32, CornerRadius, Image, Stroke, StrokeKind, Ui, pos2, vec2};

/// 移动端底部导航栏的四个栏目。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MobileTab {
    Objects,
    Act,
    Properties,
    Pages,
}

impl MobileTab {
    /// 底栏顺序。
    pub const ALL: [MobileTab; 4] = [
        MobileTab::Objects,
        MobileTab::Act,
        MobileTab::Properties,
        MobileTab::Pages,
    ];

    /// 当前语言下的栏目名。
    pub const fn label(self, lang: Lang) -> &'static str {
        match self {
            MobileTab::Objects => Text::TabObjects.text(lang),
            MobileTab::Act => Text::TabAct.text(lang),
            MobileTab::Properties => Text::TabProps.text(lang),
            MobileTab::Pages => Text::TabPages.text(lang),
        }
    }
}

/// 绘制移动端栏目图标（对象 / 操作 / 属性 / 页面）。
pub fn draw_tab_icon(painter: &egui::Painter, center: egui::Pos2, tab: MobileTab, color: Color32) {
    let stroke = Stroke::new(1.8, color);
    let r = 7.0; // 图标基准半径
    match tab {
        MobileTab::Objects => {
            let p1 = center + vec2(0.0, -r);
            let p2 = center + vec2(r * 0.866, r * 0.6);
            let p3 = center + vec2(-r * 0.866, r * 0.6);
            painter.add(egui::Shape::closed_line(vec![p1, p2, p3], stroke));
        }
        MobileTab::Act => {
            let c = center + vec2(-r * 0.12, -r * 0.12);
            let cr = r * 0.72;
            painter.circle_stroke(c, cr, stroke);

            let shift = vec2(r * 0.28, r * 0.28);
            let dir = vec2(r * 0.85, -r * 0.85);
            painter.line_segment([c + shift + dir, c + shift - dir], stroke);
        }
        MobileTab::Properties => {
            let rect = egui::Rect::from_center_size(center, vec2(r * 1.8, r * 1.8));
            painter.rect_stroke(rect, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.line_segment([rect.center_top(), rect.center_bottom()], stroke);
            painter.line_segment([rect.left_center(), rect.right_center()], stroke);
        }
        MobileTab::Pages => {
            // 页面：一页纸 + 三行文字
            let rect = egui::Rect::from_center_size(center, vec2(r * 1.45, r * 1.85));
            painter.rect_stroke(rect, CornerRadius::same(1), stroke, StrokeKind::Inside);
            for k in 0..3 {
                let y = rect.top() + rect.height() * (0.30 + 0.20 * k as f32);
                painter.line_segment(
                    [
                        pos2(rect.left() + r * 0.28, y),
                        pos2(rect.right() - r * 0.28, y),
                    ],
                    stroke,
                );
            }
        }
    }
}

pub use crate::export::labels::draw_canvas_labels;

/// 圆角方形图片按钮（占位）。
#[allow(dead_code)]
pub fn rounded_square_icon_button(ui: &mut Ui, image: Image<'_>) -> egui::Response {
    let size = vec2(40.0, 40.0);
    let img = image.fit_to_exact_size(vec2(24.0, 24.0));
    let button = Button::image(img).corner_radius(CornerRadius::same(8));
    ui.add_sized(size, button)
}
