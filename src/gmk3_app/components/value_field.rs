// src/gmk3_app/components/value_field.rs
//! 实数字面量的 chip：对象列表只读版 + 待定条可编辑版。
//!
//! 两者共用同一套底色、圆角、字号和「实数」角标；只读版点击后由应用层
//! 弹出输入框，待定条版内嵌 [`M3DragValue`]。

use eframe::egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Layout, Rect, Response, Sense,
    Stroke, Ui, UiBuilder, pos2, vec2,
};

use crate::gmk3_app::telescope::{
    NAME_FONT_SIZE, TELESCOPE_HEIGHT, TELESCOPE_MARGIN, literal_telescope_width, text_width,
};
use crate::i18n::Text;
use crate::lang::Lang;
use crate::monkey::theme::Palette;

use super::colors::{STATE_HOVER_OPACITY, with_alpha};
use super::drag_value::M3DragValue;

/// 「实数」类型角标字号（与 telescope 一致）。
const KIND_FONT_SIZE: f32 = 8.5;
const CHIP_CORNER: u8 = 6;

/// 截断（向零）保留 5 位小数、去掉尾随零；极大/极小值用科学计数法。
pub fn format_literal(x: f64) -> String {
    if !x.is_finite() {
        return format!("{x}");
    }
    let ax = x.abs();
    if ax >= 1e5 || (ax > 0.0 && ax < 1e-4) {
        return format!("{x:.5e}");
    }
    let v = (x * 1e5).trunc() / 1e5;
    let s = format!("{v:.5}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_owned()
    } else {
        s.to_owned()
    }
}

/// 解析用户输入的实数（只接受有限值）。
pub fn parse_literal(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

fn rgba(c: [f32; 4]) -> Color32 {
    let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(f(c[0]), f(c[1]), f(c[2]), f(c[3]))
}

fn chip_colors(dark: bool) -> (Color32, Color32) {
    (
        rgba(Palette::Atom.chip(dark)),
        rgba(Palette::Atom.on_chip(dark)),
    )
}

fn paint_frame(ui: &Ui, rect: Rect, dark: bool, hovered: bool) {
    let (chip, on_chip) = chip_colors(dark);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(CHIP_CORNER), chip);
    if hovered {
        p.rect_filled(
            rect,
            CornerRadius::same(CHIP_CORNER),
            with_alpha(on_chip, STATE_HOVER_OPACITY),
        );
    }
}

fn paint_under(ui: &Ui, rect: Rect, color: Color32, active: bool) {
    let y = rect.bottom() - 3.0;
    let inset = 6.0;
    ui.painter().line_segment(
        [
            pos2(rect.left() + inset, y),
            pos2(rect.right() - inset, y),
        ],
        Stroke::new(1.0, with_alpha(color, if active { 1.0 } else { 0.32 })),
    );
}

/// 纯展示实数 chip（不提示可编辑）；待定条里已由画布点击生成的参数用。
pub fn literal_display(ui: &mut Ui, value: f64, dark: bool, lang: Lang) -> Response {
    literal_chip_impl(ui, value, dark, lang, false)
}

/// 只读实数 chip：对象列表用，点击后由应用层弹出输入框。
pub fn literal_chip(ui: &mut Ui, value: f64, dark: bool, lang: Lang) -> Response {
    literal_chip_impl(ui, value, dark, lang, true)
}

