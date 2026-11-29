// src/monkey/solve.rs
//! 解算与绘制：`Monkey::solve` 单遍执行程序并把结果缓存在 `Monkey` 身上；
//! `Monkey::draw_into` 把几何数据与样式交给绘图器；`Monkey::collect_labels`
//! 生成对象名标签（本轮仅点）。
//!
//! # 无错误约定
//!
//! 几何构造在射影意义下是全函数：任何构造都产出有定义的几何对象
//! （可能重合、退化或为零对象）。解算不产生错误状态——零对象
//! （重合直线交点、重合点连线等）只是不绘制，下游构造照常进行。

use crate::canvas::labels::{CanvasLabel, LabelAnchor, LabelKind};
use crate::canvas::plotter::Plotter;
use crate::canvas::styles::{ConicStyle, DdotStyle, DotShape, DotStyle, LineShape, LineStyle};
use crate::monkey::method::ArgValue;
use crate::monkey::theme::{DOT_BASE_RADIUS_PX, LINE_BASE_WIDTH_PX, Shape, StyleSpec};
use crate::monkey::{Arg, CONSTANTS, FIRST_USER_ID, GeoObject, Monkey};

/// 单条语句的解算结果（`Monkey::solve` 后缓存，按下标与语句一一对应）。
///
/// 无错误分支：`object` 总是存在；零对象表示退化构造（不绘制，但可继续参与下游）。
#[derive(Clone, Debug)]
pub struct Solved {
    pub object: GeoObject,
}

/// 单遍解算：按构造顺序执行全部语句，写入 `monkey.solved`。
///
/// 解析器保证实参只引用先前语句（无前向引用），因此单遍执行即收敛。
pub(crate) fn solve(monkey: &mut Monkey) {
    let stmts = monkey.stmts();
    let mut results: Vec<Solved> = Vec::with_capacity(stmts.len());

    for stmt in stmts.iter() {
        let def = stmt.method.def();

        // 解析实参：常量 / 先前语句的解算结果（总是存在）
        let mut arg_values: Vec<ArgValue<'_>> = Vec::with_capacity(stmt.args.len());
        for arg in &stmt.args {
            match arg {
                Arg::Lit(x) => arg_values.push(ArgValue::Lit(*x)),
                Arg::Id(id) => {
                    let obj: &GeoObject = if (id.0 as usize) < CONSTANTS.len() {
                        &CONSTANTS[id.0 as usize].1
                    } else {
                        &results[(id.0 - FIRST_USER_ID) as usize].object
                    };
                    arg_values.push(ArgValue::Ref(obj));
                }
            }
        }

        // 执行方法：全函数，无错误分支；取本语句对应的第 out_index 个输出
        let objects = (def.eval)(&arg_values);
        results.push(Solved {
            object: objects[stmt.out_index as usize],
        });
    }

    monkey.solved = results;
}

// ---------------------------------------------------------------------------
// 桥接绘制层：StyleSpec → canvas 样式
// ---------------------------------------------------------------------------

/// DSL 点形状 → 画布点形状。
fn dot_shape(s: Shape) -> DotShape {
    match s {
        Shape::Solid => DotShape::Solid,
        Shape::Hollow => DotShape::Hollow,
        Shape::Dashed => DotShape::Cross,
        Shape::Dotted => DotShape::Dotted,
    }
}

/// DSL 线形状 → 画布线形状（本轮仅 `Solid` 参与渲染）。
fn line_shape(s: Shape) -> LineShape {
    match s {
        Shape::Solid => LineShape::Solid,
        Shape::Dashed => LineShape::Dashed,
        Shape::Dotted => LineShape::Dotted,
        Shape::Hollow => LineShape::Hollow,
    }
}

/// 点类样式。
fn dot_style(s: &StyleSpec, dark: bool, label: String, selected: bool) -> DotStyle {
    DotStyle {
        color: s.color.resolve(dark),
        radius_px: DOT_BASE_RADIUS_PX * s.width,
        shape: dot_shape(s.shape),
        label,
        label_visible: s.label_visible,
        selected,
        visible: s.visible,
    }
}

/// 骈点样式（本轮骈点绘制不变：仍为实心圆，形状/选中暂不生效）。
fn ddot_style(s: &StyleSpec, dark: bool, label: String, selected: bool) -> DdotStyle {
    DdotStyle {
        color: s.color.resolve(dark),
        radius_px: DOT_BASE_RADIUS_PX * s.width,
        shape: DotShape::Solid,
        label,
        label_visible: s.label_visible,
        selected,
        visible: s.visible,
    }
}

