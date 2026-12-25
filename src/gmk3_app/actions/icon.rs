// src/gmk3_app/actions/icon.rs
//! 操作按钮图标（纯矢量绘制，无图片资源；随主题着色）。

use eframe::egui::{self, Align2, Color32, FontId, Painter, Rect, Shape, Stroke, pos2, vec2};

/// 操作图标。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActIcon {
    Point,
    Line,
    Circle,
    PointCircle,
    Conic,
    CenterTangent,
    Conic4PtTangent,
    Conic3Pt2Tangent,
    ConicCenter3,
    Conic4LineTouch,
    Midpoint,
    Polar,
    Invert,
    Conjugate,
    Reflect,
    Intersection,
    Infinity,
    Foci,
    PointPair1,
    PointPair2,
    CrossLinePair,
    Center,
    Asymptote,
    Axis,
    Directrix,
    Tangent,
    Dual,
    Diameter,
    Radical,
    Elements,
    ConjEllipse,
    ConjHyperbola,
    Parabola,
    ParabolaTangents,
    EllipseFoci,
    HyperFoci,
    OnLine,
    OnCurve,
    ConjDiam,
    ConjCrossLine,
    QuDotFromPairs,
    TriDot,
    TriLine,
    TriCircles,
    TriCenters,
    Centroid,
    Circumcenter,
    Orthocenter,
    Incenter,
    Circumcircle,
    Orthic,
    Intouch,
    Incircle,
    Excircles,
    Excenters,
    Extouch,
    Gergonne,
    Nagel,
    Ninepoint,
    Euler,
    DerivedLine,
    DerivedPair,
    Parallel,
    Perpendicular,
    Vertices,
    Axes,
    /// 谓词按钮的默认图标：对勾（布尔判定）。
    Predicate,
    /// 布尔运算：非 / 与 / 或 / 异或 / 与非 / 或非 / 同或 / 蕴含。
    BoolNot,
    BoolAnd,
    BoolOr,
    BoolXor,
    BoolNand,
    BoolNor,
    BoolXnor,
    BoolImplies,
    Generic,
    // 画布上下文：每个操作独立语义的图标。
    FreePoint,
    JoinLine,
    CircleCenterPoint,
    CircleThreePoints,
    CircleThreeLines,
    CircleDiameter,
    CircleCenterRadius,
    ParabolaTwoPointTangents,
    EllipseCenterConjugate,
    HyperbolaCenterConjugate,
    ConicSixCoefficients,
    ConicFivePoints,
    ConicFiveTangents,
    ConicFourPointsTangent,
    ConicThreePointsTwoTangents,
    ConicCenterThreePoints,
    ConicCenterTangent,
    ConicFourLinesContact,
    ConicFocusDirectrixEccentricity,
    ParabolaFocusDirectrix,
    EllipseFociPair,
    EllipseTwoFoci,
    HyperbolaFociPair,
    HyperbolaTwoFoci,
    HyperbolaAsymptotesPoint,
    CrossLine,
    /// 实数运算按钮：运行时绘制的短数学标记（如 +、sin、√）。
    Real(&'static str),
}

/// 归一化坐标绘制器（图标内部坐标范围为 [-1, 1]²）。
struct IconPen<'a> {
    painter: &'a Painter,
    c: egui::Pos2,
    r: f32,
    color: Color32,
    stroke: Stroke,
}

fn rot_xy(x: f32, y: f32, ang: f32) -> (f32, f32) {
    let (sn, cs) = ang.sin_cos();
    (x * cs - y * sn, x * sn + y * cs)
}

impl IconPen<'_> {
    fn p(&self, x: f32, y: f32) -> egui::Pos2 {
        pos2(self.c.x + x * self.r, self.c.y + y * self.r)
    }

    fn dot(&self, x: f32, y: f32, rad: f32) {
        self.painter
            .circle_filled(self.p(x, y), self.r * rad, self.color);
    }

    fn ring(&self, x: f32, y: f32, rad: f32) {
        self.painter
            .circle_stroke(self.p(x, y), self.r * rad, self.stroke);
    }

    fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32) {
        self.painter
            .line_segment([self.p(x1, y1), self.p(x2, y2)], self.stroke);
    }

    fn dashed(&self, x1: f32, y1: f32, x2: f32, y2: f32) {
        dashed(self.painter, self.p(x1, y1), self.p(x2, y2), self.stroke);
    }
    fn line_scaled(&self, x1: f32, y1: f32, x2: f32, y2: f32, width_scale: f32) {
        let stroke = Stroke::new(self.stroke.width * width_scale, self.color);
        self.painter
            .line_segment([self.p(x1, y1), self.p(x2, y2)], stroke);
    }
    fn dashed_soft(&self, x1: f32, y1: f32, x2: f32, y2: f32, width_scale: f32) {
        let stroke = Stroke::new(
            self.stroke.width * width_scale,
            self.color.gamma_multiply(0.68),
        );
        dashed(self.painter, self.p(x1, y1), self.p(x2, y2), stroke);
    }

    fn polyline(&self, pts: &[(f32, f32)], closed: bool) {
        let mut v: Vec<egui::Pos2> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        if closed {
            if let Some(&first) = v.first() {
                v.push(first);
            }
        }
        self.painter.add(Shape::line(v, self.stroke));
    }

    fn ellipse(&self, ox: f32, oy: f32, rx: f32, ry: f32, ang: f32) {
        const N: usize = 36;
        let mut pts = Vec::with_capacity(N + 1);
        for i in 0..=N {
            let t = i as f32 / N as f32 * std::f32::consts::TAU;
            let (dx, dy) = rot_xy(rx * t.cos(), ry * t.sin(), ang);
            pts.push(self.p(ox + dx, oy + dy));
        }
        self.painter.add(Shape::line(pts, self.stroke));
    }

    fn hyperbola_branch(&self, ox: f32, oy: f32, a: f32, b: f32, ang: f32, u_max: f32, sign: f32) {
        const N: usize = 14;
        let mut pts = Vec::with_capacity(N + 1);
        for i in 0..=N {
            let u = -u_max + 2.0 * u_max * i as f32 / N as f32;
            let (dx, dy) = rot_xy(sign * a * u.cosh(), b * u.sinh(), ang);
            pts.push(self.p(ox + dx, oy + dy));
        }
        self.painter.add(Shape::line(pts, self.stroke));
    }
    fn hyperbola(&self, ox: f32, oy: f32, a: f32, b: f32, ang: f32, u_max: f32) {
        for sign in [-1.0_f32, 1.0] {
            self.hyperbola_branch(ox, oy, a, b, ang, u_max, sign);
        }
    }

    fn parabola(&self, vx: f32, vy: f32, a: f32, ang: f32, x0: f32, x1: f32) {
        const N: usize = 18;
        let mut pts = Vec::with_capacity(N + 1);
        for i in 0..=N {
            let x = x0 + (x1 - x0) * i as f32 / N as f32;
            let (dx, dy) = rot_xy(x, -a * x * x, ang);
            pts.push(self.p(vx + dx, vy + dy));
        }
        self.painter.add(Shape::line(pts, self.stroke));
    }
}

