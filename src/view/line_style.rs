//! 应用级线条渲染风格标识（不属于颜色主题，也不进入 `.gmk3` DSL）。
//!
//! 内置两种硬编码风格：`ink`（古书油墨质感）与 `normal`（当前干净线条）。
//! 默认启动风格为 `normal`；由界面设置菜单切换，仅存在于运行时与导出参数。

/// 线条渲染风格标识。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineStyleId {
    /// 古书油墨线条：边缘不规则起伏，无墨晕、不断墨。
    Ink,
    /// 干净线条：与既有渲染完全一致（默认）。
    #[default]
    Normal,
}

impl LineStyleId {
    /// 设置菜单顺序：默认风格 normal 在前。
    pub const ALL: [Self; 2] = [Self::Normal, Self::Ink];

    /// 稳定名称（界面与 CLI 统一使用小写）。
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ink => "ink",
            Self::Normal => "normal",
        }
    }

    /// 从名称解析（容忍大小写）。
    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "ink" => Some(Self::Ink),
            "normal" => Some(Self::Normal),
            _ => None,
        }
    }

    /// GPU uniform 编码：0 = normal，1 = ink。
    pub const fn shader_code(self) -> u32 {
        match self {
            Self::Normal => 0,
            Self::Ink => 1,
        }
    }

    /// 是否启用油墨线条着色器。
    pub const fn is_ink(self) -> bool {
        matches!(self, Self::Ink)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_default_is_normal() {
        assert_eq!(LineStyleId::default(), LineStyleId::Normal);
        for id in LineStyleId::ALL {
            assert_eq!(LineStyleId::from_name(id.name()), Some(id));
        }
        assert_eq!(LineStyleId::from_name("INK"), Some(LineStyleId::Ink));
        assert_eq!(LineStyleId::from_name("normal "), Some(LineStyleId::Normal));
        assert_eq!(LineStyleId::from_name("other"), None);
    }

    #[test]
    fn shader_codes_are_distinct() {
        assert_eq!(LineStyleId::Normal.shader_code(), 0);
        assert_eq!(LineStyleId::Ink.shader_code(), 1);
    }
}
