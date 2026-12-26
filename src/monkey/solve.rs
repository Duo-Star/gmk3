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

use crate::canvas::camera::Mat3F64;
use crate::canvas::labels::{CanvasLabel, LabelAnchor, LabelKind};
use crate::canvas::plotter::Plotter;
use crate::canvas::projection::{
    CompactCamera, ViewProjection, disk_ndc_radii, normalized_dot_re,
};
use crate::canvas::styles::{ConicStyle, DdotStyle, DotShape, DotStyle, LineShape, LineStyle};
use crate::monkey::method::ArgValue;
use crate::monkey::theme::{DOT_BASE_RADIUS_PX, LINE_BASE_WIDTH_PX, Shape, StyleSpec};
use crate::monkey::view::{Emphasis, KindMask, ViewState};
use crate::monkey::{Arg, CONSTANTS, FIRST_USER_ID, GeoObject, Monkey};
use crate::pakoo_forest::geo::{Conic, Ddot, Dot};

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

/// 淡化时保留对象色相，只降低不透明度（画布背景色会透出来）。
const DIM_ALPHA: f32 = 0.28;

/// 按强调级别调整 RGBA（淡化只改 alpha）。
fn dimmed(mut color: [f32; 4], dim: bool, alpha_scale: f32) -> [f32; 4] {
    if dim {
        color[3] *= DIM_ALPHA;
    }
    color[3] *= alpha_scale;
    color
}

/// 点类样式。
fn dot_style(
    s: &StyleSpec,
    dark: bool,
    label: String,
    selected: bool,
    dim: bool,
    alpha_scale: f32,
) -> DotStyle {
    DotStyle {
        color: dimmed(s.color.resolve(dark), dim, alpha_scale),
        radius_px: DOT_BASE_RADIUS_PX * s.width,
        shape: dot_shape(s.shape),
        label,
        label_visible: s.label_visible,
        selected,
        visible: s.visible,
    }
}

/// 骈点样式（本轮骈点绘制不变：仍为实心圆，形状/选中暂不生效）。
fn ddot_style(
    s: &StyleSpec,
    dark: bool,
    label: String,
    selected: bool,
    dim: bool,
    alpha_scale: f32,
) -> DdotStyle {
    DdotStyle {
        color: dimmed(s.color.resolve(dark), dim, alpha_scale),
        radius_px: DOT_BASE_RADIUS_PX * s.width,
        shape: DotShape::Solid,
        label,
        label_visible: s.label_visible,
        selected,
        visible: s.visible,
        // GMK2 的 DPoint 波浪主笔画为 2.5 * style.size。
        wave_width_px: 2.5 * s.width,
    }
}

/// 直线样式（dashed/dotted/hollow 渲染下一轮落地，数据先行）。
fn line_style(
    s: &StyleSpec,
    dark: bool,
    label: String,
    selected: bool,
    dim: bool,
    alpha_scale: f32,
) -> LineStyle {
    LineStyle {
        color: dimmed(s.color.resolve(dark), dim, alpha_scale),
        width_px: LINE_BASE_WIDTH_PX * s.width,
        shape: line_shape(s.shape),
        label,
        label_visible: s.label_visible,
        selected,
        visible: s.visible,
    }
}

/// 圆锥曲线样式（同直线）。
fn conic_style(
    s: &StyleSpec,
    dark: bool,
    label: String,
    selected: bool,
    dim: bool,
    alpha_scale: f32,
) -> ConicStyle {
    ConicStyle {
        color: dimmed(s.color.resolve(dark), dim, alpha_scale),
        width_px: LINE_BASE_WIDTH_PX * s.width,
        shape: line_shape(s.shape),
        label,
        label_visible: s.label_visible,
        selected,
        visible: s.visible,
    }
}

/// 选中光晕（GeoGebra 风格）：更宽、主题化衍生色，垫在对象本身下层。
const SELECTED_HALO_WIDTH_MULT: f32 = 5.0;

/// 把解算结果交给 `Plotter`（零对象与不可见对象不绘制；不清空缓冲）。
///
/// 复合类型按组成它们的图元绘制：交叉直线 = 2 条直线、
/// 一对交叉直线 = 4 条直线、汆点 = 3 个点、汆线 = 3 条直线、
/// 汆圆 = 3 条圆锥曲线、合点 = 4 个点；
/// 合点与汆点选中时在对应点对之间绘制波浪连接。
/// 直线 / 圆锥曲线选中时先提交一层光晕（宽 ×5、用 [`Palette::halo`] 的
/// 主题衍生色），再提交对象本身——同缓冲按提交顺序绘制，光晕自然位于下层。
pub(crate) fn draw_into(
    monkey: &Monkey,
    plotter: &mut Plotter,
    dark: bool,
    view: &ViewState<'_>,
) {
    if monkey.solved.len() != monkey.stmts().len() {
        // 尚未 solve（或缓存失效）：不提交
        return;
    }
    for (i, stmt) in monkey.stmts().iter().enumerate() {
        let object = &monkey.solved[i].object;
        if object.is_zero() || !object.is_real() {
            continue; // 退化或虚（真复）对象：不绘制（半实骈点等也不画）
        }
        if !stmt.style.visible {
            continue;
        }
        let label = stmt.name.clone();
        let emphasis = view.emphasis(stmt.id, object.kind());
        let selected = emphasis == Emphasis::Highlighted;
        let dim = emphasis == Emphasis::Dimmed;
        draw_object(
            plotter,
            dark,
            object,
            &stmt.style,
            label,
            selected,
            dim,
            1.0,
        );
    }
}

/// 临时预览对象的不透明度：与正式对象同形但明显更淡，且无标签、不可拾取。
const PREVIEW_ALPHA: f32 = 0.55;

/// 把待定构造的临时预览输出画进绘图器（追加在正式对象之后）。
pub(crate) fn draw_preview_objects(
    plotter: &mut Plotter,
    dark: bool,
    objects: &[GeoObject],
) {
    for object in objects {
        if object.is_zero()
            || !object.is_real()
            || matches!(object, GeoObject::Bool(_) | GeoObject::Float(_))
        {
            continue;
        }
        let mut style = StyleSpec::default_for(object.kind());
        style.label_visible = false;
        draw_object(
            plotter,
            dark,
            object,
            &style,
            String::new(),
            false,
            false,
            PREVIEW_ALPHA,
        );
    }
}

