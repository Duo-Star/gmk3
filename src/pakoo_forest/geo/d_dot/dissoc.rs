// src/pakoo_forest/geo/d_dot/dissoc.rs
//! 消骈：从无序骈点中排除一个已知点，取出另一个点。
//!
//! 骈点 `{P, Q}` 本身不区分两个分点；若已知其中一个点 `R`，用距离判定
//! `R` 更接近谁：近的那个视为与 `R` 重合而排除，输出远的那个。
//! 距离相等时固定排除 `P`（输出 `Q`），保证确定性。

use super::d_dot::Ddot;
use crate::pakoo_forest::geo::Dot;

impl Ddot {
    /// 消骈：排除离 `known` 较近的分点，返回较远的那个分点。
    ///
    /// 用 [`Dot::distance_f64`] 比较；无穷远 / 复点会自然得到非有限距离，
    /// 比较结果仍然确定，不做任何回退。
    #[must_use]
    pub fn dissoc_excl(&self, known: &Dot) -> Dot {
        let dp = self.p().distance_f64(known);
        let dq = self.q().distance_f64(known);
        if dp <= dq {
            self.q()
        } else {
            self.p()
        }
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
    fn excludes_the_nearer_point() {
        let p = Dot::from_affine_f64(0.0, 0.0);
        let q = Dot::from_affine_f64(10.0, 0.0);
        let dd = Ddot::new(p, q);

        assert!(dot_eq(dd.dissoc_excl(&Dot::from_affine_f64(1.0, 0.0)), q));
        assert!(dot_eq(dd.dissoc_excl(&Dot::from_affine_f64(9.0, 0.0)), p));
    }

    #[test]
    fn tie_excludes_first_point() {
        // 已知点在中点：等距时确定性排除 p，输出 q。
        let p = Dot::from_affine_f64(0.0, 0.0);
        let q = Dot::from_affine_f64(10.0, 0.0);
        let dd = Ddot::new(p, q);
        assert!(dot_eq(dd.dissoc_excl(&Dot::from_affine_f64(5.0, 0.0)), q));
    }

    #[test]
    fn works_on_conic_line_intersection() {
        // 单位圆与 y = 0 交于 (±1, 0)，已知 (1,0) 时消骈应得 (-1,0)。
        let dd = crate::pakoo_forest::geo::Conic::UNIT_CIRCLE
            .intersect_line(&crate::pakoo_forest::geo::Line::from_f64s(0.0, 1.0, 0.0));
        let known = Dot::from_affine_f64(1.0, 0.0);
        let other = dd.dissoc_excl(&known);
        assert!(dot_eq(other, Dot::from_affine_f64(-1.0, 0.0)));
    }
}
