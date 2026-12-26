// src/canvas/projection.rs
//! 视图投影抽象与多视图数据模型。
//!
//! 统一封装「平面视图（射影 `Mat3F64`）」与「压缩视图（球面半球正交投影）」的
//! 正向/逆向映射、解析偏导（用于精准像素拾取）以及视角交互操作。

use crate::canvas::camera::{Mat3F64, ProjectiveCamera};
use crate::canvas::plotter::GridMode;
use crate::pakoo_forest::geo::Dot;

/// 压缩视图圆盘在画布短边 NDC 中的占比（留少量边距以便绘制边界环与选中光晕）。
pub const COMPACT_DISK_SCALE: f64 = 0.92;

/// 根据画布宽高比计算压缩视图圆盘在 NDC 中的半轴 `(rx, ry)`，保证屏幕上是正圆。
#[inline]
pub fn disk_ndc_radii(aspect: f64) -> [f64; 2] {
    let a = aspect.max(1e-6);
    if a >= 1.0 {
        [COMPACT_DISK_SCALE / a, COMPACT_DISK_SCALE]
    } else {
        [COMPACT_DISK_SCALE, COMPACT_DISK_SCALE * a]
    }
}

/// 视图类型（两种）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ViewKind {
    /// 平面视图（射影平面直接齐次变换）。
    #[default]
    Projective,
    /// 压缩视图（单位球面切于世界平面 z = -R，沿法向 n 正交投影半球到圆盘）。
    Compact,
}

/// 压缩视图相机状态。
///
/// 球心位于世界坐标系 `(center[0], center[1], 0)`，切平面为 `z = -radius`。
/// 可视半球为 `H_n = { q in S^2 : q · n >= 0 }`，正交基 `(e1, e2)` 对应圆盘的屏幕右/上方向。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompactCamera {
    pub center: [f64; 2],
    pub radius: f64,
    pub normal: [f64; 3],
    pub e1: [f64; 3],
    pub e2: [f64; 3],
}

impl Default for CompactCamera {
    fn default() -> Self {
        Self {
            center: [0.0, 0.0],
            radius: 4.0,
            normal: [0.0, 0.0, -1.0],
            e1: [1.0, 0.0, 0.0],
            e2: [0.0, 1.0, 0.0],
        }
    }
}

impl CompactCamera {
    /// 复位到默认「固定地平线」方位（下视角正切圆盘）。
    pub fn reset_orientation(&mut self) {
        self.normal = [0.0, 0.0, -1.0];
        self.e1 = [1.0, 0.0, 0.0];
        self.e2 = [0.0, 1.0, 0.0];
    }

    /// 保证 `(normal, e1, e2)` 为单位正交基且 `e1 × normal = e2`。
    pub fn orthonormalize(&mut self) {
        self.radius = self.radius.clamp(1e-6, 1e6);
        let n = norm3(self.normal).unwrap_or([0.0, 0.0, -1.0]);
        let mut e1 = sub3(self.e1, scale3(n, dot3(self.e1, n)));
        if let Some(u) = norm3(e1) {
            e1 = u;
        } else {
            let fallback = if n[0].abs() < 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            e1 = norm3(sub3(fallback, scale3(n, dot3(fallback, n)))).unwrap_or([1.0, 0.0, 0.0]);
        }
        let e2 = norm3(cross3(e1, n)).unwrap_or([0.0, 1.0, 0.0]);
        self.normal = n;
        self.e1 = e1;
        self.e2 = e2;
    }

    /// 按屏幕平面内角度 `roll` 构造标准正交基（`roll = 0` 对齐默认横平竖直）。
    pub fn set_from_normal_and_roll(&mut self, normal: [f64; 3], roll: f64) {
        self.normal = normal;
        self.e1 = [1.0, 0.0, 0.0];
        self.orthonormalize();
        self.rotate_disk(roll);
    }

    /// 当前圆盘绕法向的 roll 角（相对 canonical e1）。
    ///
    /// 与 [`Self::set_from_normal_and_roll`] 互为逆；用于属性栏显示和编辑。
    pub fn roll(&self) -> f64 {
        let mut reference = CompactCamera {
            center: self.center,
            radius: self.radius,
            normal: self.normal,
            e1: [1.0, 0.0, 0.0],
            e2: [0.0, 1.0, 0.0],
        };
        reference.orthonormalize();
        let cos = dot3(reference.e1, self.e1);
        let sin = -dot3(cross3(reference.e1, self.e1), self.normal);
        sin.atan2(cos)
    }