/// 绘制单个解算结果（正式对象与临时预览共用）。
#[allow(clippy::too_many_arguments)]
fn draw_object(
    plotter: &mut Plotter,
    dark: bool,
    object: &GeoObject,
    style: &StyleSpec,
    label: String,
    selected: bool,
    dim: bool,
    alpha_scale: f32,
) {
    match object {
        GeoObject::Dot(d) => {
            plotter.draw_dot_with(
                *d,
                dot_style(style, dark, label, selected, dim, alpha_scale),
            );
        }
        GeoObject::Ddot(dd) => {
            let ds = ddot_style(style, dark, label, selected, dim, alpha_scale);
            plotter.draw_d_dot_with(*dd, ds.clone());
            if selected {
                plotter.draw_d_dot_wave_with(*dd, ds);
            }
        }
        GeoObject::Line(l) => {
            if selected {
                let mut halo = line_style(
                    style,
                    dark,
                    label.clone(),
                    false,
                    false,
                    alpha_scale,
                );
                halo.color = style.color.halo(dark);
                halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                plotter.draw_line_with(*l, halo);
            }
            plotter.draw_line_with(
                *l,
                line_style(style, dark, label, selected, dim, alpha_scale),
            );
        }
        GeoObject::Conic(c) => {
            if selected {
                let mut halo = conic_style(
                    style,
                    dark,
                    label.clone(),
                    false,
                    false,
                    alpha_scale,
                );
                halo.color = style.color.halo(dark);
                halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                plotter.draw_conic_with(*c, halo);
            }
            plotter.draw_conic_with(
                *c,
                conic_style(style, dark, label, selected, dim, alpha_scale),
            );
        }
        GeoObject::XLine(xl) => {
            if selected {
                let mut halo = line_style(
                    style,
                    dark,
                    label.clone(),
                    false,
                    false,
                    alpha_scale,
                );
                halo.color = style.color.halo(dark);
                halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                plotter.draw_line_with(xl.lm(), halo.clone());
                plotter.draw_line_with(xl.ln(), halo);
            }
            let ls = line_style(style, dark, label, selected, dim, alpha_scale);
            plotter.draw_line_with(xl.lm(), ls.clone());
            plotter.draw_line_with(xl.ln(), ls);
        }
        GeoObject::DXLine(dxl) => {
            let lines = [
                dxl.xlm().lm(),
                dxl.xlm().ln(),
                dxl.xln().lm(),
                dxl.xln().ln(),
            ];
            if selected {
                let mut halo = line_style(
                    style,
                    dark,
                    label.clone(),
                    false,
                    false,
                    alpha_scale,
                );
                halo.color = style.color.halo(dark);
                halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                for l in lines {
                    plotter.draw_line_with(l, halo.clone());
                }
            }
            let ls = line_style(style, dark, label, selected, dim, alpha_scale);
            for l in lines {
                plotter.draw_line_with(l, ls.clone());
            }
        }
        GeoObject::Qdot(q) => {
            let ds = dot_style(
                style,
                dark,
                label.clone(),
                selected,
                dim,
                alpha_scale,
            );
            let d1 = q.ddot_1();
            let d2 = q.ddot_2();
            for p in [d1.p(), d1.q(), d2.p(), d2.q()] {
                plotter.draw_dot_with(p, ds.clone());
            }
            if selected {
                let wave = ddot_style(style, dark, label, selected, dim, alpha_scale);
                plotter.draw_d_dot_wave_with(d1, wave.clone());
                plotter.draw_d_dot_wave_with(d2, wave);
            }
        }
        GeoObject::Tdot(t) => {
            let ds = dot_style(
                style,
                dark,
                label.clone(),
                selected,
                dim,
                alpha_scale,
            );
            let [p, q, r] = t.dots();
            for dot in [p, q, r] {
                plotter.draw_dot_with(dot, ds.clone());
            }
            if selected {
                let wave = ddot_style(style, dark, label, selected, dim, alpha_scale);
                for (a, b) in [(p, q), (q, r), (r, p)] {
                    plotter.draw_d_dot_wave_with(Ddot::new(a, b), wave.clone());
                }
            }
        }
        GeoObject::TLine(tl) => {
            let lines = tl.lines();
            if selected {
                let mut halo = line_style(
                    style,
                    dark,
                    label.clone(),
                    false,
                    false,
                    alpha_scale,
                );
                halo.color = style.color.halo(dark);
                halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                for l in lines {
                    plotter.draw_line_with(l, halo.clone());
                }
            }
            let ls = line_style(style, dark, label, selected, dim, alpha_scale);
            for l in lines {
                plotter.draw_line_with(l, ls.clone());
            }
        }
        GeoObject::Tcir(tc) => {
            let circles = tc.circles();
            if selected {
                let mut halo = conic_style(
                    style,
                    dark,
                    label.clone(),
                    false,
                    false,
                    alpha_scale,
                );
                halo.color = style.color.halo(dark);
                halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                for c in circles {
                    plotter.draw_conic_with(c, halo.clone());
                }
            }
            let cs = conic_style(style, dark, label, selected, dim, alpha_scale);
            for c in circles {
                plotter.draw_conic_with(c, cs.clone());
            }
        }
        // 布尔是谓词结果，不是画布几何对象。
        GeoObject::Bool(_) | GeoObject::Float(_) => {}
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
    view: &ViewState<'_>,
    out: &mut Vec<CanvasLabel>,
) {
    if monkey.solved.len() != monkey.stmts().len() {
        return;
    }
    if viewport_px[0] <= 0.0 || viewport_px[1] <= 0.0 {
        return;
    }
    let aspect = f64::from(viewport_px[0]) / f64::from(viewport_px[1]);
    let view_proj = plotter.view();

    for (i, stmt) in monkey.stmts().iter().enumerate() {
        let object = &monkey.solved[i].object;
        if object.is_zero() || !object.is_real() || !stmt.style.visible || !stmt.style.label_visible
        {
            continue;
        }
        let GeoObject::Dot(dot) = object else {
            continue; // 本轮仅点的名字标签
        };
        let Some([x, y]) = view_proj.world_dot_to_ndc(dot, aspect) else {
            continue;
        };
        if !x.is_finite() || !y.is_finite() || !ndc_in_view(view_proj, [x, y], aspect) {
            continue;
        }
        let dim = view.emphasis(stmt.id, crate::monkey::GeoKind::Dot) == Emphasis::Dimmed;
        out.push(CanvasLabel {
            pos_ndc: [x as f32, y as f32],
            offset_pt: LABEL_OFFSET_PT,
            anchor: LabelAnchor::BottomLeft,
            text: stmt.name.clone(),
            color: stmt.style.color.resolve(dark),
            alpha: if dim { DIM_ALPHA } else { 1.0 }, // 不做灭线渐隐
            font_size_pt: LABEL_FONT_SIZE_PT,
            kind: LabelKind::ObjectName,
        });
    }
}

// ---------------------------------------------------------------------------
// 命中检测：在投影后的 NDC 空间按像素各向异性计算距离（兼容 Mat33 视角变形）
// ---------------------------------------------------------------------------

/// 点的命中半径倍率：点/骈点/汆点/合点的判定半径 = 视觉半径 × 该倍率，
/// 保证落在直线/曲线上的点能被优先选中。
pub(crate) const POINT_PICK_BOOST: f64 = 1.5;
/// 点的最小可点半径下限（逻辑 pt，触屏友好；与视觉半径取较大者）。
pub(crate) const MIN_TAP_RADIUS_PT: f64 = 8.0;
/// 线类的命中容差（逻辑 pt，加在线宽上）。
pub(crate) const LINE_PICK_SLOP_PT: f64 = 8.5;

/// 各类型命中半径（**逻辑 pt**，与距离同单位，天然与屏幕像素密度无关）。
/// 点类用视觉半径与最小可点半径取大再放大；线类用线宽 + 容差。
fn hit_radius(kind: crate::monkey::GeoKind, style: &StyleSpec) -> f64 {
    match kind {
        crate::monkey::GeoKind::Dot
        | crate::monkey::GeoKind::Ddot
        | crate::monkey::GeoKind::Qdot
        | crate::monkey::GeoKind::Tdot => {
            let r = f64::from(DOT_BASE_RADIUS_PX * style.width).max(MIN_TAP_RADIUS_PT);
            r * POINT_PICK_BOOST
        }
        _ => f64::from(LINE_BASE_WIDTH_PX * style.width) + LINE_PICK_SLOP_PT,
    }
}

/// 类型优先级：点类（含骈点/汆点/合点的点）高于线类——点在线上时点优先被选中。
fn pick_priority(kind: crate::monkey::GeoKind) -> u8 {
    match kind {
        crate::monkey::GeoKind::Dot
        | crate::monkey::GeoKind::Ddot
        | crate::monkey::GeoKind::Qdot
        | crate::monkey::GeoKind::Tdot => 0,
        _ => 1,
    }
}

/// 画布命中检测：返回 `(优先级, 归一化距离)` 最优的对象；`None` = 无可选对象。
///
/// - 全程使用**逻辑 pt**（`viewport_pt` 为画布逻辑尺寸，不乘像素密度），
///   距离与命中半径同单位，任何 DPI 下判定手感一致；
/// - 归一化距离 = 距离 / 命中半径（≤ 1 才可选中）；优先级：点类高于线类；
/// - **虚（复）对象、零对象与不可见对象不参与**——点击空白不会选中虚交点等。
pub(crate) fn pick(
    monkey: &Monkey,
    plotter: &Plotter,
    viewport_pt: [f32; 2],
    pos_ndc: [f64; 2],
    mask: Option<KindMask>,
) -> Option<crate::monkey::ObjectId> {
    if monkey.solved.len() != monkey.stmts().len() {
        return None;
    }
    if viewport_pt[0] <= 0.0 || viewport_pt[1] <= 0.0 {
        return None;
    }
    let w = f64::from(viewport_pt[0]);
    let h = f64::from(viewport_pt[1]);
    let aspect = w / h;
    let view = plotter.view();
    let (h_mat, h_inv) = match view {
        ViewProjection::Projective(cam) => cam.ndc_transforms(aspect),
        ViewProjection::Compact(_) => (Mat3F64::IDENTITY, Mat3F64::IDENTITY),
    };

    let mut best: Option<(u8, f64, crate::monkey::ObjectId)> = None;
    for (i, stmt) in monkey.stmts().iter().enumerate() {
        let o = &monkey.solved[i].object;
        if o.is_zero() || !o.is_real() || !stmt.style.visible {
            continue;
        }
        let kind = stmt.method.def().outs[stmt.out_index as usize];
        if mask.is_some_and(|m| !m.contains(kind)) {
            continue;
        }
        let d = match view {
            ViewProjection::Projective(_) => dist_to_object(o, &h_mat, &h_inv, w, h, pos_ndc),
            ViewProjection::Compact(cam) => {
                dist_to_object_compact(o, cam, aspect, w, h, pos_ndc)
            }
        };
        if let Some(d) = d {
            let norm = d / hit_radius(kind, &stmt.style);
            if norm > 1.0 {
                continue;
            }
            let prio = pick_priority(kind);
            if best.map_or(true, |(bp, bn, _)| (prio, norm) < (bp, bn)) {
                best = Some((prio, norm, stmt.id));
            }
        }
    }
    best.map(|(_, _, id)| id)
}

fn ndc_in_view(view: &ViewProjection, ndc: [f64; 2], aspect: f64) -> bool {
    match view {
        ViewProjection::Projective(_) => ndc[0].abs() <= 1.05 && ndc[1].abs() <= 1.05,
        ViewProjection::Compact(_) => {
            let [rx, ry] = disk_ndc_radii(aspect);
            let u = ndc[0] / rx.max(1e-12);
            let v = ndc[1] / ry.max(1e-12);
            u * u + v * v <= 0.97 * 0.97
        }
    }
}

/// 点距离（像素）。投影到 NDC 无穷远（`w≈0`）的点不可选。
fn dist_to_dot(d: &Dot, h: &Mat3F64, w: f64, h_px: f64, pos: [f64; 2]) -> Option<f64> {
    let p = h.mul_vec(normalized_dot_re(d)?);
    if p[2].abs() <= 1e-12 {
        return None;
    }
    let nx = p[0] / p[2];
    let ny = p[1] / p[2];
    let dx = (nx - pos[0]) * 0.5 * w;
    let dy = (ny - pos[1]) * 0.5 * h_px;
    Some((dx * dx + dy * dy).sqrt())
}

/// 直线距离（像素）：NDC 系数 `a·x+b·y+c=0` 的精确垂距 + 垂足落点校验。
fn dist_to_line(l_ndc: [f64; 3], w: f64, h_px: f64, pos: [f64; 2]) -> Option<f64> {
    let [a, b, c] = l_ndc;
    let ab2 = a * a + b * b;
    if ab2 < 1e-24 {
        return None;
    }
    let v = a * pos[0] + b * pos[1] + c;
    let den = ((2.0 * a / w).powi(2) + (2.0 * b / h_px).powi(2)).sqrt();
    let d = v.abs() / den;
    // 垂足须落在视口附近（屏幕外的无限延伸直线不可点中）
    let fx = pos[0] - a * v / ab2;
    let fy = pos[1] - b * v / ab2;
    if fx.abs() > 1.05 || fy.abs() > 1.05 {
        return None;
    }
    Some(d)
}

/// 圆锥曲线距离（像素）：与片元着色器一致的一阶距离 `|q(p)| / |grad|`。
fn dist_to_conic(c: &Conic, h_inv: &Mat3F64, w: f64, h_px: f64, pos: [f64; 2]) -> Option<f64> {
    let q = c.try_to_3x3f64(1e-12)?;
    let qn = h_inv.transpose().mul_mat(&Mat3F64 { m: q }).mul_mat(h_inv);
    let x = pos[0];
    let y = pos[1];
    let val = qn.m[0][0] * x * x
        + 2.0 * qn.m[0][1] * x * y
        + qn.m[1][1] * y * y
        + 2.0 * qn.m[0][2] * x
        + 2.0 * qn.m[1][2] * y
        + qn.m[2][2];
    let gx = 2.0 * (qn.m[0][0] * x + qn.m[0][1] * y + qn.m[0][2]);
    let gy = 2.0 * (qn.m[0][1] * x + qn.m[1][1] * y + qn.m[1][2]);
    let den = ((gx * 2.0 / w).powi(2) + (gy * 2.0 / h_px).powi(2)).sqrt();
    if den < 1e-12 {
        return None;
    }
    Some(val.abs() / den)
}

/// 压缩视图下各类型到鼠标的像素距离。
fn dist_to_object_compact(
    o: &GeoObject,
    cam: &CompactCamera,
    aspect: f64,
    w: f64,
    h_px: f64,
    pos: [f64; 2],
) -> Option<f64> {
    match o {
        GeoObject::Dot(d) => dist_to_dot_compact(d, cam, aspect, w, h_px, pos),
        GeoObject::Line(l) => dist_to_line_compact(l.to_3f64(), cam, aspect, w, h_px, pos),
        GeoObject::Conic(c) => dist_to_conic_compact(c, cam, aspect, w, h_px, pos),
        GeoObject::Ddot(dd) => min_opt(
            dist_to_dot_compact(&dd.p(), cam, aspect, w, h_px, pos),
            dist_to_dot_compact(&dd.q(), cam, aspect, w, h_px, pos),
        ),
        GeoObject::XLine(xl) => min_opt(
            dist_to_line_compact(xl.lm().to_3f64(), cam, aspect, w, h_px, pos),
            dist_to_line_compact(xl.ln().to_3f64(), cam, aspect, w, h_px, pos),
        ),
        GeoObject::DXLine(dxl) => {
            let mut d = None;
            for l in [
                dxl.xlm().lm(),
                dxl.xlm().ln(),
                dxl.xln().lm(),
                dxl.xln().ln(),
            ] {
                d = min_opt(
                    d,
                    dist_to_line_compact(l.to_3f64(), cam, aspect, w, h_px, pos),
                );
            }
            d
        }
        GeoObject::Qdot(q) => {
            let (d1, d2) = (q.ddot_1(), q.ddot_2());
            let mut d = None;
            for p in [d1.p(), d1.q(), d2.p(), d2.q()] {
                d = min_opt(d, dist_to_dot_compact(&p, cam, aspect, w, h_px, pos));
            }
            d
        }
        GeoObject::Tdot(t) => {
            let mut d = None;
            for p in t.dots() {
                d = min_opt(d, dist_to_dot_compact(&p, cam, aspect, w, h_px, pos));
            }
            d
        }
        GeoObject::TLine(tl) => {
            let mut d = None;
            for l in tl.lines() {
                d = min_opt(
                    d,
                    dist_to_line_compact(l.to_3f64(), cam, aspect, w, h_px, pos),
                );
            }
            d
        }
        GeoObject::Tcir(tc) => {
            let mut d = None;
            for c in tc.circles() {
                d = min_opt(d, dist_to_conic_compact(&c, cam, aspect, w, h_px, pos));
            }
            d
        }
        GeoObject::Bool(_) | GeoObject::Float(_) => None,
    }
}

fn dist_to_dot_compact(
    d: &Dot,
    cam: &CompactCamera,
    aspect: f64,
    w: f64,
    h_px: f64,
    pos: [f64; 2],
) -> Option<f64> {
    let [nx, ny] = cam.world_hom_to_ndc(d.to_3f64(), aspect)?;
    let dx = (nx - pos[0]) * 0.5 * w;
    let dy = (ny - pos[1]) * 0.5 * h_px;
    Some((dx * dx + dy * dy).sqrt())
}

fn dist_to_line_compact(
    l: [f64; 3],
    cam: &CompactCamera,
    aspect: f64,
    w: f64,
    h_px: f64,
    pos: [f64; 2],
) -> Option<f64> {
    let (p, dpdx, dpdy) =
        cam.ndc_to_world_hom_with_deriv(pos, aspect, [w as f32, h_px as f32])?;
    let val = l[0] * p[0] + l[1] * p[1] + l[2] * p[2];
    let gx = l[0] * dpdx[0] + l[1] * dpdx[1] + l[2] * dpdx[2];
    let gy = l[0] * dpdy[0] + l[1] * dpdy[1] + l[2] * dpdy[2];
    let den = (gx * gx + gy * gy).sqrt();
    (den > 1e-12).then_some(val.abs() / den)
}

fn dist_to_conic_compact(
    c: &Conic,
    cam: &CompactCamera,
    aspect: f64,
    w: f64,
    h_px: f64,
    pos: [f64; 2],
) -> Option<f64> {
    let q = Mat3F64 {
        m: c.try_to_3x3f64(1e-12)?,
    };
    let (p, dpdx, dpdy) =
        cam.ndc_to_world_hom_with_deriv(pos, aspect, [w as f32, h_px as f32])?;
    let qp = q.mul_vec(p);
    let val = p[0] * qp[0] + p[1] * qp[1] + p[2] * qp[2];
    let gx = 2.0 * (dpdx[0] * qp[0] + dpdx[1] * qp[1] + dpdx[2] * qp[2]);
    let gy = 2.0 * (dpdy[0] * qp[0] + dpdy[1] * qp[1] + dpdy[2] * qp[2]);
    let den = (gx * gx + gy * gy).sqrt();
    (den > 1e-12).then_some(val.abs() / den)
}

/// 各类型到点击位置的距离（像素）；`None` = 不可选。
fn dist_to_object(
    o: &GeoObject,
    h: &Mat3F64,
    h_inv: &Mat3F64,
    w: f64,
    h_px: f64,
    pos: [f64; 2],
) -> Option<f64> {
    match o {
        GeoObject::Dot(d) => dist_to_dot(d, h, w, h_px, pos),
        GeoObject::Line(l) => dist_to_line(h_inv.mul_cov(l.to_3f64()), w, h_px, pos),
        GeoObject::Conic(c) => dist_to_conic(c, h_inv, w, h_px, pos),
        GeoObject::Ddot(dd) => min_opt(
            dist_to_dot(&dd.p(), h, w, h_px, pos),
            dist_to_dot(&dd.q(), h, w, h_px, pos),
        ),
        GeoObject::XLine(xl) => min_opt(
            dist_to_line(h_inv.mul_cov(xl.lm().to_3f64()), w, h_px, pos),
            dist_to_line(h_inv.mul_cov(xl.ln().to_3f64()), w, h_px, pos),
        ),
        GeoObject::DXLine(dxl) => {
            let mut d = None;
            for l in [
                dxl.xlm().lm(),
                dxl.xlm().ln(),
                dxl.xln().lm(),
                dxl.xln().ln(),
            ] {
                d = min_opt(d, dist_to_line(h_inv.mul_cov(l.to_3f64()), w, h_px, pos));
            }
            d
        }
        GeoObject::Qdot(q) => {
            let (d1, d2) = (q.ddot_1(), q.ddot_2());
            let mut d = None;
            for p in [d1.p(), d1.q(), d2.p(), d2.q()] {
                d = min_opt(d, dist_to_dot(&p, h, w, h_px, pos));
            }
            d
        }
        GeoObject::Tdot(t) => {
            let mut d = None;
            for p in t.dots() {
                d = min_opt(d, dist_to_dot(&p, h, w, h_px, pos));
            }
            d
        }
        GeoObject::TLine(tl) => {
            let mut d = None;
            for l in tl.lines() {
                d = min_opt(d, dist_to_line(h_inv.mul_cov(l.to_3f64()), w, h_px, pos));
            }
            d
        }
        GeoObject::Tcir(tc) => {
            let mut d = None;
            for c in tc.circles() {
                d = min_opt(d, dist_to_conic(&c, h_inv, w, h_px, pos));
            }
            d
        }
        GeoObject::Bool(_) | GeoObject::Float(_) => None,
    }
}

#[inline]
fn min_opt(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试用视图态。
    fn view(selected: Option<ObjectId>) -> crate::monkey::view::ViewState<'static> {
        crate::monkey::view::ViewState {
            selected,
            highlighted: &[],
            hovered: None,
            focus: None,
        }
    }
    use crate::monkey::ObjectId;
    use crate::pakoo_forest::geo::Dot;

    fn sample() -> Monkey {
        let mut monkey =
            Monkey::from_dsl(include_str!("../../tests/fixtures/sample.gmk3")).expect("样例应解析成功");
        monkey.solve();
        monkey
    }

    #[test]
    fn compact_view_pick_and_labels_use_projection() {
        use crate::canvas::projection::{ViewData, ViewKind};

        let mut m = Monkey::from_dsl(
            "a: d_xy_f_f 1 1\nb: d_xy_f_f 2 0\nl: l_join_d_d a b\nc: c_circle_cp_d_d a b\n",
        )
        .expect("解析成功");
        m.solve();
        let mut plotter = Plotter::new();
        let mut vd = ViewData::default_for(ViewKind::Compact);
        vd.normal = [0.0, 0.35, -0.94];
        plotter.load_view(&vd);

        let a = m.id_of("a").unwrap();
        let dot = crate::pakoo_forest::geo::Dot::from_affine_f64(1.0, 1.0);
        let ndc = plotter.world_dot_to_ndc(&dot, 4.0 / 3.0).unwrap();
        assert_eq!(m.pick(&plotter, [800.0, 600.0], ndc), Some(a));

        // 线 shader / 拾取使用同一投影：线上非端点处应能选中直线。
        let mid = crate::pakoo_forest::geo::Dot::from_affine_f64(1.5, 0.5);
        let ndc = plotter.world_dot_to_ndc(&mid, 4.0 / 3.0).unwrap();
        let l = m.id_of("l").unwrap();
        assert_eq!(
            m.pick_filtered(
                &plotter,
                [800.0, 600.0],
                ndc,
                crate::monkey::view::KindMask::of(crate::monkey::GeoKind::Line),
            ),
            Some(l)
        );

        // 圆：(x-1)^2 + (y-1)^2 = 1；取非已有点的曲线上点测试圆锥曲线拾取。
        let c = m.id_of("c").unwrap();
        let on_circle =
            crate::pakoo_forest::geo::Dot::from_affine_f64(1.0, 1.0 + 2.0_f64.sqrt());
        let ndc = plotter.world_dot_to_ndc(&on_circle, 4.0 / 3.0).unwrap();
        assert_eq!(
            m.pick_filtered(
                &plotter,
                [800.0, 600.0],
                ndc,
                crate::monkey::view::KindMask::of(crate::monkey::GeoKind::Conic),
            ),
            Some(c)
        );

        let mut labels = Vec::new();
        m.collect_labels(
            &plotter,
            [800.0, 600.0],
            true,
            &crate::monkey::view::ViewState::default(),
            &mut labels,
        );
        assert!(labels.iter().any(|l| l.text == "a"), "压缩视图集合点标签");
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
    fn degenerate_objects_not_drawn() {
        let mut monkey = Monkey::from_dsl(
            "a: d_xy_f_f 0 0\nb: d_xy_f_f 0 0\nl: l_join_d_d a b\nc: d_xy_f_f 1 2\n",
        )
        .expect("解析成功");
        monkey.solve();
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false, &view(None));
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
            if o.is_zero() || !o.is_real() || !stmt.style.visible {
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
                GeoObject::Tdot(_) => exp_dots += 3,
                GeoObject::TLine(_) => exp_lines += 3,
                GeoObject::Tcir(_) => exp_conics += 3,
                GeoObject::Bool(_) | GeoObject::Float(_) => {}
            }
        }
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false, &view(None));
        assert_eq!(plotter.dots().0.len(), exp_dots);
        assert_eq!(plotter.d_dots().0.len(), exp_ddots);
        assert_eq!(plotter.lines().0.len(), exp_lines);
        assert_eq!(plotter.conics().0.len(), exp_conics);
        // 样例覆盖：f/g/xl2/tl 实线，dp2 实骈点；xl1/qp/dp1 为虚对象不绘制
        assert!(exp_lines >= 5, "样例覆盖实直线与复合类型：{exp_lines}");
        assert!(exp_ddots >= 1, "样例覆盖实骈点：{exp_ddots}");
    }

    #[test]
    fn hidden_objects_not_drawn() {
        let mut monkey =
            Monkey::from_dsl("a: d_xy_f_f 1 2 # hidden\nb: d_xy_f_f 3 4\n").expect("解析成功");
        monkey.solve();
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false, &view(None));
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
        monkey.collect_labels(
            &plotter,
            [800.0, 600.0],
            false,
            &view(None),
            &mut labels,
        );
        assert_eq!(labels.len(), 1);
        assert_eq!(labels[0].text, "a");
        assert_eq!(labels[0].kind, LabelKind::ObjectName);
        assert_eq!(labels[0].alpha, 1.0);
        assert_eq!(labels[0].offset_pt, LABEL_OFFSET_PT);
    }

    #[test]
    fn selected_line_draws_halo_first() {
        let mut monkey = Monkey::from_dsl("a: d_xy_f_f 1 1\nb: d_xy_f_f 2 3\nl: l_join_d_d a b\n")
            .expect("解析成功");
        monkey.solve();
        let id = monkey.id_of("l").unwrap();
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false, &view(Some(id)));
        let (lines, styles) = plotter.lines();
        assert_eq!(lines.len(), 2, "选中直线应先画光晕再画本体");
        assert!(styles[0].width_px > styles[1].width_px);
        assert_eq!(styles[0].width_px / styles[1].width_px, 5.0);
        assert!(styles[0].color[3] < styles[1].color[3]);
        // 光晕用主题衍生色（日间 alpha 0.35），不再只是本体色 ×0.3
        let halo_light = crate::monkey::theme::Palette::Atom.halo(false);
        assert!((styles[0].color[3] - halo_light[3]).abs() < 1e-6);
        assert_eq!(styles[0].color[0..3], halo_light[0..3]);

        // 夜间光晕更亮更不透明
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, true, &view(Some(id)));
        let (_, styles) = plotter.lines();
        let halo_dark = crate::monkey::theme::Palette::Atom.halo(true);
        assert!((styles[0].color[3] - halo_dark[3]).abs() < 1e-6);
        assert_eq!(styles[0].color[0..3], halo_dark[0..3]);
    }

    #[test]
    fn selected_conic_draws_halo_first() {
        let mut monkey =
            Monkey::from_dsl("a: d_xy_f_f 0 0\nb: d_xy_f_f 2 0\nc: c_circle_cp_d_d a b\n")
                .expect("解析成功");
        monkey.solve();
        let id = monkey.id_of("c").unwrap();
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false, &view(Some(id)));
        let (conics, styles) = plotter.conics();
        assert_eq!(conics.len(), 2);
        assert!(styles[0].width_px > styles[1].width_px);
        assert!(styles[0].color[3] < styles[1].color[3]);
    }

    #[test]
    fn unselected_line_draws_once() {
        let mut monkey = Monkey::from_dsl("a: d_xy_f_f 1 1\nb: d_xy_f_f 2 3\nl: l_join_d_d a b\n")
            .expect("解析成功");
        monkey.solve();
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false, &view(None));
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
        monkey.draw(&mut plotter, false, &view(None));
        assert_eq!(plotter.lines().0.len(), 2, "交叉直线绘制为两条直线");

        // 合点（椭圆顶点）→ 4 个点
        let mut monkey2 = Monkey::from_dsl(
            "o: d_xy_f_f 0 0\np: d_xy_f_f 3 0\nq2: d_xy_f_f 0 1\nc: c_conic_cde_d_d_d o p q2\nqd: qd_vertices_c c\n",
        )
        .expect("解析成功");
        monkey2.solve();
        assert!(
            matches!(monkey2.value_of(ObjectId(9)).unwrap(), GeoObject::Qdot(_)),
            "顶点是四点形"
        );
        assert!(
            monkey2.value_of(ObjectId(9)).unwrap().is_real(),
            "椭圆顶点为实四点形"
        );
        let mut plotter2 = Plotter::new();
        monkey2.draw(&mut plotter2, false, &view(None));
        assert_eq!(plotter2.dots().0.len(), 3 + 4, "o、p、q2 三点 + 四点形四点");

        // 一对交叉直线（实四点形的骈交叉直线）→ 4 条直线
        let mut monkey3 = Monkey::from_dsl(
            "o: d_xy_f_f 0 0\np: d_xy_f_f 3 0\nq2: d_xy_f_f 0 1\nc: c_conic_cde_d_d_d o p q2\nqd: qd_vertices_c c\ndx: dx_cross_qd qd\n",
        )
        .expect("解析成功");
        monkey3.solve();
        assert!(
            matches!(
                monkey3.value_of(ObjectId(10)).unwrap(),
                GeoObject::DXLine(_)
            ),
            "骈交叉直线是一对交叉直线"
        );
        assert!(
            monkey3.value_of(ObjectId(10)).unwrap().is_real(),
            "实四点形的骈交叉直线为实"
        );
        let mut plotter3 = Plotter::new();
        monkey3.draw(&mut plotter3, false, &view(None));
        assert_eq!(plotter3.lines().0.len(), 4, "一对交叉直线绘制为四条直线");
    }

    #[test]
    fn selected_compound_draws_halo() {
        // 选中交叉直线：每条线先画光晕再画本体（共 4 条）
        let mut monkey = Monkey::from_dsl(
            "o: d_xy_f_f 0 0\np: d_xy_f_f 3 0\nc: c_circle_cp_d_d o p\ne: d_xy_f_f 5 5\nt: x_tangent_d_c e c\n",
        )
        .expect("解析成功");
        monkey.solve();
        let id = monkey.id_of("t").unwrap();
        assert_eq!(id, ObjectId(9));
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false, &view(Some(id)));
        let (lines, styles) = plotter.lines();
        assert_eq!(lines.len(), 4, "选中交叉直线先光晕后本体");
        // 前两条是光晕（更宽更淡）
        assert!(styles[0].width_px > styles[2].width_px);
        assert!(styles[0].color[3] < styles[2].color[3]);
    }

    #[test]
    fn selected_ddot_marks_both_points() {
        let mut monkey =
            Monkey::from_dsl("o: d_xy_f_f 0 0\np: d_xy_f_f 3 0\nc: c_circle_cp_d_d o p\nf: l_join_d_d o p\ndd: dd_ins_c_l c f\n")
                .expect("解析成功");
        monkey.solve();
        let id = monkey.id_of("dd").unwrap();
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false, &view(Some(id)));
        let (_, ddot_styles) = plotter.d_dots();
        assert_eq!(ddot_styles.len(), 1);
        assert!(ddot_styles[0].selected, "骈点选中态传入绘制");
        assert_eq!(plotter.d_dot_wave_count(), 1, "选中骈点应提交一条波浪");
    }

    #[test]
    fn selected_qdot_draws_two_waves() {
        let mut monkey = Monkey::from_dsl(
            "a: d_xy_f_f -2 0\nb: d_xy_f_f 2 0\nc: d_xy_f_f 0 2\nd: d_xy_f_f 0 -2\nq: qd_d4_d_d_d_d a b c d\n",
        )
        .expect("解析成功");
        monkey.solve();
        let id = monkey.id_of("q").unwrap();
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false, &view(Some(id)));
        assert_eq!(
            plotter.d_dot_wave_count(),
            2,
            "选中合点应为其两个骈点各提交一条波浪"
        );

        let mut unselected = Plotter::new();
        monkey.draw(&mut unselected, false, &view(None));
        assert_eq!(unselected.d_dot_wave_count(), 0, "未选中合点不提交波浪");
    }

    #[test]
    fn selected_tdot_draws_three_waves() {
        let mut monkey = Monkey::from_dsl(
            "a: d_xy_f_f -2 0\nb: d_xy_f_f 2 0\nc: d_xy_f_f 0 2\nt: td_d_d_d a b c\n",
        )
        .expect("解析成功");
        monkey.solve();
        let id = monkey.id_of("t").unwrap();
        let mut plotter = Plotter::new();
        monkey.draw(&mut plotter, false, &view(Some(id)));
        assert_eq!(
            plotter.d_dot_wave_count(),
            3,
            "选中汆点应为其三条边各提交一条波浪"
        );

        let mut unselected = Plotter::new();
        monkey.draw(&mut unselected, false, &view(None));
        assert_eq!(unselected.d_dot_wave_count(), 0, "未选中汆点不提交波浪");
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

    // ------------------------------------------------------------------
    // 命中检测
    // ------------------------------------------------------------------

    /// 默认相机（center=(0,0), half_height=4, viewport 800x600）下世界点 → NDC。
    fn ndc_of(x: f64, y: f64) -> [f64; 2] {
        let aspect = 800.0 / 600.0;
        [x / (4.0 * aspect), y / 4.0]
    }

    #[test]
    fn triangle_types_draw_component_primitives() {
        let mut m = Monkey::from_dsl(
            "a: d_xy_f_f 0 0\nb: d_xy_f_f 4 0\nc: d_xy_f_f 0 3\
             \nt: td_d_d_d a b c\ns: tl_sides_td t\no: d_centroid_td t\ncc: c_circumcircle_td t\n",
        )
        .expect("解析成功");
        m.solve();
        let mut plotter = Plotter::new();
        m.draw(&mut plotter, false, &view(None));
        // a/b/c + 汆点三顶点 + 重心
        assert_eq!(plotter.dots().0.len(), 7);
        // 汆线三边
        assert_eq!(plotter.lines().0.len(), 3);
        // 外接圆
        assert_eq!(plotter.conics().0.len(), 1);
    }

    #[test]
    fn pick_hits_triangle_vertex_with_point_priority() {
        // 三条线的交点 (2,2) 不在任何输入点上；汆点应优先于两条直线被选中。
        let mut m = Monkey::from_dsl(
            "a: d_xy_f_f 0 0\nb: d_xy_f_f 1 1\nc: d_xy_f_f 2 0\nd: d_xy_f_f 2 1\
             \ne: d_xy_f_f 0 3\nf: d_xy_f_f 1 3\
             \nl1: l_join_d_d a b\nl2: l_join_d_d c d\nl3: l_join_d_d e f\
             \ntl: tl_l_l_l l1 l2 l3\ntd: td_vertices_tl tl\n",
        )
        .expect("解析成功");
        m.solve();
        let plotter = Plotter::new();
        let id = m.id_of("td").unwrap();
        assert_eq!(m.pick(&plotter, [800.0, 600.0], ndc_of(2.0, 2.0)), Some(id));
    }

    #[test]
    fn tcir_draws_three_conics() {
        let mut m = Monkey::from_dsl(
            "a: d_xy_f_f 0 0\nb: d_xy_f_f 4 0\nc: d_xy_f_f 0 3\
             \nt: td_d_d_d a b c\ns: tc_excircles_td t\ni: c_incircle_td t\n",
        )
        .expect("解析成功");
        m.solve();
        let mut plotter = Plotter::new();
        m.draw(&mut plotter, false, &view(None));
        assert_eq!(plotter.dots().0.len(), 6);
        assert_eq!(plotter.conics().0.len(), 4, "三旁切圆 + 内切圆");
    }

    #[test]
    fn pick_hits_nearest_dot() {
        let mut m = Monkey::from_dsl("a: d_xy_f_f 1 1\nb: d_xy_f_f 5 5\n").unwrap();
        m.solve();
        let plotter = Plotter::new();
        assert_eq!(
            m.pick(&plotter, [800.0, 600.0], ndc_of(1.0, 1.0)),
            Some(ObjectId(5))
        );
        assert_eq!(
            m.pick(&plotter, [800.0, 600.0], ndc_of(5.0, 5.0)),
            Some(ObjectId(6))
        );
    }

    #[test]
    fn pick_hits_line() {
        // 竖直线 x=0（过 (0,0),(0,4)）。点击 (0,2) 距离线为 0，距离两点各 2。
        let mut m =
            Monkey::from_dsl("a: d_xy_f_f 0 0\nb: d_xy_f_f 0 4\nl: l_join_d_d a b\n").unwrap();
        m.solve();
        let plotter = Plotter::new();
        assert_eq!(
            m.pick(&plotter, [800.0, 600.0], ndc_of(0.0, 2.0)),
            Some(ObjectId(7))
        );
    }

    #[test]
    fn pick_hits_conic() {
        // 圆 center=(0,0) r=2。点击 (0,2) 在圆上：距离 c=0，o=2，p≈2.8 → 选 c
        let mut m =
            Monkey::from_dsl("o: d_xy_f_f 0 0\np: d_xy_f_f 2 0\nc: c_circle_cp_d_d o p\n").unwrap();
        m.solve();
        let plotter = Plotter::new();
        assert_eq!(
            m.pick(&plotter, [800.0, 600.0], ndc_of(0.0, 2.0)),
            Some(ObjectId(7))
        );
    }

    #[test]
    fn pick_dot_wins_over_line_it_lies_on() {
        // 点 a 在直线 l 上：点击 a 的位置应选中 a（点优先级高于线）
        let mut m =
            Monkey::from_dsl("a: d_xy_f_f 0 0\nb: d_xy_f_f 0 2\nl: l_join_d_d a b\n").unwrap();
        m.solve();
        let plotter = Plotter::new();
        assert_eq!(
            m.pick(&plotter, [800.0, 600.0], ndc_of(0.0, 0.0)),
            Some(ObjectId(5))
        );
        // b 也在线上
        assert_eq!(
            m.pick(&plotter, [800.0, 600.0], ndc_of(0.0, 2.0)),
            Some(ObjectId(6))
        );
    }

    #[test]
    fn pick_none_when_all_beyond_threshold() {
        let mut m = Monkey::from_dsl("a: d_xy_f_f 0 0\n").unwrap();
        m.solve();
        let plotter = Plotter::new();
        assert_eq!(m.pick(&plotter, [800.0, 600.0], ndc_of(100.0, 100.0)), None);
    }

    #[test]
    fn tiny_scale_point_renders_and_picks_like_normalized_point() {
        // 内核交点/垂心等的齐次向量不做归一化；退化附近向量范数可降到 1e-14 以下，
        // 但射影点本身仍在画面内，绘制与拾取必须对整体缩放不变。
        let tiny = Dot::from_f64s(1.0e-14, -0.7e-14, 1.0e-14);
        let normal = Dot::from_affine_f64(1.0, -0.7);
        let mut plotter = Plotter::new();
        plotter.draw_dot(tiny);
        let data = plotter.prepare_draw_data([800.0, 600.0], 1.0);
        assert_eq!(data.point_instances.len(), 1, "极小齐次尺度的有效点不应被丢弃");
        let center = data.point_instances[0].center_ndc;
        assert!(center[0].is_finite() && center[1].is_finite());

        let aspect = 800.0 / 600.0;
        let (h, _) = plotter.projective_camera().unwrap().ndc_transforms(aspect);
        let pos = [f64::from(center[0]), f64::from(center[1])];
        let d_tiny = dist_to_dot(&tiny, &h, 800.0, 600.0, pos).expect("应能计算拾取距离");
        let d_normal =
            dist_to_dot(&normal, &h, 800.0, 600.0, pos).expect("归一化点应能计算拾取距离");
        assert!(d_tiny < 1e-3, "d_tiny={d_tiny}");
        assert!((d_tiny - d_normal).abs() < 1e-3, "缩放不应改变拾取位置");
    }

    #[test]
    fn parabola_explore_orthocenter_near_tangent_collision_stays_valid() {
        let mut m = Monkey::from_dsl(include_str!("../../examples/parabola_explore.gmk3"))
            .expect("parabola_explore 应可解析");
        // 用户报告的位置：d4 极靠近固定切线参数 d5=2.2460744484731503。
        m.solve_at(2.2422292473359278);
        let d7 = m.id_of("d7").expect("应有 d7");
        let GeoObject::Dot(dot) = *m.value_of(d7).unwrap() else {
            panic!("d7 应为点");
        };
        assert!(!dot.is_zero());
        let scale = dot
            .to_3f64()
            .iter()
            .map(|v| v.abs())
            .fold(0.0_f64, f64::max);
        assert!(scale >= 0.5 && scale <= 2.0, "代数公式应返回规范尺度，scale={scale}");
        let (x, y) = dot.to_affine_f64().expect("有限垂心");
        assert!(
            (x - 1.9102932028798343).abs() < 1e-9 && (y - 1.7988088998108223).abs() < 1e-9,
            "d7=({x}, {y})"
        );
        let plotter = Plotter::new();
        let ndc = plotter
            .world_dot_to_ndc(&dot, 800.0 / 600.0)
            .expect("有效点应可投影");
        assert!(ndc[0].is_finite() && ndc[1].is_finite());
        let mut p2 = Plotter::new();
        p2.draw_dot(dot);
        let data = p2.prepare_draw_data([800.0, 600.0], 1.0);
        assert_eq!(data.point_instances.len(), 1);
    }

    #[test]
    fn pick_point_at_infinity_under_tilt() {
        // 倾斜视角下，无穷远点投影到有限 NDC，应可被命中
        let mut m = Monkey::from_dsl(
            "a: d_xy_f_f 0 0\nb: d_xy_f_f 0 1\nl: l_join_d_d a b\ninf: d_inf_l l\n",
        )
        .unwrap();
        m.solve();
        // 隐藏直线（其影像与无穷远点重合，避免遮挡）
        let mut hidden = crate::monkey::theme::StyleSpec::default_for(crate::monkey::GeoKind::Line);
        hidden.visible = false;
        m.set_style(m.id_of("l").unwrap(), hidden).unwrap();
        let mut plotter = Plotter::new();
        // 沿 y 方向倾斜，使 y 方向无穷远点进入画面（测试用独立矩阵，
        // 不依赖「前视视角」预设的具体强度）
        plotter.projective_camera_mut().unwrap().proj_matrix = Mat3F64 {
            m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.6, 1.0]],
        };
        let aspect = 800.0 / 600.0;
        let (h, _) = plotter.projective_camera().unwrap().ndc_transforms(aspect);
        let inf_id = m.id_of("inf").unwrap();
        let GeoObject::Dot(d) = m.value_of(inf_id).unwrap() else {
            panic!("inf 应为点");
        };
        let p = h.mul_vec(d.to_3f64());
        let ndc = [p[0] / p[2], p[1] / p[2]];
        assert!(
            ndc[0].is_finite() && ndc[1].is_finite() && ndc[0].abs() <= 1.2 && ndc[1].abs() <= 1.2,
            "无穷远点倾斜后应可见：{ndc:?}"
        );
        assert_eq!(m.pick(&plotter, [800.0, 600.0], ndc), Some(inf_id));
    }

    #[test]
    fn pick_ddot_selects_whole_pair() {
        // 圆∩x轴 = (±2,0)。隐藏源对象后点击 (-2,0) 命中骈点（点一个点选中整个骈点）
        let mut m = Monkey::from_dsl(
            "o: d_xy_f_f 0 0\np: d_xy_f_f 2 0\nc: c_circle_cp_d_d o p\nf: l_join_d_d o p\ndd: dd_ins_c_l c f\n",
        )
        .unwrap();
        m.solve();
        let mut hidden_c =
            crate::monkey::theme::StyleSpec::default_for(crate::monkey::GeoKind::Conic);
        hidden_c.visible = false;
        m.set_style(m.id_of("c").unwrap(), hidden_c).unwrap();
        let mut hidden_l =
            crate::monkey::theme::StyleSpec::default_for(crate::monkey::GeoKind::Line);
        hidden_l.visible = false;
        m.set_style(m.id_of("f").unwrap(), hidden_l).unwrap();
        let plotter = Plotter::new();
        assert_eq!(
            m.pick(&plotter, [800.0, 600.0], ndc_of(-2.0, 0.0)),
            Some(ObjectId(9))
        );
    }

    #[test]
    fn pick_ignores_imaginary_objects() {
        // 两不相交的圆 → 复交点骈点；点击空白不应选中它
        let mut m = Monkey::from_dsl(
            "o: d_xy_f_f 0 0\np: d_xy_f_f 1 0\nc1: c_circle_cp_d_d o p\nq: d_xy_f_f 10 0\nr: d_xy_f_f 11 0\nc2: c_circle_cp_d_d q r\ndd: dd_ins_c_c c1 c2\n",
        )
        .unwrap();
        m.solve();
        let dd = m.value_of(m.id_of("dd").unwrap()).unwrap();
        assert!(!dd.is_real(), "两圆不相交应为虚骈点");
        let plotter = Plotter::new();
        // 两圆之间的空白 (5, 0)：距任何实对象都远 → None（修复前会选中虚骈点）
        assert_eq!(m.pick(&plotter, [800.0, 600.0], ndc_of(5.0, 0.0)), None);
        // 圆上实点仍可选中 c1
        assert_eq!(
            m.pick(&plotter, [800.0, 600.0], ndc_of(0.0, 1.0)),
            Some(ObjectId(7))
        );
    }

    #[test]
    fn pick_selects_projectively_real_line() {
        // 回归：样例里 tl（衍线）与 M 是"射影实但带全局复相位"的对象——
        // 之前 is_real 严格判定导致画得出但选不中
        let mut m = Monkey::from_dsl(include_str!("../../tests/fixtures/sample.gmk3")).unwrap();
        m.solve();
        let tl_id = m.id_of("tl").unwrap();
        assert!(m.value_of(tl_id).unwrap().is_real(), "tl 应为射影实直线");
        assert!(
            m.value_of(m.id_of("M").unwrap()).unwrap().is_real(),
            "M 应为射影实点"
        );

        // 相机对准样例区域，在 tl 的 NDC 影像上点击 → 命中 tl
        let mut plotter = Plotter::new();
        plotter.projective_camera_mut().unwrap().center = [4.0, 2.0];
        let aspect = 800.0 / 600.0;
        let (_, h_inv) = plotter.projective_camera().unwrap().ndc_transforms(aspect);
        let GeoObject::Line(l) = *m.value_of(tl_id).unwrap() else {
            panic!("tl 应为直线");
        };
        let l_ndc = h_inv.mul_cov(l.to_3f64());
        let Some((p0, p1)) = crate::canvas::camera::clip_line_to_ndc(l_ndc) else {
            panic!("tl 应穿过视口");
        };
        // 沿 tl 取偏离中点的位置，避免样例后加的对象在交点处抢占命中。
        let mid = [
            f64::from(p0[0]) + (f64::from(p1[0]) - f64::from(p0[0])) * 0.12,
            f64::from(p0[1]) + (f64::from(p1[1]) - f64::from(p0[1])) * 0.12,
        ];
        let picked = m
            .pick(&plotter, [800.0, 600.0], mid)
            .unwrap_or_else(|| panic!("应命中 tl 或与 tl 重合的直线"));
        let picked_obj = m.value_of(picked).unwrap();
        assert!(
            matches!(picked_obj, GeoObject::Line(_)) && picked_obj.is_real(),
            "命中的应是射影实直线"
        );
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
