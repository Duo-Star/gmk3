// src/gmk3_app/components/colors.rs
//! Material 3 颜色角色（以应用强调色为种子展开的明 / 暗两套常量）。
//!
//! 参考：
//! - 颜色角色 <https://m3.material.io/styles/color/roles>（primary / secondary /
//!   tertiary / surface / outline / error 及其 `on-` 与 `container` 配对）；
//! - 状态层 <https://m3.material.io/foundations/interaction/states/state-layers>
//!   （悬停 8% / 聚焦 10% / 按下 10% / 拖拽 16%，叠加在容器与内容之间）。

use eframe::egui::Color32;

/// 状态层不透明度（M3 规范）。
pub const STATE_HOVER_OPACITY: f32 = 0.08;
pub const STATE_FOCUS_OPACITY: f32 = 0.10;
pub const STATE_PRESSED_OPACITY: f32 = 0.10;
pub const STATE_DRAGGED_OPACITY: f32 = 0.16;

/// M3 常用颜色角色集合。
#[derive(Clone, Copy, Debug)]
pub struct M3Colors {
    // 主色（强调色）
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    // 第二色
    pub secondary: Color32,
    pub on_secondary: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    // 第三色
    pub tertiary: Color32,
    pub on_tertiary: Color32,
    pub tertiary_container: Color32,
    pub on_tertiary_container: Color32,
    // 表面 / 内容
    pub surface: Color32,
    pub surface_container_low: Color32,
    pub on_surface: Color32,
    pub surface_variant: Color32,
    pub on_surface_variant: Color32,
    // 轮廓
    pub outline: Color32,
    pub outline_variant: Color32,
    // 错误
    pub error: Color32,
    pub on_error: Color32,
    pub error_container: Color32,
    pub on_error_container: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// 亮色主题角色（种子 = 移动端底栏紫粉 `#AA5E7A`）。
pub const LIGHT: M3Colors = M3Colors {
    primary: rgb(170, 94, 122),
    on_primary: rgb(255, 255, 255),
    primary_container: rgb(255, 216, 228),
    on_primary_container: rgb(59, 10, 32),
    secondary: rgb(122, 86, 97),
    on_secondary: rgb(255, 255, 255),
    secondary_container: rgb(240, 221, 226),
    on_secondary_container: rgb(46, 21, 30),
    tertiary: rgb(110, 90, 142),
    on_tertiary: rgb(255, 255, 255),
    tertiary_container: rgb(232, 221, 247),
    on_tertiary_container: rgb(37, 20, 59),
    surface: rgb(255, 248, 249),
    surface_container_low: rgb(250, 241, 243),
    on_surface: rgb(32, 26, 28),
    surface_variant: rgb(242, 221, 226),
    on_surface_variant: rgb(82, 67, 71),
    outline: rgb(132, 115, 119),
    outline_variant: rgb(214, 194, 199),
    error: rgb(186, 26, 26),
    on_error: rgb(255, 255, 255),
    error_container: rgb(255, 218, 214),
    on_error_container: rgb(65, 0, 2),
};

/// 暗色主题角色（同种子，按 M3 色调规则提亮主色、压暗容器）。
pub const DARK: M3Colors = M3Colors {
    primary: rgb(247, 179, 200),
    on_primary: rgb(84, 29, 51),
    primary_container: rgb(110, 52, 75),
    on_primary_container: rgb(255, 216, 228),
    secondary: rgb(224, 190, 198),
    on_secondary: rgb(69, 41, 49),
    secondary_container: rgb(93, 63, 71),
    on_secondary_container: rgb(253, 217, 225),
    tertiary: rgb(213, 194, 245),
    on_tertiary: rgb(59, 42, 87),
    tertiary_container: rgb(85, 65, 114),
    on_tertiary_container: rgb(237, 220, 255),
    surface: rgb(32, 26, 28),
    surface_container_low: rgb(37, 30, 32),
    on_surface: rgb(236, 224, 226),
    surface_variant: rgb(82, 67, 71),
    on_surface_variant: rgb(214, 194, 199),
    outline: rgb(159, 140, 144),
    outline_variant: rgb(82, 67, 71),
    error: rgb(255, 180, 171),
    on_error: rgb(105, 0, 5),
    error_container: rgb(147, 0, 10),
    on_error_container: rgb(255, 218, 214),
};

/// 应用强调色（与移动端底栏一致）。
pub const ACCENT: Color32 = LIGHT.primary;

/// 取当前主题的颜色角色。
pub fn palette(dark: bool) -> &'static M3Colors {
    if dark { &DARK } else { &LIGHT }
}

