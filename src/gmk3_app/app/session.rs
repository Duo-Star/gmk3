//! 无 egui 依赖的文档会话：文档、撤销重做与构造事务。
//!
//! 这是未来 SVG/PNG/TUI 等前端可以复用的核心状态；GUI 模块只通过
//! `Gmk3App::session` 访问它，不在此层引入绘制或窗口依赖。

use crate::document::Document;

use super::history::{ConstructionHistory, DocumentHistory};

pub(crate) struct DocumentSession {
    pub(crate) doc: Document,
    pub(crate) history: DocumentHistory,
    pub(crate) construction_history: ConstructionHistory,
}

impl DocumentSession {
    pub(crate) fn new(doc: Document) -> Self {
        Self {
            doc,
            history: DocumentHistory::default(),
            construction_history: ConstructionHistory::default(),
        }
    }

    pub(crate) fn reset(&mut self, doc: Document) {
        self.doc = doc;
        self.history = DocumentHistory::default();
        self.construction_history.discard();
    }

    pub(crate) fn record_edit(&mut self, before: Document, label: &'static str) {
        let geometry = self.doc.active_geometry_name().to_owned();
        self.history.commit(
            before,
            &self.doc,
            label,
            geometry.clone(),
            geometry,
            None,
        );
    }

    pub(crate) fn record_gesture(
        &mut self,
        before: Document,
        label: &'static str,
        merge_key: u64,
    ) {
        let geometry = self.doc.active_geometry_name().to_owned();
        self.history.commit(
            before,
            &self.doc,
            label,
            geometry.clone(),
            geometry,
            Some(merge_key),
        );
    }

    pub(crate) fn record_edit_to(
        &mut self,
        before: Document,
        label: &'static str,
        undo_geometry: String,
        redo_geometry: String,
    ) {
        self.history
            .commit(before, &self.doc, label, undo_geometry, redo_geometry, None);
    }

    pub(crate) fn undo(&mut self) -> Option<(Document, String)> {
        self.history.undo(&self.doc)
    }

    pub(crate) fn redo(&mut self) -> Option<(Document, String)> {
        self.history.redo(&self.doc)
    }
}
