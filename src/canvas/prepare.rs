//! 渲染准备：把场景帧按当前视图投影/挤出为 wgpu 实例数据。
//!
//! 只消费 `SceneFrame`、`ViewData` 与已解析的 `FrameStyle`；不持有相机/视图状态。

use crate::canvas::gpu::{
    CanvasUniforms, CompactCurveInstance, ConicInstance, LineVertex, PointInstance,
    PreparedDrawData, extrude_line_quad,
};
use crate::pakoo_forest::calc::Complex;
use crate::pakoo_forest::geo::d_dot::Ddot;
use crate::pakoo_forest::geo::dot::Dot;
use crate::scene::frame::{FrameStyle, SceneFrame};
use crate::scene::style::DdotStyle;
use crate::view::ViewData;
use crate::view::camera::{Mat3F64, ProjectiveCamera, clip_line_to_ndc};
use crate::view::complex::{
    AXIS_X_IM, AXIS_X_RE, AXIS_Y_IM, AXIS_Y_RE, COMPLEX_AXIS_INDICATORS, ComplexCamera,
    ComplexFace, clip_line_to_rect,
};
use crate::view::grid::{
    GridMode, MAJOR_EVERY, build_grid_inv_matrix, grid_minor_step, grid_minor_step_compact,
    grid_origin_snap,
};
use crate::view::projection::{CompactCamera, ViewProjection, disk_ndc_radii, normalized_dot_re};

/// 次/主网格线像素线宽与坐标轴线宽（颜色见 `CanvasColors`）
const GRID_MINOR_LINE_PX: f32 = 1.0;
const GRID_MAJOR_LINE_PX: f32 = 1.15;
const AXIS_WIDTH_PX: f32 = 1.3;

/// 灭线：核心细线半宽与光晕高斯宽度（px）
const HORIZON_LINE_PX: f32 = 0.8;
const HORIZON_GLOW_PX: f32 = 16.0;

/// 油墨噪声基频对应的屏幕单元尺寸（逻辑点 pt）。
const INK_CELL_PT: f64 = 9.0;

#[allow(clippy::too_many_arguments)]
fn push_world_line(
    l_world: [f64; 3],
    h_inv: &Mat3F64,
    w_px: f32,
    h_px: f32,
    half_width_px: f32,
    color: [f32; 4],
    stroke_seed: f32,
    out: &mut Vec<LineVertex>,
) {
    let l_ndc = h_inv.mul_cov(l_world);
    if let Some((p0, p1)) = clip_line_to_ndc(l_ndc) {
        extrude_line_quad(p0, p1, w_px, h_px, half_width_px, color, stroke_seed, out);
    }
}

#[inline]
fn push_projected_dot(
    dot: &Dot,
    h: &Mat3F64,
    radius_px: f32,
    color: [f32; 4],
    shape: u32,
    selected: u32,
    out: &mut Vec<PointInstance>,
) {
    let Some(dot_re) = normalized_dot_re(dot) else {
        return;
    };
    let p = h.mul_vec(dot_re);
    if p[2].abs() > 1e-12 {
        let x = (p[0] / p[2]) as f32;
        let y = (p[1] / p[2]) as f32;
        if x.abs() <= 1.2 && y.abs() <= 1.2 {
            out.push(PointInstance {
                center_ndc: [x, y],
                radius_px,
                color,
                shape,
                selected,
            });
        }
    }
}

