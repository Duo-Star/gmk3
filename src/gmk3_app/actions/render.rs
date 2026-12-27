// src/gmk3_app/actions/render.rs
//! 操作栏渲染：桌面 ribbon、手机分组列表。
//!
//! 渲染层只读 [`ActionManager`] / [`Monkey`]；点击后把 `&'static Action`
//! 返回给应用层，由应用层调用 `arm` / `cancel`，避免 UI 与状态机互相持有。

use eframe::egui::{self, FontId, Rect, RichText, Sense, pos2, vec2};

use super::{Action, ActionManager, ActionTab, Group, layout};
use crate::i18n::Text;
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
/// 桌面操作栏内容区固定高度（顶部 4px 边距 + ribbon 自然高度 80）。
pub const RIBBON_H: f32 = 84.0;
/// ribbon 顶部留白。
const RIBBON_TOP_PAD: f32 = 4.0;
/// 分类列单个标签高度按固定 3 个分类计算，不随实际分类数量拉伸
/// （画布上下文只有 2 个分类时仍保持相同单项高度）。
const CAT_SLOT_COUNT: f32 = 3.0;
/// 桌面操作栏左侧分类列固定宽度；分类标签铺满整列（无圆角、无间隙）。
pub const CAT_W: f32 = 60.0;
/// 手机按钮尺寸。
const MOBILE_W: f32 = 84.0;
const MOBILE_H: f32 = 64.0;
/// 图标在上时，标签底边到按钮底边的留白。
const LABEL_BOTTOM_PAD: f32 = 5.0;
/// 不可用按钮的虚色透明度。
const DISABLED_TEXT_ALPHA: f32 = 0.55;

/// 桌面操作栏最左侧的分类选择列。
///
/// 标签上下左右紧贴整个分类区域：等分固定高度、占满宽度、直角无间隙、不带指示条；
/// 选中用半透明主题色底，未选中淡化文字，悬停浅底。busy 时禁用切换。
pub fn category_tabs(
    ui: &mut egui::Ui,
    tabs: &'static [ActionTab],
    active: ActionTab,
    lang: Lang,
    busy: bool,
    height: f32,
) -> Option<ActionTab> {
    if tabs.is_empty() {
        return None;
    }
    let tab_h = height / CAT_SLOT_COUNT;
    let mut picked = None;
    let pal = crate::gmk3_app::components::colors::palette(ui.visuals().dark_mode);
    let accent = pal.primary;
    let active_text =
        crate::gmk3_app::components::colors::mix(accent, pal.on_primary_container, 0.45);
    let font = FontId::proportional(12.5);
    ui.allocate_ui_with_layout(
        vec2(CAT_W, height),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for tab in tabs {
                let selected = *tab == active;
                let sense = if busy { Sense::hover() } else { Sense::click() };
                let (rect, resp) = ui.allocate_exact_size(vec2(CAT_W, tab_h), sense);
                let resp = if busy {
                    resp
                } else {
                    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
                };
                if ui.is_rect_visible(rect) {
                    let painter = ui.painter();
                    if selected {
                        painter.rect_filled(
                            rect,
                            egui::CornerRadius::ZERO,
                            crate::gmk3_app::components::colors::with_alpha(accent, 0.18),
                        );
                    } else if !busy && resp.hovered() {
                        painter.rect_filled(
                            rect,
                            egui::CornerRadius::ZERO,
                            ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.45),
                        );
                    }
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        tab.label(lang),
                        font.clone(),
                        if selected {
                            active_text
                        } else {
                            ui.visuals().weak_text_color()
                        },
                    );
                }
                if !busy && resp.clicked() && !selected {
                    picked = Some(*tab);
                }
            }
        },
    );
    picked
}

/// 分类选择列与操作按钮区之间的竖分割线：贯穿操作栏内容全高（上下触边）。
pub fn category_divider(ui: &mut egui::Ui, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, height), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().vline(
            rect.center().x,
            rect.y_range(),
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
    }
}

