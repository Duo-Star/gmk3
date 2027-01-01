// src/gmk3_app/app/mod.rs
//! egui 应用壳（Gmk3App）与模块编排。
//!
//! 分层约定：
//! - `session` / `history` / `document` / `code_page` / `editing`：文档会话与编辑逻辑，
//!   不依赖 wgpu；`DocumentSession` 是未来 SVG/PNG/TUI 前端可复用的边界；
//! - `state` / `shortcuts`：egui 侧临时状态与输入适配；
//! - `gui/*`：仅 egui/wgpu 前端的面板、画布、弹窗与移动端界面；
//! - 顶层 `Gmk3App` 负责组合上述模块与 `eframe::App` 生命周期。

use crate::canvas::renderer::{CanvasCallback, CanvasGpuResources};
use crate::document::Document;
use crate::export::labels::draw_canvas_labels;
use crate::gmk3_app::actions::{Action, ActionManager, Outcome};
use crate::gmk3_app::components::code_editor::HighlightCache;
use crate::gmk3_app::components::top_menu::{self, TopMenuAction};
use crate::gmk3_app::components::value_field;
use crate::gmk3_app::widgets::{MobileTab, draw_tab_icon};
use crate::i18n::{self, Text};
use crate::lang::Lang;
use crate::monkey::gmk::Diagnostic;
use crate::monkey::theme::{Palette, Shape};
use crate::monkey::{Arg, FIRST_USER_ID, GeoKind, GeoObject, Monkey, NoteSlot, ObjectId};
use crate::pakoo_forest::geo::Dot;
use crate::scene::frame::SceneFrame;
use crate::scene::state::Emphasis;
use crate::view::camera::Mat3F64;
use crate::view::model::{ViewData, ViewKind};
use crate::view::projection::ViewProjection;
use eframe::{egui, egui_wgpu};
use egui::{Color32, CornerRadius, Sense, Stroke, pos2, vec2};

#[cfg(target_os = "android")]
use std::time::Instant;

mod commands;
mod export_state;
mod history;
mod session;
mod state;
mod view_motion;
#[cfg(target_arch = "wasm32")]
mod web_messages;

use commands::AppCommand;
use export_state::*;
use session::*;
use state::*;

// 内嵌示例文件：由 build.rs 扫描 `examples/*.gmk3` 生成（编译期，运行时零开销）。
include!(concat!(env!("OUT_DIR"), "/examples.rs"));

/// 按文件名从编译期内嵌示例中取初始文档。
pub fn example_document(name: &str) -> Option<Document> {
    EXAMPLES
        .iter()
        .find(|(n, _)| *n == name)
        .and_then(|(_, text)| Document::from_dsl(text).ok())
}

/// 解析网页地址 query：`?ex=calculate.gmk3`（支持 percent 编码）。
///
/// 未知示例、空值或缺少 `=` 的参数忽略；多个 `ex` 时返回第一个可识别的示例。
pub fn example_from_query(search: &str) -> Option<Document> {
    let query = search.trim_start_matches('?');
    for pair in query.split('&') {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        if percent_decode(key) != "ex" {
            continue;
        }
        let name = percent_decode(value);
        if name.is_empty() {
            continue;
        }
        if let Some(doc) = example_document(&name) {
            return Some(doc);
        }
    }
    None
}

