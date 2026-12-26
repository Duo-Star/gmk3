use crate::canvas::camera::{
    CanvasUniforms, CompactCurveInstance, ConicInstance, LineVertex, Mat3F64, PointInstance,
    PreparedDrawData, ProjectiveCamera, clip_line_to_ndc, extrude_line_quad,
};
use crate::canvas::labels::{CanvasLabel, collect_canvas_labels};
use crate::canvas::projection::{
    CompactCamera, ViewData, ViewProjection, disk_ndc_radii,
};
use crate::canvas::styles::{CanvasColors, ConicStyle, DdotStyle, DotStyle, LineStyle};
use crate::pakoo_forest::geo::d_dot::Ddot;
use crate::pakoo_forest::geo::{conic::Conic, dot::Dot, line::Line};

// ---------------------------------------------------------------------------
// 网格与坐标轴：显示参数
// ---------------------------------------------------------------------------

/// 次网格线的目标像素间距（喂给 nice numbers 算法）
const MINOR_TARGET_PX: f64 = 24.0;
/// 主网格与次网格步长比（主网格线每隔 5 条次网格线一条）
// 可见性：
pub(crate) const MAJOR_EVERY: i64 = 5;

/// 次/主网格线像素线宽与坐标轴线宽（颜色见 `CanvasColors`）
const GRID_MINOR_LINE_PX: f32 = 1.0;
const GRID_MAJOR_LINE_PX: f32 = 1.15;
const AXIS_WIDTH_PX: f32 = 1.3;

/// 灭线：核心细线半宽与光晕高斯宽度（px）
const HORIZON_LINE_PX: f32 = 0.8;
const HORIZON_GLOW_PX: f32 = 16.0;

/// 网格显示模式（DSL 字段 `view ... grid=off|major|full|dots|triangle`）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GridMode {
    /// 空白（不显示网格）
    Off,
    /// 仅主要网格
    Major,
    /// 主要 + 次要网格（默认）
    #[default]
    Full,
    /// 点状网格：每个点都是主要网格交点
    Dots,
    /// 正三角网格：三族等距直线（竖线 + ±30° 斜线），形成正三角形格点
    Triangle,
}

impl GridMode {
    /// 全部模式（属性栏图标按钮顺序；文案见 `i18n::grid_mode`）。
    pub const ALL: [GridMode; 5] = [
        GridMode::Off,
        GridMode::Major,
        GridMode::Full,
        GridMode::Dots,
        GridMode::Triangle,
    ];

    /// 着色器编号（0 空白 / 1 主要 / 2 主要+次要 / 3 点状 / 4 正三角）。
    #[inline]
    pub fn as_u32(self) -> u32 {
        match self {
            GridMode::Off => 0,
            GridMode::Major => 1,
            GridMode::Full => 2,
            GridMode::Dots => 3,
            GridMode::Triangle => 4,
        }
    }
}

/// 美观步长（nice numbers）算法 —— Heckbert, Graphics Gems I (1990)。
/// 把任意正数舍入到 1-2-5 序列：`{1, 2, 5} × 10ᵏ`。
pub fn nice_step(raw: f64) -> f64 {
    if !raw.is_finite() || raw <= 0.0 {
        return 1.0;
    }
    let exp = raw.log10().floor();
    let base = 10f64.powf(exp);
    let frac = raw / base;
    let nice_frac = if frac < 1.5 {
        1.0
    } else if frac < 3.0 {
        2.0
    } else if frac < 7.0 {
        5.0
    } else {
        10.0
    };
    nice_frac * base
}

/// 网格次步长：**只由仿射视图（`half_height` / `aspect` / 视口像素）决定，
/// 与 `proj_matrix` 无关**。
pub fn grid_minor_step(camera: &ProjectiveCamera, aspect: f64, viewport_px: [f32; 2]) -> f64 {
    let w_px = f64::from(viewport_px[0].max(1.0));
    let h_px = f64::from(viewport_px[1].max(1.0));
    let world_per_px =
        (2.0 * camera.half_height * aspect / w_px).max(2.0 * camera.half_height / h_px);
    nice_step(world_per_px * MINOR_TARGET_PX)
}

/// 压缩视图在圆盘中心处的网格次步长（由圆盘直径像素与球半径 `radius` 决定）。
pub fn grid_minor_step_compact(cam: &CompactCamera, aspect: f64, viewport_px: [f32; 2]) -> f64 {
    let w_px = f64::from(viewport_px[0].max(1.0));
    let h_px = f64::from(viewport_px[1].max(1.0));
    let [rx, ry] = disk_ndc_radii(aspect);
    let disk_px = (rx * w_px).min(ry * h_px).max(1.0);
    let world_per_px = (2.0 * cam.radius) / disk_px;
    nice_step(world_per_px * MINOR_TARGET_PX)
}

/// 网格原点对齐偏移：把世界坐标平移一个**网格周期的整数倍**，
/// 让着色器中的 f32 坐标保持在视口附近，同时不改变任何网格图案。
///
/// 普通/主要/次要/点状网格的周期就是 `major_step`（x、y 独立）。
/// 正三角网格的周期是 x 方向 `2·h`、y 方向 `2·h/√3`：若像普通网格那样
/// 按 `h` 平移 y，网格相位会随视口中心每跨过半个主格而跳变，且与 CPU 的
/// 三角格点吸附坐标错位。
#[inline]
fn grid_origin_snap(
    ref_x: f64,
    ref_y: f64,
    major_step: f64,
    mode: GridMode,
) -> (f64, f64) {
    let (period_x, period_y) = if mode == GridMode::Triangle {
        const SQRT3: f64 = 1.732_050_807_568_877_2;
        (2.0 * major_step, 2.0 * major_step / SQRT3)
    } else {
        (major_step, major_step)
    };
    (
        (ref_x / period_x).round() * period_x,
        (ref_y / period_y).round() * period_y,
    )
}

/// 在 `f64` 下构造 `NDC -> 次网格单位坐标` 的 3x3 逆变换矩阵：
/// 预先把原点对齐到当前视口附近的一个完整网格周期，消除高倍缩放/大平移下的 `f32` 抖动，
/// 同时在射影视角下严格保持所有主/次/点状/正三角网格的射影不变性与世界坐标相位。
fn build_grid_inv_matrix(
    camera: &ProjectiveCamera,
    h_inv: &Mat3F64,
    minor_step: f64,
    mode: GridMode,
) -> Mat3F64 {
    let major_step = minor_step * (MAJOR_EVERY as f64);

    let center_w = h_inv.mul_vec([0.0, 0.0, 1.0]);
    let (ref_x, ref_y) = if center_w[2].abs() > 1e-4 {
        let wx = center_w[0] / center_w[2];
        let wy = center_w[1] / center_w[2];
        if wx.abs() < 1e9 * major_step && wy.abs() < 1e9 * major_step {
            (wx, wy)
        } else {
            (camera.center[0], camera.center[1])
        }
    } else {
        (camera.center[0], camera.center[1])
    };

    let (snap_x, snap_y) = grid_origin_snap(ref_x, ref_y, major_step, mode);

    let inv_s = 1.0 / minor_step;
    let to_grid = Mat3F64 {
        m: [
            [inv_s, 0.0, -snap_x * inv_s],
            [0.0, inv_s, -snap_y * inv_s],
            [0.0, 0.0, 1.0],
        ],
    };
    to_grid.mul_mat(h_inv)
}

