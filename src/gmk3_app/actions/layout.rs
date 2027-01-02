// src/gmk3_app/actions/layout.rs
//! 手排操作栏布局表。
//!
//! 这里**只放数据**：每个上下文（画布 / 各几何类型）有哪些分组、每组里
//! 哪个按钮大、哪两个小按钮上下叠放、绑定哪个实参槽。
//! 增删按钮、调整顺序、改分组标题都在本文件完成，核心不做任何推导。
//!
//! 新增条目后请跑测试：
//! - `layouts_are_valid`：方法名、槽位、类型、字面量填充方式自洽；
//! - `every_method_is_reachable`：注册表里每个方法至少出现在一个上下文
//!   （自由点由 `CreatePoint` 覆盖）。

use super::icon::ActIcon;
use super::{Action, ActionCtx, ActionSpec, ActionTab, Cell, Group, Layout, LiteralFill};
use crate::i18n::Text;
use crate::monkey::GeoKind;
use crate::monkey::method::{ParamKind, method_by_name};

const fn big(spec: ActionSpec, icon: ActIcon) -> Cell {
    Cell::Big(Action {
        spec,
        icon,
        label: None,
    })
}

const fn big_labeled(spec: ActionSpec, icon: ActIcon, label: Text) -> Cell {
    Cell::Big(Action {
        spec,
        icon,
        label: Some(label),
    })
}

const fn small(spec: ActionSpec, icon: ActIcon) -> Action {
    Action {
        spec,
        icon,
        label: None,
    }
}

/// 普通方法：`bind` 是当前选中对象填入的实参槽。
const fn m(method: &'static str, bind: &'static [u8]) -> ActionSpec {
    ActionSpec::Method {
        method,
        bind,
        literal: LiteralFill::None,
    }
}

/// 点击画布取直线上参数（`slot` 为已绑定的直线槽）。
const fn on_line(method: &'static str, bind: &'static [u8], slot: u8) -> ActionSpec {
    ActionSpec::Method {
        method,
        bind,
        literal: LiteralFill::OnLine { slot },
    }
}

/// 点击画布取曲线上参数（`slot` 为已绑定的曲线槽）。
const fn on_curve(method: &'static str, bind: &'static [u8], slot: u8) -> ActionSpec {
    ActionSpec::Method {
        method,
        bind,
        literal: LiteralFill::OnCurve { slot },
    }
}

/// 数值字面量：`defaults` 按字面量槽顺序给出默认值。
const fn num(method: &'static str, bind: &'static [u8], defaults: &'static [f64]) -> ActionSpec {
    ActionSpec::Method {
        method,
        bind,
        literal: LiteralFill::Number { defaults },
    }
}

/// 画布（无选中）：新建对象。
pub static CANVAS: Layout = Layout {
    groups: &[
        Group {
            title: Text::ActGroupPoint,
            cells: &[big(ActionSpec::CreatePoint, ActIcon::FreePoint)],
        },
        Group {
            title: Text::ActGroupLine,
            cells: &[big(m("l_join_d_d", &[]), ActIcon::JoinLine)],
        },
        Group {
            title: Text::ActGroupCircle,
            cells: &[
                big(m("c_circle_cp_d_d", &[]), ActIcon::CircleCenterPoint),
                big(m("c_circle_3d_d_d_d", &[]), ActIcon::CircleThreePoints),
                big(m("c_circle_3l_l_l_l", &[]), ActIcon::CircleThreeLines),
                Cell::Stack2([
                    small(m("c_circle_dia_dd", &[]), ActIcon::CircleDiameter),
                    small(
                        num("c_circle_cr_d_f", &[], &[1.0]),
                        ActIcon::CircleCenterRadius,
                    ),
                ]),
            ],
        },
        Group {
            title: Text::ActGroupConic,
            cells: &[
                big(
                    m("c_parab_tangent_d_d_d", &[]),
                    ActIcon::ParabolaTwoPointTangents,
                ),
                big_labeled(
                    m("c_conic_cde_d_d_d", &[]),
                    ActIcon::EllipseCenterConjugate,
                    Text::ActConicConjEllipse,
                ),
                big_labeled(
                    m("c_conic_cdh_d_d_d", &[]),
                    ActIcon::HyperbolaCenterConjugate,
                    Text::ActConicConjHyperbola,
                ),
                big(
                    num("c_quad_f_f_f_f_f_f", &[], &[1.0, 0.0, 0.0, 1.0, 0.0, -1.0]),
                    ActIcon::ConicSixCoefficients,
                ),
            ],
        },
        Group {
            title: Text::ActGroupConicAdvanced,
            cells: &[
                big(m("c_conic5d_d_d_d_d_d", &[]), ActIcon::ConicFivePoints),
                big(m("c_conic5l_l_l_l_l_l", &[]), ActIcon::ConicFiveTangents),
                big(
                    m("c_conic_center3_d_d_d_d", &[]),
                    ActIcon::ConicCenterThreePoints,
                ),
                Cell::Stack2([
                    small(
                        m("c_conic_4d_tangent_d_d_d_d_d", &[]),
                        ActIcon::ConicFourPointsTangent,
                    ),
                    small(
                        m("c_conic_4l_contact_l_l_l_l_d", &[]),
                        ActIcon::ConicFourLinesContact,
                    ),
                ]),
                Cell::Stack2([
                    small(
                        m("c_conic_3d_2tangent_d_d_d_d_d", &[]),
                        ActIcon::ConicThreePointsTwoTangents,
                    ),
                    small(
                        m("c_conic_center_tangent_d_d_d_d", &[]),
                        ActIcon::ConicCenterTangent,
                    ),
                ]),
            ],
        },
        Group {
            title: Text::ActGroupFoci,
            cells: &[
                big(
                    num("c_conic_fde_d_l_f", &[], &[0.8]),
                    ActIcon::ConicFocusDirectrixEccentricity,
                ),
                big(m("c_parab_fd_d_l", &[]), ActIcon::ParabolaFocusDirectrix),
                Cell::Stack2([
                    small(m("c_ellip_fp_dd_d", &[]), ActIcon::EllipseFociPair),
                    small(m("c_ellip_f2p_d_d_d", &[]), ActIcon::EllipseTwoFoci),
                ]),
                Cell::Stack2([
                    small(m("c_hyper_fp_dd_d", &[]), ActIcon::HyperbolaFociPair),
                    small(m("c_hyper_f2p_d_d_d", &[]), ActIcon::HyperbolaTwoFoci),
                ]),
                big(m("c_hyper_ad_x_d", &[]), ActIcon::HyperbolaAsymptotesPoint),
            ],
        },
        Group {
            title: Text::ActGroupComposites,
            cells: &[
                big_labeled(
                    m("dd_pair_d_d", &[]),
                    ActIcon::PointPair1,
                    Text::ActCompositeDuDot,
                ),
                big_labeled(
                    m("td_d_d_d", &[]),
                    ActIcon::TriDot,
                    Text::ActCompositeTriDot,
                ),
                big_labeled(
                    m("qd_dd2_dd_dd", &[]),
                    ActIcon::QuDotFromPairs,
                    Text::ActCompositeQuDot,
                ),
                big_labeled(
                    m("x_pair_l_l", &[]),
                    ActIcon::CrossLine,
                    Text::ActCompositeCrossLine,
                ),
                big_labeled(
                    m("dx_pair_x_x", &[]),
                    ActIcon::CrossLinePair,
                    Text::ActCompositeDuCrossLine,
                ),
                big_labeled(
                    m("tc_c_c_c", &[]),
                    ActIcon::TriCircles,
                    Text::ActCompositeTriCircle,
                ),
            ],
        },
    ],
};

