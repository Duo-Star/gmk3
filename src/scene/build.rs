//! 场景构建：把解算结果、样式与瞬时表现态派生成绘制图元与标签。
//!
//! 只读 `Monkey` 的解算缓存；零对象/虚对象/不可见对象不提交；
//! 复合对象展开为基础图元，选中光晕/复合对象配对指示线与待定预览也在本层解析。

use crate::monkey::theme::{DOT_BASE_RADIUS_PX, LINE_BASE_WIDTH_PX, Shape, StyleSpec};
use crate::monkey::{GeoObject, Monkey};
use crate::pakoo_forest::geo::Ddot;
use crate::scene::frame::{SceneFrame, SceneInput};
use crate::scene::labels::{CanvasLabel, LabelAnchor, LabelKind, collect_canvas_labels};
use crate::scene::query::ndc_in_view;
use crate::scene::state::{Emphasis, ViewState};
use crate::scene::style::{ConicStyle, DdotStyle, DotShape, DotStyle, LineShape, LineStyle};
use crate::view::ViewKind;
use crate::view::complex::{
    AXIS_X_RE, AXIS_Y_RE, COMPLEX_AXIS_INDICATORS, ComplexAffine, ComplexCamera, ComplexFace,
    axis_indicator_color,
};
use crate::view::grid::MAJOR_EVERY;
use crate::view::projection::ViewProjection;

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
        // 复合对象配对指示线主笔画为 2.5 * style.size（沿用 GMK2 DPoint 波浪尺度）。
        wave_width_px: 2.5 * s.width,
    }
}

/// 按对象 id 派生稳定的油墨噪声相位（同一对象在拖动/重绘间保持不变）。
fn stroke_seed(id: u32) -> f32 {
    let mut x = id.wrapping_add(0x9E37_79B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x & 0x00FF_FFFF) as f32 / 16_777_216.0 * 48.0
}

/// 直线样式（dashed/dotted/hollow 渲染下一轮落地，数据先行）。
fn line_style(
    s: &StyleSpec,
    dark: bool,
    label: String,
    selected: bool,
    dim: bool,
    alpha_scale: f32,
    stroke_seed: f32,
) -> LineStyle {
    LineStyle {
        color: dimmed(s.color.resolve(dark), dim, alpha_scale),
        width_px: LINE_BASE_WIDTH_PX * s.width,
        shape: line_shape(s.shape),
        stroke_seed,
        ink: true,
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
    stroke_seed: f32,
) -> ConicStyle {
    ConicStyle {
        color: dimmed(s.color.resolve(dark), dim, alpha_scale),
        width_px: LINE_BASE_WIDTH_PX * s.width,
        shape: line_shape(s.shape),
        stroke_seed,
        ink: true,
        label,
        label_visible: s.label_visible,
        selected,
        visible: s.visible,
    }
}

/// 选中光晕（GeoGebra 风格）：更宽、主题化衍生色，垫在对象本身下层。
const SELECTED_HALO_WIDTH_MULT: f32 = 5.0;

/// 把解算结果追加到 `SceneFrame`（零对象/虚对象/不可见对象不绘制）。
///
/// 复合类型按组成它们的图元绘制：交叉直线 = 2 条直线、
/// 一对交叉直线 = 4 条直线、汆点 = 3 个点、汆线 = 3 条直线、
/// 汆圆 = 3 条圆锥曲线、合点 = 4 个点；
/// 合点与汆点选中时在对应点对之间绘制复合对象配对指示线。
/// 直线 / 圆锥曲线选中时先提交一层光晕（宽 ×5、用 [`Palette::halo`] 的
/// 主题衍生色），再提交对象本身——同缓冲按提交顺序绘制，光晕自然位于下层。
fn draw_into_inner(monkey: &Monkey, frame: &mut SceneFrame, dark: bool, view: &ViewState<'_>) {
    if !monkey.is_solved() {
        // 尚未 solve（或缓存失效）：不提交
        return;
    }
    for (i, stmt) in monkey.stmts().iter().enumerate() {
        let Some(object) = monkey.solved_object(i) else {
            continue;
        };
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
            frame,
            dark,
            object,
            &stmt.style,
            label,
            selected,
            dim,
            1.0,
            stroke_seed(stmt.id.0 as u32),
        );
    }
}

