//! 导出运行时状态：GPU 离屏任务、总览/示例预览缓存与渐显动画。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::document::Document;
use crate::export::png::{ExportGpu, RenderError};
use crate::export::{ExportError, ExportOverrides, RenderedImage};
use crate::view::export::CanvasSpec;
use crate::view::line_style::LineStyleId;
use crate::view::theme::ThemeId;

/// 预览图首次出现时的渐显时长（秒）。
pub(crate) const PREVIEW_FADE_SECS: f64 = 0.24;

/// 预览图渐显透明度：0 → 1 的 ease-out cubic。
pub(crate) fn reveal_alpha(now: f64, started_at: Option<f64>) -> f32 {
    let Some(start) = started_at else {
        return 1.0;
    };
    if !now.is_finite() || !start.is_finite() {
        return 1.0;
    }
    let t = ((now - start) / PREVIEW_FADE_SECS).clamp(0.0, 1.0);
    let inv = 1.0 - t;
    (1.0 - inv * inv * inv) as f32
}

/// 画布背景对应的预览占位底色，避免渐显时出现底色跳变。
pub(crate) fn preview_background(theme: ThemeId) -> egui::Color32 {
    let bg = crate::scene::style::canvas_colors(theme).background;
    let u = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    egui::Color32::from_rgb(u(bg[0]), u(bg[1]), u(bg[2]))
}

/// 单个总览单元格期望的预览快照标识。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PreviewKey {
    /// 切换回总览时递增；旧任务结果自动作废。
    pub generation: u64,
    pub geometry_index: usize,
    pub geometry_name: String,
    pub active_view: Option<usize>,
    pub theme: ThemeId,
    pub line_style: LineStyleId,
    pub canvas: CanvasSpec,
}

/// 示例弹框缩略图的期望预览标识（固定画布规格，不随窗口尺寸变化）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ExamplePreviewKey {
    pub generation: u64,
    pub theme: ThemeId,
    pub line_style: LineStyleId,
    pub canvas: CanvasSpec,
}

/// 单个预览条目（总览卡片或示例缩略图）。
pub(crate) struct PreviewEntry<K = PreviewKey> {
    pub key: Option<K>,
    pub texture: Option<egui::TextureHandle>,
    /// `Some(())` 表示不可用（如无视图 / 渲染失败）。
    pub failed: bool,
    /// 首次拿到纹理时的 egui 时间；`None` 表示无渐显（缓存命中或替换旧图）。
    pub reveal_started_at: Option<f64>,
}

impl<K> Default for PreviewEntry<K> {
    fn default() -> Self {
        Self {
            key: None,
            texture: None,
            failed: false,
            reveal_started_at: None,
        }
    }
}

impl<K: PartialEq> PreviewEntry<K> {
    pub(crate) fn matches(&self, key: &K) -> bool {
        self.key.as_ref() == Some(key)
    }

    fn set_ready(&mut self, key: K, texture: egui::TextureHandle, now: f64) {
        // 只有从无图变为有图时渐显；窗口缩放/主题变化替换旧图时直接替换，避免闪动。
        let first_image = self.texture.is_none();
        self.key = Some(key);
        self.texture = Some(texture);
        self.failed = false;
        self.reveal_started_at = first_image.then_some(now);
    }

    fn set_failed(&mut self, key: K) {
        self.key = Some(key);
        self.texture = None;
        self.failed = true;
        self.reveal_started_at = None;
    }
}

/// 总览预览状态：按几何下标缓存，只在总览可见时排队任务（单任务串行）。
#[derive(Default)]
pub(crate) struct OverviewPreviews {
    entries: Vec<PreviewEntry>,
    generation: u64,
    needs_refresh: bool,
}

impl OverviewPreviews {
    /// 请求下一次显示总览时刷新（递增 generation 使在途任务作废）。
    pub(crate) fn request_refresh(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.needs_refresh = true;
    }

    fn take_needs_refresh(&mut self) -> bool {
        std::mem::take(&mut self.needs_refresh)
    }