/// 选中点。
pub static POINT: Layout = Layout {
    groups: &[
        Group {
            title: Text::ActGroupConnect,
            cells: &[
                big(m("l_join_d_d", &[0]), ActIcon::JoinLine),
                big(m("d_mid_d_d", &[0]), ActIcon::Midpoint),
            ],
        },
        Group {
            title: Text::ActGroupLine,
            cells: &[
                big(m("l_par_d_l", &[0]), ActIcon::Parallel),
                big(m("l_perp_d_l", &[0]), ActIcon::Perpendicular),
            ],
        },
        Group {
            title: Text::ActGroupTransform,
            cells: &[
                big(m("l_polar_d_c", &[0]), ActIcon::Polar),
                big(m("d_invert_d_c", &[0]), ActIcon::Invert),
                big(m("x_tangent_d_c", &[0]), ActIcon::Tangent),
                big(m("d_conj_d", &[0]), ActIcon::Conjugate),
                big(m("d_symm_d_d", &[0]), ActIcon::Reflect),
                big(m("d_symm_d_l", &[0]), ActIcon::Reflect),
                big(m("c_asconic_d", &[0]), ActIcon::PointCircle),
            ],
        },
    ],
};

/// 选中直线。
pub static LINE: Layout = Layout {
    groups: &[
        Group {
            title: Text::ActGroupPoint,
            cells: &[
                big(m("d_meet_l_l", &[0]), ActIcon::Intersection),
                big(m("dd_ins_l_c", &[0]), ActIcon::Intersection),
                big(m("dd_meet_l_x", &[0]), ActIcon::Intersection),
                big(m("qd_meet_l_dx", &[0]), ActIcon::Intersection),
                big(m("d_inf_l", &[0]), ActIcon::Infinity),
                big(on_line("d_onl_l_f", &[0], 0), ActIcon::OnLine),
            ],
        },
        Group {
            title: Text::ActGroupLine,
            cells: &[
                big(m("l_par_l_d", &[0]), ActIcon::Parallel),
                big(m("l_perp_l_d", &[0]), ActIcon::Perpendicular),
                big(m("l_conj_l", &[0]), ActIcon::Conjugate),
            ],
        },
        Group {
            title: Text::ActGroupTransform,
            cells: &[Cell::Stack2([
                small(m("l_symm_l_d", &[0]), ActIcon::Reflect),
                small(m("l_symm_l_l", &[0]), ActIcon::Reflect),
            ])],
        },
        Group {
            title: Text::ActGroupComposite,
            cells: &[
                big(m("x_pair_l_l", &[0]), ActIcon::CrossLinePair),
                big(m("tl_l_l_l", &[0]), ActIcon::TriLine),
            ],
        },
        Group {
            title: Text::ActGroupCurve,
            cells: &[
                Cell::Stack2([
                    small(m("l_conjdiam_l_c", &[0]), ActIcon::ConjDiam),
                    small(m("c_asconic_l", &[0]), ActIcon::Dual),
                ]),
                Cell::Stack2([
                    small(m("c_invert_l_c", &[0]), ActIcon::Invert),
                    small(m("c_conic5l_l_l_l_l_l", &[0]), ActIcon::ConicFiveTangents),
                ]),
                big(m("d_d_ins_l_c", &[0]), ActIcon::Intersection),
                big(m("d_polar_l_c", &[0]), ActIcon::Polar),
            ],
        },
    ],
};

