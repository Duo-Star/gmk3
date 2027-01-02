// src/gmk3_app/actions/pending.rs
//! 构造待定条：对象列表风格的“未完成行”。
//!
//! 桌面端为浮动卡片：第一行是输出名字（可编辑）+ 方法名（下划线，可点击打开官网维基）；
//! 第二行是「方法别名 : 参数槽」；底部是构造（桌面端用 Esc 取消）。
//! 竖屏端为固定高度单行：输出名字后紧接「方法别名 : 参数槽」（参数槽单行横向滚动），
//! 方法名链接 / 构造 / 取消右对齐。
//! 参数槽复用对象列表的 telescope 与实数 chip；自由点等着点槽实时显示画布坐标。

use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Layout, Response, RichText, Sense, Stroke, pos2,
    vec2,
};

use super::point::{PointPreview, PointPreviewKind};
use super::{ActionManager, PendingInfo, SlotInput};
use crate::gmk3_app::components::ACCENT;
use crate::gmk3_app::components::chips::{Chip, ChipStyle};
use crate::gmk3_app::components::colors::{palette, with_alpha};
use crate::gmk3_app::components::value_field::{self, ValueField};
use crate::gmk3_app::telescope::{self, TELESCOPE_HEIGHT, text_width};
use crate::i18n::Text;
use crate::lang::Lang;
use crate::monkey::theme::Palette;
use crate::monkey::{GeoKind, Monkey, NameError, ObjectId};

/// 桌面端最大宽度；换行后仍然紧凑。
const MAX_WIDTH: f32 = 440.0;
/// 方法名链接指向的官网维基。
const WIKI_BASE: &str = "https://geomky.cloud/wiki/";
/// 竖屏端待定区与分类下拉共用的固定单行头槽高度（容纳 28/30/32 高控件）。
pub const MOBILE_HEIGHT: f32 = 32.0;

/// 待定条本帧的交互结果。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PendingResponse {
    /// 点击了取消（仅移动端显示取消按钮）。
    pub cancel: bool,
    /// 点击了构造。
    pub commit: bool,
    /// 点击了参数槽回退（需要移除自动创建点）。
    pub rewind: Option<u8>,
    /// 点击了方法名链接：需要打开官网对应维基页。
    pub wiki_method: Option<&'static str>,
}

/// 待定条的浮动卡片样式（桌面画布右上角）。
pub fn frame(ui: &egui::Ui) -> egui::Frame {
    let dark = ui.visuals().dark_mode;
    let pal = palette(dark);
    egui::Frame::new()
        .fill(ui.visuals().panel_fill)
        .inner_margin(egui::Margin::symmetric(12, 9))
        .corner_radius(egui::CornerRadius::same(8))
        .stroke(Stroke::new(1.0, with_alpha(pal.outline_variant, 0.8)))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: 16,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, if dark { 80 } else { 28 }),
        })
}

