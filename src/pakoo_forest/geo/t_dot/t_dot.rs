// src/pakoo_forest/geo/t_dot/t_dot.rs
//! 汆点 `Tdot`：三个点的无序三元组，三角形的直接抽象。
//!
//! 存储上保留 `p, q, r` 的顺序，但几何语义与顺序无关：
//! [`Tdot::approx_eq`] 按三点集合比较；重心 / 外心 / 垂心 / 内心 / 外接圆
//! 都对三个顶点对称。
//!
//! 四心采用射影一阶构造，不做“失败分支”：
//! - 重心：齐次仿射组合（与 [`Dot::mid`] 同一套尺度无关公式）；
//! - 外心：两条中垂线的交点；
//! - 垂心：两条高线的交点；
//! - 内心：`(aA + bB + cC) / (a+b+c)`，`a=|BC|` 等；
//! - 外接圆：过 `A, B, C, I, J` 的二次曲线。

use crate::pakoo_forest::calc::Complex;
use crate::pakoo_forest::geo::{Conic, Dot, Line, TLine, Tcir};
use std::fmt;

/// 三个点的无序三元组。
#[derive(Clone, Copy, PartialEq)]
pub struct Tdot {
    p: Dot,
    q: Dot,
    r: Dot,
}

/// 三点射影近似相等（零对象单独判等）。
#[inline]
fn dot_proj_approx_eq(a: Dot, b: Dot, eps: f64) -> bool {
    if a.is_zero() || b.is_zero() {
        return a.is_zero() && b.is_zero();
    }
    let c = a.p.cross(b.p);
    c.norm() <= eps * (1.0 + a.norm() * b.norm())
}

/// 三个点的仿射组合 `(a·P + b·Q + c·R) / (a+b+c)`。
///
/// 用齐次 `z` 乘积消去代表元：结果与每个点各自的缩放无关。
/// 某个 `z == 0` 时自然落到无穷远；系数和为 0 时也为无穷远。
#[inline]
fn affine_combo(coeffs: [Complex; 3], pts: [Dot; 3]) -> Dot {
    let [a, b, c] = coeffs;
    let [p, q, r] = pts;
    let (zp, zq, zr) = (p.z(), q.z(), r.z());
    Dot::new(
        a * p.x() * zq * zr + b * q.x() * zp * zr + c * r.x() * zp * zq,
        a * p.y() * zq * zr + b * q.y() * zp * zr + c * r.y() * zp * zq,
        (a + b + c) * zp * zq * zr,
    )
}

impl Tdot {
    #[inline]
    pub const fn new(p_: Dot, q_: Dot, r_: Dot) -> Tdot {
        Tdot {
            p: p_,
            q: q_,
            r: r_,
        }
    }

    #[inline]
    pub const fn p(&self) -> Dot {
        self.p
    }

    #[inline]
    pub const fn q(&self) -> Dot {
        self.q
    }

    #[inline]
    pub const fn r(&self) -> Dot {
        self.r
    }

    /// 三个顶点（存储顺序）。
    #[inline]
    pub const fn dots(&self) -> [Dot; 3] {
        [self.p, self.q, self.r]
    }

    /// 三边：`PQ, QR, RP`。
    #[inline]
    pub fn sides(&self) -> TLine {
        TLine::new(
            self.p.join(self.q),
            self.q.join(self.r),
            self.r.join(self.p),
        )
    }

    /// 重心：`(P+Q+R)/3`。仿射概念，用齐次多项式实现。
    #[inline]
    #[must_use]
    pub fn centroid(&self) -> Dot {
        affine_combo(
            [Complex::ONE, Complex::ONE, Complex::ONE],
            [self.p, self.q, self.r],
        )
    }

    /// 外心：两条中垂线的交点。
    ///
    /// 三点共线时两条中垂线平行，自然交于法向无穷远点（不是零对象）。
    #[inline]
    #[must_use]
    pub fn circumcenter(&self) -> Dot {
        let ab = self.p.join(self.q);
        let bc = self.q.join(self.r);
        ab.perpendicular_through(&self.p.mid(&self.q))
            .meet(bc.perpendicular_through(&self.q.mid(&self.r)))
    }

