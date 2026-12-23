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
use super::{Action, ActionCtx, ActionSpec, Cell, Group, Layout, LiteralFill};
use crate::i18n::Text;
use crate::monkey::GeoKind;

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
                    small(num("c_circle_cr_d_f", &[], &[1.0]), ActIcon::CircleCenterRadius),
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
                big(m("c_conic_cde_d_d_d", &[]), ActIcon::EllipseCenterConjugate),
                big(m("c_conic_cdh_d_d_d", &[]), ActIcon::HyperbolaCenterConjugate),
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
                        m("c_conic_4pt_tangent_d_d_d_d_d", &[]),
                        ActIcon::ConicFourPointsTangent,
                    ),
                    small(
                        m("c_conic_4l_contact_l_l_l_l_d", &[]),
                        ActIcon::ConicFourLinesContact,
                    ),
                ]),
                Cell::Stack2([
                    small(
                        m("c_conic_3pt_2tangent_d_d_d_d_d", &[]),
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
            title: Text::ActGroupCircle,
            cells: &[
                big(m("c_circle_cp_d_d", &[0]), ActIcon::CircleCenterPoint),
                big(m("c_circle_3d_d_d_d", &[0]), ActIcon::CircleThreePoints),
                big(num("c_circle_cr_d_f", &[0], &[1.0]), ActIcon::CircleCenterRadius),
            ],
        },
        Group {
            title: Text::ActGroupComposite,
            cells: &[
                big(m("dd_pair_d_d", &[0]), ActIcon::PointPair1),
                big(m("dd_mid_d_dd", &[0]), ActIcon::Midpoint),
                big(m("qd_d4_d_d_d_d", &[0]), ActIcon::QuDotFromPairs),
                big(m("td_d_d_d", &[0]), ActIcon::TriDot),
                big(m("x_d3_d_d_d", &[0]), ActIcon::CrossLinePair),
                Cell::Stack2([
                    small(m("x_d4_d_d_d_d", &[0]), ActIcon::CrossLinePair),
                    small(m("x_join_d_dd", &[0]), ActIcon::CrossLinePair),
                ]),
            ],
        },
        Group {
            title: Text::ActGroupTransform,
            cells: &[
                Cell::Stack2([
                    small(m("l_polar_d_c", &[0]), ActIcon::Polar),
                    small(m("d_invert_d_c", &[0]), ActIcon::Invert),
                ]),
                Cell::Stack2([
                    small(m("x_tangent_d_c", &[0]), ActIcon::Tangent),
                    small(m("d_conj_d", &[0]), ActIcon::Conjugate),
                ]),
                Cell::Stack2([
                    small(m("d_symm_d_d", &[0]), ActIcon::Reflect),
                    small(m("d_symm_d_l", &[0]), ActIcon::Reflect),
                ]),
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

/// 布尔结果是谓词输出，不参与几何构造：没有可用操作。
pub static BOOL: Layout = Layout { groups: &[] };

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
                                let ParamKind::Ref(kind) = *param else {
                                    panic!("{method} 的 bind 槽 {slot} 不是引用");
                                };
                                if let Some(ctx_kind) = ctx {
                                    assert_eq!(
                                        kind, *ctx_kind,
                                        "{method} 的 bind 槽 {slot} 类型与上下文不符"
                                    );
                                }
                            }
                            let lit_slots = def
                                .ins
                                .iter()
                                .enumerate()
                                .filter(|(i, p)| {
                                    **p == ParamKind::Lit && !bind.contains(&(*i as u8))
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
        for (_, layout) in ALL {
            for group in layout.groups {
                for action in group.actions() {
                    if let ActionSpec::Method { method, .. } = action.spec {
                        covered.insert(method);
                    }
                }
            }
        }
        for m in crate::monkey::method::METHODS {
            // 自由点由 CreatePoint 覆盖（点击画布自动选自由/参数点）。
            // 以下方法保留在方法表，但按需求隐藏操作栏按钮：
            // - c_parab_tangents_d_d_d_d：抛物线按钮已删；
            // - c_ellip_fp_d_dd / c_hyper_fp_d_dd / c_hyper_ad_d_x：
            //   参数顺序变体，操作栏只显示 canonical 版本。
            // - 谓词方法 b_*：通过 DSL 使用，不占画布操作栏按钮。
            if m.name == "d_xy_f_f"
                || m.name == "c_parab_tangents_d_d_d_d"
                || m.name == "c_ellip_fp_d_dd"
                || m.name == "c_hyper_fp_d_dd"
                || m.name == "c_hyper_ad_d_x"
                || m.name.starts_with("b_")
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
        ] {
            let _ = for_selected(Some(kind));
        }
        let _ = for_selected(None);
    }
}
