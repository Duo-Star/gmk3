// src/gmk3_app/theme.rs
//! 应用主题：`家族 × 亮暗` 四选一。
//!
//! - 家族：`Gruvbox`（暖色界面 / 画布）与 `Atom`（egui 默认中性色）；
//! - 亮暗：只由一个 `dark` 布尔承载。
//!
//! 几何对象颜色**不在这里**（见 `monkey::theme::Palette`），
//! 本模块只决定界面 / 画布的中性色。

use eframe::egui::{self, Visuals};

use super::gruvbox;
use crate::i18n::Text;
use crate::lang::Lang;
use crate::scene::style::{CanvasColors, canvas_colors};
use crate::view::theme::ThemeId;

/// 四套主题。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    GruvboxNight,
    GruvboxDay,
    AtomNight,
    AtomDay,
}

impl Theme {
    /// 下拉框中的顺序。
    pub const ALL: [Theme; 4] = [
        Theme::GruvboxNight,
        Theme::GruvboxDay,
        Theme::AtomNight,
        Theme::AtomDay,
    ];

    /// 当前语言下的显示名称。
    pub const fn label(self, lang: Lang) -> &'static str {
        match self {
            Theme::GruvboxNight => Text::ThemeGruvboxNight.text(lang),
            Theme::GruvboxDay => Text::ThemeGruvboxDay.text(lang),
            Theme::AtomNight => Text::ThemeAtomNight.text(lang),
            Theme::AtomDay => Text::ThemeAtomDay.text(lang),
        }
    }

    /// 纯主题标识（可进入文档/导出配置）。
    pub const fn id(self) -> ThemeId {
        match self {
            Theme::GruvboxNight => ThemeId::GruvboxNight,
            Theme::GruvboxDay => ThemeId::GruvboxDay,
            Theme::AtomNight => ThemeId::AtomNight,
            Theme::AtomDay => ThemeId::AtomDay,
        }
    }

    /// 从纯主题标识构造界面主题。
    pub const fn from_id(id: ThemeId) -> Self {
        match id {
            ThemeId::GruvboxNight => Theme::GruvboxNight,
            ThemeId::GruvboxDay => Theme::GruvboxDay,
            ThemeId::AtomNight => Theme::AtomNight,
            ThemeId::AtomDay => Theme::AtomDay,
        }
    }

    /// 是否暗色。
    pub const fn dark(self) -> bool {
        self.id().dark()
    }

    /// 对应的 egui 视觉。
    pub fn visuals(self) -> Visuals {
        match self {
            Theme::GruvboxNight => gruvbox::dark(),
            Theme::GruvboxDay => gruvbox::light(),
            Theme::AtomNight => Visuals::dark(),
            Theme::AtomDay => Visuals::light(),
        }
    }

    /// 对应的画布底图配色（家族 × 亮暗）。
    pub const fn canvas_colors(self) -> CanvasColors {
        canvas_colors(self.id())
    }

    /// 由系统亮暗偏好选默认主题（Gruvbox 家族）。
    pub const fn from_system(dark: bool) -> Self {
        if dark {
            Theme::GruvboxNight
        } else {
            Theme::GruvboxDay
        }
    }

    /// 应用主题；与当前视觉一致时不做任何事。
    ///
    /// 只比较 `panel_fill` 与 `dark_mode`，用于兜底系统主题变化导致的视觉重置。
    pub fn apply(self, ctx: &egui::Context) {
        let want = self.visuals();
        let (cur_panel, cur_dark) = {
            let style = ctx.global_style();
            (style.visuals.panel_fill, style.visuals.dark_mode)
        };
        if cur_panel != want.panel_fill || cur_dark != want.dark_mode {
            ctx.set_visuals(want);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Theme;
    use crate::lang::Lang;

    #[test]
    fn four_themes_are_unique_and_consistent() {
        assert_eq!(Theme::ALL.len(), 4);
        for lang in Lang::ALL {
            let mut labels: Vec<_> = Theme::ALL.iter().map(|t| t.label(lang)).collect();
            labels.sort_unstable();
            labels.dedup();
            assert_eq!(labels.len(), 4, "四个主题名称唯一");
        }
        for t in Theme::ALL {
            assert_eq!(
                t.visuals().dark_mode,
                t.dark(),
                "{} 的亮暗标志",
                t.label(Lang::Zh)
            );
        }
        assert!(Theme::from_system(true).dark());
        assert!(!Theme::from_system(false).dark());
    }
}
