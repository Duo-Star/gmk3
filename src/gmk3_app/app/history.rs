//! 文档级撤销/重做与多步构造原子事务（无 egui 依赖）。

use crate::document::Document;

/// 可撤销/重做的持久文档状态。历史不写入 `.gmk3`。
///
/// 撤销/重做栈各自只保存一个文档边界状态；当前 `DocumentSession::doc` 是另一端，
/// 避免相邻步骤重复保存快照。纯导航/相机状态在恢复时保留，不进入历史。
#[derive(Default)]
pub(crate) struct DocumentHistory {
    pub(crate) undo: Vec<UndoEntry>,
    pub(crate) redo: Vec<RedoEntry>,
    /// 当前连续手势的合并键；只有在同一手势内才允许合并提交。
    pub(crate) open_merge: Option<u64>,
}

pub(crate) struct HistoryMeta {
    pub(crate) label: &'static str,
    /// 撤销后聚焦的图表名。
    pub(crate) undo_geometry: String,
    /// 重做后聚焦的图表名。
    pub(crate) redo_geometry: String,
    /// 连续手势合并键；普通离散操作恒为 `None`。
    pub(crate) merge_key: Option<u64>,
}

pub(crate) struct UndoEntry {
    pub(crate) before: Document,
    pub(crate) meta: HistoryMeta,
}

pub(crate) struct RedoEntry {
    pub(crate) after: Document,
    pub(crate) meta: HistoryMeta,
}

/// 一次多步构造的历史事务：从工具 armed 到提交/取消为一个步骤。
#[derive(Default)]
pub(crate) struct ConstructionHistory {
    pub(crate) pending: Option<ConstructionEdit>,
}

pub(crate) struct ConstructionEdit {
    pub(crate) before: Document,
    pub(crate) geometry: String,
}

impl ConstructionHistory {
    pub(crate) fn begin(&mut self, before: Document, geometry: String) {
        self.pending = Some(ConstructionEdit { before, geometry });
    }

    pub(crate) fn finish(&mut self, history: &mut DocumentHistory, after: &Document) -> bool {
        let Some(edit) = self.pending.take() else {
            return false;
        };
        history.commit(
            edit.before,
            after,
            "构造对象",
            edit.geometry.clone(),
            edit.geometry,
            None,
        );
        true
    }

    pub(crate) fn discard(&mut self) {
        self.pending = None;
    }
}

impl DocumentHistory {
    /// 提交一次编辑。`before` 是修改前文档，当前 `after` 是修改后文档。
    ///
    /// 只有 `merge_key` 相同且前一步仍处于同一手势时才合并，例如滑块拖动；
    /// 普通连续操作不会因为标签相同而合并。
    pub(crate) fn commit(
        &mut self,
        before: Document,
        after: &Document,
        label: &'static str,
        undo_geometry: String,
        redo_geometry: String,
        merge_key: Option<u64>,
    ) {
        if before.same_history_content(after) {
            return;
        }
        if let (Some(key), Some(last)) = (merge_key, self.undo.last_mut())
            && self.open_merge == Some(key)
            && last.meta.merge_key == Some(key)
            && last.meta.label == label
            && last.meta.undo_geometry == undo_geometry
            && last.meta.redo_geometry == redo_geometry
        {
            self.redo.clear();
            return;
        }
        self.undo.push(UndoEntry {
            before,
            meta: HistoryMeta {
                label,
                undo_geometry,
                redo_geometry,
                merge_key,
            },
        });
        self.redo.clear();
        self.open_merge = merge_key;
    }

    /// 结束当前连续手势；下一次提交即使键相同也会成为新步骤。
    pub(crate) fn end_gesture(&mut self) {
        self.open_merge = None;
    }

    pub(crate) fn undo(&mut self, current: &Document) -> Option<(Document, String)> {
        let UndoEntry { before, meta } = self.undo.pop()?;
        let geometry = meta.undo_geometry.clone();
        self.redo.push(RedoEntry {
            after: current.clone(),
            meta,
        });
        self.open_merge = None;
        Some((before, geometry))
    }