    /// 设置圆盘 roll 角，保持当前法向不变。
    pub fn set_roll(&mut self, roll: f64) {
        if roll.is_finite() {
            self.set_from_normal_and_roll(self.normal, roll);
        }
    }

    /// 在当前圆盘平面内旋转（绕 `normal` 转动 `angle` 弧度）。
    pub fn rotate_disk(&mut self, angle: f64) {
        if !angle.is_finite() || angle.abs() < 1e-15 {
            return;
        }
        let (s, c) = angle.sin_cos();
        let new_e1 = add3(scale3(self.e1, c), scale3(self.e2, s));
        self.e1 = new_e1;
        self.orthonormalize();
    }

    /// 球面 trackball 旋转：拖动方向映射为圆盘切空间旋转，无万向节锁定且无滚转跳变。
    pub fn rotate_trackball_by_ndc_delta(&mut self, dx_ndc: f64, dy_ndc: f64, aspect: f64) {
        if !dx_ndc.is_finite() || !dy_ndc.is_finite() {
            return;
        }
        let [rx, ry] = disk_ndc_radii(aspect);
        let du = dx_ndc / rx;
        let dv = dy_ndc / ry;
        let theta = (du * du + dv * dv).sqrt() * 1.45;
        if theta < 1e-12 {
            return;
        }
        let len = (du * du + dv * dv).sqrt();
        let hx = du / len;
        let hy = dv / len;

        // 圆盘内单位拖动方向 d_hat 与其正交方向 d_perp
        let d_hat = add3(scale3(self.e1, hx), scale3(self.e2, hy));
        let d_perp = add3(scale3(self.e1, -hy), scale3(self.e2, hx));
        let n = self.normal;

        let (sin_t, cos_t) = theta.sin_cos();
        let rot = |v: [f64; 3]| -> [f64; 3] {
            let cd = dot3(v, d_hat);
            let cp = dot3(v, d_perp);
            let cn = dot3(v, n);
            let cd_new = cd * cos_t + cn * sin_t;
            let cn_new = -cd * sin_t + cn * cos_t;
            add3(
                add3(scale3(d_hat, cd_new), scale3(d_perp, cp)),
                scale3(n, cn_new),
            )
        };

        self.normal = rot(self.normal);
        self.e1 = rot(self.e1);
        self.orthonormalize();
    }

    /// 平移世界切点 `center`（按世界平面步长或光标锚定移动）。
    pub fn pan_by_ndc_delta(&mut self, dx_ndc: f64, dy_ndc: f64, aspect: f64) {
        if !dx_ndc.is_finite() || !dy_ndc.is_finite() {
            return;
        }
        let [rx, ry] = disk_ndc_radii(aspect);
        let du = dx_ndc / rx;
        let dv = dy_ndc / ry;
        let delta_3d = add3(scale3(self.e1, du), scale3(self.e2, dv));
        self.center[0] -= delta_3d[0] * self.radius;
        self.center[1] -= delta_3d[1] * self.radius;
    }

