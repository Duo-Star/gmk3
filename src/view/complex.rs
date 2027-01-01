//! 复仿射三面视图：复点 `(X, Y)` 的三个实二维投影面与正方体框架。
//!
//! 三面是正方体相邻的三个面（局部坐标 `(u, v, w) ∈ [0, 1]^3`）：
//! - 实面 `X_re-Y_re`：`(u, v, 0)`，对应 `X_re, Y_re`
//! - X 复面 `X_re-X_im`：`(u, 0, w)`，对应 `X_re, X_im`
//! - Y 复面 `Y_re-Y_im`：`(1, v, w)`，对应 `Y_re, Y_im`
//!
//! 因此 `X_im` 与 `Y_im` 都沿 `w` 方向，彼此平行、在 `u` 方向错开一个棱长。
//! 视角旋转是绕正方体中心的正交旋转；投影为正交投影。

use crate::pakoo_forest::calc::Complex;
use crate::pakoo_forest::geo::Dot;
use crate::view::grid::nice_step;

/// 四个实分量的索引：`X_re, Y_re, X_im, Y_im`。
pub const AXIS_X_RE: usize = 0;
pub const AXIS_Y_RE: usize = 1;
pub const AXIS_X_IM: usize = 2;
pub const AXIS_Y_IM: usize = 3;

/// 默认每面半宽（世界单位）。
pub const COMPLEX_DEFAULT_HALF: f64 = 4.0;
/// 正方体投影在较短画布半轴上的占比。
const COMPLEX_FIT: f64 = 0.86;
/// `complex_infinite_a` 视图：可见墙面在延伸方向上的最大世界距离（棱长倍数）。
pub const COMPLEX_INFINITE_MAX_EXT: f64 = 8.0;
/// `complex_infinite_a` 视图：画布边缘渐隐带在 NDC 上的起点/终点（max(|x|,|y|)）。
pub const COMPLEX_INFINITE_EDGE_FADE_START: f64 = 0.78;
pub const COMPLEX_INFINITE_EDGE_FADE_END: f64 = 1.0;

/// 三面之一。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ComplexFace {
    /// 实面 `X_re-Y_re`（`w = 0`）
    Real,
    /// X 复面 `X_re-X_im`（`v = 0`）
    X,
    /// Y 复面 `Y_re-Y_im`（`u = 1`）
    Y,
}

impl ComplexFace {
    pub const ALL: [ComplexFace; 3] = [ComplexFace::Real, ComplexFace::X, ComplexFace::Y];

    /// 本面两个坐标轴对应的分量索引 `(水平/面内第一轴, 纵深/面内第二轴)`。
    #[inline]
    pub const fn axes(self) -> (usize, usize) {
        match self {
            ComplexFace::Real => (AXIS_X_RE, AXIS_Y_RE),
            ComplexFace::X => (AXIS_X_RE, AXIS_X_IM),
            ComplexFace::Y => (AXIS_Y_RE, AXIS_Y_IM),
        }
    }

    /// 面在 `ComplexFace::ALL` 中的下标。
    #[inline]
    pub const fn index(self) -> usize {
        match self {
            ComplexFace::Real => 0,
            ComplexFace::X => 1,
            ComplexFace::Y => 2,
        }
    }
}

/// 复仿射视图外圈的坐标轴指示轴（固定局部 3D 位置，随框架旋转）。
#[derive(Clone, Copy, Debug)]
pub struct ComplexAxisIndicator {
    /// 轴名称（画在指示线末端）。
    pub name: &'static str,
    /// 指示线颜色（sRGB RGBA）。
    pub color: [f32; 4],
    /// 局部正方体坐标 `(u, v, w)` 起点。
    pub start: [f64; 3],
    /// 局部正方体坐标终点（轴名标在此端）。
    pub end: [f64; 3],
}

/// 四条坐标轴指示轴：颜色固定、位置沿正方体指定棱，长度与正方体棱长相等。
///
/// - `X_re`（红）：实面/X 复面共享底边（`v=0,w=0`），`u: 1 → 0`；
/// - `Y_re`（绿）：实面/Y 复面共享竖边（`u=1,w=0`），`v: 0 → 1`；
/// - `X_im`（黄）：X 复面左侧纵深边（`u=0,v=0`），`w: 0 → 1`；
/// - `Y_im`（蓝）：Y 复面顶部纵深边（`u=1,v=1`），`w: 0 → 1`。
pub const COMPLEX_AXIS_INDICATORS: [ComplexAxisIndicator; 4] = [
    ComplexAxisIndicator {
        name: "X_re",
        color: [165.0 / 255.0, 76.0 / 255.0, 64.0 / 255.0, 1.0],
        start: [1.0, 0.0, 0.0],
        end: [0.0, 0.0, 0.0],
    },
    ComplexAxisIndicator {
        name: "Y_re",
        color: [32.0 / 255.0, 127.0 / 255.0, 32.0 / 255.0, 1.0],
        start: [1.0, 0.0, 0.0],
        end: [1.0, 1.0, 0.0],
    },
    ComplexAxisIndicator {
        name: "X_im",
        color: [194.0 / 255.0, 160.0 / 255.0, 39.0 / 255.0, 1.0],
        start: [0.0, 0.0, 0.0],
        end: [0.0, 0.0, 1.0],
    },
    ComplexAxisIndicator {
        name: "Y_im",
        color: [41.0 / 255.0, 43.0 / 255.0, 175.0 / 255.0, 1.0],
        start: [1.0, 1.0, 0.0],
        end: [1.0, 1.0, 1.0],
    },
];

/// 坐标轴对应的指示色（用于三面坐标轴名称标注）。
#[inline]
pub const fn axis_indicator_color(axis: usize) -> [f32; 4] {
    let c = match axis {
        AXIS_X_RE => COMPLEX_AXIS_INDICATORS[0].color,
        AXIS_Y_RE => COMPLEX_AXIS_INDICATORS[1].color,
        AXIS_X_IM => COMPLEX_AXIS_INDICATORS[2].color,
        _ => COMPLEX_AXIS_INDICATORS[3].color,
    };
    c
}