/// 全局时间 `T!` 参数 chip（待定条 / 对象列表共用）。
pub fn time_chip(ui: &mut Ui, dark: bool, lang: Lang, interactive: bool) -> Response {
    let text = crate::monkey::TIME_SYMBOL;
    let width = literal_telescope_width(ui, text, lang);
    let sense = if interactive {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, TELESCOPE_HEIGHT), sense);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (_, on_chip) = chip_colors(dark);
    let hovered = response.hovered();
    paint_frame(ui, rect, dark, hovered);
    paint_under(ui, rect, on_chip, hovered);
    let p = ui.painter();
    p.text(
        pos2(rect.left() + TELESCOPE_MARGIN, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(NAME_FONT_SIZE),
        on_chip,
    );
    p.text(
        rect.right_top() + vec2(-TELESCOPE_MARGIN, TELESCOPE_MARGIN),
        Align2::RIGHT_TOP,
        Text::TimeValue.text(lang),
        FontId::proportional(KIND_FONT_SIZE),
        on_chip.gamma_multiply(0.65),
    );
    if interactive {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

fn literal_chip_impl(
    ui: &mut Ui,
    value: f64,
    dark: bool,
    lang: Lang,
    interactive: bool,
) -> Response {
    let text = format_literal(value);
    let width = literal_telescope_width(ui, &text, lang);
    let sense = if interactive {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, TELESCOPE_HEIGHT), sense);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (_, on_chip) = chip_colors(dark);
    let hovered = response.hovered();
    paint_frame(ui, rect, dark, hovered);
    paint_under(ui, rect, on_chip, hovered);

    let p = ui.painter();
    p.text(
        pos2(rect.left() + TELESCOPE_MARGIN, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(NAME_FONT_SIZE),
        on_chip,
    );
    p.text(
        rect.right_top() + vec2(-TELESCOPE_MARGIN, TELESCOPE_MARGIN),
        Align2::RIGHT_TOP,
        Text::Real.text(lang),
        FontId::proportional(KIND_FONT_SIZE),
        on_chip.gamma_multiply(0.65),
    );

    if interactive {
        response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(Text::ActEditValue.text(lang))
    } else {
        response
    }
}

/// 可编辑实数 chip：待定条用，拖动 / 点击键入直接改值。
pub struct ValueField<'a> {
    value: &'a mut f64,
    dark: bool,
    lang: Lang,
    min_width: f32,
}

impl<'a> ValueField<'a> {
    pub fn new(value: &'a mut f64) -> Self {
        Self {
            value,
            dark: false,
            lang: Lang::Zh,
            min_width: 58.0,
        }
    }

    pub fn dark(mut self, dark: bool) -> Self {
        self.dark = dark;
        self
    }

    pub fn lang(mut self, lang: Lang) -> Self {
        self.lang = lang;
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let text = format_literal(*self.value);
        let width = literal_telescope_width(ui, &text, self.lang).max(self.min_width);
        let (rect, placeholder) =
            ui.allocate_exact_size(vec2(width, TELESCOPE_HEIGHT), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return placeholder;
        }

        let (_, on_chip) = chip_colors(self.dark);
        paint_frame(ui, rect, self.dark, false);

        let label_w = text_width(ui, Text::Real.text(self.lang), KIND_FONT_SIZE) + 4.0;
        let inner = Rect::from_min_max(
            pos2(rect.left() + 3.0, rect.top() + 2.0),
            pos2(rect.right() - label_w - 3.0, rect.bottom() - 2.0),
        );
        // 直接开子 UI 放 DragValue：`scope_builder` / `put` 会再次推进父游标，
        // 连续数值 chip 会因此重叠并逐行错位。
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let response = M3DragValue::new(self.value)
            .color(on_chip)
            .padding(vec2(2.0, 1.0))
            .underline(false)
            .width(inner.width())
            .formatter(format_literal)
            .parser(parse_literal)
            .show(&mut child);

        let active = response.hovered() || response.dragged() || response.has_focus();
        paint_under(ui, rect, on_chip, active);

        ui.painter().text(
            rect.right_top() + vec2(-TELESCOPE_MARGIN, TELESCOPE_MARGIN),
            Align2::RIGHT_TOP,
            Text::Real.text(self.lang),
            FontId::proportional(KIND_FONT_SIZE),
            on_chip.gamma_multiply(0.65),
        );

        response
    }
}

#[cfg(test)]
mod tests {
    use super::{ValueField, format_literal, parse_literal};

    #[test]
    fn value_fields_do_not_overlap() {
        let ctx = eframe::egui::Context::default();
        let mut values = [1.0_f64, 0.0, 0.0, 1.0, 0.0, -1.0];
        let out = ctx.run_ui(Default::default(), |ui| {
            eframe::egui::CentralPanel::default().show(ui, |ui| {
                let mut rects = Vec::new();
                ui.horizontal_wrapped(|ui| {
                    for value in values.iter_mut() {
                        rects.push(ValueField::new(value).show(ui).rect);
                    }
                });
                assert_eq!(rects.len(), 6);
                for pair in rects.windows(2) {
                    assert!(
                        !pair[0].intersects(pair[1]),
                        "数值 chip 重叠：{:?} / {:?}",
                        pair[0],
                        pair[1]
                    );
                }
            });
        });
        out.drop_without_applying_deltas();
    }

    #[test]
    fn literal_format_and_parse() {
        assert_eq!(format_literal(8.123456), "8.12345");
        assert_eq!(format_literal(2.0), "2");
        assert_eq!(format_literal(-0.0), "0");
        assert_eq!(format_literal(1.633123935319537e16), "1.63312e16");
        assert_eq!(parse_literal(" 2.5 "), Some(2.5));
        assert_eq!(parse_literal("nan"), None);
        assert_eq!(parse_literal("oops"), None);
    }
}
