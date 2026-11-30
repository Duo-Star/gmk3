// src/gmk3_app/telescope.rs
//! Telescope：对象名牌控件。
//!
//! 布局（窄长条，宽度随名字自适应）：
//!
//! ```text
//! ┌─ 圆角色块（本体色底 + 示意图标，见 [`icon_plan`]）─┬─ 对象名 ─┬─ 类型简写（右上角）┐
//! └  整条底色为对象色淡色（[`Palette::chip`]）；名字色 [`Palette::on_chip`]   ┘
//! ```
//!
//! 示意图标先由**纯函数** [`icon_plan`] 计算成归一化 `[-1,1]²` 空间内的图元
//! （世界坐标原坐标系、与画布相机 / Mat33 视角无关，可单元测试），
//! 再由 painter 光栅化到色块内。虚（真复）与退化对象画淡化占位图并加 "img" 角标。

use crate::monkey::theme::Palette;
use crate::monkey::{GeoKind, GeoObject};
use crate::pakoo_forest::geo::{Conic, Ddot, Dot, DXLine, Line, Qdot, XLine};
use eframe::egui;
use egui::{
    Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

/// telescope 高度（pt）。
pub const TELESCOPE_HEIGHT: f32 = 28.0;
/// 图标方块与外缘的空隙（pt）。
pub const TELESCOPE_MARGIN: f32 = 3.0;
/// 图标方块与名字的间距（pt）。
const ICON_GAP: f32 = 6.0;
/// 名字与类型简写的间距（pt）。
const NAME_GAP: f32 = 6.0;
/// 名字字号（pt）。
pub const NAME_FONT_SIZE: f32 = 13.0;
/// 类型简写字号（pt）。
const KIND_FONT_SIZE: f32 = 8.5;
/// 图标方块圆角（pt）。
const ICON_CORNER: u8 = 3;
/// 整条底色圆角（pt）。
const CHIP_CORNER: u8 = 6;
/// 示意图线宽（占方块边长的比例；painter 按边长缩放）。
const PRIM_STROKE: f32 = 0.075;
/// 虚 / 退化对象图元的淡化系数。
const FADED_ALPHA: f32 = 0.55;

/// 交叉直线对的最小 / 最大夹角（弧度）。保持角平分线不变，锐角钳入此区间。
const X_MIN_ANGLE: f32 = 22.0 / 180.0 * std::f32::consts::PI;
const X_MAX_ANGLE: f32 = 85.0 / 180.0 * std::f32::consts::PI;

// ---------------------------------------------------------------------------
// 归一化图元与方案
// ---------------------------------------------------------------------------

/// 归一化图元（`[-1,1]²`，y 向下；painter 映射到图标方块）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prim {
    /// 实心小圆点。
    Dot { c: [f32; 2], r: f32 },
    /// 线段。
    Seg { a: [f32; 2], b: [f32; 2] },
    /// 空心圆。
    Circle { c: [f32; 2], r: f32 },
    /// 虚线圆（虚 / 退化对象的占位）。
    DashedCircle { r: f32 },
    /// 虚线斜线（虚直线占位）。
    DashedDiag,
    /// 居中文本（∞ 等）。
    Text { s: &'static str },
}

/// 示意图方案：归一化图元 + 是否淡化。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IconPlan {
    pub prims: Vec<Prim>,
    /// 虚（真复）或退化对象：淡化绘制并加 "img" 角标。
    pub faded: bool,
}

/// 虚 / 退化对象的通用占位：虚线空圆 + 淡化。
fn faded_placeholder() -> IconPlan {
    IconPlan {
        prims: vec![Prim::DashedCircle { r: 0.42 }],
        faded: true,
    }
}

/// 对象的示意图方案（纯函数；与画布 / 相机无关，结果可单元测试）。
///
/// 永远返回有限图元坐标：非有限分量、虚对象、退化对象都落入占位方案，
/// 不产生 NaN 也不 panic。
pub fn icon_plan(object: &GeoObject) -> IconPlan {
    match object {
        GeoObject::Dot(d) => dot_plan(d),
        GeoObject::Line(l) => line_plan(l),
        GeoObject::Conic(c) => conic_plan(c),
        GeoObject::Ddot(dd) => ddot_plan(dd),
        GeoObject::Qdot(qd) => qdot_plan(qd),
        GeoObject::XLine(xl) => xline_plan(xl),
        GeoObject::DXLine(dxl) => dxline_plan(dxl),
    }
}

