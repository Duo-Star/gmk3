//! egui 应用的临时界面状态（不进入 .gmk3，也不属于几何求解层）。

use super::commands::AppCommand;
use crate::document::Document;
use crate::gmk3_app::components::code_editor::HighlightCache;
use crate::i18n::Text;
use crate::lang::Lang;
use crate::monkey::ObjectId;
use crate::monkey::gmk::Diagnostic;

#[cfg(target_arch = "wasm32")]
use web_time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use super::view_motion::ViewAnim;
use crate::gmk3_app::theme::Theme;
use crate::view::{ComplexFace, LineStyleId};

#[cfg(target_os = "android")]
pub(crate) struct PerfLog {
    pub(crate) t0: Instant,
    pub(crate) frames: u32,
    pub(crate) frame_ms: f64,
    pub(crate) solve_ms: f64,
}

/// 拖拽语义。
#[derive(Clone, Copy)]
pub(crate) enum DragMode {
    /// 自由点：`d_xyz_f_f_f` 写回齐次坐标（含灭线吸附 `z=0`），
    /// 旧文档 `d_xy_f_f` 保持写回两个仿射分量。
    Free { homogeneous: bool },
    /// 参数点：改其字面量实参（沿所引用的直线/曲线滑动求参数）。
    Param { lit_slot: usize, ref_id: ObjectId },
}

/// 复仿射视图画布拖拽：框架旋转或某个面内平移。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ComplexDragMode {
    Rotate,
    Pan(ComplexFace),
}

/// 拖拽中的对象。
pub(crate) struct DragState {
    pub(crate) id: ObjectId,
    pub(crate) mode: DragMode,
    pub(crate) before: Document,
}

/// 通过 iframe postMessage 加载 DSL 后显示哪个页面。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EmbedDisplay {
    Canvas,
    Overview,
}

/// iframe 嵌入加载 DSL 的校验错误。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Debug)]
pub(crate) enum EmbedLoadError {
    Parse(Vec<Diagnostic>),
    UnknownGeometry(String),
    ViewOutOfRange(usize),
}

impl std::fmt::Display for EmbedLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EmbedLoadError::Parse(_) => write!(f, "DSL 解析失败"),
            EmbedLoadError::UnknownGeometry(name) => write!(f, "几何图表不存在：{name}"),
            EmbedLoadError::ViewOutOfRange(index) => write!(f, "视图下标越界：{index}"),
        }
    }
}

/// gmk3 文本对话框类型。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DslDialogKind {
    Import,
    Export,
}

/// 导入 / 导出对话框状态。
pub(crate) struct DslDialogState {
    pub(crate) kind: DslDialogKind,
    pub(crate) text: String,
    /// 导出时是否包含 `[views]` 分区。
    pub(crate) include_views: bool,
    /// 结构化诊断：绘制时按当前语言渲染，切换语言即时生效。
    pub(crate) error: Option<Vec<Diagnostic>>,
    /// 语法高亮缓存（名字 → 颜色，由当前文本的解析结果生成）
    pub(crate) highlight: crate::gmk3_app::components::code_editor::HighlightCache,
}

/// 注释编辑目标（只对应 IR 里的两个槽位或文档末尾）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum NoteTarget {
    Above(ObjectId),
    Inline(ObjectId),
    Tail,
}

/// 编辑入口：对象列表 / 属性栏。
///
/// 同一个目标只在一个 surface 显示编辑器，避免两侧同时抢焦点。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum NoteSurface {
    Objects,
    Properties,
}

/// 正在就地编辑的注释。
pub(crate) struct CommentEdit {
    pub(crate) surface: NoteSurface,
    pub(crate) target: NoteTarget,
    pub(crate) buffer: String,
    /// 刚进入编辑：下一帧请求焦点。
    pub(crate) request_focus: bool,
}

/// 空标签页 / 首页上正在编辑的文本字段。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PageField {
    Title,
    Subtitle,
    Content,
}

pub(crate) struct PageEdit {
    pub(crate) field: PageField,
    pub(crate) request_focus: bool,
}

/// 「代码」全局页的编辑状态：文本、诊断、未应用标记与高亮缓存。
pub(crate) struct CodePageState {
    pub(crate) text: String,
    pub(crate) error: Option<Vec<Diagnostic>>,
    /// 文本自上次应用后是否又被修改。
    pub(crate) dirty: bool,
    /// 已排队等待下一帧提交的应用命令，避免重复入队。
    pub(crate) apply_queued: bool,
    /// 上一帧代码页是否可见（用于“每次进入时规范化文本”）。
    pub(crate) visible: bool,
    pub(crate) highlight: HighlightCache,
}

impl Default for CodePageState {
    fn default() -> Self {
        Self {
            text: String::new(),
            error: None,
            dirty: false,
            apply_queued: false,
            visible: false,
            highlight: HighlightCache::default(),
        }
    }
}

/// 对象列表里正在编辑的实数（弹出输入框，不改变几何选中）。
pub(crate) struct LiteralEdit {
    pub(crate) head: ObjectId,
    pub(crate) slot: u8,
    pub(crate) text: String,
    /// 刚打开：下一帧请求输入框焦点。
    pub(crate) request_focus: bool,
}

/// 构造行右键菜单动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoteMenuAction {
    AddAbove(ObjectId),
    AddInline(ObjectId),
    Wiki(&'static str),
}

/// 移动端页面行上的单次动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PageRowAction {
    Switch,
    Clone,
    Rename,
    Close,
}

/// 底部全局标签页（与几何图表切换互斥单选）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum GlobalTab {
    Overview,
    Code,
    Ai,
}

impl GlobalTab {
    pub(crate) const ALL: [GlobalTab; 3] = [GlobalTab::Overview, GlobalTab::Code, GlobalTab::Ai];

