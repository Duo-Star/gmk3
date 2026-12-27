// src/monkey/conic_param.rs
//! 圆锥曲线参数的外层角度转发层。
//!
//! 几何内核 [`crate::pakoo_forest::geo::Conic`] 仍使用射影参数 `t = tan θ`
//! （`point_at_f64(t)` / `nearest_param()` 返回 `tan θ`）；本模块不改内核，
//! 只在外层统一把参数解释为弧度角 `θ`，并在送入内核前执行一次 `tan` 转发。
//!
//! - 角度以弧度计，`tan` 自带周期 π（`θ` 与 `θ + kπ` 指向同一点）；
//! - `nearest_theta` 返回规范到 `[0, π)` 的最近点角度；
//! - 直线参数不走本层，仍使用 [`crate::pakoo_forest::geo::Line`] 的线性参数 `t`。

use crate::pakoo_forest::geo::{Conic, Dot};

/// 与内核方法表一致的求值精度。
pub const PARAM_EPS: f64 = 1e-12;

/// 外层角度参数 `θ`（弧度）→ 内核射影参数 `t = tan θ`。
///
/// `tan` 的周期 π 是预期行为；不在此处做周期归一化。
#[inline]
pub fn theta_to_t(theta: f64) -> f64 {
    theta.tan()
}

/// 内核射影参数 `t` → 外层规范角度 `θ ∈ [0, π)`。
#[inline]
pub fn t_to_theta(t: f64) -> f64 {
    let theta = t.atan();
    let theta = if theta < 0.0 {
        theta + std::f64::consts::PI
    } else {
        theta
    };
    if theta >= std::f64::consts::PI || theta == 0.0 {
        0.0
    } else {
        theta
    }
}

/// 按外层角度参数 `θ`（弧度）取曲线上的点。
///
/// 通过 [`theta_to_t`] 做 `tan` 转发后调用内核 `point_at_f64`。
#[inline]
pub fn point_at_theta(conic: &Conic, theta: f64) -> Dot {
    conic.point_at_f64(theta_to_t(theta), PARAM_EPS)
}

/// 曲线上离 `target` 最近点的外层角度参数 `θ ∈ [0, π)`。
///
/// 调用内核 `nearest_param` 得到 `t = tan θ`，再经 [`t_to_theta`] 转回角度。
#[inline]
pub fn nearest_theta(conic: &Conic, target: &Dot) -> Option<f64> {
    let t = conic.nearest_param(target, PARAM_EPS)?;
    let theta = t_to_theta(t);
    theta.is_finite().then_some(theta)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey::method::method_by_name;
    use crate::monkey::{Arg, Monkey};

    #[test]
    fn theta_to_t_and_point_at_theta_match_kernel_t() {
        let mut m = Monkey::new();
        let a = m.add(
            method_by_name("d_xy_f_f").unwrap(),
            vec![Arg::Lit(0.0), Arg::Lit(0.0)],
        )[0];
        let b = m.add(
            method_by_name("d_xy_f_f").unwrap(),
            vec![Arg::Lit(2.0), Arg::Lit(0.0)],
        )[0];
        let c = m.add(
            method_by_name("c_circle_cp_d_d").unwrap(),
            vec![Arg::Id(a), Arg::Id(b)],
        )[0];
        m.solve();
        let Some(crate::monkey::GeoObject::Conic(conic)) = m.value_of(c).copied() else {
            panic!("应为圆");
        };

        for theta in [0.0_f64, 0.3, 0.93, std::f64::consts::FRAC_PI_2, 2.4, -0.7] {
            let by_theta = point_at_theta(&conic, theta);
            let by_kernel = conic.point_at_f64(theta.tan(), PARAM_EPS);
            assert!(
                by_theta.approx_eq(&by_kernel, 1e-12),
                "角度点应与 tan 转发后的内核点一致: θ={theta}"
            );
        }

        // tan 周期 π：θ 与 θ+π 是同一个点。
        let p0 = point_at_theta(&conic, 0.4);
        let p1 = point_at_theta(&conic, 0.4 + std::f64::consts::PI);
        assert!(p0.approx_eq(&p1, 1e-12));

        // 方法 d_param_c_f 的实数参数按角度解释，经 tan 转发到内核。
        let theta = 0.7;
        let p_id = m.add(
            method_by_name("d_param_c_f").unwrap(),
            vec![Arg::Id(c), Arg::Lit(theta)],
        )[0];
        m.solve();
        let Some(crate::monkey::GeoObject::Dot(p_theta)) = m.value_of(p_id).copied() else {
            panic!("应为曲线上的点");
        };
        assert!(p_theta.approx_eq(&point_at_theta(&conic, theta), 1e-12));
        let p_raw = conic.point_at_f64(theta, PARAM_EPS);
        assert!(
            !p_theta.approx_eq(&p_raw, 1e-9),
            "d_param_c_f 应把输入当角度 θ 并做 tan 转发，而不是直接当内核 t"
        );
    }

    #[test]
    fn nearest_theta_is_canonical_and_round_trips() {
        let mut m = Monkey::new();
        let a = m.add(
            method_by_name("d_xy_f_f").unwrap(),
            vec![Arg::Lit(0.0), Arg::Lit(0.0)],
        )[0];
        let b = m.add(
            method_by_name("d_xy_f_f").unwrap(),
            vec![Arg::Lit(3.0), Arg::Lit(0.0)],
        )[0];
        let c = m.add(
            method_by_name("c_circle_cp_d_d").unwrap(),
            vec![Arg::Id(a), Arg::Id(b)],
        )[0];
        m.solve();
        let Some(crate::monkey::GeoObject::Conic(conic)) = m.value_of(c).copied() else {
            panic!("应为圆");
        };

        for theta in [0.1_f64, 0.8, 1.55, 2.2, 3.0] {
            let target = point_at_theta(&conic, theta);
            let nearest = nearest_theta(&conic, &target).expect("应有最近点角度");
            assert!((0.0..std::f64::consts::PI).contains(&nearest));
            let p = point_at_theta(&conic, nearest);
            assert!(
                (p.to_affine_f64().unwrap().0 - target.to_affine_f64().unwrap().0).abs() < 1e-6
                    && (p.to_affine_f64().unwrap().1 - target.to_affine_f64().unwrap().1).abs()
                        < 1e-6,
                "θ={theta} nearest={nearest}"
            );
            assert!(
                (nearest - theta).abs() < 1e-5
                    || ((nearest - theta).abs() - std::f64::consts::PI).abs() < 1e-5
            );
        }
    }
}
