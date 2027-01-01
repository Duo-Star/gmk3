//! 画布属性栏中的视图列表：直接纵向排列；超过 3 项时局部滚动，
//! 支持切换/新建/克隆/重命名/关闭。

use super::super::*;

impl Gmk3App {
    /// 单个纵向视图行：名称 + 内嵌关闭键；右键菜单克隆/重命名/关闭。
    ///
    /// 只剩最后一个视图时关闭键仍然显示，但淡化且不可点击。
    fn draw_view_row(&self, ui: &mut egui::Ui, idx: usize) -> Option<PageRowAction> {
        let can_close = self.session.doc.active_views().views.len() > 1;
        let active = self.session.doc.active_views().active == Some(idx);
        let name = self.view_display_name(idx);
        let full_w = ui.available_width().max(96.0);
        let (outer, _) = ui.allocate_exact_size(vec2(full_w, 30.0), Sense::hover());
        if !ui.is_rect_visible(outer) {
            return None;
        }
        let row = outer.shrink2(vec2(0.0, 1.0));
        let pal = crate::gmk3_app::components::colors::palette(ui.visuals().dark_mode);
        let accent = pal.primary;
        let close_rect = egui::Rect::from_center_size(
            egui::pos2(row.right() - 12.0, row.center().y),
            egui::vec2(20.0, 20.0),
        );
        let main_rect =
            egui::Rect::from_min_max(row.min, egui::pos2(close_rect.left(), row.bottom()));
        let main_resp = ui.interact(
            main_rect,
            ui.scope_id().with(("view_list_row", idx)),
            Sense::click(),
        );
        let close_resp = ui.interact(
            close_rect,
            ui.scope_id().with(("view_list_close", idx)),
            if can_close {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let close_resp = if can_close {
            close_resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            close_resp
        };

        let painter = ui.painter();
        if active {
            painter.rect_filled(
                row,
                egui::CornerRadius::same(7),
                crate::gmk3_app::components::colors::with_alpha(accent, 0.18),
            );
        } else if main_resp.hovered() {
            painter.rect_filled(
                row,
                egui::CornerRadius::same(7),
                ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.45),
            );
        }
        let weak = ui.visuals().weak_text_color();
        let active_text =
            crate::gmk3_app::components::colors::mix(accent, pal.on_primary_container, 0.45);
        painter.text(
            egui::pos2(row.left() + 8.0, row.center().y),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(13.0),
            if active { active_text } else { weak },
        );
        if can_close && close_resp.hovered() {
            painter.circle_filled(close_rect.center(), 9.0, accent.gamma_multiply(0.12));
        }
        let x_color = if !can_close {
            weak.gamma_multiply(0.35)
        } else if close_resp.hovered() {
            accent
        } else {
            weak
        };
        painter.text(
            close_rect.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            egui::FontId::proportional(14.0),
            x_color,
        );

        let mut action = main_resp.clicked().then_some(PageRowAction::Switch);
        main_resp.context_menu(|ui| {
            if ui.button(Text::Clone.text(self.runtime.lang)).clicked() {
                action = Some(PageRowAction::Clone);
                ui.close();
            }
            if ui.button(Text::Rename.text(self.runtime.lang)).clicked() {
                action = Some(PageRowAction::Rename);
                ui.close();
            }
            if ui
                .add_enabled(
                    can_close,
                    egui::Button::new(Text::Close.text(self.runtime.lang)),
                )
                .clicked()
            {
                action = Some(PageRowAction::Close);
                ui.close();
            }
        });
        if can_close && close_resp.clicked() {
            action = Some(PageRowAction::Close);
        }
        action
    }

    /// 画布属性栏的「视图」区：标题右侧是新建平面/压缩/复仿射视图按钮；
    /// 下方直接纵列视图行，超过 3 项时只滚动该列表。
    pub(crate) fn draw_view_list(&mut self, ui: &mut egui::Ui) {
        const ROW_H: f32 = 30.0;
        const ROW_GAP: f32 = 2.0;
        const VISIBLE_ROWS: f32 = 3.0;
        const ADDBTN_W: f32 = 22.0;
        const ADDBTN_H: f32 = 24.0;
        const ADDBTN_GAP: f32 = 3.0;

        let lang = self.runtime.lang;
        let width = ui.available_width().max(96.0);
        let mut add_kind: Option<ViewKind> = None;

        // 标题行：左侧「视图」，右侧靠右四个新建按钮（平面 / 压缩 / 复仿射 / 无限复仿射 A）。
        let (header_rect, _) = ui.allocate_exact_size(vec2(width, 26.0), Sense::hover());
        let pal = crate::gmk3_app::components::colors::palette(ui.visuals().dark_mode);
        let complex_inf_rect = egui::Rect::from_min_size(
            egui::pos2(
                header_rect.right() - ADDBTN_W,
                header_rect.center().y - ADDBTN_H * 0.5,
            ),
            vec2(ADDBTN_W, ADDBTN_H),
        );
        let complex_rect = egui::Rect::from_min_size(
            egui::pos2(
                complex_inf_rect.left() - ADDBTN_GAP - ADDBTN_W,
                header_rect.center().y - ADDBTN_H * 0.5,
            ),
            vec2(ADDBTN_W, ADDBTN_H),
        );
        let compact_rect = egui::Rect::from_min_size(
            egui::pos2(
                complex_rect.left() - ADDBTN_GAP - ADDBTN_W,
                header_rect.center().y - ADDBTN_H * 0.5,
            ),
            vec2(ADDBTN_W, ADDBTN_H),
        );
        let plane_rect = egui::Rect::from_min_size(
            egui::pos2(
                compact_rect.left() - ADDBTN_GAP - ADDBTN_W,
                header_rect.center().y - ADDBTN_H * 0.5,
            ),
            vec2(ADDBTN_W, ADDBTN_H),
        );
        let plane_resp = ui
            .interact(
                plane_rect,
                ui.scope_id().with("view_add_plane"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(Text::AddViewProjective.text(lang));
        let compact_resp = ui
            .interact(
                compact_rect,
                ui.scope_id().with("view_add_compact"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(Text::AddViewCompact.text(lang));
        let complex_resp = ui
            .interact(
                complex_rect,
                ui.scope_id().with("view_add_complex"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(Text::AddViewComplex.text(lang));
        let complex_inf_resp = ui
            .interact(
                complex_inf_rect,
                ui.scope_id().with("view_add_complex_infinite"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(Text::AddViewComplexInfinite.text(lang));
        if ui.is_rect_visible(header_rect) {
            let painter = ui.painter();
            painter.text(
                egui::pos2(header_rect.left() + 2.0, header_rect.center().y),
                egui::Align2::LEFT_CENTER,
                Text::ViewSection.text(lang),
                egui::FontId::proportional(13.0),
                ui.visuals().text_color(),
            );
            for (rect, resp, kind) in [
                (plane_rect, &plane_resp, ViewKind::Projective),
                (compact_rect, &compact_resp, ViewKind::Compact),
                (complex_rect, &complex_resp, ViewKind::Complex),
                (
                    complex_inf_rect,
                    &complex_inf_resp,
                    ViewKind::ComplexInfiniteA,
                ),
            ] {
                if resp.hovered() {
                    painter.rect_filled(
                        rect,
                        egui::CornerRadius::same(6),
                        crate::gmk3_app::components::colors::with_alpha(
                            pal.primary,
                            crate::gmk3_app::components::colors::STATE_HOVER_OPACITY,
                        ),
                    );
                }
                let color = if resp.hovered() {
                    pal.primary
                } else {
                    ui.visuals().weak_text_color()
                };
                draw_new_view_icon(painter, rect.center(), color, kind);
            }
        }
        if plane_resp.clicked() {
            add_kind = Some(ViewKind::Projective);
        }
        if compact_resp.clicked() {
            add_kind = Some(ViewKind::Compact);
        }
        if complex_resp.clicked() {
            add_kind = Some(ViewKind::Complex);
        }
        if complex_inf_resp.clicked() {
            add_kind = Some(ViewKind::ComplexInfiniteA);
        }

        ui.add_space(2.0);
        let mut switch = None;
        let mut clone = None;
        let mut close = None;
        let mut rename = None;
        let view_count = self.session.doc.active_views().views.len();
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        egui::ScrollArea::vertical()
            .id_salt("properties_view_list_scroll")
            .max_height(ROW_H * VISIBLE_ROWS + ROW_GAP * (VISIBLE_ROWS - 1.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for idx in 0..view_count {
                    if let Some(action) = self.draw_view_row(ui, idx) {
                        match action {
                            PageRowAction::Switch => switch = Some(idx),
                            PageRowAction::Clone => clone = Some(idx),
                            PageRowAction::Rename => rename = Some(idx),
                            PageRowAction::Close => close = Some(idx),
                        }
                    }
                }
            });

        if let Some(kind) = add_kind {
            self.add_view(kind);
        }
        if let Some(idx) = clone {
            self.clone_view(idx);
        }
        if let Some(idx) = rename {
            let current = self.session.doc.active_views().views[idx]
                .name
                .clone()
                .unwrap_or_else(|| self.view_display_name(idx));
            self.ui.view_rename = Some((
                self.session.doc.active_geometry_name().to_owned(),
                idx,
                current,
            ));
        }
        if let Some(idx) = close {
            self.close_view(idx);
        }
        if let Some(idx) = switch {
            self.switch_view(idx);
        }
        ui.separator();
    }
}

/// 新建视图按钮图标：平面视图为圆角正方形 + 中心加号，压缩视图为圆 + 中心加号，
/// 复仿射视图为简单正方体（三面可见框架，无中心加号）。
fn draw_new_view_icon(
    painter: &egui::Painter,
    center: egui::Pos2,
    color: egui::Color32,
    kind: ViewKind,
) {
    let stroke = egui::Stroke::new(1.25, color);
    if kind == ViewKind::Compact {
        painter.circle_stroke(center, 7.5, stroke);
    } else if matches!(kind, ViewKind::Complex | ViewKind::ComplexInfiniteA) {
        let r = 6.5;
        let p = |angle: f32| {
            let rad = angle.to_radians();
            egui::pos2(center.x + r * rad.cos(), center.y + r * rad.sin())
        };
        let pts = [p(30.0), p(90.0), p(150.0), p(210.0), p(270.0), p(330.0)];
        for i in 0..6 {
            painter.line_segment([pts[i], pts[(i + 1) % 6]], stroke);
        }
        for idx in [1usize, 3, 5] {
            painter.line_segment([center, pts[idx]], stroke);
        }
        if kind == ViewKind::ComplexInfiniteA {
            // 无限 A：向三个方向伸出短射线，表示无限墙面。
            let dirs = [(-1.0_f32, 0.0_f32), (0.0, 1.0), (1.0, 0.0)];
            for (dx, dy) in dirs {
                let start = egui::pos2(center.x + dx * 6.0, center.y + dy * 6.0);
                let end = egui::pos2(center.x + dx * 9.5, center.y + dy * 9.5);
                painter.line_segment([start, end], stroke);
            }
        }
    } else {
        let rect = egui::Rect::from_center_size(center, vec2(15.0, 15.0));
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(3),
            stroke,
            egui::StrokeKind::Inside,
        );
    }
    if matches!(kind, ViewKind::Complex | ViewKind::ComplexInfiniteA) {
        // 复仿射视图：只画三面可见的简单正方体，不加中心加号。
        return;
    }
    let arm = 3.5;
    painter.line_segment(
        [
            egui::pos2(center.x - arm, center.y),
            egui::pos2(center.x + arm, center.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x, center.y - arm),
            egui::pos2(center.x, center.y + arm),
        ],
        stroke,
    );
}