#[inline]
fn push_compact_line(
    l_world: [f64; 3],
    m_t: &Mat3F64,
    half_width_px: f32,
    color: [f32; 4],
    stroke_seed: f32,
    out: &mut Vec<CompactCurveInstance>,
) {
    let l_q = m_t.mul_vec(l_world);
    let max_abs = l_q[0].abs().max(l_q[1].abs()).max(l_q[2].abs());
    if max_abs > 1e-15 {
        let s = 1.0 / max_abs;
        out.push(CompactCurveInstance {
            quad_abc: [0.0; 3],
            quad_def: [0.0; 3],
            linear_xyz: [
                (l_q[0] * s) as f32,
                (l_q[1] * s) as f32,
                (l_q[2] * s) as f32,
            ],
            half_width_px,
            color,
            stroke_seed,
        });
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn push_compact_conic(
    q_world: [[f64; 3]; 3],
    m: &Mat3F64,
    m_t: &Mat3F64,
    half_width_px: f32,
    color: [f32; 4],
    stroke_seed: f32,
    out: &mut Vec<CompactCurveInstance>,
) {
    let q_q = m_t.mul_mat(&Mat3F64 { m: q_world }).mul_mat(m);
    let a = q_q.m[0][0];
    let b = 0.5 * (q_q.m[0][1] + q_q.m[1][0]);
    let c = q_q.m[1][1];
    let d = 0.5 * (q_q.m[0][2] + q_q.m[2][0]);
    let e = 0.5 * (q_q.m[1][2] + q_q.m[2][1]);
    let f = q_q.m[2][2];
    let max_abs = [a, b, c, d, e, f]
        .into_iter()
        .map(f64::abs)
        .fold(0.0_f64, f64::max);
    if max_abs > 1e-15 {
        let s = 1.0 / max_abs;
        out.push(CompactCurveInstance {
            quad_abc: [(a * s) as f32, (b * s) as f32, (c * s) as f32],
            quad_def: [(d * s) as f32, (e * s) as f32, (f * s) as f32],
            linear_xyz: [0.0; 3],
            half_width_px,
            color,
            stroke_seed,
        });
    }
}

#[inline]
fn push_compact_dot(
    dot: &Dot,
    cam: &CompactCamera,
    aspect: f64,
    radius_px: f32,
    color: [f32; 4],
    shape: u32,
    selected: u32,
    out: &mut Vec<PointInstance>,
) {
    if let Some([x, y]) = cam.world_hom_to_ndc(dot.to_3f64(), aspect) {
        out.push(PointInstance {
            center_ndc: [x as f32, y as f32],
            radius_px,
            color,
            shape,
            selected,
        });
    }
}

/// 复合对象配对指示线参数：参考 GMK2 gOBJPainter 的 DPoint 动态波浪。
const DDOT_WAVE_AMPLITUDE: f64 = 0.18;
const DDOT_WAVE_FREQ: f64 = 10.0;
const DDOT_WAVE_PHASE_SPEED: f64 = 2.5;
/// 距离驱动的双曲饱和：
/// - 小距离保持 GMK2 的线性斜率（`amp_len ≈ len`、`cycles ≈ FREQ * len / TAU`）；
/// - 远距离分别趋近振幅上限（峰幅 `0.18 * 0.25 * 10 = 0.45`）与周期数上限。
const DDOT_WAVE_AMPLITUDE_HALF_LEN: f64 = 10.0;
const DDOT_WAVE_MAX_CYCLES: f64 = 5.0;
const DDOT_WAVE_COUNT_HALF_LEN: f64 = DDOT_WAVE_MAX_CYCLES * std::f64::consts::TAU / DDOT_WAVE_FREQ;
/// 参考 GMK2：光晕 alpha 80/255，宽笔画 10.0 / 主笔画 2.5 = 4 倍。
const DDOT_WAVE_HALO_ALPHA: f32 = 80.0 / 255.0;
const DDOT_WAVE_HALO_SCALE: f32 = 4.0;
const DDOT_WAVE_MIN_SEGMENTS: usize = 96;
const DDOT_WAVE_MAX_SEGMENTS: usize = 512;
/// 每个完整波周期采样点数（周期封顶后无需随距离无限加密）。
const DDOT_WAVE_SAMPLES_PER_CYCLE: f64 = 24.0;
/// 视口外的保守截断范围；超过此范围视为跨越无穷远/极端远点，断开波浪。
const DDOT_WAVE_NDC_LIMIT: f64 = 8.0;

/// 双曲饱和长度：小距离近似 `len`，大距离趋近 `half_len`。
fn ddot_wave_saturating_len(len: f64, half_len: f64) -> f64 {
    if !len.is_finite() || len <= 0.0 {
        return 0.0;
    }
    half_len * len / (len + half_len)
}

/// 当前点距对应的等效振幅长度（世界单位），上限为 `DDOT_WAVE_AMPLITUDE_HALF_LEN`。
fn ddot_wave_amplitude_len(len: f64) -> f64 {
    ddot_wave_saturating_len(len, DDOT_WAVE_AMPLITUDE_HALF_LEN)
}

/// 当前点距对应的波浪周期数，上限为 `DDOT_WAVE_MAX_CYCLES`。
fn ddot_wave_cycles(len: f64) -> f64 {
    ddot_wave_saturating_len(len, DDOT_WAVE_COUNT_HALF_LEN) * DDOT_WAVE_FREQ / std::f64::consts::TAU
}

/// 把一条连续波浪折线挤出成无接缝三角带（顶点共享左右偏移，避免分段矩形在拐点处产生缝隙/重叠加亮）。
fn push_wave_strip(
    pts: &[[f64; 2]],
    half_width_px: f32,
    half_ext_px: f32,
    w_px: f32,
    h_px: f32,
    color: [f32; 4],
    out: &mut Vec<LineVertex>,
) {
    if pts.len() < 2 {
        return;
    }
    let half_w = 0.5 * w_px;
    let half_h = 0.5 * h_px;
    let n = pts.len();
    let mut seg_normals: Vec<[f64; 2]> = Vec::with_capacity(n - 1);
    for i in 0..n - 1 {
        let dx = (pts[i + 1][0] - pts[i][0]) * f64::from(half_w);
        let dy = (pts[i + 1][1] - pts[i][1]) * f64::from(half_h);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-9 {
            seg_normals.push([0.0, 0.0]);
        } else {
            seg_normals.push([-dy / len, dx / len]);
        }
    }

    let mut offsets: Vec<[f64; 2]> = Vec::with_capacity(n);
    for i in 0..n {
        let (nx, ny, miter) = if i == 0 {
            let m = seg_normals[0];
            (m[0], m[1], 1.0)
        } else if i == n - 1 {
            let m = seg_normals[n - 2];
            (m[0], m[1], 1.0)
        } else {
            let a = seg_normals[i - 1];
            let b = seg_normals[i];
            let sx = a[0] + b[0];
            let sy = a[1] + b[1];
            let sl = (sx * sx + sy * sy).sqrt();
            if sl < 1e-9 {
                (b[0], b[1], 1.0)
            } else {
                let mx = sx / sl;
                let my = sy / sl;
                // 限制 miter 长度，尖锐折返时避免尖刺。
                let dot = (mx * a[0] + my * a[1]).max(0.25);
                (mx, my, 1.0 / dot)
            }
        };
        // 像素空间法线偏移量换算回 NDC（x/y 各自按半视口尺寸缩放）。
        let ox = nx * miter * f64::from(half_ext_px) / f64::from(half_w);
        let oy = ny * miter * f64::from(half_ext_px) / f64::from(half_h);
        offsets.push([ox, oy]);
    }

    let make = |i: usize, sign: f32| LineVertex {
        pos_ndc: [
            (pts[i][0] + f64::from(sign) * offsets[i][0]) as f32,
            (pts[i][1] + f64::from(sign) * offsets[i][1]) as f32,
        ],
        edge_dist_px: sign * half_ext_px,
        half_width_px,
        color,
        stroke_seed: -1.0,
    };
    for i in 0..n - 1 {
        let l0 = make(i, 1.0);
        let l1 = make(i + 1, 1.0);
        let r0 = make(i, -1.0);
        let r1 = make(i + 1, -1.0);
        out.extend_from_slice(&[l0, l1, r0, r0, l1, r1]);
    }
}

/// 生成复合对象配对指示线（选中骈点/合点/汆点）：世界仿射坐标按 GMK2 公式采样，投影到当前视图后挤出连续三角带。
fn append_ddot_wave(
    d_dot: &Ddot,
    style: &DdotStyle,
    time_sec: f64,
    viewport_px: [f32; 2],
    pixels_per_point: f32,
    project: impl Fn([f64; 3]) -> Option<([f64; 2], f64)>,
    fade_at: impl Fn([f64; 3]) -> f32,
    out: &mut Vec<LineVertex>,
) {
    let Some((p1x, p1y)) = d_dot.p().to_affine_f64() else {
        return;
    };
    let Some((p2x, p2y)) = d_dot.q().to_affine_f64() else {
        return;
    };
    let vx = p1x - p2x;
    let vy = p1y - p2y;
    let len = (vx * vx + vy * vy).sqrt();
    if !len.is_finite() || len < 1e-9 {
        return;
    }
    let (ux, uy) = (-vy / len, vx / len);
    let amp_len = ddot_wave_amplitude_len(len);
    let cycles = ddot_wave_cycles(len);
    let segments = ((cycles * DDOT_WAVE_SAMPLES_PER_CYCLE).ceil() as usize)
        .clamp(DDOT_WAVE_MIN_SEGMENTS, DDOT_WAVE_MAX_SEGMENTS);

    let mut samples: Vec<Option<([f64; 2], f64, f32)>> = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let t = i as f64 / segments as f64;
        let env = t * (1.0 - t);
        let phase = std::f64::consts::TAU * cycles * t + DDOT_WAVE_PHASE_SPEED * time_sec;
        let off = phase.sin() * DDOT_WAVE_AMPLITUDE * amp_len * env;
        let wx = p2x + t * vx + ux * off;
        let wy = p2y + t * vy + uy * off;
        let fade = fade_at([wx, wy, 1.0]);
        if fade <= 0.002 {
            samples.push(None);
            continue;
        }
        samples.push(project([wx, wy, 1.0]).and_then(|(ndc, w)| {
            (w.is_finite() && ndc[0].is_finite() && ndc[1].is_finite()).then_some((ndc, w, fade))
        }));
    }

    // 连续有效区间：有限点、视口范围合理、且不跨越射影灭线（w 变号）。
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut run_start: Option<usize> = None;
    let mut run_sign: Option<bool> = None;
    let close_run = |runs: &mut Vec<(usize, usize)>, start: usize, end: usize| {
        if end >= start + 2 {
            runs.push((start, end));
        }
    };
    for (i, sample) in samples.iter().enumerate() {
        let sign = match sample {
            Some((p, w, _))
                if p[0].abs() <= DDOT_WAVE_NDC_LIMIT && p[1].abs() <= DDOT_WAVE_NDC_LIMIT =>
            {
                Some(*w >= 0.0)
            }
            _ => None,
        };
        match sign {
            Some(s) => {
                if run_start.is_none() || run_sign != Some(s) {
                    if let Some(st) = run_start {
                        close_run(&mut runs, st, i);
                    }
                    run_start = Some(i);
                    run_sign = Some(s);
                }
            }
            None => {
                if let Some(st) = run_start {
                    close_run(&mut runs, st, i);
                    run_start = None;
                    run_sign = None;
                }
            }
        }
    }
    if let Some(st) = run_start {
        close_run(&mut runs, st, samples.len());
    }
    if runs.is_empty() {
        return;
    }

    let w_px = viewport_px[0].max(1.0);
    let h_px = viewport_px[1].max(1.0);
    let main_half = 0.5 * style.wave_width_px.max(0.1) * pixels_per_point;
    let halo_half = main_half * DDOT_WAVE_HALO_SCALE;
    let main_color = style.color;
    let halo_color = [
        main_color[0],
        main_color[1],
        main_color[2],
        main_color[3].clamp(0.0, 1.0) * DDOT_WAVE_HALO_ALPHA,
    ];

    // 先画全部光晕带，再画全部主笔画带，避免透明光晕相互叠加。
    for (half_width, color) in [(halo_half, halo_color), (main_half, main_color)] {
        let half_ext = half_width + 1.0;
        for &(start, end) in &runs {
            let mut pts: Vec<[f64; 2]> = Vec::with_capacity(end - start);
            let mut fade_sum = 0.0_f32;
            for sample in &samples[start..end] {
                if let Some((p, _, fade)) = sample {
                    pts.push(*p);
                    fade_sum += fade;
                }
            }
            let avg_fade = if pts.is_empty() {
                0.0
            } else {
                fade_sum / pts.len() as f32
            };
            if avg_fade <= 0.002 {
                continue;
            }
            let mut c = color;
            c[3] *= avg_fade;
            push_wave_strip(&pts, half_width, half_ext, w_px, h_px, c, out);
        }
    }
}

/// 复合对象配对指示线（复仿射视图）：在指定虚平面内连接一对复点投影的动态波浪。
///
/// 波浪只在单个面内按该面的坐标生成并裁剪到面内，不跨面；选中非实骈点/合点/汆点时
/// 分别在 X 复面与 Y 复面各绘制一条。
#[allow(clippy::too_many_arguments)]
fn append_complex_ddot_wave(
    d_dot: &Ddot,
    style: &DdotStyle,
    face: ComplexFace,
    cam: &ComplexCamera,
    time_sec: f64,
    viewport_px: [f32; 2],
    pixels_per_point: f32,
    aspect: f64,
    out: &mut Vec<LineVertex>,
) {
    let (Some(pa), Some(pb)) = (
        crate::view::complex::ComplexAffine::from_dot(&d_dot.p()),
        crate::view::complex::ComplexAffine::from_dot(&d_dot.q()),
    ) else {
        return;
    };
    let face_world = |p: crate::view::complex::ComplexAffine| -> [f64; 2] {
        match face {
            ComplexFace::X => [p.x_re, p.x_im],
            ComplexFace::Y => [p.y_re, p.y_im],
            ComplexFace::Real => [p.x_re, p.y_re],
        }
    };
    let p1 = face_world(pa);
    let p2 = face_world(pb);
    let vx = p2[0] - p1[0];
    let vy = p2[1] - p1[1];
    let len = (vx * vx + vy * vy).sqrt();
    if !len.is_finite() || len < 1e-9 {
        return;
    }
    let (ux, uy) = (-vy / len, vx / len);
    let amp_len = ddot_wave_amplitude_len(len);
    let cycles = ddot_wave_cycles(len);
    let segments = ((cycles * DDOT_WAVE_SAMPLES_PER_CYCLE).ceil() as usize)
        .clamp(DDOT_WAVE_MIN_SEGMENTS, DDOT_WAVE_MAX_SEGMENTS);

    let mut samples: Vec<Option<([f64; 2], f32)>> = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let t = i as f64 / segments as f64;
        let env = t * (1.0 - t);
        let phase = std::f64::consts::TAU * cycles * t + DDOT_WAVE_PHASE_SPEED * time_sec;
        let off = phase.sin() * DDOT_WAVE_AMPLITUDE * amp_len * env;
        let wx = p1[0] + t * vx + ux * off;
        let wy = p1[1] + t * vy + uy * off;
        let [ta, tb] = cam.face_world_to_param(face, wx, wy);
        let fade = cam.face_local_fade(face, ta, tb, aspect);
        if fade <= 0.002 {
            samples.push(None);
            continue;
        }
        let local = ComplexCamera::face_local(face, ta, tb);
        let ndc = cam.local_to_ndc(local, aspect);
        samples.push((ndc[0].is_finite() && ndc[1].is_finite()).then_some((ndc, fade)));
    }

    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut run_start: Option<usize> = None;
    for (i, sample) in samples.iter().enumerate() {
        match sample {
            Some(_) => {
                if run_start.is_none() {
                    run_start = Some(i);
                }
            }
            None => {
                if let Some(st) = run_start {
                    if i >= st + 2 {
                        runs.push((st, i));
                    }
                    run_start = None;
                }
            }
        }
    }
    if let Some(st) = run_start {
        if samples.len() >= st + 2 {
            runs.push((st, samples.len()));
        }
    }
    if runs.is_empty() {
        return;
    }

    let w_px = viewport_px[0].max(1.0);
    let h_px = viewport_px[1].max(1.0);
    let main_half = 0.5 * style.wave_width_px.max(0.1) * pixels_per_point;
    let halo_half = main_half * DDOT_WAVE_HALO_SCALE;
    let main_color = style.color;
    let halo_color = [
        main_color[0],
        main_color[1],
        main_color[2],
        main_color[3].clamp(0.0, 1.0) * DDOT_WAVE_HALO_ALPHA,
    ];
    for (half_width, color) in [(halo_half, halo_color), (main_half, main_color)] {
        let half_ext = half_width + 1.0;
        for &(start, end) in &runs {
            let mut pts: Vec<[f64; 2]> = Vec::with_capacity(end - start);
            let mut fade_sum = 0.0_f32;
            for sample in &samples[start..end] {
                if let Some((p, fade)) = sample {
                    pts.push(*p);
                    fade_sum += fade;
                }
            }
            let avg_fade = if pts.is_empty() {
                0.0
            } else {
                fade_sum / pts.len() as f32
            };
            if avg_fade <= 0.002 {
                continue;
            }
            let mut c = color;
            c[3] *= avg_fade;
            push_wave_strip(&pts, half_width, half_ext, w_px, h_px, c, out);
        }
    }
}

pub fn prepare_draw_data(
    frame: &SceneFrame,
    view: &ViewData,
    style: &FrameStyle,
    viewport_px: [f32; 2],
    pixels_per_point: f32,
) -> PreparedDrawData {
    match view.to_projection() {
        ViewProjection::Projective(camera) => {
            prepare_projective_draw_data(frame, view, &camera, style, viewport_px, pixels_per_point)
        }
        ViewProjection::Compact(camera) => {
            prepare_compact_draw_data(frame, view, &camera, style, viewport_px, pixels_per_point)
        }
        ViewProjection::Complex(camera) => {
            prepare_complex_draw_data(frame, view, &camera, style, viewport_px, pixels_per_point)
        }
    }
}