/// 复仿射点 `(X, Y) = (x_re + i·x_im, y_re + i·y_im)`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComplexAffine {
    pub x_re: f64,
    pub x_im: f64,
    pub y_re: f64,
    pub y_im: f64,
}

impl ComplexAffine {
    /// 由齐次点构造复仿射点：`X = x/z`, `Y = y/z`；`z = 0`、零对象或非有限值返回 `None`。
    pub fn from_dot(dot: &Dot) -> Option<Self> {
        if dot.is_zero() || !dot.is_finite() {
            return None;
        }
        let (ax, ay) = dot.to_affine()?;
        if !ax.is_finite() || !ay.is_finite() {
            return None;
        }
        let scale = 1.0 + ax.abs().max(ay.abs());
        let eps = 1e-12 * scale;
        let xi = if ax.im.abs() <= eps { 0.0 } else { ax.im };
        let yi = if ay.im.abs() <= eps { 0.0 } else { ay.im };
        Some(Self {
            x_re: ax.re,
            x_im: xi,
            y_re: ay.re,
            y_im: yi,
        })
    }

    /// 是否射影实点（两个虚部在容差内为零）。实点只绘制在实面。
    #[inline]
    pub fn is_real(self) -> bool {
        self.x_im == 0.0 && self.y_im == 0.0
    }

    /// 四个实分量 `[X_re, Y_re, X_im, Y_im]`。
    #[inline]
    pub fn components(self) -> [f64; 4] {
        [self.x_re, self.y_re, self.x_im, self.y_im]
    }
}

/// 从任意实数构造复数（测试/辅助）。
#[allow(dead_code)]
pub(crate) fn complex_from_f64s(re: f64, im: f64) -> Complex {
    Complex::new(re, im)
}

/// 复仿射三面视图相机（纯数据；可序列化到 `ViewData`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComplexCamera {
    /// 四个轴的视图中心 `[X_re, Y_re, X_im, Y_im]`。
    pub center: [f64; 4],
    /// 四个轴的半宽；每面把 `[center-half, center+half]` 映射到 `[0, 1]`。
    pub half: [f64; 4],
    /// 正方体局部坐标（居中后）到相机屏幕坐标的正交旋转矩阵：
    /// 第 0 行 = 屏幕右方向，第 1 行 = 屏幕上方向，第 2 行由叉积确定（远离观察者）。
    pub rot: [[f64; 3]; 3],
    /// 是否为 `complex_infinite_a`：墙角顶点 `C=(1,0,0)` 为旋转中心，
    /// 三面向 `-u, +v, +w` 方向无限延伸并渐隐。
    pub infinite_a: bool,
}

impl Default for ComplexCamera {
    fn default() -> Self {
        Self {
            center: [0.0; 4],
            half: [COMPLEX_DEFAULT_HALF; 4],
            rot: default_complex_rotation(),
            infinite_a: false,
        }
    }
}

impl ComplexCamera {
    /// 构造并规范化（半宽为正、旋转正交归一）。
    pub fn sanitized(mut self) -> Self {
        for i in 0..4 {
            if !self.center[i].is_finite() {
                self.center[i] = 0.0;
            }
            if !self.half[i].is_finite() || self.half[i] <= 0.0 {
                self.half[i] = COMPLEX_DEFAULT_HALF;
            }
            self.half[i] = self.half[i].clamp(1e-6, 1e6);
        }
        self.orthonormalize();
        self
    }

    /// 把旋转矩阵重新正交归一；失败时回退到默认视角。
    pub fn orthonormalize(&mut self) {
        if normalize_rotation(&mut self.rot).is_err() {
            self.rot = default_complex_rotation();
        }
    }

    /// 默认视角复位（保留四轴范围）。
    pub fn reset_orientation(&mut self) {
        self.rot = default_complex_rotation();
    }

    /// 正交投影在 NDC 两轴上的比例（有限版；只依赖宽高比）。
    #[inline]
    pub fn ndc_scale(aspect: f64) -> [f64; 2] {
        Self::ndc_scale_for(false, aspect)
    }

    #[inline]
    fn ndc_scale_for(_infinite_a: bool, aspect: f64) -> [f64; 2] {
        let a = aspect.max(1e-6);
        // 两种复仿射视图都以正方体为中心取景，保持相同正方体框架尺寸。
        let k = COMPLEX_FIT / (3.0_f64.sqrt() * 0.5);
        if a >= 1.0 { [k / a, k] } else { [k, k * a] }
    }

    /// 旋转/投影中心：两种复仿射视图均为正方体体心。
    #[inline]
    pub fn pivot(&self) -> [f64; 3] {
        [0.5, 0.5, 0.5]
    }

    /// 正方体局部坐标（`[0,1]^3`）→ NDC。
    #[inline]
    pub fn local_to_ndc(&self, local: [f64; 3], aspect: f64) -> [f64; 2] {
        let p = self.pivot();
        let q = [local[0] - p[0], local[1] - p[1], local[2] - p[2]];
        let [sx, sy] = Self::ndc_scale_for(self.infinite_a, aspect);
        [dot3(self.rot[0], q) * sx, dot3(self.rot[1], q) * sy]
    }

    /// 正方体局部坐标 → 逻辑点屏幕位置（左上原点，用于标签等）。
    #[inline]
    pub fn local_to_pt(&self, local: [f64; 3], aspect: f64, viewport_pt: [f32; 2]) -> [f64; 2] {
        let ndc = self.local_to_ndc(local, aspect);
        [
            (ndc[0] * 0.5 + 0.5) * f64::from(viewport_pt[0]),
            (0.5 - ndc[1] * 0.5) * f64::from(viewport_pt[1]),
        ]
    }

    /// 世界坐标值 → 纵轴归一化参数（不检查范围，调用方自行裁剪）。
    #[inline]
    pub fn axis_to_norm(&self, axis: usize, value: f64) -> f64 {
        let lo = self.center[axis] - self.half[axis];
        (value - lo) / (2.0 * self.half[axis])
    }