/// 把世界坐标系直线（系数 `[a, b, c]`：`a·x + b·y + c = 0`）经
/// `h_invᵀ` 变换到 NDC、截断并挤出为三角形顶点。
#[inline]
fn push_world_line(
    l_world: [f64; 3],
    h_inv: &Mat3F64,
    w_px: f32,
    h_px: f32,
    half_width_px: f32,
    color: [f32; 4],
    out: &mut Vec<LineVertex>,
) {
    let l_ndc = h_inv.mul_cov(l_world);
    if let Some((p0, p1)) = clip_line_to_ndc(l_ndc) {
        extrude_line_quad(p0, p1, w_px, h_px, half_width_px, color, out);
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
    let dot_re = dot.to_3f64();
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
    out: &mut Vec<CompactCurveInstance>,
) {
    let l_q = m_t.mul_vec(l_world);
    let max_abs = l_q[0].abs().max(l_q[1].abs()).max(l_q[2].abs());
    if max_abs > 1e-15 {
        let s = 1.0 / max_abs;
        out.push(CompactCurveInstance {
            quad_abc: [0.0; 3],
            quad_def: [0.0; 3],
            linear_xyz: [(l_q[0] * s) as f32, (l_q[1] * s) as f32, (l_q[2] * s) as f32],
            half_width_px,
            color,
        });
    }
}

#[inline]
fn push_compact_conic(
    q_world: [[f64; 3]; 3],
    m: &Mat3F64,
    m_t: &Mat3F64,
    half_width_px: f32,
    color: [f32; 4],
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

/// 骈点选中波浪参数：参考 GMK2 gOBJPainter 的 DPoint 动态波浪。
const DDOT_WAVE_AMPLITUDE: f64 = 0.18;
const DDOT_WAVE_FREQ: f64 = 10.0;
const DDOT_WAVE_PHASE_SPEED: f64 = 2.5;
/// 距离驱动的双曲饱和：
/// - 小距离保持 GMK2 的线性斜率（`amp_len ≈ len`、`cycles ≈ FREQ * len / TAU`）；
/// - 远距离分别趋近振幅上限（峰幅 `0.18 * 0.25 * 10 = 0.45`）与周期数上限。
const DDOT_WAVE_AMPLITUDE_HALF_LEN: f64 = 10.0;
const DDOT_WAVE_MAX_CYCLES: f64 = 5.0;
const DDOT_WAVE_COUNT_HALF_LEN: f64 =
    DDOT_WAVE_MAX_CYCLES * std::f64::consts::TAU / DDOT_WAVE_FREQ;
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
    ddot_wave_saturating_len(len, DDOT_WAVE_COUNT_HALF_LEN) * DDOT_WAVE_FREQ
        / std::f64::consts::TAU
}

/// 骈点选中的波浪绘制请求（合点可提交两条，对应其两个骈点）。
struct DdotWave {
    d_dot: Ddot,
    style: DdotStyle,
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
    };
    for i in 0..n - 1 {
        let l0 = make(i, 1.0);
        let l1 = make(i + 1, 1.0);
        let r0 = make(i, -1.0);
        let r1 = make(i + 1, -1.0);
        out.extend_from_slice(&[l0, l1, r0, r0, l1, r1]);
    }
}

