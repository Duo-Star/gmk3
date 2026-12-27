// src/canvas/fonts.rs
//! 内嵌字体：Jost（正常线型）与 IM Fell Great Primer（油墨线型）。
//!
//! 两套拉丁字体都只插入 `Proportional` 族；代码编辑器使用的 `Monospace` 族保持默认等宽字体。
//! 中文等非拉丁字符继续按 egui 的字体回退往后找（系统 / Android / wasm 字体）。
//!
//! 线条风格是应用级开关：`set_line_style` 只调整 `Proportional` 族中两套字体的顺序，
//! 不改变字号与布局逻辑，也不写入 `.gmk3`。

use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions};

use crate::view::LineStyleId;

const JOST_FONT: &str = "jost";
const IM_FELL_FONT: &str = "im-fell-great-primer";

const JOST_DATA: &[u8] = include_bytes!("../../assets/fonts/Jost-Variable.ttf");
const IM_FELL_DATA: &[u8] = include_bytes!("../../assets/fonts/IMFellGreatPrimer-Regular.ttf");

/// 内嵌拉丁字体统一放大比例（修正 Jost 与 IM Fell 在当前 UI 字号下偏小的观感）。
const EMBEDDED_FONT_SCALE: f32 = 1.1;

fn embedded_font_data(bytes: &'static [u8]) -> Arc<FontData> {
    Arc::new(FontData::from_static(bytes).tweak(egui::FontTweak {
        scale: EMBEDDED_FONT_SCALE,
        ..Default::default()
    }))
}

fn jost_data() -> Arc<FontData> {
    embedded_font_data(JOST_DATA)
}

fn im_fell_data() -> Arc<FontData> {
    embedded_font_data(IM_FELL_DATA)
}

/// 安装内嵌字体；默认启动线型为 `normal`，因此 Proportional 首位是 Jost（IM Fell 在切换到 ink 时启用）。
pub fn install(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    defs.font_data.insert(JOST_FONT.to_owned(), jost_data());
    defs.font_data
        .insert(IM_FELL_FONT.to_owned(), im_fell_data());
    set_proportional_order(&mut defs, LineStyleId::default());
    ctx.set_fonts(defs);
}

/// 切换当前应用级线型对应的 Proportional 字体顺序。
pub fn set_line_style(ctx: &egui::Context, style: LineStyleId) {
    let mut defs = ctx.fonts_mut(|f| f.definitions().clone());
    ensure_font_data(&mut defs);
    if !set_proportional_order(&mut defs, style) {
        return;
    }
    ctx.set_fonts(defs);
}

/// 按给定线型重排一份字体定义（供离屏导出在字体切换当帧也能得到正确标签字体）。
pub(crate) fn order_definitions(mut defs: FontDefinitions, style: LineStyleId) -> FontDefinitions {
    ensure_font_data(&mut defs);
    set_proportional_order(&mut defs, style);
    defs
}

fn ensure_font_data(defs: &mut FontDefinitions) {
    defs.font_data
        .entry(JOST_FONT.to_owned())
        .or_insert_with(jost_data);
    defs.font_data
        .entry(IM_FELL_FONT.to_owned())
        .or_insert_with(im_fell_data);
}

/// 按线型重排 Proportional 字体族；返回定义是否有变化。
fn set_proportional_order(defs: &mut FontDefinitions, style: LineStyleId) -> bool {
    let list = defs
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default();
    let before = list.clone();
    list.retain(|name| name != JOST_FONT && name != IM_FELL_FONT);
    match style {
        LineStyleId::Ink => {
            list.insert(0, IM_FELL_FONT.to_owned());
            // IM Fell 缺少的符号/字符回退到 Jost，再回退系统 CJK 字体。
            list.insert(1, JOST_FONT.to_owned());
        }
        LineStyleId::Normal => {
            list.insert(0, JOST_FONT.to_owned());
        }
    }
    *list != before
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_proportional_font(ctx: &egui::Context) -> Option<String> {
        let out = ctx.run_ui(Default::default(), |_ui| {});
        out.drop_without_applying_deltas();
        ctx.fonts_mut(|f| {
            f.definitions()
                .families
                .get(&eframe::egui::FontFamily::Proportional)
                .and_then(|v| v.first().cloned())
        })
    }

    #[test]
    fn ink_and_normal_switch_latin_font() {
        let ctx = eframe::egui::Context::default();
        install(&ctx);
        let out = ctx.run_ui(Default::default(), |_ui| {});
        out.drop_without_applying_deltas();
        let (first, has_both, jost_scale, im_fell_scale) = ctx.fonts_mut(|f| {
            let defs = f.definitions();
            (
                defs.families
                    .get(&eframe::egui::FontFamily::Proportional)
                    .and_then(|v| v.first().cloned()),
                defs.font_data.contains_key(JOST_FONT) && defs.font_data.contains_key(IM_FELL_FONT),
                defs.font_data
                    .get(JOST_FONT)
                    .map(|d| d.tweak.scale)
                    .unwrap_or_default(),
                defs.font_data
                    .get(IM_FELL_FONT)
                    .map(|d| d.tweak.scale)
                    .unwrap_or_default(),
            )
        });
        assert_eq!(first.as_deref(), Some(JOST_FONT), "默认 normal 应使用 Jost");
        assert!(has_both, "两套字体数据都应已注册");
        assert!((jost_scale - EMBEDDED_FONT_SCALE).abs() < 1e-6);
        assert!((im_fell_scale - EMBEDDED_FONT_SCALE).abs() < 1e-6);

        set_line_style(&ctx, LineStyleId::Ink);
        assert_eq!(first_proportional_font(&ctx).as_deref(), Some(IM_FELL_FONT));

        set_line_style(&ctx, LineStyleId::Normal);
        assert_eq!(first_proportional_font(&ctx).as_deref(), Some(JOST_FONT));

        let has_glyphs = ctx
            .fonts_mut(|f| f.has_glyphs(&eframe::egui::FontId::proportional(16.0), "GeoMKY 0123"));
        assert!(has_glyphs, "IM Fell 应覆盖拉丁字母与数字");
    }
}