/// 点的仿射坐标（有限实数）；无穷远点 / 复点 / 非有限分量返回 `None`。
fn affine(d: &Dot) -> Option<[f64; 2]> {
    let (x, y) = d.to_affine_f64()?;
    if x.is_finite() && y.is_finite() {
        Some([x, y])
    } else {
        None
    }
}

/// 有穷实直线的世界系方向（`ax+by+c=0` 的方向 `(-b, a)`，归一化）；
/// 无穷远 / 虚 / 退化直线返回 `None`。
fn line_dir(l: &Line) -> Option<[f32; 2]> {
    if l.is_at_infinity() || !l.is_real() {
        return None;
    }
    let [a, b, _c] = l.try_to_3f64(1e-12)?;
    let n = (a * a + b * b).sqrt();
    if !n.is_finite() || n <= 1e-12 {
        return None;
    }
    Some([(-b / n) as f32, (a / n) as f32])
}

/// 世界方向 → 图标系方向（y 翻转）。
fn icon_dir(d: [f32; 2]) -> [f32; 2] {
    [d[0], -d[1]]
}

fn dot_plan(d: &Dot) -> IconPlan {
    if d.is_zero() || !d.is_real() {
        return faded_placeholder();
    }
    let Some([x, y, z]) = d.try_to_3f64(1e-12) else {
        return faded_placeholder();
    };
    let n = (x * x + y * y + z * z).sqrt();
    if !n.is_finite() || n <= 1e-12 {
        return faded_placeholder();
    }
    if z.abs() <= 1e-9 * n {
        // 实无穷远点：按方向放在图标边缘
        let dn = (x * x + y * y).sqrt();
        if !dn.is_finite() || dn <= 1e-12 {
            return faded_placeholder();
        }
        let p = icon_dir([(x / dn) as f32, (y / dn) as f32]);
        IconPlan {
            prims: vec![Prim::Dot {
                c: [p[0] * 0.82, p[1] * 0.82],
                r: 0.26,
            }],
            faded: false,
        }
    } else {
        IconPlan {
            prims: vec![Prim::Dot { c: [0.0, 0.0], r: 0.34 }],
            faded: false,
        }
    }
}

fn line_plan(l: &Line) -> IconPlan {
    if l.is_zero() {
        return faded_placeholder();
    }
    if l.is_at_infinity() {
        // 无穷远直线：虚线圆 + ∞
        return IconPlan {
            prims: vec![Prim::DashedCircle { r: 0.5 }, Prim::Text { s: "∞" }],
            faded: false,
        };
    }
    if !l.is_real() {
        // 虚直线：虚线斜线 + img 角标（淡化）
        return IconPlan {
            prims: vec![Prim::DashedDiag],
            faded: true,
        };
    }
    let Some(d) = line_dir(l) else {
        return faded_placeholder();
    };
    let d = icon_dir(d);
    IconPlan {
        prims: vec![Prim::Seg {
            a: [-d[0] * 0.92, -d[1] * 0.92],
            b: [d[0] * 0.92, d[1] * 0.92],
        }],
        faded: false,
    }
}

fn conic_plan(c: &Conic) -> IconPlan {
    if c.is_zero() || !c.is_real() {
        return faded_placeholder();
    }
    // 暂时统一画圆；后续按 conic_classify 绘制具体示意图
    IconPlan {
        prims: vec![Prim::Circle { c: [0.0, 0.0], r: 0.44 }],
        faded: false,
    }
}

