//! 文档级操作：图表/视图切换与增删改名、新建/导入/导出、菜单路由。

use super::*;

impl Gmk3App {
    /// 把当前 Plotter 的相机/显示状态写回活动视图。
    pub(crate) fn store_active_view(&mut self) {
        if let Some(idx) = self.ui.loaded_view {
            if self.session.doc.active_views().active == Some(idx) {
                if let Some(view) = self.session.doc.active_views_mut().views.get_mut(idx) {
                    self.plotter.save_view(view);
                }
            }
        }
    }

    /// 把当前活动视图装入 Plotter。
    pub(crate) fn load_active_view(&mut self) {
        self.ui.loaded_view = self.session.doc.active_views().active;
        if let Some(idx) = self.ui.loaded_view {
            if let Some(view) = self.session.doc.active_views().views.get(idx) {
                let view = view.clone();
                self.plotter.load_view(&view);
            }
        }
    }

    /// 是否在全局标签页（非画布）上。
    pub(crate) fn page_mode(&self) -> bool {
        self.ui.global_tab.is_some()
    }

    /// 进入全局标签页，清掉只属于画布的临时 UI 状态。
    pub(crate) fn enter_global_tab(&mut self, tab: GlobalTab) {
        if self.ui.global_tab == Some(tab) {
            return;
        }
        // 离开代码页前先把未应用的修改落盘。
        self.apply_code_if_dirty();
        self.flush_comment_edit();
        self.ui.drag = None;
        self.ui.delete_confirm = None;
        self.ui.literal_edit = None;
        self.finish_page_edit();
        self.ui.construction_details = None;
        if tab == GlobalTab::Overview {
            self.export.request_overview_refresh();
        }
        self.ui.global_tab = Some(tab);
    }

    /// 离开全局标签页，返回上一个图表画布。
    pub(crate) fn leave_global_tab(&mut self) {
        self.apply_code_if_dirty();
        self.ui.global_tab = None;
        self.finish_page_edit();
    }

    /// 切换当前图表（底部图表栏，按名字）。
    pub(crate) fn switch_geometry(&mut self, name: &str) {
        // 代码页可能刚改过图表列表，先落盘再按名字查找。
        self.apply_code_if_dirty();
        let Some(index) = self.session.doc.geometries().iter().position(|g| g.name == name) else {
            return;
        };
        let same = index == self.session.doc.active_geometry_index();
        self.finish_page_edit();
        if !same {
            self.store_active_view();
            self.flush_comment_edit();
            self.cancel_pending_if_busy();
            self.reset_geometry_ui();
            self.session.doc.set_active_geometry(index);
            self.load_active_view();
        }
        self.ui.global_tab = None;
    }

    /// 切换活动图表内的视图。
    pub(crate) fn switch_view(&mut self, idx: usize) {
        self.finish_page_edit();
        if idx >= self.session.doc.active_views().views.len() {
            return;
        }
        if self.session.doc.active_views().active == Some(idx) {
            return;
        }
        self.store_active_view();
        self.flush_comment_edit();
        self.ui.drag = None;
        self.session.doc.active_views_mut().active = Some(idx);
        self.load_active_view();
        self.ui.global_tab = None;
    }

    /// 在当前图表新增一个视图并激活。
    pub(crate) fn add_view(&mut self, kind: ViewKind) {
        let geometry = self.session.doc.active_geometry_name().to_owned();
        self.store_active_view();
        self.flush_comment_edit();
        self.finish_page_edit();
        self.ui.drag = None;
        let before = self.session.doc.clone();
        if self.session.doc.add_view(&geometry, kind).is_ok() {
            self.record_document_edit_to(before, "新建视图", geometry.clone(), geometry);
            self.load_active_view();
        }
        self.ui.global_tab = None;
    }

    /// 新建一个空几何图表（含默认平面视图）并切换过去。
    pub(crate) fn new_geometry(&mut self) {
        self.apply_code_if_dirty();
        self.cancel_pending_if_busy();
        self.reset_geometry_ui();
        let before = self.session.doc.clone();
        let undo_geometry = before.active_geometry_name().to_owned();
        let new_name = self.session.doc.add_empty_geometry();
        self.record_document_edit_to(before, "新建图表", undo_geometry, new_name);
        self.load_active_view();
        self.ui.global_tab = None;
        self.ui.mobile_active_tab = None;
    }

    pub(crate) fn clone_view(&mut self, idx: usize) {
        let name = self.session.doc.active_geometry_name().to_owned();
        self.clone_view_in(&name, idx);
    }

    pub(crate) fn close_view(&mut self, idx: usize) {
        let name = self.session.doc.active_geometry_name().to_owned();
        self.close_view_in(&name, idx);
    }

