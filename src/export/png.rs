//! 共享的无头 PNG 导出后端：wgpu 画布 + 离屏 egui 标签 + 异步读回。
//!
//! GUI 总览预览与 CLI `gmk3-cli render` 共用这一实现；交互画布不经过这里。

use std::sync::{Arc, Mutex};

use eframe::egui_wgpu::{self, ScreenDescriptor};
use egui::epaint::text::{FontInsert, FontPriority};
use egui::{FontDefinitions, ViewportId, ViewportInfo};

use crate::canvas::renderer::CanvasGpuResources;
use crate::export::{ExportFrame, RenderedImage};

const OUTPUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// 离屏渲染错误（GPU 资源/读回等）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenderError {
    NoGpu,
    Busy,
    Gpu(String),
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RenderError::NoGpu => write!(f, "当前设备不支持离屏渲染"),
            RenderError::Busy => write!(f, "已有导出任务在进行"),
            RenderError::Gpu(msg) => write!(f, "GPU 导出失败：{msg}"),
        }
    }
}

impl std::error::Error for RenderError {}

/// 复用主界面字体定义（Jost + 已发现的系统/Android CJK 字体）给无头标签上下文。
pub fn snapshot_font_definitions(ctx: &egui::Context) -> FontDefinitions {
    let mut defs = ctx.fonts_mut(|f| f.definitions().clone());
    let discovered: Vec<FontInsert> = ctx.fonts_mut(|f| f.discovered_fonts().to_vec());
    for ins in discovered {
        if !defs.font_data.contains_key(&ins.name) {
            let name = ins.name.clone();
            defs.font_data.insert(name.clone(), Arc::new(ins.data));
            for fam in ins.families {
                let list = defs.families.entry(fam.family).or_insert_with(Vec::new);
                match fam.priority {
                    FontPriority::Highest => list.insert(0, name.clone()),
                    FontPriority::Lowest => list.push(name.clone()),
                }
            }
        }
    }
    defs
}

/// 构造一个可在当前主机完成离屏渲染的最小 wgpu 设备。
///
/// 先尝试默认适配器，再尝试软件/fallback 适配器（便于无头 CI）。
#[cfg(not(target_arch = "wasm32"))]
pub fn request_headless_device() -> Result<(wgpu::Device, wgpu::Queue), RenderError> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster_block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::default(),
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .or_else(|_| {
        pollster_block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::default(),
            compatible_surface: None,
            force_fallback_adapter: true,
            apply_limit_buckets: false,
        }))
    })
    .map_err(|_| RenderError::NoGpu)?;
    let (device, queue) = pollster_block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("gmk3_headless_export"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        memory_hints: wgpu::MemoryHints::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        trace: wgpu::Trace::Off,
    }))
    .map_err(|e| RenderError::Gpu(e.to_string()))?;
    Ok((device, queue))
}

/// 兼容测试/GUI 总览预览的便捷封装：无适配器返回 `None`。
#[cfg(not(target_arch = "wasm32"))]
pub fn create_headless_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    request_headless_device().ok()
}

