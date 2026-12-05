// src/gmk3_app/actions/render.rs
//! 操作栏渲染：桌面 ribbon、手机分组列表、共享待定条。
//!
//! 渲染层只读 [`ActionManager`] / [`Monkey`]；点击后把 `&'static Action`
//! 返回给应用层，由应用层调用 `arm` / `cancel`，避免 UI 与状态机互相持有。

use eframe::egui::{self, Color32, FontId, Rect, RichText, Sense, Stroke, pos2, vec2};

use super::{Action, ActionManager, Awaiting, Cell, LiteralFill, layout};
use crate::gmk3_app::components::drag_value::M3DragValue;
use crate::i18n::{self, Text};
use crate::lang::Lang;
use crate::monkey::Monkey;

/// 桌面大按钮边长。
const BIG: f32 = 64.0;
/// Stack2 横向加宽（1.5× 大按钮），给小按钮更多文字空间。
const STACK_W: f32 = BIG * 1.5;
/// 桌面小按钮高度。
const SMALL_H: f32 = 29.0;
/// 按钮间距。
const GAP: f32 = 4.0;
/// 手机按钮尺寸。
const MOBILE_W: f32 = 84.0;
const MOBILE_H: f32 = 56.0;

/// 桌面 ribbon。返回被点击的操作（由应用层决定 arm 还是 cancel）。
pub fn ribbon(
    ui: &mut egui::Ui,
    mgr: &ActionManager,
    monkey: &Monkey,
    lang: Lang,
) -> Option<&'static Action> {
    let ctx = mgr.selected().and_then(|id| monkey.kind_of(id));
    let layout = layout::for_selected(ctx);
    let present = monkey.kinds_present();
    let busy = mgr.is_busy();
    let armed = mgr.pending_info().map(|info| info.action);
    let mut clicked = None;

    // 只启用横向滚动：滚轮直接横向移动（需求 7）。
    ui.style_mut().always_scroll_the_only_direction = true;
    egui::ScrollArea::horizontal()
        .id_salt("action_ribbon")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if layout.groups.is_empty() {
                ui.label(RichText::new(Text::ActEmpty.text(lang)).weak());
                return;
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 4.0);
                for (i, group) in layout.groups.iter().enumerate() {
                    if i > 0 {
                        // 固定高度竖线：避免在横向布局里撑满整个面板高度。
                        let (rect, _) = ui.allocate_exact_size(vec2(1.0, BIG), Sense::hover());
                        ui.painter().vline(
                            rect.center().x,
                            rect.y_range(),
                            ui.visuals().widgets.noninteractive.bg_stroke,
                        );
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = GAP;
                            for cell in group.cells {
                                match cell {
                                    Cell::Big(action) => {
                                        if button(
                                            ui, mgr, monkey, present, lang, action, BIG, BIG, true,
                                            busy, armed,
                                        ) {
                                            clicked = Some(action);
                                        }
                                    }
                                    Cell::Stack2([a, b]) => {
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = GAP;
                                            if button(
                                                ui, mgr, monkey, present, lang, a, STACK_W,
                                                SMALL_H, false, busy, armed,
                                            ) {
                                                clicked = Some(a);
                                            }
                                            if button(
                                                ui, mgr, monkey, present, lang, b, STACK_W,
                                                SMALL_H, false, busy, armed,
                                            ) {
                                                clicked = Some(b);
                                            }
                                        });
                                    }
                                }
                            }
                        });
                        ui.label(
                            RichText::new(group.title.text(lang))
                                .size(10.0)
                                .color(ui.visuals().weak_text_color()),
                        );
                    });
                }
            });
        });
    clicked
}

/// 手机操作列表：忽略 Big / Stack2，标题下自动换行。
pub fn mobile_actions(
    ui: &mut egui::Ui,
    mgr: &ActionManager,
    monkey: &Monkey,
    lang: Lang,
) -> Option<&'static Action> {
    let ctx = mgr.selected().and_then(|id| monkey.kind_of(id));
    let layout = layout::for_selected(ctx);
    let present = monkey.kinds_present();
    let busy = mgr.is_busy();
    let armed = mgr.pending_info().map(|info| info.action);
    let mut clicked = None;

    if layout.groups.is_empty() {
        ui.label(RichText::new(Text::ActEmpty.text(lang)).weak());
        return None;
    }
    for group in layout.groups {
        ui.add_space(2.0);
        ui.label(RichText::new(group.title.text(lang)).strong().size(13.0));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(GAP, GAP);
            for action in group.actions() {
                if button(
                    ui, mgr, monkey, present, lang, action, MOBILE_W, MOBILE_H, true, busy, armed,
                ) {
                    clicked = Some(action);
                }
            }
        });
        ui.add_space(2.0);
    }
    clicked
}

