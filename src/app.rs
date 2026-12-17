// src/app.rs

use crate::canvas::camera::Mat3F64;
use crate::canvas::labels::CanvasLabel;
use crate::canvas::plotter::{GridMode, Plotter};
use crate::canvas::projection::{ViewKind, ViewProjection, ViewSet};
use crate::canvas::renderer::{CanvasCallback, CanvasGpuResources};
use crate::document::Document;
use crate::gmk3_app::actions::{Action, ActionManager, Outcome};
use crate::gmk3_app::components::code_editor::HighlightCache;
use crate::gmk3_app::components::top_menu::{self, TopMenuAction};
use crate::gmk3_app::components::value_field;
use crate::gmk3_app::widgets::{MobileTab, draw_canvas_labels, draw_tab_icon};
use crate::i18n::{self, Text};
use crate::lang::Lang;
use crate::monkey::gmk::Diagnostic;
use crate::monkey::theme::{Palette, Shape};
use crate::monkey::view::Emphasis;
use crate::monkey::{Arg, FIRST_USER_ID, GeoKind, GeoObject, Monkey, NoteSlot, ObjectId};
use crate::pakoo_forest::geo::Dot;
use eframe::{egui, egui_wgpu};
use egui::{Color32, CornerRadius, Sense, Stroke, pos2, vec2};

#[cfg(target_arch = "wasm32")]
use web_time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[cfg(target_os = "android")]
struct PerfLog {
    t0: Instant,
    frames: u32,
    frame_ms: f64,
    solve_ms: f64,
}

/// 拖拽语义。
#[derive(Clone, Copy)]
enum DragMode {
    /// 自由点：改其全部字面量实参（世界坐标）。
    Free,
    /// 参数点：改其字面量实参（沿所引用的直线/曲线滑动求参数）。
    Param { lit_slot: usize, ref_id: ObjectId },
}

/// 拖拽中的对象。
struct DragState {
    id: ObjectId,
    mode: DragMode,
    before: Document,
}

// 内嵌示例文件：由 build.rs 扫描 `examples/*.gmk3` 生成（编译期，运行时零开销）。
include!(concat!(env!("OUT_DIR"), "/examples.rs"));

/// 对象绘制粗细的上下限（与属性栏滑块一致）。
const OBJECT_WIDTH_MIN: f32 = 0.75;
const OBJECT_WIDTH_MAX: f32 = 2.0;

/// 移动端「页面 · 图表」里图表标题行的高度（也即右侧 `⋯` 按钮的边长）。
const GEOMETRY_ROW_HEIGHT: f32 = 36.0;

/// gmk3 文本对话框类型。
#[derive(Clone, Copy, PartialEq, Eq)]
enum DslDialogKind {
    Import,
    Export,
}

/// 导入 / 导出对话框状态。
struct DslDialogState {
    kind: DslDialogKind,
    text: String,
    /// 导出时是否包含 `[views]` 分区。
    include_views: bool,
    /// 结构化诊断：绘制时按当前语言渲染，切换语言即时生效。
    error: Option<Vec<Diagnostic>>,
    /// 语法高亮缓存（名字 → 颜色，由当前文本的解析结果生成）
    highlight: crate::gmk3_app::components::code_editor::HighlightCache,
}

/// 注释编辑目标（只对应 IR 里的两个槽位或文档末尾）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum NoteTarget {
    Above(ObjectId),
    Inline(ObjectId),
    Tail,
}

/// 编辑入口：对象列表 / 属性栏。
///
/// 同一个目标只在一个 surface 显示编辑器，避免两侧同时抢焦点。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum NoteSurface {
    Objects,
    Properties,
}

/// 正在就地编辑的注释。
struct CommentEdit {
    surface: NoteSurface,
    target: NoteTarget,
    buffer: String,
    /// 刚进入编辑：下一帧请求焦点。
    request_focus: bool,
}

/// 空标签页 / 首页上正在编辑的文本字段。
#[derive(Clone, Copy, PartialEq, Eq)]
enum PageField {
    Title,
    Subtitle,
    Content,
}

struct PageEdit {
    field: PageField,
    request_focus: bool,
}

/// 「代码」全局页的编辑状态：文本、诊断、未应用标记与高亮缓存。
struct CodePageState {
    text: String,
    error: Option<Vec<Diagnostic>>,
    /// 文本自上次应用后是否又被修改。
    dirty: bool,
    /// 上一帧代码页是否可见（用于“每次进入时规范化文本”）。
    visible: bool,
    highlight: HighlightCache,
}

impl Default for CodePageState {
    fn default() -> Self {
        Self {
            text: String::new(),
            error: None,
            dirty: false,
            visible: false,
            highlight: HighlightCache::default(),
        }
    }
}

/// 对象列表里正在编辑的实数（弹出输入框，不改变几何选中）。
struct LiteralEdit {
    head: ObjectId,
    slot: u8,
    text: String,
    /// 刚打开：下一帧请求输入框焦点。
    request_focus: bool,
}

/// 构造行右键菜单动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoteMenuAction {
    AddAbove(ObjectId),
    AddInline(ObjectId),
    Details(ObjectId),
}

/// 移动端页面行上的单次动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PageRowAction {
    Switch,
    Clone,
    Rename,
    Close,
}

/// 底部全局标签页（与几何图表切换互斥单选）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum GlobalTab {
    Overview,
    Code,
    Ai,
}

impl GlobalTab {
    const ALL: [GlobalTab; 3] = [GlobalTab::Overview, GlobalTab::Code, GlobalTab::Ai];

    fn label(self, lang: Lang) -> &'static str {
        match self {
            GlobalTab::Overview => Text::Overview.text(lang),
            GlobalTab::Code => Text::Code.text(lang),
            GlobalTab::Ai => Text::Ai.text(lang),
        }
    }
}

/// 移动端「页面」sheet 顶部的子标签页。
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum MobilePageTab {
    #[default]
    Charts,
    Overview,
    Code,
    Ai,
}

impl DslDialogState {
    fn new(kind: DslDialogKind, text: String, error: Option<Vec<Diagnostic>>) -> Self {
        Self {
            kind,
            text,
            include_views: false,
            error,
            highlight: Default::default(),
        }
    }
}

/// 把解析诊断按当前语言拼成多行提示。
fn format_diagnostics(lang: Lang, diags: &[Diagnostic]) -> String {
    diags
        .iter()
        .map(|d| d.message(lang))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 删除弹窗里的对象名标签（M3 破坏性容器色）。
fn delete_tag(ui: &mut egui::Ui, text: &str, pal: &crate::gmk3_app::components::colors::M3Colors) {
    let font = egui::FontId::proportional(12.0);
    let w = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::WHITE)
        .size()
        .x;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w + 14.0, 22.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(6), pal.error_container);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font,
        pal.on_error_container,
    );
}

/// Del 键的状态机结果（便于单测）。
#[derive(Clone, Copy, Debug, PartialEq)]
enum DeleteShortcut {
    None,
    /// 打开删除确认框。
    Open(ObjectId),
    /// 确认删除。
    Confirm,
    /// 取消删除框。
    Cancel,
}

fn delete_shortcut(
    dialog_open: bool,
    selected: Option<ObjectId>,
    enter: bool,
    del: bool,
    esc: bool,
) -> DeleteShortcut {
    if dialog_open {
        if enter || del {
            DeleteShortcut::Confirm
        } else if esc {
            DeleteShortcut::Cancel
        } else {
            DeleteShortcut::None
        }
    } else if del {
        selected
            .map(DeleteShortcut::Open)
            .unwrap_or(DeleteShortcut::None)
    } else {
        DeleteShortcut::None
    }
}

/// 示例文件的简介：取第一条非版本头的 `//` 注释。
fn example_summary(text: &str) -> Option<&str> {
    text.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix("//")?.trim();
        (!rest.is_empty() && !rest.starts_with("gmk3 ")).then_some(rest)
    })
}

/// 示例选择行。
fn example_row(
    ui: &mut egui::Ui,
    name: &str,
    summary: Option<&str>,
    pal: &crate::gmk3_app::components::colors::M3Colors,
) -> bool {
    let width = ui.available_width().max(1.0);
    let height = if summary.is_some() { 46.0 } else { 34.0 };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(8),
                crate::gmk3_app::components::colors::with_alpha(pal.primary, 0.08),
            );
        }
        let name_pos = if summary.is_some() {
            egui::pos2(rect.left() + 10.0, rect.top() + 8.0)
        } else {
            egui::pos2(rect.left() + 10.0, rect.center().y)
        };
        ui.painter().text(
            name_pos,
            if summary.is_some() {
                egui::Align2::LEFT_TOP
            } else {
                egui::Align2::LEFT_CENTER
            },
            name,
            egui::FontId::proportional(13.5),
            pal.on_surface,
        );
        if let Some(summary) = summary {
            ui.painter().text(
                egui::pos2(rect.left() + 10.0, rect.top() + 26.0),
                egui::Align2::LEFT_TOP,
                summary,
                egui::FontId::proportional(11.0),
                pal.on_surface_variant,
            );
        }
        ui.painter().text(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            "›",
            egui::FontId::proportional(14.0),
            pal.on_surface_variant,
        );
    }
    response.clicked()
}

/// 对话框按钮产生的动作。
#[derive(Default)]
struct DialogFlags {
    close: bool,
    copy: bool,
    paste: bool,
    confirm: bool,
    views_changed: bool,
}

/// 导入 / 导出对话框的内容（Modal 与 BottomSheet 共用）。
fn dsl_dialog_content(
    ui: &mut egui::Ui,
    dialog: &mut DslDialogState,
    is_import: bool,
    editor_h: f32,
    lang: Lang,
    flags: &mut DialogFlags,
) {
    ui.heading(if is_import {
        Text::ImportTitle.text(lang)
    } else {
        Text::ExportTitle.text(lang)
    });
    ui.label(if is_import {
        Text::ImportHint.text(lang)
    } else {
        Text::ExportHint.text(lang)
    });
    if !is_import {
        let mut include = dialog.include_views;
        if crate::gmk3_app::components::checkbox::checkbox(
            ui,
            &mut include,
            Text::ExportIncludeViews.text(lang),
        )
        .changed()
        {
            dialog.include_views = include;
            flags.views_changed = true;
        }
    }
    dialog.highlight.sync(&dialog.text);
    egui::ScrollArea::vertical()
        .max_height(editor_h.max(80.0))
        .show(ui, |ui| {
            crate::gmk3_app::components::code_editor::CodeEditor::new(
                &mut dialog.text,
                dialog.highlight.colors(),
            )
            .id_salt("dsl_dialog_editor")
            .desired_rows(10)
            .line_numbers(true)
            .show(ui);
        });
    if let Some(diags) = &dialog.error {
        ui.colored_label(ui.visuals().error_fg_color, format_diagnostics(lang, diags));
    }
    ui.separator();
    ui.horizontal(|ui| {
        use crate::gmk3_app::components::chips::{Chip, ChipStyle};
        // 确定在最左，其次复制 / 粘贴 / 取消
        if Chip::new(Text::Confirm.text(lang))
            .style(ChipStyle::Filled)
            .show(ui)
            .clicked()
        {
            flags.confirm = true;
        }
        if Chip::new(Text::Copy.text(lang))
            .style(ChipStyle::Tonal)
            .show(ui)
            .clicked()
        {
            flags.copy = true;
        }
        if crate::gmk3_app::clipboard::read_supported()
            && Chip::new(Text::Paste.text(lang))
                .style(ChipStyle::Tonal)
                .show(ui)
                .clicked()
        {
            flags.paste = true;
        }
        if Chip::new(Text::Cancel.text(lang)).show(ui).clicked() {
            flags.close = true;
        }
    });
}

/// 给构造行的非 telescope 区域挂注释菜单。
fn note_context_menu(
    response: &egui::Response,
    head: ObjectId,
    has_above: bool,
    has_inline: bool,
    lang: Lang,
    action: &mut Option<NoteMenuAction>,
) {
    response.context_menu(|ui| {
        if ui
            .add_enabled(!has_above, egui::Button::new(Text::NoteAddAbove.text(lang)))
            .clicked()
        {
            *action = Some(NoteMenuAction::AddAbove(head));
            ui.close();
        }
        if ui
            .add_enabled(
                !has_inline,
                egui::Button::new(Text::NoteAddInline.text(lang)),
            )
            .clicked()
        {
            *action = Some(NoteMenuAction::AddInline(head));
            ui.close();
        }
        ui.separator();
        if ui.button(Text::ConstructionDetails.text(lang)).clicked() {
            *action = Some(NoteMenuAction::Details(head));
            ui.close();
        }
    });
}

/// 渲染一个注释槽位；正在编辑时改为内联编辑器。
#[allow(clippy::too_many_arguments)]
fn draw_note_area(
    ui: &mut egui::Ui,
    surface: NoteSurface,
    target: NoteTarget,
    text: Option<&str>,
    edit: &mut Option<CommentEdit>,
    commit: &mut Option<(NoteTarget, String)>,
    dark: bool,
    lang: Lang,
    empty_hint: Option<&str>,
) {
    if edit
        .as_ref()
        .is_some_and(|e| e.target == target && e.surface == surface)
    {
        let e = edit.as_mut().expect("已确认目标匹配");
        let response = crate::gmk3_app::components::comment::comment_editor(
            ui,
            ("gmk_note_editor", surface, target),
            &mut e.buffer,
            dark,
            e.request_focus,
            Text::NoteInputHint.text(lang),
        );
        e.request_focus = false;
        let esc = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        // egui 的焦点不一定因点击空白自动释放；显式检测“点到了注释框外”。
        let clicked_elsewhere = ui.input(|i| i.pointer.any_click()) && !response.contains_pointer();
        if response.lost_focus() || esc || clicked_elsewhere {
            let text = std::mem::take(&mut e.buffer);
            *commit = Some((target, text));
            *edit = None;
            if esc || clicked_elsewhere {
                response.surrender_focus();
            }
        }
    } else if let Some(text) = text {
        let response = crate::gmk3_app::components::comment::comment_block(ui, text, dark);
        if response.clicked() {
            // 切换编辑目标前先提交旧编辑；同一目标跨 surface 切换时沿用旧缓冲。
            let mut same_target_buffer = None;
            if let Some(old) = edit.take() {
                if old.target == target {
                    same_target_buffer = Some(old.buffer.clone());
                }
                *commit = Some((old.target, old.buffer));
            }
            *edit = Some(CommentEdit {
                surface,
                target,
                buffer: same_target_buffer.unwrap_or_else(|| text.to_owned()),
                request_focus: true,
            });
        }
    } else if let Some(hint) = empty_hint {
        let response = crate::gmk3_app::components::comment::comment_placeholder(ui, hint, dark);
        if response.clicked() {
            let mut same_target_buffer = None;
            if let Some(old) = edit.take() {
                if old.target == target {
                    same_target_buffer = Some(old.buffer.clone());
                }
                *commit = Some((old.target, old.buffer));
            }
            *edit = Some(CommentEdit {
                surface,
                target,
                buffer: same_target_buffer.unwrap_or_default(),
                request_focus: true,
            });
        }
    }
}

/// 世界点 → 画布屏幕坐标；无穷远 / 非有限投影返回 `None`。
fn dot_to_canvas_pos(
    plotter: &Plotter,
    canvas_rect: egui::Rect,
    aspect: f64,
    dot: &Dot,
) -> Option<egui::Pos2> {
    let [x, y] = plotter.view().world_dot_to_ndc(dot, aspect)?;
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    Some(egui::pos2(
        canvas_rect.center().x + (x as f32) * 0.5 * canvas_rect.width(),
        canvas_rect.center().y - (y as f32) * 0.5 * canvas_rect.height(),
    ))
}

/// 横虚线分隔线（对象列表：前注释与对象描述之间）。
fn dashed_separator(ui: &mut egui::Ui) {
    let width = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 3.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let color = ui.visuals().weak_text_color().gamma_multiply(0.50);
    let stroke = Stroke::new(0.8, color);
    let y = rect.center().y;
    let left = rect.left() + 2.0;
    let right = rect.right() - 2.0;
    let mut x = left;
    while x < right {
        let end = (x + 4.0).min(right);
        ui.painter()
            .line_segment([pos2(x, y), pos2(end, y)], stroke);
        x += 7.0;
    }
}

pub struct Gmk3App {
    pub plotter: Plotter,
    /// 文档：标题 / 副标题 / 注解 + 多个几何图表 + 视图标签页（唯一事实源）
    doc: Document,
    /// 仅内存的线性文档历史；每步保存操作前后的完整文档快照。
    history: DocumentHistory,
    /// 当前未完成构造的原子历史事务（自动点 + 最终输出算一步）。
    construction_history: ConstructionHistory,
    /// 当前选中的底部全局标签页（`None` = 正在编辑某个图表画布）。
    global_tab: Option<GlobalTab>,
    /// 「代码」全局页的编辑状态。
    code_page: CodePageState,
    /// 首页标题 / 副标题 / 内容的原地编辑状态
    page_edit: Option<PageEdit>,
    /// 文档头编辑开始前的快照（提交一次历史步骤）
    header_edit_before: Option<Document>,
    /// 当前 Plotter 装载的视图下标（相对活动图表）。
    loaded_view: Option<usize>,
    /// 标签页重命名弹窗：(图表名, 视图下标, 输入缓冲)。
    view_rename: Option<(String, usize, String)>,
    /// 图表重命名弹窗：(旧名, 输入缓冲)。
    geometry_rename: Option<(String, String)>,
    /// 待确认删除的图表名。
    geometry_delete: Option<String>,
    /// 操作管理器：唯一选中 + 构造状态机（选中不属于几何 IR）
    actions: ActionManager,
    /// 「加载示例」选择弹窗
    examples_picker: bool,
    /// 「帮助 → 版本」弹窗
    version_dialog: bool,
    start_time: Instant,
    paused: bool,
    paused_t: f64,
    /// 本帧时间（每帧在 `ui()` 开头更新一次，帧内各处共用；与 `Plotter::time_sec` 同源）
    time_sec: f64,
    /// 交换左右键（交互配置）：开启后桌面端左右键职责互换、触屏单指变为倾斜视角
    swap_buttons: bool,
    /// 拖拽自由点/参数点时吸附主网格（交互配置，默认开）
    snap_to_grid: bool,
    /// 拖拽中的对象（自由点/参数点）
    drag: Option<DragState>,
    /// 待确认删除的对象
    delete_confirm: Option<ObjectId>,
    /// 正在就地编辑的注释
    comment_edit: Option<CommentEdit>,
    /// 正在编辑的对象列表实数
    literal_edit: Option<LiteralEdit>,
    /// 构造详情弹窗的语句组首
    construction_details: Option<ObjectId>,
    /// gmk3 导入 / 导出对话框（`None` = 关闭）
    dsl_dialog: Option<DslDialogState>,
    canvas_labels: Vec<CanvasLabel>,
    was_multi_touch: bool,
    mobile_active_tab: Option<MobileTab>,
    mobile_last_tab: Option<MobileTab>,
    mobile_page_tab: MobilePageTab,
    mobile_sheet_ratio: f32,
    mobile_switch_anim: f32,
    /// 当前界面主题（家族 × 亮暗）
    theme: crate::gmk3_app::theme::Theme,
    /// 当前界面语言
    lang: Lang,
    /// 网页端：已同步给浏览器的主题色（`None` = 尚未同步）
    #[cfg(target_arch = "wasm32")]
    web_color_hex: Option<String>,
    #[cfg(target_os = "android")]
    perf: PerfLog,
    #[cfg(target_os = "android")]
    cjk_checked: bool,
}

/// 可撤销/重做的持久文档状态。历史不写入 `.gmk3`。
///
/// 撤销/重做栈各自只保存一个文档边界状态；当前 `Gmk3App::doc` 是另一端，
/// 避免相邻步骤重复保存快照。纯导航/相机状态在恢复时保留，不进入历史。
#[derive(Default)]
struct DocumentHistory {
    undo: Vec<UndoEntry>,
    redo: Vec<RedoEntry>,
    /// 当前连续手势的合并键；只有在同一手势内才允许合并提交。
    open_merge: Option<u64>,
}

struct HistoryMeta {
    label: &'static str,
    /// 撤销后聚焦的图表名。
    undo_geometry: String,
    /// 重做后聚焦的图表名。
    redo_geometry: String,
    /// 连续手势合并键；普通离散操作恒为 `None`。
    merge_key: Option<u64>,
}

struct UndoEntry {
    before: Document,
    meta: HistoryMeta,
}

struct RedoEntry {
    after: Document,
    meta: HistoryMeta,
}

/// 一次多步构造的历史事务：从工具 armed 到提交/取消为一个步骤。
#[derive(Default)]
struct ConstructionHistory {
    pending: Option<ConstructionEdit>,
}

struct ConstructionEdit {
    before: Document,
    geometry: String,
}

impl ConstructionHistory {
    fn begin(&mut self, before: Document, geometry: String) {
        self.pending = Some(ConstructionEdit { before, geometry });
    }

    fn finish(&mut self, history: &mut DocumentHistory, after: &Document) -> bool {
        let Some(edit) = self.pending.take() else {
            return false;
        };
        history.commit(
            edit.before,
            after,
            "构造对象",
            edit.geometry.clone(),
            edit.geometry,
            None,
        );
        true
    }

