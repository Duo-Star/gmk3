// src/pakoo_forest/geo/conic/conic_classify.rs

use crate::pakoo_forest::calc::Mat3C;
use crate::pakoo_forest::geo::conic::tools::schur_complement;
use crate::pakoo_forest::geo::Conic;

/// 二次曲线的结构化分类（供 UI / 图示等消费；字符串 API 由它生成）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConicClass {
    /// 零型（`Q = 0`）
    Zero,
    /// 无效型（含非有限分量）
    Invalid,
    // ---- 实系数 ----
    /// 二重实直线
    RealDoubleLine,
    /// 两条实平行线
    RealParallelLines,
    /// 两条实相交线
    RealCrossingLines,
    /// 两条实垂直相交线
    RealPerpendicularLines,
    /// 仿射空集（两共轭复平行线）
    EmptyAffine,
    /// 点圆
    PointCircle,
    /// 单点（两共轭复线交于实点）
    SinglePoint,
    /// 实圆
    RealCircle,
    /// 虚圆
    ImaginaryCircle,
    /// 临界圆（秩 3、圆型且 `s ≈ 0`）
    CriticalCircle,
    /// 实椭圆
    RealEllipse,
    /// 虚椭圆
    ImaginaryEllipse,
    /// 临界椭圆（秩 3、椭圆族且 `s ≈ 0`）
    CriticalEllipse,
    /// 实抛物线
    RealParabola,
    /// 实双曲线
    RealHyperbola,
    /// 等轴双曲线
    EquilateralHyperbola,
    // ---- 非实（复）系数 ----
    /// 复二重直线
    ComplexDoubleLine,
    /// 复平行直线型
    ComplexParallelLines,
    /// 复交叉直线型
    ComplexCrossingLines,
    /// 复圆
    ComplexCircle,
    /// 复抛物线
    ComplexParabola,
    /// 复横截型
    ComplexTransverse,
}

impl ConicClass {
    /// 中文分类名（与原有字符串 API 完全一致）。
    pub const fn name_zh(self) -> &'static str {
        match self {
            ConicClass::Zero => "零型",
            ConicClass::Invalid => "无效型",
            ConicClass::RealDoubleLine => "二重实直线",
            ConicClass::RealParallelLines => "两条实平行线",
            ConicClass::RealCrossingLines => "两条实相交线",
            ConicClass::RealPerpendicularLines => "两条实垂直相交线",
            ConicClass::EmptyAffine => "仿射空集（两共轭复平行线）",
            ConicClass::PointCircle => "点圆",
            ConicClass::SinglePoint => "单点",
            ConicClass::RealCircle => "实圆",
            ConicClass::ImaginaryCircle => "虚圆",
            ConicClass::CriticalCircle => "圆",
            ConicClass::RealEllipse => "实椭圆",
            ConicClass::ImaginaryEllipse => "虚椭圆",
            ConicClass::CriticalEllipse => "椭圆",
            ConicClass::RealParabola => "实抛物线",
            ConicClass::RealHyperbola => "实双曲线",
            ConicClass::EquilateralHyperbola => "等轴双曲线",
            ConicClass::ComplexDoubleLine => "二重直线",
            ConicClass::ComplexParallelLines => "平行直线型",
            ConicClass::ComplexCrossingLines => "交叉直线型",
            ConicClass::ComplexCircle => "圆",
            ConicClass::ComplexParabola => "抛物线",
            ConicClass::ComplexTransverse => "横截型",
        }
    }

    /// 是否为实系数分类。
    pub const fn is_real(self) -> bool {
        !matches!(
            self,
            ConicClass::ComplexDoubleLine
                | ConicClass::ComplexParallelLines
                | ConicClass::ComplexCrossingLines
                | ConicClass::ComplexCircle
                | ConicClass::ComplexParabola
                | ConicClass::ComplexTransverse
        )
    }
}

impl Conic {
    // ------------------------------------------------------------------
    // 分类
    // ------------------------------------------------------------------

    /// 分类用的相对秩：`|det| > 1e-14·‖Q‖·‖adj Q‖` 判秩 3。
    ///
    /// 构造矩阵的 `det` 对**极端长宽比**并不稳健（极扁椭圆的归一化 `det` 可小到
    /// 1e-20，会被误判为退化两直线）；用 `‖Q‖·‖adj Q‖ ≈ σ₁σ₂·‖Q‖` 归一后，
    /// 相对判据可稳定区分「真退化（两直线/点对）」与「极端比例的合法圆锥曲线」。
    fn classify_rank(&self, eps: f64) -> usize {
        if eps == 0.0 {
            return self.rank(0.0);
        }
        let qn = match self.normalize() {
            Some(n) => n.q,
            None => return if self.q.is_zero() { 0 } else { 3 },
        };
        let frob = |m: &Mat3C| -> f64 {
            m.m.iter()
                .flatten()
                .map(|x| {
                    let a = x.abs();
                    a * a
                })
                .sum::<f64>()
                .sqrt()
        };
        let det = qn.det().abs();
        let adj = qn.adjugate();
        if det > 1e-14 * frob(&qn) * frob(&adj) {
            return 3;
        }
        if qn.m.iter().flatten().all(|x| x.abs() <= eps) {
            return 0;
        }
        if (0..3).all(|r| (0..3).all(|c| qn.minor(r, c).abs() <= eps)) {
            return 1;
        }
        2
    }

