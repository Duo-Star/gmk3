//! 编辑事务：构造原子步骤、撤销/重做恢复、注释/样式/删除等修改入口。

use super::*;

impl Gmk3App {
    pub(crate) fn cancel_construction(&mut self) {
        self.actions.cancel(self.session.doc.active_monkey_mut());
        self.session.construction_history.discard();
    }

    pub(crate) fn cancel_pending_if_busy(&mut self) {
        if self.actions.is_busy() {
            self.cancel_construction();
        }
    }

    pub(crate) fn reset_action_manager(&mut self) {
        self.actions.reset();
        self.session.construction_history.discard();
    }

    pub(crate) fn arm_construction(&mut self, action: &'static Action) {
        let before = self.session.doc.clone();
        let geometry = self.session.doc.active_geometry_name().to_owned();
        let outcome = self
            .actions
            .arm(self.session.doc.active_monkey_mut(), action);
        match outcome {
            Outcome::Armed => {
                self.session.construction_history.begin(before, geometry);
            }
            Outcome::Committed(_) => {
                // 参数在 armed 时已齐，会立即提交；同样作为一个完整历史步骤。
                self.session.construction_history.begin(before, geometry);
                self.finish_construction_if_done();
            }
            _ => {}
        }
    }

    pub(crate) fn finish_construction_if_done(&mut self) {
        if !self.actions.is_busy() {
            self.session
                .construction_history
                .finish(&mut self.session.history, &self.session.doc);
        }
    }

    /// 结束首页原地编辑并强制文件头前缀约束；若有改动则记为一步。
    pub(crate) fn finish_page_edit(&mut self) {
        self.ui.page_edit = None;
        self.session.doc.normalize_header();
        if let Some(before) = self.ui.header_edit_before.take() {
            self.record_document_edit(before, "编辑文档");
        }
    }

    /// 切换几何图表时清掉只属于旧几何的 UI 状态。
    pub(crate) fn reset_geometry_ui(&mut self) {
        self.reset_action_manager();
        self.ui.drag = None;
        self.ui.complex_drag = None;
        self.ui.comment_edit = None;
        self.ui.literal_edit = None;
        self.ui.delete_confirm = None;
        self.finish_page_edit();
    }

    /// 记录当前活动图表上的离散编辑。
    pub(crate) fn record_document_edit(&mut self, before: Document, label: &'static str) {
        self.session.record_edit(before, label);
    }

    /// 记录连续手势编辑；仅相同 merge_key 且手势未结束时合并。
    pub(crate) fn record_document_gesture(
        &mut self,
        before: Document,
        label: &'static str,
        merge_key: u64,
    ) {
        self.session.record_gesture(before, label, merge_key);
    }

    /// 记录指定图表上的编辑，并分别指定撤销/重做后的聚焦图表。
    pub(crate) fn record_document_edit_to(
        &mut self,
        before: Document,
        label: &'static str,
        undo_geometry: String,
        redo_geometry: String,
    ) {
        self.session
            .record_edit_to(before, label, undo_geometry, redo_geometry);
    }

    pub(crate) fn restore_history_document(&mut self, restored: Document, geometry: &str) {
        let current = std::mem::replace(&mut self.session.doc, restored);
        self.session.doc.preserve_navigation_from(&current);
        if self.session.doc.geometry(geometry).is_some() {
            self.session.doc.set_active_geometry_by_name(geometry);
        }
        // 撤销/重做必须回到发生变化的图表画布。
        self.ui.global_tab = None;
        self.ui.mobile_active_tab = None;
        self.ui.mobile_page_tab = MobilePageTab::Overview;
        self.ui.code_page.error = None;
        self.ui.code_page.dirty = false;
        self.ui.code_page.apply_queued = false;
        self.ui.code_page.visible = false;
        self.ui.page_edit = None;
        self.ui.header_edit_before = None;
        self.ui.view_rename = None;
        self.ui.geometry_rename = None;
        self.ui.geometry_delete = None;
        self.reset_action_manager();
        self.ui.drag = None;
        self.ui.complex_drag = None;
        self.ui.delete_confirm = None;
        self.ui.comment_edit = None;
        self.ui.literal_edit = None;
        self.cancel_view_anim();
    }

    pub(crate) fn prepare_for_history_navigation(&mut self) -> bool {
        self.cancel_pending_if_busy();
        if self.code_page_visible() && self.ui.code_page.dirty {
            self.apply_code_page_now();
            if self.ui.code_page.error.is_some() {
                return false;
            }
        }
        self.flush_comment_edit();
        self.finish_page_edit();
        true
    }

