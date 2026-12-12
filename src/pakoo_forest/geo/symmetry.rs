// src/pakoo_forest/geo/symmetry.rs
//! 点 / 直线 / 圆锥曲线关于点或直线的对称（中心对称与镜像反射）。
//!
//! 统一用齐次 3×3 矩阵 `H` 处理：
//!
//! - 点：`x' = H x`
//! - 直线（协变）：`l' = H⁻ᵀ l`
//! - 圆锥曲线：`Q' = H⁻ᵀ Q H⁻¹`
//!
//! 关于点 `C = (cx:cy:cz)` 的中心对称是仿射映射 `x' = 2C − x`；
//! 关于直线 `l = (a:b:c)` 的反射是 `x' = x − 2·(a x + b y + c)/(a²+b²)·(a,b)`。
//!
//! # 退化输入
//!
//! 这里不做任何“算不出来就回退”的分支。中心在无穷远、轴为无穷远／零直线时
//! `H` 自然奇异；直线／曲线变换用伴随矩阵 `adj(H)` 代替真逆
//! （`H⁻ᵀ ∝ adj(H)ᵀ`、`H⁻ᵀ Q H⁻¹ ∝ adj(H)ᵀ Q adj(H)`），
//! 于是退化会自然传播成零对象／退化对象，由下游一起崩坏。

use crate::pakoo_forest::calc::{Complex, Mat3C};
use crate::pakoo_forest::geo::Conic;
use crate::pakoo_forest::geo::Dot;
use crate::pakoo_forest::geo::Line;

const TWO: Complex = Complex::from_f64(2.0);

/// 关于点 `center` 的中心对称矩阵。
fn about_point_matrix(center: Dot) -> Mat3C {
    let c = center.p.v;
    Mat3C::new([
        [-c[2], Complex::ZERO, c[0] * TWO],
        [Complex::ZERO, -c[2], c[1] * TWO],
        [Complex::ZERO, Complex::ZERO, c[2]],
    ])
}

/// 关于直线 `axis` 的反射矩阵。
fn about_line_matrix(axis: Line) -> Mat3C {
    let l = axis.to_cov3c().v;
    let (a, b, c) = (l[0], l[1], l[2]);
    let s = a * a + b * b;
    Mat3C::new([
        [s - TWO * a * a, -TWO * a * b, -TWO * a * c],
        [-TWO * a * b, s - TWO * b * b, -TWO * b * c],
        [Complex::ZERO, Complex::ZERO, s],
    ])
}

fn transform_point(h: &Mat3C, p: Dot) -> Dot {
    Dot::from_vec3c(h.mul_vec(p.p))
}

fn transform_line(h: &Mat3C, l: Line) -> Line {
    // H⁻ᵀ l ∝ adj(H)ᵀ l；H 奇异时自然得到零 / 退化直线。
    let adj = h.adjugate();
    let v = adj.transpose().mul_vec(l.to_cov3c().transpose());
    Line::from_cov3c(v.transpose())
}

fn transform_conic(h: &Mat3C, q: Conic) -> Conic {
    // H⁻ᵀ Q H⁻¹ ∝ adj(H)ᵀ Q adj(H)；H 奇异时自然得到零 / 退化曲线。
    let adj = h.adjugate();
    let m = adj.transpose().mul(&q.to_mat3c()).mul(&adj);
    Conic::from_matrix(m)
}

/// 点 `p` 关于点 `center` 的对称点。
pub fn point_about_point(p: Dot, center: Dot) -> Dot {
    transform_point(&about_point_matrix(center), p)
}

/// 点 `p` 关于直线 `axis` 的对称点。
pub fn point_about_line(p: Dot, axis: Line) -> Dot {
    transform_point(&about_line_matrix(axis), p)
}

/// 直线 `l` 关于点 `center` 的对称直线。
pub fn line_about_point(l: Line, center: Dot) -> Line {
    transform_line(&about_point_matrix(center), l)
}

/// 直线 `l` 关于直线 `axis` 的对称直线。
pub fn line_about_line(l: Line, axis: Line) -> Line {
    transform_line(&about_line_matrix(axis), l)
}

