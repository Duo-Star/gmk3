// src/monkey/method.rs
//! 几何方法对接口：IR 与计算库（`pakoo_forest`）之间的唯一接口表。
//!
//! 方法名规范：`输出类型码_动词_参数类型码`（如 `d_xy_ff`、`xl_tangent_dc`）。
//! `.gmk` 只认规范名；UI 通过 `alias_zh` / `alias_en` 显示简短精确的方法说明，
//! 通过 `out` / `ins` 查询输入输出参数类型（用于工具过滤与参数槽提示）。
//! 交互层由本表反查"选中对象可参与的构造"。
//!
//! # 无错误约定
//!
//! 几何构造在射影意义下是**全函数**：任何构造都产出有定义的几何对象
//! （可能重合、退化或为零对象），因此 `eval` 不包装 `Result`、没有错误分支。
//! 实参类型错配只可能是内部编程错误（解析/变更接口已做签名校验），
//! 防御性下转型以 `unreachable!` 断言。

use crate::monkey::{GeoKind, GeoObject};
use crate::pakoo_forest::geo::{Conic, Ddot, Dot, Line, Qdot, XLine};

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
    /// 实数字面量。
    Lit,
}

/// 方法定义：`.gmk` 规范名 + 签名 + 求值函数 + UI 元数据。
pub struct MethodDef {
    pub name: &'static str,
    /// 输出类型（UI 提示产出什么）。
    pub out: GeoKind,
    /// 输入参数类型序列（UI 按槽提示需要什么）。
    pub ins: &'static [ParamKind],
    /// 中文别名（UI 显示的方法说明，简短精确）。
    pub alias_zh: &'static str,
    /// 英文别名。
    pub alias_en: &'static str,
    /// 对接计算库的实现（全函数，无错误分支）。
    pub eval: fn(&[ArgValue<'_>]) -> GeoObject,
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

#[inline]
fn lit(args: &[ArgValue<'_>], i: usize) -> f64 {
    match args[i] {
        ArgValue::Lit(x) => x,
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

use GeoKind::{
    Conic as KC, DXLine as KDXL, Ddot as KDD, Dot as KD, Line as KL, Qdot as KQ, XLine as KXL,
};
use ParamKind::{Lit as PLit, Ref as PRef};

// ---------------------------------------------------------------------------
// 注册表（对接计算库；新增方法在此追加，计算库函数需先存在）
// ---------------------------------------------------------------------------

pub static METHODS: &[MethodDef] = &[
    // ---- 点 ----
    MethodDef {
        name: "d_xy_ff",
        out: KD,
        ins: &[PLit, PLit],
        alias_zh: "自由点",
        alias_en: "Free point",
        eval: |args| GeoObject::Dot(Dot::from_affine_f64(lit(args, 0), lit(args, 1))),
    },
    MethodDef {
        name: "d_meet_ll",
        out: KD,
        ins: &[PRef(KL), PRef(KL)],
        alias_zh: "两线交点",
        alias_en: "Intersection of two lines",
        eval: |args| GeoObject::Dot(line(args, 0).meet(line(args, 1))),
    },
    MethodDef {
        name: "d_mid_dd",
        out: KD,
        ins: &[PRef(KD), PRef(KD)],
        alias_zh: "中点",
        alias_en: "Midpoint",
        eval: |args| GeoObject::Dot(dot(args, 0).mid(&dot(args, 1))),
    },
    MethodDef {
        name: "d_param_cf",
        out: KD,
        ins: &[PRef(KC), PLit],
        alias_zh: "曲线上参数点",
        alias_en: "Point on conic by parameter",
        eval: |args| GeoObject::Dot(conic(args, 0).point_at_f64(lit(args, 1), 1e-12)),
    },
    MethodDef {
        name: "d_inf_l",
        out: KD,
        ins: &[PRef(KL)],
        alias_zh: "方向无穷远点",
        alias_en: "Point at infinity of line",
        eval: |args| GeoObject::Dot(line(args, 0).inf_point()),
    },
    MethodDef {
        name: "d_center_c",
        out: KD,
        ins: &[PRef(KC)],
        alias_zh: "曲线中心",
        alias_en: "Center of conic",
        eval: |args| GeoObject::Dot(conic(args, 0).conic_center()),
    },
    MethodDef {
        name: "d_center_dd",
        out: KD,
        ins: &[PRef(KDD)],
        alias_zh: "骈点中心",
        alias_en: "Center of pair",
        eval: |args| GeoObject::Dot(ddot(args, 0).center()),
    },
    MethodDef {
        name: "d_center_xl",
        out: KD,
        ins: &[PRef(KXL)],
        alias_zh: "交叉直线交点",
        alias_en: "Center of line pair",
        eval: |args| GeoObject::Dot(xline(args, 0).center()),
    },
    MethodDef {
        name: "d_center_q",
        out: KD,
        ins: &[PRef(KQ)],
        alias_zh: "四点形中心",
        alias_en: "Center of quad",
        eval: |args| GeoObject::Dot(qdot(args, 0).center()),
    },
    MethodDef {
        name: "d_radcenter_ccc",
        out: KD,
        ins: &[PRef(KC), PRef(KC), PRef(KC)],
        alias_zh: "三圆根心",
        alias_en: "Radical center",
        eval: |args| {
            GeoObject::Dot(conic(args, 0).circle_radical_center(&conic(args, 1), &conic(args, 2)))
        },
    },
    MethodDef {
        name: "d_invert_cd",
        out: KD,
        ins: &[PRef(KC), PRef(KD)],
        alias_zh: "反演点",
        alias_en: "Invert point",
        eval: |args| GeoObject::Dot(conic(args, 0).circle_invert_dot(&dot(args, 1))),
    },
    MethodDef {
        name: "d_asdot_c",
        out: KD,
        ins: &[PRef(KC)],
        alias_zh: "退化点",
        alias_en: "Degenerate point",
        eval: |args| GeoObject::Dot(conic(args, 0).as_dot()),
    },
    MethodDef {
        name: "d_conj_d",
        out: KD,
        ins: &[PRef(KD)],
        alias_zh: "共轭点",
        alias_en: "Conjugate point",
        eval: |args| GeoObject::Dot(dot(args, 0).conj()),
    },
    // ---- 直线 ----
    MethodDef {
        name: "l_join_dd",
        out: KL,
        ins: &[PRef(KD), PRef(KD)],
        alias_zh: "两点连线",
        alias_en: "Line through two points",
        eval: |args| GeoObject::Line(dot(args, 0).join(dot(args, 1))),
    },
    MethodDef {
        name: "l_polar_dc",
        out: KL,
        ins: &[PRef(KD), PRef(KC)],
        alias_zh: "极线",
        alias_en: "Polar",
        eval: |args| GeoObject::Line(conic(args, 1).polar(&dot(args, 0))),
    },
    MethodDef {
        name: "l_line_dd",
        out: KL,
        ins: &[PRef(KDD)],
        alias_zh: "骈点连线",
        alias_en: "Line through pair",
        eval: |args| GeoObject::Line(ddot(args, 0).line()),
    },
    MethodDef {
        name: "l_radaxis_cc",
        out: KL,
        ins: &[PRef(KC), PRef(KC)],
        alias_zh: "根轴",
        alias_en: "Radical axis",
        eval: |args| GeoObject::Line(conic(args, 0).circle_radical_axis(&conic(args, 1))),
    },
    MethodDef {
        name: "l_asline_c",
        out: KL,
        ins: &[PRef(KC)],
        alias_zh: "退化直线",
        alias_en: "Degenerate line",
        eval: |args| GeoObject::Line(conic(args, 0).as_line()),
    },
    MethodDef {
        name: "l_conj_l",
        out: KL,
        ins: &[PRef(KL)],
        alias_zh: "共轭直线",
        alias_en: "Conjugate line",
        eval: |args| GeoObject::Line(line(args, 0).conj()),
    },
    MethodDef {
        name: "l_conjdiam_cl",
        out: KL,
        ins: &[PRef(KC), PRef(KL)],
        alias_zh: "共轭直径",
        alias_en: "Conjugate diameter",
        eval: |args| GeoObject::Line(conic(args, 0).conic_conjugate_diameter(&line(args, 1))),
    },
    MethodDef {
        name: "l_deriv_q",
        out: KL,
        ins: &[PRef(KQ)],
        alias_zh: "衍线",
        alias_en: "Derived line",
        eval: |args| GeoObject::Line(qdot(args, 0).line()),
    },
    // ---- 圆锥曲线 ----
    MethodDef {
        name: "c_circle_cp_dd",
        out: KC,
        ins: &[PRef(KD), PRef(KD)],
        alias_zh: "圆·圆心+点",
        alias_en: "Circle by center & point",
        eval: |args| GeoObject::Conic(Conic::circle_from_center_point(dot(args, 0), dot(args, 1))),
    },
    MethodDef {
        name: "c_circle_3d_ddd",
        out: KC,
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "圆·三点",
        alias_en: "Circle through 3 points",
        eval: |args| {
            GeoObject::Conic(Conic::circle_from_3_dots(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
            ))
        },
    },
    MethodDef {
        name: "c_circle_dia_dd",
        out: KC,
        ins: &[PRef(KDD)],
        alias_zh: "圆·直径",
        alias_en: "Circle by diameter",
        eval: |args| GeoObject::Conic(Conic::circle_from_diameter(ddot(args, 0))),
    },
    MethodDef {
        name: "c_circle_cr_df",
        out: KC,
        ins: &[PRef(KD), PLit],
        alias_zh: "圆·圆心+半径",
        alias_en: "Circle by center & radius",
        eval: |args| GeoObject::Conic(Conic::circle_from_center_r_f64(dot(args, 0), lit(args, 1))),
    },
    MethodDef {
        name: "c_conic5d_ddddd",
        out: KC,
        ins: &[PRef(KD), PRef(KD), PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "圆锥曲线·五点",
        alias_en: "Conic through 5 points",
        eval: |args| {
            GeoObject::Conic(Conic::conic_from_5_dots(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
                dot(args, 3),
                dot(args, 4),
            ))
        },
    },
    MethodDef {
        name: "c_conic5l_lllll",
        out: KC,
        ins: &[PRef(KL), PRef(KL), PRef(KL), PRef(KL), PRef(KL)],
        alias_zh: "圆锥曲线·五切线",
        alias_en: "Conic tangent to 5 lines",
        eval: |args| {
            GeoObject::Conic(Conic::conic_from_5_lines(
                line(args, 0),
                line(args, 1),
                line(args, 2),
                line(args, 3),
                line(args, 4),
            ))
        },
    },
    MethodDef {
        name: "c_conic_cde_ddd",
        out: KC,
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "椭圆·中心+共轭点",
        alias_en: "Ellipse by center & conjugate points",
        eval: |args| {
            GeoObject::Conic(Conic::conic_from_center_conjugate_ellipse(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
            ))
        },
    },
    MethodDef {
        name: "c_conic_cdh_ddd",
        out: KC,
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "双曲线·中心+共轭点",
        alias_en: "Hyperbola by center & conjugate points",
        eval: |args| {
            GeoObject::Conic(Conic::conic_from_center_conjugate_hyperbola(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
            ))
        },
    },
    MethodDef {
        name: "c_conic_fde_dlf",
        out: KC,
        ins: &[PRef(KD), PRef(KL), PLit],
        alias_zh: "圆锥曲线·焦点准线离心率",
        alias_en: "Conic by focus, directrix & eccentricity",
        eval: |args| {
            GeoObject::Conic(Conic::conic_from_focus_directrix_ecc_f64(
                dot(args, 0),
                line(args, 1),
                lit(args, 2),
            ))
        },
    },
    MethodDef {
        name: "c_parab_fd_dl",
        out: KC,
        ins: &[PRef(KD), PRef(KL)],
        alias_zh: "抛物线·焦点+准线",
        alias_en: "Parabola by focus & directrix",
        eval: |args| {
            GeoObject::Conic(Conic::conic_from_parabola_focus_directrix(
                dot(args, 0),
                line(args, 1),
            ))
        },
    },
    MethodDef {
        name: "c_ellip_fp_ddd",
        out: KC,
        ins: &[PRef(KDD), PRef(KD)],
        alias_zh: "椭圆·焦点对+点",
        alias_en: "Ellipse by foci pair & point",
        eval: |args| {
            GeoObject::Conic(Conic::conic_from_foci_point_ellipse(
                ddot(args, 0),
                dot(args, 1),
            ))
        },
    },
    MethodDef {
        name: "c_hyper_fp_ddd",
        out: KC,
        ins: &[PRef(KDD), PRef(KD)],
        alias_zh: "双曲线·焦点对+点",
        alias_en: "Hyperbola by foci pair & point",
        eval: |args| {
            GeoObject::Conic(Conic::conic_from_foci_point_hyperbola(
                ddot(args, 0),
                dot(args, 1),
            ))
        },
    },
    MethodDef {
        name: "c_ellip_f2p_ddd",
        out: KC,
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "椭圆·两焦点+点",
        alias_en: "Ellipse by two foci & point",
        eval: |args| {
            GeoObject::Conic(Conic::conic_from_2_foci_point_ellipse(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
            ))
        },
    },
    MethodDef {
        name: "c_hyper_f2p_ddd",
        out: KC,
        ins: &[PRef(KD), PRef(KD), PRef(KD)],
        alias_zh: "双曲线·两焦点+点",
        alias_en: "Hyperbola by two foci & point",
        eval: |args| {
            GeoObject::Conic(Conic::conic_from_2_foci_point_hyperbola(
                dot(args, 0),
                dot(args, 1),
                dot(args, 2),
            ))
        },
    },
    MethodDef {
        name: "c_hyper_ad_xld",
        out: KC,
        ins: &[PRef(KXL), PRef(KD)],
        alias_zh: "双曲线·渐近线+点",
        alias_en: "Hyperbola by asymptotes & point",
        eval: |args| {
            GeoObject::Conic(Conic::conic_from_asymptotes_dot(
                xline(args, 0),
                dot(args, 1),
            ))
        },
    },
    MethodDef {
        name: "c_dual_c",
        out: KC,
        ins: &[PRef(KC)],
        alias_zh: "对偶曲线",
        alias_en: "Dual conic",
        eval: |args| GeoObject::Conic(conic(args, 0).dual()),
    },
    MethodDef {
        name: "c_conj_c",
        out: KC,
        ins: &[PRef(KC)],
        alias_zh: "共轭曲线",
        alias_en: "Conjugate conic",
        eval: |args| GeoObject::Conic(conic(args, 0).conj()),
    },
    MethodDef {
        name: "c_conjhyper_c",
        out: KC,
        ins: &[PRef(KC)],
        alias_zh: "共轭双曲线",
        alias_en: "Conjugate hyperbola",
        eval: |args| GeoObject::Conic(conic(args, 0).conic_conjugate_hyperbola()),
    },
    MethodDef {
        name: "c_quad_ffffff",
        out: KC,
        ins: &[PLit, PLit, PLit, PLit, PLit, PLit],
        alias_zh: "六系数圆锥曲线",
        alias_en: "Conic by coefficients",
        eval: |args| {
            GeoObject::Conic(Conic::from_f64s(
                lit(args, 0),
                lit(args, 1),
                lit(args, 2),
                lit(args, 3),
                lit(args, 4),
                lit(args, 5),
            ))
        },
    },
    MethodDef {
        name: "c_asconic_d",
        out: KC,
        ins: &[PRef(KD)],
        alias_zh: "点圆",
        alias_en: "Point circle",
        eval: |args| GeoObject::Conic(dot(args, 0).as_conic()),
    },
    MethodDef {
        name: "c_asconic_l",
        out: KC,
        ins: &[PRef(KL)],
        alias_zh: "直线二次型",
        alias_en: "Line quadratic",
        eval: |args| GeoObject::Conic(line(args, 0).as_conic()),
    },
    MethodDef {
        name: "c_asconic_xl",
        out: KC,
        ins: &[PRef(KXL)],
        alias_zh: "交叉直线二次型",
        alias_en: "Line-pair quadratic",
        eval: |args| GeoObject::Conic(xline(args, 0).as_conic()),
    },
    MethodDef {
        name: "c_invert_cc",
        out: KC,
        ins: &[PRef(KC), PRef(KC)],
        alias_zh: "反演曲线",
        alias_en: "Invert conic",
        eval: |args| {
            GeoObject::Conic(conic(args, 0).circle_invert_conic_as_circle(&conic(args, 1)))
        },
    },
    MethodDef {
        name: "c_invert_cl",
        out: KC,
        ins: &[PRef(KC), PRef(KL)],
        alias_zh: "反演直线",
        alias_en: "Invert line",
        eval: |args| GeoObject::Conic(conic(args, 0).circle_invert_line(&line(args, 1))),
    },
    // ---- 骈点 ----
    MethodDef {
        name: "dd_ins_cl",
        out: KDD,
        ins: &[PRef(KC), PRef(KL)],
        alias_zh: "曲线与直线交点",
        alias_en: "Conic-line intersections",
        eval: |args| GeoObject::Ddot(conic(args, 0).intersect_line(&line(args, 1))),
    },
    MethodDef {
        name: "dd_ins_cc",
        out: KDD,
        ins: &[PRef(KC), PRef(KC)],
        alias_zh: "两圆交点",
        alias_en: "Circle-circle intersections",
        eval: |args| GeoObject::Ddot(conic(args, 0).circle_intersect_circle(&conic(args, 1))),
    },
    MethodDef {
        name: "dd_inf_c",
        out: KDD,
        ins: &[PRef(KC)],
        alias_zh: "曲线无穷远交点",
        alias_en: "Conic intersections with infinity",
        eval: |args| GeoObject::Ddot(conic(args, 0).conic_inf_dots()),
    },
    MethodDef {
        name: "dd_rfoci_c",
        out: KDD,
        ins: &[PRef(KC)],
        alias_zh: "实焦点",
        alias_en: "Real foci",
        eval: |args| GeoObject::Ddot(conic(args, 0).conic_real_foci()),
    },
    MethodDef {
        name: "dd_pair1_q",
        out: KDD,
        ins: &[PRef(KQ)],
        alias_zh: "四点形第一骈点",
        alias_en: "Quad first pair",
        eval: |args| GeoObject::Ddot(qdot(args, 0).ddot_1()),
    },
    MethodDef {
        name: "dd_pair2_q",
        out: KDD,
        ins: &[PRef(KQ)],
        alias_zh: "四点形第二骈点",
        alias_en: "Quad second pair",
        eval: |args| GeoObject::Ddot(qdot(args, 0).ddot_2()),
    },
    MethodDef {
        name: "dd_deriv_q",
        out: KDD,
        ins: &[PRef(KQ)],
        alias_zh: "衍骈点",
        alias_en: "Derived pair",
        eval: |args| GeoObject::Ddot(qdot(args, 0).d_dot()),
    },
    // ---- 交叉直线 ----
    MethodDef {
        name: "xl_tangent_dc",
        out: KXL,
        ins: &[PRef(KD), PRef(KC)],
        alias_zh: "切线对",
        alias_en: "Tangent pair",
        eval: |args| GeoObject::XLine(conic(args, 1).tangents(&dot(args, 0))),
    },
    MethodDef {
        name: "xl_polar_cdd",
        out: KXL,
        ins: &[PRef(KC), PRef(KDD)],
        alias_zh: "骈点极线",
        alias_en: "Polar lines of pair",
        eval: |args| GeoObject::XLine(ddot(args, 1).polar(conic(args, 0))),
    },
    MethodDef {
        name: "xl_asy_c",
        out: KXL,
        ins: &[PRef(KC)],
        alias_zh: "渐近线",
        alias_en: "Asymptotes",
        eval: |args| GeoObject::XLine(conic(args, 0).conic_asymptotes()),
    },
    MethodDef {
        name: "xl_axes_c",
        out: KXL,
        ins: &[PRef(KC)],
        alias_zh: "主轴",
        alias_en: "Axes",
        eval: |args| GeoObject::XLine(conic(args, 0).conic_axes()),
    },
    MethodDef {
        name: "xl_rdirectrix_c",
        out: KXL,
        ins: &[PRef(KC)],
        alias_zh: "实准线",
        alias_en: "Real directrices",
        eval: |args| GeoObject::XLine(conic(args, 0).conic_real_directrices()),
    },
    MethodDef {
        name: "xl_asxline_c",
        out: KXL,
        ins: &[PRef(KC)],
        alias_zh: "退化交叉直线",
        alias_en: "Degenerate line pair",
        eval: |args| GeoObject::XLine(conic(args, 0).as_xline()),
    },
    // ---- 四点形 ----
    MethodDef {
        name: "q_foci_c",
        out: KQ,
        ins: &[PRef(KC)],
        alias_zh: "焦点·四点形",
        alias_en: "Foci (quad)",
        eval: |args| GeoObject::Qdot(conic(args, 0).conic_foci()),
    },
    MethodDef {
        name: "q_vertices_c",
        out: KQ,
        ins: &[PRef(KC)],
        alias_zh: "顶点·四点形",
        alias_en: "Vertices (quad)",
        eval: |args| GeoObject::Qdot(conic(args, 0).conic_vertices()),
    },
    MethodDef {
        name: "q_dd2_dddd",
        out: KQ,
        ins: &[PRef(KDD), PRef(KDD)],
        alias_zh: "四点形·两骈点",
        alias_en: "Quad from two pairs",
        eval: |args| GeoObject::Qdot(Qdot::from_ddot2(ddot(args, 0), ddot(args, 1))),
    },
    // ---- 一对交叉直线 ----
    MethodDef {
        name: "dxl_directrix_c",
        out: KDXL,
        ins: &[PRef(KC)],
        alias_zh: "准线",
        alias_en: "Directrices",
        eval: |args| GeoObject::DXLine(conic(args, 0).conic_directrices()),
    },
    MethodDef {
        name: "dxl_cross_q",
        out: KDXL,
        ins: &[PRef(KQ)],
        alias_zh: "骈交叉直线",
        alias_en: "Cross line pairs",
        eval: |args| GeoObject::DXLine(qdot(args, 0).dxl()),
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
            let codes: String = m
                .ins
                .iter()
                .map(|p| match p {
                    ParamKind::Ref(k) => k.code().to_string(),
                    ParamKind::Lit => "f".to_string(),
                })
                .collect();
            let prefix = format!("{}_", m.out.code());
            let suffix = format!("_{codes}");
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
    fn registry_scale() {
        assert!(METHODS.len() >= 50, "方法注册表应覆盖计算库主要构造");
    }
}
