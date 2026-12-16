// src/pakoo_forest/geo/d_dot/d_dot.rs

use crate::pakoo_forest::Conic;
use crate::pakoo_forest::calc::Vec3C;
use crate::pakoo_forest::geo::{Dot, Line, XLine};
use std::fmt;

/// 一对点，骈点 `Ddot` 由 `{p, q}` 组成，彼此不区分。
/// 对无序两点的抽象，比如直线和圆锥曲线的两个交点、圆锥曲线的焦点对。
#[derive(Clone, Copy, PartialEq)]
pub struct Ddot {
    p: Dot,
    q: Dot,
}

#[inline]
fn dot_proj_approx_eq(a: Dot, b: Dot, eps: f64) -> bool {
    if a.is_zero() || b.is_zero() {
        return a.is_zero() && b.is_zero();
    }
    let c = a.p.cross(b.p);
    c.norm() <= eps * (1.0 + a.norm() * b.norm())
}

impl Ddot {
    #[inline]
    pub const fn new(p_: Dot, q_: Dot) -> Ddot {
        Ddot { p: p_, q: q_ }
    }

    #[inline]
    pub const fn from_vec3cs(p_: Vec3C, q_: Vec3C) -> Ddot {
        Ddot {
            p: Dot::from_vec3c(p_),
            q: Dot::from_vec3c(q_),
        }
    }

    /// 虚圆点（各向同性点）
    pub const CYCLIC: Ddot = Ddot::new(Dot::I, Dot::J);

    #[inline]
    pub const fn p(&self) -> Dot {
        self.p
    }

    #[inline]
    pub const fn q(&self) -> Dot {
        self.q
    }

    /// 两点连线
    #[inline]
    pub fn line(&self) -> Line {
        Line::from_points(&self.p, &self.q)
    }

    /// 两点中心
    #[inline]
    pub fn center(&self) -> Dot {
        self.p.mid(&self.q)
    }

    /// 点 `p` 与本骈点两个分点各自的中点，组成新的骈点。
    #[inline]
    #[must_use]
    pub fn mid_with(&self, p: &Dot) -> Ddot {
        Ddot::new(p.mid(&self.p), p.mid(&self.q))
    }

    /// 两个分点分别作直线 `l` 的垂线，组成交叉直线（彼此平行，交于无穷远）。
    #[inline]
    #[must_use]
    pub fn perpendicular_lines(&self, l: &Line) -> XLine {
        XLine::new(
            l.perpendicular_through(&self.p),
            l.perpendicular_through(&self.q),
        )
    }

    /// 两个分点分别作直线 `l` 的平行线，组成交叉直线（彼此平行，交于无穷远）。
    #[inline]
    #[must_use]
    pub fn parallel_lines(&self, l: &Line) -> XLine {
        XLine::new(
            l.parallel_through(&self.p),
            l.parallel_through(&self.q),
        )
    }

    /// 各自对曲线的极线组成交叉直线
    #[inline]
    pub fn polar(&self, c: Conic) -> XLine {
        XLine::new(c.polar(&self.p), c.polar(&self.q))
    }

    /// 解构为两个点 `(p, q)`。
    #[inline]
    pub const fn dissoc(&self) -> (Dot, Dot) {
        (self.p, self.q)
    }

    /// 两分量均有限且非零。
    #[inline]
    pub fn is_finite(&self) -> bool {
        self.p.is_finite() && self.q.is_finite()
    }

    /// 是否射影实（两个分点都射影实）。
    #[inline]
    pub fn is_real(&self) -> bool {
        self.p.is_real() && self.q.is_real()
    }

    /// 是否严格实（两个分点都严格实）。
    #[inline]
    pub fn is_all_real(&self) -> bool {
        self.p.is_all_real() && self.q.is_all_real()
    }

    /// 点 `d` 是否属于该骈点（射影容差 `eps`）。
    #[inline]
    pub fn contains(&self, d: &Dot, eps: f64) -> bool {
        dot_proj_approx_eq(self.p, *d, eps) || dot_proj_approx_eq(self.q, *d, eps)
    }

    /// 无序、尺度无关的射影近似相等。
    #[inline]
    pub fn approx_eq(&self, other: &Ddot, eps: f64) -> bool {
        (dot_proj_approx_eq(self.p, other.p, eps) && dot_proj_approx_eq(self.q, other.q, eps))
            || (dot_proj_approx_eq(self.p, other.q, eps)
                && dot_proj_approx_eq(self.q, other.p, eps))
    }
}

impl fmt::Display for Ddot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ddot:({} ~ {})", self.p, self.q)
    }
}

impl fmt::Debug for Ddot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ddot:({} ~ {})", self.p, self.q)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot_eq(a: Dot, b: Dot) -> bool {
        let an = a.normalize().unwrap_or(a).p;
        let bn = b.normalize().unwrap_or(b).p;
        an.approx_eq(bn, 1e-9)
    }

    #[test]
    fn mid_with_point_pair() {
        let dd = Ddot::new(
            Dot::from_affine_f64(0.0, 0.0),
            Dot::from_affine_f64(10.0, 0.0),
        );
        let m = dd.mid_with(&Dot::from_affine_f64(0.0, 10.0));
        assert!(dot_eq(m.p(), Dot::from_affine_f64(0.0, 5.0)));
        assert!(dot_eq(m.q(), Dot::from_affine_f64(5.0, 5.0)));
    }

    #[test]
    fn perpendiculars_through_pair_meet_at_infinity() {
        let dd = Ddot::new(
            Dot::from_affine_f64(0.0, 0.0),
            Dot::from_affine_f64(10.0, 0.0),
        );
        let x = dd.perpendicular_lines(&Line::X_AXIS);
        assert!(x.lm().approx_eq(&Line::from_f64s(1.0, 0.0, 0.0), 1e-9));
        assert!(x.ln().approx_eq(&Line::from_f64s(1.0, 0.0, -10.0), 1e-9));
        assert!(x.center().p.v[2].is_zero(), "平行线应相交于无穷远");
    }

    #[test]
    fn parallels_through_pair_meet_at_infinity() {
        let dd = Ddot::new(
            Dot::from_affine_f64(0.0, 1.0),
            Dot::from_affine_f64(0.0, 2.0),
        );
        let x = dd.parallel_lines(&Line::X_AXIS);
        assert!(x.lm().approx_eq(&Line::from_f64s(0.0, 1.0, -1.0), 1e-9));
        assert!(x.ln().approx_eq(&Line::from_f64s(0.0, 1.0, -2.0), 1e-9));
        assert!(x.center().p.v[2].is_zero(), "平行线应相交于无穷远");
    }
}
