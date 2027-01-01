//! 键盘快捷键纯逻辑与 egui 快捷键适配。

use super::*;

/// Del 键的状态机结果（便于单测）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DeleteShortcut {
    None,
    /// 打开删除确认框。
    Open(ObjectId),
    /// 确认删除。
    Confirm,
    /// 取消删除框。
    Cancel,
}

pub(crate) fn delete_shortcut(
    dialog_open: bool,
    selected: Option<ObjectId>,
    enter: bool,
    del: bool,
    esc: bool,
) -> DeleteShortcut {
    if dialog_open {
        if enter || del {
            DeleteShortcut::Confirm
        } else if esc {
            DeleteShortcut::Cancel
        } else {
            DeleteShortcut::None
        }
    } else if del {
        selected
            .map(DeleteShortcut::Open)
            .unwrap_or(DeleteShortcut::None)
    } else {
        DeleteShortcut::None
    }
}

impl Gmk3App {
    /// Del / Shift+V,D,L,C,R / Shift+方向键 / Esc。
    ///
    /// 只用 Shift（不用 Alt），避免浏览器把 Alt+D / Alt+← 之类当成地址栏或前进后退。
    pub(crate) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        // 删除确认框：Enter / Del / Backspace 确认，Esc 取消。
        if self.ui.delete_confirm.is_some() {
            let (enter, del, esc) = ctx.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                )
            });
            match delete_shortcut(true, self.actions.selected(), enter, del, esc) {
                DeleteShortcut::Confirm => self.confirm_delete(),
                DeleteShortcut::Cancel => self.ui.delete_confirm = None,
                _ => {}
            }
            return;
        }

        // 示例选择弹窗：Esc 关闭，其余快捷键不生效。
        if self.ui.examples_picker {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.ui.examples_picker = false;
            }
            return;
        }

        // 注释编辑中：Esc 第一下只提交并退出编辑，不取消对象选中。
        if self.ui.comment_edit.is_some() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.flush_comment_edit();
            }
            return;
        }

        // 文本输入 / DSL 对话框：不要抢键盘。
        if self.ui.dsl_dialog.is_some() || ctx.egui_wants_keyboard_input() {
            return;
        }

        let (undo, redo) = ctx.input_mut(|i| {
            let command = if cfg!(target_os = "macos") {
                egui::Modifiers::COMMAND
            } else {
                egui::Modifiers::CTRL
            };
            let undo = i.consume_key(command, egui::Key::Z);
            let redo = i.consume_key(command, egui::Key::Y)
                || i.consume_key(command | egui::Modifiers::SHIFT, egui::Key::Z);
            (undo, redo)
        });
        if undo {
            self.undo_document();
            return;
        }
        if redo {
            self.redo_document();
            return;
        }

        // 全局标签页：画布快捷键全部隔离；Esc 返回上一个图表画布。
        if self.page_mode() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.leave_global_tab();
            }
            return;
        }

        let busy = self.actions.is_busy();
        let (del, esc, back) = ctx.input_mut(|i| {
            (
                !busy
                    && (i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                busy && i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
            )
        });

        // Del：打开删除确认（构造中不处理）。
        if let DeleteShortcut::Open(id) =
            delete_shortcut(false, self.actions.selected(), false, del, esc)
        {
            self.ui.delete_confirm = Some(id);
            return;
        }

        if busy {
            // 构造中：Esc 取消，Backspace 退回最后一个已填对象槽。
            if esc {
                self.cancel_construction();
            } else if back {
                self.actions.step_back(self.session.doc.active_monkey_mut());
            }
            return;
        }

        // Shift 组合键
        let (v, d, l, c, r, up, down, left, right) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::V),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::D),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::L),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::C),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::R),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowLeft),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowRight),
            )
        });

        if let Some(id) = self.actions.selected() {
            if v || d || l {
                self.toggle_selected_style(id, v, d, l);
            }
        } else {
            if c {
                if let Some(view) = self.active_view_mut() {
                    if matches!(view.kind, ViewKind::Complex | ViewKind::ComplexInfiniteA) {
                        view.complex_center = [0.0; 4];
                    } else {
                        view.center = [0.0, 0.0];
                    }
                }
            }
            if r || down {
                match self.active_view().map(|v| v.kind) {
                    Some(ViewKind::Projective) => {
                        self.animate_proj_matrix_to(Mat3F64::IDENTITY);
                    }
                    Some(ViewKind::Compact) => self.animate_compact_reset(),
                    Some(ViewKind::Complex) | Some(ViewKind::ComplexInfiniteA) => {
                        self.cancel_view_anim();
                        if let Some(view) = self.active_view_mut() {
                            view.reset_complex_orientation();
                        }
                    }
                    None => {}
                }
            }
            if matches!(
                self.active_view().map(|v| v.kind),
                Some(ViewKind::Projective)
            ) {
                if up {
                    self.animate_proj_matrix_to(Mat3F64::FRONT_VIEW);
                }
                if right {
                    self.animate_proj_matrix_to(Mat3F64::SIDE_VIEW);
                }
                if left {
                    self.animate_proj_matrix_to(Mat3F64::SIDE_VIEW_MIRROR);
                }
            }
        }

        // Esc：空闲清空选中。
        if esc {
            self.actions.select_none();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey::ObjectId;

    #[test]
    fn delete_shortcut_state_machine() {
        let id = ObjectId(5);
        assert_eq!(
            delete_shortcut(false, Some(id), false, true, false),
            DeleteShortcut::Open(id)
        );
        assert_eq!(
            delete_shortcut(false, None, false, true, false),
            DeleteShortcut::None
        );
        assert_eq!(
            delete_shortcut(true, Some(id), true, false, false),
            DeleteShortcut::Confirm
        );
        assert_eq!(
            delete_shortcut(true, Some(id), false, true, false),
            DeleteShortcut::Confirm
        );
        assert_eq!(
            delete_shortcut(true, Some(id), false, false, true),
            DeleteShortcut::Cancel
        );
        assert_eq!(
            delete_shortcut(true, Some(id), false, false, false),
            DeleteShortcut::None
        );
        // 弹窗未打开时 Enter / Esc 不应触发删除
        assert_eq!(
            delete_shortcut(false, Some(id), true, false, true),
            DeleteShortcut::None
        );
    }
}
