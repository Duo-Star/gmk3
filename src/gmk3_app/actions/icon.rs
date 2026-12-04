// src/gmk3_app/actions/icon.rs
//! 操作按钮图标（纯矢量绘制，无图片资源；随主题着色）。

use eframe::egui::{self, Color32, Painter, Rect, Shape, Stroke, pos2, vec2};

/// 操作图标。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActIcon {
    Point,
    Line,
    Circle,
    PointCircle,
    Conic,
    Midpoint,
    Polar,
    Invert,
    Conjugate,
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
    Generic,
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

    match icon {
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
        ActIcon::Generic => {
            ring(0.0, 0.0, 0.65);
            dot(0.0, 0.0, 0.12);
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
