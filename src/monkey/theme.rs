// src/monkey/theme.rs
//! 主题配置：色板 / 形状 / 绘图属性。
//!
//! `.gmk` 中属性以 `#` 引导的 token 序列表示，顺序任意、缺省走默认值、
//! 规则外的 token 静默忽略、同域重复后者覆盖。

use crate::monkey::GeoKind;

/// 点的基准半径（px），粗细乘子 1 时的值。
pub const DOT_BASE_RADIUS_PX: f32 = 3.8;
/// 直线 / 圆锥曲线的基准线宽（px），粗细乘子 1 时的值。
pub const LINE_BASE_WIDTH_PX: f32 = 1.7;

/// 色板。全部**动态读主题**：色板随日间/夜间模式自动微调；
/// `Atom` 完全自适应（暗底白 / 亮底黑），`Wind` / `Breeze` 是依次更弱的
/// 自适应中性灰（常用于辅助线）。不允许用户自定义 RGB。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Palette {
    Atom,
    /// 比 `Atom` 更弱的无彩色，常用于辅助线。
    Wind,
    /// 比 `Wind` 更弱的无彩色。
    Breeze,
    Red,
    Sun,
    Amber,
    Ube,
    Cyan,
    Forest,
    Navy,
    Sky,
    Witch,
    /// 全局主题色（与 UI 强调色同源）。
    Cherry,
    /// 棕色（木色）。
    Wood,
}

impl Default for Palette {
    fn default() -> Self {
        Palette::Atom
    }
}

impl Palette {
    /// DSL 属性 token → 色板。
    pub fn from_token(tok: &str) -> Option<Self> {
        match tok {
            "atom" => Some(Palette::Atom),
            "wind" => Some(Palette::Wind),
            "breeze" => Some(Palette::Breeze),
            "red" => Some(Palette::Red),
            "sun" => Some(Palette::Sun),
            "amber" => Some(Palette::Amber),
            "wood" => Some(Palette::Wood),
            "ube" => Some(Palette::Ube),
            "cyan" => Some(Palette::Cyan),
            "forest" => Some(Palette::Forest),
            "navy" => Some(Palette::Navy),
            "sky" => Some(Palette::Sky),
            "witch" => Some(Palette::Witch),
            "cherry" => Some(Palette::Cherry),
            _ => None,
        }
    }