fn ddot_plan(dd: &Ddot) -> IconPlan {
    if dd.p().is_zero() || dd.q().is_zero() || !dd.is_real() {
        return faded_placeholder();
    }
    let (Some(p), Some(q)) = (affine(&dd.p()), affine(&dd.q())) else {
        return faded_placeholder();
    };
    let v = [q[0] - p[0], q[1] - p[1]];
    let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if !len.is_finite() || len <= 1e-9 {
        // 重合：单点
        return IconPlan {
            prims: vec![Prim::Dot { c: [0.0, 0.0], r: 0.3 }],
            faded: false,
        };
    }
    // 线性缩放：两圆心距 1.2，中心在原点，保持连线朝向
    let s = 1.2 / len;
    let h = [(v[0] * s / 2.0) as f32, (v[1] * s / 2.0) as f32];
    IconPlan {
        prims: vec![
            Prim::Dot {
                c: [-h[0], h[1]],
                r: 0.16,
            },
            Prim::Dot {
                c: [h[0], -h[1]],
                r: 0.16,
            },
        ],
        faded: false,
    }
}

fn qdot_plan(qd: &Qdot) -> IconPlan {
    if !qd.is_real() {
        return faded_placeholder();
    }
    let (d1, d2) = (qd.ddot_1(), qd.ddot_2());
    let pts = [d1.p(), d1.q(), d2.p(), d2.q()];
    if pts.iter().any(|p| p.is_zero()) {
        return faded_placeholder();
    }
    let Some(c) = affine(&qd.center()) else {
        return faded_placeholder();
    };
    let mut vs = [[0.0f64; 2]; 4];
    let mut max_r2 = 0.0f64;
    for (i, p) in pts.iter().enumerate() {
        let Some(a) = affine(p) else {
            return faded_placeholder();
        };
        vs[i] = [a[0] - c[0], a[1] - c[1]];
        max_r2 = max_r2.max(vs[i][0] * vs[i][0] + vs[i][1] * vs[i][1]);
    }
    let max_r = max_r2.sqrt();
    if !max_r.is_finite() || max_r <= 1e-12 {
        // 四点同心：单点
        return IconPlan {
            prims: vec![Prim::Dot { c: [0.0, 0.0], r: 0.3 }],
            faded: false,
        };
    }
    // 心点居原点；径向软饱和压缩 r' = R0·x/√(1+x²)，四点必在图标内
    const R0: f32 = 0.8;
    let mut prims = Vec::with_capacity(4);
    for v in vs {
        let rn = (v[0] * v[0] + v[1] * v[1]).sqrt();
        let x = (rn / max_r) as f32;
        let rp = R0 * x / (1.0 + x * x).sqrt();
        let p = icon_dir([(v[0] / rn * rp as f64) as f32, (v[1] / rn * rp as f64) as f32]);
        prims.push(Prim::Dot { c: p, r: 0.13 });
    }
    IconPlan { prims, faded: false }
}

/// 无向直线的代表角：方向归入 `[0, π)`。
fn half_angle(d: [f32; 2]) -> f32 {
    let mut a = d[1].atan2(d[0]);
    if a < 0.0 {
        a += std::f32::consts::PI;
    }
    a
}

/// 两条无向直线方向的夹角钳制：保持锐角平分线不变，锐角钳入
/// [`X_MIN_ANGLE`, `X_MAX_ANGLE`]，返回钳制后的两条代表方向。
fn clamp_pair(d1: [f32; 2], d2: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    const PI: f32 = std::f32::consts::PI;
    let a1 = half_angle(d1);
    let a2 = half_angle(d2);
    let mut delta = (a2 - a1).abs();
    // 两线锐角 = min(Δ, π-Δ)；平分线取锐角区间中点
    let mut beta = (a1 + a2) / 2.0;
    if delta > PI / 2.0 {
        delta = PI - delta;
        beta += PI / 2.0;
    }
    beta = half_angle([beta.cos(), beta.sin()]);
    let clamped = delta.clamp(X_MIN_ANGLE, X_MAX_ANGLE);
    let lo = beta - clamped / 2.0;
    let hi = beta + clamped / 2.0;
    ([lo.cos(), lo.sin()], [hi.cos(), hi.sin()])
}