/// 桌面 ribbon。返回被点击的操作（由应用层决定 arm 还是 cancel）。
pub fn ribbon(
    ui: &mut egui::Ui,
    mgr: &ActionManager,
    monkey: &Monkey,
    lang: Lang,
    tab: ActionTab,
) -> Option<&'static Action> {
    let ctx = mgr.selected().and_then(|id| monkey.kind_of(id));
    let layout = layout::for_selected(ctx);
    let present = crate::scene::query::kinds_present(monkey);
    let busy = mgr.is_busy();
    let armed = mgr.armed_action();
    let mut clicked = None;

    ui.add_space(RIBBON_TOP_PAD);
    // 只启用横向滚动：滚轮直接横向移动（需求 7）。
    ui.style_mut().always_scroll_the_only_direction = true;
    egui::ScrollArea::horizontal()
        .id_salt("action_ribbon")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if tab == ActionTab::Predicates {
                let predicates = layout::predicate_actions(ctx);
                if predicates.is_empty() {
                    ui.label(RichText::new(Text::ActEmpty.text(lang)).weak());
                    return;
                }
                let big_count = layout::predicate_big_count(ctx).min(predicates.len());
                let (big_predicates, small_predicates) = predicates.split_at(big_count);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                        for action in big_predicates {
                            if button(
                                ui, mgr, monkey, present, lang, action, BIG, BIG, true, busy, armed,
                            ) {
                                clicked = Some(action);
                            }
                        }
                        if !big_predicates.is_empty() && !small_predicates.is_empty() {
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(1.0, BIG), Sense::hover());
                            ui.painter().vline(
                                rect.center().x,
                                rect.y_range(),
                                ui.visuals().widgets.noninteractive.bg_stroke,
                            );
                        }
                        for pair in small_predicates.chunks(2) {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = GAP;
                                for action in pair {
                                    if button(
                                        ui, mgr, monkey, present, lang, action, STACK_W, SMALL_H,
                                        false, busy, armed,
                                    ) {
                                        clicked = Some(action);
                                    }
                                }
                            });
                        }
                    });
                    ui.label(
                        RichText::new(ActionTab::Predicates.label(lang))
                            .size(10.0)
                            .color(ui.visuals().weak_text_color()),
                    );
                });
                return;
            }

            let groups: Vec<&'static Group> = layout
                .groups
                .iter()
                .filter(|g| {
                    g.actions()
                        .any(|a| layout::action_tab(ctx, a) == tab)
                })
                .collect();
            if groups.is_empty() {
                ui.label(RichText::new(Text::ActEmpty.text(lang)).weak());
                return;
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 4.0);
                for (i, group) in groups.iter().enumerate() {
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
                                let matching: Vec<&'static Action> = cell
                                    .actions()
                                    .iter()
                                    .filter(|a| layout::action_tab(ctx, a) == tab)
                                    .collect();
                                match matching.as_slice() {
                                    [] => {}
                                    [action] => {
                                        if button(
                                            ui, mgr, monkey, present, lang, action, BIG, BIG, true,
                                            busy, armed,
                                        ) {
                                            clicked = Some(*action);
                                        }
                                    }
                                    [a, b, ..] => {
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = GAP;
                                            if button(
                                                ui, mgr, monkey, present, lang, a, STACK_W,
                                                SMALL_H, false, busy, armed,
                                            ) {
                                                clicked = Some(*a);
                                            }
                                            if button(
                                                ui, mgr, monkey, present, lang, b, STACK_W,
                                                SMALL_H, false, busy, armed,
                                            ) {
                                                clicked = Some(*b);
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
    tab: ActionTab,
) -> Option<&'static Action> {
    let ctx = mgr.selected().and_then(|id| monkey.kind_of(id));
    let layout = layout::for_selected(ctx);
    let present = crate::scene::query::kinds_present(monkey);
    let busy = mgr.is_busy();
    let armed = mgr.armed_action();
    let mut clicked = None;

    if tab == ActionTab::Predicates {
        let predicates = layout::predicate_actions(ctx);
        if predicates.is_empty() {
            ui.label(RichText::new(Text::ActEmpty.text(lang)).weak());
            return None;
        }
        ui.add_space(2.0);
        ui.label(
            RichText::new(ActionTab::Predicates.label(lang))
                .strong()
                .size(13.0),
        );
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(GAP, GAP);
            for action in predicates {
                if button(
                    ui, mgr, monkey, present, lang, action, MOBILE_W, MOBILE_H, true, busy, armed,
                ) {
                    clicked = Some(action);
                }
            }
        });
        ui.add_space(2.0);
        return clicked;
    }

    let mut any = false;
    for group in layout.groups {
        let actions: Vec<&'static Action> = group
            .actions()
            .filter(|a| layout::action_tab(ctx, a) == tab)
            .collect();
        if actions.is_empty() {
            continue;
        }
        // 组与组之间留出明显上下空隙。
        ui.add_space(if any { 14.0 } else { 4.0 });
        any = true;
        ui.label(RichText::new(group.title.text(lang)).strong().size(13.0));
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(GAP, GAP);
            for action in actions {
                if button(
                    ui, mgr, monkey, present, lang, action, MOBILE_W, MOBILE_H, true, busy, armed,
                ) {
                    clicked = Some(action);
                }
            }
        });
    }
    if any {
        ui.add_space(4.0);
    }
    if !any {
        ui.label(RichText::new(Text::ActEmpty.text(lang)).weak());
    }
    clicked
}

/// 待定条（实现见 [`super::pending`]）。
pub use super::pending::{bar as pending_bar, frame as pending_frame, MOBILE_HEIGHT as MOBILE_HEADER_HEIGHT};

/// armed（构造中选中）按钮配色：主色实心底 + 反色（on-primary）图标与文字。
fn armed_colors(dark: bool) -> (egui::Color32, egui::Color32) {
    let pal = crate::gmk3_app::components::colors::palette(dark);
    (pal.primary, pal.on_primary)
}

