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

/// 实数在对象栏 / 只读 chip 中的紧凑显示：
///
/// - 普通范围：最多 3 位小数（四舍五入），去掉尾随零与小数点（`2.000 -> 2`）；
/// - 大数（`|x| >= 1e5`）：科学计数法，尾数最多 1 位小数并去尾零（`3.1e5`、`1e5`）；
/// - 极小非零数：若 3 位小数会显示成 `0`，也改用科学计数法（`4e-4`），避免误看成零；
/// - `-0.0` 显示为 `0`。
///
/// 仅用于显示；编辑/序列化必须使用 [`format_literal_edit`] 或原 f64 值。
pub fn format_literal_display(x: f64) -> String {
    if !x.is_finite() {
        return format!("{x}");
    }
    if x == 0.0 {
        return "0".to_owned();
    }
    let ax = x.abs();
    if ax >= 1e5 {
        return format_literal_sci(x);
    }
    let fixed = format!("{x:.3}");
    let trimmed = fixed.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "0" || trimmed == "-0" {
        return format_literal_sci(x);
    }
    // 四舍五入后跨过 1e5 阈值时也切到科学记数，保持显示口径一致。
    if trimmed
        .parse::<f64>()
        .is_ok_and(|rounded| rounded.abs() >= 1e5)
    {
        return format_literal_sci(x);
    }
    trimmed.to_owned()
}

/// 科学计数法显示：尾数最多 1 位小数，去掉无意义的 `.0`（`1.0e5 -> 1e5`）。
fn format_literal_sci(x: f64) -> String {
    let s = format!("{x:.1e}");
    let Some((mantissa, exponent)) = s.split_once('e') else {
        return s;
    };
    let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
    format!("{mantissa}e{exponent}")
}

/// 编辑框与完整精度文本（最短往返表示，`parse_literal` 可还原同一个 f64）。
///
/// 不限制小数位；大/小值使用紧凑科学计数法（如 `1.7976931348623157e308`），
/// 整数省略 `.0`。序列化仍独立使用最短往返格式，不受显示格式影响。
pub fn format_literal_edit(x: f64) -> String {
    if !x.is_finite() {
        return format!("{x}");
    }
    let s = format!("{x:?}");
    if let Some(trimmed) = s.strip_suffix(".0") {
        trimmed.to_owned()
    } else {
        s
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
        [pos2(rect.left() + inset, y), pos2(rect.right() - inset, y)],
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
    let text = format_literal_display(value);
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
        let text = format_literal_display(*self.value);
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
            .formatter(format_literal_display)
            .edit_formatter(format_literal_edit)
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
    use super::{ValueField, format_literal_display, format_literal_edit, parse_literal};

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
    fn literal_display_uses_three_decimals_and_compact_notation() {
        assert_eq!(format_literal_display(8.123456), "8.123");
        assert_eq!(format_literal_display(1.9999), "2");
        assert_eq!(format_literal_display(2.0), "2");
        assert_eq!(format_literal_display(1.25), "1.25");
        assert_eq!(format_literal_display(-0.0), "0");
        assert_eq!(format_literal_display(310_000.0), "3.1e5");
        assert_eq!(format_literal_display(100_000.0), "1e5");
        assert_eq!(format_literal_display(1.633123935319537e16), "1.6e16");
        assert_eq!(format_literal_display(0.0004), "4e-4");
        assert_eq!(format_literal_display(0.0006), "0.001");
        assert_eq!(format_literal_display(99_999.9999), "1e5");
        assert_eq!(format_literal_display(99_999.999), "99999.999");
    }

    #[test]
    fn literal_edit_keeps_full_roundtrip_precision() {
        for x in [
            8.123456789012345,
            2.0,
            0.1,
            -0.0,
            1.633123935319537e16,
            f64::MAX,
            f64::MIN_POSITIVE,
            0.0004,
            310_000.0,
        ] {
            let text = format_literal_edit(x);
            let parsed = parse_literal(&text).unwrap_or_else(|| panic!("无法解析 {text}"));
            assert_eq!(
                parsed.to_bits(),
                x.to_bits(),
                "{x:?} -> {text} -> {parsed:?}"
            );
        }
        assert_eq!(format_literal_edit(2.0), "2");
        assert_eq!(format_literal_edit(8.123456), "8.123456");
        assert_eq!(format_literal_edit(310_000.0), "310000");
        assert_eq!(format_literal_edit(f64::MAX), "1.7976931348623157e308");
        assert_eq!(parse_literal(" 2.5 "), Some(2.5));
        assert_eq!(parse_literal("nan"), None);
        assert_eq!(parse_literal("oops"), None);
    }
}