/// 渲染待定条。`show_cancel` 为 false 时（桌面端）不显示取消按钮，
/// 取消通过 Esc 完成；为 true 时使用竖屏固定高度单行布局（参数单行横向滚动）。
pub fn bar(
    ui: &mut egui::Ui,
    mgr: &mut ActionManager,
    monkey: &Monkey,
    lang: Lang,
    show_cancel: bool,
    live_point: Option<PointPreview>,
) -> PendingResponse {
    let Some(info) = mgr.pending_info(monkey) else {
        return PendingResponse::default();
    };
    let dark = ui.visuals().dark_mode;
    if !show_cancel {
        ui.set_max_width(ui.available_width().min(MAX_WIDTH));
    }

    let name_error = info.outputs.iter().find_map(|output| output.error);
    // 方法模式右上角固定显示可点击方法名；点工具无方法名，右上角留空。
    let link_method = info.method.map(|m| m.def().name);
    // 点工具行首标签跟随实时预览：自由点为「点」，吸附线/曲线为「直线上点 / 曲线上点」。
    let action_label = match (info.method.is_none(), live_point.map(|p| p.kind)) {
        (true, Some(PointPreviewKind::OnLine)) => Text::ActOnLine.text(lang),
        (true, Some(PointPreviewKind::OnConic)) => Text::ActOnConic.text(lang),
        _ => info.action.label(lang),
    };

    let mut rewind: Option<u8> = None;
    let mut numbers_changed = false;
    let mut cancel = false;
    let mut commit = false;
    let mut wiki_method = None;

    if show_cancel {
        // 竖屏固定高度单行头槽：名称 + 「方法别名 : 参数槽」左对齐，
        // 方法名 / 构造 / 取消右对齐；多个参数不换行，在剩余宽度内横向滚动。
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, MOBILE_HEIGHT), Sense::hover());

        // 先按右侧控件实际宽度预留空间，避免名称 / 参数槽被右侧控件遮挡。
        let right_w = mobile_pending_right_width(ui, &info, link_method, lang);
        let left_right =
            (rect.right() - right_w - if right_w > 0.0 { 8.0 } else { 0.0 }).max(rect.left());
        let right_rect = egui::Rect::from_min_max(pos2(left_right, rect.top()), rect.max);
        let mut right_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("mobile_pending_right")
                .max_rect(right_rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        right_ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        pending_right_controls(
            &mut right_ui,
            &info,
            link_method,
            lang,
            true,
            true,
            &mut cancel,
            &mut commit,
            &mut wiki_method,
        );

        let left_rect = egui::Rect::from_min_max(rect.min, pos2(left_right, rect.bottom()));
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("mobile_pending_row")
                .max_rect(left_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        row.set_clip_rect(left_rect.intersect(ui.clip_rect()));
        row.spacing_mut().item_spacing.x = 6.0;
        pending_name_edits(&mut row, &info, mgr, lang, dark);
        row.label(RichText::new(action_label).strong());
        row.label(":");
        let avail = row.available_width().max(0.0);
        egui::ScrollArea::horizontal()
            .id_salt("mobile_pending_slots")
            .max_width(avail)
            .max_height(TELESCOPE_HEIGHT)
            .auto_shrink([false, true])
            .show(&mut row, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                    pending_slots(
                        ui,
                        &info,
                        mgr,
                        monkey,
                        lang,
                        dark,
                        live_point,
                        &mut rewind,
                        &mut numbers_changed,
                    );
                });
            });
    } else {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;

            // ---- 第一行：输出名字 + 方法名链接 ----
            ui.horizontal(|ui| {
                pending_top_row(
                    ui,
                    &info,
                    mgr,
                    link_method,
                    lang,
                    dark,
                    false,
                    false,
                    &mut cancel,
                    &mut commit,
                    &mut wiki_method,
                );
            });

            // ---- 第二行：方法别名 : 参数槽 ----
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                ui.label(RichText::new(action_label).strong());
                ui.label(":");
                pending_slots(
                    ui,
                    &info,
                    mgr,
                    monkey,
                    lang,
                    dark,
                    live_point,
                    &mut rewind,
                    &mut numbers_changed,
                );
            });

            // ---- 第三行：构造 ----
            if info.all_ready {
                ui.horizontal(|ui| {
                    let enabled = name_error.is_none();
                    if Chip::new(Text::ActBuild.text(lang))
                        .style(ChipStyle::Filled)
                        .enabled(enabled)
                        .show(ui)
                        .clicked()
                    {
                        commit = true;
                    }
                });
            }
        });
    }

    if numbers_changed {
        mgr.write_numbers();
    }
    PendingResponse {
        cancel,
        commit,
        rewind,
        wiki_method,
    }
}

/// 第一行：输出名字 + 右侧（竖屏构造 / 方法名链接 / 取消；桌面仅方法名链接）。
#[allow(clippy::too_many_arguments)]
fn pending_top_row(
    ui: &mut egui::Ui,
    info: &PendingInfo,
    mgr: &mut ActionManager,
    link_method: Option<&'static str>,
    lang: Lang,
    dark: bool,
    show_cancel: bool,
    show_build: bool,
    cancel: &mut bool,
    commit: &mut bool,
    wiki_method: &mut Option<&'static str>,
) {
    ui.spacing_mut().item_spacing.x = 6.0;
    pending_name_edits(ui, info, mgr, lang, dark);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        pending_right_controls(
            ui,
            info,
            link_method,
            lang,
            show_cancel,
            show_build,
            cancel,
            commit,
            wiki_method,
        );
    });
}

fn pending_name_edits(
    ui: &mut egui::Ui,
    info: &PendingInfo,
    mgr: &mut ActionManager,
    lang: Lang,
    dark: bool,
) {
    for (index, output) in info.outputs.iter().enumerate() {
        let mut text = output.name.clone();
        let response = name_edit(ui, index, &mut text, output.error, lang, dark);
        if response.changed() {
            mgr.set_name(index, text);
        }
    }
}

