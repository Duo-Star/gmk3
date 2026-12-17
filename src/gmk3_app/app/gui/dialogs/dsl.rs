//! DSL 导入/导出对话框内容与诊断格式化。

use super::super::super::*;

/// 把解析诊断按当前语言拼成多行提示。
pub(crate) fn format_diagnostics(lang: Lang, diags: &[Diagnostic]) -> String {
    diags
        .iter()
        .map(|d| d.message(lang))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 删除弹窗里的对象名标签（M3 破坏性容器色）。

/// 对话框按钮产生的动作。
#[derive(Default)]
pub(crate) struct DialogFlags {
    pub(crate) close: bool,
    pub(crate) copy: bool,
    pub(crate) paste: bool,
    pub(crate) confirm: bool,
    pub(crate) views_changed: bool,
}

/// 导入 / 导出对话框的内容（Modal 与 BottomSheet 共用）。
pub(crate) fn dsl_dialog_content(
    ui: &mut egui::Ui,
    dialog: &mut DslDialogState,
    is_import: bool,
    editor_h: f32,
    lang: Lang,
    flags: &mut DialogFlags,
) {
    ui.heading(if is_import {
        Text::ImportTitle.text(lang)
    } else {
        Text::ExportTitle.text(lang)
    });
    ui.label(if is_import {
        Text::ImportHint.text(lang)
    } else {
        Text::ExportHint.text(lang)
    });
    if !is_import {
        let mut include = dialog.include_views;
        if crate::gmk3_app::components::checkbox::checkbox(
            ui,
            &mut include,
            Text::ExportIncludeViews.text(lang),
        )
        .changed()
        {
            dialog.include_views = include;
            flags.views_changed = true;
        }
    }
    dialog.highlight.sync(&dialog.text);
    egui::ScrollArea::vertical()
        .max_height(editor_h.max(80.0))
        .show(ui, |ui| {
            crate::gmk3_app::components::code_editor::CodeEditor::new(
                &mut dialog.text,
                dialog.highlight.colors(),
            )
            .id_salt("dsl_dialog_editor")
            .desired_rows(10)
            .line_numbers(true)
            .show(ui);
        });
    if let Some(diags) = &dialog.error {
        ui.colored_label(ui.visuals().error_fg_color, format_diagnostics(lang, diags));
    }
    ui.separator();
    ui.horizontal(|ui| {
        use crate::gmk3_app::components::chips::{Chip, ChipStyle};
        // 确定在最左，其次复制 / 粘贴 / 取消
        if Chip::new(Text::Confirm.text(lang))
            .style(ChipStyle::Filled)
            .show(ui)
            .clicked()
        {
            flags.confirm = true;
        }
        if Chip::new(Text::Copy.text(lang))
            .style(ChipStyle::Tonal)
            .show(ui)
            .clicked()
        {
            flags.copy = true;
        }
        if crate::gmk3_app::clipboard::read_supported()
            && Chip::new(Text::Paste.text(lang))
                .style(ChipStyle::Tonal)
                .show(ui)
                .clicked()
        {
            flags.paste = true;
        }
        if Chip::new(Text::Cancel.text(lang)).show(ui).clicked() {
            flags.close = true;
        }
    });
}

impl Gmk3App {
    /// 导入 / 导出对话框：竖屏为底部 55% 高的 BottomSheet，横屏为加宽 Modal。
    #[allow(deprecated)] // egui::Id::new：Modal 稳定 ID
    pub(crate) fn draw_dsl_dialog(&mut self, ctx: &egui::Context) {
        // 异步剪贴板结果（网页端）在后续帧到达：追加到编辑器末尾
        if let Some(text) = crate::gmk3_app::clipboard::take_text() {
            if let Some(dialog) = self.ui.dsl_dialog.as_mut() {
                if !dialog.text.is_empty() && !dialog.text.ends_with('\n') {
                    dialog.text.push('\n');
                }
                dialog.text.push_str(&text);
            }
        }

        let lang = self.runtime.lang;
        let Some(dialog) = self.ui.dsl_dialog.as_mut() else {
            return;
        };
        let is_import = dialog.kind == DslDialogKind::Import;
        let mut flags = DialogFlags::default();

        // 横竖屏判定与底栏布局一致：高 > 宽即竖屏
        let screen = ctx.content_rect();
        let portrait = screen.height() > screen.width();

        if portrait {
            let sheet_h = screen.height() * 0.55;
            let sheet_rect = egui::Rect::from_min_size(
                egui::pos2(screen.left(), screen.bottom() - sheet_h),
                egui::vec2(screen.width(), sheet_h),
            );
            let frame = egui::Frame::new()
                .fill(ctx.global_style().visuals.panel_fill)
                .inner_margin(egui::Margin::symmetric(14, 10))
                .corner_radius(egui::CornerRadius {
                    nw: 16,
                    ne: 16,
                    sw: 0,
                    se: 0,
                })
                .shadow(egui::epaint::Shadow {
                    offset: [0, -4],
                    blur: 14,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(60),
                });

            // 单 Area：先画遮罩、再画面板。
            // 之前用「独立遮罩 Area + Window」两个顶层 Area，点击外部后层级会翻转，
            // 遮罩盖住面板导致"变灰且无法触控"；同一 Area 内绘制顺序稳定。
            egui::Area::new(egui::Id::new("dsl_sheet"))
                .order(egui::Order::Foreground)
                .fixed_pos(screen.min)
                .show(ctx, |ui| {
                    // 背景遮罩：吞掉弹层外的点击
                    let (bg_rect, _) =
                        ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
                    ui.painter()
                        .rect_filled(bg_rect, 0.0, egui::Color32::from_black_alpha(110));

                    // 面板：同一 Area 内、遮罩之后绘制（后添加的控件在交互上位于上层）
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(sheet_rect)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                        |ui| {
                            frame.show(ui, |ui| {
                                dsl_dialog_content(
                                    ui,
                                    dialog,
                                    is_import,
                                    sheet_h - 150.0,
                                    lang,
                                    &mut flags,
                                );
                            });
                        },
                    );
                });
        } else {
            let width = (screen.width() * 0.82).clamp(600.0, 960.0);
            let editor_h = (screen.height() * 0.5).clamp(240.0, 520.0);
            egui::Modal::new(egui::Id::new("dsl_dialog_modal")).show(ctx, |ui| {
                ui.set_width(width);
                dsl_dialog_content(ui, dialog, is_import, editor_h, lang, &mut flags);
            });
        }

        if flags.views_changed {
            self.store_active_view();
            let include = self.ui.dsl_dialog.as_ref().is_some_and(|d| d.include_views);
            let text = self.session.doc.export_dsl(include);
            if let Some(dialog) = self.ui.dsl_dialog.as_mut() {
                dialog.text = text;
                dialog.error = None;
                dialog.highlight = Default::default();
            }
        }
        if flags.copy {
            if let Some(dialog) = self.ui.dsl_dialog.as_ref() {
                ctx.copy_text(dialog.text.clone());
            }
        }
        if flags.paste {
            crate::gmk3_app::clipboard::request_text(ctx);
        }
        if flags.confirm {
            if is_import {
                let text = self.ui.dsl_dialog
                    .as_ref()
                    .map(|d| d.text.clone())
                    .unwrap_or_default();
                match Document::from_dsl(&text) {
                    Ok(doc) => {
                        self.session.reset(doc);
                        self.ui.header_edit_before = None;
                        self.ui.global_tab = None;
                        self.reset_code_page();
                        self.ui.geometry_rename = None;
                        self.ui.geometry_delete = None;
                        self.ui.mobile_page_tab = MobilePageTab::Charts;
                        self.load_active_view();
                        self.reset_action_manager();
                        self.ui.drag = None;
                        self.ui.delete_confirm = None;
                        self.ui.comment_edit = None;
                        self.ui.literal_edit = None;
                        self.ui.page_edit = None;
                        self.ui.construction_details = None;
                        flags.close = true;
                    }
                    Err(diags) => {
                        if let Some(dialog) = self.ui.dsl_dialog.as_mut() {
                            dialog.error = Some(diags);
                        }
                    }
                }
            } else {
                flags.close = true;
            }
        }
        if flags.close {
            self.ui.dsl_dialog = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::monkey::gmk::{DiagKind, Diagnostic};

    #[test]
    fn dsl_dialog_content_renders_headless() {
        let diag = Diagnostic {
            line: 1,
            col: 1,
            kind: DiagKind::UnknownMethod("d_zzz".to_owned()),
        };
        for lang in Lang::ALL {
            let ctx = eframe::egui::Context::default();
            let mut dialog = DslDialogState::new(
                DslDialogKind::Import,
                "a: d_xy_f_f 0 0".to_owned(),
                Some(vec![diag.clone()]),
            );
            let mut flags = DialogFlags::default();
            let out = ctx.run_ui(Default::default(), |ui| {
                eframe::egui::CentralPanel::default().show(ui, |ui| {
                    super::dsl_dialog_content(ui, &mut dialog, true, 200.0, lang, &mut flags);
                });
            });
            out.drop_without_applying_deltas();
            assert!(!flags.confirm && !flags.close && !flags.copy && !flags.paste);
        }
    }
}
