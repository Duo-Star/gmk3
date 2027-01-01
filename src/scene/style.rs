// src/canvas/styles.rs
//! 场景/画布的具体外观样式（由 DSL 样式属性解析而来）。
//!
//! 只依赖 `view::ThemeId` 的纯标识，不依赖 monkey/egui/wgpu；场景层与渲染后端共用。

/// 点形状（与 DSL 点形状语义一一对应）：
/// `solid` 实心圆；`hollow` 空心圆环；`cross`（DSL `dashed`）十字；
/// `dotted` 缩小实心点。着色器编号见变体顺序（0 起）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DotShape {
    #[default]
    Solid,
    Hollow,
    Cross,
    Dotted,
}

impl DotShape {
    /// 供点着色器使用的形状编号（与 WGSL 分支一致）。
    #[inline]
    pub fn shader_code(self) -> u32 {
        match self {
            DotShape::Solid => 0,
            DotShape::Hollow => 1,
            DotShape::Cross => 2,
            DotShape::Dotted => 3,
        }
    }
}

/// 线 / 圆锥曲线形状。本轮渲染仅实现 `Solid`（dashed/dotted/hollow
/// 需要弧长虚线分段，下一轮落地），字段先行对齐 DSL。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LineShape {
    #[default]
    Solid,
    Dashed,
    Dotted,
    Hollow,
}

/// 点样式。每个对象必然拥有名称（`label`），`label_visible` 控制标签是否显示。
#[derive(Clone, Debug)]
pub struct DotStyle {
    pub color: [f32; 4],
    pub radius_px: f32,
    pub shape: DotShape,
    pub label: String,
    pub label_visible: bool,
    pub selected: bool,
    pub visible: bool,
}

impl Default for DotStyle {
    fn default() -> Self {
        Self {
            color: [1.0, 1.0, 1.0, 1.0],
            radius_px: 3.8,
            shape: DotShape::Solid,
            label: String::new(),
            label_visible: true,
            selected: false,
            visible: true,
        }
    }
}

/// 骈点样式（同点样式；本轮骈点绘制不变）。
#[derive(Clone, Debug)]
pub struct DdotStyle {
    pub color: [f32; 4],
    pub radius_px: f32,
    pub shape: DotShape,
    pub label: String,
    pub label_visible: bool,
    pub selected: bool,
    pub visible: bool,
    /// 复合对象配对指示线主曲线线宽（逻辑 pt，随 DSL 粗细倍率缩放；GMK2 为 2.5*size）。
    pub wave_width_px: f32,
}

impl Default for DdotStyle {
    fn default() -> Self {
        Self {
            color: [1.0, 1.0, 1.0, 1.0],
            radius_px: 3.8,
            shape: DotShape::Solid,
            label: String::new(),
            label_visible: true,
            selected: false,
            visible: true,
            wave_width_px: 2.5,
        }
    }
}

/// 直线样式。
#[derive(Clone, Debug)]
pub struct LineStyle {
    pub color: [f32; 4],
    pub width_px: f32,
    pub shape: LineShape,
    /// 油墨线条噪声的确定性相位（按对象 id 派生；不进入 DSL）。
    pub stroke_seed: f32,
    /// 是否允许油墨风格作用于该笔画（选中光晕等非几何层设为 false）。
    pub ink: bool,
    pub label: String,
    pub label_visible: bool,
    pub selected: bool,
    pub visible: bool,
}

impl Default for LineStyle {
    fn default() -> Self {
        Self {
            color: [1.0, 1.0, 1.0, 1.0],
            width_px: 1.6,
            shape: LineShape::Solid,
            stroke_seed: 0.0,
            ink: true,
            label: String::new(),
            label_visible: true,
            selected: false,
            visible: true,
        }
    }
}

/// 圆锥曲线样式（同直线）。
#[derive(Clone, Debug)]
pub struct ConicStyle {
    pub color: [f32; 4],
    pub width_px: f32,
    pub shape: LineShape,
    /// 油墨线条噪声的确定性相位（按对象 id 派生；不进入 DSL）。
    pub stroke_seed: f32,
    /// 是否允许油墨风格作用于该笔画（选中光晕等非几何层设为 false）。
    pub ink: bool,
    pub label: String,
    pub label_visible: bool,
    pub selected: bool,
    pub visible: bool,
}

impl Default for ConicStyle {
    fn default() -> Self {
        Self {
            color: [1.0, 1.0, 1.0, 1.0],
            width_px: 1.6,
            shape: LineShape::Solid,
            stroke_seed: 0.0,
            ink: true,
            label: String::new(),
            label_visible: true,
            selected: false,
            visible: true,
        }
    }
}

// ---------------------------------------------------------------------------
// 画布底图配色（背景 / 网格 / 坐标轴 / 标签 / 边框）
// ---------------------------------------------------------------------------

