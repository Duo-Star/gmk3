//! 视图相机动画：瞬时运行态，只写回 `Document` 的 `ViewData`，不进入持久化模型。

use crate::view::camera::Mat3F64;
use crate::view::model::{ViewData, ViewKind};

/// 视角矩阵插值动画：逐元素线性插值 + smoothstep 缓动。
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

/// 复仿射视图旋转矩阵插值动画：四元数球面插值 + smoothstep 缓动。
/// 用于快捷视角切换与拖拽松手后的保护极限回弹。
#[derive(Clone, Copy, Debug)]
struct ComplexOrientAnim {
    start: [[f64; 3]; 3],
    target: [[f64; 3]; 3],
    t0: f64,
    dur: f64,
}

const PROJ_ANIM_DURATION: f64 = 0.24;
const COMPLEX_ORIENT_DURATION: f64 = 0.24;
const COMPLEX_SPRINGBACK_DURATION: f64 = 0.26;

#[derive(Default)]
pub(crate) struct ViewAnim {
    proj_anim: Option<ProjAnim>,
    compact_anim: Option<CompactOrientAnim>,
    complex_anim: Option<ComplexOrientAnim>,
}

impl ViewAnim {
    /// 启动视角矩阵插值动画：从当前矩阵平滑过渡到 `target`。
    pub(crate) fn animate_proj_matrix_to(&mut self, view: &ViewData, target: Mat3F64, now: f64) {
        if view.kind == ViewKind::Projective {
            self.proj_anim = Some(ProjAnim {
                start: Mat3F64 {
                    m: view.proj_matrix,
                },
                target,
                t0: now,
                dur: PROJ_ANIM_DURATION,
            });
        }
    }

    /// 压缩视图方向平滑复位到固定地平线 `n = (0, 0, -1)`。
    pub(crate) fn animate_compact_reset(&mut self, view: &ViewData, now: f64) {
        if view.kind == ViewKind::Compact {
            self.compact_anim = Some(CompactOrientAnim {
                start_n: view.normal,
                start_e1: view.e1,
                target_n: [0.0, 0.0, -1.0],
                target_e1: [1.0, 0.0, 0.0],
                t0: now,
                dur: PROJ_ANIM_DURATION,
            });
        }
    }

    /// 复仿射视图平滑旋转到指定目标姿态。
    pub(crate) fn animate_complex_rotation_to(
        &mut self,
        view: &ViewData,
        target: [[f64; 3]; 3],
        now: f64,
    ) {
        if view.kind == ViewKind::Complex {
            self.proj_anim = None;
            self.compact_anim = None;
            self.complex_anim = Some(ComplexOrientAnim {
                start: view.complex_rot,
                target,
                t0: now,
                dur: COMPLEX_ORIENT_DURATION,
            });
        }
    }

    /// 松手后若仍压入保护带内，则平滑回弹到最近的保护极限姿态。
    pub(crate) fn animate_complex_springback(&mut self, view: &ViewData, now: f64) {
        if view.kind != ViewKind::Complex {
            return;
        }
        let cam = crate::view::complex::ComplexCamera {
            center: view.complex_center,
            half: view.complex_half,
            rot: view.complex_rot,
            extended: view.complex_extend,
        }
        .sanitized();
        if !cam.needs_protect_springback() {
            return;
        }
        let target = cam.protected_rotation();
        self.proj_anim = None;
        self.compact_anim = None;
        self.complex_anim = Some(ComplexOrientAnim {
            start: view.complex_rot,
            target,
            t0: now,
            dur: COMPLEX_SPRINGBACK_DURATION,
        });
    }

    /// 取消进行中的视角动画（用户直接操作相机时调用）。
    pub(crate) fn cancel(&mut self) {
        self.proj_anim = None;
        self.compact_anim = None;
        self.complex_anim = None;
    }

    #[cfg(test)]
    pub(crate) fn is_active(&self) -> bool {
        self.proj_anim.is_some() || self.compact_anim.is_some() || self.complex_anim.is_some()
    }

