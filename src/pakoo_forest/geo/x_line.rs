// src/pakoo_forest/geo/x_line.rs
// 交叉直线

use crate::pakoo_forest::calc::{Mat3C, Vec3C};
use crate::pakoo_forest::geo::{Conic, Ddot, Dot, Line};
use std::fmt;

/// 交叉直线 `{lm, ln}`，成员直线彼此不区分。
#[derive(Clone, Copy, PartialEq)]
pub struct XLine {
    lm: Line,
    ln: Line,
}

impl XLine {
    /// 从两条直线构造（默认方法）
    #[inline]
    pub const fn new(lm_: Line, ln_: Line) -> XLine {
        XLine { lm: lm_, ln: ln_ }
    }

    /// 从 4 点构造（每条直线 2 点）
    #[inline]
    pub fn from_d4(lm_p1: Dot, lm_p2: Dot, ln_p1: Dot, ln_p2: Dot) -> XLine {
        XLine {
            lm: lm_p1.join(lm_p2),
            ln: ln_p1.join(ln_p2),
        }
    }

    /// 从点和骈点构造（点作为交叉直线的中心）
    #[inline]
    pub fn from_d_dd(dot: Dot, d_dot: Ddot) -> XLine {
        XLine::from_d4(dot, d_dot.p(), dot, d_dot.q())
    }

    /// 从点和两个点构造（第一个点作为交叉直线的中心）
    #[inline]
    pub fn from_d_d_d(dot: Dot, d1: Dot, d2: Dot) -> XLine {
        XLine::from_d4(dot, d1, dot, d2)
    }

    /// XY 坐标轴
    pub const XY_AXIS: XLine = XLine::new(Line::X_AXIS, Line::Y_AXIS);

    /// 获取其中一条直线 lm
    #[inline]
    pub const fn lm(&self) -> Line {
        self.lm
    }

    /// 获取其中一条直线 ln
    #[inline]
    pub const fn ln(&self) -> Line {
        self.ln
    }

    /// 自交叉点
    #[inline]
    pub fn center(&self) -> Dot {
        self.lm.meet(self.ln)
    }

    /// 与直线交与一个骈点
    #[inline]
    pub fn meet_line(&self, other: Line) -> Ddot {
        Ddot::new(self.lm.meet(other), self.ln.meet(other))
    }

    /// 两条成员直线分别关于曲线 `c` 的极点，组成骈点。
    #[inline]
    #[must_use]
    pub fn polar_points(&self, c: Conic) -> Ddot {
        Ddot::new(c.pole(&self.lm), c.pole(&self.ln))
    }

    /// 解构为两条直线 `(lm, ln)`。
    #[inline]
    pub const fn dissoc(&self) -> (Line, Line) {
        (self.lm, self.ln)
    }

    /// 提升为（至多秩 2 的）二次曲线：`Q = ½(lₘᵀ·lₙ + lₙᵀ·lₘ)`。
    #[inline]
    #[must_use]
    pub fn as_conic(&self) -> Conic {
        let m = Mat3C::from_outer(Vec3C::from_array(self.lm.to_array()), self.ln.to_cov3c());
        Conic::from_matrix(m)
    }

    /// 两直线是否均有限。
    #[inline]
    pub fn is_finite(&self) -> bool {
        self.lm.is_finite() && self.ln.is_finite()
    }

    /// 是否射影实（两条成员直线都射影实）。
    #[inline]
    pub fn is_real(&self) -> bool {
        self.lm.is_real() && self.ln.is_real()
    }

    /// 是否严格实（两条成员直线都严格实）。
    #[inline]
    pub fn is_all_real(&self) -> bool {
        self.lm.is_all_real() && self.ln.is_all_real()
    }

    /// 任一直线是否为无效零直线。
    #[inline]
    pub fn is_zero(&self) -> bool {
        self.lm.is_zero() || self.ln.is_zero()
    }

    /// 无序、尺度无关的射影近似相等。
    #[inline]
    pub fn approx_eq(&self, other: &XLine, eps: f64) -> bool {
        (self.lm.approx_eq(&other.lm, eps) && self.ln.approx_eq(&other.ln, eps))
            || (self.lm.approx_eq(&other.ln, eps) && self.ln.approx_eq(&other.lm, eps))
    }
}

impl fmt::Display for XLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "XLine:({} ~ {})", self.lm, self.ln)
    }
}

impl fmt::Debug for XLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "XLine:({} ~ {})", self.lm, self.ln)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot_eq(a: Dot, b: Dot) -> bool {
        let cross = a.p.cross(b.p);
        cross.norm() <= 1e-9 * (1.0 + a.norm() * b.norm())
    }

    #[test]
    fn polar_points_of_two_lines() {
        // 单位圆：x=1 的极点 (1,0)，y=1 的极点 (0,1)
        let x = XLine::new(
            Line::from_f64s(1.0, 0.0, -1.0),
            Line::from_f64s(0.0, 1.0, -1.0),
        );
        let poles = x.polar_points(Conic::UNIT_CIRCLE);
        assert!(dot_eq(poles.p(), Dot::from_affine_f64(1.0, 0.0)));
        assert!(dot_eq(poles.q(), Dot::from_affine_f64(0.0, 1.0)));
    }
}
