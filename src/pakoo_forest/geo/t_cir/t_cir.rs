// src/pakoo_forest/geo/t_cir/t_cir.rs
//! 汆圆 `Tcir`：三个圆的复合对象。
//!
//! 每个圆仍用 `Conic` 表示（过虚圆点 `I, J` 的二次曲线族），因此绘制、
//! 拾取、反演、根轴、根心、两圆交点都直接复用 [`Conic`] 的圆 API；
//! 圆心 / 半径在需要时由 [`Conic::circle_center`] / [`Conic::circle_radius`]
//! 现算，不另存一份度量数据。
//!
//! 构造器不强制校验“三个都是圆”：`tc_c_c_c` 允许传入任意 `Conic`，
//! 按广义圆使用；汆点旁切圆等内部构造则保证是圆。

use crate::pakoo_forest::calc::Complex;
use crate::pakoo_forest::geo::{Conic, Dot, Tdot};
use std::fmt;

/// 三个圆的复合对象。
#[derive(Clone, Copy, PartialEq)]
pub struct Tcir {
    c1: Conic,
    c2: Conic,
    c3: Conic,
}

impl Tcir {
    #[inline]
    pub const fn new(c1_: Conic, c2_: Conic, c3_: Conic) -> Tcir {
        Tcir {
            c1: c1_,
            c2: c2_,
            c3: c3_,
        }
    }

    #[inline]
    pub const fn c1(&self) -> Conic {
        self.c1
    }

    #[inline]
    pub const fn c2(&self) -> Conic {
        self.c2
    }

    #[inline]
    pub const fn c3(&self) -> Conic {
        self.c3
    }

    /// 三个圆（存储顺序）。
    #[inline]
    pub const fn circles(&self) -> [Conic; 3] {
        [self.c1, self.c2, self.c3]
    }

    /// 三个圆心组成的汆点。
    ///
    /// 直接调用 [`Conic::circle_center`]，不检查每个成员是否为圆；
    /// 对非圆成员给出圆系数公式的代数值。
    #[inline]
    #[must_use]
    pub fn centers(&self) -> Tdot {
        Tdot::new(
            self.c1.circle_center(),
            self.c2.circle_center(),
            self.c3.circle_center(),
        )
    }

    /// 三个复半径（主值分支）。
    #[inline]
    #[must_use]
    pub fn radii(&self) -> [Complex; 3] {
        [
            self.c1.circle_radius(),
            self.c2.circle_radius(),
            self.c3.circle_radius(),
        ]
    }

    /// 三圆根心（两两根轴的交点）。
    #[inline]
    #[must_use]
    pub fn radical_center(&self) -> Dot {
        self.c1.circle_radical_center(&self.c2, &self.c3)
    }

    /// 三个成员是否都属于广义圆空间。
    #[inline]
    pub fn is_generalized_circles(&self, eps: f64) -> bool {
        self.c1.is_generalized_circle(eps)
            && self.c2.is_generalized_circle(eps)
            && self.c3.is_generalized_circle(eps)
    }

    /// 三个成员都有限。
    #[inline]
    pub fn is_finite(&self) -> bool {
        self.c1.is_finite() && self.c2.is_finite() && self.c3.is_finite()
    }

    /// 三个成员都射影实。
    #[inline]
    pub fn is_real(&self) -> bool {
        self.c1.is_real() && self.c2.is_real() && self.c3.is_real()
    }

    /// 三个成员都严格实。
    #[inline]
    pub fn is_all_real(&self) -> bool {
        self.c1.is_all_real() && self.c2.is_all_real() && self.c3.is_all_real()
    }

    /// 任一分量为零对象。
    #[inline]
    pub fn is_zero(&self) -> bool {
        self.c1.is_zero() || self.c2.is_zero() || self.c3.is_zero()
    }

    /// 无序、尺度无关的近似相等（6 种排列）。
    #[inline]
    pub fn approx_eq(&self, other: &Tcir, eps: f64) -> bool {
        let a = [self.c1, self.c2, self.c3];
        let b = [other.c1, other.c2, other.c3];
        const PERM: [[usize; 3]; 6] = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        PERM.iter().any(|perm| {
            a[0].approx_eq(&b[perm[0]], eps)
                && a[1].approx_eq(&b[perm[1]], eps)
                && a[2].approx_eq(&b[perm[2]], eps)
        })
    }
}

impl fmt::Display for Tcir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tcir:({} | {} | {})", self.c1, self.c2, self.c3)
    }
}

impl fmt::Debug for Tcir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tcir:({} | {} | {})", self.c1, self.c2, self.c3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;

    fn circle(x: f64, y: f64, r: f64) -> Conic {
        Conic::circle_from_center_r_f64(Dot::from_affine_f64(x, y), r)
    }

    fn tcir() -> Tcir {
        Tcir::new(
            circle(0.0, 0.0, 1.0),
            circle(2.0, 0.0, 1.0),
            circle(0.0, 2.0, 1.0),
        )
    }

    #[test]
    fn centers_form_a_tdot() {
        let centers = tcir().centers();
        let expected = Tdot::new(
            Dot::from_affine_f64(0.0, 0.0),
            Dot::from_affine_f64(2.0, 0.0),
            Dot::from_affine_f64(0.0, 2.0),
        );
        assert!(centers.approx_eq(&expected, EPS));
        let radii = tcir().radii();
        for r in radii {
            assert!((r.re - 1.0).abs() < EPS && r.im.abs() < EPS);
        }
    }

    #[test]
    fn radical_center_of_three_unit_circles() {
        let rc = tcir().radical_center();
        let (x, y) = rc.to_affine_f64().expect("有限根心");
        assert!((x - 1.0).abs() < EPS && (y - 1.0).abs() < EPS);
    }

    #[test]
    fn unordered_approx_eq() {
        let t = tcir();
        assert!(t.approx_eq(&Tcir::new(t.c3(), t.c1(), t.c2()), EPS));
    }

    #[test]
    fn non_circle_conics_still_compute_algebraically() {
        // 椭圆不是圆，但 circle_center / centers 仍按公式给出点，不 panic。
        let ellipse = Conic::conic_from_center_conjugate_ellipse(
            Dot::from_affine_f64(1.0, 2.0),
            Dot::from_affine_f64(3.0, 2.0),
            Dot::from_affine_f64(1.0, 3.0),
        );
        let t = Tcir::new(ellipse, ellipse, ellipse);
        let c = t.centers();
        assert!(!c.is_zero());
        assert!(!t.is_generalized_circles(1e-9));
    }

    #[test]
    fn zero_member_propagates() {
        let t = Tcir::new(Conic::ZERO, circle(0.0, 0.0, 1.0), circle(2.0, 0.0, 1.0));
        assert!(t.is_zero());
        assert!(!t.is_real() || t.is_zero());
    }
}