/// 复仿射视图：把非实点类对象（点 / 骈点 / 合点 / 汆点）的每个有限复仿射分点
/// 提交给复点渲染层。实对象仍由 `draw_into_inner` 提交并在实面绘制。
fn draw_complex_points_inner(
    monkey: &Monkey,
    frame: &mut SceneFrame,
    dark: bool,
    view: &ViewState<'_>,
) {
    if !monkey.is_solved() {
        return;
    }
    for (i, stmt) in monkey.stmts().iter().enumerate() {
        let Some(object) = monkey.solved_object(i) else {
            continue;
        };
        if object.is_zero() || object.is_real() || !stmt.style.visible {
            continue;
        }
        let dots: Vec<crate::pakoo_forest::geo::Dot> = match object {
            GeoObject::Dot(d) => vec![*d],
            GeoObject::Ddot(dd) => vec![dd.p(), dd.q()],
            GeoObject::Qdot(q) => {
                let d1 = q.ddot_1();
                let d2 = q.ddot_2();
                vec![d1.p(), d1.q(), d2.p(), d2.q()]
            }
            GeoObject::Tdot(t) => t.dots().to_vec(),
            _ => continue,
        };
        let emphasis = view.emphasis(stmt.id, object.kind());
        let selected = emphasis == Emphasis::Highlighted;
        let dim = emphasis == Emphasis::Dimmed;
        let main_color = stmt.style.color.resolve(dark);
        let halo_color = stmt.style.color.halo(dark);
        // 跨面辅助连线颜色：对象主色与选中光晕色之间的同名淡色。
        let guide_color = [
            (main_color[0] + halo_color[0]) * 0.5,
            (main_color[1] + halo_color[1]) * 0.5,
            (main_color[2] + halo_color[2]) * 0.5,
            (main_color[3] + halo_color[3]) * 0.5,
        ];
        for dot in dots {
            let Some(point) = ComplexAffine::from_dot(&dot) else {
                continue;
            };
            let ds = dot_style(&stmt.style, dark, String::new(), selected, dim, 1.0);
            frame.draw_complex_dot(point, ds, guide_color);
        }
        if selected {
            // 复合对象配对指示线：选中骈点/合点/汆点时按既有配对方式提交波浪；
            // 复仿射准备阶段会把每条分别投影到 X/Y 两个虚平面内，不跨面。
            let wave_style = ddot_style(&stmt.style, dark, String::new(), selected, dim, 1.0);
            match object {
                GeoObject::Ddot(dd) => {
                    frame.draw_complex_wave(*dd, wave_style);
                }
                GeoObject::Qdot(q) => {
                    frame.draw_complex_wave(q.ddot_1(), wave_style.clone());
                    frame.draw_complex_wave(q.ddot_2(), wave_style);
                }
                GeoObject::Tdot(t) => {
                    let [p, q, r] = t.dots();
                    for (a, b) in [(p, q), (q, r), (r, p)] {
                        frame.draw_complex_wave(
                            crate::pakoo_forest::geo::Ddot::new(a, b),
                            wave_style.clone(),
                        );
                    }
                }
                _ => {}
            }
        }
    }
}

/// 复仿射视图某面坐标轴名称。
fn complex_axis_name(face: ComplexFace, axis: usize) -> &'static str {
    if face == ComplexFace::Real {
        if axis == AXIS_X_RE { "X_re" } else { "Y_re" }
    } else if face == ComplexFace::X {
        if axis == AXIS_X_RE { "X_re" } else { "X_im" }
    } else if axis == AXIS_Y_RE {
        "Y_re"
    } else {
        "Y_im"
    }
}

