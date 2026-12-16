// src/pakoo_forest/geo/d_x_line.rs

use crate::pakoo_forest::geo::{Ddot, Line, Qdot, XLine};
use std::fmt;

/// 一对交叉直线 `{xlm, xln}`，彼此不区分。
#[derive(Clone, Copy, PartialEq)]
pub struct DXLine {
    xlm: XLine,
    xln: XLine,
}

impl DXLine {
    #[inline]
    pub const fn new(xlm_: XLine, xln_: XLine) -> DXLine {
        DXLine {
            xlm: xlm_,
            xln: xln_,
        }
    }

    #[inline]
    pub const fn xlm(&self) -> XLine {
        self.xlm
    }

    #[inline]
    pub const fn xln(&self) -> XLine {
        self.xln
    }

    #[inline]
    pub fn center(&self) -> Ddot {
        Ddot::new(self.xlm.center(), self.xln.center())
    }

    /// 与一个直线交于合点
    #[inline]
    pub fn meet_line(&self, other: Line) -> Qdot {
        Qdot::from_ddot2(self.xlm.meet_line(other), self.xln.meet_line(other))
    }

    /// 从两个骈点连线构造骈叉线：
    /// `dx[1] = (dda[1] join ddb[1]) and (dda[2] join ddb[2])`
    /// `dx[2] = (dda[1] join ddb[2]) and (dda[2] join ddb[1])`
    #[inline]
    pub fn from_ddot2_join(dda: Ddot, ddb: Ddot) -> DXLine {
        let l11 = dda.p().join(ddb.p());
        let l22 = dda.q().join(ddb.q());
        let l12 = dda.p().join(ddb.q());
        let l21 = dda.q().join(ddb.p());
        DXLine::new(XLine::new(l11, l22), XLine::new(l12, l21))
    }

    #[inline]
    pub fn is_finite(&self) -> bool {
        self.xlm.is_finite() && self.xln.is_finite()
    }

    /// 是否射影实（两条交叉直线都射影实）。
    #[inline]
    pub fn is_real(&self) -> bool {
        self.xlm.is_real() && self.xln.is_real()
    }

    /// 是否严格实（两条交叉直线都严格实）。
    #[inline]
    pub fn is_all_real(&self) -> bool {
        self.xlm.is_all_real() && self.xln.is_all_real()
    }

    /// 无序、尺度无关的射影近似相等。
    #[inline]
    pub fn approx_eq(&self, other: &DXLine, eps: f64) -> bool {
        (self.xlm.approx_eq(&other.xlm, eps) && self.xln.approx_eq(&other.xln, eps))
            || (self.xlm.approx_eq(&other.xln, eps) && self.xln.approx_eq(&other.xlm, eps))
    }
}

impl fmt::Display for DXLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DXLine:({} ~ {})", self.xlm, self.xln)
    }
}

impl fmt::Debug for DXLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DXLine:({} ~ {})", self.xlm, self.xln)
    }
}