    /// 缩放球半径 `radius`，并在光标下方保持世界点尽可能不动。
    pub fn zoom_by_at_ndc(&mut self, factor: f64, focus_ndc: [f64; 2], aspect: f64) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let old_r = self.radius;
        let new_r = (old_r / factor).clamp(1e-6, 1e6);
        if let Some(q) = self.ndc_to_sphere(focus_ndc, aspect) {
            if q[2].abs() > 0.25 {
                let dr = old_r - new_r;
                self.center[0] += dr * q[0] / (-q[2]);
                self.center[1] += dr * q[1] / (-q[2]);
            }
        }
        self.radius = new_r;
    }

    #[inline]
    pub fn ndc_to_disk(&self, ndc: [f64; 2], aspect: f64) -> Option<[f64; 2]> {
        let [rx, ry] = disk_ndc_radii(aspect);
        let u = ndc[0] / rx;
        let v = ndc[1] / ry;
        if u * u + v * v < 1.0 - 1e-9 {
            Some([u, v])
        } else {
            None
        }
    }

    #[inline]
    pub fn disk_to_ndc(&self, uv: [f64; 2], aspect: f64) -> [f64; 2] {
        let [rx, ry] = disk_ndc_radii(aspect);
        [uv[0] * rx, uv[1] * ry]
    }

    /// 圆盘 NDC → 单位球面上对应点 `q`。
    #[inline]
    pub fn ndc_to_sphere(&self, ndc: [f64; 2], aspect: f64) -> Option<[f64; 3]> {
        let [u, v] = self.ndc_to_disk(ndc, aspect)?;
        let s = (1.0 - u * u - v * v).max(0.0).sqrt();
        Some(add3(
            add3(scale3(self.e1, u), scale3(self.e2, v)),
            scale3(self.normal, s),
        ))
    }

    /// 单位球面点 `q` → 世界齐次点 `p_hom = [x, y, w]`。
    #[inline]
    pub fn sphere_to_world_hom(&self, q: [f64; 3]) -> [f64; 3] {
        let w = -q[2];
        [
            self.radius * q[0] + self.center[0] * w,
            self.radius * q[1] + self.center[1] * w,
            w,
        ]
    }

    /// 世界齐次坐标 `p = [x, y, w]` → 球面点 `q` 与圆盘 NDC（始终有定义，零点返回 `None`）。
    pub fn world_hom_to_ndc(&self, p: [f64; 3], aspect: f64) -> Option<[f64; 2]> {
        if !p.iter().all(|v| v.is_finite()) {
            return None;
        }
        let scale = p.iter().map(|v| v.abs()).fold(0.0_f64, f64::max);
        if scale == 0.0 {
            return None;
        }
        let p = [p[0] / scale, p[1] / scale, p[2] / scale];
        let v = [
            p[0] - self.center[0] * p[2],
            p[1] - self.center[1] * p[2],
            -self.radius * p[2],
        ];
        let q_raw = norm3(v)?;
        let q = if dot3(q_raw, self.normal) >= 0.0 {
            q_raw
        } else {
            scale3(q_raw, -1.0)
        };
        let u = dot3(q, self.e1);
        let vv = dot3(q, self.e2);
        Some(self.disk_to_ndc([u, vv], aspect))
    }

    /// 返回世界齐次点 `p_hom` 及其对屏幕逻辑像素 `(x_pt, y_pt)` 的偏导 `(dp_dx, dp_dy)`。
    /// 用于在圆盘视图下对直线、圆锥曲线做像素精度拾取。
    pub fn ndc_to_world_hom_with_deriv(
        &self,
        ndc: [f64; 2],
        aspect: f64,
        viewport_pt: [f32; 2],
    ) -> Option<([f64; 3], [f64; 3], [f64; 3])> {
        let [u, v] = self.ndc_to_disk(ndc, aspect)?;
        let s = (1.0 - u * u - v * v).max(1e-8).sqrt();
        let q = add3(
            add3(scale3(self.e1, u), scale3(self.e2, v)),
            scale3(self.normal, s),
        );
        let dq_du = sub3(self.e1, scale3(self.normal, u / s));
        let dq_dv = sub3(self.e2, scale3(self.normal, v / s));

        let [rx, ry] = disk_ndc_radii(aspect);
        let du_dx_pt = 2.0 / (rx * f64::from(viewport_pt[0]).max(1.0));
        let dv_dy_pt = 2.0 / (ry * f64::from(viewport_pt[1]).max(1.0));

        let p_hom = self.sphere_to_world_hom(q);
        let dp_du = self.sphere_to_world_hom(dq_du);
        let dp_dv = self.sphere_to_world_hom(dq_dv);
        Some((
            p_hom,
            scale3(dp_du, du_dx_pt),
            scale3(dp_dv, dv_dy_pt),
        ))
    }

    /// `p_hom(q) = M * q` 对应的 3x3 映射矩阵 `M`。
    pub fn sphere_to_world_matrix(&self) -> Mat3F64 {
        Mat3F64 {
            m: [
                [self.radius, 0.0, -self.center[0]],
                [0.0, self.radius, -self.center[1]],
                [0.0, 0.0, -1.0],
            ],
        }
    }
}

/// 统一视图投影接口（平面视图 / 压缩视图）。
#[derive(Clone, Debug)]
pub enum ViewProjection {
    Projective(ProjectiveCamera),
    Compact(CompactCamera),
}