    /// 色板 → DSL 属性 token。
    pub fn token(self) -> &'static str {
        match self {
            Palette::Atom => "atom",
            Palette::Wind => "wind",
            Palette::Breeze => "breeze",
            Palette::Red => "red",
            Palette::Sun => "sun",
            Palette::Amber => "amber",
            Palette::Wood => "wood",
            Palette::Ube => "ube",
            Palette::Cyan => "cyan",
            Palette::Forest => "forest",
            Palette::Navy => "navy",
            Palette::Sky => "sky",
            Palette::Witch => "witch",
            Palette::Cherry => "cherry",
        }
    }

    /// 按当前主题解析为 RGBA（sRGB，不透明）。
    ///
    /// M1 使用内置色板表；主题微调后续打磨（M4）。
    pub fn resolve(self, dark: bool) -> [f32; 4] {
        let rgb: [f32; 3] = match (self, dark) {
            (Palette::Atom, true) => [0.95, 0.95, 0.95],
            (Palette::Atom, false) => [0.3, 0.3, 0.32],
            (Palette::Wind, true) => [0.67, 0.68, 0.70],
            (Palette::Wind, false) => [0.50, 0.50, 0.52],
            (Palette::Breeze, true) => [0.44, 0.45, 0.48],
            (Palette::Breeze, false) => [0.68, 0.68, 0.70],
            (Palette::Red, true) => [0.95, 0.42, 0.44],
            (Palette::Red, false) => [0.78, 0.15, 0.18],
            (Palette::Sun, true) => [0.96, 0.86, 0.30],
            (Palette::Sun, false) => [0.86, 0.64, 0.13],
            (Palette::Amber, true) => [0.98, 0.65, 0.32],
            (Palette::Amber, false) => [0.80, 0.42, 0.08],
            (Palette::Wood, true) => [0.74, 0.54, 0.34],
            (Palette::Wood, false) => [0.48, 0.31, 0.16],
            (Palette::Ube, true) => [0.66, 0.57, 0.92],
            (Palette::Ube, false) => [0.45, 0.35, 0.75],
            (Palette::Cyan, true) => [0.35, 0.87, 0.90],
            (Palette::Cyan, false) => [0.10, 0.55, 0.55],
            (Palette::Forest, true) => [0.35, 0.72, 0.45],
            (Palette::Forest, false) => [0.10, 0.45, 0.25],
            (Palette::Navy, true) => [0.42, 0.58, 0.90],
            (Palette::Navy, false) => [0.15, 0.28, 0.55],
            (Palette::Sky, true) => [0.55, 0.78, 0.98],
            (Palette::Sky, false) => [0.15, 0.42, 0.70],
            (Palette::Witch, true) => [0.68, 0.44, 0.82],
            (Palette::Witch, false) => [0.42, 0.16, 0.52],
            (Palette::Cherry, true) => [0.969, 0.702, 0.784],
            (Palette::Cherry, false) => [0.667, 0.369, 0.478],
        };
        [rgb[0], rgb[1], rgb[2], 1.0]
    }

    /// 内容色：以 [`Palette::resolve`] 的颜色作背景时，其上文字的对比颜色。
    ///
    /// - `Atom` 取**反色**（暗底白 ↔ 亮底黑）；
    /// - `Wind` / `Breeze` 是中间灰，按主题取高对比极值（暗底取暗字、亮底取亮字）；
    /// - 其余颜色取自身色相的**白淡色**（近白但带本色调），
    ///   使内容与背景共同形成氛围（类似 Material 的 on-color）。
    pub fn content(self, dark: bool) -> [f32; 4] {
        let c = self.resolve(dark);
        let rgb: [f32; 3] = match self {
            Palette::Atom => [1.0 - c[0], 1.0 - c[1], 1.0 - c[2]],
            Palette::Wind | Palette::Breeze => {
                if dark {
                    [0.12, 0.12, 0.14]
                } else {
                    [0.97, 0.97, 0.98]
                }
            }
            _ => {
                // 白为主 + 少量本色（营造色相氛围）
                let t = 0.22;
                [
                    1.0 + t * (c[0] - 1.0),
                    1.0 + t * (c[1] - 1.0),
                    1.0 + t * (c[2] - 1.0),
                ]
            }
        };
        [rgb[0], rgb[1], rgb[2], 1.0]
    }

    /// Telescope 底色：本体色以低比例淡混入中性灰，保留色相但接近面板底色。
    ///
    /// - 暗色中性 `[0.055, 0.06, 0.068]`（与暗面板协调的冷灰蓝），混入 18% 本体色；
    /// - 亮色中性 `[0.955, 0.952, 0.95]`，混入 16% 本体色；
    /// - `Atom` 无彩色可混：夜间取偏白的中性灰，日间取偏灰的中性灰
    ///   （相对面板底色仍保持可辨识的层次）。
    pub fn chip(self, dark: bool) -> [f32; 4] {
        let c = self.resolve(dark);
        let neutral: [f32; 3] = if dark {
            [0.118, 0.110, 0.086]
        } else {
            [0.961, 0.937, 0.863]
        };
        let rgb: [f32; 3] = match self {
            Palette::Atom => {
                if dark {
                    // 夜间：比面板略亮，形成柔和的暖灰名牌
                    [0.21, 0.20, 0.17]
                } else {
                    // 日间：比面板略灰
                    [0.92, 0.905, 0.86]
                }
            }
            _ => {
                let t = if dark { 0.18 } else { 0.16 };
                [
                    neutral[0] + t * (c[0] - neutral[0]),
                    neutral[1] + t * (c[1] - neutral[1]),
                    neutral[2] + t * (c[2] - neutral[2]),
                ]
            }
        };
        [rgb[0], rgb[1], rgb[2], 1.0]
    }

    /// 选中光晕色（RGBA，含不透明度）：按主题独立调配的衍生色，
    /// 而不是"对象显示色 × 固定透明度"。
    ///
    /// - 日间：本色向白混 10%，alpha 0.35（浅底上柔和不糊）；
    /// - 夜间：本色向白混 40%，alpha 0.55（深底上更亮、选中更明显）。
    pub fn halo(self, dark: bool) -> [f32; 4] {
        let c = self.resolve(dark);
        let (t, a) = if dark { (0.13, 0.40) } else { (0.10, 0.35) };
        [
            c[0] + t * (1.0 - c[0]),
            c[1] + t * (1.0 - c[1]),
            c[2] + t * (1.0 - c[2]),
            a,
        ]
    }

    /// Telescope 底（[`Palette::chip`]）上的对象名文字色：本体色向主题极值拉近，
    /// 保留色相的同时与淡底色保持可读对比（对比度 ≥ 3:1，见测试）。
    ///
    /// - 暗色：本体色向白拉 55%（chip 是深色调，文字取亮彩色）；
    /// - 亮色：本体色向黑拉 62%（chip 是浅色调，文字取深彩色）。
    pub fn on_chip(self, dark: bool) -> [f32; 4] {
        let c = self.resolve(dark);
        let extreme: [f32; 3] = if dark {
            [1.0, 1.0, 1.0]
        } else {
            [0.0, 0.0, 0.0]
        };
        let t = if dark { 0.55 } else { 0.62 };
        let rgb: [f32; 3] = [
            c[0] + t * (extreme[0] - c[0]),
            c[1] + t * (extreme[1] - c[1]),
            c[2] + t * (extreme[2] - c[2]),
        ];
        [rgb[0], rgb[1], rgb[2], 1.0]
    }
}