/// 一个按钮；返回是否被点击。
#[allow(clippy::too_many_arguments)]
fn button(
    ui: &mut egui::Ui,
    mgr: &ActionManager,
    monkey: &Monkey,
    present: crate::scene::state::KindMask,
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

    let (armed_bg, armed_fg) = armed_colors(ui.visuals().dark_mode);
    let text_color = if is_armed {
        armed_fg
    } else if !available {
        crate::gmk3_app::components::colors::with_alpha(
            ui.visuals().weak_text_color(),
            DISABLED_TEXT_ALPHA,
        )
    } else {
        ui.visuals().text_color()
    };
    let painter = ui.painter().with_clip_rect(rect);
    if is_armed {
        painter.rect_filled(rect, egui::CornerRadius::same(8), armed_bg);
        if response.hovered() {
            painter.rect_filled(
                rect,
                egui::CornerRadius::same(8),
                crate::gmk3_app::components::colors::with_alpha(
                    armed_fg,
                    crate::gmk3_app::components::colors::STATE_HOVER_OPACITY,
                ),
            );
        }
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
                pos2(rect.center().x, rect.top() + 8.0 + icon_side * 0.5),
                vec2(icon_side, icon_side),
            ),
            Rect::from_min_max(
                pos2(rect.left() + 2.0, rect.top() + 8.0 + icon_side),
                pos2(rect.right() - 2.0, rect.bottom() - LABEL_BOTTOM_PAD),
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
            label_rect.bottom() - galley.size().y,
        )
    } else {
        pos2(label_rect.left(), rect.center().y - galley.size().y * 0.5)
    };
    painter.galley(label_pos, galley, text_color);

    // 所有操作按钮的 tooltip：第一行别名，第二行原始指令名。
    let response = if response.hovered() {
        response.on_hover_text(format!(
            "{}\n{}",
            action.label(lang),
            action.method_name()
        ))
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

        // 画布布局 + 点布局，全部 tab 中英各渲染一遍。
        for lang in Lang::ALL {
            mgr.reset();
            let ctx = egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                let canvas_tab = layout::tabs_for(None)[0];
                let panel = egui::Panel::top("act_test").show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let tabs = layout::tabs_for(None);
                        let _ = category_tabs(ui, tabs, canvas_tab, lang, false, RIBBON_H);
                        category_divider(ui, RIBBON_H);
                        ui.add_space(8.0);
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width(), RIBBON_H),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                let _ = ribbon(ui, &mgr, &m, lang, canvas_tab);
                            },
                        );
                    });
                });
                assert!(
                    panel.response.rect.height() < 160.0,
                    "ribbon 面板高度异常：{}",
                    panel.response.rect.height()
                );
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = mobile_actions(ui, &mgr, &m, lang, canvas_tab);
                    mgr.select(a);
                    for tab in layout::tabs_for(Some(crate::monkey::GeoKind::Dot)) {
                        let _ = ribbon(ui, &mgr, &m, lang, *tab);
                        let _ = mobile_actions(ui, &mgr, &m, lang, *tab);
                    }
                    for tab in layout::tabs_for(None) {
                        let _ = ribbon(ui, &mgr, &m, lang, *tab);
                        let _ = mobile_actions(ui, &mgr, &m, lang, *tab);
                    }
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
                    let resp = pending_bar(ui, &mut mgr, &mut m, lang, true, None);
                    assert!(!resp.cancel);
                });
            });
            out.drop_without_applying_deltas();
        }

        // 数值待定条（圆心+半径）：覆盖 DragValue 渲染路径。
        mgr.cancel(&mut m);
        mgr.select_none();
        let radius = layout::for_selected(None)
            .groups
            .iter()
            .flat_map(|g| g.actions())
            .find(|a| a.method_name() == "c_circle_cr_d_f")
            .expect("画布布局应有圆心+半径");
        assert_eq!(
            mgr.arm(&mut m, radius),
            crate::gmk3_app::actions::Outcome::Armed
        );
        assert_eq!(
            mgr.pick_object(&mut m, a),
            crate::gmk3_app::actions::Outcome::Filled
        );
        for lang in Lang::ALL {
            let ctx = egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let resp = pending_bar(ui, &mut mgr, &mut m, lang, true, None);
                    assert!(!resp.cancel);
                });
            });
            out.drop_without_applying_deltas();
        }
    }

    #[test]
    fn armed_button_uses_primary_background_and_inverse_foreground() {
        for dark in [false, true] {
            let pal = crate::gmk3_app::components::colors::palette(dark);
            let (bg, fg) = armed_colors(dark);
            assert_eq!(bg, pal.primary);
            assert_eq!(fg, pal.on_primary);
            assert_ne!(bg, fg);
        }
        assert_ne!(armed_colors(false), armed_colors(true), "亮暗主题应使用各自主色");
    }
}
