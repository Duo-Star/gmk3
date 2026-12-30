// src/gmk3_app/actions/point.rs
//! 画布点击 → 点来源的解析。
//!
//! 优先级：已有点 > 线上参数点 > 曲线上参数点 > 网格吸附自由点。
//! 全部使用逻辑 pt 做命中（与 `scene::query::pick` 一致），网格吸附复用
//! `scene::query::snap_point`（与画布网格显示共享 `view::grid` 步长），保证与拖拽手感一致。

use crate::monkey::conic_param::point_at_theta;
use crate::monkey::{GeoKind, GeoObject, Monkey};
use crate::pakoo_forest::geo::Dot;
use crate::scene::query;
use crate::scene::state::KindMask;
use crate::view::ViewData;

use super::{ActionManager, Awaiting, LiteralFill, Outcome, PointChoice};

/// 构造中处理一次画布点击（点 / 对象 / 字面量），返回状态机结果。
#[allow(clippy::too_many_arguments)]
pub fn handle_click(
    mgr: &mut ActionManager,
    monkey: &mut Monkey,
    view: &ViewData,
    ndc: [f64; 2],
    aspect: f64,
    viewport_pt: [f32; 2],
    viewport_px: [f32; 2],
) -> Outcome {
    match mgr.awaiting() {
        Awaiting::Point | Awaiting::Ref(GeoKind::Dot) => {
            match resolve(monkey, view, ndc, aspect, viewport_pt, viewport_px) {
                Some(choice) => mgr.apply_point(monkey, choice),
                None => Outcome::Ignored,
            }
        }
        Awaiting::Ref(kind) => {
            match query::pick(monkey, view, viewport_pt, ndc, Some(KindMask::of(kind))) {
                Some(id) => mgr.pick_object(monkey, id),
                None => Outcome::Ignored,
            }
        }
        Awaiting::Literal(LiteralFill::CanvasPoint) => {
            match world_point_snapped(view, ndc, aspect, viewport_px) {
                Some((x, y)) => mgr.fill_literals(monkey, &[x, y]),
                None => Outcome::Ignored,
            }
        }
        Awaiting::Literal(LiteralFill::OnLine { slot }) => {
            let Some(line_id) = mgr.bound_slot(slot) else {
                return Outcome::Ignored;
            };
            let Some((wx, wy)) = query::world_at_ndc(view, ndc, aspect) else {
                return Outcome::Ignored;
            };
            let Some(GeoObject::Line(l)) = monkey.value_of(line_id) else {
                return Outcome::Ignored;
            };
            match query::nearest_on_line(l, &Dot::from_affine_f64(wx, wy)) {
                Some(t) => mgr.fill_literals(monkey, &[t]),
                None => Outcome::Ignored,
            }
        }
        Awaiting::Literal(LiteralFill::OnCurve { slot }) => {
            let Some(conic_id) = mgr.bound_slot(slot) else {
                return Outcome::Ignored;
            };
            let Some((wx, wy)) = query::world_at_ndc(view, ndc, aspect) else {
                return Outcome::Ignored;
            };
            let Some(GeoObject::Conic(c)) = monkey.value_of(conic_id) else {
                return Outcome::Ignored;
            };
            let target = Dot::from_affine_f64(wx, wy);
            match query::nearest_on_conic(c, &target) {
                Some(theta) => mgr.fill_literals(monkey, &[theta]),
                None => Outcome::Ignored,
            }
        }
        Awaiting::Literal(LiteralFill::Number { .. })
        | Awaiting::Literal(LiteralFill::None)
        | Awaiting::None => Outcome::Ignored,
    }
}

/// 自由点吸附来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreeSnap {
    /// 未吸附（纯自由点）。
    None,
    /// 吸附到当前网格。
    Grid,
    /// 吸附到显示中的灭线（无穷远点，z=0）。
    Horizon,
}