    /// 打开指定图表的指定视图（切换图表 + 视图）。
    pub(crate) fn open_view(&mut self, geometry: &str, view_idx: usize) {
        let is_active = geometry == self.session.doc.active_geometry_name();
        self.finish_page_edit();
        self.store_active_view();
        self.flush_comment_edit();
        if !is_active {
            self.cancel_pending_if_busy();
            self.reset_geometry_ui();
            self.session.doc.set_active_geometry_by_name(geometry);
        } else {
            self.ui.drag = None;
        }
        if view_idx < self.session.doc.active_views().views.len() {
            self.session.doc.active_views_mut().active = Some(view_idx);
        }
        self.load_active_view();
        self.ui.global_tab = None;
    }

    /// 给指定图表新增一个视图并打开它。
    pub(crate) fn add_view_to(&mut self, geometry: &str, kind: ViewKind) {
        let is_active = geometry == self.session.doc.active_geometry_name();
        self.store_active_view();
        self.flush_comment_edit();
        self.ui.drag = None;
        if !is_active {
            self.cancel_pending_if_busy();
            self.reset_geometry_ui();
        }
        self.finish_page_edit();
        let before = self.session.doc.clone();
        if self.session.doc.add_view(geometry, kind).is_ok() {
            self.record_document_edit_to(
                before,
                "新建视图",
                geometry.to_owned(),
                geometry.to_owned(),
            );
            self.load_active_view();
        }
        self.ui.global_tab = None;
    }

    /// 克隆指定图表的视图；仅在目标是活动图表时刷新画布。
    pub(crate) fn clone_view_in(&mut self, geometry: &str, idx: usize) {
        let is_active = geometry == self.session.doc.active_geometry_name();
        if is_active {
            self.store_active_view();
            self.flush_comment_edit();
            self.finish_page_edit();
            self.ui.drag = None;
        }
        let before = self.session.doc.clone();
        let mut reload = false;
        if let Some(g) = self.session.doc.geometry_mut(geometry) {
            reload = g.views.clone_at(idx).is_some();
        }
        if reload {
            self.record_document_edit_to(
                before,
                "克隆视图",
                geometry.to_owned(),
                geometry.to_owned(),
            );
        }
        if is_active {
            if reload {
                self.load_active_view();
            }
            self.ui.global_tab = None;
        }
    }

    /// 关闭指定图表的视图（最后一个不可关）；仅在目标是活动图表时刷新画布。
    pub(crate) fn close_view_in(&mut self, geometry: &str, idx: usize) {
        let is_active = geometry == self.session.doc.active_geometry_name();
        if is_active {
            if self.session.doc.active_views().views.len() <= 1 {
                return;
            }
            self.store_active_view();
            self.flush_comment_edit();
            self.finish_page_edit();
            self.ui.drag = None;
        }
        let before = self.session.doc.clone();
        let mut reload = false;
        if let Some(g) = self.session.doc.geometry_mut(geometry) {
            if g.views.views.len() > 1 {
                reload = g.views.close_at(idx);
            }
        }
        if reload {
            self.record_document_edit_to(
                before,
                "关闭视图",
                geometry.to_owned(),
                geometry.to_owned(),
            );
        }
        if is_active {
            if reload {
                self.load_active_view();
            }
        }
    }

    /// 重命名指定图表的视图。
    pub(crate) fn rename_view_in(&mut self, geometry: &str, idx: usize, name: &str) {
        let name = name.replace(['\n', '\r'], " ");
        let name = name.trim();
        if let Some(g) = self.session.doc.geometry_mut(geometry) {
            if let Some(view) = g.views.views.get_mut(idx) {
                view.name = (!name.is_empty()).then(|| name.to_owned());
            }
        }
    }

    pub(crate) fn view_display_name(&self, idx: usize) -> String {
        let Some(view) = self.session.doc.active_views().views.get(idx) else {
            return String::new();
        };
        if let Some(name) = view.name.as_deref().filter(|s| !s.is_empty()) {
            return name.to_owned();
        }
        let kind = match view.kind {
            ViewKind::Projective => Text::ViewProjective.text(self.runtime.lang),
            ViewKind::Compact => Text::ViewCompact.text(self.runtime.lang),
        };
        let ordinal = self
            .session.doc
            .active_views()
            .views
            .iter()
            .take(idx + 1)
            .filter(|other| other.kind == view.kind)
            .count();
        if ordinal > 1 {
            format!("{kind} {ordinal}")
        } else {
            kind.to_owned()
        }
    }

    /// 打开官网方法维基页（如 `l_join_d_d` → geomky.cloud/wiki/l_join_d_d/）。
    pub(crate) fn open_method_wiki(&self, method: &str) {
        let url = format!("https://geomky.cloud/wiki/{method}/");
        if let Err(e) = webbrowser::open(&url) {
            #[cfg(target_arch = "wasm32")]
            log::warn!("打开方法维基失败: {e}");
            #[cfg(not(target_arch = "wasm32"))]
            eprintln!("打开方法维基失败: {e}");
        }
    }