    /// 按当前时间推进动画，结果直接写回 `view`。
    pub(crate) fn tick(&mut self, view: &mut ViewData, now: f64) {
        if let Some(anim) = self.proj_anim {
            if view.kind == ViewKind::Projective {
                let s = ((now - anim.t0) / anim.dur).clamp(0.0, 1.0);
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
                view.proj_matrix = m;
                if s >= 1.0 {
                    self.proj_anim = None;
                }
            } else {
                self.proj_anim = None;
            }
        }

        if let Some(anim) = self.compact_anim {
            if view.kind == ViewKind::Compact {
                let s = ((now - anim.t0) / anim.dur).clamp(0.0, 1.0);
                let e = s * s * (3.0 - 2.0 * s);
                for k in 0..3 {
                    view.normal[k] = (1.0 - e) * anim.start_n[k] + e * anim.target_n[k];
                    view.e1[k] = (1.0 - e) * anim.start_e1[k] + e * anim.target_e1[k];
                }
                // 通过 CompactCamera 做正交归一化，保持与持久视图一致的规范。
                let cam = crate::view::projection::CompactCamera {
                    center: view.center,
                    radius: view.scale,
                    normal: view.normal,
                    e1: view.e1,
                    e2: [0.0, 1.0, 0.0],
                };
                let mut cam = cam;
                cam.orthonormalize();
                view.normal = cam.normal;
                view.e1 = cam.e1;
                if s >= 1.0 {
                    view.normal = [0.0, 0.0, -1.0];
                    view.e1 = [1.0, 0.0, 0.0];
                    self.compact_anim = None;
                }
            } else {
                self.compact_anim = None;
            }
        }

        if let Some(anim) = self.complex_anim {
            if view.kind == ViewKind::Complex {
                let s = ((now - anim.t0) / anim.dur).clamp(0.0, 1.0);
                let e = s * s * (3.0 - 2.0 * s);
                if s >= 1.0 {
                    view.complex_rot = anim.target;
                    self.complex_anim = None;
                } else {
                    let mut rot = slerp_rotation(anim.start, anim.target, e);
                    // 端点均为地平线锁定姿态时，按 Turntable 约束重建中间帧，避免滚转。
                    if crate::view::complex::is_horizon_locked(&anim.start)
                        && crate::view::complex::is_horizon_locked(&anim.target)
                    {
                        rot = crate::view::complex::horizon_locked_rotation_from_away(rot[2]);
                    }
                    // 动画过程中也确保三面不翻转（硬安全边界兜底）。
                    let cam = crate::view::complex::ComplexCamera {
                        center: view.complex_center,
                        half: view.complex_half,
                        rot,
                        extended: view.complex_extend,
                    }
                    .sanitized();
                    view.complex_rot = cam.rot;
                }
            } else {
                self.complex_anim = None;
            }
        }
    }
}

fn rot_to_quat(m: [[f64; 3]; 3]) -> [f64; 4] {
    let tr = m[0][0] + m[1][1] + m[2][2];
    let (w, x, y, z) = if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        (
            0.25 * s,
            (m[2][1] - m[1][2]) / s,
            (m[0][2] - m[2][0]) / s,
            (m[1][0] - m[0][1]) / s,
        )
    } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
        let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.0;
        (
            (m[2][1] - m[1][2]) / s,
            0.25 * s,
            (m[0][1] + m[1][0]) / s,
            (m[0][2] + m[2][0]) / s,
        )
    } else if m[1][1] > m[2][2] {
        let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.0;
        (
            (m[0][2] - m[2][0]) / s,
            (m[0][1] + m[1][0]) / s,
            0.25 * s,
            (m[1][2] + m[2][1]) / s,
        )
    } else {
        let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.0;
        (
            (m[1][0] - m[0][1]) / s,
            (m[0][2] + m[2][0]) / s,
            (m[1][2] + m[2][1]) / s,
            0.25 * s,
        )
    };
    let n = (w * w + x * x + y * y + z * z).sqrt().max(1e-18);
    [w / n, x / n, y / n, z / n]
}

fn quat_to_rot(q: [f64; 4]) -> [[f64; 3]; 3] {
    let [w, x, y, z] = q;
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ]
}