    /// 垂心：两条高线的交点。
    ///
    /// 三点共线时两条高线平行，自然交于法向无穷远点。
    #[inline]
    #[must_use]
    pub fn orthocenter(&self) -> Dot {
        let bc = self.q.join(self.r);
        let ca = self.r.join(self.p);
        bc.perpendicular_through(&self.p)
            .meet(ca.perpendicular_through(&self.q))
    }

    /// 内心：`(aP + bQ + cR) / (a+b+c)`，其中 `a=|QR|, b=|RP|, c=|PQ|`。
    ///
    /// 实数三角形给出内部角平分线交点；复数三角形取
    /// [`Dot::distance_complex`] 的主值分支，会落在四个内 / 旁心之一。
    #[inline]
    #[must_use]
    pub fn incenter(&self) -> Dot {
        let a = self.q.distance_complex(&self.r);
        let b = self.r.distance_complex(&self.p);
        let c = self.p.distance_complex(&self.q);
        affine_combo([a, b, c], [self.p, self.q, self.r])
    }

    /// 外接圆：过三顶点与两个虚圆点的二次曲线。
    ///
    /// 三点共线时退化为 `该直线 ∪ 无穷远直线`，不做特殊分支。
    #[inline]
    #[must_use]
    pub fn circumcircle(&self) -> Conic {
        Conic::conic_from_5_dots(self.p, self.q, self.r, Dot::I, Dot::J)
    }

    /// 三边 `[BC, CA, AB]`。
    #[inline]
    fn side_lines(&self) -> [Line; 3] {
        [
            self.q.join(self.r),
            self.r.join(self.p),
            self.p.join(self.q),
        ]
    }

    /// 点 `p` 到直线 `side` 的垂足。
    #[inline]
    fn foot(side: Line, p: &Dot) -> Dot {
        side.meet(side.perpendicular_through(p))
    }

    /// 任意点 `p` 到三边的垂足三角形。
    ///
    /// 全函数：点 `p` 在任一边上、边退化、或点为无穷远/复点时，
    /// 相应的垂足自然退化为重合点 / 无穷远点 / 零对象。
    #[inline]
    #[must_use]
    pub fn pedal(&self, p: &Dot) -> Tdot {
        let [bc, ca, ab] = self.side_lines();
        Tdot::new(Self::foot(bc, p), Self::foot(ca, p), Self::foot(ab, p))
    }

    /// 垂足汆点（orthic triangle）：三顶点到对边的垂足。
    #[inline]
    #[must_use]
    pub fn orthic(&self) -> Tdot {
        let [bc, ca, ab] = self.side_lines();
        Tdot::new(
            Self::foot(bc, &self.p),
            Self::foot(ca, &self.q),
            Self::foot(ab, &self.r),
        )
    }

    /// 内切汆点（intouch triangle）：内心到三边的垂足，也即内切圆三切点。
    #[inline]
    #[must_use]
    pub fn intouch(&self) -> Tdot {
        self.pedal(&self.incenter())
    }

    /// 内切圆：圆心为内心，过任一垂足。
    ///
    /// 用圆心 + 圆上一点构造，不显式取半径；实数三角形得到标准内切圆，
    /// 复三角形沿用同一代数分支。
    #[inline]
    #[must_use]
    pub fn incircle(&self) -> Conic {
        let i = self.incenter();
        let [bc, _, _] = self.side_lines();
        Conic::circle_from_center_point(i, Self::foot(bc, &i))
    }

    /// 三个旁心（excenters）组成的汆点。
    ///
    /// 带符号边长重心坐标：
    /// `I_a = (-aP + bQ + cR)/(-a+b+c)`，其余同理。
    #[inline]
    #[must_use]
    pub fn excenters(&self) -> Tdot {
        let a = self.q.distance_complex(&self.r);
        let b = self.r.distance_complex(&self.p);
        let c = self.p.distance_complex(&self.q);
        Tdot::new(
            affine_combo([-a, b, c], [self.p, self.q, self.r]),
            affine_combo([a, -b, c], [self.p, self.q, self.r]),
            affine_combo([a, b, -c], [self.p, self.q, self.r]),
        )
    }