impl Default for ViewProjection {
    fn default() -> Self {
        Self::Projective(ProjectiveCamera::default())
    }
}

impl ViewProjection {
    pub fn kind(&self) -> ViewKind {
        match self {
            ViewProjection::Projective(_) => ViewKind::Projective,
            ViewProjection::Compact(_) => ViewKind::Compact,
        }
    }

    /// 世界 `Dot` → 画布 NDC `[-1, 1]^2`（齐次无穷远点在平面视图为 `None`，在压缩视图落在旧灭线曲线上）。
    pub fn world_dot_to_ndc(&self, dot: &Dot, aspect: f64) -> Option<[f64; 2]> {
        match self {
            ViewProjection::Projective(cam) => {
                let d = normalized_dot_re(dot)?;
                let (h, _) = cam.ndc_transforms(aspect);
                let p = h.mul_vec(d);
                if p[2].abs() <= 1e-12 {
                    return None;
                }
                let x = p[0] / p[2];
                let y = p[1] / p[2];
                (x.is_finite() && y.is_finite()).then_some([x, y])
            }
            // world_hom_to_ndc 自身按最大分量归一化输入，避免重复缩放。
            ViewProjection::Compact(cam) => cam.world_hom_to_ndc(dot.to_3f64(), aspect),
        }
    }

    /// 画布 NDC → 世界齐次坐标 `[x, y, w]`。
    pub fn ndc_to_world_hom(&self, ndc: [f64; 2], aspect: f64) -> Option<[f64; 3]> {
        match self {
            ViewProjection::Projective(cam) => {
                let (_, h_inv) = cam.ndc_transforms(aspect);
                Some(h_inv.mul_vec([ndc[0], ndc[1], 1.0]))
            }
            ViewProjection::Compact(cam) => {
                let q = cam.ndc_to_sphere(ndc, aspect)?;
                Some(cam.sphere_to_world_hom(q))
            }
        }
    }

    /// 画布 NDC → 世界仿射坐标 `(x, y)`。
    pub fn ndc_to_world_affine(&self, ndc: [f64; 2], aspect: f64) -> Option<(f64, f64)> {
        let p = self.ndc_to_world_hom(ndc, aspect)?;
        if p[2].abs() <= 1e-12 {
            return None;
        }
        let x = p[0] / p[2];
        let y = p[1] / p[2];
        (x.is_finite() && y.is_finite()).then_some((x, y))
    }

    /// 平移（两种视图均支持）。
    pub fn pan_by_ndc_delta(&mut self, dx_ndc: f64, dy_ndc: f64, aspect: f64) {
        match self {
            ViewProjection::Projective(cam) => cam.pan_by_ndc_delta(dx_ndc, dy_ndc, aspect),
            ViewProjection::Compact(cam) => cam.pan_by_ndc_delta(dx_ndc, dy_ndc, aspect),
        }
    }

    /// 以光标为中心缩放（两种视图均支持）。
    pub fn zoom_by_at_ndc(&mut self, factor: f64, focus_ndc: [f64; 2], aspect: f64) {
        match self {
            ViewProjection::Projective(cam) => cam.zoom_by_at_ndc(factor, focus_ndc, aspect),
            ViewProjection::Compact(cam) => cam.zoom_by_at_ndc(factor, focus_ndc, aspect),
        }
    }
}

/// 可序列化的单页视图纯数据（非活动标签页仅驻留此结构，零 GPU / 缓冲开销）。
#[derive(Clone, Debug, PartialEq)]
pub struct ViewData {
    pub kind: ViewKind,
    pub name: Option<String>,
    pub center: [f64; 2],
    /// 平面视图为 `half_height`；压缩视图为球半径 `radius`。
    pub scale: f64,
    pub proj_matrix: [[f64; 3]; 3],
    pub normal: [f64; 3],
    pub e1: [f64; 3],
    pub grid_mode: GridMode,
    pub show_axes: bool,
    pub show_tick_labels: bool,
    /// 是否显示灭线：平面视图为无穷远直线；压缩视图为旧无穷远线 `q_z = 0`。
    /// 压缩视图圆盘边界高亮始终开启，不受此开关控制。
    pub show_horizon: bool,
    /// 仅影响导出图片的预设（不改变交互画布）。
    pub export: crate::canvas::export::ViewExportSettings,
}

impl Default for ViewData {
    fn default() -> Self {
        Self::default_for(ViewKind::Projective)
    }
}