fn prepare_projective_draw_data(
    frame: &SceneFrame,
    view: &ViewData,
    camera: &ProjectiveCamera,
    style: &FrameStyle,
    viewport_px: [f32; 2],
    pixels_per_point: f32,
) -> PreparedDrawData {
    let w_px = viewport_px[0].max(1.0);
    let h_px = viewport_px[1].max(1.0);
    let aspect = (w_px as f64) / (h_px as f64);
    let viewport_pt_y = f64::from(h_px) / f64::from(pixels_per_point.max(1e-3));
    let ink_freq = (viewport_pt_y / (2.0 * camera.half_height.max(1e-6) * INK_CELL_PT)) as f32;

    let (h, h_inv) = camera.ndc_transforms(aspect);
    let h_inv_t = h_inv.transpose();

    // 0. 无限射影网格矩阵（由 GPU 片元着色器在全画布求值）
    let minor_step = grid_minor_step(camera, aspect, viewport_px);
    let grid_inv = build_grid_inv_matrix(camera, &h_inv, minor_step, view.grid_mode);

    // 1. 世界坐标系坐标轴（仅 2 条线，排在用户直线之前）
    let mut line_vertices = Vec::with_capacity(frame.lines.len() * 6 + 12);
    if view.show_axes {
        for l_world in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0]] {
            push_world_line(
                l_world,
                &h_inv,
                w_px,
                h_px,
                0.5 * AXIS_WIDTH_PX * pixels_per_point,
                style.colors.axis,
                -1.0,
                &mut line_vertices,
            );
        }
    }
    let axis_vertex_count = line_vertices.len();

    // 2. 用户直线 + 细节信息 -> 截断挤出
    for (line, style) in frame.lines.iter().zip(&frame.line_styles) {
        if !style.visible {
            continue;
        }
        let line_re = line.to_3f64();
        push_world_line(
            line_re,
            &h_inv,
            w_px,
            h_px,
            0.5 * style.width_px * pixels_per_point,
            style.color,
            if style.ink { style.stroke_seed } else { -1.0 },
            &mut line_vertices,
        );
    }

    // 2.5 选中的骈点/合点：复合对象配对指示线（世界坐标采样 -> 投影到 NDC -> 挤出线段）
    let h_proj = h;
    for wave in &frame.d_dot_waves {
        if !wave.style.visible {
            continue;
        }
        append_ddot_wave(
            &wave.d_dot,
            &wave.style,
            frame.time_sec,
            [w_px, h_px],
            pixels_per_point,
            |p| {
                let q = h_proj.mul_vec(p);
                if q[2].abs() <= 1e-12 || !q[2].is_finite() {
                    return None;
                }
                let x = q[0] / q[2];
                let y = q[1] / q[2];
                (x.is_finite() && y.is_finite()).then_some(([x, y], q[2]))
            },
            |_| 1.0,
            &mut line_vertices,
        );
    }

    // 3. 圆锥曲线 + 细节信息 -> 隐式二次型系数
    let mut conic_instances = Vec::with_capacity(frame.conics.len());
    for (conic, style) in frame.conics.iter().zip(&frame.conic_styles) {
        if !style.visible {
            continue;
        }
        let q_re = conic.to_3x3f64();
        let q_ndc = h_inv_t.mul_mat(&Mat3F64 { m: q_re }).mul_mat(&h_inv);

        let a = q_ndc.m[0][0];
        let b = 0.5 * (q_ndc.m[0][1] + q_ndc.m[1][0]);
        let c = q_ndc.m[1][1];
        let d = 0.5 * (q_ndc.m[0][2] + q_ndc.m[2][0]);
        let e = 0.5 * (q_ndc.m[1][2] + q_ndc.m[2][1]);
        let f = q_ndc.m[2][2];

        let max_abs = [a, b, c, d, e, f]
            .into_iter()
            .map(f64::abs)
            .fold(0.0_f64, f64::max);
        if max_abs > 1e-15 {
            let s = 1.0 / max_abs;
            conic_instances.push(ConicInstance {
                quad_abc: [(a * s) as f32, (b * s) as f32, (c * s) as f32],
                quad_def: [(d * s) as f32, (e * s) as f32, (f * s) as f32],
                half_width_px: 0.5 * style.width_px * pixels_per_point,
                color: style.color,
                stroke_seed: if style.ink { style.stroke_seed } else { -1.0 },
            });
        }
    }

    // 4. 点与骈点 + 细节信息 -> 透视除法得到 NDC
    let mut point_instances = Vec::with_capacity(frame.dots.len() + frame.d_dots.len() * 2);
    for (dot, style) in frame.dots.iter().zip(&frame.dot_styles) {
        if !style.visible {
            continue;
        }
        push_projected_dot(
            dot,
            &h,
            style.radius_px * pixels_per_point,
            style.color,
            style.shape.shader_code(),
            u32::from(style.selected),
            &mut point_instances,
        );
    }
    for (d_dot, style) in frame.d_dots.iter().zip(&frame.d_dot_styles) {
        if !style.visible {
            continue;
        }
        let r = style.radius_px * pixels_per_point;
        push_projected_dot(
            &d_dot.p(),
            &h,
            r,
            style.color,
            0,
            u32::from(style.selected),
            &mut point_instances,
        );
        push_projected_dot(
            &d_dot.q(),
            &h,
            r,
            style.color,
            0,
            u32::from(style.selected),
            &mut point_instances,
        );
    }

    // 5. 灭线（无穷远直线）在 NDC 的系数（归一化，|(a,b)| = 1）
    let l_inf_ndc = h_inv.mul_cov([0.0, 0.0, 1.0]);
    let n_inf = (l_inf_ndc[0] * l_inf_ndc[0] + l_inf_ndc[1] * l_inf_ndc[1]).sqrt();
    let horizon_abc = if n_inf > 1e-12 {
        [
            (l_inf_ndc[0] / n_inf) as f32,
            (l_inf_ndc[1] / n_inf) as f32,
            (l_inf_ndc[2] / n_inf) as f32,
            0.0,
        ]
    } else {
        [0.0, 0.0, 1.0, 0.0]
    };

    let gm = &grid_inv.m;
    PreparedDrawData {
        uniforms: CanvasUniforms {
            viewport_px: [w_px, h_px],
            grid_mode: view.grid_mode.as_u32(),
            minor_line_px: GRID_MINOR_LINE_PX * pixels_per_point,
            grid_inv_col0: [gm[0][0] as f32, gm[1][0] as f32, gm[2][0] as f32, 0.0],
            grid_inv_col1: [gm[0][1] as f32, gm[1][1] as f32, gm[2][1] as f32, 0.0],
            grid_inv_col2: [gm[0][2] as f32, gm[1][2] as f32, gm[2][2] as f32, 0.0],
            grid_minor_color: style.colors.grid_minor,
            grid_major_color: style.colors.grid_major,
            major_line_px: GRID_MAJOR_LINE_PX * pixels_per_point,
            major_every: MAJOR_EVERY as f32,
            show_horizon: u32::from(view.show_horizon),
            horizon_line_px: HORIZON_LINE_PX * pixels_per_point,
            horizon_glow_px: HORIZON_GLOW_PX * pixels_per_point,
            view_kind: 0,
            _pad_compact: 0,
            compact_radius_grid: 1.0,
            horizon_abc,
            horizon_color: style.colors.horizon,
            compact_e1: [1.0, 0.0, 0.0, 1.0],
            compact_e2: [0.0, 1.0, 0.0, 1.0],
            compact_normal: [0.0, 0.0, -1.0, 0.0],
            compact_grid_shift: [0.0; 4],
            compact_old_inf_color: style.colors.horizon,
            compact_outer_bg: [
                style.colors.background[0],
                style.colors.background[1],
                style.colors.background[2],
                1.0,
            ],
            line_style: style.line_style.shader_code(),
            pixels_per_point,
            ink_freq,
            _pad_style: 0.0,
            compact_world: [0.0; 4],
            world_inv_col0: [
                h_inv.m[0][0] as f32,
                h_inv.m[1][0] as f32,
                h_inv.m[2][0] as f32,
                0.0,
            ],
            world_inv_col1: [
                h_inv.m[0][1] as f32,
                h_inv.m[1][1] as f32,
                h_inv.m[2][1] as f32,
                0.0,
            ],
            world_inv_col2: [
                h_inv.m[0][2] as f32,
                h_inv.m[1][2] as f32,
                h_inv.m[2][2] as f32,
                0.0,
            ],
        },
        axis_vertex_count,
        line_vertices,
        conic_instances,
        compact_axis_count: 0,
        compact_curve_instances: Vec::new(),
        point_instances,
    }
}

fn prepare_compact_draw_data(
    frame: &SceneFrame,
    view: &ViewData,
    cam: &CompactCamera,
    style: &FrameStyle,
    viewport_px: [f32; 2],
    pixels_per_point: f32,
) -> PreparedDrawData {
    let w_px = viewport_px[0].max(1.0);
    let h_px = viewport_px[1].max(1.0);
    let aspect = (w_px as f64) / (h_px as f64);
    let [rx, ry] = disk_ndc_radii(aspect);
    let disk_px_rad = 0.5 * (rx * f64::from(w_px)).min(ry * f64::from(h_px));
    let world_per_pt = cam.radius * f64::from(pixels_per_point.max(1e-3)) / disk_px_rad.max(1e-6);
    let ink_freq = (1.0 / (INK_CELL_PT * world_per_pt)) as f32;

    let minor_step = grid_minor_step_compact(cam, aspect, viewport_px);
    let major_step = minor_step * (MAJOR_EVERY as f64);
    let (snap_x, snap_y) =
        grid_origin_snap(cam.center[0], cam.center[1], major_step, view.grid_mode);

    let m = cam.sphere_to_world_matrix();
    let m_t = m.transpose();

    let mut compact_curve_instances =
        Vec::with_capacity(frame.lines.len() + frame.conics.len() + 2);
    if view.show_axes {
        for l_world in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0]] {
            push_compact_line(
                l_world,
                &m_t,
                0.5 * AXIS_WIDTH_PX * pixels_per_point,
                style.colors.axis,
                -1.0,
                &mut compact_curve_instances,
            );
        }
    }
    let compact_axis_count = compact_curve_instances.len();

    // 圆锥曲线与直线按「圆锥曲线先、用户直线后」提交，与平面视图层序保持一致
    for (conic, style) in frame.conics.iter().zip(&frame.conic_styles) {
        if !style.visible {
            continue;
        }
        push_compact_conic(
            conic.to_3x3f64(),
            &m,
            &m_t,
            0.5 * style.width_px * pixels_per_point,
            style.color,
            if style.ink { style.stroke_seed } else { -1.0 },
            &mut compact_curve_instances,
        );
    }
    for (line, style) in frame.lines.iter().zip(&frame.line_styles) {
        if !style.visible {
            continue;
        }
        push_compact_line(
            line.to_3f64(),
            &m_t,
            0.5 * style.width_px * pixels_per_point,
            style.color,
            if style.ink { style.stroke_seed } else { -1.0 },
            &mut compact_curve_instances,
        );
    }

    let mut point_instances = Vec::with_capacity(frame.dots.len() + frame.d_dots.len() * 2);
    for (dot, style) in frame.dots.iter().zip(&frame.dot_styles) {
        if !style.visible {
            continue;
        }
        push_compact_dot(
            dot,
            cam,
            aspect,
            style.radius_px * pixels_per_point,
            style.color,
            style.shape.shader_code(),
            u32::from(style.selected),
            &mut point_instances,
        );
    }
    for (d_dot, style) in frame.d_dots.iter().zip(&frame.d_dot_styles) {
        if !style.visible {
            continue;
        }
        let r = style.radius_px * pixels_per_point;
        push_compact_dot(
            &d_dot.p(),
            cam,
            aspect,
            r,
            style.color,
            0,
            u32::from(style.selected),
            &mut point_instances,
        );
        push_compact_dot(
            &d_dot.q(),
            cam,
            aspect,
            r,
            style.color,
            0,
            u32::from(style.selected),
            &mut point_instances,
        );
    }

    // 紧致视图的复合对象配对指示线：投影到 NDC 后复用 screen-space line_pipeline。
    let mut line_vertices = Vec::new();
    let cam_copy = *cam;
    for wave in &frame.d_dot_waves {
        if !wave.style.visible {
            continue;
        }
        append_ddot_wave(
            &wave.d_dot,
            &wave.style,
            frame.time_sec,
            [w_px, h_px],
            pixels_per_point,
            |p| cam_copy.world_hom_to_ndc(p, aspect).map(|ndc| (ndc, 1.0)),
            |_| 1.0,
            &mut line_vertices,
        );
    }

    let bg = style.colors.background;
    let is_dark = (bg[0] + bg[1] + bg[2]) < 1.5;
    let outer_bg = if is_dark {
        [
            (bg[0] * 0.72).clamp(0.0, 1.0),
            (bg[1] * 0.72).clamp(0.0, 1.0),
            (bg[2] * 0.72).clamp(0.0, 1.0),
            1.0,
        ]
    } else {
        [
            (bg[0] * 0.93).clamp(0.0, 1.0),
            (bg[1] * 0.93).clamp(0.0, 1.0),
            (bg[2] * 0.93).clamp(0.0, 1.0),
            1.0,
        ]
    };
    let mut old_inf_color = style.colors.horizon;
    old_inf_color[3] = (old_inf_color[3] * 0.80).max(0.55);

    PreparedDrawData {
        uniforms: CanvasUniforms {
            viewport_px: [w_px, h_px],
            grid_mode: view.grid_mode.as_u32(),
            minor_line_px: GRID_MINOR_LINE_PX * pixels_per_point,
            grid_inv_col0: [1.0, 0.0, 0.0, 0.0],
            grid_inv_col1: [0.0, 1.0, 0.0, 0.0],
            grid_inv_col2: [0.0, 0.0, 1.0, 0.0],
            grid_minor_color: style.colors.grid_minor,
            grid_major_color: style.colors.grid_major,
            major_line_px: GRID_MAJOR_LINE_PX * pixels_per_point,
            major_every: MAJOR_EVERY as f32,
            show_horizon: u32::from(view.show_horizon),
            horizon_line_px: HORIZON_LINE_PX * pixels_per_point,
            horizon_glow_px: HORIZON_GLOW_PX * pixels_per_point,
            view_kind: 1,
            _pad_compact: 0,
            compact_radius_grid: (cam.radius / minor_step) as f32,
            horizon_abc: [0.0, 0.0, 1.0, 0.0],
            horizon_color: style.colors.horizon,
            compact_e1: [
                cam.e1[0] as f32,
                cam.e1[1] as f32,
                cam.e1[2] as f32,
                rx as f32,
            ],
            compact_e2: [
                cam.e2[0] as f32,
                cam.e2[1] as f32,
                cam.e2[2] as f32,
                ry as f32,
            ],
            compact_normal: [
                cam.normal[0] as f32,
                cam.normal[1] as f32,
                cam.normal[2] as f32,
                0.0,
            ],
            compact_grid_shift: [
                ((cam.center[0] - snap_x) / minor_step) as f32,
                ((cam.center[1] - snap_y) / minor_step) as f32,
                0.0,
                0.0,
            ],
            compact_old_inf_color: old_inf_color,
            compact_outer_bg: outer_bg,
            line_style: style.line_style.shader_code(),
            pixels_per_point,
            ink_freq,
            _pad_style: 0.0,
            compact_world: [
                cam.center[0] as f32,
                cam.center[1] as f32,
                cam.radius as f32,
                0.0,
            ],
            world_inv_col0: [1.0, 0.0, 0.0, 0.0],
            world_inv_col1: [0.0, 1.0, 0.0, 0.0],
            world_inv_col2: [0.0, 0.0, 1.0, 0.0],
        },
        axis_vertex_count: 0,
        line_vertices,
        conic_instances: Vec::new(),
        compact_axis_count,
        compact_curve_instances,
        point_instances,
    }
}

