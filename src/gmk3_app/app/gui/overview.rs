//! 总览页：标题 / 副标题 / 注解的原地编辑。

use super::super::*;
use super::widgets::page_text_field;

impl Gmk3App {
    /// 总览内容（不含滚动容器）：标题 / 副标题 / 注解三行原地编辑。
    pub(crate) fn draw_overview_content(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width();
        let narrow = width < 700.0;
        let margin = if narrow { 16.0 } else { 48.0 };

        ui.horizontal(|ui| {
            ui.add_space(margin);
            ui.vertical(|ui| {
                ui.set_max_width((width - margin * 2.0).max(200.0).min(760.0));
                ui.add_space(if narrow { 20.0 } else { 40.0 });

                let title_size = if narrow { 27.0 } else { 31.0 };
                let subtitle_size = if narrow { 16.0 } else { 18.0 };
                let was_editing = self.ui.page_edit.is_some();

                page_text_field(
                    ui,
                    &mut self.ui.page_edit,
                    PageField::Title,
                    &mut self.session.doc.title,
                    title_size,
                    true,
                    false,
                    Text::Untitled.text(self.runtime.lang),
                    true,
                );
                ui.add_space(4.0);
                page_text_field(
                    ui,
                    &mut self.ui.page_edit,
                    PageField::Subtitle,
                    &mut self.session.doc.subtitle,
                    subtitle_size,
                    false,
                    false,
                    Text::NoSubtitle.text(self.runtime.lang),
                    true,
                );
                ui.add_space(6.0);
                page_text_field(
                    ui,
                    &mut self.ui.page_edit,
                    PageField::Content,
                    &mut self.session.doc.content,
                    13.0,
                    false,
                    true,
                    Text::NoNotes.text(self.runtime.lang),
                    true,
                );

                if !was_editing && self.ui.page_edit.is_some() {
                    // 文本编辑尚未发生；这里记录进入编辑前的文档快照。
                    self.ui.header_edit_before = Some(self.session.doc.clone());
                }
                if self.ui.page_edit.is_none() {
                    self.session.doc.normalize_header();
                    if let Some(before) = self.ui.header_edit_before.take() {
                        self.record_document_edit(before, "编辑文档");
                    }
                }
            });
        });
    }

    /// 全局页：总览（桌面端滚动容器）。
    pub(crate) fn draw_overview_pane(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("overview_pane")
            .auto_shrink([false, false])
            .show(ui, |ui| self.draw_overview_content(ui));
    }
}
