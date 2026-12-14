// src/pakoo_forest/geo/t_line/t_line.rs
//! 汆线 `TLine`：三条直线的无序三元组，三线形的直接抽象。
//!
//! 与汆点 [`Tdot`] 构成射影对偶：三点两两连线得到三线，三线两两交点
//! 得到三点。存储上保留 `l, m, n` 的顺序，几何语义与顺序无关。

use crate::pakoo_forest::geo::{Conic, Line, Tdot};
use std::fmt;

/// 三条直线的无序三元组。
#[derive(Clone, Copy, PartialEq)]
pub struct TLine {
    l: Line,
    m: Line,
    n: Line,
}

/// 两线射影近似相等（零直线单独判等）。
#[inline]
fn line_proj_approx_eq(a: Line, b: Line, eps: f64) -> bool {
    if a.is_zero() || b.is_zero() {
        return a.is_zero() && b.is_zero();
    }
    a.approx_eq(&b, eps)
}

impl TLine {
    #[inline]
    pub const fn new(l_: Line, m_: Line, n_: Line) -> TLine {
        TLine {
            l: l_,
            m: m_,
            n: n_,
        }
    }

    #[inline]
    pub const fn l(&self) -> Line {
        self.l
    }

    #[inline]
    pub const fn m(&self) -> Line {
        self.m
    }

    #[inline]
    pub const fn n(&self) -> Line {
        self.n
    }

    /// 三条直线（存储顺序）。
    #[inline]
    pub const fn lines(&self) -> [Line; 3] {
        [self.l, self.m, self.n]
    }

    /// 三顶点：`l∩m, m∩n, n∩l`。
    #[inline]
    pub fn vertices(&self) -> Tdot {
        Tdot::new(
            self.l.meet(self.m),
            self.m.meet(self.n),
            self.n.meet(self.l),
        )
    }

    /// 三线所围三角形的内切圆（唯一内切解）。
    ///
    /// 直接复用 [`Tdot::incircle`] 的内心 + 垂足构造，不做内/旁切分支。
    /// 三线共点、两线平行等退化情形自然传播为非有限/零对象。
    #[inline]
    #[must_use]
    pub fn incircle(&self) -> Conic {
        self.vertices().incircle()
    }

    /// 三条直线都有限。
    #[inline]
    pub fn is_finite(&self) -> bool {
        self.l.is_finite() && self.m.is_finite() && self.n.is_finite()
    }

    /// 是否射影实（三条直线都射影实）。
    #[inline]
    pub fn is_real(&self) -> bool {
        self.l.is_real() && self.m.is_real() && self.n.is_real()
    }

    /// 是否严格实（三条直线都严格实）。
    #[inline]
    pub fn is_all_real(&self) -> bool {
        self.l.is_all_real() && self.m.is_all_real() && self.n.is_all_real()
    }

    /// 任一分量为零直线。
    #[inline]
    pub fn is_zero(&self) -> bool {
        self.l.is_zero() || self.m.is_zero() || self.n.is_zero()
    }

    /// 无序、尺度无关的射影近似相等（6 种排列）。
    #[inline]
    pub fn approx_eq(&self, other: &TLine, eps: f64) -> bool {
        let a = [self.l, self.m, self.n];
        let b = [other.l, other.m, other.n];
        const PERM: [[usize; 3]; 6] = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        PERM.iter().any(|perm| {
            line_proj_approx_eq(a[0], b[perm[0]], eps)
                && line_proj_approx_eq(a[1], b[perm[1]], eps)
                && line_proj_approx_eq(a[2], b[perm[2]], eps)
        })
    }
}

impl fmt::Display for TLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TLine:({} | {} | {})", self.l, self.m, self.n)
    }
}

impl fmt::Debug for TLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TLine:({} | {} | {})", self.l, self.m, self.n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pakoo_forest::geo::{Dot, Line, Tdot};

    const EPS: f64 = 1e-10;

    fn l(a: f64, b: f64, c: f64) -> Line {
        Line::from_f64s(a, b, c)
    }

    fn d(x: f64, y: f64) -> Dot {
        Dot::from_affine_f64(x, y)
    }

    fn tl() -> TLine {
        // x = 0, y = 0, x + y = 1
        TLine::new(l(1.0, 0.0, 0.0), l(0.0, 1.0, 0.0), l(1.0, 1.0, -1.0))
    }

    #[test]
    fn vertices_of_three_lines() {
        let t = tl().vertices();
        assert!(t.approx_eq(
            &Tdot::new(d(0.0, 0.0), d(1.0, 0.0), d(0.0, 1.0)),
            EPS
        ));
    }

    #[test]
    fn sides_round_trip() {
        let t = tl().vertices();
        assert!(t.sides().vertices().approx_eq(&t, EPS));
    }

    #[test]
    fn unordered_approx_eq() {
        let t = tl();
        assert!(t.approx_eq(&TLine::new(t.n(), t.l(), t.m()), EPS));
    }

    #[test]
    fn concurrent_lines_collapse_vertices() {
        // 三线共点：三个顶点重合，但不为零对象。
        let t = TLine::new(l(1.0, 0.0, 0.0), l(0.0, 1.0, 0.0), l(1.0, 1.0, 0.0));
        let v = t.vertices();
        assert!(!v.is_zero());
        assert!(v.approx_eq(&Tdot::new(d(0.0, 0.0), d(0.0, 0.0), d(0.0, 0.0)), EPS));
    }

    #[test]
    fn incircle_of_three_lines() {
        // 3-4-5 三角形：AB: y=0，AC: x=0，BC: 3x+4y−12=0
        let t = TLine::new(l(0.0, 1.0, 0.0), l(1.0, 0.0, 0.0), l(3.0, 4.0, -12.0));
        let c = t.incircle();
        let center = c.circle_center();
        assert!(center.approx_eq(&d(1.0, 1.0), EPS));
        assert!((c.circle_radius().re - 1.0).abs() < EPS);
        for line in t.lines() {
            assert!((line.distance_f64(center) - 1.0).abs() < EPS);
        }
    }

    #[test]
    fn parallel_lines_give_infinite_vertex_without_panic() {
        let t = TLine::new(l(1.0, 0.0, 0.0), l(1.0, 0.0, -1.0), l(0.0, 1.0, 0.0));
        let v = t.vertices();
        assert!(v.is_real());
        assert!(v.p().is_at_infinity() || v.q().is_at_infinity() || v.r().is_at_infinity());
    }
}