    fn discard(&mut self) {
        self.pending = None;
    }
}

impl DocumentHistory {
    /// 提交一次编辑。`before` 是修改前文档，当前 `after` 是修改后文档。
    ///
    /// 只有 `merge_key` 相同且前一步仍处于同一手势时才合并，例如滑块拖动；
    /// 普通连续操作不会因为标签相同而合并。
    fn commit(
        &mut self,
        before: Document,
        after: &Document,
        label: &'static str,
        undo_geometry: String,
        redo_geometry: String,
        merge_key: Option<u64>,
    ) {
        if before.same_history_content(after) {
            return;
        }
        if let (Some(key), Some(last)) = (merge_key, self.undo.last_mut())
            && self.open_merge == Some(key)
            && last.meta.merge_key == Some(key)
            && last.meta.label == label
            && last.meta.undo_geometry == undo_geometry
            && last.meta.redo_geometry == redo_geometry
        {
            self.redo.clear();
            return;
        }
        self.undo.push(UndoEntry {
            before,
            meta: HistoryMeta {
                label,
                undo_geometry,
                redo_geometry,
                merge_key,
            },
        });
        self.redo.clear();
        self.open_merge = merge_key;
    }

    /// 结束当前连续手势；下一次提交即使键相同也会成为新步骤。
    fn end_gesture(&mut self) {
        self.open_merge = None;
    }

    fn undo(&mut self, current: &Document) -> Option<(Document, String)> {
        let UndoEntry { before, meta } = self.undo.pop()?;
        let geometry = meta.undo_geometry.clone();
        self.redo.push(RedoEntry {
            after: current.clone(),
            meta,
        });
        self.open_merge = None;
        Some((before, geometry))
    }

    fn redo(&mut self, current: &Document) -> Option<(Document, String)> {
        let RedoEntry { after, meta } = self.redo.pop()?;
        let geometry = meta.redo_geometry.clone();
        self.undo.push(UndoEntry {
            before: current.clone(),
            meta,
        });
        self.open_merge = None;
        Some((after, geometry))
    }
}

#[allow(clippy::too_many_arguments)]
fn page_text_field(
    ui: &mut egui::Ui,
    edit: &mut Option<PageEdit>,
    field: PageField,
    text: &mut String,
    size: f32,
    strong: bool,
    multiline: bool,
    fallback: &str,
    enabled: bool,
) {
    let editing = edit.as_ref().is_some_and(|state| state.field == field);
    if editing {
        let font = egui::FontId::proportional(size);
        let response = if multiline {
            ui.add(
                egui::TextEdit::multiline(text)
                    .desired_width(ui.available_width())
                    .desired_rows(3)
                    .font(font)
                    .frame(egui::Frame::NONE)
                    .hint_text(fallback),
            )
        } else {
            ui.add(
                egui::TextEdit::singleline(text)
                    .desired_width(ui.available_width())
                    .font(font)
                    .frame(egui::Frame::NONE)
                    .hint_text(fallback),
            )
        };
        if edit.as_ref().is_some_and(|state| state.request_focus) {
            response.request_focus();
            if let Some(state) = edit.as_mut() {
                state.request_focus = false;
            }
        }
        let color = ui.visuals().weak_text_color();
        let y = response.rect.bottom() + 2.0;
        ui.painter().line_segment(
            [
                pos2(response.rect.left(), y),
                pos2(response.rect.right(), y),
            ],
            Stroke::new(1.0, color),
        );
        if response.lost_focus() {
            *edit = None;
        }
    } else {
        let empty = text.trim().is_empty();
        let display = if empty { fallback } else { text.as_str() };
        let mut rich = egui::RichText::new(display).size(size);
        if strong {
            rich = rich.strong();
        }
        if empty {
            rich = rich.weak();
        }
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.add(egui::Label::new(rich).sense(sense).wrap());
        if enabled {
            let response = response.on_hover_cursor(egui::CursorIcon::Text);
            if response.clicked() {
                *edit = Some(PageEdit {
                    field,
                    request_focus: true,
                });
            }
        }
    }
}

/// 全局页占位（居中标题 + 提示）。
fn draw_placeholder_pane(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.centered_and_justified(|ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.label(egui::RichText::new(title).size(20.0).strong());
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(hint)
                    .size(13.0)
                    .color(ui.visuals().weak_text_color()),
            );
        });
    });
}

/// 代码页右上角的解析错误覆盖层（不可手动关闭，成功应用后自动消失）。
fn draw_code_error_overlay(ui: &egui::Ui, diags: &[Diagnostic], lang: Lang) {
    let dark = ui.ctx().global_style().visuals.dark_mode;
    let pal = crate::gmk3_app::components::colors::palette(dark);
    let anchor = ui.max_rect().right_top() + vec2(-12.0, 12.0);
    let width = (ui.max_rect().width() - 24.0).clamp(200.0, 340.0);
    egui::Area::new(egui::Id::unique("code_error_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(anchor)
        .pivot(egui::Align2::RIGHT_TOP)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(pal.surface)
                .inner_margin(egui::Margin::symmetric(16, 12))
                .corner_radius(egui::CornerRadius::same(12))
                .stroke(egui::Stroke::new(1.0, pal.error))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(70),
                })
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.label(
                        egui::RichText::new(Text::CodeError.text(lang))
                            .size(14.0)
                            .strong()
                            .color(pal.error),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(Text::CodeErrorHint.text(lang))
                            .size(10.5)
                            .color(pal.on_surface_variant),
                    );
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .max_height(200.0)
                        .show(ui, |ui| {
                            for diag in diags {
                                ui.label(
                                    egui::RichText::new(diag.message(lang))
                                        .size(11.5)
                                        .color(pal.on_surface_variant),
                                );
                            }
                        });
                });
        });
}

/// 移动端「页面」sheet 顶部子标签页文案。
fn mobile_page_tab_label(lang: Lang, tab: MobilePageTab) -> &'static str {
    match tab {
        MobilePageTab::Charts => Text::Charts.text(lang),
        MobilePageTab::Overview => Text::Overview.text(lang),
        MobilePageTab::Code => Text::Code.text(lang),
        MobilePageTab::Ai => Text::Ai.text(lang),
    }
}

/// 图表标题行右侧的 `⋯` 按钮：透明无边框、同行高的圆角正方形；
/// 悬停 / 按下才出现 M3 状态层，点击由调用方接 `Popup::menu`。
fn geometry_more_button(ui: &mut egui::Ui, height: f32) -> egui::Response {
    use crate::gmk3_app::components::colors::{
        STATE_HOVER_OPACITY, STATE_PRESSED_OPACITY, palette, with_alpha,
    };

    let (rect, response) = ui.allocate_exact_size(vec2(height, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let pal = palette(ui.visuals().dark_mode);
        let pressed = response.is_pointer_button_down_on();
        if response.hovered() || pressed {
            let opacity = if pressed {
                STATE_PRESSED_OPACITY
            } else {
                STATE_HOVER_OPACITY
            };
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(10),
                with_alpha(pal.on_surface, opacity),
            );
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "⋯",
            egui::FontId::proportional(18.0),
            pal.on_surface_variant,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 底部图表栏 / 全局栏里的标签页（表格页签风格）。
///
/// 选中：顶部主题色条 + 氛围色背景；未选中：透明，悬停时浅色。
fn chart_tab(ui: &mut egui::Ui, label: &str, selected: bool, min_width: f32) -> egui::Response {
    let font = egui::FontId::proportional(12.5);
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), font.clone(), ui.visuals().text_color());
    let width = (galley.size().x + 30.0).max(min_width);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let accent = crate::gmk3_app::components::ACCENT;
        let (bg, color) = if selected {
            (
                accent.gamma_multiply(0.16),
                ui.visuals().strong_text_color(),
            )
        } else if resp.hovered() {
            (
                ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.45),
                ui.visuals().text_color(),
            )
        } else {
            (Color32::TRANSPARENT, ui.visuals().text_color())
        };
        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, CornerRadius::ZERO, bg);
        }
        if selected {
            // 顶部主题色条（表格页签的选中标记）。
            let bar =
                egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + 3.0));
            ui.painter().rect_filled(bar, CornerRadius::ZERO, accent);
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font,
            color,
        );
    }
    resp
}

impl Gmk3App {
    pub fn new(cc: &eframe::CreationContext<'_>, doc: Document) -> Self {
        // 内嵌字体：Jost（拉丁字符 / 数字 / 常用符号）
        crate::gmk3_app::fonts::install(&cc.egui_ctx);

        #[cfg(target_os = "android")]
        {
            if let Some(rs) = cc.wgpu_render_state.as_ref() {
                let info = rs.adapter.get_info();
                log::info!(
                    "gmk3: 选中适配器 {:?}（backend={:?}）",
                    info.name,
                    info.backend
                );
            }
            // 中文字体兜底：解析各分区 fonts.xml 找 zh-Hans 字体（见 android.rs）
            crate::android::install_cjk_fallback(&cc.egui_ctx);
            // 启动时把系统栏配色同步成当前主题（之后仅切换主题时再同步）
            crate::android::sync_system_bars(&cc.egui_ctx);
        }

        if let Some(render_state) = cc.wgpu_render_state.as_ref() {
            let gpu_res = CanvasGpuResources::new(&render_state.device, render_state.target_format);
            render_state
                .renderer
                .write()
                .callback_resources
                .insert(gpu_res);
        }

        // 面板拖拽边缘命中半径：默认仅 3pt，太难点中；加大后可自由拖动
        // 属性栏 / 对象列表的宽度（触屏也容易抓）
        cc.egui_ctx
            .all_styles_mut(|s| s.interaction.resize_grab_radius_side = 10.0);

        // 主题：默认 Gruvbox 日间；用户可在菜单切换。
        let theme = crate::gmk3_app::theme::Theme::GruvboxDay;
        theme.apply(&cc.egui_ctx);
        #[cfg(target_os = "android")]
        crate::android::sync_system_bars(&cc.egui_ctx);

        // 界面语言：系统语言 `zh*` → 中文，其余 → English
        let lang = Lang::from_system();

        let mut app = Self {
            plotter: Plotter::new(),
            doc,
            history: DocumentHistory::default(),
            construction_history: ConstructionHistory::default(),
            global_tab: None,
            code_page: CodePageState::default(),
            page_edit: None,
            header_edit_before: None,
            loaded_view: None,
            view_rename: None,
            geometry_rename: None,
            geometry_delete: None,
            actions: ActionManager::new(),
            examples_picker: false,
            version_dialog: false,
            start_time: Instant::now(),
            paused: false,
            paused_t: 0.0,
            time_sec: 0.0,
            swap_buttons: false,
            snap_to_grid: false,
            drag: None,
            delete_confirm: None,
            comment_edit: None,
            literal_edit: None,
            construction_details: None,
            dsl_dialog: None,
            canvas_labels: Vec::with_capacity(48),
            was_multi_touch: false,
            mobile_active_tab: None,
            mobile_last_tab: None,
            mobile_page_tab: MobilePageTab::Charts,
            mobile_sheet_ratio: 0.3,
            mobile_switch_anim: 1.0,
            theme,
            lang,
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
        };
        app.load_active_view();
        app
    }

    // ------------------------------------------------------------------
    // 多视图 / 多图表导航
    // ------------------------------------------------------------------

    /// 把当前 Plotter 的相机/显示状态写回活动视图。
    fn store_active_view(&mut self) {
        if let Some(idx) = self.loaded_view {
            if self.doc.active_views().active == Some(idx) {
                if let Some(view) = self.doc.active_views_mut().views.get_mut(idx) {
                    self.plotter.save_view(view);
                }
            }
        }
    }

    /// 把当前活动视图装入 Plotter。
    fn load_active_view(&mut self) {
        self.loaded_view = self.doc.active_views().active;
        if let Some(idx) = self.loaded_view {
            if let Some(view) = self.doc.active_views().views.get(idx) {
                let view = view.clone();
                self.plotter.load_view(&view);
            }
        }
    }

    /// 是否在全局标签页（非画布）上。
    fn page_mode(&self) -> bool {
        self.global_tab.is_some()
    }

    /// 进入全局标签页，清掉只属于画布的临时 UI 状态。
    fn enter_global_tab(&mut self, tab: GlobalTab) {
        if self.global_tab == Some(tab) {
            return;
        }
        // 离开代码页前先把未应用的修改落盘。
        self.apply_code_if_dirty();
        self.flush_comment_edit();
        self.drag = None;
        self.delete_confirm = None;
        self.literal_edit = None;
        self.finish_page_edit();
        self.construction_details = None;
        self.global_tab = Some(tab);
    }

    /// 离开全局标签页，返回上一个图表画布。
    fn leave_global_tab(&mut self) {
        self.apply_code_if_dirty();
        self.global_tab = None;
        self.finish_page_edit();
    }

    /// 用当前文档重新生成代码页文本（进入代码页时规范化）。
    fn sync_code_text_from_doc(&mut self) {
        self.code_page.text = self.doc.export_dsl(true);
        self.code_page.dirty = false;
        self.code_page.highlight = HighlightCache::default();
    }

    /// 代码页当前是否可见（桌面全局页或竖屏 Pages sheet 的代码子页）。
    fn code_page_visible(&self) -> bool {
        self.global_tab == Some(GlobalTab::Code)
            || (self.mobile_active_tab == Some(MobileTab::Pages)
                && self.mobile_page_tab == MobilePageTab::Code)
    }

    /// 代码页有未应用修改时立即应用；失败时只记录诊断，保留旧文档。
    fn apply_code_if_dirty(&mut self) {
        if self.code_page_visible() && self.code_page.dirty {
            self.apply_code_page();
        }
    }

    /// 解析代码页文本并替换文档；失败时保留旧文档与错误覆盖层。
    fn apply_code_page(&mut self) {
        self.code_page.dirty = false;
        match Document::from_dsl(&self.code_page.text) {
            Ok(doc) => {
                let before = self.doc.clone();
                let undo_geometry = before.active_geometry_name().to_owned();
                let redo_geometry = doc.active_geometry_name().to_owned();
                self.code_page.error = None;
                self.doc = doc;
                self.record_document_edit_to(before, "编辑代码", undo_geometry, redo_geometry);
                self.view_rename = None;
                self.geometry_rename = None;
                self.geometry_delete = None;
                self.load_active_view();
                self.reset_action_manager();
                self.drag = None;
                self.delete_confirm = None;
                self.comment_edit = None;
                self.literal_edit = None;
                self.page_edit = None;
                self.header_edit_before = None;
                self.construction_details = None;
            }
            Err(diags) => {
                self.code_page.error = Some(diags);
            }
        }
    }

    /// 外部替换文档后，让代码页在下次进入时重新生成。
    fn reset_code_page(&mut self) {
        self.code_page.error = None;
        self.code_page.dirty = false;
        self.code_page.visible = false;
    }

    fn cancel_construction(&mut self) {
        self.actions.cancel(self.doc.active_monkey_mut());
        self.construction_history.discard();
    }

    fn cancel_pending_if_busy(&mut self) {
        if self.actions.is_busy() {
            self.cancel_construction();
        }
    }

    fn reset_action_manager(&mut self) {
        self.actions.reset();
        self.construction_history.discard();
    }

    fn arm_construction(&mut self, action: &'static Action) {
        let before = self.doc.clone();
        let geometry = self.doc.active_geometry_name().to_owned();
        let outcome = self.actions.arm(self.doc.active_monkey_mut(), action);
        match outcome {
            Outcome::Armed => {
                self.construction_history.begin(before, geometry);
            }
            Outcome::Committed(_) => {
                // 参数在 armed 时已齐，会立即提交；同样作为一个完整历史步骤。
                self.construction_history.begin(before, geometry);
                self.finish_construction_if_done();
            }
            _ => {}
        }
    }

    fn finish_construction_if_done(&mut self) {
        if !self.actions.is_busy() {
            self.construction_history
                .finish(&mut self.history, &self.doc);
        }
    }

    /// 结束首页原地编辑并强制文件头前缀约束；若有改动则记为一步。
    fn finish_page_edit(&mut self) {
        self.page_edit = None;
        self.doc.normalize_header();
        if let Some(before) = self.header_edit_before.take() {
            self.record_document_edit(before, "编辑文档");
        }
    }

    /// 切换几何图表时清掉只属于旧几何的 UI 状态。
    fn reset_geometry_ui(&mut self) {
        self.reset_action_manager();
        self.drag = None;
        self.comment_edit = None;
        self.literal_edit = None;
        self.delete_confirm = None;
        self.finish_page_edit();
        self.construction_details = None;
    }

    /// 切换当前图表（底部图表栏，按名字）。
    fn switch_geometry(&mut self, name: &str) {
        // 代码页可能刚改过图表列表，先落盘再按名字查找。
        self.apply_code_if_dirty();
        let Some(index) = self.doc.geometries().iter().position(|g| g.name == name) else {
            return;
        };
        let same = index == self.doc.active_geometry_index();
        self.finish_page_edit();
        if !same {
            self.store_active_view();
            self.flush_comment_edit();
            self.cancel_pending_if_busy();
            self.reset_geometry_ui();
            self.doc.set_active_geometry(index);
            self.load_active_view();
        }
        self.global_tab = None;
    }

    /// 切换活动图表内的视图。
    fn switch_view(&mut self, idx: usize) {
        self.finish_page_edit();
        if idx >= self.doc.active_views().views.len() {
            return;
        }
        if self.doc.active_views().active == Some(idx) {
            return;
        }
        self.store_active_view();
        self.flush_comment_edit();
        self.drag = None;
        self.doc.active_views_mut().active = Some(idx);
        self.load_active_view();
        self.global_tab = None;
    }

    /// 在当前图表新增一个视图并激活。
    fn add_view(&mut self, kind: ViewKind) {
        let geometry = self.doc.active_geometry_name().to_owned();
        self.store_active_view();
        self.flush_comment_edit();
        self.finish_page_edit();
        self.drag = None;
        let before = self.doc.clone();
        if self.doc.add_view(&geometry, kind).is_ok() {
            self.record_document_edit_to(before, "新建视图", geometry.clone(), geometry);
            self.load_active_view();
        }
        self.global_tab = None;
    }

    /// 新建一个空几何图表（含默认平面视图）并切换过去。
    fn new_geometry(&mut self) {
        self.apply_code_if_dirty();
        self.cancel_pending_if_busy();
        self.reset_geometry_ui();
        let before = self.doc.clone();
        let undo_geometry = before.active_geometry_name().to_owned();
        let new_name = self.doc.add_empty_geometry();
        self.record_document_edit_to(before, "新建图表", undo_geometry, new_name);
        self.load_active_view();
        self.global_tab = None;
        self.mobile_active_tab = None;
    }

    fn clone_view(&mut self, idx: usize) {
        let name = self.doc.active_geometry_name().to_owned();
        self.clone_view_in(&name, idx);
    }

    fn close_view(&mut self, idx: usize) {
        let name = self.doc.active_geometry_name().to_owned();
        self.close_view_in(&name, idx);
    }

    /// 打开指定图表的指定视图（切换图表 + 视图）。
    fn open_view(&mut self, geometry: &str, view_idx: usize) {
        let is_active = geometry == self.doc.active_geometry_name();
        self.finish_page_edit();
        self.store_active_view();
        self.flush_comment_edit();
        if !is_active {
            self.cancel_pending_if_busy();
            self.reset_geometry_ui();
            self.doc.set_active_geometry_by_name(geometry);
        } else {
            self.drag = None;
        }
        if view_idx < self.doc.active_views().views.len() {
            self.doc.active_views_mut().active = Some(view_idx);
        }
        self.load_active_view();
        self.global_tab = None;
    }

    /// 给指定图表新增一个视图并打开它。
    fn add_view_to(&mut self, geometry: &str, kind: ViewKind) {
        let is_active = geometry == self.doc.active_geometry_name();
        self.store_active_view();
        self.flush_comment_edit();
        self.drag = None;
        if !is_active {
            self.cancel_pending_if_busy();
            self.reset_geometry_ui();
        }
        self.finish_page_edit();
        let before = self.doc.clone();
        if self.doc.add_view(geometry, kind).is_ok() {
            self.record_document_edit_to(
                before,
                "新建视图",
                geometry.to_owned(),
                geometry.to_owned(),
            );
            self.load_active_view();
        }
        self.global_tab = None;
    }

    /// 克隆指定图表的视图；仅在目标是活动图表时刷新画布。
    fn clone_view_in(&mut self, geometry: &str, idx: usize) {
        let is_active = geometry == self.doc.active_geometry_name();
        if is_active {
            self.store_active_view();
            self.flush_comment_edit();
            self.finish_page_edit();
            self.drag = None;
        }
        let before = self.doc.clone();
        let mut reload = false;
        if let Some(g) = self.doc.geometry_mut(geometry) {
            reload = g.views.clone_at(idx).is_some();
        }
        if reload {
            self.record_document_edit_to(
                before,
                "克隆视图",
                geometry.to_owned(),
                geometry.to_owned(),
            );
        }
        if is_active {
            if reload {
                self.load_active_view();
            }
            self.global_tab = None;
        }
    }