/// 右侧操作区：方法名链接 / 构造 / 取消（右对齐，按从右到左顺序绘制）。
#[allow(clippy::too_many_arguments)]
fn pending_right_controls(
    ui: &mut egui::Ui,
    info: &PendingInfo,
    link_method: Option<&'static str>,
    lang: Lang,
    show_cancel: bool,
    show_build: bool,
    cancel: &mut bool,
    commit: &mut bool,
    wiki_method: &mut Option<&'static str>,
) {
    ui.spacing_mut().item_spacing.x = 8.0;
    // 竖屏端取消按钮与方法名同样式，位于方法名右侧。
    if show_cancel {
        let weak = ui.visuals().weak_text_color();
        let cancel_link = ui
            .add(
                egui::Label::new(
                    RichText::new(Text::Cancel.text(lang))
                        .font(FontId::monospace(10.5))
                        .color(weak)
                        .underline(),
                )
                .sense(Sense::click()),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if cancel_link.clicked() {
            *cancel = true;
        }
    }
    if let Some(method) = link_method {
        let weak = ui.visuals().weak_text_color();
        let link = ui
            .add(
                egui::Label::new(
                    RichText::new(method)
                        .font(FontId::monospace(10.5))
                        .color(weak)
                        .underline(),
                )
                .sense(Sense::click()),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!("{WIKI_BASE}{method}/"));
        if link.clicked() {
            *wiki_method = Some(method);
        }
    }
    // 竖屏端「构造」与右侧操作同排，保持待定区固定高度。
    if show_build && info.all_ready {
        let enabled = info.outputs.iter().all(|output| output.error.is_none());
        if Chip::new(Text::ActBuild.text(lang))
            .style(ChipStyle::Filled)
            .enabled(enabled)
            .show(ui)
            .clicked()
        {
            *commit = true;
        }
    }
}

/// 竖屏右侧控件占用宽度，用于在单行布局中为左侧名称 / 参数槽预留空间。
fn mobile_pending_right_width(
    ui: &egui::Ui,
    info: &PendingInfo,
    link_method: Option<&'static str>,
    lang: Lang,
) -> f32 {
    let link_width = |text: &str| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), FontId::monospace(10.5), Color32::WHITE)
            .size()
            .x
    };
    let mut width = 0.0;
    let mut count = 0;
    width += link_width(Text::Cancel.text(lang));
    count += 1;
    if let Some(method) = link_method {
        width += link_width(method);
        count += 1;
    }
    if info.all_ready {
        let build = Text::ActBuild.text(lang);
        let text_w = ui
            .painter()
            .layout_no_wrap(build.to_owned(), FontId::proportional(14.0), Color32::WHITE)
            .size()
            .x;
        width += text_w + 2.0 * 16.0;
        count += 1;
    }
    if count > 1 {
        width += 8.0 * (count - 1) as f32;
    }
    width
}

/// 第二行参数槽内容。
#[allow(clippy::too_many_arguments)]
fn pending_slots(
    ui: &mut egui::Ui,
    info: &PendingInfo,
    mgr: &mut ActionManager,
    monkey: &Monkey,
    lang: Lang,
    dark: bool,
    live_point: Option<PointPreview>,
    rewind: &mut Option<u8>,
    numbers_changed: &mut bool,
) {
    for slot in &info.slots {
        slot_ui(
            ui,
            mgr,
            monkey,
            slot,
            lang,
            dark,
            live_point,
            rewind,
            numbers_changed,
        );
    }
}