/// 复仿射视图三面的坐标轴 / 刻度 / 对象名标签。
fn collect_complex_labels(
    monkey: &Monkey,
    cam: &ComplexCamera,
    view: &crate::view::ViewData,
    viewport_px: [f32; 2],
    pixels_per_point: f32,
    dark: bool,
    colors: &crate::scene::style::CanvasColors,
    state: &ViewState<'_>,
    out: &mut Vec<CanvasLabel>,
) {
    if viewport_px[0] <= 0.0 || viewport_px[1] <= 0.0 {
        return;
    }
    let aspect = f64::from(viewport_px[0]) / f64::from(viewport_px[1]);
    let ppp = f64::from(pixels_per_point.max(1e-3));
    let w_pt = f64::from(viewport_px[0]) / ppp;
    let h_pt = f64::from(viewport_px[1]) / ppp;
    let ndc_to_pt =
        |ndc: [f64; 2]| -> [f64; 2] { [(ndc[0] * 0.5 + 0.5) * w_pt, (0.5 - ndc[1] * 0.5) * h_pt] };

    // 1) 三面坐标轴名称与刻度数字。
    // 与普通视图一致：坐标轴在面外时，刻度数字仍贴在对应边缘显示；
    // 沿当前视口可见墙面范围生成，域内全部实色。
    for face in ComplexFace::ALL {
        let (ia, ib) = face.axes();
        let (ra, rb) = cam.face_visible_param_bounds(face, aspect);
        if ra[0] >= ra[1] || rb[0] >= rb[1] {
            continue;
        }
        let minor = cam.minor_grid_steps();
        let zero_b = cam.axis_to_norm(ib, 0.0);
        let zero_a = cam.axis_to_norm(ia, 0.0);
        let axis_b_visible = rb[0] <= zero_b && zero_b <= rb[1];
        let axis_a_visible = ra[0] <= zero_a && zero_a <= ra[1];
        let origin_visible = axis_a_visible && axis_b_visible;
        for axis in [ia, ib] {
            let (zero_fixed, other_visible, other_bounds, var_bounds) = if axis == ia {
                (zero_b, axis_b_visible, rb, ra)
            } else {
                (zero_a, axis_a_visible, ra, rb)
            };
            let fixed = zero_fixed.clamp(other_bounds[0], other_bounds[1]);
            let point_info = |t: f64| -> Option<([f64; 2], f32)> {
                let (a, b) = if axis == ia { (t, fixed) } else { (fixed, t) };
                let (ndc, fade) = cam.face_local_projection_info(face, a, b, aspect)?;
                (ndc[0].abs() <= 1.05 && ndc[1].abs() <= 1.05).then_some((ndc, fade))
            };
            if view.show_axes && other_visible {
                if let Some((ndc, fade)) = point_info(0.94) {
                    out.push(CanvasLabel {
                        pos_ndc: [ndc[0] as f32, ndc[1] as f32],
                        offset_pt: [5.0, -5.0],
                        anchor: LabelAnchor::BottomLeft,
                        text: complex_axis_name(face, axis).to_owned(),
                        // 仅三面坐标轴名称使用对应坐标轴颜色；轴线仍用主题坐标轴色。
                        color: axis_indicator_color(axis),
                        alpha: 0.95 * fade,
                        font_size_pt: 12.0,
                        kind: LabelKind::AxisName,
                    });
                }
            }
            if view.show_tick_labels {
                let major = minor[axis] * (MAJOR_EVERY as f64);
                let lo = cam.axis_from_norm(axis, var_bounds[0]);
                let hi = cam.axis_from_norm(axis, var_bounds[1]);
                if !(lo.is_finite() && hi.is_finite()) || major <= 0.0 {
                    continue;
                }
                // 刻度文字放在轴线的“负侧”（与普通视图下方/左侧习惯一致）；
                // 轴线在观测窗口外时改为贴在最近的边缘并向面内偏移。
                let other_span = (other_bounds[1] - other_bounds[0]).max(1e-9);
                let side = if !other_visible {
                    if zero_fixed < other_bounds[0] {
                        1.0
                    } else {
                        -1.0
                    }
                } else if fixed < other_bounds[0] + 0.12 * other_span {
                    1.0
                } else {
                    -1.0
                };
                let dir_pt = {
                    let p0 = if axis == ia {
                        ComplexCamera::face_local(face, 0.5, 0.5)
                    } else {
                        ComplexCamera::face_local(face, 0.5, 0.5)
                    };
                    let p1 = if axis == ia {
                        ComplexCamera::face_local(face, 0.5, 0.52)
                    } else {
                        ComplexCamera::face_local(face, 0.52, 0.5)
                    };
                    let a0 = cam.local_to_pt(p0, aspect, [w_pt as f32, h_pt as f32]);
                    let a1 = cam.local_to_pt(p1, aspect, [w_pt as f32, h_pt as f32]);
                    let dx = a1[0] - a0[0];
                    let dy = a1[1] - a0[1];
                    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
                    [dx / len, dy / len]
                };
                let offset_pt = [
                    (dir_pt[0] * side * 7.0) as f32,
                    (dir_pt[1] * side * 7.0) as f32,
                ];
                let anchor = if offset_pt[1].abs() >= offset_pt[0].abs() {
                    if offset_pt[1] > 0.0 {
                        LabelAnchor::TopCenter
                    } else {
                        LabelAnchor::BottomCenter
                    }
                } else if offset_pt[0] > 0.0 {
                    LabelAnchor::CenterLeft
                } else {
                    LabelAnchor::CenterRight
                };
                let k0 = (lo / major).ceil() as i64;
                let k1 = (hi / major).floor() as i64;
                if k1 - k0 > 200 {
                    continue;
                }
                let skip_zero = axis == ib && origin_visible;
                let span_eps = (var_bounds[1] - var_bounds[0]).abs() * 1e-9 + 1e-9;
                for k in k0..=k1 {
                    if skip_zero && k == 0 {
                        continue;
                    }
                    let val = k as f64 * major;
                    let t = cam.axis_to_norm(axis, val);
                    if t < var_bounds[0] - span_eps || t > var_bounds[1] + span_eps {
                        continue;
                    }
                    let Some((ndc, fade)) = point_info(t) else {
                        continue;
                    };
                    if fade <= 0.01 {
                        continue;
                    }
                    out.push(CanvasLabel {
                        pos_ndc: [ndc[0] as f32, ndc[1] as f32],
                        offset_pt,
                        anchor,
                        text: crate::scene::labels::format_tick_value(k, major, minor[axis]),
                        color: colors.tick_label,
                        alpha: 0.95 * fade,
                        font_size_pt: 10.5,
                        kind: LabelKind::AxisTick,
                    });
                }
            }
        }
    }

    // 1.5) 四条坐标轴指示轴的末端名称（颜色与指示线一致，始终显示）。
    for indicator in &COMPLEX_AXIS_INDICATORS {
        let end = cam.local_to_ndc(indicator.end, aspect);
        if !end[0].is_finite() || !end[1].is_finite() {
            continue;
        }
        // 用靠近末端的短段求屏幕方向，把轴名放在末端外侧。
        let back = [
            indicator.end[0] - 0.02 * (indicator.end[0] - indicator.start[0]),
            indicator.end[1] - 0.02 * (indicator.end[1] - indicator.start[1]),
            indicator.end[2] - 0.02 * (indicator.end[2] - indicator.start[2]),
        ];
        let prev = cam.local_to_ndc(back, aspect);
        let prev_pt = ndc_to_pt(prev);
        let end_pt = ndc_to_pt(end);
        let mut dx = end_pt[0] - prev_pt[0];
        let mut dy = end_pt[1] - prev_pt[1];
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        dx /= len;
        dy /= len;
        let offset_pt = [(dx * 8.0) as f32, (dy * 8.0) as f32];
        let anchor = if offset_pt[1].abs() >= offset_pt[0].abs() {
            if offset_pt[1] > 0.0 {
                LabelAnchor::TopCenter
            } else {
                LabelAnchor::BottomCenter
            }
        } else if offset_pt[0] > 0.0 {
            LabelAnchor::CenterLeft
        } else {
            LabelAnchor::CenterRight
        };
        out.push(CanvasLabel {
            pos_ndc: [end[0] as f32, end[1] as f32],
            offset_pt,
            anchor,
            text: indicator.name.to_owned(),
            color: indicator.color,
            alpha: 1.0,
            font_size_pt: 12.5,
            kind: LabelKind::AxisName,
        });
    }

    // 2) 对象名：每个点只显示一次，优先放在实面投影；若实面投影出界，则退到可见的虚面投影
    if !monkey.is_solved() {
        return;
    }
    for (i, stmt) in monkey.stmts().iter().enumerate() {
        let Some(object) = monkey.solved_object(i) else {
            continue;
        };
        if object.is_zero() || !stmt.style.visible || !stmt.style.label_visible {
            continue;
        }
        let GeoObject::Dot(dot) = object else {
            continue;
        };
        let Some(point) = ComplexAffine::from_dot(dot) else {
            continue;
        };
        let proj = cam.project_point_info(point, aspect);
        let picked = if point.is_real() {
            proj[0]
        } else {
            // 虚点不在实面绘制点，标签依附第一个可见的虚平面投影。
            proj[1].or(proj[2])
        };
        let Some((ndc, fade)) = picked else {
            continue;
        };
        if !ndc[0].is_finite() || !ndc[1].is_finite() || ndc[0].abs() > 1.05 || ndc[1].abs() > 1.05
        {
            continue;
        }
        let dim = state.emphasis(stmt.id, crate::monkey::GeoKind::Dot) == Emphasis::Dimmed;
        let alpha = if dim { DIM_ALPHA } else { 1.0 } * fade;
        if alpha <= 0.01 {
            continue;
        }
        out.push(CanvasLabel {
            pos_ndc: [ndc[0] as f32, ndc[1] as f32],
            offset_pt: LABEL_OFFSET_PT,
            anchor: LabelAnchor::BottomLeft,
            text: stmt.name.clone(),
            color: stmt.style.color.resolve(dark),
            alpha,
            font_size_pt: LABEL_FONT_SIZE_PT,
            kind: LabelKind::ObjectName,
        });
    }
}