// ---------------------------------------------------------------------------
// 复仿射三面视图（CPU 投影到现有 2D line/point 管线）
// ---------------------------------------------------------------------------

fn push_ndc_segment(
    p0: [f64; 2],
    p1: [f64; 2],
    w_px: f32,
    h_px: f32,
    half_width_px: f32,
    color: [f32; 4],
    stroke_seed: f32,
    out: &mut Vec<LineVertex>,
) {
    if !p0.iter().chain(p1.iter()).all(|v| v.is_finite()) {
        return;
    }
    extrude_line_quad(
        [p0[0] as f32, p0[1] as f32],
        [p1[0] as f32, p1[1] as f32],
        w_px,
        h_px,
        half_width_px,
        color,
        stroke_seed,
        out,
    );
}

#[allow(clippy::too_many_arguments)]
fn push_complex_line_local(
    cam: &ComplexCamera,
    l0: [f64; 3],
    l1: [f64; 3],
    aspect: f64,
    w_px: f32,
    h_px: f32,
    half_width_px: f32,
    color: [f32; 4],
    stroke_seed: f32,
    out: &mut Vec<LineVertex>,
) {
    let p0 = cam.local_to_ndc(l0, aspect);
    let p1 = cam.local_to_ndc(l1, aspect);
    push_ndc_segment(p0, p1, w_px, h_px, half_width_px, color, stroke_seed, out);
}

/// 面内参数线段（按渐隐函数细分为小段并逐段乘 alpha；有限版退化为单段）。
#[allow(clippy::too_many_arguments)]
fn push_faded_face_segment(
    cam: &ComplexCamera,
    face: ComplexFace,
    p0: [f64; 2],
    p1: [f64; 2],
    aspect: f64,
    w_px: f32,
    h_px: f32,
    half_width_px: f32,
    color: [f32; 4],
    stroke_seed: f32,
    out: &mut Vec<LineVertex>,
) {
    if !p0.iter().chain(p1.iter()).all(|v| v.is_finite()) {
        return;
    }
    if !cam.infinite_a {
        let ndc0 = cam.local_to_ndc(ComplexCamera::face_local(face, p0[0], p0[1]), aspect);
        let ndc1 = cam.local_to_ndc(ComplexCamera::face_local(face, p1[0], p1[1]), aspect);
        push_ndc_segment(
            ndc0,
            ndc1,
            w_px,
            h_px,
            half_width_px,
            color,
            stroke_seed,
            out,
        );
        return;
    }
    let len = ((p1[0] - p0[0]).powi(2) + (p1[1] - p0[1]).powi(2)).sqrt();
    let n = ((len / 0.28).ceil() as usize).clamp(1, 16);
    for i in 0..n {
        let t0 = i as f64 / n as f64;
        let t1 = (i + 1) as f64 / n as f64;
        let a0 = p0[0] + (p1[0] - p0[0]) * t0;
        let b0 = p0[1] + (p1[1] - p0[1]) * t0;
        let a1 = p0[0] + (p1[0] - p0[0]) * t1;
        let b1 = p0[1] + (p1[1] - p0[1]) * t1;
        let fade = cam.face_local_fade(face, (a0 + a1) * 0.5, (b0 + b1) * 0.5, aspect);
        if fade <= 0.002 {
            continue;
        }
        let mut c = color;
        c[3] *= fade;
        let ndc0 = cam.local_to_ndc(ComplexCamera::face_local(face, a0, b0), aspect);
        let ndc1 = cam.local_to_ndc(ComplexCamera::face_local(face, a1, b1), aspect);
        push_ndc_segment(ndc0, ndc1, w_px, h_px, half_width_px, c, stroke_seed, out);
    }
}

/// 无限 A 版：带渐隐截断的网格。
#[allow(clippy::too_many_arguments)]
fn push_complex_grid_infinite(
    cam: &ComplexCamera,
    face: ComplexFace,
    mode: GridMode,
    colors: &crate::scene::style::CanvasColors,
    pixels_per_point: f32,
    aspect: f64,
    w_px: f32,
    h_px: f32,
    out: &mut Vec<LineVertex>,
    dots: &mut Vec<PointInstance>,
) {
    if mode == GridMode::Off {
        return;
    }
    let (ia, ib) = face.axes();
    let (ra, rb) = cam.face_visible_param_bounds(face, aspect);
    if ra[0] >= ra[1] || rb[0] >= rb[1] {
        return;
    }
    let wa0 = cam.axis_from_norm(ia, ra[0]);
    let wa1 = cam.axis_from_norm(ia, ra[1]);
    let wb0 = cam.axis_from_norm(ib, rb[0]);
    let wb1 = cam.axis_from_norm(ib, rb[1]);
    let minor = cam.minor_grid_steps();
    let ma = minor[ia];
    let mb = minor[ib];
    let major_a = ma * (MAJOR_EVERY as f64);
    let major_b = mb * (MAJOR_EVERY as f64);
    let minor_half = 0.5 * GRID_MINOR_LINE_PX * pixels_per_point;
    let major_half = 0.5 * GRID_MAJOR_LINE_PX * pixels_per_point;

    let is_multiple = |val: f64, major: f64| -> bool {
        major > 0.0 && ((val / major).round() * major - val).abs() <= major.abs() * 1e-6
    };
    let draw_a = |val: f64, half: f32, color: [f32; 4], out: &mut Vec<LineVertex>| {
        let t = cam.axis_to_norm(ia, val);
        if t < ra[0] - 1e-9 || t > ra[1] + 1e-9 {
            return;
        }
        push_faded_face_segment(
            cam,
            face,
            [t, rb[0]],
            [t, rb[1]],
            aspect,
            w_px,
            h_px,
            half,
            color,
            -1.0,
            out,
        );
    };
    let draw_b = |val: f64, half: f32, color: [f32; 4], out: &mut Vec<LineVertex>| {
        let t = cam.axis_to_norm(ib, val);
        if t < rb[0] - 1e-9 || t > rb[1] + 1e-9 {
            return;
        }
        push_faded_face_segment(
            cam,
            face,
            [ra[0], t],
            [ra[1], t],
            aspect,
            w_px,
            h_px,
            half,
            color,
            -1.0,
            out,
        );
    };

    match mode {
        GridMode::Off => {}
        GridMode::Major | GridMode::Full => {
            for &(axis_lo, axis_hi, step, major, is_a) in &[
                (wa0, wa1, ma, major_a, true),
                (wb0, wb1, mb, major_b, false),
            ] {
                if mode == GridMode::Full && step > 0.0 && step.is_finite() {
                    let k0 = (axis_lo / step).ceil() as i64;
                    let k1 = (axis_hi / step).floor() as i64;
                    if k1 - k0 <= 4000 {
                        for k in k0..=k1 {
                            let val = k as f64 * step;
                            if is_multiple(val, major) {
                                continue;
                            }
                            if is_a {
                                draw_a(val, minor_half, colors.grid_minor, out);
                            } else {
                                draw_b(val, minor_half, colors.grid_minor, out);
                            }
                        }
                    }
                }
                if major > 0.0 && major.is_finite() {
                    let k0 = (axis_lo / major).ceil() as i64;
                    let k1 = (axis_hi / major).floor() as i64;
                    if k1 - k0 <= 4000 {
                        for k in k0..=k1 {
                            let val = k as f64 * major;
                            if is_a {
                                draw_a(val, major_half, colors.grid_major, out);
                            } else {
                                draw_b(val, major_half, colors.grid_major, out);
                            }
                        }
                    }
                }
            }
        }
        GridMode::Dots => {
            let i0 = (wa0 / major_a).ceil() as i64;
            let i1 = (wa1 / major_a).floor() as i64;
            let j0 = (wb0 / major_b).ceil() as i64;
            let j1 = (wb1 / major_b).floor() as i64;
            if i1 - i0 <= 400 && j1 - j0 <= 400 {
                for i in i0..=i1 {
                    let va = i as f64 * major_a;
                    let ta = cam.axis_to_norm(ia, va);
                    if !(ra[0]..=ra[1]).contains(&ta) {
                        continue;
                    }
                    for j in j0..=j1 {
                        let vb = j as f64 * major_b;
                        let tb = cam.axis_to_norm(ib, vb);
                        if !(rb[0]..=rb[1]).contains(&tb) {
                            continue;
                        }
                        let fade = cam.face_local_fade(face, ta, tb, aspect);
                        if fade <= 0.002 {
                            continue;
                        }
                        let ndc = cam.local_to_ndc(ComplexCamera::face_local(face, ta, tb), aspect);
                        let mut color = colors.grid_major;
                        color[3] *= fade;
                        dots.push(PointInstance {
                            center_ndc: [ndc[0] as f32, ndc[1] as f32],
                            radius_px: 1.35 * pixels_per_point,
                            color,
                            shape: 0,
                            selected: 0,
                        });
                    }
                }
            }
        }
        GridMode::Triangle => {
            let h = major_a.max(major_b).max(1e-9);
            let push_world_line = |a: f64, b: f64, c: f64, out: &mut Vec<LineVertex>| {
                let (p0, p1) = if b.abs() >= a.abs() {
                    if b.abs() < 1e-15 {
                        return;
                    }
                    let y0 = -(a * wa0 + c) / b;
                    let y1 = -(a * wa1 + c) / b;
                    ([wa0, y0], [wa1, y1])
                } else {
                    if a.abs() < 1e-15 {
                        return;
                    }
                    let x0 = -(b * wb0 + c) / a;
                    let x1 = -(b * wb1 + c) / a;
                    ([x0, wb0], [x1, wb1])
                };
                let Some((q0, q1)) = clip_line_to_rect(p0, p1, [wa0, wb0], [wa1, wb1]) else {
                    return;
                };
                let p0 = cam.face_world_to_param(face, q0[0], q0[1]);
                let p1 = cam.face_world_to_param(face, q1[0], q1[1]);
                push_faded_face_segment(
                    cam,
                    face,
                    p0,
                    p1,
                    aspect,
                    w_px,
                    h_px,
                    minor_half,
                    colors.grid_major,
                    -1.0,
                    out,
                );
            };
            let i0 = (wa0 / h).ceil() as i64;
            let i1 = (wa1 / h).floor() as i64;
            if i1 - i0 <= 1200 {
                for k in i0..=i1 {
                    let va = k as f64 * h;
                    draw_a(va, minor_half, colors.grid_major, out);
                }
            }
            let sqrt3 = 3.0_f64.sqrt();
            let cmin = (wb0 - wa1 / sqrt3).min(wb0 - wa0 / sqrt3);
            let cmax = (wb1 - wa0 / sqrt3).max(wb1 - wa1 / sqrt3);
            let k0 = (cmin / h).ceil() as i64;
            let k1 = (cmax / h).floor() as i64;
            if k1 - k0 <= 1200 {
                for k in k0..=k1 {
                    push_world_line(1.0 / sqrt3, 1.0, k as f64 * h, out);
                }
            }
            let dmin = (wb0 + wa0 / sqrt3).min(wb0 + wa1 / sqrt3);
            let dmax = (wb1 + wa1 / sqrt3).max(wb1 + wa0 / sqrt3);
            let n0 = (dmin / h).ceil() as i64;
            let n1 = (dmax / h).floor() as i64;
            if n1 - n0 <= 1200 {
                for k in n0..=n1 {
                    push_world_line(-1.0 / sqrt3, 1.0, k as f64 * h, out);
                }
            }
        }
    }
}