    /// 归一化参数 → 世界坐标值。
    #[inline]
    pub fn axis_from_norm(&self, axis: usize, t: f64) -> f64 {
        self.center[axis] + (2.0 * t - 1.0) * self.half[axis]
    }

    /// 面参数 `(a, b)` → 局部三维坐标。
    #[inline]
    pub fn face_local(face: ComplexFace, a: f64, b: f64) -> [f64; 3] {
        match face {
            ComplexFace::Real => [a, b, 0.0],
            ComplexFace::X => [a, 0.0, b],
            ComplexFace::Y => [1.0, a, b],
        }
    }

    /// 面参数 `(a, b)` → 该面代表的两个世界坐标值 `(va, vb)`。
    #[inline]
    pub fn face_param_to_world(&self, face: ComplexFace, a: f64, b: f64) -> [f64; 2] {
        let (ia, ib) = face.axes();
        [self.axis_from_norm(ia, a), self.axis_from_norm(ib, b)]
    }

    /// 该面两个世界坐标值 → 面参数 `(a, b)`（不检查范围）。
    #[inline]
    pub fn face_world_to_param(&self, face: ComplexFace, va: f64, vb: f64) -> [f64; 2] {
        let (ia, ib) = face.axes();
        [self.axis_to_norm(ia, va), self.axis_to_norm(ib, vb)]
    }

    /// 面参数范围 `([a_min,a_max], [b_min,b_max])`：
    /// 有限版为 `[0,1]^2`；无限 A 版为带最大世界距离截断的象限区域。
    #[inline]
    pub fn face_param_bounds(&self, face: ComplexFace) -> ([f64; 2], [f64; 2]) {
        if !self.infinite_a {
            return ([0.0, 1.0], [0.0, 1.0]);
        }
        let e = COMPLEX_INFINITE_MAX_EXT;
        match face {
            ComplexFace::Real => ([-e, 1.0], [0.0, 1.0 + e]),
            ComplexFace::X => ([-e, 1.0], [0.0, 1.0 + e]),
            ComplexFace::Y => ([0.0, 1.0 + e], [0.0, 1.0 + e]),
        }
    }

    /// 面参数对应的世界坐标范围 `([va_min,va_max], [vb_min,vb_max])`。
    #[inline]
    pub fn face_world_bounds(&self, face: ComplexFace) -> ([f64; 2], [f64; 2]) {
        let (ra, rb) = self.face_param_bounds(face);
        let (ia, ib) = face.axes();
        (
            [
                self.axis_from_norm(ia, ra[0]),
                self.axis_from_norm(ia, ra[1]),
            ],
            [
                self.axis_from_norm(ib, rb[0]),
                self.axis_from_norm(ib, rb[1]),
            ],
        )
    }

    /// 当前视口可见区域与面最大域的交集（面参数范围，用于裁剪网格/轴线生成）。
    pub fn face_visible_param_bounds(
        &self,
        face: ComplexFace,
        aspect: f64,
    ) -> ([f64; 2], [f64; 2]) {
        let (ra, rb) = self.face_param_bounds(face);
        if !self.infinite_a {
            return (ra, rb);
        }
        let mut min_a = f64::INFINITY;
        let mut max_a = f64::NEG_INFINITY;
        let mut min_b = f64::INFINITY;
        let mut max_b = f64::NEG_INFINITY;
        for &(x, y) in &[(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let Some([a, b]) = self.ndc_to_face_param(face, [x, y], aspect) else {
                // 面近乎侧对镜头（投影退化）：回退到最大世界域。
                return (ra, rb);
            };
            if !a.is_finite() || !b.is_finite() {
                return (ra, rb);
            }
            min_a = min_a.min(a);
            max_a = max_a.max(a);
            min_b = min_b.min(b);
            max_b = max_b.max(b);
        }
        let a0 = min_a.max(ra[0]);
        let a1 = max_a.min(ra[1]);
        let b0 = min_b.max(rb[0]);
        let b1 = max_b.min(rb[1]);
        if a0 >= a1 || b0 >= b1 {
            return ([0.0, 0.0], [0.0, 0.0]);
        }
        ([a0, a1], [b0, b1])
    }

    /// 画布边缘渐隐系数（无限 A 版）：接近画布四边时平滑淡出。
    #[inline]
    fn edge_fade(ndc: [f64; 2]) -> f32 {
        let m = ndc[0].abs().max(ndc[1].abs());
        let t = ((m - COMPLEX_INFINITE_EDGE_FADE_START)
            / (COMPLEX_INFINITE_EDGE_FADE_END - COMPLEX_INFINITE_EDGE_FADE_START))
            .clamp(0.0, 1.0);
        let s = t * t * (3.0 - 2.0 * t);
        (1.0 - s) as f32
    }

    /// 面参数处的渐隐系数 `[0,1]`；有限版在 `[0,1]^2` 内为 1。
    /// 无限 A 版同时叠加：
    /// - 画布边缘渐隐（根据当前视角/宽高比计算，接近画布边缘开始）；
    /// - 世界最远距离上限渐隐（限制侧视等可看很远的视角）。
    #[inline]
    pub fn face_local_fade(&self, face: ComplexFace, a: f64, b: f64, aspect: f64) -> f32 {
        if !a.is_finite() || !b.is_finite() {
            return 0.0;
        }
        if !self.infinite_a {
            return if in_unit(a) && in_unit(b) { 1.0 } else { 0.0 };
        }
        let (ra, rb) = self.face_param_bounds(face);
        if a < ra[0] || a > ra[1] || b < rb[0] || b > rb[1] {
            return 0.0;
        }
        let ext_a = match face {
            ComplexFace::Real | ComplexFace::X => (-a).max(0.0),
            ComplexFace::Y => (a - 1.0).max(0.0),
        };
        let ext_b = (b - 1.0).max(0.0);
        let world_ext = ext_a.max(ext_b);
        let world_start = COMPLEX_INFINITE_MAX_EXT * 0.75;
        let wt = ((world_ext - world_start) / (COMPLEX_INFINITE_MAX_EXT - world_start).max(1e-9))
            .clamp(0.0, 1.0);
        let ws = wt * wt * (3.0 - 2.0 * wt);
        let world_fade = 1.0 - ws;
        if world_fade <= 0.0 {
            return 0.0;
        }
        let ndc = self.local_to_ndc(Self::face_local(face, a, b), aspect);
        let edge = Self::edge_fade(ndc);
        if edge <= 0.0 {
            return 0.0;
        }
        ((world_fade as f32) * edge).clamp(0.0, 1.0)
    }

    /// 面参数是否在可见域内（含渐隐域，alpha > 0）。
    #[inline]
    pub fn face_param_visible(&self, face: ComplexFace, a: f64, b: f64, aspect: f64) -> bool {
        self.face_local_fade(face, a, b, aspect) > 1e-4
    }

    /// 面参数 → `(NDC, fade)`；不可见或非有限返回 `None`。
    #[inline]
    pub fn face_local_projection_info(
        &self,
        face: ComplexFace,
        a: f64,
        b: f64,
        aspect: f64,
    ) -> Option<([f64; 2], f32)> {
        let fade = self.face_local_fade(face, a, b, aspect);
        if fade <= 1e-4 {
            return None;
        }
        let ndc = self.local_to_ndc(Self::face_local(face, a, b), aspect);
        (ndc[0].is_finite() && ndc[1].is_finite()).then_some((ndc, fade))
    }

    /// 复点三个面的 `(NDC, fade)` 投影（顺序 `[Real, X, Y]`）；
    /// 只有落在可见域（含渐隐域）才返回。
    pub fn project_point_info(
        &self,
        p: ComplexAffine,
        aspect: f64,
    ) -> [Option<([f64; 2], f32)>; 3] {
        let mut out = [None; 3];
        if p.x_re.is_finite() && p.x_im.is_finite() && p.y_re.is_finite() && p.y_im.is_finite() {
            let u = self.axis_to_norm(AXIS_X_RE, p.x_re);
            let v = self.axis_to_norm(AXIS_Y_RE, p.y_re);
            let wxi = self.axis_to_norm(AXIS_X_IM, p.x_im);
            let wyi = self.axis_to_norm(AXIS_Y_IM, p.y_im);
            out[0] = self.face_local_projection_info(ComplexFace::Real, u, v, aspect);
            out[1] = self.face_local_projection_info(ComplexFace::X, u, wxi, aspect);
            out[2] = self.face_local_projection_info(ComplexFace::Y, v, wyi, aspect);
        }
        out
    }

    /// 复点三个面的 NDC 投影；不可见（含渐隐域外）返回 `None`。
    pub fn project_point(&self, p: ComplexAffine, aspect: f64) -> [Option<[f64; 2]>; 3] {
        let info = self.project_point_info(p, aspect);
        [
            info[0].map(|v| v.0),
            info[1].map(|v| v.0),
            info[2].map(|v| v.0),
        ]
    }

    /// 世界仿射点（实点）在实面上的 `(NDC, fade)`；不检查可见域。
    #[inline]
    pub fn real_world_projection_info(
        &self,
        x: f64,
        y: f64,
        aspect: f64,
    ) -> Option<([f64; 2], f32)> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let a = self.axis_to_norm(AXIS_X_RE, x);
        let b = self.axis_to_norm(AXIS_Y_RE, y);
        self.face_local_projection_info(ComplexFace::Real, a, b, aspect)
    }

