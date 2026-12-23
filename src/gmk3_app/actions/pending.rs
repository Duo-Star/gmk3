// src/gmk3_app/actions/pending.rs
//! 构造待定条：对象列表风格的“未完成行”。
//!
//! 第一行是输出名字（可编辑）+ 当前需求；第二行是「方法别名 : 参数槽」；
//! 底部是构造 / 取消。参数槽复用对象列表的 telescope 与实数 chip。

use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Layout, Response, RichText, Sense, Stroke, pos2,
    vec2,
};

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

/// 待定条的浮动卡片样式（桌面画布右上角）。
pub fn frame(ui: &egui::Ui) -> egui::Frame {
    let dark = ui.visuals().dark_mode;
    let pal = palette(dark);
    egui::Frame::new()
        .fill(ui.visuals().panel_fill)
        .inner_margin(egui::Margin::symmetric(12, 9))
        .corner_radius(egui::CornerRadius::same(12))
        .stroke(Stroke::new(1.0, with_alpha(pal.outline_variant, 0.8)))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: 16,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, if dark { 80 } else { 28 }),
        })
}

/// 渲染待定条。返回是否点击了「取消」。
pub fn bar(
    ui: &mut egui::Ui,
    mgr: &mut ActionManager,
    monkey: &mut Monkey,
    lang: Lang,
) -> bool {
    let Some(info) = mgr.pending_info(monkey) else {
        return false;
    };
    let dark = ui.visuals().dark_mode;
    ui.set_max_width(ui.available_width().min(MAX_WIDTH));

    let name_error = info.outputs.iter().find_map(|output| output.error);
    let hint = if let Some(error) = name_error {
        name_error_text(lang, error).to_owned()
    } else {
        current_hint(&info, lang)
    };
    let hint_color = if name_error.is_some() {
        palette(dark).error
    } else if info.all_ready {
        ACCENT
    } else {
        ui.visuals().weak_text_color()
    };

    let mut rewind: Option<u8> = None;
    let mut numbers_changed = false;
    let mut cancel = false;
    let mut commit = false;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;

        // ---- 第一行：输出名字 + 当前需求 ----
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (index, output) in info.outputs.iter().enumerate() {
                let mut text = output.name.clone();
                let response = name_edit(ui, index, &mut text, output.error, lang, dark);
                if response.changed() {
                    mgr.set_name(index, text);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(hint).size(11.5).color(hint_color));
            });
        });

        // ---- 第二行：方法别名 : 参数槽 ----
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            ui.label(RichText::new(info.action.label(lang)).strong());
            ui.label(":");
            for slot in &info.slots {
                slot_ui(
                    ui,
                    mgr,
                    monkey,
                    slot,
                    lang,
                    dark,
                    &mut rewind,
                    &mut numbers_changed,
                );
            }
            if let Some(method) = info.method {
                ui.label(
                    RichText::new(method.def().name)
                        .font(FontId::monospace(10.0))
                        .color(ui.visuals().weak_text_color()),
                );
            }
        });

        // ---- 第三行：构造 / 取消 ----
        ui.horizontal(|ui| {
            if info.all_ready {
                let enabled = name_error.is_none();
                if Chip::new(Text::ActBuild.text(lang))
                    .style(ChipStyle::Filled)
                    .enabled(enabled)
                    .show(ui)
                    .clicked()
                {
                    commit = true;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if Chip::new(Text::Cancel.text(lang)).show(ui).clicked() {
                    cancel = true;
                }
            });
        });
    });

    if numbers_changed {
        mgr.write_numbers();
    }
    if let Some(slot) = rewind {
        mgr.rewind_to(monkey, slot);
    }
    if commit {
        let _ = mgr.commit(monkey);
    }
    cancel
}

/// 一个参数槽。
fn slot_ui(
    ui: &mut egui::Ui,
    mgr: &mut ActionManager,
    monkey: &Monkey,
    slot: &super::SlotInfo,
    lang: Lang,
    dark: bool,
    rewind: &mut Option<u8>,
    numbers_changed: &mut bool,
) {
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
                match mgr.number_mut(index) {
                    Some(value) => {
                        let response = ValueField::new(value).dark(dark).lang(lang).show(ui);
                        *numbers_changed |= response.changed();
                    }
                    None => {
                        empty_slot(ui, Text::ActInputNumber.text(lang), slot.current, dark);
                    }
                }
            }
        }
        SlotInput::OnLine => {
            if let Some(crate::monkey::Arg::Lit(value)) = slot.arg {
                value_field::literal_display(ui, value, dark, lang);
            } else {
                empty_slot(ui, Text::ActPickOnLine.text(lang), slot.current, dark);
            }
        }
        SlotInput::OnCurve => {
            if let Some(crate::monkey::Arg::Lit(value)) = slot.arg {
                value_field::literal_display(ui, value, dark, lang);
            } else {
                empty_slot(ui, Text::ActPickOnCurve.text(lang), slot.current, dark);
            }
        }
        SlotInput::CanvasPoint => {
            empty_slot(ui, Text::ActClickCanvas.text(lang), slot.current, dark);
        }
    }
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
    ui.painter()
        .rect_filled(rect, CornerRadius::same(6), fill);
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

fn current_hint(info: &PendingInfo, lang: Lang) -> String {
    if info.all_ready {
        return Text::ActReadyBuild.text(lang).to_owned();
    }
    let Some(slot) = info.slots.iter().find(|slot| slot.current) else {
        return Text::ActReadyBuild.text(lang).to_owned();
    };
    match slot.input {
        SlotInput::Object(kind) => select_hint(lang, kind).to_owned(),
        SlotInput::Number => Text::ActInputNumber.text(lang).to_owned(),
        SlotInput::OnLine => Text::ActPickOnLine.text(lang).to_owned(),
        SlotInput::OnCurve => Text::ActPickOnCurve.text(lang).to_owned(),
        SlotInput::CanvasPoint => Text::ActClickCanvas.text(lang).to_owned(),
    }
}

fn select_hint(lang: Lang, kind: GeoKind) -> &'static str {
    match kind {
        GeoKind::Dot => Text::ActSelectDot.text(lang),
        GeoKind::Line => Text::ActSelectLine.text(lang),
        GeoKind::Conic => Text::ActSelectConic.text(lang),
        GeoKind::Ddot => Text::ActSelectDuDot.text(lang),
        GeoKind::Qdot => Text::ActSelectQuDot.text(lang),
        GeoKind::XLine => Text::ActSelectCrossLine.text(lang),
        GeoKind::DXLine => Text::ActSelectDuCrossLine.text(lang),
        GeoKind::Tdot => Text::ActSelectTDot.text(lang),
        GeoKind::TLine => Text::ActSelectTLine.text(lang),
        GeoKind::Tcir => Text::ActSelectTCir.text(lang),
        GeoKind::Bool => Text::ActSelectBool.text(lang),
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
                    let cancel = bar(ui, &mut mgr, &mut m, lang);
                    assert!(!cancel);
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
        let _ = mgr.apply_point(&mut m, crate::gmk3_app::actions::PointChoice::Free {
            x: 0.0,
            y: 0.0,
        });
        for lang in Lang::ALL {
            let ctx = egui::Context::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let cancel = bar(ui, &mut mgr, &mut m, lang);
                    assert!(!cancel);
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
                let cancel = bar(ui, &mut mgr, &mut m, Lang::Zh);
                assert!(!cancel);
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
}