/// 形状。语义按对象类型展开：
///
/// | 形状     | 点               | 直线 / 圆锥曲线 |
/// |----------|------------------|----------------|
/// | `solid`  | 实心圆           | 实线           |
/// | `dashed` | 十字交叉点型     | 虚线           |
/// | `dotted` | 更小的实心点     | 点划线         |
/// | `hollow` | 空心圆环         | 空心描边       |
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Shape {
    Solid,
    Dashed,
    Dotted,
    Hollow,
}

impl Default for Shape {
    fn default() -> Self {
        Shape::Solid
    }
}

impl Shape {
    pub fn from_token(tok: &str) -> Option<Self> {
        match tok {
            "solid" => Some(Shape::Solid),
            "dashed" => Some(Shape::Dashed),
            "dotted" => Some(Shape::Dotted),
            "hollow" => Some(Shape::Hollow),
            _ => None,
        }
    }

    pub fn token(self) -> &'static str {
        match self {
            Shape::Solid => "solid",
            Shape::Dashed => "dashed",
            Shape::Dotted => "dotted",
            Shape::Hollow => "hollow",
        }
    }
}

/// 绘图属性（`#` 之后的部分）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StyleSpec {
    pub color: Palette,
    /// 粗细乘子：实际尺寸 = 类型基准 × 倍率。默认 1。
    pub width: f32,
    pub shape: Shape,
    pub visible: bool,
    /// 名字标签是否显示。默认 `true`。
    pub label_visible: bool,
    /// 可拖动性；`None` = 不适用（直线 / 曲线只能通过上游对象改变）。
    /// 点类默认 `Some(true)`。
    pub draggable: Option<bool>,
}

impl StyleSpec {
    /// 按对象类型取默认属性。
    pub fn default_for(kind: GeoKind) -> Self {
        Self {
            color: Palette::Atom,
            width: 1.0,
            shape: Shape::Solid,
            visible: true,
            label_visible: true,
            draggable: match kind {
                GeoKind::Dot | GeoKind::Ddot | GeoKind::Qdot | GeoKind::Tdot => Some(true),
                GeoKind::Line
                | GeoKind::Conic
                | GeoKind::XLine
                | GeoKind::DXLine
                | GeoKind::TLine
                | GeoKind::Tcir
                | GeoKind::Bool
                | GeoKind::Float => None,
            },
        }
    }

