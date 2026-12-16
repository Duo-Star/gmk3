// src/pakoo_forest/geo/q_dot.rs
// ----------------------------------
//          p  pn-mq : xl1   dp[1]
//          |
//          |
// m ----------------- n
//          | \center
//          |                dp[1]-dp[2] : line
//          q  pm-nq : xl2   dp[2]
// ----------------------------------

use crate::pakoo_forest::geo::d_x_line::DXLine;
use crate::pakoo_forest::geo::x_line::XLine;
use crate::pakoo_forest::geo::{Ddot, Dot, Line};
use std::fmt;

// 一对"一对点"
// 对合点（完全四点形）的抽象，p-q；m-n的配对是一种约定
// 事实上这种初始约定有三种，但各自独立后续性质完全一致
// 在命令式计算几何里，我们必须约定一种配合方式，而这不影响数学模型正确性
#[derive(Clone, Copy, PartialEq)]
pub struct Qdot {
    p: Dot,
    q: Dot,
    m: Dot,
    n: Dot,
}

impl Qdot {
    #[inline]
    pub const fn new(p_: Dot, q_: Dot, m_: Dot, n_: Dot) -> Qdot {
        Qdot {
            p: p_,
            q: q_,
            m: m_,
            n: n_,
        }
    }

    /// 从两个骈点构造
    #[inline]
    pub const fn from_ddot2(ddot_1: Ddot, ddot_2: Ddot) -> Qdot {
        Qdot {
            p: ddot_1.p(),
            q: ddot_1.q(),
            m: ddot_2.p(),
            n: ddot_2.q(),
        }
    }

    /// 获得其中一个骈点 1
    #[inline]
    pub fn ddot_1(&self) -> Ddot {
        Ddot::new(self.p, self.q)
    }
    /// 获得其中一个骈点 2
    #[inline]
    pub fn ddot_2(&self) -> Ddot {
        Ddot::new(self.m, self.n)
    }

    /// 对顶点连线 1
    #[inline]
    pub fn l1(&self) -> Line {
        self.ddot_1().line()
    }
    /// 对顶点连线 2
    #[inline]
    pub fn l2(&self) -> Line {
        self.ddot_2().line()
    }

    /// 心点
    #[inline]
    pub fn center(&self) -> Dot {
        self.l1().meet(self.l2())
    }

    /// 衍骈点
    #[inline]
    pub fn d_dot(&self) -> Ddot {
        Ddot::new(
            self.p.join(self.n).meet(self.m.join(self.q)),
            self.p.join(self.m).meet(self.n.join(self.q)),
        )
    }

    /// 衍线
    #[inline]
    pub fn line(&self) -> Line {
        self.d_dot().line()
    }

    /// 是否射影实（四个点都射影实）。
    #[inline]
    pub fn is_real(&self) -> bool {
        self.p.is_real() && self.q.is_real() && self.m.is_real() && self.n.is_real()
    }

    /// 是否严格实（四个点都严格实）。
    #[inline]
    pub fn is_all_real(&self) -> bool {
        self.p.is_all_real() && self.q.is_all_real() && self.m.is_all_real() && self.n.is_all_real()
    }

    /// 骈交叉直线
    #[inline]
    pub fn dxl(&self) -> DXLine {
        DXLine::new(
            XLine::from_d4(self.p, self.n, self.m, self.q),
            XLine::from_d4(self.p, self.m, self.n, self.q),
        )
    }

    /// 从两个交叉直线的交点构造合点：
    /// 设 `xa = {m, n}`, `xb = {a, b}`，相交四点满足：
    /// - `p1` 和 `p4` 在 `b` 上
    /// - `p2` 和 `p3` 在 `a` 上
    /// - `p1` 和 `p2` 在 `n` 上
    /// - `p3` 和 `p4` 在 `m` 上
    /// 即 `p1 = n ∩ b`, `p2 = n ∩ a`, `p3 = m ∩ a`, `p4 = m ∩ b`
    /// 构成的两个骈点为 `{p1, p3}` 与 `{p2, p4}`，由 `Qdot::from_ddot2` 组合。
    #[inline]
    pub fn from_x_x_intersect(xa: XLine, xb: XLine) -> Qdot {
        let m = xa.lm();
        let n = xa.ln();
        let a = xb.lm();
        let b = xb.ln();
        let p1 = n.meet(b);
        let p2 = n.meet(a);
        let p3 = m.meet(a);
        let p4 = m.meet(b);
        Qdot::from_ddot2(Ddot::new(p1, p3), Ddot::new(p2, p4))
    }

    /// 作为“一对骈点” `{dD1, dD2}` 的无序射影近似相等。
    #[inline]
    pub fn approx_eq(&self, other: &Qdot, eps: f64) -> bool {
        let (a1, a2) = (self.ddot_1(), self.ddot_2());
        let (b1, b2) = (other.ddot_1(), other.ddot_2());
        (a1.approx_eq(&b1, eps) && a2.approx_eq(&b2, eps))
            || (a1.approx_eq(&b2, eps) && a2.approx_eq(&b1, eps))
    }
}

impl fmt::Display for Qdot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Qdot:(({} ~ {}) | ({} ~ {}))",
            self.p, self.q, self.m, self.n,
        )
    }
}

impl fmt::Debug for Qdot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Qdot:(({} ~ {}) | ({} ~ {}))",
            self.p, self.q, self.m, self.n,
        )
    }
}