/// 一个参数槽。
fn slot_ui(
    ui: &mut egui::Ui,
    mgr: &mut ActionManager,
    monkey: &Monkey,
    slot: &super::SlotInfo,
    lang: Lang,
    dark: bool,
    live_point: Option<PointPreview>,
    rewind: &mut Option<u8>,
    numbers_changed: &mut bool,
) {
    if matches!(
        slot.input,
        SlotInput::Number | SlotInput::OnLine | SlotInput::OnCurve
    ) && scalar_ref_slot(ui, mgr, monkey, slot, dark, lang)
    {
        return;
    }
    match slot.input {
        SlotInput::Object(kind) => match slot.arg {
            Some(crate::monkey::Arg::Id(id)) => {
                let spec = telescope_spec(monkey, id, dark, lang);
                let response = telescope::telescope(ui, &spec);
                let response = if slot.bound {
                    response.on_hover_text(Text::ActBoundAnchor.text(lang))
                } else {
                    response.on_hover_text(Text::ActRewindHint.text(lang))
                };
                if response.clicked() && !slot.bound {
                    *rewind = slot.index;
                }
            }
            _ => {
                telescope::kind_placeholder(ui, kind, dark, lang, slot.current);
            }
        },
        SlotInput::Number => {
            if let Some(index) = slot.index {
                if matches!(slot.arg, Some(crate::monkey::Arg::Time)) {
                    let response = value_field::time_chip(ui, dark, lang, true);
                    response.context_menu(|ui| {
                        if ui.button(Text::ActUseNumber.text(lang)).clicked() {
                            mgr.clear_slot_time(index);
                            ui.close();
                        }
                    });
                } else {
                    let mut set_time = false;
                    match mgr.number_mut(index) {
                        Some(value) => {
                            let response = ValueField::new(value).dark(dark).lang(lang).show(ui);
                            *numbers_changed |= response.changed();
                            response.context_menu(|ui| {
                                if ui.button(Text::ActUseTime.text(lang)).clicked() {
                                    set_time = true;
                                    ui.close();
                                }
                            });
                        }
                        None => {
                            empty_slot(ui, Text::ActInputNumber.text(lang), slot.current, dark);
                        }
                    }
                    if set_time {
                        mgr.set_slot_time(index);
                    }
                }
            }
        }
        SlotInput::OnLine => {
            if let Some(index) = slot.index {
                match slot.arg {
                    Some(crate::monkey::Arg::Lit(value)) => {
                        let response = value_field::literal_display(ui, value, dark, lang);
                        let mut set_time = false;
                        response.context_menu(|ui| {
                            if ui.button(Text::ActUseTime.text(lang)).clicked() {
                                set_time = true;
                                ui.close();
                            }
                        });
                        if set_time {
                            mgr.set_slot_time(index);
                        }
                    }
                    Some(crate::monkey::Arg::Time) => {
                        let response = value_field::time_chip(ui, dark, lang, true);
                        response.context_menu(|ui| {
                            if ui.button(Text::ActPickOnLine.text(lang)).clicked() {
                                mgr.clear_slot_time(index);
                                ui.close();
                            }
                        });
                    }
                    _ => {
                        empty_slot(ui, Text::ActPickOnLine.text(lang), slot.current, dark);
                    }
                }
            }
        }
        SlotInput::OnCurve => {
            if let Some(index) = slot.index {
                match slot.arg {
                    Some(crate::monkey::Arg::Lit(value)) => {
                        let response = value_field::literal_display(ui, value, dark, lang);
                        let mut set_time = false;
                        response.context_menu(|ui| {
                            if ui.button(Text::ActUseTime.text(lang)).clicked() {
                                set_time = true;
                                ui.close();
                            }
                        });
                        if set_time {
                            mgr.set_slot_time(index);
                        }
                    }
                    Some(crate::monkey::Arg::Time) => {
                        let response = value_field::time_chip(ui, dark, lang, true);
                        response.context_menu(|ui| {
                            if ui.button(Text::ActPickOnCurve.text(lang)).clicked() {
                                mgr.clear_slot_time(index);
                                ui.close();
                            }
                        });
                    }
                    _ => {
                        empty_slot(ui, Text::ActPickOnCurve.text(lang), slot.current, dark);
                    }
                }
            }
        }
        SlotInput::CanvasPoint => match live_point {
            Some(preview) => {
                if let Some(cp) = preview.complex {
                    // 复仿射视图自由点：按 d_cxyz_f_f_f_f_f_f 的六个实分量显示。
                    for i in 0..6 {
                        if cp.known[i] {
                            value_field::literal_display(ui, cp.values[i], dark, lang);
                        } else {
                            empty_slot(ui, "—", slot.current, dark);
                        }
                    }
                } else {
                    match preview.kind {
                        PointPreviewKind::Free
                        | PointPreviewKind::FreeGrid
                        | PointPreviewKind::FreeHorizon => {
                            let [x, y, z] = preview.dot.to_3f64();
                            if [x, y, z].iter().all(|v| v.is_finite()) {
                                // 与 d_xyz_f_f_f 的三个齐次分量一致：三个实时更新的实数 chip。
                                value_field::literal_display(ui, x, dark, lang);
                                value_field::literal_display(ui, y, dark, lang);
                                value_field::literal_display(ui, z, dark, lang);
                            } else {
                                canvas_point_placeholders(ui, slot.current, dark);
                            }
                        }
                        PointPreviewKind::OnLine | PointPreviewKind::OnConic => {
                            if let Some(source) = preview.source {
                                let spec = telescope_spec(monkey, source, dark, lang);
                                let _ = telescope::telescope(ui, &spec);
                                if let Some(t) = preview.param {
                                    value_field::literal_display(ui, t, dark, lang);
                                }
                            } else {
                                canvas_point_placeholders(ui, slot.current, dark);
                            }
                        }
                        PointPreviewKind::Existing => {
                            if let Some(source) = preview.source {
                                let spec = telescope_spec(monkey, source, dark, lang);
                                let _ = telescope::telescope(ui, &spec);
                            } else {
                                canvas_point_placeholders(ui, slot.current, dark);
                            }
                        }
                        PointPreviewKind::ComplexFree | PointPreviewKind::ComplexPartial => {
                            canvas_point_placeholders(ui, slot.current, dark);
                        }
                    }
                }
            }
            None => canvas_point_placeholders(ui, slot.current, dark),
        },
    }
}

/// 实数参数槽里的实数变量引用：显示为 telescope，点击/右键清除后可重选。
fn scalar_ref_slot(
    ui: &mut egui::Ui,
    mgr: &mut ActionManager,
    monkey: &Monkey,
    slot: &super::SlotInfo,
    dark: bool,
    lang: Lang,
) -> bool {
    let Some(crate::monkey::Arg::Id(id)) = slot.arg else {
        return false;
    };
    let spec = telescope_spec(monkey, id, dark, lang);
    let response = telescope::telescope(ui, &spec);
    let response = if slot.bound {
        response.on_hover_text(Text::ActBoundAnchor.text(lang))
    } else {
        response.on_hover_text(Text::ActRewindHint.text(lang))
    };
    let mut clear = false;
    if !slot.bound {
        response.context_menu(|ui| {
            if ui.button(Text::ActUseNumber.text(lang)).clicked() {
                clear = true;
                ui.close();
            }
        });
    }
    if !slot.bound
        && (response.clicked() || clear)
        && let Some(index) = slot.index
    {
        mgr.clear_slot_arg(index);
    }
    true
}

