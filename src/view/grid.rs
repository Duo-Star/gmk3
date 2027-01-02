//! 视图网格与吸附的纯数学：着色器网格矩阵与 CPU 吸附共用同一套步长/相位。

use crate::view::camera::{Mat3F64, ProjectiveCamera};
use crate::view::complex::{ComplexCamera, ComplexFace};
use crate::view::projection::{CompactCamera, ViewProjection, disk_ndc_radii};

/// 次网格线的目标像素间距（喂给 nice numbers 算法）
const MINOR_TARGET_PX: f64 = 24.0;
/// 主网格与次网格步长比（主网格线每隔 5 条次网格线一条）
// 可见性：
pub(crate) const MAJOR_EVERY: i64 = 5;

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
pub(crate) fn grid_origin_snap(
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
pub(crate) fn build_grid_inv_matrix(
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

/// 主网格步长（吸附/绘制共用）。
pub fn major_grid_step(view: &ViewProjection, aspect: f64, viewport_px: [f32; 2]) -> f64 {
    let minor = match view {
        ViewProjection::Projective(cam) => grid_minor_step(cam, aspect, viewport_px),
        ViewProjection::Compact(cam) => grid_minor_step_compact(cam, aspect, viewport_px),
        ViewProjection::Complex(cam) => cam.minor_grid_steps()[0],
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
    view: &ViewProjection,
    mode: GridMode,
    wx: f64,
    wy: f64,
    aspect: f64,
    viewport_px: [f32; 2],
) -> (f64, f64, bool) {
    if mode == GridMode::Off {
        return (wx, wy, false);
    }
    const GRID_SNAP_FRACTION: f64 = 0.2;
    let step = major_grid_step(view, aspect, viewport_px);
    if !step.is_finite() || step <= 0.0 {
        return (wx, wy, false);
    }
    if mode == GridMode::Dots {
        let sx = (wx / step).round() * step;
        let sy = (wy / step).round() * step;
        let dist = (wx - sx).hypot(wy - sy);
        if dist <= step * GRID_SNAP_FRACTION {
            return (sx, sy, true);
        }
        return (wx, wy, false);
    }
    if mode == GridMode::Triangle {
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

/// 复仿射视图某个面上的自由点网格吸附：按该面两条世界坐标轴的网格步长吸附。
/// 返回 `(吸附后的 [A, B], 是否吸附)`，A/B 顺序与该面 `axes()` 相同。
pub fn snap_complex_face_point(
    cam: &ComplexCamera,
    face: ComplexFace,
    mode: GridMode,
    va: f64,
    vb: f64,
) -> ([f64; 2], bool) {
    if mode == GridMode::Off || !va.is_finite() || !vb.is_finite() {
        return ([va, vb], false);
    }
    const GRID_SNAP_FRACTION: f64 = 0.2;
    let minor = cam.minor_grid_steps();
    let (ia, ib) = face.axes();
    let major_a = minor[ia] * (MAJOR_EVERY as f64);
    let major_b = minor[ib] * (MAJOR_EVERY as f64);
    if !major_a.is_finite() || !major_b.is_finite() || major_a <= 0.0 || major_b <= 0.0 {
        return ([va, vb], false);
    }
    let sa = (va / major_a).round() * major_a;
    let sb = (vb / major_b).round() * major_b;
    if mode == GridMode::Dots {
        let dist = ((va - sa) / major_a).hypot((vb - sb) / major_b);
        if dist <= GRID_SNAP_FRACTION {
            return ([sa, sb], true);
        }
        return ([va, vb], false);
    }
    if mode == GridMode::Triangle {
        let h = major_a.max(major_b);
        const SQRT3: f64 = 1.732_050_807_568_877_2;
        let mx = va / h;
        let my = vb / h;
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
            return ([best.0 * h, best.1 * h], true);
        }
        return ([va, vb], false);
    }
    let mut out_a = va;
    let mut out_b = vb;
    let mut snapped = false;
    if (va - sa).abs() <= major_a * GRID_SNAP_FRACTION {
        out_a = sa;
        snapped = true;
    }
    if (vb - sb).abs() <= major_b * GRID_SNAP_FRACTION {
        out_b = sb;
        snapped = true;
    }
    ([out_a, out_b], snapped)
}

/// 灭线吸附阈值（逻辑 pt，与点/线拾取手感一致）。
pub const HORIZON_SNAP_PT: f64 = 10.0;

/// 把画布 NDC 指针吸附到当前视图灭线（世界无穷远直线 `z=0`），
/// 返回归一化的世界齐次方向 `[x, y, 0]`。
///
/// 平面视图：灭线在 NDC 中是一条直线，按逻辑像素距离取垂足再逆投影；
/// 压缩视图：灭线是球面赤道 `q.z=0` 在圆盘上的投影曲线，采样后用黄金分割求
/// 指针到该曲线的最近点。指针距离超过 `threshold_pt` 时返回 `None`。
pub fn snap_horizon(
    view: &ViewProjection,
    ndc: [f64; 2],
    aspect: f64,
    viewport_pt: [f32; 2],
    threshold_pt: f64,
) -> Option<[f64; 3]> {
    if !ndc[0].is_finite() || !ndc[1].is_finite() || threshold_pt <= 0.0 {
        return None;
    }
    let w = f64::from(viewport_pt[0]).max(1.0);
    let h = f64::from(viewport_pt[1]).max(1.0);
    match view {
        ViewProjection::Projective(cam) => {
            let (_, h_inv) = cam.ndc_transforms(aspect);
            // 世界无穷远直线 z=0 在 NDC 的像（与 canvas/prepare.rs 一致）
            let l = h_inv.mul_cov([0.0, 0.0, 1.0]);
            let [a, b, c] = l;
            let ab2 = a * a + b * b;
            if !ab2.is_finite() || ab2 < 1e-24 {
                return None;
            }
            let val = a * ndc[0] + b * ndc[1] + c;
            if !val.is_finite() {
                return None;
            }
            // 物理像素坐标下的法线缩放（1 逻辑 pt = 2/w、2/h NDC）
            let ap = 2.0 * a / w;
            let bp = 2.0 * b / h;
            let den2 = ap * ap + bp * bp;
            if !den2.is_finite() || den2 < 1e-30 {
                return None;
            }
            let dist = val.abs() / den2.sqrt();
            if dist > threshold_pt {
                return None;
            }
            // 指针与垂足（在逻辑像素空间中保持垂直）
            let px = (ndc[0] + 1.0) * 0.5 * w;
            let py = (ndc[1] + 1.0) * 0.5 * h;
            let cp = c - a - b;
            let v = ap * px + bp * py + cp;
            let fx_px = px - ap * v / den2;
            let fy_px = py - bp * v / den2;
            let foot = [2.0 * fx_px / w - 1.0, 2.0 * fy_px / h - 1.0];
            if foot[0].abs() > 1.05 || foot[1].abs() > 1.05 {
                return None;
            }
            let p = h_inv.mul_vec([foot[0], foot[1], 1.0]);
            normalize_horizon_point(p)
        }
        ViewProjection::Compact(cam) => {
            // 无穷远方向（射影等价 ±，取 φ ∈ [0, π)）投影到圆盘上的曲线
            let eval = |phi: f64| -> Option<[f64; 2]> {
                cam.world_hom_to_ndc([phi.cos(), phi.sin(), 0.0], aspect)
            };
            let pixel =
                |p: [f64; 2]| -> (f64, f64) { ((p[0] + 1.0) * 0.5 * w, (p[1] + 1.0) * 0.5 * h) };
            let (tx, ty) = pixel(ndc);
            let dist2 = |p: [f64; 2]| -> f64 {
                let (x, y) = pixel(p);
                (x - tx) * (x - tx) + (y - ty) * (y - ty)
            };
            const SAMPLES: usize = 128;
            let mut best_i = 0usize;
            let mut best_d = f64::INFINITY;
            for i in 0..SAMPLES {
                let phi = std::f64::consts::PI * i as f64 / SAMPLES as f64;
                if let Some(p) = eval(phi) {
                    let d = dist2(p);
                    if d < best_d {
                        best_d = d;
                        best_i = i;
                    }
                }
            }
            if !best_d.is_finite() || best_d.sqrt() > threshold_pt {
                return None;
            }
            let step = std::f64::consts::PI / SAMPLES as f64;
            let mut lo = (best_i as f64 - 1.0).max(0.0) * step;
            let mut hi = ((best_i as f64 + 1.0).min(SAMPLES as f64)) * step;
            hi = hi.min(std::f64::consts::PI);
            const GOLDEN: f64 = 0.618_033_988_749_894_9;
            for _ in 0..24 {
                let m1 = hi - (hi - lo) * GOLDEN;
                let m2 = lo + (hi - lo) * GOLDEN;
                let d1 = eval(m1).map(dist2).unwrap_or(f64::INFINITY);
                let d2 = eval(m2).map(dist2).unwrap_or(f64::INFINITY);
                if d1 <= d2 {
                    hi = m2;
                } else {
                    lo = m1;
                }
            }
            let phi = 0.5 * (lo + hi);
            let snapped = eval(phi)?;
            if dist2(snapped).sqrt() > threshold_pt * 1.05 {
                return None;
            }
            normalize_horizon_point([phi.cos(), phi.sin(), 0.0])
        }
        ViewProjection::Complex(_) => None,
    }
}

fn normalize_horizon_point(p: [f64; 3]) -> Option<[f64; 3]> {
    if !p.iter().all(|v| v.is_finite()) {
        return None;
    }
    let scale = p[0].abs().max(p[1].abs());
    if !scale.is_finite() || scale < 1e-12 {
        return None;
    }
    Some([p[0] / scale, p[1] / scale, 0.0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::camera::{Mat3F64, ProjectiveCamera};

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
    fn snap_point_is_disabled_for_blank_grid() {
        let view = ViewProjection::default();
        let aspect = 4.0 / 3.0;
        let vp = [800.0, 600.0];
        let step = major_grid_step(&view, aspect, vp);
        let near = (step * 2.0 + step * 0.02, step * 3.0 - step * 0.02);
        assert_eq!(
            snap_point(&view, GridMode::Off, near.0, near.1, aspect, vp),
            (near.0, near.1, false)
        );
    }

    #[test]
    fn snap_point_dots_only_snaps_to_lattice_intersections() {
        let view = ViewProjection::default();
        let aspect = 4.0 / 3.0;
        let vp = [800.0, 600.0];
        let step = major_grid_step(&view, aspect, vp);

        // 靠近主要网格交点：两个轴一起吸附到格点。
        let near = (step * 2.0 + step * 0.05, step * 3.0 - step * 0.05);
        let (sx, sy, snapped) = snap_point(&view, GridMode::Dots, near.0, near.1, aspect, vp);
        assert!(snapped);
        assert!((sx - step * 2.0).abs() < 1e-9);
        assert!((sy - step * 3.0).abs() < 1e-9);

        // 只靠近一条主要网格线、远离交点：不吸附任何一轴。
        let line_only = (step * 2.0 + step * 0.05, step * 2.5);
        let (lx, ly, snapped) =
            snap_point(&view, GridMode::Dots, line_only.0, line_only.1, aspect, vp);
        assert!(!snapped, "点状网格不应吸附到单独的横/竖线");
        assert_eq!((lx, ly), line_only);
    }

    #[test]
    fn snap_point_uses_triangular_vertices_in_triangle_mode() {
        let view = ViewProjection::default();
        let aspect = 4.0 / 3.0;
        let vp = [800.0, 600.0];
        let step = major_grid_step(&view, aspect, vp);
        let sqrt3 = 3.0_f64.sqrt();
        // 三角格点 (k=2, n=1)：x=2h，y=(2+2)/√3·h
        let vx = 2.0 * step;
        let vy = 4.0 * step / sqrt3;
        let near = (vx + step * 0.06, vy - step * 0.06);
        let (sx, sy, snapped) = snap_point(&view, GridMode::Triangle, near.0, near.1, aspect, vp);
        assert!(snapped);
        assert!((sx - vx).abs() < 1e-9, "x={sx}, 期望 {vx}");
        assert!((sy - vy).abs() < 1e-9, "y={sy}, 期望 {vy}");

        // 远离格点（> 0.2h）不吸附
        let far = (vx + step * 0.45, vy + step * 0.35);
        let (fx, fy, snapped) = snap_point(&view, GridMode::Triangle, far.0, far.1, aspect, vp);
        assert!(!snapped);
        assert_eq!((fx, fy), far);
    }

    #[test]
    fn snap_complex_face_point_uses_face_axis_major_grid() {
        let cam = ComplexCamera::default();
        let step = cam.minor_grid_steps()[0] * (MAJOR_EVERY as f64);
        let near = (step + step * 0.05, -2.0 * step - step * 0.04);
        let (snapped, did) =
            snap_complex_face_point(&cam, ComplexFace::Real, GridMode::Full, near.0, near.1);
        assert!(did);
        assert!((snapped[0] - step).abs() < 1e-9);
        assert!((snapped[1] + 2.0 * step).abs() < 1e-9);

        let far = (step * 0.5, -step * 0.5);
        assert_eq!(
            snap_complex_face_point(&cam, ComplexFace::Real, GridMode::Full, far.0, far.1),
            ([far.0, far.1], false)
        );
        assert_eq!(
            snap_complex_face_point(&cam, ComplexFace::Real, GridMode::Off, near.0, near.1),
            ([near.0, near.1], false)
        );
    }

    #[test]
    fn snap_horizon_planar_finds_infinity_direction() {
        let aspect = 4.0 / 3.0;
        let vp = [800.0, 600.0];
        let mut cam = ProjectiveCamera::default();
        cam.proj_matrix = Mat3F64 {
            m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.5, 1.0]],
        };
        let view = ViewProjection::Projective(cam);
        let inf = crate::pakoo_forest::geo::Dot::from_f64s(0.0, 1.0, 0.0);
        let ndc = view
            .world_dot_to_ndc(&inf, aspect)
            .expect("无穷远点应在灭线上");
        // 向上偏移 4pt（仍在阈值内）
        let dx = 0.0;
        let dy = 4.0 * 2.0 / f64::from(vp[1]);
        let snapped = snap_horizon(
            &view,
            [ndc[0] + dx, ndc[1] + dy],
            aspect,
            vp,
            HORIZON_SNAP_PT,
        )
        .expect("应吸附到灭线");
        assert!(snapped[2].abs() < 1e-9, "应落在无穷远直线 z=0：{snapped:?}");
        assert!(snapped[0].abs() < 1e-6, "应保持方向 (0:1:0)：{snapped:?}");
        assert!((snapped[1] - 1.0).abs() < 1e-6, "{snapped:?}");

        // 远离灭线不吸附；未倾斜（灭线在无穷远）不吸附
        let far = [ndc[0], ndc[1] - 30.0 * 2.0 / f64::from(vp[1])];
        assert!(snap_horizon(&view, far, aspect, vp, HORIZON_SNAP_PT).is_none());
        let flat = ViewProjection::Projective(ProjectiveCamera::default());
        assert!(snap_horizon(&flat, [0.0, 0.0], aspect, vp, HORIZON_SNAP_PT).is_none());
    }

    #[test]
    fn snap_horizon_compact_finds_infinity_direction() {
        let aspect = 4.0 / 3.0;
        let vp = [800.0, 600.0];
        let mut cam = CompactCamera::default();
        cam.rotate_trackball_by_ndc_delta(0.0, 0.45, aspect);
        let view = ViewProjection::Compact(cam);
        let inf = crate::pakoo_forest::geo::Dot::from_f64s(1.0, 0.0, 0.0);
        let ndc = view
            .world_dot_to_ndc(&inf, aspect)
            .expect("无穷远点在压缩圆盘内");
        // 在屏幕像素空间偏移 4pt，然后应吸附回灭线方向附近
        let snapped = snap_horizon(
            &view,
            [ndc[0] + 4.0 * 2.0 / f64::from(vp[0]), ndc[1]],
            aspect,
            vp,
            HORIZON_SNAP_PT,
        )
        .expect("压缩视图应能吸附到灭线");
        assert!(snapped[2].abs() < 1e-9, "{snapped:?}");
        assert!(
            (snapped[0].abs() - 1.0).abs() < 1e-6 && snapped[1].abs() < 0.1,
            "应吸附到 (1:0:0) 附近：{snapped:?}"
        );
        // 明确远离灭线的圆盘内部点不吸附
        assert!(snap_horizon(&view, [0.0, 0.0], aspect, vp, 1.0).is_none());
    }
}