/// 内部解析结果：比 `PointChoice` 多带吸附来源等预览信息。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PointResolution {
    Existing(crate::monkey::ObjectId),
    OnLine {
        line: crate::monkey::ObjectId,
        t: f64,
    },
    OnConic {
        conic: crate::monkey::ObjectId,
        /// 外层角度参数 θ（弧度），与 `d_param_c_f` 字面量一致。
        theta: f64,
    },
    Free {
        x: f64,
        y: f64,
        z: f64,
        snap: FreeSnap,
    },
}

/// 点的预览类型（决定画布虚影的形态）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointPreviewKind {
    /// 命中已有点：只画强调环，不重复画点。
    Existing,
    /// 吸附到直线上。
    OnLine,
    /// 吸附到圆锥曲线上。
    OnConic,
    /// 自由点，未吸附网格。
    Free,
    /// 自由点，已吸附到主网格。
    FreeGrid,
    /// 自由点，已吸附到灭线（无穷远点 z=0）。
    FreeHorizon,
}

/// 画布上的点的预览虚影。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointPreview {
    pub dot: Dot,
    pub kind: PointPreviewKind,
    /// 吸附来源对象（已有点 / 直线 / 圆锥曲线）；自由点与网格吸附为 `None`。
    pub source: Option<crate::monkey::ObjectId>,
    /// 线上 / 曲线上的参数（与点击解析写入 `d_onl_l_f` / `d_param_c_f` 的值一致）；
    /// 其中曲线上为外层角度 θ（弧度），直线为线性参数 `t`。
    pub param: Option<f64>,
}

/// 解析一次画布点击。
pub fn resolve(
    monkey: &Monkey,
    view: &ViewData,
    ndc: [f64; 2],
    aspect: f64,
    viewport_pt: [f32; 2],
    viewport_px: [f32; 2],
) -> Option<PointChoice> {
    resolve_detail(monkey, view, ndc, aspect, viewport_pt, viewport_px).map(|r| match r {
        PointResolution::Existing(id) => PointChoice::Existing(id),
        PointResolution::OnLine { line, t } => PointChoice::OnLine { line, t },
        PointResolution::OnConic { conic, theta } => PointChoice::OnConic { conic, theta },
        PointResolution::Free { x, y, z, .. } => PointChoice::Free { x, y, z },
    })
}

/// 与 [`resolve`] 相同的优先级，但保留预览所需的来源信息。
pub(crate) fn resolve_detail(
    monkey: &Monkey,
    view: &ViewData,
    ndc: [f64; 2],
    aspect: f64,
    viewport_pt: [f32; 2],
    viewport_px: [f32; 2],
) -> Option<PointResolution> {
    // 1. 已有点（点优先于线，与绘制/拾取优先级一致）
    if let Some(id) = query::pick(
        monkey,
        view,
        viewport_pt,
        ndc,
        Some(KindMask::of(GeoKind::Dot)),
    ) {
        return Some(PointResolution::Existing(id));
    }

    // 2. 线 / 曲线上的参数点
    let mask = KindMask::of(GeoKind::Line).union(KindMask::of(GeoKind::Conic));
    if let Some(id) = query::pick(monkey, view, viewport_pt, ndc, Some(mask)) {
        if let Some((wx, wy)) = query::world_at_ndc(view, ndc, aspect) {
            let target = Dot::from_affine_f64(wx, wy);
            match monkey.value_of(id) {
                Some(GeoObject::Line(l)) => {
                    if let Some(t) = query::nearest_on_line(l, &target) {
                        return Some(PointResolution::OnLine { line: id, t });
                    }
                }
                Some(GeoObject::Conic(c)) => {
                    if let Some(theta) = query::nearest_on_conic(c, &target) {
                        return Some(PointResolution::OnConic { conic: id, theta });
                    }
                }
                _ => {}
            }
        }
    }

    // 3. 空白处：自由点（灭线吸附优先于网格吸附）
    free_point_snapped(view, ndc, aspect, viewport_pt, viewport_px, true)
        .map(|([x, y, z], snap)| PointResolution::Free { x, y, z, snap })
}