    fn ensure_len(&mut self, len: usize) {
        self.entries.resize_with(len, PreviewEntry::default);
        if self.entries.len() > len {
            self.entries.truncate(len);
        }
    }

    fn entry(&self, index: usize) -> Option<&PreviewEntry> {
        self.entries.get(index)
    }

    fn set_ready(&mut self, key: PreviewKey, texture: egui::TextureHandle, now: f64) {
        if key.generation != self.generation {
            return;
        }
        if let Some(entry) = self.entries.get_mut(key.geometry_index) {
            entry.set_ready(key, texture, now);
        }
    }

    fn set_failed(&mut self, key: PreviewKey) {
        if key.generation != self.generation {
            return;
        }
        if let Some(entry) = self.entries.get_mut(key.geometry_index) {
            entry.set_failed(key);
        }
    }
}

/// 示例弹框中的单个几何图表缩略图信息。
pub(crate) struct ExampleGeometryPreview {
    pub name: String,
    pub entry: PreviewEntry<ExamplePreviewKey>,
}

/// 示例弹框中的单个示例条目（解析后的文档仅在弹框打开期间存在）。
pub(crate) struct ExamplePreviewRow {
    pub name: String,
    pub document: Option<Document>,
    pub geometries: Vec<ExampleGeometryPreview>,
}

/// 示例弹框预览：每次打开重新解析/重新渲染，不跨打开缓存纹理。
#[derive(Default)]
pub(crate) struct ExamplePreviews {
    rows: Vec<ExamplePreviewRow>,
    generation: u64,
    active: bool,
}

impl ExamplePreviews {
    pub(crate) fn rows(&self) -> &[ExamplePreviewRow] {
        &self.rows
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active
    }

    /// 开始一次全新示例预览会话（每次打开弹框都会重新加载）。
    pub(crate) fn begin(&mut self, items: &[(&str, &str)]) {
        self.generation = self.generation.wrapping_add(1);
        self.active = true;
        self.rows.clear();
        self.rows.reserve(items.len());
        for (name, text) in items {
            match Document::from_dsl(text) {
                Ok(doc) => {
                    let geometries = doc
                        .geometries()
                        .iter()
                        .map(|g| ExampleGeometryPreview {
                            name: g.name.clone(),
                            entry: PreviewEntry::default(),
                        })
                        .collect();
                    self.rows.push(ExamplePreviewRow {
                        name: (*name).to_owned(),
                        document: Some(doc),
                        geometries,
                    });
                }
                Err(_) => {
                    self.rows.push(ExamplePreviewRow {
                        name: (*name).to_owned(),
                        document: None,
                        geometries: Vec::new(),
                    });
                }
            }
        }
    }

    /// 关闭会话并释放解析结果与纹理。
    pub(crate) fn end(&mut self) {
        if !self.active && self.rows.is_empty() {
            return;
        }
        self.active = false;
        self.generation = self.generation.wrapping_add(1);
        self.rows.clear();
    }

    fn next_missing(&self, key: &ExamplePreviewKey) -> Option<(usize, usize)> {
        for (row_idx, row) in self.rows.iter().enumerate() {
            for (geom_idx, geom) in row.geometries.iter().enumerate() {
                if !geom.entry.matches(key) {
                    return Some((row_idx, geom_idx));
                }
            }
        }
        None
    }

    fn set_ready(
        &mut self,
        row: usize,
        geometry: usize,
        key: ExamplePreviewKey,
        texture: egui::TextureHandle,
        now: f64,
    ) {
        if key.generation != self.generation {
            return;
        }
        if let Some(entry) = self
            .rows
            .get_mut(row)
            .and_then(|r| r.geometries.get_mut(geometry))
            .map(|g| &mut g.entry)
        {
            entry.set_ready(key, texture, now);
        }
    }

    fn set_failed(&mut self, row: usize, geometry: usize, key: ExamplePreviewKey) {
        if key.generation != self.generation {
            return;
        }
        if let Some(entry) = self
            .rows
            .get_mut(row)
            .and_then(|r| r.geometries.get_mut(geometry))
            .map(|g| &mut g.entry)
        {
            entry.set_failed(key);
        }
    }
}