    /// 关闭指定图表的视图（最后一个不可关）；仅在目标是活动图表时刷新画布。
    fn close_view_in(&mut self, geometry: &str, idx: usize) {
        let is_active = geometry == self.doc.active_geometry_name();
        if is_active {
            if self.doc.active_views().views.len() <= 1 {
                return;
            }
            self.store_active_view();
            self.flush_comment_edit();
            self.finish_page_edit();
            self.drag = None;
        }
        let before = self.doc.clone();
        let mut reload = false;
        if let Some(g) = self.doc.geometry_mut(geometry) {
            if g.views.views.len() > 1 {
                reload = g.views.close_at(idx);
            }
        }
        if reload {
            self.record_document_edit_to(
                before,
                "关闭视图",
                geometry.to_owned(),
                geometry.to_owned(),
            );
        }
        if is_active {
            if reload {
                self.load_active_view();
            }
        }
    }

    /// 重命名指定图表的视图。
    fn rename_view_in(&mut self, geometry: &str, idx: usize, name: &str) {
        let name = name.replace(['\n', '\r'], " ");
        let name = name.trim();
        if let Some(g) = self.doc.geometry_mut(geometry) {
            if let Some(view) = g.views.views.get_mut(idx) {
                view.name = (!name.is_empty()).then(|| name.to_owned());
            }
        }
    }

    fn view_display_name(&self, idx: usize) -> String {
        let Some(view) = self.doc.active_views().views.get(idx) else {
            return String::new();
        };
        if let Some(name) = view.name.as_deref().filter(|s| !s.is_empty()) {
            return name.to_owned();
        }
        let kind = match view.kind {
            ViewKind::Projective => Text::ViewProjective.text(self.lang),
            ViewKind::Compact => Text::ViewCompact.text(self.lang),
        };
        let ordinal = self
            .doc
            .active_views()
            .views
            .iter()
            .take(idx + 1)
            .filter(|other| other.kind == view.kind)
            .count();
        if ordinal > 1 {
            format!("{kind} {ordinal}")
        } else {
            kind.to_owned()
        }
    }

    /// 每帧推进一次时间（暂停则冻结），帧内各处共用 `self.time_sec`。
    fn advance_time(&mut self) {
        self.time_sec = if self.paused {
            self.paused_t
        } else {
            self.start_time.elapsed().as_secs_f64()
        };
    }

