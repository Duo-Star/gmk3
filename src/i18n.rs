// src/i18n.rs
//! 国际化文案：中英双语文本表与格式化。
//!
//! # 设计
//!
//! - [`Lang`](crate::lang::Lang) 是运行期状态，切换语言只改这个值；
//! - 所有固定文案集中在 [`Text`] 表里，宏展开成 `text(lang)` 的静态查表，
//!   漏翻一条会直接编译失败；
//! - 带参数的文案不做通用模板引擎，而是每条一个函数（[`props_title`] 等），
//!   让两种语言各自保留自然语序；
//! - 解析诊断在 [`crate::monkey::gmk`] 里保存为结构化数据，
//!   到绘制时才通过 [`diagnostic`] 渲染成当前语言的句子。

use crate::canvas::plotter::GridMode;
use crate::lang::Lang;
use crate::monkey::GeoKind;
use crate::monkey::gmk::{DiagKind, Diagnostic};

macro_rules! texts {
    ($($variant:ident = ($zh:literal, $en:literal $(,)?),)+ $(,)?) => {
        /// 一条固定 UI 文案（中英两版）。
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Text {
            $($variant),+
        }

        impl Text {
            /// 全部文案（用于完整性测试）。
            pub const ALL: &'static [Text] = &[$(Text::$variant),+];

            /// 取当前语言下的文本。
            pub const fn text(self, lang: Lang) -> &'static str {
                match (self, lang) {
                    $((Text::$variant, Lang::Zh) => $zh,)+
                    $((Text::$variant, Lang::En) => $en),+
                }
            }
        }
    };
}

texts! {
    // ---- 面板 / 分区标题 ----
    ActBar = ("操作栏", "Actions"),
    ToolBar = ("工具栏", "Tools"),
    ObjectList = ("对象列表", "Objects"),
    Theme = ("主题", "Theme"),
    Language = ("语言", "Language"),
    SectionDisplay = ("显示", "Display"),
    SectionInteraction = ("交互", "Interaction"),
    ViewMatrix = ("视角矩阵", "View matrix"),
    SectionInfo = ("信息", "Info"),
    PropsCanvas = ("属性 - 画布", "Properties · Canvas"),

    // ---- 对象属性 ----
    Color = ("颜色", "Color"),
    LineStyle = ("线型", "Line style"),
    Width = ("粗细", "Width"),
    Visible = ("显示", "Visible"),
    ShowLabel = ("显示标签", "Show label"),
    Draggable = ("可拖动", "Draggable"),

    // ---- 画布属性 ----
    ShowAxes = ("显示坐标轴", "Show axes"),
    ShowTickLabels = ("显示刻度文字", "Show tick labels"),
    ShowHorizon = ("显示灭线", "Show horizon"),
    SwapButtons = ("交换左右键", "Swap mouse buttons"),
    SnapToGrid = ("吸附主网格", "Snap to grid"),
    ResetTopView = ("重置为俯视", "Reset to top view"),
    FrontView = ("前视视角", "Front view"),
    SideView = ("侧视视角", "Side view"),
    HalfHeight = ("半高：", "Half-height:"),
    GridOff = ("无网格", "No grid"),
    GridMajor = ("主要网格", "Major grid"),
    GridFull = ("主要和次要网格", "Major + minor grid"),

    // ---- 工具栏 / 对话框 ----
    LoadExample = ("加载示例", "Load example"),
    ImportTitle = ("导入 gmk3", "Import gmk3"),
    ExportTitle = ("导出 gmk3", "Export gmk3"),
    ImportHint = (
        "粘贴或输入 .gmk3 文本，点击「确定」载入。",
        "Paste or type .gmk3 text, then click OK to load.",
    ),
    ExportHint = (
        "当前程序的 .gmk3 文本，可编辑后复制。",
        "The current program as .gmk3 text. Edit, then copy.",
    ),
    Confirm = ("确定", "OK"),
    Cancel = ("取消", "Cancel"),
    Copy = ("复制", "Copy"),
    Paste = ("粘贴", "Paste"),
    Delete = ("删除", "Delete"),
    DeleteTitle = ("删除对象？", "Delete object?"),
    DeleteNoDeps = (
        "只删除自身，没有依赖对象。",
        "Only this object is deleted; nothing depends on it.",
    ),

    // ---- 几何类型 ----
    KindDot = ("点", "Dot"),
    KindLine = ("直线", "Line"),
    KindConic = ("圆锥曲线", "Conic"),
    KindDuDot = ("骈点", "DuDot"),
    KindQuDot = ("四点形", "QuDot"),
    KindCrossLine = ("交叉直线", "CrossLine"),
    KindDuCrossLine = ("一对交叉直线", "DuCrossLine"),
    KindShortDot = ("点", "Dot"),
    KindShortLine = ("线", "Line"),
    KindShortConic = ("曲线", "Conic"),
    KindShortDuDot = ("骈点", "DuDot"),
    KindShortQuDot = ("四点形", "QuDot"),
    KindShortCrossLine = ("叉线", "CrossLine"),
    KindShortDuCrossLine = ("双叉线", "DuCrossLine"),
    ObjectFallback = ("对象", "Object"),
    Real = ("实数", "Real"),

    // ---- 移动端底栏 ----
    TabObjects = ("对象", "Objects"),
    TabAct = ("操作", "Actions"),
    TabProps = ("属性", "Props"),
    TabTools = ("工具", "Tools"),

    // ---- 主题名 ----
    ThemeGruvboxNight = ("Gruvbox 夜间", "Gruvbox Night"),
    ThemeGruvboxDay = ("Gruvbox 日间", "Gruvbox Day"),
    ThemeAtomNight = ("Atom 夜间", "Atom Night"),
    ThemeAtomDay = ("Atom 日间", "Atom Day"),
}