impl ViewData {
    pub fn default_for(kind: ViewKind) -> Self {
        Self {
            kind,
            name: None,
            center: [0.0, 0.0],
            scale: 4.0,
            proj_matrix: Mat3F64::IDENTITY.m,
            normal: [0.0, 0.0, -1.0],
            e1: [1.0, 0.0, 0.0],
            // 新建平面视图默认：空白网格、不显示坐标轴/刻度文字、显示灭线；
            // 压缩视图保留原有默认（主要+次要网格、坐标轴与刻度开启）。
            grid_mode: match kind {
                ViewKind::Projective => GridMode::Off,
                ViewKind::Compact => GridMode::Full,
            },
            show_axes: kind == ViewKind::Compact,
            show_tick_labels: kind == ViewKind::Compact,
            show_horizon: true,
            export: Default::default(),
        }
    }

    /// 构造对应的 `ViewProjection` 运行时对象。
    pub fn to_projection(&self) -> ViewProjection {
        match self.kind {
            ViewKind::Projective => ViewProjection::Projective(ProjectiveCamera {
                center: self.center,
                half_height: self.scale.clamp(1e-6, 1e6),
                proj_matrix: Mat3F64 {
                    m: self.proj_matrix,
                },
            }),
            ViewKind::Compact => {
                let mut cam = CompactCamera {
                    center: self.center,
                    radius: self.scale.clamp(1e-6, 1e6),
                    normal: self.normal,
                    e1: self.e1,
                    e2: [0.0, 1.0, 0.0],
                };
                cam.orthonormalize();
                ViewProjection::Compact(cam)
            }
        }
    }

    /// 复制纯导航/显示状态，保留本视图的结构字段（`kind` / `name`）。
    pub fn copy_navigation_from(&mut self, other: &Self) {
        self.center = other.center;
        self.scale = other.scale;
        self.proj_matrix = other.proj_matrix;
        self.normal = other.normal;
        self.e1 = other.e1;
        self.grid_mode = other.grid_mode;
        self.show_axes = other.show_axes;
        self.show_tick_labels = other.show_tick_labels;
        self.show_horizon = other.show_horizon;
    }

    /// 把运行时投影写回纯数据视图。
    pub fn apply_projection(&mut self, proj: &ViewProjection) {
        match proj {
            ViewProjection::Projective(cam) => {
                self.kind = ViewKind::Projective;
                self.center = cam.center;
                self.scale = cam.half_height;
                self.proj_matrix = cam.proj_matrix.m;
            }
            ViewProjection::Compact(cam) => {
                self.kind = ViewKind::Compact;
                self.center = cam.center;
                self.scale = cam.radius;
                self.normal = cam.normal;
                self.e1 = cam.e1;
            }
        }
    }
}

/// 文档中的多视图标签集合（支持 0 个视图，即全部关闭的空状态）。
#[derive(Clone, Debug, PartialEq)]
pub struct ViewSet {
    pub views: Vec<ViewData>,
    pub active: Option<usize>,
}

impl Default for ViewSet {
    fn default() -> Self {
        Self::single_default()
    }
}

impl ViewSet {
    /// 默认打开一个平面视图实例。
    pub fn single_default() -> Self {
        Self {
            views: vec![ViewData::default_for(ViewKind::Projective)],
            active: Some(0),
        }
    }

    /// 归一化 `active` 下标，确保越界或空列表一致。
    pub fn normalize(&mut self) {
        if self.views.is_empty() {
            self.active = None;
        } else {
            let idx = self.active.unwrap_or(0).min(self.views.len() - 1);
            self.active = Some(idx);
        }
    }

    pub fn active_view(&self) -> Option<&ViewData> {
        self.active.and_then(|i| self.views.get(i))
    }

    pub fn active_view_mut(&mut self) -> Option<&mut ViewData> {
        self.active.and_then(|i| self.views.get_mut(i))
    }

    pub fn add(&mut self, view: ViewData) -> usize {
        self.views.push(view);
        let idx = self.views.len() - 1;
        self.active = Some(idx);
        idx
    }

    pub fn clone_at(&mut self, idx: usize) -> Option<usize> {
        let mut cloned = self.views.get(idx)?.clone();
        if let Some(name) = cloned.name.as_mut() {
            name.push_str(" *");
        }
        let insert_at = idx + 1;
        self.views.insert(insert_at, cloned);
        self.active = Some(insert_at);
        Some(insert_at)
    }

