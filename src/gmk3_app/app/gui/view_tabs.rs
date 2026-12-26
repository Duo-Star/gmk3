//! 画布属性栏中的视图列表：默认折叠，展开后纵向排列，支持切换/新建/克隆/重命名/关闭。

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
        let active_text = crate::gmk3_app::components::colors::mix(
            accent,
            pal.on_primary_container,
            0.45,
        );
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
                .add_enabled(can_close, egui::Button::new(Text::Close.text(self.runtime.lang)))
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

    /// 画布属性栏的「视图」区：默认折叠，只显示当前视图名称；展开后纵向列出全部视图。
    pub(crate) fn draw_view_list(&mut self, ui: &mut egui::Ui) {
        let lang = self.runtime.lang;
        let width = ui.available_width().max(96.0);
        let expanded = self.ui.view_list_expanded;

        // 折叠头：标题 + 展开/折叠箭头；点击整行切换。
        let (rect, resp) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
        if ui.is_rect_visible(rect) {
            let pal = crate::gmk3_app::components::colors::palette(ui.visuals().dark_mode);
            if resp.hovered() {
                ui.painter().rect_filled(
                    rect,
                    egui::CornerRadius::same(6),
                    crate::gmk3_app::components::colors::with_alpha(
                        pal.on_surface,
                        crate::gmk3_app::components::colors::STATE_HOVER_OPACITY,
                    ),
                );
            }
            ui.painter().text(
                egui::pos2(rect.left() + 2.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                Text::ViewSection.text(lang),
                egui::FontId::proportional(13.0),
                ui.visuals().text_color(),
            );
            ui.painter().text(
                egui::pos2(rect.right() - 2.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                if expanded { "▾" } else { "▸" },
                egui::FontId::proportional(11.0),
                ui.visuals().weak_text_color(),
            );
        }
        if resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.ui.view_list_expanded = !expanded;
        }
        let expanded = self.ui.view_list_expanded;

        if !expanded {
            if let Some(view) = self.session.doc.active_views().active_view() {
                let kind = match view.kind {
                    ViewKind::Projective => Text::ViewProjective.text(lang),
                    ViewKind::Compact => Text::ViewCompact.text(lang),
                };
                ui.label(egui::RichText::new(kind).strong());
            }
        } else {
            let mut switch = None;
            let mut clone = None;
            let mut close = None;
            let mut rename = None;
            let mut add_kind: Option<ViewKind> = None;

            ui.add_space(2.0);
            for idx in 0..self.session.doc.active_views().views.len() {
                if let Some(action) = self.draw_view_row(ui, idx) {
                    match action {
                        PageRowAction::Switch => switch = Some(idx),
                        PageRowAction::Clone => clone = Some(idx),
                        PageRowAction::Rename => rename = Some(idx),
                        PageRowAction::Close => close = Some(idx),
                    }
                }
            }
            ui.add_space(2.0);

            // 新建视图行：点击展开菜单选择平面 / 压缩视图。
            let (plus_rect, plus) =
                ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
            if ui.is_rect_visible(plus_rect) {
                let pal =
                    crate::gmk3_app::components::colors::palette(ui.visuals().dark_mode);
                if plus.hovered() {
                    ui.painter().rect_filled(
                        plus_rect,
                        egui::CornerRadius::same(7),
                        ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.45),
                    );
                }
                let color = if plus.hovered() {
                    pal.primary
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.painter().text(
                    egui::pos2(plus_rect.left() + 8.0, plus_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    "+",
                    egui::FontId::proportional(16.0),
                    color,
                );
                ui.painter().text(
                    egui::pos2(plus_rect.left() + 24.0, plus_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    Text::NewViewHint.text(lang),
                    egui::FontId::proportional(12.5),
                    color,
                );
            }
            let plus = plus.on_hover_cursor(egui::CursorIcon::PointingHand);
            egui::Popup::menu(&plus).show(|ui| {
                if ui.button(Text::ViewProjective.text(lang)).clicked() {
                    add_kind = Some(ViewKind::Projective);
                    ui.close();
                }
                if ui.button(Text::ViewCompact.text(lang)).clicked() {
                    add_kind = Some(ViewKind::Compact);
                    ui.close();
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
        }
        ui.separator();
    }
}
