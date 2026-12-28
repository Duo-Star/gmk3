// src/gmk3_app/components/chips.rs
//! Material 3 风格 Chips。
//!
//! 尺寸与配色遵循 M3 Chips 规范：高 32dp、圆角 8dp、左右内边距 16dp、
//! 1dp `outline-variant` 描边；状态层用 M3 的固定不透明度叠加在容器与内容之间
//! （悬停 8% / 按下 10%）。提供三种外观，对应 Material 按钮的「普通 / 主题色底」：
//!
//! - [`ChipStyle::Outlined`]：透明底 + 描边（普通）；
//! - [`ChipStyle::Tonal`]：`primary-container` 淡底 + `on-primary-container` 文字
//!   （主题色底，tonal button 风格）；
//! - [`ChipStyle::Filled`]：`primary` 实心底 + `on-primary` 文字。
//!
//! 还可用 [`Chip::color`] 指定任意强调色（例如错误色），派生淡底与可读文字色。

use eframe::egui;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Response, Sense, Stroke, StrokeKind, Ui,
    vec2,
};

use super::colors::{
    STATE_HOVER_OPACITY, STATE_PRESSED_OPACITY, mix, on_color, palette, with_alpha,
};

/// Chip 高度（M3 规范 32dp）。
const HEIGHT: f32 = 32.0;
/// 左右内边距（M3 规范 16dp）。
const PAD_X: f32 = 16.0;
/// 圆角半径（M3 Chips 8dp）。
const RADIUS: u8 = 8;
/// 字号（pt）。
const FONT_SIZE: f32 = 14.0;
/// 紧凑尺寸（竖屏分类按钮等空间受限处）。
const COMPACT_HEIGHT: f32 = 30.0;
const COMPACT_PAD_X: f32 = 12.0;
const COMPACT_RADIUS: u8 = 8;
const COMPACT_FONT_SIZE: f32 = 13.0;

/// Chip 视觉样式。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChipStyle {
    /// 普通：透明底 + 描边（assist chip 风格）。
    Outlined,
    /// 主题色淡底：`primary-container`（tonal button 风格）。
    Tonal,
    /// 实心主题色：`primary`（filled button 风格）。
    Filled,
}

/// 一枚 Chip。
pub struct Chip<'a> {
    text: &'a str,
    selected: bool,
    checkmark: bool,
    compact: bool,
    enabled: bool,
    trailing: Option<&'a str>,
    style: ChipStyle,
    color: Option<Color32>,
}

impl<'a> Chip<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            selected: false,
            checkmark: true,
            compact: false,
            enabled: true,
            trailing: None,
            style: ChipStyle::Outlined,
            color: None,
        }
    }

    /// 外观：普通 / 主题色淡底 / 实心主题色。
    pub fn style(mut self, style: ChipStyle) -> Self {
        self.style = style;
        self
    }

    /// 自定义强调色（默认取主题色 `primary`）。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// 选中态（filter chip：`secondary-container` 底 + 前置「✓」）。
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// 选中时是否显示前置「✓」（默认显示）。
    pub fn checkmark(mut self, checkmark: bool) -> Self {
        self.checkmark = checkmark;
        self
    }

    /// 紧凑尺寸：高 30、左右内边距 12、圆角 8、字号 13。
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// 尾随符号（如菜单的「▾」）。
    pub fn trailing(mut self, symbol: &'a str) -> Self {
        self.trailing = Some(symbol);
        self
    }

    /// 绘制并返回交互响应。
    pub fn show(self, ui: &mut Ui) -> Response {
        let (height, pad_x, radius, font_size) = if self.compact {
            (
                COMPACT_HEIGHT,
                COMPACT_PAD_X,
                COMPACT_RADIUS,
                COMPACT_FONT_SIZE,
            )
        } else {
            (HEIGHT, PAD_X, RADIUS, FONT_SIZE)
        };
        let font = FontId::proportional(font_size);
        let mut label = if self.selected && self.checkmark {
            format!("✓  {}", self.text)
        } else {
            self.text.to_owned()
        };
        if let Some(t) = self.trailing {
            label.push_str("  ");
            label.push_str(t);
        }
        let text_w = ui
            .painter()
            .layout_no_wrap(label.clone(), font.clone(), Color32::WHITE)
            .size()
            .x;
        let (rect, response) =
            ui.allocate_exact_size(vec2(text_w + 2.0 * pad_x, height), Sense::click());
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let enabled = self.enabled && ui.is_enabled();
        let dark = ui.visuals().dark_mode;
        let pal = palette(dark);
        let accent = self.color.unwrap_or(pal.primary);
        let pressed = response.is_pointer_button_down_on();
        let hovered = response.hovered();

        // 容器底色 / 描边 / 内容色
        let (fill, border, text_color) = if !enabled {
            (
                Color32::TRANSPARENT,
                pal.outline_variant,
                with_alpha(pal.on_surface, 0.38),
            )
        } else if self.selected {
            let fill = match self.color {
                Some(c) => mix(pal.surface_container_low, c, 0.22),
                None => pal.secondary_container,
            };
            let text = match self.color {
                Some(_) => on_color(fill),
                None => pal.on_secondary_container,
            };
            (fill, Color32::TRANSPARENT, text)
        } else {
            match self.style {
                ChipStyle::Outlined => (Color32::TRANSPARENT, pal.outline_variant, pal.on_surface),
                ChipStyle::Tonal => {
                    let fill = match self.color {
                        Some(c) => mix(pal.surface_container_low, c, 0.24),
                        None => pal.primary_container,
                    };
                    let text = match self.color {
                        Some(_) => on_color(fill),
                        None => pal.on_primary_container,
                    };
                    (fill, Color32::TRANSPARENT, text)
                }
                ChipStyle::Filled => {
                    let fill = accent;
                    let text = match self.color {
                        Some(_) => on_color(fill),
                        None => pal.on_primary,
                    };
                    (fill, Color32::TRANSPARENT, text)
                }
            }
        };

        // 状态层：普通 / 选中用强调色（主题紫，可见），tonal / filled 用内容色（M3 规范）
        let layer_opacity = if !enabled {
            None
        } else if pressed {
            Some(STATE_PRESSED_OPACITY)
        } else if hovered {
            Some(STATE_HOVER_OPACITY)
        } else {
            None
        };
        let layer_color = if self.selected || matches!(self.style, ChipStyle::Outlined) {
            accent
        } else {
            text_color
        };

        // 悬停时描边转向强调色，强化可交互感
        let border = if enabled && hovered && matches!(self.style, ChipStyle::Outlined) {
            with_alpha(accent, 0.65)
        } else {
            border
        };

        let painter = ui.painter();
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::same(radius), fill);
        }
        if let Some(opacity) = layer_opacity {
            painter.rect_filled(
                rect,
                CornerRadius::same(radius),
                with_alpha(layer_color, opacity),
            );
        }
        painter.rect_stroke(
            rect,
            CornerRadius::same(radius),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            &label,
            font,
            text_color,
        );

        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

/// 便捷函数：普通（outlined）chip。
pub fn chip(ui: &mut Ui, text: &str) -> Response {
    Chip::new(text).show(ui)
}

/// 便捷函数：主题色淡底 chip。
pub fn tonal(ui: &mut Ui, text: &str) -> Response {
    Chip::new(text).style(ChipStyle::Tonal).show(ui)
}

/// 便捷函数：filter chip。
pub fn filter_chip(ui: &mut Ui, text: &str, selected: bool) -> Response {
    Chip::new(text).selected(selected).show(ui)
}