/// 面内某条参数直线（world 坐标方程 `a*A + b*B = C`）裁剪到面矩形后绘制。
#[allow(clippy::too_many_arguments)]
fn push_face_world_line(
    cam: &ComplexCamera,
    face: ComplexFace,
    a: f64,
    b: f64,
    c: f64,
    aspect: f64,
    w_px: f32,
    h_px: f32,
    half_width_px: f32,
    color: [f32; 4],
    out: &mut Vec<LineVertex>,
) {
    let (ia, ib) = face.axes();
    let amin = cam.center[ia] - cam.half[ia];
    let amax = cam.center[ia] + cam.half[ia];
    let bmin = cam.center[ib] - cam.half[ib];
    let bmax = cam.center[ib] + cam.half[ib];
    let (p0, p1) = if b.abs() >= a.abs() {
        if b.abs() < 1e-15 {
            return;
        }
        let y0 = -(a * amin + c) / b;
        let y1 = -(a * amax + c) / b;
        ([amin, y0], [amax, y1])
    } else {
        if a.abs() < 1e-15 {
            return;
        }
        let x0 = -(b * bmin + c) / a;
        let x1 = -(b * bmax + c) / a;
        ([x0, bmin], [x1, bmax])
    };
    let Some((q0, q1)) = clip_line_to_rect(p0, p1, [amin, bmin], [amax, bmax]) else {
        return;
    };
    let [ta, tb] = cam.face_world_to_param(face, q0[0], q0[1]);
    let [ua, ub] = cam.face_world_to_param(face, q1[0], q1[1]);
    let l0 = ComplexCamera::face_local(face, ta, tb);
    let l1 = ComplexCamera::face_local(face, ua, ub);
    push_complex_line_local(
        cam,
        l0,
        l1,
        aspect,
        w_px,
        h_px,
        half_width_px,
        color,
        -1.0,
        out,
    );
}

#[allow(clippy::too_many_arguments)]
fn push_complex_grid(
    cam: &ComplexCamera,
    face: ComplexFace,
    mode: GridMode,
    colors: &crate::scene::style::CanvasColors,
    pixels_per_point: f32,
    aspect: f64,
    w_px: f32,
    h_px: f32,
    out: &mut Vec<LineVertex>,
    dots: &mut Vec<PointInstance>,
) {
    if mode == GridMode::Off {
        return;
    }
    let (ia, ib) = face.axes();
    let minor = cam.minor_grid_steps();
    let ma = minor[ia];
    let mb = minor[ib];
    let major_a = ma * (MAJOR_EVERY as f64);
    let major_b = mb * (MAJOR_EVERY as f64);
    let amin = cam.center[ia] - cam.half[ia];
    let amax = cam.center[ia] + cam.half[ia];
    let bmin = cam.center[ib] - cam.half[ib];
    let bmax = cam.center[ib] + cam.half[ib];
    let minor_half = 0.5 * GRID_MINOR_LINE_PX * pixels_per_point;
    let major_half = 0.5 * GRID_MAJOR_LINE_PX * pixels_per_point;

    let is_multiple = |val: f64, major: f64| -> bool {
        major > 0.0 && ((val / major).round() * major - val).abs() <= major.abs() * 1e-6
    };

    match mode {
        GridMode::Off => {}
        GridMode::Major | GridMode::Full => {
            for (is_a, axis, step, major, lo, hi) in [
                (true, ia, ma, major_a, amin, amax),
                (false, ib, mb, major_b, bmin, bmax),
            ] {
                let draw_one = |val: f64, half: f32, color: [f32; 4], out: &mut Vec<LineVertex>| {
                    let t = cam.axis_to_norm(axis, val);
                    if !(0.0..=1.0).contains(&t) {
                        return;
                    }
                    let (l0, l1) = if is_a {
                        (
                            ComplexCamera::face_local(face, t, 0.0),
                            ComplexCamera::face_local(face, t, 1.0),
                        )
                    } else {
                        (
                            ComplexCamera::face_local(face, 0.0, t),
                            ComplexCamera::face_local(face, 1.0, t),
                        )
                    };
                    push_complex_line_local(
                        cam, l0, l1, aspect, w_px, h_px, half, color, -1.0, out,
                    );
                };
                if mode == GridMode::Full && step > 0.0 && step.is_finite() {
                    let k0 = (lo / step).ceil() as i64;
                    let k1 = (hi / step).floor() as i64;
                    if k1 - k0 <= 4000 {
                        for k in k0..=k1 {
                            let val = k as f64 * step;
                            if is_multiple(val, major) {
                                continue;
                            }
                            draw_one(val, minor_half, colors.grid_minor, out);
                        }
                    }
                }
                if major > 0.0 && major.is_finite() {
                    let k0 = (lo / major).ceil() as i64;
                    let k1 = (hi / major).floor() as i64;
                    if k1 - k0 <= 4000 {
                        for k in k0..=k1 {
                            let val = k as f64 * major;
                            draw_one(val, major_half, colors.grid_major, out);
                        }
                    }
                }
            }
        }
        GridMode::Dots => {
            let i0 = (amin / major_a).ceil() as i64;
            let i1 = (amax / major_a).floor() as i64;
            let j0 = (bmin / major_b).ceil() as i64;
            let j1 = (bmax / major_b).floor() as i64;
            if i1 - i0 <= 200 && j1 - j0 <= 200 {
                for i in i0..=i1 {
                    let va = i as f64 * major_a;
                    let ta = cam.axis_to_norm(ia, va);
                    if !(0.0..=1.0).contains(&ta) {
                        continue;
                    }
                    for j in j0..=j1 {
                        let vb = j as f64 * major_b;
                        let tb = cam.axis_to_norm(ib, vb);
                        if !(0.0..=1.0).contains(&tb) {
                            continue;
                        }
                        let local = ComplexCamera::face_local(face, ta, tb);
                        let ndc = cam.local_to_ndc(local, aspect);
                        dots.push(PointInstance {
                            center_ndc: [ndc[0] as f32, ndc[1] as f32],
                            radius_px: 1.35 * pixels_per_point,
                            color: colors.grid_major,
                            shape: 0,
                            selected: 0,
                        });
                    }
                }
            }
        }
        GridMode::Triangle => {
            // 三族直线：a = k·h，b ± a/√3 = k·h（在面矩形内裁剪）。
            let h = major_a.max(major_b).max(1e-9);
            let i0 = (amin / h).ceil() as i64;
            let i1 = (amax / h).floor() as i64;
            if i1 - i0 <= 600 {
                for k in i0..=i1 {
                    let va = k as f64 * h;
                    push_face_world_line(
                        cam,
                        face,
                        1.0,
                        0.0,
                        va,
                        aspect,
                        w_px,
                        h_px,
                        minor_half,
                        colors.grid_major,
                        out,
                    );
                }
            }
            let sqrt3 = 3.0_f64.sqrt();
            let cmin = (bmin - amax / sqrt3).min(bmin - amin / sqrt3);
            let cmax = (bmax - amin / sqrt3).max(bmax - amax / sqrt3);
            let k0 = (cmin / h).ceil() as i64;
            let k1 = (cmax / h).floor() as i64;
            if k1 - k0 <= 600 {
                for k in k0..=k1 {
                    let c = k as f64 * h;
                    push_face_world_line(
                        cam,
                        face,
                        1.0 / sqrt3,
                        1.0,
                        c,
                        aspect,
                        w_px,
                        h_px,
                        minor_half,
                        colors.grid_major,
                        out,
                    );
                }
            }
            let dmin = (bmin + amax / sqrt3).min(bmin + amin / sqrt3);
            let dmax = (bmax + amin / sqrt3).max(bmax + amax / sqrt3);
            let n0 = (dmin / h).ceil() as i64;
            let n1 = (dmax / h).floor() as i64;
            if n1 - n0 <= 600 {
                for k in n0..=n1 {
                    let c = k as f64 * h;
                    push_face_world_line(
                        cam,
                        face,
                        -1.0 / sqrt3,
                        1.0,
                        c,
                        aspect,
                        w_px,
                        h_px,
                        minor_half,
                        colors.grid_major,
                        out,
                    );
                }
            }
        }
    }
}