    /// 三个旁切圆，作为一个汆圆。
    ///
    /// A-旁切圆取 A-旁心到 `BC` 的垂足作圆上一点；B/C 同理。
    #[inline]
    #[must_use]
    pub fn excircles(&self) -> Tcir {
        let ex = self.excenters();
        let [bc, ca, ab] = self.side_lines();
        Tcir::new(
            Conic::circle_from_center_point(ex.p(), Self::foot(bc, &ex.p())),
            Conic::circle_from_center_point(ex.q(), Self::foot(ca, &ex.q())),
            Conic::circle_from_center_point(ex.r(), Self::foot(ab, &ex.r())),
        )
    }

    /// 旁切汆点（extouch triangle）：三个旁切圆与对应边的切点。
    #[inline]
    #[must_use]
    pub fn extouch(&self) -> Tdot {
        let ex = self.excenters();
        let [bc, ca, ab] = self.side_lines();
        Tdot::new(
            Self::foot(bc, &ex.p()),
            Self::foot(ca, &ex.q()),
            Self::foot(ab, &ex.r()),
        )
    }

    /// 热尔冈点（Gergonne point）：顶点与内切点在对应边上的切点连线，
    /// 三条塞瓦线共点。
    #[inline]
    #[must_use]
    pub fn gergonne(&self) -> Dot {
        let touch = self.intouch().dots();
        self.p.join(touch[0]).meet(self.q.join(touch[1]))
    }

    /// 奈格尔点（Nagel point）：顶点与对应旁切圆在边上的切点连线，
    /// 三条塞瓦线共点。
    #[inline]
    #[must_use]
    pub fn nagel(&self) -> Dot {
        let touch = self.extouch().dots();
        self.p.join(touch[0]).meet(self.q.join(touch[1]))
    }

    /// 中点汆点（medial triangle）：三边中点。
    #[inline]
    #[must_use]
    pub fn medial(&self) -> Tdot {
        Tdot::new(
            self.q.mid(&self.r),
            self.r.mid(&self.p),
            self.p.mid(&self.q),
        )
    }

    /// 九点圆：中点汆点的外接圆（也过三个垂足）。
    #[inline]
    #[must_use]
    pub fn ninepoint_circle(&self) -> Conic {
        self.medial().circumcircle()
    }

    /// 九点圆心：外心与垂心的中点。
    #[inline]
    #[must_use]
    pub fn ninepoint_center(&self) -> Dot {
        self.circumcenter().mid(&self.orthocenter())
    }

    /// 欧拉线：外心与垂心的连线（也过重心与九点圆心）。
    #[inline]
    #[must_use]
    pub fn euler_line(&self) -> Line {
        self.circumcenter().join(self.orthocenter())
    }

    /// 三个顶点都有限。
    #[inline]
    pub fn is_finite(&self) -> bool {
        self.p.is_finite() && self.q.is_finite() && self.r.is_finite()
    }

    /// 是否射影实（三个顶点都射影实）。
    #[inline]
    pub fn is_real(&self) -> bool {
        self.p.is_real() && self.q.is_real() && self.r.is_real()
    }

    /// 是否严格实（三个顶点都严格实）。
    #[inline]
    pub fn is_all_real(&self) -> bool {
        self.p.is_all_real() && self.q.is_all_real() && self.r.is_all_real()
    }

    /// 任一分量为零对象。
    #[inline]
    pub fn is_zero(&self) -> bool {
        self.p.is_zero() || self.q.is_zero() || self.r.is_zero()
    }

    /// 无序、尺度无关的射影近似相等（6 种排列）。
    #[inline]
    pub fn approx_eq(&self, other: &Tdot, eps: f64) -> bool {
        let a = [self.p, self.q, self.r];
        let b = [other.p, other.q, other.r];
        const PERM: [[usize; 3]; 6] = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        PERM.iter().any(|perm| {
            dot_proj_approx_eq(a[0], b[perm[0]], eps)
                && dot_proj_approx_eq(a[1], b[perm[1]], eps)
                && dot_proj_approx_eq(a[2], b[perm[2]], eps)
        })
    }
}

