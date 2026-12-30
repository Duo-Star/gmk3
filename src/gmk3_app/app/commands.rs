//! 帧命令队列：UI 渲染期间产生的几何/文档修改延迟到下一帧解算前应用。
//!
//! 每帧固定顺序：应用队列 → 处理当帧输入（快捷键、进行中的拖拽）→ 单次解算 → 渲染 UI。
//! 这样既保持每帧完整更新，又不会在同一帧对活动 Monkey 解算两次。

use super::*;

/// 延迟到下一帧开始应用的命令（只包含会触发解算/替换文档的操作）。
///
/// 样式、注释、标题、视图导航等不改变几何解算缓存的操作仍可当帧生效，不必排队。
pub(crate) enum AppCommand {
    NewDocument,
    Undo,
    Redo,
    ResetImportedDocument(Document),
    LoadExample {
        index: usize,
        is_portrait: bool,
    },
    SwitchGeometry(String),
    NewGeometry,
    DeleteGeometry(String),
    DeleteObject(ObjectId),
    SetLiteral {
        head: ObjectId,
        slot: u8,
        value: Arg,
    },
    ApplyCodePage {
        text: String,
    },
    OpenExportDialog,
    ArmConstruction(&'static crate::gmk3_app::actions::Action),
    CancelConstruction,
    ConstructionCommit,
    ConstructionRewind(u8),
    ConstructionClick {
        ndc: [f64; 2],
        viewport_pt: [f32; 2],
        viewport_px: [f32; 2],
    },
    PickConstructionObject(ObjectId),
}

impl Gmk3App {
    /// 入队一个延迟命令（在下一帧开始、解算之前应用）。
    pub(crate) fn queue_command(&mut self, command: AppCommand) {
        self.ui.pending_commands.push(command);
    }

    /// 若代码页脏且尚未排队，则排队一次代码应用命令。
    pub(crate) fn queue_code_apply_if_dirty(&mut self) {
        if self.code_page_visible() && self.ui.code_page.dirty && !self.ui.code_page.apply_queued {
            self.ui.code_page.apply_queued = true;
            let text = self.ui.code_page.text.clone();
            self.queue_command(AppCommand::ApplyCodePage { text });
        }
    }

    /// 切换几何图表：若有待应用代码则先应用，再切换。
    pub(crate) fn queue_switch_geometry(&mut self, name: &str) {
        self.queue_code_apply_if_dirty();
        self.queue_command(AppCommand::SwitchGeometry(name.to_owned()));
    }

    /// 新建图表：若有待应用代码则先应用，再新建。
    pub(crate) fn queue_new_geometry(&mut self) {
        self.queue_code_apply_if_dirty();
        self.queue_command(AppCommand::NewGeometry);
    }

    /// 打开导出对话框：先应用代码页修改，确保导出文本最新。
    pub(crate) fn queue_open_export_dialog(&mut self) {
        self.queue_code_apply_if_dirty();
        self.queue_command(AppCommand::OpenExportDialog);
    }

    /// 应用本帧开始前的命令队列（每帧只调用一次，且必须在解算之前）。
    pub(crate) fn apply_pending_commands(&mut self) {
        let commands = std::mem::take(&mut self.ui.pending_commands);
        for command in commands {
            self.apply_command(command);
        }
        debug_assert!(
            self.ui.pending_commands.is_empty(),
            "命令应用阶段不应再次向当帧队列追加命令"
        );
    }

    fn apply_command(&mut self, command: AppCommand) {
        match command {
            AppCommand::NewDocument => self.new_document(),
            AppCommand::Undo => self.undo_document(),
            AppCommand::Redo => self.redo_document(),
            AppCommand::ResetImportedDocument(doc) => self.reset_document_from_import(doc),
            AppCommand::LoadExample { index, is_portrait } => self.load_example(index, is_portrait),
            AppCommand::SwitchGeometry(name) => self.switch_geometry(&name),
            AppCommand::NewGeometry => self.new_geometry(),
            AppCommand::DeleteGeometry(name) => self.delete_geometry_now(&name),
            AppCommand::DeleteObject(id) => self.delete_object_now(id),
            AppCommand::SetLiteral { head, slot, value } => {
                self.apply_literal_commit(head, slot, value);
            }
            AppCommand::ApplyCodePage { text } => self.apply_code_text_now(&text),
            AppCommand::OpenExportDialog => self.open_export_dialog(),
            AppCommand::ArmConstruction(action) => self.arm_construction(action),
            AppCommand::CancelConstruction => self.cancel_construction(),
            AppCommand::ConstructionCommit => {
                let _ = self.actions.commit(self.session.doc.active_monkey_mut());
                self.finish_construction_if_done();
            }
            AppCommand::ConstructionRewind(slot) => {
                let _ = self
                    .actions
                    .rewind_to(self.session.doc.active_monkey_mut(), slot);
            }
            AppCommand::ConstructionClick {
                ndc,
                viewport_pt,
                viewport_px,
            } => {
                self.handle_construction_click(ndc, viewport_pt, viewport_px);
            }
            AppCommand::PickConstructionObject(id) => {
                let _ = self
                    .actions
                    .pick_object(self.session.doc.active_monkey_mut(), id);
                self.finish_construction_if_done();
            }
        }
    }