    pub fn close_at(&mut self, idx: usize) -> bool {
        if idx >= self.views.len() {
            return false;
        }
        self.views.remove(idx);
        if self.views.is_empty() {
            self.active = None;
        } else if let Some(a) = self.active {
            if a > idx {
                self.active = Some(a - 1);
            } else if a >= self.views.len() {
                self.active = Some(self.views.len() - 1);
            }
        }
        true
    }
}

#[inline]
pub(crate) fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub(crate) fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub(crate) fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(crate) fn scale3(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// 把射影点转成尺度无关的实齐次代表元：按最大分量归一到 1。
///
/// 内核叉积/交点等运算不归一化，退化附近点的齐次向量范数可能非常小
/// （例如 1e-14），但射影方向仍有效；后续投影/绘制/拾取必须使用相对判据，
/// 不能拿原始分量的绝对大小与 `1e-12` 比较，否则会把仍在画面内的点误判为无效点。
#[inline]
pub(crate) fn normalized_dot_re(dot: &Dot) -> Option<[f64; 3]> {
    let d = dot.to_3f64();
    if !d.iter().all(|v| v.is_finite()) {
        return None;
    }
    let scale = d.iter().map(|v| v.abs()).fold(0.0_f64, f64::max);
    if scale == 0.0 {
        return None;
    }
    Some([d[0] / scale, d[1] / scale, d[2] / scale])
}

#[inline]
pub(crate) fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub(crate) fn norm3(a: [f64; 3]) -> Option<[f64; 3]> {
    let l2 = dot3(a, a);
    if !l2.is_finite() || l2 <= 1e-24 {
        return None;
    }
    let inv = 1.0 / l2.sqrt();
    Some([a[0] * inv, a[1] * inv, a[2] * inv])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_forward_inverse_round_trip() {
        let mut cam = CompactCamera::default();
        cam.center = [1.2, -0.7];
        cam.radius = 5.0;
        cam.rotate_trackball_by_ndc_delta(0.4, -0.3, 1.6);

        let aspect = 1.6;
        let dot = Dot::from_affine_f64(2.8, 1.5);
        let ndc = cam.world_hom_to_ndc(dot.to_3f64(), aspect).unwrap();
        let proj = ViewProjection::Compact(cam);
        let (wx, wy) = proj.ndc_to_world_affine(ndc, aspect).unwrap();
        assert!((wx - 2.8).abs() < 1e-9, "wx={wx}");
        assert!((wy - 1.5).abs() < 1e-9, "wy={wy}");
    }

    #[test]
    fn compact_infinite_dot_projects_inside_disk_when_tilted() {
        let mut cam = CompactCamera::default();
        cam.rotate_trackball_by_ndc_delta(0.5, 0.2, 1.0);
        // 无穷远点 (1 : 0 : 0)
        let inf = Dot::from_f64s(1.0, 0.0, 0.0);
        let ndc = cam.world_hom_to_ndc(inf.to_3f64(), 1.0).unwrap();
        let r2 = ndc[0] * ndc[0] + ndc[1] * ndc[1];
        assert!(r2 <= COMPACT_DISK_SCALE * COMPACT_DISK_SCALE + 1e-9);
    }

    #[test]
    fn dot_projection_is_invariant_under_homogeneous_scale() {
        let aspect = 4.0 / 3.0;
        let base = Dot::from_affine_f64(1.5, -0.7);
        let tiny = Dot::from_f64s(1.5e-14, -0.7e-14, 1.0e-14);
        let huge = Dot::from_f64s(1.5e14, -0.7e14, 1.0e14);
        let views = [
            ViewProjection::Projective(ProjectiveCamera::default()),
            ViewProjection::Compact(CompactCamera::default()),
        ];
        for view in views {
            let ndc = view.world_dot_to_ndc(&base, aspect).expect("基准点应可投影");
            for scaled in [tiny, huge] {
                let got = view
                    .world_dot_to_ndc(&scaled, aspect)
                    .expect("缩放后的同一射影点也应可投影");
                assert!(
                    (got[0] - ndc[0]).abs() < 1e-9 && (got[1] - ndc[1]).abs() < 1e-9,
                    "view={view:?} ndc={ndc:?} got={got:?}"
                );
            }
        }
        // 零点仍判无效
        assert!(ViewProjection::default()
            .world_dot_to_ndc(&Dot::from_f64s(0.0, 0.0, 0.0), aspect)
            .is_none());
    }

    #[test]
    fn compact_deriv_matches_finite_difference() {
        let mut cam = CompactCamera::default();
        cam.center = [0.5, -0.3];
        cam.radius = 4.0;
        cam.rotate_trackball_by_ndc_delta(0.35, -0.25, 1.5);

        let vp = [900.0_f32, 600.0_f32];
        let aspect = 1.5;
        let ndc = [0.22, -0.15];
        let (p0, dpdx, dpdy) = cam.ndc_to_world_hom_with_deriv(ndc, aspect, vp).unwrap();

        let eps_px = 1e-4;
        let d_ndc_x = 2.0 * eps_px / f64::from(vp[0]);
        let d_ndc_y = 2.0 * eps_px / f64::from(vp[1]);
        let px = cam
            .sphere_to_world_hom(cam.ndc_to_sphere([ndc[0] + d_ndc_x, ndc[1]], aspect).unwrap());
        let py = cam
            .sphere_to_world_hom(cam.ndc_to_sphere([ndc[0], ndc[1] + d_ndc_y], aspect).unwrap());

        for k in 0..3 {
            let num_x = (px[k] - p0[k]) / eps_px;
            let num_y = (py[k] - p0[k]) / eps_px;
            assert!((dpdx[k] - num_x).abs() < 1e-5, "dpdx[{k}]");
            assert!((dpdy[k] - num_y).abs() < 1e-5, "dpdy[{k}]");
        }
    }

    #[test]
    fn compact_trackball_preserves_orthonormality() {
        let mut cam = CompactCamera::default();
        for i in 0..20 {
            cam.rotate_trackball_by_ndc_delta(0.17 * ((i % 3) as f64 - 1.0), 0.13, 1.3);
        }
        assert!((dot3(cam.normal, cam.normal) - 1.0).abs() < 1e-12);
        assert!((dot3(cam.e1, cam.e1) - 1.0).abs() < 1e-12);
        assert!((dot3(cam.e2, cam.e2) - 1.0).abs() < 1e-12);
        assert!(dot3(cam.normal, cam.e1).abs() < 1e-12);
        assert!(dot3(cam.normal, cam.e2).abs() < 1e-12);
        assert!(dot3(cam.e1, cam.e2).abs() < 1e-12);
    }

    #[test]
    fn compact_roll_round_trips_with_disk_rotation() {
        let mut cam = CompactCamera::default();
        cam.rotate_disk(0.7);
        assert!((cam.roll() - 0.7).abs() < 1e-9, "roll={}", cam.roll());
        cam.set_roll(-0.4);
        assert!((cam.roll() + 0.4).abs() < 1e-9, "roll={}", cam.roll());

        let n = [0.3, -0.5, -0.81];
        cam.set_from_normal_and_roll(n, 0.9);
        assert!((cam.roll() - 0.9).abs() < 1e-9, "roll={}", cam.roll());
    }

    #[test]
    fn view_set_add_clone_and_close_keep_active_consistent() {
        let mut set = ViewSet::single_default();
        let idx = set.add(ViewData::default_for(ViewKind::Compact));
        assert_eq!(idx, 1);
        assert_eq!(set.active, Some(1));
        assert_eq!(set.views[1].kind, ViewKind::Compact);

        let clone = set.clone_at(1).unwrap();
        assert_eq!(clone, 2);
        assert_eq!(set.active, Some(2));
        assert_eq!(set.views.len(), 3);

        assert!(set.close_at(0));
        assert_eq!(set.views.len(), 2);
        assert_eq!(set.active, Some(1), "关闭前面的标签后 active 应前移");
        assert!(set.close_at(1));
        assert_eq!(set.active, Some(0));
        assert!(set.close_at(0));
        assert!(set.views.is_empty());
        assert_eq!(set.active, None);
    }

    #[test]
    fn view_set_allows_closing_last_tab() {
        let mut set = ViewSet::single_default();
        assert_eq!(set.active, Some(0));
        assert!(set.close_at(0));
        assert!(set.views.is_empty());
        assert_eq!(set.active, None);
    }
}