fn ellipse_point(ox: f32, oy: f32, rx: f32, ry: f32, ang: f32, deg: f32) -> (f32, f32) {
    let t = deg.to_radians();
    let (dx, dy) = rot_xy(rx * t.cos(), ry * t.sin(), ang);
    (ox + dx, oy + dy)
}

fn ellipse_tangent_dir(rx: f32, ry: f32, ang: f32, deg: f32) -> (f32, f32) {
    let t = deg.to_radians();
    let (dx, dy) = rot_xy(-rx * t.sin(), ry * t.cos(), ang);
    let n = (dx * dx + dy * dy).sqrt().max(1e-6);
    (dx / n, dy / n)
}

fn draw_tangent(
    pen: &IconPen<'_>,
    ox: f32,
    oy: f32,
    rx: f32,
    ry: f32,
    ang: f32,
    deg: f32,
    back: f32,
    front: f32,
) -> (f32, f32) {
    let (px, py) = ellipse_point(ox, oy, rx, ry, ang, deg);
    let (dx, dy) = ellipse_tangent_dir(rx, ry, ang, deg);
    pen.line(
        px - dx * back,
        py - dy * back,
        px + dx * front,
        py + dy * front,
    );
    (px, py)
}

fn hyperbola_point(ox: f32, oy: f32, a: f32, b: f32, ang: f32, u: f32, sign: f32) -> (f32, f32) {
    let (dx, dy) = rot_xy(sign * a * u.cosh(), b * u.sinh(), ang);
    (ox + dx, oy + dy)
}