enum PendingPreview {
    Overview(PreviewKey),
    Example {
        row: usize,
        geometry: usize,
        key: ExamplePreviewKey,
    },
}

/// App 侧导出服务：总览与示例弹框共用同一个单任务 GPU 队列。
pub(crate) struct ExportState {
    pub(crate) gpu: ExportGpu,
    pub(crate) overview: OverviewPreviews,
    pub(crate) examples: ExamplePreviews,
    pending: Option<PendingPreview>,
}

impl ExportState {
    pub(crate) fn new(device: Option<wgpu::Device>, queue: Option<wgpu::Queue>) -> Self {
        Self {
            gpu: ExportGpu::new(device, queue),
            overview: OverviewPreviews::default(),
            examples: ExamplePreviews::default(),
            pending: None,
        }
    }

    pub(crate) fn request_overview_refresh(&mut self) {
        self.overview.request_refresh();
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.pending.is_some() || self.gpu.is_busy()
    }

    /// 在总览页进入时调用：清空缓存并要求重新渲染。
    pub(crate) fn begin_overview_refresh(&mut self) {
        if self.overview.take_needs_refresh() {
            self.overview.entries.clear();
        }
    }

    pub(crate) fn overview_preview(&self, index: usize) -> Option<&PreviewEntry> {
        self.overview.entry(index)
    }

    pub(crate) fn overview_ensure_len(&mut self, len: usize) {
        self.overview.ensure_len(len);
    }

    /// 计算单元格期望 key（与缓存比较）。
    pub(crate) fn desired_preview_key(
        &self,
        geometry_index: usize,
        geometry_name: &str,
        active_view: Option<usize>,
        theme: ThemeId,
        line_style: LineStyleId,
        canvas: CanvasSpec,
    ) -> PreviewKey {
        PreviewKey {
            generation: self.overview.generation,
            geometry_index,
            geometry_name: geometry_name.to_owned(),
            active_view,
            theme,
            line_style,
            canvas,
        }
    }

    pub(crate) fn preview_matches(&self, index: usize, key: &PreviewKey) -> bool {
        self.overview.entry(index).is_some_and(|e| e.matches(key))
    }

    /// 示例弹框打开期间开始新的会话（每次都重新加载/重新渲染）。
    pub(crate) fn begin_examples(&mut self, items: &[(&str, &str)]) {
        self.examples.begin(items);
    }

    /// 示例弹框关闭时释放会话数据。
    pub(crate) fn end_examples(&mut self) {
        self.examples.end();
    }

    /// 启动下一个示例缩略图任务；返回是否仍有任务在进行或已启动（供请求重绘）。
    pub(crate) fn drive_example_previews(
        &mut self,
        ctx: &egui::Context,
        theme: ThemeId,
        line_style: LineStyleId,
        canvas: CanvasSpec,
    ) -> bool {
        if !self.examples.is_active() {
            return false;
        }
        if self.pending.is_some() || self.gpu.is_busy() {
            return true;
        }
        let key = ExamplePreviewKey {
            generation: self.examples.generation(),
            theme,
            line_style,
            canvas,
        };
        loop {
            let Some((row_idx, geom_idx)) = self.examples.next_missing(&key) else {
                return false;
            };
            let overrides = ExportOverrides {
                canvas: Some(canvas),
                theme: Some(theme),
                line_style: Some(line_style),
            };
            let frame = {
                let Some(row) = self.examples.rows.get(row_idx) else {
                    return false;
                };
                let Some(doc) = row.document.as_ref() else {
                    self.examples.set_failed(row_idx, geom_idx, key);
                    continue;
                };
                crate::export::export_geometry_active_view(doc, geom_idx, overrides)
            };
            let frame = match frame {
                Ok(frame) => frame,
                Err(ExportError::NoActiveView) | Err(ExportError::ViewOutOfRange) | Err(_) => {
                    self.examples.set_failed(row_idx, geom_idx, key);
                    continue;
                }
            };
            match self.gpu.start(&frame, || {
                crate::canvas::fonts::order_definitions(
                    crate::export::png::snapshot_font_definitions(ctx),
                    line_style,
                )
            }) {
                Ok(()) => {
                    self.pending = Some(PendingPreview::Example {
                        row: row_idx,
                        geometry: geom_idx,
                        key,
                    });
                    return true;
                }
                Err(RenderError::Busy) => return true,
                Err(_) => {
                    self.examples.set_failed(row_idx, geom_idx, key);
                }
            }
        }
    }