/// 待定条：显示当前构造、已选参数、等待什么。返回是否点了取消。
///
/// 需要 `&mut` 是为了在同一个卡片里编辑数值字面量（圆心+半径、
/// 六系数圆锥曲线、焦点准线离心率）并点「确定」提交。
pub fn pending_bar(
    ui: &mut egui::Ui,
    mgr: &mut ActionManager,
    monkey: &mut Monkey,
    lang: Lang,
) -> bool {
    let cancel = {
        let Some(info) = mgr.pending_info() else {
            return false;
        };
        let mut cancel = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(
                RichText::new(Text::ActBuilding.text(lang))
                    .strong()
                    .color(crate::gmk3_app::components::ACCENT),
            );
            ui.label(RichText::new(info.action.label(lang)).strong());
            for &id in info.filled {
                ui.label(
                    RichText::new(format!("· {}", monkey.name_of(id)))
                        .small()
                        .color(ui.visuals().weak_text_color()),
                );
            }
            let hint = match info.awaiting {
                Awaiting::Ref(kind) => i18n::act_need(lang, i18n::kind(lang, kind)),
                Awaiting::Point | Awaiting::Literal(LiteralFill::CanvasPoint) => {
                    Text::ActClickCanvas.text(lang).to_owned()
                }
                Awaiting::Literal(LiteralFill::OnLine { .. })
                | Awaiting::Literal(LiteralFill::OnCurve { .. }) => {
                    Text::ActClickCanvas.text(lang).to_owned()
                }
                Awaiting::Literal(LiteralFill::Number { .. }) => {
                    Text::ActInputNumber.text(lang).to_owned()
                }
                Awaiting::Literal(LiteralFill::None) | Awaiting::None => String::new(),
            };
            if !hint.is_empty() {
                ui.label(RichText::new(hint).color(ui.visuals().weak_text_color()));
            }
            if crate::gmk3_app::components::chips::chip(ui, "✕").clicked() {
                cancel = true;
            }
        });
        cancel
    };

    // 数值字面量：一行 DragValue + 「确定」。
    let (numbers_changed, commit) = {
        let Some(numbers) = mgr.numbers_mut() else {
            return cancel;
        };
        let mut commit = false;
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(
                RichText::new(Text::ActValues.text(lang))
                    .small()
                    .color(ui.visuals().weak_text_color()),
            );
            for (_, value) in numbers.iter_mut() {
                changed |= M3DragValue::new(value).speed(0.1).show(ui).changed();
            }
            if crate::gmk3_app::components::chips::chip(ui, Text::Confirm.text(lang)).clicked() {
                commit = true;
            }
        });
        (changed, commit)
    };
    if numbers_changed {
        mgr.write_numbers();
    }
    if commit {
        let _ = mgr.commit_numbers(monkey);
    }
    cancel
}

/// 待定条的浮动卡片样式（桌面画布右上角）。
pub fn pending_frame(ui: &egui::Ui) -> egui::Frame {
    let dark = ui.visuals().dark_mode;
    let pal = crate::gmk3_app::components::colors::palette(dark);
    egui::Frame::new()
        .fill(ui.visuals().panel_fill)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .corner_radius(egui::CornerRadius::same(10))
        .stroke(Stroke::new(
            1.0,
            crate::gmk3_app::components::colors::with_alpha(pal.outline_variant, 0.7),
        ))
        .shadow(egui::epaint::Shadow {
            offset: [0, 4],
            blur: 12,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(96, 96, 96, 40),
        })
}

