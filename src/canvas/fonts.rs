// src/gmk3_app/fonts.rs
//! 内嵌字体：Jost（SIL OFL 1.1，可变字体）。
//!
//! 只插入 `Proportional` 族的最前面：拉丁字母 / 数字 / 常用符号优先用 Jost；
//! 中文等非拉丁字符继续按 egui 的字体回退往后找（系统 CJK 字体）。
//! `Monospace` 族（代码编辑器）保持默认等宽字体，避免破坏对齐。

use eframe::egui;

/// 安装内嵌的 Jost 字体。
pub fn install(ctx: &egui::Context) {
    ctx.add_font(egui::FontInsert {
        name: "jost".to_owned(),
        data: egui::FontData::from_static(include_bytes!("../../assets/fonts/Jost-Variable.ttf")),
        families: vec![egui::InsertFontFamily {
            family: egui::FontFamily::Proportional,
            priority: egui::FontPriority::Highest,
        }],
    });
}

#[cfg(test)]
mod tests {
    use super::install;

    #[test]
    fn jost_is_first_latin_font() {
        let ctx = eframe::egui::Context::default();
        install(&ctx);
        let out = ctx.run_ui(Default::default(), |_ui| {});
        out.drop_without_applying_deltas();

        let (first, has_data) = ctx.fonts_mut(|f| {
            let defs = f.definitions();
            (
                defs.families
                    .get(&eframe::egui::FontFamily::Proportional)
                    .and_then(|v| v.first().cloned()),
                defs.font_data.contains_key("jost"),
            )
        });
        assert_eq!(
            first.as_deref(),
            Some("jost"),
            "Jost 应排在 Proportional 首位"
        );
        assert!(has_data, "字体数据应已注册");

        let has_glyphs =
            ctx.fonts_mut(|f| f.has_glyphs(&eframe::egui::FontId::proportional(16.0), "Jost 0123"));
        assert!(has_glyphs, "拉丁字符应有字形");
    }
}
