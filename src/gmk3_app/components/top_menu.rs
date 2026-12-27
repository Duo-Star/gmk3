// src/gmk3_app/components/top_menu.rs
//! 顶栏小菜单：文件 / 编辑 / 设置 / 帮助（macOS 风格的小号文字菜单）。

use eframe::egui::{self, Align2, Color32, FontId, Response, Sense, Ui, pos2, vec2};

use super::colors::{palette, with_alpha};
use crate::gmk3_app::theme::Theme;
use crate::i18n::Text;
use crate::lang::Lang;
use crate::view::LineStyleId;

const MENU_W: f32 = 164.0;
const ITEM_H: f32 = 24.0;
const FONT_SIZE: f32 = 12.5;

/// 菜单动作（由应用层执行）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TopMenuAction {
    New,
    Import,
    Export,
    Examples,
    Undo,
    Redo,
    Github,
    Version,
    SetTheme(Theme),
    SetLineStyle(LineStyleId),
    SetLanguage(Lang),
}

/// 绘制顶栏菜单；返回被点击的动作。
pub fn top_menu(
    ui: &mut Ui,
    lang: Lang,
    theme: Theme,
    can_undo: bool,
    can_redo: bool,
) -> Option<TopMenuAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        trigger(ui, Text::MenuFile.text(lang), &mut action, |ui, action| {
            if row(ui, Text::MenuNew.text(lang)).clicked() {
                *action = Some(TopMenuAction::New);
                close_all(ui);
            }
            if row(ui, Text::MenuImport.text(lang)).clicked() {
                *action = Some(TopMenuAction::Import);
                close_all(ui);
            }
            if row(ui, Text::MenuExport.text(lang)).clicked() {
                *action = Some(TopMenuAction::Export);
                close_all(ui);
            }
            if row(ui, Text::LoadExample.text(lang)).clicked() {
                *action = Some(TopMenuAction::Examples);
                close_all(ui);
            }
        });
        trigger(ui, Text::MenuEdit.text(lang), &mut action, |ui, action| {
            if row_enabled(ui, Text::Undo.text(lang), can_undo).clicked() {
                *action = Some(TopMenuAction::Undo);
                close_all(ui);
            }
            if row_enabled(ui, Text::Redo.text(lang), can_redo).clicked() {
                *action = Some(TopMenuAction::Redo);
                close_all(ui);
            }
        });
        trigger(
            ui,
            Text::MenuSettings.text(lang),
            &mut action,
            |ui, action| {
                for t in Theme::ALL {
                    let label = t.label(lang);
                    if row(ui, label).clicked() {
                        *action = Some(TopMenuAction::SetTheme(t));
                        close_all(ui);
                    }
                }
                ui.separator();
                for style in LineStyleId::ALL {
                    if row(ui, style.name()).clicked() {
                        *action = Some(TopMenuAction::SetLineStyle(style));
                        close_all(ui);
                    }
                }
                ui.separator();
                for l in Lang::ALL {
                    let label = l.label();
                    if row(ui, label).clicked() {
                        *action = Some(TopMenuAction::SetLanguage(l));
                        close_all(ui);
                    }
                }
                let _ = theme;
            },
        );
        trigger(ui, Text::MenuHelp.text(lang), &mut action, |ui, action| {
            if row(ui, Text::MenuGitHub.text(lang)).clicked() {
                *action = Some(TopMenuAction::Github);
                close_all(ui);
            }
            ui.separator();
            if row(ui, Text::MenuVersion.text(lang)).clicked() {
                *action = Some(TopMenuAction::Version);
                close_all(ui);
            }
        });
    });
    action
}

/// 小号文字触发器 + 弹层。
fn trigger(
    ui: &mut Ui,
    label: &str,
    action: &mut Option<TopMenuAction>,
    add: impl FnOnce(&mut Ui, &mut Option<TopMenuAction>),
) {
    let resp = trigger_button(ui, label);
    egui::Popup::menu(&resp).frame(frame(ui)).show(|ui| {
        ui.set_min_width(MENU_W);
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui, action);
    });
}

/// 顶栏文字按钮（无边框，悬停浅状态层）。
fn trigger_button(ui: &mut Ui, label: &str) -> Response {
    let font = FontId::proportional(FONT_SIZE);
    let color = ui.visuals().text_color();
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(14.0, 6.0), Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(5),
                ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.45),
            );
        }
        ui.painter()
            .galley(rect.center() - galley.size() * 0.5, galley, color);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 菜单项。
fn row(ui: &mut Ui, label: &str) -> Response {
    row_enabled(ui, label, true)
}

/// 可禁用菜单项。
fn row_enabled(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    let width = MENU_W;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, ITEM_H), sense);
    if ui.is_rect_visible(rect) {
        if enabled && resp.hovered() {
            ui.painter().rect_filled(
                rect.shrink2(vec2(1.0, 0.0)),
                egui::CornerRadius::same(5),
                ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.45),
            );
        }
        let text_color = if enabled {
            ui.visuals().text_color()
        } else {
            ui.visuals().weak_text_color().gamma_multiply(0.55)
        };
        ui.painter().text(
            pos2(rect.left() + 8.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(FONT_SIZE),
            text_color,
        );
    }
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// 弹层：与整体面板同底、轻阴影。
fn frame(ui: &Ui) -> egui::Frame {
    let pal = palette(ui.visuals().dark_mode);
    egui::Frame::new()
        .fill(ui.visuals().panel_fill)
        .inner_margin(egui::Margin::symmetric(5, 5))
        .corner_radius(egui::CornerRadius::same(9))
        .stroke(egui::Stroke::new(1.0, with_alpha(pal.outline_variant, 0.7)))
        .shadow(egui::epaint::Shadow {
            offset: [0, 4],
            blur: 12,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(96, 96, 96, 45),
        })
}

fn close_all(ui: &Ui) {
    egui::Popup::close_all(ui.ctx());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_renders_headless() {
        let ctx = egui::Context::default();
        let out = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let _ = top_menu(ui, Lang::Zh, Theme::GruvboxNight, true, false);
                let _ = top_menu(ui, Lang::En, Theme::AtomNight, false, true);
            });
        });
        out.drop_without_applying_deltas();
    }
}