    /// 尝试为指定几何下标启动总览预览渲染；若已有任务/缓存命中/出错会安静返回。
    pub(crate) fn start_overview_preview(
        &mut self,
        ctx: &egui::Context,
        doc: &Document,
        index: usize,
        key: PreviewKey,
    ) {
        if self.pending.is_some() || self.gpu.is_busy() {
            return;
        }
        let line_style = key.line_style;
        let overrides = ExportOverrides {
            canvas: Some(key.canvas),
            theme: Some(key.theme),
            line_style: Some(line_style),
        };
        let frame = match crate::export::export_geometry_active_view(doc, index, overrides) {
            Ok(frame) => frame,
            Err(ExportError::NoActiveView) | Err(ExportError::ViewOutOfRange) => {
                self.overview.set_failed(key);
                return;
            }
            Err(_) => {
                self.overview.set_failed(key);
                return;
            }
        };
        match self.gpu.start(&frame, || {
            crate::canvas::fonts::order_definitions(
                crate::export::png::snapshot_font_definitions(ctx),
                line_style,
            )
        }) {
            Ok(()) => {
                self.pending = Some(PendingPreview::Overview(key));
            }
            Err(RenderError::Busy) => {}
            Err(_) => {
                self.overview.set_failed(key);
            }
        }
    }

    /// 每帧推进离屏任务；完成后把结果上传为对应预览纹理。
    pub(crate) fn poll(&mut self, ctx: &egui::Context, overview_visible: bool) {
        let Some(result) = self.gpu.poll() else {
            return;
        };
        let Some(job) = self.pending.take() else {
            return;
        };
        let now = ctx.input(|i| i.time);
        match job {
            PendingPreview::Overview(key) => {
                if !overview_visible || key.generation != self.overview.generation {
                    return;
                }
                match result {
                    Ok(image) => {
                        let texture = upload_overview_texture(ctx, &key, &image);
                        self.overview.set_ready(key, texture, now);
                    }
                    Err(_) => {
                        self.overview.set_failed(key);
                    }
                }
            }
            PendingPreview::Example { row, geometry, key } => {
                if !self.examples.is_active() || key.generation != self.examples.generation() {
                    return;
                }
                match result {
                    Ok(image) => {
                        let texture = upload_example_texture(ctx, &key, row, geometry, &image);
                        self.examples.set_ready(row, geometry, key, texture, now);
                    }
                    Err(_) => {
                        self.examples.set_failed(row, geometry, key);
                    }
                }
            }
        }
    }
}

fn upload_preview_texture(
    ctx: &egui::Context,
    name: String,
    image: &RenderedImage,
) -> egui::TextureHandle {
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [image.width as usize, image.height as usize],
        &image.rgba,
    );
    ctx.load_texture(name, color, egui::TextureOptions::LINEAR)
}

fn upload_overview_texture(
    ctx: &egui::Context,
    key: &PreviewKey,
    image: &RenderedImage,
) -> egui::TextureHandle {
    let mut hasher = DefaultHasher::new();
    key.geometry_index.hash(&mut hasher);
    key.generation.hash(&mut hasher);
    let name = format!("gmk3_overview_preview_{:x}", hasher.finish());
    upload_preview_texture(ctx, name, image)
}

