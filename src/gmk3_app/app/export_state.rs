//! 导出运行时状态：GPU 离屏任务、总览预览缓存与刷新节流。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::export::png::{ExportGpu, RenderError};
use crate::export::{ExportError, ExportOverrides, RenderedImage};
use crate::view::export::CanvasSpec;
use crate::view::line_style::LineStyleId;
use crate::view::theme::ThemeId;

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

#[derive(Default)]
pub(crate) struct PreviewEntry {
    pub key: Option<PreviewKey>,
    pub texture: Option<egui::TextureHandle>,
    /// `None` 表示可正常渲染/已有图；`Some(())` 表示不可用（如无视图）。
    pub failed: bool,
}

/// 总览预览状态：按几何下标缓存，只在总览可见时排队任务（单任务串行）。
#[derive(Default)]
pub(crate) struct OverviewPreviews {
    entries: Vec<PreviewEntry>,
    pending_key: Option<PreviewKey>,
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

    fn set_ready(&mut self, key: PreviewKey, texture: egui::TextureHandle) {
        if key.generation != self.generation {
            return;
        }
        if let Some(entry) = self.entries.get_mut(key.geometry_index) {
            entry.key = Some(key);
            entry.texture = Some(texture);
            entry.failed = false;
        }
    }

    fn set_failed(&mut self, key: PreviewKey) {
        if key.generation != self.generation {
            return;
        }
        if let Some(entry) = self.entries.get_mut(key.geometry_index) {
            entry.key = Some(key);
            entry.texture = None;
            entry.failed = true;
        }
    }
}

/// App 侧导出服务：当前只有总览预览消费；后续文件导出可复用同一 GPU 队列。
pub(crate) struct ExportState {
    pub(crate) gpu: ExportGpu,
    pub(crate) overview: OverviewPreviews,
}

impl ExportState {
    pub(crate) fn new(device: Option<wgpu::Device>, queue: Option<wgpu::Queue>) -> Self {
        Self {
            gpu: ExportGpu::new(device, queue),
            overview: OverviewPreviews::default(),
        }
    }

    pub(crate) fn request_overview_refresh(&mut self) {
        self.overview.request_refresh();
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.gpu.is_busy()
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
        self.overview
            .entry(index)
            .is_some_and(|e| e.key.as_ref() == Some(key))
    }

    /// 尝试为指定几何下标启动预览渲染；若已有任务/缓存命中/出错会安静返回。
    pub(crate) fn start_overview_preview(
        &mut self,
        ctx: &egui::Context,
        doc: &crate::document::Document,
        index: usize,
        key: PreviewKey,
    ) {
        if self.gpu.is_busy() || self.overview.pending_key.is_some() {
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
                self.overview.pending_key = Some(key);
            }
            Err(RenderError::Busy) => {}
            Err(_) => {
                self.overview.set_failed(key);
            }
        }
    }

    /// 每帧推进离屏任务；完成后把总览预览上传为 egui 纹理。
    pub(crate) fn poll(&mut self, ctx: &egui::Context, overview_visible: bool) {
        let Some(result) = self.gpu.poll() else {
            return;
        };
        let Some(key) = self.overview.pending_key.take() else {
            return;
        };
        if !overview_visible || key.generation != self.overview.generation {
            // 已离开总览或已请求刷新：结果作废，下一次显示重新生成。
            return;
        }
        match result {
            Ok(image) => {
                let texture = upload_preview_texture(ctx, &key, &image);
                self.overview.set_ready(key, texture);
            }
            Err(_) => {
                self.overview.set_failed(key);
            }
        }
    }
}

fn upload_preview_texture(
    ctx: &egui::Context,
    key: &PreviewKey,
    image: &RenderedImage,
) -> egui::TextureHandle {
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [image.width as usize, image.height as usize],
        &image.rgba,
    );
    let mut hasher = DefaultHasher::new();
    key.geometry_index.hash(&mut hasher);
    key.generation.hash(&mut hasher);
    let name = format!("gmk3_overview_preview_{:x}", hasher.finish());
    ctx.load_texture(name, color, egui::TextureOptions::LINEAR)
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
}