impl Lang {
    /// 取一条固定文案。
    #[inline]
    pub const fn t(self, text: Text) -> &'static str {
        text.text(self)
    }
}

// ---------------------------------------------------------------------------
// 词汇表
// ---------------------------------------------------------------------------

/// 几何类型的长名称。
pub const fn kind(lang: Lang, kind: GeoKind) -> &'static str {
    match kind {
        GeoKind::Dot => Text::KindDot.text(lang),
        GeoKind::Line => Text::KindLine.text(lang),
        GeoKind::Conic => Text::KindConic.text(lang),
        GeoKind::Ddot => Text::KindDuDot.text(lang),
        GeoKind::Qdot => Text::KindQuDot.text(lang),
        GeoKind::XLine => Text::KindCrossLine.text(lang),
        GeoKind::DXLine => Text::KindDuCrossLine.text(lang),
    }
}

/// 几何类型的短名称（名牌右上角）。
pub const fn kind_short(lang: Lang, kind: GeoKind) -> &'static str {
    match kind {
        GeoKind::Dot => Text::KindShortDot.text(lang),
        GeoKind::Line => Text::KindShortLine.text(lang),
        GeoKind::Conic => Text::KindShortConic.text(lang),
        GeoKind::Ddot => Text::KindShortDuDot.text(lang),
        GeoKind::Qdot => Text::KindShortQuDot.text(lang),
        GeoKind::XLine => Text::KindShortCrossLine.text(lang),
        GeoKind::DXLine => Text::KindShortDuCrossLine.text(lang),
    }
}

/// 网格模式名称。
pub const fn grid_mode(lang: Lang, mode: GridMode) -> &'static str {
    match mode {
        GridMode::Off => Text::GridOff.text(lang),
        GridMode::Major => Text::GridMajor.text(lang),
        GridMode::Full => Text::GridFull.text(lang),
    }
}

// ---------------------------------------------------------------------------
// 带参数的文案
// ---------------------------------------------------------------------------