fn prepare_complex_draw_data(
    frame: &SceneFrame,
    view: &ViewData,
    cam: &ComplexCamera,
    style: &FrameStyle,
    viewport_px: [f32; 2],
    pixels_per_point: f32,
) -> PreparedDrawData {
    let w_px = viewport_px[0].max(1.0);
    let h_px = viewport_px[1].max(1.0);
    let aspect = f64::from(w_px) / f64::from(h_px);
    let (vra, vrb) = cam.face_visible_param_bounds(ComplexFace::Real, aspect);
    let rx0 = cam.axis_from_norm(AXIS_X_RE, vra[0]);
    let rx1 = cam.axis_from_norm(AXIS_X_RE, vra[1]);
    let ry0 = cam.axis_from_norm(AXIS_Y_RE, vrb[0]);
    let ry1 = cam.axis_from_norm(AXIS_Y_RE, vrb[1]);
    let xmin = rx0.min(rx1);
    let xmax = rx0.max(rx1);
    let ymin = ry0.min(ry1);
    let ymax = ry0.max(ry1);

    let mut line_vertices: Vec<LineVertex> = Vec::new();
    let mut grid_dots: Vec<PointInstance> = Vec::new();

    // 0. 正方体框架 12 条棱
    let mut frame_color = style.colors.axis;
    frame_color[3] *= 0.55;
    let frame_half = 0.5 * 1.05 * pixels_per_point;
    let mut verts: Vec<[f64; 3]> = Vec::with_capacity(8);
    for &u in &[0.0, 1.0] {
        for &v in &[0.0, 1.0] {
            for &w in &[0.0, 1.0] {
                verts.push([u, v, w]);
            }
        }
    }
    for i in 0..8 {
        for j in (i + 1)..8 {
            let diff = (0..3)
                .filter(|&k| (verts[i][k] - verts[j][k]).abs() > 0.5)
                .count();
            if diff == 1 {
                push_complex_line_local(
                    cam,
                    verts[i],
                    verts[j],
                    aspect,
                    w_px,
                    h_px,
                    frame_half,
                    frame_color,
                    -1.0,
                    &mut line_vertices,
                );
            }
        }
    }

    // 1. 三个面的网格
    for face in ComplexFace::ALL {
        if cam.infinite_a {
            push_complex_grid_infinite(
                cam,
                face,
                view.grid_mode,
                &style.colors,
                pixels_per_point,
                aspect,
                w_px,
                h_px,
                &mut line_vertices,
                &mut grid_dots,
            );
        } else {
            push_complex_grid(
                cam,
                face,
                view.grid_mode,
                &style.colors,
                pixels_per_point,
                aspect,
                w_px,
                h_px,
                &mut line_vertices,
                &mut grid_dots,
            );
        }
    }

    // 2. 三个面的坐标轴（零点所在直线；无限 A 版沿可见墙面延伸并渐隐）
    if view.show_axes {
        for face in ComplexFace::ALL {
            let (ia, ib) = face.axes();
            let zero_b = cam.axis_to_norm(ib, 0.0);
            let zero_a = cam.axis_to_norm(ia, 0.0);
            if cam.infinite_a {
                let (ra, rb) = cam.face_visible_param_bounds(face, aspect);
                if ra[0] >= ra[1] || rb[0] >= rb[1] {
                    continue;
                }
                let axis_w = 0.5 * AXIS_WIDTH_PX * pixels_per_point;
                if (rb[0]..=rb[1]).contains(&zero_b) {
                    push_faded_face_segment(
                        cam,
                        face,
                        [ra[0], zero_b],
                        [ra[1], zero_b],
                        aspect,
                        w_px,
                        h_px,
                        axis_w,
                        style.colors.axis,
                        -1.0,
                        &mut line_vertices,
                    );
                }
                if (ra[0]..=ra[1]).contains(&zero_a) {
                    push_faded_face_segment(
                        cam,
                        face,
                        [zero_a, rb[0]],
                        [zero_a, rb[1]],
                        aspect,
                        w_px,
                        h_px,
                        axis_w,
                        style.colors.axis,
                        -1.0,
                        &mut line_vertices,
                    );
                }
            } else {
                if (0.0..=1.0).contains(&zero_b) {
                    let l0 = ComplexCamera::face_local(face, 0.0, zero_b);
                    let l1 = ComplexCamera::face_local(face, 1.0, zero_b);
                    push_complex_line_local(
                        cam,
                        l0,
                        l1,
                        aspect,
                        w_px,
                        h_px,
                        0.5 * AXIS_WIDTH_PX * pixels_per_point,
                        style.colors.axis,
                        -1.0,
                        &mut line_vertices,
                    );
                }
                if (0.0..=1.0).contains(&zero_a) {
                    let l0 = ComplexCamera::face_local(face, zero_a, 0.0);
                    let l1 = ComplexCamera::face_local(face, zero_a, 1.0);
                    push_complex_line_local(
                        cam,
                        l0,
                        l1,
                        aspect,
                        w_px,
                        h_px,
                        0.5 * AXIS_WIDTH_PX * pixels_per_point,
                        style.colors.axis,
                        -1.0,
                        &mut line_vertices,
                    );
                }
            }
        }
    }

    // 3. 实对象直线（裁剪到实面）
    for (line, ls) in frame.lines.iter().zip(&frame.line_styles) {
        if !ls.visible {
            continue;
        }
        let Some(l) = line.try_to_3f64(1e-12) else {
            continue;
        };
        let [a, b, c] = l;
        let (p0, p1) = if b.abs() >= a.abs() {
            if b.abs() < 1e-18 {
                continue;
            }
            let y0 = -(a * xmin + c) / b;
            let y1 = -(a * xmax + c) / b;
            ([xmin, y0], [xmax, y1])
        } else {
            if a.abs() < 1e-18 {
                continue;
            }
            let x0 = -(b * ymin + c) / a;
            let x1 = -(b * ymax + c) / a;
            ([x0, ymin], [x1, ymax])
        };
        let Some((q0, q1)) = clip_line_to_rect(p0, p1, [xmin, ymin], [xmax, ymax]) else {
            continue;
        };
        let p0 = cam.face_world_to_param(ComplexFace::Real, q0[0], q0[1]);
        let p1 = cam.face_world_to_param(ComplexFace::Real, q1[0], q1[1]);
        push_faded_face_segment(
            cam,
            ComplexFace::Real,
            p0,
            p1,
            aspect,
            w_px,
            h_px,
            0.5 * ls.width_px * pixels_per_point,
            ls.color,
            if ls.ink { ls.stroke_seed } else { -1.0 },
            &mut line_vertices,
        );
    }

    // 4. 实对象圆锥曲线（参数采样、裁剪到实面）
    for (conic, cs) in frame.conics.iter().zip(&frame.conic_styles) {
        if !cs.visible {
            continue;
        }
        let param = conic.parametrization(1e-12);
        if matches!(
            param.kind(),
            crate::pakoo_forest::geo::conic::conic_index::ConicParamKind::Invalid
        ) {
            continue;
        }
        let samples: usize = if cam.infinite_a { 256 } else { 192 };
        let half_w = 0.5 * cs.width_px * pixels_per_point;
        let seed = if cs.ink { cs.stroke_seed } else { -1.0 };
        let mut prev: Option<[f64; 2]> = None;
        for i in 0..=samples {
            let theta = std::f64::consts::PI * i as f64 / samples as f64;
            let dot = param.point_at_uv(
                Complex::from_f64(theta.cos()),
                Complex::from_f64(theta.sin()),
            );
            let aff = dot
                .try_to_affine_f64(1e-9)
                .filter(|(x, y)| x.is_finite() && y.is_finite());
            match aff {
                Some((x, y)) => {
                    let cur = [x, y];
                    if let Some(prev) = prev {
                        if (cur[0] - prev[0]).abs() < 1e6 && (cur[1] - prev[1]).abs() < 1e6 {
                            if let Some((q0, q1)) =
                                clip_line_to_rect(prev, cur, [xmin, ymin], [xmax, ymax])
                            {
                                let p0 = cam.face_world_to_param(ComplexFace::Real, q0[0], q0[1]);
                                let p1 = cam.face_world_to_param(ComplexFace::Real, q1[0], q1[1]);
                                if cam.infinite_a {
                                    let fade = cam.face_local_fade(
                                        ComplexFace::Real,
                                        (p0[0] + p1[0]) * 0.5,
                                        (p0[1] + p1[1]) * 0.5,
                                        aspect,
                                    );
                                    if fade <= 0.002 {
                                        continue;
                                    }
                                    let mut c = cs.color;
                                    c[3] *= fade;
                                    let n0 = cam.local_to_ndc(
                                        ComplexCamera::face_local(ComplexFace::Real, p0[0], p0[1]),
                                        aspect,
                                    );
                                    let n1 = cam.local_to_ndc(
                                        ComplexCamera::face_local(ComplexFace::Real, p1[0], p1[1]),
                                        aspect,
                                    );
                                    push_ndc_segment(
                                        n0,
                                        n1,
                                        w_px,
                                        h_px,
                                        half_w,
                                        c,
                                        seed,
                                        &mut line_vertices,
                                    );
                                } else if let (Some(n0), Some(n1)) = (
                                    cam.real_world_to_ndc(q0[0], q0[1], aspect),
                                    cam.real_world_to_ndc(q1[0], q1[1], aspect),
                                ) {
                                    push_ndc_segment(
                                        n0,
                                        n1,
                                        w_px,
                                        h_px,
                                        half_w,
                                        cs.color,
                                        seed,
                                        &mut line_vertices,
                                    );
                                }
                            }
                        }
                    }
                    prev = Some(cur);
                }
                None => prev = None,
            }
        }
    }

    // 5. 实骈点/合点的复合对象配对指示线（投影到实面）
    for wave in &frame.d_dot_waves {
        if !wave.style.visible {
            continue;
        }
        append_ddot_wave(
            &wave.d_dot,
            &wave.style,
            frame.time_sec,
            [w_px, h_px],
            pixels_per_point,
            |p| {
                let ndc = cam.real_world_to_ndc(p[0], p[1], aspect)?;
                (ndc[0].is_finite() && ndc[1].is_finite()).then_some((ndc, 1.0))
            },
            |p| {
                if cam.infinite_a {
                    let a = cam.axis_to_norm(AXIS_X_RE, p[0]);
                    let b = cam.axis_to_norm(AXIS_Y_RE, p[1]);
                    cam.face_local_fade(ComplexFace::Real, a, b, aspect)
                } else {
                    1.0
                }
            },
            &mut line_vertices,
        );
    }

    // 5.5 复合对象配对指示线：非实骈点/合点/汆点选中时分别在两个虚平面内绘制。
    for wave in &frame.complex_waves {
        if !wave.style.visible {
            continue;
        }
        for face in [ComplexFace::X, ComplexFace::Y] {
            append_complex_ddot_wave(
                &wave.d_dot,
                &wave.style,
                face,
                cam,
                frame.time_sec,
                [w_px, h_px],
                pixels_per_point,
                aspect,
                &mut line_vertices,
            );
        }
    }

    // 6. 跨面辅助连线：选中虚点时，实面到共享轴的垂线 + 虚面内垂线。
    // 虚点本身不画实面点，但实面上的跨面辅助连线仍然绘制。
    for cd in &frame.complex_dots {
        let p = cd.point;
        let ds = &cd.style;
        if !ds.visible || !ds.selected || p.is_real() {
            continue;
        }
        let proj = cam.project_point(p, aspect);
        if proj.iter().all(|v| v.is_none()) {
            continue;
        }
        // 颜色介于对象主色与选中光晕色之间（同名淡色）。
        let guide_color = cd.guide_color;
        let half = 0.5 * 1.05 * pixels_per_point;
        let u = cam.axis_to_norm(AXIS_X_RE, p.x_re);
        let v = cam.axis_to_norm(AXIS_Y_RE, p.y_re);
        let wxi = cam.axis_to_norm(AXIS_X_IM, p.x_im);
        let wyi = cam.axis_to_norm(AXIS_Y_IM, p.y_im);
        // 实面 → X 复面
        if proj[0].is_some() && proj[1].is_some() {
            push_faded_face_segment(
                cam,
                ComplexFace::Real,
                [u, v],
                [u, 0.0],
                aspect,
                w_px,
                h_px,
                half,
                guide_color,
                -1.0,
                &mut line_vertices,
            );
            push_faded_face_segment(
                cam,
                ComplexFace::X,
                [u, 0.0],
                [u, wxi],
                aspect,
                w_px,
                h_px,
                half,
                guide_color,
                -1.0,
                &mut line_vertices,
            );
        }
        // 实面 → Y 复面
        if proj[0].is_some() && proj[2].is_some() {
            push_faded_face_segment(
                cam,
                ComplexFace::Real,
                [u, v],
                [1.0, v],
                aspect,
                w_px,
                h_px,
                half,
                guide_color,
                -1.0,
                &mut line_vertices,
            );
            push_faded_face_segment(
                cam,
                ComplexFace::Y,
                [v, 0.0],
                [v, wyi],
                aspect,
                w_px,
                h_px,
                half,
                guide_color,
                -1.0,
                &mut line_vertices,
            );
        }
    }

    // 6.5 坐标轴指示轴：沿正方体外圈四条指定棱的彩色指示线，末端标签由标签层绘制。
    for indicator in &COMPLEX_AXIS_INDICATORS {
        let p0 = cam.local_to_ndc(indicator.start, aspect);
        let p1 = cam.local_to_ndc(indicator.end, aspect);
        push_ndc_segment(
            p0,
            p1,
            w_px,
            h_px,
            0.5 * 2.4 * pixels_per_point,
            indicator.color,
            -1.0,
            &mut line_vertices,
        );
    }

    // 7. 点：网格点 + 实面实点 + 复点三面投影
    let mut point_instances: Vec<PointInstance> = Vec::new();
    point_instances.extend(grid_dots);
    let push_point = |ndc: [f64; 2],
                      radius_px: f32,
                      color: [f32; 4],
                      shape: u32,
                      selected: u32,
                      out: &mut Vec<PointInstance>| {
        if !ndc[0].is_finite() || !ndc[1].is_finite() {
            return;
        }
        if ndc[0].abs() > 1.2 || ndc[1].abs() > 1.2 {
            return;
        }
        out.push(PointInstance {
            center_ndc: [ndc[0] as f32, ndc[1] as f32],
            radius_px,
            color,
            shape,
            selected,
        });
    };

    for (dot, ds) in frame.dots.iter().zip(&frame.dot_styles) {
        if !ds.visible {
            continue;
        }
        let Some((x, y)) = dot.to_affine_f64() else {
            continue;
        };
        let Some((ndc, fade)) = cam.real_world_projection_info(x, y, aspect) else {
            continue;
        };
        let mut color = ds.color;
        color[3] *= fade;
        if color[3] <= 0.002 {
            continue;
        }
        push_point(
            ndc,
            ds.radius_px * pixels_per_point,
            color,
            ds.shape.shader_code(),
            u32::from(ds.selected),
            &mut point_instances,
        );
    }
    for (dd, ds) in frame.d_dots.iter().zip(&frame.d_dot_styles) {
        if !ds.visible {
            continue;
        }
        for d in [dd.p(), dd.q()] {
            let Some((x, y)) = d.to_affine_f64() else {
                continue;
            };
            let Some((ndc, fade)) = cam.real_world_projection_info(x, y, aspect) else {
                continue;
            };
            let mut color = ds.color;
            color[3] *= fade;
            if color[3] <= 0.002 {
                continue;
            }
            push_point(
                ndc,
                ds.radius_px * pixels_per_point,
                color,
                0,
                u32::from(ds.selected),
                &mut point_instances,
            );
        }
    }
    for cd in &frame.complex_dots {
        let ds = &cd.style;
        if !ds.visible {
            continue;
        }
        let proj = cam.project_point_info(cd.point, aspect);
        let radius = ds.radius_px * pixels_per_point;
        if cd.point.is_real() {
            if let Some((ndc, fade)) = proj[0] {
                let mut color = ds.color;
                color[3] *= fade;
                if color[3] > 0.002 {
                    push_point(
                        ndc,
                        radius,
                        color,
                        ds.shape.shader_code(),
                        u32::from(ds.selected),
                        &mut point_instances,
                    );
                }
            }
        } else {
            // 虚点不画实平面上的点；只在 X / Y 复平面绘制投影点。
            for item in proj.into_iter().skip(1).flatten() {
                let (ndc, fade) = item;
                let mut color = ds.color;
                color[3] *= fade;
                if color[3] > 0.002 {
                    push_point(
                        ndc,
                        radius,
                        color,
                        ds.shape.shader_code(),
                        u32::from(ds.selected),
                        &mut point_instances,
                    );
                }
            }
        }
    }

    // 8. 统一 uniform：复用平面视图的 2D 管线，但关闭全屏网格/灭线与 conic 实例。
    let w_pt = f64::from(w_px) / f64::from(pixels_per_point.max(1e-3));
    let h_pt = f64::from(h_px) / f64::from(pixels_per_point.max(1e-3));
    PreparedDrawData {
        uniforms: CanvasUniforms {
            viewport_px: [w_px, h_px],
            grid_mode: 0,
            minor_line_px: GRID_MINOR_LINE_PX * pixels_per_point,
            grid_inv_col0: [1.0, 0.0, 0.0, 0.0],
            grid_inv_col1: [0.0, 1.0, 0.0, 0.0],
            grid_inv_col2: [0.0, 0.0, 1.0, 0.0],
            grid_minor_color: style.colors.grid_minor,
            grid_major_color: style.colors.grid_major,
            major_line_px: GRID_MAJOR_LINE_PX * pixels_per_point,
            major_every: MAJOR_EVERY as f32,
            show_horizon: 0,
            horizon_line_px: HORIZON_LINE_PX * pixels_per_point,
            horizon_glow_px: HORIZON_GLOW_PX * pixels_per_point,
            view_kind: 0,
            _pad_compact: 0,
            compact_radius_grid: 1.0,
            horizon_abc: [0.0, 0.0, 1.0, 0.0],
            horizon_color: style.colors.horizon,
            compact_e1: [1.0, 0.0, 0.0, 1.0],
            compact_e2: [0.0, 1.0, 0.0, 1.0],
            compact_normal: [0.0, 0.0, -1.0, 0.0],
            compact_grid_shift: [0.0; 4],
            compact_old_inf_color: style.colors.horizon,
            compact_outer_bg: [
                style.colors.background[0],
                style.colors.background[1],
                style.colors.background[2],
                1.0,
            ],
            line_style: style.line_style.shader_code(),
            pixels_per_point,
            ink_freq: 1.0 / INK_CELL_PT as f32,
            _pad_style: 0.0,
            compact_world: [0.0; 4],
            // 油墨 shader 通过该逆变换取 world_xy；复仿射视图用逻辑 pt 作为世界
            // 单元，保证油墨噪声尺寸与平面视图一致。
            world_inv_col0: [(w_pt * 0.5) as f32, 0.0, 0.0, 0.0],
            world_inv_col1: [0.0, (h_pt * 0.5) as f32, 0.0, 0.0],
            world_inv_col2: [0.0, 0.0, 1.0, 0.0],
        },
        axis_vertex_count: 0,
        line_vertices,
        conic_instances: Vec::new(),
        compact_axis_count: 0,
        compact_curve_instances: Vec::new(),
        point_instances,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pakoo_forest::geo::Line;
    use crate::scene::frame::SceneFrame;
    use crate::scene::style::{CanvasColors, DdotStyle, LineStyle};
    use crate::view::ViewData;
    use crate::view::grid::GridMode;
    use crate::view::model::ViewKind;

    fn default_style(dark: bool) -> FrameStyle {
        FrameStyle {
            dark,
            colors: if dark {
                CanvasColors::DARK
            } else {
                CanvasColors::LIGHT
            },
            line_style: crate::view::LineStyleId::Normal,
        }
    }

    #[test]
    fn prepare_draws_plane_view_defaults_and_axes() {
        // 默认平面视图：空白网格、坐标轴与刻度关闭、灭线开启。
        let view = ViewData::default();
        assert_eq!(view.grid_mode, GridMode::Off);
        assert!(!view.show_axes && !view.show_tick_labels && view.show_horizon);
        let frame = SceneFrame::new();
        let data = prepare_draw_data(&frame, &view, &default_style(true), [800.0, 600.0], 1.0);
        assert_eq!(data.uniforms.grid_mode, 0);
        assert_eq!(data.uniforms.show_horizon, 1);
        assert_eq!(data.axis_vertex_count, 0);

        // 显式开启主要+次要网格与坐标轴：仅 2 条坐标轴在直线缓冲里。
        let mut view2 = ViewData::default();
        view2.grid_mode = GridMode::Full;
        view2.show_axes = true;
        let data2 = prepare_draw_data(&frame, &view2, &default_style(true), [800.0, 600.0], 1.0);
        assert_eq!(data2.uniforms.grid_mode, 2);
        assert_eq!(data2.axis_vertex_count, 12);
        assert_eq!(data2.line_vertices.len(), 12);
        assert!(
            data2
                .line_vertices
                .iter()
                .all(|v| v.color == CanvasColors::DARK.axis)
        );
    }

    #[test]
    fn grid_modes_map_to_uniform() {
        let frame = SceneFrame::new();
        let mut view = ViewData::default();
        for (mode, code) in [
            (GridMode::Off, 0),
            (GridMode::Major, 1),
            (GridMode::Full, 2),
            (GridMode::Dots, 3),
            (GridMode::Triangle, 4),
        ] {
            view.grid_mode = mode;
            let data = prepare_draw_data(&frame, &view, &default_style(true), [800.0, 600.0], 1.0);
            assert_eq!(data.uniforms.grid_mode, code, "{mode:?}");
        }
    }

    #[test]
    fn horizon_line_is_normalized_ndc_coefficients() {
        let frame = SceneFrame::new();
        let mut view = ViewData::default();
        view.show_horizon = true;
        // 前视视角：灭线进入画面
        view.proj_matrix = Mat3F64::FRONT_VIEW.m;
        let data = prepare_draw_data(&frame, &view, &default_style(true), [800.0, 600.0], 1.0);
        assert_eq!(data.uniforms.show_horizon, 1);
        let n =
            (data.uniforms.horizon_abc[0].powi(2) + data.uniforms.horizon_abc[1].powi(2)).sqrt();
        assert!((n - 1.0).abs() < 1e-6, "灭线系数 (a,b) 应归一化");
        // 前视：灭线在 NDC 为 y = const 的横线（a ≈ 0）
        assert!(data.uniforms.horizon_abc[0].abs() < 1e-6);
    }

    #[test]
    fn axis_layer_precedes_user_geometry() {
        let mut view = ViewData::default();
        view.show_axes = true;
        let mut frame = SceneFrame::new();
        frame.draw_line_with(Line::from_f64s(1.0, 0.0, 0.0), LineStyle::default());
        let data = prepare_draw_data(&frame, &view, &default_style(true), [800.0, 600.0], 1.0);
        assert_eq!(data.axis_vertex_count, 12);
        assert!(data.line_vertices.len() > data.axis_vertex_count);
    }

    #[test]
    fn ddot_wave_growth_saturates_with_distance() {
        let tiny = 1e-4_f64;
        assert!((ddot_wave_amplitude_len(tiny) / tiny - 1.0).abs() < 1e-3);
        assert!(
            (ddot_wave_cycles(tiny) / tiny - DDOT_WAVE_FREQ / std::f64::consts::TAU).abs() < 1e-3
        );

        let mut prev_amp = 0.0_f64;
        let mut prev_cycles = 0.0_f64;
        for len in [0.25_f64, 1.0, 3.0, 10.0, 40.0, 200.0, 1000.0] {
            let amp = ddot_wave_amplitude_len(len);
            let cycles = ddot_wave_cycles(len);
            assert!(amp > prev_amp, "振幅应随距离单调增加：{len}");
            assert!(cycles > prev_cycles, "周期数应随距离单调增加：{len}");
            assert!(amp < DDOT_WAVE_AMPLITUDE_HALF_LEN);
            assert!(cycles < DDOT_WAVE_MAX_CYCLES);
            prev_amp = amp;
            prev_cycles = cycles;
        }
        assert!(ddot_wave_amplitude_len(1000.0) > 9.9);
        assert!(ddot_wave_cycles(1000.0) > 4.9);
    }

    #[test]
    fn selected_ddot_wave_animates_and_respects_degenerate_input() {
        let ddot = Ddot::new(
            Dot::from_affine_f64(0.0, 0.0),
            Dot::from_affine_f64(3.0, 0.0),
        );
        let mut style = DdotStyle::default();
        style.selected = true;
        style.color = [1.0, 0.2, 0.2, 1.0];
        style.wave_width_px = 2.5;

        let view = ViewData::default();
        let mut frame = SceneFrame::new();
        frame.time_sec = 0.0;
        frame.draw_d_dot_wave_with(ddot, style.clone());
        let a = prepare_draw_data(&frame, &view, &default_style(true), [800.0, 600.0], 1.0);
        assert!(!a.line_vertices.is_empty(), "选中骈点应生成波浪线段");
        assert!(
            a.line_vertices
                .iter()
                .any(|v| (v.color[3] - 1.0).abs() < 1e-6),
            "应有主波浪线"
        );
        assert!(
            a.line_vertices.iter().any(|v| v.color[3] < 0.5),
            "应有 GMK2 式低 alpha 光晕波浪"
        );
        let positions_a: Vec<[f32; 2]> = a.line_vertices.iter().map(|v| v.pos_ndc).collect();

        frame.time_sec = 0.5;
        let b = prepare_draw_data(&frame, &view, &default_style(true), [800.0, 600.0], 1.0);
        let positions_b: Vec<[f32; 2]> = b.line_vertices.iter().map(|v| v.pos_ndc).collect();
        assert_ne!(positions_a, positions_b, "时间推进后波浪应移动");

        let c = prepare_draw_data(&frame, &view, &default_style(true), [800.0, 600.0], 1.0);
        let positions_c: Vec<[f32; 2]> = c.line_vertices.iter().map(|v| v.pos_ndc).collect();
        assert_eq!(positions_b, positions_c, "同一时间绘制应确定一致");

        // 未选中不提交波浪
        let empty = SceneFrame::new();
        assert!(
            prepare_draw_data(&empty, &view, &default_style(true), [800.0, 600.0], 1.0)
                .line_vertices
                .is_empty()
        );

        // 无穷远/非有限端点不生成波浪
        let bad = Ddot::new(Dot::I, Dot::from_affine_f64(1.0, 2.0));
        let mut frame3 = SceneFrame::new();
        frame3.draw_d_dot_wave_with(bad, style);
        assert!(
            prepare_draw_data(&frame3, &view, &default_style(true), [800.0, 600.0], 1.0)
                .line_vertices
                .is_empty()
        );
    }

    #[test]
    fn selected_ddot_wave_works_in_compact_view() {
        let ddot = Ddot::new(
            Dot::from_affine_f64(-1.0, 0.0),
            Dot::from_affine_f64(1.0, 0.0),
        );
        let mut style = DdotStyle::default();
        style.selected = true;
        let view = ViewData::default_for(ViewKind::Compact);
        let mut frame = SceneFrame::new();
        frame.draw_d_dot_wave_with(ddot, style);
        let data = prepare_draw_data(&frame, &view, &default_style(true), [800.0, 600.0], 1.0);
        assert!(
            !data.line_vertices.is_empty(),
            "紧凑视图也应生成 NDC 波浪线段"
        );
        assert!(
            data.line_vertices
                .iter()
                .all(|v| { v.pos_ndc[0].is_finite() && v.pos_ndc[1].is_finite() })
        );
    }
    #[test]
    fn ink_style_uniform_and_line_seed_propagate() {
        use crate::pakoo_forest::geo::Line;
        use crate::scene::style::LineStyle;
        use crate::view::LineStyleId;

        let view = ViewData::default();
        let mut frame = SceneFrame::new();
        frame.draw_line_with(
            Line::from_f64s(0.0, 1.0, 0.0),
            LineStyle {
                stroke_seed: 17.0,
                ..LineStyle::default()
            },
        );
        let ink_style = FrameStyle {
            dark: false,
            colors: CanvasColors::LIGHT,
            line_style: LineStyleId::Ink,
        };
        let data = prepare_draw_data(&frame, &view, &ink_style, [800.0, 600.0], 1.0);
        assert_eq!(data.uniforms.line_style, 1);
        assert_eq!(data.line_vertices.len(), 6);
        assert!(data.line_vertices.iter().all(|v| v.stroke_seed == 17.0));

        let normal_style = FrameStyle {
            line_style: LineStyleId::Normal,
            ..ink_style
        };
        let data = prepare_draw_data(&frame, &view, &normal_style, [800.0, 600.0], 1.0);
        assert_eq!(data.uniforms.line_style, 0);

        // 非油墨笔画（光晕等）写负 seed，着色器据此跳过噪声。
        let mut frame_no_ink = SceneFrame::new();
        frame_no_ink.draw_line_with(
            Line::from_f64s(0.0, 1.0, 0.0),
            LineStyle {
                stroke_seed: 5.0,
                ink: false,
                ..LineStyle::default()
            },
        );
        let data = prepare_draw_data(&frame_no_ink, &view, &ink_style, [800.0, 600.0], 1.0);
        assert!(data.line_vertices.iter().all(|v| v.stroke_seed < 0.0));

        // 坐标轴也不使用油墨 seed。
        let mut view_axes = ViewData::default();
        view_axes.show_axes = true;
        let data = prepare_draw_data(
            &SceneFrame::new(),
            &view_axes,
            &ink_style,
            [800.0, 600.0],
            1.0,
        );
        assert!(data.line_vertices.iter().all(|v| v.stroke_seed < 0.0));
    }

    #[test]
    fn complex_view_prepare_draws_three_face_points_and_selected_guides() {
        use crate::scene::build::build_into;
        use crate::scene::frame::SceneInput;
        use crate::scene::state::ViewState;

        let dsl = "O: d_xyz_f_f_f 0 0 1\nA: d_xyz_f_f_f 1 0 1\nC: c_circle_cp_d_d O A\nL: l_abc_f_f_f 0 1 -3\ndd: dd_ins_l_c L C\n";
        let mut monkey = crate::monkey::Monkey::from_dsl(dsl).expect("解析成功");
        monkey.solve();
        let dd_id = monkey.id_of("dd").unwrap();
        let mut view = ViewData::default_for(ViewKind::Complex);
        view.grid_mode = GridMode::Off;
        view.show_axes = false;
        view.show_tick_labels = false;

        let style = default_style(false);
        let neutral = ViewState::default();
        let mut frame = SceneFrame::new();
        build_into(
            &mut frame,
            &SceneInput {
                monkey: &monkey,
                view: &view,
                viewport_px: [800.0, 600.0],
                pixels_per_point: 1.0,
                style,
                state: &neutral,
                previews: &[],
                time: 0.0,
            },
        );
        let data = prepare_draw_data(&frame, &view, &style, [800.0, 600.0], 1.0);
        // 实点 O/A（2）+ 虚骈点两分点 × 两个虚面（4）；虚点不再画实面点
        assert_eq!(data.point_instances.len(), 6);
        assert_eq!(data.uniforms.grid_mode, 0);
        assert_eq!(data.uniforms.show_horizon, 0);
        assert!(
            data.line_vertices.len() > 72,
            "应包含立方体棱 + 实线 + 实圆锥曲线"
        );
        assert!(data.conic_instances.is_empty(), "复视图不走上屏实例 conic");
        assert!(
            data.line_vertices
                .iter()
                .all(|v| v.pos_ndc[0].is_finite() && v.pos_ndc[1].is_finite())
        );

        // 选中虚骈点：两个复分点各产生 4 段跨面辅助连线（共 48 顶点），
        // 并在 X/Y 两个虚平面各生成一条复合对象配对指示线。
        let selected = ViewState {
            selected: Some(dd_id),
            ..Default::default()
        };
        let mut frame_sel = SceneFrame::new();
        build_into(
            &mut frame_sel,
            &SceneInput {
                monkey: &monkey,
                view: &view,
                viewport_px: [800.0, 600.0],
                pixels_per_point: 1.0,
                style,
                state: &selected,
                previews: &[],
                time: 0.0,
            },
        );
        assert_eq!(
            frame_sel.complex_wave_count(),
            1,
            "选中虚骈点应生成一条复合对象配对指示线请求"
        );
        let data_sel = prepare_draw_data(&frame_sel, &view, &style, [800.0, 600.0], 1.0);
        assert!(
            data_sel.line_vertices.len() > data.line_vertices.len() + 48,
            "选中虚点应追加跨面辅助连线与两个虚面的复合对象配对指示线"
        );
        assert_eq!(
            data_sel
                .point_instances
                .iter()
                .filter(|p| p.selected != 0)
                .count(),
            4,
            "两个虚分点在 X/Y 两个虚面各选中高亮一个投影点"
        );
    }

    #[test]
    fn complex_axis_indicators_add_four_colored_segments() {
        use crate::view::complex::COMPLEX_AXIS_INDICATORS;
        use crate::view::model::ViewKind;

        let mut view = ViewData::default_for(ViewKind::Complex);
        view.grid_mode = GridMode::Off;
        view.show_axes = false;
        view.show_tick_labels = false;
        let style = default_style(false);
        let data = prepare_draw_data(&SceneFrame::new(), &view, &style, [1200.0, 900.0], 1.0);
        // 正方体 12 条棱（72 顶点）+ 4 条指示轴（24 顶点）。
        assert_eq!(data.line_vertices.len(), 96);
        for ind in &COMPLEX_AXIS_INDICATORS {
            let count = data
                .line_vertices
                .iter()
                .filter(|v| v.color == ind.color)
                .count();
            assert_eq!(count, 6, "{} 指示线应为 6 个顶点", ind.name);
        }
    }

    #[test]
    fn complex_infinite_a_prepare_draws_faded_walls_and_keeps_cube_indicators() {
        use crate::scene::build::build_into;
        use crate::scene::frame::SceneInput;
        use crate::scene::state::ViewState;
        use crate::view::model::ViewKind;

        let dsl = "O: d_xyz_f_f_f 0 0 1\nA: d_xyz_f_f_f 2 0 1\nC: c_circle_cp_d_d O A\nL: l_abc_f_f_f 0 1 -3\ndd: dd_ins_l_c L C\nfar: d_xyz_f_f_f -8 0 1\n";
        let mut monkey = crate::monkey::Monkey::from_dsl(dsl).expect("解析成功");
        monkey.solve();
        let mut view = ViewData::default_for(ViewKind::ComplexInfiniteA);
        view.grid_mode = GridMode::Full;
        view.show_axes = true;
        view.show_tick_labels = true;
        let style = default_style(false);
        let neutral = ViewState::default();
        let mut frame = SceneFrame::new();
        build_into(
            &mut frame,
            &SceneInput {
                monkey: &monkey,
                view: &view,
                viewport_px: [1200.0, 900.0],
                pixels_per_point: 1.0,
                style,
                state: &neutral,
                previews: &[],
                time: 0.0,
            },
        );
        assert_eq!(
            frame.complex_dots().len(),
            2,
            "无限 A 版也必须收集虚骈点分点（与有限复仿射视图一致）"
        );
        let data = prepare_draw_data(&frame, &view, &style, [1200.0, 900.0], 1.0);
        assert!(
            data.line_vertices.len() > 5000,
            "无限墙面网格应生成足够多线段: {}",
            data.line_vertices.len()
        );
        // 远处网格/线段存在半透明渐隐顶点。
        assert!(
            data.line_vertices
                .iter()
                .any(|v| v.color[3] > 0.005 && v.color[3] < 0.95),
            "渐隐域内应出现半透明线顶点"
        );
        // 延伸方向上的远点可见且 alpha 已被渐隐；同时保留实几何。
        assert!(
            data.line_vertices
                .iter()
                .all(|v| v.pos_ndc[0].is_finite() && v.pos_ndc[1].is_finite())
        );
        assert!(
            data.point_instances
                .iter()
                .any(|p| p.color[3] > 0.005 && p.color[3] < 0.95),
            "远处点应渐隐"
        );
        // 四条彩色指示轴仍在（颜色精确匹配）。
        for ind in &crate::view::complex::COMPLEX_AXIS_INDICATORS {
            assert!(
                data.line_vertices.iter().any(|v| v.color == ind.color),
                "缺少指示轴 {}",
                ind.name
            );
        }
        // 旧有限复仿射视图行为不变：远点不可见。
        let old_view = ViewData::default_for(ViewKind::Complex);
        let mut old_frame = SceneFrame::new();
        build_into(
            &mut old_frame,
            &SceneInput {
                monkey: &monkey,
                view: &old_view,
                viewport_px: [1200.0, 900.0],
                pixels_per_point: 1.0,
                style,
                state: &neutral,
                previews: &[],
                time: 0.0,
            },
        );
        let old_data = prepare_draw_data(&old_frame, &old_view, &style, [1200.0, 900.0], 1.0);
        assert_eq!(
            old_data.point_instances.len(),
            6,
            "旧有限视图保留 O/A 与虚骈点两虚面投影，但不绘制延伸区远点"
        );
        // 新视图：O/A + 延伸区远点 + 虚骈点两个分点在 X/Y 两虚面投影（4）= 7。
        assert_eq!(
            data.point_instances.len(),
            7,
            "无限 A 版应绘制延伸区远点与两个虚面上的虚对象投影"
        );
    }

    #[test]
    fn complex_grid_modes_and_dots_add_lines_or_points() {
        let mut view = ViewData::default_for(ViewKind::Complex);
        view.show_axes = false;
        view.show_tick_labels = false;
        view.grid_mode = GridMode::Off;
        let style = default_style(true);
        let frame = SceneFrame::new();
        let off = prepare_draw_data(&frame, &view, &style, [800.0, 600.0], 1.0);
        view.grid_mode = GridMode::Full;
        let full = prepare_draw_data(&frame, &view, &style, [800.0, 600.0], 1.0);
        assert!(full.line_vertices.len() > off.line_vertices.len() + 72);
        view.grid_mode = GridMode::Dots;
        let dots = prepare_draw_data(&frame, &view, &style, [800.0, 600.0], 1.0);
        assert!(dots.point_instances.len() >= 27, "点状网格应生成三面格点");
        view.grid_mode = GridMode::Triangle;
        let tri = prepare_draw_data(&frame, &view, &style, [800.0, 600.0], 1.0);
        assert!(tri.line_vertices.len() > off.line_vertices.len() + 72);
    }
}