/// 无鼠标预览/无法解析时的画布取点占位。
fn canvas_point_placeholders(ui: &mut egui::Ui, current: bool, dark: bool) {
    empty_slot(ui, "—", current, dark);
    empty_slot(ui, "—", current, dark);
}

fn telescope_spec<'a>(
    monkey: &'a Monkey,
    id: ObjectId,
    dark: bool,
    lang: Lang,
) -> telescope::TelescopeSpec<'a> {
    let kind = monkey.kind_of(id).unwrap_or(GeoKind::Dot);
    let style = monkey.style_of(id);
    telescope::TelescopeSpec {
        name: monkey.name_of(id),
        kind,
        object: monkey.value_of(id),
        palette: style.map_or(Palette::Atom, |s| s.color),
        dark,
        lang,
        selected: false,
        dimmed: false,
        visible: style.is_none_or(|s| s.visible),
    }
}

/// 虚线空槽。
fn empty_slot(ui: &mut egui::Ui, label: &str, current: bool, dark: bool) {
    let width = text_width(ui, label, 12.0) + 24.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, TELESCOPE_HEIGHT), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let pal = palette(dark);
    let (stroke, fill, text) = if current {
        (ACCENT, with_alpha(ACCENT, 0.08), ACCENT)
    } else {
        (
            with_alpha(pal.outline_variant, 0.8),
            Color32::TRANSPARENT,
            ui.visuals().weak_text_color(),
        )
    };
    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    dashed_rect(ui.painter(), rect, Stroke::new(1.2, stroke));
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.0),
        text,
    );
}

fn dashed_rect(painter: &egui::Painter, rect: egui::Rect, stroke: Stroke) {
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ];
    for pair in corners.windows(2) {
        painter.extend(egui::Shape::dashed_line(
            &[pair[0], pair[1]],
            stroke,
            3.0,
            3.0,
        ));
    }
}

/// 输出名字输入框。
fn name_edit(
    ui: &mut egui::Ui,
    index: usize,
    name: &mut String,
    error: Option<NameError>,
    lang: Lang,
    dark: bool,
) -> Response {
    let color = if error.is_some() {
        palette(dark).error
    } else {
        ui.visuals().text_color()
    };
    let text_width = ui
        .painter()
        .layout_no_wrap(name.clone(), FontId::monospace(12.0), color)
        .size()
        .x;
    let width = (text_width + 18.0).clamp(48.0, 160.0);
    let response = ui
        .push_id(("pending_name", index), |ui| {
            ui.add_sized(
                vec2(width, 22.0),
                egui::TextEdit::singleline(name)
                    .frame(egui::Frame::NONE)
                    .font(FontId::monospace(12.0))
                    .text_color(color)
                    .margin(vec2(0.0, 2.0)),
            )
        })
        .inner;
    let y = response.rect.bottom() - 1.0;
    let underline = if response.has_focus() { 1.5 } else { 1.0 };
    let alpha = if response.has_focus() || response.hovered() {
        1.0
    } else {
        0.45
    };
    ui.painter().line_segment(
        [
            pos2(response.rect.left(), y),
            pos2(response.rect.right(), y),
        ],
        Stroke::new(underline, with_alpha(color, alpha)),
    );
    if let Some(error) = error {
        response.on_hover_text(name_error_text(lang, error))
    } else {
        response
    }
}