    /// 世界仿射点（实点）在实面上的 NDC；不要求落在可见域内。
    #[inline]
    pub fn real_world_to_ndc(&self, x: f64, y: f64, aspect: f64) -> Option<[f64; 2]> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let a = self.axis_to_norm(AXIS_X_RE, x);
        let b = self.axis_to_norm(AXIS_Y_RE, y);
        Some(self.local_to_ndc(Self::face_local(ComplexFace::Real, a, b), aspect))
    }

    /// NDC → 面参数（不检查是否在面内）。
    pub fn ndc_to_face_param(
        &self,
        face: ComplexFace,
        ndc: [f64; 2],
        aspect: f64,
    ) -> Option<[f64; 2]> {
        let p0 = self.local_to_ndc(Self::face_local(face, 0.0, 0.0), aspect);
        let pa = self.local_to_ndc(Self::face_local(face, 1.0, 0.0), aspect);
        let pb = self.local_to_ndc(Self::face_local(face, 0.0, 1.0), aspect);
        let va = [pa[0] - p0[0], pa[1] - p0[1]];
        let vb = [pb[0] - p0[0], pb[1] - p0[1]];
        let det = va[0] * vb[1] - va[1] * vb[0];
        if !det.is_finite() || det.abs() < 1e-15 {
            return None;
        }
        let q = [ndc[0] - p0[0], ndc[1] - p0[1]];
        let a = (q[0] * vb[1] - q[1] * vb[0]) / det;
        let b = (va[0] * q[1] - va[1] * q[0]) / det;
        (a.is_finite() && b.is_finite()).then_some([a, b])
    }

    /// NDC 位移 → 面参数位移（线性部分，不依赖起点）。
    pub fn ndc_delta_to_face_param(
        &self,
        face: ComplexFace,
        delta_ndc: [f64; 2],
        aspect: f64,
    ) -> Option<[f64; 2]> {
        // 用起点为 0 的线性映射求逆（与绝对映射只差平移）。
        let p0 = self.local_to_ndc(Self::face_local(face, 0.0, 0.0), aspect);
        let pa = self.local_to_ndc(Self::face_local(face, 1.0, 0.0), aspect);
        let pb = self.local_to_ndc(Self::face_local(face, 0.0, 1.0), aspect);
        let va = [pa[0] - p0[0], pa[1] - p0[1]];
        let vb = [pb[0] - p0[0], pb[1] - p0[1]];
        let det = va[0] * vb[1] - va[1] * vb[0];
        if !det.is_finite() || det.abs() < 1e-15 {
            return None;
        }
        let a = (delta_ndc[0] * vb[1] - delta_ndc[1] * vb[0]) / det;
        let b = (va[0] * delta_ndc[1] - va[1] * delta_ndc[0]) / det;
        (a.is_finite() && b.is_finite()).then_some([a, b])
    }

    /// 面参数是否在 `[0,1]^2` 内（含极小的数值容差）。
    #[inline]
    pub fn face_param_in_range(param: [f64; 2]) -> bool {
        const EPS: f64 = 1e-5;
        param[0] >= -EPS && param[0] <= 1.0 + EPS && param[1] >= -EPS && param[1] <= 1.0 + EPS
    }

    /// 指针 NDC 命中的最近面（根据面内三维深度取遮挡关系）；不在任何可见面内返回 `None`。
    /// 无限 A 版命中延伸墙面的可见渐隐区域。
    pub fn face_at_ndc(&self, ndc: [f64; 2], aspect: f64) -> Option<(ComplexFace, [f64; 2])> {
        let mut best: Option<(f64, ComplexFace, [f64; 2])> = None;
        for face in ComplexFace::ALL {
            let Some(param) = self.ndc_to_face_param(face, ndc, aspect) else {
                continue;
            };
            if self.face_local_fade(face, param[0], param[1], aspect) <= 1e-4 {
                continue;
            }
            let local = Self::face_local(face, param[0], param[1]);
            let p = self.pivot();
            let q = [local[0] - p[0], local[1] - p[1], local[2] - p[2]];
            // rot[2] 指向远离观察者方向；值越小越靠近观察者。
            let depth = dot3(self.rot[2], q);
            if best.is_none_or(|(bd, _, _)| depth < bd) {
                best = Some((depth, face, param));
            }
        }
        best.map(|(_, face, param)| (face, param))
    }

    /// 指针 NDC 命中的正方体单位面 `[0,1]^2`（用于框内拖拽平移）。
    pub fn face_at_ndc_unit(&self, ndc: [f64; 2], aspect: f64) -> Option<(ComplexFace, [f64; 2])> {
        let mut best: Option<(f64, ComplexFace, [f64; 2])> = None;
        for face in ComplexFace::ALL {
            let Some(param) = self.ndc_to_face_param(face, ndc, aspect) else {
                continue;
            };
            if !Self::face_param_in_range(param) {
                continue;
            }
            let local = Self::face_local(face, param[0].clamp(0.0, 1.0), param[1].clamp(0.0, 1.0));
            let p = self.pivot();
            let q = [local[0] - p[0], local[1] - p[1], local[2] - p[2]];
            let depth = dot3(self.rot[2], q);
            if best.is_none_or(|(bd, _, _)| depth < bd) {
                best = Some((depth, face, param));
            }
        }
        best.map(|(_, face, param)| (face, param))
    }

    /// 指针是否落在正方体投影轮廓内（8 个顶点投影的凸包）。
    pub fn inside_silhouette(&self, ndc: [f64; 2], aspect: f64) -> bool {
        let mut pts = Vec::with_capacity(8);
        for &u in &[0.0, 1.0] {
            for &v in &[0.0, 1.0] {
                for &w in &[0.0, 1.0] {
                    pts.push(self.local_to_ndc([u, v, w], aspect));
                }
            }
        }
        let hull = convex_hull(pts);
        point_in_convex_polygon(ndc, &hull)
    }

    /// 屏幕中心拖动旋转正方体（NDC 增量，遵循“拖动方向带着框架走”）。
    pub fn orbit_by_ndc_delta(&mut self, dx_ndc: f64, dy_ndc: f64) {
        if !dx_ndc.is_finite() || !dy_ndc.is_finite() {
            return;
        }
        const SENSITIVITY: f64 = 2.4;
        // 无限 A 版按“拖动方向带着框架走”的相反方向反转上下左右；
        // 有限复仿射视图保持原有方向不变。
        let (yaw, pitch) = if self.infinite_a {
            (dx_ndc * SENSITIVITY, -dy_ndc * SENSITIVITY)
        } else {
            (-dx_ndc * SENSITIVITY, dy_ndc * SENSITIVITY)
        };
        let (sy, cy) = yaw.sin_cos();
        let (sx, cx) = pitch.sin_cos();
        // 相机坐标系绕屏幕 y（水平拖动），再绕屏幕 x（垂直拖动）。
        let my = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
        let mx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
        let m = mat3_mul(mx, my);
        self.rot = mat3_mul(m, self.rot);
        self.orthonormalize();
    }

    /// 拖动面进行平移：实面沿 X_re/Y_re 二维平移；虚面只沿自己的虚轴平移。
    pub fn pan_face(&mut self, face: ComplexFace, dx_ndc: f64, dy_ndc: f64, aspect: f64) {
        if !dx_ndc.is_finite() || !dy_ndc.is_finite() {
            return;
        }
        let Some([da, db]) = self.ndc_delta_to_face_param(face, [dx_ndc, dy_ndc], aspect) else {
            return;
        };
        match face {
            ComplexFace::Real => {
                self.center[AXIS_X_RE] -= da * 2.0 * self.half[AXIS_X_RE];
                self.center[AXIS_Y_RE] -= db * 2.0 * self.half[AXIS_Y_RE];
            }
            ComplexFace::X => {
                self.center[AXIS_X_IM] -= db * 2.0 * self.half[AXIS_X_IM];
            }
            ComplexFace::Y => {
                self.center[AXIS_Y_IM] -= db * 2.0 * self.half[AXIS_Y_IM];
            }
        }
    }

    /// 滚轮缩放某个面：实面围绕光标缩放 X_re/Y_re（与平面视图一致）；
    /// 虚面只缩放该虚轴，并以光标所在虚分量值为中心。
    pub fn zoom_face(&mut self, face: ComplexFace, factor: f64, focus_ndc: [f64; 2], aspect: f64) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let Some([a, b]) = self.ndc_to_face_param(face, focus_ndc, aspect) else {
            return;
        };
        match face {
            ComplexFace::Real => {
                let wx = self.axis_from_norm(AXIS_X_RE, a);
                let wy = self.axis_from_norm(AXIS_Y_RE, b);
                let old0 = self.half[AXIS_X_RE];
                let new0 = (old0 / factor).clamp(1e-6, 1e6);
                let ratio = new0 / old0;
                self.half[AXIS_X_RE] = new0;
                self.half[AXIS_Y_RE] = (self.half[AXIS_Y_RE] * ratio).clamp(1e-6, 1e6);
                self.center[AXIS_X_RE] = wx + (self.center[AXIS_X_RE] - wx) * ratio;
                self.center[AXIS_Y_RE] = wy + (self.center[AXIS_Y_RE] - wy) * ratio;
            }
            ComplexFace::X => {
                let wi = self.axis_from_norm(AXIS_X_IM, b);
                let old = self.half[AXIS_X_IM];
                let new = (old / factor).clamp(1e-6, 1e6);
                let ratio = new / old;
                self.half[AXIS_X_IM] = new;
                self.center[AXIS_X_IM] = wi + (self.center[AXIS_X_IM] - wi) * ratio;
            }
            ComplexFace::Y => {
                let wi = self.axis_from_norm(AXIS_Y_IM, b);
                let old = self.half[AXIS_Y_IM];
                let new = (old / factor).clamp(1e-6, 1e6);
                let ratio = new / old;
                self.half[AXIS_Y_IM] = new;
                self.center[AXIS_Y_IM] = wi + (self.center[AXIS_Y_IM] - wi) * ratio;
            }
        }
    }

    /// 四个轴各自的次网格步长（每面约 12 格）。
    pub fn minor_grid_steps(&self) -> [f64; 4] {
        let mut out = [1.0; 4];
        for i in 0..4 {
            out[i] = nice_step(2.0 * self.half[i] / 12.0).max(1e-9);
        }
        out
    }

    /// 写回视图纯数据（经 `ViewData::apply_projection` 使用）。
    #[inline]
    pub fn to_fields(&self) -> ([f64; 4], [f64; 4], [[f64; 3]; 3]) {
        (self.center, self.half, self.rot)
    }
}

