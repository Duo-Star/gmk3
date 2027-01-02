// src/monkey/method.rs
//! 几何方法对接口：IR 与计算库（`pakoo_forest`）之间的唯一接口表。
//!
//! # 命令名规范
//!
//! `<输出类型码...>_<动词>_<参数类型码...>`，每个类型码用 `_` 分隔，支持多输出：
//!
//! | 码 | 类型 | 码 | 类型 |
//! |---|---|---|---|
//! | `f` | f64 字面量 | `l` | Line |
//! | `b` | bool | `x` | XLine |
//! | `d` | Dot | `dd` | DDot |
//! | `c` | Conic | `qd` | QDot |
//! | | | `dx` | DXLine |
//!
//! 例：`d_xy_f_f`（自由点）、`x_polar_c_dd`（骈点极线）、
//! `d_d_ins_c_l`（多输出：圆锥曲线与直线交点的两个点）。
//!
//! `.gmk` 只认规范名；UI 通过 `alias_zh` / `alias_en` 显示简短精确的方法说明，
//! 通过 `explain_zh` / `explain_en` 生成构造解释，
//! 通过 `outs` / `ins` 查询输入输出参数类型（用于工具过滤与参数槽提示）。
//!
//! # 无错误约定
//!
//! 几何构造在射影意义下是**全函数**：任何构造都产出有定义的几何对象
//! （可能重合、退化或为零对象），因此 `eval` 不包装 `Result`、没有错误分支。
//! 实参类型错配只可能是内部编程错误（解析/变更接口已做签名校验），
//! 防御性下转型以 `unreachable!` 断言。

use crate::lang::Lang;
use crate::monkey::{GeoKind, GeoObject};
use crate::pakoo_forest::calc::{Complex, Mat3C};
use crate::pakoo_forest::geo::symmetry;
use crate::pakoo_forest::geo::{Conic, DXLine, Ddot, Dot, Line, Qdot, TLine, Tcir, Tdot, XLine};

/// 求值期实参（已由解算器解析）。
pub enum ArgValue<'a> {
    Ref(&'a GeoObject),
    Lit(f64),
}

/// 参数槽类型。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ParamKind {
    /// 对象引用，限定类型。
    Ref(GeoKind),
    /// 实数标量参数（类型码 `f`，f64）：实数字面量、`T!` 或输出为实数的对象引用。
    Float,
}

/// 方法定义：`.gmk` 规范名 + 签名 + 求值函数 + UI 元数据。
pub struct MethodDef {
    pub name: &'static str,
    /// 输出类型序列（通常 1 个；多输出方法可多个）。
    pub outs: &'static [GeoKind],
    /// 输入参数类型序列（UI 按槽提示需要什么）。
    pub ins: &'static [ParamKind],
    /// 中文别名（UI 显示的方法说明，简短精确）。
    pub alias_zh: &'static str,
    /// 英文别名。
    pub alias_en: &'static str,
    /// 中文构造解释模板：`[out N]` / `[in N]` 为占位符。
    pub explain_zh: &'static str,
    /// 英文构造解释模板。
    pub explain_en: &'static str,
    /// 对接计算库的实现（全函数，返回与 `outs` 等长的对象序列）。
    pub eval: fn(&[ArgValue<'_>]) -> Vec<GeoObject>,
}

/// 注册表下标。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct MethodId(pub u16);

impl MethodId {
    #[inline]
    pub fn def(self) -> &'static MethodDef {
        &METHODS[self.0 as usize]
    }
}

impl MethodDef {
    /// 当前界面语言下的方法别名。
    #[inline]
    pub fn alias(&self, lang: Lang) -> &'static str {
        if lang == Lang::En {
            self.alias_en
        } else {
            self.alias_zh
        }
    }

    /// 当前界面语言下的构造解释模板。
    #[inline]
    pub fn explain(&self, lang: Lang) -> &'static str {
        if lang == Lang::En {
            self.explain_en
        } else {
            self.explain_zh
        }
    }
}

/// 由规范名查方法。
pub fn method_by_name(name: &str) -> Option<MethodId> {
    METHODS
        .iter()
        .position(|m| m.name == name)
        .map(|i| MethodId(i as u16))
}

// ---------------------------------------------------------------------------
// 防御性下转型（解析 / 变更接口已做签名校验，错配即内部编程错误）
// ---------------------------------------------------------------------------

/// 单输出包装。
#[inline]
fn one(g: GeoObject) -> Vec<GeoObject> {
    vec![g]
}