impl fmt::Display for Tdot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tdot:({} | {} | {})", self.p, self.q, self.r)
    }
}

impl fmt::Debug for Tdot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tdot:({} | {} | {})", self.p, self.q, self.r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-10;

    fn d(x: f64, y: f64) -> Dot {
        Dot::from_affine_f64(x, y)
    }

    fn affine(dot: Dot) -> (f64, f64) {
        dot.to_affine_f64()
            .unwrap_or_else(|| panic!("期望有限点：{dot:?}"))
    }

    fn t() -> Tdot {
        // 3-4-5 直角三角形，直角在原点。
        Tdot::new(d(0.0, 0.0), d(4.0, 0.0), d(0.0, 3.0))
    }

    #[test]
    fn sides_and_vertices_round_trip() {
        let t = t();
        assert!(t.sides().vertices().approx_eq(&t, EPS));
    }

    #[test]
    fn centroid_of_right_triangle() {
        let (x, y) = affine(t().centroid());
        assert!((x - 4.0 / 3.0).abs() < EPS);
        assert!((y - 1.0).abs() < EPS);
    }

    #[test]
    fn circumcenter_of_right_triangle() {
        // 斜边中点 (2, 1.5)
        let (x, y) = affine(t().circumcenter());
        assert!((x - 2.0).abs() < EPS);
        assert!((y - 1.5).abs() < EPS);
    }

    #[test]
    fn orthocenter_of_right_triangle_is_right_angle_vertex() {
        let h = t().orthocenter();
        assert!(dot_proj_approx_eq(h, d(0.0, 0.0), EPS));
    }

    #[test]
    fn incenter_of_3_4_5_triangle() {
        let (x, y) = affine(t().incenter());
        assert!((x - 1.0).abs() < EPS);
        assert!((y - 1.0).abs() < EPS);
    }

    #[test]
    fn circumcircle_passes_through_vertices_and_center() {
        let t = t();
        let c = t.circumcircle();
        for p in t.dots() {
            assert!(c.contains(&p, 1e-9), "外接圆应过顶点 {p:?}");
        }
        let center = c.conic_center();
        let expected = t.circumcenter();
        assert!(dot_proj_approx_eq(center, expected, 1e-9));
    }

    #[test]
    fn collinear_circumcenter_and_orthocenter_are_at_infinity() {
        let t = Tdot::new(d(0.0, 0.0), d(1.0, 0.0), d(2.0, 0.0));
        assert!(t.circumcenter().is_at_infinity());
        assert!(t.orthocenter().is_at_infinity());
        // 外接圆自然退化，但不 panic、仍可求值。
        let _ = t.circumcircle();
    }

    #[test]
    fn representative_scaling_does_not_change_centers() {
        let t = Tdot::new(d(0.0, 0.0), d(4.0, 0.0), d(0.0, 3.0));
        let scaled = Tdot::new(
            t.p().scaled(Complex::from_f64(2.0)),
            t.q().scaled(Complex::new(0.0, 3.0)),
            t.r().scaled(Complex::new(-1.0, 1.0)),
        );
        assert!(dot_proj_approx_eq(t.centroid(), scaled.centroid(), EPS));
        assert!(dot_proj_approx_eq(
            t.circumcenter(),
            scaled.circumcenter(),
            EPS
        ));
        assert!(dot_proj_approx_eq(t.incenter(), scaled.incenter(), EPS));
    }

    #[test]
    fn unordered_approx_eq() {
        let t = t();
        let permuted = Tdot::new(t.r(), t.p(), t.q());
        assert!(t.approx_eq(&permuted, EPS));
    }

    #[test]
    fn orthic_feet_of_an_acute_triangle() {
        let t = Tdot::new(d(0.0, 0.0), d(4.0, 0.0), d(1.0, 3.0));
        let orthic = t.orthic();
        let expected = Tdot::new(d(2.0, 2.0), d(0.4, 1.2), d(1.0, 0.0));
        assert!(orthic.approx_eq(&expected, 1e-9));
    }

    #[test]
    fn incircle_passes_through_intouch_points() {
        let t = t();
        let c = t.incircle();
        for p in t.intouch().dots() {
            assert!(c.contains(&p, 1e-9), "内切圆应过切点 {p:?}");
        }
        let (x, y) = affine(c.circle_center());
        assert!((x - 1.0).abs() < 1e-9 && (y - 1.0).abs() < 1e-9);
        assert!((c.circle_radius().re - 1.0).abs() < 1e-9);
    }

    #[test]
    fn excenters_and_excircles_of_3_4_5() {
        let t = t();
        let ex = t.excenters();
        let expected = Tdot::new(d(6.0, 6.0), d(-2.0, 2.0), d(3.0, -3.0));
        assert!(ex.approx_eq(&expected, 1e-9));

        let tc = t.excircles();
        assert!(tc.is_generalized_circles(1e-9));
        assert!(tc.centers().approx_eq(&ex, 1e-9));
        let mut radii: Vec<f64> = tc.radii().iter().map(|r| r.re).collect();
        radii.sort_by(f64::total_cmp);
        let expected_r = [2.0, 3.0, 6.0];
        for (got, want) in radii.iter().zip(expected_r) {
            assert!((got - want).abs() < 1e-9, "r={got}, want={want}");
        }
    }

    #[test]
    fn extouch_triangle_of_3_4_5() {
        let t = t();
        let expected = Tdot::new(d(2.4, 1.2), d(0.0, 2.0), d(3.0, 0.0));
        assert!(t.extouch().approx_eq(&expected, 1e-9));
    }

    #[test]
    fn gergonne_and_nagel_of_3_4_5() {
        let t = t();
        let (x, y) = affine(t.gergonne());
        assert!((x - 8.0 / 11.0).abs() < 1e-9);
        assert!((y - 9.0 / 11.0).abs() < 1e-9);

        let (x, y) = affine(t.nagel());
        assert!((x - 2.0).abs() < 1e-9);
        assert!((y - 1.0).abs() < 1e-9);
    }

    #[test]
    fn gergonne_and_nagel_coincide_for_equilateral() {
        let t = Tdot::new(d(0.0, 0.0), d(2.0, 0.0), d(1.0, 3.0_f64.sqrt()));
        assert!(dot_proj_approx_eq(t.gergonne(), t.centroid(), 1e-9));
        assert!(dot_proj_approx_eq(t.nagel(), t.centroid(), 1e-9));
    }

    #[test]
    fn medial_ninepoint_and_euler_line() {
        let t = t();
        let medial = t.medial();
        let expected = Tdot::new(d(2.0, 1.5), d(0.0, 1.5), d(2.0, 0.0));
        assert!(medial.approx_eq(&expected, 1e-9));

        let c = t.ninepoint_circle();
        for p in medial.dots() {
            assert!(c.contains(&p, 1e-9), "九点圆应过中点 {p:?}");
        }
        for p in t.orthic().dots() {
            assert!(c.contains(&p, 1e-9), "九点圆应过垂足 {p:?}");
        }
        let (x, y) = affine(t.ninepoint_center());
        assert!((x - 1.0).abs() < 1e-9 && (y - 0.75).abs() < 1e-9);

        let euler = t.euler_line();
        for p in [
            t.circumcenter(),
            t.centroid(),
            t.orthocenter(),
            t.ninepoint_center(),
        ] {
            assert!(euler.contains(&p, 1e-9), "欧拉线应过 {p:?}");
        }
    }

    #[test]
    fn coincident_vertices_propagate_zero_without_panic() {
        let p = d(1.0, 2.0);
        let t = Tdot::new(p, p, d(3.0, 4.0));
        assert!(t.sides().is_zero());
        assert!(t.circumcircle().is_zero() || !t.circumcircle().is_real());
        let _ = t.circumcenter();
        let _ = t.orthocenter();
        let _ = t.incenter();
    }
}
