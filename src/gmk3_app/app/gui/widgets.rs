//! app 级复用界面小组件（注释编辑区、标题/副标题/注解字段、图表标签等）。

use super::super::*;

/// 给构造行的非 telescope 区域挂注释菜单。
pub(crate) fn note_context_menu(
    response: &egui::Response,
    head: ObjectId,
    method: &'static str,
    has_above: bool,
    has_inline: bool,
    lang: Lang,
    action: &mut Option<NoteMenuAction>,
) {
    response.context_menu(|ui| {
        if ui
            .add_enabled(!has_above, egui::Button::new(Text::NoteAddAbove.text(lang)))
            .clicked()
        {
            *action = Some(NoteMenuAction::AddAbove(head));
            ui.close();
        }
        if ui
            .add_enabled(
                !has_inline,
                egui::Button::new(Text::NoteAddInline.text(lang)),
            )
            .clicked()
        {
            *action = Some(NoteMenuAction::AddInline(head));
            ui.close();
        }
        ui.separator();
        if ui.button(method).clicked() {
            *action = Some(NoteMenuAction::Wiki(method));
            ui.close();
        }
    });
}

/// 渲染一个注释槽位；正在编辑时改为内联编辑器。
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_note_area(
    ui: &mut egui::Ui,
    surface: NoteSurface,
    target: NoteTarget,
    text: Option<&str>,
    edit: &mut Option<CommentEdit>,
    commit: &mut Option<(NoteTarget, String)>,
    dark: bool,
    lang: Lang,
    empty_hint: Option<&str>,
) {
    if edit
        .as_ref()
        .is_some_and(|e| e.target == target && e.surface == surface)
    {
        let e = edit.as_mut().expect("已确认目标匹配");
        let response = crate::gmk3_app::components::comment::comment_editor(
            ui,
            ("gmk_note_editor", surface, target),
            &mut e.buffer,
            dark,
            e.request_focus,
            Text::NoteInputHint.text(lang),
        );
        e.request_focus = false;
        let esc = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        // egui 的焦点不一定因点击空白自动释放；显式检测“点到了注释框外”。
        let clicked_elsewhere = ui.input(|i| i.pointer.any_click()) && !response.contains_pointer();
        if response.lost_focus() || esc || clicked_elsewhere {
            let text = std::mem::take(&mut e.buffer);
            *commit = Some((target, text));
            *edit = None;
            if esc || clicked_elsewhere {
                response.surrender_focus();
            }
        }
    } else if let Some(text) = text {
        let response = crate::gmk3_app::components::comment::comment_block(ui, text, dark);
        if response.clicked() {
            // 切换编辑目标前先提交旧编辑；同一目标跨 surface 切换时沿用旧缓冲。
            let mut same_target_buffer = None;
            if let Some(old) = edit.take() {
                if old.target == target {
                    same_target_buffer = Some(old.buffer.clone());
                }
                *commit = Some((old.target, old.buffer));
            }
            *edit = Some(CommentEdit {
                surface,
                target,
                buffer: same_target_buffer.unwrap_or_else(|| text.to_owned()),
                request_focus: true,
            });
        }
    } else if let Some(hint) = empty_hint {
        let response = crate::gmk3_app::components::comment::comment_placeholder(ui, hint, dark);
        if response.clicked() {
            let mut same_target_buffer = None;
            if let Some(old) = edit.take() {
                if old.target == target {
                    same_target_buffer = Some(old.buffer.clone());
                }
                *commit = Some((old.target, old.buffer));
            }
            *edit = Some(CommentEdit {
                surface,
                target,
                buffer: same_target_buffer.unwrap_or_default(),
                request_focus: true,
            });
        }
    }
}