/// 选中圆锥曲线。
pub static CONIC: Layout = Layout {
    groups: &[
        Group {
            title: Text::ActGroupElements,
            cells: &[
                big(m("d_center_c", &[0]), ActIcon::Center),
                Cell::Stack2([
                    small(m("l_polar_c_d", &[0]), ActIcon::Polar),
                    small(m("dd_ins_c_l", &[0]), ActIcon::Intersection),
                ]),
                big(m("d_d_ins_c_l", &[0]), ActIcon::Intersection),
                Cell::Stack2([
                    small(m("dd_ins_c_c", &[0]), ActIcon::Intersection),
                    small(m("dd_inf_c", &[0]), ActIcon::Infinity),
                ]),
                Cell::Stack2([
                    small(m("d_radcenter_c_c_c", &[0]), ActIcon::Radical),
                    small(m("l_radaxis_c_c", &[0]), ActIcon::Radical),
                ]),
                big(on_curve("d_param_c_f", &[0], 0), ActIcon::OnCurve),
            ],
        },
        Group {
            title: Text::ActGroupAs,
            cells: &[Cell::Stack2([
                small(m("d_asdot_c", &[0]), ActIcon::Point),
                small(m("l_asline_c", &[0]), ActIcon::Line),
            ])],
        },
        Group {
            title: Text::ActGroupCurve,
            cells: &[
                Cell::Stack2([
                    small(m("c_dual_c", &[0]), ActIcon::Dual),
                    small(m("c_conj_c", &[0]), ActIcon::Conjugate),
                ]),
                Cell::Stack2([
                    small(m("c_conjhyper_c", &[0]), ActIcon::ConjHyperbola),
                    small(m("c_invert_c_c", &[0]), ActIcon::Invert),
                ]),
                Cell::Stack2([
                    small(m("c_symm_c_d", &[0]), ActIcon::Reflect),
                    small(m("c_symm_c_l", &[0]), ActIcon::Reflect),
                ]),
                big(m("l_conjdiam_c_l", &[0]), ActIcon::ConjDiam),
                big(m("dx_polar_c_qd", &[0]), ActIcon::Polar),
            ],
        },
        Group {
            title: Text::ActGroupMetric,
            cells: &[
                Cell::Stack2([
                    small(m("dd_rfoci_c", &[0]), ActIcon::Foci),
                    small(m("qd_foci_c", &[0]), ActIcon::Foci),
                ]),
                Cell::Stack2([
                    small(m("qd_vertices_c", &[0]), ActIcon::Vertices),
                    small(m("x_asy_c", &[0]), ActIcon::Asymptote),
                ]),
                Cell::Stack2([
                    small(m("x_axes_c", &[0]), ActIcon::Axes),
                    small(m("x_rdirectrix_c", &[0]), ActIcon::Directrix),
                ]),
                Cell::Stack2([
                    small(m("dx_directrix_c", &[0]), ActIcon::Directrix),
                    small(m("x_asxline_c", &[0]), ActIcon::ConjCrossLine),
                ]),
                Cell::Stack2([
                    small(m("x_polar_c_dd", &[0]), ActIcon::Polar),
                    small(m("x_tangent_c_d", &[0]), ActIcon::Tangent),
                ]),
            ],
        },
        Group {
            title: Text::ActGroupComposite,
            cells: &[big(m("tc_c_c_c", &[0]), ActIcon::TriCircles)],
        },
    ],
};

/// 选中 DuDot（骈点）。
pub static DDOT: Layout = Layout {
    groups: &[
        Group {
            title: Text::ActGroupConstruct,
            cells: &[
                big(m("d_center_dd", &[0]), ActIcon::Center),
                big(m("d_dissocExcl_dd_d", &[0]), ActIcon::Point),
                big(m("d_d_dissoc_dd", &[0]), ActIcon::PointPair1),
                big(m("l_line_dd", &[0]), ActIcon::Line),
                big(m("c_circle_dia_dd", &[0]), ActIcon::CircleDiameter),
            ],
        },
        Group {
            title: Text::ActGroupCurve,
            cells: &[
                Cell::Stack2([
                    small(m("c_ellip_fp_dd_d", &[0]), ActIcon::EllipseFociPair),
                    small(m("c_hyper_fp_dd_d", &[0]), ActIcon::HyperbolaFociPair),
                ]),
                Cell::Stack2([
                    small(m("qd_dd2_dd_dd", &[0]), ActIcon::QuDotFromPairs),
                    small(m("x_polar_dd_c", &[0]), ActIcon::Polar),
                ]),
                Cell::Stack2([
                    small(m("x_perp_dd_l", &[0]), ActIcon::Perpendicular),
                    small(m("x_par_dd_l", &[0]), ActIcon::Parallel),
                ]),
                big(m("dx_join_dd_dd", &[0]), ActIcon::CrossLinePair),
            ],
        },
    ],
};

/// 选中合点（QuDot）。
pub static QDOT: Layout = Layout {
    groups: &[
        Group {
            title: Text::ActGroupConstruct,
            cells: &[
                big(m("d_center_qd", &[0]), ActIcon::Center),
                Cell::Stack2([
                    small(m("dd_pair1_qd", &[0]), ActIcon::PointPair1),
                    small(m("dd_pair2_qd", &[0]), ActIcon::PointPair2),
                ]),
                Cell::Stack2([
                    small(m("l_deriv_qd", &[0]), ActIcon::DerivedLine),
                    small(m("dd_deriv_qd", &[0]), ActIcon::DerivedPair),
                ]),
                big(m("dx_cross_qd", &[0]), ActIcon::CrossLinePair),
            ],
        },
        Group {
            title: Text::ActGroupCurve,
            cells: &[big(m("dx_polar_c_qd", &[1]), ActIcon::Polar)],
        },
    ],
};

/// 选中 CrossLine（交叉直线）。
pub static XLINE: Layout = Layout {
    groups: &[Group {
        title: Text::ActGroupConstruct,
        cells: &[
            big(m("d_center_x", &[0]), ActIcon::Center),
            big(m("l_l_dissoc_x", &[0]), ActIcon::Line),
            big(m("c_asconic_x", &[0]), ActIcon::Dual),
            big(m("dd_polar_x_c", &[0]), ActIcon::Polar),
            big(m("qd_ins_x_c", &[0]), ActIcon::QuDotFromPairs),
            big(m("c_hyper_ad_x_d", &[0]), ActIcon::HyperbolaAsymptotesPoint),
            Cell::Stack2([
                small(m("dd_meet_x_l", &[0]), ActIcon::Intersection),
                small(m("dx_pair_x_x", &[0]), ActIcon::CrossLinePair),
            ]),
            Cell::Stack2([
                small(m("dx_x2_x_x", &[0]), ActIcon::CrossLinePair),
                small(m("qd_ins_x_x", &[0]), ActIcon::QuDotFromPairs),
            ]),
        ],
    }],
};

