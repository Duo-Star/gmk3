//! 画布绘制、输入与拖拽。

use super::super::*;
use crate::monkey::conic_param::nearest_theta;
use crate::scene::frame::{FrameStyle, SceneInput};
use crate::scene::labels::CanvasLabel;
use crate::scene::query;
use crate::view::complex::{ComplexCamera, ComplexFace};

pub(crate) fn dot_to_canvas_pos(
    view: &ViewData,
    canvas_rect: egui::Rect,
    aspect: f64,
    dot: &Dot,
) -> Option<egui::Pos2> {
    let [x, y] = view.to_projection().world_dot_to_ndc(dot, aspect)?;
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    Some(egui::pos2(
        canvas_rect.center().x + (x as f32) * 0.5 * canvas_rect.width(),
        canvas_rect.center().y - (y as f32) * 0.5 * canvas_rect.height(),
    ))
}

impl Gmk3App {
    /// 尝试在 `ndc` 处开始拖拽对象；命中可拖点则进入拖拽模式并返回 `true`。
    /// `viewport_pt` 为画布逻辑尺寸（pt，命中检测统一单位）。
    pub(crate) fn try_start_drag(&mut self, ndc: [f64; 2], viewport_pt: [f32; 2]) -> bool {
        let Some(view) = self.active_view() else {
            return false;
        };
        // 复仿射视图本轮不做点拖动（自由点没有复数分量构造方法）。
        if view.kind == ViewKind::Complex {
            return false;
        }
        let Some(id) = query::pick(
            self.session.doc.active_monkey(),
            view,
            viewport_pt,
            ndc,
            None,
        ) else {
            return false;
        };
        let Some(stmt) = self.session.doc.active_monkey().stmt_of(id) else {
            return false;
        };
        if stmt.style.draggable != Some(true)
            || self.session.doc.active_monkey().kind_of(id) != Some(GeoKind::Dot)
        {
            return false;
        }
        let lit_slots: Vec<usize> = stmt
            .args
            .iter()
            .enumerate()
            .filter(|(_, a)| matches!(a, Arg::Lit(_)))
            .map(|(i, _)| i)
            .collect();
        let ref_slots: Vec<(usize, ObjectId)> = stmt
            .args
            .iter()
            .enumerate()
            .filter_map(|(i, a)| match a {
                Arg::Id(rid) => Some((i, *rid)),
                _ => None,
            })
            .collect();

        let mode = if lit_slots.len() == stmt.args.len() {
            // 全字面量实参：自由点（新文档为齐次点，旧文档保留双分量点）
            match stmt.method.def().name {
                "d_xyz_f_f_f" => DragMode::Free { homogeneous: true },
                "d_xy_f_f" => DragMode::Free { homogeneous: false },
                _ => return false,
            }
        } else if lit_slots.len() == 1 && ref_slots.len() == 1 {
            // 1 字面量 + 1 引用（直线/曲线）：参数点（沿对象滑动）
            let (_, rid) = ref_slots[0];
            match self.session.doc.active_monkey().value_of(rid) {
                Some(GeoObject::Line(_)) | Some(GeoObject::Conic(_)) => DragMode::Param {
                    lit_slot: lit_slots[0],
                    ref_id: rid,
                },
                _ => return false,
            }
        } else {
            return false;
        };
        self.ui.drag = Some(DragState {
            id,
            mode,
            before: self.session.doc.clone(),
        });
        true
    }

    /// 拖拽进行中：按语义改中间表示里的字面量实参（下帧解算自动反映）。
    pub(crate) fn update_drag(
        &mut self,
        ndc: [f64; 2],
        viewport_pt: [f32; 2],
        viewport_px: [f32; 2],
    ) {
        let Some(drag) = self.ui.drag.as_ref() else {
            return;
        };
        let id = drag.id;
        let mode = drag.mode;
        let aspect = f64::from(viewport_px[0]) / f64::from(viewport_px[1]);
        let Some(view) = self.active_view() else {
            return;
        };

        match mode {
            DragMode::Free { homogeneous } => {
                if homogeneous {
                    let Some(([x, y, z], _)) = crate::gmk3_app::actions::point::free_point_snapped(
                        view,
                        ndc,
                        aspect,
                        viewport_pt,
                        viewport_px,
                        true,
                    ) else {
                        return;
                    };
                    let _ = self
                        .session
                        .doc
                        .active_monkey_mut()
                        .set_args(id, vec![Arg::Lit(x), Arg::Lit(y), Arg::Lit(z)]);
                } else {
                    let Some((wx, wy)) = query::world_at_ndc(view, ndc, aspect) else {
                        return;
                    };
                    let (x, y, _) = query::snap_point(view, wx, wy, aspect, viewport_px);
                    let _ = self
                        .session
                        .doc
                        .active_monkey_mut()
                        .set_args(id, vec![Arg::Lit(x), Arg::Lit(y)]);
                }
            }
            DragMode::Param { lit_slot, ref_id } => {
                let Some((wx, wy)) = query::world_at_ndc(view, ndc, aspect) else {
                    return;
                };
                // 参数 = 曲线上离鼠标位置最近的点的参数（全局最近点，跨分支可直接切换）
                let target = Dot::from_affine_f64(wx, wy);
                // 直线存线性参数 t；曲线存外层角度 θ（方法求值时再 tan 转发到内核）。
                let value = match self.session.doc.active_monkey().value_of(ref_id) {
                    Some(GeoObject::Line(l)) => l.param_of(&target),
                    Some(GeoObject::Conic(c)) => match nearest_theta(c, &target) {
                        Some(theta) => theta,
                        None => return,
                    },
                    _ => return,
                };
                if !value.is_finite() {
                    return;
                }
                let mut args = self
                    .session
                    .doc
                    .active_monkey()
                    .stmt_of(id)
                    .unwrap()
                    .args
                    .clone();
                args[lit_slot] = Arg::Lit(value);
                let _ = self.session.doc.active_monkey_mut().set_args(id, args);
            }
        }
    }