/// 临时预览对象的不透明度：与正式对象同形但明显更淡，且无标签、不可拾取。
const PREVIEW_ALPHA: f32 = 0.55;

/// 把待定构造的临时预览输出画进场景帧（追加在正式对象之后）。
fn draw_previews_inner(frame: &mut SceneFrame, dark: bool, objects: &[GeoObject]) {
    for (index, object) in objects.iter().enumerate() {
        if object.is_zero()
            || !object.is_real()
            || matches!(object, GeoObject::Bool(_) | GeoObject::Float(_))
        {
            continue;
        }
        let mut style = StyleSpec::default_for(object.kind());
        style.label_visible = false;
        draw_object(
            frame,
            dark,
            object,
            &style,
            String::new(),
            false,
            false,
            PREVIEW_ALPHA,
            stroke_seed(index as u32 ^ 0xA5A5_5A5A),
        );
    }
}

/// 复仿射视图中的非实预览对象（如由复自由点构造出的复点）：
/// 与正式复点同样只提交到 X/Y 两虚面，使用预览低透明度。
fn draw_complex_previews_inner(frame: &mut SceneFrame, dark: bool, objects: &[GeoObject]) {
    for object in objects {
        if object.is_zero()
            || object.is_real()
            || matches!(object, GeoObject::Bool(_) | GeoObject::Float(_))
        {
            continue;
        }
        let dots: Vec<crate::pakoo_forest::geo::Dot> = match object {
            GeoObject::Dot(d) => vec![*d],
            GeoObject::Ddot(dd) => vec![dd.p(), dd.q()],
            GeoObject::Qdot(q) => {
                let d1 = q.ddot_1();
                let d2 = q.ddot_2();
                vec![d1.p(), d1.q(), d2.p(), d2.q()]
            }
            GeoObject::Tdot(t) => t.dots().to_vec(),
            _ => continue,
        };
        let mut style = StyleSpec::default_for(object.kind());
        style.label_visible = false;
        let ds = dot_style(&style, dark, String::new(), false, false, PREVIEW_ALPHA);
        for dot in dots {
            if let Some(point) = ComplexAffine::from_dot(&dot) {
                frame.draw_complex_dot(point, ds.clone(), ds.color);
            }
        }
    }
}