/// 直线样式（dashed/dotted/hollow 渲染下一轮落地，数据先行）。
fn line_style(s: &StyleSpec, dark: bool, label: String, selected: bool) -> LineStyle {
    LineStyle {
        color: s.color.resolve(dark),
        width_px: LINE_BASE_WIDTH_PX * s.width,
        shape: line_shape(s.shape),
        label,
        label_visible: s.label_visible,
        selected,
        visible: s.visible,
    }
}

/// 圆锥曲线样式（同直线）。
fn conic_style(s: &StyleSpec, dark: bool, label: String, selected: bool) -> ConicStyle {
    ConicStyle {
        color: s.color.resolve(dark),
        width_px: LINE_BASE_WIDTH_PX * s.width,
        shape: line_shape(s.shape),
        label,
        label_visible: s.label_visible,
        selected,
        visible: s.visible,
    }
}

/// 选中光晕（GeoGebra 风格）：同色、更宽、更淡，垫在对象本身下层。
const SELECTED_HALO_WIDTH_MULT: f32 = 2.5;
const SELECTED_HALO_ALPHA: f32 = 0.30;

/// 把解算结果交给 `Plotter`（零对象与不可见对象不绘制；不清空缓冲）。
///
/// 复合类型按组成它们的图元绘制：交叉直线 = 2 条直线、
/// 一对交叉直线 = 4 条直线、四点形 = 4 个点；
/// 复合类型的**标签与选中效果暂不绘制**（样式传 `selected = false`）。
/// 直线 / 圆锥曲线选中时先提交一层光晕（宽 ×2.5、透明度 ×0.3），
/// 再提交对象本身——同缓冲按提交顺序绘制，光晕自然位于下层。
pub(crate) fn draw_into(monkey: &Monkey, plotter: &mut Plotter, dark: bool) {
    if monkey.solved.len() != monkey.stmts().len() {
        // 尚未 solve（或缓存失效）：不提交
        return;
    }
    for (i, stmt) in monkey.stmts().iter().enumerate() {
        let object = &monkey.solved[i].object;
        if object.is_zero() {
            continue; // 退化构造：不绘制
        }
        if !stmt.style.visible {
            continue;
        }
        let label = stmt.name.clone();
        let selected = stmt.selected;
        let style = &stmt.style;
        match object {
            GeoObject::Dot(d) => {
                plotter.draw_dot_with(*d, dot_style(style, dark, label, selected));
            }
            GeoObject::Ddot(dd) => {
                plotter.draw_d_dot_with(*dd, ddot_style(style, dark, label, selected));
            }
            GeoObject::Line(l) => {
                if selected {
                    let mut halo = line_style(style, dark, label.clone(), false);
                    halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                    halo.color[3] *= SELECTED_HALO_ALPHA;
                    plotter.draw_line_with(*l, halo);
                }
                plotter.draw_line_with(*l, line_style(style, dark, label, selected));
            }
            GeoObject::Conic(c) => {
                if selected {
                    let mut halo = conic_style(style, dark, label.clone(), false);
                    halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                    halo.color[3] *= SELECTED_HALO_ALPHA;
                    plotter.draw_conic_with(*c, halo);
                }
                plotter.draw_conic_with(*c, conic_style(style, dark, label, selected));
            }
            GeoObject::XLine(xl) => {
                // 交叉直线 = 两条直线（标签/选中暂不绘制）
                let ls = line_style(style, dark, label, false);
                plotter.draw_line_with(xl.lm(), ls.clone());
                plotter.draw_line_with(xl.ln(), ls);
            }
            GeoObject::DXLine(dxl) => {
                // 一对交叉直线 = 四条直线（标签/选中暂不绘制）
                let ls = line_style(style, dark, label, false);
                plotter.draw_line_with(dxl.xlm().lm(), ls.clone());
                plotter.draw_line_with(dxl.xlm().ln(), ls.clone());
                plotter.draw_line_with(dxl.xln().lm(), ls.clone());
                plotter.draw_line_with(dxl.xln().ln(), ls);
            }
            GeoObject::Qdot(q) => {
                // 四点形 = 四个点（标签/选中暂不绘制）
                let ds = dot_style(style, dark, label, false);
                let d1 = q.ddot_1();
                let d2 = q.ddot_2();
                for p in [d1.p(), d1.q(), d2.p(), d2.q()] {
                    plotter.draw_dot_with(p, ds.clone());
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 对象名标签（本轮仅点）：参考坐标轴数字标签的 CanvasLabel 管线
// ---------------------------------------------------------------------------

/// 对象名标签的屏幕偏移（pt）：右上方向。
const LABEL_OFFSET_PT: [f32; 2] = [9.0, -9.0];
const LABEL_FONT_SIZE_PT: f32 = 12.0;

/// 生成对象名标签。仅处理点：位置取点的 NDC，右上偏移，锚点左下；
/// 无穷远点 / 画布外 / 不可见 / 标签关闭 / 零对象的对象跳过；**不在灭线处渐隐**。
pub(crate) fn collect_labels(
    monkey: &Monkey,
    plotter: &Plotter,
    viewport_px: [f32; 2],
    dark: bool,
    out: &mut Vec<CanvasLabel>,
) {
    if monkey.solved.len() != monkey.stmts().len() {
        return;
    }
    if viewport_px[0] <= 0.0 || viewport_px[1] <= 0.0 {
        return;
    }
    let aspect = f64::from(viewport_px[0]) / f64::from(viewport_px[1]);
    let (h, _) = plotter.camera().ndc_transforms(aspect);

    for (i, stmt) in monkey.stmts().iter().enumerate() {
        let object = &monkey.solved[i].object;
        if object.is_zero() || !stmt.style.visible || !stmt.style.label_visible {
            continue;
        }
        let GeoObject::Dot(dot) = object else {
            continue; // 本轮仅点的名字标签
        };
        let p = h.mul_vec(dot.to_3f64());
        if p[2].abs() <= 1e-12 {
            continue; // 无穷远点
        }
        let x = p[0] / p[2];
        let y = p[1] / p[2];
        if !x.is_finite() || !y.is_finite() || x.abs() > 1.05 || y.abs() > 1.05 {
            continue;
        }
        out.push(CanvasLabel {
            pos_ndc: [x as f32, y as f32],
            offset_pt: LABEL_OFFSET_PT,
            anchor: LabelAnchor::BottomLeft,
            text: stmt.name.clone(),
            color: stmt.style.color.resolve(dark),
            alpha: 1.0, // 不做灭线渐隐
            font_size_pt: LABEL_FONT_SIZE_PT,
            kind: LabelKind::ObjectName,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey::ObjectId;
    use crate::pakoo_forest::geo::Dot;

    fn sample() -> Monkey {
        let mut monkey =
            Monkey::from_dsl(include_str!("../../examples/sample.gmk3")).expect("样例应解析成功");
        monkey.solve();
        monkey
    }

    #[test]
    fn sample_all_defined() {
        let monkey = sample();
        assert_eq!(monkey.solved.len(), 19);
        // 解算全函数：每个语句都有解算结果，且类型与注册表输出一致
        for (i, stmt) in monkey.stmts().iter().enumerate() {
            assert_eq!(
                monkey.solved[i].object.kind(),
                stmt.method.def().outs[stmt.out_index as usize],
                "语句 {i} 输出类型"
            );
        }
    }

    #[test]
    fn sample_geometry_matches_kernel() {
        let monkey = sample();
        let get = |i: usize| monkey.value_of(ObjectId(5 + i as u64)).expect("对象存在");

        let p1 = Dot::from_affine_f64(5.0, 4.0);
        let p2 = Dot::from_affine_f64(2.2, 3.3);
        let p3 = Dot::from_affine_f64(5.0, 2.0);
        let c0 = crate::pakoo_forest::geo::Conic::conic_from_center_conjugate_ellipse(p1, p2, p3);
        let f = Dot::from_affine_f64(8.1, 1.5).join(Dot::from_affine_f64(7.5, 2.5));
        let dp1 = c0.intersect_line(&f);

        match get(3) {
            GeoObject::Conic(got) => assert!(got.approx_eq(&c0, 1e-12)),
            o => panic!("语句 3 应为圆锥曲线，得到 {o:?}"),
        }
        match get(7) {
            GeoObject::Line(got) => assert!(got.approx_eq(&f, 1e-12)),
            o => panic!("语句 7 应为直线，得到 {o:?}"),
        }
        match get(9) {
            GeoObject::Ddot(got) => assert!(got.approx_eq(&dp1, 1e-12)),
            o => panic!("语句 9 应为骈点，得到 {o:?}"),
        }
        // 多输出：s1/s2 = dp1 的两个点
        match get(17) {
            GeoObject::Dot(got) => assert!(got.approx_eq(&dp1.p(), 1e-12)),
            o => panic!("语句 17 应为点，得到 {o:?}"),
        }
        match get(18) {
            GeoObject::Dot(got) => assert!(got.approx_eq(&dp1.q(), 1e-12)),
            o => panic!("语句 18 应为点，得到 {o:?}"),
        }
    }

    #[test]
    fn queries_by_id_and_name() {
        let monkey = sample();
        let id = monkey.id_of("F").expect("F 存在");
        assert_eq!(id, ObjectId(9));
        assert_eq!(monkey.name_of(id), "F");
        assert!(!monkey.value_of(id).unwrap().is_zero());
        let style = monkey.style_of(monkey.id_of("p1").unwrap()).expect("样式存在");
        assert_eq!(style.width, 1.0);
        assert_eq!(style.draggable, Some(true));
        let xa = monkey.id_of("XA").expect("常量存在");
        assert!(matches!(monkey.value_of(xa), Some(GeoObject::Line(_))));
        assert!(monkey.stmt_of(xa).is_none());
        assert!(monkey.style_of(xa).is_none());
    }

    #[test]
    fn degenerate_join_of_coincident_points() {
        let mut monkey =
            Monkey::from_dsl("a: d_xy_f_f 0 0\nb: d_xy_f_f 0 0\nl: l_join_d_d a b\n").expect("解析成功");
        monkey.solve();
        assert!(!monkey.solved[0].object.is_zero());
        assert!(monkey.solved[2].object.is_zero(), "重合点连线为零直线");
    }

    #[test]
    fn degenerate_meet_of_coincident_lines() {
        let mut monkey = Monkey::from_dsl(
            "a: d_xy_f_f 0 0\nb: d_xy_f_f 1 1\nl1: l_join_d_d a b\nl2: l_join_d_d a b\nx: d_meet_l_l l1 l2\n",
        )
        .expect("解析成功");
        monkey.solve();
        assert!(monkey.solved[4].object.is_zero(), "重合直线交点为零点");
    }

    #[test]
    fn tangent_is_total_and_returns_line_pair() {
        // 圆心处的切线对：仍有射影意义（一对共轭虚直线），无错误分支
        let mut monkey = Monkey::from_dsl(
            "o: d_xy_f_f 0 0\np: d_xy_f_f 3 0\nc: c_circle_cp_d_d o p\nt: x_tangent_d_c o c\n",
        )
        .expect("解析成功");
        monkey.solve();
        assert_eq!(monkey.solved.len(), 4);
        assert!(
            matches!(monkey.value_of(ObjectId(8)).unwrap(), GeoObject::XLine(_)),
            "切线对是交叉直线"
        );
        // 上游零对象不阻断下游：链式构造依旧全函数
        let mut chain = Monkey::from_dsl(
            "a: d_xy_f_f 1 1\nl1: l_join_d_d a a\nl2: l_join_d_d a a\nx: d_meet_l_l l1 l2\np: d_xy_f_f 2 2\n",
        )
        .expect("解析成功");
        chain.solve();
        assert_eq!(chain.solved.len(), 5);
        assert!(chain.solved[2].object.is_zero(), "零直线照常参与下游");
    }

    #[test]
    fn degenerate_objects_not_drawn() {
        let mut monkey = Monkey::from_dsl("a: d_xy_f_f 0 0\nb: d_xy_f_f 0 0\nl: l_join_d_d a b\nc: d_xy_f_f 1 2\n")
            .expect("解析成功");
        monkey.solve();
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false);
        assert_eq!(plotter.lines().0.len(), 0);
        assert_eq!(plotter.dots().0.len(), 3);
    }

    #[test]
    fn drawing_sample_submits_all_objects() {
        let monkey = sample();
        let mut exp_dots = 0;
        let mut exp_ddots = 0;
        let mut exp_lines = 0;
        let mut exp_conics = 0;
        for (i, stmt) in monkey.stmts().iter().enumerate() {
            let o = &monkey.solved[i].object;
            if o.is_zero() || !stmt.style.visible {
                continue;
            }
            match o {
                GeoObject::Dot(_) => exp_dots += 1,
                GeoObject::Ddot(_) => exp_ddots += 1,
                GeoObject::Line(_) => exp_lines += 1,
                GeoObject::Conic(_) => exp_conics += 1,
                GeoObject::XLine(_) => exp_lines += 2,
                GeoObject::DXLine(_) => exp_lines += 4,
                GeoObject::Qdot(_) => exp_dots += 4,
            }
        }
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false);
        assert_eq!(plotter.dots().0.len(), exp_dots);
        assert_eq!(plotter.d_dots().0.len(), exp_ddots);
        assert_eq!(plotter.lines().0.len(), exp_lines);
        assert_eq!(plotter.conics().0.len(), exp_conics);
        assert!(exp_lines >= 7, "样例覆盖直线与复合类型");
        assert!(exp_ddots >= 2, "样例覆盖骈点");
    }

    #[test]
    fn hidden_objects_not_drawn() {
        let mut monkey =
            Monkey::from_dsl("a: d_xy_f_f 1 2 # hidden\nb: d_xy_f_f 3 4\n").expect("解析成功");
        monkey.solve();
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false);
        assert_eq!(plotter.dots().0.len(), 1);
    }

    #[test]
    fn dot_labels_collected_for_visible_dots_only() {
        let mut monkey = Monkey::from_dsl(
            "a: d_xy_f_f 1 1\nb: d_xy_f_f 3 4 # label_hidden\nc: d_xy_f_f 0 0 # hidden\n",
        )
        .expect("解析成功");
        monkey.solve();
        let plotter = Plotter::new();
        let mut labels = Vec::new();
        monkey.collect_labels(&plotter, [800.0, 600.0], false, &mut labels);
        assert_eq!(labels.len(), 1);
        assert_eq!(labels[0].text, "a");
        assert_eq!(labels[0].kind, LabelKind::ObjectName);
        assert_eq!(labels[0].alpha, 1.0);
        assert_eq!(labels[0].offset_pt, LABEL_OFFSET_PT);
    }

    #[test]
    fn selected_stored_on_stmt_not_in_dsl() {
        let mut monkey = Monkey::from_dsl("a: d_xy_f_f 1 1\n").expect("解析成功");
        assert!(!monkey.stmts()[0].selected, "导入后选中态应复位");
        monkey.select(monkey.id_of("a").unwrap());
        assert!(monkey.stmts()[0].selected);
        assert_eq!(monkey.selected_id(), Some(ObjectId(5)));
        let text = monkey.export_dsl();
        assert!(!text.contains("selected"), "selected 不进 DSL：{text}");
        let again = Monkey::from_dsl(&text).expect("往返解析成功");
        assert!(!again.stmts()[0].selected);
    }

    #[test]
    fn selected_line_draws_halo_first() {
        let mut monkey =
            Monkey::from_dsl("a: d_xy_f_f 1 1\nb: d_xy_f_f 2 3\nl: l_join_d_d a b\n").expect("解析成功");
        monkey.solve();
        monkey.select(monkey.id_of("l").unwrap());
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false);
        let (lines, styles) = plotter.lines();
        assert_eq!(lines.len(), 2, "选中直线应先画光晕再画本体");
        assert!(styles[0].width_px > styles[1].width_px);
        assert_eq!(styles[0].width_px / styles[1].width_px, 2.5);
        assert!(styles[0].color[3] < styles[1].color[3]);
        assert_eq!(styles[0].color[3], styles[1].color[3] * 0.30);
        assert_eq!(styles[0].color[0..3], styles[1].color[0..3], "光晕同色");
    }

    #[test]
    fn selected_conic_draws_halo_first() {
        let mut monkey =
            Monkey::from_dsl("a: d_xy_f_f 0 0\nb: d_xy_f_f 2 0\nc: c_circle_cp_d_d a b\n").expect("解析成功");
        monkey.solve();
        monkey.select(monkey.id_of("c").unwrap());
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false);
        let (conics, styles) = plotter.conics();
        assert_eq!(conics.len(), 2);
        assert!(styles[0].width_px > styles[1].width_px);
        assert!(styles[0].color[3] < styles[1].color[3]);
    }

    #[test]
    fn unselected_line_draws_once() {
        let mut monkey =
            Monkey::from_dsl("a: d_xy_f_f 1 1\nb: d_xy_f_f 2 3\nl: l_join_d_d a b\n").expect("解析成功");
        monkey.solve();
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false);
        assert_eq!(plotter.lines().0.len(), 1);
    }

    #[test]
    fn compound_types_draw_as_primitives() {
        // 交叉直线 → 2 条直线
        let mut monkey = Monkey::from_dsl(
            "o: d_xy_f_f 0 0\np: d_xy_f_f 3 0\nc: c_circle_cp_d_d o p\ne: d_xy_f_f 5 5\nt: x_tangent_d_c e c\n",
        )
        .expect("解析成功");
        monkey.solve();
        assert!(
            matches!(monkey.value_of(ObjectId(9)).unwrap(), GeoObject::XLine(_)),
            "切线对是交叉直线"
        );
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false);
        assert_eq!(plotter.lines().0.len(), 2, "交叉直线绘制为两条直线");

        // 四点形 → 4 个点
        let mut monkey2 =
            Monkey::from_dsl("o: d_xy_f_f 0 0\np: d_xy_f_f 3 0\nc: c_circle_cp_d_d o p\nq: qd_foci_c c\n")
                .expect("解析成功");
        monkey2.solve();
        assert!(
            matches!(monkey2.value_of(ObjectId(8)).unwrap(), GeoObject::Qdot(_)),
            "焦点是四点形"
        );
        let mut plotter2 = Plotter::new();
        monkey2.draw(&mut plotter2, false);
        assert_eq!(plotter2.dots().0.len(), 2 + 4, "o、p 两点 + 四点形四点");

        // 一对交叉直线 → 4 条直线
        let mut monkey3 = Monkey::from_dsl(
            "o: d_xy_f_f 0 0\np: d_xy_f_f 3 0\nq: d_xy_f_f 0 1\nc: c_conic_cde_d_d_d o p q\ndx: dx_directrix_c c\n",
        )
        .expect("解析成功");
        monkey3.solve();
        assert!(
            matches!(monkey3.value_of(ObjectId(9)).unwrap(), GeoObject::DXLine(_)),
            "准线是一对交叉直线"
        );
        let mut plotter3 = Plotter::new();
        monkey3.draw(&mut plotter3, false);
        assert_eq!(plotter3.lines().0.len(), 4, "一对交叉直线绘制为四条直线");
    }

    #[test]
    fn selected_compound_has_no_halo() {
        let mut monkey = Monkey::from_dsl(
            "o: d_xy_f_f 0 0\np: d_xy_f_f 3 0\nc: c_circle_cp_d_d o p\ne: d_xy_f_f 5 5\nt: x_tangent_d_c e c\n",
        )
        .expect("解析成功");
        monkey.solve();
        monkey.select(monkey.id_of("t").unwrap());
        assert_eq!(monkey.selected_id(), Some(ObjectId(9)));
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false);
        assert_eq!(plotter.lines().0.len(), 2, "选中复合类型不画光晕");
    }

    #[test]
    fn compound_types_round_trip_through_gmk() {
        let text = "o: d_xy_f_f 0 0\np: d_xy_f_f 3 0\nc: c_circle_cp_d_d o p\ne: d_xy_f_f 5 5\nt: x_tangent_d_c e c\nq: qd_foci_c c\ndx: dx_directrix_c c\n";
        let m1 = Monkey::from_dsl(text).expect("解析成功");
        let out = m1.export_dsl();
        let m2 = Monkey::from_dsl(&out).expect("再解析成功");
        assert_eq!(m1.stmts(), m2.stmts(), "复合类型往返一致");
    }

    #[test]
    fn multi_output_round_trip_through_gmk() {
        let text = "o: d_xy_f_f 0 0\np: d_xy_f_f 3 0\nc: c_circle_cp_d_d o p\nf: l_join_d_d o p\ns1 s2: d_d_ins_c_l c f\n";
        let m1 = Monkey::from_dsl(text).expect("解析成功");
        assert_eq!(m1.stmts().len(), 6);
        let out = m1.export_dsl();
        assert!(out.contains("s1 s2 : d_d_ins_c_l c f\n"), "{out}");
        let m2 = Monkey::from_dsl(&out).expect("再解析成功");
        assert_eq!(m1.stmts(), m2.stmts());
    }

    #[test]
    fn atom_resolves_against_theme() {
        let light = crate::monkey::theme::Palette::Atom.resolve(false);
        let dark = crate::monkey::theme::Palette::Atom.resolve(true);
        assert!(light[0] < dark[0]);
        assert_eq!(light[3], 1.0);
    }
}