/// 交叉直线：过原点画钳角后的两条线。
fn xline_plan(xl: &XLine) -> IconPlan {
    if xl.is_zero() || !xl.is_real() {
        return faded_placeholder();
    }
    let (Some(d1), Some(d2)) = (line_dir(&xl.lm()), line_dir(&xl.ln())) else {
        return faded_placeholder();
    };
    let (d1, d2) = clamp_pair(d1, d2);
    let mut prims = Vec::with_capacity(2);
    for d in [d1, d2] {
        let di = icon_dir(d);
        prims.push(Prim::Seg {
            a: [-di[0] * 0.92, -di[1] * 0.92],
            b: [di[0] * 0.92, di[1] * 0.92],
        });
    }
    IconPlan { prims, faded: false }
}

/// 一对交叉直线：两中心的中点居原点；两中心沿其连线方向以软饱和压缩
/// `r' = 0.45·x/√(1+x²)`（x = 世界中心距/2）放置，恒落在内切圆 50% 半径内
/// （最小分离 0.12 防重叠）；各处画钳角后的交叉对 + 中心小空心点。
fn dxline_plan(dxl: &DXLine) -> IconPlan {
    if dxl.xlm().is_zero() || dxl.xln().is_zero() || !dxl.is_real() {
        return faded_placeholder();
    }
    let (Some(c1), Some(c2)) = (affine(&dxl.xlm().center()), affine(&dxl.xln().center())) else {
        return faded_placeholder();
    };
    let d = [c2[0] - c1[0], c2[1] - c1[1]];
    let dist = (d[0] * d[0] + d[1] * d[1]).sqrt();
    if !dist.is_finite() {
        return faded_placeholder();
    }
    let (unit, r) = if dist <= 1e-9 {
        ([1.0f32, 0.0f32], 0.0f32)
    } else {
        let u = [(d[0] / dist) as f32, (d[1] / dist) as f32];
        let x = (dist / 2.0) as f32;
        let r = 0.45 * x / (1.0 + x * x).sqrt();
        (u, r.max(0.12))
    };
    // 两锚点（世界系 ±r·unit，中点在原点），图标 y 翻转
    let a1 = [-unit[0] * r, unit[1] * r];
    let a2 = [unit[0] * r, -unit[1] * r];
    let mut prims = Vec::with_capacity(6);
    for (anchor, xl) in [(a1, dxl.xlm()), (a2, dxl.xln())] {
        let (Some(d1), Some(d2)) = (line_dir(&xl.lm()), line_dir(&xl.ln())) else {
            return faded_placeholder();
        };
        let (d1, d2) = clamp_pair(d1, d2);
        for d in [d1, d2] {
            let di = icon_dir(d);
            prims.push(Prim::Seg {
                a: [anchor[0] - di[0], anchor[1] - di[1]],
                b: [anchor[0] + di[0], anchor[1] + di[1]],
            });
        }
    }
    // 中心标记（小空心点）
    prims.push(Prim::Circle { c: a1, r: 0.07 });
    prims.push(Prim::Circle { c: a2, r: 0.07 });
    IconPlan { prims, faded: false }
}

// ---------------------------------------------------------------------------
// 光栅化与控件
// ---------------------------------------------------------------------------

fn rgba32(c: [f32; 4]) -> Color32 {
    let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(f(c[0]), f(c[1]), f(c[2]), f(c[3]))
}