    /// 复射影分类。`eps = 0` 精确判零；`eps > 0` 归一化后容差判零。
    ///
    /// 输出："零型" | "二重直线" | "平行直线型" | "交叉直线型" |
    /// "圆" | "抛物线" | "横截型" | "无效型"（含 NaN/无穷）。
    pub fn classify_complex(&self, eps: f64) -> &'static str {
        self.classify_kind_complex(eps).name_zh()
    }

    /// 实系数分类（调用方保证系数为实或虚部可忽略；[`Conic::classify`] 自动分派）。
    ///
    /// "实圆" | "虚圆" |
    /// "实椭圆" | "虚椭圆" |
    /// "实抛物线" |
    /// "实双曲线" | "等轴双曲线" |
    /// "两条实平行线" | "两条实相交线" |
    /// "两条实垂直相交线" | "单点" | "点圆" | "仿射空集（两共轭复平行线）" |
    /// "二重实直线" | "零型" | "无效型"。
    pub fn classify_real(&self, eps: f64) -> &'static str {
        self.classify_kind_real(eps).name_zh()
    }

    /// 自动分派：实系数（`eps = 0` 时精确判定，否则按容差）走实分类，
    /// 否则走复射影分类。
    pub fn classify(&self, eps: f64) -> &'static str {
        self.classify_kind(eps).name_zh()
    }

    /// 结构化自动分类（[`Conic::classify`] 的枚举版本）。
    pub fn classify_kind(&self, eps: f64) -> ConicClass {
        let real = if eps == 0.0 {
            self.is_all_real()
        } else {
            let q = self.normalize().unwrap_or(*self);
            q.q.m.iter().flatten().all(|x| x.im.abs() <= eps)
        };
        if real {
            self.classify_kind_real(eps)
        } else {
            self.classify_kind_complex(eps)
        }
    }

    /// 结构化复射影分类。
    pub fn classify_kind_complex(&self, eps: f64) -> ConicClass {
        if !self.is_finite() {
            return ConicClass::Invalid;
        }
        let q = if eps == 0.0 {
            *self
        } else {
            self.normalize().unwrap_or(*self)
        };
        let (a, b, c) = (q.a(), q.b(), q.c());
        let delta = b * b - a * c;
        let circle_like = (a - c).abs() <= eps && b.abs() <= eps;
        match self.classify_rank(eps) {
            0 => ConicClass::Zero,
            1 => ConicClass::ComplexDoubleLine,
            2 => {
                if delta.abs() <= eps {
                    ConicClass::ComplexParallelLines
                } else {
                    ConicClass::ComplexCrossingLines
                }
            }
            _ => {
                if circle_like {
                    ConicClass::ComplexCircle
                } else if delta.abs() <= eps {
                    ConicClass::ComplexParabola
                } else {
                    ConicClass::ComplexTransverse
                }
            }
        }
    }

    /// 结构化实系数分类（调用方保证系数为实或虚部可忽略）。
    pub fn classify_kind_real(&self, eps: f64) -> ConicClass {
        if !self.is_finite() {
            return ConicClass::Invalid;
        }
        let q = if eps == 0.0 {
            *self
        } else {
            self.normalize().unwrap_or(*self)
        };
        let (a, b, c) = (q.a().re, q.b().re, q.c().re);
        let (d, e, f) = (q.d().re, q.e().re, q.f().re);

        let delta = b * b - a * c;
        let parallel = delta.abs() <= eps;
        let circle_like = (a - c).abs() <= eps && b.abs() <= eps;
        let ac_zero = (a + c).abs() <= eps;

        match self.classify_rank(eps) {
            0 => ConicClass::Zero,
            1 => ConicClass::RealDoubleLine,
            2 => {
                // 主 2×2 子式之和 = 两个非零特征值之积：
                // 负 → 不定 (1,1,1)；正 → 定号 (2,0,1)/(0,2,1)
                let m = (a * c - b * b) + (a * f - d * d) + (c * f - e * e);
                if m < -eps {
                    // 不定：两条实直线
                    if parallel {
                        ConicClass::RealParallelLines
                    } else if ac_zero {
                        ConicClass::RealPerpendicularLines
                    } else {
                        ConicClass::RealCrossingLines
                    }
                } else if parallel {
                    // 定号且核在无穷远直线上：两共轭复平行线，实射影为空
                    ConicClass::EmptyAffine
                } else if circle_like {
                    ConicClass::PointCircle
                } else {
                    ConicClass::SinglePoint
                }
            }
            _ => {
                // 秩 3
                let (a2, b2, c2, d2, e2, f2) = if a < 0.0 {
                    (-a, -b, -c, -d, -e, -f)
                } else {
                    (a, b, c, d, e, f)
                };
                if circle_like {
                    let s = schur_complement(a2, b2, c2, d2, e2, f2);
                    if s < -eps {
                        ConicClass::RealCircle
                    } else if s > eps {
                        ConicClass::ImaginaryCircle
                    } else {
                        ConicClass::CriticalCircle
                    }
                } else if parallel {
                    ConicClass::RealParabola
                } else if delta < -eps {
                    // Δ∞ < 0：椭圆族
                    let s = schur_complement(a2, b2, c2, d2, e2, f2);
                    if s < -eps {
                        ConicClass::RealEllipse
                    } else if s > eps {
                        ConicClass::ImaginaryEllipse
                    } else {
                        ConicClass::CriticalEllipse
                    }
                } else if ac_zero {
                    // Δ∞ > 0 且 A + C = 0
                    ConicClass::EquilateralHyperbola
                } else {
                    ConicClass::RealHyperbola
                }
            }
        }
    }
}