/// 横虚线分隔线（对象列表：前注释与对象描述之间）。
pub(crate) fn dashed_separator(ui: &mut egui::Ui) {
    let width = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 3.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let color = ui.visuals().weak_text_color().gamma_multiply(0.50);
    let stroke = Stroke::new(0.8, color);
    let y = rect.center().y;
    let left = rect.left() + 2.0;
    let right = rect.right() - 2.0;
    let mut x = left;
    while x < right {
        let end = (x + 4.0).min(right);
        ui.painter()
            .line_segment([pos2(x, y), pos2(end, y)], stroke);
        x += 7.0;
    }
}

pub(crate) fn page_text_field(
    ui: &mut egui::Ui,
    edit: &mut Option<PageEdit>,
    field: PageField,
    text: &mut String,
    size: f32,
    strong: bool,
    multiline: bool,
    fallback: &str,
    enabled: bool,
) {
    let editing = edit.as_ref().is_some_and(|state| state.field == field);
    if editing {
        let font = egui::FontId::proportional(size);
        let hint = egui::RichText::new(fallback)
            .font(font.clone())
            .size(size);
        let response = if multiline {
            ui.add(
                egui::TextEdit::multiline(text)
                    .desired_width(ui.available_width())
                    .desired_rows(1)
                    .font(font)
                    .frame(egui::Frame::NONE)
                    .hint_text(hint),
            )
        } else {
            ui.add(
                egui::TextEdit::singleline(text)
                    .desired_width(ui.available_width())
                    .font(font)
                    .frame(egui::Frame::NONE)
                    .hint_text(hint),
            )
        };
        if edit.as_ref().is_some_and(|state| state.request_focus) {
            response.request_focus();
            if let Some(state) = edit.as_mut() {
                state.request_focus = false;
            }
        }
        let color = ui.visuals().weak_text_color();
        let y = response.rect.bottom() + 2.0;
        ui.painter().line_segment(
            [
                pos2(response.rect.left(), y),
                pos2(response.rect.right(), y),
            ],
            Stroke::new(1.0, color),
        );
        if response.lost_focus() {
            *edit = None;
        }
    } else {
        let empty = text.trim().is_empty();
        let display = if empty { fallback } else { text.as_str() };
        let mut rich = egui::RichText::new(display).size(size);
        if strong {
            rich = rich.strong();
        }
        if empty {
            rich = rich.weak();
        }
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.add(egui::Label::new(rich).sense(sense).wrap());
        if enabled {
            let response = response.on_hover_cursor(egui::CursorIcon::Text);
            if response.clicked() {
                *edit = Some(PageEdit {
                    field,
                    request_focus: true,
                });
            }
        }
    }
}


/// 全局页占位（居中标题 + 提示）。
pub(crate) fn draw_placeholder_pane(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.centered_and_justified(|ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.label(egui::RichText::new(title).size(20.0).strong());
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(hint)
                    .size(13.0)
                    .color(ui.visuals().weak_text_color()),
            );
        });
    });
}


/// 移动端「页面」sheet 顶部子标签页文案。
pub(crate) fn mobile_page_tab_label(lang: Lang, tab: MobilePageTab) -> &'static str {
    match tab {
        MobilePageTab::Charts => Text::Charts.text(lang),
        MobilePageTab::Overview => Text::Overview.text(lang),
        MobilePageTab::Code => Text::Code.text(lang),
        MobilePageTab::Ai => Text::Ai.text(lang),
    }
}