/// gamma 空间混色（UI 着色用；与 egui 面板色叠加足够）。
fn mix32(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// 在图标方块内光栅化方案。
fn paint_plan(painter: &egui::Painter, icon_rect: Rect, plan: &IconPlan, content: Color32) {
    let side = icon_rect.width().min(icon_rect.height());
    let center = icon_rect.center();
    let m = |p: [f32; 2]| pos2(center.x + p[0] * side * 0.5, center.y + p[1] * side * 0.5);
    let alpha = if plan.faded { FADED_ALPHA } else { 1.0 };
    let color = content.gamma_multiply(alpha);
    let stroke = Stroke::new((PRIM_STROKE * side).max(1.0), color);
    let painter = painter.with_clip_rect(icon_rect);

    for prim in &plan.prims {
        match *prim {
            Prim::Dot { c, r } => {
                painter.circle_filled(m(c), r * side * 0.5, color);
            }
            Prim::Seg { a, b } => {
                painter.line_segment([m(a), m(b)], stroke);
            }
            Prim::Circle { c, r } => {
                painter.circle_stroke(m(c), r * side * 0.5, stroke);
            }
            Prim::DashedCircle { r } => {
                // 手工虚线圆（无分配）
                let n = 16;
                for i in 0..n {
                    let a0 = (i as f32 / n as f32) * std::f32::consts::TAU;
                    let a1 = ((i as f32 + 0.55) / n as f32) * std::f32::consts::TAU;
                    painter.line_segment(
                        [
                            m(c_of(a0, r)),
                            m(c_of(a1, r)),
                        ],
                        stroke,
                    );
                }
            }
            Prim::DashedDiag => {
                // 手工虚线斜线（无分配）
                let d = [0.66f32, -0.66f32];
                for i in 0..4 {
                    let t0 = -0.92 + i as f32 * 0.6;
                    let t1 = t0 + 0.36;
                    painter.line_segment(
                        [m([t0 * d[0], t0 * d[1]]), m([t1 * d[0], t1 * d[1]])],
                        stroke,
                    );
                }
            }
            Prim::Text { s } => {
                painter.text(
                    m([0.0, 0.0]),
                    Align2::CENTER_CENTER,
                    s,
                    FontId::proportional(side * 0.5),
                    color,
                );
            }
        }
    }

    // 虚 / 退化对象：右下角 "img" 角标
    if plan.faded {
        painter.text(
            icon_rect.right_bottom() + vec2(-1.0, 1.0),
            Align2::RIGHT_BOTTOM,
            "img",
            FontId::proportional(5.5),
            color,
        );
    }
}

fn c_of(a: f32, r: f32) -> [f32; 2] {
    [a.cos() * r, a.sin() * r]
}

/// telescope 的内容描述。
pub struct TelescopeSpec<'a> {
    pub name: &'a str,
    pub kind: GeoKind,
    /// 解算值；未解算（`None`）显示占位示意图。
    pub object: Option<&'a GeoObject>,
    pub palette: Palette,
    pub dark: bool,
    pub selected: bool,
}

/// 文本宽度（pt）。
pub fn text_width(ui: &Ui, text: &str, size: f32) -> f32 {
    ui.ctx().fonts_mut(|f| {
        f.layout_no_wrap(text.to_owned(), FontId::proportional(size), Color32::WHITE)
            .size()
            .x
    })
}

/// telescope 的宽度（与 [`telescope`] 完全一致的计算；对象列表排版用）。
pub fn telescope_width(ui: &Ui, spec: &TelescopeSpec<'_>) -> f32 {
    let icon_side = TELESCOPE_HEIGHT - 2.0 * TELESCOPE_MARGIN;
    TELESCOPE_MARGIN
        + icon_side
        + ICON_GAP
        + text_width(ui, spec.name, NAME_FONT_SIZE)
        + NAME_GAP
        + text_width(ui, spec.kind.cn_short(), KIND_FONT_SIZE)
        + TELESCOPE_MARGIN
}

/// 字面量（实数实参）名牌的宽度（无图标版 telescope）。
pub fn literal_telescope_width(ui: &Ui, text: &str) -> f32 {
    TELESCOPE_MARGIN
        + text_width(ui, text, NAME_FONT_SIZE)
        + NAME_GAP
        + text_width(ui, "实数", KIND_FONT_SIZE)
        + TELESCOPE_MARGIN
}