/// 圆锥曲线 `q` 关于点 `center` 的对称曲线（中心对称）。
pub fn conic_about_point(q: Conic, center: Dot) -> Conic {
    transform_conic(&about_point_matrix(center), q)
}

/// 圆锥曲线 `q` 关于直线 `axis` 的对称曲线（镜像）。
pub fn conic_about_line(q: Conic, axis: Line) -> Conic {
    transform_conic(&about_line_matrix(axis), q)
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
    fn point_about_origin_and_point() {
        let p = Dot::from_affine_f64(2.0, 3.0);
        assert!(dot_eq(
            point_about_point(p, Dot::from_affine_f64(0.0, 0.0)),
            Dot::from_affine_f64(-2.0, -3.0)
        ));
        assert!(dot_eq(
            point_about_point(p, Dot::from_affine_f64(1.0, 1.0)),
            Dot::from_affine_f64(0.0, -1.0)
        ));
    }

    #[test]
    fn point_about_line_reflects() {
        // 关于 x = 1 反射：(0,0) -> (2,0)
        let axis = Line::from_f64s(1.0, 0.0, -1.0);
        assert!(dot_eq(
            point_about_line(Dot::from_affine_f64(0.0, 0.0), axis),
            Dot::from_affine_f64(2.0, 0.0)
        ));
        // 轴上的点不动。
        assert!(dot_eq(
            point_about_line(Dot::from_affine_f64(1.0, 5.0), axis),
            Dot::from_affine_f64(1.0, 5.0)
        ));
    }

    #[test]
    fn line_about_point_and_line() {
        let l = Line::from_f64s(1.0, 0.0, -1.0); // x = 1
        let about_origin = line_about_point(l, Dot::from_affine_f64(0.0, 0.0));
        assert!(about_origin.approx_eq(&Line::from_f64s(1.0, 0.0, 1.0), 1e-9));

        let about_y_axis = line_about_line(l, Line::Y_AXIS);
        assert!(about_y_axis.approx_eq(&Line::from_f64s(1.0, 0.0, 1.0), 1e-9));
    }

    #[test]
    fn conic_about_point_keeps_circle() {
        let c = conic_about_point(Conic::UNIT_CIRCLE, Dot::from_affine_f64(0.0, 0.0));
        assert!(c.approx_eq(&Conic::UNIT_CIRCLE, 1e-9));
    }

    #[test]
    fn conic_about_line_moves_center() {
        // 单位圆关于 x = 1 反射：圆心 (0,0) -> (2,0)，半径不变。
        let c = conic_about_line(Conic::UNIT_CIRCLE, Line::from_f64s(1.0, 0.0, -1.0));
        let center = c.conic_center();
        assert!(dot_eq(center, Dot::from_affine_f64(2.0, 0.0)));
        // 圆过 (1,0) 与 (3,0)。
        assert!(c.contains(&Dot::from_affine_f64(1.0, 0.0), 1e-9));
        assert!(c.contains(&Dot::from_affine_f64(3.0, 0.0), 1e-9));
    }

    #[test]
    fn degenerate_inputs_propagate_naturally() {
        let p = Dot::from_affine_f64(2.0, 3.0);

        // 中心在无穷远：点被压到无穷远，而不是保持原样。
        let at_inf = point_about_point(p, Dot::from_f64s(1.0, 0.0, 0.0));
        assert_eq!(at_inf.p.v[2], Complex::ZERO, "应落在无穷远");

        // 轴为无穷远直线：矩阵为零，点塌成零对象。
        assert!(point_about_line(p, Line::INF).p.is_zero());

        // 直线／曲线同样自然塌成零对象。
        let l = Line::from_f64s(1.0, 0.0, -1.0);
        assert!(line_about_line(l, Line::INF).is_zero());
        assert!(
            conic_about_line(Conic::UNIT_CIRCLE, Line::INF).is_zero(),
            "零矩阵应把曲线压成零曲线"
        );
    }
}
