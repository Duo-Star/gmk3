//! 导出图片的纯数据层：从 `Document` 快照构建一帧 `ExportFrame`，并编码 PNG。
//!
//! 本模块不依赖 egui/wgpu：GUI 与离屏 PNG 后端都消费同一份 `ExportFrame`，
//! 但交互画布不使用它（零额外每帧开销）。

pub mod labels;
pub mod png;

pub use crate::view::export::{CanvasSpec, ViewExportSettings};
pub use crate::view::line_style::LineStyleId;
pub use crate::view::theme::ThemeId;

use crate::canvas::prepare::prepare_draw_data;
use crate::document::Document;
use crate::scene::build::build_into;
use crate::scene::frame::{FrameStyle, SceneFrame, SceneInput};
use crate::scene::labels::CanvasLabel;
use crate::scene::state::ViewState;
use crate::scene::style::canvas_colors;

/// 调用方对文档导出预设的覆写；`Some` 会完全忽略文档中的对应设置。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ExportOverrides {
    pub canvas: Option<CanvasSpec>,
    pub theme: Option<ThemeId>,
    /// 应用级线条风格覆盖；缺省时使用启动默认 `normal`（不写入文档/DSL）。
    pub line_style: Option<LineStyleId>,
}

/// 一帧导出图片的完整 CPU 数据。
#[derive(Clone)]
pub struct ExportFrame {
    pub width_px: u32,
    pub height_px: u32,
    pub logical_size_pt: [f32; 2],
    pub pixels_per_point: f32,
    pub background: [f32; 3],
    pub dark: bool,
    pub line_style: LineStyleId,
    pub draw: crate::canvas::gpu::PreparedDrawData,
    pub labels: Vec<CanvasLabel>,
}

/// 读回的图片像素（RGBA8，sRGB/伽马空间，alpha 不透明）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl RenderedImage {
    /// 编码为 PNG 字节。
    pub fn encode_png(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        {
            let mut encoder = ::png::Encoder::new(&mut out, self.width, self.height);
            encoder.set_color(::png::ColorType::Rgba);
            encoder.set_depth(::png::BitDepth::Eight);
            let mut writer = encoder
                .write_header()
                .map_err(|e| format!("PNG 写入头失败：{e}"))?;
            writer
                .write_image_data(&self.rgba)
                .map_err(|e| format!("PNG 编码失败：{e}"))?;
            writer.finish().map_err(|e| format!("PNG 收尾失败：{e}"))?;
        }
        Ok(out)
    }
}

/// 导出失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportError {
    GeometryOutOfRange,
    ViewOutOfRange,
    NoActiveView,
    InvalidCanvas(String),
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExportError::GeometryOutOfRange => write!(f, "几何图表下标越界"),
            ExportError::ViewOutOfRange => write!(f, "视图下标越界"),
            ExportError::NoActiveView => write!(f, "几何图表没有打开的视图"),
            ExportError::InvalidCanvas(msg) => write!(f, "无效的导出画布：{msg}"),
        }
    }
}

impl std::error::Error for ExportError {}

/// 解析有效画布规格：显式覆写 > 视图 DSL 预设 > 默认 1920×1080@1。
pub fn resolve_canvas(
    view_export: ViewExportSettings,
    overrides: ExportOverrides,
) -> Result<CanvasSpec, ExportError> {
    let spec = overrides.canvas.or(view_export.canvas).unwrap_or_default();
    spec.validate()
        .map_err(|e| ExportError::InvalidCanvas(e.to_owned()))?;
    Ok(spec)
}

/// 解析有效主题：显式覆写 > 视图 DSL 预设 > 默认 Gruvbox 日间。
pub fn resolve_theme(view_export: ViewExportSettings, overrides: ExportOverrides) -> ThemeId {
    overrides.theme.or(view_export.theme).unwrap_or_default()
}

/// 解析应用级线条风格：显式覆写 > 启动默认 `normal`。
pub fn resolve_line_style(overrides: ExportOverrides) -> LineStyleId {
    overrides.line_style.unwrap_or_default()
}