/// 属性栏标题：`属性 - 点 A` / `Properties · Dot A`。
pub fn props_title(lang: Lang, kind: &str, name: &str) -> String {
    match lang {
        Lang::Zh => format!("属性 - {kind} {name}"),
        Lang::En => format!("Properties · {kind} {name}"),
    }
}

/// `名字: A` / `Name: A`。
pub fn field_name(lang: Lang, name: &str) -> String {
    match lang {
        Lang::Zh => format!("名字: {name}"),
        Lang::En => format!("Name: {name}"),
    }
}

/// `序号: 3` / `Index: 3`。
pub fn field_index(lang: Lang, index: u64) -> String {
    match lang {
        Lang::Zh => format!("序号: {index}"),
        Lang::En => format!("Index: {index}"),
    }
}

/// `类型: 点` / `Type: Dot`。
pub fn field_type(lang: Lang, kind: &str) -> String {
    match lang {
        Lang::Zh => format!("类型: {kind}"),
        Lang::En => format!("Type: {kind}"),
    }
}

/// 相机中心行的左括号（中文用全角括号与逗号，英文用半角）。
pub const fn center_open(lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => "中心（",
        Lang::En => "Center (",
    }
}

/// 中心坐标之间的分隔符。
pub const fn center_comma(lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => "，",
        Lang::En => ", ",
    }
}

/// 中心行的右括号。
pub const fn center_close(lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => "）",
        Lang::En => ")",
    }
}

/// `变换可逆：true` / `Invertible: true`。
pub fn invertible(lang: Lang, yes: bool) -> String {
    match lang {
        Lang::Zh => format!("变换可逆：{yes}"),
        Lang::En => format!("Invertible: {yes}"),
    }
}

/// 删除确认里的级联提示。
pub fn delete_dependents(lang: Lang, count: usize) -> String {
    match lang {
        Lang::Zh => format!("将一并删除 {count} 个对象（含依赖）："),
        Lang::En if count == 1 => "This also deletes 1 dependent object:".to_owned(),
        Lang::En => format!("This also deletes {count} dependent objects:"),
    }
}

// ---------------------------------------------------------------------------
// 解析诊断
// ---------------------------------------------------------------------------

/// 诊断定位前缀：`第 3 行第 5 列：…` / `Line 3, column 5: …`。
pub fn diag_location(lang: Lang, line: usize, col: usize, message: &str) -> String {
    match lang {
        Lang::Zh => format!("第 {line} 行第 {col} 列：{message}"),
        Lang::En => format!("Line {line}, column {col}: {message}"),
    }
}