/// 在 `rect` 内绘制图标。
pub fn draw(painter: &Painter, rect: Rect, icon: ActIcon, color: Color32, width: f32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    let s = Stroke::new(width, color);
    let p = |x: f32, y: f32| pos2(c.x + x * r, c.y + y * r);
    let dot = |x: f32, y: f32, rad: f32| {
        painter.circle_filled(p(x, y), r * rad, color);
    };
    let ring = |x: f32, y: f32, rad: f32| {
        painter.circle_stroke(p(x, y), r * rad, s);
    };
    let line = |x1: f32, y1: f32, x2: f32, y2: f32| {
        painter.line_segment([p(x1, y1), p(x2, y2)], s);
    };
    let ellipse = |rx: f32, ry: f32| {
        painter.add(Shape::ellipse_stroke(c, vec2(r * rx, r * ry), s));
    };
    let pen = IconPen {
        painter,
        c,
        r,
        color,
        stroke: s,
    };

    match icon {
        ActIcon::Real(glyph) => {
            let n = glyph.chars().count();
            let scale = match n {
                0 | 1 => 1.15,
                2 | 3 => 0.82,
                4 | 5 => 0.62,
                _ => 0.5,
            };
            painter.text(
                c,
                Align2::CENTER_CENTER,
                glyph,
                FontId::proportional(r * scale),
                color,
            );
        }
        ActIcon::Point => dot(0.0, 0.0, 0.22),
        ActIcon::Line => {
            line(-0.7, 0.7, 0.7, -0.7);
            dot(-0.7, 0.7, 0.13);
            dot(0.7, -0.7, 0.13);
        }
        ActIcon::Circle => ring(0.0, 0.0, 0.68),
        ActIcon::PointCircle => {
            ring(0.0, 0.0, 0.62);
            dot(0.0, 0.0, 0.14);
        }
        ActIcon::Conic => ellipse(0.78, 0.5),
        ActIcon::CenterTangent => {
            ellipse(0.55, 0.38);
            dot(0.0, 0.0, 0.1);
            line(-0.72, -0.38, 0.72, -0.38);
            dot(0.0, -0.38, 0.12);
        }
        ActIcon::Conic4PtTangent => {
            ellipse(0.55, 0.38);
            dot(-0.55, 0.0, 0.1);
            dot(0.55, 0.0, 0.1);
            dot(0.0, -0.38, 0.1);
            dot(0.0, 0.38, 0.1);
            line(-0.72, 0.38, 0.72, 0.38);
        }
        ActIcon::Conic3Pt2Tangent => {
            ellipse(0.55, 0.38);
            dot(-0.55, 0.0, 0.1);
            dot(0.0, -0.38, 0.1);
            dot(0.55, 0.0, 0.1);
            line(-0.75, -0.45, 0.2, -0.8);
            line(0.75, 0.45, -0.2, 0.8);
        }
        ActIcon::ConicCenter3 => {
            ellipse(0.55, 0.4);
            dot(0.0, 0.0, 0.09);
            dot(-0.55, 0.0, 0.1);
            dot(0.0, -0.4, 0.1);
            dot(0.55, 0.0, 0.1);
        }
        ActIcon::Conic4LineTouch => {
            line(-0.65, 0.0, 0.0, -0.6);
            line(0.0, -0.6, 0.65, 0.0);
            line(0.65, 0.0, 0.0, 0.6);
            line(0.0, 0.6, -0.65, 0.0);
            ellipse(0.32, 0.32);
            dot(0.32, 0.0, 0.12);
        }
        ActIcon::Midpoint => {
            line(-0.72, 0.55, 0.72, -0.55);
            dot(-0.72, 0.55, 0.12);
            dot(0.72, -0.55, 0.12);
            dot(0.0, 0.0, 0.16);
        }
        ActIcon::Polar => {
            ellipse(0.55, 0.78);
            line(-0.78, -0.55, 0.78, 0.55);
            dot(-0.78, -0.55, 0.13);
        }
        ActIcon::Invert => {
            ring(0.0, 0.0, 0.62);
            dot(-0.28, 0.0, 0.11);
            dot(0.52, 0.0, 0.11);
            dashed(painter, p(-0.28, 0.0), p(0.52, 0.0), s);
        }
        ActIcon::Conjugate => {
            line(-0.65, -0.65, 0.65, 0.65);
            line(-0.65, 0.65, 0.65, -0.65);
            dot(-0.65, -0.65, 0.12);
            dot(0.65, 0.65, 0.12);
        }
        ActIcon::Reflect => {
            // 虚线镜轴 + 两侧对称点。
            dashed(painter, p(0.0, -0.82), p(0.0, 0.82), s);
            dot(-0.5, 0.0, 0.14);
            dot(0.5, 0.0, 0.14);
        }
        ActIcon::Intersection => {
            line(-0.7, -0.7, 0.7, 0.7);
            line(-0.7, 0.7, 0.7, -0.7);
            dot(0.0, 0.0, 0.16);
        }
        ActIcon::Infinity => {
            ring(-0.32, 0.0, 0.3);
            ring(0.32, 0.0, 0.3);
        }
        ActIcon::Foci => {
            ellipse(0.78, 0.5);
            dot(-0.4, 0.0, 0.12);
            dot(0.4, 0.0, 0.12);
        }
        ActIcon::PointPair1 => {
            dot(-0.4, 0.0, 0.2);
            ring(0.4, 0.0, 0.2);
        }
        ActIcon::PointPair2 => {
            ring(-0.4, 0.0, 0.2);
            dot(0.4, 0.0, 0.2);
        }
        ActIcon::CrossLinePair => {
            line(-0.75, -0.55, -0.15, 0.55);
            line(-0.75, 0.55, -0.15, -0.55);
            line(0.15, -0.55, 0.75, 0.55);
            line(0.15, 0.55, 0.75, -0.55);
        }
        ActIcon::Center => {
            ring(0.0, 0.0, 0.68);
            dot(0.0, 0.0, 0.15);
        }
        ActIcon::Asymptote => {
            ellipse(0.5, 0.75);
            dashed(painter, p(-0.72, -0.72), p(0.72, 0.72), s);
            dashed(painter, p(-0.72, 0.72), p(0.72, -0.72), s);
        }
        ActIcon::Axis => {
            ellipse(0.75, 0.5);
            line(-0.82, 0.0, 0.82, 0.0);
            line(0.0, -0.82, 0.0, 0.82);
        }
        ActIcon::Directrix => {
            ellipse(0.55, 0.72);
            line(0.7, -0.82, 0.7, 0.82);
        }
        ActIcon::Tangent => {
            ellipse(0.7, 0.48);
            line(-0.82, 0.62, 0.82, 0.62);
            dot(0.0, 0.48, 0.12);
        }
        ActIcon::Dual => {
            ellipse(0.55, 0.4);
            painter.add(Shape::ellipse_stroke(
                c + vec2(0.0, r * 0.0),
                vec2(r * 0.4, r * 0.55),
                s,
            ));
        }
        ActIcon::Diameter => {
            ring(0.0, 0.0, 0.68);
            line(-0.68, 0.0, 0.68, 0.0);
            dot(-0.68, 0.0, 0.1);
            dot(0.68, 0.0, 0.1);
        }
        ActIcon::Radical => {
            ring(-0.28, 0.0, 0.42);
            ring(0.28, 0.0, 0.42);
            line(0.0, -0.85, 0.0, 0.85);
        }
        ActIcon::Elements => {
            let a = p(-0.6, 0.55);
            let b = p(0.6, 0.55);
            let d = p(0.0, -0.65);
            painter.line_segment([a, b], s);
            painter.line_segment([b, d], s);
            painter.line_segment([d, a], s);
            painter.circle_filled(a, r * 0.11, color);
            painter.circle_filled(b, r * 0.11, color);
            painter.circle_filled(d, r * 0.11, color);
        }
        ActIcon::ConjEllipse => {
            ellipse(0.78, 0.5);
            line(0.0, 0.0, 0.55, 0.0);
            line(0.0, 0.0, 0.0, 0.42);
            dot(0.0, 0.0, 0.1);
        }
        ActIcon::ConjHyperbola => {
            hyperbola(painter, c, r, s);
            line(-0.85, 0.0, 0.85, 0.0);
            dot(0.0, 0.0, 0.1);
        }
        ActIcon::Parabola => {
            curve(painter, c, r, s, -0.85, 0.85, |x| 0.55 * x * x - 0.35);
        }
        ActIcon::ParabolaTangents => {
            curve(painter, c, r, s, -0.8, 0.8, |x| 0.6 * x * x - 0.25);
            line(-0.75, -0.55, 0.75, 0.55);
            line(-0.75, 0.55, 0.75, -0.55);
            dot(0.0, 0.0, 0.13);
        }
        ActIcon::EllipseFoci => {
            ellipse(0.78, 0.5);
            dot(-0.4, 0.0, 0.12);
            dot(0.4, 0.0, 0.12);
        }
        ActIcon::HyperFoci => {
            hyperbola(painter, c, r, s);
            dot(-0.45, 0.0, 0.12);
            dot(0.45, 0.0, 0.12);
        }
        ActIcon::OnLine => {
            line(-0.8, 0.35, 0.8, -0.35);
            dot(0.1, 0.03, 0.16);
        }
        ActIcon::OnCurve => {
            ellipse(0.75, 0.5);
            dot(0.42, 0.36, 0.16);
        }
        ActIcon::ConjDiam => {
            ellipse(0.8, 0.5);
            line(-0.55, -0.35, 0.55, 0.35);
            dot(-0.55, -0.35, 0.1);
            dot(0.55, 0.35, 0.1);
        }
        ActIcon::ConjCrossLine => {
            dashed(painter, p(-0.75, -0.7), p(0.75, 0.7), s);
            dashed(painter, p(-0.75, 0.7), p(0.75, -0.7), s);
        }
        ActIcon::QuDotFromPairs => {
            dot(-0.55, -0.45, 0.14);
            dot(0.5, -0.5, 0.14);
            dot(-0.5, 0.5, 0.14);
            dot(0.55, 0.45, 0.14);
        }
        ActIcon::TriDot => {
            line(-0.6, 0.55, 0.6, 0.55);
            line(0.6, 0.55, 0.0, -0.62);
            line(0.0, -0.62, -0.6, 0.55);
            dot(-0.6, 0.55, 0.13);
            dot(0.6, 0.55, 0.13);
            dot(0.0, -0.62, 0.13);
        }
        ActIcon::TriLine => {
            line(-0.6, 0.55, 0.6, 0.55);
            line(0.6, 0.55, 0.0, -0.62);
            line(0.0, -0.62, -0.6, 0.55);
        }
        ActIcon::Centroid => {
            line(-0.6, 0.55, 0.6, 0.55);
            line(0.6, 0.55, 0.0, -0.62);
            line(0.0, -0.62, -0.6, 0.55);
            dashed(painter, p(-0.6, 0.55), p(0.3, -0.03), s);
            dashed(painter, p(0.6, 0.55), p(0.0, 0.16), s);
            dot(0.0, 0.16, 0.15);
        }
        ActIcon::Circumcenter => {
            ring(0.0, 0.05, 0.72);
            dot(-0.6, 0.55, 0.11);
            dot(0.6, 0.55, 0.11);
            dot(0.0, -0.62, 0.11);
            dot(0.0, 0.05, 0.14);
        }
        ActIcon::Orthocenter => {
            line(-0.6, 0.55, 0.6, 0.55);
            line(0.6, 0.55, 0.0, -0.62);
            line(0.0, -0.62, -0.6, 0.55);
            dashed(painter, p(0.0, -0.62), p(0.0, 0.55), s);
            dashed(painter, p(-0.6, 0.55), p(0.3, -0.01), s);
            dot(0.0, 0.17, 0.15);
        }
        ActIcon::Incenter => {
            line(-0.6, 0.55, 0.6, 0.55);
            line(0.6, 0.55, 0.0, -0.62);
            line(0.0, -0.62, -0.6, 0.55);
            ring(0.0, 0.22, 0.31);
            dot(0.0, 0.22, 0.13);
        }
        ActIcon::Circumcircle => {
            ring(0.0, 0.05, 0.72);
            dot(-0.6, 0.55, 0.13);
            dot(0.6, 0.55, 0.13);
            dot(0.0, -0.62, 0.13);
        }
        ActIcon::TriCircles => {
            ring(0.0, -0.38, 0.3);
            ring(-0.42, 0.36, 0.3);
            ring(0.42, 0.36, 0.3);
        }
        ActIcon::TriCenters => {
            dot(0.0, -0.55, 0.13);
            dot(-0.55, 0.45, 0.13);
            dot(0.55, 0.45, 0.13);
        }
        ActIcon::Orthic => {
            line(-0.6, 0.55, 0.6, 0.55);
            line(0.6, 0.55, 0.0, -0.62);
            line(0.0, -0.62, -0.6, 0.55);
            dashed(painter, p(0.0, -0.62), p(0.0, 0.55), s);
            dot(0.0, 0.55, 0.13);
            dot(-0.3, -0.02, 0.13);
            dot(0.3, -0.02, 0.13);
        }
        ActIcon::Intouch => {
            line(-0.6, 0.55, 0.6, 0.55);
            line(0.6, 0.55, 0.0, -0.62);
            line(0.0, -0.62, -0.6, 0.55);
            ring(0.0, 0.2, 0.3);
            dot(0.0, 0.5, 0.11);
            dot(-0.3, -0.06, 0.11);
            dot(0.3, -0.06, 0.11);
        }
        ActIcon::Incircle => {
            line(-0.6, 0.55, 0.6, 0.55);
            line(0.6, 0.55, 0.0, -0.62);
            line(0.0, -0.62, -0.6, 0.55);
            ring(0.0, 0.2, 0.3);
        }
        ActIcon::Excircles => {
            line(-0.45, 0.4, 0.45, 0.4);
            line(0.45, 0.4, 0.0, -0.45);
            line(0.0, -0.45, -0.45, 0.4);
            ring(0.0, 0.55, 0.22);
            ring(-0.62, -0.3, 0.22);
            ring(0.62, -0.3, 0.22);
        }
        ActIcon::Excenters => {
            line(-0.45, 0.4, 0.45, 0.4);
            line(0.45, 0.4, 0.0, -0.45);
            line(0.0, -0.45, -0.45, 0.4);
            dot(0.0, 0.72, 0.13);
            dot(-0.78, -0.45, 0.13);
            dot(0.78, -0.45, 0.13);
        }
        ActIcon::Extouch => {
            line(-0.6, 0.55, 0.6, 0.55);
            line(0.6, 0.55, 0.0, -0.62);
            line(0.0, -0.62, -0.6, 0.55);
            dot(0.0, 0.55, 0.13);
            dot(-0.45, -0.08, 0.13);
            dot(0.45, -0.08, 0.13);
        }
        ActIcon::Gergonne => {
            line(-0.6, 0.55, 0.6, 0.55);
            line(0.6, 0.55, 0.0, -0.62);
            line(0.0, -0.62, -0.6, 0.55);
            ring(0.0, 0.2, 0.28);
            dashed(painter, p(0.0, -0.62), p(0.0, 0.55), s);
            dashed(painter, p(0.6, 0.55), p(-0.3, -0.06), s);
            dot(0.0, 0.16, 0.13);
        }
        ActIcon::Nagel => {
            line(-0.6, 0.55, 0.6, 0.55);
            line(0.6, 0.55, 0.0, -0.62);
            line(0.0, -0.62, -0.6, 0.55);
            dot(0.0, 0.55, 0.1);
            dot(-0.45, -0.08, 0.1);
            dot(0.45, -0.08, 0.1);
            dashed(painter, p(0.0, -0.62), p(0.0, 0.55), s);
            dashed(painter, p(0.6, 0.55), p(-0.3, -0.06), s);
            dot(0.0, 0.16, 0.13);
        }
        ActIcon::Ninepoint => {
            ring(0.0, 0.05, 0.68);
            dot(-0.68, 0.05, 0.11);
            dot(0.68, 0.05, 0.11);
            dot(0.0, -0.62, 0.11);
            dot(0.0, 0.55, 0.11);
        }
        ActIcon::Euler => {
            line(-0.6, 0.5, 0.6, 0.5);
            line(0.6, 0.5, 0.0, -0.55);
            line(0.0, -0.55, -0.6, 0.5);
            dashed(painter, p(-0.72, 0.72), p(0.72, -0.72), s);
            dot(0.0, 0.15, 0.13);
            dot(0.0, -0.18, 0.13);
        }
        ActIcon::DerivedLine => {
            let a = p(-0.6, 0.55);
            let b = p(0.6, 0.55);
            let d = p(0.0, -0.6);
            painter.line_segment([a, b], s);
            painter.line_segment([b, d], s);
            painter.line_segment([d, a], s);
            line(-0.75, 0.0, 0.75, 0.0);
        }
        ActIcon::DerivedPair => {
            dot(-0.65, 0.0, 0.13);
            dot(-0.2, 0.0, 0.13);
            ring(0.25, 0.0, 0.13);
            ring(0.7, 0.0, 0.13);
        }
        ActIcon::Parallel => {
            line(-0.8, -0.25, 0.8, -0.25);
            line(-0.8, 0.3, 0.8, 0.3);
        }
        ActIcon::Perpendicular => {
            line(-0.7, 0.25, 0.7, 0.25);
            line(0.0, 0.8, 0.0, -0.75);
        }
        ActIcon::Vertices => {
            ellipse(0.78, 0.5);
            dot(-0.78, 0.0, 0.11);
            dot(0.78, 0.0, 0.11);
            dot(0.0, -0.5, 0.11);
            dot(0.0, 0.5, 0.11);
        }
        ActIcon::Axes => {
            ellipse(0.75, 0.5);
            line(-0.85, 0.0, 0.85, 0.0);
            line(0.0, -0.85, 0.0, 0.85);
        }
        ActIcon::Predicate => {
            // 对勾：谓词判定。
            pen.polyline(&[(-0.72, 0.04), (-0.22, 0.52), (0.72, -0.48)], false);
        }
        ActIcon::BoolNot => {
            // 逻辑非：¬
            pen.polyline(&[(-0.62, -0.18), (0.52, -0.18), (0.52, 0.5)], false);
        }
        ActIcon::BoolAnd => {
            // 逻辑与：∧
            pen.polyline(&[(-0.62, 0.5), (0.0, -0.55), (0.62, 0.5)], false);
        }
        ActIcon::BoolOr => {
            // 逻辑或：∨
            pen.polyline(&[(-0.62, -0.5), (0.0, 0.55), (0.62, -0.5)], false);
        }
        ActIcon::BoolXor => {
            // 逻辑异或：⊕
            pen.ring(0.0, 0.08, 0.56);
            pen.line(-0.3, 0.08, 0.3, 0.08);
            pen.line(0.0, -0.22, 0.0, 0.38);
        }
        ActIcon::BoolNand => {
            // 与非：∧ + 顶横线
            pen.polyline(&[(-0.62, 0.56), (0.0, -0.4), (0.62, 0.56)], false);
            pen.line(-0.7, -0.68, 0.7, -0.68);
        }
        ActIcon::BoolNor => {
            // 或非：∨ + 顶横线
            pen.polyline(&[(-0.62, -0.34), (0.0, 0.62), (0.62, -0.34)], false);
            pen.line(-0.7, -0.68, 0.7, -0.68);
        }
        ActIcon::BoolXnor => {
            // 同或：⊕ + 顶横线
            pen.ring(0.0, 0.18, 0.48);
            pen.line(-0.26, 0.18, 0.26, 0.18);
            pen.line(0.0, -0.08, 0.0, 0.44);
            pen.line(-0.68, -0.68, 0.68, -0.68);
        }
        ActIcon::BoolImplies => {
            // 蕴含：→
            pen.line(-0.66, 0.06, 0.56, 0.06);
            pen.polyline(&[(0.16, -0.42), (0.64, 0.06), (0.16, 0.54)], false);
        }
        ActIcon::Generic => {
            ring(0.0, 0.0, 0.65);
            dot(0.0, 0.0, 0.12);
        }
        ActIcon::FreePoint => {
            let (x, y) = (-0.05, 0.04);
            pen.dot(x, y, 0.22);
            // pen.line(x, y - 0.58, x, y - 0.41);
            // pen.line(x, y + 0.41, x, y + 0.54);
            // pen.line(x - 0.55, y + 0.01, x - 0.39, y + 0.01);
            // pen.line(x + 0.37, y - 0.02, x + 0.52, y - 0.02);
        }
        ActIcon::JoinLine => {
            pen.line(-0.80, 0.53, 0.74, -0.54);
            pen.dot(-0.45, 0.286, 0.18);
            pen.dot(0.29, -0.226, 0.18);
        }
        ActIcon::CircleCenterPoint => {
            let (ox, oy, rad) = (-0.03, 0.03, 0.66);
            pen.ring(ox, oy, rad);
            let (px, py) = ellipse_point(ox, oy, rad, rad, 0.0, -37.0);
            pen.dashed(ox, oy, px, py);
            pen.dot(ox, oy, 0.16);
            pen.dot(px, py, 0.19);
        }
        ActIcon::CircleThreePoints => {
            let (ox, oy, rad) = (-0.02, 0.03, 0.68);
            pen.ring(ox, oy, rad);
            for deg in [200.0_f32, 70.0, 325.0] {
                let (x, y) = ellipse_point(ox, oy, rad, rad, 0.0, deg);
                pen.dot(x, y, 0.20);
            }
        }
        ActIcon::CircleThreeLines => {
            pen.line(-0.72, 0.43, 0.68, 0.57);
            pen.line(0.615, 0.654, 0.115, -0.674);
            pen.line(0.21, -0.66, -0.68, 0.52);
            pen.ring(0.045, 0.149, 0.31);
        }
        ActIcon::CircleDiameter => {
            pen.ring(-0.02, 0.03, 0.68);
            pen.line(-0.62, 0.35, 0.58, -0.29);
            pen.dot(-0.62, 0.35, 0.12);
            pen.dot(0.58, -0.29, 0.12);
        }
        ActIcon::CircleCenterRadius => {
            let (ox, oy, rad) = (-0.03, 0.03, 0.68);
            pen.ring(ox, oy, rad);
            let (ex, ey) = ellipse_point(ox, oy, rad, rad, 0.0, 35.0);
            pen.line(ox, oy, ex, ey);
            pen.dot(ox, oy, 0.13);
        }
        ActIcon::ParabolaTwoPointTangents => {
            let (vx, vy, a, ang) = (0.03, 0.05, 1.30, -8.0_f32.to_radians());
            pen.parabola(vx, vy, a, ang, -0.68, 0.68);
            let (sn, cs) = ang.sin_cos();
            let pt = |x: f32| {
                let y = -a * x * x;
                (vx + x * cs - y * sn, vy + x * sn + y * cs)
            };
            let x1 = -0.62_f32;
            let x2 = 0.52_f32;
            let (ax, ay) = pt(x1);
            let (bx, by) = pt(x2);
            let (q0, q1) = ((x1 + x2) * 0.5, -a * x1 * x2);
            let (qx, qy) = (vx + q0 * cs - q1 * sn, vy + q0 * sn + q1 * cs);
            let extend = |px: f32, py: f32, len: f32| {
                let (dx, dy) = (px - qx, py - qy);
                let n = (dx * dx + dy * dy).sqrt().max(1e-6);
                (px + dx / n * len, py + dy / n * len)
            };
            let (a2x, a2y) = extend(ax, ay, 0.09);
            let (b2x, b2y) = extend(bx, by, 0.09);
            pen.line(a2x, a2y, qx, qy);
            pen.line(b2x, b2y, qx, qy);
            pen.dot(ax, ay, 0.15);
            pen.dot(bx, by, 0.15);
            pen.dot(qx, qy, 0.13);
        }
        ActIcon::EllipseCenterConjugate => {
            let (ox, oy, rx, ry, ang) = (0.02, 0.0, 0.72, 0.44, -18.0_f32.to_radians());
            pen.ellipse(ox, oy, rx, ry, ang);
            let (x1, y1) = ellipse_point(ox, oy, rx, ry, ang, -108.0);
            let (x2, y2) = ellipse_point(ox, oy, rx, ry, ang, -18.0);
            pen.line(ox, oy, x1, y1);
            pen.line(ox, oy, x2, y2);
            pen.dot(ox, oy, 0.11);
            pen.dot(x1, y1, 0.13);
            pen.dot(x2, y2, 0.13);
        }
        ActIcon::HyperbolaCenterConjugate => {
            let (ox, oy, a, b, ang) = (-0.02, 0.02, 0.44, 0.30, -8.0_f32.to_radians());
            pen.hyperbola(ox, oy, a, b, ang, 1.0);
            let (x1, y1) = hyperbola_point(ox, oy, a, b, ang, 0.0, 1.0);
            let (dx2, dy2) = rot_xy(0.0, -b, ang);
            let (x2, y2) = (ox + dx2, oy + dy2);
            pen.line(ox, oy, x1, y1);
            pen.line(ox, oy, x2, y2);
            pen.dot(ox, oy, 0.09);
            pen.dot(x1, y1, 0.11);
            pen.dot(x2, y2, 0.11);
        }
        ActIcon::ConicSixCoefficients => {
            pen.ellipse(0.0, -0.10, 0.68, 0.41, -16.0_f32.to_radians());
            for i in 0..6 {
                let x = -0.70 + 0.28 * i as f32;
                pen.dot(x, 0.60, 0.085);
            }
        }
        ActIcon::ConicFivePoints => {
            let (ox, oy, rx, ry, ang) = (0.0, 0.02, 0.71, 0.46, -18.0_f32.to_radians());
            pen.ellipse(ox, oy, rx, ry, ang);
            for deg in [200.0_f32, 285.0, 15.0, 95.0, 155.0] {
                let (x, y) = ellipse_point(ox, oy, rx, ry, ang, deg);
                pen.dot(x, y, 0.145);
            }
        }
        ActIcon::ConicFiveTangents => {
            pen.ellipse(0.0, 0.0, 0.504, 0.347, -10.0_f32.to_radians());
            pen.polyline(
                &[
                    (-0.117, -0.413),
                    (0.547, -0.257),
                    (0.441, 0.274),
                    (-0.321, 0.408),
                    (-0.583, -0.023),
                ],
                true,
            );
        }
        ActIcon::ConicFourPointsTangent => {
            let (ox, oy, rx, ry, ang) = (0.0, 0.02, 0.68, 0.43, -18.0_f32.to_radians());
            pen.ellipse(ox, oy, rx, ry, ang);
            let (ax, ay) = draw_tangent(&pen, ox, oy, rx, ry, ang, 210.0, 0.32, 0.52);
            pen.dot(ax, ay, 0.13);
            for deg in [325.0_f32, 70.0, 145.0] {
                let (x, y) = ellipse_point(ox, oy, rx, ry, ang, deg);
                pen.dot(x, y, 0.12);
            }
        }
        ActIcon::ConicThreePointsTwoTangents => {
            let (ox, oy, rx, ry, ang) = (0.0, 0.0, 0.68, 0.43, 15.0_f32.to_radians());
            pen.ellipse(ox, oy, rx, ry, ang);
            let (ax, ay) = draw_tangent(&pen, ox, oy, rx, ry, ang, 205.0, 0.28, 0.42);
            let (bx, by) = draw_tangent(&pen, ox, oy, rx, ry, ang, 320.0, 0.26, 0.40);
            let (cx, cy) = ellipse_point(ox, oy, rx, ry, ang, 75.0);
            pen.dot(ax, ay, 0.13);
            pen.dot(bx, by, 0.13);
            pen.dot(cx, cy, 0.125);
        }
        ActIcon::ConicCenterThreePoints => {
            let (ox, oy, rx, ry, ang) = (0.0, 0.0, 0.68, 0.43, -12.0_f32.to_radians());
            pen.ellipse(ox, oy, rx, ry, ang);
            for deg in [195.0_f32, 330.0, 65.0] {
                let (x, y) = ellipse_point(ox, oy, rx, ry, ang, deg);
                pen.dot(x, y, 0.125);
            }
            pen.dot(ox, oy, 0.11);
        }
        ActIcon::ConicCenterTangent => {
            let (ox, oy, rx, ry, ang) = (0.0, 0.0, 0.64, 0.41, -12.0_f32.to_radians());
            pen.ellipse(ox, oy, rx, ry, ang);
            let (ax, ay) = draw_tangent(&pen, ox, oy, rx, ry, ang, 205.0, 0.44, 0.40);
            let (bx, by) = ellipse_point(ox, oy, rx, ry, ang, 65.0);
            pen.dot(ax, ay, 0.125);
            pen.dot(bx, by, 0.12);
            pen.dot(ox, oy, 0.105);
        }
        ActIcon::ConicFourLinesContact => {
            let ang = 10.0_f32.to_radians();
            pen.ellipse(0.0, 0.0, 0.44, 0.29, ang);
            pen.polyline(
                &[
                    (0.046, -0.427),
                    (0.665, 0.157),
                    (-0.177, 0.379),
                    (-0.543, -0.112),
                ],
                true,
            );
            let (tx, ty) = ellipse_point(0.0, 0.0, 0.44, 0.29, ang, -140.0);
            pen.dot(tx, ty, 0.13);
        }
        ActIcon::ConicFocusDirectrixEccentricity => {
            let ang = -18.0_f32.to_radians();
            let (ox, oy, rx, ry) = (0.14, 0.0, 0.52, 0.36);
            pen.ellipse(ox, oy, rx, ry, ang);
            let c = (rx * rx - ry * ry).sqrt();
            // 左焦点与对应左侧准线（准线位于椭圆外）。
            let (fdx, fdy) = rot_xy(-c, 0.0, ang);
            let (fx, fy) = (ox + fdx, oy + fdy);
            let (ddx, ddy) = rot_xy(-(rx * rx) / c, 0.0, ang);
            let (bx, by) = (ox + ddx, oy + ddy);
            let (lx, ly) = rot_xy(0.0, 1.0, ang);
            pen.line(
                bx - lx * 0.46,
                by - ly * 0.46,
                bx + lx * 0.46,
                by + ly * 0.46,
            );
            pen.dot(fx, fy, 0.13);
        }
        ActIcon::ParabolaFocusDirectrix => {
            let (vx, vy, a, ang) = (0.02, 0.18, 0.82, -12.0_f32.to_radians());
            pen.parabola(vx, vy, a, ang, -0.66, 0.66);
            let p = 1.0 / (4.0 * a);
            let (fdx, fdy) = rot_xy(0.0, -p, ang);
            pen.dot(vx + fdx, vy + fdy, 0.13);
            let (d1x, d1y) = rot_xy(-0.64, p, ang);
            let (d2x, d2y) = rot_xy(0.64, p, ang);
            pen.line(vx + d1x, vy + d1y, vx + d2x, vy + d2y);
        }
        ActIcon::EllipseFociPair | ActIcon::EllipseTwoFoci => {
            let ang = -16.0_f32.to_radians();
            let (ox, oy, rx, ry) = (0.0, 0.02, 0.72, 0.50);
            pen.ellipse(ox, oy, rx, ry, ang);
            let c = (rx * rx - ry * ry).sqrt();
            let (fx1, fy1) = {
                let (dx, dy) = rot_xy(-c, 0.0, ang);
                (ox + dx, oy + dy)
            };
            let (fx2, fy2) = {
                let (dx, dy) = rot_xy(c, 0.0, ang);
                (ox + dx, oy + dy)
            };
            if matches!(icon, ActIcon::EllipseFociPair) {
                pen.line_scaled(fx1, fy1, fx2, fy2, 0.68);
            }
            pen.dot(fx1, fy1, 0.12);
            pen.dot(fx2, fy2, 0.12);
            let (px, py) = ellipse_point(ox, oy, rx, ry, ang, -95.0);
            pen.dot(px, py, 0.125);
        }
        ActIcon::HyperbolaFociPair | ActIcon::HyperbolaTwoFoci => {
            let ang = -12.0_f32.to_radians();
            let (ox, oy, a, b) = (0.0, 0.02, 0.30, 0.44);
            pen.hyperbola(ox, oy, a, b, ang, 1.18);
            let c = (a * a + b * b).sqrt();
            let (fx1, fy1) = {
                let (dx, dy) = rot_xy(-c, 0.0, ang);
                (ox + dx, oy + dy)
            };
            let (fx2, fy2) = {
                let (dx, dy) = rot_xy(c, 0.0, ang);
                (ox + dx, oy + dy)
            };
            if matches!(icon, ActIcon::HyperbolaFociPair) {
                pen.line_scaled(fx1, fy1, fx2, fy2, 0.68);
            }
            pen.dot(fx1, fy1, 0.115);
            pen.dot(fx2, fy2, 0.115);
            let (px, py) = hyperbola_point(ox, oy, a, b, ang, -0.85, 1.0);
            pen.dot(px, py, 0.125);
        }
        ActIcon::HyperbolaAsymptotesPoint => {
            let ang = -12.0_f32.to_radians();
            let (ox, oy, a, b): (f32, f32, f32, f32) = (-0.03, 0.01, 0.46, 0.28);
            let n = (a * a + b * b).sqrt();
            let (d1x, d1y) = rot_xy(a / n * 0.76, b / n * 0.76, ang);
            let (d2x, d2y) = rot_xy(a / n * 0.76, -b / n * 0.76, ang);
            pen.dashed_soft(ox - d1x, oy - d1y, ox + d1x, oy + d1y, 0.55);
            pen.dashed_soft(ox - d2x, oy - d2y, ox + d2x, oy + d2y, 0.55);
            pen.hyperbola(ox, oy, a, b, ang, 0.90);
            let (px, py) = hyperbola_point(ox, oy, a, b, ang, -0.45, 1.0);
            pen.dot(px, py, 0.115);
        }
        ActIcon::CrossLine => {
            pen.line(-0.78, -0.42, 0.70, 0.46);
            pen.line(-0.66, 0.52, 0.79, -0.50);
        }
    }
}

