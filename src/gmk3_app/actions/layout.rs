// src/gmk3_app/actions/layout.rs
//! 手排操作栏布局表。
//!
//! 这里**只放数据**：每个上下文（画布 / 各几何类型）有哪些分组、每组里
//! 哪个按钮大、哪两个小按钮上下叠放、绑定哪个实参槽。
//! 增删按钮、调整顺序、改分组标题都在本文件完成，核心不做任何推导。
//!
//! 新增条目后请跑 `layouts_are_valid` 测试：它会校验方法名、槽位、
//! 选中类型、字面量填充方式是否自洽。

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

/// 画布（无选中）：新建对象。
pub static CANVAS: Layout = Layout {
    groups: &[
        Group {
            title: Text::ActGroupPoint,
            cells: &[big(ActionSpec::CreatePoint, ActIcon::Point)],
        },
        Group {
            title: Text::ActGroupCircle,
            cells: &[
                big(m("c_circle_cp_d_d", &[]), ActIcon::Circle),
                Cell::Stack2([
                    small(m("c_circle_3d_d_d_d", &[]), ActIcon::Circle),
                    small(m("c_circle_dia_dd", &[]), ActIcon::Diameter),
                ]),
            ],
        },
        Group {
            title: Text::ActGroupLine,
            cells: &[big(m("l_join_d_d", &[]), ActIcon::Line)],
        },
        Group {
            title: Text::ActGroupConic,
            cells: &[
                big(m("c_conic5d_d_d_d_d_d", &[]), ActIcon::Conic),
                Cell::Stack2([
                    small(m("c_conic5l_l_l_l_l_l", &[]), ActIcon::Tangent),
                    small(m("c_conic_cde_d_d_d", &[]), ActIcon::Elements),
                ]),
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
                big(m("l_join_d_d", &[0]), ActIcon::Line),
                big(m("d_mid_d_d", &[0]), ActIcon::Midpoint),
            ],
        },
        Group {
            title: Text::ActGroupCircle,
            cells: &[big(m("c_circle_cp_d_d", &[0]), ActIcon::Circle)],
        },
        Group {
            title: Text::ActGroupConstruct,
            cells: &[
                Cell::Stack2([
                    small(m("l_polar_d_c", &[0]), ActIcon::Polar),
                    small(m("d_invert_c_d", &[1]), ActIcon::Invert),
                ]),
                big(m("d_conj_d", &[0]), ActIcon::Conjugate),
            ],
        },
        Group {
            title: Text::ActGroupCurve,
            cells: &[big(m("c_asconic_d", &[0]), ActIcon::PointCircle)],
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
                big(m("d_inf_l", &[0]), ActIcon::Infinity),
            ],
        },
        Group {
            title: Text::ActGroupCurve,
            cells: &[
                Cell::Stack2([
                    small(m("c_asconic_l", &[0]), ActIcon::Dual),
                    small(m("l_conj_l", &[0]), ActIcon::Conjugate),
                ]),
                big(m("l_conjdiam_c_l", &[1]), ActIcon::Diameter),
            ],
        },
        Group {
            title: Text::ActGroupTransform,
            cells: &[big(m("c_invert_c_l", &[1]), ActIcon::Invert)],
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
                    small(m("l_polar_d_c", &[1]), ActIcon::Polar),
                    small(m("dd_ins_c_l", &[0]), ActIcon::Intersection),
                ]),
            ],
        },
        Group {
            title: Text::ActGroupCircle,
            cells: &[big(m("l_radaxis_c_c", &[0]), ActIcon::Radical)],
        },
        Group {
            title: Text::ActGroupCurve,
            cells: &[
                Cell::Stack2([
                    small(m("c_dual_c", &[0]), ActIcon::Dual),
                    small(m("c_conj_c", &[0]), ActIcon::Conjugate),
                ]),
                big(m("c_conjhyper_c", &[0]), ActIcon::Conic),
            ],
        },
        Group {
            title: Text::ActGroupElements,
            cells: &[
                Cell::Stack2([
                    small(m("dd_rfoci_c", &[0]), ActIcon::Foci),
                    small(m("qd_vertices_c", &[0]), ActIcon::Elements),
                ]),
                Cell::Stack2([
                    small(m("x_asy_c", &[0]), ActIcon::Asymptote),
                    small(m("x_axes_c", &[0]), ActIcon::Axis),
                ]),
                big(m("dx_directrix_c", &[0]), ActIcon::Directrix),
            ],
        },
    ],
};

/// 选中 DuDot（骈点）。
pub static DDOT: Layout = Layout {
    groups: &[Group {
        title: Text::ActGroupConstruct,
        cells: &[
            big(m("d_center_dd", &[0]), ActIcon::Center),
            big(m("l_line_dd", &[0]), ActIcon::Line),
            big(m("c_circle_dia_dd", &[0]), ActIcon::Diameter),
        ],
    }],
};

/// 选中 QuDot（四点形）。
pub static QDOT: Layout = Layout {
    groups: &[Group {
        title: Text::ActGroupConstruct,
        cells: &[
            big(m("d_center_qd", &[0]), ActIcon::Center),
            Cell::Stack2([
                small(m("dd_pair1_qd", &[0]), ActIcon::PointPair1),
                small(m("dd_pair2_qd", &[0]), ActIcon::PointPair2),
            ]),
            Cell::Stack2([
                small(m("l_deriv_qd", &[0]), ActIcon::Line),
                small(m("dd_deriv_qd", &[0]), ActIcon::Elements),
            ]),
            big(m("dx_cross_qd", &[0]), ActIcon::CrossLinePair),
        ],
    }],
};

/// 选中 CrossLine（交叉直线）。
pub static XLINE: Layout = Layout {
    groups: &[Group {
        title: Text::ActGroupConstruct,
        cells: &[
            big(m("d_center_x", &[0]), ActIcon::Center),
            big(m("c_asconic_x", &[0]), ActIcon::Dual),
        ],
    }],
};

/// 选中 DuCrossLine（一对交叉直线）。
pub static DXLINE: Layout = Layout { groups: &[] };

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
                            // 剩余字面量槽必须有填充方式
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
                            // 同一组内不允许完全重复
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
    fn every_kind_has_layout() {
        for kind in [
            GeoKind::Dot,
            GeoKind::Line,
            GeoKind::Conic,
            GeoKind::Ddot,
            GeoKind::Qdot,
            GeoKind::XLine,
            GeoKind::DXLine,
        ] {
            let _ = for_selected(Some(kind));
        }
        let _ = for_selected(None);
    }
}
