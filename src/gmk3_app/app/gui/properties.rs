//! 右侧属性栏：选中对象属性与画布视图设置。

use super::super::*;
use super::widgets::draw_note_area;

/// 复视图 rot 矩阵显示格式：固定三位小数；正数前补空格使符号位与负数等宽，
/// 配合等宽字体与固定单元格宽度让小数点绝对对齐。
fn format_rot_component(v: f64) -> String {
    if v.abs() < 0.0005 {
        " 0.000".to_owned()
    } else if v < 0.0 {
        format!("{v:.3}")
    } else {
        format!(" {v:.3}")
    }
}

/// 编辑态的 rot 分量格式：同样固定三位小数，不带对齐用的前导空格。
fn format_rot_component_edit(v: f64) -> String {
    if v.abs() < 0.0005 {
        "0.000".to_owned()
    } else {
        format!("{v:.3}")
    }
}

impl Gmk3App {
    /// 3. 右侧内层：属性栏（有选中 → 该对象属性；无选中 → 全局画布设置）
    pub(crate) fn draw_properties_panel(&mut self, ui: &mut egui::Ui) {
        if let Some(id) = self.actions.selected() {
            let name = self.session.doc.active_monkey().name_of(id).to_string();
            let kind = self
                .session
                .doc
                .active_monkey()
                .kind_of(id)
                .map(|k| i18n::kind(self.runtime.lang, k))
                .unwrap_or(Text::ObjectFallback.text(self.runtime.lang));
            ui.heading(i18n::props_title(self.runtime.lang, kind, &name));
        } else {
            let kind = match self.active_projection() {
                ViewProjection::Projective(_) => Text::ViewProjective.text(self.runtime.lang),
                ViewProjection::Compact(_) => Text::ViewCompact.text(self.runtime.lang),
                ViewProjection::Complex(_) => Text::ViewComplex.text(self.runtime.lang),
            };
            ui.heading(i18n::props_canvas_title(self.runtime.lang, kind));
        }
        ui.separator();
        // 英文文案更长、构造解释是整句：属性栏统一纵向滚动，避免溢出。
        egui::ScrollArea::vertical()
            .id_salt("properties_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(id) = self.actions.selected() {
                    self.draw_selected_properties(ui, id);
                } else {
                    self.draw_canvas_properties(ui);
                }
            });
    }

    /// 选中对象的属性（名字 / 序号 / 类型 + 样式编辑器）。
    pub(crate) fn draw_selected_properties(&mut self, ui: &mut egui::Ui, id: ObjectId) {
        let Some(stmt) = self.session.doc.active_monkey().stmt_of(id) else {
            self.actions.select_none();
            return;
        };
        let kind = self.session.doc.active_monkey().kind_of(id).unwrap();
        let style = *self.session.doc.active_monkey().style_of(id).unwrap();
        let dark = ui.visuals().dark_mode;

        ui.label(i18n::field_name(self.runtime.lang, &stmt.name));
        ui.label(i18n::field_index(
            self.runtime.lang,
            id.0 - FIRST_USER_ID + 1,
        ));
        ui.label(i18n::field_type(
            self.runtime.lang,
            i18n::kind(self.runtime.lang, kind),
        ));
        ui.separator();

        // 构造解释
        if let Some(explain) = self
            .session
            .doc
            .active_monkey()
            .explain(id, self.runtime.lang)
        {
            ui.label(explain);
            ui.separator();
        }

        // 注释：与对象列表共用同一套 comment block / 编辑器状态。
        let above = self
            .session
            .doc
            .active_monkey()
            .note(id, NoteSlot::Above)
            .map(str::to_owned);
        let inline = self
            .session
            .doc
            .active_monkey()
            .note(id, NoteSlot::Inline)
            .map(str::to_owned);
        let mut note_commit: Option<(NoteTarget, String)> = None;
        ui.label(egui::RichText::new(Text::Notes.text(self.runtime.lang)).strong());
        ui.label(Text::NoteAbove.text(self.runtime.lang));
        draw_note_area(
            ui,
            NoteSurface::Properties,
            NoteTarget::Above(id),
            above.as_deref(),
            &mut self.ui.comment_edit,
            &mut note_commit,
            dark,
            self.runtime.lang,
            Some(Text::NoteAddAboveHint.text(self.runtime.lang)),
        );
        ui.label(Text::NoteInline.text(self.runtime.lang));
        draw_note_area(
            ui,
            NoteSurface::Properties,
            NoteTarget::Inline(id),
            inline.as_deref(),
            &mut self.ui.comment_edit,
            &mut note_commit,
            dark,
            self.runtime.lang,
            Some(Text::NoteAddInlineHint.text(self.runtime.lang)),
        );
        if let Some((target, text)) = note_commit {
            let before = self.session.doc.clone();
            self.apply_note(target, &text);
            self.record_document_edit(before, "编辑注释");
        }
        ui.separator();

        let mut s = style;
        let style_before = self.session.doc.clone();
        let style_merge_key = ui.input(|i| i.pointer.any_down()).then_some(id.0);
        // 颜色（Material 色板）
        {
            use crate::gmk3_app::components::color_palette::ColorPalette;
            use crate::gmk3_app::components::colors::{palette_color, palette_content};
            const PALETTE_ALL: [Palette; 14] = [
                Palette::Atom,
                Palette::Wind,
                Palette::Breeze,
                Palette::Red,
                Palette::Amber,
                Palette::Sun,
                Palette::Cherry,
                Palette::Cyan,
                Palette::Forest,
                Palette::Ube,
                Palette::Sky,
                Palette::Navy,
                Palette::Witch,
                Palette::Wood,
            ];
            ui.label(Text::Color.text(self.runtime.lang));
            let names: Vec<&str> = PALETTE_ALL.iter().map(|p| p.token()).collect();
            let colors: Vec<Color32> = PALETTE_ALL
                .iter()
                .map(|p| palette_color(*p, dark))
                .collect();
            let contents: Vec<Color32> = PALETTE_ALL
                .iter()
                .map(|p| palette_content(*p, dark))
                .collect();
            let selected = PALETTE_ALL.iter().position(|p| *p == s.color);
            if let Some(i) = ColorPalette::new(&names, &colors, selected)
                .contents(&contents)
                .show(ui)
            {
                s.color = PALETTE_ALL[i];
            }
        }
        // 布尔值只保留信息、颜色与注释相关设置，不显示线型 / 粗细 / 可见性等几何样式。
        if !matches!(kind, GeoKind::Bool | GeoKind::Float) {
            // 线型
            ui.label(Text::LineStyle.text(self.runtime.lang));
            {
                let shapes = [Shape::Solid, Shape::Dashed, Shape::Dotted, Shape::Hollow];
                let names: Vec<&str> = shapes.iter().map(|sh| sh.token()).collect();
                let width = ui.available_width().clamp(90.0, 170.0);
                if let Some(i) = crate::gmk3_app::components::select::M3Select::new(
                    s.shape.token(),
                    names.as_slice(),
                )
                .width(width)
                .show(ui)
                {
                    s.shape = shapes[i];
                }
            }
            // 粗细
            crate::gmk3_app::components::slider::M3Slider::new(
                &mut s.width,
                OBJECT_WIDTH_MIN..=OBJECT_WIDTH_MAX,
            )
            .width(96.0)
            .label(Text::Width.text(self.runtime.lang))
            .snap_to(1.0)
            .show(ui);
            // 复选框
            crate::gmk3_app::components::checkbox::checkbox(
                ui,
                &mut s.visible,
                Text::Visible.text(self.runtime.lang),
            );
            crate::gmk3_app::components::checkbox::checkbox(
                ui,
                &mut s.label_visible,
                Text::ShowLabel.text(self.runtime.lang),
            );
            if matches!(
                kind,
                GeoKind::Dot | GeoKind::Ddot | GeoKind::Qdot | GeoKind::Tdot
            ) {
                let mut d = s.draggable.unwrap_or(true);
                crate::gmk3_app::components::checkbox::checkbox(
                    ui,
                    &mut d,
                    Text::Draggable.text(self.runtime.lang),
                );
                s.draggable = Some(d);
            }
        }

        if s != style {
            let _ = self.session.doc.active_monkey_mut().set_style(id, s);
            if let Some(key) = style_merge_key {
                self.record_document_gesture(style_before, "修改样式", key);
            } else {
                self.record_document_edit(style_before, "修改样式");
            }
        }

        ui.separator();
        // 构造中不允许删除锚点（属性编辑本身不参与构造）。
        if !self.actions.is_busy() {
            use crate::gmk3_app::components::chips::{Chip, ChipStyle};
            use crate::gmk3_app::components::colors::palette;
            let error = palette(ui.visuals().dark_mode).error;
            if Chip::new(Text::Delete.text(self.runtime.lang))
                .style(ChipStyle::Tonal)
                .color(error)
                .show(ui)
                .clicked()
            {
                self.ui.delete_confirm = Some(id);
            }
        }
    }

    /// 当前视图的画布属性（无选中几何对象时）。
    pub(crate) fn draw_canvas_properties(&mut self, ui: &mut egui::Ui) {
        let lang = self.runtime.lang;

        // ---- 视图：默认折叠，展开后纵向排列视图列表 ----
        self.draw_view_list(ui);

        // ---- 显示 ----
        ui.label(Text::SectionDisplay.text(lang));
        ui.label(Text::GridType.text(lang));
        if let Some(view) = self.active_view_mut() {
            crate::gmk3_app::components::grid_picker::grid_mode_picker(
                ui,
                &mut view.grid_mode,
                lang,
            );
            crate::gmk3_app::components::checkbox::checkbox(
                ui,
                &mut view.show_axes,
                Text::ShowAxes.text(lang),
            );
            crate::gmk3_app::components::checkbox::checkbox(
                ui,
                &mut view.show_tick_labels,
                Text::ShowTickLabels.text(lang),
            );
            if view.kind == ViewKind::Complex {
                crate::gmk3_app::components::checkbox::checkbox(
                    ui,
                    &mut view.complex_extend,
                    Text::ExtendBeyondCube.text(lang),
                );
            } else {
                crate::gmk3_app::components::checkbox::checkbox(
                    ui,
                    &mut view.show_horizon,
                    Text::ShowHorizon.text(lang),
                );
            }
        }
        ui.separator();

        // ---- 交互 ----
        ui.label(Text::SectionInteraction.text(lang));
        crate::gmk3_app::components::checkbox::checkbox(
            ui,
            &mut self.runtime.swap_buttons,
            Text::SwapButtons.text(lang),
        );
        ui.separator();

        let is_compact = self
            .active_view()
            .is_some_and(|v| v.kind == ViewKind::Compact);
        let is_complex = self
            .active_view()
            .is_some_and(|v| v.kind == ViewKind::Complex);
        if is_complex {
            let mut preset_clicked: Option<Option<crate::view::complex::ComplexFace>> = None;
            let mut changed = false;
            let mut copy_clicked = false;
            if let Some(view) = self.active_view_mut() {
                let dark = ui.visuals().dark_mode;
                let primary = crate::gmk3_app::components::colors::palette(dark).primary;
                ui.horizontal(|ui| {
                    ui.label(Text::SectionInfo.text(lang));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(8.0);
                        let copy = ui
                            .add(
                                egui::Label::new(
                                    egui::RichText::new(Text::Copy.text(lang))
                                        .color(primary)
                                        .underline(),
                                )
                                .sense(egui::Sense::click()),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if copy.clicked() {
                            copy_clicked = true;
                        }
                    });
                });
                use crate::gmk3_app::components::drag_value::M3DragValue;
                let mut rot_changed = false;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = vec2(3.0, 2.0);
                    let left = ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = vec2(3.0, 2.0);
                        for (i, label) in ["X_re", "Y_re", "X_im", "Y_im"].into_iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                                ui.label(
                                    egui::RichText::new(label).font(egui::FontId::monospace(11.0)),
                                );
                                changed |= M3DragValue::new(&mut view.complex_center[i])
                                    .speed(0.01)
                                    .padding(vec2(3.0, 2.0))
                                    .show(ui)
                                    .changed();
                                ui.label("±");
                                changed |= M3DragValue::new(&mut view.complex_half[i])
                                    .speed(0.05)
                                    .range(1e-3..=1e6)
                                    .padding(vec2(3.0, 2.0))
                                    .show(ui)
                                    .changed();
                            });
                        }
                    });
                    let sep_h = left.response.rect.height();
                    let (sep_rect, _) =
                        ui.allocate_exact_size(vec2(8.0, sep_h), egui::Sense::hover());
                    let sep_color = ui.visuals().widgets.noninteractive.bg_stroke.color;
                    ui.painter().vline(
                        sep_rect.center().x,
                        sep_rect.top()..=sep_rect.bottom(),
                        egui::Stroke::new(1.0, sep_color),
                    );
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                        ui.label(
                            egui::RichText::new("rot")
                                .font(egui::FontId::monospace(11.0))
                                .strong(),
                        );
                        for row in 0..3 {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                                for col in 0..3 {
                                    if M3DragValue::new(&mut view.complex_rot[row][col])
                                        .speed(0.005)
                                        .range(-1.0..=1.0)
                                        .padding(vec2(2.0, 2.0))
                                        .width(46.0)
                                        .formatter(format_rot_component)
                                        .edit_formatter(format_rot_component_edit)
                                        .show(ui)
                                        .changed()
                                    {
                                        rot_changed = true;
                                    }
                                }
                            });
                        }
                    });
                });
                if rot_changed {
                    // 旋转矩阵编辑后重新正交归一，并保持与现有约束一致。
                    let cam = crate::view::complex::ComplexCamera {
                        center: view.complex_center,
                        half: view.complex_half,
                        rot: view.complex_rot,
                        extended: view.complex_extend,
                    }
                    .sanitized();
                    view.complex_center = cam.center;
                    view.complex_half = cam.half;
                    view.complex_rot = cam.rot;
                    changed = true;
                }
                use crate::gmk3_app::components::chips;
                use crate::view::complex::ComplexFace;
                ui.horizontal_wrapped(|ui| {
                    // 默认视角按钮使用主题主色实心样式，其余三个面预设保持普通样式。
                    if chips::Chip::new(Text::ViewPresetDefault.text(lang))
                        .style(chips::ChipStyle::Filled)
                        .show(ui)
                        .clicked()
                    {
                        preset_clicked = Some(None);
                    }
                    if chips::chip(ui, Text::ViewPresetReal.text(lang)).clicked() {
                        preset_clicked = Some(Some(ComplexFace::Real));
                    }
                    if chips::chip(ui, Text::ViewPresetX.text(lang)).clicked() {
                        preset_clicked = Some(Some(ComplexFace::X));
                    }
                    if chips::chip(ui, Text::ViewPresetY.text(lang)).clicked() {
                        preset_clicked = Some(Some(ComplexFace::Y));
                    }
                });
            }
            if changed {
                self.cancel_view_anim();
            }
            if let Some(preset) = preset_clicked {
                self.animate_complex_preset(preset);
            }
            let values_text = self
                .active_view()
                .map(|view| view.complex_values_text())
                .unwrap_or_default();
            if copy_clicked && !values_text.is_empty() {
                ui.ctx().copy_text(values_text.clone());
            }
        } else if is_compact {
            let mut reset_orientation = false;
            if let Some(view) = self.active_view_mut() {
                let mut proj = view.to_projection();
                if let ViewProjection::Compact(camera) = &mut proj {
                    ui.label(Text::SectionInfo.text(lang));
                    use crate::gmk3_app::components::drag_value::M3DragValue;
                    ui.horizontal(|ui| {
                        ui.label(i18n::center_open(lang));
                        M3DragValue::new(&mut camera.center[0]).speed(0.01).show(ui);
                        ui.label(i18n::center_comma(lang));
                        M3DragValue::new(&mut camera.center[1]).speed(0.01).show(ui);
                        ui.label(i18n::center_close(lang));
                    });
                    ui.horizontal(|ui| {
                        ui.label(Text::ViewRadius.text(lang));
                        M3DragValue::new(&mut camera.radius)
                            .speed(0.05)
                            .range(1e-3..=1e6)
                            .show(ui);
                    });
                    let roll = camera.roll();
                    let mut normal = camera.normal;
                    let mut roll_value = roll;
                    let mut normal_changed = false;
                    let mut roll_changed = false;
                    ui.horizontal(|ui| {
                        ui.label(Text::ViewNormal.text(lang));
                        normal_changed |= M3DragValue::new(&mut normal[0])
                            .speed(0.005)
                            .range(-2.0..=2.0)
                            .show(ui)
                            .changed();
                        normal_changed |= M3DragValue::new(&mut normal[1])
                            .speed(0.005)
                            .range(-2.0..=2.0)
                            .show(ui)
                            .changed();
                        normal_changed |= M3DragValue::new(&mut normal[2])
                            .speed(0.005)
                            .range(-2.0..=2.0)
                            .show(ui)
                            .changed();
                    });
                    ui.horizontal(|ui| {
                        ui.label(Text::ViewRoll.text(lang));
                        roll_changed |= M3DragValue::new(&mut roll_value)
                            .speed(0.01)
                            .range(-std::f64::consts::PI..=std::f64::consts::PI)
                            .show(ui)
                            .changed();
                    });
                    if normal_changed {
                        camera.set_from_normal_and_roll(normal, roll);
                    }
                    if roll_changed {
                        camera.set_roll(roll_value);
                    }
                    use crate::gmk3_app::components::chips;
                    if chips::tonal(ui, Text::ResetOrientation.text(lang)).clicked() {
                        reset_orientation = true;
                    }
                }
                view.apply_projection(&proj);
            }
            if reset_orientation {
                self.animate_compact_reset();
            }
        } else {
            let mut changed = false;
            let mut reset_view: Option<Mat3F64> = None;
            if let Some(view) = self.active_view_mut() {
                let mut proj = view.to_projection();
                if let ViewProjection::Projective(camera) = &mut proj {
                    ui.label(Text::ViewMatrix.text(lang));
                    egui::Grid::new("proj_matrix_grid")
                        .spacing([6.0, 6.0])
                        .show(ui, |ui| {
                            for row in 0..3 {
                                for col in 0..3 {
                                    let response =
                                        crate::gmk3_app::components::drag_value::M3DragValue::new(
                                            &mut camera.proj_matrix.m[row][col],
                                        )
                                        .speed(0.005)
                                        .range(-100.0..=100.0)
                                        .show(ui);
                                    changed |= response.changed();
                                }
                                ui.end_row();
                            }
                        });
                    ui.horizontal(|ui| {
                        use crate::gmk3_app::components::chips;
                        if chips::tonal(ui, Text::ResetTopView.text(lang)).clicked() {
                            reset_view = Some(Mat3F64::IDENTITY);
                        }
                        if chips::chip(ui, Text::FrontView.text(lang)).clicked() {
                            reset_view = Some(Mat3F64::FRONT_VIEW);
                        }
                        if chips::chip(ui, Text::SideView.text(lang)).clicked() {
                            reset_view = Some(Mat3F64::SIDE_VIEW);
                        }
                    });
                    ui.separator();
                    ui.label(Text::SectionInfo.text(lang));
                    use crate::gmk3_app::components::drag_value::M3DragValue;
                    ui.horizontal(|ui| {
                        ui.label(i18n::center_open(lang));
                        M3DragValue::new(&mut camera.center[0]).speed(0.01).show(ui);
                        ui.label(i18n::center_comma(lang));
                        M3DragValue::new(&mut camera.center[1]).speed(0.01).show(ui);
                        ui.label(i18n::center_close(lang));
                    });
                    ui.horizontal(|ui| {
                        ui.label(Text::HalfHeight.text(lang));
                        M3DragValue::new(&mut camera.half_height)
                            .speed(0.05)
                            .show(ui);
                    });
                    ui.label(i18n::invertible(
                        lang,
                        camera.proj_matrix.inverse().is_some(),
                    ));
                }
                view.apply_projection(&proj);
            }
            if changed {
                self.cancel_view_anim();
            }
            if let Some(target) = reset_view {
                self.animate_proj_matrix_to(target);
            }
        }

        if self.runtime.paused {
            ui.ctx().request_repaint();
        }
    }
}