/// 虚线（图标内部的装饰线）。
fn dashed(painter: &Painter, a: egui::Pos2, b: egui::Pos2, stroke: Stroke) {
    const SEGMENTS: usize = 5;
    for i in 0..SEGMENTS {
        let t0 = i as f32 / SEGMENTS as f32;
        let t1 = t0 + 0.55 / SEGMENTS as f32;
        let p0 = a + (b - a) * t0;
        let p1 = a + (b - a) * t1;
        painter.line_segment([p0, p1], stroke);
    }
}

/// 采样曲线（用于抛物线 / 双曲线图标）。
fn curve(
    painter: &Painter,
    c: egui::Pos2,
    r: f32,
    stroke: Stroke,
    x0: f32,
    x1: f32,
    f: impl Fn(f32) -> f32,
) {
    let pts: Vec<egui::Pos2> = (0..=16)
        .map(|i| {
            let x = x0 + (x1 - x0) * i as f32 / 16.0;
            pos2(c.x + x * r, c.y + f(x) * r)
        })
        .collect();
    painter.add(Shape::line(pts, stroke));
}

/// 双曲线图标（左右两支）。
fn hyperbola(painter: &Painter, c: egui::Pos2, r: f32, stroke: Stroke) {
    curve(painter, c, r, stroke, 0.3, 0.9, |x| 0.22 / x);
    curve(painter, c, r, stroke, -0.9, -0.3, |x| 0.22 / x);
}