fn slerp_rotation(a: [[f64; 3]; 3], b: [[f64; 3]; 3], t: f64) -> [[f64; 3]; 3] {
    let qa = rot_to_quat(a);
    let mut qb = rot_to_quat(b);
    let mut d = (0..4).map(|i| qa[i] * qb[i]).sum::<f64>();
    if d < 0.0 {
        for v in &mut qb {
            *v = -*v;
        }
        d = -d;
    }
    let q = if d > 0.9995 {
        let mut out = [0.0; 4];
        for i in 0..4 {
            out[i] = qa[i] + (qb[i] - qa[i]) * t;
        }
        out
    } else {
        let theta0 = d.clamp(-1.0, 1.0).acos();
        let theta = theta0 * t;
        let sin0 = theta0.sin().max(1e-18);
        let s0 = (theta0 - theta).sin() / sin0;
        let s1 = theta.sin() / sin0;
        let mut out = [0.0; 4];
        for i in 0..4 {
            out[i] = qa[i] * s0 + qb[i] * s1;
        }
        out
    };
    let mut qn = q;
    let n = (qn[0] * qn[0] + qn[1] * qn[1] + qn[2] * qn[2] + qn[3] * qn[3])
        .sqrt()
        .max(1e-18);
    for v in &mut qn {
        *v /= n;
    }
    quat_to_rot(qn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::model::ViewKind;

    fn projective_view() -> ViewData {
        let mut view = ViewData::default_for(ViewKind::Projective);
        view.proj_matrix = Mat3F64::SIDE_VIEW.m;
        view
    }

    #[test]
    fn proj_anim_interpolates_and_completes() {
        let mut view = projective_view();
        let mut anim = ViewAnim::default();
        anim.animate_proj_matrix_to(&view, Mat3F64::IDENTITY, 0.0);
        assert!(anim.is_active());

        anim.tick(&mut view, 0.12);
        assert!(anim.is_active());
        let m = view.proj_matrix;
        assert!((m[2][0] - 0.075).abs() < 1e-12);
        assert!(m[2][1].abs() < 1e-12);
        assert!((m[2][2] - 1.0).abs() < 1e-12);
        assert!((m[0][0] - 1.0).abs() < 1e-12);

        anim.tick(&mut view, 0.25);
        assert!(!anim.is_active());
        assert_eq!(view.proj_matrix, Mat3F64::IDENTITY.m);
    }

    #[test]
    fn proj_anim_cancel_stops_and_keeps_matrix() {
        let mut view = projective_view();
        let mut anim = ViewAnim::default();
        anim.animate_proj_matrix_to(&view, Mat3F64::FRONT_VIEW, 0.0);
        anim.tick(&mut view, 0.1);
        assert!(anim.is_active());
        anim.cancel();
        let mid = view.proj_matrix;
        anim.tick(&mut view, 1.0);
        assert!(!anim.is_active());
        assert_eq!(view.proj_matrix, mid);
    }

    #[test]
    fn proj_anim_restart_uses_current_as_start() {
        let mut view = projective_view();
        let mut anim = ViewAnim::default();
        anim.animate_proj_matrix_to(&view, Mat3F64::IDENTITY, 0.0);
        anim.tick(&mut view, 0.15);
        let mid = view.proj_matrix;
        anim.animate_proj_matrix_to(&view, Mat3F64::FRONT_VIEW, 0.15);
        assert_eq!(view.proj_matrix, mid);
        anim.tick(&mut view, 0.151);
        let step = view.proj_matrix;
        assert!((step[2][0] - mid[2][0]).abs() > 0.0);
        assert!((step[2][1] - mid[2][1]).abs() > 0.0);
    }

    #[test]
    fn complex_preset_anim_interpolates_and_completes() {
        let mut view = ViewData::default_for(ViewKind::Complex);
        let start = view.complex_rot;
        let target = crate::view::complex::complex_preset_rotation(Some(
            crate::view::complex::ComplexFace::Y,
        ));
        let mut anim = ViewAnim::default();
        anim.animate_complex_rotation_to(&view, target, 0.0);
        assert!(anim.is_active());
        anim.tick(&mut view, 0.12);
        assert!(anim.is_active());
        assert_ne!(view.complex_rot, start);
        assert_ne!(view.complex_rot, target);
        let mut check = view.complex_rot;
        assert!(crate::view::complex::normalize_rotation(&mut check).is_ok());
        anim.tick(&mut view, 0.25);
        assert!(!anim.is_active());
        assert_eq!(view.complex_rot, target);
    }

    #[test]
    fn complex_springback_returns_to_protected_margin() {
        let mut view = ViewData::default_for(ViewKind::Complex);
        // 持续向外拖动进入保护带以触发回弹。
        let mut cam = crate::view::complex::ComplexCamera::default();
        for _ in 0..400 {
            cam.orbit_by_ndc_delta(0.0, -0.08);
        }
        if !cam.needs_protect_springback() {
            // 朝任意方向推到保护带；若仍满足则跳过（不强制依赖某一方向）。
            for _ in 0..400 {
                cam.orbit_by_ndc_delta(0.08, 0.0);
            }
        }
        assert!(
            cam.needs_protect_springback(),
            "持续向外拖动应进入保护带以触发回弹: {}",
            cam.min_face_margin()
        );
        view.complex_rot = cam.rot;
        let mut anim = ViewAnim::default();
        anim.animate_complex_springback(&view, 0.0);
        assert!(anim.is_active());
        anim.tick(&mut view, 0.30);
        assert!(!anim.is_active());
        let target = crate::view::complex::ComplexCamera {
            center: view.complex_center,
            half: view.complex_half,
            rot: view.complex_rot,
            extended: view.complex_extend,
        }
        .sanitized();
        assert!(
            target.min_face_margin() >= crate::view::complex::COMPLEX_PROTECT_MARGIN - 1e-5,
            "回弹完成后应回到保护极限: {}",
            target.min_face_margin()
        );
    }

    #[test]
    fn with_projection_round_trips_compact_and_projective() {
        let mut v_compact = ViewData::default_for(ViewKind::Compact);
        v_compact.center = [2.0, -3.0];
        v_compact.scale = 9.0;
        v_compact.show_horizon = false;
        v_compact.with_projection(|proj| match proj {
            crate::view::projection::ViewProjection::Compact(cam) => {
                cam.rotate_trackball_by_ndc_delta(0.2, 0.1, 1.5);
            }
            _ => panic!("应为压缩视图"),
        });
        assert_ne!(v_compact.normal, [0.0, 0.0, -1.0]);
        assert!(!v_compact.show_horizon);

        let mut v_proj = ViewData::default_for(ViewKind::Projective);
        v_proj.with_projection(|proj| {
            if let crate::view::projection::ViewProjection::Projective(cam) = proj {
                cam.zoom_by_at_ndc(2.0, [0.2, -0.1], 4.0 / 3.0);
            }
        });
        assert!(v_proj.scale < 4.0);
        assert_eq!(v_proj.kind, ViewKind::Projective);
    }
}
