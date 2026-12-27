//! wgpu 顶点/实例布局与线段挤出：仅渲染后端使用。

/// 沿像素法线方向将线段挤出为 2 个三角形（6 个顶点）
#[allow(clippy::too_many_arguments)]
pub fn extrude_line_quad(
    p0: [f32; 2],
    p1: [f32; 2],
    w_px: f32,
    h_px: f32,
    half_width_px: f32,
    color: [f32; 4],
    stroke_seed: f32,
    out: &mut Vec<LineVertex>,
) {
    let half_w = 0.5 * w_px;
    let half_h = 0.5 * h_px;

    let dx_px = (p1[0] - p0[0]) * half_w;
    let dy_px = (p1[1] - p0[1]) * half_h;
    let len_px = (dx_px * dx_px + dy_px * dy_px).sqrt();
    if len_px < 1e-4 {
        return;
    }

    let nx_px = -dy_px / len_px;
    let ny_px = dx_px / len_px;

    let half_ext_px = half_width_px + 1.0;
    let off_x = nx_px * half_ext_px / half_w;
    let off_y = ny_px * half_ext_px / half_h;

    let v0_pos = LineVertex {
        pos_ndc: [p0[0] + off_x, p0[1] + off_y],
        edge_dist_px: half_ext_px,
        half_width_px,
        color,
        stroke_seed,
    };
    let v0_neg = LineVertex {
        pos_ndc: [p0[0] - off_x, p0[1] - off_y],
        edge_dist_px: -half_ext_px,
        half_width_px,
        color,
        stroke_seed,
    };
    let v1_pos = LineVertex {
        pos_ndc: [p1[0] + off_x, p1[1] + off_y],
        edge_dist_px: half_ext_px,
        half_width_px,
        color,
        stroke_seed,
    };
    let v1_neg = LineVertex {
        pos_ndc: [p1[0] - off_x, p1[1] - off_y],
        edge_dist_px: -half_ext_px,
        half_width_px,
        color,
        stroke_seed,
    };

    out.extend_from_slice(&[v0_pos, v1_pos, v0_neg, v0_neg, v1_pos, v1_neg]);
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CanvasUniforms {
    pub viewport_px: [f32; 2],
    /// 网格模式：0 空白 / 1 仅主要网格 / 2 主要+次要网格 / 3 点状网格 / 4 正三角网格
    pub grid_mode: u32,
    pub minor_line_px: f32,
    /// NDC -> 次网格单位坐标系的 3x3 逆变换矩阵（按列存储，xyz 有效）
    pub grid_inv_col0: [f32; 4],
    pub grid_inv_col1: [f32; 4],
    pub grid_inv_col2: [f32; 4],
    pub grid_minor_color: [f32; 4],
    pub grid_major_color: [f32; 4],
    pub major_line_px: f32,
    pub major_every: f32,
    pub show_horizon: u32,
    /// 灭线核心细线半宽（px）
    pub horizon_line_px: f32,
    /// 灭线光晕高斯宽度（px）
    pub horizon_glow_px: f32,
    /// 视图类型：0 = Projective（平面），1 = Compact（压缩圆盘）
    pub view_kind: u32,
    /// 对齐保留字段（保持后续 vec4 字段 16 字节对齐；无语义）
    pub _pad_compact: u32,
    /// Compact：radius / minor_step
    pub compact_radius_grid: f32,
    /// 归一化 NDC 灭线系数 `a·x + b·y + c = 0`（|(a,b)| = 1），w 未用
    pub horizon_abc: [f32; 4],
    pub horizon_color: [f32; 4],
    /// Compact：xyz = e1, w = disk_rx (NDC)
    pub compact_e1: [f32; 4],
    /// Compact：xyz = e2, w = disk_ry (NDC)
    pub compact_e2: [f32; 4],
    /// Compact：xyz = normal, w = unused
    pub compact_normal: [f32; 4],
    /// Compact：xy = (center - snap) / minor_step, zw = unused
    pub compact_grid_shift: [f32; 4],
    /// Compact：旧无穷远线颜色
    pub compact_old_inf_color: [f32; 4],
    /// Compact：圆盘外部遮罩底色
    pub compact_outer_bg: [f32; 4],
    /// 线条风格：0 = normal，1 = ink
    pub line_style: u32,
    /// 逻辑点 → 物理像素（ink 粗糙度幅度按逻辑像素设定）
    pub pixels_per_point: f32,
    /// 世界坐标 → 油墨噪声单元频率（按当前视图尺度换算，保持屏幕密度一致）
    pub ink_freq: f32,
    /// 对齐保留字段
    pub _pad_style: f32,
    /// Compact：xy = 球心世界坐标，z = 球半径
    pub compact_world: [f32; 4],
    /// Projective：NDC → 世界齐次 3x3 逆变换（按列存储）
    pub world_inv_col0: [f32; 4],
    pub world_inv_col1: [f32; 4],
    pub world_inv_col2: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LineVertex {
    pub pos_ndc: [f32; 2],
    pub edge_dist_px: f32,
    pub half_width_px: f32,
    pub color: [f32; 4],
    pub stroke_seed: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ConicInstance {
    pub quad_abc: [f32; 3],
    pub quad_def: [f32; 3],
    pub half_width_px: f32,
    pub color: [f32; 4],
    pub stroke_seed: f32,
}

/// 压缩视图曲线实例（统一承载球面上的弯曲直线与圆锥曲线）：
/// `f(q) = qᵀ Q_q q + l_q · q = 0`。
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CompactCurveInstance {
    pub quad_abc: [f32; 3],
    pub quad_def: [f32; 3],
    pub linear_xyz: [f32; 3],
    pub half_width_px: f32,
    pub color: [f32; 4],
    pub stroke_seed: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PointInstance {
    pub center_ndc: [f32; 2],
    pub radius_px: f32,
    pub color: [f32; 4],
    /// 形状编号（见 `DotShape::shader_code`）：0 实心圆 1 空心圆环 2 十字 3 小圆。
    pub shape: u32,
    /// 选中态：绘制同色半透明光晕 + 边缘细环。
    pub selected: u32,
}

#[derive(Clone)]
pub struct PreparedDrawData {
    pub uniforms: CanvasUniforms,
    /// 坐标轴顶点数（Projective：直线缓冲前段为坐标轴）
    pub axis_vertex_count: usize,
    pub line_vertices: Vec<LineVertex>,
    pub conic_instances: Vec<ConicInstance>,
    /// Compact：前 `compact_axis_count` 条为坐标轴，其后为用户直线与圆锥曲线
    pub compact_axis_count: usize,
    pub compact_curve_instances: Vec<CompactCurveInstance>,
    pub point_instances: Vec<PointInstance>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    /// Rust 与 WGSL 的 uniform 结构布局必须逐字段一致
    /// （WGSL vec4 对齐 16，Rust `[f32;4]` 对齐 4，偏移靠显式 padding 保证）。
    #[test]
    fn canvas_uniforms_layout_matches_wgsl() {
        assert_eq!(size_of::<CanvasUniforms>(), 336);
        assert_eq!(offset_of!(CanvasUniforms, viewport_px), 0);
        assert_eq!(offset_of!(CanvasUniforms, grid_mode), 8);
        assert_eq!(offset_of!(CanvasUniforms, grid_inv_col0), 16);
        assert_eq!(offset_of!(CanvasUniforms, grid_inv_col1), 32);
        assert_eq!(offset_of!(CanvasUniforms, grid_inv_col2), 48);
        assert_eq!(offset_of!(CanvasUniforms, grid_minor_color), 64);
        assert_eq!(offset_of!(CanvasUniforms, grid_major_color), 80);
        assert_eq!(offset_of!(CanvasUniforms, major_line_px), 96);
        assert_eq!(offset_of!(CanvasUniforms, major_every), 100);
        assert_eq!(offset_of!(CanvasUniforms, show_horizon), 104);
        assert_eq!(offset_of!(CanvasUniforms, horizon_line_px), 108);
        assert_eq!(offset_of!(CanvasUniforms, horizon_glow_px), 112);
        assert_eq!(offset_of!(CanvasUniforms, view_kind), 116);
        assert_eq!(offset_of!(CanvasUniforms, _pad_compact), 120);
        assert_eq!(offset_of!(CanvasUniforms, compact_radius_grid), 124);
        assert_eq!(offset_of!(CanvasUniforms, horizon_abc), 128);
        assert_eq!(offset_of!(CanvasUniforms, horizon_color), 144);
        assert_eq!(offset_of!(CanvasUniforms, compact_e1), 160);
        assert_eq!(offset_of!(CanvasUniforms, compact_e2), 176);
        assert_eq!(offset_of!(CanvasUniforms, compact_normal), 192);
        assert_eq!(offset_of!(CanvasUniforms, compact_grid_shift), 208);
        assert_eq!(offset_of!(CanvasUniforms, compact_old_inf_color), 224);
        assert_eq!(offset_of!(CanvasUniforms, compact_outer_bg), 240);
        assert_eq!(offset_of!(CanvasUniforms, line_style), 256);
        assert_eq!(offset_of!(CanvasUniforms, pixels_per_point), 260);
        assert_eq!(offset_of!(CanvasUniforms, ink_freq), 264);
        assert_eq!(offset_of!(CanvasUniforms, _pad_style), 268);
        assert_eq!(offset_of!(CanvasUniforms, compact_world), 272);
        assert_eq!(offset_of!(CanvasUniforms, world_inv_col0), 288);
        assert_eq!(offset_of!(CanvasUniforms, world_inv_col1), 304);
        assert_eq!(offset_of!(CanvasUniforms, world_inv_col2), 320);
    }
}