/// 一个按钮；返回是否被点击。
#[allow(clippy::too_many_arguments)]
fn button(
    ui: &mut egui::Ui,
    mgr: &ActionManager,
    monkey: &Monkey,
    present: crate::monkey::view::KindMask,
    lang: Lang,
    action: &'static Action,
    width: f32,
    height: f32,
    icon_top: bool,
    busy: bool,
    armed: Option<&'static Action>,
) -> bool {
    let is_armed = armed.is_some_and(|a| std::ptr::eq(a, action));
    let available = mgr.action_enabled_with(monkey, present, action);
    let interactive = is_armed || (!busy && available);
    let size = vec2(width, height);
    let sense = if interactive {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let response = response.on_hover_cursor(if interactive {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    });

    let text_color = if !available && !is_armed {
        ui.visuals().weak_text_color()
    } else {
        ui.visuals().text_color()
    };
    let painter = ui.painter().with_clip_rect(rect);
    if is_armed {
        painter.rect_filled(
            rect,
            egui::CornerRadius::same(8),
            crate::gmk3_app::components::ACCENT.gamma_multiply(0.16),
        );
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(8),
            Stroke::new(1.0, crate::gmk3_app::components::ACCENT),
            egui::StrokeKind::Inside,
        );
    } else if interactive && response.hovered() {
        painter.rect_filled(
            rect,
            egui::CornerRadius::same(8),
            ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.5),
        );
    }

    let icon_side = if icon_top { 22.0 } else { 15.0 };
    let (icon_rect, label_rect, font, wrap) = if icon_top {
        (
            Rect::from_center_size(
                pos2(rect.center().x, rect.top() + 6.0 + icon_side * 0.5),
                vec2(icon_side, icon_side),
            ),
            Rect::from_min_max(
                pos2(rect.left() + 2.0, rect.top() + 6.0 + icon_side),
                pos2(rect.right() - 2.0, rect.bottom()),
            ),
            FontId::proportional(10.0),
            size.x - 4.0,
        )
    } else {
        (
            Rect::from_min_size(
                pos2(rect.left() + 7.0, rect.center().y - icon_side * 0.5),
                vec2(icon_side, icon_side),
            ),
            Rect::from_min_max(
                pos2(rect.left() + 7.0 + icon_side + 5.0, rect.top()),
                pos2(rect.right() - 2.0, rect.bottom()),
            ),
            FontId::proportional(9.5),
            size.x - icon_side - 14.0,
        )
    };

    super::icon::draw(
        &painter,
        icon_rect,
        action.icon,
        text_color,
        if icon_top { 1.5 } else { 1.25 },
    );

    let galley = painter.layout(action.label(lang).to_owned(), font, text_color, wrap);
    let label_pos = if icon_top {
        pos2(
            rect.center().x - galley.size().x * 0.5,
            label_rect.top() + 1.0,
        )
    } else {
        pos2(label_rect.left(), rect.center().y - galley.size().y * 0.5)
    };
    painter.galley(label_pos, galley, text_color);

    let response = if !available && !is_armed {
        let hint = format!("{} · {}", action.label(lang), action.method_name());
        response.on_hover_text(hint)
    } else if response.hovered() {
        response.on_hover_text(action.label(lang))
    } else {
        response
    };
    response.clicked() && interactive
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey::Arg;
    use crate::monkey::method::method_by_name;

    fn add_dot(m: &mut Monkey, x: f64, y: f64) -> crate::monkey::ObjectId {
        m.add(
            method_by_name("d_xy_f_f").unwrap(),
            vec![Arg::Lit(x), Arg::Lit(y)],
        )[0]
    }

    #[test]
    fn ribbon_and_pending_bar_render_headless() {
        let mut m = Monkey::new();
        let a = add_dot(&mut m, 0.0, 0.0);
        let b = add_dot(&mut m, 2.0, 0.0);
        let mut mgr = ActionManager::new();

        // 画布布局 + 点布局，中英各渲染一遍。
        for lang in Lang::ALL {
            mgr.reset();
            let ctx = egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                let panel = egui::Panel::top("act_test").show(ui, |ui| {
                    let _ = ribbon(ui, &mgr, &m, lang);
                });
                assert!(
                    panel.response.rect.height() < 160.0,
                    "ribbon 面板高度异常：{}",
                    panel.response.rect.height()
                );
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = mobile_actions(ui, &mgr, &m, lang);
                    mgr.select(a);
                    let _ = mobile_actions(ui, &mgr, &m, lang);
                });
            });
            out.drop_without_applying_deltas();
        }

        // 待定条：三点圆，先选一个点，仍等待两个点。
        mgr.reset();
        let circle = layout::for_selected(None)
            .groups
            .iter()
            .flat_map(|g| g.actions())
            .find(|a| a.method_name() == "c_circle_3d_d_d_d")
            .expect("画布布局应有三点圆");
        assert_eq!(
            mgr.arm(&mut m, circle),
            crate::gmk3_app::actions::Outcome::Armed
        );
        assert_eq!(
            mgr.pick_object(&mut m, a),
            crate::gmk3_app::actions::Outcome::Filled
        );
        let _ = b;

        for lang in Lang::ALL {
            let ctx = egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let cancel = pending_bar(ui, &mut mgr, &mut m, lang);
                    assert!(!cancel);
                });
            });
            out.drop_without_applying_deltas();
        }

        // 数值待定条（圆心+半径）：覆盖 DragValue 渲染路径。
        mgr.cancel(&mut m);
        mgr.select(a);
        let radius = layout::for_selected(Some(crate::monkey::GeoKind::Dot))
            .groups
            .iter()
            .flat_map(|g| g.actions())
            .find(|a| a.method_name() == "c_circle_cr_d_f")
            .expect("点布局应有圆心+半径");
        assert_eq!(
            mgr.arm(&mut m, radius),
            crate::gmk3_app::actions::Outcome::Armed
        );
        for lang in Lang::ALL {
            let ctx = egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let cancel = pending_bar(ui, &mut mgr, &mut m, lang);
                    assert!(!cancel);
                });
            });
            out.drop_without_applying_deltas();
        }
    }
}
