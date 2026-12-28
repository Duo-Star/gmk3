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
//!
//! 可见性单独占用「图标方框」这一视觉通道：可见 = 本体色实心底 + 反色图元；
//! 隐藏（`# hidden` / 属性栏 Visible 关闭）= 只留本体色空心描边、图元翻转为本体色。
//! 它与整条名牌上的选中环、以及构造排除时的整体半透明互不重叠。

use crate::i18n::{self, Text};
use crate::lang::Lang;
use crate::monkey::theme::Palette;
use crate::monkey::{GeoKind, GeoObject};
use crate::pakoo_forest::geo::{
    Conic, ConicClass, DXLine, Ddot, Dot, Line, Qdot, TLine, Tcir, Tdot, XLine,
};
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
/// 隐藏对象图标方框的描边宽度（pt）。空心方框代替实心底，图元翻转为本体色。
const HIDDEN_ICON_STROKE: f32 = 1.5;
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
    /// 布尔值图标：中央大写 T（真）/ F（假）。
    Bool(bool),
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
        GeoObject::Tdot(t) => tdot_plan(t),
        GeoObject::TLine(tl) => tline_plan(tl),
        GeoObject::Tcir(tc) => tcir_plan(tc),
        GeoObject::Bool(value) => bool_plan(*value),
        GeoObject::Float(_) => IconPlan {
            prims: vec![Prim::Text { s: "f" }],
            faded: false,
        },
    }
}

/// 布尔值图标：粗显的 T / F 字母，直接由值决定。
fn bool_plan(value: bool) -> IconPlan {
    IconPlan {
        prims: vec![Prim::Bool(value)],
        faded: false,
    }
}