fn upload_example_texture(
    ctx: &egui::Context,
    key: &ExamplePreviewKey,
    row: usize,
    geometry: usize,
    image: &RenderedImage,
) -> egui::TextureHandle {
    let mut hasher = DefaultHasher::new();
    key.generation.hash(&mut hasher);
    row.hash(&mut hasher);
    geometry.hash(&mut hasher);
    let name = format!("gmk3_example_preview_{:x}", hasher.finish());
    upload_preview_texture(ctx, name, image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_increments_generation_and_clears_entries() {
        let mut state = ExportState::new(None, None);
        let spec = CanvasSpec::default();
        state.overview_ensure_len(1);
        let first = state.desired_preview_key(
            0,
            "main",
            Some(0),
            ThemeId::default(),
            LineStyleId::default(),
            spec,
        );
        state.overview.set_failed(first.clone());
        assert!(state.preview_matches(0, &first));

        state.request_overview_refresh();
        let second = state.desired_preview_key(
            0,
            "main",
            Some(0),
            ThemeId::default(),
            LineStyleId::default(),
            spec,
        );
        assert_ne!(first.generation, second.generation);
        assert!(!state.preview_matches(0, &second));

        state.begin_overview_refresh();
        assert!(state.overview_preview(0).is_none());
        state.overview_ensure_len(1);
        assert!(!state.preview_matches(0, &second));

        // 另一个请求在未进入总览前多次递增，旧 key 继续失效。
        state.request_overview_refresh();
        let third = state.desired_preview_key(
            0,
            "main",
            Some(0),
            ThemeId::default(),
            LineStyleId::default(),
            spec,
        );
        assert_ne!(second.generation, third.generation);
    }

    #[test]
    fn reveal_alpha_eases_from_zero_to_one() {
        assert!(reveal_alpha(10.0, None) >= 0.999);
        assert!(reveal_alpha(10.0, Some(10.0)) <= 0.001);
        let mid = reveal_alpha(10.12, Some(10.0));
        assert!(mid > 0.5 && mid < 1.0, "mid alpha={mid}");
        assert!(reveal_alpha(10.5, Some(10.0)) >= 0.999);
    }

    #[test]
    fn example_previews_render_through_shared_gpu_queue() {
        let Some((device, queue)) = crate::export::png::create_headless_device() else {
            eprintln!("跳过示例预览测试：无可用 wgpu 适配器");
            return;
        };
        let ctx = egui::Context::default();
        crate::canvas::fonts::install(&ctx);
        let mut state = ExportState::new(Some(device), Some(queue));
        let items = [(
            "demo.gmk3",
            "// gmk3 0.0.5\n[geometry 甲]\na: d_xy_f_f 1 2\n",
        )];
        state.begin_examples(&items);
        let spec = CanvasSpec::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut ready = false;
        while !ready {
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(320.0, 240.0),
            ));
            let out = ctx.run_ui(raw, |ui| {
                state.poll(ui.ctx(), false);
                let _ = state.drive_example_previews(
                    ui.ctx(),
                    ThemeId::default(),
                    LineStyleId::default(),
                    super::super::gui::dialogs::examples::example_thumb_spec(),
                );
            });
            out.drop_without_applying_deltas();
            ready = state.examples.rows()[0].geometries[0]
                .entry
                .texture
                .is_some()
                || state.examples.rows()[0].geometries[0].entry.failed;
            assert!(std::time::Instant::now() < deadline, "示例预览超时");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let entry = &state.examples.rows()[0].geometries[0].entry;
        assert!(entry.texture.is_some() && !entry.failed);
        assert!(entry.reveal_started_at.is_some(), "首次出图应记录渐显起点");
    }

    #[test]
    fn example_session_is_fresh_each_open() {
        let mut state = ExportState::new(None, None);
        let items = [("demo.gmk3", "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 1 2\n")];
        state.begin_examples(&items);
        assert!(state.examples.is_active());
        assert_eq!(state.examples.rows().len(), 1);
        assert_eq!(state.examples.rows()[0].geometries.len(), 1);
        let first_gen = state.examples.generation();

        state.end_examples();
        assert!(!state.examples.is_active());
        assert!(state.examples.rows().is_empty());

        state.begin_examples(&items);
        assert!(state.examples.generation() > first_gen);
        assert_eq!(state.examples.rows().len(), 1);
    }
}