/// 解析自由点：显示灭线时先尝试吸附灭线，否则做网格吸附并返回 `z=1`。
/// `allow_horizon=false` 用于旧 `d_xy_f_f` 自由点拖拽（不能表达无穷远点）。
pub(crate) fn free_point_snapped(
    view: &ViewData,
    ndc: [f64; 2],
    aspect: f64,
    viewport_pt: [f32; 2],
    viewport_px: [f32; 2],
    allow_horizon: bool,
) -> Option<([f64; 3], FreeSnap)> {
    if allow_horizon {
        if let Some(hom) = query::snap_horizon(view, ndc, aspect, viewport_pt) {
            return Some((hom, FreeSnap::Horizon));
        }
    }
    let (wx, wy) = query::world_at_ndc(view, ndc, aspect)?;
    let (x, y, grid_snapped) = query::snap_point(view, wx, wy, aspect, viewport_px);
    Some((
        [x, y, 1.0],
        if grid_snapped {
            FreeSnap::Grid
        } else {
            FreeSnap::None
        },
    ))
}

/// 构造画布预览虚影；与点击解析使用同一套优先级。
pub fn preview(
    monkey: &Monkey,
    view: &ViewData,
    ndc: [f64; 2],
    aspect: f64,
    viewport_pt: [f32; 2],
    viewport_px: [f32; 2],
) -> Option<PointPreview> {
    let resolution = resolve_detail(monkey, view, ndc, aspect, viewport_pt, viewport_px)?;
    match resolution {
        PointResolution::Existing(id) => match monkey.value_of(id) {
            Some(GeoObject::Dot(dot)) if !dot.is_zero() && dot.is_real() => Some(PointPreview {
                dot: *dot,
                kind: PointPreviewKind::Existing,
                source: Some(id),
                param: None,
            }),
            _ => None,
        },
        PointResolution::OnLine { line, t } => match monkey.value_of(line) {
            Some(GeoObject::Line(l)) => {
                preview_dot(l.point_at(t), PointPreviewKind::OnLine, Some(line), Some(t))
            }
            _ => None,
        },
        PointResolution::OnConic { conic, theta } => match monkey.value_of(conic) {
            Some(GeoObject::Conic(c)) => preview_dot(
                point_at_theta(c, theta),
                PointPreviewKind::OnConic,
                Some(conic),
                Some(theta),
            ),
            _ => None,
        },
        PointResolution::Free { x, y, z, snap } => {
            let dot = Dot::from_f64s(x, y, z);
            Some(PointPreview {
                dot,
                kind: match snap {
                    FreeSnap::Horizon => PointPreviewKind::FreeHorizon,
                    FreeSnap::Grid => PointPreviewKind::FreeGrid,
                    FreeSnap::None => PointPreviewKind::Free,
                },
                source: None,
                param: None,
            })
        }
    }
}

/// 构造字面量槽（直线上参数 / 曲线上参数）的实时预览。
///
/// 与 `handle_click` 中 `LiteralFill::OnLine` / `OnCurve` 的取值公式一致：
/// 已绑定直线/曲线 + 鼠标投影位置 → 参数 → 曲线上的点。
pub fn preview_literal(
    mgr: &ActionManager,
    monkey: &Monkey,
    view: &ViewData,
    ndc: [f64; 2],
    aspect: f64,
) -> Option<PointPreview> {
    let (wx, wy) = query::world_at_ndc(view, ndc, aspect)?;
    let target = Dot::from_affine_f64(wx, wy);
    match mgr.awaiting() {
        Awaiting::Literal(LiteralFill::OnLine { slot }) => {
            let line_id = mgr.bound_slot(slot)?;
            let Some(GeoObject::Line(l)) = monkey.value_of(line_id) else {
                return None;
            };
            let t = query::nearest_on_line(l, &target)?;
            preview_dot(
                l.point_at(t),
                PointPreviewKind::OnLine,
                Some(line_id),
                Some(t),
            )
        }
        Awaiting::Literal(LiteralFill::OnCurve { slot }) => {
            let conic_id = mgr.bound_slot(slot)?;
            let Some(GeoObject::Conic(c)) = monkey.value_of(conic_id) else {
                return None;
            };
            let theta = query::nearest_on_conic(c, &target)?;
            preview_dot(
                point_at_theta(c, theta),
                PointPreviewKind::OnConic,
                Some(conic_id),
                Some(theta),
            )
        }
        _ => None,
    }
}