/// 某一类几何对象的「典型固定样貌」示意图（与具体对象无关）。
///
/// 专用于待定条里的未定对象占位：每种类型都用一个稳定、可辨识的固定图元，
/// 例如圆锥曲线固定为倾斜椭圆。坐标全部在 `[-1,1]²` 内且有限。
pub fn kind_icon_plan(kind: GeoKind) -> IconPlan {
    let prims = match kind {
        GeoKind::Dot => vec![Prim::Dot {
            c: [0.0, 0.0],
            r: 0.30,
        }],
        GeoKind::Line => vec![Prim::Seg {
            a: [-0.86, 0.52],
            b: [0.86, -0.52],
        }],
        GeoKind::Conic => {
            // 固定倾斜椭圆：长轴约 -24°，不随任何真实曲线变化。
            let angle = -24.0_f32.to_radians();
            let (sn, cs) = angle.sin_cos();
            let u = [cs, sn];
            let v = [-sn, cs];
            let a = 0.60_f32;
            let b = 0.36_f32;
            sampled_plan(
                |t| {
                    let (ct, st) = (t.cos(), t.sin());
                    [u[0] * a * ct + v[0] * b * st, u[1] * a * ct + v[1] * b * st]
                },
                0.0,
                std::f32::consts::TAU,
            )
        }
        GeoKind::Ddot => vec![
            Prim::Dot {
                c: [-0.34, 0.20],
                r: 0.20,
            },
            Prim::Dot {
                c: [0.34, -0.20],
                r: 0.20,
            },
        ],
        GeoKind::Qdot => vec![
            Prim::Dot {
                c: [0.0, -0.56],
                r: 0.16,
            },
            Prim::Dot {
                c: [0.56, 0.0],
                r: 0.16,
            },
            Prim::Dot {
                c: [0.0, 0.56],
                r: 0.16,
            },
            Prim::Dot {
                c: [-0.56, 0.0],
                r: 0.16,
            },
        ],
        GeoKind::XLine => vec![
            Prim::Seg {
                a: [-0.84, 0.58],
                b: [0.84, -0.58],
            },
            Prim::Seg {
                a: [-0.84, -0.58],
                b: [0.84, 0.58],
            },
        ],
        GeoKind::DXLine => {
            // 左右两组交叉线，中心带小空心点。
            let anchors = [[-0.44_f32, 0.16_f32], [0.44, -0.16]];
            let d1 = [0.80_f32, -0.60];
            let d2 = [0.80_f32, 0.60];
            let arm = 0.30_f32;
            let mut out = Vec::with_capacity(6);
            for anchor in anchors {
                for d in [d1, d2] {
                    out.push(Prim::Seg {
                        a: [anchor[0] - d[0] * arm, anchor[1] - d[1] * arm],
                        b: [anchor[0] + d[0] * arm, anchor[1] + d[1] * arm],
                    });
                }
                out.push(Prim::Circle { c: anchor, r: 0.07 });
            }
            out
        }
        GeoKind::Tdot => vec![
            Prim::Dot {
                c: [0.0, -0.62],
                r: 0.16,
            },
            Prim::Dot {
                c: [-0.62, 0.50],
                r: 0.16,
            },
            Prim::Dot {
                c: [0.62, 0.50],
                r: 0.16,
            },
        ],
        GeoKind::TLine => vec![
            Prim::Seg {
                a: [0.0, -0.62],
                b: [-0.62, 0.50],
            },
            Prim::Seg {
                a: [-0.62, 0.50],
                b: [0.62, 0.50],
            },
            Prim::Seg {
                a: [0.62, 0.50],
                b: [0.0, -0.62],
            },
        ],
        GeoKind::Tcir => vec![
            Prim::Circle {
                c: [0.0, -0.38],
                r: 0.30,
            },
            Prim::Circle {
                c: [-0.42, 0.36],
                r: 0.30,
            },
            Prim::Circle {
                c: [0.42, 0.36],
                r: 0.30,
            },
        ],
        // 布尔类型占位用 T（实际对象按 true/false 分别显示 T / F）。
        GeoKind::Bool => vec![Prim::Bool(true)],
        GeoKind::Float => vec![Prim::Text { s: "f" }],
    };
    IconPlan {
        prims,
        faded: false,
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
            prims: vec![Prim::Dot {
                c: [0.0, 0.0],
                r: 0.34,
            }],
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

/// 圆锥曲线分类容差（与内核归一化判零一致；取太宽会把极扁椭圆误判为退化直线）。
const CONIC_CLASS_EPS: f64 = 1e-12;
/// 图标内曲线采样段数（椭圆整圈 / 双曲线单支 / 抛物线）。
const CONIC_SAMPLES: usize = 56;
/// 图标椭圆长半轴（归一化）。
const ICON_ELLIPSE_A: f32 = 0.62;
/// 图标双曲线横半轴（归一化）。
const ICON_HYPER_A: f32 = 0.45;
/// 图标抛物线固定焦准距标定（张口固定；越小越弯，避免画成扁浅弧线）。
const ICON_PARABOLA_F: f32 = 0.14;
/// 图标抛物线横向半宽（归一化）；与焦准距一起决定占用图标的大小。
const ICON_PARABOLA_HALF_WIDTH: f32 = 0.72;
/// 图标平行线间距（固定值）。
const ICON_PARALLEL_GAP: f32 = 0.5;
/// 椭圆离心率软拐点与饱和宽度：常规区恒等，极端区平滑逼近 0.93。
const ELLIPSE_E_KNEE: f64 = 0.8;
const ELLIPSE_E_TAU: f64 = 0.13;
/// 双曲线离心率软拐点与饱和宽度：常规区恒等，极端区平滑放宽到约 2.8
/// （短长轴比 b/a = √(e²−1) 可达约 2.6，张开变化明显可见）。
const HYPER_E_KNEE: f64 = 1.5;
const HYPER_E_TAU: f64 = 1.3;

/// 世界方向 `(dx, dy)` → 图标单位方向（y 翻转）；退化时返回 `None`。
fn icon_unit(dx: f64, dy: f64) -> Option<[f32; 2]> {
    let n = (dx * dx + dy * dy).sqrt();
    if !n.is_finite() || n <= 1e-12 {
        return None;
    }
    Some([(dx / n) as f32, -(dy / n) as f32])
}

/// 图标空间内逆时针旋转 90°。
fn perp_icon(d: [f32; 2]) -> [f32; 2] {
    [-d[1], d[0]]
}

/// 椭圆离心率 → 图标离心率（软拐点非线性压缩，恒有界）。
fn icon_eccentricity_ellipse(e: f64) -> f64 {
    if !e.is_finite() {
        return 0.0;
    }
    if e <= ELLIPSE_E_KNEE {
        e.max(0.0)
    } else {
        ELLIPSE_E_KNEE + ELLIPSE_E_TAU * ((e - ELLIPSE_E_KNEE) / ELLIPSE_E_TAU).tanh()
    }
}

/// 双曲线离心率 → 图标离心率（软拐点非线性压缩，恒 `> 1`）。
fn icon_eccentricity_hyperbola(e: f64) -> f64 {
    if !e.is_finite() {
        return HYPER_E_KNEE;
    }
    let v = if e <= HYPER_E_KNEE {
        e
    } else {
        HYPER_E_KNEE + HYPER_E_TAU * ((e - HYPER_E_KNEE) / HYPER_E_TAU).tanh()
    };
    v.max(1.0 + 1e-6)
}

/// 实离心率（复离心率的实部；虚部不可忽略时返回 `None`）。
fn real_eccentricity(c: &Conic) -> Option<f64> {
    let e = c.conic_eccentricity();
    if e.im.abs() > 1e-6 || !e.re.is_finite() {
        return None;
    }
    Some(e.re)
}

/// 四个主直径交点中离中心最远的实点：`(方向, 距离²)`。
fn farthest_vertex(c: &Conic, center: [f64; 2]) -> Option<([f64; 2], f64)> {
    let qd = c.conic_vertices();
    let mut best: Option<([f64; 2], f64)> = None;
    for p in [
        qd.ddot_1().p(),
        qd.ddot_1().q(),
        qd.ddot_2().p(),
        qd.ddot_2().q(),
    ] {
        let Some(a) = affine(&p) else { continue };
        let v = [a[0] - center[0], a[1] - center[1]];
        let r2 = v[0] * v[0] + v[1] * v[1];
        if !r2.is_finite() {
            continue;
        }
        if best.map_or(true, |(_, b)| r2 > b) {
            best = Some((v, r2));
        }
    }
    best
}

/// 椭圆图标参数：真实主轴方向（图标空间）+ 真实离心率。
fn ellipse_icon_params(c: &Conic) -> Option<([f32; 2], f64)> {
    let center = affine(&c.conic_center())?;
    let (v, r2) = farthest_vertex(c, center)?;
    if r2 <= 1e-24 {
        return None;
    }
    let u = icon_unit(v[0], v[1])?;
    let e = real_eccentricity(c)?;
    if !(0.0..1.0).contains(&e) {
        return None;
    }
    Some((u, e))
}

/// 双曲线图标参数：真实横轴方向（图标空间）+ 真实离心率。
fn hyperbola_icon_params(c: &Conic) -> Option<([f32; 2], f64)> {
    let center = affine(&c.conic_center())?;
    let (v, r2) = farthest_vertex(c, center)?;
    if r2 <= 1e-24 {
        return None;
    }
    let u = icon_unit(v[0], v[1])?;
    let e = real_eccentricity(c)?;
    if !(e > 1.0) {
        return None;
    }
    Some((u, e))
}

/// 抛物线图标方向：直接由二次型系数求对称轴的开口方向（图标空间）。
///
/// 不依赖顶点 / 焦点 Ddot 的相位与先后顺序：抛物线方程
/// `A x² + 2B xy + C y² + 2D xz + 2E yz + F z² = 0` 的二次部分秩 1，
/// 其零特征向量就是对称轴方向；开口朝向由 `(A+C)·(D ux + E uy)` 的符号决定。
/// 失败时退回真实主轴方向。
fn parabola_icon_dir(c: &Conic) -> Option<[f32; 2]> {
    if let Some(dir) = parabola_icon_dir_from_coeffs(c) {
        return Some(dir);
    }
    let axes = c.conic_axes();
    if !axes.lm().is_at_infinity() {
        return line_dir(&axes.lm()).map(icon_dir);
    }
    line_dir(&axes.ln()).map(icon_dir)
}

fn parabola_icon_dir_from_coeffs(c: &Conic) -> Option<[f32; 2]> {
    let m = c.try_to_3x3f64(1e-12)?;
    let scale = m.iter().flatten().fold(0.0_f64, |acc, v| acc.max(v.abs()));
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let a = m[0][0] / scale;
    let b = m[0][1] / scale;
    let cc = m[1][1] / scale;
    let d = m[0][2] / scale;
    let e = m[1][2] / scale;

    // 二次型 [[a, b], [b, cc]] 的零特征向量 = 对称轴方向。
    let (mut ux, mut uy) = if a.hypot(b) >= b.hypot(cc) {
        (b, -a)
    } else {
        (cc, -b)
    };
    let len = ux.hypot(uy);
    if !len.is_finite() || len <= 1e-12 {
        return None;
    }
    ux /= len;
    uy /= len;

    // 非零特征值 = trace = a + cc；线性项在该方向的投影 = d·ux + e·uy。
    // 开口沿 +u 当且仅当 lambda * l_u < 0。
    let orient = (a + cc) * (d * ux + e * uy);
    if !orient.is_finite() || orient == 0.0 {
        return None;
    }
    if orient > 0.0 {
        ux = -ux;
        uy = -uy;
    }
    icon_unit(ux, uy)
}

/// 由采样函数生成折线段图元（相邻采样点成段）。
fn sampled_plan(mut f: impl FnMut(f32) -> [f32; 2], t_from: f32, t_to: f32) -> Vec<Prim> {
    let mut prims = Vec::with_capacity(CONIC_SAMPLES);
    let mut prev: Option<[f32; 2]> = None;
    for i in 0..=CONIC_SAMPLES {
        let t = t_from + (t_to - t_from) * (i as f32) / (CONIC_SAMPLES as f32);
        let p = f(t);
        if let Some(q) = prev {
            prims.push(Prim::Seg { a: q, b: p });
        }
        prev = Some(p);
    }
    prims
}

fn ellipse_plan(c: &Conic) -> Option<IconPlan> {
    let (u, e) = ellipse_icon_params(c)?;
    let ei = icon_eccentricity_ellipse(e) as f32;
    let a = ICON_ELLIPSE_A;
    let b = a * (1.0 - ei * ei).max(0.0).sqrt();
    if !b.is_finite() || b <= 0.02 {
        return None;
    }
    let v = perp_icon(u);
    Some(IconPlan {
        prims: sampled_plan(
            |t| {
                let (cs, sn) = (t.cos(), t.sin());
                [u[0] * a * cs + v[0] * b * sn, u[1] * a * cs + v[1] * b * sn]
            },
            0.0,
            std::f32::consts::TAU,
        ),
        faded: false,
    })
}

fn hyperbola_plan(c: &Conic) -> Option<IconPlan> {
    let (u, e) = hyperbola_icon_params(c)?;
    let ei = icon_eccentricity_hyperbola(e) as f32;
    let a = ICON_HYPER_A;
    let b = a * (ei * ei - 1.0).max(0.0).sqrt();
    if !b.is_finite() {
        return None;
    }
    let v = perp_icon(u);
    let mut prims = sampled_plan(
        |t| {
            let (ch, sh) = (t.cosh(), t.sinh());
            [u[0] * a * ch + v[0] * b * sh, u[1] * a * ch + v[1] * b * sh]
        },
        -1.6,
        1.6,
    );
    // 第二支：整体取反
    prims.extend(sampled_plan(
        |t| {
            let (ch, sh) = (t.cosh(), t.sinh());
            [
                -(u[0] * a * ch + v[0] * b * sh),
                -(u[1] * a * ch + v[1] * b * sh),
            ]
        },
        -1.6,
        1.6,
    ));
    Some(IconPlan {
        prims,
        faded: false,
    })
}

fn parabola_plan(c: &Conic) -> Option<IconPlan> {
    let u = parabola_icon_dir(c)?;
    let v = perp_icon(u);
    let f = ICON_PARABOLA_F;
    let t_max = ICON_PARABOLA_HALF_WIDTH;
    let s_max = t_max * t_max / (4.0 * f);
    // 让曲线在开口方向上以图标中心对称分布，并保证端点落在内切圆内。
    let base = [-u[0] * s_max * 0.5, -u[1] * s_max * 0.5];
    Some(IconPlan {
        prims: sampled_plan(
            |t| {
                let s = t * t / (4.0 * f);
                [base[0] + u[0] * s + v[0] * t, base[1] + u[1] * s + v[1] * t]
            },
            -t_max,
            t_max,
        ),
        faded: false,
    })
}

fn crossed_lines_plan(c: &Conic) -> Option<IconPlan> {
    let (l1, l2) = c.parametrization(1e-12).lines()?;
    let (d1, d2) = clamp_pair(line_dir(&l1)?, line_dir(&l2)?);
    let mut prims = Vec::with_capacity(2);
    for d in [d1, d2] {
        let di = icon_dir(d);
        prims.push(Prim::Seg {
            a: [-di[0] * 0.92, -di[1] * 0.92],
            b: [di[0] * 0.92, di[1] * 0.92],
        });
    }
    Some(IconPlan {
        prims,
        faded: false,
    })
}

fn parallel_lines_plan(c: &Conic) -> Option<IconPlan> {
    let (l1, _) = c.parametrization(1e-12).lines()?;
    let di = icon_dir(line_dir(&l1)?);
    let n = perp_icon(di);
    let h = ICON_PARALLEL_GAP * 0.5;
    let mut prims = Vec::with_capacity(2);
    for s in [-h, h] {
        let o = [n[0] * s, n[1] * s];
        prims.push(Prim::Seg {
            a: [o[0] - di[0] * 0.95, o[1] - di[1] * 0.95],
            b: [o[0] + di[0] * 0.95, o[1] + di[1] * 0.95],
        });
    }
    Some(IconPlan {
        prims,
        faded: false,
    })
}

fn double_line_plan(c: &Conic) -> Option<IconPlan> {
    let l = c.parametrization(1e-12).double_line()?;
    let di = icon_dir(line_dir(&l)?);
    Some(IconPlan {
        prims: vec![Prim::Seg {
            a: [-di[0] * 0.92, -di[1] * 0.92],
            b: [di[0] * 0.92, di[1] * 0.92],
        }],
        faded: false,
    })
}

fn conic_plan(c: &Conic) -> IconPlan {
    if c.is_zero() || !c.is_real() {
        // 虚（真复）曲线：统一淡化虚线圆
        return faded_placeholder();
    }
    match c.classify_kind(CONIC_CLASS_EPS) {
        ConicClass::RealCircle | ConicClass::CriticalCircle => IconPlan {
            prims: vec![Prim::Circle {
                c: [0.0, 0.0],
                r: 0.42,
            }],
            faded: false,
        },
        ConicClass::PointCircle => IconPlan {
            prims: vec![Prim::Circle {
                c: [0.0, 0.0],
                r: 0.14,
            }],
            faded: false,
        },
        ConicClass::SinglePoint => IconPlan {
            prims: vec![Prim::Dot {
                c: [0.0, 0.0],
                r: 0.16,
            }],
            faded: false,
        },
        // 极扁椭圆在 1e-12 分类容差下可能被归入 ImaginaryEllipse/CriticalEllipse
        // （归一化后的 Schur 补符号被抵消误差翻转）；图标层再用真实离心率与实顶点兜底，
        // 只有确实能取到实顶点且 0 <= e < 1 才按椭圆画，否则仍走淡化占位。
        ConicClass::RealEllipse | ConicClass::CriticalEllipse | ConicClass::ImaginaryEllipse => {
            ellipse_plan(c).unwrap_or_else(faded_placeholder)
        }
        ConicClass::RealHyperbola | ConicClass::EquilateralHyperbola => {
            hyperbola_plan(c).unwrap_or_else(faded_placeholder)
        }
        ConicClass::RealParabola => parabola_plan(c).unwrap_or_else(faded_placeholder),
        ConicClass::RealCrossingLines | ConicClass::RealPerpendicularLines => {
            crossed_lines_plan(c).unwrap_or_else(faded_placeholder)
        }
        ConicClass::RealParallelLines => parallel_lines_plan(c).unwrap_or_else(faded_placeholder),
        ConicClass::RealDoubleLine => double_line_plan(c).unwrap_or_else(faded_placeholder),
        // 虚圆 / 虚椭圆 / 仿射空集 / 复类 / 零型 / 无效型：统一淡化虚线圆
        _ => faded_placeholder(),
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
            prims: vec![Prim::Dot {
                c: [0.0, 0.0],
                r: 0.3,
            }],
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
            prims: vec![Prim::Dot {
                c: [0.0, 0.0],
                r: 0.3,
            }],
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
        let p = icon_dir([
            (v[0] / rn * rp as f64) as f32,
            (v[1] / rn * rp as f64) as f32,
        ]);
        prims.push(Prim::Dot { c: p, r: 0.13 });
    }
    IconPlan {
        prims,
        faded: false,
    }
}

/// 汆点：三个顶点。图标用固定比例三角形，避免退化三角形在 22pt 内不可辨。
fn tdot_plan(t: &Tdot) -> IconPlan {
    if t.is_zero() || !t.is_real() {
        return faded_placeholder();
    }
    IconPlan {
        prims: vec![
            Prim::Dot {
                c: [0.0, -0.62],
                r: 0.16,
            },
            Prim::Dot {
                c: [-0.62, 0.5],
                r: 0.16,
            },
            Prim::Dot {
                c: [0.62, 0.5],
                r: 0.16,
            },
        ],
        faded: false,
    }
}

/// 汆线：三条边。图标用固定比例三角形。
fn tline_plan(tl: &TLine) -> IconPlan {
    if tl.is_zero() || !tl.is_real() {
        return faded_placeholder();
    }
    IconPlan {
        prims: vec![
            Prim::Seg {
                a: [0.0, -0.62],
                b: [-0.62, 0.5],
            },
            Prim::Seg {
                a: [-0.62, 0.5],
                b: [0.62, 0.5],
            },
            Prim::Seg {
                a: [0.62, 0.5],
                b: [0.0, -0.62],
            },
        ],
        faded: false,
    }
}

/// 汆圆：三个圆。图标用固定比例的三圆排布。
fn tcir_plan(tc: &Tcir) -> IconPlan {
    if tc.is_zero() || !tc.is_real() {
        return faded_placeholder();
    }
    IconPlan {
        prims: vec![
            Prim::Circle {
                c: [0.0, -0.38],
                r: 0.3,
            },
            Prim::Circle {
                c: [-0.42, 0.36],
                r: 0.3,
            },
            Prim::Circle {
                c: [0.42, 0.36],
                r: 0.3,
            },
        ],
        faded: false,
    }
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
    IconPlan {
        prims,
        faded: false,
    }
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
    IconPlan {
        prims,
        faded: false,
    }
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
                    painter.line_segment([m(c_of(a0, r)), m(c_of(a1, r))], stroke);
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
                    FontId::proportional(side * 0.58),
                    color,
                );
            }
            Prim::Bool(value) => {
                painter.text(
                    m([0.0, 0.0]),
                    Align2::CENTER_CENTER,
                    if value { "T" } else { "F" },
                    FontId::proportional(side * 0.62),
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
    pub lang: Lang,
    pub selected: bool,
    /// 当前操作不需要的类型：淡化显示，且不可拾取。
    pub dimmed: bool,
    /// 对象自身是否可见（`# hidden` / 属性栏 Visible）。
    /// 隐藏时图标改为空心反色，仍然留在列表里、仍然可选中。
    pub visible: bool,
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
        + text_width(ui, i18n::kind_short(spec.lang, spec.kind), KIND_FONT_SIZE)
        + TELESCOPE_MARGIN
}

/// 字面量（实数实参）名牌的宽度（无图标版 telescope）。
pub fn literal_telescope_width(ui: &Ui, text: &str, lang: Lang) -> f32 {
    TELESCOPE_MARGIN
        + text_width(ui, text, NAME_FONT_SIZE)
        + NAME_GAP
        + text_width(ui, Text::Real.text(lang), KIND_FONT_SIZE)
        + TELESCOPE_MARGIN
}

/// 字面量（实数实参）名牌：与 telescope 同底 / 同字号，但不画图标，
/// 右上角标注类型「实数」。配色固定为 `Atom`（与默认对象一致）。
pub fn literal_telescope(ui: &mut Ui, text: &str, dark: bool, lang: Lang) -> egui::Response {
    let width = literal_telescope_width(ui, text, lang);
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
        Text::Real.text(lang),
        FontId::proportional(KIND_FONT_SIZE),
        on_chip.gamma_multiply(0.65),
    );
    response
}

/// 未定对象占位的宽度（与 [`kind_placeholder`] 一致）。
pub fn kind_placeholder_width(ui: &Ui, kind: GeoKind, lang: Lang) -> f32 {
    let icon_side = TELESCOPE_HEIGHT - 2.0 * TELESCOPE_MARGIN;
    TELESCOPE_MARGIN
        + icon_side
        + ICON_GAP
        + text_width(ui, i18n::kind_short(lang, kind), NAME_FONT_SIZE)
        + TELESCOPE_MARGIN
}

/// 未定对象占位 chip：telescope 布局，固定 `Atom` 配色、空心反色图标。
///
/// - 图标采用该类型的固定典型样貌（[`kind_icon_plan`]），空心描边 + 本体色图元，
///   与对象列表里隐藏（`# hidden`）对象同一视觉通道；
/// - 名字位置显示类型短名（如「曲线」），右上角类型简写不画；
/// - 不可点击；当前等待槽仅额外套一圈淡化的 `Atom` 色外环。
pub fn kind_placeholder(
    ui: &mut Ui,
    kind: GeoKind,
    dark: bool,
    lang: Lang,
    current: bool,
) -> egui::Response {
    let width = kind_placeholder_width(ui, kind, lang);
    let (rect, response) = ui.allocate_exact_size(vec2(width, TELESCOPE_HEIGHT), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return response;
    }

    let base = rgba32(Palette::Atom.resolve(dark));
    let chip = rgba32(Palette::Atom.chip(dark));
    let on_chip = rgba32(Palette::Atom.on_chip(dark));
    let p = ui.painter();

    p.rect_filled(rect, CornerRadius::same(CHIP_CORNER), chip);
    if current {
        p.rect_stroke(
            rect,
            CornerRadius::same(CHIP_CORNER),
            Stroke::new(
                1.5,
                crate::gmk3_app::components::colors::with_alpha(base, 0.55),
            ),
            StrokeKind::Inside,
        );
    }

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
    // 空心反色：不填底，只画本体色方框 + 本体色固定图元。
    p.rect_stroke(
        icon_rect,
        CornerRadius::same(ICON_CORNER),
        Stroke::new(HIDDEN_ICON_STROKE, base),
        StrokeKind::Inside,
    );
    paint_plan(p, icon_rect, &kind_icon_plan(kind), base);

    // 名称位置改为显示类型短名，文字弱化；右上角不再另画类型简写。
    p.text(
        pos2(icon_rect.right() + ICON_GAP, rect.center().y),
        Align2::LEFT_CENTER,
        i18n::kind_short(lang, kind),
        FontId::proportional(NAME_FONT_SIZE),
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

    let fade = |c: Color32| {
        if spec.dimmed {
            c.gamma_multiply(0.32)
        } else {
            c
        }
    };
    let base = fade(rgba32(spec.palette.resolve(spec.dark)));
    let chip = fade(rgba32(spec.palette.chip(spec.dark)));
    let on_chip = fade(rgba32(spec.palette.on_chip(spec.dark)));
    let content = fade(rgba32(spec.palette.content(spec.dark)));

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

    // 图标方块（可见：本体色底 + 反色图元；隐藏：空心框 + 本体色图元）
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
    let icon_ink = if spec.visible {
        p.rect_filled(icon_rect, CornerRadius::same(ICON_CORNER), base);
        content
    } else {
        // 不填底：内部透出名牌底色（选中时也透出选中底色）。
        // 先画空心框再画图元：两者同色，贴边处自然融合；
        // 把图元（含 "img" 角标）留在上层，角标不会被框盖住。
        p.rect_stroke(
            icon_rect,
            CornerRadius::same(ICON_CORNER),
            Stroke::new(HIDDEN_ICON_STROKE, base),
            StrokeKind::Inside,
        );
        base
    };
    match spec.object {
        Some(obj) => paint_plan(p, icon_rect, &icon_plan(obj), icon_ink),
        None => paint_plan(
            p,
            icon_rect,
            &IconPlan {
                prims: vec![Prim::DashedCircle { r: 0.42 }],
                faded: true,
            },
            icon_ink,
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
        i18n::kind_short(spec.lang, spec.kind),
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
    use crate::pakoo_forest::calc::Complex;
    use crate::pakoo_forest::geo::{Conic, Ddot, Dot, Line, XLine};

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
            Prim::DashedDiag | Prim::Text { .. } | Prim::Bool(_) => true,
        })
    }

    /// 收集方案中所有线段端点（曲线图标采样点）。
    fn conic_sample_points(plan: &IconPlan) -> Vec<[f32; 2]> {
        plan.prims
            .iter()
            .flat_map(|p| match *p {
                Prim::Seg { a, b } => vec![a, b],
                _ => vec![],
            })
            .collect()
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
                GeoObject::Qdot(Qdot::new(
                    p,
                    q,
                    Dot::from_affine_f64(4.0, 2.0),
                    Dot::from_affine_f64(0.0, 0.0),
                )),
                GeoKind::Qdot,
            ),
            (
                GeoObject::Tdot(Tdot::new(
                    Dot::from_affine_f64(0.0, 0.0),
                    Dot::from_affine_f64(1.0, 0.0),
                    Dot::from_affine_f64(0.0, 1.0),
                )),
                GeoKind::Tdot,
            ),
            (
                GeoObject::TLine(TLine::new(
                    Line::X_AXIS,
                    Line::Y_AXIS,
                    Line::from_f64s(1.0, 1.0, -1.0),
                )),
                GeoKind::TLine,
            ),
            (
                GeoObject::Tcir(Tcir::new(
                    Conic::circle_from_center_r_f64(Dot::from_affine_f64(0.0, 0.0), 1.0),
                    Conic::circle_from_center_r_f64(Dot::from_affine_f64(2.0, 0.0), 1.0),
                    Conic::circle_from_center_r_f64(Dot::from_affine_f64(0.0, 2.0), 1.0),
                )),
                GeoKind::Tcir,
            ),
            (GeoObject::Bool(true), GeoKind::Bool),
            (GeoObject::Float(1.5), GeoKind::Float),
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
    fn float_telescope_uses_f_glyph() {
        let plan = icon_plan(&GeoObject::Float(1.5));
        assert_eq!(plan.prims, vec![Prim::Text { s: "f" }]);
        assert!(!plan.faded);
        assert_eq!(
            kind_icon_plan(GeoKind::Float).prims,
            vec![Prim::Text { s: "f" }]
        );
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
            Line::from_f64s(1.0, -1.0, 0.0),   // y = x
            Line::from_f64s(1.0, -1.001, 0.0), // 夹角 ~0.03°
        );
        let plan = xline_plan(&xl);
        let segs: Vec<&Prim> = plan
            .prims
            .iter()
            .filter(|p| matches!(p, Prim::Seg { .. }))
            .collect();
        assert_eq!(segs.len(), 2);
        assert!(
            seg_delta_deg(segs[0], segs[1]) >= X_MIN_ANGLE.to_degrees() - 0.5,
            "小夹角被钳大"
        );
        // 垂直对 → 钳到 85°
        let xl2 = XLine::new(Line::X_AXIS, Line::Y_AXIS);
        let plan2 = xline_plan(&xl2);
        let segs2: Vec<&Prim> = plan2
            .prims
            .iter()
            .filter(|p| matches!(p, Prim::Seg { .. }))
            .collect();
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
        let dots: Vec<&Prim> = plan
            .prims
            .iter()
            .filter(|p| matches!(p, Prim::Dot { .. }))
            .collect();
        assert_eq!(dots.len(), 4);
        for d in dots.iter() {
            let Prim::Dot { c, r } = **d else {
                unreachable!()
            };
            let rad = (c[0] * c[0] + c[1] * c[1]).sqrt();
            assert!(rad + r <= 1.0 + 1e-4, "点 ({c:?}, r={r}) 应在图标内");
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
                assert!(rad <= 0.5 + 1e-4, "交叉中心 ({c:?}) 应在 50% 内切圆内");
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
    fn conic_icon_classes() {
        // 实圆 → 正圆
        let plan = conic_plan(&Conic::UNIT_CIRCLE);
        assert!(
            matches!(plan.prims.as_slice(), [Prim::Circle { r, .. }] if (*r - 0.42).abs() < 1e-6)
        );

        // 点圆 x² + y² = 0 → 小号空心正圆
        let point_circle = Conic::from_f64s(1.0, 0.0, 1.0, 0.0, 0.0, 0.0);
        let plan = conic_plan(&point_circle);
        assert!(matches!(plan.prims.as_slice(), [Prim::Circle { r, .. }] if *r < 0.2));

        // 单点 x² + 2y² = 0 → 小实心点（比 Dot 图标小）
        let single = Conic::from_f64s(1.0, 0.0, 2.0, 0.0, 0.0, 0.0);
        let plan = conic_plan(&single);
        assert!(matches!(plan.prims.as_slice(), [Prim::Dot { r, .. }] if *r < 0.34));

        // 虚圆 x² + y² + z² = 0 → 淡化虚线圆
        let imaginary = Conic::from_f64s(1.0, 0.0, 1.0, 0.0, 0.0, 1.0);
        let plan = conic_plan(&imaginary);
        assert!(plan.faded && matches!(plan.prims.as_slice(), [Prim::DashedCircle { .. }]));

        // 二重直线 y² = 0 → 单条水平线
        let double = Conic::from_f64s(0.0, 0.0, 1.0, 0.0, 0.0, 0.0);
        let plan = conic_plan(&double);
        assert_eq!(plan.prims.len(), 1);
        let Prim::Seg { a, b } = plan.prims[0] else {
            panic!("二重直线应为线段")
        };
        assert!(a[1].abs() < 1e-6 && b[1].abs() < 1e-6, "y=0 应为水平线");

        // 两条实平行线 y² − 1 = 0 → 两段水平线，图标间距固定
        let parallel = Conic::from_f64s(0.0, 0.0, 1.0, 0.0, 0.0, -1.0);
        let plan = conic_plan(&parallel);
        assert_eq!(plan.prims.len(), 2);
        let mut ys = Vec::new();
        for p in &plan.prims {
            let Prim::Seg { a, b } = *p else { panic!() };
            assert!((a[1] - b[1]).abs() < 1e-6, "平行线应水平");
            ys.push(a[1]);
        }
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!(
            (ys[1] - ys[0] - ICON_PARALLEL_GAP).abs() < 1e-5,
            "图标间距应固定"
        );

        // 两条实(垂直)相交线 x² − y² = 0 → 两段，夹角钳入舒适区间
        let crossed = Conic::from_f64s(1.0, 0.0, -1.0, 0.0, 0.0, 0.0);
        let plan = conic_plan(&crossed);
        assert_eq!(plan.prims.len(), 2);
        let angle = seg_delta_deg(&plan.prims[0], &plan.prims[1]);
        assert!(
            (X_MIN_ANGLE.to_degrees()..=X_MAX_ANGLE.to_degrees() + 0.5).contains(&angle),
            "交叉直线夹角应在舒适区间，实得 {angle}"
        );
    }

    #[test]
    fn ellipse_icon_real_axis_and_bounded_eccentricity() {
        let center = Dot::from_affine_f64(2.0, 3.0);
        let th = 30.0_f64.to_radians();
        let (c, s) = (th.cos(), th.sin());
        let p_major = Dot::from_affine_f64(2.0 + 3.0 * c, 3.0 + 3.0 * s);
        let p_minor = Dot::from_affine_f64(2.0 - 1.0 * s, 3.0 + 1.0 * c);
        let ellipse = Conic::conic_from_center_conjugate_ellipse(center, p_major, p_minor);
        let plan = conic_plan(&ellipse);
        assert!(!plan.faded && plan.prims.len() > 40);
        let pts = conic_sample_points(&plan);
        // 期望长轴方向（图标 y 翻转）
        let u = [c as f32, -(s as f32)];
        let far = pts
            .iter()
            .copied()
            .max_by(|a, b| {
                let ra = a[0] * a[0] + a[1] * a[1];
                let rb = b[0] * b[0] + b[1] * b[1];
                ra.partial_cmp(&rb).unwrap()
            })
            .unwrap();
        let r = (far[0] * far[0] + far[1] * far[1]).sqrt();
        let dot = (far[0] * u[0] + far[1] * u[1]) / r;
        assert!(dot.abs() > 0.99, "椭圆图标长轴应与真实主轴一致：dot={dot}");
        assert!(
            pts.iter()
                .all(|p| p[0].abs() <= 1.0 + 1e-3 && p[1].abs() <= 1.0 + 1e-3),
            "椭圆图标应有界"
        );

        // 极端离心率（短轴 3e-5）→ 图标短轴仍有下限，不退化成线
        let p_minor_tiny = Dot::from_affine_f64(2.0 - 3e-5 * s, 3.0 + 3e-5 * c);
        let extreme = Conic::conic_from_center_conjugate_ellipse(center, p_major, p_minor_tiny);
        let plan = conic_plan(&extreme);
        let pts = conic_sample_points(&plan);
        let n = [-u[1], u[0]];
        let minor_half = pts
            .iter()
            .map(|p| (p[0] * n[0] + p[1] * n[1]).abs())
            .fold(0.0f32, f32::max);
        assert!(
            minor_half > ICON_ELLIPSE_A * 0.3,
            "极端椭圆短轴不得退化：{minor_half}"
        );
    }

    #[test]
    fn hyperbola_icon_eccentricity_spreads() {
        // 常规区恒等
        assert!((icon_eccentricity_hyperbola(1.4) - 1.4).abs() < 1e-9);
        // 极端区平滑放宽：e = 1e6 时仍明显大于 e = 2
        let e2 = icon_eccentricity_hyperbola(2.0);
        let e_far = icon_eccentricity_hyperbola(1e6);
        assert!(e_far > 2.2, "极端离心率应放宽到明显张开：{e_far}");
        assert!(e_far > e2 + 0.3, "张开变化应可见");
        // 短长轴比（渐近线斜率）有显著跨度
        let ratio = |e: f64| (e * e - 1.0).sqrt();
        assert!(
            ratio(e_far) / ratio(e2) > 1.2,
            "渐近线斜率应随离心率明显变化"
        );
    }

    #[test]
    fn hyperbola_icon_two_branches_and_bounded() {
        // x² − y² − z² = 0：横轴沿 x，e = √2
        let h = Conic::from_f64s(1.0, 0.0, -1.0, 0.0, 0.0, -1.0);
        let plan = conic_plan(&h);
        assert!(!plan.faded && plan.prims.len() > 40);
        let pts = conic_sample_points(&plan);
        assert!(pts.iter().any(|p| p[0] > 0.3), "应有右支");
        assert!(pts.iter().any(|p| p[0] < -0.3), "应有左支");

        // 极端离心率（b = 1e6）→ 图标仍有界
        let extreme = Conic::conic_from_center_conjugate_hyperbola(
            Dot::from_affine_f64(0.0, 0.0),
            Dot::from_affine_f64(1.0, 0.0),
            Dot::from_affine_f64(0.0, 1e6),
        );
        let plan = conic_plan(&extreme);
        assert!(
            !plan.faded && plan.prims.len() > 40,
            "极端离心率仍应画成双曲线"
        );
        let pts = conic_sample_points(&plan);
        assert!(
            pts.iter().all(|p| p[0].abs() <= 3.0 && p[1].abs() <= 3.0),
            "极端双曲线图标应有界"
        );
    }

    #[test]
    fn parabola_icon_opens_toward_focus() {
        // 焦点在上、准线 y = −1：向上张口（世界 +y → 图标 −y）
        let up = Conic::conic_from_parabola_focus_directrix(
            Dot::from_affine_f64(0.0, 1.0),
            Line::from_f64s(0.0, 1.0, 1.0),
        );
        let plan = conic_plan(&up);
        assert!(!plan.faded);
        let pts = conic_sample_points(&plan);
        let min_y = pts.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
        let max_y = pts.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
        assert!(max_y > 0.35 && min_y < -0.35, "焦点在上 → 曲线向上贯穿图标");
        assert!(
            pts.iter().any(|p| p[1] < -0.35),
            "焦点在上 → 图标向上张口（y 负）"
        );
        // 典型抛物线应有足够弯曲深度，且不越出图标（不被裁切成扁弧）。
        let min_x = pts.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
        let max_x = pts.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
        let width = max_x - min_x;
        let depth = max_y - min_y;
        assert!(
            depth >= 0.85 && depth / width >= 0.55,
            "抛物线图标弯曲应足够深：depth={depth}, width={width}"
        );
        assert!(
            pts.iter().all(|p| p[0].abs() <= 0.90 && p[1].abs() <= 0.90),
            "抛物线图标不应被图标边界裁切"
        );

        // 焦点在下、准线 y = 1：向下张口
        let down = Conic::conic_from_parabola_focus_directrix(
            Dot::from_affine_f64(0.0, -1.0),
            Line::from_f64s(0.0, 1.0, -1.0),
        );
        let plan = conic_plan(&down);
        let pts = conic_sample_points(&plan);
        assert!(
            pts.iter().any(|p| p[1] > 0.35),
            "焦点在下 → 图标向下张口（y 正）"
        );
        assert!(pts.iter().any(|p| p[1] < -0.35), "向下张口也应贯穿图标");
    }

    #[test]
    fn parabola_icon_direction_is_stable() {
        // 绕一周并连续移动顶点/焦准距：方向应始终指向开口，且无跳变。
        let mut prev: Option<[f32; 2]> = None;
        let steps = 720;
        for i in 0..steps {
            let theta = -std::f64::consts::PI + (i as f64 / steps as f64) * std::f64::consts::TAU;
            let (sn, cs) = theta.sin_cos();
            let vx = 0.35 * (i as f64 * 0.07).sin();
            let vy = 0.35 * (i as f64 * 0.05).cos();
            let p = 0.35 + 0.1 * (i % 7) as f64;
            let focus = Dot::from_affine_f64(vx + p * cs, vy + p * sn);
            let coeff_c = -(cs * vx + sn * vy) + p;
            let directrix = Line::from_f64s(cs, sn, coeff_c);
            let conic = Conic::conic_from_parabola_focus_directrix(focus, directrix);
            let dir = parabola_icon_dir(&conic).expect("抛物线应有图标方向");
            let expected = [cs as f32, -sn as f32];
            assert!(
                (dir[0] - expected[0]).abs() < 2e-3 && (dir[1] - expected[1]).abs() < 2e-3,
                "角度 {theta} 方向应随开口：got {dir:?}, expected {expected:?}"
            );
            if let Some(last) = prev {
                let dot = last[0] * dir[0] + last[1] * dir[1];
                assert!(dot > 0.99, "相邻角度方向不应跳变：dot={dot}");
            }
            prev = Some(dir);

            // 同一曲线的整体符号翻转不应改变图标方向。
            let m = conic.to_3x3f64();
            let flipped =
                Conic::from_f64s(-m[0][0], -m[0][1], -m[1][1], -m[0][2], -m[1][2], -m[2][2]);
            let dir2 = parabola_icon_dir(&flipped).expect("翻转符号仍应有方向");
            assert!(
                (dir2[0] - dir[0]).abs() < 2e-3 && (dir2[1] - dir[1]).abs() < 2e-3,
                "符号翻转不应改变抛物线图标方向"
            );
        }
    }

    #[test]
    fn sample_produces_finite_plans() {
        // 样例全部对象产出有限方案（虚/退化走占位）
        let mut monkey =
            crate::monkey::Monkey::from_dsl(include_str!("../../tests/fixtures/sample.gmk3"))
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
    fn kind_icon_plans_are_fixed_finite_and_distinct() {
        let kinds = [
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
        ];
        for (i, kind) in kinds.iter().enumerate() {
            let plan = kind_icon_plan(*kind);
            assert!(all_finite(&plan), "{kind:?} 固定图元坐标有限");
            assert!(!plan.prims.is_empty(), "{kind:?} 固定图元非空");
            assert!(!plan.faded, "{kind:?} 固定图元不淡化");
            for other in kinds.iter().skip(i + 1) {
                assert_ne!(
                    kind_icon_plan(*kind),
                    kind_icon_plan(*other),
                    "{kind:?} 与 {other:?} 的典型图标应互不相同"
                );
            }
        }
        // 圆锥曲线的典型图标是倾斜椭圆（交叉项不为零），而不是轴对齐椭圆。
        let conic = kind_icon_plan(GeoKind::Conic);
        let pts = conic_sample_points(&conic);
        let cross: f32 = pts.iter().map(|p| p[0] * p[1]).sum();
        assert!(cross.abs() > 0.5, "圆锥曲线图标应为倾斜椭圆");
    }

    #[test]
    fn bool_icon_is_distinct_t_or_f() {
        let t = icon_plan(&GeoObject::Bool(true));
        let f = icon_plan(&GeoObject::Bool(false));
        assert_eq!(t.prims, vec![Prim::Bool(true)]);
        assert_eq!(f.prims, vec![Prim::Bool(false)]);
        assert!(!t.faded && !f.faded);
        assert_ne!(t, f, "真/假望远镜图标应分别显示 T 与 F");
    }

    #[test]
    fn bool_telescope_renders_t_and_f_glyphs() {
        for (value, glyph) in [(true, "T"), (false, "F")] {
            let obj = GeoObject::Bool(value);
            let ctx = egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let spec = TelescopeSpec {
                        name: "p1",
                        kind: GeoKind::Bool,
                        object: Some(&obj),
                        palette: Palette::Cherry,
                        dark: true,
                        lang: Lang::Zh,
                        selected: false,
                        dimmed: false,
                        visible: true,
                    };
                    telescope(ui, &spec);
                });
            });
            let texts: Vec<String> = out
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
            assert!(
                texts.iter().any(|t| t == glyph),
                "布尔 telescope 应绘制 {glyph}：(value={value}) {texts:?}"
            );
            assert!(texts.iter().any(|t| t == "布尔"));
            out.drop_without_applying_deltas();
        }
    }

    #[test]
    fn kind_placeholder_is_hollow_and_spells_type() {
        let ctx = egui::Context::default();
        let out = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let resp = kind_placeholder(ui, GeoKind::Conic, false, Lang::Zh, false);
                assert!(resp.rect.is_finite());
            });
        });
        let icon_side = TELESCOPE_HEIGHT - 2.0 * TELESCOPE_MARGIN;
        let mut icon_filled = 0;
        let mut icon_stroked = 0;
        let mut texts = Vec::new();
        for clipped in &out.shapes {
            match &clipped.shape {
                egui::epaint::Shape::Rect(r)
                    if (r.rect.width() - icon_side).abs() <= 0.01
                        && (r.rect.height() - icon_side).abs() <= 0.01 =>
                {
                    if r.fill.a() > 0 {
                        icon_filled += 1;
                    }
                    if r.stroke.width > 0.0 {
                        icon_stroked += 1;
                    }
                }
                egui::epaint::Shape::Text(t) => texts.push(t.galley.text().to_owned()),
                _ => {}
            }
        }
        assert_eq!(icon_filled, 0, "占位图标框应空心不填底");
        assert_eq!(icon_stroked, 1, "占位图标框应有空心描边");
        assert!(texts.iter().any(|t| t == "曲线"), "名称位置应显示类型短名");
        assert!(
            !texts.iter().any(|t| t == "圆锥曲线" || t == "Conic"),
            "不应再显示右上角类型简写"
        );
        out.drop_without_applying_deltas();
    }

    /// 可见 / 隐藏只改图标方框这一层：可见实心底、隐藏空心描边，
    /// 且隐藏不改变整条名牌（不混入选中环 / 半透明通道）。
    #[test]
    fn hidden_icon_is_hollow_and_visible_icon_is_filled() {
        let obj = GeoObject::Dot(Dot::from_affine_f64(1.0, 2.0));
        let icon_side = TELESCOPE_HEIGHT - 2.0 * TELESCOPE_MARGIN;
        for visible in [true, false] {
            let ctx = egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let spec = TelescopeSpec {
                        name: "d1",
                        kind: GeoKind::Dot,
                        object: Some(&obj),
                        palette: Palette::Amber,
                        dark: true,
                        lang: Lang::Zh,
                        selected: false,
                        dimmed: false,
                        visible,
                    };
                    telescope(ui, &spec);
                });
            });

            let mut filled = 0;
            let mut stroked = 0;
            for clipped in &out.shapes {
                let egui::epaint::Shape::Rect(r) = &clipped.shape else {
                    continue;
                };
                // 只看图标方块（整条名牌比它宽）。
                if (r.rect.width() - icon_side).abs() > 0.01
                    || (r.rect.height() - icon_side).abs() > 0.01
                {
                    continue;
                }
                if r.fill.a() > 0 {
                    filled += 1;
                }
                if r.stroke.width > 0.0 {
                    stroked += 1;
                }
            }

            if visible {
                assert_eq!(filled, 1, "可见对象：图标应为实心底");
                assert_eq!(stroked, 0, "可见对象：图标不应有描边");
            } else {
                assert_eq!(filled, 0, "隐藏对象：图标不应填底");
                assert_eq!(stroked, 1, "隐藏对象：图标应画空心描边");
            }
            out.drop_without_applying_deltas();
        }
    }

    #[test]
    fn widget_smoke_renders_sample_without_panic() {
        // headless egui：对样例全部对象真实跑一遍控件光栅化（含文本测量），
        // 验证无 panic、控件矩形有限
        let mut monkey =
            crate::monkey::Monkey::from_dsl(include_str!("../../tests/fixtures/sample.gmk3"))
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
                                    lang: Lang::Zh,
                                    selected: false,
                                    dimmed: false,
                                    visible: true,
                                };
                                let resp = telescope(ui, &spec);
                                assert!(resp.rect.is_finite(), "控件矩形有限");
                            }
                            for arg in &stmt.args {
                                if let crate::monkey::Arg::Lit(x) = arg {
                                    let resp =
                                        literal_telescope(ui, &format!("{x}"), true, Lang::Zh);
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