/// 图表标题行右侧的 `⋯` 按钮：透明无边框、同行高的圆角正方形；
/// 悬停 / 按下才出现 M3 状态层，点击由调用方接 `Popup::menu`。
pub(crate) fn geometry_more_button(ui: &mut egui::Ui, height: f32) -> egui::Response {
    use crate::gmk3_app::components::colors::{
        STATE_HOVER_OPACITY, STATE_PRESSED_OPACITY, palette, with_alpha,
    };

    let (rect, response) = ui.allocate_exact_size(vec2(height, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let pal = palette(ui.visuals().dark_mode);
        let pressed = response.is_pointer_button_down_on();
        if response.hovered() || pressed {
            let opacity = if pressed {
                STATE_PRESSED_OPACITY
            } else {
                STATE_HOVER_OPACITY
            };
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(10),
                with_alpha(pal.on_surface, opacity),
            );
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "⋯",
            egui::FontId::proportional(18.0),
            pal.on_surface_variant,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}


/// 底部图表栏左侧的三个面板显隐切换按钮。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelToggle {
    ActionBar,
    ObjectList,
    Properties,
}

/// 面板显隐二态切换按钮：0 圆角、纯矢量面板图标；显示时强调色淡底并填充对应区域，
/// 隐藏时仅弱化为灰色。
pub(crate) fn panel_toggle(ui: &mut egui::Ui, kind: PanelToggle, visible: bool) -> egui::Response {
    use crate::gmk3_app::components::colors::{
        STATE_HOVER_OPACITY, STATE_PRESSED_OPACITY, palette, with_alpha,
    };

    let (rect, response) = ui.allocate_exact_size(vec2(34.0, 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let pal = palette(ui.visuals().dark_mode);
        let pressed = response.is_pointer_button_down_on();
        let hovered = response.hovered();
        let painter = ui.painter();

        if visible {
            painter.rect_filled(rect, CornerRadius::ZERO, with_alpha(pal.primary, 0.14));
        }
        if hovered || pressed {
            let opacity = if pressed {
                STATE_PRESSED_OPACITY
            } else {
                STATE_HOVER_OPACITY
            };
            painter.rect_filled(
                rect,
                CornerRadius::ZERO,
                with_alpha(pal.on_surface, opacity),
            );
        }

        let (color, fill) = if visible {
            (pal.primary, pal.primary)
        } else {
            let gray = with_alpha(pal.on_surface_variant, 0.55);
            (gray, with_alpha(gray, 0.45))
        };
        let icon = egui::Rect::from_center_size(rect.center(), vec2(18.0, 13.0));
        let stroke = Stroke::new(1.2, color);
        painter.rect_filled(icon, CornerRadius::same(2), Color32::TRANSPARENT);
        painter.rect_stroke(
            icon,
            CornerRadius::same(2),
            stroke,
            egui::StrokeKind::Inside,
        );
        let pane = match kind {
            PanelToggle::ActionBar => egui::Rect::from_min_size(
                icon.min,
                vec2(icon.width(), 4.0),
            ),
            PanelToggle::ObjectList => egui::Rect::from_min_size(
                icon.min,
                vec2(5.5, icon.height()),
            ),
            PanelToggle::Properties => egui::Rect::from_min_max(
                pos2(icon.right() - 5.5, icon.top()),
                icon.max,
            ),
        };
        painter.rect_filled(pane, CornerRadius::same(1), fill);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 底部图表栏 / 全局栏里的标签页（表格页签风格）。
///
/// 选中：顶部主题色条 + 氛围色背景；未选中：透明，悬停时浅色。
pub(crate) fn chart_tab(ui: &mut egui::Ui, label: &str, selected: bool, min_width: f32) -> egui::Response {
    let font = egui::FontId::proportional(12.5);
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), font.clone(), ui.visuals().text_color());
    let width = (galley.size().x + 30.0).max(min_width);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let accent = crate::gmk3_app::components::ACCENT;
        let (bg, color) = if selected {
            (
                accent.gamma_multiply(0.16),
                ui.visuals().strong_text_color(),
            )
        } else if resp.hovered() {
            (
                ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.45),
                ui.visuals().text_color(),
            )
        } else {
            (Color32::TRANSPARENT, ui.visuals().text_color())
        };
        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, CornerRadius::ZERO, bg);
        }
        if selected {
            // 顶部主题色条（表格页签的选中标记）。
            let bar =
                egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + 3.0));
            ui.painter().rect_filled(bar, CornerRadius::ZERO, accent);
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font,
            color,
        );
    }
    resp
}