/// 选中 DuCrossLine（骈叉线）。
pub static DXLINE: Layout = Layout {
    groups: &[Group {
        title: Text::ActGroupConstruct,
        cells: &[
            big(m("dd_center_dx", &[0]), ActIcon::Center),
            big(m("qd_meet_dx_l", &[0]), ActIcon::CrossLinePair),
            big(m("qd_polar_dx_c", &[0]), ActIcon::Polar),
        ],
    }],
};

/// 选中 TriDot（汆点）。
pub static TDOT: Layout = Layout {
    groups: &[
        Group {
            title: Text::ActGroupCenter,
            cells: &[
                Cell::Stack2([
                    small(m("d_centroid_td", &[0]), ActIcon::Centroid),
                    small(m("d_circumcenter_td", &[0]), ActIcon::Circumcenter),
                ]),
                Cell::Stack2([
                    small(m("d_orthocenter_td", &[0]), ActIcon::Orthocenter),
                    small(m("d_incenter_td", &[0]), ActIcon::Incenter),
                ]),
                big(m("c_circumcircle_td", &[0]), ActIcon::Circumcircle),
            ],
        },
        Group {
            title: Text::ActGroupConstruct,
            cells: &[
                big(m("td_orthic_td", &[0]), ActIcon::Orthic),
                big(m("td_intouch_td", &[0]), ActIcon::Intouch),
                big(m("td_medial_td", &[0]), ActIcon::Midpoint),
                Cell::Stack2([
                    small(m("td_excenters_td", &[0]), ActIcon::Excenters),
                    small(m("td_extouch_td", &[0]), ActIcon::Extouch),
                ]),
                Cell::Stack2([
                    small(m("d_gergonne_td", &[0]), ActIcon::Gergonne),
                    small(m("d_nagel_td", &[0]), ActIcon::Nagel),
                ]),
            ],
        },
        Group {
            title: Text::ActGroupCurve,
            cells: &[
                big(m("c_incircle_td", &[0]), ActIcon::Incircle),
                big(m("tc_excircles_td", &[0]), ActIcon::Excircles),
                Cell::Stack2([
                    small(m("c_ninepoint_td", &[0]), ActIcon::Ninepoint),
                    small(m("d_ninecenter_td", &[0]), ActIcon::TriCenters),
                ]),
                big(m("l_euler_td", &[0]), ActIcon::Euler),
            ],
        },
        Group {
            title: Text::ActGroupComposite,
            cells: &[
                big(m("tl_sides_td", &[0]), ActIcon::TriLine),
                big(m("d_d_d_td", &[0]), ActIcon::TriDot),
            ],
        },
    ],
};

/// 选中 TriLine（汆线）。
pub static TLINE: Layout = Layout {
    groups: &[Group {
        title: Text::ActGroupComposite,
        cells: &[
            big(m("td_vertices_tl", &[0]), ActIcon::TriDot),
            big(m("l_l_l_tl", &[0]), ActIcon::TriLine),
        ],
    }],
};

/// 选中 TriCircle（汆圆）。
pub static TCIR: Layout = Layout {
    groups: &[Group {
        title: Text::ActGroupConstruct,
        cells: &[
            big(m("td_centers_tc", &[0]), ActIcon::TriCenters),
            big(m("c_c_c_tc", &[0]), ActIcon::TriCircles),
            big(m("d_radcenter_tc", &[0]), ActIcon::Radical),
        ],
    }],
};

/// 选中实数：实数运算与函数（绑定当前实数；二元运算的另一参数默认 1，可改数值 / T! / 实数变量）。
pub static FLOAT: Layout = Layout {
    groups: &[
        Group {
            title: Text::ActGroupRealArithmetic,
            cells: &[
                big(num("f_add_f_f", &[0], &[1.0]), ActIcon::Real("+")),
                big(num("f_sub_f_f", &[0], &[1.0]), ActIcon::Real("-")),
                Cell::Stack2([
                    small(num("f_mul_f_f", &[0], &[1.0]), ActIcon::Real("*")),
                    small(num("f_div_f_f", &[0], &[1.0]), ActIcon::Real("/")),
                ]),
                Cell::Stack2([
                    small(num("f_pow_f_f", &[0], &[2.0]), ActIcon::Real("^")),
                    small(m("f_neg_f", &[0]), ActIcon::Real("-x")),
                ]),
                Cell::Stack2([
                    small(num("f_min_f_f", &[0], &[1.0]), ActIcon::Real("min")),
                    small(num("f_max_f_f", &[0], &[1.0]), ActIcon::Real("max")),
                ]),
                Cell::Stack2([
                    small(num("f_hypot_f_f", &[0], &[1.0]), ActIcon::Real("hyp")),
                    small(num("f_atan2_f_f", &[0], &[1.0]), ActIcon::Real("atan2")),
                ]),
            ],
        },
        Group {
            title: Text::ActGroupRealFunctions,
            cells: &[
                big(m("f_sin_f", &[0]), ActIcon::Real("sin")),
                big(m("f_cos_f", &[0]), ActIcon::Real("cos")),
                Cell::Stack2([
                    small(m("f_tan_f", &[0]), ActIcon::Real("tan")),
                    small(m("f_atan_f", &[0]), ActIcon::Real("atan")),
                ]),
                Cell::Stack2([
                    small(m("f_asin_f", &[0]), ActIcon::Real("asin")),
                    small(m("f_acos_f", &[0]), ActIcon::Real("acos")),
                ]),
                Cell::Stack2([
                    small(m("f_sqrt_f", &[0]), ActIcon::Real("sqrt")),
                    small(m("f_exp_f", &[0]), ActIcon::Real("exp")),
                ]),
                Cell::Stack2([
                    small(m("f_ln_f", &[0]), ActIcon::Real("ln")),
                    small(m("f_abs_f", &[0]), ActIcon::Real("|x|")),
                ]),
                Cell::Stack2([
                    small(m("f_sgn_f", &[0]), ActIcon::Real("sgn")),
                    small(m("f_round_f", &[0]), ActIcon::Real("rnd")),
                ]),
                Cell::Stack2([
                    small(m("f_floor_f", &[0]), ActIcon::Real("flr")),
                    small(m("f_ceil_f", &[0]), ActIcon::Real("ceil")),
                ]),
            ],
        },
    ],
};