/// 极简阻塞执行（仅用于构造 headless 设备，不进入交互热路径）。
#[cfg(not(target_arch = "wasm32"))]
fn pollster_block_on<F: std::future::Future>(mut fut: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

    fn noop_raw() -> RawWaker {
        fn clone(_: *const ()) -> RawWaker {
            noop_raw()
        }
        fn noop(_: *const ()) {}
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    // SAFETY: 空 waker 不访问指针，满足 RawWaker 合约。
    let waker = unsafe { Waker::from_raw(noop_raw()) };
    let mut cx = Context::from_waker(&waker);
    let mut fut = unsafe { std::pin::Pin::new_unchecked(&mut fut) };
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(out) => return out,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

/// 渲染到离屏纹理后尚未完成的读回任务。
pub struct PendingExport {
    buffer: wgpu::Buffer,
    _texture: wgpu::Texture,
    width: u32,
    height: u32,
    padded_row: u32,
    status: Arc<Mutex<Option<Result<(), String>>>>,
}

impl PendingExport {
    fn try_finish(self) -> Option<Result<RenderedImage, RenderError>> {
        let done = self.status.lock().ok()?.clone()?;
        let out = match done {
            Err(e) => Err(RenderError::Gpu(e)),
            Ok(()) => {
                let slice = self.buffer.slice(..);
                let data = match slice.get_mapped_range() {
                    Ok(v) => v,
                    Err(e) => return Some(Err(RenderError::Gpu(format!("读取映射缓冲失败：{e}")))),
                };
                let w = self.width as usize;
                let h = self.height as usize;
                let row_bytes = w * 4;
                let padded = self.padded_row as usize;
                let mut rgba = Vec::with_capacity(w * h * 4);
                for row in 0..h {
                    let start = row * padded;
                    rgba.extend_from_slice(&data[start..start + row_bytes]);
                }
                drop(data);
                self.buffer.unmap();
                Ok(RenderedImage {
                    width: self.width,
                    height: self.height,
                    rgba,
                })
            }
        };
        Some(out)
    }
}

struct OffscreenRenderer {
    canvas: CanvasGpuResources,
    egui_renderer: egui_wgpu::Renderer,
    label_ctx: egui::Context,
}

impl OffscreenRenderer {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, font_defs: FontDefinitions) -> Self {
        let canvas = CanvasGpuResources::new(device, queue, OUTPUT_FORMAT);
        let egui_renderer =
            egui_wgpu::Renderer::new(device, OUTPUT_FORMAT, egui_wgpu::RendererOptions::default());
        let label_ctx = egui::Context::default();
        label_ctx.set_fonts(font_defs);
        Self {
            canvas,
            egui_renderer,
            label_ctx,
        }
    }

    fn start(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &ExportFrame,
    ) -> Result<PendingExport, RenderError> {
        let width = frame.width_px;
        let height = frame.height_px;
        if width == 0 || height == 0 {
            return Err(RenderError::Gpu("导出尺寸为 0".to_owned()));
        }
        let limits = device.limits();
        if width > limits.max_texture_dimension_2d || height > limits.max_texture_dimension_2d {
            return Err(RenderError::Gpu("导出尺寸超过设备纹理上限".to_owned()));
        }

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("gmk3_export_target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OUTPUT_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        self.canvas.upload(device, queue, &frame.draw);

        // 1. 画布层（清屏 -> 网格/轴/曲线/点）
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("gmk3_export_encoder"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gmk3_export_canvas_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: frame.background[0] as f64,
                            g: frame.background[1] as f64,
                            b: frame.background[2] as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.canvas.draw(&mut pass);
        }

        // 2. 无头 egui 标签层（与主界面共用 draw_canvas_labels）
        let rect = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(frame.logical_size_pt[0], frame.logical_size_pt[1]),
        );
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(rect);
        raw.max_texture_side = Some(limits.max_texture_dimension_2d as usize);
        raw.viewports.insert(
            ViewportId::ROOT,
            ViewportInfo {
                native_pixels_per_point: Some(frame.pixels_per_point),
                ..Default::default()
            },
        );
        let labels = &frame.labels;
        let mut full_output = self.label_ctx.run_ui(raw, |ui| {
            let painter = ui.painter_at(rect);
            crate::export::labels::draw_canvas_labels(&painter, rect, labels);
        });
        let ppp = full_output.pixels_per_point;
        let mut to_free = Vec::new();
        for (id, deltas) in &full_output.textures_delta.set {
            for delta in deltas {
                self.egui_renderer.update_texture(device, queue, *id, delta);
            }
        }
        for id in &full_output.textures_delta.free {
            to_free.push(*id);
        }
        full_output.textures_delta.clear();
        let clipped = self.label_ctx.tessellate(full_output.shapes, ppp);

        let screen = ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: ppp,
        };
        let extra_cmds =
            self.egui_renderer
                .update_buffers(device, queue, &mut encoder, &clipped, &screen);
        if !clipped.is_empty() {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("gmk3_export_labels_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.egui_renderer.render(&mut pass, &clipped, &screen);
        }

        // 3. 读回：按 256 字节对齐行拷贝，回调完成后由 poll 剥离 padding。
        let padded_row = ((width * 4 + 255) / 256) * 256;
        let buffer_size = u64::from(padded_row) * u64::from(height);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gmk3_export_readback"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        queue.submit(
            extra_cmds
                .into_iter()
                .chain(std::iter::once(encoder.finish())),
        );
        for id in to_free {
            self.egui_renderer.free_texture(&id);
        }

        let status: Arc<Mutex<Option<Result<(), String>>>> = Arc::new(Mutex::new(None));
        let status_cb = Arc::clone(&status);
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |res| {
            if let Ok(mut slot) = status_cb.lock() {
                *slot = Some(res.map_err(|e| e.to_string()));
            }
        });

        Ok(PendingExport {
            buffer,
            _texture: texture,
            width,
            height,
            padded_row,
            status,
        })
    }
}

/// 懒创建离屏渲染器、管理单个异步导出任务。
pub struct ExportGpu {
    device: Option<wgpu::Device>,
    queue: Option<wgpu::Queue>,
    renderer: Option<OffscreenRenderer>,
    pending: Option<PendingExport>,
}

impl ExportGpu {
    pub fn new(device: Option<wgpu::Device>, queue: Option<wgpu::Queue>) -> Self {
        Self {
            device,
            queue,
            renderer: None,
            pending: None,
        }
    }

    pub fn available(&self) -> bool {
        self.device.is_some() && self.queue.is_some()
    }

    pub fn is_busy(&self) -> bool {
        self.pending.is_some()
    }