/// 把一条结构化诊断渲染成当前语言的完整句子（含定位）。
pub fn diagnostic(lang: Lang, d: &Diagnostic) -> String {
    let message = match &d.kind {
        DiagKind::MissingColon => match lang {
            Lang::Zh => "缺少 ':' 与方法名".to_owned(),
            Lang::En => "missing ':' and method name".to_owned(),
        },
        DiagKind::UnknownMethod(name) => match lang {
            Lang::Zh => format!("未知方法「{name}」"),
            Lang::En => format!("unknown method \"{name}\""),
        },
        DiagKind::OutputNameCount { method, outs, got } => match lang {
            Lang::Zh => {
                format!("方法「{method}」产出 {outs} 个对象，需要 {outs} 个名字（得到 {got} 个）")
            }
            Lang::En => format!(
                "method \"{method}\" produces {outs} object(s) and needs {outs} name(s), got {got}"
            ),
        },
        DiagKind::IllegalName(name) => match lang {
            Lang::Zh => format!("非法名字「{name}」"),
            Lang::En => format!("invalid name \"{name}\""),
        },
        DiagKind::ReservedName(name) => match lang {
            Lang::Zh => format!("名字「{name}」与保留字冲突"),
            Lang::En => format!("name \"{name}\" conflicts with a reserved word"),
        },
        DiagKind::DuplicateDef(name) => match lang {
            Lang::Zh => format!("名字「{name}」重复定义"),
            Lang::En => format!("name \"{name}\" is already defined"),
        },
        DiagKind::DuplicateName(name) => match lang {
            Lang::Zh => format!("名字「{name}」重复"),
            Lang::En => format!("duplicate name \"{name}\""),
        },
        DiagKind::ArgCount { method, need, got } => match lang {
            Lang::Zh => format!("方法「{method}」需要 {need} 个实参，得到 {got} 个"),
            Lang::En => format!("method \"{method}\" expects {need} argument(s), got {got}"),
        },
        DiagKind::NeedReal(token) => match lang {
            Lang::Zh => format!("此处需要实数，得到「{token}」"),
            Lang::En => format!("expected a real number here, got \"{token}\""),
        },
        DiagKind::TypeMismatch {
            method,
            need,
            arg,
            got,
        } => match lang {
            Lang::Zh => format!(
                "类型不符：方法「{method}」此处需要{}，而「{arg}」是{}",
                kind(Lang::Zh, *need),
                kind(Lang::Zh, *got)
            ),
            Lang::En => format!(
                "type mismatch: method \"{method}\" expects {} here, but \"{arg}\" is {}",
                kind(Lang::En, *need),
                kind(Lang::En, *got)
            ),
        },
        DiagKind::UnknownName(name) => match lang {
            Lang::Zh => format!("未知名字「{name}」（未定义或前向引用）"),
            Lang::En => format!("unknown name \"{name}\" (undefined or used before definition)"),
        },
    };
    diag_location(lang, d.line, d.col, &message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has_cjk(s: &str) -> bool {
        s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
    }

    #[test]
    fn every_text_has_both_languages() {
        for &text in Text::ALL {
            for lang in Lang::ALL {
                assert!(!text.text(lang).is_empty(), "{text:?} / {lang:?} 为空");
            }
        }
    }

    #[test]
    fn english_text_has_no_cjk() {
        for &text in Text::ALL {
            let s = text.text(Lang::En);
            assert!(!has_cjk(s), "{text:?} 的英文文案含汉字：{s}");
        }
    }

    #[test]
    fn dynamic_texts_are_localized() {
        assert_eq!(props_title(Lang::Zh, "点", "A"), "属性 - 点 A");
        assert_eq!(props_title(Lang::En, "Dot", "A"), "Properties · Dot A");
        assert_eq!(invertible(Lang::Zh, true), "变换可逆：true");
        assert_eq!(invertible(Lang::En, true), "Invertible: true");
        assert_eq!(
            delete_dependents(Lang::Zh, 2),
            "将一并删除 2 个对象（含依赖）："
        );
        assert_eq!(
            delete_dependents(Lang::En, 1),
            "This also deletes 1 dependent object:"
        );
        assert_eq!(
            delete_dependents(Lang::En, 3),
            "This also deletes 3 dependent objects:"
        );
    }

    #[test]
    fn diagnostic_renders_both_languages() {
        let d = Diagnostic {
            line: 3,
            col: 5,
            kind: DiagKind::UnknownMethod("d_zzz".to_owned()),
        };
        assert_eq!(
            diagnostic(Lang::Zh, &d),
            "第 3 行第 5 列：未知方法「d_zzz」"
        );
        assert_eq!(
            diagnostic(Lang::En, &d),
            "Line 3, column 5: unknown method \"d_zzz\""
        );
        assert!(!has_cjk(&diagnostic(Lang::En, &d)));

        let d = Diagnostic {
            line: 1,
            col: 2,
            kind: DiagKind::TypeMismatch {
                method: "l_join_d_d".to_owned(),
                need: GeoKind::Dot,
                arg: "l".to_owned(),
                got: GeoKind::Line,
            },
        };
        assert_eq!(
            diagnostic(Lang::En, &d),
            "Line 1, column 2: type mismatch: method \"l_join_d_d\" expects Dot here, but \"l\" is Line"
        );
    }
}
