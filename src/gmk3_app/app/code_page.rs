//! 代码页文本同步、应用、诊断状态与重置逻辑。

use super::*;

impl Gmk3App {
    /// 用当前文档重新生成代码页文本（进入代码页时规范化）。
    pub(crate) fn sync_code_text_from_doc(&mut self) {
        self.ui.code_page.text = self.session.doc.export_dsl(true);
        self.ui.code_page.dirty = false;
        self.ui.code_page.apply_queued = false;
        self.ui.code_page.highlight = HighlightCache::default();
    }

    /// 代码页当前是否可见（桌面全局页或竖屏 Pages sheet 的代码子页）。
    pub(crate) fn code_page_visible(&self) -> bool {
        self.ui.global_tab == Some(GlobalTab::Code)
            || (self.ui.mobile_active_tab == Some(MobileTab::Pages)
                && self.ui.mobile_page_tab == MobilePageTab::Code)
    }

    /// 代码页有未应用修改时排入下一帧开始应用的命令队列。
    pub(crate) fn apply_code_if_dirty(&mut self) {
        self.queue_code_apply_if_dirty();
    }

    /// 解析代码页文本并同步替换文档（仅用于解算前的同步路径）。
    pub(crate) fn apply_code_page_now(&mut self) {
        if self.code_page_visible() && self.ui.code_page.dirty {
            let text = self.ui.code_page.text.clone();
            self.apply_code_text_now(&text);
        }
    }

    /// 解析指定代码文本并替换文档；失败时保留旧文档与错误覆盖层。
    pub(crate) fn apply_code_text_now(&mut self, text: &str) {
        self.ui.code_page.dirty = false;
        self.ui.code_page.apply_queued = false;
        match Document::from_dsl(text) {
            Ok(doc) => {
                let before = self.session.doc.clone();
                let undo_geometry = before.active_geometry_name().to_owned();
                let redo_geometry = doc.active_geometry_name().to_owned();
                self.ui.code_page.error = None;
                self.session.doc = doc;
                self.record_document_edit_to(before, "编辑代码", undo_geometry, redo_geometry);
                // 代码可能改变几何内容而图表名不变：确保总览预览缓存失效。
                self.export.request_overview_refresh();
                self.ui.view_rename = None;
                self.ui.geometry_rename = None;
                self.ui.geometry_delete = None;
                self.cancel_view_anim();
                self.reset_action_manager();
                self.ui.drag = None;
                self.ui.complex_drag = None;
                self.ui.delete_confirm = None;
                self.ui.comment_edit = None;
                self.ui.literal_edit = None;
                self.ui.page_edit = None;
                self.ui.header_edit_before = None;
            }
            Err(diags) => {
                self.ui.code_page.error = Some(diags);
            }
        }
    }

    /// 外部替换文档后，让代码页在下次进入时重新生成。
    pub(crate) fn reset_code_page(&mut self) {
        self.ui.code_page.error = None;
        self.ui.code_page.dirty = false;
        self.ui.code_page.apply_queued = false;
        self.ui.code_page.visible = false;
    }
}