    pub(crate) fn redo(&mut self, current: &Document) -> Option<(Document, String)> {
        let RedoEntry { after, meta } = self.redo.pop()?;
        let geometry = meta.redo_geometry.clone();
        self.undo.push(UndoEntry {
            before: current.clone(),
            meta,
        });
        self.open_merge = None;
        Some((after, geometry))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;
    use crate::gmk3_app::actions::{ActionManager, Outcome, PointChoice, layout};

    #[test]
    fn history_commits_independent_edits_separately() {
        let mut history = DocumentHistory::default();
        let initial = Document::new();
        let mut first = initial.clone();
        first.title = "一".to_owned();
        let mut second = first.clone();
        second.title = "二".to_owned();
        let main = || "main".to_owned();

        history.commit(initial, &first, "编辑文档", main(), main(), None);
        history.commit(first.clone(), &second, "编辑文档", main(), main(), None);
        assert_eq!(history.undo.len(), 2);

        let (undo1, _) = history.undo(&second).expect("第一次撤销");
        assert_eq!(undo1.title, "一");
        let (undo2, _) = history.undo(&undo1).expect("第二次撤销");
        assert_eq!(undo2.title, "");
        let (redo1, _) = history.redo(&undo2).expect("第一次重做");
        assert_eq!(redo1.title, "一");
    }

    #[test]
    fn history_merges_only_within_open_gesture() {
        let mut history = DocumentHistory::default();
        let initial = Document::new();
        let mut one = initial.clone();
        one.title = "1".to_owned();
        let mut two = one.clone();
        two.title = "12".to_owned();
        let main = || "main".to_owned();

        history.commit(initial.clone(), &one, "修改样式", main(), main(), Some(7));
        history.commit(one.clone(), &two, "修改样式", main(), main(), Some(7));
        assert_eq!(history.undo.len(), 1);
        let (restored, _) = history.undo(&two).expect("撤销手势");
        assert_eq!(restored.title, "");
        let (redone, _) = history.redo(&restored).expect("重做手势");
        assert_eq!(redone.title, "12");

        let mut reopened = DocumentHistory::default();
        reopened.commit(initial, &one, "修改样式", main(), main(), Some(7));
        reopened.end_gesture();
        reopened.commit(one, &two, "修改样式", main(), main(), Some(7));
        assert_eq!(reopened.undo.len(), 2);

        history.end_gesture();
        let mut three = redone.clone();
        three.title = "123".to_owned();
        history.commit(redone, &three, "修改样式", main(), main(), Some(7));
        assert_eq!(history.undo.len(), 2);
    }

    #[test]
    fn history_restores_explicit_focus_targets_and_clears_redo() {
        let mut history = DocumentHistory::default();
        let initial = Document::new();
        let mut renamed = initial.clone();
        renamed.rename_geometry("main", "g2").expect("重命名");
        history.commit(
            initial,
            &renamed,
            "重命名图表",
            "main".to_owned(),
            "g2".to_owned(),
            None,
        );

        let (undo_doc, undo_geometry) = history.undo(&renamed).expect("撤销重命名");
        assert_eq!(undo_geometry, "main");
        assert_eq!(undo_doc.active_geometry_name(), "main");
        let (redo_doc, redo_geometry) = history.redo(&undo_doc).expect("重做重命名");
        assert_eq!(redo_geometry, "g2");
        assert_eq!(redo_doc.active_geometry_name(), "g2");

        let mut other = redo_doc.clone();
        other.title = "新分支".to_owned();
        history.commit(
            redo_doc,
            &other,
            "编辑文档",
            "g2".to_owned(),
            "g2".to_owned(),
            None,
        );
        assert!(history.redo.is_empty());
    }

    #[test]
    fn three_point_circle_is_one_history_step() {
        let action = layout::for_selected(None)
            .groups
            .iter()
            .flat_map(|g| g.actions())
            .find(|a| a.method_name() == "c_circle_3d_d_d_d")
            .expect("画布布局应有三点圆");
        let mut doc = Document::new();
        let mut history = DocumentHistory::default();
        let mut tx = ConstructionHistory::default();
        let mut mgr = ActionManager::new();

        let before = doc.clone();
        let geometry = doc.active_geometry_name().to_owned();
        assert_eq!(
            mgr.arm(&mut doc.active_monkey_mut(), action),
            Outcome::Armed
        );
        tx.begin(before, geometry);

        let choices = [
            PointChoice::Free {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
            PointChoice::Free {
                x: 2.0,
                y: 0.0,
                z: 1.0,
            },
            PointChoice::Free {
                x: 0.0,
                y: 2.0,
                z: 1.0,
            },
        ];
        for (i, choice) in choices.into_iter().enumerate() {
            let outcome = mgr.apply_point(&mut doc.active_monkey_mut(), choice);
            if i < 2 {
                assert!(matches!(outcome, Outcome::Filled));
                assert!(mgr.is_busy());
            } else {
                assert!(matches!(outcome, Outcome::Committed(_)));
                assert!(!mgr.is_busy());
            }
            if !mgr.is_busy() {
                tx.finish(&mut history, &doc);
            }
        }

        assert_eq!(doc.active_monkey().stmts().len(), 4, "三个自动点 + 一个圆");
        assert_eq!(history.undo.len(), 1, "整次构造只占一个撤销步骤");
        let (restored, focus) = history.undo(&doc).expect("撤销三点圆");
        assert_eq!(focus, "main");
        assert_eq!(
            restored.active_monkey().stmts().len(),
            0,
            "一次撤销应同时移除三个自动点和圆"
        );
        let (redone, _) = history.redo(&restored).expect("重做三点圆");
        assert_eq!(redone.active_monkey().stmts().len(), 4);
    }

    #[test]
    fn cancelled_construction_leaves_no_history() {
        let action = layout::for_selected(None)
            .groups
            .iter()
            .flat_map(|g| g.actions())
            .find(|a| a.method_name() == "c_circle_3d_d_d_d")
            .expect("画布布局应有三点圆");
        let mut doc = Document::new();
        let history = DocumentHistory::default();
        let mut tx = ConstructionHistory::default();
        let mut mgr = ActionManager::new();

        let before = doc.clone();
        let geometry = doc.active_geometry_name().to_owned();
        assert_eq!(
            mgr.arm(&mut doc.active_monkey_mut(), action),
            Outcome::Armed
        );
        tx.begin(before, geometry);
        assert!(matches!(
            mgr.apply_point(
                &mut doc.active_monkey_mut(),
                PointChoice::Free {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0
                }
            ),
            Outcome::Filled
        ));
        assert_eq!(doc.active_monkey().stmts().len(), 1);
        mgr.cancel(&mut doc.active_monkey_mut());
        tx.discard();
        assert_eq!(doc.active_monkey().stmts().len(), 0);
        assert!(history.undo.is_empty());
    }
}