fn percent_decode(s: &str) -> String {
    fn hex(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                    out.push((h << 4) | l);
                    i += 3;
                } else {
                    out.push(b'%');
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// 对象绘制粗细的上下限（与属性栏滑块一致）。
const OBJECT_WIDTH_MIN: f32 = 0.75;
const OBJECT_WIDTH_MAX: f32 = 2.0;

mod code_page;
mod document;
mod editing;
mod gui;
mod shortcuts;

pub struct Gmk3App {
    /// 本帧派生的场景数据（复用缓冲；持久几何/视图在 Document 中）
    pub(crate) scene: SceneFrame,
    /// 文档、撤销重做与构造事务（无 egui 依赖的会话状态）
    session: DocumentSession,
    /// 操作管理器：唯一选中 + 构造状态机（选中不属于几何 IR）
    actions: ActionManager,
    /// egui 侧临时界面状态
    ui: UiState,
    /// 设备/平台/时间等运行态
    runtime: RuntimeState,
    /// 离屏导出（总览预览；PNG 后端）运行时状态
    export: ExportState,
}

impl Gmk3App {
    pub fn new(cc: &eframe::CreationContext<'_>, doc: Document) -> Self {
        // 内嵌字体：Jost（拉丁字符 / 数字 / 常用符号）
        crate::canvas::fonts::install(&cc.egui_ctx);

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
            let gpu_res = CanvasGpuResources::new(
                &render_state.device,
                &render_state.queue,
                render_state.target_format,
            );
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

        let (gpu_device, gpu_queue) = match cc.wgpu_render_state.as_ref() {
            Some(rs) => (Some(rs.device.clone()), Some(rs.queue.clone())),
            None => (None, None),
        };
        let app = Self {
            scene: SceneFrame::new(),
            session: DocumentSession::new(doc),
            actions: ActionManager::new(),
            ui: UiState::default(),
            runtime: RuntimeState::new(theme, lang),
            export: ExportState::new(gpu_device, gpu_queue),
        };
        #[cfg(target_arch = "wasm32")]
        web_messages::install_listener(&cc.egui_ctx);
        app
    }

    /// 当前活动视图（应用不变量：文档至少有一个活动视图；空集时返回 `None`）。
    pub(crate) fn active_view(&self) -> Option<&ViewData> {
        self.session.doc.active_views().active_view()
    }

    /// 当前活动视图的可变引用。
    pub(crate) fn active_view_mut(&mut self) -> Option<&mut ViewData> {
        self.session.doc.active_views_mut().active_view_mut()
    }

    /// 当前投影的临时快照（供渲染/查询/坐标换算使用）。
    pub(crate) fn active_projection(&self) -> ViewProjection {
        self.active_view()
            .map(ViewData::to_projection)
            .unwrap_or_default()
    }

    /// 启动/切换视图时取消正在进行的相机动画。
    pub(crate) fn cancel_view_anim(&mut self) {
        self.runtime.view_anim.cancel();
    }

    /// 启动投影矩阵动画（从当前视图矩阵过渡到 `target`）。
    pub(crate) fn animate_proj_matrix_to(&mut self, target: Mat3F64) {
        let now = self.runtime.time_sec;
        if let Some(view) = self.session.doc.active_views().active_view() {
            self.runtime
                .view_anim
                .animate_proj_matrix_to(view, target, now);
        }
    }

    /// 启动压缩视图复位动画。
    pub(crate) fn animate_compact_reset(&mut self) {
        let now = self.runtime.time_sec;
        if let Some(view) = self.session.doc.active_views().active_view() {
            self.runtime.view_anim.animate_compact_reset(view, now);
        }
    }

    /// 启动复仿射视图快捷视角动画（`None` 为默认视角）。
    pub(crate) fn animate_complex_preset(
        &mut self,
        preset: Option<crate::view::complex::ComplexFace>,
    ) {
        let now = self.runtime.time_sec;
        let target = crate::view::complex::complex_preset_rotation(preset);
        if let Some(view) = self.session.doc.active_views().active_view() {
            self.runtime
                .view_anim
                .animate_complex_rotation_to(view, target, now);
        }
    }

    /// 复仿射视图拖拽松手后回弹到保护极限姿态（若当前已满足保护极限则无事发生）。
    pub(crate) fn animate_complex_springback(&mut self) {
        let now = self.runtime.time_sec;
        if let Some(view) = self.session.doc.active_views().active_view() {
            self.runtime.view_anim.animate_complex_springback(view, now);
        }
    }

    /// 推进当前活动视图的相机动画。
    pub(crate) fn tick_view_anim(&mut self) {
        let now = self.runtime.time_sec;
        let anim = &mut self.runtime.view_anim;
        if let Some(view) = self.session.doc.active_views_mut().active_view_mut() {
            anim.tick(view, now);
        }
    }

    /// 标记启动后第一帧进入总览。
    ///
    /// 启动时横竖屏尚未知，因此只记录标记，由 `ui()` 首帧按实际布局应用。
    pub fn open_overview_on_start(&mut self) {
        self.ui.start_overview = true;
    }

    /// 打开示例成功后按当前布局进入总览（桌面/横屏全局页，竖屏 Pages sheet）。
    pub(crate) fn enter_overview_for_layout(&mut self, is_portrait: bool) {
        if is_portrait {
            self.ui.global_tab = None;
            self.ui.mobile_page_tab = MobilePageTab::Overview;
            self.ui.mobile_active_tab = Some(MobileTab::Pages);
            self.ui.mobile_last_tab = Some(MobileTab::Pages);
        } else {
            self.ui.mobile_active_tab = None;
            self.ui.mobile_last_tab = None;
            self.enter_global_tab(GlobalTab::Overview);
        }
        self.export.request_overview_refresh();
    }

    // ------------------------------------------------------------------
    // 多视图 / 多图表导航
    // ------------------------------------------------------------------

    /// 每帧推进一次时间（暂停则冻结），帧内各处共用 `self.runtime.time_sec`。
    pub(crate) fn advance_time(&mut self) {
        self.runtime.time_sec = if self.runtime.paused {
            self.runtime.paused_t
        } else {
            self.runtime.start_time.elapsed().as_secs_f64()
        };
    }

    /// 网页端：主题色变化时同步浏览器 `<meta name="theme-color">`
    /// （按实际面板色比较，四套主题都能正确同步）。
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn sync_web_theme_color(&mut self, ctx: &egui::Context) {
        let c = ctx.global_style().visuals.panel_fill;
        let hex = format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
        if self.runtime.web_color_hex.as_deref() == Some(hex.as_str()) {
            return;
        }
        if let Some(meta) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("theme-color-meta"))
        {
            if meta.set_attribute("content", &hex).is_ok() {
                self.runtime.web_color_hex = Some(hex);
            }
        }
    }

    /// 切换应用主题：应用视觉，并同步系统栏（Android）。
    pub(crate) fn set_theme(&mut self, ctx: &egui::Context, theme: crate::gmk3_app::theme::Theme) {
        if self.runtime.theme == theme {
            return;
        }
        self.runtime.theme = theme;
        theme.apply(ctx);
        #[cfg(target_os = "android")]
        crate::android::sync_system_bars(ctx);
    }

    /// 切换应用级线条风格（ink / normal）：同步字体与总览预览缓存。
    pub(crate) fn set_line_style(&mut self, ctx: &egui::Context, style: crate::view::LineStyleId) {
        if self.runtime.line_style == style {
            return;
        }
        self.runtime.line_style = style;
        crate::canvas::fonts::set_line_style(ctx, style);
        self.export.request_overview_refresh();
        ctx.request_repaint();
    }
}

impl eframe::App for Gmk3App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "android")]
        let frame_start = Instant::now();

        // 第一帧做一次中文字形覆盖检查（此时字体已加载完毕），
        // 结果写进 logcat，方便在朋友手机上远程诊断
        #[cfg(target_os = "android")]
        if !self.runtime.cjk_checked {
            self.runtime.cjk_checked = true;
            let ok = ui
                .ctx()
                .fonts_mut(|f| f.has_glyphs(&egui::FontId::proportional(16.0), "中文测试"));
            log::info!("gmk3-cjk: 中文字形覆盖检查: {ok}");
        }

        // 应用当前主题（系统主题变化或被外部重置时自动重套）
        self.runtime.theme.apply(ui.ctx());

        // 每帧推进一次时间（暂停则冻结），帧内各处共用 self.runtime.time_sec
        self.advance_time();

        let root_rect = ui.max_rect();
        let is_portrait = root_rect.height() > root_rect.width();

        // 启动时加载了示例：首帧按实际横竖屏直接进入总览，避免闪现画布。
        if self.ui.start_overview {
            self.ui.start_overview = false;
            self.enter_overview_for_layout(is_portrait);
        }

        // 帧提交阶段：先应用上一帧 UI 入队的文档/几何命令，再处理当帧输入；
        // 面板与画布随后都消费同一份、本帧只解算一次的快照。
        self.apply_pending_commands();

        // 网页 iframe 嵌入：仅当本页确实被嵌入且收到 DSL 消息时才有工作；
        // 普通网页/发布页在开头直接返回，不产生每帧锁或分配。
        #[cfg(target_arch = "wasm32")]
        self.poll_web_messages(is_portrait);

        // 离屏导出（总览预览）异步读回：在总览可见时轮询并上传纹理。
        let overview_visible = self.ui.global_tab == Some(GlobalTab::Overview)
            || (self.ui.mobile_active_tab == Some(MobileTab::Pages)
                && self.ui.mobile_page_tab == MobilePageTab::Overview);
        self.export.poll(ui.ctx(), overview_visible);

        self.tick_active_drag(ui.ctx());

        // 指针/滚轮手势结束后封口，下一次同类编辑成为独立历史步骤。
        let pointer_down = ui.input(|i| i.pointer.any_down());
        let scrolling = ui.input(|i| i.smooth_scroll_delta != egui::Vec2::ZERO);
        if !pointer_down && !scrolling {
            self.session.history.end_gesture();
        }

        // 全局快捷键（Esc / Del / Shift+…）属于当帧输入，解算前同步生效。
        self.handle_shortcuts(ui.ctx());

        // 代码页离开后清掉“可见”标记：下次进入时重新规范化文本。
        if !self.code_page_visible() {
            self.ui.code_page.visible = false;
        }

        // 每帧唯一一次全量解算：放在所有解算前输入之后、UI 渲染之前。
        self.solve_frame();

        // 网页端：把当前主题同步到浏览器状态栏颜色（原生端不适用）
        #[cfg(target_arch = "wasm32")]
        self.sync_web_theme_color(ui.ctx());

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
            let top_frame = egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin {
                left: 8,
                right: 8,
                top: 0,
                bottom: 2,
            });
            if is_portrait {
                // 1. 顶部栏（与桌面端一致）
                let top_resp = egui::Panel::top("top_bar")
                    .frame(top_frame)
                    .show(ui, |ui| self.draw_top_bar(ui));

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
                egui::Panel::top("top_bar")
                    .frame(top_frame)
                    .show(ui, |ui| self.draw_top_bar(ui));
                if !self.page_mode() && self.session.doc.show_action_bar {
                    let act_frame =
                        egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin {
                            left: 0,
                            right: 8,
                            top: 0,
                            bottom: 0,
                        });
                    egui::Panel::top("act_bar")
                        .frame(act_frame)
                        .show(ui, |ui| self.draw_act_bar(ui));
                }

                // 底部图表栏贯穿全宽（先于左右栏创建，视觉与交互连续）。
                // 零内边距：页签贴边、上下无间距。
                egui::Panel::bottom("chart_bar")
                    .resizable(false)
                    .frame(egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::ZERO))
                    .show(ui, |ui| self.draw_chart_bar(ui));

                if !self.page_mode() {
                    if self.session.doc.show_properties {
                        egui::Panel::right("properties_panel")
                            .resizable(true)
                            .show(ui, |ui| self.draw_properties_panel(ui));
                    }
                    if self.session.doc.show_object_list {
                        egui::Panel::left("object_list")
                            .default_size(352.0)
                            .show(ui, |ui| self.draw_object_list(ui));
                    }
                }

                // 画布态取消中央面板内边距，由 draw_canvas 统一控制桌面画布四周留白；
                // 全局页保持默认 8px 内边距。
                let central_frame = if self.page_mode() {
                    egui::Frame::central_panel(ui.style())
                } else {
                    egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin::ZERO)
                };
                egui::CentralPanel::default()
                    .frame(central_frame)
                    .show(ui, |ui| match self.ui.global_tab {
                        Some(GlobalTab::Overview) => self.draw_overview_pane(ui),
                        Some(GlobalTab::Code) => self.draw_code_pane(ui),
                        Some(GlobalTab::Ai) => self.draw_ai_pane(ui),
                        None => self.draw_canvas(ui, false, None),
                    });
            }
        });

        if !self.runtime.paused || self.export.is_busy() {
            ui.ctx().request_repaint();
        }

        // 删除确认弹窗（须在面板之后渲染）
        self.draw_delete_confirm(ui.ctx());
        // gmk3 导入 / 导出对话框
        self.draw_dsl_dialog(ui.ctx());
        // 加载示例选择弹窗
        self.draw_examples_picker(ui.ctx());
        // 帮助 → 版本弹窗
        self.draw_version_dialog(ui.ctx());
        // 标签页重命名
        self.draw_view_rename(ui.ctx());
        // 图表重命名 / 删除确认
        self.draw_geometry_rename(ui.ctx());
        self.draw_geometry_delete(ui.ctx());

        #[cfg(target_os = "android")]
        {
            self.runtime.perf.frames += 1;
            self.runtime.perf.frame_ms += frame_start.elapsed().as_secs_f64() * 1e3;
            let dt = self.runtime.perf.t0.elapsed().as_secs_f64();
            if dt >= 3.0 {
                log::info!(
                    "gmk3-perf: FPS {:.1} | 平均帧时 {:.1}ms | solve+draw {:.1}ms",
                    self.runtime.perf.frames as f64 / dt,
                    self.runtime.perf.frame_ms / self.runtime.perf.frames as f64,
                    self.runtime.perf.solve_ms / self.runtime.perf.frames as f64,
                );
                self.runtime.perf = PerfLog {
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
    #[test]
    fn bundled_examples_parse() {
        for (name, text) in super::EXAMPLES {
            let doc = crate::document::Document::from_dsl(text)
                .unwrap_or_else(|err| panic!("内置示例 {name} 解析失败：{err:?}"));
            assert!(!doc.geometries().is_empty(), "内置示例 {name} 没有几何图表");
        }
    }

    #[test]
    fn web_query_selects_embedded_example() {
        let doc = super::example_from_query("?ex=calculate.gmk3").expect("应找到 calculate 示例");
        assert_eq!(doc.geometries().len(), 7);
        assert_eq!(doc.geometries()[0].name, "与非");

        let doc = super::example_from_query("?foo=1&ex=calculate.gmk3").unwrap();
        assert_eq!(doc.geometries().len(), 7);

        let doc = super::example_from_query("?ex=missing.gmk3&ex=triangle.gmk3")
            .expect("多个 ex 时取第一个可识别项");
        assert_eq!(doc.geometries()[0].name, "内切圆和旁切圆");

        assert!(super::example_from_query("?ex=missing.gmk3").is_none());
        assert!(super::example_from_query("?ex=").is_none());
        assert!(super::example_from_query("?ex").is_none());
        assert!(super::example_from_query("").is_none());

        // percent 编码文件名也能识别
        assert!(super::example_from_query("?EX=calculate.gmk3").is_none());
        assert!(super::example_from_query("?ex=calculate%2Egmk3").is_some());
    }
}