    pub(crate) fn label(self, lang: Lang) -> &'static str {
        match self {
            GlobalTab::Overview => Text::Overview.text(lang),
            GlobalTab::Code => Text::Code.text(lang),
            GlobalTab::Ai => Text::Ai.text(lang),
        }
    }
}

/// 移动端「页面」sheet 顶部的子标签页。
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum MobilePageTab {
    #[default]
    Overview,
    Code,
    Ai,
}

impl DslDialogState {
    pub(crate) fn new(kind: DslDialogKind, text: String, error: Option<Vec<Diagnostic>>) -> Self {
        Self {
            kind,
            text,
            include_views: false,
            error,
            highlight: Default::default(),
        }
    }
}

/// 上一帧画布输入区域快照：下一帧解算前用于续接进行中的拖拽手势。
#[derive(Clone, Copy, Debug)]
pub(crate) struct CanvasInputSnapshot {
    pub(crate) rect: eframe::egui::Rect,
    pub(crate) viewport_pt: [f32; 2],
    pub(crate) viewport_px: [f32; 2],
}

/// egui 侧全部临时界面状态（不进入 .gmk3）。
pub(crate) struct UiState {
    pub(crate) global_tab: Option<GlobalTab>,
    /// 启动首帧进入总览（方向未知，等第一帧按横竖屏应用）。
    pub(crate) start_overview: bool,
    pub(crate) code_page: CodePageState,
    pub(crate) page_edit: Option<PageEdit>,
    pub(crate) header_edit_before: Option<Document>,
    pub(crate) view_rename: Option<(String, usize, String)>,
    pub(crate) geometry_rename: Option<(String, String)>,
    pub(crate) geometry_delete: Option<String>,
    pub(crate) examples_picker: bool,
    pub(crate) version_dialog: bool,
    pub(crate) drag: Option<DragState>,
    /// 复仿射视图画布手势状态（不进文档）。
    pub(crate) complex_drag: Option<ComplexDragMode>,
    /// 构造等待点时鼠标当前的点预览解析（实时更新待定条参数 chip）。
    pub(crate) pending_point: Option<crate::gmk3_app::actions::point::PointPreview>,
    pub(crate) delete_confirm: Option<ObjectId>,
    pub(crate) comment_edit: Option<CommentEdit>,
    pub(crate) literal_edit: Option<LiteralEdit>,
    pub(crate) dsl_dialog: Option<DslDialogState>,
    pub(crate) was_multi_touch: bool,
    pub(crate) mobile_active_tab: Option<crate::gmk3_app::widgets::MobileTab>,
    pub(crate) mobile_last_tab: Option<crate::gmk3_app::widgets::MobileTab>,
    pub(crate) mobile_page_tab: MobilePageTab,
    pub(crate) mobile_sheet_ratio: f32,
    pub(crate) mobile_switch_anim: f32,
    /// 操作栏一级分类（桌面操作栏左侧分类列 / 竖屏操作页下拉）；按当前上下文校验回退。
    pub(crate) action_tab: Option<crate::gmk3_app::actions::ActionTab>,
    /// 待下一帧开始应用的文档/几何命令队列（每帧只解算一次）。
    pub(crate) pending_commands: Vec<AppCommand>,
    /// 上一帧画布区域（用于解算前处理进行中的点拖拽）。
    pub(crate) canvas_input: Option<CanvasInputSnapshot>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            global_tab: None,
            start_overview: false,
            code_page: CodePageState::default(),
            page_edit: None,
            header_edit_before: None,
            view_rename: None,
            geometry_rename: None,
            geometry_delete: None,
            examples_picker: false,
            version_dialog: false,
            drag: None,
            complex_drag: None,
            pending_point: None,
            delete_confirm: None,
            comment_edit: None,
            literal_edit: None,
            dsl_dialog: None,
            was_multi_touch: false,
            mobile_active_tab: None,
            mobile_last_tab: None,
            mobile_page_tab: MobilePageTab::Overview,
            mobile_sheet_ratio: 0.3,
            mobile_switch_anim: 1.0,
            action_tab: None,
            pending_commands: Vec::new(),
            canvas_input: None,
        }
    }
}

/// 设备/平台/时间等运行态配置。
pub(crate) struct RuntimeState {
    pub(crate) start_time: Instant,
    pub(crate) paused: bool,
    pub(crate) paused_t: f64,
    pub(crate) time_sec: f64,
    pub(crate) swap_buttons: bool,
    pub(crate) theme: Theme,
    /// 应用级线条渲染风格（不写入 .gmk3）；启动默认 normal。
    pub(crate) line_style: LineStyleId,
    pub(crate) lang: Lang,
    /// 视角动画瞬时状态（不进入 Document）
    pub(crate) view_anim: ViewAnim,
    #[cfg(target_arch = "wasm32")]
    pub(crate) web_color_hex: Option<String>,
    #[cfg(target_os = "android")]
    pub(crate) perf: PerfLog,
    #[cfg(target_os = "android")]
    pub(crate) cjk_checked: bool,
}

impl RuntimeState {
    pub(crate) fn new(theme: Theme, lang: Lang) -> Self {
        Self {
            start_time: Instant::now(),
            paused: false,
            paused_t: 0.0,
            time_sec: 0.0,
            swap_buttons: false,
            theme,
            line_style: LineStyleId::default(),
            lang,
            view_anim: ViewAnim::default(),
            #[cfg(target_arch = "wasm32")]
            web_color_hex: None,
            #[cfg(target_os = "android")]
            perf: PerfLog {
                t0: Instant::now(),
                frames: 0,
                frame_ms: 0.0,
                solve_ms: 0.0,
            },
            #[cfg(target_os = "android")]
            cjk_checked: false,
        }
    }
}