/// 绘制单个解算结果（正式对象与临时预览共用）。
#[allow(clippy::too_many_arguments)]
fn draw_object(
    frame: &mut SceneFrame,
    dark: bool,
    object: &GeoObject,
    style: &StyleSpec,
    label: String,
    selected: bool,
    dim: bool,
    alpha_scale: f32,
    stroke_seed: f32,
) {
    match object {
        GeoObject::Dot(d) => {
            frame.draw_dot_with(
                *d,
                dot_style(style, dark, label, selected, dim, alpha_scale),
            );
        }
        GeoObject::Ddot(dd) => {
            let ds = ddot_style(style, dark, label, selected, dim, alpha_scale);
            frame.draw_d_dot_with(*dd, ds.clone());
            if selected {
                frame.draw_d_dot_wave_with(*dd, ds);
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
                    stroke_seed,
                );
                halo.color = style.color.halo(dark);
                halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                halo.ink = false;
                frame.draw_line_with(*l, halo);
            }
            frame.draw_line_with(
                *l,
                line_style(style, dark, label, selected, dim, alpha_scale, stroke_seed),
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
                    stroke_seed,
                );
                halo.color = style.color.halo(dark);
                halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                halo.ink = false;
                frame.draw_conic_with(*c, halo);
            }
            frame.draw_conic_with(
                *c,
                conic_style(style, dark, label, selected, dim, alpha_scale, stroke_seed),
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
                    stroke_seed,
                );
                halo.color = style.color.halo(dark);
                halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                halo.ink = false;
                frame.draw_line_with(xl.lm(), halo.clone());
                frame.draw_line_with(xl.ln(), halo);
            }
            let ls = line_style(style, dark, label, selected, dim, alpha_scale, stroke_seed);
            frame.draw_line_with(xl.lm(), ls.clone());
            frame.draw_line_with(xl.ln(), ls);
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
                    stroke_seed,
                );
                halo.color = style.color.halo(dark);
                halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                halo.ink = false;
                for l in lines {
                    frame.draw_line_with(l, halo.clone());
                }
            }
            let ls = line_style(style, dark, label, selected, dim, alpha_scale, stroke_seed);
            for l in lines {
                frame.draw_line_with(l, ls.clone());
            }
        }
        GeoObject::Qdot(q) => {
            let ds = dot_style(style, dark, label.clone(), selected, dim, alpha_scale);
            let d1 = q.ddot_1();
            let d2 = q.ddot_2();
            for p in [d1.p(), d1.q(), d2.p(), d2.q()] {
                frame.draw_dot_with(p, ds.clone());
            }
            if selected {
                let wave = ddot_style(style, dark, label, selected, dim, alpha_scale);
                frame.draw_d_dot_wave_with(d1, wave.clone());
                frame.draw_d_dot_wave_with(d2, wave);
            }
        }
        GeoObject::Tdot(t) => {
            let ds = dot_style(style, dark, label.clone(), selected, dim, alpha_scale);
            let [p, q, r] = t.dots();
            for dot in [p, q, r] {
                frame.draw_dot_with(dot, ds.clone());
            }
            if selected {
                let wave = ddot_style(style, dark, label, selected, dim, alpha_scale);
                for (a, b) in [(p, q), (q, r), (r, p)] {
                    frame.draw_d_dot_wave_with(Ddot::new(a, b), wave.clone());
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
                    stroke_seed,
                );
                halo.color = style.color.halo(dark);
                halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                halo.ink = false;
                for l in lines {
                    frame.draw_line_with(l, halo.clone());
                }
            }
            let ls = line_style(style, dark, label, selected, dim, alpha_scale, stroke_seed);
            for l in lines {
                frame.draw_line_with(l, ls.clone());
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
                    stroke_seed,
                );
                halo.color = style.color.halo(dark);
                halo.width_px *= SELECTED_HALO_WIDTH_MULT;
                halo.ink = false;
                for c in circles {
                    frame.draw_conic_with(c, halo.clone());
                }
            }
            let cs = conic_style(style, dark, label, selected, dim, alpha_scale, stroke_seed);
            for c in circles {
                frame.draw_conic_with(c, cs.clone());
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
fn collect_object_labels(
    monkey: &Monkey,
    view_proj: &ViewProjection,
    viewport_px: [f32; 2],
    dark: bool,
    view: &ViewState<'_>,
    out: &mut Vec<CanvasLabel>,
) {
    if !monkey.is_solved() {
        return;
    }
    if viewport_px[0] <= 0.0 || viewport_px[1] <= 0.0 {
        return;
    }
    let aspect = f64::from(viewport_px[0]) / f64::from(viewport_px[1]);

    for (i, stmt) in monkey.stmts().iter().enumerate() {
        let Some(object) = monkey.solved_object(i) else {
            continue;
        };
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
/// 构建一帧场景（复用 `frame` 的缓冲）。
pub fn build_into(frame: &mut SceneFrame, input: &SceneInput<'_>) {
    frame.clear();
    frame.time_sec = input.time;
    let view_proj = input.view.to_projection();
    let has_viewport = input.viewport_px[0] > 0.0 && input.viewport_px[1] > 0.0;
    if has_viewport {
        collect_canvas_labels(
            &view_proj,
            input.view.show_axes,
            input.view.show_tick_labels,
            input.viewport_px,
            input.pixels_per_point,
            &input.style.colors,
            &mut frame.labels,
        );
    }
    if !input.monkey.is_solved() {
        return;
    }
    let dark = input.style.dark;
    draw_into_inner(input.monkey, frame, dark, input.state);
    if input.view.kind == ViewKind::Complex {
        draw_complex_points_inner(input.monkey, frame, dark, input.state);
    }
    draw_previews_inner(frame, dark, input.previews);
    if input.view.kind == ViewKind::Complex {
        draw_complex_previews_inner(frame, dark, input.previews);
    }
    if has_viewport {
        if let ViewProjection::Complex(cam) = &view_proj {
            collect_complex_labels(
                input.monkey,
                cam,
                input.view,
                input.viewport_px,
                input.pixels_per_point,
                dark,
                &input.style.colors,
                input.state,
                &mut frame.labels,
            );
        } else {
            collect_object_labels(
                input.monkey,
                &view_proj,
                input.viewport_px,
                dark,
                input.state,
                &mut frame.labels,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey::{Monkey, ObjectId};
    use crate::scene::frame::{FrameStyle, SceneFrame, SceneInput};
    use crate::scene::state::ViewState;
    use crate::scene::style::CanvasColors;
    use crate::view::model::ViewData;

    fn view(selected: Option<ObjectId>) -> ViewState<'static> {
        ViewState {
            selected,
            highlighted: &[],
            hovered: None,
            focus: None,
        }
    }

    fn sample() -> Monkey {
        let mut monkey = Monkey::from_dsl(include_str!("../../tests/fixtures/sample.gmk3"))
            .expect("样例应解析成功");
        monkey.solve();
        monkey
    }

    fn render(monkey: &Monkey, dark: bool, state: &ViewState<'_>) -> SceneFrame {
        let view_data = ViewData::default();
        let mut frame = SceneFrame::new();
        let style = FrameStyle {
            dark,
            colors: if dark {
                CanvasColors::DARK
            } else {
                CanvasColors::LIGHT
            },
            line_style: crate::view::LineStyleId::Normal,
        };
        build_into(
            &mut frame,
            &SceneInput {
                monkey,
                view: &view_data,
                viewport_px: [800.0, 600.0],
                pixels_per_point: 1.0,
                style,
                state,
                previews: &[],
                time: 0.0,
            },
        );
        frame
    }

    #[test]
    fn degenerate_objects_not_drawn() {
        let mut monkey = Monkey::from_dsl(
            "a: d_xy_f_f 0 0\nb: d_xy_f_f 0 0\nl: l_join_d_d a b\nc: d_xy_f_f 1 2\n",
        )
        .expect("解析成功");
        monkey.solve();
        let plotter = render(&monkey, false, &view(None));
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
            let Some(o) = monkey.solved_object(i) else {
                continue;
            };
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
        let plotter = render(&monkey, false, &view(None));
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
        let plotter = render(&monkey, false, &view(None));
        assert_eq!(plotter.dots().0.len(), 1);
    }
    #[test]
    fn dot_labels_collected_for_visible_dots_only() {
        let mut monkey = Monkey::from_dsl(
            "a: d_xy_f_f 1 1\nb: d_xy_f_f 3 4 # label_hidden\nc: d_xy_f_f 0 0 # hidden\n",
        )
        .expect("解析成功");
        monkey.solve();
        let plotter = render(&monkey, false, &view(None));
        let labels = &plotter.labels;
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
        let plotter = render(&monkey, false, &view(Some(id)));
        let (lines, styles) = plotter.lines();
        assert_eq!(lines.len(), 2, "选中直线应先画光晕再画本体");
        assert!(styles[0].width_px > styles[1].width_px);
        assert_eq!(styles[0].width_px / styles[1].width_px, 5.0);
        assert!(styles[0].color[3] < styles[1].color[3]);
        assert!(
            !styles[0].ink && styles[1].ink,
            "选中光晕不做油墨，主体线条做油墨"
        );
        // 光晕用主题衍生色（日间 alpha 0.35），不再只是本体色 ×0.3
        let halo_light = crate::monkey::theme::Palette::Atom.halo(false);
        assert!((styles[0].color[3] - halo_light[3]).abs() < 1e-6);
        assert_eq!(styles[0].color[0..3], halo_light[0..3]);

        // 夜间光晕更亮更不透明
        let plotter = render(&monkey, true, &view(Some(id)));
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
        let plotter = render(&monkey, false, &view(Some(id)));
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
        let plotter = render(&monkey, false, &view(None));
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
        let plotter = render(&monkey, false, &view(None));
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
        let plotter2 = render(&monkey2, false, &view(None));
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
        let plotter3 = render(&monkey3, false, &view(None));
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
        let plotter = render(&monkey, false, &view(Some(id)));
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
        let plotter = render(&monkey, false, &view(Some(id)));
        let (_, ddot_styles) = plotter.d_dots();
        assert_eq!(ddot_styles.len(), 1);
        assert!(ddot_styles[0].selected, "骈点选中态传入绘制");
        assert_eq!(
            plotter.d_dot_wave_count(),
            1,
            "选中骈点应提交一条复合对象配对指示线"
        );
    }
    #[test]
    fn selected_qdot_draws_two_waves() {
        let mut monkey = Monkey::from_dsl(
            "a: d_xy_f_f -2 0\nb: d_xy_f_f 2 0\nc: d_xy_f_f 0 2\nd: d_xy_f_f 0 -2\nq: qd_d4_d_d_d_d a b c d\n",
        )
        .expect("解析成功");
        monkey.solve();
        let id = monkey.id_of("q").unwrap();
        let plotter = render(&monkey, false, &view(Some(id)));
        assert_eq!(
            plotter.d_dot_wave_count(),
            2,
            "选中合点应为其两个骈点各提交一条复合对象配对指示线"
        );

        let unselected = render(&monkey, false, &view(None));
        assert_eq!(
            unselected.d_dot_wave_count(),
            0,
            "未选中合点不提交配对指示线"
        );
    }
    #[test]
    fn selected_tdot_draws_three_waves() {
        let mut monkey = Monkey::from_dsl(
            "a: d_xy_f_f -2 0\nb: d_xy_f_f 2 0\nc: d_xy_f_f 0 2\nt: td_d_d_d a b c\n",
        )
        .expect("解析成功");
        monkey.solve();
        let id = monkey.id_of("t").unwrap();
        let plotter = render(&monkey, false, &view(Some(id)));
        assert_eq!(
            plotter.d_dot_wave_count(),
            3,
            "选中汆点应为其三条边各提交一条复合对象配对指示线"
        );

        let unselected = render(&monkey, false, &view(None));
        assert_eq!(
            unselected.d_dot_wave_count(),
            0,
            "未选中汆点不提交配对指示线"
        );
    }
    #[test]
    fn triangle_types_draw_component_primitives() {
        let mut m = Monkey::from_dsl(
            "a: d_xy_f_f 0 0\nb: d_xy_f_f 4 0\nc: d_xy_f_f 0 3\
             \nt: td_d_d_d a b c\ns: tl_sides_td t\no: d_centroid_td t\ncc: c_circumcircle_td t\n",
        )
        .expect("解析成功");
        m.solve();
        let plotter = render(&m, false, &view(None));
        // a/b/c + 汆点三顶点 + 重心
        assert_eq!(plotter.dots().0.len(), 7);
        // 汆线三边
        assert_eq!(plotter.lines().0.len(), 3);
        // 外接圆
        assert_eq!(plotter.conics().0.len(), 1);
    }
    #[test]
    fn tcir_draws_three_conics() {
        let mut m = Monkey::from_dsl(
            "a: d_xy_f_f 0 0\nb: d_xy_f_f 4 0\nc: d_xy_f_f 0 3\
             \nt: td_d_d_d a b c\ns: tc_excircles_td t\ni: c_incircle_td t\n",
        )
        .expect("解析成功");
        m.solve();
        let plotter = render(&m, false, &view(None));
        assert_eq!(plotter.dots().0.len(), 6);
        assert_eq!(plotter.conics().0.len(), 4, "三旁切圆 + 内切圆");
    }

    #[test]
    fn complex_axis_indicator_lines_and_labels_are_always_present() {
        use crate::view::complex::COMPLEX_AXIS_INDICATORS;
        use crate::view::model::{ViewData, ViewKind};

        let mut monkey = Monkey::from_dsl("a: d_xyz_f_f_f 0 0 1\n").unwrap();
        monkey.solve();
        let mut view_data = ViewData::default_for(ViewKind::Complex);
        view_data.show_axes = false;
        view_data.show_tick_labels = false;
        let mut frame = SceneFrame::new();
        let style = FrameStyle {
            dark: false,
            colors: CanvasColors::LIGHT,
            line_style: crate::view::LineStyleId::Normal,
        };
        build_into(
            &mut frame,
            &SceneInput {
                monkey: &monkey,
                view: &view_data,
                viewport_px: [1200.0, 900.0],
                pixels_per_point: 1.0,
                style,
                state: &ViewState::default(),
                previews: &[],
                time: 0.0,
            },
        );
        for ind in &COMPLEX_AXIS_INDICATORS {
            let label = frame
                .labels
                .iter()
                .find(|l| l.kind == LabelKind::AxisName && l.text == ind.name)
                .unwrap_or_else(|| panic!("缺少指示轴标签 {}", ind.name));
            assert_eq!(
                label.color, ind.color,
                "{} 标签颜色应与指示线一致",
                ind.name
            );
            assert!(label.pos_ndc[0].is_finite() && label.pos_ndc[1].is_finite());
        }
        // 四条指示轴各自的颜色互不相同。
        let mut colors: Vec<[u32; 3]> = COMPLEX_AXIS_INDICATORS
            .iter()
            .map(|i| {
                [
                    (i.color[0] * 255.0).round() as u32,
                    (i.color[1] * 255.0).round() as u32,
                    (i.color[2] * 255.0).round() as u32,
                ]
            })
            .collect();
        colors.sort();
        colors.dedup();
        assert_eq!(colors.len(), 4);
    }

    #[test]
    fn complex_axis_name_labels_use_indicator_colors() {
        use crate::view::complex::axis_indicator_color;
        use crate::view::model::{ViewData, ViewKind};

        let mut monkey = Monkey::from_dsl("a: d_xyz_f_f_f 0 0 1\n").unwrap();
        monkey.solve();
        let view_data = ViewData::default_for(ViewKind::Complex);
        let mut frame = SceneFrame::new();
        build_into(
            &mut frame,
            &SceneInput {
                monkey: &monkey,
                view: &view_data,
                viewport_px: [800.0, 600.0],
                pixels_per_point: 1.0,
                style: FrameStyle {
                    dark: false,
                    colors: CanvasColors::LIGHT,
                    line_style: crate::view::LineStyleId::Normal,
                },
                state: &ViewState::default(),
                previews: &[],
                time: 0.0,
            },
        );
        let axes = [
            ("X_re", crate::view::complex::AXIS_X_RE),
            ("Y_re", crate::view::complex::AXIS_Y_RE),
            ("X_im", crate::view::complex::AXIS_X_IM),
            ("Y_im", crate::view::complex::AXIS_Y_IM),
        ];
        for (name, axis) in axes {
            let labels: Vec<_> = frame
                .labels
                .iter()
                .filter(|l| l.kind == LabelKind::AxisName && l.text == name)
                .collect();
            assert!(labels.len() >= 2, "应有面内轴名与指示轴名: {name}");
            for l in labels {
                assert_eq!(l.color, axis_indicator_color(axis), "{name} 标注颜色");
            }
        }
        // 轴线颜色保持主题坐标轴色，不改。
        let axis_line_color = CanvasColors::LIGHT.axis;
        assert_ne!(
            axis_line_color,
            axis_indicator_color(crate::view::complex::AXIS_X_RE)
        );
    }

    #[test]
    fn complex_axis_ticks_remain_on_edge_when_axis_leaves_face() {
        use crate::view::model::{ViewData, ViewKind};

        let mut monkey = Monkey::from_dsl("a: d_xyz_f_f_f 0 0 1\n").unwrap();
        monkey.solve();
        let mut view_data = ViewData::default_for(ViewKind::Complex);
        view_data.show_axes = true;
        view_data.show_tick_labels = true;
        // 把实面 Y_re 轴（Y_re=0）移出观测窗口：刻度数字仍应贴在实面边缘。
        view_data.complex_center[1] = 10.0;
        let mut frame = SceneFrame::new();
        let style = FrameStyle {
            dark: false,
            colors: CanvasColors::LIGHT,
            line_style: crate::view::LineStyleId::Normal,
        };
        build_into(
            &mut frame,
            &SceneInput {
                monkey: &monkey,
                view: &view_data,
                viewport_px: [800.0, 600.0],
                pixels_per_point: 1.0,
                style,
                state: &ViewState::default(),
                previews: &[],
                time: 0.0,
            },
        );
        let ticks: Vec<&CanvasLabel> = frame
            .labels
            .iter()
            .filter(|l| l.kind == LabelKind::AxisTick)
            .collect();
        assert!(!ticks.is_empty(), "轴移出窗口后仍应保留刻度数字");
        // X_re 轴（Y_re=0）在窗口外，轴名隐藏，但其刻度数字仍在边缘。
        assert!(
            !frame.labels.iter().any(|l| l.kind == LabelKind::AxisName
                && l.text == "X_re"
                && l.pos_ndc[0].abs() < 0.1),
            "X_re 轴名在轴不可见时隐藏"
        );
        assert!(ticks.iter().any(|l| l.text == "2.5" || l.text == "-2.5"));
    }

    #[test]
    fn complex_selected_qdot_submits_two_pairing_indicators() {
        use crate::view::model::{ViewData, ViewKind};

        let dsl = "O: d_xyz_f_f_f 0 0 1\nA: d_xyz_f_f_f 1 0 1\nC: c_circle_cp_d_d O A\nL1: l_abc_f_f_f 0 1 -3\nd1 d2 : d_d_ins_l_c L1 C\nL2: l_abc_f_f_f 1 0 -2\nd3 d4 : d_d_ins_l_c L2 C\nq: qd_d4_d_d_d_d d1 d2 d3 d4\n";
        let mut monkey = Monkey::from_dsl(dsl).expect("解析成功");
        monkey.solve();
        let q_id = monkey.id_of("q").unwrap();
        assert!(!monkey.value_of(q_id).unwrap().is_real(), "q 应为复合点");
        let view_data = ViewData::default_for(ViewKind::Complex);
        let mut frame = SceneFrame::new();
        let style = FrameStyle {
            dark: false,
            colors: CanvasColors::LIGHT,
            line_style: crate::view::LineStyleId::Normal,
        };
        let selected = [q_id];
        build_into(
            &mut frame,
            &SceneInput {
                monkey: &monkey,
                view: &view_data,
                viewport_px: [800.0, 600.0],
                pixels_per_point: 1.0,
                style,
                state: &ViewState {
                    selected: Some(q_id),
                    highlighted: &selected,
                    hovered: None,
                    focus: None,
                },
                previews: &[],
                time: 0.0,
            },
        );
        assert_eq!(frame.complex_dots().len(), 8, "四个复点 + 合点四分点");
        assert_eq!(frame.complex_wave_count(), 2, "合点两条配对指示线");
        // 跨面辅助连线颜色介于主色与光晕色之间。
        let main = crate::monkey::theme::Palette::Atom.resolve(false);
        let halo = crate::monkey::theme::Palette::Atom.halo(false);
        let guide = frame.complex_dots()[0].guide_color;
        for i in 0..4 {
            assert!(
                (guide[i] - (main[i] + halo[i]) * 0.5).abs() < 1e-6,
                "guide color channel {i}"
            );
        }
        assert!(guide[3] < main[3] && guide[3] > halo[3]);
    }

    #[test]
    fn complex_view_collects_virtual_ddot_on_three_faces_and_labels() {
        use crate::view::model::{ViewData, ViewKind};

        let dsl = "O: d_xyz_f_f_f 0 0 1\nA: d_xyz_f_f_f 1 0 1\nC: c_circle_cp_d_d O A\nL: l_abc_f_f_f 0 1 -3\ndd: dd_ins_l_c L C\n";
        let mut monkey = Monkey::from_dsl(dsl).expect("解析成功");
        monkey.solve();
        let dd_id = monkey.id_of("dd").unwrap();
        assert!(!monkey.value_of(dd_id).unwrap().is_real(), "dd 应为虚骈点");

        let mut view_data = ViewData::default_for(ViewKind::Complex);
        view_data.show_axes = true;
        view_data.show_tick_labels = true;
        let mut frame = SceneFrame::new();
        let style = FrameStyle {
            dark: false,
            colors: CanvasColors::LIGHT,
            line_style: crate::view::LineStyleId::Normal,
        };
        build_into(
            &mut frame,
            &SceneInput {
                monkey: &monkey,
                view: &view_data,
                viewport_px: [800.0, 600.0],
                pixels_per_point: 1.0,
                style,
                state: &ViewState::default(),
                previews: &[],
                time: 0.0,
            },
        );
        // dd 两个复分点进入复点层；实点 O/A 由实逻辑绘制；实直线与圆在实面。
        assert_eq!(frame.complex_dots().len(), 2, "虚骈点应展开为两个复点");
        assert!(frame.complex_dots().iter().all(|c| !c.point.is_real()));
        assert_eq!(frame.dots().0.len(), 2, "实点 O/A");
        assert_eq!(frame.lines().0.len(), 1, "实直线 L");
        assert_eq!(frame.conics().0.len(), 1, "实圆 C");
        // 标签包含三面轴名、刻度与一次对象名。
        let texts: Vec<&str> = frame.labels.iter().map(|l| l.text.as_str()).collect();
        for name in ["X_re", "Y_re", "X_im", "Y_im", "O", "A"] {
            assert!(texts.contains(&name), "缺少标签 {name}: {texts:?}");
        }
        assert!(!texts.contains(&"dd"), "骈点本轮不生成对象名标签");

        // 三个面投影：每个虚点 3 个单位 NDC 各不相同。
        let cam = match view_data.to_projection() {
            ViewProjection::Complex(c) => c,
            _ => panic!("应为复仿射视图"),
        };
        let aspect = 800.0 / 600.0;
        for cd in frame.complex_dots() {
            let proj = cam.project_point(cd.point, aspect);
            assert!(
                proj.iter().all(|p| p.is_some()),
                "三分量应在默认范围内: {proj:?}"
            );
            assert!(proj[0].unwrap() != proj[1].unwrap());
            assert!(proj[0].unwrap() != proj[2].unwrap());
        }

        // 实视图不收集复点。
        let mut real_frame = SceneFrame::new();
        build_into(
            &mut real_frame,
            &SceneInput {
                monkey: &monkey,
                view: &ViewData::default(),
                viewport_px: [800.0, 600.0],
                pixels_per_point: 1.0,
                style,
                state: &ViewState::default(),
                previews: &[],
                time: 0.0,
            },
        );
        assert!(real_frame.complex_dots().is_empty());

        // 选中虚骈点：各复分点带选中态；准备阶段会额外产生跨面辅助连线与配对指示线。
        let selected = [dd_id];
        let mut selected_frame = SceneFrame::new();
        build_into(
            &mut selected_frame,
            &SceneInput {
                monkey: &monkey,
                view: &view_data,
                viewport_px: [800.0, 600.0],
                pixels_per_point: 1.0,
                style,
                state: &ViewState {
                    selected: Some(dd_id),
                    highlighted: &selected,
                    hovered: None,
                    focus: None,
                },
                previews: &[],
                time: 0.0,
            },
        );
        assert!(
            selected_frame
                .complex_dots()
                .iter()
                .all(|c| c.style.selected)
        );
    }
}
