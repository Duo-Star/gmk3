// src/gmk3_app/components/color_palette.rs
//! Material 风色板：圆角色块 + 下方颜色名，选中带描边，按行自动换行。

use eframe::egui;
use egui::{Align2, Color32, CornerRadius, CursorIcon, FontId, Sense, Stroke, Ui, pos2, vec2};

use super::colors::{on_color, palette, with_alpha};

/// 单个色块尺寸（圆角正方形）。
const SWATCH: egui::Vec2 = vec2(26.0, 26.0);
/// 色块圆角。
const RADIUS: u8 = 7;
/// 名称字号。
const NAME_FONT: f32 = 11.0;

/// 色板组件。
pub struct ColorPalette<'a> {
    names: &'a [&'a str],
    colors: &'a [Color32],
    selected: Option<usize>,
    contents: Option<&'a [Color32]>,
}

impl<'a> ColorPalette<'a> {
    pub fn new(names: &'a [&'a str], colors: &'a [Color32], selected: Option<usize>) -> Self {
        Self {
            names,
            colors,
            selected,
            contents: None,
        }
    }

    /// 每个色块的内容色（用于选中螺纹）；缺省按对比度自动取黑 / 白。
    pub fn contents(mut self, contents: &'a [Color32]) -> Self {
        self.contents = Some(contents);
        self
    }

    /// 绘制色板；返回本帧被点击的索引。
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let pal = palette(ui.visuals().dark_mode);
        let font = FontId::proportional(NAME_FONT);
        let mut clicked = None;

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 8.0);
            for (i, (name, color)) in self.names.iter().zip(self.colors.iter()).enumerate() {
                let name_w = ui
                    .painter()
                    .layout_no_wrap((*name).to_owned(), font.clone(), Color32::WHITE)
                    .size()
                    .x;
                let cell = vec2(SWATCH.x.max(name_w) + 4.0, SWATCH.y + 16.0);
                let (rect, response) = ui.allocate_exact_size(cell, Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let swatch = egui::Rect::from_center_size(
                    pos2(rect.center().x, rect.top() + SWATCH.y * 0.5),
                    SWATCH,
                );
                let painter = ui.painter();

                // 悬停状态层
                if response.hovered() {
                    painter.rect_filled(
                        swatch.expand(2.0),
                        CornerRadius::same(RADIUS + 2),
                        with_alpha(pal.primary, 0.10),
                    );
                }
                painter.rect_filled(swatch, CornerRadius::same(RADIUS), *color);

                // 选中：在色块内绘制手绘风螺纹（🍥 鱼板），用其 content 色
                if self.selected == Some(i) {
                    let content = self
                        .contents
                        .and_then(|c| c.get(i))
                        .copied()
                        .unwrap_or_else(|| on_color(*color));
                    draw_narutomaki(painter, swatch, readable_content(*color, content));
                }

                painter.text(
                    pos2(rect.center().x, rect.bottom()),
                    Align2::CENTER_BOTTOM,
                    *name,
                    font.clone(),
                    pal.on_surface,
                );

                let response = response.on_hover_cursor(CursorIcon::PointingHand);
                if response.clicked() {
                    clicked = Some(i);
                }
            }
        });

        clicked
    }
}

/// 内容色可读性兜底：与底色亮度差不足时退回黑 / 白。
fn readable_content(swatch: Color32, content: Color32) -> Color32 {
    let lum = |c: Color32| {
        0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32
    };
    if (lum(swatch) - lum(content)).abs() >= 60.0 {
        content
    } else {
        on_color(swatch)
    }
}

/// 手绘风螺纹（🍥 鱼板）：起始于中心附近，尾部收在 12 点方向，末段渐细。
fn draw_narutomaki(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    use std::f32::consts::TAU;
    let center = rect.center() + vec2(0.6, -0.4);
    let max_r = rect.width() * 0.30;
    let turns = 1.5_f32;
    let sweep = turns * TAU;
    // 屏幕坐标 y 向下：12 点方向为 -π/2
    let end_angle = -std::f32::consts::FRAC_PI_2;
    let start_angle = end_angle - sweep;
    let n = 56;
    let base_w = 1.4_f32;
    let col = with_alpha(color, 0.92);
    let point = |u: f32| -> egui::Pos2 {
        let theta = start_angle + u * sweep;
        let r = max_r * (0.10 + 0.90 * u);
        let wobble = 1.0 + 0.07 * (theta * 1.7 + 0.6).sin();
        center + vec2(theta.cos(), theta.sin()) * (r * wobble)
    };
    let mut prev = point(0.0);
    for i in 0..n {
        let u1 = (i + 1) as f32 / n as f32;
        let p = point(u1);
        // 末段（外圈尾部）渐细
        let taper = smoothstep(0.72, 1.0, u1);
        let width = base_w * (1.0 - 0.4 * taper);
        painter.line_segment([prev, p], Stroke::new(width, col));
        prev = p;
    }
}

/// 平滑插值（与 egui 的 smoothstep 同义）。
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 便捷函数（返回被点击的索引）。
pub fn color_palette(
    ui: &mut Ui,
    names: &[&str],
    colors: &[Color32],
    selected: Option<usize>,
) -> Option<usize> {
    ColorPalette::new(names, colors, selected).show(ui)
}

#[cfg(test)]
mod tests {
    use super::ColorPalette;
    use eframe::egui::Color32;

    #[test]
    fn palette_renders_headless() {
        let ctx = eframe::egui::Context::default();
        let names = ["atom", "red", "sun", "forest"];
        let colors = [
            Color32::GRAY,
            Color32::RED,
            Color32::YELLOW,
            Color32::GREEN,
        ];
        let out = ctx.run_ui(Default::default(), |ui| {
            eframe::egui::CentralPanel::default().show(ui, |ui| {
                let contents = [Color32::BLACK; 4];
                let clicked = ColorPalette::new(&names, &colors, Some(1))
                    .contents(&contents)
                    .show(ui);
                assert!(clicked.is_none());
            });
        });
        out.drop_without_applying_deltas();
    }
}
