// src/monkey/solve.rs
//! 解算：`Monkey::solve` 单遍执行程序并把结果缓存在 `Monkey` 身上。
//! 绘制、标签与拾取由 `scene` 层基于本模块的只读结果派生。
//!
//! # 无错误约定
//!
//! 几何构造在射影意义下是全函数：任何构造都产出有定义的几何对象
//! （可能重合、退化或为零对象）。解算不产生错误状态——零对象
//! （重合直线交点、重合点连线等）只是不绘制，下游构造照常进行。

use crate::monkey::method::ArgValue;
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
pub(crate) fn solve(monkey: &mut Monkey, time: f64) {
    let stmts = monkey.stmts();
    let mut results: Vec<Solved> = Vec::with_capacity(stmts.len());

    for stmt in stmts.iter() {
        let def = stmt.method.def();

        // 解析实参：常量 / 先前语句的解算结果（总是存在）
        let mut arg_values: Vec<ArgValue<'_>> = Vec::with_capacity(stmt.args.len());
        for arg in &stmt.args {
            match arg {
                Arg::Lit(x) => arg_values.push(ArgValue::Lit(*x)),
                Arg::Time => arg_values.push(ArgValue::Lit(time)),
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
#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey::ObjectId;
    use crate::pakoo_forest::geo::Dot;

    fn sample() -> Monkey {
        let mut monkey = Monkey::from_dsl(include_str!("../../tests/fixtures/sample.gmk3"))
            .expect("样例应解析成功");
        monkey.solve();
        monkey
    }

    #[test]
    fn sample_all_defined() {
        let monkey = sample();
        assert!(!monkey.solved.is_empty(), "样例应解算出对象");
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

        // 从样例语句里取输入坐标，避免用户调整样例后测试失配。
        let lit_dot = |i: usize| -> Dot {
            match monkey.stmts()[i].args.as_slice() {
                [Arg::Lit(x), Arg::Lit(y)] => Dot::from_affine_f64(*x, *y),
                other => panic!("语句 {i} 应为自由点，得到 {other:?}"),
            }
        };
        let p1 = lit_dot(0);
        let p2 = lit_dot(1);
        let p3 = lit_dot(2);
        let c0 = crate::pakoo_forest::geo::Conic::conic_from_center_conjugate_hyperbola(p1, p2, p3);
        let f = lit_dot(4).join(lit_dot(5));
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
    }
    #[test]
    fn queries_by_id_and_name() {
        let monkey = sample();
        let id = monkey.id_of("F").expect("F 存在");
        assert_eq!(id, ObjectId(9));
        assert_eq!(monkey.name_of(id), "F");
        assert!(!monkey.value_of(id).unwrap().is_zero());
        let style = monkey
            .style_of(monkey.id_of("p1").unwrap())
            .expect("样式存在");
        assert_eq!(style.width, 1.0);
        assert_eq!(style.draggable, Some(true));
        let xa = monkey.id_of("XA!").expect("常量存在");
        assert!(matches!(monkey.value_of(xa), Some(GeoObject::Line(_))));
        assert!(monkey.stmt_of(xa).is_none());
        assert!(monkey.style_of(xa).is_none());
    }
    #[test]
    fn degenerate_join_of_coincident_points() {
        let mut monkey = Monkey::from_dsl("a: d_xy_f_f 0 0\nb: d_xy_f_f 0 0\nl: l_join_d_d a b\n")
            .expect("解析成功");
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
    fn parallel_and_perpendicular_methods_solve() {
        let mut m = Monkey::from_dsl(
            "a: d_xy_f_f 0 0\nb: d_xy_f_f 1 1\np: d_xy_f_f 2 0\nl: l_join_d_d a b\nlp: l_par_d_l p l\nlv: l_perp_d_l p l\n",
        )
        .expect("解析成功");
        m.solve();
        let l = match *m.value_of(m.id_of("l").unwrap()).unwrap() {
            GeoObject::Line(l) => l,
            o => panic!("l 应为直线：{o:?}"),
        };
        let p = Dot::from_affine_f64(2.0, 0.0);
        match *m.value_of(m.id_of("lp").unwrap()).unwrap() {
            GeoObject::Line(lp) => {
                assert!(lp.is_pall(l, 1e-12), "lp 应平行于 l");
                assert!(p.is_on_line(lp, 1e-12), "lp 应过点 p");
            }
            o => panic!("lp 应为直线：{o:?}"),
        }
        match *m.value_of(m.id_of("lv").unwrap()).unwrap() {
            GeoObject::Line(lv) => {
                assert!(lv.is_vert(l, 1e-12), "lv 应垂直于 l");
                assert!(p.is_on_line(lv, 1e-12), "lv 应过点 p");
            }
            o => panic!("lv 应为直线：{o:?}"),
        }
        // DSL 往返保留新方法
        let text = m.export_dsl();
        assert!(text.contains("l_par_d_l") && text.contains("l_perp_d_l"));
    }

    fn replace_in_geometry(src: &str, name: &str, old: &str, new: &str) -> String {
        let header = format!("[geometry {name}]\n");
        let start = src.find(&header).expect("几何小节存在") + header.len();
        let end = src[start..]
            .find("\n[geometry ")
            .map(|i| start + i)
            .unwrap_or(src.len());
        let mut out = src.to_owned();
        let idx = out[start..end].find(old).expect("小节内找到输入行") + start;
        out.replace_range(idx..idx + old.len(), new);
        out
    }

    fn out_x(src: &str, geometry: &str) -> f64 {
        let mut doc = crate::document::Document::from_dsl(src).expect("计算器示例解析成功");
        let g = doc.geometry_mut(geometry).expect("几何小节存在");
        g.monkey.solve();
        let out = g.monkey.value_of(g.monkey.id_of("out").unwrap()).unwrap();
        let GeoObject::Dot(d) = out else {
            panic!("{geometry} 的 out 应为点：{out:?}");
        };
        let (x, y) = d.to_affine_f64().expect("out 应为有限点");
        assert!(y.abs() < 1e-7, "{geometry} 的输出应在数轴上，实际 y={y}");
        x
    }
    #[test]
    fn example_calculate_initial_outputs() {
        let src = include_str!("../../examples/calculate.gmk3");
        for (name, expect) in [
            ("与非", 0.7),
            ("加法", 1.1),
            ("取负", -0.6),
            ("减法", 0.1),
            ("乘法", 0.3),
            ("倒数", 2.0),
            ("除法", 1.2),
        ] {
            let x = out_x(src, name);
            assert!(
                (x - expect).abs() < 1e-7,
                "{name} 初始输出应为 {expect}，实际 {x}"
            );
        }
    }
    #[test]
    fn example_calculate_nand_truth_table() {
        let src = include_str!("../../examples/calculate.gmk3");
        for a in [0.0, 1.0] {
            for b in [0.0, 1.0] {
                let text = replace_in_geometry(
                    src,
                    "与非",
                    "a : d_onl_l_f lx 0.6 # sky",
                    &format!("a : d_onl_l_f lx {a} # sky"),
                );
                let text = replace_in_geometry(
                    &text,
                    "与非",
                    "b : d_onl_l_f lx 0.5 # sun",
                    &format!("b : d_onl_l_f lx {b} # sun"),
                );
                let x = out_x(&text, "与非");
                let expect = 1.0 - a * b;
                assert!(
                    (x - expect).abs() < 1e-7,
                    "NAND({a},{b}) 应为 {expect}，实际 {x}"
                );
            }
        }
    }
    #[test]
    fn atom_resolves_against_theme() {
        let light = crate::monkey::theme::Palette::Atom.resolve(false);
        let dark = crate::monkey::theme::Palette::Atom.resolve(true);
        assert!(light[0] < dark[0]);
        assert_eq!(light[3], 1.0);
    }
}