/// 导出指定几何图表的指定视图。
pub fn export_geometry_view(
    doc: &Document,
    geometry_index: usize,
    view_index: usize,
    overrides: ExportOverrides,
) -> Result<ExportFrame, ExportError> {
    let geometry = doc
        .geometries()
        .get(geometry_index)
        .ok_or(ExportError::GeometryOutOfRange)?;
    let view = geometry
        .views
        .views
        .get(view_index)
        .ok_or(ExportError::ViewOutOfRange)?;
    let spec = resolve_canvas(view.export, overrides)?;
    let theme = resolve_theme(view.export, overrides);
    let line_style = resolve_line_style(overrides);
    let logical_size_pt = spec.logical_size_pt();
    let viewport_px = [spec.width_px as f32, spec.height_px as f32];
    let style = FrameStyle {
        dark: theme.dark(),
        colors: canvas_colors(theme),
        line_style,
    };
    let colors = style.colors;
    let dark = style.dark;

    // 独立快照：不触碰交互文档 / 解算缓存 / 历史；走与 GUI 相同的场景/渲染准备路径。
    let mut monkey = geometry.monkey.clone();
    monkey.solve_at(0.0);
    let neutral = ViewState::default();
    let mut scene = SceneFrame::new();
    build_into(
        &mut scene,
        &SceneInput {
            monkey: &monkey,
            view,
            viewport_px,
            pixels_per_point: spec.pixels_per_point,
            style,
            state: &neutral,
            previews: &[],
            time: 0.0,
        },
    );
    let draw = prepare_draw_data(&scene, view, &style, viewport_px, spec.pixels_per_point);
    let labels = scene.labels;

    Ok(ExportFrame {
        width_px: spec.width_px,
        height_px: spec.height_px,
        logical_size_pt,
        pixels_per_point: spec.pixels_per_point,
        background: colors.background,
        dark,
        line_style,
        draw,
        labels,
    })
}

