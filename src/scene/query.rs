//! 场景查询：与绘制共享同一套投影/可见性规则的只读拾取、吸附与坐标换算。

use crate::monkey::theme::{DOT_BASE_RADIUS_PX, LINE_BASE_WIDTH_PX, StyleSpec};
use crate::monkey::{GeoObject, Monkey};
use crate::pakoo_forest::calc::Complex;
use crate::pakoo_forest::geo::{Conic, Dot, Line};
use crate::scene::state::KindMask;
use crate::view::ViewData;
use crate::view::camera::Mat3F64;
use crate::view::complex::{ComplexAffine, ComplexCamera, ComplexFace, clip_line_to_rect};
use crate::view::grid;
use crate::view::projection::{CompactCamera, ViewProjection, disk_ndc_radii, normalized_dot_re};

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
pub fn pick(
    monkey: &Monkey,
    view_data: &ViewData,
    viewport_pt: [f32; 2],
    pos_ndc: [f64; 2],
    mask: Option<KindMask>,
) -> Option<crate::monkey::ObjectId> {
    if !monkey.is_solved() {
        return None;
    }
    if viewport_pt[0] <= 0.0 || viewport_pt[1] <= 0.0 {
        return None;
    }
    let w = f64::from(viewport_pt[0]);
    let h = f64::from(viewport_pt[1]);
    let aspect = w / h;
    let projection = view_data.to_projection();
    let view = &projection;
    if let ViewProjection::Complex(cam) = view {
        return pick_complex(monkey, cam, viewport_pt, pos_ndc, mask);
    }
    let (h_mat, h_inv) = match view {
        ViewProjection::Projective(cam) => cam.ndc_transforms(aspect),
        ViewProjection::Compact(_) | ViewProjection::Complex(_) => {
            (Mat3F64::IDENTITY, Mat3F64::IDENTITY)
        }
    };

    let mut best: Option<(u8, f64, crate::monkey::ObjectId)> = None;
    for (i, stmt) in monkey.stmts().iter().enumerate() {
        let Some(o) = monkey.solved_object(i) else {
            continue;
        };
        if o.is_zero() || !o.is_real() || !stmt.style.visible {
            continue;
        }
        let kind = stmt.method.def().outs[stmt.out_index as usize];
        if mask.is_some_and(|m| !m.contains(kind)) {
            continue;
        }
        let d = match view {
            ViewProjection::Projective(_) => dist_to_object(o, &h_mat, &h_inv, w, h, pos_ndc),
            ViewProjection::Compact(cam) => dist_to_object_compact(o, cam, aspect, w, h, pos_ndc),
            ViewProjection::Complex(_) => None,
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

pub(crate) fn ndc_in_view(view: &ViewProjection, ndc: [f64; 2], aspect: f64) -> bool {
    match view {
        ViewProjection::Projective(_) => ndc[0].abs() <= 1.05 && ndc[1].abs() <= 1.05,
        ViewProjection::Compact(_) => {
            let [rx, ry] = disk_ndc_radii(aspect);
            let u = ndc[0] / rx.max(1e-12);
            let v = ndc[1] / ry.max(1e-12);
            u * u + v * v <= 0.97 * 0.97
        }
        ViewProjection::Complex(_) => ndc[0].abs() <= 1.05 && ndc[1].abs() <= 1.05,
    }
}

// ---------------------------------------------------------------------------
// 复仿射三面视图拾取
// ---------------------------------------------------------------------------

fn complex_dot_distance_px(
    cam: &ComplexCamera,
    point: ComplexAffine,
    aspect: f64,
    w: f64,
    h: f64,
    pos: [f64; 2],
) -> Option<f64> {
    let proj = cam.project_point_info(point, aspect);
    let mut best: Option<f64> = None;
    let use_real_only = point.is_real();
    for (i, item) in proj.into_iter().enumerate() {
        // 实点只画/只点实面；虚点不画实面点，只可点 X/Y 两个虚平面投影。
        if use_real_only && i != 0 {
            continue;
        }
        if !use_real_only && i == 0 {
            continue;
        }
        let Some((p, fade)) = item else { continue };
        if fade <= 0.02 {
            continue;
        }
        let dx = (p[0] - pos[0]) * 0.5 * w;
        let dy = (p[1] - pos[1]) * 0.5 * h;
        let d = (dx * dx + dy * dy).sqrt();
        if best.is_none_or(|b| d < b) {
            best = Some(d);
        }
    }
    best
}

fn dist_ndc_segment_px(a: [f64; 2], b: [f64; 2], w: f64, h: f64, pos: [f64; 2]) -> f64 {
    let ax = (a[0] - pos[0]) * 0.5 * w;
    let ay = (a[1] - pos[1]) * 0.5 * h;
    let bx = (b[0] - pos[0]) * 0.5 * w;
    let by = (b[1] - pos[1]) * 0.5 * h;
    let dx = bx - ax;
    let dy = by - ay;
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-18 {
        return (ax * ax + ay * ay).sqrt();
    }
    let t = (-(ax * dx + ay * dy) / len2).clamp(0.0, 1.0);
    let cx = ax + t * dx;
    let cy = ay + t * dy;
    (cx * cx + cy * cy).sqrt()
}

fn complex_real_line_distance(
    l: [f64; 3],
    cam: &ComplexCamera,
    aspect: f64,
    w: f64,
    h: f64,
    pos: [f64; 2],
) -> Option<f64> {
    if !l.iter().all(|v| v.is_finite()) {
        return None;
    }
    let (vra, vrb) = cam.face_visible_param_bounds(ComplexFace::Real, aspect);
    let rx0 = cam.axis_from_norm(crate::view::complex::AXIS_X_RE, vra[0]);
    let rx1 = cam.axis_from_norm(crate::view::complex::AXIS_X_RE, vra[1]);
    let ry0 = cam.axis_from_norm(crate::view::complex::AXIS_Y_RE, vrb[0]);
    let ry1 = cam.axis_from_norm(crate::view::complex::AXIS_Y_RE, vrb[1]);
    let (xmin, xmax) = (rx0.min(rx1), rx0.max(rx1));
    let (ymin, ymax) = (ry0.min(ry1), ry0.max(ry1));
    let [a, b, c] = l;
    let (p0, p1) = if b.abs() >= a.abs() {
        if b.abs() < 1e-15 {
            return None;
        }
        let y0 = -(a * xmin + c) / b;
        let y1 = -(a * xmax + c) / b;
        ([xmin, y0], [xmax, y1])
    } else {
        if a.abs() < 1e-15 {
            return None;
        }
        let x0 = -(b * ymin + c) / a;
        let x1 = -(b * ymax + c) / a;
        ([x0, ymin], [x1, ymax])
    };
    let (q0, q1) = clip_line_to_rect(p0, p1, [xmin, ymin], [xmax, ymax])?;
    let n0 = cam.real_world_to_ndc(q0[0], q0[1], aspect)?;
    let n1 = cam.real_world_to_ndc(q1[0], q1[1], aspect)?;
    Some(dist_ndc_segment_px(n0, n1, w, h, pos))
}

fn complex_real_conic_distance(
    conic: &Conic,
    cam: &ComplexCamera,
    aspect: f64,
    w: f64,
    h: f64,
    pos: [f64; 2],
) -> Option<f64> {
    let param = conic.parametrization(1e-12);
    if matches!(
        param.kind(),
        crate::pakoo_forest::geo::conic::conic_index::ConicParamKind::Invalid
    ) {
        return None;
    }
    let (vra, vrb) = cam.face_visible_param_bounds(ComplexFace::Real, aspect);
    let rx0 = cam.axis_from_norm(crate::view::complex::AXIS_X_RE, vra[0]);
    let rx1 = cam.axis_from_norm(crate::view::complex::AXIS_X_RE, vra[1]);
    let ry0 = cam.axis_from_norm(crate::view::complex::AXIS_Y_RE, vrb[0]);
    let ry1 = cam.axis_from_norm(crate::view::complex::AXIS_Y_RE, vrb[1]);
    let (xmin, xmax) = (rx0.min(rx1), rx0.max(rx1));
    let (ymin, ymax) = (ry0.min(ry1), ry0.max(ry1));
    const SAMPLES: usize = 160;
    let mut prev: Option<[f64; 2]> = None;
    let mut best: Option<f64> = None;
    let mut consider = |a: [f64; 2], b: [f64; 2]| {
        if let Some((q0, q1)) = clip_line_to_rect(a, b, [xmin, ymin], [xmax, ymax]) {
            if let (Some(n0), Some(n1)) = (
                cam.real_world_to_ndc(q0[0], q0[1], aspect),
                cam.real_world_to_ndc(q1[0], q1[1], aspect),
            ) {
                let d: f64 = dist_ndc_segment_px(n0, n1, w, h, pos);
                if best.is_none_or(|v: f64| d < v) {
                    best = Some(d);
                }
            }
        }
    };
    for i in 0..=SAMPLES {
        let theta = std::f64::consts::PI * i as f64 / SAMPLES as f64;
        let p = param.point_at_uv(
            Complex::from_f64(theta.cos()),
            Complex::from_f64(theta.sin()),
        );
        let aff = p
            .try_to_affine_f64(1e-9)
            .filter(|(x, y)| x.is_finite() && y.is_finite());
        match aff {
            Some((x, y)) => {
                let cur = [x, y];
                if let Some(prev) = prev {
                    if (cur[0] - prev[0]).abs() < 1e6 && (cur[1] - prev[1]).abs() < 1e6 {
                        consider(prev, cur);
                    }
                }
                prev = Some(cur);
            }
            None => {
                prev = None;
            }
        }
    }
    best
}

fn pick_complex(
    monkey: &Monkey,
    cam: &ComplexCamera,
    viewport_pt: [f32; 2],
    pos_ndc: [f64; 2],
    mask: Option<KindMask>,
) -> Option<crate::monkey::ObjectId> {
    if !monkey.is_solved() || viewport_pt[0] <= 0.0 || viewport_pt[1] <= 0.0 {
        return None;
    }
    let w = f64::from(viewport_pt[0]);
    let h = f64::from(viewport_pt[1]);
    let aspect = w / h;
    let mut best: Option<(u8, f64, crate::monkey::ObjectId)> = None;
    for (i, stmt) in monkey.stmts().iter().enumerate() {
        let Some(o) = monkey.solved_object(i) else {
            continue;
        };
        if o.is_zero() || !stmt.style.visible {
            continue;
        }
        let kind = stmt.method.def().outs[stmt.out_index as usize];
        if mask.is_some_and(|m| !m.contains(kind)) {
            continue;
        }
        if matches!(o, GeoObject::Bool(_) | GeoObject::Float(_)) {
            continue;
        }
        let is_point = matches!(
            kind,
            crate::monkey::GeoKind::Dot
                | crate::monkey::GeoKind::Ddot
                | crate::monkey::GeoKind::Qdot
                | crate::monkey::GeoKind::Tdot
        );
        if !o.is_real() && !is_point {
            continue;
        }
        let d = if is_point {
            let dots: Vec<Dot> = match o {
                GeoObject::Dot(d) => vec![*d],
                GeoObject::Ddot(dd) => vec![dd.p(), dd.q()],
                GeoObject::Qdot(q) => {
                    let d1 = q.ddot_1();
                    let d2 = q.ddot_2();
                    vec![d1.p(), d1.q(), d2.p(), d2.q()]
                }
                GeoObject::Tdot(t) => t.dots().to_vec(),
                _ => Vec::new(),
            };
            let mut md: Option<f64> = None;
            for dot in dots {
                let Some(p) = ComplexAffine::from_dot(&dot) else {
                    continue;
                };
                if let Some(d) = complex_dot_distance_px(cam, p, aspect, w, h, pos_ndc) {
                    if md.is_none_or(|v| d < v) {
                        md = Some(d);
                    }
                }
            }
            md
        } else if o.is_real() {
            match o {
                GeoObject::Line(l) => {
                    complex_real_line_distance(l.to_3f64(), cam, aspect, w, h, pos_ndc)
                }
                GeoObject::Conic(c) => complex_real_conic_distance(c, cam, aspect, w, h, pos_ndc),
                GeoObject::XLine(xl) => min_opt(
                    complex_real_line_distance(xl.lm().to_3f64(), cam, aspect, w, h, pos_ndc),
                    complex_real_line_distance(xl.ln().to_3f64(), cam, aspect, w, h, pos_ndc),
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
                            complex_real_line_distance(l.to_3f64(), cam, aspect, w, h, pos_ndc),
                        );
                    }
                    d
                }
                GeoObject::TLine(tl) => {
                    let mut d = None;
                    for l in tl.lines() {
                        d = min_opt(
                            d,
                            complex_real_line_distance(l.to_3f64(), cam, aspect, w, h, pos_ndc),
                        );
                    }
                    d
                }
                GeoObject::Tcir(tc) => {
                    let mut d = None;
                    for c in tc.circles() {
                        d = min_opt(
                            d,
                            complex_real_conic_distance(&c, cam, aspect, w, h, pos_ndc),
                        );
                    }
                    d
                }
                _ => None,
            }
        } else {
            None
        };
        let Some(d) = d else { continue };
        let norm = d / hit_radius(kind, &stmt.style);
        if norm > 1.0 {
            continue;
        }
        let prio = pick_priority(kind);
        if best.is_none_or(|(bp, bn, _)| (prio, norm) < (bp, bn)) {
            best = Some((prio, norm, stmt.id));
        }
    }
    best.map(|(_, _, id)| id)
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
    let (p, dpdx, dpdy) = cam.ndc_to_world_hom_with_deriv(pos, aspect, [w as f32, h_px as f32])?;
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
    let (p, dpdx, dpdy) = cam.ndc_to_world_hom_with_deriv(pos, aspect, [w as f32, h_px as f32])?;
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

/// NDC → 世界仿射坐标。
pub fn world_at_ndc(view: &ViewData, ndc: [f64; 2], aspect: f64) -> Option<(f64, f64)> {
    view.to_projection().ndc_to_world_affine(ndc, aspect)
}

/// 世界 Dot → 画布 NDC。
pub fn dot_to_ndc(view: &ViewData, dot: &Dot, aspect: f64) -> Option<[f64; 2]> {
    view.to_projection().world_dot_to_ndc(dot, aspect)
}

/// 世界点按当前视图模式吸附；返回 `(x, y, 是否吸附)`。
pub fn snap_point(
    view: &ViewData,
    wx: f64,
    wy: f64,
    aspect: f64,
    viewport_px: [f32; 2],
) -> (f64, f64, bool) {
    let projection = view.to_projection();
    grid::snap_point(&projection, view.grid_mode, wx, wy, aspect, viewport_px)
}

/// 与当前视图一致的主网格步长。
pub fn major_grid_step(view: &ViewData, aspect: f64, viewport_px: [f32; 2]) -> f64 {
    grid::major_grid_step(&view.to_projection(), aspect, viewport_px)
}

/// 把画布 NDC 吸附到当前视图灭线（仅当视图开启「显示灭线」时）。
/// 返回归一化的世界齐次方向 `[x, y, 0]`。
pub fn snap_horizon(
    view: &ViewData,
    ndc: [f64; 2],
    aspect: f64,
    viewport_pt: [f32; 2],
) -> Option<[f64; 3]> {
    view.show_horizon.then(|| {
        grid::snap_horizon(
            &view.to_projection(),
            ndc,
            aspect,
            viewport_pt,
            grid::HORIZON_SNAP_PT,
        )
    })?
}

/// 直线离目标最近点的参数（线性 t）。
pub fn nearest_on_line(line: &Line, target: &Dot) -> Option<f64> {
    let t = line.param_of(target);
    t.is_finite().then_some(t)
}

/// 圆锥曲线离目标最近点的外层角度参数 θ（弧度，经 `tan θ` 转发内核）。
pub fn nearest_on_conic(conic: &Conic, target: &Dot) -> Option<f64> {
    crate::monkey::conic_param::nearest_theta(conic, target)
}

/// 文档中已存在的几何类型集合（操作栏可用性判断）。
pub fn kinds_present(monkey: &Monkey) -> KindMask {
    let mut mask = KindMask::NONE;
    for stmt in monkey.stmts() {
        mask.insert(stmt.method.def().outs[stmt.out_index as usize]);
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey::{Monkey, ObjectId};
    use crate::pakoo_forest::geo::Dot;
    use crate::view::camera::Mat3F64;
    use crate::view::model::ViewData;
    use crate::view::projection::ViewProjection;

    fn ndc_of(x: f64, y: f64) -> [f64; 2] {
        let aspect = 800.0 / 600.0;
        [x / (4.0 * aspect), y / 4.0]
    }

    #[test]
    fn compact_view_pick_and_labels_use_projection() {
        use crate::scene::build::build_into;
        use crate::scene::frame::{FrameStyle, SceneFrame, SceneInput};
        use crate::scene::state::{KindMask, ViewState};
        use crate::scene::style::CanvasColors;
        use crate::view::ViewProjection;
        use crate::view::model::{ViewData, ViewKind};

        let mut m = Monkey::from_dsl(
            "a: d_xy_f_f 1 1\nb: d_xy_f_f 2 0\nl: l_join_d_d a b\nc: c_circle_cp_d_d a b\n",
        )
        .expect("解析成功");
        m.solve();
        let mut vd = ViewData::default_for(ViewKind::Compact);
        vd.normal = [0.0, 0.35, -0.94];
        let aspect = 4.0 / 3.0;
        let ndc_of = |dot: &crate::pakoo_forest::geo::Dot| -> [f64; 2] {
            match vd.to_projection() {
                ViewProjection::Compact(cam) => {
                    cam.world_hom_to_ndc(dot.to_3f64(), aspect).unwrap()
                }
                _ => unreachable!(),
            }
        };

        let a = m.id_of("a").unwrap();
        let dot = crate::pakoo_forest::geo::Dot::from_affine_f64(1.0, 1.0);
        let ndc = ndc_of(&dot);
        assert_eq!(pick(&m, &vd, [800.0, 600.0], ndc, None), Some(a));

        // 线 shader / 拾取使用同一投影：线上非端点处应能选中直线。
        let mid = crate::pakoo_forest::geo::Dot::from_affine_f64(1.5, 0.5);
        let ndc = ndc_of(&mid);
        let l = m.id_of("l").unwrap();
        assert_eq!(
            pick(
                &m,
                &vd,
                [800.0, 600.0],
                ndc,
                Some(KindMask::of(crate::monkey::GeoKind::Line)),
            ),
            Some(l)
        );

        // 圆：(x-1)^2 + (y-1)^2 = 1；取非已有点的曲线上点测试圆锥曲线拾取。
        let c = m.id_of("c").unwrap();
        let on_circle = crate::pakoo_forest::geo::Dot::from_affine_f64(1.0, 1.0 + 2.0_f64.sqrt());
        let ndc = ndc_of(&on_circle);
        assert_eq!(
            pick(
                &m,
                &vd,
                [800.0, 600.0],
                ndc,
                Some(KindMask::of(crate::monkey::GeoKind::Conic)),
            ),
            Some(c)
        );

        let mut frame = SceneFrame::new();
        let state = ViewState::default();
        build_into(
            &mut frame,
            &SceneInput {
                monkey: &m,
                view: &vd,
                viewport_px: [800.0, 600.0],
                pixels_per_point: 1.0,
                style: FrameStyle {
                    dark: false,
                    colors: CanvasColors::LIGHT,
                    line_style: crate::view::LineStyleId::Normal,
                },
                state: &state,
                previews: &[],
                time: 0.0,
            },
        );
        assert!(
            frame.labels.iter().any(|l| l.text == "a"),
            "压缩视图集合点标签"
        );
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
        let view_data = ViewData::default();
        let id = m.id_of("td").unwrap();
        assert_eq!(
            pick(&m, &view_data, [800.0, 600.0], ndc_of(2.0, 2.0), None),
            Some(id)
        );
    }
    #[test]
    fn pick_hits_nearest_dot() {
        let mut m = Monkey::from_dsl("a: d_xy_f_f 1 1\nb: d_xy_f_f 5 5\n").unwrap();
        m.solve();
        let view_data = ViewData::default();
        assert_eq!(
            pick(&m, &view_data, [800.0, 600.0], ndc_of(1.0, 1.0), None),
            Some(ObjectId(5))
        );
        assert_eq!(
            pick(&m, &view_data, [800.0, 600.0], ndc_of(5.0, 5.0), None),
            Some(ObjectId(6))
        );
    }
    #[test]
    fn pick_hits_line() {
        // 竖直线 x=0（过 (0,0),(0,4)）。点击 (0,2) 距离线为 0，距离两点各 2。
        let mut m =
            Monkey::from_dsl("a: d_xy_f_f 0 0\nb: d_xy_f_f 0 4\nl: l_join_d_d a b\n").unwrap();
        m.solve();
        let view_data = ViewData::default();
        assert_eq!(
            pick(&m, &view_data, [800.0, 600.0], ndc_of(0.0, 2.0), None),
            Some(ObjectId(7))
        );
    }
    #[test]
    fn pick_hits_conic() {
        // 圆 center=(0,0) r=2。点击 (0,2) 在圆上：距离 c=0，o=2，p≈2.8 → 选 c
        let mut m =
            Monkey::from_dsl("o: d_xy_f_f 0 0\np: d_xy_f_f 2 0\nc: c_circle_cp_d_d o p\n").unwrap();
        m.solve();
        let view_data = ViewData::default();
        assert_eq!(
            pick(&m, &view_data, [800.0, 600.0], ndc_of(0.0, 2.0), None),
            Some(ObjectId(7))
        );
    }
    #[test]
    fn pick_dot_wins_over_line_it_lies_on() {
        // 点 a 在直线 l 上：点击 a 的位置应选中 a（点优先级高于线）
        let mut m =
            Monkey::from_dsl("a: d_xy_f_f 0 0\nb: d_xy_f_f 0 2\nl: l_join_d_d a b\n").unwrap();
        m.solve();
        let view_data = ViewData::default();
        assert_eq!(
            pick(&m, &view_data, [800.0, 600.0], ndc_of(0.0, 0.0), None),
            Some(ObjectId(5))
        );
        // b 也在线上
        assert_eq!(
            pick(&m, &view_data, [800.0, 600.0], ndc_of(0.0, 2.0), None),
            Some(ObjectId(6))
        );
    }
    #[test]
    fn pick_none_when_all_beyond_threshold() {
        let mut m = Monkey::from_dsl("a: d_xy_f_f 0 0\n").unwrap();
        m.solve();
        let view_data = ViewData::default();
        assert_eq!(
            pick(&m, &view_data, [800.0, 600.0], ndc_of(100.0, 100.0), None),
            None
        );
    }
    #[test]
    fn tiny_scale_point_renders_and_picks_like_normalized_point() {
        use crate::canvas::prepare::prepare_draw_data;
        use crate::scene::frame::{FrameStyle, SceneFrame};
        use crate::scene::style::{CanvasColors, DotStyle};
        use crate::view::camera::ProjectiveCamera;

        // 内核交点/垂心等的齐次向量不做归一化；退化附近向量范数可降到 1e-14 以下，
        // 但射影点本身仍在画面内，绘制与拾取必须对整体缩放不变。
        let tiny = Dot::from_f64s(1.0e-14, -0.7e-14, 1.0e-14);
        let normal = Dot::from_affine_f64(1.0, -0.7);
        let view = ViewData::default();
        let mut frame = SceneFrame::new();
        frame.draw_dot_with(tiny, DotStyle::default());
        let style = FrameStyle {
            dark: true,
            colors: CanvasColors::DARK,
            line_style: crate::view::LineStyleId::Normal,
        };
        let data = prepare_draw_data(&frame, &view, &style, [800.0, 600.0], 1.0);
        assert_eq!(
            data.point_instances.len(),
            1,
            "极小齐次尺度的有效点不应被丢弃"
        );
        let center = data.point_instances[0].center_ndc;
        assert!(center[0].is_finite() && center[1].is_finite());

        let aspect = 800.0 / 600.0;
        let cam = ProjectiveCamera::default();
        let (h, _) = cam.ndc_transforms(aspect);
        let pos = [f64::from(center[0]), f64::from(center[1])];
        let d_tiny = dist_to_dot(&tiny, &h, 800.0, 600.0, pos).expect("应能计算拾取距离");
        let d_normal =
            dist_to_dot(&normal, &h, 800.0, 600.0, pos).expect("归一化点应能计算拾取距离");
        assert!(d_tiny < 1e-3, "d_tiny={d_tiny}");
        assert!((d_tiny - d_normal).abs() < 1e-3, "缩放不应改变拾取位置");
    }

    #[test]
    fn parabola_explore_orthocenter_near_tangent_collision_stays_valid() {
        let mut m = Monkey::from_dsl(include_str!("../../examples/about_parabola.gmk3"))
            .expect("about_parabola 应可解析");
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
        assert!(
            scale >= 0.5 && scale <= 2.0,
            "代数公式应返回规范尺度，scale={scale}"
        );
        let (x, y) = dot.to_affine_f64().expect("有限垂心");
        assert!(
            (x - 1.9102932028798343).abs() < 1e-9 && (y - 1.7988088998108223).abs() < 1e-9,
            "d7=({x}, {y})"
        );
        let view_data = ViewData::default();
        let ndc = dot_to_ndc(&view_data, &dot, 800.0 / 600.0).expect("有效点应可投影");
        assert!(ndc[0].is_finite() && ndc[1].is_finite());
        let mut frame = crate::scene::frame::SceneFrame::new();
        frame.draw_dot_with(dot, crate::scene::style::DotStyle::default());
        let data = crate::canvas::prepare::prepare_draw_data(
            &frame,
            &view_data,
            &crate::scene::frame::FrameStyle {
                dark: true,
                colors: crate::scene::style::CanvasColors::DARK,
                line_style: crate::view::LineStyleId::Normal,
            },
            [800.0, 600.0],
            1.0,
        );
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
        let mut view_data = ViewData::default();
        // 沿 y 方向倾斜，使 y 方向无穷远点进入画面（测试用独立矩阵，
        // 不依赖「前视视角」预设的具体强度）
        view_data.proj_matrix = Mat3F64 {
            m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.6, 1.0]],
        }
        .m;
        let aspect = 800.0 / 600.0;
        let (h, _) = match view_data.to_projection() {
            ViewProjection::Projective(cam) => cam.ndc_transforms(aspect),
            _ => unreachable!(),
        };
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
        assert_eq!(
            pick(&m, &view_data, [800.0, 600.0], ndc, None),
            Some(inf_id)
        );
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
        let view_data = ViewData::default();
        assert_eq!(
            pick(&m, &view_data, [800.0, 600.0], ndc_of(-2.0, 0.0), None),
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
        let view_data = ViewData::default();
        // 两圆之间的空白 (5, 0)：距任何实对象都远 → None（修复前会选中虚骈点）
        assert_eq!(
            pick(&m, &view_data, [800.0, 600.0], ndc_of(5.0, 0.0), None),
            None
        );
        // 圆上实点仍可选中 c1
        assert_eq!(
            pick(&m, &view_data, [800.0, 600.0], ndc_of(0.0, 1.0), None),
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
        let mut view_data = ViewData::default();
        view_data.center = [4.0, 2.0];
        let aspect = 800.0 / 600.0;
        let (_, h_inv) = match view_data.to_projection() {
            ViewProjection::Projective(cam) => cam.ndc_transforms(aspect),
            _ => unreachable!(),
        };
        let GeoObject::Line(l) = *m.value_of(tl_id).unwrap() else {
            panic!("tl 应为直线");
        };
        let l_ndc = h_inv.mul_cov(l.to_3f64());
        let Some((p0, p1)) = crate::view::camera::clip_line_to_ndc(l_ndc) else {
            panic!("tl 应穿过视口");
        };
        // 沿 tl 取偏离中点的位置，避免样例后加的对象在交点处抢占命中。
        let mid = [
            f64::from(p0[0]) + (f64::from(p1[0]) - f64::from(p0[0])) * 0.12,
            f64::from(p0[1]) + (f64::from(p1[1]) - f64::from(p0[1])) * 0.12,
        ];
        let picked = pick(&m, &view_data, [800.0, 600.0], mid, None)
            .unwrap_or_else(|| panic!("应命中 tl 或与 tl 重合的直线"));
        let picked_obj = m.value_of(picked).unwrap();
        assert!(
            matches!(picked_obj, GeoObject::Line(_)) && picked_obj.is_real(),
            "命中的应是射影实直线"
        );
    }

    #[test]
    fn complex_infinite_a_picks_point_in_extension_not_forbidden_side() {
        use crate::view::model::ViewKind;

        let mut m = Monkey::from_dsl(
            "p: d_xyz_f_f_f -8 0 1\nq: d_xyz_f_f_f 20 0 1\nr: d_xyz_f_f_f 0 -20 1\n",
        )
        .expect("解析成功");
        m.solve();
        let p_id = m.id_of("p").unwrap();
        let view = ViewData::default_for(ViewKind::ComplexInfiniteA);
        let cam = match view.to_projection() {
            ViewProjection::Complex(cam) => cam,
            _ => panic!("应为复仿射视图"),
        };
        let aspect = 800.0 / 600.0;
        let vp = [800.0, 600.0];
        let p_ndc = cam.real_world_to_ndc(-8.0, 0.0, aspect).unwrap();
        assert_eq!(pick(&m, &view, vp, p_ndc, None), Some(p_id));
        // 禁止方向（+X_re 与 -Y_re）不能出现在无限墙面上，也不可拾取。
        let q = crate::view::complex::ComplexAffine {
            x_re: 20.0,
            x_im: 0.0,
            y_re: 0.0,
            y_im: 0.0,
        };
        assert!(cam.project_point_info(q, aspect)[0].is_none());
        let r = crate::view::complex::ComplexAffine {
            x_re: 0.0,
            x_im: 0.0,
            y_re: -20.0,
            y_im: 0.0,
        };
        assert!(cam.project_point_info(r, aspect)[0].is_none());
    }

    #[test]
    fn complex_view_picks_virtual_ddot_by_any_face_projection() {
        use crate::view::complex::ComplexAffine;
        use crate::view::model::ViewKind;

        let dsl = "O: d_xyz_f_f_f 0 0 1\nA: d_xyz_f_f_f 1 0 1\nC: c_circle_cp_d_d O A\nL: l_abc_f_f_f 0 1 -3\ndd: dd_ins_l_c L C\n";
        let mut m = Monkey::from_dsl(dsl).expect("解析成功");
        m.solve();
        let dd_id = m.id_of("dd").unwrap();
        let o_id = m.id_of("O").unwrap();
        let view = ViewData::default_for(ViewKind::Complex);
        let cam = match view.to_projection() {
            ViewProjection::Complex(cam) => cam,
            _ => panic!("应为复仿射视图"),
        };
        let aspect = 800.0 / 600.0;
        let vp = [800.0, 600.0];

        // 实点 O 在实面可选中
        let o_ndc = cam.real_world_to_ndc(0.0, 0.0, aspect).unwrap();
        assert_eq!(pick(&m, &view, vp, o_ndc, None), Some(o_id));

        // 虚骈点的分点 (±i√8, 3)：点击 X 复面投影应选中整个骈点
        let p = ComplexAffine {
            x_re: 0.0,
            x_im: 8.0_f64.sqrt(),
            y_re: 3.0,
            y_im: 0.0,
        };
        let proj = cam.project_point(p, aspect);
        // 虚点不画实平面上的点，因此实面投影位置不选中 dd（该处落在直线 L 上会选中 L）。
        let real_ndc = proj[0].expect("实面投影在范围内");
        assert_ne!(pick(&m, &view, vp, real_ndc, None), Some(dd_id));
        for face in 1..3 {
            let ndc = proj[face].expect("投影应在虚面内");
            assert_eq!(
                pick(&m, &view, vp, ndc, None),
                Some(dd_id),
                "点击第 {face} 个面的投影应选中 dd"
            );
        }
    }
}