/// 生成选中骈点的动态波浪：世界仿射坐标按 GMK2 公式采样，投影到当前视图后挤出连续三角带。
fn append_ddot_wave(
    d_dot: &Ddot,
    style: &DdotStyle,
    time_sec: f64,
    viewport_px: [f32; 2],
    pixels_per_point: f32,
    project: impl Fn([f64; 3]) -> Option<([f64; 2], f64)>,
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

    let mut samples: Vec<Option<([f64; 2], f64)>> = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let t = i as f64 / segments as f64;
        let env = t * (1.0 - t);
        let phase = std::f64::consts::TAU * cycles * t + DDOT_WAVE_PHASE_SPEED * time_sec;
        let off = phase.sin() * DDOT_WAVE_AMPLITUDE * amp_len * env;
        let wx = p2x + t * vx + ux * off;
        let wy = p2y + t * vy + uy * off;
        samples.push(project([wx, wy, 1.0]).and_then(|(ndc, w)| {
            (w.is_finite() && ndc[0].is_finite() && ndc[1].is_finite()).then_some((ndc, w))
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
            Some((p, w))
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
            let pts: Vec<[f64; 2]> = samples[start..end]
                .iter()
                .filter_map(|s| s.map(|(p, _)| p))
                .collect();
            push_wave_strip(&pts, half_width, half_ext, w_px, h_px, color, out);
        }
    }
}

/// 视角矩阵插值动画：逐元素线性插值 + smoothstep 缓动，按 [`Plotter::time_sec`] 推进。
#[derive(Clone, Copy, Debug)]
struct ProjAnim {
    start: Mat3F64,
    target: Mat3F64,
    t0: f64,
    dur: f64,
}

/// 压缩视图复位动画：平滑插值 `(normal, e1)` 回到默认固定地平线。
#[derive(Clone, Copy, Debug)]
struct CompactOrientAnim {
    start_n: [f64; 3],
    start_e1: [f64; 3],
    target_n: [f64; 3],
    target_e1: [f64; 3],
    t0: f64,
    dur: f64,
}

/// 视角矩阵动画时长（秒）。
const PROJ_ANIM_DURATION: f64 = 0.24;

/// 命令式几何绘图器：每帧重置缓冲、执行构造更新、打包提交给 wgpu。
pub struct Plotter {
    dots: Vec<Dot>,
    lines: Vec<Line>,
    conics: Vec<Conic>,
    d_dots: Vec<Ddot>,

    dot_styles: Vec<DotStyle>,
    line_styles: Vec<LineStyle>,
    conic_styles: Vec<ConicStyle>,
    d_dot_styles: Vec<DdotStyle>,
    d_dot_waves: Vec<DdotWave>,

    /// 当前活动视图的投影模型（平面射影 / 压缩球面）
    pub view: ViewProjection,
    /// 网格显示模式（空白 / 主要 / 主要+次要 / 点状 / 正三角，默认主要+次要）
    pub grid_mode: GridMode,
    /// 是否显示世界坐标系坐标轴（默认开启）
    pub show_axes: bool,
    /// 是否显示坐标刻度文字（独立于网格，默认开启）
    pub show_tick_labels: bool,
    /// 是否显示灭线（平面视图：无穷远直线光晕；压缩视图：圆盘新边界高亮）
    pub show_horizon: bool,
    /// 压缩视图：是否显示原平面的旧无穷远线（`q_z = 0`）
    pub show_old_infinity: bool,
    /// 底图配色（背景 / 网格 / 坐标轴 / 标签 / 边框 / 灭线），随主题切换
    pub colors: CanvasColors,
    time_sec: f64,
    /// 视角矩阵插值动画（进行中为 `Some`）
    proj_anim: Option<ProjAnim>,
    /// 压缩视图方向复位动画
    compact_anim: Option<CompactOrientAnim>,
}

impl Default for Plotter {
    fn default() -> Self {
        Self::new()
    }
}

impl Plotter {
    pub fn new() -> Self {
        Self {
            dots: Vec::new(),
            lines: Vec::new(),
            conics: Vec::new(),
            d_dots: Vec::new(),
            dot_styles: Vec::new(),
            line_styles: Vec::new(),
            conic_styles: Vec::new(),
            d_dot_styles: Vec::new(),
            d_dot_waves: Vec::new(),
            view: ViewProjection::default(),
            // 与新建平面视图默认一致：空白网格、不显示坐标轴/刻度、显示灭线。
            grid_mode: GridMode::Off,
            show_axes: false,
            show_tick_labels: false,
            show_horizon: true,
            show_old_infinity: true,
            colors: CanvasColors::DARK,
            time_sec: 0.0,
            proj_anim: None,
            compact_anim: None,
        }
    }

    /// 装载目标标签页的纯数据视图到当前活动 Plotter（不重置几何缓冲容量）。
    pub fn load_view(&mut self, data: &ViewData) {
        self.proj_anim = None;
        self.compact_anim = None;
        self.view = data.to_projection();
        self.grid_mode = data.grid_mode;
        self.show_axes = data.show_axes;
        self.show_tick_labels = data.show_tick_labels;
        self.show_horizon = data.show_horizon;
        self.show_old_infinity = data.show_old_infinity;
    }

    /// 将当前活动 Plotter 状态写回目标标签页纯数据视图（切换标签页卸载时调用）。
    pub fn save_view(&self, data: &mut ViewData) {
        data.apply_projection(&self.view);
        data.grid_mode = self.grid_mode;
        data.show_axes = self.show_axes;
        data.show_tick_labels = self.show_tick_labels;
        data.show_horizon = self.show_horizon;
        data.show_old_infinity = self.show_old_infinity;
    }

    #[inline]
    pub fn view(&self) -> &ViewProjection {
        &self.view
    }

    #[inline]
    pub fn view_mut(&mut self) -> &mut ViewProjection {
        &mut self.view
    }

    #[inline]
    pub fn projective_camera(&self) -> Option<&ProjectiveCamera> {
        match &self.view {
            ViewProjection::Projective(cam) => Some(cam),
            ViewProjection::Compact(_) => None,
        }
    }

    #[inline]
    pub fn projective_camera_mut(&mut self) -> Option<&mut ProjectiveCamera> {
        match &mut self.view {
            ViewProjection::Projective(cam) => Some(cam),
            ViewProjection::Compact(_) => None,
        }
    }

    #[inline]
    pub fn compact_camera(&self) -> Option<&CompactCamera> {
        match &self.view {
            ViewProjection::Compact(cam) => Some(cam),
            ViewProjection::Projective(_) => None,
        }
    }

    #[inline]
    pub fn compact_camera_mut(&mut self) -> Option<&mut CompactCamera> {
        match &mut self.view {
            ViewProjection::Compact(cam) => Some(cam),
            ViewProjection::Projective(_) => None,
        }
    }

    #[inline]
    pub fn world_dot_to_ndc(&self, dot: &Dot, aspect: f64) -> Option<[f64; 2]> {
        self.view.world_dot_to_ndc(dot, aspect)
    }

    #[inline]
    pub fn ndc_to_world_affine(&self, ndc: [f64; 2], aspect: f64) -> Option<(f64, f64)> {
        self.view.ndc_to_world_affine(ndc, aspect)
    }

    /// 直接设置画布配色（由应用层按主题家族选择）。
    #[inline]
    pub fn set_colors(&mut self, colors: CanvasColors) {
        self.colors = colors;
    }

    /// 主网格步长（吸附用）：与绘制的网格一致。
    pub fn major_grid_step(&self, aspect: f64, viewport_px: [f32; 2]) -> f64 {
        let minor = match &self.view {
            ViewProjection::Projective(cam) => grid_minor_step(cam, aspect, viewport_px),
            ViewProjection::Compact(cam) => grid_minor_step_compact(cam, aspect, viewport_px),
        };
        minor * (MAJOR_EVERY as f64)
    }

    /// 世界点按当前网格模式吸附（显示哪种网格就吸附哪种，空白不吸附）。
    ///
    /// - 空白（`Off`）：不吸附；
    /// - 主要 / 主要+次要网格：按轴吸附到最近主要网格线；
    /// - 点状网格：只吸附到最近的主要网格交点（不吸附单独的横/竖线）；
    /// - 正三角网格：吸附到最近的正三角格点（三族网格线的交点）。
    ///
    /// 返回 `(吸附后的 x, y, 是否发生吸附)`。吸附阈值与主要网格步长成比例
    /// （`GRID_SNAP_FRACTION * step`），因此缩放视图时手感一致。
    pub fn snap_point(
        &self,
        wx: f64,
        wy: f64,
        aspect: f64,
        viewport_px: [f32; 2],
    ) -> (f64, f64, bool) {
        if self.grid_mode == GridMode::Off {
            return (wx, wy, false);
        }
        const GRID_SNAP_FRACTION: f64 = 0.2;
        let step = self.major_grid_step(aspect, viewport_px);
        if !step.is_finite() || step <= 0.0 {
            return (wx, wy, false);
        }
        if self.grid_mode == GridMode::Dots {
            let sx = (wx / step).round() * step;
            let sy = (wy / step).round() * step;
            let dist = (wx - sx).hypot(wy - sy);
            if dist <= step * GRID_SNAP_FRACTION {
                return (sx, sy, true);
            }
            return (wx, wy, false);
        }
        if self.grid_mode == GridMode::Triangle {
            // 以主要网格步长 h 为单位：竖线 x = k，斜线 √3·y ∓ x = 2n，
            // 三线交点（三角格点）为 (k, (2n + k) / √3)。
            const SQRT3: f64 = 1.732_050_807_568_877_2;
            let mx = wx / step;
            let my = wy / step;
            let k0 = mx.round();
            let mut best = (0.0_f64, 0.0_f64, f64::INFINITY);
            for dk in -1..=1 {
                let k = k0 + f64::from(dk);
                let n = ((SQRT3 * my - k) / 2.0).round();
                let vy = (2.0 * n + k) / SQRT3;
                let dx = mx - k;
                let dy = my - vy;
                let d2 = dx * dx + dy * dy;
                if d2 < best.2 {
                    best = (k, vy, d2);
                }
            }
            if best.2.sqrt() <= GRID_SNAP_FRACTION {
                return (best.0 * step, best.1 * step, true);
            }
            return (wx, wy, false);
        }

        let mut x = wx;
        let mut y = wy;
        let mut snapped = false;
        let sx = (wx / step).round() * step;
        let sy = (wy / step).round() * step;
        let near = step * GRID_SNAP_FRACTION;
        if (wx - sx).abs() <= near {
            x = sx;
            snapped = true;
        }
        if (wy - sy).abs() <= near {
            y = sy;
            snapped = true;
        }
        (x, y, snapped)
    }

    /// 启动视角矩阵插值动画：从当前矩阵平滑过渡到 `target`（时长约 0.24s）。
    pub fn animate_proj_matrix_to(&mut self, target: Mat3F64) {
        if let ViewProjection::Projective(cam) = &self.view {
            self.proj_anim = Some(ProjAnim {
                start: cam.proj_matrix,
                target,
                t0: self.time_sec,
                dur: PROJ_ANIM_DURATION,
            });
        }
    }

    /// 压缩视图方向平滑复位到固定地平线 `n = (0, 0, -1)`。
    pub fn animate_compact_reset(&mut self) {
        if let ViewProjection::Compact(cam) = &self.view {
            self.compact_anim = Some(CompactOrientAnim {
                start_n: cam.normal,
                start_e1: cam.e1,
                target_n: [0.0, 0.0, -1.0],
                target_e1: [1.0, 0.0, 0.0],
                t0: self.time_sec,
                dur: PROJ_ANIM_DURATION,
            });
        }
    }

    /// 取消进行中的视角动画（用户直接操作相机时调用，避免互相覆盖）。
    pub fn cancel_proj_anim(&mut self) {
        self.proj_anim = None;
        self.compact_anim = None;
    }

    /// 是否有视角动画正在进行。
    pub fn proj_anim_active(&self) -> bool {
        self.proj_anim.is_some() || self.compact_anim.is_some()
    }

    /// 按 `time_sec` 推进视角动画（`update` 内调用）。
    fn tick_proj_anim(&mut self) {
        if let Some(anim) = self.proj_anim {
            if let ViewProjection::Projective(cam) = &mut self.view {
                let s = ((self.time_sec - anim.t0) / anim.dur).clamp(0.0, 1.0);
                let e = s * s * (3.0 - 2.0 * s);

                let mut m = [[0.0_f64; 3]; 3];
                for i in 0..3 {
                    for j in 0..3 {
                        m[i][j] = (1.0 - e) * anim.start.m[i][j] + e * anim.target.m[i][j];
                    }
                }
                let mut max_abs = 0.0_f64;
                for row in m {
                    for v in row {
                        max_abs = max_abs.max(v.abs());
                    }
                }
                if max_abs > 20.0 || (max_abs > 1e-18 && max_abs < 0.05) {
                    let sc = 1.0 / max_abs;
                    for row in &mut m {
                        for v in row {
                            *v *= sc;
                        }
                    }
                }

                cam.proj_matrix = Mat3F64 { m };
                if s >= 1.0 {
                    self.proj_anim = None;
                }
            } else {
                self.proj_anim = None;
            }
        }

        if let Some(anim) = self.compact_anim {
            if let ViewProjection::Compact(cam) = &mut self.view {
                let s = ((self.time_sec - anim.t0) / anim.dur).clamp(0.0, 1.0);
                let e = s * s * (3.0 - 2.0 * s);
                for k in 0..3 {
                    cam.normal[k] = (1.0 - e) * anim.start_n[k] + e * anim.target_n[k];
                    cam.e1[k] = (1.0 - e) * anim.start_e1[k] + e * anim.target_e1[k];
                }
                cam.orthonormalize();
                if s >= 1.0 {
                    cam.reset_orientation();
                    self.compact_anim = None;
                }
            } else {
                self.compact_anim = None;
            }
        }
    }

    #[inline]
    pub fn t(&self) -> f64 {
        self.time_sec
    }

    /// 清空本帧缓冲（保留已分配内存容量，避免每帧堆分配）
    pub fn clear(&mut self) {
        self.dots.clear();
        self.lines.clear();
        self.conics.clear();
        self.d_dots.clear();
        self.dot_styles.clear();
        self.line_styles.clear();
        self.conic_styles.clear();
        self.d_dot_styles.clear();
        self.d_dot_waves.clear();
    }

    /// 绘图器帧更新入口：更新时间 t -> 推进视角动画 -> 清缓冲 -> 执行用户的命令式构造闭包
    pub fn update(&mut self, t: f64, f: impl FnOnce(&mut Self)) {
        self.time_sec = t;
        self.tick_proj_anim();
        self.clear();
        f(self);
    }

    // ------------------------------------------------------------------
    // 命令式提交接口
    // ------------------------------------------------------------------

    #[inline]
    pub fn draw_dot(&mut self, dot: Dot) -> usize {
        self.draw_dot_with(dot, DotStyle::default())
    }

    #[inline]
    pub fn draw_dot_with(&mut self, dot: Dot, style: DotStyle) -> usize {
        let idx = self.dots.len();
        self.dots.push(dot);
        self.dot_styles.push(style);
        idx
    }

    #[inline]
    pub fn draw_d_dot(&mut self, d_dot: Ddot) -> usize {
        self.draw_d_dot_with(d_dot, DdotStyle::default())
    }

    #[inline]
    pub fn draw_d_dot_with(&mut self, d_dot: Ddot, style: DdotStyle) -> usize {
        let idx = self.d_dots.len();
        self.d_dots.push(d_dot);
        self.d_dot_styles.push(style);
        idx
    }

    /// 提交一条骈点选中波浪（点本身由 `draw_d_dot_with` 或合点的点绘制提交）。
    #[inline]
    pub fn draw_d_dot_wave_with(&mut self, d_dot: Ddot, style: DdotStyle) -> usize {
        let idx = self.d_dot_waves.len();
        self.d_dot_waves.push(DdotWave { d_dot, style });
        idx
    }

    /// 当前提交的波浪数量（测试与调试用）。
    #[inline]
    pub fn d_dot_wave_count(&self) -> usize {
        self.d_dot_waves.len()
    }

    #[inline]
    pub fn draw_line(&mut self, line: Line) -> usize {
        self.draw_line_with(line, LineStyle::default())
    }

    #[inline]
    pub fn draw_line_with(&mut self, line: Line, style: LineStyle) -> usize {
        let idx = self.lines.len();
        self.lines.push(line);
        self.line_styles.push(style);
        idx
    }

    #[inline]
    pub fn draw_conic(&mut self, conic: Conic) -> usize {
        self.draw_conic_with(conic, ConicStyle::default())
    }

    #[inline]
    pub fn draw_conic_with(&mut self, conic: Conic, style: ConicStyle) -> usize {
        let idx = self.conics.len();
        self.conics.push(conic);
        self.conic_styles.push(style);
        idx
    }

    // ------------------------------------------------------------------
    // 只读访问平行缓冲区
    // ------------------------------------------------------------------

    pub fn dots(&self) -> (&[Dot], &[DotStyle]) {
        (&self.dots, &self.dot_styles)
    }

    pub fn d_dots(&self) -> (&[Ddot], &[DdotStyle]) {
        (&self.d_dots, &self.d_dot_styles)
    }

    pub fn lines(&self) -> (&[Line], &[LineStyle]) {
        (&self.lines, &self.line_styles)
    }

    pub fn conics(&self) -> (&[Conic], &[ConicStyle]) {
        (&self.conics, &self.conic_styles)
    }

    // ------------------------------------------------------------------
    // 生成供 wgpu 消费的帧数据（f64 射影变换在此完成）
    // ------------------------------------------------------------------

    pub fn prepare_draw_data(
        &self,
        viewport_px: [f32; 2],
        pixels_per_point: f32,
    ) -> PreparedDrawData {
        match &self.view {
            ViewProjection::Projective(camera) => {
                self.prepare_projective_draw_data(camera, viewport_px, pixels_per_point)
            }
            ViewProjection::Compact(camera) => {
                self.prepare_compact_draw_data(camera, viewport_px, pixels_per_point)
            }
        }
    }

    fn prepare_projective_draw_data(
        &self,
        camera: &ProjectiveCamera,
        viewport_px: [f32; 2],
        pixels_per_point: f32,
    ) -> PreparedDrawData {
        let w_px = viewport_px[0].max(1.0);
        let h_px = viewport_px[1].max(1.0);
        let aspect = (w_px as f64) / (h_px as f64);

        let (h, h_inv) = camera.ndc_transforms(aspect);
        let h_inv_t = h_inv.transpose();

        // 0. 无限射影网格矩阵（由 GPU 片元着色器在全画布求值）
        let minor_step = grid_minor_step(camera, aspect, viewport_px);
        let grid_inv =
            build_grid_inv_matrix(camera, &h_inv, minor_step, self.grid_mode);

        // 1. 世界坐标系坐标轴（仅 2 条线，排在用户直线之前）
        let mut line_vertices = Vec::with_capacity(self.lines.len() * 6 + 12);
        if self.show_axes {
            for l_world in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0]] {
                push_world_line(
                    l_world,
                    &h_inv,
                    w_px,
                    h_px,
                    0.5 * AXIS_WIDTH_PX * pixels_per_point,
                    self.colors.axis,
                    &mut line_vertices,
                );
            }
        }
        let axis_vertex_count = line_vertices.len();

        // 2. 用户直线 + 细节信息 -> 截断挤出
        for (line, style) in self.lines.iter().zip(&self.line_styles) {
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
                &mut line_vertices,
            );
        }

        // 2.5 选中的骈点/合点：动态波浪（世界坐标采样 -> 投影到 NDC -> 挤出线段）
        let h_proj = h;
        for wave in &self.d_dot_waves {
            if !wave.style.visible {
                continue;
            }
            append_ddot_wave(
                &wave.d_dot,
                &wave.style,
                self.time_sec,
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
                &mut line_vertices,
            );
        }

        // 3. 圆锥曲线 + 细节信息 -> 隐式二次型系数
        let mut conic_instances = Vec::with_capacity(self.conics.len());
        for (conic, style) in self.conics.iter().zip(&self.conic_styles) {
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
                });
            }
        }

        // 4. 点与骈点 + 细节信息 -> 透视除法得到 NDC
        let mut point_instances = Vec::with_capacity(self.dots.len() + self.d_dots.len() * 2);
        for (dot, style) in self.dots.iter().zip(&self.dot_styles) {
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
        for (d_dot, style) in self.d_dots.iter().zip(&self.d_dot_styles) {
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
                grid_mode: self.grid_mode.as_u32(),
                minor_line_px: GRID_MINOR_LINE_PX * pixels_per_point,
                grid_inv_col0: [gm[0][0] as f32, gm[1][0] as f32, gm[2][0] as f32, 0.0],
                grid_inv_col1: [gm[0][1] as f32, gm[1][1] as f32, gm[2][1] as f32, 0.0],
                grid_inv_col2: [gm[0][2] as f32, gm[1][2] as f32, gm[2][2] as f32, 0.0],
                grid_minor_color: self.colors.grid_minor,
                grid_major_color: self.colors.grid_major,
                major_line_px: GRID_MAJOR_LINE_PX * pixels_per_point,
                major_every: MAJOR_EVERY as f32,
                show_horizon: u32::from(self.show_horizon),
                horizon_line_px: HORIZON_LINE_PX * pixels_per_point,
                horizon_glow_px: HORIZON_GLOW_PX * pixels_per_point,
                view_kind: 0,
                show_old_infinity: 0,
                compact_radius_grid: 1.0,
                horizon_abc,
                horizon_color: self.colors.horizon,
                compact_e1: [1.0, 0.0, 0.0, 1.0],
                compact_e2: [0.0, 1.0, 0.0, 1.0],
                compact_normal: [0.0, 0.0, -1.0, 0.0],
                compact_grid_shift: [0.0; 4],
                compact_old_inf_color: self.colors.horizon,
                compact_outer_bg: [
                    self.colors.background[0],
                    self.colors.background[1],
                    self.colors.background[2],
                    1.0,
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
        &self,
        cam: &CompactCamera,
        viewport_px: [f32; 2],
        pixels_per_point: f32,
    ) -> PreparedDrawData {
        let w_px = viewport_px[0].max(1.0);
        let h_px = viewport_px[1].max(1.0);
        let aspect = (w_px as f64) / (h_px as f64);
        let [rx, ry] = disk_ndc_radii(aspect);

        let minor_step = grid_minor_step_compact(cam, aspect, viewport_px);
        let major_step = minor_step * (MAJOR_EVERY as f64);
        let (snap_x, snap_y) =
            grid_origin_snap(cam.center[0], cam.center[1], major_step, self.grid_mode);

        let m = cam.sphere_to_world_matrix();
        let m_t = m.transpose();

        let mut compact_curve_instances =
            Vec::with_capacity(self.lines.len() + self.conics.len() + 2);
        if self.show_axes {
            for l_world in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0]] {
                push_compact_line(
                    l_world,
                    &m_t,
                    0.5 * AXIS_WIDTH_PX * pixels_per_point,
                    self.colors.axis,
                    &mut compact_curve_instances,
                );
            }
        }
        let compact_axis_count = compact_curve_instances.len();

        // 圆锥曲线与直线按「圆锥曲线先、用户直线后」提交，与平面视图层序保持一致
        for (conic, style) in self.conics.iter().zip(&self.conic_styles) {
            if !style.visible {
                continue;
            }
            push_compact_conic(
                conic.to_3x3f64(),
                &m,
                &m_t,
                0.5 * style.width_px * pixels_per_point,
                style.color,
                &mut compact_curve_instances,
            );
        }
        for (line, style) in self.lines.iter().zip(&self.line_styles) {
            if !style.visible {
                continue;
            }
            push_compact_line(
                line.to_3f64(),
                &m_t,
                0.5 * style.width_px * pixels_per_point,
                style.color,
                &mut compact_curve_instances,
            );
        }

        let mut point_instances = Vec::with_capacity(self.dots.len() + self.d_dots.len() * 2);
        for (dot, style) in self.dots.iter().zip(&self.dot_styles) {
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
        for (d_dot, style) in self.d_dots.iter().zip(&self.d_dot_styles) {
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

        // 紧致视图的选中骈点波浪：投影到 NDC 后复用 screen-space line_pipeline。
        let mut line_vertices = Vec::new();
        let cam_copy = *cam;
        for wave in &self.d_dot_waves {
            if !wave.style.visible {
                continue;
            }
            append_ddot_wave(
                &wave.d_dot,
                &wave.style,
                self.time_sec,
                [w_px, h_px],
                pixels_per_point,
                |p| cam_copy.world_hom_to_ndc(p, aspect).map(|ndc| (ndc, 1.0)),
                &mut line_vertices,
            );
        }

        let bg = self.colors.background;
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
        let mut old_inf_color = self.colors.horizon;
        old_inf_color[3] = (old_inf_color[3] * 0.80).max(0.55);

        PreparedDrawData {
            uniforms: CanvasUniforms {
                viewport_px: [w_px, h_px],
                grid_mode: self.grid_mode.as_u32(),
                minor_line_px: GRID_MINOR_LINE_PX * pixels_per_point,
                grid_inv_col0: [1.0, 0.0, 0.0, 0.0],
                grid_inv_col1: [0.0, 1.0, 0.0, 0.0],
                grid_inv_col2: [0.0, 0.0, 1.0, 0.0],
                grid_minor_color: self.colors.grid_minor,
                grid_major_color: self.colors.grid_major,
                major_line_px: GRID_MAJOR_LINE_PX * pixels_per_point,
                major_every: MAJOR_EVERY as f32,
                show_horizon: u32::from(self.show_horizon),
                horizon_line_px: HORIZON_LINE_PX * pixels_per_point,
                horizon_glow_px: HORIZON_GLOW_PX * pixels_per_point,
                view_kind: 1,
                show_old_infinity: u32::from(self.show_old_infinity),
                compact_radius_grid: (cam.radius / minor_step) as f32,
                horizon_abc: [0.0, 0.0, 1.0, 0.0],
                horizon_color: self.colors.horizon,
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
            },
            axis_vertex_count: 0,
            line_vertices,
            conic_instances: Vec::new(),
            compact_axis_count,
            compact_curve_instances,
            point_instances,
        }
    }

    pub fn prepare_labels_into(
        &self,
        viewport_px: [f32; 2],
        pixels_per_point: f32,
        out: &mut Vec<CanvasLabel>,
    ) {
        collect_canvas_labels(
            &self.view,
            self.show_axes,
            self.show_tick_labels,
            viewport_px,
            pixels_per_point,
            &self.colors,
            out,
        );
    }

    pub fn prepare_labels(&self, viewport_px: [f32; 2], pixels_per_point: f32) -> Vec<CanvasLabel> {
        let mut out = Vec::with_capacity(48);
        self.prepare_labels_into(viewport_px, pixels_per_point, &mut out);
        out
    }
}

// ---------------------------------------------------------------------------
// 单元测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::camera::{Mat3F64, ProjectiveCamera};
    use crate::pakoo_forest::geo::Line;

    #[test]
    fn nice_step_1_2_5() {
        assert_eq!(nice_step(0.00013), 1e-4);
        assert_eq!(nice_step(0.23), 0.2);
        assert_eq!(nice_step(0.47), 0.5);
        assert_eq!(nice_step(0.9), 1.0);
        assert_eq!(nice_step(1.0), 1.0);
        assert_eq!(nice_step(2.0), 2.0);
        assert_eq!(nice_step(2.9), 2.0);
        assert_eq!(nice_step(3.1), 5.0);
        assert_eq!(nice_step(5.0), 5.0);
        assert_eq!(nice_step(6.0), 5.0);
        assert_eq!(nice_step(8.0), 10.0);
        assert_eq!(nice_step(23.0), 20.0);
        assert_eq!(nice_step(50.0), 50.0);
        assert_eq!(nice_step(0.0), 1.0);
        assert_eq!(nice_step(-3.0), 1.0);
        assert_eq!(nice_step(f64::NAN), 1.0);
        assert_eq!(nice_step(f64::INFINITY), 1.0);
    }

    #[test]
    fn nice_step_density() {
        for world_per_px in [1e-4, 0.0013, 0.013333, 0.27, 3.7, 123.0] {
            let s = nice_step(world_per_px * MINOR_TARGET_PX);
            let px = s / world_per_px;
            assert!(
                (12.0..=48.0).contains(&px),
                "world_per_px={world_per_px}, step={s}, px={px}"
            );
        }
    }

    #[test]
    fn grid_step_independent_of_proj_matrix() {
        let c1 = ProjectiveCamera::default();
        let mut c2 = ProjectiveCamera::default();
        c2.proj_matrix = Mat3F64 {
            m: [[1.0, 0.2, 0.0], [0.1, 1.0, 0.3], [0.0, 0.5, 1.0]],
        };
        let s1 = grid_minor_step(&c1, 4.0 / 3.0, [800.0, 600.0]);
        let s2 = grid_minor_step(&c2, 4.0 / 3.0, [800.0, 600.0]);
        assert_eq!(s1, s2);

        let mut c3 = ProjectiveCamera::default();
        c3.half_height = 40.0;
        assert!(grid_minor_step(&c3, 4.0 / 3.0, [800.0, 600.0]) > s1);

        let mut c4 = ProjectiveCamera::default();
        c4.center = [100.0, -50.0];
        assert_eq!(grid_minor_step(&c4, 4.0 / 3.0, [800.0, 600.0]), s1);
    }

    #[test]
    fn grid_inv_matrix_maps_projective_world_points_to_grid_units() {
        let mut cam = ProjectiveCamera::default();
        cam.center = [10000.3, -5000.7];
        cam.proj_matrix = Mat3F64 {
            m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.015, 0.015, 1.0]],
        };
        let aspect = 4.0 / 3.0;
        let minor = grid_minor_step(&cam, aspect, [800.0, 600.0]);
        let (h, h_inv) = cam.ndc_transforms(aspect);
        let m_grid = build_grid_inv_matrix(&cam, &h_inv, minor, GridMode::Full);

        // 验证世界坐标系里相距 1 个主步长与 1 个次步长的点，在变换后精确差 (1, 5)
        let p0 = [10000.0 * minor, -5000.0 * minor, 1.0];
        let p1 = [10001.0 * minor, -4995.0 * minor, 1.0];
        let ndc0 = h.mul_vec(p0);
        let ndc1 = h.mul_vec(p1);

        let g0 = m_grid.mul_vec([ndc0[0] / ndc0[2], ndc0[1] / ndc0[2], 1.0]);
        let g1 = m_grid.mul_vec([ndc1[0] / ndc1[2], ndc1[1] / ndc1[2], 1.0]);

        let u0 = g0[0] / g0[2];
        let v0 = g0[1] / g0[2];
        let u1 = g1[0] / g1[2];
        let v1 = g1[1] / g1[2];

        assert!((u1 - u0 - 1.0).abs() < 1e-6);
        assert!((v1 - v0 - 5.0).abs() < 1e-6);
    }

    #[test]
    fn triangle_grid_matrix_keeps_world_lattice_phase() {
        let aspect = 4.0 / 3.0;
        let sqrt3 = 3.0_f64.sqrt();
        // 多个不同视口中心（会触发不同的原点对齐偏移）下，
        // CPU 三角格点都必须落在着色器网格线交点上，且相位不随平移跳变。
        for center in [[1.3, -0.7], [1.8, 0.4], [-2.2, 3.1], [0.0, 0.0]] {
            let mut cam = ProjectiveCamera::default();
            cam.center = center;
            let minor = grid_minor_step(&cam, aspect, [800.0, 600.0]);
            let major = minor * (MAJOR_EVERY as f64);
            let (h, h_inv) = cam.ndc_transforms(aspect);
            let m_grid = build_grid_inv_matrix(&cam, &h_inv, minor, GridMode::Triangle);

            // CPU 吸附格点 (k, n) = (1, -1)：x = h，y = (2n+k)h/√3。
            let p = [major, (2.0 * -1.0 + 1.0) * major / sqrt3, 1.0];
            let ndc = h.mul_vec(p);
            let g = m_grid.mul_vec([ndc[0] / ndc[2], ndc[1] / ndc[2], 1.0]);
            let u = g[0] / g[2] / (MAJOR_EVERY as f64);
            let v = g[1] / g[2] / (MAJOR_EVERY as f64);
            let frac = |x: f64| {
                let f = x - x.round();
                f.abs().min((f.abs() - 1.0).abs())
            };
            let q1 = (sqrt3 * v - u) / 2.0;
            let q2 = (sqrt3 * v + u) / 2.0;
            assert!(frac(u) < 1e-6, "center={center:?} u={u}");
            assert!(frac(q1) < 1e-6, "center={center:?} q1={q1}");
            assert!(frac(q2) < 1e-6, "center={center:?} q2={q2}");
        }
    }

    #[test]
    fn prepare_draws_plane_view_defaults_and_axes() {
        // 默认平面视图：空白网格、坐标轴与刻度关闭、灭线开启。
        let p = Plotter::new();
        assert_eq!(p.grid_mode, GridMode::Off);
        assert!(!p.show_axes && !p.show_tick_labels && p.show_horizon);
        let data = p.prepare_draw_data([800.0, 600.0], 1.0);
        assert_eq!(data.uniforms.grid_mode, 0);
        assert_eq!(data.uniforms.show_horizon, 1);
        assert_eq!(data.axis_vertex_count, 0);

        // 显式开启主要+次要网格与坐标轴：仅 2 条坐标轴在直线缓冲里。
        let mut p2 = Plotter::new();
        p2.grid_mode = GridMode::Full;
        p2.show_axes = true;
        let data2 = p2.prepare_draw_data([800.0, 600.0], 1.0);
        assert_eq!(data2.uniforms.grid_mode, 2);
        assert_eq!(data2.axis_vertex_count, 12);
        assert_eq!(data2.line_vertices.len(), 12);
        assert!(
            data2.line_vertices
                .iter()
                .all(|v| v.color == CanvasColors::DARK.axis)
        );
    }

    #[test]
    fn grid_modes_map_to_uniform() {
        let mut p = Plotter::new();
        for (mode, code) in [
            (GridMode::Off, 0),
            (GridMode::Major, 1),
            (GridMode::Full, 2),
            (GridMode::Dots, 3),
            (GridMode::Triangle, 4),
        ] {
            p.grid_mode = mode;
            let data = p.prepare_draw_data([800.0, 600.0], 1.0);
            assert_eq!(data.uniforms.grid_mode, code, "{mode:?}");
        }
    }

    #[test]
    fn snap_point_is_disabled_for_blank_grid() {
        let mut p = Plotter::new();
        p.grid_mode = GridMode::Off;
        let aspect = 4.0 / 3.0;
        let vp = [800.0, 600.0];
        let step = p.major_grid_step(aspect, vp);
        let near = (step * 2.0 + step * 0.02, step * 3.0 - step * 0.02);
        assert_eq!(p.snap_point(near.0, near.1, aspect, vp), (near.0, near.1, false));
    }

    #[test]
    fn snap_point_dots_only_snaps_to_lattice_intersections() {
        let mut p = Plotter::new();
        p.grid_mode = GridMode::Dots;
        let aspect = 4.0 / 3.0;
        let vp = [800.0, 600.0];
        let step = p.major_grid_step(aspect, vp);

        // 靠近主要网格交点：两个轴一起吸附到格点。
        let near = (step * 2.0 + step * 0.05, step * 3.0 - step * 0.05);
        let (sx, sy, snapped) = p.snap_point(near.0, near.1, aspect, vp);
        assert!(snapped);
        assert!((sx - step * 2.0).abs() < 1e-9);
        assert!((sy - step * 3.0).abs() < 1e-9);

        // 只靠近一条主要网格线、远离交点：不吸附任何一轴。
        let line_only = (step * 2.0 + step * 0.05, step * 2.5);
        let (lx, ly, snapped) = p.snap_point(line_only.0, line_only.1, aspect, vp);
        assert!(!snapped, "点状网格不应吸附到单独的横/竖线");
        assert_eq!((lx, ly), line_only);
    }

    #[test]
    fn snap_point_uses_triangular_vertices_in_triangle_mode() {
        let mut p = Plotter::new();
        p.grid_mode = GridMode::Triangle;
        let aspect = 4.0 / 3.0;
        let vp = [800.0, 600.0];
        let step = p.major_grid_step(aspect, vp);
        let sqrt3 = 3.0_f64.sqrt();
        // 三角格点 (k=2, n=1)：x=2h，y=(2+2)/√3·h
        let vx = 2.0 * step;
        let vy = 4.0 * step / sqrt3;
        let near = (vx + step * 0.06, vy - step * 0.06);
        let (sx, sy, snapped) = p.snap_point(near.0, near.1, aspect, vp);
        assert!(snapped);
        assert!((sx - vx).abs() < 1e-9, "x={sx}, 期望 {vx}");
        assert!((sy - vy).abs() < 1e-9, "y={sy}, 期望 {vy}");

        // 远离格点（> 0.2h）不吸附
        let far = (vx + step * 0.45, vy + step * 0.35);
        let (fx, fy, snapped) = p.snap_point(far.0, far.1, aspect, vp);
        assert!(!snapped);
        assert_eq!((fx, fy), far);
    }

    #[test]
    fn horizon_line_is_normalized_ndc_coefficients() {
        let mut p = Plotter::new();
        p.show_horizon = true;
        // 前视视角：灭线进入画面
        p.projective_camera_mut().unwrap().proj_matrix = Mat3F64::FRONT_VIEW;
        let data = p.prepare_draw_data([800.0, 600.0], 1.0);
        assert_eq!(data.uniforms.show_horizon, 1);
        let n =
            (data.uniforms.horizon_abc[0].powi(2) + data.uniforms.horizon_abc[1].powi(2)).sqrt();
        assert!((n - 1.0).abs() < 1e-6, "灭线系数 (a,b) 应归一化");
        // 前视：灭线在 NDC 为 y = const 的横线（a ≈ 0）
        assert!(data.uniforms.horizon_abc[0].abs() < 1e-6);
    }

    #[test]
    fn axis_layer_precedes_user_geometry() {
        let mut p = Plotter::new();
        p.show_axes = true;
        p.draw_line(Line::from_f64s(1.0, 0.0, 0.0));
        let data = p.prepare_draw_data([800.0, 600.0], 1.0);
        assert_eq!(data.axis_vertex_count, 12);
        assert!(data.line_vertices.len() > data.axis_vertex_count);
    }

    #[test]
    fn proj_anim_interpolates_and_completes() {
        let mut p = Plotter::new();
        p.projective_camera_mut().unwrap().proj_matrix = Mat3F64::SIDE_VIEW;
        p.update(0.0, |_| {});
        p.animate_proj_matrix_to(Mat3F64::IDENTITY);
        assert!(p.proj_anim_active());

        // t = 0.12（s = 0.5，smoothstep e = 0.5）：底行恰为起点与目标的中点
        p.update(0.12, |_| {});
        assert!(p.proj_anim_active());
        let m = p.projective_camera().unwrap().proj_matrix.m;
        assert!((m[2][0] - 0.075).abs() < 1e-12);
        assert!(m[2][1].abs() < 1e-12);
        assert!((m[2][2] - 1.0).abs() < 1e-12);
        assert!((m[0][0] - 1.0).abs() < 1e-12);

        // t = 0.25：动画结束，矩阵精确等于目标
        p.update(0.25, |_| {});
        assert!(!p.proj_anim_active());
        assert_eq!(
            p.projective_camera().unwrap().proj_matrix.m,
            Mat3F64::IDENTITY.m
        );
    }

    #[test]
    fn proj_anim_cancel_stops_and_keeps_matrix() {
        let mut p = Plotter::new();
        p.update(0.0, |_| {});
        p.animate_proj_matrix_to(Mat3F64::FRONT_VIEW);
        p.update(0.1, |_| {}); // 动画中途
        assert!(p.proj_anim_active());
        p.cancel_proj_anim();
        let mid = p.projective_camera().unwrap().proj_matrix.m;
        p.update(1.0, |_| {}); // 取消后不再推进
        assert!(!p.proj_anim_active());
        assert_eq!(p.projective_camera().unwrap().proj_matrix.m, mid);
    }

    #[test]
    fn proj_anim_restart_uses_current_as_start() {
        let mut p = Plotter::new();
        p.projective_camera_mut().unwrap().proj_matrix = Mat3F64::SIDE_VIEW;
        p.update(0.0, |_| {});
        p.animate_proj_matrix_to(Mat3F64::IDENTITY);
        p.update(0.15, |_| {}); // 中途
        let mid = p.projective_camera().unwrap().proj_matrix.m;
        // 重新开启动画到前视：新起点应为当前插值
        p.animate_proj_matrix_to(Mat3F64::FRONT_VIEW);
        assert_eq!(p.projective_camera().unwrap().proj_matrix.m, mid);
        p.update(0.151, |_| {}); // 前进一小步
        let step = p.projective_camera().unwrap().proj_matrix.m;
        assert!((step[2][0] - mid[2][0]).abs() > 0.0);
        assert!((step[2][1] - mid[2][1]).abs() > 0.0); // 向 [0, 0.15] 前进
    }

    #[test]
    fn load_and_save_view_round_trips_compact_and_projective() {
        let mut p = Plotter::new();
        let mut v_compact = ViewData::default_for(crate::canvas::projection::ViewKind::Compact);
        v_compact.center = [2.0, -3.0];
        v_compact.scale = 9.0;
        v_compact.show_old_infinity = false;
        p.load_view(&v_compact);
        assert!(p.compact_camera().is_some());
        p.compact_camera_mut()
            .unwrap()
            .rotate_trackball_by_ndc_delta(0.2, 0.1, 1.5);
        p.save_view(&mut v_compact);
        assert_ne!(v_compact.normal, [0.0, 0.0, -1.0]);
        assert!(!v_compact.show_old_infinity);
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
        use crate::canvas::styles::DdotStyle;
        let ddot = Ddot::new(
            Dot::from_affine_f64(0.0, 0.0),
            Dot::from_affine_f64(3.0, 0.0),
        );
        let mut style = DdotStyle::default();
        style.selected = true;
        style.color = [1.0, 0.2, 0.2, 1.0];
        style.wave_width_px = 2.5;

        let mut p = Plotter::new();
        p.show_axes = false;
        p.update(0.0, |p| {
            p.draw_d_dot_wave_with(ddot, style.clone());
        });
        let a = p.prepare_draw_data([800.0, 600.0], 1.0);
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

        p.update(0.5, |p| {
            p.draw_d_dot_wave_with(ddot, style.clone());
        });
        let b = p.prepare_draw_data([800.0, 600.0], 1.0);
        let positions_b: Vec<[f32; 2]> = b.line_vertices.iter().map(|v| v.pos_ndc).collect();
        assert_ne!(positions_a, positions_b, "时间推进后波浪应移动");

        let c = p.prepare_draw_data([800.0, 600.0], 1.0);
        let positions_c: Vec<[f32; 2]> = c.line_vertices.iter().map(|v| v.pos_ndc).collect();
        assert_eq!(positions_b, positions_c, "同一时间绘制应确定一致");

        // 未选中不提交波浪
        let p2 = Plotter::new();
        let mut p2 = p2;
        p2.show_axes = false;
        assert!(
            p2.prepare_draw_data([800.0, 600.0], 1.0)
                .line_vertices
                .is_empty()
        );

        // 无穷远/非有限端点不生成波浪
        let bad = Ddot::new(Dot::I, Dot::from_affine_f64(1.0, 2.0));
        let mut p3 = Plotter::new();
        p3.show_axes = false;
        p3.update(0.0, |p| {
            p.draw_d_dot_wave_with(bad, style);
        });
        assert!(
            p3.prepare_draw_data([800.0, 600.0], 1.0)
                .line_vertices
                .is_empty()
        );
    }

    #[test]
    fn selected_ddot_wave_works_in_compact_view() {
        use crate::canvas::projection::{CompactCamera, ViewProjection};
        use crate::canvas::styles::DdotStyle;
        let ddot = Ddot::new(
            Dot::from_affine_f64(-1.0, 0.0),
            Dot::from_affine_f64(1.0, 0.0),
        );
        let mut style = DdotStyle::default();
        style.selected = true;
        let mut p = Plotter::new();
        p.show_axes = false;
        p.view = ViewProjection::Compact(CompactCamera::default());
        p.update(0.0, |p| {
            p.draw_d_dot_wave_with(ddot, style);
        });
        let data = p.prepare_draw_data([800.0, 600.0], 1.0);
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
}