    // ------------------------------------------------------------------
    // 各面板：单一职责；`ui()` 只做组合
    // ------------------------------------------------------------------

    /// 构造等待点时解析鼠标位置的点预览（与点击解析共用 `point::preview`）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn resolve_point_preview(
        &self,
        ui: &egui::Ui,
        canvas_rect: egui::Rect,
        aspect: f64,
        viewport_pt: [f32; 2],
        viewport_px: [f32; 2],
        pointer_blocked: bool,
    ) -> Option<crate::gmk3_app::actions::point::PointPreview> {
        use crate::gmk3_app::actions::{Awaiting, LiteralFill};
        let awaiting = self.actions.awaiting();
        let is_point_pick = matches!(awaiting, Awaiting::Point | Awaiting::Ref(GeoKind::Dot));
        let is_literal_on_object = matches!(
            awaiting,
            Awaiting::Literal(LiteralFill::OnLine { .. })
                | Awaiting::Literal(LiteralFill::OnCurve { .. })
        );
        if !is_point_pick && !is_literal_on_object {
            return None;
        }
        if pointer_blocked {
            return None;
        }
        let Some(pos) = ui.input(|i| i.pointer.hover_pos()) else {
            return None;
        };
        if !canvas_rect.contains(pos) {
            return None;
        }
        let ndc = [
            ((pos.x - canvas_rect.center().x) / (0.5 * canvas_rect.width())) as f64,
            (-(pos.y - canvas_rect.center().y) / (0.5 * canvas_rect.height())) as f64,
        ];
        let monkey = self.session.doc.active_monkey();
        let view = self.active_view()?;
        if is_point_pick {
            crate::gmk3_app::actions::point::preview_with_staged(
                monkey,
                view,
                self.actions.staged_complex_point(),
                ndc,
                aspect,
                viewport_pt,
                viewport_px,
            )
        } else {
            crate::gmk3_app::actions::point::preview_literal(
                &self.actions,
                monkey,
                view,
                ndc,
                aspect,
            )
        }
    }

    /// 在鼠标位置绘制点预览虚影（点参数 / 线上参数 / 曲线参数）。
    pub(crate) fn draw_point_preview(
        &self,
        ui: &mut egui::Ui,
        canvas_rect: egui::Rect,
        aspect: f64,
        preview: Option<crate::gmk3_app::actions::point::PointPreview>,
    ) {
        let Some(view_data) = self.active_view() else {
            return;
        };
        if view_data.kind == ViewKind::Complex {
            self.draw_complex_point_preview(ui, canvas_rect, aspect, view_data, preview);
            return;
        }
        let Some(preview) = preview else {
            return;
        };
        let Some(screen) = dot_to_canvas_pos(view_data, canvas_rect, aspect, &preview.dot) else {
            return;
        };
        let pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or(screen);
        let monkey = self.session.doc.active_monkey();

        use crate::gmk3_app::actions::point::PointPreviewKind;

        let rgba32 = |c: [f32; 4]| {
            let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
            Color32::from_rgba_unmultiplied(f(c[0]), f(c[1]), f(c[2]), f(c[3]))
        };
        // 网格吸附 / 未吸附用网格色；吸附到对象则用该对象自身的色板颜色。
        let grid_color = rgba32(self.runtime.theme.canvas_colors().grid_major);
        let color = match preview.kind {
            PointPreviewKind::Free
            | PointPreviewKind::FreeGrid
            | PointPreviewKind::ComplexFree
            | PointPreviewKind::ComplexPartial => grid_color,
            PointPreviewKind::FreeHorizon => rgba32(self.runtime.theme.canvas_colors().horizon),
            _ => {
                let palette = preview
                    .source
                    .and_then(|id| monkey.style_of(id))
                    .map(|s| s.color)
                    .unwrap_or_default();
                crate::gmk3_app::components::colors::palette_color(palette, ui.visuals().dark_mode)
            }
        };
        let painter = ui.painter_at(canvas_rect);

        // 吸附到对象 / 网格时，从鼠标到实际落点画一条很淡的引导线。
        if preview.kind != PointPreviewKind::Free {
            let delta = screen - pos;
            if delta.length() > 3.0 {
                painter.line_segment([pos, screen], Stroke::new(0.8, color.gamma_multiply(0.30)));
            }
        }

        match preview.kind {
            PointPreviewKind::Existing => {
                painter.circle_stroke(screen, 10.0, Stroke::new(1.6, color));
            }
            PointPreviewKind::OnLine | PointPreviewKind::OnConic => {
                painter.circle_filled(screen, 4.0, color);
                painter.circle_stroke(screen, 8.0, Stroke::new(1.2, color.gamma_multiply(0.55)));
            }
            PointPreviewKind::FreeGrid => {
                let rect = egui::Rect::from_center_size(screen, vec2(9.0, 9.0));
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(1),
                    Stroke::new(1.4, color),
                    egui::StrokeKind::Inside,
                );
                painter.line_segment(
                    [screen + vec2(-7.0, 0.0), screen + vec2(7.0, 0.0)],
                    Stroke::new(1.0, color.gamma_multiply(0.65)),
                );
                painter.line_segment(
                    [screen + vec2(0.0, -7.0), screen + vec2(0.0, 7.0)],
                    Stroke::new(1.0, color.gamma_multiply(0.65)),
                );
            }
            PointPreviewKind::FreeHorizon => {
                painter.circle_stroke(screen, 4.5, Stroke::new(1.2, color));
                painter.line_segment(
                    [screen + vec2(-7.0, 0.0), screen + vec2(7.0, 0.0)],
                    Stroke::new(1.0, color.gamma_multiply(0.65)),
                );
            }
            PointPreviewKind::Free => {
                painter.circle_stroke(screen, 4.5, Stroke::new(1.2, color));
            }
            PointPreviewKind::ComplexFree | PointPreviewKind::ComplexPartial => {}
        }
    }
    /// 复仿射视图的点预览 / 两面暂存虚影绘制。
    fn draw_complex_point_preview(
        &self,
        ui: &mut egui::Ui,
        canvas_rect: egui::Rect,
        aspect: f64,
        view_data: &ViewData,
        preview: Option<crate::gmk3_app::actions::point::PointPreview>,
    ) {
        let ViewProjection::Complex(cam) = view_data.to_projection() else {
            return;
        };
        let painter = ui.painter_at(canvas_rect);
        let rgba32 = |c: [f32; 4]| {
            let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
            Color32::from_rgba_unmultiplied(f(c[0]), f(c[1]), f(c[2]), f(c[3]))
        };
        let grid_color = rgba32(self.runtime.theme.canvas_colors().grid_major);
        let accent = crate::gmk3_app::components::colors::palette(ui.visuals().dark_mode).primary;
        let to_pos = |ndc: [f64; 2]| -> egui::Pos2 {
            egui::pos2(
                canvas_rect.center().x + (ndc[0] as f32) * 0.5 * canvas_rect.width(),
                canvas_rect.center().y - (ndc[1] as f32) * 0.5 * canvas_rect.height(),
            )
        };
        let face_pos = |face: ComplexFace, va: f64, vb: f64| -> Option<egui::Pos2> {
            let [a, b] = cam.face_world_to_param(face, va, vb);
            if !a.is_finite() || !b.is_finite() {
                return None;
            }
            let local = ComplexCamera::face_local(face, a, b);
            let ndc = cam.local_to_ndc(local, aspect);
            (ndc[0].is_finite() && ndc[1].is_finite()).then(|| to_pos(ndc))
        };

        // 两面复面取点：首面点击留下的暂存虚影（持续显示直到完成/取消）。
        if let Some(staged) = self.actions.staged_complex_point()
            && let Some(pos) = face_pos(staged.face, staged.a, staged.b)
        {
            let c = accent.gamma_multiply(0.72);
            painter.circle_stroke(pos, 5.5, Stroke::new(1.4, c));
            painter.circle_filled(pos, 1.8, c);
            painter.line_segment(
                [pos + vec2(-8.0, 0.0), pos + vec2(8.0, 0.0)],
                Stroke::new(1.0, c.gamma_multiply(0.55)),
            );
            painter.line_segment(
                [pos + vec2(0.0, -8.0), pos + vec2(0.0, 8.0)],
                Stroke::new(1.0, c.gamma_multiply(0.55)),
            );
        }

        let Some(preview) = preview else {
            return;
        };
        let monkey = self.session.doc.active_monkey();
        let draw_projection = |pos: egui::Pos2, color: Color32, filled: bool| {
            if filled {
                painter.circle_filled(pos, 3.2, color.gamma_multiply(0.72));
            }
            painter.circle_stroke(pos, 5.0, Stroke::new(1.3, color));
        };

        // 复仿射预览：六实分量已知/部分已知的虚影。
        if let Some(cp) = preview.complex {
            if let Some(face) = cp.partial_face {
                let (va, vb) = match face {
                    ComplexFace::Real => (cp.values[0], cp.values[2]),
                    ComplexFace::X => (cp.values[0], cp.values[1]),
                    ComplexFace::Y => (cp.values[2], cp.values[3]),
                };
                if let Some(pos) = face_pos(face, va, vb) {
                    draw_projection(pos, grid_color, false);
                }
            } else {
                let dot = Dot::new(
                    crate::pakoo_forest::calc::Complex::new(cp.values[0], cp.values[1]),
                    crate::pakoo_forest::calc::Complex::new(cp.values[2], cp.values[3]),
                    crate::pakoo_forest::calc::Complex::new(cp.values[4], cp.values[5]),
                );
                if let Some(affine) = crate::view::complex::ComplexAffine::from_dot(&dot) {
                    let info = cam.project_point_info(affine, aspect);
                    let real = affine.is_real();
                    for (i, item) in info.into_iter().enumerate() {
                        if (real && i != 0) || (!real && i == 0) {
                            continue;
                        }
                        let Some((ndc, _)) = item else { continue };
                        if !ndc[0].is_finite() || !ndc[1].is_finite() {
                            continue;
                        }
                        draw_projection(to_pos(ndc), grid_color, true);
                    }
                }
            }
            return;
        }

        // 已有点 / 线上点 / 曲线上点：在复仿射视图的对应投影位置绘制高亮环。
        let palette_color = preview
            .source
            .and_then(|id| monkey.style_of(id))
            .map(|s| s.color)
            .unwrap_or_default();
        let color = crate::gmk3_app::components::colors::palette_color(
            palette_color,
            ui.visuals().dark_mode,
        );
        if preview.kind == crate::gmk3_app::actions::point::PointPreviewKind::Existing {
            if let Some(affine) = crate::view::complex::ComplexAffine::from_dot(&preview.dot) {
                let info = cam.project_point_info(affine, aspect);
                let real = affine.is_real();
                for (i, item) in info.into_iter().enumerate() {
                    if (real && i != 0) || (!real && i == 0) {
                        continue;
                    }
                    let Some((ndc, _)) = item else { continue };
                    if !ndc[0].is_finite() || !ndc[1].is_finite() {
                        continue;
                    }
                    painter.circle_stroke(to_pos(ndc), 10.0, Stroke::new(1.6, color));
                }
            }
            return;
        }
        if let Some(ndc) = view_data
            .to_projection()
            .world_dot_to_ndc(&preview.dot, aspect)
        {
            draw_projection(to_pos(ndc), color, true);
        }
    }

    /// 5. 中间画布区域（桌面端四周 9.6px 留白 = 原 8px 面板内边距 + 16px 的 2/5；竖屏无空隙贴合边缘）
    pub(crate) fn draw_canvas(
        &mut self,
        ui: &mut egui::Ui,
        is_portrait: bool,
        blocking_rect: Option<egui::Rect>,
    ) {
        const DESKTOP_CANVAS_MARGIN: f32 = 9.6;
        let canvas_rect = if is_portrait {
            ui.max_rect()
        } else {
            ui.available_rect_before_wrap()
                .shrink(DESKTOP_CANVAS_MARGIN)
        };
        self.ui.pending_point = None;
        if canvas_rect.width() <= 2.0 || canvas_rect.height() <= 2.0 {
            return;
        }

        let response = ui.allocate_rect(canvas_rect, egui::Sense::click_and_drag());

        let aspect = (canvas_rect.width() / canvas_rect.height()) as f64;
        let pos_to_ndc = |pos: egui::Pos2| -> [f64; 2] {
            let fx = ((pos.x - canvas_rect.center().x) / (0.5 * canvas_rect.width())) as f64;
            let fy = (-(pos.y - canvas_rect.center().y) / (0.5 * canvas_rect.height())) as f64;
            [fx, fy]
        };

        let pointer_blocked = blocking_rect
            .is_some_and(|r| ui.input(|i| i.pointer.latest_pos().is_some_and(|p| r.contains(p))));

        let ppp = ui.ctx().pixels_per_point();
        let viewport_px = [canvas_rect.width() * ppp, canvas_rect.height() * ppp];
        // 命中检测用逻辑尺寸（pt），与屏幕像素密度无关
        let viewport_pt = [canvas_rect.width(), canvas_rect.height()];
        self.ui.canvas_input = Some(CanvasInputSnapshot {
            rect: canvas_rect,
            viewport_pt,
            viewport_px,
        });

        // 1. 移动端多指手势（双指捏合缩放 + 双指拖动平移）
        let multi_touch = ui.input(|i| i.multi_touch());
        let multi_touch_active = match multi_touch {
            Some(mt)
                if mt.num_touches >= 2
                    && !blocking_rect
                        .is_some_and(|r| r.contains(mt.start_pos) || r.contains(mt.center_pos))
                    && (canvas_rect.contains(mt.start_pos)
                        || canvas_rect.contains(mt.center_pos)
                        || response.dragged()) =>
            {
                let dx_ndc = (mt.translation_delta.x / (0.5 * canvas_rect.width())) as f64;
                let dy_ndc = (-mt.translation_delta.y / (0.5 * canvas_rect.height())) as f64;
                let zoom = mt.zoom_delta as f64;
                let focus_ndc = pos_to_ndc(mt.center_pos);
                if let Some(view) = self.active_view_mut() {
                    view.with_projection(|proj| {
                        if dx_ndc.abs() > 0.0 || dy_ndc.abs() > 0.0 {
                            proj.pan_by_ndc_delta(dx_ndc, dy_ndc, aspect);
                        }
                        if zoom.is_finite() && zoom > 0.0 && (zoom - 1.0).abs() > 1e-5 {
                            proj.zoom_by_at_ndc(zoom, focus_ndc, aspect);
                        }
                    });
                }
                true
            }
            _ => false,
        };

        // 2. 点击选中 / 拖拽对象（在视角操作之前处理；拖拽点时屏蔽平移/倾斜）
        if !multi_touch_active && !pointer_blocked {
            if response.clicked_by(egui::PointerButton::Primary) {
                if let Some(ndc) = response.interact_pointer_pos().map(pos_to_ndc) {
                    if self.actions.is_busy() {
                        self.queue_command(AppCommand::ConstructionClick {
                            ndc,
                            viewport_pt,
                            viewport_px,
                        });
                    } else {
                        let picked = self.active_view().and_then(|view| {
                            query::pick(
                                self.session.doc.active_monkey(),
                                view,
                                viewport_pt,
                                ndc,
                                None,
                            )
                        });
                        match picked {
                            Some(id) => self.actions.select(id),
                            None => self.actions.select_none(),
                        }
                    }
                }
            }
            if response.drag_started_by(egui::PointerButton::Primary) && !self.actions.is_busy() {
                if let Some(ndc) = response.interact_pointer_pos().map(pos_to_ndc) {
                    let _ = self.try_start_drag(ndc, viewport_pt);
                }
            }
            // 拖拽更新在下一帧解算前由 `tick_active_drag` 处理，保证本帧只解算一次。
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                if let Some(drag) = self.ui.drag.take() {
                    self.record_document_edit(drag.before, "移动点");
                }
            }
        }

        // 3. 双击倾斜键：视角矩阵插值动画复位（回到仿射视角）
        //    交换左右键后为左键双击；触屏时 egui 把触摸映射为主键，
        //    因此交换后触屏双击（双点）即复位。
        let (pan_btn, tilt_btn) = if self.runtime.swap_buttons {
            (egui::PointerButton::Secondary, egui::PointerButton::Primary)
        } else {
            (egui::PointerButton::Primary, egui::PointerButton::Secondary)
        };
        let is_complex = self
            .active_view()
            .is_some_and(|v| v.kind == ViewKind::Complex);
        // 复仿射视图拖动交互：
        // - 旋转只由 tilt_btn 触发（默认右键；交换左右键后为左键），方向相对旧有限版反向；
        // - pan_btn（默认左键）在可见墙面内拖动平移，不触发旋转；
        // - 旋转拖动受三面墙角保护；松手若压入保护带则回弹到保护极限。
        if is_complex && !multi_touch_active && !pointer_blocked {
            let started_primary = response.drag_started_by(egui::PointerButton::Primary);
            let started_secondary = response.drag_started_by(egui::PointerButton::Secondary);
            if started_primary || started_secondary {
                let btn = if started_primary {
                    egui::PointerButton::Primary
                } else {
                    egui::PointerButton::Secondary
                };
                let mode = if btn == tilt_btn {
                    Some(ComplexDragMode::Rotate)
                } else if btn == pan_btn {
                    response.interact_pointer_pos().and_then(|pos| {
                        let ndc = pos_to_ndc(pos);
                        self.active_view()
                            .and_then(|view| match view.to_projection() {
                                ViewProjection::Complex(cam) => cam
                                    .face_at_ndc(ndc, aspect)
                                    .map(|(face, _)| ComplexDragMode::Pan(face)),
                                _ => None,
                            })
                    })
                } else {
                    None
                };
                if mode.is_some() {
                    self.cancel_view_anim();
                }
                self.ui.complex_drag = mode;
            }
            if response.dragged_by(egui::PointerButton::Primary)
                || response.dragged_by(egui::PointerButton::Secondary)
            {
                let delta = response.drag_delta();
                let dx_ndc = (delta.x / (0.5 * canvas_rect.width())) as f64;
                let dy_ndc = (-delta.y / (0.5 * canvas_rect.height())) as f64;
                if let Some(mode) = self.ui.complex_drag {
                    if let Some(view) = self.active_view_mut() {
                        view.with_projection(|proj| {
                            if let ViewProjection::Complex(cam) = proj {
                                match mode {
                                    ComplexDragMode::Rotate => {
                                        cam.orbit_by_ndc_delta(dx_ndc, dy_ndc);
                                    }
                                    ComplexDragMode::Pan(face) => {
                                        cam.pan_face(face, dx_ndc, dy_ndc, aspect);
                                    }
                                }
                            }
                        });
                    }
                }
            }
            let any_down = ui.input(|i| i.pointer.primary_down() || i.pointer.secondary_down());
            let stopped = response.drag_stopped_by(egui::PointerButton::Primary)
                || response.drag_stopped_by(egui::PointerButton::Secondary)
                || !any_down;
            if stopped {
                let was_rotate = matches!(self.ui.complex_drag, Some(ComplexDragMode::Rotate));
                self.ui.complex_drag = None;
                if was_rotate {
                    self.animate_complex_springback();
                }
            }
        }
        if !multi_touch_active && !pointer_blocked && response.double_clicked_by(tilt_btn) {
            match self.active_view().map(|v| v.kind) {
                Some(ViewKind::Projective) => {
                    self.animate_proj_matrix_to(Mat3F64::IDENTITY);
                }
                Some(ViewKind::Compact) => self.animate_compact_reset(),
                Some(ViewKind::Complex) => {
                    self.animate_complex_preset(None);
                }
                None => {}
            }
        }
        // 4. 拖动倾斜键：转动射影视角（直接更新 proj_matrix，并取消进行中的动画）
        else if !multi_touch_active
            && !pointer_blocked
            && !is_complex
            && self.ui.drag.is_none()
            && response.dragged_by(tilt_btn)
        {
            self.cancel_view_anim();
            let delta = response.drag_delta();
            let dx_ndc = (2.6 * delta.x / (0.5 * canvas_rect.width())) as f64;
            let dy_ndc = (2.6 * (-delta.y) / (0.5 * canvas_rect.height())) as f64;
            if let Some(view) = self.active_view_mut() {
                view.with_projection(|proj| match proj {
                    ViewProjection::Projective(cam) => {
                        cam.tilt_by_ndc_delta(dx_ndc, dy_ndc, aspect)
                    }
                    ViewProjection::Compact(cam) => {
                        // 屏幕拖动方向与半球法向的轨道旋转方向相反，视觉上才“跟着手走”。
                        cam.rotate_trackball_by_ndc_delta(-dx_ndc * 0.2, -dy_ndc * 0.2, aspect)
                    }
                    ViewProjection::Complex(cam) => {
                        cam.orbit_by_ndc_delta(dx_ndc, dy_ndc);
                    }
                });
            }
        }
        // 5. 拖动平移键 / 中键：平移画布（屏蔽双指期间及刚抬起一指的过渡帧）
        else if !multi_touch_active
            && !self.ui.was_multi_touch
            && !pointer_blocked
            && !is_complex
            && self.ui.drag.is_none()
            && (response.dragged_by(pan_btn) || response.dragged_by(egui::PointerButton::Middle))
        {
            let delta = response.drag_delta();
            let dx_ndc = (delta.x / (0.5 * canvas_rect.width())) as f64;
            let dy_ndc = (-delta.y / (0.5 * canvas_rect.height())) as f64;
            if let Some(view) = self.active_view_mut() {
                view.with_projection(|proj| proj.pan_by_ndc_delta(dx_ndc, dy_ndc, aspect));
            }
        }

        self.ui.was_multi_touch = multi_touch_active;

        // 6. 桌面端滚轮 / 笔记本触控板缩放（以光标为中心）
        if !multi_touch_active && !pointer_blocked && response.hovered() {
            let (scroll, pinch_zoom, hover_pos, shift) = ui.input(|i| {
                (
                    i.smooth_scroll_delta,
                    i.zoom_delta(),
                    i.pointer.hover_pos(),
                    i.modifiers.shift,
                )
            });
            let scroll_y = scroll.y;
            // 部分平台 Shift+滚轮会把纵向增量换成横向，取绝对值大的分量。
            let shift_scroll = if scroll.x.abs() > scroll.y.abs() {
                scroll.x
            } else {
                scroll.y
            };
            let focus_ndc = hover_pos.map(pos_to_ndc).unwrap_or([0.0, 0.0]);
            let shortcuts_enabled = !self.actions.is_busy()
                && self.ui.dsl_dialog.is_none()
                && self.ui.delete_confirm.is_none();

            if shift && shortcuts_enabled && shift_scroll.abs() > 0.0 {
                // Shift+滚轮：选中对象调粗细；选中画布绕鼠标旋转。
                if let Some(id) = self.actions.selected() {
                    self.adjust_width_scroll(id, shift_scroll);
                } else {
                    self.cancel_view_anim();
                    if let Some(view) = self.active_view_mut() {
                        view.with_projection(|proj| match proj {
                            ViewProjection::Projective(cam) => {
                                cam.rotate_by_ndc(shift_scroll as f64 * 0.002, focus_ndc, aspect)
                            }
                            ViewProjection::Compact(cam) => {
                                cam.rotate_disk(shift_scroll as f64 * 0.002)
                            }
                            ViewProjection::Complex(cam) => {
                                cam.orbit_by_ndc_delta(shift_scroll as f64 * 0.002, 0.0);
                                cam.rot = cam.protected_rotation();
                            }
                        });
                    }
                }
            } else if scroll_y.abs() > 0.0 {
                let factor = (scroll_y as f64 * 0.002).exp();
                if let Some(view) = self.active_view_mut() {
                    if view.kind == ViewKind::Complex {
                        if let Some(pos) = hover_pos {
                            let ndc = pos_to_ndc(pos);
                            view.with_projection(|proj| {
                                if let ViewProjection::Complex(cam) = proj {
                                    if let Some((face, _)) = cam.face_at_ndc(ndc, aspect) {
                                        cam.zoom_face(face, factor, ndc, aspect);
                                    }
                                }
                            });
                        }
                    } else {
                        view.with_projection(|proj| proj.zoom_by_at_ndc(factor, focus_ndc, aspect));
                    }
                }
            } else if pinch_zoom > 0.0 && (pinch_zoom - 1.0).abs() > 1e-5 {
                if let Some(view) = self.active_view_mut() {
                    if view.kind == ViewKind::Complex {
                        view.with_projection(|proj| {
                            if let ViewProjection::Complex(cam) = proj {
                                if let Some((face, _)) = cam.face_at_ndc(focus_ndc, aspect) {
                                    cam.zoom_face(face, pinch_zoom as f64, focus_ndc, aspect);
                                }
                            }
                        });
                    } else {
                        view.with_projection(|proj| {
                            proj.zoom_by_at_ndc(pinch_zoom as f64, focus_ndc, aspect)
                        });
                    }
                }
            }
        }

        // 每帧唯一解算已在 `ui()` 提交阶段完成；拖动更新由 `tick_active_drag` 在解算前应用，
        // 这里只读取已解算快照并派生场景。
        let style = FrameStyle::from_theme(self.runtime.theme.id(), self.runtime.line_style);
        let t = self.runtime.time_sec;
        self.tick_view_anim();

        // 点参数 / 线上参数的实时点预览（供待定条与临时预览对象共用）。
        let point_preview = self.resolve_point_preview(
            ui,
            canvas_rect,
            aspect,
            viewport_pt,
            viewport_px,
            pointer_blocked,
        );
        self.ui.pending_point = point_preview;

        // 等待非点对象参数时：鼠标贴近候选对象按选中高亮（与点击同一拾取规则）。
        let hovered_candidate = if multi_touch_active
            || pointer_blocked
            || self.ui.drag.is_some()
            || !response.hovered()
            || ui.input(|i| i.pointer.any_down())
        {
            None
        } else {
            ui.input(|i| i.pointer.hover_pos())
                .filter(|pos| canvas_rect.contains(*pos))
                .and_then(|pos| {
                    let ndc = pos_to_ndc(pos);
                    let view = self.active_view()?;
                    self.actions.hover_candidate(
                        self.session.doc.active_monkey(),
                        view,
                        viewport_pt,
                        ndc,
                    )
                })
        };
        // 只剩最后一个参数时：用实时预览值求值临时预览对象（不写 IR）。
        let pending_preview = self.actions.pending_preview(
            self.session.doc.active_monkey(),
            t,
            point_preview,
            hovered_candidate,
        );
        let view_state = self.actions.view_state_with_hover(hovered_candidate);
        // 本帧解算已在 ui() 的提交阶段完成；这里只消费已解算快照。
        let geometry = self.session.doc.active_geometry();
        let Some(view_data) = geometry.views.active_view() else {
            return;
        };
        let previews = pending_preview.as_deref().unwrap_or(&[]);
        crate::scene::build_into(
            &mut self.scene,
            &SceneInput {
                monkey: &geometry.monkey,
                view: view_data,
                viewport_px,
                pixels_per_point: ppp,
                style,
                state: &view_state,
                previews,
                time: t,
            },
        );

        // 黑底 + wgpu 绘制回调 + 坐标文字 + 细框线
        let colors = style.colors;
        let painter = ui.painter_at(canvas_rect);
        painter.rect_filled(
            canvas_rect,
            0.0,
            egui::Color32::from_rgb(
                (colors.background[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                (colors.background[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                (colors.background[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            ),
        );

        let draw_data = crate::canvas::prepare::prepare_draw_data(
            &self.scene,
            view_data,
            &style,
            viewport_px,
            ppp,
        );

        painter.add(egui_wgpu::Callback::new_paint_callback(
            canvas_rect,
            CanvasCallback { data: draw_data },
        ));

        let labels: &[CanvasLabel] = &self.scene.labels;
        draw_canvas_labels(&painter, canvas_rect, labels);

        // 构造等待点时：鼠标位置的预览虚影（吸附对象 / 网格的视觉反馈）。
        self.draw_point_preview(ui, canvas_rect, aspect, point_preview);

        if !is_portrait {
            painter.rect_stroke(
                canvas_rect,
                0.0,
                Stroke::new(1.0, egui::Color32::from_gray(colors.border_gray)),
                egui::StrokeKind::Inside,
            );

            // 桌面待定条：画布右上角浮动卡片。
            if self.actions.is_busy() {
                let ctx = ui.ctx().clone();
                egui::Area::new(egui::Id::unique("desktop_pending_bar"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(canvas_rect.right_top() + vec2(-12.0, 12.0))
                    .pivot(egui::Align2::RIGHT_TOP)
                    .show(&ctx, |ui| {
                        let resp = crate::gmk3_app::actions::render::pending_frame(ui)
                            .show(ui, |ui| {
                                crate::gmk3_app::actions::render::pending_bar(
                                    ui,
                                    &mut self.actions,
                                    self.session.doc.active_monkey(),
                                    self.runtime.lang,
                                    false,
                                    self.ui.pending_point,
                                )
                            })
                            .inner;
                        if resp.cancel {
                            self.queue_command(AppCommand::CancelConstruction);
                        } else if resp.commit {
                            self.queue_command(AppCommand::ConstructionCommit);
                        } else if let Some(slot) = resp.rewind {
                            self.queue_command(AppCommand::ConstructionRewind(slot));
                        }
                        if let Some(method) = resp.wiki_method {
                            self.open_method_wiki(method);
                        }
                    });
            }
        }
    }

    /// 构造中处理一次画布点击。
    pub(crate) fn handle_construction_click(
        &mut self,
        ndc: [f64; 2],
        viewport_pt: [f32; 2],
        viewport_px: [f32; 2],
    ) {
        let aspect = f64::from(viewport_px[0]) / f64::from(viewport_px[1]);
        let geometry = self.session.doc.active_geometry_mut();
        let Some(view) = geometry.views.active_view() else {
            return;
        };
        let _ = crate::gmk3_app::actions::point::handle_click(
            &mut self.actions,
            &mut geometry.monkey,
            view,
            ndc,
            aspect,
            viewport_pt,
            viewport_px,
        );
        self.finish_construction_if_done();
    }

    // ------------------------------------------------------------------
    // 竖屏专属：下方窄条选择栏 + 向上展开的动画覆盖面板
    // ------------------------------------------------------------------
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::model::ViewData;

    fn app_with_doc(dsl: &str) -> Gmk3App {
        Gmk3App {
            scene: SceneFrame::new(),
            session: DocumentSession::new(
                crate::document::Document::from_dsl(dsl).expect("测试文档解析"),
            ),
            actions: ActionManager::new(),
            ui: UiState::default(),
            runtime: RuntimeState::new(crate::gmk3_app::theme::Theme::GruvboxDay, Lang::Zh),
            export: ExportState::new(None, None),
        }
    }

    #[test]
    fn xyz_free_point_drag_writes_homogeneous_args_and_snaps_horizon() {
        let mut app = app_with_doc("// gmk3 0.0.5\n[geometry]\na: d_xyz_f_f_f 0 0 1\n");
        app.solve_frame();
        let id = app.session.doc.active_monkey().id_of("a").unwrap();
        let vp = [800.0_f32, 600.0_f32];
        let aspect = 4.0 / 3.0;
        let inf = Dot::from_f64s(0.0, 1.0, 0.0);
        let horizon = {
            let view = app
                .session
                .doc
                .active_views_mut()
                .active_view_mut()
                .unwrap();
            view.proj_matrix = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.5, 1.0]];
            view.to_projection().world_dot_to_ndc(&inf, aspect).unwrap()
        };
        assert!(app.try_start_drag([0.0, 0.0], vp), "原点应可开始拖拽");
        let near = [horizon[0], horizon[1] - 4.0 * 2.0 / f64::from(vp[1])];
        app.update_drag(near, vp, vp);
        let args = app
            .session
            .doc
            .active_monkey()
            .stmt_of(id)
            .unwrap()
            .args
            .clone();
        assert_eq!(args.len(), 3, "齐次自由点拖拽应保持三个分量：{args:?}");
        assert!(matches!(args[2], Arg::Lit(z) if z == 0.0), "{args:?}");
        assert!(
            matches!(args[1], Arg::Lit(y) if (y - 1.0).abs() < 1e-6),
            "{args:?}"
        );

        // 拖回视口中心恢复为有限点 z=1
        app.update_drag([0.0, 0.0], vp, vp);
        let args = app
            .session
            .doc
            .active_monkey()
            .stmt_of(id)
            .unwrap()
            .args
            .clone();
        assert_eq!(args.len(), 3);
        assert!(matches!(args[2], Arg::Lit(z) if z == 1.0), "{args:?}");
    }

    #[test]
    fn legacy_xy_free_point_drag_keeps_two_args() {
        let mut app = app_with_doc("// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n");
        app.solve_frame();
        let id = app.session.doc.active_monkey().id_of("a").unwrap();
        let vp = [800.0_f32, 600.0_f32];
        assert!(app.try_start_drag([0.0, 0.0], vp));
        app.update_drag([0.25, 0.25], vp, vp);
        let args = app
            .session
            .doc
            .active_monkey()
            .stmt_of(id)
            .unwrap()
            .args
            .clone();
        assert_eq!(args.len(), 2, "旧 d_xy_f_f 拖拽保持两参数：{args:?}");
    }

    #[test]
    fn dot_projects_to_canvas_center() {
        let view = ViewData::default();
        let rect = eframe::egui::Rect::from_min_size(
            eframe::egui::pos2(0.0, 0.0),
            eframe::egui::vec2(800.0, 600.0),
        );
        let dot = crate::pakoo_forest::geo::Dot::from_affine_f64(0.0, 0.0);
        let pos = super::dot_to_canvas_pos(&view, rect, 4.0 / 3.0, &dot).expect("原点可投影");
        assert!((pos - rect.center()).length() < 1e-3);
    }
}