/// 默认视角：从右前下方观察三个相邻面，使实面接近正对、纵深朝右下。
pub fn default_complex_rotation() -> [[f64; 3]; 3] {
    // 指向观察者的方向（局部坐标）：+u（右）、-v（下）、-w（前）。
    let d = normalize3([0.40, -0.32, -0.86]).unwrap_or([0.0, 0.0, -1.0]);
    let v = [0.0, 1.0, 0.0];
    let s = normalize3(sub3(v, scale3(d, dot3(v, d)))).unwrap_or([0.0, 1.0, 0.0]);
    let mut r = normalize3(cross3(s, d)).unwrap_or([1.0, 0.0, 0.0]);
    if dot3(r, [1.0, 0.0, 0.0]) < 0.0 {
        r = scale3(r, -1.0);
    }
    let t = normalize3(cross3(r, s)).unwrap_or([0.0, 0.0, 1.0]);
    [r, s, t]
}

/// 正交归一化 3x3 旋转矩阵（按行 Gram-Schmidt，并令第 3 行为前两行叉积）。
pub fn normalize_rotation(rot: &mut [[f64; 3]; 3]) -> Result<(), ()> {
    let r = normalize3(rot[0]).ok_or(())?;
    let s_raw = sub3(rot[1], scale3(r, dot3(rot[1], r)));
    let s = normalize3(s_raw).ok_or(())?;
    let t = normalize3(cross3(r, s)).ok_or(())?;
    *rot = [r, s, t];
    Ok(())
}

