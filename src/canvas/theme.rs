//! 纯主题标识（不依赖 egui/wgpu），供文档导出设置、离屏导出与 UI 共同使用。

use super::styles::CanvasColors;

/// 四套画布/界面主题的稳定标识。
///
/// 文档中只保存这个纯枚举；egui 界面视觉由 `gmk3_app::theme::Theme` 负责。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeId {
    GruvboxNight,
    #[default]
    GruvboxDay,
    AtomNight,
    AtomDay,
}

impl ThemeId {
    /// 下拉框顺序。
    pub const ALL: [ThemeId; 4] = [
        ThemeId::GruvboxNight,
        ThemeId::GruvboxDay,
        ThemeId::AtomNight,
        ThemeId::AtomDay,
    ];

    /// 是否暗色。
    pub const fn dark(self) -> bool {
        matches!(self, ThemeId::GruvboxNight | ThemeId::AtomNight)
    }

    /// 对应的画布底图配色。
    pub const fn canvas_colors(self) -> CanvasColors {
        match self {
            ThemeId::GruvboxNight => CanvasColors::GRUVBOX_DARK,
            ThemeId::GruvboxDay => CanvasColors::GRUVBOX_LIGHT,
            ThemeId::AtomNight => CanvasColors::DARK,
            ThemeId::AtomDay => CanvasColors::LIGHT,
        }
    }

    /// `.gmk3` 中的稳定名称。
    pub const fn dsl_name(self) -> &'static str {
        match self {
            ThemeId::GruvboxNight => "gruvbox-night",
            ThemeId::GruvboxDay => "gruvbox-day",
            ThemeId::AtomNight => "atom-night",
            ThemeId::AtomDay => "atom-day",
        }
    }

    /// 解析 `.gmk3` 主题名；同时容忍下划线写法。
    pub fn from_dsl_name(s: &str) -> Option<Self> {
        match s {
            "gruvbox-night" | "gruvbox_night" => Some(ThemeId::GruvboxNight),
            "gruvbox-day" | "gruvbox_day" => Some(ThemeId::GruvboxDay),
            "atom-night" | "atom_night" => Some(ThemeId::AtomNight),
            "atom-day" | "atom_day" => Some(ThemeId::AtomDay),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_names_round_trip() {
        for id in ThemeId::ALL {
            assert_eq!(ThemeId::from_dsl_name(id.dsl_name()), Some(id));
            assert_eq!(id.dark(), id.canvas_colors() == CanvasColors::DARK || id.canvas_colors() == CanvasColors::GRUVBOX_DARK);
        }
        assert_eq!(ThemeId::from_dsl_name("nope"), None);
        assert!(!ThemeId::default().dark());
    }
}