fn name_error_text(lang: Lang, error: NameError) -> &'static str {
    match error {
        NameError::Illegal => Text::ActNameIllegal.text(lang),
        NameError::Reserved => Text::ActNameReserved.text(lang),
        NameError::Taken => Text::ActNameTaken.text(lang),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gmk3_app::actions::layout;

    fn action(name: &'static str) -> &'static crate::gmk3_app::actions::Action {
        layout::for_selected(None)
            .groups
            .iter()
            .flat_map(|g| g.actions())
            .find(|a| a.method_name() == name)
            .expect("布局里应有该操作")
    }

    #[test]
    fn pending_bar_renders_six_number_fields() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let _ = mgr.arm(&mut m, action("c_quad_f_f_f_f_f_f"));
        for lang in Lang::ALL {
            let ctx = egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let resp = bar(ui, &mut mgr, &mut m, lang, true, None);
                    assert!(!resp.cancel);
                });
            });
            out.drop_without_applying_deltas();
        }
        let info = mgr.pending_info(&m).unwrap();
        assert_eq!(info.slots.len(), 6);
        assert!(info.slots.iter().all(|s| s.input == SlotInput::Number));
    }

    #[test]
    fn pending_bar_renders_names_and_slots() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let _ = mgr.arm(&mut m, action("c_circle_3d_d_d_d"));
        let _ = mgr.apply_point(
            &mut m,
            crate::gmk3_app::actions::PointChoice::Free {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
        );
        for lang in Lang::ALL {
            let ctx = egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let resp = bar(ui, &mut mgr, &mut m, lang, true, None);
                    assert!(!resp.cancel);
                });
            });
            out.drop_without_applying_deltas();
        }
        // 名字输入框可以编辑，非法名字不提交。
        mgr.set_name(0, String::new());
        let info = mgr.pending_info(&m).unwrap();
        assert_eq!(info.outputs[0].error, Some(NameError::Illegal));
    }

    #[test]
    fn pending_bar_empty_object_slot_shows_type_label() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let _ = mgr.arm(&mut m, action("c_circle_3d_d_d_d"));
        let ctx = egui::Context::default();
        let out = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let resp = bar(ui, &mut mgr, &mut m, Lang::Zh, true, None);
                assert!(!resp.cancel);
            });
        });
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|t| t == "点"),
            "未定对象槽应显示类型短名「点」，实际文本：{texts:?}"
        );
        out.drop_without_applying_deltas();
    }

    #[test]
    fn point_tool_pending_bar_shows_live_coordinates() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let _ = mgr.arm(&mut m, action("@point"));
        let preview = PointPreview {
            dot: crate::pakoo_forest::geo::Dot::from_affine_f64(2.24815, 4.22983),
            kind: PointPreviewKind::FreeGrid,
            source: None,
            param: None,
            complex: None,
        };
        let ctx = egui::Context::default();
        let out = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let resp = bar(ui, &mut mgr, &mut m, Lang::Zh, false, Some(preview));
                assert!(!resp.cancel);
            });
        });
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|t| t == "2.248"), "缺少 x 坐标：{texts:?}");
        assert!(texts.iter().any(|t| t == "4.23"), "缺少 y 坐标：{texts:?}");
        assert!(texts.iter().any(|t| t == "1"), "缺少齐次 z 坐标：{texts:?}");
        assert!(
            !texts.iter().any(|t| t == "在画布上点击"),
            "自由点待定条不应再显示点击占位：{texts:?}"
        );
        let lit_count = texts.iter().filter(|t| t.as_str() == "实数").count();
        assert!(lit_count >= 3, "应显示三个齐次实数 chip：{texts:?}");
        out.drop_without_applying_deltas();
    }

    #[test]
    fn point_tool_pending_bar_shows_six_complex_components() {
        use crate::gmk3_app::actions::point::ComplexPointPreview;
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let _ = mgr.arm(&mut m, action("@point"));
        let preview = PointPreview {
            dot: crate::pakoo_forest::geo::Dot::from_affine_f64(1.0, 2.0),
            kind: PointPreviewKind::ComplexPartial,
            source: None,
            param: None,
            complex: Some(ComplexPointPreview {
                values: [1.5, 2.5, 0.0, 0.0, 1.0, 0.0],
                known: [true, true, false, false, true, true],
                partial_face: Some(crate::view::complex::ComplexFace::X),
            }),
        };
        let ctx = egui::Context::default();
        let out = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let resp = bar(ui, &mut mgr, &mut m, Lang::Zh, true, Some(preview));
                assert!(!resp.cancel);
            });
        });
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        out.drop_without_applying_deltas();
        let count = texts.iter().filter(|t| t.as_str() == "实数").count();
        assert!(count >= 4, "已知实分量应显示 chip：{texts:?}");
        assert!(texts.iter().any(|t| t == "1.5"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "2.5"), "{texts:?}");
    }

    #[test]
    fn point_tool_pending_bar_shows_horizon_infinity_coordinates() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let _ = mgr.arm(&mut m, action("@point"));
        let preview = PointPreview {
            dot: crate::pakoo_forest::geo::Dot::from_f64s(1.0, 0.5, 0.0),
            kind: PointPreviewKind::FreeHorizon,
            source: None,
            param: None,
            complex: None,
        };
        let ctx = egui::Context::default();
        let out = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let resp = bar(ui, &mut mgr, &mut m, Lang::Zh, false, Some(preview));
                assert!(!resp.cancel);
            });
        });
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        out.drop_without_applying_deltas();
        assert!(texts.iter().any(|t| t == "1"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "0.5"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "0"), "{texts:?}");
        let lit_count = texts.iter().filter(|t| t.as_str() == "实数").count();
        assert!(lit_count >= 3, "应显示三个齐次实数 chip：{texts:?}");
    }

    #[test]
    fn point_tool_pending_bar_shows_linked_object_and_parameter() {
        let mut m = Monkey::new();
        let center = m.add(
            crate::monkey::method::method_by_name("d_xy_f_f").unwrap(),
            vec![crate::monkey::Arg::Lit(0.0), crate::monkey::Arg::Lit(0.0)],
        )[0];
        let conic = m.add(
            crate::monkey::method::method_by_name("c_circle_cr_d_f").unwrap(),
            vec![crate::monkey::Arg::Id(center), crate::monkey::Arg::Lit(1.5)],
        )[0];
        let point = m.add(
            crate::monkey::method::method_by_name("d_xy_f_f").unwrap(),
            vec![crate::monkey::Arg::Lit(1.0), crate::monkey::Arg::Lit(2.0)],
        )[0];
        let line = m.add(
            crate::monkey::method::method_by_name("l_join_d_d").unwrap(),
            vec![
                crate::monkey::Arg::Id(center),
                crate::monkey::Arg::Id(point),
            ],
        )[0];
        m.solve();

        let gather = |m: &mut Monkey, preview: PointPreview| {
            let mut mgr = ActionManager::new();
            let _ = mgr.arm(m, action("@point"));
            let ctx = egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let resp = bar(ui, &mut mgr, m, Lang::Zh, false, Some(preview));
                    assert!(!resp.cancel);
                });
            });
            let texts: Vec<String> = out
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
            out.drop_without_applying_deltas();
            texts
        };

        let conic_preview = PointPreview {
            dot: crate::pakoo_forest::geo::Dot::from_affine_f64(1.5, 0.0),
            kind: PointPreviewKind::OnConic,
            source: Some(conic),
            param: Some(0.51133),
            complex: None,
        };
        let texts = gather(&mut m, conic_preview);
        assert!(
            texts.iter().any(|t| t == "曲线上点"),
            "曲线吸附应显示曲线上点标签：{texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == m.name_of(conic)),
            "应显示来源曲线 telescope：{texts:?}"
        );
        let param_text = value_field::format_literal_display(0.51133);
        assert!(
            texts.iter().any(|t| t == &param_text),
            "应显示实时参数 chip：{texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t == "实数")
                || texts.iter().filter(|t| t.as_str() == "实数").count() == 1,
            "曲线吸附只应有一个实数参数 chip：{texts:?}"
        );

        let line_preview = PointPreview {
            dot: crate::pakoo_forest::geo::Dot::from_affine_f64(0.5, 1.0),
            kind: PointPreviewKind::OnLine,
            source: Some(line),
            param: Some(0.25),
            complex: None,
        };
        let texts = gather(&mut m, line_preview);
        assert!(texts.iter().any(|t| t == "直线上点"), "{texts:?}");
        assert!(texts.iter().any(|t| t == m.name_of(line)), "{texts:?}");
        assert!(texts.iter().any(|t| t == "0.25"), "{texts:?}");

        let existing_preview = PointPreview {
            dot: crate::pakoo_forest::geo::Dot::from_affine_f64(1.0, 2.0),
            kind: PointPreviewKind::Existing,
            source: Some(point),
            param: None,
            complex: None,
        };
        let texts = gather(&mut m, existing_preview);
        assert!(
            texts.iter().any(|t| t == m.name_of(point)),
            "已有点吸附应显示该点 telescope：{texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t == "实数"),
            "已有点吸附不应显示参数 chip：{texts:?}"
        );
    }

    #[test]
    fn mobile_pending_bar_has_fixed_height_and_scrolls_parameters() {
        let measure = |m: &mut Monkey, mgr: &mut ActionManager| {
            let ctx = egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.set_width(320.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let y0 = ui.cursor().min.y;
                    let resp = bar(ui, mgr, m, Lang::Zh, true, None);
                    assert!(!resp.cancel);
                    let h = ui.cursor().min.y - y0;
                    assert!(
                        (h - MOBILE_HEIGHT).abs() <= 0.5,
                        "竖屏待定区应固定高度 {MOBILE_HEIGHT}，实际 {h}"
                    );
                });
            });
            let ys: Vec<f32> = out
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(t) if t.galley.text() == "实数" => Some(t.pos.y),
                    _ => None,
                })
                .collect();
            let text_count = out
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(t) if t.galley.text() == "实数" => Some(()),
                    _ => None,
                })
                .count();
            out.drop_without_applying_deltas();
            (ys, text_count)
        };

        // 单槽（点工具）
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let _ = mgr.arm(&mut m, action("@point"));
        let _ = measure(&mut m, &mut mgr);

        // 六数值槽：仍固定高度，且所有实数 chip 在同一行。
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let _ = mgr.arm(&mut m, action("c_quad_f_f_f_f_f_f"));
        let (ys, count) = measure(&mut m, &mut mgr);
        assert_eq!(count, 6, "应渲染 6 个实数 chip");
        assert!(
            ys.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.5),
            "多个参数应保持单行横向滚动，不换行：{ys:?}"
        );
    }

    #[test]
    fn desktop_pending_bar_omits_cancel_button() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let _ = mgr.arm(&mut m, action("c_circle_3d_d_d_d"));
        let mut run = |show_cancel: bool| {
            let ctx = egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let resp = bar(ui, &mut mgr, &mut m, Lang::Zh, show_cancel, None);
                    assert!(!resp.cancel);
                });
            });
            let texts: Vec<String> = out
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
            out.drop_without_applying_deltas();
            texts
        };
        let desktop = run(false);
        assert!(
            !desktop.iter().any(|t| t == "取消"),
            "桌面端不应显示取消按钮"
        );
        assert!(
            run(true).iter().any(|t| t == "取消"),
            "移动端仍保留取消按钮"
        );
    }

    #[test]
    fn pending_bar_shows_clickable_method_link_and_hides_select_hint() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let _ = mgr.arm(&mut m, action("c_circle_3d_d_d_d"));
        let ctx = egui::Context::default();
        let out = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let resp = bar(ui, &mut mgr, &mut m, Lang::Zh, false, None);
                assert_eq!(resp.wiki_method, None, "未点击时不应请求打开维基");
            });
        });
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|t| t == "c_circle_3d_d_d_d"),
            "待定条应显示方法名链接，实际文本：{texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t == "选择一点"),
            "方法构造不应再显示对象选择提示，实际文本：{texts:?}"
        );
        out.drop_without_applying_deltas();

        // 竖屏：取消按钮在方法名右侧。
        let ctx = egui::Context::default();
        let out = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let resp = bar(ui, &mut mgr, &mut m, Lang::Zh, true, None);
                assert!(!resp.cancel);
            });
        });
        let mut method_x = None;
        let mut cancel_x = None;
        for clipped in &out.shapes {
            if let egui::epaint::Shape::Text(t) = &clipped.shape {
                match t.galley.text() {
                    "c_circle_3d_d_d_d" => method_x = Some(t.pos.x),
                    "取消" => cancel_x = Some(t.pos.x),
                    _ => {}
                }
            }
        }
        let method_x = method_x.expect("缺少方法名链接");
        let cancel_x = cancel_x.expect("竖屏应有取消按钮");
        assert!(cancel_x > method_x, "取消按钮应位于方法名右侧");
        out.drop_without_applying_deltas();
    }

    #[test]
    fn mobile_pending_bar_is_single_row_with_slots_after_name() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let _ = mgr.arm(&mut m, action("c_circle_3d_d_d_d"));
        let label = mgr
            .pending_info(&m)
            .expect("待定信息应存在")
            .action
            .label(Lang::Zh)
            .to_owned();
        let method = "c_circle_3d_d_d_d";

        let ctx = egui::Context::default();
        let mut row_top = 0.0;
        let out = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.set_width(480.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                let y0 = ui.cursor().min.y;
                row_top = y0;
                let resp = bar(ui, &mut mgr, &mut m, Lang::Zh, true, None);
                assert!(!resp.cancel);
                let h = ui.cursor().min.y - y0;
                assert!(
                    (h - MOBILE_HEIGHT).abs() <= 0.5,
                    "竖屏待定区应为单行固定高度 {MOBILE_HEIGHT}，实际 {h}"
                );
            });
        });
        let mut label_pos = None;
        let mut method_pos = None;
        let mut cancel_pos = None;
        let mut slot_pos = None;
        for clipped in &out.shapes {
            if let egui::epaint::Shape::Text(t) = &clipped.shape {
                let text = t.galley.text();
                let pos = (t.pos.x, t.pos.y + t.galley.size().y * 0.5 - row_top);
                if text == label {
                    label_pos = Some(pos);
                } else if text == method {
                    method_pos = Some(pos);
                } else if text == "取消" {
                    cancel_pos = Some(pos);
                } else if text == "点" {
                    slot_pos = Some(pos);
                }
            }
        }
        out.drop_without_applying_deltas();
        let label_pos = label_pos.expect("缺少方法别名");
        let method_pos = method_pos.expect("缺少方法名链接");
        let cancel_pos = cancel_pos.expect("缺少取消按钮");
        let slot_pos = slot_pos.expect("缺少参数槽");
        assert!(
            slot_pos.0 > label_pos.0 && slot_pos.0 < method_pos.0,
            "参数槽应紧跟名称 / 方法别名并位于右侧操作之前：{label_pos:?} {slot_pos:?} {method_pos:?}"
        );
        assert!(
            method_pos.0 < cancel_pos.0,
            "取消按钮应位于方法名右侧：{method_pos:?} {cancel_pos:?}"
        );
        let row_center = MOBILE_HEIGHT * 0.5;
        for pos in [label_pos, slot_pos, method_pos, cancel_pos] {
            assert!(
                (pos.1 - row_center).abs() <= 3.0,
                "待定条所有控件应在同一行：{pos:?}，行中心 {row_center}"
            );
        }
    }
}
