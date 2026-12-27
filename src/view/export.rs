//! 视图的导出设置（仅影响导出图片，不影响交互画布）。
//!
//! 这些类型保持纯 Rust，不依赖 egui/wgpu，可随 `.gmk3` 视图行往返。

/// 默认导出尺寸：1920×1080 @1x。
pub const DEFAULT_EXPORT_WIDTH: u32 = 1920;
pub const DEFAULT_EXPORT_HEIGHT: u32 = 1080;
pub const DEFAULT_EXPORT_SCALE: f32 = 1.0;

/// 单边尺寸上限（同时受运行设备 max_texture_dimension_2d 约束）。
pub const MAX_EXPORT_DIMENSION: u32 = 8192;
/// 像素总数上限（8K 约 33.2M），防止一次导出耗尽显存。
pub const MAX_EXPORT_PIXELS: u64 = 33_554_432;
/// 逻辑像素密度上限。
pub const MAX_EXPORT_SCALE: f32 = 8.0;

/// 一次导出使用的画布规格。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasSpec {
    /// 最终图片像素宽。
    pub width_px: u32,
    /// 最终图片像素高。
    pub height_px: u32,
    /// 逻辑点 → 像素的缩放（类似屏幕 DPI / pixels_per_point）。
    pub pixels_per_point: f32,
}

impl Default for CanvasSpec {
    fn default() -> Self {
        Self {
            width_px: DEFAULT_EXPORT_WIDTH,
            height_px: DEFAULT_EXPORT_HEIGHT,
            pixels_per_point: DEFAULT_EXPORT_SCALE,
        }
    }
}

impl CanvasSpec {
    /// 逻辑画布尺寸（pt）= 像素尺寸 / pixels_per_point。
    pub fn logical_size_pt(self) -> [f32; 2] {
        [
            self.width_px as f32 / self.pixels_per_point,
            self.height_px as f32 / self.pixels_per_point,
        ]
    }

    /// 校验规格是否可渲染。
    pub fn validate(self) -> Result<(), &'static str> {
        if self.width_px == 0 || self.height_px == 0 {
            return Err("导出尺寸必须大于 0");
        }
        if self.width_px > MAX_EXPORT_DIMENSION || self.height_px > MAX_EXPORT_DIMENSION {
            return Err("导出尺寸超过单边上限");
        }
        if u64::from(self.width_px) * u64::from(self.height_px) > MAX_EXPORT_PIXELS {
            return Err("导出像素总数超过上限");
        }
        if !self.pixels_per_point.is_finite()
            || self.pixels_per_point <= 0.0
            || self.pixels_per_point > MAX_EXPORT_SCALE
        {
            return Err("导出缩放无效");
        }
        Ok(())
    }

    /// DSL token：`WxH@scale`（省略 `@scale` 时为 1）。
    pub fn parse_token(s: &str) -> Option<Self> {
        let (dims, scale) = match s.split_once('@') {
            Some((d, sc)) => {
                let ppp: f32 = sc.parse().ok()?;
                (d, ppp)
            }
            None => (s, 1.0_f32),
        };
        let (w, h) = dims.split_once(['x', 'X'])?;
        let width_px = w.parse::<u32>().ok()?;
        let height_px = h.parse::<u32>().ok()?;
        let spec = Self {
            width_px,
            height_px,
            pixels_per_point: scale,
        };
        spec.validate().ok()?;
        Some(spec)
    }

    /// 序列化为 DSL token。
    pub fn format_token(self) -> String {
        format!(
            "{}x{}@{}",
            self.width_px, self.height_px, self.pixels_per_point
        )
    }
}

/// 单个视图的导出预设；字段缺省表示沿用调用方默认/覆写。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewExportSettings {
    pub canvas: Option<CanvasSpec>,
    pub theme: Option<crate::view::ThemeId>,
}

impl ViewExportSettings {
    pub fn is_empty(&self) -> bool {
        self.canvas.is_none() && self.theme.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvas_spec_token_round_trip() {
        let spec = CanvasSpec {
            width_px: 1280,
            height_px: 720,
            pixels_per_point: 2.0,
        };
        assert_eq!(spec.validate(), Ok(()));
        assert_eq!(CanvasSpec::parse_token("1280x720@2"), Some(spec));
        assert_eq!(CanvasSpec::parse_token(&spec.format_token()), Some(spec));
        assert_eq!(spec.logical_size_pt(), [640.0, 360.0]);
        assert_eq!(
            CanvasSpec::parse_token("1280x720"),
            Some(CanvasSpec {
                width_px: 1280,
                height_px: 720,
                pixels_per_point: 1.0
            })
        );
    }

    #[test]
    fn canvas_spec_rejects_invalid_values() {
        for bad in [
            "",
            "0x100",
            "100x0",
            "100",
            "100x100@0",
            "100x100@nan",
            "99999x100",
            "1920x1080@9",
            "10x10@x",
        ] {
            assert!(CanvasSpec::parse_token(bad).is_none(), "应拒绝 {bad}");
        }
        assert!(
            CanvasSpec {
                width_px: 8192,
                height_px: 8192,
                pixels_per_point: 1.0
            }
            .validate()
            .is_err()
        );
    }
}
