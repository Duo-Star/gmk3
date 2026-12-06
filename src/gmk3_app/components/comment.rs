//! 注释块：与实数 telescope 同底色的可编辑文本区域。
//!
//! 显示与编辑共用同一套配色；文本可包含换行，显示时自动换行，
//! 编辑时 Enter 直接插入换行（多行 `TextEdit` 的默认行为）。

use std::fmt::Debug;
use std::hash::Hash;

use eframe::egui::{self, Color32, FontId, Sense, Ui, pos2, vec2};

use crate::monkey::theme::Palette;

/// 注释字号。
pub const COMMENT_FONT_SIZE: f32 = 12.5;
/// 注释块内边距。
const PAD_X: f32 = 8.0;
const PAD_Y: f32 = 5.0;
/// 注释块最小高度（与 telescope 接近，避免独立注释行过薄）。
const MIN_H: f32 = 26.0;
const CORNER: u8 = 6;

fn rgba32(c: [f32; 4]) -> Color32 {
    let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(f(c[0]), f(c[1]), f(c[2]), f(c[3]))
}

fn colors(dark: bool) -> (Color32, Color32) {
    (
        rgba32(Palette::Atom.chip(dark)),
        rgba32(Palette::Atom.on_chip(dark)),
    )
}

/// 只读注释块：占满当前可用宽度，点击返回响应。
pub fn comment_block(ui: &mut Ui, text: &str, dark: bool) -> egui::Response {
    let (chip, on_chip) = colors(dark);
    comment_box(ui, text, chip, on_chip)
}

/// 空注释占位块：与注释块同底，但文字弱化，点击进入编辑。
pub fn comment_placeholder(ui: &mut Ui, text: &str, dark: bool) -> egui::Response {
    let (chip, on_chip) = colors(dark);
    comment_box(ui, text, chip, on_chip.gamma_multiply(0.55))
}

fn comment_box(ui: &mut Ui, text: &str, chip: Color32, on_chip: Color32) -> egui::Response {
    let width = ui.available_width().max(1.0);
    let wrap = (width - 2.0 * PAD_X).max(1.0);
    let galley = ui.painter().layout(
        text.to_owned(),
        FontId::proportional(COMMENT_FONT_SIZE),
        on_chip,
        wrap,
    );
    let height = (galley.size().y + 2.0 * PAD_Y).max(MIN_H);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(CORNER), chip);
    ui.painter().galley(
        pos2(rect.left() + PAD_X, rect.top() + PAD_Y),
        galley,
        on_chip,
    );
    response.on_hover_cursor(egui::CursorIcon::Text)
}

/// 就地编辑注释：背景与 [`comment_block`] 一致。
///
/// `request_focus` 只在刚进入编辑的第一帧为真；后续由调用方根据
/// `lost_focus()` / Esc 提交并退出。
pub fn comment_editor(
    ui: &mut Ui,
    id_salt: impl Hash + Debug,
    text: &mut String,
    dark: bool,
    request_focus: bool,
    hint: &str,
) -> egui::Response {
    let (chip, on_chip) = colors(dark);
    let rows = text.lines().count().max(1);
    let response = ui.add(
        egui::TextEdit::multiline(text)
            .id_salt(id_salt)
            .desired_width(f32::INFINITY)
            .desired_rows(rows)
            .font(FontId::proportional(COMMENT_FONT_SIZE))
            .text_color(on_chip)
            .background_color(chip)
            .hint_text(hint)
            .margin(egui::Margin::symmetric(PAD_X as i8, PAD_Y as i8)),
    );
    if request_focus {
        response.request_focus();
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comment_block_renders_headless() {
        let ctx = egui::Context::default();
        let out = ctx.run_ui(Default::default(), |ui| {
            let _ = comment_block(ui, "单行注释", true);
            let _ = comment_block(ui, "第一行\n第二行\n第三行", false);
            let _ = comment_placeholder(ui, "点击添加注释", true);
        });
        out.drop_without_applying_deltas();
    }

    #[test]
    fn comment_editor_renders_headless() {
        let ctx = egui::Context::default();
        let mut text = "第一行\n第二行".to_owned();
        let out = ctx.run_ui(Default::default(), |ui| {
            let _ = comment_editor(ui, "note_test", &mut text, true, true, "写点注释…");
        });
        out.drop_without_applying_deltas();
    }
}
