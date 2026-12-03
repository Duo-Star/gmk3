// src/gmk3_app/gruvbox.rs
//! Gruvbox 测试主题：只调整界面 / 画布的中性色与底色。
//!
//! 几何对象的颜色仍由 `monkey::theme::Palette` 决定，这里**不动**；
//! 暗色偏「黑黄」、亮色偏「暖黄」，尽量小幅偏移，保持既有颜色配比。

use eframe::egui::{Color32, Stroke, Visuals};

/// 夜间 gruvbox 变体（偏黑黄，整体仍然很暗）。
pub fn dark() -> Visuals {
    let mut v = Visuals::dark();
    let panel = Color32::from_rgb(0x1e, 0x1c, 0x16);
    let fg = Color32::from_rgb(0xeb, 0xdb, 0xb2);
    let weak = Color32::from_rgb(0xa8, 0x9a, 0x84);

    v.panel_fill = panel;
    v.window_fill = Color32::from_rgb(0x22, 0x1f, 0x18);
    v.extreme_bg_color = Color32::from_rgb(0x15, 0x14, 0x10);
    v.faint_bg_color = Color32::from_rgb(0x26, 0x23, 0x1b);
    v.extreme_bg_color = Color32::from_rgb(0x19, 0x17, 0x12);
    v.window_stroke = Stroke::new(1.0, Color32::from_rgb(0x3c, 0x37, 0x2c));
    v.hyperlink_color = Color32::from_rgb(0x83, 0xa5, 0x98);
    v.selection.bg_fill = Color32::from_rgb(0x3e, 0x37, 0x2b);
    v.selection.stroke = Stroke::new(1.0, fg);

    v.widgets.noninteractive.bg_fill = panel;
    v.widgets.noninteractive.weak_bg_fill = panel;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x35, 0x31, 0x27));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, fg);

    v.widgets.inactive.bg_fill = Color32::from_rgb(0x33, 0x2f, 0x26);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x2b, 0x28, 0x20);
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, fg);

    v.widgets.hovered.bg_fill = Color32::from_rgb(0x41, 0x3b, 0x2f);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x3a, 0x35, 0x2b);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x66, 0x5c, 0x4f));
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, Color32::from_rgb(0xfa, 0xf0, 0xc8));

    v.widgets.active.bg_fill = Color32::from_rgb(0x4d, 0x46, 0x38);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(0x45, 0x3f, 0x32);
    v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x7c, 0x6f, 0x64));
    v.widgets.active.fg_stroke = Stroke::new(2.0, Color32::from_rgb(0xff, 0xff, 0xf0));

    v.widgets.open = v.widgets.active;
    v.weak_text_color = Some(weak);
    v.dark_mode = true;
    v
}

/// 日间 gruvbox 变体（偏暖黄，但不抢眼）。
pub fn light() -> Visuals {
    let mut v = Visuals::light();
    let panel = Color32::from_rgb(0xf5, 0xef, 0xdc);
    let fg = Color32::from_rgb(0x3c, 0x38, 0x36);
    let weak = Color32::from_rgb(0x7c, 0x6f, 0x64);

    v.panel_fill = panel;
    v.window_fill = Color32::from_rgb(0xfa, 0xf5, 0xe6);
    v.extreme_bg_color = Color32::from_rgb(0xe8, 0xe2, 0xcb);
    v.faint_bg_color = Color32::from_rgb(0xef, 0xe9, 0xd4);
    v.extreme_bg_color = Color32::from_rgb(0xf0, 0xea, 0xd6);
    v.window_stroke = Stroke::new(1.0, Color32::from_rgb(0xc9, 0xbe, 0xa3));
    v.hyperlink_color = Color32::from_rgb(0x45, 0x85, 0x88);
    v.selection.bg_fill = Color32::from_rgb(0xd8, 0xcf, 0xb4);
    v.selection.stroke = Stroke::new(1.0, fg);

    v.widgets.noninteractive.bg_fill = panel;
    v.widgets.noninteractive.weak_bg_fill = panel;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0xd5, 0xcc, 0xb3));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, fg);

    v.widgets.inactive.bg_fill = Color32::from_rgb(0xe7, 0xe0, 0xc9);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0xec, 0xe5, 0xcf);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0xc9, 0xbe, 0xa3));
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, fg);

    v.widgets.hovered.bg_fill = Color32::from_rgb(0xdf, 0xd7, 0xbf);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0xe4, 0xdd, 0xc5);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0xa8, 0x99, 0x84));
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, Color32::from_rgb(0x28, 0x24, 0x1d));

    v.widgets.active.bg_fill = Color32::from_rgb(0xd2, 0xc9, 0xae);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(0xd9, 0xd1, 0xb8);
    v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x7c, 0x6f, 0x64));
    v.widgets.active.fg_stroke = Stroke::new(2.0, Color32::from_rgb(0x1d, 0x20, 0x21));

    v.widgets.open = v.widgets.active;
    v.weak_text_color = Some(weak);
    v.dark_mode = false;
    v
}

/// 按当前主题取 gruvbox 变体。
pub fn visuals(is_dark: bool) -> Visuals {
    if is_dark { self::dark() } else { self::light() }
}
