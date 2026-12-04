// src/lang.rs
//! 界面语言标识与系统语言检测。
//!
//! 只负责"当前是哪种语言"，不含任何文案；文案见 [`crate::i18n`]。
//! 独立成模块是为了让 `monkey` 等底层模块只依赖这个轻量枚举，
//! 而不依赖整套 UI 文案表。

/// 界面语言。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Lang {
    /// 简体中文。
    #[default]
    Zh,
    /// English。
    En,
}

impl Lang {
    /// 下拉框中的顺序。
    pub const ALL: [Lang; 2] = [Lang::Zh, Lang::En];

    /// 语言自称（始终用该语言本身显示，不翻译）。
    pub const fn label(self) -> &'static str {
        match self {
            Lang::Zh => "中文",
            Lang::En => "English",
        }
    }

    /// 由 BCP 47 / POSIX 语言标签判定：`zh*` → 中文，其余 → English。
    pub fn from_locale(locale: &str) -> Self {
        if locale.trim().to_ascii_lowercase().starts_with("zh") {
            Lang::Zh
        } else {
            Lang::En
        }
    }

    /// 取系统语言作为默认值。
    pub fn from_system() -> Self {
        Self::from_locale(&sys_locale::get_locale().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::Lang;

    #[test]
    fn locale_mapping() {
        for zh in ["zh", "zh-CN", "zh-Hans", "ZH_hans_CN", " zh-TW "] {
            assert_eq!(Lang::from_locale(zh), Lang::Zh, "{zh}");
        }
        for en in ["en", "en-US", "fr-FR", "ja-JP", "", "de"] {
            assert_eq!(Lang::from_locale(en), Lang::En, "{en}");
        }
    }

    #[test]
    fn self_labels_are_unique() {
        let mut labels: Vec<_> = Lang::ALL.iter().map(|l| l.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), Lang::ALL.len());
    }
}