    pub(crate) fn undo_document(&mut self) {
        if !self.prepare_for_history_navigation() {
            return;
        }
        if let Some((restored, geometry)) = self.session.undo() {
            self.restore_history_document(restored, &geometry);
        }
    }

    pub(crate) fn redo_document(&mut self) {
        if !self.prepare_for_history_navigation() {
            return;
        }
        if let Some((restored, geometry)) = self.session.redo() {
            self.restore_history_document(restored, &geometry);
        }
    }

    pub(crate) fn apply_note(&mut self, target: NoteTarget, text: &str) {
        match target {
            NoteTarget::Above(id) => {
                self.session
                    .doc
                    .active_monkey_mut()
                    .set_note(id, NoteSlot::Above, text)
            }
            NoteTarget::Inline(id) => {
                self.session
                    .doc
                    .active_monkey_mut()
                    .set_note(id, NoteSlot::Inline, text)
            }
            NoteTarget::Tail => self.session.doc.active_monkey_mut().set_tail_note(text),
        }
    }

    /// 提交并关闭当前注释编辑（Esc 第一下 / 外部逻辑需要）。
    pub(crate) fn flush_comment_edit(&mut self) {
        if let Some(edit) = self.ui.comment_edit.take() {
            let before = self.session.doc.clone();
            self.apply_note(edit.target, &edit.buffer);
            self.record_document_edit(before, "编辑注释");
        }
    }

    /// Shift+V / Shift+D / Shift+L 的样式开关。
    pub(crate) fn toggle_selected_style(
        &mut self,
        id: ObjectId,
        visible: bool,
        draggable: bool,
        label: bool,
    ) {
        let Some(style) = self.session.doc.active_monkey().style_of(id).copied() else {
            return;
        };
        // 布尔值没有几何样式，这些快捷键对它不生效。
        if matches!(
            self.session.doc.active_monkey().kind_of(id),
            Some(GeoKind::Bool | GeoKind::Float)
        ) {
            return;
        }
        let before = self.session.doc.clone();
        let mut s = style;
        if visible {
            s.visible = !s.visible;
        }
        if label {
            s.label_visible = !s.label_visible;
        }
        if draggable
            && matches!(
                self.session.doc.active_monkey().kind_of(id),
                Some(GeoKind::Dot | GeoKind::Ddot | GeoKind::Qdot | GeoKind::Tdot)
            )
        {
            s.draggable = Some(!s.draggable.unwrap_or(true));
        }
        if s != style {
            let _ = self.session.doc.active_monkey_mut().set_style(id, s);
            self.record_document_edit(before, "修改样式");
        }
    }

    /// Shift+滚轮：调整对象绘制粗细（与滑块同上下限）。
    pub(crate) fn adjust_width_scroll(&mut self, id: ObjectId, delta: f32) {
        let Some(style) = self.session.doc.active_monkey().style_of(id).copied() else {
            return;
        };
        // 布尔值没有绘制粗细。
        if matches!(
            self.session.doc.active_monkey().kind_of(id),
            Some(GeoKind::Bool | GeoKind::Float)
        ) {
            return;
        }
        let before = self.session.doc.clone();
        let mut s = style;
        s.width = (s.width + delta * 0.002).clamp(OBJECT_WIDTH_MIN, OBJECT_WIDTH_MAX);
        if (s.width - style.width).abs() > f32::EPSILON {
            let _ = self.session.doc.active_monkey_mut().set_style(id, s);
            self.record_document_gesture(before, "调整粗细", id.0);
        }
    }

    /// 执行删除（弹窗按钮与键盘共用；快捷键路径在解算前同步执行）。
    pub(crate) fn confirm_delete(&mut self) {
        let Some(id) = self.ui.delete_confirm.take() else {
            return;
        };
        self.delete_object_now(id);
    }

    /// 直接删除指定对象并记录历史（供命令应用与快捷键共用）。
    pub(crate) fn delete_object_now(&mut self, id: ObjectId) {
        let before = self.session.doc.clone();
        let _ = self.session.doc.active_monkey_mut().remove(id);
        self.record_document_edit(before, "删除对象");
        self.reset_action_manager();
        self.ui.literal_edit = None;
        self.ui.drag = None;
        self.ui.complex_drag = None;
    }

    // ------------------------------------------------------------------
    // 构造交互：画布点击 → 点 / 对象 / 字面量
    // ------------------------------------------------------------------
}