    /// 网页端：主题色变化时同步浏览器 `<meta name="theme-color">`
    /// （按实际面板色比较，四套主题都能正确同步）。
    #[cfg(target_arch = "wasm32")]
    fn sync_web_theme_color(&mut self, ctx: &egui::Context) {
        let c = ctx.global_style().visuals.panel_fill;
        let hex = format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
        if self.web_color_hex.as_deref() == Some(hex.as_str()) {
            return;
        }
        if let Some(meta) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("theme-color-meta"))
        {
            if meta.set_attribute("content", &hex).is_ok() {
                self.web_color_hex = Some(hex);
            }
        }
    }

    /// 切换应用主题：应用视觉，并同步系统栏（Android）。
    fn set_theme(&mut self, ctx: &egui::Context, theme: crate::gmk3_app::theme::Theme) {
        if self.theme == theme {
            return;
        }
        self.theme = theme;
        theme.apply(ctx);
        #[cfg(target_os = "android")]
        crate::android::sync_system_bars(ctx);
    }

    /// NDC → 世界仿射坐标（`h_inv` 变换）。
    fn world_of(&self, ndc: [f64; 2], aspect: f64) -> Option<(f64, f64)> {
        self.plotter.ndc_to_world_affine(ndc, aspect)
    }

    /// 尝试在 `ndc` 处开始拖拽对象；命中可拖点则进入拖拽模式并返回 `true`。
    /// `viewport_pt` 为画布逻辑尺寸（pt，命中检测统一单位）。
    fn try_start_drag(&mut self, ndc: [f64; 2], viewport_pt: [f32; 2]) -> bool {
        let Some(id) = self
            .doc
            .active_monkey()
            .pick(&self.plotter, viewport_pt, ndc)
        else {
            return false;
        };
        let Some(stmt) = self.doc.active_monkey().stmt_of(id) else {
            return false;
        };
        if stmt.style.draggable != Some(true)
            || self.doc.active_monkey().kind_of(id) != Some(GeoKind::Dot)
        {
            return false;
        }
        let lit_slots: Vec<usize> = stmt
            .args
            .iter()
            .enumerate()
            .filter(|(_, a)| matches!(a, Arg::Lit(_)))
            .map(|(i, _)| i)
            .collect();
        let ref_slots: Vec<(usize, ObjectId)> = stmt
            .args
            .iter()
            .enumerate()
            .filter_map(|(i, a)| match a {
                Arg::Id(rid) => Some((i, *rid)),
                _ => None,
            })
            .collect();

        let mode = if lit_slots.len() == stmt.args.len() {
            // 全字面量实参：自由点
            DragMode::Free
        } else if lit_slots.len() == 1 && ref_slots.len() == 1 {
            // 1 字面量 + 1 引用（直线/曲线）：参数点（沿对象滑动）
            let (_, rid) = ref_slots[0];
            match self.doc.active_monkey().value_of(rid) {
                Some(GeoObject::Line(_)) | Some(GeoObject::Conic(_)) => DragMode::Param {
                    lit_slot: lit_slots[0],
                    ref_id: rid,
                },
                _ => return false,
            }
        } else {
            return false;
        };
        self.drag = Some(DragState {
            id,
            mode,
            before: self.doc.clone(),
        });
        true
    }

    /// 拖拽进行中：按语义改中间表示里的字面量实参（下帧解算自动反映）。
    fn update_drag(&mut self, ndc: [f64; 2], viewport_px: [f32; 2]) {
        let Some(drag) = self.drag.as_ref() else {
            return;
        };
        let id = drag.id;
        let aspect = f64::from(viewport_px[0]) / f64::from(viewport_px[1]);
        let Some((mut wx, mut wy)) = self.world_of(ndc, aspect) else {
            return;
        };
        // 只有自由点吸附主网格；直线/曲线上的参数点必须落在对象上。
        if self.snap_to_grid && matches!(drag.mode, DragMode::Free) {
            let step = self.plotter.major_grid_step(aspect, viewport_px);
            let sx = (wx / step).round() * step;
            let sy = (wy / step).round() * step;
            // 靠近网格交点时才吸附，其余平滑拖动
            let near = step * 0.2;
            if (wx - sx).abs() <= near {
                wx = sx;
            }
            if (wy - sy).abs() <= near {
                wy = sy;
            }
        }

        match drag.mode {
            DragMode::Free => {
                let _ = self
                    .doc
                    .active_monkey_mut()
                    .set_args(id, vec![Arg::Lit(wx), Arg::Lit(wy)]);
            }
            DragMode::Param { lit_slot, ref_id } => {
                // 参数 = 曲线上离鼠标位置最近的点的参数（全局最近点，跨分支可直接切换）
                let target = Dot::from_affine_f64(wx, wy);
                let t = match self.doc.active_monkey().value_of(ref_id) {
                    Some(GeoObject::Line(l)) => l.param_of(&target),
                    Some(GeoObject::Conic(c)) => match c.nearest_param(&target, 1e-12) {
                        Some(t) => t,
                        None => return,
                    },
                    _ => return,
                };
                if !t.is_finite() {
                    return;
                }
                let mut args = self.doc.active_monkey().stmt_of(id).unwrap().args.clone();
                args[lit_slot] = Arg::Lit(t);
                let _ = self.doc.active_monkey_mut().set_args(id, args);
            }
        }
    }

    // ------------------------------------------------------------------
    // 各面板：单一职责；`ui()` 只做组合
    // ------------------------------------------------------------------

    /// 1. 上方栏
    fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(action) = top_menu::top_menu(
                ui,
                self.lang,
                self.theme,
                !self.history.undo.is_empty(),
                !self.history.redo.is_empty(),
            ) {
                self.handle_top_menu(ui.ctx(), action);
            }
        });
    }

    /// 记录当前活动图表上的离散编辑。
    fn record_document_edit(&mut self, before: Document, label: &'static str) {
        let geometry = self.doc.active_geometry_name().to_owned();
        self.history
            .commit(before, &self.doc, label, geometry.clone(), geometry, None);
    }

    /// 记录连续手势编辑；仅相同 merge_key 且手势未结束时合并。
    fn record_document_gesture(&mut self, before: Document, label: &'static str, merge_key: u64) {
        let geometry = self.doc.active_geometry_name().to_owned();
        self.history.commit(
            before,
            &self.doc,
            label,
            geometry.clone(),
            geometry,
            Some(merge_key),
        );
    }

    /// 记录指定图表上的编辑，并分别指定撤销/重做后的聚焦图表。
    fn record_document_edit_to(
        &mut self,
        before: Document,
        label: &'static str,
        undo_geometry: String,
        redo_geometry: String,
    ) {
        self.history
            .commit(before, &self.doc, label, undo_geometry, redo_geometry, None);
    }

    fn restore_history_document(&mut self, restored: Document, geometry: &str) {
        let current = std::mem::replace(&mut self.doc, restored);
        self.doc.preserve_navigation_from(&current);
        if self.doc.geometry(geometry).is_some() {
            self.doc.set_active_geometry_by_name(geometry);
        }
        // 撤销/重做必须回到发生变化的图表画布。
        self.global_tab = None;
        self.mobile_active_tab = None;
        self.mobile_page_tab = MobilePageTab::Charts;
        self.code_page.error = None;
        self.code_page.dirty = false;
        self.code_page.visible = false;
        self.page_edit = None;
        self.header_edit_before = None;
        self.view_rename = None;
        self.geometry_rename = None;
        self.geometry_delete = None;
        self.reset_action_manager();
        self.drag = None;
        self.delete_confirm = None;
        self.comment_edit = None;
        self.literal_edit = None;
        self.construction_details = None;
        self.load_active_view();
    }

    fn prepare_for_history_navigation(&mut self) -> bool {
        self.cancel_pending_if_busy();
        if self.code_page_visible() && self.code_page.dirty {
            self.apply_code_page();
            if self.code_page.error.is_some() {
                return false;
            }
        }
        self.flush_comment_edit();
        self.finish_page_edit();
        self.store_active_view();
        true
    }

    fn undo_document(&mut self) {
        if !self.prepare_for_history_navigation() {
            return;
        }
        if let Some((restored, geometry)) = self.history.undo(&self.doc) {
            self.restore_history_document(restored, &geometry);
        }
    }

    fn redo_document(&mut self) {
        if !self.prepare_for_history_navigation() {
            return;
        }
        if let Some((restored, geometry)) = self.history.redo(&self.doc) {
            self.restore_history_document(restored, &geometry);
        }
    }

    fn handle_top_menu(&mut self, ctx: &egui::Context, action: TopMenuAction) {
        match action {
            TopMenuAction::New => self.new_document(),
            TopMenuAction::Import => self.open_import_dialog(),
            TopMenuAction::Export => self.open_export_dialog(),
            TopMenuAction::Examples => self.examples_picker = true,
            TopMenuAction::Undo => self.undo_document(),
            TopMenuAction::Redo => self.redo_document(),
            TopMenuAction::Version => self.version_dialog = true,
            TopMenuAction::Github => {
                const URL: &str = "https://github.com/Duo-Star/gmk3";
                if let Err(e) = webbrowser::open(URL) {
                    #[cfg(target_arch = "wasm32")]
                    log::warn!("打开 GitHub 失败: {e}");
                    #[cfg(not(target_arch = "wasm32"))]
                    eprintln!("打开 GitHub 失败: {e}");
                }
            }
            TopMenuAction::SetTheme(theme) => self.set_theme(ctx, theme),
            TopMenuAction::SetLanguage(lang) => self.lang = lang,
        }
    }

    fn new_document(&mut self) {
        self.cancel_pending_if_busy();
        self.doc = Document::new();
        self.history = DocumentHistory::default();
        self.header_edit_before = None;
        self.global_tab = None;
        self.reset_code_page();
        self.geometry_rename = None;
        self.geometry_delete = None;
        self.mobile_page_tab = MobilePageTab::Charts;
        self.load_active_view();
        self.reset_action_manager();
        self.drag = None;
        self.delete_confirm = None;
        self.comment_edit = None;
        self.literal_edit = None;
        self.page_edit = None;
        self.construction_details = None;
    }

    fn open_import_dialog(&mut self) {
        self.dsl_dialog = Some(DslDialogState::new(
            DslDialogKind::Import,
            String::new(),
            None,
        ));
    }

    fn open_export_dialog(&mut self) {
        self.apply_code_if_dirty();
        self.finish_page_edit();
        self.store_active_view();
        let include_views = true;
        let text = self.doc.export_dsl(include_views);
        let mut dialog = DslDialogState::new(DslDialogKind::Export, text, None);
        dialog.include_views = include_views;
        self.dsl_dialog = Some(dialog);
    }

    fn load_example(&mut self, index: usize) {
        let Some((_, text)) = EXAMPLES.get(index) else {
            return;
        };
        self.cancel_pending_if_busy();
        match Document::from_dsl(text) {
            Ok(doc) => {
                self.doc = doc;
                self.history = DocumentHistory::default();
                self.header_edit_before = None;
                self.global_tab = None;
                self.reset_code_page();
                self.geometry_rename = None;
                self.geometry_delete = None;
                self.mobile_page_tab = MobilePageTab::Charts;
                self.load_active_view();
                self.reset_action_manager();
                self.drag = None;
                self.delete_confirm = None;
                self.comment_edit = None;
                self.literal_edit = None;
                self.page_edit = None;
                self.construction_details = None;
            }
            // 示例损坏：把文本与错误一起交给导入对话框
            Err(diags) => {
                self.dsl_dialog = Some(DslDialogState::new(
                    DslDialogKind::Import,
                    (*text).to_owned(),
                    Some(diags),
                ));
            }
        }
    }

    /// 桌面端单个视图标签控件：名称 + 内嵌关闭键。
    ///
    /// 只剩最后一个视图时关闭键仍然显示，但淡化且不可点击。
    fn draw_desktop_tab(&self, ui: &mut egui::Ui, idx: usize) -> Option<PageRowAction> {
        let can_close = self.doc.active_views().views.len() > 1;
        let active = !self.page_mode() && self.doc.active_views().active == Some(idx);
        let name = self.view_display_name(idx);
        let font = egui::FontId::proportional(12.5);
        let galley =
            ui.painter()
                .layout_no_wrap(name.clone(), font.clone(), ui.visuals().text_color());
        // 文字左内边距 12 + 文字与关闭键间距 14 + 关闭键区 22。
        let width = (galley.size().x + 12.0 + 14.0 + 22.0).max(64.0);
        let (outer, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
        if !ui.is_rect_visible(outer) {
            return None;
        }
        let row = outer.shrink2(vec2(1.0, 1.0));
        let pal = crate::gmk3_app::components::colors::palette(ui.visuals().dark_mode);
        let accent = pal.primary;
        let close_rect = egui::Rect::from_center_size(
            egui::pos2(row.right() - 11.0, row.center().y),
            egui::vec2(20.0, 20.0),
        );
        let main_rect =
            egui::Rect::from_min_max(row.min, egui::pos2(close_rect.left(), row.bottom()));
        let main_resp = ui.interact(
            main_rect,
            ui.scope_id().with(("desktop_tab", idx)),
            Sense::click(),
        );
        let close_resp = ui.interact(
            close_rect,
            ui.scope_id().with(("desktop_tab_close", idx)),
            if can_close {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let close_resp = if can_close {
            close_resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            close_resp
        };

        let painter = ui.painter();
        if active {
            painter.rect_filled(
                row,
                egui::CornerRadius::same(7),
                crate::gmk3_app::components::colors::with_alpha(accent, 0.18),
            );
        } else if main_resp.hovered() {
            painter.rect_filled(
                row,
                egui::CornerRadius::same(7),
                ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.45),
            );
        }
        let weak = ui.visuals().weak_text_color();
        let active_text = crate::gmk3_app::components::colors::mix(
            accent,
            pal.on_primary_container,
            0.45,
        );
        painter.text(
            egui::pos2(row.left() + 12.0, row.center().y),
            egui::Align2::LEFT_CENTER,
            name,
            font,
            if active { active_text } else { weak },
        );
        if can_close && close_resp.hovered() {
            painter.circle_filled(close_rect.center(), 9.0, accent.gamma_multiply(0.12));
        }
        let x_color = if !can_close {
            weak.gamma_multiply(0.35)
        } else if close_resp.hovered() {
            accent
        } else {
            weak
        };
        painter.text(
            close_rect.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            egui::FontId::proportional(14.0),
            x_color,
        );

        let mut action = main_resp.clicked().then_some(PageRowAction::Switch);
        main_resp.context_menu(|ui| {
            if ui.button(Text::Clone.text(self.lang)).clicked() {
                action = Some(PageRowAction::Clone);
                ui.close();
            }
            if ui.button(Text::Rename.text(self.lang)).clicked() {
                action = Some(PageRowAction::Rename);
                ui.close();
            }
            if ui
                .add_enabled(can_close, egui::Button::new(Text::Close.text(self.lang)))
                .clicked()
            {
                action = Some(PageRowAction::Close);
                ui.close();
            }
        });
        if can_close && close_resp.clicked() {
            action = Some(PageRowAction::Close);
        }
        action
    }

    /// 桌面端视图标签栏：仅显示当前图表的视图；`+` 菜单新建平面/压缩视图。
    fn draw_view_tabs(&mut self, ui: &mut egui::Ui) {
        let mut switch = None;
        let mut clone = None;
        let mut close = None;
        let mut rename = None;
        let mut add_kind: Option<ViewKind> = None;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            for idx in 0..self.doc.active_views().views.len() {
                if let Some(action) = self.draw_desktop_tab(ui, idx) {
                    match action {
                        PageRowAction::Switch => switch = Some(idx),
                        PageRowAction::Clone => clone = Some(idx),
                        PageRowAction::Rename => rename = Some(idx),
                        PageRowAction::Close => close = Some(idx),
                    }
                }
            }

            // 新建视图按钮：无边框，仅显示 +，悬停时改用主题色。
            let plus = {
                let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                if ui.is_rect_visible(rect) {
                    let pal =
                        crate::gmk3_app::components::colors::palette(ui.visuals().dark_mode);
                    let color = if resp.hovered() {
                        pal.primary
                    } else {
                        ui.visuals().weak_text_color()
                    };
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "+",
                        egui::FontId::proportional(17.0),
                        color,
                    );
                }
                resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            };
            egui::Popup::menu(&plus).show(|ui| {
                if ui.button(Text::ViewProjective.text(self.lang)).clicked() {
                    add_kind = Some(ViewKind::Projective);
                    ui.close();
                }
                if ui.button(Text::ViewCompact.text(self.lang)).clicked() {
                    add_kind = Some(ViewKind::Compact);
                    ui.close();
                }
            });
            plus.on_hover_text(Text::NewViewHint.text(self.lang));
        });

        if let Some(kind) = add_kind {
            self.add_view(kind);
        }
        if let Some(idx) = clone {
            self.clone_view(idx);
        }
        if let Some(idx) = rename {
            let current = self.doc.active_views().views[idx]
                .name
                .clone()
                .unwrap_or_else(|| self.view_display_name(idx));
            self.view_rename = Some((self.doc.active_geometry_name().to_owned(), idx, current));
        }
        if let Some(idx) = close {
            self.close_view(idx);
        }
        if let Some(idx) = switch {
            self.switch_view(idx);
        }
    }

    /// 总览内容（不含滚动容器）：标题 / 副标题 / 注解三行原地编辑。
    fn draw_overview_content(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width();
        let narrow = width < 700.0;
        let margin = if narrow { 16.0 } else { 48.0 };

        ui.horizontal(|ui| {
            ui.add_space(margin);
            ui.vertical(|ui| {
                ui.set_max_width((width - margin * 2.0).max(200.0).min(760.0));
                ui.add_space(if narrow { 20.0 } else { 40.0 });

                let title_size = if narrow { 27.0 } else { 31.0 };
                let subtitle_size = if narrow { 16.0 } else { 18.0 };
                let can_subtitle = !self.doc.title.trim().is_empty();
                let can_content = !self.doc.subtitle.trim().is_empty();
                let was_editing = self.page_edit.is_some();

                page_text_field(
                    ui,
                    &mut self.page_edit,
                    PageField::Title,
                    &mut self.doc.title,
                    title_size,
                    true,
                    false,
                    Text::Untitled.text(self.lang),
                    true,
                );
                ui.add_space(4.0);
                page_text_field(
                    ui,
                    &mut self.page_edit,
                    PageField::Subtitle,
                    &mut self.doc.subtitle,
                    subtitle_size,
                    false,
                    false,
                    Text::NoSubtitle.text(self.lang),
                    can_subtitle,
                );
                ui.add_space(6.0);
                page_text_field(
                    ui,
                    &mut self.page_edit,
                    PageField::Content,
                    &mut self.doc.content,
                    13.0,
                    false,
                    true,
                    Text::NoNotes.text(self.lang),
                    can_content,
                );

                if !was_editing && self.page_edit.is_some() {
                    // 文本编辑尚未发生；这里记录进入编辑前的文档快照。
                    self.header_edit_before = Some(self.doc.clone());
                }
                if self.page_edit.is_none() {
                    self.doc.normalize_header();
                    if let Some(before) = self.header_edit_before.take() {
                        self.record_document_edit(before, "编辑文档");
                    }
                }
            });
        });
    }

    /// 全局页：总览（桌面端滚动容器）。
    fn draw_overview_pane(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("overview_pane")
            .auto_shrink([false, false])
            .show(ui, |ui| self.draw_overview_content(ui));
    }

    /// 全局页：代码编辑器。失焦自动应用，失败在右上角显示覆盖层。
    fn draw_code_pane(&mut self, ui: &mut egui::Ui) {
        // 每次重新进入代码页（且没有历史错误）时用当前文档规范化文本。
        if !self.code_page.visible {
            self.code_page.visible = true;
            if self.code_page.error.is_none() {
                self.sync_code_text_from_doc();
            }
        }
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(8, 8))
            .show(ui, |ui| {
                self.code_page.highlight.sync(&self.code_page.text);
                let height = ui.available_height().max(1.0);
                let response = egui::ScrollArea::vertical()
                    .id_salt("code_page_scroll")
                    .max_height(height)
                    .min_scrolled_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        crate::gmk3_app::components::code_editor::CodeEditor::new(
                            &mut self.code_page.text,
                            self.code_page.highlight.colors(),
                        )
                        .id_salt("code_page_editor")
                        .desired_rows(1)
                        .min_height(height)
                        .line_numbers(true)
                        .show(ui)
                    })
                    .inner;
                if response.changed() {
                    self.code_page.dirty = true;
                }
                if response.lost_focus() && self.code_page.dirty {
                    self.apply_code_page();
                }
            });

        if let Some(diags) = &self.code_page.error {
            draw_code_error_overlay(ui, diags, self.lang);
        }
    }

    /// 全局页占位：AI（待实现）。
    fn draw_ai_pane(&mut self, ui: &mut egui::Ui) {
        draw_placeholder_pane(
            ui,
            Text::Ai.text(self.lang),
            Text::AiPlaceholder.text(self.lang),
        );
    }

    /// 移动端「页面」sheet 中的单行视图控件。
    fn draw_page_row(
        &self,
        ui: &mut egui::Ui,
        geometry_name: &str,
        idx: usize,
        views: &ViewSet,
    ) -> Option<PageRowAction> {
        const ROW_H: f32 = 52.0;
        let Some(view) = views.views.get(idx) else {
            return None;
        };
        let can_close = views.views.len() > 1;
        let active = !self.page_mode()
            && self.doc.active_geometry_name() == geometry_name
            && views.active == Some(idx);
        let kind = match view.kind {
            ViewKind::Projective => Text::ViewProjective.text(self.lang),
            ViewKind::Compact => Text::ViewCompact.text(self.lang),
        };
        let name = view
            .name
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| kind.to_owned());
        let full_w = ui.available_width();
        let (outer, _) = ui.allocate_exact_size(vec2(full_w, ROW_H), Sense::hover());
        if !ui.is_rect_visible(outer) {
            return None;
        }
        let row = outer.shrink2(vec2(6.0, 0.0));
        let accent = crate::gmk3_app::components::ACCENT;
        let close_rect = egui::Rect::from_center_size(
            egui::pos2(row.right() - 16.0, row.center().y),
            egui::vec2(28.0, 28.0),
        );
        let main_rect =
            egui::Rect::from_min_max(row.min, egui::pos2(close_rect.left(), row.bottom()));

        let main_resp = ui.interact(
            main_rect,
            ui.scope_id().with(("page_main", geometry_name, idx)),
            Sense::click(),
        );
        let close_resp = ui.interact(
            close_rect,
            ui.scope_id().with(("page_close", geometry_name, idx)),
            if can_close {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let close_resp = if can_close {
            close_resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            close_resp
        };

        let painter = ui.painter();
        if active {
            painter.rect_filled(
                row,
                egui::CornerRadius::same(8),
                accent.gamma_multiply(0.25),
            );
        } else if main_resp.hovered() {
            painter.rect_filled(
                row,
                egui::CornerRadius::same(8),
                ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.45),
            );
        }

        let strong = ui.visuals().strong_text_color();
        let weak = ui.visuals().weak_text_color();
        let text_left = row.left() + 12.0;
        painter.text(
            egui::pos2(text_left, row.center().y - 8.0),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(13.5),
            strong,
        );
        painter.text(
            egui::pos2(text_left, row.center().y + 10.0),
            egui::Align2::LEFT_CENTER,
            kind,
            egui::FontId::proportional(10.5),
            weak,
        );

        if can_close && close_resp.hovered() {
            painter.circle_filled(close_rect.center(), 12.0, accent.gamma_multiply(0.12));
        }
        let x_color = if !can_close {
            weak.gamma_multiply(0.35)
        } else if close_resp.hovered() {
            accent
        } else {
            weak
        };
        painter.text(
            close_rect.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            egui::FontId::proportional(17.0),
            x_color,
        );

        let mut action = main_resp.clicked().then_some(PageRowAction::Switch);
        main_resp.context_menu(|ui| {
            if ui.button(Text::Clone.text(self.lang)).clicked() {
                action = Some(PageRowAction::Clone);
                ui.close();
            }
            if ui.button(Text::Rename.text(self.lang)).clicked() {
                action = Some(PageRowAction::Rename);
                ui.close();
            }
            if ui
                .add_enabled(can_close, egui::Button::new(Text::Close.text(self.lang)))
                .clicked()
            {
                action = Some(PageRowAction::Close);
                ui.close();
            }
        });
        if can_close && close_resp.clicked() {
            action = Some(PageRowAction::Close);
        }
        action
    }

    /// 移动端「页面」sheet：顶部子标签页 + 各图表视图管理。
    fn draw_pages_panel(&mut self, ui: &mut egui::Ui) {
        use crate::gmk3_app::components::tabbar;

        let tabs = [
            MobilePageTab::Charts,
            MobilePageTab::Overview,
            MobilePageTab::Code,
            MobilePageTab::Ai,
        ];
        let labels: Vec<&str> = tabs
            .iter()
            .map(|tab| mobile_page_tab_label(self.lang, *tab))
            .collect();
        let selected = tabs
            .iter()
            .position(|tab| *tab == self.mobile_page_tab)
            .unwrap_or(0);
        if let Some(idx) = tabbar::tab_bar(ui, "mobile_page_tabs", &labels, selected) {
            let tab = tabs[idx];
            if self.mobile_page_tab != tab {
                self.apply_code_if_dirty();
                self.mobile_page_tab = tab;
            }
        }
        // 指示条紧贴下方分割线：分隔线前不留行距，线本身只占 1pt。
        let gap = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add(egui::Separator::default().spacing(1.0));
        ui.spacing_mut().item_spacing.y = gap;

        match self.mobile_page_tab {
            MobilePageTab::Charts => self.draw_mobile_charts(ui),
            MobilePageTab::Overview => self.draw_overview_content(ui),
            MobilePageTab::Code => self.draw_code_pane(ui),
            MobilePageTab::Ai => self.draw_ai_pane(ui),
        }
    }

    /// 移动端「图表」子页：按图表分组列出视图，可新建/克隆/重命名/关闭/删除图表。
    fn draw_mobile_charts(&mut self, ui: &mut egui::Ui) {
        use crate::gmk3_app::components::chips::{Chip, ChipStyle};

        let mut action: Option<(String, usize, PageRowAction)> = None;
        let mut add_view: Option<(String, ViewKind)> = None;
        let mut geometry_menu: Option<(String, bool)> = None; // (name, delete)
        let mut add_geometry = false;

        let geoms: Vec<(String, usize, usize)> = self
            .doc
            .geometries()
            .iter()
            .map(|g| (g.name.clone(), g.monkey.len(), g.views.views.len()))
            .collect();

        for (gname, count, nviews) in geoms {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&gname).strong().size(16.0));
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(i18n::objects_count(self.lang, count))
                        .size(12.0)
                        .color(ui.visuals().weak_text_color()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(2.0);
                    let menu = geometry_more_button(ui, GEOMETRY_ROW_HEIGHT);
                    egui::Popup::menu(&menu).show(|ui| {
                        if ui.button(Text::Rename.text(self.lang)).clicked() {
                            geometry_menu = Some((gname.clone(), false));
                            ui.close();
                        }
                        if ui.button(Text::AddViewProjective.text(self.lang)).clicked() {
                            add_view = Some((gname.clone(), ViewKind::Projective));
                            ui.close();
                        }
                        if ui.button(Text::AddViewCompact.text(self.lang)).clicked() {
                            add_view = Some((gname.clone(), ViewKind::Compact));
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                self.doc.geometries().len() > 1,
                                egui::Button::new(Text::Delete.text(self.lang)),
                            )
                            .clicked()
                        {
                            geometry_menu = Some((gname.clone(), true));
                            ui.close();
                        }
                    });
                });
            });
            for idx in 0..nviews {
                let views = &self.doc.geometry(&gname).map(|g| &g.views);
                if let Some(views) = views {
                    if let Some(a) = self.draw_page_row(ui, &gname, idx, views) {
                        action = Some((gname.clone(), idx, a));
                    }
                }
            }
            ui.separator();
        }

        ui.add_space(4.0);
        if Chip::new(Text::NewGeometry.text(self.lang))
            .style(ChipStyle::Tonal)
            .show(ui)
            .clicked()
        {
            add_geometry = true;
        }

        if let Some((gname, idx, a)) = action {
            match a {
                PageRowAction::Switch => {
                    self.open_view(&gname, idx);
                    self.mobile_active_tab = None;
                }
                PageRowAction::Clone => self.clone_view_in(&gname, idx),
                PageRowAction::Rename => {
                    let current = self
                        .doc
                        .geometry(&gname)
                        .and_then(|g| g.views.views.get(idx))
                        .and_then(|v| v.name.clone())
                        .unwrap_or_default();
                    self.view_rename = Some((gname, idx, current));
                }
                PageRowAction::Close => self.close_view_in(&gname, idx),
            }
        }
        if let Some((gname, kind)) = add_view {
            self.add_view_to(&gname, kind);
            self.mobile_active_tab = None;
        }
        if let Some((name, delete)) = geometry_menu {
            if delete {
                self.geometry_delete = Some(name);
            } else {
                self.geometry_rename = Some((name.clone(), name));
            }
        }
        if add_geometry {
            self.new_geometry();
            self.mobile_active_tab = None;
        }
    }

    /// 标签页重命名弹窗。
    #[allow(deprecated)]
    fn draw_view_rename(&mut self, ctx: &egui::Context) {
        let Some((geometry, idx, mut name)) = self.view_rename.take() else {
            return;
        };
        let exists = self
            .doc
            .geometry(&geometry)
            .is_some_and(|g| idx < g.views.views.len());
        if !exists {
            return;
        }
        let mut open = true;
        let mut confirm = false;
        let lang = self.lang;
        let dark = ctx.global_style().visuals.dark_mode;
        let pal = crate::gmk3_app::components::colors::palette(dark);
        let frame = egui::Frame::new()
            .fill(pal.surface)
            .inner_margin(egui::Margin::symmetric(20, 18))
            .corner_radius(egui::CornerRadius::same(16))
            .stroke(egui::Stroke::new(
                1.0,
                crate::gmk3_app::components::colors::with_alpha(pal.outline_variant, 0.6),
            ));
        let modal = egui::Modal::new(egui::Id::new("view_rename_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(320.0);
                ui.label(
                    egui::RichText::new(Text::Rename.text(lang))
                        .size(18.0)
                        .strong(),
                );
                ui.add_space(8.0);
                ui.label(Text::ViewName.text(lang));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .desired_width(f32::INFINITY)
                        .hint_text(Text::ViewName.text(lang)),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    confirm = true;
                }
                ui.add_space(12.0);
                use crate::gmk3_app::components::chips::Chip;
                ui.horizontal(|ui| {
                    if Chip::new(Text::Confirm.text(lang)).show(ui).clicked() {
                        confirm = true;
                    }
                    if Chip::new(Text::Cancel.text(lang)).show(ui).clicked() {
                        open = false;
                    }
                });
            });
        if modal.should_close() {
            open = false;
        }
        if confirm {
            let before = self.doc.clone();
            self.rename_view_in(&geometry, idx, &name);
            self.record_document_edit_to(before, "重命名视图", geometry.clone(), geometry);
        } else if open {
            self.view_rename = Some((geometry, idx, name));
        }
    }

    /// 底部图表栏（贯穿全宽）：几何图表切换 + 全局标签页。
    fn draw_chart_bar(&mut self, ui: &mut egui::Ui) {
        let mut switch: Option<String> = None;
        let mut new_geom = false;
        let mut geometry_menu: Option<(String, bool)> = None; // (图表名, 是否删除)
        let mut global_pick: Option<GlobalTab> = None;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // 「+」固定在最左侧，与第一个页签之间留一点间距。
            if chart_tab(ui, "+", false, 42.0)
                .on_hover_text(Text::NewGeometry.text(self.lang))
                .clicked()
            {
                new_geom = true;
            }
            ui.add_space(8.0);

            let names: Vec<String> = self
                .doc
                .geometries()
                .iter()
                .map(|g| g.name.clone())
                .collect();
            let active_idx = self.doc.active_geometry_index();
            let can_pick_geometry = self.global_tab.is_none();
            for (i, name) in names.iter().enumerate() {
                let selected = can_pick_geometry && active_idx == i;
                let resp = chart_tab(ui, name, selected, 58.0);
                resp.context_menu(|ui| {
                    if ui.button(Text::Rename.text(self.lang)).clicked() {
                        geometry_menu = Some((name.clone(), false));
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            names.len() > 1,
                            egui::Button::new(Text::Delete.text(self.lang)),
                        )
                        .clicked()
                    {
                        geometry_menu = Some((name.clone(), true));
                        ui.close();
                    }
                });
                if resp.clicked() {
                    switch = Some(name.clone());
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for tab in GlobalTab::ALL.into_iter().rev() {
                    if chart_tab(ui, tab.label(self.lang), self.global_tab == Some(tab), 58.0)
                        .clicked()
                    {
                        global_pick = Some(tab);
                    }
                }
            });
        });

        if let Some(name) = switch {
            self.switch_geometry(&name);
        }
        if new_geom {
            self.new_geometry();
        }
        if let Some((name, delete)) = geometry_menu {
            // 代码页可能刚改过图表列表；先落盘再按名字确认。
            self.apply_code_if_dirty();
            if self.doc.geometry(&name).is_some() {
                if delete {
                    self.geometry_delete = Some(name);
                } else {
                    self.geometry_rename = Some((name.clone(), name));
                }
            }
        }
        if let Some(tab) = global_pick {
            self.enter_global_tab(tab);
        }
    }

    /// 图表重命名弹窗。
    #[allow(deprecated)]
    fn draw_geometry_rename(&mut self, ctx: &egui::Context) {
        let Some((old_name, mut name)) = self.geometry_rename.take() else {
            return;
        };
        if self.doc.geometry(&old_name).is_none() {
            return;
        }
        let mut open = true;
        let mut confirm = false;
        let lang = self.lang;
        let dark = ctx.global_style().visuals.dark_mode;
        let pal = crate::gmk3_app::components::colors::palette(dark);
        let frame = egui::Frame::new()
            .fill(pal.surface)
            .inner_margin(egui::Margin::symmetric(20, 18))
            .corner_radius(egui::CornerRadius::same(16))
            .stroke(egui::Stroke::new(
                1.0,
                crate::gmk3_app::components::colors::with_alpha(pal.outline_variant, 0.6),
            ));
        let modal = egui::Modal::new(egui::Id::new("geometry_rename_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(320.0);
                ui.label(
                    egui::RichText::new(Text::RenameGeometry.text(lang))
                        .size(18.0)
                        .strong(),
                );
                ui.add_space(8.0);
                ui.label(Text::GeometryName.text(lang));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .desired_width(f32::INFINITY)
                        .hint_text(Text::GeometryName.text(lang)),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    confirm = true;
                }
                ui.add_space(12.0);
                use crate::gmk3_app::components::chips::Chip;
                ui.horizontal(|ui| {
                    if Chip::new(Text::Confirm.text(lang)).show(ui).clicked() {
                        confirm = true;
                    }
                    if Chip::new(Text::Cancel.text(lang)).show(ui).clicked() {
                        open = false;
                    }
                });
            });
        if modal.should_close() {
            open = false;
        }
        if confirm {
            let before = self.doc.clone();
            let new_name = name.trim().to_owned();
            match self.doc.rename_geometry(&old_name, &name) {
                Ok(()) => {
                    self.reset_code_page();
                    self.record_document_edit_to(before, "重命名图表", old_name, new_name);
                }
                Err(_) => {
                    self.geometry_rename = Some((old_name, name));
                }
            }
        } else if open {
            self.geometry_rename = Some((old_name, name));
        }
    }

    /// 图表删除确认弹窗。
    #[allow(deprecated)]
    fn draw_geometry_delete(&mut self, ctx: &egui::Context) {
        let Some(name) = self.geometry_delete.take() else {
            return;
        };
        let Some(view_count) = self.doc.geometry(&name).map(|g| g.views.views.len()) else {
            return;
        };
        let mut open = true;
        let mut confirmed = false;
        let lang = self.lang;
        let dark = ctx.global_style().visuals.dark_mode;
        let pal = crate::gmk3_app::components::colors::palette(dark);
        let frame = egui::Frame::new()
            .fill(pal.surface)
            .inner_margin(egui::Margin::symmetric(20, 18))
            .corner_radius(egui::CornerRadius::same(16))
            .stroke(egui::Stroke::new(
                1.0,
                crate::gmk3_app::components::colors::with_alpha(pal.outline_variant, 0.6),
            ));
        let modal = egui::Modal::new(egui::Id::new("geometry_delete_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(340.0);
                ui.label(
                    egui::RichText::new(Text::DeleteGeometry.text(lang))
                        .size(18.0)
                        .strong(),
                );
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(i18n::delete_geometry_hint(lang, &name, view_count))
                        .color(pal.on_surface_variant),
                );
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    use crate::gmk3_app::components::chips::{Chip, ChipStyle};
                    if Chip::new(Text::Cancel.text(lang)).show(ui).clicked() {
                        open = false;
                    }
                    if Chip::new(Text::Delete.text(lang))
                        .style(ChipStyle::Filled)
                        .color(pal.error)
                        .show(ui)
                        .clicked()
                    {
                        confirmed = true;
                        open = false;
                    }
                });
            });
        if modal.should_close() {
            open = false;
        }
        if confirmed {
            self.store_active_view();
            let before = self.doc.clone();
            let _ = self.doc.remove_geometry(&name);
            let redo_geometry = self.doc.active_geometry_name().to_owned();
            self.record_document_edit_to(before, "删除图表", name.clone(), redo_geometry);
            self.load_active_view();
            self.reset_action_manager();
            self.delete_confirm = None;
            self.comment_edit = None;
            self.literal_edit = None;
            self.drag = None;
            self.global_tab = None;
        } else if !open {
            self.geometry_delete = None;
        } else {
            // 弹窗仍打开：把目标放回去，否则下一帧就自己消失了。
            self.geometry_delete = Some(name);
        }
    }

    fn draw_act_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(2.0);
        if let Some(action) = crate::gmk3_app::actions::render::ribbon(
            ui,
            &self.actions,
            self.doc.active_monkey(),
            self.lang,
        ) {
            if self.actions.is_busy() {
                self.cancel_construction();
            } else {
                self.arm_construction(action);
            }
        }
    }

    /// 3. 右侧内层：属性栏（有选中 → 该对象属性；无选中 → 全局画布设置）
    fn draw_properties_panel(&mut self, ui: &mut egui::Ui) {
        if let Some(id) = self.actions.selected() {
            let name = self.doc.active_monkey().name_of(id).to_string();
            let kind = self
                .doc
                .active_monkey()
                .kind_of(id)
                .map(|k| i18n::kind(self.lang, k))
                .unwrap_or(Text::ObjectFallback.text(self.lang));
            ui.heading(i18n::props_title(self.lang, kind, &name));
        } else {
            let kind = match self.plotter.view() {
                ViewProjection::Projective(_) => Text::ViewProjective.text(self.lang),
                ViewProjection::Compact(_) => Text::ViewCompact.text(self.lang),
            };
            ui.heading(i18n::props_canvas_title(self.lang, kind));
        }
        ui.separator();
        // 英文文案更长、构造解释是整句：属性栏统一纵向滚动，避免溢出。
        egui::ScrollArea::vertical()
            .id_salt("properties_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(id) = self.actions.selected() {
                    self.draw_selected_properties(ui, id);
                } else {
                    self.draw_canvas_properties(ui);
                }
            });
    }

    /// 选中对象的属性（名字 / 序号 / 类型 + 样式编辑器）。
    fn draw_selected_properties(&mut self, ui: &mut egui::Ui, id: ObjectId) {
        let Some(stmt) = self.doc.active_monkey().stmt_of(id) else {
            self.actions.select_none();
            return;
        };
        let kind = self.doc.active_monkey().kind_of(id).unwrap();
        let style = *self.doc.active_monkey().style_of(id).unwrap();
        let dark = ui.visuals().dark_mode;

        ui.label(i18n::field_name(self.lang, &stmt.name));
        ui.label(i18n::field_index(self.lang, id.0 - FIRST_USER_ID + 1));
        ui.label(i18n::field_type(self.lang, i18n::kind(self.lang, kind)));
        ui.separator();

        // 构造解释
        if let Some(explain) = self.doc.active_monkey().explain(id, self.lang) {
            ui.label(explain);
            ui.separator();
        }

        // 注释：与对象列表共用同一套 comment block / 编辑器状态。
        let above = self
            .doc
            .active_monkey()
            .note(id, NoteSlot::Above)
            .map(str::to_owned);
        let inline = self
            .doc
            .active_monkey()
            .note(id, NoteSlot::Inline)
            .map(str::to_owned);
        let mut note_commit: Option<(NoteTarget, String)> = None;
        ui.label(egui::RichText::new(Text::Notes.text(self.lang)).strong());
        ui.label(Text::NoteAbove.text(self.lang));
        draw_note_area(
            ui,
            NoteSurface::Properties,
            NoteTarget::Above(id),
            above.as_deref(),
            &mut self.comment_edit,
            &mut note_commit,
            dark,
            self.lang,
            Some(Text::NoteAddAboveHint.text(self.lang)),
        );
        ui.label(Text::NoteInline.text(self.lang));
        draw_note_area(
            ui,
            NoteSurface::Properties,
            NoteTarget::Inline(id),
            inline.as_deref(),
            &mut self.comment_edit,
            &mut note_commit,
            dark,
            self.lang,
            Some(Text::NoteAddInlineHint.text(self.lang)),
        );
        if let Some((target, text)) = note_commit {
            let before = self.doc.clone();
            self.apply_note(target, &text);
            self.record_document_edit(before, "编辑注释");
        }
        ui.separator();

        let mut s = style;
        let style_before = self.doc.clone();
        let style_merge_key = ui.input(|i| i.pointer.any_down()).then_some(id.0);
        // 颜色（Material 色板）
        {
            use crate::gmk3_app::components::color_palette::ColorPalette;
            use crate::gmk3_app::components::colors::{palette_color, palette_content};
            const PALETTE_ALL: [Palette; 11] = [
                Palette::Atom,
                Palette::Red,
                Palette::Amber,
                Palette::Sun,
                Palette::Cherry,
                Palette::Cyan,
                Palette::Forest,
                Palette::Ube,
                Palette::Sky,
                Palette::Navy,
                Palette::Witch,
            ];
            ui.label(Text::Color.text(self.lang));
            let names: Vec<&str> = PALETTE_ALL.iter().map(|p| p.token()).collect();
            let colors: Vec<Color32> = PALETTE_ALL
                .iter()
                .map(|p| palette_color(*p, dark))
                .collect();
            let contents: Vec<Color32> = PALETTE_ALL
                .iter()
                .map(|p| palette_content(*p, dark))
                .collect();
            let selected = PALETTE_ALL.iter().position(|p| *p == s.color);
            if let Some(i) = ColorPalette::new(&names, &colors, selected)
                .contents(&contents)
                .show(ui)
            {
                s.color = PALETTE_ALL[i];
            }
        }
        // 线型
        ui.label(Text::LineStyle.text(self.lang));
        {
            let shapes = [Shape::Solid, Shape::Dashed, Shape::Dotted, Shape::Hollow];
            let names: Vec<&str> = shapes.iter().map(|sh| sh.token()).collect();
            let width = ui.available_width().clamp(90.0, 170.0);
            if let Some(i) = crate::gmk3_app::components::select::M3Select::new(
                s.shape.token(),
                names.as_slice(),
            )
            .width(width)
            .show(ui)
            {
                s.shape = shapes[i];
            }
        }
        // 粗细
        crate::gmk3_app::components::slider::M3Slider::new(
            &mut s.width,
            OBJECT_WIDTH_MIN..=OBJECT_WIDTH_MAX,
        )
        .width(96.0)
        .label(Text::Width.text(self.lang))
        .snap_to(1.0)
        .show(ui);
        // 复选框
        crate::gmk3_app::components::checkbox::checkbox(
            ui,
            &mut s.visible,
            Text::Visible.text(self.lang),
        );
        crate::gmk3_app::components::checkbox::checkbox(
            ui,
            &mut s.label_visible,
            Text::ShowLabel.text(self.lang),
        );
        if matches!(
            kind,
            GeoKind::Dot | GeoKind::Ddot | GeoKind::Qdot | GeoKind::Tdot
        ) {
            let mut d = s.draggable.unwrap_or(true);
            crate::gmk3_app::components::checkbox::checkbox(
                ui,
                &mut d,
                Text::Draggable.text(self.lang),
            );
            s.draggable = Some(d);
        }

        if s != style {
            let _ = self.doc.active_monkey_mut().set_style(id, s);
            if let Some(key) = style_merge_key {
                self.record_document_gesture(style_before, "修改样式", key);
            } else {
                self.record_document_edit(style_before, "修改样式");
            }
        }

        ui.separator();
        // 构造中不允许删除锚点（属性编辑本身不参与构造）。
        if !self.actions.is_busy() {
            use crate::gmk3_app::components::chips::{Chip, ChipStyle};
            use crate::gmk3_app::components::colors::palette;
            let error = palette(ui.visuals().dark_mode).error;
            if Chip::new(Text::Delete.text(self.lang))
                .style(ChipStyle::Tonal)
                .color(error)
                .show(ui)
                .clicked()
            {
                self.delete_confirm = Some(id);
            }
        }
    }

    /// 「加载示例」选择弹窗：列出 examples/ 下自动内嵌的全部示例。
    #[allow(deprecated)] // egui::Id::new：Modal 稳定 ID
    fn draw_examples_picker(&mut self, ctx: &egui::Context) {
        if !self.examples_picker {
            return;
        }
        let mut open = true;
        let mut chosen = None;
        let dark = ctx.global_style().visuals.dark_mode;
        let pal = crate::gmk3_app::components::colors::palette(dark);
        let frame = egui::Frame::new()
            .fill(pal.surface)
            .inner_margin(egui::Margin::symmetric(20, 18))
            .corner_radius(egui::CornerRadius::same(16))
            .stroke(egui::Stroke::new(
                1.0,
                crate::gmk3_app::components::colors::with_alpha(pal.outline_variant, 0.6),
            ))
            .shadow(egui::epaint::Shadow {
                offset: [0, 10],
                blur: 30,
                spread: 0,
                color: egui::Color32::from_black_alpha(80),
            });

        let modal = egui::Modal::new(egui::Id::new("examples_picker_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                let width = (ctx.content_rect().width() * 0.85).clamp(300.0, 520.0);
                ui.set_width(width);
                ui.label(
                    egui::RichText::new(Text::LoadExample.text(self.lang))
                        .size(20.0)
                        .strong()
                        .color(pal.on_surface),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(Text::ExamplesHint.text(self.lang))
                        .color(pal.on_surface_variant),
                );
                ui.add_space(10.0);

                let max_h = (ctx.content_rect().height() * 0.55).clamp(180.0, 420.0);
                egui::ScrollArea::vertical()
                    .max_height(max_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (i, (name, text)) in EXAMPLES.iter().enumerate() {
                            if example_row(ui, name, example_summary(text), pal) {
                                chosen = Some(i);
                            }
                        }
                    });

                ui.add_space(12.0);
                use crate::gmk3_app::components::chips::Chip;
                if Chip::new(Text::Cancel.text(self.lang)).show(ui).clicked() {
                    open = false;
                }
            });
        if modal.should_close() {
            open = false;
        }

        if let Some(i) = chosen {
            self.load_example(i);
            open = false;
        }
        if !open {
            self.examples_picker = false;
        }
    }

    /// 构造详情弹窗：当前占位，后续从方法注册表取词条。
    #[allow(deprecated)] // egui::Id::new：Modal 稳定 ID
    fn draw_construction_details(&mut self, ctx: &egui::Context) {
        let Some(head) = self.construction_details else {
            return;
        };
        let Some(stmt) = self.doc.active_monkey().stmt_of(head) else {
            self.construction_details = None;
            return;
        };
        let alias = stmt.method.def().alias(self.lang).to_owned();
        let method = stmt.method.def().name.to_owned();

        let mut open = true;
        let dark = ctx.global_style().visuals.dark_mode;
        let pal = crate::gmk3_app::components::colors::palette(dark);
        let frame = egui::Frame::new()
            .fill(pal.surface)
            .inner_margin(egui::Margin::symmetric(20, 18))
            .corner_radius(egui::CornerRadius::same(16))
            .stroke(egui::Stroke::new(
                1.0,
                crate::gmk3_app::components::colors::with_alpha(pal.outline_variant, 0.6),
            ))
            .shadow(egui::epaint::Shadow {
                offset: [0, 10],
                blur: 30,
                spread: 0,
                color: egui::Color32::from_black_alpha(80),
            });

        let modal = egui::Modal::new(egui::Id::new("construction_details_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(
                    egui::RichText::new(Text::ConstructionDetails.text(self.lang))
                        .size(20.0)
                        .strong()
                        .color(pal.on_surface),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(alias)
                        .size(14.0)
                        .color(pal.on_surface_variant),
                );
                ui.label(
                    egui::RichText::new(method)
                        .monospace()
                        .size(11.5)
                        .color(pal.on_surface_variant),
                );
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(Text::DetailsPlaceholder.text(self.lang))
                        .size(13.0)
                        .color(pal.on_surface),
                );
                ui.add_space(16.0);
                use crate::gmk3_app::components::chips::Chip;
                if Chip::new(Text::Confirm.text(self.lang)).show(ui).clicked() {
                    open = false;
                }
            });

        if modal.should_close() {
            open = false;
        }
        if !open {
            self.construction_details = None;
        }
    }

    /// 「帮助 → 版本」弹窗。
    #[allow(deprecated)] // egui::Id::new：Modal 稳定 ID
    fn draw_version_dialog(&mut self, ctx: &egui::Context) {
        if !self.version_dialog {
            return;
        }
        let mut open = true;
        let dark = ctx.global_style().visuals.dark_mode;
        let pal = crate::gmk3_app::components::colors::palette(dark);
        let frame = egui::Frame::new()
            .fill(pal.surface)
            .inner_margin(egui::Margin::symmetric(20, 18))
            .corner_radius(egui::CornerRadius::same(16))
            .stroke(egui::Stroke::new(
                1.0,
                crate::gmk3_app::components::colors::with_alpha(pal.outline_variant, 0.6),
            ))
            .shadow(egui::epaint::Shadow {
                offset: [0, 10],
                blur: 30,
                spread: 0,
                color: egui::Color32::from_black_alpha(80),
            });
        let modal = egui::Modal::new(egui::Id::new("version_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(300.0);
                ui.label(
                    egui::RichText::new(Text::MenuVersion.text(self.lang))
                        .size(20.0)
                        .strong()
                        .color(pal.on_surface),
                );
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("gmk3 2026.12.16 duo")
                        .size(14.0)
                        .color(pal.on_surface_variant),
                );
                ui.add_space(16.0);
                use crate::gmk3_app::components::chips::Chip;
                if Chip::new(Text::Close.text(self.lang)).show(ui).clicked() {
                    open = false;
                }
            });
        if modal.should_close() {
            open = false;
        }
        if !open {
            self.version_dialog = false;
        }
    }

    /// 删除确认弹窗（Material 风格）：圆角表面、破坏性配色标签、Chips 按钮。
    #[allow(deprecated)] // egui::Id::new：Modal 稳定 ID
    fn draw_delete_confirm(&mut self, ctx: &egui::Context) {
        let Some(id) = self.delete_confirm else {
            return;
        };
        let preview = self
            .doc
            .active_monkey()
            .remove_preview(id)
            .unwrap_or_default();
        let mut open = true;
        let mut confirmed = false;

        let dark = ctx.global_style().visuals.dark_mode;
        let pal = crate::gmk3_app::components::colors::palette(dark);
        let frame = egui::Frame::new()
            .fill(pal.surface)
            .inner_margin(egui::Margin::symmetric(20, 18))
            .corner_radius(egui::CornerRadius::same(16))
            .stroke(egui::Stroke::new(
                1.0,
                crate::gmk3_app::components::colors::with_alpha(pal.outline_variant, 0.6),
            ))
            .shadow(egui::epaint::Shadow {
                offset: [0, 10],
                blur: 30,
                spread: 0,
                color: egui::Color32::from_black_alpha(80),
            });

        egui::Modal::new(egui::Id::new("delete_confirm_modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(340.0);
                ui.label(
                    egui::RichText::new(Text::DeleteTitle.text(self.lang))
                        .size(20.0)
                        .strong()
                        .color(pal.on_surface),
                );
                ui.add_space(4.0);
                if preview.len() <= 1 {
                    ui.label(
                        egui::RichText::new(Text::DeleteNoDeps.text(self.lang))
                            .color(pal.on_surface_variant),
                    );
                } else {
                    ui.label(
                        egui::RichText::new(i18n::delete_dependents(self.lang, preview.len()))
                            .color(pal.on_surface_variant),
                    );
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .max_height(180.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                for name in &preview {
                                    delete_tag(ui, name, pal);
                                }
                            });
                        });
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    use crate::gmk3_app::components::chips::{Chip, ChipStyle};
                    if Chip::new(Text::Cancel.text(self.lang)).show(ui).clicked() {
                        open = false;
                    }
                    if Chip::new(Text::Delete.text(self.lang))
                        .style(ChipStyle::Filled)
                        .color(pal.error)
                        .show(ui)
                        .clicked()
                    {
                        confirmed = true;
                        open = false;
                    }
                });
            });

        if confirmed {
            self.confirm_delete();
        } else if !open {
            self.delete_confirm = None;
        }
    }

    /// 导入 / 导出对话框：竖屏为底部 55% 高的 BottomSheet，横屏为加宽 Modal。
    #[allow(deprecated)] // egui::Id::new：Modal 稳定 ID
    fn draw_dsl_dialog(&mut self, ctx: &egui::Context) {
        // 异步剪贴板结果（网页端）在后续帧到达：追加到编辑器末尾
        if let Some(text) = crate::gmk3_app::clipboard::take_text() {
            if let Some(dialog) = self.dsl_dialog.as_mut() {
                if !dialog.text.is_empty() && !dialog.text.ends_with('\n') {
                    dialog.text.push('\n');
                }
                dialog.text.push_str(&text);
            }
        }

        let lang = self.lang;
        let Some(dialog) = self.dsl_dialog.as_mut() else {
            return;
        };
        let is_import = dialog.kind == DslDialogKind::Import;
        let mut flags = DialogFlags::default();

        // 横竖屏判定与底栏布局一致：高 > 宽即竖屏
        let screen = ctx.content_rect();
        let portrait = screen.height() > screen.width();

        if portrait {
            let sheet_h = screen.height() * 0.55;
            let sheet_rect = egui::Rect::from_min_size(
                egui::pos2(screen.left(), screen.bottom() - sheet_h),
                egui::vec2(screen.width(), sheet_h),
            );
            let frame = egui::Frame::new()
                .fill(ctx.global_style().visuals.panel_fill)
                .inner_margin(egui::Margin::symmetric(14, 10))
                .corner_radius(egui::CornerRadius {
                    nw: 16,
                    ne: 16,
                    sw: 0,
                    se: 0,
                })
                .shadow(egui::epaint::Shadow {
                    offset: [0, -4],
                    blur: 14,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(60),
                });

            // 单 Area：先画遮罩、再画面板。
            // 之前用「独立遮罩 Area + Window」两个顶层 Area，点击外部后层级会翻转，
            // 遮罩盖住面板导致"变灰且无法触控"；同一 Area 内绘制顺序稳定。
            egui::Area::new(egui::Id::new("dsl_sheet"))
                .order(egui::Order::Foreground)
                .fixed_pos(screen.min)
                .show(ctx, |ui| {
                    // 背景遮罩：吞掉弹层外的点击
                    let (bg_rect, _) =
                        ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
                    ui.painter()
                        .rect_filled(bg_rect, 0.0, egui::Color32::from_black_alpha(110));

                    // 面板：同一 Area 内、遮罩之后绘制（后添加的控件在交互上位于上层）
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(sheet_rect)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                        |ui| {
                            frame.show(ui, |ui| {
                                dsl_dialog_content(
                                    ui,
                                    dialog,
                                    is_import,
                                    sheet_h - 150.0,
                                    lang,
                                    &mut flags,
                                );
                            });
                        },
                    );
                });
        } else {
            let width = (screen.width() * 0.82).clamp(600.0, 960.0);
            let editor_h = (screen.height() * 0.5).clamp(240.0, 520.0);
            egui::Modal::new(egui::Id::new("dsl_dialog_modal")).show(ctx, |ui| {
                ui.set_width(width);
                dsl_dialog_content(ui, dialog, is_import, editor_h, lang, &mut flags);
            });
        }

        if flags.views_changed {
            self.store_active_view();
            let include = self.dsl_dialog.as_ref().is_some_and(|d| d.include_views);
            let text = self.doc.export_dsl(include);
            if let Some(dialog) = self.dsl_dialog.as_mut() {
                dialog.text = text;
                dialog.error = None;
                dialog.highlight = Default::default();
            }
        }
        if flags.copy {
            if let Some(dialog) = self.dsl_dialog.as_ref() {
                ctx.copy_text(dialog.text.clone());
            }
        }
        if flags.paste {
            crate::gmk3_app::clipboard::request_text(ctx);
        }
        if flags.confirm {
            if is_import {
                let text = self
                    .dsl_dialog
                    .as_ref()
                    .map(|d| d.text.clone())
                    .unwrap_or_default();
                match Document::from_dsl(&text) {
                    Ok(doc) => {
                        self.doc = doc;
                        self.history = DocumentHistory::default();
                        self.header_edit_before = None;
                        self.global_tab = None;
                        self.reset_code_page();
                        self.geometry_rename = None;
                        self.geometry_delete = None;
                        self.mobile_page_tab = MobilePageTab::Charts;
                        self.load_active_view();
                        self.reset_action_manager();
                        self.drag = None;
                        self.delete_confirm = None;
                        self.comment_edit = None;
                        self.literal_edit = None;
                        self.page_edit = None;
                        self.construction_details = None;
                        flags.close = true;
                    }
                    Err(diags) => {
                        if let Some(dialog) = self.dsl_dialog.as_mut() {
                            dialog.error = Some(diags);
                        }
                    }
                }
            } else {
                flags.close = true;
            }
        }
        if flags.close {
            self.dsl_dialog = None;
        }
    }

    /// 当前视图的画布属性（无选中几何对象时）。
    fn draw_canvas_properties(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;

        // ---- 视图信息 ----
        ui.label(Text::ViewSection.text(lang));
        if let Some(view) = self.doc.active_views().active_view() {
            let kind = match view.kind {
                ViewKind::Projective => Text::ViewProjective.text(lang),
                ViewKind::Compact => Text::ViewCompact.text(lang),
            };
            ui.label(egui::RichText::new(kind).strong());
        }
        ui.separator();

        // ---- 显示 ----
        ui.label(Text::SectionDisplay.text(lang));
        {
            let names: Vec<&str> = GridMode::ALL
                .iter()
                .map(|m| i18n::grid_mode(lang, *m))
                .collect();
            let width = ui.available_width().clamp(90.0, 200.0);
            if let Some(i) = crate::gmk3_app::components::select::M3Select::new(
                i18n::grid_mode(lang, self.plotter.grid_mode),
                names.as_slice(),
            )
            .width(width)
            .show(ui)
            {
                self.plotter.grid_mode = GridMode::ALL[i];
            }
        }
        crate::gmk3_app::components::checkbox::checkbox(
            ui,
            &mut self.plotter.show_axes,
            Text::ShowAxes.text(lang),
        );
        crate::gmk3_app::components::checkbox::checkbox(
            ui,
            &mut self.plotter.show_tick_labels,
            Text::ShowTickLabels.text(lang),
        );
        crate::gmk3_app::components::checkbox::checkbox(
            ui,
            &mut self.plotter.show_horizon,
            Text::ShowHorizon.text(lang),
        );
        if matches!(self.plotter.view(), ViewProjection::Compact(_)) {
            crate::gmk3_app::components::checkbox::checkbox(
                ui,
                &mut self.plotter.show_old_infinity,
                Text::ShowOldInfinity.text(lang),
            );
        }
        ui.separator();

        // ---- 交互 ----
        ui.label(Text::SectionInteraction.text(lang));
        crate::gmk3_app::components::checkbox::checkbox(
            ui,
            &mut self.swap_buttons,
            Text::SwapButtons.text(lang),
        );
        crate::gmk3_app::components::checkbox::checkbox(
            ui,
            &mut self.snap_to_grid,
            Text::SnapToGrid.text(lang),
        );
        ui.separator();

        let is_compact = matches!(self.plotter.view(), ViewProjection::Compact(_));
        if is_compact {
            let mut reset_orientation = false;
            if let ViewProjection::Compact(camera) = self.plotter.view_mut() {
                ui.label(Text::SectionInfo.text(lang));
                use crate::gmk3_app::components::drag_value::M3DragValue;
                ui.horizontal(|ui| {
                    ui.label(i18n::center_open(lang));
                    M3DragValue::new(&mut camera.center[0]).speed(0.01).show(ui);
                    ui.label(i18n::center_comma(lang));
                    M3DragValue::new(&mut camera.center[1]).speed(0.01).show(ui);
                    ui.label(i18n::center_close(lang));
                });
                ui.horizontal(|ui| {
                    ui.label(Text::ViewRadius.text(lang));
                    M3DragValue::new(&mut camera.radius)
                        .speed(0.05)
                        .range(1e-3..=1e6)
                        .show(ui);
                });
                let roll = camera.roll();
                let mut normal = camera.normal;
                let mut roll_value = roll;
                let mut normal_changed = false;
                let mut roll_changed = false;
                ui.horizontal(|ui| {
                    ui.label(Text::ViewNormal.text(lang));
                    normal_changed |= M3DragValue::new(&mut normal[0])
                        .speed(0.005)
                        .range(-2.0..=2.0)
                        .show(ui)
                        .changed();
                    normal_changed |= M3DragValue::new(&mut normal[1])
                        .speed(0.005)
                        .range(-2.0..=2.0)
                        .show(ui)
                        .changed();
                    normal_changed |= M3DragValue::new(&mut normal[2])
                        .speed(0.005)
                        .range(-2.0..=2.0)
                        .show(ui)
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label(Text::ViewRoll.text(lang));
                    roll_changed |= M3DragValue::new(&mut roll_value)
                        .speed(0.01)
                        .range(-std::f64::consts::PI..=std::f64::consts::PI)
                        .show(ui)
                        .changed();
                });
                if normal_changed {
                    camera.set_from_normal_and_roll(normal, roll);
                }
                if roll_changed {
                    camera.set_roll(roll_value);
                }
                use crate::gmk3_app::components::chips;
                if chips::tonal(ui, Text::ResetOrientation.text(lang)).clicked() {
                    reset_orientation = true;
                }
            }
            if reset_orientation {
                self.plotter.animate_compact_reset();
            }
        } else {
            let mut changed = false;
            let mut reset_view: Option<Mat3F64> = None;
            if let ViewProjection::Projective(camera) = self.plotter.view_mut() {
                ui.label(Text::ViewMatrix.text(lang));
                egui::Grid::new("proj_matrix_grid")
                    .spacing([6.0, 6.0])
                    .show(ui, |ui| {
                        for row in 0..3 {
                            for col in 0..3 {
                                let response =
                                    crate::gmk3_app::components::drag_value::M3DragValue::new(
                                        &mut camera.proj_matrix.m[row][col],
                                    )
                                    .speed(0.005)
                                    .range(-100.0..=100.0)
                                    .show(ui);
                                changed |= response.changed();
                            }
                            ui.end_row();
                        }
                    });
                ui.horizontal(|ui| {
                    use crate::gmk3_app::components::chips;
                    if chips::tonal(ui, Text::ResetTopView.text(lang)).clicked() {
                        reset_view = Some(Mat3F64::IDENTITY);
                    }
                    if chips::chip(ui, Text::FrontView.text(lang)).clicked() {
                        reset_view = Some(Mat3F64::FRONT_VIEW);
                    }
                    if chips::chip(ui, Text::SideView.text(lang)).clicked() {
                        reset_view = Some(Mat3F64::SIDE_VIEW);
                    }
                });
                ui.separator();
                ui.label(Text::SectionInfo.text(lang));
                use crate::gmk3_app::components::drag_value::M3DragValue;
                ui.horizontal(|ui| {
                    ui.label(i18n::center_open(lang));
                    M3DragValue::new(&mut camera.center[0]).speed(0.01).show(ui);
                    ui.label(i18n::center_comma(lang));
                    M3DragValue::new(&mut camera.center[1]).speed(0.01).show(ui);
                    ui.label(i18n::center_close(lang));
                });
                ui.horizontal(|ui| {
                    ui.label(Text::HalfHeight.text(lang));
                    M3DragValue::new(&mut camera.half_height)
                        .speed(0.05)
                        .show(ui);
                });
                ui.label(i18n::invertible(
                    lang,
                    camera.proj_matrix.inverse().is_some(),
                ));
            }
            if changed {
                self.plotter.cancel_proj_anim();
            }
            if let Some(target) = reset_view {
                self.plotter.animate_proj_matrix_to(target);
            }
        }

        if self.paused {
            ui.ctx().request_repaint();
        }
    }

    /// 4. 左侧：对象列表栏（与 `.gmk` 行一致的 telescope 序列）
    fn draw_object_list(&mut self, ui: &mut egui::Ui) {
        use crate::gmk3_app::telescope::{self, NAME_FONT_SIZE, TELESCOPE_HEIGHT};

        // 文档被替换 / 对象被删除后，清掉失效的实数编辑弹框。
        if self
            .literal_edit
            .as_ref()
            .is_some_and(|edit| self.doc.active_monkey().stmt_of(edit.head).is_none())
        {
            self.literal_edit = None;
        }

        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(Text::ObjectList.text(self.lang))
                .size(15.0)
                .strong(),
        );
        ui.add_space(4.0);

        let dark = ui.visuals().dark_mode;
        let lang = self.lang;
        let item_gap = 5.0;
        let arg_extra = 6.0;
        let avail_h = ui.available_height();

        let mut clicked: Option<ObjectId> = None;
        let mut menu_action: Option<NoteMenuAction> = None;
        let mut commit_note: Option<(NoteTarget, String)> = None;
        let mut literal_commit: Option<(ObjectId, u8, f64)> = None;

        // 只借用需要的字段：monkey 只读、comment_edit 可写，互不冲突。
        {
            let monkey = self.doc.active_monkey();
            let actions = &self.actions;
            let edit = &mut self.comment_edit;
            let literal_edit = &mut self.literal_edit;

            // 整体只做上下滚动；单行超出宽度时自动换行（`horizontal_wrapped`），
            // 避免嵌套横向滚动区抢走竖向拖动。
            egui::ScrollArea::vertical()
                .id_salt("object_list_scroll")
                .max_height(avail_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = item_gap;
                    let n = monkey.len();
                    let mut i = 0;
                    while i < n {
                        let head = monkey.stmts()[i].id;
                        if monkey.stmts()[i].out_index != 0 {
                            i += 1;
                            continue;
                        }
                        let outputs = monkey.group_of(head);
                        let stmt = &monkey.stmts()[i];
                        let notes = stmt.notes.as_deref();
                        let above = notes.and_then(|n| n.above.as_deref());
                        let inline = notes.and_then(|n| n.inline.as_deref());
                        let has_above = above.is_some();
                        let has_inline = inline.is_some();
                        let above_shown = above.is_some()
                            || edit.as_ref().is_some_and(|e| {
                                e.surface == NoteSurface::Objects
                                    && e.target == NoteTarget::Above(head)
                            });
                        let method_name = stmt.method.def().alias(lang);
                        let args = stmt.args.clone();

                        // 构造行上方的独立注释。
                        draw_note_area(
                            ui,
                            NoteSurface::Objects,
                            NoteTarget::Above(head),
                            above,
                            edit,
                            &mut commit_note,
                            dark,
                            lang,
                            None,
                        );
                        if above_shown {
                            dashed_separator(ui);
                        }

                        ui.horizontal_wrapped(|ui| {
                            for oid in &outputs {
                                let spec = Self::telescope_spec(monkey, actions, lang, *oid, dark);
                                let resp = telescope::telescope(ui, &spec);
                                if resp.clicked() {
                                    clicked = Some(*oid);
                                }
                            }
                            let label_color = ui.visuals().text_color();
                            let method_color =
                                crate::gmk3_app::components::colors::method_name_color(dark);
                            let colon = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(":")
                                        .color(label_color)
                                        .size(NAME_FONT_SIZE),
                                )
                                .sense(Sense::click()),
                            );
                            note_context_menu(
                                &colon,
                                head,
                                has_above,
                                has_inline,
                                lang,
                                &mut menu_action,
                            );
                            let method = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(method_name)
                                        .color(method_color)
                                        .size(NAME_FONT_SIZE),
                                )
                                .sense(Sense::click()),
                            );
                            note_context_menu(
                                &method,
                                head,
                                has_above,
                                has_inline,
                                lang,
                                &mut menu_action,
                            );
                            ui.add_space(arg_extra);
                            for (slot, arg) in args.iter().enumerate() {
                                match arg {
                                    Arg::Id(aid) => {
                                        let spec =
                                            Self::telescope_spec(monkey, actions, lang, *aid, dark);
                                        let resp = telescope::telescope(ui, &spec);
                                        if resp.clicked() {
                                            clicked = Some(*aid);
                                        }
                                    }
                                    Arg::Lit(x) => {
                                        let resp = value_field::literal_chip(ui, *x, dark, lang);
                                        if resp.clicked() {
                                            *literal_edit = Some(LiteralEdit {
                                                head,
                                                slot: slot as u8,
                                                text: value_field::format_literal(*x),
                                                request_focus: true,
                                            });
                                        }
                                        let matches = literal_edit.as_ref().is_some_and(|e| {
                                            e.head == head && e.slot == slot as u8
                                        });
                                        if matches {
                                            let mut open = true;
                                            let mut close = false;
                                            let mut close_requested = false;
                                            let mut commit: Option<f64> = None;
                                            if let Some(edit) = literal_edit.as_mut() {
                                                egui::Popup::from_response(&resp)
                                                    .close_behavior(
                                                        egui::PopupCloseBehavior::CloseOnClickOutside,
                                                    )
                                                    .open_bool(&mut open)
                                                    .show(|ui| {
                                                        ui.set_min_width(132.0);
                                                        let response = ui.add(
                                                            egui::TextEdit::singleline(
                                                                &mut edit.text,
                                                            )
                                                            .desired_width(104.0),
                                                        );
                                                        if edit.request_focus {
                                                            response.request_focus();
                                                            edit.request_focus = false;
                                                        }
                                                        let enter = ui.input(|i| {
                                                            i.key_pressed(egui::Key::Enter)
                                                        });
                                                        let esc = ui.input(|i| {
                                                            i.key_pressed(egui::Key::Escape)
                                                        });
                                                        let mut ok = enter;
                                                        let mut cancel = esc;
                                                        if ui
                                                            .button(Text::Confirm.text(lang))
                                                            .clicked()
                                                        {
                                                            ok = true;
                                                        }
                                                        if ui
                                                            .button(Text::Cancel.text(lang))
                                                            .clicked()
                                                        {
                                                            cancel = true;
                                                        }
                                                        if ok {
                                                            match value_field::parse_literal(
                                                                &edit.text,
                                                            ) {
                                                                Some(value) => {
                                                                    commit = Some(value)
                                                                }
                                                                None => {
                                                                    ui.colored_label(
                                                                        ui.visuals()
                                                                            .error_fg_color,
                                                                        Text::ActValueInvalid
                                                                            .text(lang),
                                                                    );
                                                                }
                                                            }
                                                        }
                                                        if cancel {
                                                            close_requested = true;
                                                        }
                                                    });
                                                if close_requested || commit.is_some() {
                                                    open = false;
                                                }
                                            }
                                            if let Some(value) = commit {
                                                literal_commit = Some((head, slot as u8, value));
                                            }
                                            if !open {
                                                close = true;
                                            }
                                            if close {
                                                *literal_edit = None;
                                            }
                                        }
                                    }
                                }
                            }
                            // 行尾留一小块可右键区域，覆盖方法名之外的行内空白。
                            let (_, tail) = ui.allocate_exact_size(
                                egui::vec2(10.0, TELESCOPE_HEIGHT),
                                Sense::click(),
                            );
                            note_context_menu(
                                &tail,
                                head,
                                has_above,
                                has_inline,
                                lang,
                                &mut menu_action,
                            );
                        });

                        // 行末注释：无论宽度是否足够，都强制换到下一行。
                        draw_note_area(
                            ui,
                            NoteSurface::Objects,
                            NoteTarget::Inline(head),
                            inline,
                            edit,
                            &mut commit_note,
                            dark,
                            lang,
                            None,
                        );

                        ui.separator();
                        i += outputs.len();
                    }

                    // 文档末尾注释。
                    draw_note_area(
                        ui,
                        NoteSurface::Objects,
                        NoteTarget::Tail,
                        monkey.tail_note(),
                        edit,
                        &mut commit_note,
                        dark,
                        lang,
                        None,
                    );
                });
        }

        // 实数编辑在只读借用结束后统一写入 IR（不改变几何选中）。
        if let Some((head, slot, value)) = literal_commit {
            let before = self.doc.clone();
            if let Some(stmt) = self.doc.active_monkey().stmt_of(head) {
                let mut args = stmt.args.clone();
                if let Some(arg) = args.get_mut(slot as usize) {
                    *arg = Arg::Lit(value);
                }
                let _ = self.doc.active_monkey_mut().set_args(head, args);
            }
            self.record_document_edit(before, "修改参数");
        }

        // 注释提交在只读借用结束后统一写入 IR。
        if let Some((target, text)) = commit_note {
            let before = self.doc.clone();
            self.apply_note(target, &text);
            self.record_document_edit(before, "编辑注释");
        }

        if let Some(action) = menu_action {
            // 右键菜单操作前，先提交可能仍在编辑的注释。
            self.flush_comment_edit();
            match action {
                NoteMenuAction::AddAbove(head) => {
                    self.comment_edit = Some(CommentEdit {
                        surface: NoteSurface::Objects,
                        target: NoteTarget::Above(head),
                        buffer: String::new(),
                        request_focus: true,
                    });
                }
                NoteMenuAction::AddInline(head) => {
                    self.comment_edit = Some(CommentEdit {
                        surface: NoteSurface::Objects,
                        target: NoteTarget::Inline(head),
                        buffer: String::new(),
                        request_focus: true,
                    });
                }
                NoteMenuAction::Details(head) => {
                    self.construction_details = Some(head);
                }
            }
        }

        if let Some(id) = clicked {
            if self.actions.is_busy() {
                let _ = self.actions.pick_object(self.doc.active_monkey_mut(), id);
                self.finish_construction_if_done();
            } else {
                self.actions.select(id);
            }
        }
    }

    fn apply_note(&mut self, target: NoteTarget, text: &str) {
        match target {
            NoteTarget::Above(id) => {
                self.doc
                    .active_monkey_mut()
                    .set_note(id, NoteSlot::Above, text)
            }
            NoteTarget::Inline(id) => {
                self.doc
                    .active_monkey_mut()
                    .set_note(id, NoteSlot::Inline, text)
            }
            NoteTarget::Tail => self.doc.active_monkey_mut().set_tail_note(text),
        }
    }

    /// 提交并关闭当前注释编辑（Esc 第一下 / 外部逻辑需要）。
    fn flush_comment_edit(&mut self) {
        if let Some(edit) = self.comment_edit.take() {
            let before = self.doc.clone();
            self.apply_note(edit.target, &edit.buffer);
            self.record_document_edit(before, "编辑注释");
        }
    }

    /// 生成某对象的 telescope 内容（名字 / 类型 / 解算值 / 配色 / 选中态）。
    /// 内置常量无绘图属性，用 `Atom` 配色。
    fn telescope_spec<'a>(
        monkey: &'a Monkey,
        actions: &ActionManager,
        lang: Lang,
        id: ObjectId,
        dark: bool,
    ) -> crate::gmk3_app::telescope::TelescopeSpec<'a> {
        let kind = monkey.kind_of(id).unwrap_or(GeoKind::Dot);
        let view = actions.list_view_state();
        let style = monkey.style_of(id);
        crate::gmk3_app::telescope::TelescopeSpec {
            name: monkey.name_of(id),
            kind,
            object: monkey.value_of(id),
            palette: style.map_or(Palette::Atom, |s| s.color),
            dark,
            lang,
            selected: view.is_highlighted(id),
            dimmed: view.emphasis(id, kind) == Emphasis::Dimmed,
            visible: style.is_none_or(|s| s.visible),
        }
    }

    // ------------------------------------------------------------------
    // 全局快捷键
    // ------------------------------------------------------------------

    /// Del / Shift+V,D,L,C,R / Shift+方向键 / Esc。
    ///
    /// 只用 Shift（不用 Alt），避免浏览器把 Alt+D / Alt+← 之类当成地址栏或前进后退。
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        // 删除确认框：Enter / Del / Backspace 确认，Esc 取消。
        if self.delete_confirm.is_some() {
            let (enter, del, esc) = ctx.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                )
            });
            match delete_shortcut(true, self.actions.selected(), enter, del, esc) {
                DeleteShortcut::Confirm => self.confirm_delete(),
                DeleteShortcut::Cancel => self.delete_confirm = None,
                _ => {}
            }
            return;
        }

        // 示例选择弹窗：Esc 关闭，其余快捷键不生效。
        if self.examples_picker {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.examples_picker = false;
            }
            return;
        }

        // 注释编辑中：Esc 第一下只提交并退出编辑，不取消对象选中。
        if self.comment_edit.is_some() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.flush_comment_edit();
            }
            return;
        }

        // 文本输入 / DSL 对话框：不要抢键盘。
        if self.dsl_dialog.is_some() || ctx.egui_wants_keyboard_input() {
            return;
        }

        let (undo, redo) = ctx.input_mut(|i| {
            let command = if cfg!(target_os = "macos") {
                egui::Modifiers::COMMAND
            } else {
                egui::Modifiers::CTRL
            };
            let undo = i.consume_key(command, egui::Key::Z);
            let redo = i.consume_key(command, egui::Key::Y)
                || i.consume_key(command | egui::Modifiers::SHIFT, egui::Key::Z);
            (undo, redo)
        });
        if undo {
            self.undo_document();
            return;
        }
        if redo {
            self.redo_document();
            return;
        }

        // 全局标签页：画布快捷键全部隔离；Esc 返回上一个图表画布。
        if self.page_mode() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.leave_global_tab();
            }
            return;
        }

        let busy = self.actions.is_busy();
        let (del, esc, back) = ctx.input_mut(|i| {
            (
                !busy
                    && (i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                busy && i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
            )
        });

        // Del：打开删除确认（构造中不处理）。
        if let DeleteShortcut::Open(id) =
            delete_shortcut(false, self.actions.selected(), false, del, esc)
        {
            self.delete_confirm = Some(id);
            return;
        }

        if busy {
            // 构造中：Esc 取消，Backspace 退回最后一个已填对象槽。
            if esc {
                self.cancel_construction();
            } else if back {
                self.actions.step_back(self.doc.active_monkey_mut());
            }
            return;
        }

        // Shift 组合键
        let (v, d, l, c, r, up, down, left, right) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::V),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::D),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::L),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::C),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::R),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowLeft),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowRight),
            )
        });

        if let Some(id) = self.actions.selected() {
            if v || d || l {
                self.toggle_selected_style(id, v, d, l);
            }
        } else {
            if c {
                match self.plotter.view_mut() {
                    ViewProjection::Projective(cam) => cam.center = [0.0, 0.0],
                    ViewProjection::Compact(cam) => cam.center = [0.0, 0.0],
                }
            }
            if r || down {
                match self.plotter.view() {
                    ViewProjection::Projective(_) => {
                        self.plotter.animate_proj_matrix_to(Mat3F64::IDENTITY);
                    }
                    ViewProjection::Compact(_) => self.plotter.animate_compact_reset(),
                }
            }
            if matches!(self.plotter.view(), ViewProjection::Projective(_)) {
                if up {
                    self.plotter.animate_proj_matrix_to(Mat3F64::FRONT_VIEW);
                }
                if right {
                    self.plotter.animate_proj_matrix_to(Mat3F64::SIDE_VIEW);
                }
                if left {
                    self.plotter
                        .animate_proj_matrix_to(Mat3F64::SIDE_VIEW_MIRROR);
                }
            }
        }

        // Esc：空闲清空选中。
        if esc {
            self.actions.select_none();
        }
    }

    /// Shift+V / Shift+D / Shift+L 的样式开关。
    fn toggle_selected_style(&mut self, id: ObjectId, visible: bool, draggable: bool, label: bool) {
        let Some(style) = self.doc.active_monkey().style_of(id).copied() else {
            return;
        };
        let before = self.doc.clone();
        let mut s = style;
        if visible {
            s.visible = !s.visible;
        }
        if label {
            s.label_visible = !s.label_visible;
        }
        if draggable
            && matches!(
                self.doc.active_monkey().kind_of(id),
                Some(GeoKind::Dot | GeoKind::Ddot | GeoKind::Qdot | GeoKind::Tdot)
            )
        {
            s.draggable = Some(!s.draggable.unwrap_or(true));
        }
        if s != style {
            let _ = self.doc.active_monkey_mut().set_style(id, s);
            self.record_document_edit(before, "修改样式");
        }
    }

    /// Shift+滚轮：调整对象绘制粗细（与滑块同上下限）。
    fn adjust_width_scroll(&mut self, id: ObjectId, delta: f32) {
        let Some(style) = self.doc.active_monkey().style_of(id).copied() else {
            return;
        };
        let before = self.doc.clone();
        let mut s = style;
        s.width = (s.width + delta * 0.002).clamp(OBJECT_WIDTH_MIN, OBJECT_WIDTH_MAX);
        if (s.width - style.width).abs() > f32::EPSILON {
            let _ = self.doc.active_monkey_mut().set_style(id, s);
            self.record_document_gesture(before, "调整粗细", id.0);
        }
    }

    /// 执行删除（弹窗按钮与键盘共用）。
    fn confirm_delete(&mut self) {
        let Some(id) = self.delete_confirm.take() else {
            return;
        };
        let before = self.doc.clone();
        let _ = self.doc.active_monkey_mut().remove(id);
        self.record_document_edit(before, "删除对象");
        self.reset_action_manager();
        self.literal_edit = None;
        self.drag = None;
    }

    // ------------------------------------------------------------------
    // 构造交互：画布点击 → 点 / 对象 / 字面量
    // ------------------------------------------------------------------

    /// 构造中处理一次画布点击。
    fn handle_construction_click(
        &mut self,
        ndc: [f64; 2],
        viewport_pt: [f32; 2],
        viewport_px: [f32; 2],
    ) {
        let aspect = f64::from(viewport_px[0]) / f64::from(viewport_px[1]);
        let _ = crate::gmk3_app::actions::point::handle_click(
            &mut self.actions,
            self.doc.active_monkey_mut(),
            &self.plotter,
            ndc,
            aspect,
            viewport_pt,
            viewport_px,
            self.snap_to_grid,
        );
        self.finish_construction_if_done();
    }

    // ------------------------------------------------------------------
    // 竖屏专属：下方窄条选择栏 + 向上展开的动画覆盖面板
    // ------------------------------------------------------------------

    fn draw_mobile_bottom_md3_bar(&mut self, ui: &mut egui::Ui) {
        let accent = crate::gmk3_app::components::ACCENT;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let tab_w = (ui.available_width() / 4.0).max(1.0);
            let tab_h = 56.0; // 适配“上胶囊图标 + 下文字标签”的高度

            for tab in MobileTab::ALL {
                let label = tab.label(self.lang);
                let is_active = self.mobile_active_tab == Some(tab);
                let (rect, resp) = ui.allocate_exact_size(vec2(tab_w, tab_h), Sense::click());

                if ui.is_rect_visible(rect) {
                    // 1. 胶囊指示器与内容配色
                    let (pill_bg, content_color) = if is_active {
                        (accent.gamma_multiply(0.20), accent)
                    } else if resp.hovered() {
                        (
                            ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.5),
                            ui.visuals().strong_text_color(),
                        )
                    } else {
                        (Color32::TRANSPARENT, ui.visuals().text_color())
                    };

                    // 2. 绘制上方圆角胶囊背景
                    let pill_size = vec2((tab_w - 16.0).clamp(36.0, 56.0), 28.0);
                    let pill_center = rect.center_top() + vec2(0.0, 19.0);
                    let pill_rect = egui::Rect::from_center_size(pill_center, pill_size);

                    if pill_bg != Color32::TRANSPARENT {
                        ui.painter()
                            .rect_filled(pill_rect, CornerRadius::same(14), pill_bg);
                    }

                    // 3. 调用矢量图标绘制函数（替代原来的文字图标）
                    draw_tab_icon(ui.painter(), pill_center, tab, content_color);

                    // 4. 在胶囊下方绘制导航文字
                    let text_pos = rect.center_bottom() - vec2(0.0, 10.0);
                    ui.painter().text(
                        text_pos,
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional(11.5),
                        content_color,
                    );
                }

                // 5. 点击展开/再次点击收起逻辑
                if resp.clicked() {
                    // 关闭 / 切换 sheet 前，先把代码页的未应用修改落盘。
                    self.apply_code_if_dirty();
                    if self.mobile_active_tab == Some(tab) {
                        self.mobile_active_tab = None;
                    } else {
                        if self.mobile_active_tab.is_some() {
                            self.mobile_switch_anim = 0.0;
                        }
                        self.mobile_active_tab = Some(tab);
                        self.mobile_last_tab = Some(tab);
                    }
                }
            }
        });
    }

    fn compute_mobile_sheet_geometry(
        &mut self,
        ctx: &egui::Context,
        screen_rect: egui::Rect,
        top_bar_bottom: f32,
        bottom_bar_top: f32,
    ) -> Option<(egui::Rect, f32, f32, f32, f32)> {
        let open_t = ctx.animate_bool_with_time(
            egui::Id::unique("mobile_sheet_open"),
            self.mobile_active_tab.is_some(),
            0.20,
        );

        if self.mobile_switch_anim < 1.0 {
            let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.05);
            self.mobile_switch_anim = (self.mobile_switch_anim + dt / 0.14).min(1.0);
            ctx.request_repaint();
        }

        if open_t <= 0.001 && self.mobile_active_tab.is_none() {
            self.mobile_last_tab = None;
            return None;
        }

        let ease = open_t * open_t * (3.0 - 2.0 * open_t);
        let max_h = (bottom_bar_top - top_bar_bottom - 12.0).max(96.0);
        let min_h = 96.0_f32.min(max_h);
        let target_h = (self.mobile_sheet_ratio * screen_rect.height()).clamp(min_h, max_h);
        let cur_h = (target_h * ease).max(1.0);

        let rect = egui::Rect::from_min_size(
            pos2(screen_rect.left(), bottom_bar_top - cur_h),
            vec2(screen_rect.width(), cur_h),
        );
        Some((rect, ease, target_h, min_h, max_h))
    }

    fn draw_mobile_sheet(
        &mut self,
        ctx: &egui::Context,
        screen_rect: egui::Rect,
        geom: (egui::Rect, f32, f32, f32, f32),
    ) {
        let Some(tab) = self.mobile_last_tab else {
            return;
        };
        let (rect, ease, target_h, min_h, max_h) = geom;

        egui::Area::new(egui::Id::unique("mobile_bottom_sheet"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(rect);
                ui.set_opacity(ease);

                let border_color = ui.visuals().widgets.noninteractive.bg_stroke.color;
                let frame = egui::Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .corner_radius(CornerRadius {
                        nw: 14,
                        ne: 14,
                        sw: 0,
                        se: 0,
                    })
                    .stroke(Stroke::new(1.0, border_color))
                    .inner_margin(egui::Margin::symmetric(12, 6));

                frame.show(ui, |ui| {
                    let inner_w = (rect.width() - 24.0).max(0.0);
                    let inner_h = (rect.height() - 12.0).max(0.0);
                    ui.set_min_size(vec2(inner_w, inner_h));
                    ui.set_max_size(vec2(inner_w, inner_h));

                    // 上边缘拖拽调节高度把手
                    let (handle_rect, handle_resp) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::drag());

                    if handle_resp.hovered() || handle_resp.dragged() {
                        ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
                    }
                    if handle_resp.dragged() {
                        let new_h = (target_h - handle_resp.drag_delta().y).clamp(min_h, max_h);
                        self.mobile_sheet_ratio =
                            (new_h / screen_rect.height().max(1.0)).clamp(0.10, 0.90);
                    }

                    if ui.is_rect_visible(handle_rect) {
                        let pill_color = if handle_resp.dragged() || handle_resp.hovered() {
                            ui.visuals().strong_text_color().gamma_multiply(0.75)
                        } else {
                            ui.visuals().text_color().gamma_multiply(0.35)
                        };
                        let pill =
                            egui::Rect::from_center_size(handle_rect.center(), vec2(38.0, 4.0));
                        ui.painter()
                            .rect_filled(pill, CornerRadius::same(2), pill_color);
                    }

                    ui.separator();

                    // 构造中的待定条：留在 sheet 顶部，下面的 UI 下移。
                    // 对象列 / 属性栏也显示，方便用户去列表里继续选参数。
                    if self.actions.is_busy() && tab != MobileTab::Pages {
                        let cancel = crate::gmk3_app::actions::render::pending_bar(
                            ui,
                            &mut self.actions,
                            self.doc.active_monkey_mut(),
                            self.lang,
                        );
                        if cancel {
                            self.cancel_construction();
                        } else {
                            self.finish_construction_if_done();
                        }
                        ui.separator();
                    }

                    // 切换栏目时的轻微淡入上浮过渡
                    let sw = self.mobile_switch_anim;
                    let sw_ease = 1.0 - (1.0 - sw).powi(3);
                    ui.set_opacity(ease * sw_ease);
                    let y_shift = (1.0 - sw_ease) * 10.0;
                    if y_shift > 0.01 {
                        ui.add_space(y_shift);
                    }

                    // 对象列表 / 属性栏自带纵向滚动；其余栏目套一层纵向滚动
                    match tab {
                        MobileTab::Objects => self.draw_object_list(ui),
                        MobileTab::Properties => self.draw_properties_panel(ui),
                        other => {
                            let avail_h = ui.available_height().max(0.0);
                            egui::ScrollArea::vertical()
                                .max_height(avail_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| match other {
                                    MobileTab::Act => {
                                        if let Some(action) =
                                            crate::gmk3_app::actions::render::mobile_actions(
                                                ui,
                                                &self.actions,
                                                self.doc.active_monkey(),
                                                self.lang,
                                            )
                                        {
                                            if self.actions.is_busy() {
                                                self.cancel_construction();
                                            } else {
                                                self.arm_construction(action);
                                            }
                                        }
                                    }
                                    MobileTab::Pages => self.draw_pages_panel(ui),
                                    _ => {}
                                });
                        }
                    }
                });
            });
    }

    /// 构造等待点时，在鼠标位置画点预览虚影。
    ///
    /// 与点击解析共用 `point::preview`，因此“看到的”就是“点下去会得到的”。
    #[allow(clippy::too_many_arguments)]
    fn draw_point_preview(
        &self,
        ui: &mut egui::Ui,
        canvas_rect: egui::Rect,
        aspect: f64,
        viewport_pt: [f32; 2],
        viewport_px: [f32; 2],
        pointer_blocked: bool,
    ) {
        let awaiting = self.actions.awaiting();
        if !matches!(
            awaiting,
            crate::gmk3_app::actions::Awaiting::Point
                | crate::gmk3_app::actions::Awaiting::Ref(GeoKind::Dot)
        ) {
            return;
        }
        if pointer_blocked {
            return;
        }
        let Some(pos) = ui.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        if !canvas_rect.contains(pos) {
            return;
        }
        let ndc = [
            ((pos.x - canvas_rect.center().x) / (0.5 * canvas_rect.width())) as f64,
            (-(pos.y - canvas_rect.center().y) / (0.5 * canvas_rect.height())) as f64,
        ];
        let Some(preview) = crate::gmk3_app::actions::point::preview(
            self.doc.active_monkey(),
            &self.plotter,
            ndc,
            aspect,
            viewport_pt,
            viewport_px,
            self.snap_to_grid,
        ) else {
            return;
        };
        let Some(screen) = dot_to_canvas_pos(&self.plotter, canvas_rect, aspect, &preview.dot)
        else {
            return;
        };

        let accent = crate::gmk3_app::components::ACCENT;
        let weak = ui.visuals().weak_text_color();
        let painter = ui.painter_at(canvas_rect);

        // 吸附到对象 / 网格时，从鼠标到实际落点画一条很淡的引导线。
        if preview.kind != crate::gmk3_app::actions::point::PointPreviewKind::Free {
            let delta = screen - pos;
            if delta.length() > 3.0 {
                painter.line_segment([pos, screen], Stroke::new(0.8, accent.gamma_multiply(0.30)));
            }
        }

        use crate::gmk3_app::actions::point::PointPreviewKind;
        match preview.kind {
            PointPreviewKind::Existing => {
                painter.circle_stroke(screen, 10.0, Stroke::new(1.6, accent));
            }
            PointPreviewKind::OnLine | PointPreviewKind::OnConic => {
                painter.circle_filled(screen, 4.0, accent);
                painter.circle_stroke(screen, 8.0, Stroke::new(1.2, accent.gamma_multiply(0.55)));
            }
            PointPreviewKind::FreeGrid => {
                let rect = egui::Rect::from_center_size(screen, vec2(9.0, 9.0));
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(1),
                    Stroke::new(1.4, accent),
                    egui::StrokeKind::Inside,
                );
                painter.line_segment(
                    [screen + vec2(-7.0, 0.0), screen + vec2(7.0, 0.0)],
                    Stroke::new(1.0, accent.gamma_multiply(0.65)),
                );
                painter.line_segment(
                    [screen + vec2(0.0, -7.0), screen + vec2(0.0, 7.0)],
                    Stroke::new(1.0, accent.gamma_multiply(0.65)),
                );
            }
            PointPreviewKind::Free => {
                painter.circle_stroke(screen, 4.5, Stroke::new(1.2, weak));
            }
        }
    }

    /// 5. 中间画布区域（桌面端保留 16px 边距；竖屏无空隙贴合边缘）
    fn draw_canvas(
        &mut self,
        ui: &mut egui::Ui,
        is_portrait: bool,
        blocking_rect: Option<egui::Rect>,
    ) {
        let canvas_rect = if is_portrait {
            ui.max_rect()
        } else {
            ui.available_rect_before_wrap().shrink(16.0)
        };
        if canvas_rect.width() <= 2.0 || canvas_rect.height() <= 2.0 {
            return;
        }

        let response = ui.allocate_rect(canvas_rect, egui::Sense::click_and_drag());

        let aspect = (canvas_rect.width() / canvas_rect.height()) as f64;
        let pos_to_ndc = |pos: egui::Pos2| -> [f64; 2] {
            let fx = ((pos.x - canvas_rect.center().x) / (0.5 * canvas_rect.width())) as f64;
            let fy = (-(pos.y - canvas_rect.center().y) / (0.5 * canvas_rect.height())) as f64;
            [fx, fy]
        };

        let pointer_blocked = blocking_rect
            .is_some_and(|r| ui.input(|i| i.pointer.latest_pos().is_some_and(|p| r.contains(p))));

        let ppp = ui.ctx().pixels_per_point();
        let viewport_px = [canvas_rect.width() * ppp, canvas_rect.height() * ppp];
        // 命中检测用逻辑尺寸（pt），与屏幕像素密度无关
        let viewport_pt = [canvas_rect.width(), canvas_rect.height()];

        // 1. 移动端多指手势（双指捏合缩放 + 双指拖动平移）
        let multi_touch = ui.input(|i| i.multi_touch());
        let multi_touch_active = match multi_touch {
            Some(mt)
                if mt.num_touches >= 2
                    && !blocking_rect
                        .is_some_and(|r| r.contains(mt.start_pos) || r.contains(mt.center_pos))
                    && (canvas_rect.contains(mt.start_pos)
                        || canvas_rect.contains(mt.center_pos)
                        || response.dragged()) =>
            {
                let dx_ndc = (mt.translation_delta.x / (0.5 * canvas_rect.width())) as f64;
                let dy_ndc = (-mt.translation_delta.y / (0.5 * canvas_rect.height())) as f64;
                if dx_ndc.abs() > 0.0 || dy_ndc.abs() > 0.0 {
                    self.plotter
                        .view_mut()
                        .pan_by_ndc_delta(dx_ndc, dy_ndc, aspect);
                }

                let zoom = mt.zoom_delta as f64;
                if zoom.is_finite() && zoom > 0.0 && (zoom - 1.0).abs() > 1e-5 {
                    let focus_ndc = pos_to_ndc(mt.center_pos);
                    self.plotter
                        .view_mut()
                        .zoom_by_at_ndc(zoom, focus_ndc, aspect);
                }
                true
            }
            _ => false,
        };

        // 2. 点击选中 / 拖拽对象（在视角操作之前处理；拖拽点时屏蔽平移/倾斜）
        if !multi_touch_active && !pointer_blocked {
            if response.clicked_by(egui::PointerButton::Primary) {
                if let Some(ndc) = response.interact_pointer_pos().map(pos_to_ndc) {
                    if self.actions.is_busy() {
                        self.handle_construction_click(ndc, viewport_pt, viewport_px);
                    } else {
                        match self
                            .doc
                            .active_monkey()
                            .pick(&self.plotter, viewport_pt, ndc)
                        {
                            Some(id) => self.actions.select(id),
                            None => self.actions.select_none(),
                        }
                    }
                }
            }
            if response.drag_started_by(egui::PointerButton::Primary) && !self.actions.is_busy() {
                if let Some(ndc) = response.interact_pointer_pos().map(pos_to_ndc) {
                    let _ = self.try_start_drag(ndc, viewport_pt);
                }
            }
            if self.drag.is_some() && response.dragged_by(egui::PointerButton::Primary) {
                if let Some(pos) = response.interact_pointer_pos() {
                    let ndc = pos_to_ndc(pos);
                    self.update_drag(ndc, viewport_px);
                }
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                if let Some(drag) = self.drag.take() {
                    self.record_document_edit(drag.before, "移动点");
                }
            }
        }

        // 3. 双击倾斜键：视角矩阵插值动画复位（回到仿射视角）
        //    交换左右键后为左键双击；触屏时 egui 把触摸映射为主键，
        //    因此交换后触屏双击（双点）即复位。
        let (pan_btn, tilt_btn) = if self.swap_buttons {
            (egui::PointerButton::Secondary, egui::PointerButton::Primary)
        } else {
            (egui::PointerButton::Primary, egui::PointerButton::Secondary)
        };
        if !multi_touch_active && !pointer_blocked && response.double_clicked_by(tilt_btn) {
            match self.plotter.view() {
                ViewProjection::Projective(_) => {
                    self.plotter.animate_proj_matrix_to(Mat3F64::IDENTITY);
                }
                ViewProjection::Compact(_) => self.plotter.animate_compact_reset(),
            }
        }
        // 4. 拖动倾斜键：转动射影视角（直接更新 proj_matrix，并取消进行中的动画）
        else if !multi_touch_active
            && !pointer_blocked
            && self.drag.is_none()
            && response.dragged_by(tilt_btn)
        {
            self.plotter.cancel_proj_anim();
            let delta = response.drag_delta();
            let dx_ndc = (2.6 * delta.x / (0.5 * canvas_rect.width())) as f64;
            let dy_ndc = (2.6 * (-delta.y) / (0.5 * canvas_rect.height())) as f64;
            match self.plotter.view_mut() {
                ViewProjection::Projective(cam) => cam.tilt_by_ndc_delta(dx_ndc, dy_ndc, aspect),
                ViewProjection::Compact(cam) => {
                    // 屏幕拖动方向与半球法向的轨道旋转方向相反，视觉上才“跟着手走”。
                    cam.rotate_trackball_by_ndc_delta(-dx_ndc * 0.2, -dy_ndc * 0.2, aspect)
                }
            }
        }
        // 5. 拖动平移键 / 中键：平移画布（屏蔽双指期间及刚抬起一指的过渡帧）
        else if !multi_touch_active
            && !self.was_multi_touch
            && !pointer_blocked
            && self.drag.is_none()
            && (response.dragged_by(pan_btn) || response.dragged_by(egui::PointerButton::Middle))
        {
            let delta = response.drag_delta();
            let dx_ndc = (delta.x / (0.5 * canvas_rect.width())) as f64;
            let dy_ndc = (-delta.y / (0.5 * canvas_rect.height())) as f64;
            self.plotter
                .view_mut()
                .pan_by_ndc_delta(dx_ndc, dy_ndc, aspect);
        }

        self.was_multi_touch = multi_touch_active;

        // 6. 桌面端滚轮 / 笔记本触控板缩放（以光标为中心）
        if !multi_touch_active && !pointer_blocked && response.hovered() {
            let (scroll, pinch_zoom, hover_pos, shift) = ui.input(|i| {
                (
                    i.smooth_scroll_delta,
                    i.zoom_delta(),
                    i.pointer.hover_pos(),
                    i.modifiers.shift,
                )
            });
            let scroll_y = scroll.y;
            // 部分平台 Shift+滚轮会把纵向增量换成横向，取绝对值大的分量。
            let shift_scroll = if scroll.x.abs() > scroll.y.abs() {
                scroll.x
            } else {
                scroll.y
            };
            let focus_ndc = hover_pos.map(pos_to_ndc).unwrap_or([0.0, 0.0]);
            let shortcuts_enabled = !self.actions.is_busy()
                && self.dsl_dialog.is_none()
                && self.delete_confirm.is_none();

            if shift && shortcuts_enabled && shift_scroll.abs() > 0.0 {
                // Shift+滚轮：选中对象调粗细；选中画布绕鼠标旋转。
                if let Some(id) = self.actions.selected() {
                    self.adjust_width_scroll(id, shift_scroll);
                } else {
                    self.plotter.cancel_proj_anim();
                    match self.plotter.view_mut() {
                        ViewProjection::Projective(cam) => {
                            cam.rotate_by_ndc(shift_scroll as f64 * 0.002, focus_ndc, aspect)
                        }
                        ViewProjection::Compact(cam) => {
                            cam.rotate_disk(shift_scroll as f64 * 0.002)
                        }
                    }
                }
            } else if scroll_y.abs() > 0.0 {
                self.plotter.view_mut().zoom_by_at_ndc(
                    (scroll_y as f64 * 0.002).exp(),
                    focus_ndc,
                    aspect,
                );
            } else if pinch_zoom > 0.0 && (pinch_zoom - 1.0).abs() > 1e-5 {
                self.plotter
                    .view_mut()
                    .zoom_by_at_ndc(pinch_zoom as f64, focus_ndc, aspect);
            }
        }

        // 每帧全量解算已提前到 `ui()` 开头；但拖动 / 编辑会在本帧内清空解算缓存
        // （`set_args` 使缓存失效），故绘制前必须再解算一次，否则拖动帧会整屏消失。
        let dark = ui.visuals().dark_mode;
        // 底图配色（背景 / 网格 / 坐标轴 / 标签）跟随主题家族与亮暗
        self.plotter.set_colors(self.theme.canvas_colors());
        let t = self.time_sec;
        let view = self.actions.view_state();
        let monkey = self.doc.active_monkey_mut();
        #[cfg(target_os = "android")]
        let solve_start = Instant::now();
        self.plotter.update(t, |p| {
            monkey.solve();
            monkey.draw_into(p, dark, &view);
        });
        #[cfg(target_os = "android")]
        {
            self.perf.solve_ms += solve_start.elapsed().as_secs_f64() * 1e3;
        }

        // 黑底 + wgpu 绘制回调 + 坐标文字 + 细框线
        let colors = self.plotter.colors;
        let painter = ui.painter_at(canvas_rect);
        painter.rect_filled(
            canvas_rect,
            0.0,
            egui::Color32::from_rgb(
                (colors.background[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                (colors.background[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                (colors.background[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            ),
        );

        let draw_data = self.plotter.prepare_draw_data(viewport_px, ppp);
        self.plotter
            .prepare_labels_into(viewport_px, ppp, &mut self.canvas_labels);
        // 对象名标签（本轮仅点），与刻度标签合并绘制
        self.doc.active_monkey().collect_labels(
            &self.plotter,
            viewport_px,
            dark,
            &view,
            &mut self.canvas_labels,
        );

        painter.add(egui_wgpu::Callback::new_paint_callback(
            canvas_rect,
            CanvasCallback { data: draw_data },
        ));

        draw_canvas_labels(&painter, canvas_rect, &self.canvas_labels);

        // 构造等待点时：鼠标位置的预览虚影（吸附对象 / 网格的视觉反馈）。
        self.draw_point_preview(
            ui,
            canvas_rect,
            aspect,
            viewport_pt,
            viewport_px,
            pointer_blocked,
        );

        if !is_portrait {
            painter.rect_stroke(
                canvas_rect,
                0.0,
                Stroke::new(1.0, egui::Color32::from_gray(colors.border_gray)),
                egui::StrokeKind::Inside,
            );

            // 桌面待定条：画布右上角浮动卡片。
            if self.actions.is_busy() {
                let ctx = ui.ctx().clone();
                egui::Area::new(egui::Id::unique("desktop_pending_bar"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(canvas_rect.right_top() + vec2(-12.0, 12.0))
                    .pivot(egui::Align2::RIGHT_TOP)
                    .show(&ctx, |ui| {
                        let cancel =
                            crate::gmk3_app::actions::render::pending_frame(ui).show(ui, |ui| {
                                crate::gmk3_app::actions::render::pending_bar(
                                    ui,
                                    &mut self.actions,
                                    self.doc.active_monkey_mut(),
                                    self.lang,
                                )
                            });
                        if cancel.inner {
                            self.cancel_construction();
                        } else {
                            self.finish_construction_if_done();
                        }
                    });
            }
        }
    }
}

impl eframe::App for Gmk3App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "android")]
        let frame_start = Instant::now();

        // 第一帧做一次中文字形覆盖检查（此时字体已加载完毕），
        // 结果写进 logcat，方便在朋友手机上远程诊断
        #[cfg(target_os = "android")]
        if !self.cjk_checked {
            self.cjk_checked = true;
            let ok = ui
                .ctx()
                .fonts_mut(|f| f.has_glyphs(&egui::FontId::proportional(16.0), "中文测试"));
            log::info!("gmk3-cjk: 中文字形覆盖检查: {ok}");
        }

        // 应用当前主题（系统主题变化或被外部重置时自动重套）
        self.theme.apply(ui.ctx());

        // 每帧推进一次时间（暂停则冻结），帧内各处共用 self.time_sec
        self.advance_time();

        // 指针/滚轮手势结束后封口，下一次同类编辑成为独立历史步骤。
        let pointer_down = ui.input(|i| i.pointer.any_down());
        let scrolling = ui.input(|i| i.smooth_scroll_delta != egui::Vec2::ZERO);
        if !pointer_down && !scrolling {
            self.history.end_gesture();
        }

        // 全局快捷键（Esc / Del / Shift+…）
        self.handle_shortcuts(ui.ctx());

        // 代码页离开后清掉“可见”标记：下次进入时重新规范化文本。
        if !self.code_page_visible() {
            self.code_page.visible = false;
        }

        // 网页端：把当前主题同步到浏览器状态栏颜色（原生端不适用）
        #[cfg(target_arch = "wasm32")]
        self.sync_web_theme_color(ui.ctx());

        // 每帧全量解算提前到面板之前：对象列表 / 属性栏的 telescope 示意图
        // 需要当帧新鲜的解算缓存（画布绘制直接复用）
        self.doc.active_monkey_mut().solve();

        // Android：整块 UI 收进安全区（状态栏/刘海之下、手势导航条之上）；
        // 其他平台 Margin::ZERO，布局行为完全不变
        #[cfg(target_os = "android")]
        let safe = crate::android::safe_margin(ui.ctx().pixels_per_point());
        #[cfg(not(target_os = "android"))]
        let safe = egui::Margin::ZERO;

        // Android：把整个窗口（含系统栏后面露出的条）画成主题面板色。
        // 边到边模式下系统栏透明，而 wgpu 表面清屏是不透明的黑，
        // 不自己画的话那条永远是黑的，无法跟随主题。
        #[cfg(target_os = "android")]
        {
            let bg = ui.visuals().panel_fill;
            ui.painter().rect_filled(ui.max_rect(), 0.0, bg);
        }

        egui::Frame::new().inner_margin(safe).show(ui, |ui| {
            let screen_rect = ui.max_rect();
            let is_portrait = screen_rect.height() > screen_rect.width();
            if is_portrait {
                // 1. 顶部栏（与桌面端一致）
                let top_resp = egui::Panel::top("top_bar").show(ui, |ui| self.draw_top_bar(ui));

                // 2. 底部窄条选择栏（对象列表 / 操作栏 / 属性栏 / 工具栏）
                let bottom_resp = egui::Panel::bottom("mobile_bottom_bar")
                    .resizable(false)
                    .show(ui, |ui| self.draw_mobile_bottom_md3_bar(ui));

                let sheet_geom = self.compute_mobile_sheet_geometry(
                    ui.ctx(),
                    screen_rect,
                    top_resp.response.rect.bottom(),
                    bottom_resp.response.rect.top(),
                );
                let blocking_rect = sheet_geom.map(|(r, ..)| r);

                // 3. 中间最下层绘图区（无空隙）
                egui::CentralPanel::no_frame().show(ui, |ui| {
                    self.draw_canvas(ui, true, blocking_rect);
                });

                // 4. 上浮覆盖层（从底栏上边缘向上展开）
                if let Some(geom) = sheet_geom {
                    self.draw_mobile_sheet(ui.ctx(), screen_rect, geom);
                }
            } else {
                // 桌面端布局
                egui::Panel::top("top_bar").show(ui, |ui| self.draw_top_bar(ui));
                if !self.page_mode() {
                    egui::Panel::top("act_bar").show(ui, |ui| self.draw_act_bar(ui));
                }

                // 底部图表栏贯穿全宽（先于左右栏创建，视觉与交互连续）。
                // 零内边距：页签贴边、上下无间距。
                egui::Panel::bottom("chart_bar")
                    .resizable(false)
                    .frame(egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::ZERO))
                    .show(ui, |ui| self.draw_chart_bar(ui));

                if !self.page_mode() {
                    egui::Panel::right("properties_panel")
                        .resizable(true)
                        .show(ui, |ui| self.draw_properties_panel(ui));

                    egui::Panel::left("object_list")
                        .default_size(440.0)
                        .show(ui, |ui| self.draw_object_list(ui));
                }

                let central_frame = if self.page_mode() {
                    egui::Frame::central_panel(ui.style())
                } else {
                    // 画布态取消中央面板顶部 8px 边距，让视图标签栏贴紧操作栏。
                    egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin {
                        left: 8,
                        right: 8,
                        top: 0,
                        bottom: 8,
                    })
                };
                egui::CentralPanel::default()
                    .frame(central_frame)
                    .show(ui, |ui| {
                    if !self.page_mode() {
                        // 上下留白与初始下边距相近（约 4px）：
                        // 顶部 3 + 行内 1 vs 底部 1 + 行内 1 + 分隔线 1。
                        let frame = egui::Frame::side_top_panel(ui.style()).inner_margin(
                            egui::Margin {
                                left: 8,
                                right: 8,
                                top: 3,
                                bottom: 2,
                            },
                        );
                        egui::Panel::top("view_tabs")
                            .frame(frame)
                            .show(ui, |ui| {
                                self.draw_view_tabs(ui);
                            });
                    }
                    match self.global_tab {
                        Some(GlobalTab::Overview) => self.draw_overview_pane(ui),
                        Some(GlobalTab::Code) => self.draw_code_pane(ui),
                        Some(GlobalTab::Ai) => self.draw_ai_pane(ui),
                        None => self.draw_canvas(ui, false, None),
                    }
                });
            }
        });

        self.store_active_view();

        if !self.paused {
            ui.ctx().request_repaint();
        }

        // 删除确认弹窗（须在面板之后渲染）
        self.draw_delete_confirm(ui.ctx());
        // gmk3 导入 / 导出对话框
        self.draw_dsl_dialog(ui.ctx());
        // 加载示例选择弹窗
        self.draw_examples_picker(ui.ctx());
        // 构造详情弹窗
        self.draw_construction_details(ui.ctx());
        // 帮助 → 版本弹窗
        self.draw_version_dialog(ui.ctx());
        // 标签页重命名
        self.draw_view_rename(ui.ctx());
        // 图表重命名 / 删除确认
        self.draw_geometry_rename(ui.ctx());
        self.draw_geometry_delete(ui.ctx());

        #[cfg(target_os = "android")]
        {
            self.perf.frames += 1;
            self.perf.frame_ms += frame_start.elapsed().as_secs_f64() * 1e3;
            let dt = self.perf.t0.elapsed().as_secs_f64();
            if dt >= 3.0 {
                log::info!(
                    "gmk3-perf: FPS {:.1} | 平均帧时 {:.1}ms | solve+draw {:.1}ms",
                    self.perf.frames as f64 / dt,
                    self.perf.frame_ms / self.perf.frames as f64,
                    self.perf.solve_ms / self.perf.frames as f64,
                );
                self.perf = PerfLog {
                    t0: Instant::now(),
                    frames: 0,
                    frame_ms: 0.0,
                    solve_ms: 0.0,
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ConstructionHistory, DeleteShortcut, DialogFlags, DocumentHistory, DslDialogKind,
        DslDialogState, delete_shortcut,
    };
    use crate::document::Document;
    use crate::gmk3_app::actions::{ActionManager, Outcome, PointChoice, layout};
    use crate::lang::Lang;
    use crate::monkey::ObjectId;
    use crate::monkey::gmk::{DiagKind, Diagnostic};

    #[test]
    fn dsl_dialog_content_renders_headless() {
        let diag = Diagnostic {
            line: 1,
            col: 1,
            kind: DiagKind::UnknownMethod("d_zzz".to_owned()),
        };
        for lang in Lang::ALL {
            let ctx = eframe::egui::Context::default();
            let mut dialog = DslDialogState::new(
                DslDialogKind::Import,
                "a: d_xy_f_f 0 0".to_owned(),
                Some(vec![diag.clone()]),
            );
            let mut flags = DialogFlags::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                eframe::egui::CentralPanel::default().show(ui, |ui| {
                    super::dsl_dialog_content(ui, &mut dialog, true, 200.0, lang, &mut flags);
                });
            });
            out.drop_without_applying_deltas();
            assert!(!flags.confirm && !flags.close && !flags.copy && !flags.paste);
        }
    }

    #[test]
    fn code_error_overlay_renders_headless() {
        let diag = Diagnostic {
            line: 3,
            col: 2,
            kind: DiagKind::UnknownMethod("d_zzz".to_owned()),
        };
        for lang in Lang::ALL {
            let ctx = eframe::egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                eframe::egui::CentralPanel::default().show(ui, |ui| {
                    super::draw_code_error_overlay(ui, std::slice::from_ref(&diag), lang);
                });
            });
            out.drop_without_applying_deltas();
        }
    }

    #[test]
    fn example_summary_uses_first_comment() {
        assert_eq!(
            super::example_summary(
                "// gmk3 0.0.5\n// 布利安桑定理 -- 帕斯卡对偶\nA: d_xy_f_f 0 0\n"
            ),
            Some("布利安桑定理 -- 帕斯卡对偶")
        );
        assert_eq!(super::example_summary("// gmk3 0.0.5\n\n"), None);
        assert_eq!(
            super::example_summary("//\n// 演示根轴\n"),
            Some("演示根轴")
        );
        assert_eq!(super::example_summary("a: d_xy_f_f 0 0\n"), None);
    }

    #[test]
    fn delete_shortcut_state_machine() {
        let id = ObjectId(5);
        assert_eq!(
            delete_shortcut(false, Some(id), false, true, false),
            DeleteShortcut::Open(id)
        );
        assert_eq!(
            delete_shortcut(false, None, false, true, false),
            DeleteShortcut::None
        );
        assert_eq!(
            delete_shortcut(true, Some(id), true, false, false),
            DeleteShortcut::Confirm
        );
        assert_eq!(
            delete_shortcut(true, Some(id), false, true, false),
            DeleteShortcut::Confirm
        );
        assert_eq!(
            delete_shortcut(true, Some(id), false, false, true),
            DeleteShortcut::Cancel
        );
        assert_eq!(
            delete_shortcut(true, Some(id), false, false, false),
            DeleteShortcut::None
        );
        // 弹窗未打开时 Enter / Esc 不应触发删除
        assert_eq!(
            delete_shortcut(false, Some(id), true, false, true),
            DeleteShortcut::None
        );
    }

    #[test]
    fn history_commits_independent_edits_separately() {
        let mut history = DocumentHistory::default();
        let initial = Document::new();
        let mut first = initial.clone();
        first.title = "一".to_owned();
        let mut second = first.clone();
        second.title = "二".to_owned();
        let main = || "main".to_owned();

        history.commit(initial, &first, "编辑文档", main(), main(), None);
        history.commit(first.clone(), &second, "编辑文档", main(), main(), None);
        assert_eq!(history.undo.len(), 2);

        let (undo1, _) = history.undo(&second).expect("第一次撤销");
        assert_eq!(undo1.title, "一");
        let (undo2, _) = history.undo(&undo1).expect("第二次撤销");
        assert_eq!(undo2.title, "");
        let (redo1, _) = history.redo(&undo2).expect("第一次重做");
        assert_eq!(redo1.title, "一");
    }

    #[test]
    fn history_merges_only_within_open_gesture() {
        let mut history = DocumentHistory::default();
        let initial = Document::new();
        let mut one = initial.clone();
        one.title = "1".to_owned();
        let mut two = one.clone();
        two.title = "12".to_owned();
        let main = || "main".to_owned();

        history.commit(initial.clone(), &one, "修改样式", main(), main(), Some(7));
        history.commit(one.clone(), &two, "修改样式", main(), main(), Some(7));
        assert_eq!(history.undo.len(), 1);
        let (restored, _) = history.undo(&two).expect("撤销手势");
        assert_eq!(restored.title, "");
        let (redone, _) = history.redo(&restored).expect("重做手势");
        assert_eq!(redone.title, "12");

        let mut reopened = DocumentHistory::default();
        reopened.commit(initial, &one, "修改样式", main(), main(), Some(7));
        reopened.end_gesture();
        reopened.commit(one, &two, "修改样式", main(), main(), Some(7));
        assert_eq!(reopened.undo.len(), 2);

        history.end_gesture();
        let mut three = redone.clone();
        three.title = "123".to_owned();
        history.commit(redone, &three, "修改样式", main(), main(), Some(7));
        assert_eq!(history.undo.len(), 2);
    }

    #[test]
    fn history_restores_explicit_focus_targets_and_clears_redo() {
        let mut history = DocumentHistory::default();
        let initial = Document::new();
        let mut renamed = initial.clone();
        renamed.rename_geometry("main", "g2").expect("重命名");
        history.commit(
            initial,
            &renamed,
            "重命名图表",
            "main".to_owned(),
            "g2".to_owned(),
            None,
        );

        let (undo_doc, undo_geometry) = history.undo(&renamed).expect("撤销重命名");
        assert_eq!(undo_geometry, "main");
        assert_eq!(undo_doc.active_geometry_name(), "main");
        let (redo_doc, redo_geometry) = history.redo(&undo_doc).expect("重做重命名");
        assert_eq!(redo_geometry, "g2");
        assert_eq!(redo_doc.active_geometry_name(), "g2");

        let mut other = redo_doc.clone();
        other.title = "新分支".to_owned();
        history.commit(
            redo_doc,
            &other,
            "编辑文档",
            "g2".to_owned(),
            "g2".to_owned(),
            None,
        );
        assert!(history.redo.is_empty());
    }

    #[test]
    fn three_point_circle_is_one_history_step() {
        let action = layout::for_selected(None)
            .groups
            .iter()
            .flat_map(|g| g.actions())
            .find(|a| a.method_name() == "c_circle_3d_d_d_d")
            .expect("画布布局应有三点圆");
        let mut doc = Document::new();
        let mut history = DocumentHistory::default();
        let mut tx = ConstructionHistory::default();
        let mut mgr = ActionManager::new();

        let before = doc.clone();
        let geometry = doc.active_geometry_name().to_owned();
        assert_eq!(
            mgr.arm(&mut doc.active_monkey_mut(), action),
            Outcome::Armed
        );
        tx.begin(before, geometry);

        let choices = [
            PointChoice::Free { x: 0.0, y: 0.0 },
            PointChoice::Free { x: 2.0, y: 0.0 },
            PointChoice::Free { x: 0.0, y: 2.0 },
        ];
        for (i, choice) in choices.into_iter().enumerate() {
            let outcome = mgr.apply_point(&mut doc.active_monkey_mut(), choice);
            if i < 2 {
                assert!(matches!(outcome, Outcome::Filled));
                assert!(mgr.is_busy());
            } else {
                assert!(matches!(outcome, Outcome::Committed(_)));
                assert!(!mgr.is_busy());
            }
            if !mgr.is_busy() {
                tx.finish(&mut history, &doc);
            }
        }

        assert_eq!(doc.active_monkey().stmts().len(), 4, "三个自动点 + 一个圆");
        assert_eq!(history.undo.len(), 1, "整次构造只占一个撤销步骤");
        let (restored, focus) = history.undo(&doc).expect("撤销三点圆");
        assert_eq!(focus, "main");
        assert_eq!(
            restored.active_monkey().stmts().len(),
            0,
            "一次撤销应同时移除三个自动点和圆"
        );
        let (redone, _) = history.redo(&restored).expect("重做三点圆");
        assert_eq!(redone.active_monkey().stmts().len(), 4);
    }

    #[test]
    fn cancelled_construction_leaves_no_history() {
        let action = layout::for_selected(None)
            .groups
            .iter()
            .flat_map(|g| g.actions())
            .find(|a| a.method_name() == "c_circle_3d_d_d_d")
            .expect("画布布局应有三点圆");
        let mut doc = Document::new();
        let history = DocumentHistory::default();
        let mut tx = ConstructionHistory::default();
        let mut mgr = ActionManager::new();

        let before = doc.clone();
        let geometry = doc.active_geometry_name().to_owned();
        assert_eq!(
            mgr.arm(&mut doc.active_monkey_mut(), action),
            Outcome::Armed
        );
        tx.begin(before, geometry);
        assert!(matches!(
            mgr.apply_point(
                &mut doc.active_monkey_mut(),
                PointChoice::Free { x: 0.0, y: 0.0 }
            ),
            Outcome::Filled
        ));
        assert_eq!(doc.active_monkey().stmts().len(), 1);
        mgr.cancel(&mut doc.active_monkey_mut());
        tx.discard();
        assert_eq!(doc.active_monkey().stmts().len(), 0);
        assert!(history.undo.is_empty());
    }

    #[test]
    fn bundled_examples_parse() {
        for (name, text) in super::EXAMPLES {
            let doc = crate::document::Document::from_dsl(text)
                .unwrap_or_else(|err| panic!("内置示例 {name} 解析失败：{err:?}"));
            assert!(!doc.geometries().is_empty(), "内置示例 {name} 没有几何图表");
        }
    }

    #[test]
    fn dot_projects_to_canvas_center() {
        let plotter = crate::canvas::plotter::Plotter::new();
        let rect = eframe::egui::Rect::from_min_size(
            eframe::egui::pos2(0.0, 0.0),
            eframe::egui::vec2(800.0, 600.0),
        );
        let dot = crate::pakoo_forest::geo::Dot::from_affine_f64(0.0, 0.0);
        let pos = super::dot_to_canvas_pos(&plotter, rect, 4.0 / 3.0, &dot).expect("原点可投影");
        assert!((pos - rect.center()).length() < 1e-3);
    }
}