    /// 应用一个属性 token；规则外的 token 静默忽略，同域重复后者覆盖。
    pub fn apply_token(&mut self, tok: &str) {
        if let Some(p) = Palette::from_token(tok) {
            self.color = p;
            return;
        }
        if let Some(s) = Shape::from_token(tok) {
            self.shape = s;
            return;
        }
        match tok {
            "visual" => {
                self.visible = true;
                return;
            }
            "hidden" => {
                self.visible = false;
                return;
            }
            "label_visible" => {
                self.label_visible = true;
                return;
            }
            "label_hidden" => {
                self.label_visible = false;
                return;
            }
            "draggable" => {
                self.draggable = Some(true);
                return;
            }
            "fixed" => {
                self.draggable = Some(false);
                return;
            }
            _ => {}
        }
        // 唯一的数字属性：粗细乘子
        if let Ok(w) = tok.parse::<f32>() {
            if w.is_finite() && w > 0.0 {
                self.width = w;
            }
        }
    }
}

/// 名字是否与属性关键字冲突（属性 token 是保留字，不可作对象名）。
pub fn is_reserved_token(tok: &str) -> bool {
    Palette::from_token(tok).is_some()
        || Shape::from_token(tok).is_some()
        || matches!(
            tok,
            "visual" | "hidden" | "label_visible" | "label_hidden" | "draggable" | "fixed"
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_per_kind() {
        let dot = StyleSpec::default_for(GeoKind::Dot);
        assert_eq!(dot.color, Palette::Atom);
        assert_eq!(dot.width, 1.0);
        assert_eq!(dot.shape, Shape::Solid);
        assert!(dot.visible);
        assert!(dot.label_visible);
        assert_eq!(dot.draggable, Some(true));

        let line = StyleSpec::default_for(GeoKind::Line);
        assert_eq!(line.draggable, None);
    }

    #[test]
    fn apply_tokens_override_and_ignore() {
        let mut s = StyleSpec::default_for(GeoKind::Dot);
        s.apply_token("red");
        s.apply_token("fixed");
        s.apply_token("1.5");
        s.apply_token("hollow");
        s.apply_token("hollow"); // 同域重复：后者覆盖
        s.apply_token("not_a_token"); // 静默忽略
        s.apply_token("-2"); // 非法数字：忽略
        assert_eq!(s.color, Palette::Red);
        assert_eq!(s.draggable, Some(false));
        assert_eq!(s.width, 1.5);
        assert_eq!(s.shape, Shape::Hollow);

        s.apply_token("hidden");
        assert!(!s.visible);
        s.apply_token("visual");
        assert!(s.visible);

        s.apply_token("solid");
        s.apply_token("dashed");
        assert_eq!(s.shape, Shape::Dashed);

        s.apply_token("label_hidden");
        assert!(!s.label_visible);
        s.apply_token("label_visible");
        assert!(s.label_visible);
    }

    #[test]
    fn palette_tokens_round_trip() {
        for (p, tok) in [
            (Palette::Atom, "atom"),
            (Palette::Wind, "wind"),
            (Palette::Breeze, "breeze"),
            (Palette::Red, "red"),
            (Palette::Sun, "sun"),
            (Palette::Amber, "amber"),
            (Palette::Wood, "wood"),
            (Palette::Ube, "ube"),
            (Palette::Cyan, "cyan"),
            (Palette::Forest, "forest"),
            (Palette::Navy, "navy"),
            (Palette::Sky, "sky"),
            (Palette::Witch, "witch"),
            (Palette::Cherry, "cherry"),
        ] {
            assert_eq!(Palette::from_token(tok), Some(p));
            assert_eq!(p.token(), tok);
        }
    }

    #[test]
    fn shape_tokens_round_trip() {
        for (s, tok) in [
            (Shape::Solid, "solid"),
            (Shape::Dashed, "dashed"),
            (Shape::Dotted, "dotted"),
            (Shape::Hollow, "hollow"),
        ] {
            assert_eq!(Shape::from_token(tok), Some(s));
            assert_eq!(s.token(), tok);
        }
    }

    #[test]
    fn reserved_tokens() {
        assert!(is_reserved_token("red"));
        assert!(is_reserved_token("fixed"));
        assert!(is_reserved_token("hidden"));
        assert!(is_reserved_token("label_hidden"));
        assert!(!is_reserved_token("d1"));
    }

    #[test]
    fn content_color_contrasts_background() {
        // atom 取反色：暗底白 → 内容近黑；亮底 → 内容近白
        let dark_bg = Palette::Atom.resolve(true);
        let dark_ct = Palette::Atom.content(true);
        assert!((dark_ct[0] + dark_bg[0] - 1.0).abs() < 1e-6, "atom 反色");
        let light_bg = Palette::Atom.resolve(false);
        let light_ct = Palette::Atom.content(false);
        assert!((light_ct[0] + light_bg[0] - 1.0).abs() < 1e-6, "atom 反色");

        // Wind / Breeze：中间灰，按主题取高对比极值。
        for p in [Palette::Wind, Palette::Breeze] {
            for dark in [true, false] {
                let base = p.resolve(dark);
                let ct = p.content(dark);
                assert_eq!(ct[3], 1.0, "内容色不透明");
                assert!(
                    contrast(base, ct) >= 2.0,
                    "{p:?} dark={dark} 内容色对比度不足：{ct:?} on {base:?}"
                );
            }
        }

        // 其余颜色：白淡色（近白、带本色调、不透明）
        for p in [
            Palette::Red,
            Palette::Sun,
            Palette::Amber,
            Palette::Wood,
            Palette::Ube,
            Palette::Cyan,
            Palette::Forest,
            Palette::Navy,
            Palette::Sky,
            Palette::Witch,
            Palette::Cherry,
        ] {
            let ct = p.content(true);
            assert_eq!(ct[3], 1.0, "内容色不透明");
            assert!(
                ct[0] >= 0.8 && ct[1] >= 0.8 && ct[2] >= 0.8,
                "{p:?} 内容色应为白淡色：{ct:?}"
            );
        }
        // 红色内容偏暖（r >= g,b），青色内容偏冷（g,b >= r）
        let red_ct = Palette::Red.content(true);
        assert!(red_ct[0] >= red_ct[1] && red_ct[0] >= red_ct[2]);
        let cyan_ct = Palette::Cyan.content(true);
        assert!(cyan_ct[1] >= cyan_ct[0] && cyan_ct[2] >= cyan_ct[0]);
    }

    #[test]
    fn wind_and_breeze_are_weaker_than_atom() {
        for dark in [true, false] {
            let atom = rel_lum(Palette::Atom.resolve(dark));
            let wind = rel_lum(Palette::Wind.resolve(dark));
            let breeze = rel_lum(Palette::Breeze.resolve(dark));
            if dark {
                assert!(
                    atom > wind && wind > breeze,
                    "暗色主题亮度层级应为 atom > wind > breeze：{atom} {wind} {breeze}"
                );
            } else {
                assert!(
                    atom < wind && wind < breeze,
                    "亮色主题亮度层级应为 atom < wind < breeze：{atom} {wind} {breeze}"
                );
            }
        }
    }

    /// WCAG 相对亮度（sRGB → 线性）。
    fn rel_lum(c: [f32; 4]) -> f32 {
        fn lin(x: f32) -> f32 {
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
    }

    /// 对比度 (L1+0.05)/(L2+0.05)。
    fn contrast(a: [f32; 4], b: [f32; 4]) -> f32 {
        let (l1, l2) = (rel_lum(a), rel_lum(b));
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn chip_is_neutral_tint() {
        let all = [
            Palette::Atom,
            Palette::Wind,
            Palette::Breeze,
            Palette::Red,
            Palette::Sun,
            Palette::Amber,
            Palette::Wood,
            Palette::Ube,
            Palette::Cyan,
            Palette::Forest,
            Palette::Navy,
            Palette::Sky,
            Palette::Witch,
            Palette::Cherry,
        ];
        for dark in [true, false] {
            let neutral: [f32; 3] = if dark {
                [0.118, 0.110, 0.086]
            } else {
                [0.961, 0.937, 0.863]
            };
            // Atom：夜间偏白、日间偏灰（相对中性灰，仍可辨识）
            let atom_chip = Palette::Atom.chip(dark);
            for i in 0..3 {
                if dark {
                    assert!(atom_chip[i] > neutral[i], "atom chip 夜间应比中性灰更白");
                } else {
                    assert!(atom_chip[i] < neutral[i], "atom chip 日间应比中性灰更灰");
                }
            }
            for p in all {
                let base = p.resolve(dark);
                let chip = p.chip(dark);
                assert_eq!(chip[3], 1.0, "chip 不透明");
                if p != Palette::Atom {
                    // chip 比本体色更接近中性灰
                    let d_chip = (0..3)
                        .map(|i| (chip[i] - neutral[i]).abs())
                        .fold(0.0f32, f32::max);
                    let d_base = (0..3)
                        .map(|i| (base[i] - neutral[i]).abs())
                        .fold(0.0f32, f32::max);
                    assert!(d_chip < d_base, "{p:?} chip 应更接近中性");
                    // 色相方向保留：chip 与本体色在中性灰同一侧
                    for i in 0..3 {
                        assert!(
                            (chip[i] - neutral[i]) * (base[i] - neutral[i]) >= 0.0,
                            "{p:?} chip 色相方向一致"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn on_chip_contrasts_chip() {
        let all = [
            Palette::Atom,
            Palette::Wind,
            Palette::Breeze,
            Palette::Red,
            Palette::Sun,
            Palette::Amber,
            Palette::Wood,
            Palette::Ube,
            Palette::Cyan,
            Palette::Forest,
            Palette::Navy,
            Palette::Sky,
            Palette::Witch,
            Palette::Cherry,
        ];
        for dark in [true, false] {
            for p in all {
                let chip = p.chip(dark);
                let text = p.on_chip(dark);
                let ratio = contrast(chip, text);
                assert!(
                    ratio >= 3.0,
                    "{p:?} dark={dark} 名字色对比度 {ratio:.2} < 3.0"
                );
                // 名字色保留色相：与本体色同向偏离中灰
                let c = p.resolve(dark);
                let mid = if dark { 1.0 } else { 0.0 };
                for i in 0..3 {
                    assert!(
                        (text[i] - mid) * (c[i] - mid) >= 0.0,
                        "{p:?} on_chip 色相方向一致"
                    );
                }
            }
        }
    }

    #[test]
    fn halo_is_theme_derived() {
        let dark = Palette::Cherry.halo(true);
        let light = Palette::Cherry.halo(false);
        // 夜间光晕更亮、更不透明
        assert!(dark[3] > light[3]);
        // 光晕比本色更接近白
        let base_dark = Palette::Cherry.resolve(true);
        for i in 0..3 {
            assert!(dark[i] >= base_dark[i] - 1e-6);
        }
        // 每个色板都能给出有限光晕色
        for p in [
            Palette::Atom,
            Palette::Wind,
            Palette::Breeze,
            Palette::Red,
            Palette::Sun,
            Palette::Amber,
            Palette::Wood,
            Palette::Ube,
            Palette::Cyan,
            Palette::Forest,
            Palette::Navy,
            Palette::Sky,
            Palette::Witch,
            Palette::Cherry,
        ] {
            for dark in [true, false] {
                let h = p.halo(dark);
                assert!(h.iter().all(|x| x.is_finite()));
                assert!((0.0..=1.0).contains(&h[3]));
            }
        }
    }
}