    pub(crate) fn handle_top_menu(&mut self, ctx: &egui::Context, action: TopMenuAction) {
        match action {
            TopMenuAction::New => self.new_document(),
            TopMenuAction::Import => self.open_import_dialog(),
            TopMenuAction::Export => self.open_export_dialog(),
            TopMenuAction::Examples => self.ui.examples_picker = true,
            TopMenuAction::Undo => self.undo_document(),
            TopMenuAction::Redo => self.redo_document(),
            TopMenuAction::Version => self.ui.version_dialog = true,
            TopMenuAction::Github => {
                const URL: &str = "https://github.com/Duo-Star/gmk3";
                if let Err(e) = webbrowser::open(URL) {
                    #[cfg(target_arch = "wasm32")]
                    log::warn!("打开 GitHub 失败: {e}");
                    #[cfg(not(target_arch = "wasm32"))]
                    eprintln!("打开 GitHub 失败: {e}");
                }
            }
            TopMenuAction::SetTheme(theme) => self.set_theme(ctx, theme),
            TopMenuAction::SetLanguage(lang) => self.runtime.lang = lang,
        }
    }

    pub(crate) fn new_document(&mut self) {
        self.cancel_pending_if_busy();
        self.session.reset(Document::new());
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
    }

    pub(crate) fn open_import_dialog(&mut self) {
        self.ui.dsl_dialog = Some(DslDialogState::new(
            DslDialogKind::Import,
            String::new(),
            None,
        ));
    }

    pub(crate) fn open_export_dialog(&mut self) {
        self.apply_code_if_dirty();
        self.finish_page_edit();
        self.store_active_view();
        let include_views = true;
        let text = self.session.doc.export_dsl(include_views);
        let mut dialog = DslDialogState::new(DslDialogKind::Export, text, None);
        dialog.include_views = include_views;
        self.ui.dsl_dialog = Some(dialog);
    }

    pub(crate) fn load_example(&mut self, index: usize, is_portrait: bool) {
        let Some((_, text)) = EXAMPLES.get(index) else {
            return;
        };
        self.cancel_pending_if_busy();
        match Document::from_dsl(text) {
            Ok(doc) => {
                self.replace_document(doc, EmbedDisplay::Overview, is_portrait);
            }
            // 示例损坏：把文本与错误一起交给导入对话框
            Err(diags) => {
                self.ui.dsl_dialog = Some(DslDialogState::new(
                    DslDialogKind::Import,
                    (*text).to_owned(),
                    Some(diags),
                ));
            }
        }
    }

    /// 替换当前文档并清理所有依赖旧文档的临时 UI 状态；随后按 `display` 决定画布/总览。
    pub(crate) fn replace_document(
        &mut self,
        doc: Document,
        display: EmbedDisplay,
        is_portrait: bool,
    ) {
        self.session.reset(doc);
        self.ui.header_edit_before = None;
        self.ui.global_tab = None;
        self.reset_code_page();
        self.ui.geometry_rename = None;
        self.ui.geometry_delete = None;
        self.ui.mobile_page_tab = MobilePageTab::Charts;
        self.ui.mobile_active_tab = None;
        self.ui.mobile_last_tab = None;
        self.load_active_view();
        self.reset_action_manager();
        self.ui.drag = None;
        self.ui.delete_confirm = None;
        self.ui.comment_edit = None;
        self.ui.literal_edit = None;
        self.ui.page_edit = None;
        self.ui.construction_details = None;
        if display == EmbedDisplay::Overview {
            self.enter_overview_for_layout(is_portrait);
        }
    }

    /// iframe postMessage 加载 DSL：校验几何/视图选择后再原子替换文档。
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn load_embed_dsl(
        &mut self,
        dsl: &str,
        display: EmbedDisplay,
        geometry: Option<&str>,
        view: Option<usize>,
        is_portrait: bool,
    ) -> Result<(), EmbedLoadError> {
        let mut doc = Document::from_dsl(dsl).map_err(EmbedLoadError::Parse)?;
        if let Some(name) = geometry {
            let Some(index) = doc.geometries().iter().position(|g| g.name == name) else {
                return Err(EmbedLoadError::UnknownGeometry(name.to_owned()));
            };
            doc.set_active_geometry(index);
        }
        if let Some(view_index) = view {
            let views = doc.active_views_mut();
            if view_index >= views.views.len() {
                return Err(EmbedLoadError::ViewOutOfRange(view_index));
            }
            views.active = Some(view_index);
        }
        self.cancel_pending_if_busy();
        self.replace_document(doc, display, is_portrait);
        Ok(())
    }
}