/// 选中 Bool：布尔运算（二元运算绑定当前布尔，再从对象列表点选另一个布尔）。
static BOOL: Layout = Layout {
    groups: &[Group {
        title: Text::ActGroupLogic,
        cells: &[
            big(m("b_not_b", &[0]), ActIcon::BoolNot),
            Cell::Stack2([
                small(m("b_and_b_b", &[0]), ActIcon::BoolAnd),
                small(m("b_or_b_b", &[0]), ActIcon::BoolOr),
            ]),
            big(m("b_xor_b_b", &[0]), ActIcon::BoolXor),
            Cell::Stack2([
                small(m("b_implies_b_b", &[0]), ActIcon::BoolImplies),
                small(m("b_xnor_b_b", &[0]), ActIcon::BoolXnor),
            ]),
            Cell::Stack2([
                small(m("b_nand_b_b", &[0]), ActIcon::BoolNand),
                small(m("b_nor_b_b", &[0]), ActIcon::BoolNor),
            ]),
        ],
    }],
};

static PREDICATES_DOT: &[Action] = &[
    // 前三个使用大按钮（见 predicate_big_count），排在谓词页最前。
    Action {
        spec: ActionSpec::Method {
            method: "b_col_d_d_d",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::JoinLine,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_on_d_l",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::OnLine,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_on_d_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::OnCurve,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_allreal_d",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_eq_d_d",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_finite_d",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_in_d_dd",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::PointPair1,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_inf_d",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Infinity,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_real_d",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_zero_d",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
];

static PREDICATES_LINE: &[Action] = &[
    Action {
        spec: ActionSpec::Method {
            method: "b_allreal_l",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_conjdir_c_l_l",
            bind: &[1],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Conjugate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_eq_l_l",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_finite_l",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_inf_l",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Infinity,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_on_d_l",
            bind: &[1],
            literal: LiteralFill::None,
        },
        icon: ActIcon::OnLine,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_par_l_l",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Parallel,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_perp_l_l",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Perpendicular,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_real_l",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_tang_l_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Tangent,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_zero_l",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
];

static PREDICATES_CONIC: &[Action] = &[
    Action {
        spec: ActionSpec::Method {
            method: "b_allreal_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_circle_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Circle,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_conjdir_c_l_l",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Conjugate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_deg_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_dot_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Point,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_eq_c_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_finite_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_gencircle_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::PointCircle,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_genline_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Line,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_line_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Line,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_on_d_c",
            bind: &[1],
            literal: LiteralFill::None,
        },
        icon: ActIcon::OnCurve,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_orth_c_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Perpendicular,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_real_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_symm_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_tang_l_c",
            bind: &[1],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Tangent,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_xline_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::CrossLine,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_zero_c",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
];

static PREDICATES_DDOT: &[Action] = &[
    Action {
        spec: ActionSpec::Method {
            method: "b_allreal_dd",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_eq_dd_dd",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_finite_dd",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_in_d_dd",
            bind: &[1],
            literal: LiteralFill::None,
        },
        icon: ActIcon::PointPair1,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_real_dd",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
];

static PREDICATES_QDOT: &[Action] = &[
    Action {
        spec: ActionSpec::Method {
            method: "b_allreal_qd",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_eq_qd_qd",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_real_qd",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
];

static PREDICATES_XLINE: &[Action] = &[
    Action {
        spec: ActionSpec::Method {
            method: "b_allreal_x",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_eq_x_x",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_finite_x",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_real_x",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_zero_x",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
];

static PREDICATES_DXLINE: &[Action] = &[
    Action {
        spec: ActionSpec::Method {
            method: "b_allreal_dx",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_eq_dx_dx",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_finite_dx",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_real_dx",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
];

static PREDICATES_TDOT: &[Action] = &[
    Action {
        spec: ActionSpec::Method {
            method: "b_allreal_td",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_eq_td_td",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_finite_td",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_real_td",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_zero_td",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
];

static PREDICATES_TLINE: &[Action] = &[
    Action {
        spec: ActionSpec::Method {
            method: "b_allreal_tl",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_eq_tl_tl",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_finite_tl",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_real_tl",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_zero_tl",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
];

static PREDICATES_TCIR: &[Action] = &[
    Action {
        spec: ActionSpec::Method {
            method: "b_allreal_tc",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_eq_tc_tc",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_finite_tc",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_gencircles_tc",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::TriCircles,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_real_tc",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
    Action {
        spec: ActionSpec::Method {
            method: "b_zero_tc",
            bind: &[0],
            literal: LiteralFill::None,
        },
        icon: ActIcon::Predicate,
        label: None,
    },
];

/// 谓词列表中排在最前、以桌面大按钮呈现的条目数量。
///
/// 点的谓词页把「三点共线 / 点在线上 / 点在曲线上」三个常用判定放大并置顶；
/// 其余上下文仍全部使用小按钮。
pub fn predicate_big_count(kind: Option<GeoKind>) -> usize {
    match kind {
        Some(GeoKind::Dot) => 3,
        _ => 0,
    }
}

/// 当前对象上下文可用的谓词操作（按上下文类型绑定当前对象到匹配槽位）。
pub fn predicate_actions(kind: Option<GeoKind>) -> &'static [Action] {
    match kind {
        Some(GeoKind::Dot) => PREDICATES_DOT,
        Some(GeoKind::Line) => PREDICATES_LINE,
        Some(GeoKind::Conic) => PREDICATES_CONIC,
        Some(GeoKind::Ddot) => PREDICATES_DDOT,
        Some(GeoKind::Qdot) => PREDICATES_QDOT,
        Some(GeoKind::XLine) => PREDICATES_XLINE,
        Some(GeoKind::DXLine) => PREDICATES_DXLINE,
        Some(GeoKind::Tdot) => PREDICATES_TDOT,
        Some(GeoKind::TLine) => PREDICATES_TLINE,
        Some(GeoKind::Tcir) => PREDICATES_TCIR,
        None | Some(GeoKind::Bool) | Some(GeoKind::Float) => &[],
    }
}

const TABS_CANVAS: &[ActionTab] = &[ActionTab::Construct, ActionTab::Composites];
const TABS_OBJECT_FULL: &[ActionTab] = &[
    ActionTab::Relations,
    ActionTab::Properties,
    ActionTab::Predicates,
];
const TABS_OBJECT_SELF: &[ActionTab] = &[ActionTab::Properties, ActionTab::Predicates];
const TABS_BOOL: &[ActionTab] = &[ActionTab::Logic];
const TABS_REAL: &[ActionTab] = &[ActionTab::Real];

/// 当前上下文可用的一级分类（空表示不显示分类入口）。
pub fn tabs_for(ctx: Option<GeoKind>) -> &'static [ActionTab] {
    match ctx {
        None => TABS_CANVAS,
        Some(GeoKind::Bool) => TABS_BOOL,
        Some(GeoKind::Float) => TABS_REAL,
        Some(GeoKind::TLine) | Some(GeoKind::Tdot) | Some(GeoKind::Tcir) => TABS_OBJECT_SELF,
        Some(_) => TABS_OBJECT_FULL,
    }
}

/// 判断一个操作属于哪个一级分类。
///
/// - 画布：输出复合类型的构造归入「复合对象」，其余（含自由点）归入「构造」；
/// - 对象：Bool 对象的 `b_*` 运算归入「逻辑」；其他对象的 `b_*` 谓词归入「谓词」；
///   几何引用只有当前对象且没有字面量参数的是「属性」，
///   其余（需要其他对象或需要补充数值/画布参数）归入「关联」。
pub fn action_tab(ctx: Option<GeoKind>, action: &Action) -> ActionTab {
    let method = match action.spec {
        ActionSpec::CreatePoint => {
            return if ctx.is_none() {
                ActionTab::Construct
            } else {
                ActionTab::Relations
            };
        }
        ActionSpec::Method { method, .. } => method,
    };
    if method.starts_with("f_") {
        return if ctx == Some(GeoKind::Float) {
            ActionTab::Real
        } else {
            ActionTab::Relations
        };
    }
    if method.starts_with("b_") {
        return if ctx == Some(GeoKind::Bool) {
            ActionTab::Logic
        } else {
            ActionTab::Predicates
        };
    }
    let Some(def) = method_by_name(method).map(|m| m.def()) else {
        return if ctx.is_none() {
            ActionTab::Construct
        } else {
            ActionTab::Relations
        };
    };
    match ctx {
        None => {
            let out = def.outs[0];
            if matches!(
                out,
                GeoKind::Ddot
                    | GeoKind::Qdot
                    | GeoKind::XLine
                    | GeoKind::DXLine
                    | GeoKind::Tdot
                    | GeoKind::TLine
                    | GeoKind::Tcir
            ) {
                ActionTab::Composites
            } else {
                ActionTab::Construct
            }
        }
        Some(_) => {
            let refs = def
                .ins
                .iter()
                .filter(|p| matches!(p, ParamKind::Ref(_)))
                .count();
            let lits = def
                .ins
                .iter()
                .filter(|p| matches!(p, ParamKind::Float))
                .count();
            if refs == 1 && lits == 0 {
                ActionTab::Properties
            } else {
                ActionTab::Relations
            }
        }
    }
}

/// 全部布局（用于上下文查找与校验）。
pub const ALL: &[(Option<GeoKind>, &Layout)] = &[
    (None, &CANVAS),
    (Some(GeoKind::Dot), &POINT),
    (Some(GeoKind::Line), &LINE),
    (Some(GeoKind::Conic), &CONIC),
    (Some(GeoKind::Ddot), &DDOT),
    (Some(GeoKind::Qdot), &QDOT),
    (Some(GeoKind::XLine), &XLINE),
    (Some(GeoKind::DXLine), &DXLINE),
    (Some(GeoKind::Tdot), &TDOT),
    (Some(GeoKind::TLine), &TLINE),
    (Some(GeoKind::Tcir), &TCIR),
    (Some(GeoKind::Bool), &BOOL),
    (Some(GeoKind::Float), &FLOAT),
];

/// 由选中对象类型取布局。
pub fn for_selected(kind: Option<GeoKind>) -> &'static Layout {
    ALL.iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, layout)| *layout)
        .unwrap_or(&CANVAS)
}

/// 由上下文取布局。
pub fn for_ctx(ctx: ActionCtx) -> &'static Layout {
    for_selected(match ctx {
        ActionCtx::Canvas => None,
        ActionCtx::Kind(kind) => Some(kind),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey::method::{ParamKind, method_by_name};
    use std::collections::HashSet;

    #[test]
    fn layouts_are_valid() {
        for (ctx, layout) in ALL {
            for group in layout.groups {
                let mut group_seen: Vec<(&'static str, &'static [u8])> = Vec::new();
                for action in group.actions() {
                    match action.spec {
                        ActionSpec::CreatePoint => {
                            assert!(ctx.is_none(), "点工具只能出现在画布布局");
                        }
                        ActionSpec::Method {
                            method,
                            bind,
                            literal,
                        } => {
                            let def = method_by_name(method)
                                .unwrap_or_else(|| panic!("布局引用了不存在的方法：{method}"))
                                .def();
                            if ctx.is_none() {
                                assert!(bind.is_empty(), "画布操作不能绑定选中对象：{method}");
                            }
                            for &slot in bind {
                                let Some(param) = def.ins.get(slot as usize) else {
                                    panic!("{method} 的 bind 槽 {slot} 越界");
                                };
                                match *param {
                                    ParamKind::Ref(kind) => {
                                        if let Some(ctx_kind) = ctx {
                                            assert_eq!(
                                                kind, *ctx_kind,
                                                "{method} 的 bind 槽 {slot} 类型与上下文不符"
                                            );
                                        }
                                    }
                                    ParamKind::Float => {
                                        assert_eq!(
                                            *ctx,
                                            Some(GeoKind::Float),
                                            "{method} 的实数槽只能绑定实数对象"
                                        );
                                    }
                                }
                            }
                            let lit_slots = def
                                .ins
                                .iter()
                                .enumerate()
                                .filter(|(i, p)| {
                                    **p == ParamKind::Float && !bind.contains(&(*i as u8))
                                })
                                .count();
                            if lit_slots > 0 {
                                assert_ne!(
                                    literal,
                                    LiteralFill::None,
                                    "{method} 有 {lit_slots} 个字面量槽但没有 LiteralFill"
                                );
                            }
                            if let LiteralFill::Number { defaults } = literal {
                                assert_eq!(
                                    defaults.len(),
                                    lit_slots,
                                    "{method} 的数值默认值个数与字面量槽不符"
                                );
                            }
                            if let LiteralFill::OnLine { slot } | LiteralFill::OnCurve { slot } =
                                literal
                            {
                                assert!((slot as usize) < def.ins.len(), "{method} 参数槽越界");
                            }
                            let key = (method, bind);
                            assert!(!group_seen.contains(&key), "分组内重复操作：{method}");
                            group_seen.push(key);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_method_is_reachable() {
        let mut covered: HashSet<&'static str> = HashSet::new();
        for (ctx, layout) in ALL {
            for group in layout.groups {
                for action in group.actions() {
                    if let ActionSpec::Method { method, .. } = action.spec {
                        covered.insert(method);
                    }
                }
            }
            if let Some(kind) = ctx {
                for action in predicate_actions(Some(*kind)) {
                    if let ActionSpec::Method { method, .. } = action.spec {
                        covered.insert(method);
                    }
                }
            }
        }
        for m in crate::monkey::method::METHODS {
            // UI 自由点由 CreatePoint 生成 d_xyz_f_f_f / 复仿射视图 d_cxyz_f_f_f_f_f_f（点击画布自动选自由/参数点）。
            // 以下方法保留在方法表，但按需求隐藏操作栏按钮：
            // - d_xy_f_f：旧仿射自由点保留兼容；
            // - d_xyz_f_f_f / l_abc_f_f_f / c_mat_f_f_f_f_f_f_f_f_f：
            //   齐次点由 CreatePoint 使用但不再单独显示按钮；齐次直线 / 矩阵圆锥曲线按钮已移除；
            // - dd_mid_d_dd / qd_d4_d_d_d_d / x_d3_d_d_d / x_d4_d_d_d_d /
            //   x_join_d_dd：点上下文的「组合」分组按钮已删；
            // - c_parab_tangents_d_d_d_d：抛物线按钮已删；
            // - c_ellip_fp_d_dd / c_hyper_fp_d_dd / c_hyper_ad_d_x：
            //   参数顺序变体，操作栏只显示 canonical 版本。
            if m.name == "d_xy_f_f"
                || m.name == "d_xyz_f_f_f"
                || m.name == "d_cxyz_f_f_f_f_f_f"
                || m.name == "l_abc_f_f_f"
                || m.name == "c_mat_f_f_f_f_f_f_f_f_f"
                || m.name == "dd_mid_d_dd"
                || m.name == "qd_d4_d_d_d_d"
                || m.name == "x_d3_d_d_d"
                || m.name == "x_d4_d_d_d_d"
                || m.name == "x_join_d_dd"
                || m.name == "c_parab_tangents_d_d_d_d"
                || m.name == "c_ellip_fp_d_dd"
                || m.name == "c_hyper_fp_d_dd"
                || m.name == "c_hyper_ad_d_x"
            {
                continue;
            }
            assert!(
                covered.contains(m.name),
                "操作栏漏掉了方法：{}（{}）",
                m.name,
                m.alias_zh
            );
        }
    }

    #[test]
    fn dot_predicate_big_buttons_are_first() {
        let names: Vec<&str> = predicate_actions(Some(GeoKind::Dot))
            .iter()
            .map(Action::method_name)
            .collect();
        assert_eq!(predicate_big_count(Some(GeoKind::Dot)), 3);
        assert_eq!(&names[..3], &["b_col_d_d_d", "b_on_d_l", "b_on_d_c"]);
        for kind in [
            GeoKind::Line,
            GeoKind::Conic,
            GeoKind::Ddot,
            GeoKind::Qdot,
            GeoKind::XLine,
            GeoKind::DXLine,
            GeoKind::Tdot,
            GeoKind::TLine,
            GeoKind::Tcir,
        ] {
            assert_eq!(predicate_big_count(Some(kind)), 0, "{kind:?}");
        }
    }

    #[test]
    fn action_tabs_follow_context_and_parameters() {
        // 画布：普通构造在「构造」，复合输出在「复合对象」。
        for group in CANVAS.groups {
            for action in group.actions() {
                let tab = action_tab(None, action);
                assert!(tabs_for(None).contains(&tab));
                let is_composite_group = group.title == Text::ActGroupComposites;
                assert_eq!(
                    tab == ActionTab::Composites,
                    is_composite_group,
                    "{} 的画布分类不正确",
                    action.method_name()
                );
            }
        }

        // 对象：property 只能是一个几何引用且无字面量；带额外对象或参数的都是关联。
        for (ctx, layout) in ALL {
            let Some(kind) = *ctx else { continue };
            for group in layout.groups {
                for action in group.actions() {
                    let tab = action_tab(Some(kind), action);
                    assert!(tabs_for(Some(kind)).contains(&tab));
                    if let ActionSpec::Method { method, .. } = action.spec {
                        if kind == GeoKind::Bool {
                            assert_eq!(
                                tab,
                                ActionTab::Logic,
                                "{method} 的 Bool 运算应归入逻辑分类"
                            );
                            continue;
                        }
                        if kind == GeoKind::Float {
                            assert_eq!(tab, ActionTab::Real, "{method} 的实数运算应归入实数分类");
                            continue;
                        }
                        let def = method_by_name(method).unwrap().def();
                        let refs = def
                            .ins
                            .iter()
                            .filter(|p| matches!(p, ParamKind::Ref(_)))
                            .count();
                        let lits = def
                            .ins
                            .iter()
                            .filter(|p| matches!(p, ParamKind::Float))
                            .count();
                        assert_eq!(
                            tab == ActionTab::Properties,
                            refs == 1 && lits == 0,
                            "{method} 的属性/关联分类不正确"
                        );
                    }
                }
            }
            // 谓词操作全部归入谓词分类。
            for action in predicate_actions(Some(kind)) {
                assert_eq!(action_tab(Some(kind), action), ActionTab::Predicates);
            }
        }

        // 明确拒绝的“需要额外参数/额外对象”的构造不能落入属性。
        let rejected = [
            (GeoKind::Line, "d_onl_l_f"),
            (GeoKind::Conic, "d_param_c_f"),
            (GeoKind::Dot, "l_polar_d_c"),
        ];
        for (kind, method) in rejected {
            let action = for_selected(Some(kind))
                .groups
                .iter()
                .flat_map(Group::actions)
                .find(|a| a.method_name() == method)
                .unwrap_or_else(|| panic!("缺少 {method}"));
            assert_eq!(
                action_tab(Some(kind), action),
                ActionTab::Relations,
                "{method} 不应归入属性"
            );
        }
        assert_eq!(tabs_for(Some(GeoKind::Bool)), &[ActionTab::Logic]);
        assert_eq!(tabs_for(Some(GeoKind::Float)), &[ActionTab::Real]);
        assert_eq!(tabs_for(None)[0], ActionTab::Construct);
        assert_eq!(tabs_for(Some(GeoKind::Dot))[0], ActionTab::Relations);
        assert_eq!(tabs_for(Some(GeoKind::Conic))[0], ActionTab::Relations);
    }

    #[test]
    fn predicate_actions_are_valid_and_cover_all_predicates() {
        let mut seen: HashSet<&'static str> = HashSet::new();
        for (ctx, _) in ALL {
            let Some(kind) = *ctx else {
                continue;
            };
            let mut local: HashSet<&'static str> = HashSet::new();
            for action in predicate_actions(Some(kind)) {
                let ActionSpec::Method {
                    method,
                    bind,
                    literal,
                } = action.spec
                else {
                    panic!("谓词操作必须是方法");
                };
                assert!(method.starts_with("b_"), "{method} 不是谓词");
                assert_eq!(literal, LiteralFill::None, "{method} 不应有字面量填充");
                let def = method_by_name(method)
                    .unwrap_or_else(|| panic!("谓词方法不存在：{method}"))
                    .def();
                assert_eq!(def.outs, &[GeoKind::Bool]);
                assert_eq!(bind.len(), 1, "{method} 绑定当前对象应恰好一个槽");
                let slot = bind[0] as usize;
                let ParamKind::Ref(need) = def.ins[slot] else {
                    panic!("{method} 绑定槽不是对象引用");
                };
                assert_eq!(need, kind, "{method} 绑定槽类型与上下文不符");
                assert!(local.insert(method), "{method} 在 {kind:?} 上下文重复");
                seen.insert(method);
            }
        }
        let expected: HashSet<&'static str> = crate::monkey::method::METHODS
            .iter()
            .filter(|m| {
                m.name.starts_with("b_")
                    && !m
                        .ins
                        .iter()
                        .any(|p| matches!(p, ParamKind::Ref(GeoKind::Bool)))
            })
            .map(|m| m.name)
            .collect();
        assert_eq!(seen, expected, "谓词操作按钮应覆盖全部几何谓词方法");
    }

    #[test]
    fn bool_logic_actions_cover_all_bool_operations() {
        let mut seen: HashSet<&'static str> = HashSet::new();
        for action in BOOL.groups.iter().flat_map(Group::actions) {
            let ActionSpec::Method { method, bind, .. } = action.spec else {
                panic!("Bool 运算操作必须是方法");
            };
            assert_eq!(action_tab(Some(GeoKind::Bool), action), ActionTab::Logic);
            let def = method_by_name(method).unwrap().def();
            assert_eq!(def.outs, &[GeoKind::Bool]);
            assert_eq!(bind, &[0], "{method} 应绑定当前布尔到槽 0");
            assert!(matches!(def.ins[0], ParamKind::Ref(GeoKind::Bool)));
            assert!(seen.insert(method), "{method} 重复");
        }
        let expected: HashSet<&'static str> = crate::monkey::method::METHODS
            .iter()
            .filter(|m| {
                m.name.starts_with("b_")
                    && m.ins
                        .iter()
                        .any(|p| matches!(p, ParamKind::Ref(GeoKind::Bool)))
            })
            .map(|m| m.name)
            .collect();
        assert_eq!(seen, expected, "操作栏应覆盖全部布尔运算方法");
    }

    #[test]
    fn canvas_icons_are_unique() {
        let mut seen: Vec<(ActIcon, &'static str)> = Vec::new();
        for group in CANVAS.groups {
            for action in group.actions() {
                let name = match action.spec {
                    ActionSpec::CreatePoint => "CreatePoint",
                    ActionSpec::Method { method, .. } => method,
                };
                assert_ne!(
                    action.icon,
                    ActIcon::Generic,
                    "画布操作缺少专用图标：{name}"
                );
                if let Some((_, first)) = seen.iter().find(|(icon, _)| *icon == action.icon) {
                    panic!(
                        "画布操作图标重复：{name} 与 {first} 都用了 {:?}",
                        action.icon
                    );
                }
                seen.push((action.icon, name));
            }
        }
    }

    #[test]
    fn every_kind_has_layout() {
        for kind in [
            GeoKind::Dot,
            GeoKind::Line,
            GeoKind::Conic,
            GeoKind::Ddot,
            GeoKind::Qdot,
            GeoKind::XLine,
            GeoKind::DXLine,
            GeoKind::Tdot,
            GeoKind::TLine,
            GeoKind::Tcir,
            GeoKind::Bool,
            GeoKind::Float,
        ] {
            let _ = for_selected(Some(kind));
        }
        let _ = for_selected(None);
    }
}