    /// 解算前续接进行中的点拖拽；松手时提交一次历史步骤。
    pub(crate) fn tick_active_drag(&mut self, ctx: &egui::Context) {
        if self.ui.drag.is_none() {
            return;
        }
        let (primary_down, latest_pos) =
            ctx.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos()));
        if primary_down {
            if let (Some(snapshot), Some(pos)) = (self.ui.canvas_input, latest_pos) {
                let fx =
                    ((pos.x - snapshot.rect.center().x) / (0.5 * snapshot.rect.width())) as f64;
                let fy =
                    (-(pos.y - snapshot.rect.center().y) / (0.5 * snapshot.rect.height())) as f64;
                self.update_drag([fx, fy], snapshot.viewport_pt, snapshot.viewport_px);
            }
        } else if self.ui.drag.is_some() {
            // 抬手帧也先写入最终指针位置，再提交一次历史步骤。
            if let (Some(snapshot), Some(pos)) = (self.ui.canvas_input, latest_pos) {
                let fx =
                    ((pos.x - snapshot.rect.center().x) / (0.5 * snapshot.rect.width())) as f64;
                let fy =
                    (-(pos.y - snapshot.rect.center().y) / (0.5 * snapshot.rect.height())) as f64;
                self.update_drag([fx, fy], snapshot.viewport_pt, snapshot.viewport_px);
            }
            if let Some(drag) = self.ui.drag.take() {
                self.record_document_edit(drag.before, "移动点");
            }
        }
    }

    /// 每帧唯一解算入口：活动图表的 Monkey 按当前全局时间单遍解算。
    pub(crate) fn solve_frame(&mut self) {
        #[cfg(target_os = "android")]
        let solve_start = Instant::now();
        let t = self.runtime.time_sec;
        self.session.doc.active_geometry_mut().monkey.solve_at(t);
        #[cfg(target_os = "android")]
        {
            self.runtime.perf.solve_ms += solve_start.elapsed().as_secs_f64() * 1e3;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_with_doc(dsl: &str) -> Gmk3App {
        Gmk3App {
            scene: SceneFrame::new(),
            session: DocumentSession::new(Document::from_dsl(dsl).expect("测试文档解析")),
            actions: ActionManager::new(),
            ui: UiState::default(),
            runtime: RuntimeState::new(crate::gmk3_app::theme::Theme::GruvboxDay, Lang::Zh),
            export: ExportState::new(None, None),
        }
    }

    #[test]
    fn queued_literal_edit_applies_then_undo_redo_work() {
        let mut app = app_with_doc("// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 1 2\n");
        app.solve_frame();
        let id = app.session.doc.active_monkey().id_of("a").unwrap();
        app.queue_command(AppCommand::SetLiteral {
            head: id,
            slot: 0,
            value: Arg::Lit(5.0),
        });
        // 入队当帧不改文档；下一帧提交阶段才应用并解算一次。
        assert!(matches!(
            app.session.doc.active_monkey().stmt_of(id).unwrap().args[0],
            Arg::Lit(1.0)
        ));
        app.apply_pending_commands();
        app.solve_frame();
        assert!(matches!(
            app.session.doc.active_monkey().stmt_of(id).unwrap().args[0],
            Arg::Lit(5.0)
        ));
        assert_eq!(app.session.history.undo.len(), 1);

        app.queue_command(AppCommand::Undo);
        app.apply_pending_commands();
        app.solve_frame();
        assert!(matches!(
            app.session.doc.active_monkey().stmt_of(id).unwrap().args[0],
            Arg::Lit(1.0)
        ));
        assert_eq!(app.session.history.redo.len(), 1);

        app.queue_command(AppCommand::Redo);
        app.apply_pending_commands();
        app.solve_frame();
        assert!(matches!(
            app.session.doc.active_monkey().stmt_of(id).unwrap().args[0],
            Arg::Lit(5.0)
        ));
    }

    #[test]
    fn queued_delete_records_history_and_undo_restores_document() {
        let mut app = app_with_doc("// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 1 2\nb: d_xy_f_f 3 4\n");
        app.solve_frame();
        let id = app.session.doc.active_monkey().id_of("a").unwrap();
        app.queue_command(AppCommand::DeleteObject(id));
        app.apply_pending_commands();
        app.solve_frame();
        assert_eq!(app.session.doc.active_monkey().stmts().len(), 1);
        assert_eq!(app.session.history.undo.len(), 1);

        app.queue_command(AppCommand::Undo);
        app.apply_pending_commands();
        app.solve_frame();
        assert_eq!(app.session.doc.active_monkey().stmts().len(), 2);
        assert!(app.session.doc.active_monkey().is_solved());
    }

    #[test]
    fn code_apply_is_queued_before_switch_geometry() {
        let mut app = app_with_doc(
            "// gmk3 0.0.5\n[geometry A]\na: d_xy_f_f 1 2\n\n[geometry B]\nb: d_xy_f_f 3 4\n",
        );
        let new_text =
            "// gmk3 0.0.5\n[geometry A]\na: d_xy_f_f 1 2\n\n[geometry C]\nc: d_xy_f_f 5 6\n";
        app.ui.global_tab = Some(GlobalTab::Code);
        app.ui.code_page.text = new_text.to_owned();
        app.ui.code_page.dirty = true;

        app.queue_switch_geometry("C");
        // 队列顺序必须是先应用代码，再切换图表。
        assert_eq!(app.ui.pending_commands.len(), 2);
        app.apply_pending_commands();
        app.solve_frame();
        assert_eq!(app.session.doc.active_geometry_name(), "C");
        assert!(app.session.doc.active_monkey().is_solved());
        assert_eq!(app.session.history.undo.len(), 1);
    }

    #[test]
    fn code_page_apply_is_not_duplicated_while_queued() {
        let mut app = app_with_doc("// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 1 2\n");
        app.ui.global_tab = Some(GlobalTab::Code);
        app.ui.code_page.text = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 7 8\n".to_owned();
        app.ui.code_page.dirty = true;
        app.apply_code_if_dirty();
        app.apply_code_if_dirty();
        assert_eq!(app.ui.pending_commands.len(), 1);
        app.apply_pending_commands();
        assert!(!app.ui.code_page.apply_queued);
    }
}