/// 字面量（实数实参）名牌：与 telescope 同底 / 同字号，但不画图标，
/// 右上角标注类型「实数」。配色固定为 `Atom`（与默认对象一致）。
pub fn literal_telescope(ui: &mut Ui, text: &str, dark: bool) -> egui::Response {
    let width = literal_telescope_width(ui, text);
    let (rect, response) = ui.allocate_exact_size(vec2(width, TELESCOPE_HEIGHT), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let chip = rgba32(Palette::Atom.chip(dark));
    let on_chip = rgba32(Palette::Atom.on_chip(dark));
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(CHIP_CORNER), chip);
    p.text(
        pos2(rect.left() + TELESCOPE_MARGIN, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(NAME_FONT_SIZE),
        on_chip,
    );
    p.text(
        rect.right_top() + vec2(-TELESCOPE_MARGIN, TELESCOPE_MARGIN),
        Align2::RIGHT_TOP,
        "实数",
        FontId::proportional(KIND_FONT_SIZE),
        on_chip.gamma_multiply(0.65),
    );
    response
}

/// 绘制一条 telescope，返回点击响应。
pub fn telescope(ui: &mut Ui, spec: &TelescopeSpec<'_>) -> egui::Response {
    let width = telescope_width(ui, spec);
    let (rect, response) = ui.allocate_exact_size(vec2(width, TELESCOPE_HEIGHT), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }

    let base = rgba32(spec.palette.resolve(spec.dark));
    let chip = rgba32(spec.palette.chip(spec.dark));
    let on_chip = rgba32(spec.palette.on_chip(spec.dark));
    let content = rgba32(spec.palette.content(spec.dark));

    let p = ui.painter();

    // 整条底色（选中：底色向本体色加强 + 描边环）
    let chip_color = if spec.selected {
        mix32(chip, base, 0.35)
    } else {
        chip
    };
    p.rect_filled(rect, CornerRadius::same(CHIP_CORNER), chip_color);
    if spec.selected {
        p.rect_stroke(
            rect,
            CornerRadius::same(CHIP_CORNER),
            Stroke::new(1.5, base),
            StrokeKind::Inside,
        );
    }

    // 图标方块（本体色底 + 示意图）
    let icon_rect = Rect::from_min_size(
        pos2(
            rect.left() + TELESCOPE_MARGIN,
            rect.top() + TELESCOPE_MARGIN,
        ),
        vec2(
            TELESCOPE_HEIGHT - 2.0 * TELESCOPE_MARGIN,
            TELESCOPE_HEIGHT - 2.0 * TELESCOPE_MARGIN,
        ),
    );
    p.rect_filled(icon_rect, CornerRadius::same(ICON_CORNER), base);
    match spec.object {
        Some(obj) => paint_plan(p, icon_rect, &icon_plan(obj), content),
        None => paint_plan(
            p,
            icon_rect,
            &IconPlan {
                prims: vec![Prim::DashedCircle { r: 0.42 }],
                faded: true,
            },
            content,
        ),
    }

    // 对象名（垂直居中）
    p.text(
        pos2(icon_rect.right() + ICON_GAP, rect.center().y),
        Align2::LEFT_CENTER,
        spec.name,
        FontId::proportional(NAME_FONT_SIZE),
        on_chip,
    );

    // 类型简写（右上角小字）
    p.text(
        rect.right_top() + vec2(-TELESCOPE_MARGIN, TELESCOPE_MARGIN),
        Align2::RIGHT_TOP,
        spec.kind.cn_short(),
        FontId::proportional(KIND_FONT_SIZE),
        on_chip.gamma_multiply(0.65),
    );

    response
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pakoo_forest::geo::{Conic, Ddot, Dot, Line, XLine};
    use crate::pakoo_forest::calc::Complex;

    fn seg_angle(seg: &Prim) -> f32 {
        let Prim::Seg { a, b } = *seg else {
            panic!("期望线段：{seg:?}");
        };
        half_angle([b[0] - a[0], b[1] - a[1]])
    }

    /// 两线段（无向）锐角（度）。
    fn seg_delta_deg(s1: &Prim, s2: &Prim) -> f32 {
        let d = (seg_angle(s1) - seg_angle(s2)).abs();
        let d = d.min(std::f32::consts::PI - d);
        d.to_degrees()
    }

    fn all_finite(plan: &IconPlan) -> bool {
        plan.prims.iter().all(|p| match p {
            Prim::Dot { c, r } => c.iter().chain([r]).all(|x| x.is_finite()),
            Prim::Seg { a, b } => a.iter().chain(b).all(|x| x.is_finite()),
            Prim::Circle { c, r } => c.iter().chain([r]).all(|x| x.is_finite()),
            Prim::DashedCircle { r } => r.is_finite(),
            Prim::DashedDiag | Prim::Text { .. } => true,
        })
    }

    #[test]
    fn plans_cover_all_kinds() {
        let p = Dot::from_affine_f64(1.0, 2.0);
        let q = Dot::from_affine_f64(3.0, 1.0);
        let cases: Vec<(GeoObject, GeoKind)> = vec![
            (GeoObject::Dot(p), GeoKind::Dot),
            (GeoObject::Line(Line::X_AXIS), GeoKind::Line),
            (GeoObject::Line(Line::INF), GeoKind::Line),
            (GeoObject::Conic(Conic::UNIT_CIRCLE), GeoKind::Conic),
            (GeoObject::Ddot(Ddot::new(p, q)), GeoKind::Ddot),
            (GeoObject::XLine(XLine::XY_AXIS), GeoKind::XLine),
            (
                GeoObject::Qdot(Qdot::new(p, q, Dot::from_affine_f64(4.0, 2.0), Dot::from_affine_f64(0.0, 0.0))),
                GeoKind::Qdot,
            ),
        ];
        for (obj, kind) in cases {
            let plan = icon_plan(&obj);
            assert_eq!(obj.kind(), kind);
            assert!(!plan.prims.is_empty(), "{kind:?} 方案非空");
            assert!(all_finite(&plan), "{kind:?} 图元坐标有限");
            assert!(!plan.faded, "{kind:?} 实对象不淡化");
        }
    }

    #[test]
    fn imaginary_and_zero_fall_back() {
        // 虚圆点 / 虚直线 → 淡化占位
        let i_dot = icon_plan(&GeoObject::Dot(Dot::I));
        assert!(i_dot.faded);
        let i_line = icon_plan(&GeoObject::Line(Line::new(
            Complex::ONE,
            Complex::I,
            Complex::ZERO,
        )));
        assert!(i_line.faded);
        // 零对象 → 淡化占位
        let zero_dot = icon_plan(&GeoObject::Dot(Dot::new(
            Complex::ZERO,
            Complex::ZERO,
            Complex::ZERO,
        )));
        assert!(zero_dot.faded);
        let zero_line = icon_plan(&GeoObject::Line(Line::new(
            Complex::ZERO,
            Complex::ZERO,
            Complex::ZERO,
        )));
        assert!(zero_line.faded);
        // NaN 分量不 panic、落入占位
        let nan_dot = icon_plan(&GeoObject::Dot(Dot::new(
            Complex::new(f64::NAN, 0.0),
            Complex::ONE,
            Complex::ONE,
        )));
        assert!(all_finite(&nan_dot), "NaN 落入占位且图元有限");
    }

    #[test]
    fn xline_clamps_small_and_large_angles() {
        // 近平行对 → 钳到 22°
        let xl = XLine::new(
            Line::from_f64s(1.0, -1.0, 0.0),          // y = x
            Line::from_f64s(1.0, -1.001, 0.0),        // 夹角 ~0.03°
        );
        let plan = xline_plan(&xl);
        let segs: Vec<&Prim> = plan.prims.iter().filter(|p| matches!(p, Prim::Seg { .. })).collect();
        assert_eq!(segs.len(), 2);
        assert!(
            seg_delta_deg(segs[0], segs[1]) >= X_MIN_ANGLE.to_degrees() - 0.5,
            "小夹角被钳大"
        );
        // 垂直对 → 钳到 85°
        let xl2 = XLine::new(Line::X_AXIS, Line::Y_AXIS);
        let plan2 = xline_plan(&xl2);
        let segs2: Vec<&Prim> = plan2.prims.iter().filter(|p| matches!(p, Prim::Seg { .. })).collect();
        assert!(
            seg_delta_deg(segs2[0], segs2[1]) <= X_MAX_ANGLE.to_degrees() + 0.5,
            "大夹角被钳小"
        );
    }

    #[test]
    fn qdot_points_stay_inside_icon() {
        // 一个远点 + 三个近点：软饱和后四点都在归一化域内
        let qd = Qdot::new(
            Dot::from_affine_f64(0.0, 0.0),
            Dot::from_affine_f64(1.0, 0.5),
            Dot::from_affine_f64(0.5, 1.0),
            Dot::from_affine_f64(50.0, 0.0), // 远点
        );
        let plan = qdot_plan(&qd);
        let dots: Vec<&Prim> = plan.prims.iter().filter(|p| matches!(p, Prim::Dot { .. })).collect();
        assert_eq!(dots.len(), 4);
        for d in dots.iter() {
            let Prim::Dot { c, r } = **d else { unreachable!() };
            let rad = (c[0] * c[0] + c[1] * c[1]).sqrt();
            assert!(
                rad + r <= 1.0 + 1e-4,
                "点 ({c:?}, r={r}) 应在图标内"
            );
        }
        // 远点在软饱和下被压到图标半径 ~57%（0.8/√2）处，而非出界
        let Prim::Dot { c: far, .. } = *dots[3] else {
            unreachable!()
        };
        assert!(
            (far[0] * far[0] + far[1] * far[1]).sqrt() > 0.5,
            "远点被非线性压缩到边缘附近"
        );
    }

    #[test]
    fn dxline_centers_within_half_inradius() {
        // 两中心相距很远 → 仍落在内切圆 50% 半径内
        let mk = |c1: (f64, f64), c2: (f64, f64)| {
            let make_xl = |cx: f64, cy: f64| {
                let p = Dot::from_affine_f64(cx, cy);
                XLine::from_d4(
                    p,
                    Dot::from_affine_f64(cx + 1.0, cy),
                    p,
                    Dot::from_affine_f64(cx, cy + 1.0),
                )
            };
            DXLine::new(make_xl(c1.0, c1.1), make_xl(c2.0, c2.1))
        };
        let dxl = mk((0.0, 0.0), (100.0, 0.0));
        let plan = dxline_plan(&dxl);
        assert!(all_finite(&plan));
        // 中心标记（空心圆）：中心坐标在 0.5 半径内（含标记描边则允许略超）
        for prim in &plan.prims {
            if let Prim::Circle { c, r } = *prim {
                let rad = (c[0] * c[0] + c[1] * c[1]).sqrt();
                assert!(
                    rad <= 0.5 + 1e-4,
                    "交叉中心 ({c:?}) 应在 50% 内切圆内"
                );
                assert!(r > 0.0);
            }
        }
        // 两个中心标记
        let centers = plan
            .prims
            .iter()
            .filter(|p| matches!(p, Prim::Circle { .. }))
            .count();
        assert_eq!(centers, 2);
    }

    #[test]
    fn sample_produces_finite_plans() {
        // 样例全部对象产出有限方案（虚/退化走占位）
        let mut monkey = crate::monkey::Monkey::from_dsl(include_str!("../../examples/sample.gmk3"))
            .expect("样例解析成功");
        monkey.solve();
        for stmt in monkey.stmts() {
            let Some(obj) = monkey.value_of(stmt.id) else {
                continue;
            };
            let plan = icon_plan(obj);
            assert!(all_finite(&plan), "{} 图元坐标有限", stmt.name);
        }
    }

    #[test]
    fn widget_smoke_renders_sample_without_panic() {
        // headless egui：对样例全部对象真实跑一遍控件光栅化（含文本测量），
        // 验证无 panic、控件矩形有限
        let mut monkey = crate::monkey::Monkey::from_dsl(include_str!("../../examples/sample.gmk3"))
            .expect("样例解析成功");
        monkey.solve();
        let ctx = egui::Context::default();
        let out = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                egui::ScrollArea::horizontal().show(ui, |ui| {
                    for stmt in monkey.stmts() {
                        if stmt.out_index != 0 {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            for oid in monkey.group_of(stmt.id) {
                                let spec = TelescopeSpec {
                                    name: monkey.name_of(oid),
                                    kind: monkey.kind_of(oid).unwrap_or(GeoKind::Dot),
                                    object: monkey.value_of(oid),
                                    palette: Palette::Atom,
                                    dark: true,
                                    selected: false,
                                };
                                let resp = telescope(ui, &spec);
                                assert!(resp.rect.is_finite(), "控件矩形有限");
                            }
                            for arg in &stmt.args {
                                if let crate::monkey::Arg::Lit(x) = arg {
                                    let resp = literal_telescope(ui, &format!("{x}"), true);
                                    assert!(resp.rect.is_finite(), "字面量名牌矩形有限");
                                }
                            }
                        });
                    }
                });
            });
        });
        out.drop_without_applying_deltas();
    }
}