/// 画布底图配色，随日间 / 夜间主题切换（`CanvasColors::for_theme`）。
///
/// 注意：对象（点 / 线 / 曲线）的颜色由 monkey 层的色板按主题解析，
/// 不在此处。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasColors {
    /// 画布背景（sRGB，不透明）。
    pub background: [f32; 3],
    /// 次网格线颜色。
    pub grid_minor: [f32; 4],
    /// 主网格线颜色。
    pub grid_major: [f32; 4],
    /// 坐标轴颜色。
    pub axis: [f32; 4],
    /// 复仿射视图正方体框架灰色棱线颜色（与网格线区分，但不与坐标轴同黑）。
    pub complex_frame: [f32; 4],
    /// 坐标轴刻度数字颜色。
    pub tick_label: [f32; 4],
    /// 坐标轴名称（X / Y）颜色。
    pub axis_name: [f32; 4],
    /// 画布边框灰阶（0..=255）。
    pub border_gray: u8,
    /// 灭线（无穷远直线）颜色：细核心线 + 光晕同色。
    pub horizon: [f32; 4],
}

impl CanvasColors {
    /// Atom 夜间（原始黑白画布）。
    pub const DARK: Self = Self {
        background: [0.0, 0.0, 0.0],
        grid_minor: [0.16, 0.16, 0.17, 1.0],
        grid_major: [0.30, 0.30, 0.32, 1.0],
        axis: [0.7, 0.7, 0.7, 1.0],
        complex_frame: [0.52, 0.52, 0.55, 1.0],
        tick_label: [0.78, 0.78, 0.80, 0.92],
        axis_name: [0.92, 0.92, 0.94, 0.96],
        border_gray: 50,
        horizon: [1.0, 1.0, 1.0, 1.0],
    };

    /// Atom 日间（原始黑白画布）。
    pub const LIGHT: Self = Self {
        background: [0.97, 0.97, 0.98],
        grid_minor: [0.88, 0.88, 0.90, 1.0],
        grid_major: [0.75, 0.75, 0.78, 1.0],
        axis: [0.36, 0.36, 0.40, 1.0],
        complex_frame: [0.50, 0.50, 0.54, 1.0],
        tick_label: [0.33, 0.33, 0.36, 0.92],
        axis_name: [0.15, 0.15, 0.18, 0.96],
        border_gray: 200,
        horizon: [0.64, 0.64, 0.68, 1.0],
    };

    /// Gruvbox 夜间（更黑，仍保留一点暖调）。
    pub const GRUVBOX_DARK: Self = Self {
        background: [0.06, 0.055, 0.045],
        grid_minor: [0.12, 0.115, 0.105, 1.0],
        grid_major: [0.22, 0.21, 0.19, 1.0],
        axis: [0.70, 0.66, 0.58, 1.0],
        complex_frame: [0.50, 0.47, 0.41, 1.0],
        tick_label: [0.75, 0.71, 0.62, 0.92],
        axis_name: [0.92, 0.87, 0.76, 0.96],
        border_gray: 44,
        horizon: [1.0, 0.92, 0.72, 1.0],
    };

    /// Gruvbox 日间（暖米色，介于纯白与暖黄之间）。
    pub const GRUVBOX_LIGHT: Self = Self {
        background: [0.966, 0.947, 0.902],
        grid_minor: [0.885, 0.865, 0.82, 1.0],
        grid_major: [0.84, 0.815, 0.765, 1.0],
        axis: [0.39, 0.365, 0.32, 1.0],
        complex_frame: [0.56, 0.53, 0.47, 1.0],
        tick_label: [0.365, 0.34, 0.30, 0.92],
        axis_name: [0.175, 0.16, 0.135, 0.96],
        border_gray: 202,
        horizon: [0.68, 0.65, 0.60, 1.0],
    };

    /// Atom 家族按亮暗取色。
    pub fn for_theme(dark: bool) -> Self {
        if dark { Self::DARK } else { Self::LIGHT }
    }

    /// Gruvbox 家族按亮暗取色。
    pub fn gruvbox(dark: bool) -> Self {
        if dark {
            Self::GRUVBOX_DARK
        } else {
            Self::GRUVBOX_LIGHT
        }
    }
}

/// 主题标识 → 画布底图配色。
pub const fn canvas_colors(theme: crate::view::ThemeId) -> CanvasColors {
    use crate::view::ThemeId;
    match theme {
        ThemeId::GruvboxNight => CanvasColors::GRUVBOX_DARK,
        ThemeId::GruvboxDay => CanvasColors::GRUVBOX_LIGHT,
        ThemeId::AtomNight => CanvasColors::DARK,
        ThemeId::AtomDay => CanvasColors::LIGHT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::ThemeId;

    #[test]
    fn theme_canvas_colors_follow_dark_flag() {
        for id in ThemeId::ALL {
            let dark_bg = canvas_colors(id).background.iter().sum::<f32>() < 1.5;
            assert_eq!(dark_bg, id.dark(), "{id:?}");
        }
    }
}