#[inline]
fn lit(args: &[ArgValue<'_>], i: usize) -> f64 {
    match args[i] {
        ArgValue::Lit(x) => x,
        ArgValue::Ref(GeoObject::Float(x)) => *x,
        _ => unreachable!("签名校验保证实参类型"),
    }
}

#[inline]
fn dot(args: &[ArgValue<'_>], i: usize) -> Dot {
    match args[i] {
        ArgValue::Ref(GeoObject::Dot(d)) => *d,
        _ => unreachable!("签名校验保证实参类型"),
    }
}

#[inline]
fn line(args: &[ArgValue<'_>], i: usize) -> Line {
    match args[i] {
        ArgValue::Ref(GeoObject::Line(l)) => *l,
        _ => unreachable!("签名校验保证实参类型"),
    }
}

#[inline]
fn conic(args: &[ArgValue<'_>], i: usize) -> Conic {
    match args[i] {
        ArgValue::Ref(GeoObject::Conic(c)) => *c,
        _ => unreachable!("签名校验保证实参类型"),
    }
}

#[inline]
fn ddot(args: &[ArgValue<'_>], i: usize) -> Ddot {
    match args[i] {
        ArgValue::Ref(GeoObject::Ddot(x)) => *x,
        _ => unreachable!("签名校验保证实参类型"),
    }
}

#[inline]
fn qdot(args: &[ArgValue<'_>], i: usize) -> Qdot {
    match args[i] {
        ArgValue::Ref(GeoObject::Qdot(x)) => *x,
        _ => unreachable!("签名校验保证实参类型"),
    }
}

#[inline]
fn xline(args: &[ArgValue<'_>], i: usize) -> XLine {
    match args[i] {
        ArgValue::Ref(GeoObject::XLine(x)) => *x,
        _ => unreachable!("签名校验保证实参类型"),
    }
}

#[inline]
fn dxline(args: &[ArgValue<'_>], i: usize) -> DXLine {
    match args[i] {
        ArgValue::Ref(GeoObject::DXLine(x)) => *x,
        _ => unreachable!("签名校验保证实参类型"),
    }
}

#[inline]
fn tdot(args: &[ArgValue<'_>], i: usize) -> Tdot {
    match args[i] {
        ArgValue::Ref(GeoObject::Tdot(x)) => *x,
        _ => unreachable!("签名校验保证实参类型"),
    }
}

#[inline]
fn tline(args: &[ArgValue<'_>], i: usize) -> TLine {
    match args[i] {
        ArgValue::Ref(GeoObject::TLine(x)) => *x,
        _ => unreachable!("签名校验保证实参类型"),
    }
}

#[inline]
fn tcir(args: &[ArgValue<'_>], i: usize) -> Tcir {
    match args[i] {
        ArgValue::Ref(GeoObject::Tcir(x)) => *x,
        _ => unreachable!("签名校验保证实参类型"),
    }
}

/// 汆点垂心：有限实三角形优先用仿射代数公式，
/// 不在齐次空间里连乘垂线再求交，避免接近退化时齐次代表元整体缩到极小。
///
/// 对 A、B、C，垂心 H 满足两条高线方程
/// `H·(C−B) = A·(C−B)` 与 `H·(A−C) = B·(A−C)`，
/// 直接解 2×2 线性方程组；非有限 / 复点 / 共线时回退内核的全函数射影构造。
fn orthocenter_td(td: Tdot) -> Dot {
    let [p, q, r] = td.dots();
    if let (Some((px, py)), Some((qx, qy)), Some((rx, ry))) =
        (p.to_affine_f64(), q.to_affine_f64(), r.to_affine_f64())
    {
        let ux = rx - qx;
        let uy = ry - qy;
        let wx = px - rx;
        let wy = py - ry;
        let det = ux * wy - uy * wx;
        let scale = (ux * ux + uy * uy).sqrt() * (wx * wx + wy * wy).sqrt();
        if det.is_finite() && scale.is_finite() && scale > 0.0 && det.abs() > 1e-12 * scale {
            let rhs1 = px * ux + py * uy;
            let rhs2 = qx * wx + qy * wy;
            let hx = (rhs1 * wy - uy * rhs2) / det;
            let hy = (ux * rhs2 - rhs1 * wx) / det;
            if hx.is_finite() && hy.is_finite() {
                return Dot::from_f64s(hx, hy, 1.0);
            }
        }
    }
    let fallback = td.orthocenter();
    fallback.normalize().unwrap_or(fallback)
}

#[inline]
fn bool_arg(args: &[ArgValue<'_>], i: usize) -> bool {
    match args[i] {
        ArgValue::Ref(GeoObject::Bool(x)) => *x,
        _ => unreachable!("签名校验保证实参类型"),
    }
}

use GeoKind::{
    Bool as KB, Conic as KC, DXLine as KDXL, Ddot as KDD, Dot as KD, Float as KF, Line as KL,
    Qdot as KQ, TLine as KTL, Tcir as KTC, Tdot as KTD, XLine as KXL,
};
use ParamKind::{Float as PLit, Ref as PRef};

/// 谓词方法的统一容差（DSL 层固定值；内核仍可显式传入其他容差）。
const PRED_EPS: f64 = 1e-9;

// ---------------------------------------------------------------------------
// 注册表（对接计算库；新增方法在此追加，计算库函数需先存在）
// ---------------------------------------------------------------------------

pub static METHODS: &[MethodDef] = &[
    // ---- 点 ----
    MethodDef {
        name: "d_xy_f_f",
        outs: &[KD],
        ins: &[PLit, PLit],
        alias_zh: "点",
        alias_en: "Point",
        explain_zh: "[out 0] 是点",
        explain_en: "[out 0] is a point",
        eval: |args| {
            one(GeoObject::Dot(Dot::from_affine_f64(
                lit(args, 0),
                lit(args, 1),
            )))
        },
    },
    MethodDef {
        name: "d_xyz_f_f_f",
        outs: &[KD],
        ins: &[PLit, PLit, PLit],
        alias_zh: "齐次点",
        alias_en: "Homogeneous point",
        explain_zh: "[out 0] 是由齐次坐标 [in 0] : [in 1] : [in 2] 定义的点",
        explain_en: "[out 0] is the point defined by homogeneous coordinates [in 0] : [in 1] : [in 2]",
        eval: |args| {
            one(GeoObject::Dot(Dot::from_f64s(
                lit(args, 0),
                lit(args, 1),
                lit(args, 2),
            )))
        },
    },
    MethodDef {
        name: "d_cxyz_f_f_f_f_f_f",
        outs: &[KD],
        ins: &[PLit, PLit, PLit, PLit, PLit, PLit],
        alias_zh: "复齐次点",
        alias_en: "Complex homogeneous point",
        explain_zh: "[out 0] 是由复齐次坐标 ([in 0]+[in 1]i : [in 2]+[in 3]i : [in 4]+[in 5]i) 定义的点",
        explain_en: "[out 0] is the point defined by complex homogeneous coordinates ([in 0]+[in 1]i : [in 2]+[in 3]i : [in 4]+[in 5]i)",
        eval: |args| {
            one(GeoObject::Dot(Dot::new(
                Complex::new(lit(args, 0), lit(args, 1)),
                Complex::new(lit(args, 2), lit(args, 3)),
                Complex::new(lit(args, 4), lit(args, 5)),
            )))
        },
    },
    MethodDef {
        name: "d_meet_l_l",
        outs: &[KD],
        ins: &[PRef(KL), PRef(KL)],
        alias_zh: "两线交点",
        alias_en: "Intersection of two lines",
        explain_zh: "[out 0] 是 [in 0] 与 [in 1] 的交点",
        explain_en: "[out 0] is the intersection of [in 0] and [in 1]",
        eval: |args| one(GeoObject::Dot(line(args, 0).meet(line(args, 1)))),
    },
    MethodDef {
        name: "d_mid_d_d",
        outs: &[KD],
        ins: &[PRef(KD), PRef(KD)],
        alias_zh: "中点",
        alias_en: "Midpoint",
        explain_zh: "[out 0] 是 [in 0] 与 [in 1] 的中点",
        explain_en: "[out 0] is the midpoint of [in 0] and [in 1]",
        eval: |args| one(GeoObject::Dot(dot(args, 0).mid(&dot(args, 1)))),
    },
    MethodDef {
        name: "d_param_c_f",
        outs: &[KD],
        ins: &[PRef(KC), PLit],
        alias_zh: "曲线上点",
        alias_en: "Point on conic by parameter",
        explain_zh: "[out 0] 是曲线 [in 0] 上角度参数 [in 1]（弧度，经 tan 转发）对应的点",
        explain_en: "[out 0] is the point on conic [in 0] at angle [in 1] (radians, forwarded via tan)",
        eval: |args| {
            one(GeoObject::Dot(crate::monkey::conic_param::point_at_theta(
                &conic(args, 0),
                lit(args, 1),
            )))
        },
    },
    MethodDef {
        name: "d_onl_l_f",
        outs: &[KD],
        ins: &[PRef(KL), PLit],
        alias_zh: "直线上点",
        alias_en: "Point on line by parameter",
        explain_zh: "[out 0] 是直线 [in 0] 上的参数点",
        explain_en: "[out 0] is a parametric point on line [in 0]",
        eval: |args| one(GeoObject::Dot(line(args, 0).point_at(lit(args, 1)))),
    },
    MethodDef {
        name: "d_inf_l",
        outs: &[KD],
        ins: &[PRef(KL)],
        alias_zh: "直线无穷远点",
        alias_en: "Point at infinity of line",
        explain_zh: "[out 0] 是直线 [in 0] 的方向无穷远点",
        explain_en: "[out 0] is the point at infinity in the direction of line [in 0]",
        eval: |args| one(GeoObject::Dot(line(args, 0).inf_point())),
    },
    MethodDef {
        name: "d_center_c",
        outs: &[KD],
        ins: &[PRef(KC)],
        alias_zh: "曲线中心",
        alias_en: "Center of conic",
        explain_zh: "[out 0] 是曲线 [in 0] 的中心",
        explain_en: "[out 0] is the center of conic [in 0]",
        eval: |args| one(GeoObject::Dot(conic(args, 0).conic_center())),
    },
    MethodDef {
        name: "d_center_dd",
        outs: &[KD],
        ins: &[PRef(KDD)],
        alias_zh: "骈点中心",
        alias_en: "Center of DuDot",
        explain_zh: "[out 0] 是骈点 [in 0] 的中心",
        explain_en: "[out 0] is the center of DuDot [in 0]",
        eval: |args| one(GeoObject::Dot(ddot(args, 0).center())),
    },
    MethodDef {
        name: "d_center_x",
        outs: &[KD],
        ins: &[PRef(KXL)],
        alias_zh: "交叉直线中心",
        alias_en: "Center of CrossLine",
        explain_zh: "[out 0] 是交叉直线 [in 0] 的自交点",
        explain_en: "[out 0] is the intersection of CrossLine [in 0]",
        eval: |args| one(GeoObject::Dot(xline(args, 0).center())),
    },
    MethodDef {
        name: "d_center_qd",
        outs: &[KD],
        ins: &[PRef(KQ)],
        alias_zh: "合点中心",
        alias_en: "Center of QuDot",
        explain_zh: "[out 0] 是合点 [in 0] 的中心",
        explain_en: "[out 0] is the center of QuDot [in 0]",
        eval: |args| one(GeoObject::Dot(qdot(args, 0).center())),
    },
    MethodDef {
        name: "dd_center_dx",
        outs: &[KDD],
        ins: &[PRef(KDXL)],
        alias_zh: "骈叉线骈中心",
        alias_en: "Center of DuCrossLine",
        explain_zh: "[out 0] 是骈叉线 [in 0] 的两个中心组成的骈点",
        explain_en: "[out 0] is the pair of centers of DuCrossLine [in 0]",
        eval: |args| one(GeoObject::Ddot(dxline(args, 0).center())),
    },
    MethodDef {
        name: "d_radcenter_c_c_c",
        outs: &[KD],
        ins: &[PRef(KC), PRef(KC), PRef(KC)],
        alias_zh: "三圆根心",
        alias_en: "Radical center",
        explain_zh: "[out 0] 是三圆 [in 0]、[in 1]、[in 2] 的根心",
        explain_en: "[out 0] is the radical center of the three circles [in 0], [in 1], [in 2]",
        eval: |args| {
            one(GeoObject::Dot(
                conic(args, 0).circle_radical_center(&conic(args, 1), &conic(args, 2)),
            ))
        },
    },
    MethodDef {
        name: "d_asdot_c",
        outs: &[KD],
        ins: &[PRef(KC)],
        alias_zh: "曲线退化为点",
        alias_en: "Degenerate point",
        explain_zh: "[out 0] 是被视为退化曲线 [in 0] 的点",
        explain_en: "[out 0] is the degenerate point of conic [in 0]",
        eval: |args| one(GeoObject::Dot(conic(args, 0).as_dot())),
    },
    MethodDef {
        name: "d_conj_d",
        outs: &[KD],
        ins: &[PRef(KD)],
        alias_zh: "点共轭点",
        alias_en: "Conjugate point",
        explain_zh: "[out 0] 是点 [in 0] 的共轭点",
        explain_en: "[out 0] is the conjugate of point [in 0]",
        eval: |args| one(GeoObject::Dot(dot(args, 0).conj())),
    },
    MethodDef {
        name: "d_symm_d_d",
        outs: &[KD],
        ins: &[PRef(KD), PRef(KD)],
        alias_zh: "点对点对称点",
        alias_en: "Reflect point in point",
        explain_zh: "[out 0] 是点 [in 0] 关于点 [in 1] 的对称点",
        explain_en: "[out 0] is the reflection of point [in 0] in point [in 1]",
        eval: |args| {
            one(GeoObject::Dot(symmetry::point_about_point(
                dot(args, 0),
                dot(args, 1),
            )))
        },
    },
    MethodDef {
        name: "d_symm_d_l",
        outs: &[KD],
        ins: &[PRef(KD), PRef(KL)],
        alias_zh: "点对线对称点",
        alias_en: "Reflect point in line",
        explain_zh: "[out 0] 是点 [in 0] 关于直线 [in 1] 的对称点",
        explain_en: "[out 0] is the reflection of point [in 0] in line [in 1]",
        eval: |args| {
            one(GeoObject::Dot(symmetry::point_about_line(
                dot(args, 0),
                line(args, 1),
            )))
        },
    },
    // ---- 直线 ----
    MethodDef {
        name: "l_join_d_d",
        outs: &[KL],
        ins: &[PRef(KD), PRef(KD)],
        alias_zh: "两点连线",
        alias_en: "Line through two points",
        explain_zh: "[out 0] 是过 [in 0] 与 [in 1] 的直线",
        explain_en: "[out 0] is the line through [in 0] and [in 1]",
        eval: |args| one(GeoObject::Line(dot(args, 0).join(dot(args, 1)))),
    },
    MethodDef {
        name: "l_abc_f_f_f",
        outs: &[KL],
        ins: &[PLit, PLit, PLit],
        alias_zh: "齐次直线",
        alias_en: "Line by coefficients",
        explain_zh: "[out 0] 是由系数 [in 0]·x + [in 1]·y + [in 2]·z = 0 定义的直线",
        explain_en: "[out 0] is the line defined by [in 0]·x + [in 1]·y + [in 2]·z = 0",
        eval: |args| {
            one(GeoObject::Line(Line::from_f64s(
                lit(args, 0),
                lit(args, 1),
                lit(args, 2),
            )))
        },
    },
    MethodDef {
        name: "l_par_d_l",
        outs: &[KL],
        ins: &[PRef(KD), PRef(KL)],
        alias_zh: "过点平行线",
        alias_en: "Parallel line through point",
        explain_zh: "[out 0] 是过点 [in 0] 且平行于直线 [in 1] 的直线",
        explain_en: "[out 0] is the line through point [in 0] parallel to line [in 1]",
        eval: |args| {
            one(GeoObject::Line(
                line(args, 1).parallel_through(&dot(args, 0)),
            ))
        },
    },
    MethodDef {
        name: "l_perp_d_l",
        outs: &[KL],
        ins: &[PRef(KD), PRef(KL)],
        alias_zh: "过点垂线",
        alias_en: "Perpendicular line through point",
        explain_zh: "[out 0] 是过点 [in 0] 且垂直于直线 [in 1] 的直线",
        explain_en: "[out 0] is the line through point [in 0] perpendicular to line [in 1]",
        eval: |args| {
            one(GeoObject::Line(
                line(args, 1).perpendicular_through(&dot(args, 0)),
            ))
        },
    },
    MethodDef {
        name: "l_polar_d_c",
        outs: &[KL],
        ins: &[PRef(KD), PRef(KC)],
        alias_zh: "极线",
        alias_en: "Polar",
        explain_zh: "[out 0] 是点 [in 0] 关于曲线 [in 1] 的极线",
        explain_en: "[out 0] is the polar of point [in 0] with respect to conic [in 1]",
        eval: |args| one(GeoObject::Line(conic(args, 1).polar(&dot(args, 0)))),
    },
    MethodDef {
        name: "d_polar_l_c",
        outs: &[KD],
        ins: &[PRef(KL), PRef(KC)],
        alias_zh: "极点",
        alias_en: "Pole of line",
        explain_zh: "[out 0] 是直线 [in 0] 关于曲线 [in 1] 的极点",
        explain_en: "[out 0] is the pole of line [in 0] with respect to conic [in 1]",
        eval: |args| one(GeoObject::Dot(conic(args, 1).pole(&line(args, 0)))),
    },
    MethodDef {
        name: "l_line_dd",
        outs: &[KL],
        ins: &[PRef(KDD)],
        alias_zh: "骈点自连线",
        alias_en: "Line through DuDot",
        explain_zh: "[out 0] 是骈点 [in 0] 的连线",
        explain_en: "[out 0] is the line through DuDot [in 0]",
        eval: |args| one(GeoObject::Line(ddot(args, 0).line())),
    },
    MethodDef {
        name: "l_radaxis_c_c",
        outs: &[KL],
        ins: &[PRef(KC), PRef(KC)],
        alias_zh: "两圆根轴",
        alias_en: "Radical axis",
        explain_zh: "[out 0] 是两圆 [in 0] 与 [in 1] 的根轴",
        explain_en: "[out 0] is the radical axis of circles [in 0] and [in 1]",
        eval: |args| {
            one(GeoObject::Line(
                conic(args, 0).circle_radical_axis(&conic(args, 1)),
            ))
        },
    },
    MethodDef {
        name: "l_asline_c",
        outs: &[KL],
        ins: &[PRef(KC)],
        alias_zh: "曲线退化为直线",
        alias_en: "Degenerate line",
        explain_zh: "[out 0] 是被视为退化曲线 [in 0] 的直线",
        explain_en: "[out 0] is the line of degenerate conic [in 0]",
        eval: |args| one(GeoObject::Line(conic(args, 0).as_line())),
    },
    MethodDef {
        name: "l_conj_l",
        outs: &[KL],
        ins: &[PRef(KL)],
        alias_zh: "共轭直线",
        alias_en: "Conjugate line",
        explain_zh: "[out 0] 是直线 [in 0] 的共轭直线",
        explain_en: "[out 0] is the conjugate line of line [in 0]",
        eval: |args| one(GeoObject::Line(line(args, 0).conj())),
    },
    MethodDef {
        name: "l_symm_l_d",
        outs: &[KL],
        ins: &[PRef(KL), PRef(KD)],
        alias_zh: "线对点对称线",
        alias_en: "Reflect line in point",
        explain_zh: "[out 0] 是直线 [in 0] 关于点 [in 1] 的对称直线",
        explain_en: "[out 0] is the reflection of line [in 0] in point [in 1]",
        eval: |args| {
            one(GeoObject::Line(symmetry::line_about_point(
                line(args, 0),
                dot(args, 1),
            )))
        },
    },
    MethodDef {
        name: "l_symm_l_l",
        outs: &[KL],
        ins: &[PRef(KL), PRef(KL)],
        alias_zh: "线对线对称线",
        alias_en: "Reflect line in line",
        explain_zh: "[out 0] 是直线 [in 0] 关于直线 [in 1] 的对称直线",
        explain_en: "[out 0] is the reflection of line [in 0] in line [in 1]",
        eval: |args| {
            one(GeoObject::Line(symmetry::line_about_line(
                line(args, 0),
                line(args, 1),
            )))
        },
    },
    MethodDef {
        name: "l_conjdiam_c_l",
        outs: &[KL],
        ins: &[PRef(KC), PRef(KL)],
        alias_zh: "共轭直径",
        alias_en: "Conjugate diameter",
        explain_zh: "[out 0] 是直线 [in 1] 关于曲线 [in 0] 的共轭直径",
        explain_en: "[out 0] is the conjugate diameter of line [in 1] with respect to conic [in 0]",
        eval: |args| {
            one(GeoObject::Line(
                conic(args, 0).conic_conjugate_diameter(&line(args, 1)),
            ))
        },
    },
    MethodDef {
        name: "l_deriv_qd",
        outs: &[KL],
        ins: &[PRef(KQ)],
        alias_zh: "衍线",
        alias_en: "Derived line",
        explain_zh: "[out 0] 是合点 [in 0] 的衍线",
        explain_en: "[out 0] is the derived line of QuDot [in 0]",
        eval: |args| one(GeoObject::Line(qdot(args, 0).line())),
    },
    // ---- 圆锥曲线 ----
    MethodDef {
        name: "c_circle_cp_d_d",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KD)],
        alias_zh: "圆·圆心+点",
        alias_en: "Circle by center & point",
        explain_zh: "[out 0] 是以 [in 0] 为圆心、过 [in 1] 的圆",
        explain_en: "[out 0] is the circle centered at [in 0] through [in 1]",
        eval: |args| {
            one(GeoObject::Conic(Conic::circle_from_center_point(
                dot(args, 0),
                dot(args, 1),
            )))
        },
    },
    MethodDef {
        name: "c_circle_3d_d_d_d",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "三点圆",
        alias_en: "Circle through 3 points",
        explain_zh: "[out 0] 是过 [in 0]、[in 1]、[in 2] 的圆",
        explain_en: "[out 0] is the circle through [in 0], [in 1], [in 2]",
        eval: |args| {
            one(GeoObject::Conic(Conic::circle_from_3_dots(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
            )))
        },
    },
    MethodDef {
        name: "c_circle_3l_l_l_l",
        outs: &[KC],
        ins: &[PRef(KL), PRef(KL), PRef(KL)],
        alias_zh: "三线内切圆",
        alias_en: "Incircle of 3 lines",
        explain_zh: "[out 0] 是与直线 [in 0]、[in 1]、[in 2] 都相切的内切圆",
        explain_en: "[out 0] is the incircle tangent to lines [in 0], [in 1] and [in 2]",
        eval: |args| {
            one(GeoObject::Conic(
                TLine::new(line(args, 0), line(args, 1), line(args, 2)).incircle(),
            ))
        },
    },
    MethodDef {
        name: "c_circle_dia_dd",
        outs: &[KC],
        ins: &[PRef(KDD)],
        alias_zh: "圆·骈点直径",
        alias_en: "Circle by diameter",
        explain_zh: "[out 0] 是以骈点 [in 0] 为直径的圆",
        explain_en: "[out 0] is the circle with diameter DuDot [in 0]",
        eval: |args| one(GeoObject::Conic(Conic::circle_from_diameter(ddot(args, 0)))),
    },
    MethodDef {
        name: "c_circle_cr_d_f",
        outs: &[KC],
        ins: &[PRef(KD), PLit],
        alias_zh: "圆·圆心+半径",
        alias_en: "Circle by center & radius",
        explain_zh: "[out 0] 是以 [in 0] 为圆心、半径为 [in 1] 的圆",
        explain_en: "[out 0] is the circle centered at [in 0] with radius [in 1]",
        eval: |args| {
            one(GeoObject::Conic(Conic::circle_from_center_r_f64(
                dot(args, 0),
                lit(args, 1),
            )))
        },
    },
    MethodDef {
        name: "c_conic5d_d_d_d_d_d",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KD), PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "圆锥曲线·五点",
        alias_en: "Conic through 5 points",
        explain_zh: "[out 0] 是过五个给定点的圆锥曲线",
        explain_en: "[out 0] is the conic through the five given points",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_5_dots(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
                dot(args, 3),
                dot(args, 4),
            )))
        },
    },
    MethodDef {
        name: "c_conic5l_l_l_l_l_l",
        outs: &[KC],
        ins: &[PRef(KL), PRef(KL), PRef(KL), PRef(KL), PRef(KL)],
        alias_zh: "圆锥曲线·五切线",
        alias_en: "Conic tangent to 5 lines",
        explain_zh: "[out 0] 是五条给定切线的包络圆锥曲线",
        explain_en: "[out 0] is the conic enveloped by the five given tangent lines",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_5_lines(
                line(args, 0),
                line(args, 1),
                line(args, 2),
                line(args, 3),
                line(args, 4),
            )))
        },
    },
    MethodDef {
        name: "c_conic_center_tangent_d_d_d_d",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "圆锥曲线·中心+切点+切线点+点",
        alias_en: "Conic by center & tangent",
        explain_zh: "[out 0] 是以 [in 0] 为中心、过 [in 1] 与 [in 3]，且在 [in 1] 处切于 [in 1]、[in 2] 连线的圆锥曲线",
        explain_en: "[out 0] is the central conic with center [in 0], through [in 1] and [in 3], tangent at [in 1] to the line through [in 1] and [in 2]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_center_tangent(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
                dot(args, 3),
            )))
        },
    },
    MethodDef {
        name: "c_conic_4d_tangent_d_d_d_d_d",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KD), PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "圆锥曲线·四点+切线点",
        alias_en: "Conic by 4 points & tangent point",
        explain_zh: "[out 0] 是过 [in 0]–[in 3]，且在 [in 0] 处切于 [in 0]、[in 4] 连线的圆锥曲线",
        explain_en: "[out 0] is the conic through [in 0]–[in 3], tangent at [in 0] to the line through [in 0] and [in 4]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_4dots_tangent_point(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
                dot(args, 3),
                dot(args, 4),
            )))
        },
    },
    MethodDef {
        name: "c_conic_3d_2tangent_d_d_d_d_d",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KD), PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "圆锥曲线·三点+两切线点",
        alias_en: "Conic by 3 points & 2 tangent points",
        explain_zh: "[out 0] 是过 [in 0]–[in 2]，且在 [in 0] 处切于 [in 0]、[in 3] 连线、在 [in 1] 处切于 [in 1]、[in 4] 连线的圆锥曲线",
        explain_en: "[out 0] is the conic through [in 0]–[in 2], tangent at [in 0] to [in 0][in 3] and at [in 1] to [in 1][in 4]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_3dots_2tangent_points(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
                dot(args, 3),
                dot(args, 4),
            )))
        },
    },
    MethodDef {
        name: "c_conic_center3_d_d_d_d",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "圆锥曲线·中心+三点",
        alias_en: "Conic by center & 3 points",
        explain_zh: "[out 0] 是以 [in 0] 为中心、过 [in 1]、[in 2]、[in 3] 的圆锥曲线",
        explain_en: "[out 0] is the central conic with center [in 0] through [in 1], [in 2] and [in 3]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_center_3dots(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
                dot(args, 3),
            )))
        },
    },
    MethodDef {
        name: "c_conic_4l_contact_l_l_l_l_d",
        outs: &[KC],
        ins: &[PRef(KL), PRef(KL), PRef(KL), PRef(KL), PRef(KD)],
        alias_zh: "圆锥曲线·四切线+切点",
        alias_en: "Conic by 4 tangents & contact point",
        explain_zh: "[out 0] 是与 [in 0]–[in 3] 相切、且在 [in 4] 处与 [in 0] 相切的圆锥曲线",
        explain_en: "[out 0] is the conic tangent to [in 0]–[in 3], with contact point [in 4] on [in 0]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_4lines_contact(
                line(args, 0),
                line(args, 1),
                line(args, 2),
                line(args, 3),
                dot(args, 4),
            )))
        },
    },
    MethodDef {
        name: "c_conic_cde_d_d_d",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "椭圆·中心+共轭定点",
        alias_en: "Ellipse by center & conjugate points",
        explain_zh: "[out 0] 是以 [in 0] 为中心、以 [in 1] 与 [in 2] 为共轭直径端点的椭圆",
        explain_en: "[out 0] is the ellipse determined by center [in 0] and conjugate diameter endpoints [in 1] and [in 2]",
        eval: |args| {
            one(GeoObject::Conic(
                Conic::conic_from_center_conjugate_ellipse(
                    dot(args, 0),
                    dot(args, 1),
                    dot(args, 2),
                ),
            ))
        },
    },
    MethodDef {
        name: "c_conic_cdh_d_d_d",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "双曲线·中心+共轭定点",
        alias_en: "Hyperbola by center & conjugate points",
        explain_zh: "[out 0] 是以 [in 0] 为中心、过 [in 1]、以 [in 2] 为共轭半直径端点的双曲线（[in 2] 落在共轭双曲线上）",
        explain_en: "[out 0] is the hyperbola centered at [in 0], through [in 1], with [in 2] the endpoint of a conjugate semi-diameter (so [in 2] lies on the conjugate hyperbola)",
        eval: |args| {
            one(GeoObject::Conic(
                Conic::conic_from_center_conjugate_hyperbola(
                    dot(args, 0),
                    dot(args, 1),
                    dot(args, 2),
                ),
            ))
        },
    },
    MethodDef {
        name: "c_conic_fde_d_l_f",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KL), PLit],
        alias_zh: "圆锥曲线·焦点+准线+离心率",
        alias_en: "Conic by focus, directrix & eccentricity",
        explain_zh: "[out 0] 是以 [in 0] 为焦点、[in 1] 为准线、[in 2] 为离心率的圆锥曲线",
        explain_en: "[out 0] is the conic with focus [in 0], directrix [in 1] and eccentricity [in 2]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_focus_directrix_ecc_f64(
                dot(args, 0),
                line(args, 1),
                lit(args, 2),
            )))
        },
    },
    MethodDef {
        name: "c_parab_tangent_d_d_d",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "抛物线·两点+切线交点",
        alias_en: "Parabola by 2 points & tangent intersection",
        explain_zh: "[out 0] 是过 [in 0]、[in 1]，且在 [in 0] 处切于 [in 0]、[in 2] 连线、在 [in 1] 处切于 [in 1]、[in 2] 连线的抛物线",
        explain_en: "[out 0] is the parabola through [in 0] and [in 1], tangent at [in 0] to [in 0][in 2] and at [in 1] to [in 1][in 2]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_parabola_tangent(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
            )))
        },
    },
    MethodDef {
        name: "c_parab_tangents_d_d_d_d",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "抛物线·两点+两切线点",
        alias_en: "Parabola by 2 points & 2 tangents",
        explain_zh: "[out 0] 是过 [in 0]、[in 2]，且在 [in 0] 处切于 [in 0]、[in 1] 连线、在 [in 2] 处切于 [in 2]、[in 3] 连线的抛物线",
        explain_en: "[out 0] is the parabola through [in 0] and [in 2], tangent at [in 0] to [in 0][in 1] and at [in 2] to [in 2][in 3]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_parabola_tangents(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
                dot(args, 3),
            )))
        },
    },
    MethodDef {
        name: "c_parab_fd_d_l",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KL)],
        alias_zh: "抛物线·焦点+准线",
        alias_en: "Parabola by focus & directrix",
        explain_zh: "[out 0] 是以 [in 0] 为焦点、[in 1] 为准线的抛物线",
        explain_en: "[out 0] is the parabola with focus [in 0] and directrix [in 1]",
        eval: |args| {
            one(GeoObject::Conic(
                Conic::conic_from_parabola_focus_directrix(dot(args, 0), line(args, 1)),
            ))
        },
    },
    MethodDef {
        name: "c_ellip_fp_dd_d",
        outs: &[KC],
        ins: &[PRef(KDD), PRef(KD)],
        alias_zh: "椭圆·骈焦点+点",
        alias_en: "Ellipse by foci pair & point",
        explain_zh: "[out 0] 是以骈点 [in 0] 为焦点、过 [in 1] 的椭圆",
        explain_en: "[out 0] is the ellipse with DuDot [in 0] as foci through [in 1]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_foci_point_ellipse(
                ddot(args, 0),
                dot(args, 1),
            )))
        },
    },
    MethodDef {
        name: "c_hyper_fp_dd_d",
        outs: &[KC],
        ins: &[PRef(KDD), PRef(KD)],
        alias_zh: "双曲线·骈焦点+点",
        alias_en: "Hyperbola by foci pair & point",
        explain_zh: "[out 0] 是以骈点 [in 0] 为焦点、过 [in 1] 的双曲线",
        explain_en: "[out 0] is the hyperbola with DuDot [in 0] as foci through [in 1]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_foci_point_hyperbola(
                ddot(args, 0),
                dot(args, 1),
            )))
        },
    },
    MethodDef {
        name: "c_ellip_f2p_d_d_d",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "椭圆·两焦点+点",
        alias_en: "Ellipse by two foci & point",
        explain_zh: "[out 0] 是以 [in 0]、[in 1] 为焦点、过 [in 2] 的椭圆",
        explain_en: "[out 0] is the ellipse with foci [in 0], [in 1] through [in 2]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_2_foci_point_ellipse(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
            )))
        },
    },
    MethodDef {
        name: "c_hyper_f2p_d_d_d",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "双曲线·两焦点+点",
        alias_en: "Hyperbola by two foci & point",
        explain_zh: "[out 0] 是以 [in 0]、[in 1] 为焦点、过 [in 2] 的双曲线",
        explain_en: "[out 0] is the hyperbola with foci [in 0], [in 1] through [in 2]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_2_foci_point_hyperbola(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
            )))
        },
    },
    MethodDef {
        name: "c_hyper_ad_x_d",
        outs: &[KC],
        ins: &[PRef(KXL), PRef(KD)],
        alias_zh: "双曲线·渐近线+点",
        alias_en: "Hyperbola by asymptotes & point",
        explain_zh: "[out 0] 是以 [in 0] 为渐近线、过 [in 1] 的双曲线",
        explain_en: "[out 0] is the hyperbola with asymptotes [in 0] through [in 1]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_asymptotes_dot(
                xline(args, 0),
                dot(args, 1),
            )))
        },
    },
    MethodDef {
        name: "c_dual_c",
        outs: &[KC],
        ins: &[PRef(KC)],
        alias_zh: "对偶曲线",
        alias_en: "Dual conic",
        explain_zh: "[out 0] 是曲线 [in 0] 的对偶曲线",
        explain_en: "[out 0] is the dual conic of conic [in 0]",
        eval: |args| one(GeoObject::Conic(conic(args, 0).dual())),
    },
    MethodDef {
        name: "c_conj_c",
        outs: &[KC],
        ins: &[PRef(KC)],
        alias_zh: "共轭曲线",
        alias_en: "Conjugate conic",
        explain_zh: "[out 0] 是曲线 [in 0] 的共轭曲线",
        explain_en: "[out 0] is the conjugate conic of conic [in 0]",
        eval: |args| one(GeoObject::Conic(conic(args, 0).conj())),
    },
    MethodDef {
        name: "c_symm_c_d",
        outs: &[KC],
        ins: &[PRef(KC), PRef(KD)],
        alias_zh: "曲线对点对称曲线",
        alias_en: "Reflect conic in point",
        explain_zh: "[out 0] 是曲线 [in 0] 关于点 [in 1] 的对称曲线",
        explain_en: "[out 0] is the reflection of conic [in 0] in point [in 1]",
        eval: |args| {
            one(GeoObject::Conic(symmetry::conic_about_point(
                conic(args, 0),
                dot(args, 1),
            )))
        },
    },
    MethodDef {
        name: "c_symm_c_l",
        outs: &[KC],
        ins: &[PRef(KC), PRef(KL)],
        alias_zh: "曲线对线对称曲线",
        alias_en: "Reflect conic in line",
        explain_zh: "[out 0] 是曲线 [in 0] 关于直线 [in 1] 的对称曲线",
        explain_en: "[out 0] is the reflection of conic [in 0] in line [in 1]",
        eval: |args| {
            one(GeoObject::Conic(symmetry::conic_about_line(
                conic(args, 0),
                line(args, 1),
            )))
        },
    },
    MethodDef {
        name: "c_conjhyper_c",
        outs: &[KC],
        ins: &[PRef(KC)],
        alias_zh: "共轭双曲线",
        alias_en: "Conjugate hyperbola",
        explain_zh: "[out 0] 是曲线 [in 0] 的共轭双曲线",
        explain_en: "[out 0] is the conjugate hyperbola of conic [in 0]",
        eval: |args| one(GeoObject::Conic(conic(args, 0).conic_conjugate_hyperbola())),
    },
    MethodDef {
        name: "c_quad_f_f_f_f_f_f",
        outs: &[KC],
        ins: &[PLit, PLit, PLit, PLit, PLit, PLit],
        alias_zh: "六系数圆锥曲线",
        alias_en: "Conic by coefficients",
        explain_zh: "[out 0] 是由六个系数定义的圆锥曲线",
        explain_en: "[out 0] is the conic defined by six coefficients",
        eval: |args| {
            one(GeoObject::Conic(Conic::from_f64s(
                lit(args, 0),
                lit(args, 1),
                lit(args, 2),
                lit(args, 3),
                lit(args, 4),
                lit(args, 5),
            )))
        },
    },
    MethodDef {
        name: "c_mat_f_f_f_f_f_f_f_f_f",
        outs: &[KC],
        ins: &[PLit, PLit, PLit, PLit, PLit, PLit, PLit, PLit, PLit],
        alias_zh: "矩阵圆锥曲线",
        alias_en: "Conic by matrix",
        explain_zh: "[out 0] 是由 3×3 矩阵（行优先九个实系数）定义的圆锥曲线",
        explain_en: "[out 0] is the conic defined by a 3×3 matrix (nine real entries, row-major)",
        eval: |args| {
            let c = |i: usize| Complex::from_f64(lit(args, i));
            let matrix = Mat3C::new([[c(0), c(1), c(2)], [c(3), c(4), c(5)], [c(6), c(7), c(8)]]);
            one(GeoObject::Conic(Conic::from_matrix(matrix)))
        },
    },
    MethodDef {
        name: "c_asconic_d",
        outs: &[KC],
        ins: &[PRef(KD)],
        alias_zh: "点圆",
        alias_en: "Point circle",
        explain_zh: "[out 0] 是点 [in 0] 位置的点圆",
        explain_en: "[out 0] is the point circle of point [in 0]",
        eval: |args| one(GeoObject::Conic(dot(args, 0).as_conic())),
    },
    MethodDef {
        name: "c_asconic_l",
        outs: &[KC],
        ins: &[PRef(KL)],
        alias_zh: "直线二次型",
        alias_en: "Line quadratic",
        explain_zh: "[out 0] 是直线 [in 0] 位置的二次型",
        explain_en: "[out 0] is the quadratic form of line [in 0]",
        eval: |args| one(GeoObject::Conic(line(args, 0).as_conic())),
    },
    MethodDef {
        name: "c_asconic_x",
        outs: &[KC],
        ins: &[PRef(KXL)],
        alias_zh: "交叉直线二次型",
        alias_en: "CrossLine quadratic",
        explain_zh: "[out 0] 是交叉直线 [in 0] 的二次型",
        explain_en: "[out 0] is the quadratic form of CrossLine [in 0]",
        eval: |args| one(GeoObject::Conic(xline(args, 0).as_conic())),
    },
    MethodDef {
        name: "c_invert_c_c",
        outs: &[KC],
        ins: &[PRef(KC), PRef(KC)],
        alias_zh: "反演曲线",
        alias_en: "Invert conic",
        explain_zh: "[out 0] 是曲线 [in 0] 关于圆 [in 1] 的反演",
        explain_en: "[out 0] is the inversion of conic [in 0] with respect to circle [in 1]",
        eval: |args| {
            one(GeoObject::Conic(
                conic(args, 1).circle_invert_conic_as_circle(&conic(args, 0)),
            ))
        },
    },
    // ---- 骈点 ----
    MethodDef {
        name: "dd_pair_d_d",
        outs: &[KDD],
        ins: &[PRef(KD), PRef(KD)],
        alias_zh: "骈点·点+点",
        alias_en: "DuDot from two points",
        explain_zh: "[out 0] 是由点 [in 0] 与 [in 1] 构成的骈点",
        explain_en: "[out 0] is the DuDot formed by points [in 0] and [in 1]",
        eval: |args| one(GeoObject::Ddot(Ddot::new(dot(args, 0), dot(args, 1)))),
    },
    MethodDef {
        name: "d_dissocExcl_dd_d",
        outs: &[KD],
        ins: &[PRef(KDD), PRef(KD)],
        alias_zh: "消骈·排除",
        alias_en: "Dissociate",
        explain_zh: "[out 0] 是骈点 [in 0] 除了 [in 1] 的另外那个点",
        explain_en: "[out 0] is the other point of DuDot [in 0] besides [in 1]",
        eval: |args| one(GeoObject::Dot(ddot(args, 0).dissoc_excl(&dot(args, 1)))),
    },
    MethodDef {
        name: "dd_mid_d_dd",
        outs: &[KDD],
        ins: &[PRef(KD), PRef(KDD)],
        alias_zh: "点与骈点的中点骈点",
        alias_en: "Midpoints with DuDot",
        explain_zh: "[out 0] 是点 [in 0] 与骈点 [in 1] 两个分点各自的中点组成的骈点",
        explain_en: "[out 0] is the DuDot of the midpoints of point [in 0] with each point of DuDot [in 1]",
        eval: |args| one(GeoObject::Ddot(ddot(args, 1).mid_with(&dot(args, 0)))),
    },
    MethodDef {
        name: "dd_ins_c_l",
        outs: &[KDD],
        ins: &[PRef(KC), PRef(KL)],
        alias_zh: "曲线与直线交骈点",
        alias_en: "Conic-line intersections",
        explain_zh: "[out 0] 是曲线 [in 0] 与直线 [in 1] 的交点",
        explain_en: "[out 0] is an intersection of conic [in 0] and line [in 1]",
        eval: |args| {
            one(GeoObject::Ddot(
                conic(args, 0).intersect_line(&line(args, 1)),
            ))
        },
    },
    MethodDef {
        name: "dd_ins_c_c",
        outs: &[KDD],
        ins: &[PRef(KC), PRef(KC)],
        alias_zh: "两圆交骈点",
        alias_en: "Circle-circle intersections",
        explain_zh: "[out 0] 是两圆 [in 0] 与 [in 1] 的交点",
        explain_en: "[out 0] is an intersection of circles [in 0] and [in 1]",
        eval: |args| {
            one(GeoObject::Ddot(
                conic(args, 0).circle_intersect_circle(&conic(args, 1)),
            ))
        },
    },
    MethodDef {
        name: "dd_inf_c",
        outs: &[KDD],
        ins: &[PRef(KC)],
        alias_zh: "曲线与灭线交骈点",
        alias_en: "Conic intersections with infinity",
        explain_zh: "[out 0] 是曲线 [in 0] 的无穷远交点",
        explain_en: "[out 0] is an intersection of conic [in 0] with infinity",
        eval: |args| one(GeoObject::Ddot(conic(args, 0).conic_inf_dots())),
    },
    MethodDef {
        name: "dd_rfoci_c",
        outs: &[KDD],
        ins: &[PRef(KC)],
        alias_zh: "实焦骈点",
        alias_en: "Real foci",
        explain_zh: "[out 0] 是曲线 [in 0] 的实焦点",
        explain_en: "[out 0] is a real focus of conic [in 0]",
        eval: |args| one(GeoObject::Ddot(conic(args, 0).conic_real_foci())),
    },
    MethodDef {
        name: "dd_pair1_qd",
        outs: &[KDD],
        ins: &[PRef(KQ)],
        alias_zh: "消合·合点第一骈点",
        alias_en: "QuDot first DuDot",
        explain_zh: "[out 0] 是合点 [in 0] 的第一骈点",
        explain_en: "[out 0] is the first DuDot of QuDot [in 0]",
        eval: |args| one(GeoObject::Ddot(qdot(args, 0).ddot_1())),
    },
    MethodDef {
        name: "dd_pair2_qd",
        outs: &[KDD],
        ins: &[PRef(KQ)],
        alias_zh: "消合·合点第二骈点",
        alias_en: "QuDot second DuDot",
        explain_zh: "[out 0] 是合点 [in 0] 的第二骈点",
        explain_en: "[out 0] is the second DuDot of QuDot [in 0]",
        eval: |args| one(GeoObject::Ddot(qdot(args, 0).ddot_2())),
    },
    MethodDef {
        name: "dd_deriv_qd",
        outs: &[KDD],
        ins: &[PRef(KQ)],
        alias_zh: "衍骈点",
        alias_en: "Derived DuDot",
        explain_zh: "[out 0] 是合点 [in 0] 的衍骈点",
        explain_en: "[out 0] is the derived DuDot of QuDot [in 0]",
        eval: |args| one(GeoObject::Ddot(qdot(args, 0).d_dot())),
    },
    // ---- 交叉直线 ----
    MethodDef {
        name: "dd_meet_x_l",
        outs: &[KDD],
        ins: &[PRef(KXL), PRef(KL)],
        alias_zh: "叉线与直线交骈点",
        alias_en: "CrossLine-line intersections",
        explain_zh: "[out 0] 是叉线 [in 0] 与直线 [in 1] 的交骈点",
        explain_en: "[out 0] is the pair of intersections of CrossLine [in 0] with line [in 1]",
        eval: |args| one(GeoObject::Ddot(xline(args, 0).meet_line(line(args, 1)))),
    },
    MethodDef {
        name: "dd_meet_l_x",
        outs: &[KDD],
        ins: &[PRef(KL), PRef(KXL)],
        alias_zh: "直线与叉线交骈点",
        alias_en: "Line-CrossLine intersections",
        explain_zh: "[out 0] 是直线 [in 0] 与叉线 [in 1] 的交骈点",
        explain_en: "[out 0] is the pair of intersections of line [in 0] with CrossLine [in 1]",
        eval: |args| one(GeoObject::Ddot(xline(args, 1).meet_line(line(args, 0)))),
    },
    MethodDef {
        name: "x_pair_l_l",
        outs: &[KXL],
        ins: &[PRef(KL), PRef(KL)],
        alias_zh: "叉线·两线",
        alias_en: "CrossLine from two lines",
        explain_zh: "[out 0] 是由直线 [in 0] 与 [in 1] 构成的叉线",
        explain_en: "[out 0] is the CrossLine formed by lines [in 0] and [in 1]",
        eval: |args| one(GeoObject::XLine(XLine::new(line(args, 0), line(args, 1)))),
    },
    MethodDef {
        name: "x_d4_d_d_d_d",
        outs: &[KXL],
        ins: &[PRef(KD), PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "叉线·四点",
        alias_en: "CrossLine from four points",
        explain_zh: "[out 0] 是由点 [in 0]、[in 1] 与点 [in 2]、[in 3] 各自连线构成的叉线",
        explain_en: "[out 0] is the CrossLine of the lines through [in 0]-[in 1] and [in 2]-[in 3]",
        eval: |args| {
            one(GeoObject::XLine(XLine::from_d4(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
                dot(args, 3),
            )))
        },
    },
    MethodDef {
        name: "x_d3_d_d_d",
        outs: &[KXL],
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "叉线·三点",
        alias_en: "CrossLine from center and two points",
        explain_zh: "[out 0] 是以点 [in 0] 为中心、分别过点 [in 1] 与 [in 2] 的两条直线构成的叉线",
        explain_en: "[out 0] is the CrossLine centered at [in 0], with its two lines through [in 1] and [in 2]",
        eval: |args| {
            one(GeoObject::XLine(XLine::from_d_d_d(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
            )))
        },
    },
    MethodDef {
        name: "x_join_d_dd",
        outs: &[KXL],
        ins: &[PRef(KD), PRef(KDD)],
        alias_zh: "叉线·点+骈点连线",
        alias_en: "CrossLine from point and DuDot",
        explain_zh: "[out 0] 是点 [in 0] 与骈点 [in 1] 两点分别连线构成的叉线",
        explain_en: "[out 0] is the CrossLine joining point [in 0] to the two points of DuDot [in 1]",
        eval: |args| {
            one(GeoObject::XLine(XLine::from_d_dd(
                dot(args, 0),
                ddot(args, 1),
            )))
        },
    },
    MethodDef {
        name: "x_tangent_d_c",
        outs: &[KXL],
        ins: &[PRef(KD), PRef(KC)],
        alias_zh: "叉线·切线对",
        alias_en: "Tangent pair",
        explain_zh: "[out 0] 是过点 [in 0] 到曲线 [in 1] 的切线对",
        explain_en: "[out 0] is the tangent pair from point [in 0] to conic [in 1]",
        eval: |args| one(GeoObject::XLine(conic(args, 1).tangents(&dot(args, 0)))),
    },
    MethodDef {
        name: "x_polar_c_dd",
        outs: &[KXL],
        ins: &[PRef(KC), PRef(KDD)],
        alias_zh: "叉线·骈点极线",
        alias_en: "Polars of DuDot",
        explain_zh: "[out 0] 是骈点 [in 1] 关于曲线 [in 0] 的极线",
        explain_en: "[out 0] is the polar pair of DuDot [in 1] with respect to conic [in 0]",
        eval: |args| one(GeoObject::XLine(ddot(args, 1).polar(conic(args, 0)))),
    },
    MethodDef {
        name: "x_asy_c",
        outs: &[KXL],
        ins: &[PRef(KC)],
        alias_zh: "叉线·渐近线",
        alias_en: "Asymptotes",
        explain_zh: "[out 0] 是曲线 [in 0] 的渐近线",
        explain_en: "[out 0] is the asymptote pair of conic [in 0]",
        eval: |args| one(GeoObject::XLine(conic(args, 0).conic_asymptotes())),
    },
    MethodDef {
        name: "x_axes_c",
        outs: &[KXL],
        ins: &[PRef(KC)],
        alias_zh: "叉线·主轴",
        alias_en: "Axes",
        explain_zh: "[out 0] 是曲线 [in 0] 的主轴",
        explain_en: "[out 0] is the axis pair of conic [in 0]",
        eval: |args| one(GeoObject::XLine(conic(args, 0).conic_axes())),
    },
    MethodDef {
        name: "x_rdirectrix_c",
        outs: &[KXL],
        ins: &[PRef(KC)],
        alias_zh: "叉线·实准线",
        alias_en: "Real directrices",
        explain_zh: "[out 0] 是曲线 [in 0] 的实准线",
        explain_en: "[out 0] is the real directrix pair of conic [in 0]",
        eval: |args| one(GeoObject::XLine(conic(args, 0).conic_real_directrices())),
    },
    MethodDef {
        name: "x_asxline_c",
        outs: &[KXL],
        ins: &[PRef(KC)],
        alias_zh: "叉线·曲线退化",
        alias_en: "Degenerate CrossLine",
        explain_zh: "[out 0] 是退化曲线 [in 0] 的交叉直线",
        explain_en: "[out 0] is the CrossLine of degenerate conic [in 0]",
        eval: |args| one(GeoObject::XLine(conic(args, 0).as_xline())),
    },
    // ---- 合点 ----
    MethodDef {
        name: "qd_d4_d_d_d_d",
        outs: &[KQ],
        ins: &[PRef(KD), PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "合点·四点",
        alias_en: "QuDot from four points",
        explain_zh: "[out 0] 是由点 [in 0]、[in 1]、[in 2]、[in 3] 构成的合点",
        explain_en: "[out 0] is the QuDot formed by points [in 0], [in 1], [in 2], [in 3]",
        eval: |args| {
            one(GeoObject::Qdot(Qdot::new(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
                dot(args, 3),
            )))
        },
    },
    MethodDef {
        name: "qd_foci_c",
        outs: &[KQ],
        ins: &[PRef(KC)],
        alias_zh: "合点·虚实焦点",
        alias_en: "Foci of QuDot",
        explain_zh: "[out 0] 是曲线 [in 0] 的焦点",
        explain_en: "[out 0] is the focus DuDot of conic [in 0]",
        eval: |args| one(GeoObject::Qdot(conic(args, 0).conic_foci())),
    },
    MethodDef {
        name: "qd_vertices_c",
        outs: &[KQ],
        ins: &[PRef(KC)],
        alias_zh: "合点·曲线顶点",
        alias_en: "Vertices of QuDot",
        explain_zh: "[out 0] 是曲线 [in 0] 的顶点",
        explain_en: "[out 0] is the vertex QuDot of conic [in 0]",
        eval: |args| one(GeoObject::Qdot(conic(args, 0).conic_vertices())),
    },
    MethodDef {
        name: "qd_dd2_dd_dd",
        outs: &[KQ],
        ins: &[PRef(KDD), PRef(KDD)],
        alias_zh: "合点·两骈点",
        alias_en: "QuDot from two DuDots",
        explain_zh: "[out 0] 是由骈点 [in 0] 与 [in 1] 构造的合点",
        explain_en: "[out 0] is the QuDot constructed from DuDots [in 0] and [in 1]",
        eval: |args| {
            one(GeoObject::Qdot(Qdot::from_ddot2(
                ddot(args, 0),
                ddot(args, 1),
            )))
        },
    },
    MethodDef {
        name: "qd_ins_x_x",
        outs: &[KQ],
        ins: &[PRef(KXL), PRef(KXL)],
        alias_zh: "合点·两叉线交点",
        alias_en: "QuDot from CrossLine intersection",
        explain_zh: "[out 0] 是叉线 [in 0] 与 [in 1] 的四个交点构成的合点",
        explain_en: "[out 0] is the QuDot of intersections of CrossLines [in 0] and [in 1]",
        eval: |args| {
            one(GeoObject::Qdot(Qdot::from_x_x_intersect(
                xline(args, 0),
                xline(args, 1),
            )))
        },
    },
    MethodDef {
        name: "qd_ins_x_c",
        outs: &[KQ],
        ins: &[PRef(KXL), PRef(KC)],
        alias_zh: "合点·叉线与曲线交点",
        alias_en: "QuDot of CrossLine-conic intersections",
        explain_zh: "[out 0] 是叉线 [in 0] 的两条直线分别与曲线 [in 1] 的交点构成的合点，每个骈点的两个单点位于叉线同一支上",
        explain_en: "[out 0] is the QuDot of intersections of the two lines of CrossLine [in 0] with conic [in 1]; the two points of each DuDot lie on one line of the CrossLine",
        eval: |args| one(GeoObject::Qdot(xline(args, 0).meet_conic(&conic(args, 1)))),
    },
    MethodDef {
        name: "qd_meet_dx_l",
        outs: &[KQ],
        ins: &[PRef(KDXL), PRef(KL)],
        alias_zh: "合点·骈叉线与直线交点",
        alias_en: "DuCrossLine-line intersections",
        explain_zh: "[out 0] 是骈叉线 [in 0] 与直线 [in 1] 的四个交点",
        explain_en: "[out 0] is the QuDot of intersections of DuCrossLine [in 0] with line [in 1]",
        eval: |args| one(GeoObject::Qdot(dxline(args, 0).meet_line(line(args, 1)))),
    },
    MethodDef {
        name: "qd_meet_l_dx",
        outs: &[KQ],
        ins: &[PRef(KL), PRef(KDXL)],
        alias_zh: "合点·直线与骈叉线交点",
        alias_en: "Line-DuCrossLine intersections",
        explain_zh: "[out 0] 是直线 [in 0] 与骈叉线 [in 1] 的四个交点",
        explain_en: "[out 0] is the QuDot of intersections of line [in 0] with DuCrossLine [in 1]",
        eval: |args| one(GeoObject::Qdot(dxline(args, 1).meet_line(line(args, 0)))),
    },
    // ---- 一对交叉直线 ----
    MethodDef {
        name: "dx_pair_x_x",
        outs: &[KDXL],
        ins: &[PRef(KXL), PRef(KXL)],
        alias_zh: "骈叉线·两叉线",
        alias_en: "DuCrossLine from two CrossLines",
        explain_zh: "[out 0] 是由叉线 [in 0] 与 [in 1] 构成的骈叉线",
        explain_en: "[out 0] is the DuCrossLine formed by CrossLines [in 0] and [in 1]",
        eval: |args| {
            one(GeoObject::DXLine(DXLine::new(
                xline(args, 0),
                xline(args, 1),
            )))
        },
    },
    MethodDef {
        name: "dx_x2_x_x",
        outs: &[KDXL],
        ins: &[PRef(KXL), PRef(KXL)],
        alias_zh: "骈叉线·两叉线",
        alias_en: "DuCrossLine from two CrossLines",
        explain_zh: "[out 0] 是由叉线 [in 0] 与 [in 1] 构成的骈叉线",
        explain_en: "[out 0] is the DuCrossLine formed by CrossLines [in 0] and [in 1]",
        eval: |args| {
            one(GeoObject::DXLine(DXLine::new(
                xline(args, 0),
                xline(args, 1),
            )))
        },
    },
    MethodDef {
        name: "dx_join_dd_dd",
        outs: &[KDXL],
        ins: &[PRef(KDD), PRef(KDD)],
        alias_zh: "骈叉线·两骈点连线",
        alias_en: "DuCrossLine joining two DuDots",
        explain_zh: "[out 0] 是由骈点 [in 0] 与 [in 1] 两两连线构成的骈叉线",
        explain_en: "[out 0] is the DuCrossLine joining DuDots [in 0] and [in 1]",
        eval: |args| {
            one(GeoObject::DXLine(DXLine::from_ddot2_join(
                ddot(args, 0),
                ddot(args, 1),
            )))
        },
    },
    MethodDef {
        name: "dx_directrix_c",
        outs: &[KDXL],
        ins: &[PRef(KC)],
        alias_zh: "骈叉线·虚实准线",
        alias_en: "Directrices",
        explain_zh: "[out 0] 是曲线 [in 0] 的准线",
        explain_en: "[out 0] is the directrix DuCrossLine of conic [in 0]",
        eval: |args| one(GeoObject::DXLine(conic(args, 0).conic_directrices())),
    },
    MethodDef {
        name: "dx_cross_qd",
        outs: &[KDXL],
        ins: &[PRef(KQ)],
        alias_zh: "骈叉线·合点的骈交叉直线",
        alias_en: "DuCrossLine",
        explain_zh: "[out 0] 是合点 [in 0] 的骈交叉直线",
        explain_en: "[out 0] is the DuCrossLine of QuDot [in 0]",
        eval: |args| one(GeoObject::DXLine(qdot(args, 0).dxl())),
    },
    MethodDef {
        name: "dx_polar_c_qd",
        outs: &[KDXL],
        ins: &[PRef(KC), PRef(KQ)],
        alias_zh: "骈叉线·合点极线",
        alias_en: "Polars of QuDot",
        explain_zh: "[out 0] 是合点 [in 1] 的两个骈点分别关于曲线 [in 0] 的极线构成的骈叉线",
        explain_en: "[out 0] is the polar DuCrossLine of QuDot [in 1] with respect to conic [in 0]",
        eval: |args| {
            let q = qdot(args, 1);
            let c = conic(args, 0);
            one(GeoObject::DXLine(DXLine::new(
                q.ddot_1().polar(c),
                q.ddot_2().polar(c),
            )))
        },
    },
    MethodDef {
        name: "qd_polar_dx_c",
        outs: &[KQ],
        ins: &[PRef(KDXL), PRef(KC)],
        alias_zh: "合点·骈叉线极点",
        alias_en: "Poles of DuCrossLine",
        explain_zh: "[out 0] 是骈叉线 [in 0] 的两条交叉直线分别关于曲线 [in 1] 的极点构成的合点",
        explain_en: "[out 0] is the pole QuDot of DuCrossLine [in 0] with respect to conic [in 1]",
        eval: |args| {
            let dx = dxline(args, 0);
            let c = conic(args, 1);
            one(GeoObject::Qdot(Qdot::from_ddot2(
                dx.xlm().polar_points(c),
                dx.xln().polar_points(c),
            )))
        },
    },
    // ---- 汆点 / 汆线 ----
    MethodDef {
        name: "td_d_d_d",
        outs: &[KTD],
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "汆点·三点",
        alias_en: "TriDot from 3 points",
        explain_zh: "[out 0] 是由点 [in 0]、[in 1]、[in 2] 组成的汆点",
        explain_en: "[out 0] is the TriDot formed by points [in 0], [in 1] and [in 2]",
        eval: |args| {
            one(GeoObject::Tdot(Tdot::new(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
            )))
        },
    },
    MethodDef {
        name: "tl_l_l_l",
        outs: &[KTL],
        ins: &[PRef(KL), PRef(KL), PRef(KL)],
        alias_zh: "汆线·三线",
        alias_en: "TriLine from 3 lines",
        explain_zh: "[out 0] 是由直线 [in 0]、[in 1]、[in 2] 组成的汆线",
        explain_en: "[out 0] is the TriLine formed by lines [in 0], [in 1] and [in 2]",
        eval: |args| {
            one(GeoObject::TLine(TLine::new(
                line(args, 0),
                line(args, 1),
                line(args, 2),
            )))
        },
    },
    MethodDef {
        name: "d_d_d_td",
        outs: &[KD, KD, KD],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·三顶点",
        alias_en: "Vertices of TriDot",
        explain_zh: "[out 0]、[out 1]、[out 2] 是汆点 [in 0] 的三个顶点",
        explain_en: "[out 0], [out 1] and [out 2] are the vertices of TriDot [in 0]",
        eval: |args| {
            let [p, q, r] = tdot(args, 0).dots();
            vec![GeoObject::Dot(p), GeoObject::Dot(q), GeoObject::Dot(r)]
        },
    },
    MethodDef {
        name: "l_l_l_tl",
        outs: &[KL, KL, KL],
        ins: &[PRef(KTL)],
        alias_zh: "汆线·三边",
        alias_en: "Sides of TriLine",
        explain_zh: "[out 0]、[out 1]、[out 2] 是汆线 [in 0] 的三条边",
        explain_en: "[out 0], [out 1] and [out 2] are the sides of TriLine [in 0]",
        eval: |args| {
            let [l, m, n] = tline(args, 0).lines();
            vec![GeoObject::Line(l), GeoObject::Line(m), GeoObject::Line(n)]
        },
    },
    MethodDef {
        name: "tl_sides_td",
        outs: &[KTL],
        ins: &[PRef(KTD)],
        alias_zh: "汆线·三边",
        alias_en: "Sides of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 三边组成的汆线",
        explain_en: "[out 0] is the TriLine of sides of TriDot [in 0]",
        eval: |args| one(GeoObject::TLine(tdot(args, 0).sides())),
    },
    MethodDef {
        name: "td_vertices_tl",
        outs: &[KTD],
        ins: &[PRef(KTL)],
        alias_zh: "汆点·三顶点",
        alias_en: "Vertices of TriLine",
        explain_zh: "[out 0] 是汆线 [in 0] 三顶点组成的汆点",
        explain_en: "[out 0] is the TriDot of vertices of TriLine [in 0]",
        eval: |args| one(GeoObject::Tdot(tline(args, 0).vertices())),
    },
    MethodDef {
        name: "d_centroid_td",
        outs: &[KD],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·重心",
        alias_en: "Centroid of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的重心",
        explain_en: "[out 0] is the centroid of TriDot [in 0]",
        eval: |args| one(GeoObject::Dot(tdot(args, 0).centroid())),
    },
    MethodDef {
        name: "d_circumcenter_td",
        outs: &[KD],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·外心",
        alias_en: "Circumcenter of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的外心",
        explain_en: "[out 0] is the circumcenter of TriDot [in 0]",
        eval: |args| one(GeoObject::Dot(tdot(args, 0).circumcenter())),
    },
    MethodDef {
        name: "d_orthocenter_td",
        outs: &[KD],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·垂心",
        alias_en: "Orthocenter of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的垂心",
        explain_en: "[out 0] is the orthocenter of TriDot [in 0]",
        eval: |args| one(GeoObject::Dot(orthocenter_td(tdot(args, 0)))),
    },
    MethodDef {
        name: "d_incenter_td",
        outs: &[KD],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·内心",
        alias_en: "Incenter of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的内心",
        explain_en: "[out 0] is the incenter of TriDot [in 0]",
        eval: |args| one(GeoObject::Dot(tdot(args, 0).incenter())),
    },
    MethodDef {
        name: "c_circumcircle_td",
        outs: &[KC],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·外接圆",
        alias_en: "Circumcircle of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的外接圆",
        explain_en: "[out 0] is the circumcircle of TriDot [in 0]",
        eval: |args| one(GeoObject::Conic(tdot(args, 0).circumcircle())),
    },
    MethodDef {
        name: "td_orthic_td",
        outs: &[KTD],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·垂足",
        alias_en: "Orthic triangle of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 三个顶点到对边的垂足组成的汆点",
        explain_en: "[out 0] is the orthic triangle (altitude feet) of TriDot [in 0]",
        eval: |args| one(GeoObject::Tdot(tdot(args, 0).orthic())),
    },
    MethodDef {
        name: "td_intouch_td",
        outs: &[KTD],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·内切点",
        alias_en: "Intouch triangle of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的内切圆与三边的三个切点组成的汆点",
        explain_en: "[out 0] is the intouch triangle (incircle contact points) of TriDot [in 0]",
        eval: |args| one(GeoObject::Tdot(tdot(args, 0).intouch())),
    },
    MethodDef {
        name: "c_incircle_td",
        outs: &[KC],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·内切圆",
        alias_en: "Incircle of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的内切圆",
        explain_en: "[out 0] is the incircle of TriDot [in 0]",
        eval: |args| one(GeoObject::Conic(tdot(args, 0).incircle())),
    },
    MethodDef {
        name: "tc_excircles_td",
        outs: &[KTC],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·三旁切圆",
        alias_en: "Excircles of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的三个旁切圆组成的汆圆",
        explain_en: "[out 0] is the TriCircle of the three excircles of TriDot [in 0]",
        eval: |args| one(GeoObject::Tcir(tdot(args, 0).excircles())),
    },
    MethodDef {
        name: "td_excenters_td",
        outs: &[KTD],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·旁心",
        alias_en: "Excenters of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的三个旁心组成的汆点",
        explain_en: "[out 0] is the excentral triangle (three excenters) of TriDot [in 0]",
        eval: |args| one(GeoObject::Tdot(tdot(args, 0).excenters())),
    },
    MethodDef {
        name: "td_extouch_td",
        outs: &[KTD],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·旁切点",
        alias_en: "Extouch triangle of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的三个旁切圆与对应边的切点组成的汆点",
        explain_en: "[out 0] is the extouch triangle (excircle contact points) of TriDot [in 0]",
        eval: |args| one(GeoObject::Tdot(tdot(args, 0).extouch())),
    },
    MethodDef {
        name: "d_gergonne_td",
        outs: &[KD],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·热尔冈点",
        alias_en: "Gergonne point of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的热尔冈点",
        explain_en: "[out 0] is the Gergonne point of TriDot [in 0]",
        eval: |args| one(GeoObject::Dot(tdot(args, 0).gergonne())),
    },
    MethodDef {
        name: "d_nagel_td",
        outs: &[KD],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·奈格尔点",
        alias_en: "Nagel point of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的奈格尔点",
        explain_en: "[out 0] is the Nagel point of TriDot [in 0]",
        eval: |args| one(GeoObject::Dot(tdot(args, 0).nagel())),
    },
    MethodDef {
        name: "td_medial_td",
        outs: &[KTD],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·中点",
        alias_en: "Medial triangle of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 三边中点组成的汆点",
        explain_en: "[out 0] is the medial triangle (side midpoints) of TriDot [in 0]",
        eval: |args| one(GeoObject::Tdot(tdot(args, 0).medial())),
    },
    MethodDef {
        name: "c_ninepoint_td",
        outs: &[KC],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·九点圆",
        alias_en: "Nine-point circle of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的九点圆",
        explain_en: "[out 0] is the nine-point circle of TriDot [in 0]",
        eval: |args| one(GeoObject::Conic(tdot(args, 0).ninepoint_circle())),
    },
    MethodDef {
        name: "d_ninecenter_td",
        outs: &[KD],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·九点圆心",
        alias_en: "Nine-point center of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的九点圆心",
        explain_en: "[out 0] is the nine-point center of TriDot [in 0]",
        eval: |args| one(GeoObject::Dot(tdot(args, 0).ninepoint_center())),
    },
    MethodDef {
        name: "l_euler_td",
        outs: &[KL],
        ins: &[PRef(KTD)],
        alias_zh: "汆点·欧拉线",
        alias_en: "Euler line of TriDot",
        explain_zh: "[out 0] 是汆点 [in 0] 的欧拉线",
        explain_en: "[out 0] is the Euler line of TriDot [in 0]",
        eval: |args| one(GeoObject::Line(tdot(args, 0).euler_line())),
    },
    MethodDef {
        name: "td_centers_tc",
        outs: &[KTD],
        ins: &[PRef(KTC)],
        alias_zh: "汆圆·三圆心",
        alias_en: "Centers of TriCircle",
        explain_zh: "[out 0] 是汆圆 [in 0] 三个圆的圆心组成的汆点",
        explain_en: "[out 0] is the TriDot of the three circle centers of TriCircle [in 0]",
        eval: |args| one(GeoObject::Tdot(tcir(args, 0).centers())),
    },
    MethodDef {
        name: "d_radcenter_tc",
        outs: &[KD],
        ins: &[PRef(KTC)],
        alias_zh: "汆圆·根心",
        alias_en: "Radical center of TriCircle",
        explain_zh: "[out 0] 是汆圆 [in 0] 三个圆的根心",
        explain_en: "[out 0] is the radical center of the three circles of TriCircle [in 0]",
        eval: |args| one(GeoObject::Dot(tcir(args, 0).radical_center())),
    },
    MethodDef {
        name: "tc_c_c_c",
        outs: &[KTC],
        ins: &[PRef(KC), PRef(KC), PRef(KC)],
        alias_zh: "汆圆·三圆",
        alias_en: "TriCircle from 3 conics",
        explain_zh: "[out 0] 是由三个圆锥曲线 [in 0]、[in 1]、[in 2] 组成的汆圆（按广义圆使用）",
        explain_en: "[out 0] is the TriCircle of conics [in 0], [in 1] and [in 2] (treated as generalized circles)",
        eval: |args| {
            one(GeoObject::Tcir(Tcir::new(
                conic(args, 0),
                conic(args, 1),
                conic(args, 2),
            )))
        },
    },
    MethodDef {
        name: "c_c_c_tc",
        outs: &[KC, KC, KC],
        ins: &[PRef(KTC)],
        alias_zh: "汆圆·三圆",
        alias_en: "Circles of TriCircle",
        explain_zh: "[out 0]、[out 1]、[out 2] 是汆圆 [in 0] 的三个圆",
        explain_en: "[out 0], [out 1] and [out 2] are the three circles of TriCircle [in 0]",
        eval: |args| {
            let [c1, c2, c3] = tcir(args, 0).circles();
            vec![
                GeoObject::Conic(c1),
                GeoObject::Conic(c2),
                GeoObject::Conic(c3),
            ]
        },
    },
    // ---- 多输出示范：圆锥曲线与直线的两个交点作为两个点 ----
    MethodDef {
        name: "d_d_ins_c_l",
        outs: &[KD, KD],
        ins: &[PRef(KC), PRef(KL)],
        alias_zh: "交点·两点",
        alias_en: "Intersection points",
        explain_zh: "[out 0]、[out 1] 是曲线 [in 0] 与直线 [in 1] 的交点",
        explain_en: "[out 0] and [out 1] are the intersections of conic [in 0] and line [in 1]",
        eval: |args| {
            let dd = conic(args, 0).intersect_line(&line(args, 1));
            vec![GeoObject::Dot(dd.p()), GeoObject::Dot(dd.q())]
        },
    },
    // ---- 解构复生量多输出：骈点解构为两点、叉线解构为两线 ----
    MethodDef {
        name: "d_d_dissoc_dd",
        outs: &[KD, KD],
        ins: &[PRef(KDD)],
        alias_zh: "骈点解构",
        alias_en: "Dissociate DuDot",
        explain_zh: "[out 0]、[out 1] 是骈点 [in 0] 的两个分点",
        explain_en: "[out 0] and [out 1] are the two dots of DuDot [in 0]",
        eval: |args| {
            let (p, q) = ddot(args, 0).dissoc();
            vec![GeoObject::Dot(p), GeoObject::Dot(q)]
        },
    },
    MethodDef {
        name: "l_l_dissoc_x",
        outs: &[KL, KL],
        ins: &[PRef(KXL)],
        alias_zh: "叉线解构",
        alias_en: "Dissociate CrossLine",
        explain_zh: "[out 0]、[out 1] 是叉线 [in 0] 的两条直线",
        explain_en: "[out 0] and [out 1] are the two lines of CrossLine [in 0]",
        eval: |args| {
            let (lm, ln) = xline(args, 0).dissoc();
            vec![GeoObject::Line(lm), GeoObject::Line(ln)]
        },
    },
    // ---- 参数顺序变体（UI 操作顺序与参数顺序对齐；语义与原命令相同） ----
    MethodDef {
        name: "d_invert_d_c",
        outs: &[KD],
        ins: &[PRef(KD), PRef(KC)],
        alias_zh: "反演点",
        alias_en: "Invert point",
        explain_zh: "[out 0] 是点 [in 0] 关于圆 [in 1] 的反演点",
        explain_en: "[out 0] is the inverse of point [in 0] with respect to circle [in 1]",
        eval: |args| {
            one(GeoObject::Dot(
                conic(args, 1).circle_invert_dot(&dot(args, 0)),
            ))
        },
    },
    MethodDef {
        name: "c_ellip_fp_d_dd",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KDD)],
        alias_zh: "椭圆·骈焦点+点",
        alias_en: "Ellipse by foci pair & point",
        explain_zh: "[out 0] 是以骈点 [in 1] 为焦点、过 [in 0] 的椭圆",
        explain_en: "[out 0] is the ellipse with DuDot [in 1] as foci through [in 0]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_foci_point_ellipse(
                ddot(args, 1),
                dot(args, 0),
            )))
        },
    },
    MethodDef {
        name: "c_hyper_fp_d_dd",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KDD)],
        alias_zh: "双曲线·骈焦点+点",
        alias_en: "Hyperbola by foci pair & point",
        explain_zh: "[out 0] 是以骈点 [in 1] 为焦点、过 [in 0] 的双曲线",
        explain_en: "[out 0] is the hyperbola with DuDot [in 1] as foci through [in 0]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_foci_point_hyperbola(
                ddot(args, 1),
                dot(args, 0),
            )))
        },
    },
    MethodDef {
        name: "c_hyper_ad_d_x",
        outs: &[KC],
        ins: &[PRef(KD), PRef(KXL)],
        alias_zh: "双曲线·渐近线+点",
        alias_en: "Hyperbola by asymptotes & point",
        explain_zh: "[out 0] 是以 [in 1] 为渐近线、过 [in 0] 的双曲线",
        explain_en: "[out 0] is the hyperbola with asymptotes [in 1] through [in 0]",
        eval: |args| {
            one(GeoObject::Conic(Conic::conic_from_asymptotes_dot(
                xline(args, 1),
                dot(args, 0),
            )))
        },
    },
    MethodDef {
        name: "l_par_l_d",
        outs: &[KL],
        ins: &[PRef(KL), PRef(KD)],
        alias_zh: "过点平行线",
        alias_en: "Parallel line through point",
        explain_zh: "[out 0] 是过点 [in 1] 且平行于直线 [in 0] 的直线",
        explain_en: "[out 0] is the line through point [in 1] parallel to line [in 0]",
        eval: |args| {
            one(GeoObject::Line(
                line(args, 0).parallel_through(&dot(args, 1)),
            ))
        },
    },
    MethodDef {
        name: "l_perp_l_d",
        outs: &[KL],
        ins: &[PRef(KL), PRef(KD)],
        alias_zh: "过点垂线",
        alias_en: "Perpendicular line through point",
        explain_zh: "[out 0] 是过点 [in 1] 且垂直于直线 [in 0] 的直线",
        explain_en: "[out 0] is the line through point [in 1] perpendicular to line [in 0]",
        eval: |args| {
            one(GeoObject::Line(
                line(args, 0).perpendicular_through(&dot(args, 1)),
            ))
        },
    },
    MethodDef {
        name: "l_conjdiam_l_c",
        outs: &[KL],
        ins: &[PRef(KL), PRef(KC)],
        alias_zh: "共轭直径",
        alias_en: "Conjugate diameter",
        explain_zh: "[out 0] 是直线 [in 0] 关于曲线 [in 1] 的共轭直径",
        explain_en: "[out 0] is the conjugate diameter of line [in 0] with respect to conic [in 1]",
        eval: |args| {
            one(GeoObject::Line(
                conic(args, 1).conic_conjugate_diameter(&line(args, 0)),
            ))
        },
    },
    MethodDef {
        name: "c_invert_l_c",
        outs: &[KC],
        ins: &[PRef(KL), PRef(KC)],
        alias_zh: "反演直线",
        alias_en: "Invert line",
        explain_zh: "[out 0] 是直线 [in 0] 关于圆 [in 1] 的反演",
        explain_en: "[out 0] is the inversion of line [in 0] with respect to circle [in 1]",
        eval: |args| {
            one(GeoObject::Conic(
                conic(args, 1).circle_invert_line(&line(args, 0)),
            ))
        },
    },
    MethodDef {
        name: "dd_ins_l_c",
        outs: &[KDD],
        ins: &[PRef(KL), PRef(KC)],
        alias_zh: "曲线与直线交骈点",
        alias_en: "Conic-line intersections",
        explain_zh: "[out 0] 是直线 [in 0] 与曲线 [in 1] 的交点",
        explain_en: "[out 0] is an intersection of line [in 0] and conic [in 1]",
        eval: |args| {
            one(GeoObject::Ddot(
                conic(args, 1).intersect_line(&line(args, 0)),
            ))
        },
    },
    MethodDef {
        name: "d_d_ins_l_c",
        outs: &[KD, KD],
        ins: &[PRef(KL), PRef(KC)],
        alias_zh: "交点·两点",
        alias_en: "Intersection points",
        explain_zh: "[out 0]、[out 1] 是直线 [in 0] 与曲线 [in 1] 的交点",
        explain_en: "[out 0] and [out 1] are the intersections of line [in 0] and conic [in 1]",
        eval: |args| {
            let dd = conic(args, 1).intersect_line(&line(args, 0));
            vec![GeoObject::Dot(dd.p()), GeoObject::Dot(dd.q())]
        },
    },
    MethodDef {
        name: "l_polar_c_d",
        outs: &[KL],
        ins: &[PRef(KC), PRef(KD)],
        alias_zh: "极线",
        alias_en: "Polar",
        explain_zh: "[out 0] 是点 [in 1] 关于曲线 [in 0] 的极线",
        explain_en: "[out 0] is the polar of point [in 1] with respect to conic [in 0]",
        eval: |args| one(GeoObject::Line(conic(args, 0).polar(&dot(args, 1)))),
    },
    MethodDef {
        name: "x_tangent_c_d",
        outs: &[KXL],
        ins: &[PRef(KC), PRef(KD)],
        alias_zh: "叉线·切线对",
        alias_en: "Tangent pair",
        explain_zh: "[out 0] 是点 [in 1] 到曲线 [in 0] 的切线对",
        explain_en: "[out 0] is the tangent pair from point [in 1] to conic [in 0]",
        eval: |args| one(GeoObject::XLine(conic(args, 0).tangents(&dot(args, 1)))),
    },
    MethodDef {
        name: "x_polar_dd_c",
        outs: &[KXL],
        ins: &[PRef(KDD), PRef(KC)],
        alias_zh: "叉线·骈点极线",
        alias_en: "Polars of DuDot",
        explain_zh: "[out 0] 是骈点 [in 0] 关于曲线 [in 1] 的极线",
        explain_en: "[out 0] is the polar pair of DuDot [in 0] with respect to conic [in 1]",
        eval: |args| one(GeoObject::XLine(ddot(args, 0).polar(conic(args, 1)))),
    },
    MethodDef {
        name: "x_perp_dd_l",
        outs: &[KXL],
        ins: &[PRef(KDD), PRef(KL)],
        alias_zh: "叉线·骈点垂线",
        alias_en: "Perpendiculars through DuDot",
        explain_zh: "[out 0] 是骈点 [in 0] 的两个分点分别作直线 [in 1] 的垂线组成的交叉直线",
        explain_en: "[out 0] is the CrossLine of the perpendiculars to line [in 1] through the two points of DuDot [in 0]",
        eval: |args| {
            one(GeoObject::XLine(
                ddot(args, 0).perpendicular_lines(&line(args, 1)),
            ))
        },
    },
    MethodDef {
        name: "x_par_dd_l",
        outs: &[KXL],
        ins: &[PRef(KDD), PRef(KL)],
        alias_zh: "叉线·骈点平行线",
        alias_en: "Parallels through DuDot",
        explain_zh: "[out 0] 是骈点 [in 0] 的两个分点分别作直线 [in 1] 的平行线组成的交叉直线",
        explain_en: "[out 0] is the CrossLine of the parallels to line [in 1] through the two points of DuDot [in 0]",
        eval: |args| {
            one(GeoObject::XLine(
                ddot(args, 0).parallel_lines(&line(args, 1)),
            ))
        },
    },
    MethodDef {
        name: "dd_polar_x_c",
        outs: &[KDD],
        ins: &[PRef(KXL), PRef(KC)],
        alias_zh: "骈点·叉线极点",
        alias_en: "Poles of CrossLine",
        explain_zh: "[out 0] 是交叉直线 [in 0] 的两条直线分别关于曲线 [in 1] 的极点组成的骈点",
        explain_en: "[out 0] is the DuDot of the poles of the two lines of CrossLine [in 0] with respect to conic [in 1]",
        eval: |args| one(GeoObject::Ddot(xline(args, 0).polar_points(conic(args, 1)))),
    },
    MethodDef {
        name: "b_zero_d",
        outs: &[KB],
        ins: &[PRef(KD)],
        alias_zh: "零对象判定：点",
        alias_en: "Is zero",
        explain_zh: "[out 0] 判定 [in 0] 是否为零对象",
        explain_en: "[out 0] checks whether [in 0] is zero",
        eval: |args| one(GeoObject::Bool(dot(args, 0).is_zero())),
    },
    MethodDef {
        name: "b_zero_l",
        outs: &[KB],
        ins: &[PRef(KL)],
        alias_zh: "零对象判定：线",
        alias_en: "Is zero",
        explain_zh: "[out 0] 判定 [in 0] 是否为零对象",
        explain_en: "[out 0] checks whether [in 0] is zero",
        eval: |args| one(GeoObject::Bool(line(args, 0).is_zero())),
    },
    MethodDef {
        name: "b_zero_c",
        outs: &[KB],
        ins: &[PRef(KC)],
        alias_zh: "零对象判定：曲线",
        alias_en: "Is zero",
        explain_zh: "[out 0] 判定 [in 0] 是否为零对象",
        explain_en: "[out 0] checks whether [in 0] is zero",
        eval: |args| one(GeoObject::Bool(conic(args, 0).is_zero())),
    },
    MethodDef {
        name: "b_zero_x",
        outs: &[KB],
        ins: &[PRef(KXL)],
        alias_zh: "零对象判定：叉线",
        alias_en: "Is zero",
        explain_zh: "[out 0] 判定 [in 0] 是否为零对象",
        explain_en: "[out 0] checks whether [in 0] is zero",
        eval: |args| one(GeoObject::Bool(xline(args, 0).is_zero())),
    },
    MethodDef {
        name: "b_zero_td",
        outs: &[KB],
        ins: &[PRef(KTD)],
        alias_zh: "零对象判定：汆点",
        alias_en: "Is zero",
        explain_zh: "[out 0] 判定 [in 0] 是否为零对象",
        explain_en: "[out 0] checks whether [in 0] is zero",
        eval: |args| one(GeoObject::Bool(tdot(args, 0).is_zero())),
    },
    MethodDef {
        name: "b_zero_tl",
        outs: &[KB],
        ins: &[PRef(KTL)],
        alias_zh: "零对象判定：汆线",
        alias_en: "Is zero",
        explain_zh: "[out 0] 判定 [in 0] 是否为零对象",
        explain_en: "[out 0] checks whether [in 0] is zero",
        eval: |args| one(GeoObject::Bool(tline(args, 0).is_zero())),
    },
    MethodDef {
        name: "b_zero_tc",
        outs: &[KB],
        ins: &[PRef(KTC)],
        alias_zh: "零对象判定：汆圆",
        alias_en: "Is zero",
        explain_zh: "[out 0] 判定 [in 0] 是否为零对象",
        explain_en: "[out 0] checks whether [in 0] is zero",
        eval: |args| one(GeoObject::Bool(tcir(args, 0).is_zero())),
    },
    MethodDef {
        name: "b_inf_d",
        outs: &[KB],
        ins: &[PRef(KD)],
        alias_zh: "无穷远判定：点",
        alias_en: "Is at infinity",
        explain_zh: "[out 0] 判定 [in 0] 是否位于无穷远处",
        explain_en: "[out 0] checks whether [in 0] is at infinity",
        eval: |args| one(GeoObject::Bool(dot(args, 0).is_at_infinity())),
    },
    MethodDef {
        name: "b_inf_l",
        outs: &[KB],
        ins: &[PRef(KL)],
        alias_zh: "无穷远判定：线",
        alias_en: "Is at infinity",
        explain_zh: "[out 0] 判定 [in 0] 是否位于无穷远处",
        explain_en: "[out 0] checks whether [in 0] is at infinity",
        eval: |args| one(GeoObject::Bool(line(args, 0).is_at_infinity())),
    },
    MethodDef {
        name: "b_real_d",
        outs: &[KB],
        ins: &[PRef(KD)],
        alias_zh: "射影实判定：点",
        alias_en: "Is projectively real",
        explain_zh: "[out 0] 判定 [in 0] 是否射影实",
        explain_en: "[out 0] checks whether [in 0] is projectively real",
        eval: |args| one(GeoObject::Bool(dot(args, 0).is_real())),
    },
    MethodDef {
        name: "b_real_l",
        outs: &[KB],
        ins: &[PRef(KL)],
        alias_zh: "射影实判定：线",
        alias_en: "Is projectively real",
        explain_zh: "[out 0] 判定 [in 0] 是否射影实",
        explain_en: "[out 0] checks whether [in 0] is projectively real",
        eval: |args| one(GeoObject::Bool(line(args, 0).is_real())),
    },
    MethodDef {
        name: "b_real_c",
        outs: &[KB],
        ins: &[PRef(KC)],
        alias_zh: "射影实判定：曲线",
        alias_en: "Is projectively real",
        explain_zh: "[out 0] 判定 [in 0] 是否射影实",
        explain_en: "[out 0] checks whether [in 0] is projectively real",
        eval: |args| one(GeoObject::Bool(conic(args, 0).is_real())),
    },
    MethodDef {
        name: "b_real_dd",
        outs: &[KB],
        ins: &[PRef(KDD)],
        alias_zh: "射影实判定：骈点",
        alias_en: "Is projectively real",
        explain_zh: "[out 0] 判定 [in 0] 是否射影实",
        explain_en: "[out 0] checks whether [in 0] is projectively real",
        eval: |args| one(GeoObject::Bool(ddot(args, 0).is_real())),
    },
    MethodDef {
        name: "b_real_qd",
        outs: &[KB],
        ins: &[PRef(KQ)],
        alias_zh: "射影实判定：合点",
        alias_en: "Is projectively real",
        explain_zh: "[out 0] 判定 [in 0] 是否射影实",
        explain_en: "[out 0] checks whether [in 0] is projectively real",
        eval: |args| one(GeoObject::Bool(qdot(args, 0).is_real())),
    },
    MethodDef {
        name: "b_real_x",
        outs: &[KB],
        ins: &[PRef(KXL)],
        alias_zh: "射影实判定：叉线",
        alias_en: "Is projectively real",
        explain_zh: "[out 0] 判定 [in 0] 是否射影实",
        explain_en: "[out 0] checks whether [in 0] is projectively real",
        eval: |args| one(GeoObject::Bool(xline(args, 0).is_real())),
    },
    MethodDef {
        name: "b_real_dx",
        outs: &[KB],
        ins: &[PRef(KDXL)],
        alias_zh: "射影实判定：骈叉线",
        alias_en: "Is projectively real",
        explain_zh: "[out 0] 判定 [in 0] 是否射影实",
        explain_en: "[out 0] checks whether [in 0] is projectively real",
        eval: |args| one(GeoObject::Bool(dxline(args, 0).is_real())),
    },
    MethodDef {
        name: "b_real_td",
        outs: &[KB],
        ins: &[PRef(KTD)],
        alias_zh: "射影实判定：汆点",
        alias_en: "Is projectively real",
        explain_zh: "[out 0] 判定 [in 0] 是否射影实",
        explain_en: "[out 0] checks whether [in 0] is projectively real",
        eval: |args| one(GeoObject::Bool(tdot(args, 0).is_real())),
    },
    MethodDef {
        name: "b_real_tl",
        outs: &[KB],
        ins: &[PRef(KTL)],
        alias_zh: "射影实判定：汆线",
        alias_en: "Is projectively real",
        explain_zh: "[out 0] 判定 [in 0] 是否射影实",
        explain_en: "[out 0] checks whether [in 0] is projectively real",
        eval: |args| one(GeoObject::Bool(tline(args, 0).is_real())),
    },
    MethodDef {
        name: "b_real_tc",
        outs: &[KB],
        ins: &[PRef(KTC)],
        alias_zh: "射影实判定：汆圆",
        alias_en: "Is projectively real",
        explain_zh: "[out 0] 判定 [in 0] 是否射影实",
        explain_en: "[out 0] checks whether [in 0] is projectively real",
        eval: |args| one(GeoObject::Bool(tcir(args, 0).is_real())),
    },
    MethodDef {
        name: "b_allreal_d",
        outs: &[KB],
        ins: &[PRef(KD)],
        alias_zh: "严格实判定：点",
        alias_en: "Is strictly real",
        explain_zh: "[out 0] 判定 [in 0] 是否严格实",
        explain_en: "[out 0] checks whether [in 0] is strictly real",
        eval: |args| one(GeoObject::Bool(dot(args, 0).is_all_real())),
    },
    MethodDef {
        name: "b_allreal_l",
        outs: &[KB],
        ins: &[PRef(KL)],
        alias_zh: "严格实判定：线",
        alias_en: "Is strictly real",
        explain_zh: "[out 0] 判定 [in 0] 是否严格实",
        explain_en: "[out 0] checks whether [in 0] is strictly real",
        eval: |args| one(GeoObject::Bool(line(args, 0).is_all_real())),
    },
    MethodDef {
        name: "b_allreal_c",
        outs: &[KB],
        ins: &[PRef(KC)],
        alias_zh: "严格实判定：曲线",
        alias_en: "Is strictly real",
        explain_zh: "[out 0] 判定 [in 0] 是否严格实",
        explain_en: "[out 0] checks whether [in 0] is strictly real",
        eval: |args| one(GeoObject::Bool(conic(args, 0).is_all_real())),
    },
    MethodDef {
        name: "b_allreal_dd",
        outs: &[KB],
        ins: &[PRef(KDD)],
        alias_zh: "严格实判定：骈点",
        alias_en: "Is strictly real",
        explain_zh: "[out 0] 判定 [in 0] 是否严格实",
        explain_en: "[out 0] checks whether [in 0] is strictly real",
        eval: |args| one(GeoObject::Bool(ddot(args, 0).is_all_real())),
    },
    MethodDef {
        name: "b_allreal_qd",
        outs: &[KB],
        ins: &[PRef(KQ)],
        alias_zh: "严格实判定：合点",
        alias_en: "Is strictly real",
        explain_zh: "[out 0] 判定 [in 0] 是否严格实",
        explain_en: "[out 0] checks whether [in 0] is strictly real",
        eval: |args| one(GeoObject::Bool(qdot(args, 0).is_all_real())),
    },
    MethodDef {
        name: "b_allreal_x",
        outs: &[KB],
        ins: &[PRef(KXL)],
        alias_zh: "严格实判定：叉线",
        alias_en: "Is strictly real",
        explain_zh: "[out 0] 判定 [in 0] 是否严格实",
        explain_en: "[out 0] checks whether [in 0] is strictly real",
        eval: |args| one(GeoObject::Bool(xline(args, 0).is_all_real())),
    },
    MethodDef {
        name: "b_allreal_dx",
        outs: &[KB],
        ins: &[PRef(KDXL)],
        alias_zh: "严格实判定：骈叉线",
        alias_en: "Is strictly real",
        explain_zh: "[out 0] 判定 [in 0] 是否严格实",
        explain_en: "[out 0] checks whether [in 0] is strictly real",
        eval: |args| one(GeoObject::Bool(dxline(args, 0).is_all_real())),
    },
    MethodDef {
        name: "b_allreal_td",
        outs: &[KB],
        ins: &[PRef(KTD)],
        alias_zh: "严格实判定：汆点",
        alias_en: "Is strictly real",
        explain_zh: "[out 0] 判定 [in 0] 是否严格实",
        explain_en: "[out 0] checks whether [in 0] is strictly real",
        eval: |args| one(GeoObject::Bool(tdot(args, 0).is_all_real())),
    },
    MethodDef {
        name: "b_allreal_tl",
        outs: &[KB],
        ins: &[PRef(KTL)],
        alias_zh: "严格实判定：汆线",
        alias_en: "Is strictly real",
        explain_zh: "[out 0] 判定 [in 0] 是否严格实",
        explain_en: "[out 0] checks whether [in 0] is strictly real",
        eval: |args| one(GeoObject::Bool(tline(args, 0).is_all_real())),
    },
    MethodDef {
        name: "b_allreal_tc",
        outs: &[KB],
        ins: &[PRef(KTC)],
        alias_zh: "严格实判定：汆圆",
        alias_en: "Is strictly real",
        explain_zh: "[out 0] 判定 [in 0] 是否严格实",
        explain_en: "[out 0] checks whether [in 0] is strictly real",
        eval: |args| one(GeoObject::Bool(tcir(args, 0).is_all_real())),
    },
    MethodDef {
        name: "b_finite_d",
        outs: &[KB],
        ins: &[PRef(KD)],
        alias_zh: "有限性判定：点",
        alias_en: "Is finite",
        explain_zh: "[out 0] 判定 [in 0] 是否所有分量有限",
        explain_en: "[out 0] checks whether [in 0] is finite",
        eval: |args| one(GeoObject::Bool(dot(args, 0).is_finite())),
    },
    MethodDef {
        name: "b_finite_l",
        outs: &[KB],
        ins: &[PRef(KL)],
        alias_zh: "有限性判定：线",
        alias_en: "Is finite",
        explain_zh: "[out 0] 判定 [in 0] 是否所有分量有限",
        explain_en: "[out 0] checks whether [in 0] is finite",
        eval: |args| one(GeoObject::Bool(line(args, 0).is_finite())),
    },
    MethodDef {
        name: "b_finite_c",
        outs: &[KB],
        ins: &[PRef(KC)],
        alias_zh: "有限性判定：曲线",
        alias_en: "Is finite",
        explain_zh: "[out 0] 判定 [in 0] 是否所有分量有限",
        explain_en: "[out 0] checks whether [in 0] is finite",
        eval: |args| one(GeoObject::Bool(conic(args, 0).is_finite())),
    },
    MethodDef {
        name: "b_finite_dd",
        outs: &[KB],
        ins: &[PRef(KDD)],
        alias_zh: "有限性判定：骈点",
        alias_en: "Is finite",
        explain_zh: "[out 0] 判定 [in 0] 是否所有分量有限",
        explain_en: "[out 0] checks whether [in 0] is finite",
        eval: |args| one(GeoObject::Bool(ddot(args, 0).is_finite())),
    },
    MethodDef {
        name: "b_finite_x",
        outs: &[KB],
        ins: &[PRef(KXL)],
        alias_zh: "有限性判定：叉线",
        alias_en: "Is finite",
        explain_zh: "[out 0] 判定 [in 0] 是否所有分量有限",
        explain_en: "[out 0] checks whether [in 0] is finite",
        eval: |args| one(GeoObject::Bool(xline(args, 0).is_finite())),
    },
    MethodDef {
        name: "b_finite_dx",
        outs: &[KB],
        ins: &[PRef(KDXL)],
        alias_zh: "有限性判定：骈叉线",
        alias_en: "Is finite",
        explain_zh: "[out 0] 判定 [in 0] 是否所有分量有限",
        explain_en: "[out 0] checks whether [in 0] is finite",
        eval: |args| one(GeoObject::Bool(dxline(args, 0).is_finite())),
    },
    MethodDef {
        name: "b_finite_td",
        outs: &[KB],
        ins: &[PRef(KTD)],
        alias_zh: "有限性判定：汆点",
        alias_en: "Is finite",
        explain_zh: "[out 0] 判定 [in 0] 是否所有分量有限",
        explain_en: "[out 0] checks whether [in 0] is finite",
        eval: |args| one(GeoObject::Bool(tdot(args, 0).is_finite())),
    },
    MethodDef {
        name: "b_finite_tl",
        outs: &[KB],
        ins: &[PRef(KTL)],
        alias_zh: "有限性判定：汆线",
        alias_en: "Is finite",
        explain_zh: "[out 0] 判定 [in 0] 是否所有分量有限",
        explain_en: "[out 0] checks whether [in 0] is finite",
        eval: |args| one(GeoObject::Bool(tline(args, 0).is_finite())),
    },
    MethodDef {
        name: "b_finite_tc",
        outs: &[KB],
        ins: &[PRef(KTC)],
        alias_zh: "有限性判定：汆圆",
        alias_en: "Is finite",
        explain_zh: "[out 0] 判定 [in 0] 是否所有分量有限",
        explain_en: "[out 0] checks whether [in 0] is finite",
        eval: |args| one(GeoObject::Bool(tcir(args, 0).is_finite())),
    },
    MethodDef {
        name: "b_eq_d_d",
        outs: &[KB],
        ins: &[PRef(KD), PRef(KD)],
        alias_zh: "点近似相等",
        alias_en: "Approx equal",
        explain_zh: "[out 0] 判定 [in 0] 与 [in 1] 是否射影近似相等",
        explain_en: "[out 0] checks whether [in 0] and [in 1] are projectively approximately equal",
        eval: |args| {
            one(GeoObject::Bool(
                dot(args, 0).approx_eq(&dot(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_eq_l_l",
        outs: &[KB],
        ins: &[PRef(KL), PRef(KL)],
        alias_zh: "线近似相等",
        alias_en: "Approx equal",
        explain_zh: "[out 0] 判定 [in 0] 与 [in 1] 是否射影近似相等",
        explain_en: "[out 0] checks whether [in 0] and [in 1] are projectively approximately equal",
        eval: |args| {
            one(GeoObject::Bool(
                line(args, 0).approx_eq(&line(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_eq_c_c",
        outs: &[KB],
        ins: &[PRef(KC), PRef(KC)],
        alias_zh: "曲线近似相等",
        alias_en: "Approx equal",
        explain_zh: "[out 0] 判定 [in 0] 与 [in 1] 是否射影近似相等",
        explain_en: "[out 0] checks whether [in 0] and [in 1] are projectively approximately equal",
        eval: |args| {
            one(GeoObject::Bool(
                conic(args, 0).approx_eq(&conic(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_eq_dd_dd",
        outs: &[KB],
        ins: &[PRef(KDD), PRef(KDD)],
        alias_zh: "骈点近似相等",
        alias_en: "Approx equal",
        explain_zh: "[out 0] 判定 [in 0] 与 [in 1] 是否射影近似相等",
        explain_en: "[out 0] checks whether [in 0] and [in 1] are projectively approximately equal",
        eval: |args| {
            one(GeoObject::Bool(
                ddot(args, 0).approx_eq(&ddot(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_eq_qd_qd",
        outs: &[KB],
        ins: &[PRef(KQ), PRef(KQ)],
        alias_zh: "合点近似相等",
        alias_en: "Approx equal",
        explain_zh: "[out 0] 判定 [in 0] 与 [in 1] 是否射影近似相等",
        explain_en: "[out 0] checks whether [in 0] and [in 1] are projectively approximately equal",
        eval: |args| {
            one(GeoObject::Bool(
                qdot(args, 0).approx_eq(&qdot(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_eq_x_x",
        outs: &[KB],
        ins: &[PRef(KXL), PRef(KXL)],
        alias_zh: "叉线近似相等",
        alias_en: "Approx equal",
        explain_zh: "[out 0] 判定 [in 0] 与 [in 1] 是否射影近似相等",
        explain_en: "[out 0] checks whether [in 0] and [in 1] are projectively approximately equal",
        eval: |args| {
            one(GeoObject::Bool(
                xline(args, 0).approx_eq(&xline(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_eq_dx_dx",
        outs: &[KB],
        ins: &[PRef(KDXL), PRef(KDXL)],
        alias_zh: "骈叉线近似相等",
        alias_en: "Approx equal",
        explain_zh: "[out 0] 判定 [in 0] 与 [in 1] 是否射影近似相等",
        explain_en: "[out 0] checks whether [in 0] and [in 1] are projectively approximately equal",
        eval: |args| {
            one(GeoObject::Bool(
                dxline(args, 0).approx_eq(&dxline(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_eq_td_td",
        outs: &[KB],
        ins: &[PRef(KTD), PRef(KTD)],
        alias_zh: "汆点近似相等",
        alias_en: "Approx equal",
        explain_zh: "[out 0] 判定 [in 0] 与 [in 1] 是否射影近似相等",
        explain_en: "[out 0] checks whether [in 0] and [in 1] are projectively approximately equal",
        eval: |args| {
            one(GeoObject::Bool(
                tdot(args, 0).approx_eq(&tdot(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_eq_tl_tl",
        outs: &[KB],
        ins: &[PRef(KTL), PRef(KTL)],
        alias_zh: "汆线近似相等",
        alias_en: "Approx equal",
        explain_zh: "[out 0] 判定 [in 0] 与 [in 1] 是否射影近似相等",
        explain_en: "[out 0] checks whether [in 0] and [in 1] are projectively approximately equal",
        eval: |args| {
            one(GeoObject::Bool(
                tline(args, 0).approx_eq(&tline(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_eq_tc_tc",
        outs: &[KB],
        ins: &[PRef(KTC), PRef(KTC)],
        alias_zh: "汆圆近似相等",
        alias_en: "Approx equal",
        explain_zh: "[out 0] 判定 [in 0] 与 [in 1] 是否射影近似相等",
        explain_en: "[out 0] checks whether [in 0] and [in 1] are projectively approximately equal",
        eval: |args| {
            one(GeoObject::Bool(
                tcir(args, 0).approx_eq(&tcir(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_on_d_l",
        outs: &[KB],
        ins: &[PRef(KD), PRef(KL)],
        alias_zh: "点在线上",
        alias_en: "Point on line",
        explain_zh: "[out 0] 判定点 [in 0] 是否在直线 [in 1] 上",
        explain_en: "[out 0] checks whether point [in 0] lies on line [in 1]",
        eval: |args| {
            one(GeoObject::Bool(
                dot(args, 0).is_on_line(line(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_on_d_c",
        outs: &[KB],
        ins: &[PRef(KD), PRef(KC)],
        alias_zh: "点在曲线上",
        alias_en: "Point on conic",
        explain_zh: "[out 0] 判定点 [in 0] 是否在曲线 [in 1] 上",
        explain_en: "[out 0] checks whether point [in 0] lies on conic [in 1]",
        eval: |args| {
            one(GeoObject::Bool(
                conic(args, 1).contains(&dot(args, 0), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_in_d_dd",
        outs: &[KB],
        ins: &[PRef(KD), PRef(KDD)],
        alias_zh: "点属于骈点",
        alias_en: "Point in DuDot",
        explain_zh: "[out 0] 判定点 [in 0] 是否属于骈点 [in 1]",
        explain_en: "[out 0] checks whether point [in 0] belongs to DuDot [in 1]",
        eval: |args| {
            one(GeoObject::Bool(
                ddot(args, 1).contains(&dot(args, 0), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_col_d_d_d",
        outs: &[KB],
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "三点共线",
        alias_en: "Collinear",
        explain_zh: "[out 0] 判定点 [in 0]、[in 1]、[in 2] 是否共线",
        explain_en: "[out 0] checks whether points [in 0], [in 1] and [in 2] are collinear",
        eval: |args| {
            one(GeoObject::Bool(dot(args, 0).is_collinear(
                dot(args, 1),
                dot(args, 2),
                PRED_EPS,
            )))
        },
    },
    MethodDef {
        name: "b_par_l_l",
        outs: &[KB],
        ins: &[PRef(KL), PRef(KL)],
        alias_zh: "两线平行",
        alias_en: "Parallel lines",
        explain_zh: "[out 0] 判定直线 [in 0] 与 [in 1] 是否平行",
        explain_en: "[out 0] checks whether lines [in 0] and [in 1] are parallel",
        eval: |args| {
            one(GeoObject::Bool(
                line(args, 0).is_pall(line(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_perp_l_l",
        outs: &[KB],
        ins: &[PRef(KL), PRef(KL)],
        alias_zh: "两线垂直",
        alias_en: "Perpendicular lines",
        explain_zh: "[out 0] 判定直线 [in 0] 与 [in 1] 是否垂直",
        explain_en: "[out 0] checks whether lines [in 0] and [in 1] are perpendicular",
        eval: |args| {
            one(GeoObject::Bool(
                line(args, 0).is_vert(line(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_tang_l_c",
        outs: &[KB],
        ins: &[PRef(KL), PRef(KC)],
        alias_zh: "直线与曲线相切",
        alias_en: "Line tangent to conic",
        explain_zh: "[out 0] 判定直线 [in 0] 是否与曲线 [in 1] 相切",
        explain_en: "[out 0] checks whether line [in 0] is tangent to conic [in 1]",
        eval: |args| {
            one(GeoObject::Bool(
                conic(args, 1).is_tangent_line(&line(args, 0), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_line_c",
        outs: &[KB],
        ins: &[PRef(KC)],
        alias_zh: "二重直线型",
        alias_en: "Is double line",
        explain_zh: "[out 0] 判定曲线 [in 0] 是否为二重直线（秩 1）",
        explain_en: "[out 0] checks whether conic [in 0] is a double line (rank 1)",
        eval: |args| one(GeoObject::Bool(conic(args, 0).is_line(PRED_EPS))),
    },
    MethodDef {
        name: "b_xline_c",
        outs: &[KB],
        ins: &[PRef(KC)],
        alias_zh: "两直线型",
        alias_en: "Is two lines",
        explain_zh: "[out 0] 判定曲线 [in 0] 是否为两条相异直线（秩 2）",
        explain_en: "[out 0] checks whether conic [in 0] is a pair of distinct lines (rank 2)",
        eval: |args| one(GeoObject::Bool(conic(args, 0).is_xline(PRED_EPS))),
    },
    MethodDef {
        name: "b_dot_c",
        outs: &[KB],
        ins: &[PRef(KC)],
        alias_zh: "单点型",
        alias_en: "Is point conic",
        explain_zh: "[out 0] 判定曲线 [in 0] 是否为单点/点圆",
        explain_en: "[out 0] checks whether conic [in 0] is a point/point-circle conic",
        eval: |args| one(GeoObject::Bool(conic(args, 0).is_dot(PRED_EPS))),
    },
    MethodDef {
        name: "b_symm_c",
        outs: &[KB],
        ins: &[PRef(KC)],
        alias_zh: "对称性判定",
        alias_en: "Is symmetric",
        explain_zh: "[out 0] 判定曲线矩阵 [in 0] 是否对称",
        explain_en: "[out 0] checks whether conic matrix [in 0] is symmetric",
        eval: |args| one(GeoObject::Bool(conic(args, 0).is_symmetric())),
    },
    MethodDef {
        name: "b_deg_c",
        outs: &[KB],
        ins: &[PRef(KC)],
        alias_zh: "退化判定",
        alias_en: "Is degenerate",
        explain_zh: "[out 0] 判定曲线 [in 0] 是否退化（秩小于 3）",
        explain_en: "[out 0] checks whether conic [in 0] is degenerate (rank < 3)",
        eval: |args| one(GeoObject::Bool(conic(args, 0).is_degenerate(PRED_EPS))),
    },
    MethodDef {
        name: "b_circle_c",
        outs: &[KB],
        ins: &[PRef(KC)],
        alias_zh: "圆判定",
        alias_en: "Is circle",
        explain_zh: "[out 0] 判定曲线 [in 0] 是否为非退化圆",
        explain_en: "[out 0] checks whether conic [in 0] is a nondegenerate circle",
        eval: |args| one(GeoObject::Bool(conic(args, 0).is_circle(PRED_EPS))),
    },
    MethodDef {
        name: "b_gencircle_c",
        outs: &[KB],
        ins: &[PRef(KC)],
        alias_zh: "广义圆判定",
        alias_en: "Is generalized circle",
        explain_zh: "[out 0] 判定曲线 [in 0] 是否属于广义圆空间",
        explain_en: "[out 0] checks whether conic [in 0] is a generalized circle",
        eval: |args| {
            one(GeoObject::Bool(
                conic(args, 0).is_generalized_circle(PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_genline_c",
        outs: &[KB],
        ins: &[PRef(KC)],
        alias_zh: "广义直线判定",
        alias_en: "Is generalized line",
        explain_zh: "[out 0] 判定曲线 [in 0] 是否为广义圆意义下的直线",
        explain_en: "[out 0] checks whether conic [in 0] is a generalized line",
        eval: |args| {
            one(GeoObject::Bool(
                conic(args, 0).is_generalized_line(PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_gencircles_tc",
        outs: &[KB],
        ins: &[PRef(KTC)],
        alias_zh: "三圆广义圆判定",
        alias_en: "All generalized circles",
        explain_zh: "[out 0] 判定汆圆 [in 0] 的三个成员是否都属于广义圆",
        explain_en: "[out 0] checks whether all three members of TriCircle [in 0] are generalized circles",
        eval: |args| {
            one(GeoObject::Bool(
                tcir(args, 0).is_generalized_circles(PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_orth_c_c",
        outs: &[KB],
        ins: &[PRef(KC), PRef(KC)],
        alias_zh: "两圆正交",
        alias_en: "Orthogonal circles",
        explain_zh: "[out 0] 判定广义圆 [in 0] 与 [in 1] 是否正交",
        explain_en: "[out 0] checks whether generalized circles [in 0] and [in 1] are orthogonal",
        eval: |args| {
            one(GeoObject::Bool(
                conic(args, 0).circle_orthogonal(&conic(args, 1), PRED_EPS),
            ))
        },
    },
    MethodDef {
        name: "b_conjdir_c_l_l",
        outs: &[KB],
        ins: &[PRef(KC), PRef(KL), PRef(KL)],
        alias_zh: "共轭方向判定",
        alias_en: "Conjugate directions",
        explain_zh: "[out 0] 判定直线 [in 1] 与 [in 2] 的方向是否关于曲线 [in 0] 共轭",
        explain_en: "[out 0] checks whether directions of lines [in 1] and [in 2] are conjugate with respect to conic [in 0]",
        eval: |args| {
            one(GeoObject::Bool(
                conic(args, 0).conic_are_conjugate_directions(
                    &line(args, 1),
                    &line(args, 2),
                    PRED_EPS,
                ),
            ))
        },
    },
    // ---- 布尔运算 ----
    MethodDef {
        name: "b_not_b",
        outs: &[KB],
        ins: &[PRef(KB)],
        alias_zh: "非",
        alias_en: "NOT",
        explain_zh: "[out 0] 是 [in 0] 的逻辑非",
        explain_en: "[out 0] is the logical NOT of [in 0]",
        eval: |args| one(GeoObject::Bool(!bool_arg(args, 0))),
    },
    MethodDef {
        name: "b_and_b_b",
        outs: &[KB],
        ins: &[PRef(KB), PRef(KB)],
        alias_zh: "与",
        alias_en: "AND",
        explain_zh: "[out 0] 是 [in 0] 与 [in 1] 的逻辑与",
        explain_en: "[out 0] is the logical AND of [in 0] and [in 1]",
        eval: |args| one(GeoObject::Bool(bool_arg(args, 0) && bool_arg(args, 1))),
    },
    MethodDef {
        name: "b_or_b_b",
        outs: &[KB],
        ins: &[PRef(KB), PRef(KB)],
        alias_zh: "或",
        alias_en: "OR",
        explain_zh: "[out 0] 是 [in 0] 与 [in 1] 的逻辑或",
        explain_en: "[out 0] is the logical OR of [in 0] and [in 1]",
        eval: |args| one(GeoObject::Bool(bool_arg(args, 0) || bool_arg(args, 1))),
    },
    MethodDef {
        name: "b_xor_b_b",
        outs: &[KB],
        ins: &[PRef(KB), PRef(KB)],
        alias_zh: "异或",
        alias_en: "XOR",
        explain_zh: "[out 0] 是 [in 0] 与 [in 1] 的逻辑异或",
        explain_en: "[out 0] is the logical XOR of [in 0] and [in 1]",
        eval: |args| one(GeoObject::Bool(bool_arg(args, 0) ^ bool_arg(args, 1))),
    },
    MethodDef {
        name: "b_nand_b_b",
        outs: &[KB],
        ins: &[PRef(KB), PRef(KB)],
        alias_zh: "与非",
        alias_en: "NAND",
        explain_zh: "[out 0] 是 [in 0] 与 [in 1] 的逻辑与非",
        explain_en: "[out 0] is the logical NAND of [in 0] and [in 1]",
        eval: |args| one(GeoObject::Bool(!(bool_arg(args, 0) && bool_arg(args, 1)))),
    },
    MethodDef {
        name: "b_nor_b_b",
        outs: &[KB],
        ins: &[PRef(KB), PRef(KB)],
        alias_zh: "或非",
        alias_en: "NOR",
        explain_zh: "[out 0] 是 [in 0] 与 [in 1] 的逻辑或非",
        explain_en: "[out 0] is the logical NOR of [in 0] and [in 1]",
        eval: |args| one(GeoObject::Bool(!(bool_arg(args, 0) || bool_arg(args, 1)))),
    },
    MethodDef {
        name: "b_xnor_b_b",
        outs: &[KB],
        ins: &[PRef(KB), PRef(KB)],
        alias_zh: "同或",
        alias_en: "XNOR",
        explain_zh: "[out 0] 是 [in 0] 与 [in 1] 的逻辑同或",
        explain_en: "[out 0] is the logical XNOR of [in 0] and [in 1]",
        eval: |args| one(GeoObject::Bool(bool_arg(args, 0) == bool_arg(args, 1))),
    },
    MethodDef {
        name: "b_implies_b_b",
        outs: &[KB],
        ins: &[PRef(KB), PRef(KB)],
        alias_zh: "蕴含",
        alias_en: "IMPLIES",
        explain_zh: "[out 0] 是 [in 0] 蕴含 [in 1] 的逻辑结果",
        explain_en: "[out 0] is the logical implication [in 0] implies [in 1]",
        eval: |args| one(GeoObject::Bool(!bool_arg(args, 0) || bool_arg(args, 1))),
    },
    // ---- 实数 ----
    MethodDef {
        name: "f_add_f_f",
        outs: &[KF],
        ins: &[PLit, PLit],
        alias_zh: "加",
        alias_en: "Add",
        explain_zh: "[out 0] 是 [in 0] 与 [in 1] 的和",
        explain_en: "[out 0] is the sum of [in 0] and [in 1]",
        eval: |args| one(GeoObject::Float(lit(args, 0) + lit(args, 1))),
    },
    MethodDef {
        name: "f_sub_f_f",
        outs: &[KF],
        ins: &[PLit, PLit],
        alias_zh: "减",
        alias_en: "Subtract",
        explain_zh: "[out 0] 是 [in 0] 减 [in 1] 的差",
        explain_en: "[out 0] is [in 0] minus [in 1]",
        eval: |args| one(GeoObject::Float(lit(args, 0) - lit(args, 1))),
    },
    MethodDef {
        name: "f_mul_f_f",
        outs: &[KF],
        ins: &[PLit, PLit],
        alias_zh: "乘",
        alias_en: "Multiply",
        explain_zh: "[out 0] 是 [in 0] 与 [in 1] 的积",
        explain_en: "[out 0] is the product of [in 0] and [in 1]",
        eval: |args| one(GeoObject::Float(lit(args, 0) * lit(args, 1))),
    },
    MethodDef {
        name: "f_div_f_f",
        outs: &[KF],
        ins: &[PLit, PLit],
        alias_zh: "除",
        alias_en: "Divide",
        explain_zh: "[out 0] 是 [in 0] 除以 [in 1] 的商",
        explain_en: "[out 0] is [in 0] divided by [in 1]",
        eval: |args| one(GeoObject::Float(lit(args, 0) / lit(args, 1))),
    },
    MethodDef {
        name: "f_pow_f_f",
        outs: &[KF],
        ins: &[PLit, PLit],
        alias_zh: "幂",
        alias_en: "Power",
        explain_zh: "[out 0] 是 [in 0] 的 [in 1] 次幂",
        explain_en: "[out 0] is [in 0] raised to [in 1]",
        eval: |args| one(GeoObject::Float(lit(args, 0).powf(lit(args, 1)))),
    },
    MethodDef {
        name: "f_min_f_f",
        outs: &[KF],
        ins: &[PLit, PLit],
        alias_zh: "最小值",
        alias_en: "Min",
        explain_zh: "[out 0] 是 [in 0] 与 [in 1] 中较小的值",
        explain_en: "[out 0] is the smaller of [in 0] and [in 1]",
        eval: |args| one(GeoObject::Float(lit(args, 0).min(lit(args, 1)))),
    },
    MethodDef {
        name: "f_max_f_f",
        outs: &[KF],
        ins: &[PLit, PLit],
        alias_zh: "最大值",
        alias_en: "Max",
        explain_zh: "[out 0] 是 [in 0] 与 [in 1] 中较大的值",
        explain_en: "[out 0] is the larger of [in 0] and [in 1]",
        eval: |args| one(GeoObject::Float(lit(args, 0).max(lit(args, 1)))),
    },
    MethodDef {
        name: "f_hypot_f_f",
        outs: &[KF],
        ins: &[PLit, PLit],
        alias_zh: "斜边",
        alias_en: "Hypot",
        explain_zh: "[out 0] 是 [in 0] 与 [in 1] 的斜边长度",
        explain_en: "[out 0] is the hypotenuse of [in 0] and [in 1]",
        eval: |args| one(GeoObject::Float(lit(args, 0).hypot(lit(args, 1)))),
    },
    MethodDef {
        name: "f_atan2_f_f",
        outs: &[KF],
        ins: &[PLit, PLit],
        alias_zh: "反正切2",
        alias_en: "Atan2",
        explain_zh: "[out 0] 是 [in 0] / [in 1] 的反正切（弧度）",
        explain_en: "[out 0] is atan2([in 0], [in 1]) in radians",
        eval: |args| one(GeoObject::Float(lit(args, 0).atan2(lit(args, 1)))),
    },
    MethodDef {
        name: "f_neg_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "取负",
        alias_en: "Negate",
        explain_zh: "[out 0] 是 [in 0] 的相反数",
        explain_en: "[out 0] is the negation of [in 0]",
        eval: |args| one(GeoObject::Float(-lit(args, 0))),
    },
    MethodDef {
        name: "f_abs_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "绝对值",
        alias_en: "Abs",
        explain_zh: "[out 0] 是 [in 0] 的绝对值",
        explain_en: "[out 0] is the absolute value of [in 0]",
        eval: |args| one(GeoObject::Float(lit(args, 0).abs())),
    },
    MethodDef {
        name: "f_sgn_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "符号",
        alias_en: "Sign",
        explain_zh: "[out 0] 是 [in 0] 的符号（-1 / 0 / 1）",
        explain_en: "[out 0] is the sign of [in 0] (-1 / 0 / 1)",
        eval: |args| {
            one(GeoObject::Float({
                let x = lit(args, 0);
                if x.is_nan() {
                    f64::NAN
                } else if x > 0.0 {
                    1.0
                } else if x < 0.0 {
                    -1.0
                } else {
                    0.0
                }
            }))
        },
    },
    MethodDef {
        name: "f_sqrt_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "平方根",
        alias_en: "Sqrt",
        explain_zh: "[out 0] 是 [in 0] 的平方根",
        explain_en: "[out 0] is the square root of [in 0]",
        eval: |args| one(GeoObject::Float(lit(args, 0).sqrt())),
    },
    MethodDef {
        name: "f_exp_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "指数",
        alias_en: "Exp",
        explain_zh: "[out 0] 是 e 的 [in 0] 次幂",
        explain_en: "[out 0] is e raised to [in 0]",
        eval: |args| one(GeoObject::Float(lit(args, 0).exp())),
    },
    MethodDef {
        name: "f_ln_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "自然对数",
        alias_en: "Ln",
        explain_zh: "[out 0] 是 [in 0] 的自然对数",
        explain_en: "[out 0] is the natural logarithm of [in 0]",
        eval: |args| one(GeoObject::Float(lit(args, 0).ln())),
    },
    MethodDef {
        name: "f_sin_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "正弦",
        alias_en: "Sin",
        explain_zh: "[out 0] 是 [in 0] 的正弦（弧度）",
        explain_en: "[out 0] is the sine of [in 0] (radians)",
        eval: |args| one(GeoObject::Float(lit(args, 0).sin())),
    },
    MethodDef {
        name: "f_cos_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "余弦",
        alias_en: "Cos",
        explain_zh: "[out 0] 是 [in 0] 的余弦（弧度）",
        explain_en: "[out 0] is the cosine of [in 0] (radians)",
        eval: |args| one(GeoObject::Float(lit(args, 0).cos())),
    },
    MethodDef {
        name: "f_tan_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "正切",
        alias_en: "Tan",
        explain_zh: "[out 0] 是 [in 0] 的正切（弧度）",
        explain_en: "[out 0] is the tangent of [in 0] (radians)",
        eval: |args| one(GeoObject::Float(lit(args, 0).tan())),
    },
    MethodDef {
        name: "f_asin_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "反正弦",
        alias_en: "Asin",
        explain_zh: "[out 0] 是 [in 0] 的反正弦（弧度）",
        explain_en: "[out 0] is the arcsine of [in 0] (radians)",
        eval: |args| one(GeoObject::Float(lit(args, 0).asin())),
    },
    MethodDef {
        name: "f_acos_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "反余弦",
        alias_en: "Acos",
        explain_zh: "[out 0] 是 [in 0] 的反余弦（弧度）",
        explain_en: "[out 0] is the arccosine of [in 0] (radians)",
        eval: |args| one(GeoObject::Float(lit(args, 0).acos())),
    },
    MethodDef {
        name: "f_atan_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "反正切",
        alias_en: "Atan",
        explain_zh: "[out 0] 是 [in 0] 的反正切（弧度）",
        explain_en: "[out 0] is the arctangent of [in 0] (radians)",
        eval: |args| one(GeoObject::Float(lit(args, 0).atan())),
    },
    MethodDef {
        name: "f_floor_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "向下取整",
        alias_en: "Floor",
        explain_zh: "[out 0] 是 [in 0] 向下取整的值",
        explain_en: "[out 0] is [in 0] rounded down",
        eval: |args| one(GeoObject::Float(lit(args, 0).floor())),
    },
    MethodDef {
        name: "f_ceil_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "向上取整",
        alias_en: "Ceil",
        explain_zh: "[out 0] 是 [in 0] 向上取整的值",
        explain_en: "[out 0] is [in 0] rounded up",
        eval: |args| one(GeoObject::Float(lit(args, 0).ceil())),
    },
    MethodDef {
        name: "f_round_f",
        outs: &[KF],
        ins: &[PLit],
        alias_zh: "四舍五入",
        alias_en: "Round",
        explain_zh: "[out 0] 是 [in 0] 四舍五入的值",
        explain_en: "[out 0] is [in 0] rounded to nearest",
        eval: |args| one(GeoObject::Float(lit(args, 0).round())),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn method_names_unique() {
        for (i, m) in METHODS.iter().enumerate() {
            for other in &METHODS[i + 1..] {
                assert_ne!(m.name, other.name, "方法名重复：{}", m.name);
            }
        }
    }

    #[test]
    fn method_names_match_signatures() {
        for m in METHODS {
            let outs: String = m
                .outs
                .iter()
                .map(|k| k.code().to_string())
                .collect::<Vec<_>>()
                .join("_");
            let ins: String = m
                .ins
                .iter()
                .map(|p| match p {
                    ParamKind::Ref(k) => k.code().to_string(),
                    ParamKind::Float => "f".to_string(),
                })
                .collect::<Vec<_>>()
                .join("_");
            let prefix = format!("{outs}_");
            let suffix = format!("_{ins}");
            assert!(
                m.name.starts_with(&prefix),
                "方法 {} 应以 {prefix} 开头（输出类型码）",
                m.name
            );
            assert!(
                m.name.ends_with(&suffix),
                "方法 {} 应以 {suffix} 结尾（参数类型码）",
                m.name
            );
        }
    }

    #[test]
    fn aliases_present() {
        for m in METHODS {
            assert!(!m.alias_zh.is_empty(), "{} 缺少中文别名", m.name);
            assert!(!m.alias_en.is_empty(), "{} 缺少英文别名", m.name);
        }
    }

    #[test]
    fn explain_templates_present_and_localized() {
        for m in METHODS {
            assert!(!m.explain_zh.is_empty(), "{} 缺少中文解释", m.name);
            assert!(!m.explain_en.is_empty(), "{} 缺少英文解释", m.name);
            assert_eq!(m.explain(Lang::Zh), m.explain_zh);
            assert_eq!(m.explain(Lang::En), m.explain_en);
            assert!(
                !m.explain_en
                    .chars()
                    .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
                "{} 的英文解释含汉字",
                m.name
            );
            // 占位符必须与中文模板一致，否则替换会漏
            for i in 0..4 {
                for tag in ["out", "in"] {
                    let ph = format!("[{tag} {i}]");
                    assert_eq!(
                        m.explain_zh.matches(&ph).count(),
                        m.explain_en.matches(&ph).count(),
                        "{} 的占位符 {ph} 数量不一致",
                        m.name
                    );
                }
            }
        }
    }

    #[test]
    fn float_methods_eval_and_accept_float_refs() {
        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            assert_eq!(def.outs, &[GeoKind::Float], "{name}");
            match (def.eval)(args).as_slice() {
                [GeoObject::Float(x)] => *x,
                other => panic!("{name} 应返回 Float，实际 {other:?}"),
            }
        };
        let two = GeoObject::Float(2.0);
        let half = GeoObject::Float(0.5);
        assert_eq!(
            eval("f_add_f_f", &[ArgValue::Lit(1.5), ArgValue::Ref(&two)]),
            3.5
        );
        assert_eq!(
            eval("f_sub_f_f", &[ArgValue::Ref(&two), ArgValue::Lit(0.5)]),
            1.5
        );
        assert_eq!(
            eval("f_mul_f_f", &[ArgValue::Lit(3.0), ArgValue::Ref(&two)]),
            6.0
        );
        assert_eq!(
            eval("f_div_f_f", &[ArgValue::Lit(3.0), ArgValue::Ref(&two)]),
            1.5
        );
        assert_eq!(
            eval("f_pow_f_f", &[ArgValue::Ref(&two), ArgValue::Lit(3.0)]),
            8.0
        );
        assert_eq!(
            eval("f_min_f_f", &[ArgValue::Ref(&two), ArgValue::Ref(&half)]),
            0.5
        );
        assert_eq!(
            eval("f_max_f_f", &[ArgValue::Ref(&two), ArgValue::Ref(&half)]),
            2.0
        );
        assert_eq!(
            eval("f_hypot_f_f", &[ArgValue::Lit(3.0), ArgValue::Lit(4.0)]),
            5.0
        );
        assert!(
            (eval("f_atan2_f_f", &[ArgValue::Lit(1.0), ArgValue::Lit(1.0)])
                - std::f64::consts::FRAC_PI_4)
                .abs()
                < 1e-12
        );
        assert_eq!(eval("f_neg_f", &[ArgValue::Ref(&two)]), -2.0);
        assert_eq!(eval("f_abs_f", &[ArgValue::Lit(-2.0)]), 2.0);
        assert_eq!(eval("f_sgn_f", &[ArgValue::Lit(-2.0)]), -1.0);
        assert_eq!(eval("f_sgn_f", &[ArgValue::Lit(0.0)]), 0.0);
        assert_eq!(eval("f_sgn_f", &[ArgValue::Lit(2.0)]), 1.0);
        assert!(eval("f_sgn_f", &[ArgValue::Lit(f64::NAN)]).is_nan());
        assert_eq!(eval("f_sqrt_f", &[ArgValue::Lit(9.0)]), 3.0);
        assert!((eval("f_exp_f", &[ArgValue::Lit(0.0)]) - 1.0).abs() < 1e-12);
        assert!((eval("f_ln_f", &[ArgValue::Lit(1.0)])).abs() < 1e-12);
        assert!(
            (eval("f_sin_f", &[ArgValue::Lit(std::f64::consts::FRAC_PI_2)]) - 1.0).abs() < 1e-12
        );
        assert!((eval("f_cos_f", &[ArgValue::Lit(0.0)]) - 1.0).abs() < 1e-12);
        assert!(
            (eval("f_tan_f", &[ArgValue::Lit(std::f64::consts::FRAC_PI_4)]) - 1.0).abs() < 1e-12
        );
        assert!(
            (eval("f_asin_f", &[ArgValue::Lit(1.0)]) - std::f64::consts::FRAC_PI_2).abs() < 1e-12
        );
        assert!((eval("f_acos_f", &[ArgValue::Lit(1.0)])).abs() < 1e-12);
        assert!(
            (eval("f_atan_f", &[ArgValue::Lit(1.0)]) - std::f64::consts::FRAC_PI_4).abs() < 1e-12
        );
        assert_eq!(eval("f_floor_f", &[ArgValue::Lit(1.7)]), 1.0);
        assert_eq!(eval("f_ceil_f", &[ArgValue::Lit(1.2)]), 2.0);
        assert_eq!(eval("f_round_f", &[ArgValue::Lit(1.6)]), 2.0);
    }

    #[test]
    fn coordinate_and_matrix_constructors_eval() {
        let def = |name: &str| method_by_name(name).unwrap().def();
        let d = def("d_xyz_f_f_f");
        let out = (d.eval)(&[ArgValue::Lit(2.0), ArgValue::Lit(4.0), ArgValue::Lit(2.0)]);
        match out.as_slice() {
            [GeoObject::Dot(p)] => assert_eq!(p.to_affine_f64(), Some((1.0, 2.0))),
            other => panic!("应为齐次点：{other:?}"),
        }
        let dc = def("d_cxyz_f_f_f_f_f_f");
        let out = (dc.eval)(&[
            ArgValue::Lit(1.0),
            ArgValue::Lit(2.0),
            ArgValue::Lit(3.0),
            ArgValue::Lit(-4.0),
            ArgValue::Lit(1.0),
            ArgValue::Lit(0.0),
        ]);
        match out.as_slice() {
            [GeoObject::Dot(p)] => {
                assert_eq!(p.x(), Complex::new(1.0, 2.0));
                assert_eq!(p.y(), Complex::new(3.0, -4.0));
                assert_eq!(p.z(), Complex::new(1.0, 0.0));
                assert!(!p.is_real());
            }
            other => panic!("应为复齐次点：{other:?}"),
        }
        let l = def("l_abc_f_f_f");
        let out = (l.eval)(&[ArgValue::Lit(0.0), ArgValue::Lit(1.0), ArgValue::Lit(-2.0)]);
        match out.as_slice() {
            [GeoObject::Line(line)] => {
                assert!(line.contains(&Dot::from_f64s(3.0, 2.0, 1.0), 1e-12))
            }
            other => panic!("应为直线：{other:?}"),
        }
        let c = def("c_mat_f_f_f_f_f_f_f_f_f");
        // 非对称输入按 (Q+Qᵀ)/2 对称化：上三角 [1,0,0; 0,1,0; 0,0,-1]。
        let out = (c.eval)(&[
            ArgValue::Lit(1.0),
            ArgValue::Lit(0.0),
            ArgValue::Lit(0.0),
            ArgValue::Lit(0.0),
            ArgValue::Lit(1.0),
            ArgValue::Lit(0.0),
            ArgValue::Lit(0.0),
            ArgValue::Lit(0.0),
            ArgValue::Lit(-1.0),
        ]);
        match out.as_slice() {
            [GeoObject::Conic(conic)] => {
                assert!(conic.contains(&Dot::from_f64s(1.0, 0.0, 1.0), 1e-12));
                assert!(conic.contains(&Dot::from_f64s(0.0, 1.0, 1.0), 1e-12));
            }
            other => panic!("应为圆锥曲线：{other:?}"),
        }
    }

    #[test]
    fn lit_helper_accepts_time_float_reference() {
        let value = GeoObject::Float(2.5);
        let args = [ArgValue::Lit(1.0), ArgValue::Ref(&value)];
        assert_eq!(lit(&args, 0), 1.0);
        assert_eq!(lit(&args, 1), 2.5);
    }

    #[test]
    fn registry_scale() {
        assert!(METHODS.len() >= 60, "方法注册表应覆盖计算库主要构造");
    }

    #[test]
    fn predicate_methods_return_bool() {
        let predicates: Vec<&MethodDef> = METHODS
            .iter()
            .filter(|m| m.name.starts_with("b_"))
            .collect();
        assert_eq!(predicates.len(), 74, "谓词与布尔运算方法数量应与方法表一致");
        for m in &predicates {
            assert_eq!(m.outs, &[GeoKind::Bool], "{} 输出应为布尔", m.name);
            assert!(
                m.ins.iter().all(|p| matches!(p, ParamKind::Ref(_))),
                "{} 不应含字面量参数",
                m.name
            );
        }

        let origin = Dot::from_affine_f64(0.0, 0.0);
        let on_x = Dot::from_affine_f64(2.0, 0.0);
        let p = GeoObject::Dot(origin);
        let q = GeoObject::Dot(on_x);
        let lx = GeoObject::Line(Line::X_AXIS);
        let ly = GeoObject::Line(Line::Y_AXIS);
        let circle = GeoObject::Conic(Conic::UNIT_CIRCLE);
        let dd = GeoObject::Ddot(crate::pakoo_forest::geo::Ddot::new(origin, on_x));

        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            match (def.eval)(args).as_slice() {
                [GeoObject::Bool(value)] => *value,
                other => panic!("{name} 应返回布尔，实际 {other:?}"),
            }
        };
        assert!(eval("b_on_d_l", &[ArgValue::Ref(&p), ArgValue::Ref(&lx)]));
        assert!(eval("b_on_d_l", &[ArgValue::Ref(&q), ArgValue::Ref(&lx)]));
        assert!(!eval(
            "b_on_d_c",
            &[ArgValue::Ref(&p), ArgValue::Ref(&circle)]
        ));
        assert!(eval("b_in_d_dd", &[ArgValue::Ref(&p), ArgValue::Ref(&dd)]));
        assert!(eval("b_par_l_l", &[ArgValue::Ref(&lx), ArgValue::Ref(&lx)]));
        assert!(eval(
            "b_perp_l_l",
            &[ArgValue::Ref(&lx), ArgValue::Ref(&ly)]
        ));
        assert!(eval("b_circle_c", &[ArgValue::Ref(&circle)]));
        assert!(!eval("b_deg_c", &[ArgValue::Ref(&circle)]));
    }

    #[test]
    fn boolean_operations_follow_truth_tables() {
        let t = GeoObject::Bool(true);
        let f = GeoObject::Bool(false);
        let eval = |name: &str, a: &GeoObject, b: Option<&GeoObject>| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            let args = match b {
                Some(b) => vec![ArgValue::Ref(a), ArgValue::Ref(b)],
                None => vec![ArgValue::Ref(a)],
            };
            match (def.eval)(&args).as_slice() {
                [GeoObject::Bool(value)] => *value,
                other => panic!("{name} 应返回布尔，实际 {other:?}"),
            }
        };
        assert!(!eval("b_not_b", &t, None));
        assert!(eval("b_not_b", &f, None));
        for (name, tt, tf, ft, ff) in [
            ("b_and_b_b", true, false, false, false),
            ("b_or_b_b", true, true, true, false),
            ("b_xor_b_b", false, true, true, false),
            ("b_nand_b_b", false, true, true, true),
            ("b_nor_b_b", false, false, false, true),
            ("b_xnor_b_b", true, false, false, true),
            ("b_implies_b_b", true, false, true, true),
        ] {
            assert_eq!(eval(name, &t, Some(&t)), tt, "{name} T,T");
            assert_eq!(eval(name, &t, Some(&f)), tf, "{name} T,F");
            assert_eq!(eval(name, &f, Some(&t)), ft, "{name} F,T");
            assert_eq!(eval(name, &f, Some(&f)), ff, "{name} F,F");
        }
    }

    #[test]
    fn reordered_variants_match_canonical_eval() {
        let a = Dot::from_affine_f64(2.0, 0.0);
        let p = GeoObject::Dot(a);
        let line = GeoObject::Line(Line::from_f64s(1.0, 0.0, -2.0));
        let conic = GeoObject::Conic(Conic::UNIT_CIRCLE);
        let dd = GeoObject::Ddot(Ddot::new(
            Dot::from_affine_f64(-1.0, 0.0),
            Dot::from_affine_f64(1.0, 0.0),
        ));
        let x = GeoObject::XLine(XLine::new(Line::X_AXIS, Line::Y_AXIS));

        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            (def.eval)(args)
        };
        let same = |a: &str, a_args: &[ArgValue<'_>], b: &str, b_args: &[ArgValue<'_>]| {
            assert_eq!(eval(a, a_args), eval(b, b_args), "{a} 与 {b} 应语义相同");
        };

        same(
            "l_polar_c_d",
            &[ArgValue::Ref(&conic), ArgValue::Ref(&p)],
            "l_polar_d_c",
            &[ArgValue::Ref(&p), ArgValue::Ref(&conic)],
        );
        same(
            "l_conjdiam_l_c",
            &[ArgValue::Ref(&line), ArgValue::Ref(&conic)],
            "l_conjdiam_c_l",
            &[ArgValue::Ref(&conic), ArgValue::Ref(&line)],
        );
        same(
            "dd_ins_l_c",
            &[ArgValue::Ref(&line), ArgValue::Ref(&conic)],
            "dd_ins_c_l",
            &[ArgValue::Ref(&conic), ArgValue::Ref(&line)],
        );
        same(
            "x_tangent_c_d",
            &[ArgValue::Ref(&conic), ArgValue::Ref(&p)],
            "x_tangent_d_c",
            &[ArgValue::Ref(&p), ArgValue::Ref(&conic)],
        );
        same(
            "x_polar_dd_c",
            &[ArgValue::Ref(&dd), ArgValue::Ref(&conic)],
            "x_polar_c_dd",
            &[ArgValue::Ref(&conic), ArgValue::Ref(&dd)],
        );
        same(
            "c_ellip_fp_d_dd",
            &[ArgValue::Ref(&p), ArgValue::Ref(&dd)],
            "c_ellip_fp_dd_d",
            &[ArgValue::Ref(&dd), ArgValue::Ref(&p)],
        );
        same(
            "c_hyper_fp_d_dd",
            &[ArgValue::Ref(&p), ArgValue::Ref(&dd)],
            "c_hyper_fp_dd_d",
            &[ArgValue::Ref(&dd), ArgValue::Ref(&p)],
        );
        same(
            "c_hyper_ad_d_x",
            &[ArgValue::Ref(&p), ArgValue::Ref(&x)],
            "c_hyper_ad_x_d",
            &[ArgValue::Ref(&x), ArgValue::Ref(&p)],
        );
        same(
            "l_par_l_d",
            &[ArgValue::Ref(&line), ArgValue::Ref(&p)],
            "l_par_d_l",
            &[ArgValue::Ref(&p), ArgValue::Ref(&line)],
        );
        same(
            "dd_meet_l_x",
            &[ArgValue::Ref(&line), ArgValue::Ref(&x)],
            "dd_meet_x_l",
            &[ArgValue::Ref(&x), ArgValue::Ref(&line)],
        );
        same(
            "dx_x2_x_x",
            &[ArgValue::Ref(&x), ArgValue::Ref(&x)],
            "dx_pair_x_x",
            &[ArgValue::Ref(&x), ArgValue::Ref(&x)],
        );
        let dx = GeoObject::DXLine(DXLine::new(
            XLine::new(Line::X_AXIS, Line::Y_AXIS),
            XLine::new(
                Line::from_f64s(1.0, 1.0, -1.0),
                Line::from_f64s(1.0, -1.0, 1.0),
            ),
        ));
        same(
            "qd_meet_l_dx",
            &[ArgValue::Ref(&line), ArgValue::Ref(&dx)],
            "qd_meet_dx_l",
            &[ArgValue::Ref(&dx), ArgValue::Ref(&line)],
        );

        // c_invert_c_c 现在是 (曲线, 圆)，与其余反演方法一致。
        let curve = Conic::circle_from_center_r_f64(Dot::from_affine_f64(0.0, 0.0), 2.0);
        let circle = Conic::circle_from_center_r_f64(Dot::from_affine_f64(1.0, 0.0), 0.5);
        let curve_obj = GeoObject::Conic(curve);
        let circle_obj = GeoObject::Conic(circle);
        assert_eq!(
            eval(
                "c_invert_c_c",
                &[ArgValue::Ref(&curve_obj), ArgValue::Ref(&circle_obj)]
            ),
            vec![GeoObject::Conic(
                circle.circle_invert_conic_as_circle(&curve)
            )],
            "c_invert_c_c 的第一个参数应是被反演曲线"
        );
        same(
            "l_perp_l_d",
            &[ArgValue::Ref(&line), ArgValue::Ref(&p)],
            "l_perp_d_l",
            &[ArgValue::Ref(&p), ArgValue::Ref(&line)],
        );
    }

    #[test]
    fn composite_constructors_eval() {
        let p = GeoObject::Dot(Dot::from_affine_f64(0.0, 0.0));
        let q = GeoObject::Dot(Dot::from_affine_f64(1.0, 0.0));
        let r = GeoObject::Dot(Dot::from_affine_f64(0.0, 1.0));
        let s = GeoObject::Dot(Dot::from_affine_f64(1.0, 1.0));
        let lx = GeoObject::Line(Line::X_AXIS);
        let ly = GeoObject::Line(Line::Y_AXIS);

        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            (def.eval)(args)
        };

        let dd = eval("dd_pair_d_d", &[ArgValue::Ref(&p), ArgValue::Ref(&q)]);
        assert!(matches!(dd.as_slice(), [GeoObject::Ddot(_)]));

        let qd = eval(
            "qd_d4_d_d_d_d",
            &[
                ArgValue::Ref(&p),
                ArgValue::Ref(&q),
                ArgValue::Ref(&r),
                ArgValue::Ref(&s),
            ],
        );
        assert!(matches!(qd.as_slice(), [GeoObject::Qdot(_)]));

        let x = eval("x_pair_l_l", &[ArgValue::Ref(&lx), ArgValue::Ref(&ly)]);
        assert!(matches!(x.as_slice(), [GeoObject::XLine(_)]));
        let x = x[0].clone();

        let x4 = eval(
            "x_d4_d_d_d_d",
            &[
                ArgValue::Ref(&p),
                ArgValue::Ref(&q),
                ArgValue::Ref(&r),
                ArgValue::Ref(&s),
            ],
        );
        assert!(matches!(x4.as_slice(), [GeoObject::XLine(_)]));

        let x3 = eval(
            "x_d3_d_d_d",
            &[ArgValue::Ref(&p), ArgValue::Ref(&q), ArgValue::Ref(&r)],
        );
        assert!(matches!(x3.as_slice(), [GeoObject::XLine(_)]));

        let xc = eval("x_join_d_dd", &[ArgValue::Ref(&p), ArgValue::Ref(&dd[0])]);
        assert!(matches!(xc.as_slice(), [GeoObject::XLine(_)]));

        let dx = eval("dx_pair_x_x", &[ArgValue::Ref(&x), ArgValue::Ref(&x)]);
        assert!(matches!(dx.as_slice(), [GeoObject::DXLine(_)]));
        let dx = dx[0].clone();

        let c = eval("dd_center_dx", &[ArgValue::Ref(&dx)]);
        assert!(matches!(c.as_slice(), [GeoObject::Ddot(_)]));

        let meet = eval("qd_meet_dx_l", &[ArgValue::Ref(&dx), ArgValue::Ref(&lx)]);
        assert!(matches!(meet.as_slice(), [GeoObject::Qdot(_)]));

        let meet = eval("dd_meet_x_l", &[ArgValue::Ref(&x), ArgValue::Ref(&lx)]);
        assert!(matches!(meet.as_slice(), [GeoObject::Ddot(_)]));

        let dd2 = eval("dd_pair_d_d", &[ArgValue::Ref(&r), ArgValue::Ref(&s)]);
        let dx_j = eval(
            "dx_join_dd_dd",
            &[ArgValue::Ref(&dd[0]), ArgValue::Ref(&dd2[0])],
        );
        assert!(matches!(dx_j.as_slice(), [GeoObject::DXLine(_)]));

        let x2 = eval("x_pair_l_l", &[ArgValue::Ref(&lx), ArgValue::Ref(&ly)]);
        let qd_i = eval("qd_ins_x_x", &[ArgValue::Ref(&x), ArgValue::Ref(&x2[0])]);
        assert!(matches!(qd_i.as_slice(), [GeoObject::Qdot(_)]));

        let unit_conic = GeoObject::Conic(Conic::UNIT_CIRCLE);
        let qd_xc = eval(
            "qd_ins_x_c",
            &[ArgValue::Ref(&x), ArgValue::Ref(&unit_conic)],
        );
        assert!(matches!(qd_xc.as_slice(), [GeoObject::Qdot(_)]));
        let dx_pol = eval(
            "dx_polar_c_qd",
            &[ArgValue::Ref(&unit_conic), ArgValue::Ref(&qd[0])],
        );
        assert!(matches!(dx_pol.as_slice(), [GeoObject::DXLine(_)]));

        let qd_pol = eval(
            "qd_polar_dx_c",
            &[ArgValue::Ref(&dx), ArgValue::Ref(&unit_conic)],
        );
        assert!(matches!(qd_pol.as_slice(), [GeoObject::Qdot(_)]));

        let dissoc_d = eval("d_d_dissoc_dd", &[ArgValue::Ref(&dd[0])]);
        assert_eq!(dissoc_d.len(), 2);
        assert!(matches!(dissoc_d[0], GeoObject::Dot(_)));
        assert!(matches!(dissoc_d[1], GeoObject::Dot(_)));

        let dissoc_l = eval("l_l_dissoc_x", &[ArgValue::Ref(&x)]);
        assert_eq!(dissoc_l.len(), 2);
        assert!(matches!(dissoc_l[0], GeoObject::Line(_)));
        assert!(matches!(dissoc_l[1], GeoObject::Line(_)));
    }

    #[test]
    fn triangle_methods_eval() {
        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            (def.eval)(args)
        };
        let p = GeoObject::Dot(Dot::from_affine_f64(0.0, 0.0));
        let q = GeoObject::Dot(Dot::from_affine_f64(4.0, 0.0));
        let r = GeoObject::Dot(Dot::from_affine_f64(0.0, 3.0));
        let lx = GeoObject::Line(Line::X_AXIS);
        let ly = GeoObject::Line(Line::Y_AXIS);
        let l3 = GeoObject::Line(Line::from_f64s(1.0, 1.0, -1.0));

        let td = eval(
            "td_d_d_d",
            &[ArgValue::Ref(&p), ArgValue::Ref(&q), ArgValue::Ref(&r)],
        );
        let GeoObject::Tdot(td) = td[0] else {
            panic!("期望汆点");
        };

        let tl = eval(
            "tl_l_l_l",
            &[ArgValue::Ref(&lx), ArgValue::Ref(&ly), ArgValue::Ref(&l3)],
        );
        assert!(matches!(tl.as_slice(), [GeoObject::TLine(_)]));
        let GeoObject::TLine(tl) = tl[0] else {
            panic!("期望汆线");
        };
        assert!(tl.vertices().approx_eq(
            &Tdot::new(
                Dot::from_affine_f64(0.0, 0.0),
                Dot::from_affine_f64(0.0, 1.0),
                Dot::from_affine_f64(1.0, 0.0),
            ),
            1e-10
        ));

        let td_obj = GeoObject::Tdot(td);
        let verts = eval("d_d_d_td", &[ArgValue::Ref(&td_obj)]);
        assert_eq!(verts.len(), 3);
        assert!(verts.iter().all(|o| matches!(o, GeoObject::Dot(_))));

        let tl_obj = GeoObject::TLine(tl);
        let sides = eval("l_l_l_tl", &[ArgValue::Ref(&tl_obj)]);
        assert_eq!(sides.len(), 3);
        assert!(sides.iter().all(|o| matches!(o, GeoObject::Line(_))));

        assert!(matches!(
            eval("tl_sides_td", &[ArgValue::Ref(&td_obj)]).as_slice(),
            [GeoObject::TLine(_)]
        ));
        assert!(matches!(
            eval("td_vertices_tl", &[ArgValue::Ref(&tl_obj)]).as_slice(),
            [GeoObject::Tdot(_)]
        ));

        let center = |name: &str| match eval(name, &[ArgValue::Ref(&td_obj)])[0] {
            GeoObject::Dot(d) => d.to_affine_f64().expect("有限点"),
            ref other => panic!("{other:?}"),
        };
        let (x, y) = center("d_centroid_td");
        assert!((x - 4.0 / 3.0).abs() < 1e-9 && (y - 1.0).abs() < 1e-9);
        let (x, y) = center("d_circumcenter_td");
        assert!((x - 2.0).abs() < 1e-9 && (y - 1.5).abs() < 1e-9);
        let (x, y) = center("d_orthocenter_td");
        assert!(x.abs() < 1e-9 && y.abs() < 1e-9);
        let (x, y) = center("d_incenter_td");
        assert!((x - 1.0).abs() < 1e-9 && (y - 1.0).abs() < 1e-9);

        let c = eval("c_circumcircle_td", &[ArgValue::Ref(&td_obj)]);
        assert!(matches!(c.as_slice(), [GeoObject::Conic(_)]));
    }

    #[test]
    fn triangle_circle_methods_eval() {
        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            (def.eval)(args)
        };
        let p = GeoObject::Dot(Dot::from_affine_f64(0.0, 0.0));
        let q = GeoObject::Dot(Dot::from_affine_f64(4.0, 0.0));
        let r = GeoObject::Dot(Dot::from_affine_f64(0.0, 3.0));
        let td = eval(
            "td_d_d_d",
            &[ArgValue::Ref(&p), ArgValue::Ref(&q), ArgValue::Ref(&r)],
        );
        let td_obj = td[0];

        for name in [
            "td_orthic_td",
            "td_intouch_td",
            "td_medial_td",
            "td_excenters_td",
            "td_extouch_td",
        ] {
            assert!(
                matches!(
                    eval(name, &[ArgValue::Ref(&td_obj)]).as_slice(),
                    [GeoObject::Tdot(_)]
                ),
                "{name}"
            );
        }
        for name in ["c_incircle_td", "c_ninepoint_td"] {
            assert!(
                matches!(
                    eval(name, &[ArgValue::Ref(&td_obj)]).as_slice(),
                    [GeoObject::Conic(_)]
                ),
                "{name}"
            );
        }
        assert!(matches!(
            eval("d_ninecenter_td", &[ArgValue::Ref(&td_obj)]).as_slice(),
            [GeoObject::Dot(_)]
        ));
        assert!(matches!(
            eval("l_euler_td", &[ArgValue::Ref(&td_obj)]).as_slice(),
            [GeoObject::Line(_)]
        ));

        let tc = eval("tc_excircles_td", &[ArgValue::Ref(&td_obj)]);
        assert!(matches!(tc.as_slice(), [GeoObject::Tcir(_)]));
        let tc_obj = tc[0];
        let centers = eval("td_centers_tc", &[ArgValue::Ref(&tc_obj)]);
        assert!(matches!(centers.as_slice(), [GeoObject::Tdot(_)]));
        assert!(matches!(
            eval("d_radcenter_tc", &[ArgValue::Ref(&tc_obj)]).as_slice(),
            [GeoObject::Dot(_)]
        ));
        let circles = eval("c_c_c_tc", &[ArgValue::Ref(&tc_obj)]);
        assert_eq!(circles.len(), 3);
        assert!(circles.iter().all(|o| matches!(o, GeoObject::Conic(_))));

        let c1 = GeoObject::Conic(Conic::circle_from_center_r_f64(
            Dot::from_affine_f64(0.0, 0.0),
            1.0,
        ));
        let c2 = GeoObject::Conic(Conic::circle_from_center_r_f64(
            Dot::from_affine_f64(2.0, 0.0),
            1.0,
        ));
        let c3 = GeoObject::Conic(Conic::circle_from_center_r_f64(
            Dot::from_affine_f64(0.0, 2.0),
            1.0,
        ));
        let built = eval(
            "tc_c_c_c",
            &[ArgValue::Ref(&c1), ArgValue::Ref(&c2), ArgValue::Ref(&c3)],
        );
        assert!(matches!(built.as_slice(), [GeoObject::Tcir(_)]));
        let rad = eval("d_radcenter_tc", &[ArgValue::Ref(&built[0])]);
        match rad[0] {
            GeoObject::Dot(d) => {
                let (x, y) = d.to_affine_f64().expect("有限根心");
                assert!((x - 1.0).abs() < 1e-9 && (y - 1.0).abs() < 1e-9);
            }
            ref other => panic!("{other:?}"),
        }
    }

    #[test]
    fn center_tangent_method_eval() {
        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            (def.eval)(args)
        };
        let o = GeoObject::Dot(Dot::from_affine_f64(0.0, 0.0));
        let a = GeoObject::Dot(Dot::from_affine_f64(2.0, 0.0));
        let t = GeoObject::Dot(Dot::from_affine_f64(2.0, 1.0));
        let b = GeoObject::Dot(Dot::from_affine_f64(0.0, 1.0));
        let out = eval(
            "c_conic_center_tangent_d_d_d_d",
            &[
                ArgValue::Ref(&o),
                ArgValue::Ref(&a),
                ArgValue::Ref(&t),
                ArgValue::Ref(&b),
            ],
        );
        match out[0] {
            GeoObject::Conic(c) => {
                assert!(c.contains(&Dot::from_affine_f64(2.0, 0.0), 1e-9));
                assert!(c.contains(&Dot::from_affine_f64(0.0, 1.0), 1e-9));
            }
            ref other => panic!("{other:?}"),
        }
    }

    #[test]
    fn circle_3lines_method_eval() {
        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            (def.eval)(args)
        };
        let l1 = GeoObject::Line(Line::from_f64s(0.0, 1.0, 0.0)); // y = 0
        let l2 = GeoObject::Line(Line::from_f64s(1.0, 0.0, 0.0)); // x = 0
        let l3 = GeoObject::Line(Line::from_f64s(3.0, 4.0, -12.0));
        let out = eval(
            "c_circle_3l_l_l_l",
            &[ArgValue::Ref(&l1), ArgValue::Ref(&l2), ArgValue::Ref(&l3)],
        );
        match out[0] {
            GeoObject::Conic(c) => {
                assert!(
                    c.circle_center()
                        .approx_eq(&Dot::from_affine_f64(1.0, 1.0), 1e-9)
                );
                assert!((c.circle_radius().re - 1.0).abs() < 1e-9);
            }
            ref other => panic!("{other:?}"),
        }
    }

    #[test]
    fn advanced_conic_methods_eval() {
        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            (def.eval)(args)
        };
        let p = |x, y| GeoObject::Dot(Dot::from_affine_f64(x, y));
        let unit = Conic::from_f64s(1.0, 0.0, 1.0, 0.0, 0.0, -1.0);

        let a = p(1.0, 0.0);
        let b = p(0.0, 1.0);
        let c = p(-1.0, 0.0);
        let d = p(0.0, -1.0);
        let t = p(1.0, 1.0);

        let q4 = eval(
            "c_conic_4d_tangent_d_d_d_d_d",
            &[
                ArgValue::Ref(&a),
                ArgValue::Ref(&b),
                ArgValue::Ref(&c),
                ArgValue::Ref(&d),
                ArgValue::Ref(&t),
            ],
        );
        match q4[0] {
            GeoObject::Conic(q) => assert!(q.approx_eq(&unit, 1e-9)),
            ref other => panic!("{other:?}"),
        }

        let q3 = eval(
            "c_conic_3d_2tangent_d_d_d_d_d",
            &[
                ArgValue::Ref(&a),
                ArgValue::Ref(&b),
                ArgValue::Ref(&c),
                ArgValue::Ref(&t),
                ArgValue::Ref(&t),
            ],
        );
        match q3[0] {
            GeoObject::Conic(q) => assert!(q.approx_eq(&unit, 1e-9)),
            ref other => panic!("{other:?}"),
        }

        let o = p(0.0, 0.0);
        let ea = p(2.0, 0.0);
        let eb = p(0.0, 1.0);
        let ec = p(1.0, 3.0_f64.sqrt() / 2.0);
        let qc = eval(
            "c_conic_center3_d_d_d_d",
            &[
                ArgValue::Ref(&o),
                ArgValue::Ref(&ea),
                ArgValue::Ref(&eb),
                ArgValue::Ref(&ec),
            ],
        );
        match qc[0] {
            GeoObject::Conic(q) => {
                assert!(q.approx_eq(&Conic::from_f64s(1.0, 0.0, 4.0, 0.0, 0.0, -4.0), 1e-9))
            }
            ref other => panic!("{other:?}"),
        }

        let l = |x, y, z| GeoObject::Line(Line::from_f64s(x, y, z));
        let l1 = l(1.0, 0.0, -1.0);
        let l2 = l(0.0, 1.0, -1.0);
        let l3 = l(1.0, 0.0, 1.0);
        let l4 = l(0.0, 1.0, 1.0);
        let contact = p(1.0, 0.0);
        let qt = eval(
            "c_conic_4l_contact_l_l_l_l_d",
            &[
                ArgValue::Ref(&l1),
                ArgValue::Ref(&l2),
                ArgValue::Ref(&l3),
                ArgValue::Ref(&l4),
                ArgValue::Ref(&contact),
            ],
        );
        match qt[0] {
            GeoObject::Conic(q) => assert!(q.approx_eq(&unit, 1e-9)),
            ref other => panic!("{other:?}"),
        }
    }

    #[test]
    fn parabola_methods_eval() {
        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            (def.eval)(args)
        };
        let a = GeoObject::Dot(Dot::from_affine_f64(0.0, 0.0));
        let b = GeoObject::Dot(Dot::from_affine_f64(2.0, 4.0));
        let p = GeoObject::Dot(Dot::from_affine_f64(1.0, 0.0));
        let ta = GeoObject::Dot(Dot::from_affine_f64(1.0, 0.0));
        let tb = GeoObject::Dot(Dot::from_affine_f64(3.0, 8.0));

        let c3 = eval(
            "c_parab_tangent_d_d_d",
            &[ArgValue::Ref(&a), ArgValue::Ref(&b), ArgValue::Ref(&p)],
        );
        let c4 = eval(
            "c_parab_tangents_d_d_d_d",
            &[
                ArgValue::Ref(&a),
                ArgValue::Ref(&ta),
                ArgValue::Ref(&b),
                ArgValue::Ref(&tb),
            ],
        );
        let expected = Conic::from_f64s(1.0, 0.0, 0.0, 0.0, -0.5, 0.0);
        for out in [c3, c4] {
            match out[0] {
                GeoObject::Conic(c) => assert!(c.approx_eq(&expected, 1e-9)),
                ref other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn gergonne_and_nagel_methods_eval() {
        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            (def.eval)(args)
        };
        let p = GeoObject::Dot(Dot::from_affine_f64(0.0, 0.0));
        let q = GeoObject::Dot(Dot::from_affine_f64(4.0, 0.0));
        let r = GeoObject::Dot(Dot::from_affine_f64(0.0, 3.0));
        let td = eval(
            "td_d_d_d",
            &[ArgValue::Ref(&p), ArgValue::Ref(&q), ArgValue::Ref(&r)],
        );
        let td_obj = td[0];

        let g = eval("d_gergonne_td", &[ArgValue::Ref(&td_obj)]);
        let n = eval("d_nagel_td", &[ArgValue::Ref(&td_obj)]);
        for (out, want) in [(g, (8.0 / 11.0, 9.0 / 11.0)), (n, (2.0, 1.0))] {
            match out[0] {
                GeoObject::Dot(d) => {
                    let (x, y) = d.to_affine_f64().expect("有限点");
                    assert!((x - want.0).abs() < 1e-9 && (y - want.1).abs() < 1e-9);
                }
                ref other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn dissoc_method_evals() {
        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            (def.eval)(args)
        };
        let p = Dot::from_affine_f64(0.0, 0.0);
        let q = Dot::from_affine_f64(10.0, 0.0);
        let dd = GeoObject::Ddot(Ddot::new(p, q));
        let known = GeoObject::Dot(Dot::from_affine_f64(1.0, 0.0));
        let out = eval(
            "d_dissocExcl_dd_d",
            &[ArgValue::Ref(&dd), ArgValue::Ref(&known)],
        );
        match &out[..] {
            [GeoObject::Dot(d)] => {
                let (x, _) = d.to_affine_f64().unwrap();
                assert!((x - 10.0).abs() < 1e-9);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn symmetry_methods_eval() {
        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            (def.eval)(args)
        };
        let p = GeoObject::Dot(Dot::from_affine_f64(2.0, 3.0));
        let center = GeoObject::Dot(Dot::from_affine_f64(0.0, 0.0));
        let axis = GeoObject::Line(Line::from_f64s(1.0, 0.0, -1.0)); // x = 1
        let circle = GeoObject::Conic(Conic::UNIT_CIRCLE);

        let d = eval("d_symm_d_d", &[ArgValue::Ref(&p), ArgValue::Ref(&center)]);
        match &d[..] {
            [GeoObject::Dot(d)] => {
                let (x, y) = d.to_affine_f64().unwrap();
                assert!((x + 2.0).abs() < 1e-9 && (y + 3.0).abs() < 1e-9);
            }
            other => panic!("{other:?}"),
        }

        let d = eval("d_symm_d_l", &[ArgValue::Ref(&p), ArgValue::Ref(&axis)]);
        match &d[..] {
            [GeoObject::Dot(d)] => {
                let (x, y) = d.to_affine_f64().unwrap();
                assert!(x.abs() < 1e-9 && (y - 3.0).abs() < 1e-9);
            }
            other => panic!("{other:?}"),
        }

        for (name, a, b) in [("l_symm_l_d", &axis, &center), ("l_symm_l_l", &axis, &axis)] {
            let out = eval(name, &[ArgValue::Ref(a), ArgValue::Ref(b)]);
            assert!(matches!(out.as_slice(), [GeoObject::Line(_)]), "{name}");
        }
        for (name, a, b) in [
            ("c_symm_c_d", &circle, &center),
            ("c_symm_c_l", &circle, &axis),
        ] {
            let out = eval(name, &[ArgValue::Ref(a), ArgValue::Ref(b)]);
            assert!(matches!(out.as_slice(), [GeoObject::Conic(_)]), "{name}");
        }
    }

    #[test]
    fn composite_ddot_xline_methods_eval() {
        let eval = |name: &str, args: &[ArgValue<'_>]| {
            let def = method_by_name(name)
                .unwrap_or_else(|| panic!("缺少方法 {name}"))
                .def();
            (def.eval)(args)
        };
        let p = GeoObject::Dot(Dot::from_affine_f64(0.0, 10.0));
        let dd = GeoObject::Ddot(Ddot::new(
            Dot::from_affine_f64(0.0, 0.0),
            Dot::from_affine_f64(10.0, 0.0),
        ));
        let axis = GeoObject::Line(Line::X_AXIS);
        let circle = GeoObject::Conic(Conic::UNIT_CIRCLE);
        let x = GeoObject::XLine(XLine::new(
            Line::from_f64s(1.0, 0.0, -1.0),
            Line::from_f64s(0.0, 1.0, -1.0),
        ));

        let out = eval("dd_mid_d_dd", &[ArgValue::Ref(&p), ArgValue::Ref(&dd)]);
        assert!(matches!(out.as_slice(), [GeoObject::Ddot(_)]));

        for name in ["x_perp_dd_l", "x_par_dd_l"] {
            let out = eval(name, &[ArgValue::Ref(&dd), ArgValue::Ref(&axis)]);
            assert!(matches!(out.as_slice(), [GeoObject::XLine(_)]), "{name}");
        }

        let out = eval(
            "d_polar_l_c",
            &[ArgValue::Ref(&axis), ArgValue::Ref(&circle)],
        );
        assert!(matches!(out.as_slice(), [GeoObject::Dot(_)]));

        let out = eval("dd_polar_x_c", &[ArgValue::Ref(&x), ArgValue::Ref(&circle)]);
        assert!(matches!(out.as_slice(), [GeoObject::Ddot(_)]));
    }
}