    /// 提交一帧导出（仅当没有进行中的任务）。字体仅在首次创建离屏标签上下文时获取。
    pub fn start(
        &mut self,
        frame: &ExportFrame,
        font_defs: impl FnOnce() -> FontDefinitions,
    ) -> Result<(), RenderError> {
        if self.pending.is_some() {
            return Err(RenderError::Busy);
        }
        let device = self.device.as_ref().ok_or(RenderError::NoGpu)?.clone();
        let queue = self.queue.as_ref().ok_or(RenderError::NoGpu)?.clone();
        if self.renderer.is_none() {
            self.renderer = Some(OffscreenRenderer::new(&device, &queue, font_defs()));
        }
        let pending = self
            .renderer
            .as_mut()
            .unwrap()
            .start(&device, &queue, frame)?;
        self.pending = Some(pending);
        Ok(())
    }

    /// 推进/检查当前任务；返回 `Some` 时任务完成并已释放资源。
    pub fn poll(&mut self) -> Option<Result<RenderedImage, RenderError>> {
        let Some(pending) = self.pending.as_ref() else {
            return None;
        };
        // 驱动本帧之前提交的 GPU 工作完成（原生端需要 poll 才会触发 map 回调）。
        if let Some(device) = self.device.as_ref() {
            let _ = device.poll(wgpu::PollType::Poll);
        }
        let done = {
            let slot = pending.status.lock().ok()?;
            slot.is_some()
        };
        if !done {
            return None;
        }
        let pending = self.pending.take()?;
        pending.try_finish()
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::export::export_geometry_view;

    fn render_once(gpu: &mut ExportGpu, ctx: &egui::Context, frame: &ExportFrame) -> RenderedImage {
        gpu.start(frame, || snapshot_font_definitions(ctx))
            .expect("启动离屏渲染");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            if let Some(res) = gpu.poll() {
                return res.expect("读回成功");
            }
            assert!(std::time::Instant::now() < deadline, "离屏渲染超时");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    #[test]
    fn offscreen_render_produces_valid_image_with_labels_and_scale() {
        let Some((device, queue)) = create_headless_device() else {
            eprintln!("跳过离屏渲染测试：无可用 wgpu 适配器");
            return;
        };
        let ctx = egui::Context::default();
        crate::canvas::fonts::install(&ctx);
        let doc = crate::document::Document::from_dsl(
            "// gmk3 0.0.5\n// test\n[geometry]\na: d_xy_f_f 1 2\nb: d_xy_f_f 3 4\nc: l_join_d_d a b\n\n[views]\nview mode=projective image=320x240@1 export_theme=gruvbox-day\n",
        )
        .unwrap();
        let frame = export_geometry_view(&doc, 0, 0, Default::default()).unwrap();
        assert!(!frame.labels.is_empty(), "应产生标签");
        let mut gpu = ExportGpu::new(Some(device), Some(queue));

        let image = render_once(&mut gpu, &ctx, &frame);
        assert_eq!((image.width, image.height), (320, 240));
        assert_eq!(image.rgba.len(), 320 * 240 * 4);
        assert_eq!(image.rgba[3], 255);
        let has_varied = image
            .rgba
            .chunks_exact(4)
            .any(|p| p[..3] != image.rgba[..3]);
        assert!(has_varied, "渲染结果不应是纯色");

        // 去掉标签后重渲染：像素应明显不同，证明确实画了文字。
        let mut no_labels = frame.clone();
        no_labels.labels.clear();
        let image_no_labels = render_once(&mut gpu, &ctx, &no_labels);
        let diff = image
            .rgba
            .chunks_exact(4)
            .zip(image_no_labels.rgba.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        // IM Fell Great Primer 字形较细，320×240 下两个点标签的可见差异约 20+ 像素。
        assert!(diff > 20, "标签应产生可见像素差异，实际 diff={diff}");
        assert_ne!(image, image_no_labels);

        // 同像素尺寸、@2 密度：画布几何相同但标签应更大/不同（验证无头 ppp 生效）。
        let doc2 = crate::document::Document::from_dsl(
            "// gmk3 0.0.5\n// test\n[geometry]\na: d_xy_f_f 1 2\nb: d_xy_f_f 3 4\nc: l_join_d_d a b\n\n[views]\nview mode=projective image=320x240@2 export_theme=gruvbox-day\n",
        )
        .unwrap();
        let frame2 = export_geometry_view(&doc2, 0, 0, Default::default()).unwrap();
        assert_eq!(frame2.pixels_per_point, 2.0);
        let image2 = render_once(&mut gpu, &ctx, &frame2);
        let diff2 = image
            .rgba
            .chunks_exact(4)
            .zip(image2.rgba.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        assert!(diff2 > 30, "@2 标签应按 ppp 放大，实际 diff={diff2}");

        let png = image.encode_png().expect("PNG 编码");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