#[inline]
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn scale3(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize3(a: [f64; 3]) -> Option<[f64; 3]> {
    let l2 = dot3(a, a);
    if !l2.is_finite() || l2 <= 1e-24 {
        return None;
    }
    let inv = 1.0 / l2.sqrt();
    Some(scale3(a, inv))
}

fn mat3_mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    out
}

fn convex_hull(mut pts: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    if pts.len() < 3 {
        return pts;
    }
    pts.sort_by(|a, b| {
        a[0].partial_cmp(&b[0])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a[1].partial_cmp(&b[1]).unwrap_or(std::cmp::Ordering::Equal))
    });
    pts.dedup();
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| -> f64 {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut lower: Vec<[f64; 2]> = Vec::new();
    for p in pts.iter().copied() {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 1e-12
        {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<[f64; 2]> = Vec::new();
    for p in pts.iter().copied().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 1e-12
        {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn point_in_convex_polygon(p: [f64; 2], poly: &[[f64; 2]]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut sign = 0.0_f64;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let cr = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        if cr.abs() < 1e-12 {
            continue;
        }
        if sign == 0.0 {
            sign = cr.signum();
        } else if cr.signum() != sign {
            return false;
        }
    }
    true
}

/// 判断局部 x,y 是否在 `[0,1]` 内（用于面裁剪）。
#[inline]
pub fn in_unit(v: f64) -> bool {
    (-1e-9..=1.0 + 1e-9).contains(&v)
}

/// 把世界坐标段 `(x0,y0)-(x1,y1)` 裁剪到实面矩形；返回参数区间 `[t0,t1]`。
pub fn clip_segment_to_rect(
    p0: [f64; 2],
    p1: [f64; 2],
    min: [f64; 2],
    max: [f64; 2],
) -> Option<(f64, f64)> {
    let dx = p1[0] - p0[0];
    let dy = p1[1] - p0[1];
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    let checks = [
        (-dx, p0[0] - min[0]),
        (dx, max[0] - p0[0]),
        (-dy, p0[1] - min[1]),
        (dy, max[1] - p0[1]),
    ];
    for (p, q) in checks {
        if p.abs() < 1e-18 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    (t0 <= t1).then_some((t0, t1))
}

/// 线段的无限直线裁剪到矩形：与 `clip_segment_to_rect` 同义但输入为两点。
pub fn clip_line_to_rect(
    p0: [f64; 2],
    p1: [f64; 2],
    min: [f64; 2],
    max: [f64; 2],
) -> Option<([f64; 2], [f64; 2])> {
    let (t0, t1) = clip_segment_to_rect(p0, p1, min, max)?;
    let lerp = |t: f64| [p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t];
    Some((lerp(t0), lerp(t1)))
}

/// 复点在某面投影的辅助：局部点是否在面内。
pub fn face_local_in_unit(local: [f64; 3], face: ComplexFace) -> bool {
    match face {
        ComplexFace::Real => in_unit(local[0]) && in_unit(local[1]),
        ComplexFace::X => in_unit(local[0]) && in_unit(local[2]),
        ComplexFace::Y => in_unit(local[1]) && in_unit(local[2]),
    }
}

// 消除未使用警告：`add3`/`complex_from_f64s` 保留给测试与后续扩展。
#[allow(dead_code)]
fn _keep_helpers(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    add3(a, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pakoo_forest::geo::Dot;

    #[test]
    fn default_rotation_is_orthonormal_and_three_faces_visible() {
        for ind in &COMPLEX_AXIS_INDICATORS {
            let d = [
                ind.end[0] - ind.start[0],
                ind.end[1] - ind.start[1],
                ind.end[2] - ind.start[2],
            ];
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            assert!(
                (len - 1.0).abs() < 1e-9,
                "{} 指示轴长度应为 1 棱: {len}",
                ind.name
            );
        }
        let mut rot = default_complex_rotation();
        assert!(normalize_rotation(&mut rot).is_ok());
        for i in 0..3 {
            for j in 0..3 {
                let expect = if i == j { 1.0 } else { 0.0 };
                let v: f64 = (0..3).map(|k| rot[i][k] * rot[j][k]).sum();
                assert!((v - expect).abs() < 1e-9, "R R^T [{i},{j}] = {v}");
            }
        }
        let cam = ComplexCamera::default();
        let aspect = 4.0 / 3.0;
        // 实面在两轴上的屏幕投影应形成非退化平行四边形。
        let p0 = cam.local_to_ndc([0.0, 0.0, 0.0], aspect);
        let pu = cam.local_to_ndc([1.0, 0.0, 0.0], aspect);
        let pv = cam.local_to_ndc([0.0, 1.0, 0.0], aspect);
        let pw = cam.local_to_ndc([0.0, 0.0, 1.0], aspect);
        assert!((pu[0] - p0[0]).abs() > 0.1, "X_re 应向右投影");
        assert!((pv[1] - p0[1]).abs() > 0.1, "Y_re 应向上投影");
        assert!((pw[0] - p0[0]).abs() > 0.05, "纵深应可见");
    }

    #[test]
    fn complex_affine_division_and_real_classification() {
        let real = Dot::from_affine_f64(2.0, -3.0);
        let p = ComplexAffine::from_dot(&real).unwrap();
        assert!(p.is_real());
        assert_eq!(p.components()[0], 2.0);
        assert_eq!(p.components()[1], -3.0);

        // (x:y:z) = (1+i : 2-i : 1) → X = 1+i, Y = 2-i
        let c = Dot::new(
            Complex::new(1.0, 1.0),
            Complex::new(2.0, -1.0),
            Complex::ONE,
        );
        let p = ComplexAffine::from_dot(&c).unwrap();
        assert!(!p.is_real());
        assert_eq!((p.x_re, p.x_im, p.y_re, p.y_im), (1.0, 1.0, 2.0, -1.0));

        // z=0 不绘制
        assert!(ComplexAffine::from_dot(&Dot::I).is_none());
    }

    #[test]
    fn projections_share_real_axes_and_guides_stay_in_faces() {
        let cam = ComplexCamera::default();
        let aspect = 4.0 / 3.0;
        let p = ComplexAffine {
            x_re: 1.0,
            x_im: 2.0,
            y_re: -1.5,
            y_im: 0.75,
        };
        let proj = cam.project_point(p, aspect);
        assert!(proj.iter().all(|v| v.is_some()));
        let real_local = {
            let a = cam.axis_to_norm(AXIS_X_RE, p.x_re);
            let b = cam.axis_to_norm(AXIS_Y_RE, p.y_re);
            ComplexCamera::face_local(ComplexFace::Real, a, b)
        };
        let x_local = {
            let a = cam.axis_to_norm(AXIS_X_RE, p.x_re);
            let b = cam.axis_to_norm(AXIS_X_IM, p.x_im);
            ComplexCamera::face_local(ComplexFace::X, a, b)
        };
        let y_local = {
            let a = cam.axis_to_norm(AXIS_Y_RE, p.y_re);
            let b = cam.axis_to_norm(AXIS_Y_IM, p.y_im);
            ComplexCamera::face_local(ComplexFace::Y, a, b)
        };
        assert_eq!(real_local[0], x_local[0], "X_re 共享轴对齐");
        assert_eq!(real_local[1], y_local[1], "Y_re 共享轴对齐");
        assert_eq!(x_local[2], cam.axis_to_norm(AXIS_X_IM, p.x_im));
        assert_eq!(y_local[2], cam.axis_to_norm(AXIS_Y_IM, p.y_im));

        // 指针反算回同一面参数
        let [a, b] = cam
            .ndc_to_face_param(ComplexFace::Real, proj[0].unwrap(), aspect)
            .unwrap();
        assert!((a - cam.axis_to_norm(AXIS_X_RE, p.x_re)).abs() < 1e-9);
        assert!((b - cam.axis_to_norm(AXIS_Y_RE, p.y_re)).abs() < 1e-9);

        // 实面缩放/平移会同步到共享轴；虚面缩放只改自己的虚轴。
        let mut c2 = cam;
        let before = c2.center;
        c2.pan_face(ComplexFace::Real, 0.1, 0.05, aspect);
        assert_ne!(c2.center[AXIS_X_RE], before[AXIS_X_RE]);
        assert_ne!(c2.center[AXIS_Y_RE], before[AXIS_Y_RE]);
        assert_eq!(c2.center[AXIS_X_IM], before[AXIS_X_IM]);
        assert_eq!(c2.center[AXIS_Y_IM], before[AXIS_Y_IM]);

        let mut c3 = cam;
        c3.pan_face(ComplexFace::X, 0.2, 0.1, aspect);
        assert_eq!(c3.center[AXIS_X_RE], cam.center[AXIS_X_RE]);
        assert_ne!(c3.center[AXIS_X_IM], cam.center[AXIS_X_IM]);
        assert_eq!(c3.center[AXIS_Y_IM], cam.center[AXIS_Y_IM]);

        let mut c4 = cam;
        c4.zoom_face(ComplexFace::Y, 2.0, proj[2].unwrap(), aspect);
        assert_eq!(c4.half[AXIS_X_RE], cam.half[AXIS_X_RE]);
        assert_eq!(c4.half[AXIS_Y_RE], cam.half[AXIS_Y_RE]);
        assert_eq!(c4.half[AXIS_X_IM], cam.half[AXIS_X_IM]);
        assert!(c4.half[AXIS_Y_IM] < cam.half[AXIS_Y_IM]);
        // 光标所在虚分量保持不动
        let anchor = c4.axis_from_norm(AXIS_Y_IM, cam.axis_to_norm(AXIS_Y_IM, 0.75));
        let ndc_after = c4.project_point(
            ComplexAffine {
                x_re: p.x_re,
                x_im: p.x_im,
                y_re: p.y_re,
                y_im: anchor,
            },
            aspect,
        )[2]
        .unwrap();
        assert!((ndc_after[0] - proj[2].unwrap()[0]).abs() < 1e-6);
        assert!((ndc_after[1] - proj[2].unwrap()[1]).abs() < 1e-6);
    }

    #[test]
    fn face_hit_and_click_outside_rotation() {
        let cam = ComplexCamera::default();
        let aspect = 4.0 / 3.0;
        let center_ndc = cam.local_to_ndc([0.5, 0.5, 0.0], aspect);
        assert_eq!(
            cam.face_at_ndc(center_ndc, aspect).map(|v| v.0),
            Some(ComplexFace::Real)
        );
        assert!(cam.inside_silhouette(center_ndc, aspect));

        // 轮廓外
        let far = [0.99, 0.99];
        assert!(!cam.inside_silhouette(far, aspect));

        let mut rotated = cam;
        rotated.orbit_by_ndc_delta(0.1, 0.05);
        assert_ne!(rotated.rot, cam.rot);
        let mut check = rotated.rot;
        assert!(normalize_rotation(&mut check).is_ok());
    }

    #[test]
    fn infinite_a_pivot_domain_and_fade() {
        let cam = ComplexCamera {
            infinite_a: true,
            ..ComplexCamera::default()
        };
        let aspect = 4.0 / 3.0;
        // 旋转/投影中心为正方体体心。
        let c = cam.local_to_ndc([0.5, 0.5, 0.5], aspect);
        assert!(c[0].abs() < 1e-12 && c[1].abs() < 1e-12, "体心应在屏幕中心");
        let mut rotated = cam;
        rotated.orbit_by_ndc_delta(0.3, -0.2);
        let cr = rotated.local_to_ndc([0.5, 0.5, 0.5], aspect);
        assert!(
            cr[0].abs() < 1e-9 && cr[1].abs() < 1e-9,
            "旋转后体心仍在中心"
        );

        // 三个面的最大世界范围。
        assert_eq!(
            cam.face_param_bounds(ComplexFace::Real),
            (
                [-COMPLEX_INFINITE_MAX_EXT, 1.0],
                [0.0, 1.0 + COMPLEX_INFINITE_MAX_EXT]
            )
        );
        assert_eq!(
            cam.face_param_bounds(ComplexFace::Y),
            (
                [0.0, 1.0 + COMPLEX_INFINITE_MAX_EXT],
                [0.0, 1.0 + COMPLEX_INFINITE_MAX_EXT]
            )
        );
        assert_eq!(
            cam.face_local_fade(ComplexFace::Real, 0.5, 0.5, aspect),
            1.0
        );
        // 接近画布边缘开始渐隐；世界最远上限处为 0。
        let near_edge = cam.face_local_fade(ComplexFace::Real, -0.5, 0.5, aspect);
        assert!(
            near_edge > 0.05 && near_edge < 0.99,
            "接近画布边缘应开始渐隐: {near_edge}"
        );
        assert_eq!(
            cam.face_local_fade(ComplexFace::Real, -COMPLEX_INFINITE_MAX_EXT, 0.5, aspect),
            0.0
        );

        // 延伸方向内的大坐标可见并渐隐；反方向不可见。
        let x_re = cam.axis_from_norm(AXIS_X_RE, -0.5);
        let y_re = cam.axis_from_norm(AXIS_Y_RE, 1.35);
        let far_left = ComplexAffine {
            x_re,
            x_im: 0.0,
            y_re: 0.0,
            y_im: 0.0,
        };
        let info = cam.project_point_info(far_left, aspect);
        assert!(info[0].is_some(), "实面 -X_re 延伸方向应可见");
        assert!(
            info[0].unwrap().1 > 0.0 && info[0].unwrap().1 < 1.0,
            "接近边缘应渐隐"
        );

        let far_up = ComplexAffine {
            x_re: 0.0,
            x_im: 0.0,
            y_re,
            y_im: 0.0,
        };
        let up_info = cam.project_point_info(far_up, aspect);
        assert!(up_info[0].is_some(), "实面 +Y_re 延伸方向应可见");
        // 实面不允许 +X_re（u>1）与 -Y_re（v<0）。
        let forbidden_x = ComplexAffine {
            x_re: cam.axis_from_norm(AXIS_X_RE, 2.0),
            x_im: 0.0,
            y_re: 0.0,
            y_im: 0.0,
        };
        assert!(cam.project_point_info(forbidden_x, aspect)[0].is_none());
        let forbidden_y = ComplexAffine {
            x_re: 0.0,
            x_im: 0.0,
            y_re: cam.axis_from_norm(AXIS_Y_RE, -2.0),
            y_im: 0.0,
        };
        assert!(cam.project_point_info(forbidden_y, aspect)[0].is_none());

        // 有限版仍保持 [0,1] 范围。
        let finite = ComplexCamera::default();
        assert!(finite.project_point_info(far_left, aspect)[0].is_none());
    }
}