/// 导出指定几何图表当前打开的视图（`views.active`）。
pub fn export_geometry_active_view(
    doc: &Document,
    geometry_index: usize,
    overrides: ExportOverrides,
) -> Result<ExportFrame, ExportError> {
    let geometry = doc
        .geometries()
        .get(geometry_index)
        .ok_or(ExportError::GeometryOutOfRange)?;
    let active = geometry.views.active.ok_or(ExportError::NoActiveView)?;
    if active >= geometry.views.views.len() {
        return Err(ExportError::NoActiveView);
    }
    export_geometry_view(doc, geometry_index, active, overrides)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;
    use crate::view::export::{DEFAULT_EXPORT_HEIGHT, DEFAULT_EXPORT_WIDTH, ViewExportSettings};

    fn sample_doc() -> Document {
        Document::from_dsl(
            "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 1 2\n\n[views]\nview mode=projective image=640x480@2 export_theme=atom-night\n",
        )
        .expect("解析成功")
    }

    #[test]
    fn uses_dsl_export_preset_and_round_trips() {
        let doc = sample_doc();
        let dsl = doc.export_dsl(true);
        assert!(dsl.contains("image=640x480@2"), "{dsl}");
        assert!(dsl.contains("export_theme=atom-night"), "{dsl}");
        assert!(
            dsl.contains("[views]"),
            "有导出预设时不能省略视图分区：{dsl}"
        );
        let parsed = Document::from_dsl(&dsl).expect("往返解析");
        assert_eq!(
            parsed.active_views().views[0].export,
            ViewExportSettings {
                canvas: Some(CanvasSpec {
                    width_px: 640,
                    height_px: 480,
                    pixels_per_point: 2.0,
                }),
                theme: Some(ThemeId::AtomNight),
            }
        );
    }

    #[test]
    fn build_frame_uses_preset_theme_and_size() {
        let doc = sample_doc();
        let frame = export_geometry_view(&doc, 0, 0, ExportOverrides::default()).unwrap();
        assert_eq!(frame.width_px, 640);
        assert_eq!(frame.height_px, 480);
        assert_eq!(frame.logical_size_pt, [320.0, 240.0]);
        assert_eq!(frame.pixels_per_point, 2.0);
        assert_eq!(frame.draw.uniforms.viewport_px, [640.0, 480.0]);
        assert_eq!(
            frame.background,
            crate::scene::style::canvas_colors(ThemeId::AtomNight).background
        );
        assert!(frame.dark);
        assert!(!frame.labels.is_empty(), "应包含坐标轴/对象标签");
    }

    #[test]
    fn overrides_ignore_document_preset() {
        let doc = sample_doc();
        let overrides = ExportOverrides {
            canvas: Some(CanvasSpec {
                width_px: 800,
                height_px: 600,
                pixels_per_point: 1.0,
            }),
            theme: Some(ThemeId::AtomDay),
            ..Default::default()
        };
        let frame = export_geometry_active_view(&doc, 0, overrides).unwrap();
        assert_eq!(frame.width_px, 800);
        assert_eq!(frame.logical_size_pt, [800.0, 600.0]);
        assert_eq!(
            frame.background,
            crate::scene::style::canvas_colors(ThemeId::AtomDay).background
        );
        assert!(!frame.dark);
    }

    #[test]
    fn line_style_defaults_to_normal_and_can_be_overridden() {
        let doc = sample_doc();
        let normal = export_geometry_view(&doc, 0, 0, ExportOverrides::default()).unwrap();
        assert_eq!(normal.line_style, LineStyleId::Normal);
        assert_eq!(normal.draw.uniforms.line_style, 0);
        assert!(normal.draw.uniforms.ink_freq > 0.0);

        let ink = export_geometry_view(
            &doc,
            0,
            0,
            ExportOverrides {
                line_style: Some(LineStyleId::Ink),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(ink.line_style, LineStyleId::Ink);
        assert_eq!(ink.draw.uniforms.line_style, 1);
    }

    #[test]
    fn defaults_without_preset() {
        let doc = Document::from_dsl("// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 1 2\n").unwrap();
        let frame = export_geometry_active_view(&doc, 0, ExportOverrides::default()).unwrap();
        assert_eq!(
            (frame.width_px, frame.height_px, frame.pixels_per_point),
            (DEFAULT_EXPORT_WIDTH, DEFAULT_EXPORT_HEIGHT, 1.0)
        );
        assert_eq!(
            frame.background,
            crate::scene::style::canvas_colors(ThemeId::default()).background
        );
    }

    #[test]
    fn active_view_follows_viewset_active_and_reports_missing() {
        let mut doc = Document::from_dsl("// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 1 2\n").unwrap();
        doc.active_views_mut().views[0].export.canvas = Some(CanvasSpec {
            width_px: 100,
            height_px: 50,
            pixels_per_point: 1.0,
        });
        let mut second = doc.active_views().views[0].clone();
        second.export.canvas = Some(CanvasSpec {
            width_px: 200,
            height_px: 100,
            pixels_per_point: 1.0,
        });
        doc.active_views_mut().add(second); // active = 1
        let frame = export_geometry_active_view(&doc, 0, ExportOverrides::default()).unwrap();
        assert_eq!(frame.width_px, 200);

        assert_eq!(
            export_geometry_view(&doc, 0, 9, ExportOverrides::default())
                .err()
                .unwrap(),
            ExportError::ViewOutOfRange
        );
        assert_eq!(
            export_geometry_active_view(&doc, 9, ExportOverrides::default())
                .err()
                .unwrap(),
            ExportError::GeometryOutOfRange
        );
        doc.active_views_mut().active = None;
        assert_eq!(
            export_geometry_active_view(&doc, 0, ExportOverrides::default())
                .err()
                .unwrap(),
            ExportError::NoActiveView
        );
    }

    #[test]
    fn png_encode_produces_png_signature() {
        let image = RenderedImage {
            width: 2,
            height: 1,
            rgba: vec![255, 0, 0, 255, 0, 255, 0, 255],
        };
        let png = image.encode_png().unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert!(png.windows(4).any(|w| w == b"IHDR"));
    }
}