fn preview_dot(
    dot: Dot,
    kind: PointPreviewKind,
    source: Option<crate::monkey::ObjectId>,
    param: Option<f64>,
) -> Option<PointPreview> {
    (!dot.is_zero() && dot.is_real()).then_some(PointPreview {
        dot,
        kind,
        source,
        param,
    })
}

/// NDC → 世界仿射坐标。
pub fn world_of(view: &ViewData, ndc: [f64; 2], aspect: f64) -> Option<(f64, f64)> {
    query::world_at_ndc(view, ndc, aspect)
}

/// NDC → 世界坐标 + 当前网格自动吸附。
pub fn world_point_snapped(
    view: &ViewData,
    ndc: [f64; 2],
    aspect: f64,
    viewport_px: [f32; 2],
) -> Option<(f64, f64)> {
    world_point_snapped_detail(view, ndc, aspect, viewport_px).map(|(x, y, _)| (x, y))
}

/// 与 [`world_point_snapped`] 相同，并返回是否吸附到了当前网格。
///
/// 吸附规则统一由 `scene::query::snap_point` 提供：空白网格不吸附，
/// 主要/主要+次要/点状网格按主要网格线分轴吸附，正三角网格吸附到最近正三角格点。
fn world_point_snapped_detail(
    view: &ViewData,
    ndc: [f64; 2],
    aspect: f64,
    viewport_px: [f32; 2],
) -> Option<(f64, f64, bool)> {
    let (wx, wy) = query::world_at_ndc(view, ndc, aspect)?;
    Some(query::snap_point(view, wx, wy, aspect, viewport_px))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey::Arg;
    use crate::monkey::method::method_by_name;

    fn dot(m: &mut Monkey, x: f64, y: f64) -> crate::monkey::ObjectId {
        m.add(
            method_by_name("d_xy_f_f").unwrap(),
            vec![Arg::Lit(x), Arg::Lit(y)],
        )[0]
    }

    fn line(
        m: &mut Monkey,
        a: crate::monkey::ObjectId,
        b: crate::monkey::ObjectId,
    ) -> crate::monkey::ObjectId {
        m.add(
            method_by_name("l_join_d_d").unwrap(),
            vec![Arg::Id(a), Arg::Id(b)],
        )[0]
    }

    fn world_to_ndc(view: &ViewData, x: f64, y: f64, aspect: f64) -> [f64; 2] {
        let (h, _) = match view.to_projection() {
            crate::view::ViewProjection::Projective(cam) => cam.ndc_transforms(aspect),
            _ => panic!("world_to_ndc helper 只用于平面视图测试"),
        };
        let p = h.mul_vec(Dot::from_affine_f64(x, y).to_3f64());
        [p[0] / p[2], p[1] / p[2]]
    }

    fn action_for(ctx: Option<GeoKind>, name: &'static str) -> &'static super::super::Action {
        super::super::layout::for_selected(ctx)
            .groups
            .iter()
            .flat_map(|g| g.actions())
            .find(|a| a.method_name() == name)
            .unwrap_or_else(|| panic!("布局里找不到 {name}"))
    }

    #[test]
    fn full_click_flow_creates_circle_from_two_free_points() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let view = ViewData::default();
        let aspect = 4.0 / 3.0;
        let action = action_for(None, "c_circle_cp_d_d");
        assert_eq!(mgr.arm(&mut m, action), Outcome::Armed);

        let ndc0 = world_to_ndc(&view, 0.0, 0.0, aspect);
        assert_eq!(
            handle_click(
                &mut mgr,
                &mut m,
                &view,
                ndc0,
                aspect,
                [800.0, 600.0],
                [800.0, 600.0],
            ),
            Outcome::Filled
        );
        let ndc1 = world_to_ndc(&view, 2.0, 0.0, aspect);
        assert!(matches!(
            handle_click(
                &mut mgr,
                &mut m,
                &view,
                ndc1,
                aspect,
                [800.0, 600.0],
                [800.0, 600.0],
            ),
            Outcome::Committed(_)
        ));
        let names: Vec<_> = m.stmts().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["d1", "d2", "c1"]);
        assert_eq!(m.stmts()[2].method.def().name, "c_circle_cp_d_d");
    }

    #[test]
    fn click_on_existing_dot_reuses_it() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let b = dot(&mut m, 2.0, 2.0);
        m.solve();
        let mut mgr = ActionManager::new();
        mgr.select(a);
        let action = action_for(Some(GeoKind::Dot), "d_mid_d_d");
        assert_eq!(mgr.arm(&mut m, action), Outcome::Armed);

        let view = ViewData::default();
        let aspect = 4.0 / 3.0;
        let ndc = world_to_ndc(&view, 2.0, 2.0, aspect);
        assert!(matches!(
            handle_click(
                &mut mgr,
                &mut m,
                &view,
                ndc,
                aspect,
                [800.0, 600.0],
                [800.0, 600.0],
            ),
            Outcome::Committed(_)
        ));
        let names: Vec<_> = m.stmts().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["d1", "d2", "d3"], "复用已有点，不新建");
        assert_eq!(m.stmts()[2].args, vec![Arg::Id(a), Arg::Id(b)]);
    }

    #[test]
    fn click_on_line_creates_param_point_before_commit() {
        let mut m = Monkey::new();
        let a = dot(&mut m, -2.0, 0.0);
        let b = dot(&mut m, 2.0, 0.0);
        let l = line(&mut m, a, b);
        m.solve();
        let mut mgr = ActionManager::new();
        mgr.select(a);
        let action = action_for(Some(GeoKind::Dot), "d_mid_d_d");
        assert_eq!(mgr.arm(&mut m, action), Outcome::Armed);

        let view = ViewData::default();
        let aspect = 4.0 / 3.0;
        let ndc = world_to_ndc(&view, 0.0, 0.0, aspect);
        assert!(matches!(
            handle_click(
                &mut mgr,
                &mut m,
                &view,
                ndc,
                aspect,
                [800.0, 600.0],
                [800.0, 600.0],
            ),
            Outcome::Committed(_)
        ));
        let names: Vec<_> = m.stmts().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["d1", "d2", "l1", "d3", "d4"]);
        assert_eq!(m.stmts()[3].method.def().name, "d_onl_l_f");
        assert_eq!(m.stmts()[3].args, vec![Arg::Id(l), Arg::Lit(0.0)]);
    }

    #[test]
    fn existing_dot_has_priority() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        m.solve();
        let view = ViewData::default();
        let aspect = 4.0 / 3.0;
        let ndc = world_to_ndc(&view, 0.0, 0.0, aspect);
        let choice = resolve(&m, &view, ndc, aspect, [800.0, 600.0], [800.0, 600.0]);
        assert_eq!(choice, Some(PointChoice::Existing(a)));
    }

    #[test]
    fn click_on_line_becomes_param_point() {
        let mut m = Monkey::new();
        let a = dot(&mut m, -2.0, 0.0);
        let b = dot(&mut m, 2.0, 0.0);
        let l = line(&mut m, a, b);
        m.solve();
        let view = ViewData::default();
        let aspect = 4.0 / 3.0;
        // 线上但离两个端点足够远
        let ndc = world_to_ndc(&view, 0.0, 0.0, aspect);
        let choice = resolve(&m, &view, ndc, aspect, [800.0, 600.0], [800.0, 600.0]);
        match choice {
            Some(PointChoice::OnLine { line, t }) => {
                assert_eq!(line, l);
                assert!(t.is_finite());
            }
            other => panic!("应得到线上参数点，得到 {other:?}"),
        }
    }

    #[test]
    fn empty_click_snaps_to_major_grid() {
        use crate::view::grid::GridMode;
        let mut m = Monkey::new();
        m.solve();
        let mut view = ViewData::default();
        view.grid_mode = GridMode::Full;
        let aspect = 4.0 / 3.0;
        let step = query::major_grid_step(&view, aspect, [800.0, 600.0]);
        assert!(step.is_finite() && step > 0.0);
        // 点在网格交点附近（阈值内）
        let x = step * 2.0 + step * 0.05;
        let y = step * 3.0 - step * 0.05;
        let ndc = world_to_ndc(&view, x, y, aspect);
        let choice = resolve(&m, &view, ndc, aspect, [800.0, 600.0], [800.0, 600.0]);
        match choice {
            Some(PointChoice::Free { x, y, z }) => {
                assert!((x - step * 2.0).abs() < 1e-9, "x 应吸附到网格: {x}");
                assert!((y - step * 3.0).abs() < 1e-9, "y 应吸附到网格: {y}");
                assert_eq!(z, 1.0, "有限自由点 z 分量应为 1");
            }
            other => panic!("应得到自由点，得到 {other:?}"),
        }
    }

    #[test]
    fn preview_matches_existing_dot_and_line_snap() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let b = dot(&mut m, -2.0, 1.0);
        let c = dot(&mut m, 2.0, 1.0);
        let _l = line(&mut m, b, c);
        m.solve();
        let view = ViewData::default();
        let aspect = 4.0 / 3.0;
        let vp = [800.0, 600.0];

        let ndc = world_to_ndc(&view, 0.0, 0.0, aspect);
        let p = preview(&m, &view, ndc, aspect, vp, vp).expect("已有点应有预览");
        assert_eq!(p.kind, PointPreviewKind::Existing);
        assert_eq!(p.source, Some(a));
        assert_eq!(p.param, None);
        assert_eq!(p.dot.to_affine_f64(), Some((0.0, 0.0)));
        assert_eq!(
            resolve(&m, &view, ndc, aspect, vp, vp),
            Some(PointChoice::Existing(a))
        );

        // 线上远离已有点的位置
        let ndc = world_to_ndc(&view, 0.0, 1.0, aspect);
        let p = preview(&m, &view, ndc, aspect, vp, vp).expect("线上应有预览");
        assert_eq!(p.kind, PointPreviewKind::OnLine);
        assert_eq!(p.source, Some(_l));
        assert!(p.param.is_some(), "线上预览应带参数 t");
        let (x, y) = p.dot.to_affine_f64().expect("线上参数点应有限");
        assert!((y - 1.0).abs() < 1e-9, "预览点应落在直线上: {x}, {y}");
    }

    #[test]
    fn preview_literal_projects_on_bound_line_and_conic() {
        let mut m = Monkey::new();
        let a = dot(&mut m, -2.0, 0.0);
        let b = dot(&mut m, 2.0, 0.0);
        let l = line(&mut m, a, b);
        let center = dot(&mut m, 0.0, 0.0);
        let radius_dot = dot(&mut m, 2.0, 0.0);
        let circle = m.add(
            method_by_name("c_circle_cp_d_d").unwrap(),
            vec![Arg::Id(center), Arg::Id(radius_dot)],
        )[0];
        m.solve();
        let view = ViewData::default();
        let aspect = 4.0 / 3.0;

        // 直线上取点：预览落在绑定直线与鼠标的最近点上。
        let mut mgr = ActionManager::new();
        mgr.select(l);
        let action = action_for(Some(GeoKind::Line), "d_onl_l_f");
        assert_eq!(mgr.arm(&mut m, action), Outcome::Armed);
        assert!(matches!(
            mgr.awaiting(),
            Awaiting::Literal(LiteralFill::OnLine { .. })
        ));
        let ndc = world_to_ndc(&view, 0.5, 0.5, aspect);
        let p = preview_literal(&mgr, &m, &view, ndc, aspect).expect("直线上应有预览");
        assert_eq!(p.kind, PointPreviewKind::OnLine);
        assert_eq!(p.source, Some(l));
        assert!(p.param.is_some(), "字面量线上预览应带参数 t");
        let (x, y) = p.dot.to_affine_f64().expect("线上预览应有限");
        assert!((x - 0.5).abs() < 1e-9 && y.abs() < 1e-9);

        // 曲线上取点：预览落在绑定曲线最近点上。
        let mut mgr = ActionManager::new();
        mgr.select(circle);
        let action = action_for(Some(GeoKind::Conic), "d_param_c_f");
        assert_eq!(mgr.arm(&mut m, action), Outcome::Armed);
        assert!(matches!(
            mgr.awaiting(),
            Awaiting::Literal(LiteralFill::OnCurve { .. })
        ));
        let ndc = world_to_ndc(&view, 2.2, 0.0, aspect);
        let p = preview_literal(&mgr, &m, &view, ndc, aspect).expect("曲线上应有预览");
        assert_eq!(p.kind, PointPreviewKind::OnConic);
        assert_eq!(p.source, Some(circle));
        assert!(p.param.is_some(), "曲线上预览应带参数 t");
        let (x, y) = p.dot.to_affine_f64().expect("曲线上预览应有限");
        assert!((x.hypot(y) - 2.0).abs() < 1e-9);
        assert!(x > 1.9);
        let Some(GeoObject::Conic(conic)) = m.value_of(circle).copied() else {
            panic!("应为圆");
        };
        let theta = p.param.expect("应有角度参数");
        assert!(
            (0.0..std::f64::consts::PI).contains(&theta),
            "曲线上角度参数应规范到 [0, π)：{theta}"
        );
        assert!(p.dot.approx_eq(&point_at_theta(&conic, theta), 1e-12));
    }

    #[test]
    fn click_on_conic_creates_angle_param_point() {
        let mut m = Monkey::new();
        let center = dot(&mut m, 0.0, 0.0);
        let radius_dot = dot(&mut m, 2.0, 0.0);
        let circle = m.add(
            method_by_name("c_circle_cp_d_d").unwrap(),
            vec![Arg::Id(center), Arg::Id(radius_dot)],
        )[0];
        let anchor = dot(&mut m, -1.0, 0.0);
        m.solve();
        let mut mgr = ActionManager::new();
        mgr.select(anchor);
        let action = action_for(Some(GeoKind::Dot), "d_mid_d_d");
        assert_eq!(mgr.arm(&mut m, action), Outcome::Armed);

        let view = ViewData::default();
        let aspect = 4.0 / 3.0;
        let ndc = world_to_ndc(&view, 0.0, 2.0, aspect);
        assert!(matches!(
            handle_click(
                &mut mgr,
                &mut m,
                &view,
                ndc,
                aspect,
                [800.0, 600.0],
                [800.0, 600.0],
            ),
            Outcome::Committed(_)
        ));
        let (point_id, theta) = {
            let stmt = m
                .stmts()
                .iter()
                .find(|s| s.method.def().name == "d_param_c_f")
                .expect("应自动创建曲线上参数点");
            let Arg::Lit(theta) = stmt.args[1] else {
                panic!("参数应为字面量");
            };
            (stmt.id, theta)
        };
        assert!(
            (0.0..std::f64::consts::PI).contains(&theta),
            "写入的角度应在 [0, π)：{theta}"
        );
        m.solve();
        let Some(GeoObject::Conic(conic)) = m.value_of(circle).copied() else {
            panic!("应为圆");
        };
        let Some(GeoObject::Dot(p)) = m.value_of(point_id).copied() else {
            panic!("应为点");
        };
        assert!(p.approx_eq(&point_at_theta(&conic, theta), 1e-12));
    }

    #[test]
    fn preview_snaps_to_triangular_vertex_in_triangle_mode() {
        use crate::view::grid::GridMode;
        let mut m = Monkey::new();
        m.solve();
        let mut view = ViewData::default();
        view.grid_mode = GridMode::Triangle;
        let aspect = 4.0 / 3.0;
        let vp = [800.0, 600.0];
        let step = query::major_grid_step(&view, aspect, vp);
        let sqrt3 = 3.0_f64.sqrt();
        let vx = 2.0 * step;
        let vy = 4.0 * step / sqrt3;
        let ndc = world_to_ndc(&view, vx + step * 0.05, vy - step * 0.05, aspect);
        let p = preview(&m, &view, ndc, aspect, vp, vp).expect("自由点应有预览");
        assert_eq!(p.kind, PointPreviewKind::FreeGrid);
        let (x, y) = p.dot.to_affine_f64().expect("预览点应有限");
        assert!((x - vx).abs() < 1e-9 && (y - vy).abs() < 1e-9, "({x},{y})");
    }

    #[test]
    fn preview_marks_grid_snap() {
        use crate::view::grid::GridMode;
        let mut m = Monkey::new();
        m.solve();
        let mut view = ViewData::default();
        view.grid_mode = GridMode::Full;
        let aspect = 4.0 / 3.0;
        let vp = [800.0, 600.0];
        let step = query::major_grid_step(&view, aspect, vp);
        let x = step * 2.0 + step * 0.05;
        let y = step * 3.0 - step * 0.05;
        let ndc = world_to_ndc(&view, x, y, aspect);

        // 主要+次要网格：自动吸附到主要网格。
        let p = preview(&m, &view, ndc, aspect, vp, vp).expect("自由点应有预览");
        assert_eq!(p.kind, PointPreviewKind::FreeGrid);
        assert_eq!(p.source, None);
        assert_eq!(p.param, None);
        assert_eq!(p.dot.to_affine_f64(), Some((step * 2.0, step * 3.0)));

        // 空白网格：不吸附，预览与点击都保持鼠标处自由点。
        view.grid_mode = GridMode::Off;
        let p = preview(&m, &view, ndc, aspect, vp, vp).expect("空白网格仍有预览");
        assert_eq!(p.kind, PointPreviewKind::Free);
        assert_eq!(p.source, None);
        assert_eq!(p.param, None);
        let (fx, fy) = p.dot.to_affine_f64().expect("自由点应有限");
        assert!((fx - x).abs() < 1e-9 && (fy - y).abs() < 1e-9);
    }

    #[test]
    fn horizon_snap_creates_homogeneous_infinity_point() {
        let mut m = Monkey::new();
        m.solve();
        let aspect = 4.0 / 3.0;
        let vp = [800.0, 600.0];
        let mut view = ViewData::default();
        // 倾斜平面视图，让灭线进入视口
        view.proj_matrix = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.5, 1.0]];
        let inf = Dot::from_f64s(0.0, 1.0, 0.0);
        let ndc = view
            .to_projection()
            .world_dot_to_ndc(&inf, aspect)
            .expect("无穷远点应投到灭线");
        let near = [ndc[0], ndc[1] - 4.0 * 2.0 / f64::from(vp[1])];

        let p = preview(&m, &view, near, aspect, vp, vp).expect("灭线附近应有预览");
        assert_eq!(p.kind, PointPreviewKind::FreeHorizon);
        assert_eq!(p.dot.to_3f64()[2], 0.0);
        match resolve(&m, &view, near, aspect, vp, vp) {
            Some(PointChoice::Free { x, y, z }) => {
                assert_eq!(z, 0.0);
                assert!(x.abs() < 1e-6 && (y - 1.0).abs() < 1e-6, "({x},{y},{z})");
            }
            other => panic!("应解析为齐次无穷远自由点，得到 {other:?}"),
        }

        // 关闭「显示灭线」后不再触发灭线吸附（退化为有限网格/自由点）
        view.show_horizon = false;
        match resolve(&m, &view, near, aspect, vp, vp) {
            Some(PointChoice::Free { z, .. }) => assert_eq!(z, 1.0),
            other => panic!("关闭灭线后应返回有限自由点，得到 {other:?}"),
        }

        // 点工具点击后生成 d_xyz_f_f_f x y 0
        let mut mgr = ActionManager::new();
        mgr.arm(&mut m, action_for(None, "@point"));
        view.show_horizon = true;
        assert!(matches!(
            handle_click(&mut mgr, &mut m, &view, near, aspect, vp, vp),
            Outcome::Committed(_)
        ));
        let stmt = m.stmts().last().expect("应创建点");
        assert_eq!(stmt.method.def().name, "d_xyz_f_f_f");
        assert_eq!(stmt.args.len(), 3);
        assert!(matches!(stmt.args[2], Arg::Lit(z) if z == 0.0));
    }
}