/// 叠加不透明度（0..=1）。
pub fn with_alpha(c: Color32, opacity: f32) -> Color32 {
    let a = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// gamma 空间线性混色。
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// 与给定底色对比度更高的前景色（近似亮度判黑白）。
pub fn on_color(background: Color32) -> Color32 {
    let lum = 0.2126 * background.r() as f32
        + 0.7152 * background.g() as f32
        + 0.0722 * background.b() as f32;
    if lum > 140.0 {
        rgb(20, 18, 19)
    } else {
        rgb(255, 255, 255)
    }
}

/// 方法名 / 标点的中性灰（gruvbox 暖灰，日间 / 夜间两套）。
pub fn method_name_color(dark: bool) -> Color32 {
    if dark {
        rgb(0xA8, 0x99, 0x84)
    } else {
        rgb(0x7C, 0x6F, 0x64)
    }
}

/// 画布色板 → UI 用 `Color32`（与对象绘制同源）。
pub fn palette_color(p: crate::monkey::theme::Palette, dark: bool) -> Color32 {
    let c = p.resolve(dark);
    let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(f(c[0]), f(c[1]), f(c[2]))
}

/// 画布色板 → UI 内容色（`Palette::content`，与该色块上的文字 / 图案同源）。
pub fn palette_content(p: crate::monkey::theme::Palette, dark: bool) -> Color32 {
    let c = p.content(dark);
    let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(f(c[0]), f(c[1]), f(c[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(c: Color32) -> f32 {
        fn lin(x: f32) -> f32 {
            let x = x / 255.0;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * lin(c.r() as f32) + 0.7152 * lin(c.g() as f32) + 0.0722 * lin(c.b() as f32)
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (l1, l2) = (lum(a), lum(b));
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn accent_and_roles_are_consistent() {
        assert_eq!(ACCENT, LIGHT.primary);
        // 全局强调色必须与调色板 cherry 的日间色一致
        assert_eq!(
            ACCENT,
            palette_color(crate::monkey::theme::Palette::Cherry, false)
        );
        for pal in [&LIGHT, &DARK] {
            // 内容色与容器对比度（M3 可读性目标 ≥ 3:1）
            assert!(contrast(pal.on_primary, pal.primary) >= 3.0);
            assert!(contrast(pal.on_primary_container, pal.primary_container) >= 3.0);
            assert!(contrast(pal.on_secondary_container, pal.secondary_container) >= 3.0);
            assert!(contrast(pal.on_tertiary_container, pal.tertiary_container) >= 3.0);
            assert!(contrast(pal.on_surface, pal.surface) >= 4.5);
            assert!(contrast(pal.error, pal.surface) >= 3.0);
        }
        // 明暗主色应明显不同（暗色主题提亮）
        assert_ne!(LIGHT.primary, DARK.primary);
    }

    #[test]
    fn state_layer_helpers() {
        let c = Color32::from_rgb(100, 120, 140);
        assert_eq!(with_alpha(c, 0.0).a(), 0);
        assert_eq!(with_alpha(c, 1.0).a(), 255);
        assert_eq!(
            mix(Color32::BLACK, Color32::WHITE, 0.5),
            Color32::from_rgb(128, 128, 128)
        );
        assert_eq!(on_color(Color32::WHITE), Color32::from_rgb(20, 18, 19));
        assert_eq!(on_color(Color32::BLACK), Color32::WHITE);
    }
}
