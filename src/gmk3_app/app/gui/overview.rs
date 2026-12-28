//! 总览页：标题 / 副标题 / 注解原地编辑 + 几何图表预览矩阵。

use crate::view::export::CanvasSpec;

use super::super::*;
use super::widgets::page_text_field;

/// 总览预览矩阵的列数。
///
/// 单张卡片按最多两列排版，避免只有一个几何图表时图片被拉得过大；
/// 空间放不下两列时仍退化为单列（与两张卡片时的尺寸一致）。
fn overview_cols(matrix_w: f32, gap: f32, narrow: bool, count: usize) -> usize {
    let min_cell = if narrow { 136.0 } else { 200.0 };
    let max_cols = if narrow { 2 } else { 4 };
    let fit = (((matrix_w + gap) / (min_cell + gap)).floor() as usize).clamp(1, max_cols);
    if count <= 1 {
        fit.min(2)
    } else {
        fit.min(count)
    }
}

impl Gmk3App {
    /// 桌面端总览内容（不含滚动容器）：标题 / 副标题 / 注解三行原地编辑 + 预览矩阵。
    pub(crate) fn draw_overview_content(&mut self, ui: &mut egui::Ui) {
        self.draw_overview_content_with(ui, false);
    }

    /// 竖屏端总览内容（不含滚动容器）：在桌面内容基础上启用当前图表高亮边框，
    /// 卡片右键菜单可重命名/删除图表；切换图表不收起 sheet。
    pub(crate) fn draw_mobile_overview_content(&mut self, ui: &mut egui::Ui) {
        self.draw_overview_content_with(ui, true);
    }

    fn draw_overview_content_with(&mut self, ui: &mut egui::Ui, mobile: bool) {
        // 每次进入总览（或移动端切回总览）时丢弃旧缓存并刷新。
        self.export.begin_overview_refresh();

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

        if !self.session.doc.geometries().is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(margin);
                ui.vertical(|ui| {
                    let matrix_w = (width - margin * 2.0).clamp(120.0, 1120.0);
                    ui.set_max_width(matrix_w);
                    ui.add_space(if narrow { 18.0 } else { 28.0 });
                    self.draw_overview_preview_matrix(ui, matrix_w, narrow, mobile);
                    ui.add_space(if mobile { 88.0 } else { 24.0 });
                });
            });
        }
    }

    /// 几何图表预览矩阵：统一 4:3，标题画在下方，点击打开该图表。
    fn draw_overview_preview_matrix(
        &mut self,
        ui: &mut egui::Ui,
        matrix_w: f32,
        narrow: bool,
        mobile: bool,
    ) {
        let geoms: Vec<(usize, String, Option<usize>)> = self
            .session
            .doc
            .geometries()
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let active = g.views.active.filter(|&a| a < g.views.views.len());
                (i, g.name.clone(), active)
            })
            .collect();
        let count = geoms.len();
        if count == 0 {
            return;
        }
        self.export.overview_ensure_len(count);

        let gap = if narrow { 12.0 } else { 16.0 };
        let cols = overview_cols(matrix_w, gap, narrow, count);
        let cell_w = ((matrix_w - gap * (cols.saturating_sub(1)) as f32) / cols as f32).max(80.0);
        let image_h = cell_w * 0.75;
        let title_h = 22.0;
        let card_h = image_h + title_h;

        let screen_ppp = ui.ctx().pixels_per_point();
        // 按 32px 量化并限制上限，避免拖动窗口时每个像素变化都重新导出。
        let raw_w = (cell_w * screen_ppp).round().max(1.0) as u32;
        let width_px = (((raw_w.clamp(128, 1024) + 31) / 32) * 32).min(1024);
        let height_px = (width_px * 3 / 4).max(1);
        // 逻辑画布固定为单元格尺寸（pt）；量化后的像素宽决定实际密度，
        // 保证标签/线宽在缩略图中与交互画布相对比例一致。
        let spec = CanvasSpec {
            width_px,
            height_px,
            pixels_per_point: width_px as f32 / cell_w,
        };
        let theme = self.runtime.theme.id();
        let line_style = self.runtime.line_style;
        let placeholder_bg = preview_background(theme);
        let now = ui.input(|i| i.time);
        let keys: Vec<_> = geoms
            .iter()
            .map(|(idx, name, active)| {
                self.export
                    .desired_preview_key(*idx, name, *active, theme, line_style, spec)
            })
            .collect();

        // 单任务串行：只启动第一个缺失/过期的单元格；示例弹框打开时让出 GPU 队列。
        if !self.ui.examples_picker
            && !self.export.is_busy()
            && let Some(i) = keys
                .iter()
                .enumerate()
                .find(|(i, key)| !self.export.preview_matches(*i, key))
                .map(|(i, _)| i)
        {
            self.export
                .start_overview_preview(ui.ctx(), &self.session.doc, i, keys[i].clone());
        }

        let active_name = self.session.doc.active_geometry_name().to_owned();
        let total_geoms = count;
        let mut geometry_menu: Option<(String, bool)> = None;
        let mut clicked: Option<String> = None;
        let mut animating = false;
        for (row_idx, row) in geoms.chunks(cols).enumerate() {
            if row_idx > 0 {
                ui.add_space(gap);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (idx, name, active) in row {
                    let (rect, resp) = ui.allocate_exact_size(vec2(cell_w, card_h), Sense::click());
                    let resp = resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(name);
                    let image_rect = egui::Rect::from_min_size(rect.min, vec2(cell_w, image_h));
                    let key = keys.get(*idx);
                    let entry = self.export.overview_preview(*idx);
                    let matches = entry.zip(key).is_some_and(|(e, k)| e.matches(k));
                    let failed = entry.is_some_and(|e| e.failed && matches);
                    let texture = entry.and_then(|e| e.texture.as_ref());
                    let alpha = entry
                        .map(|e| reveal_alpha(now, e.reveal_started_at))
                        .unwrap_or(1.0);
                    if texture.is_some() && alpha < 0.999 {
                        animating = true;
                    }

                    let painter = ui.painter();
                    painter.rect_filled(image_rect, CornerRadius::same(4), placeholder_bg);
                    if let Some(texture) = texture {
                        let uv = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                        let tint = if alpha >= 0.999 {
                            Color32::WHITE
                        } else {
                            Color32::from_white_alpha((alpha * 255.0).round() as u8)
                        };
                        painter.image(texture.id(), image_rect, uv, tint);
                    } else {
                        // 尚未生成时不显示“生成预览…”文字，保持空白占位底色即可。
                        let hint = if active.is_none() {
                            Some(Text::PreviewNoView)
                        } else if failed {
                            Some(Text::PreviewUnavailable)
                        } else {
                            None
                        };
                        if let Some(hint) = hint {
                            painter.text(
                                image_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                hint.text(self.runtime.lang),
                                egui::FontId::proportional(12.0),
                                ui.visuals().weak_text_color(),
                            );
                        }
                    }

                    let is_active = mobile && *name == active_name;
                    let border_color = if is_active || resp.hovered() {
                        crate::gmk3_app::components::ACCENT
                    } else {
                        ui.visuals().widgets.noninteractive.bg_stroke.color
                    };
                    let border_w = if is_active {
                        2.2
                    } else if resp.hovered() {
                        1.5
                    } else {
                        1.0
                    };
                    painter.rect_stroke(
                        image_rect,
                        CornerRadius::same(4),
                        Stroke::new(border_w, border_color),
                        egui::StrokeKind::Inside,
                    );

                    let caption_rect =
                        egui::Rect::from_min_max(pos2(rect.left(), image_rect.bottom()), rect.max);
                    let caption = if resp.hovered() {
                        ui.visuals().strong_text_color()
                    } else {
                        ui.visuals().text_color()
                    };
                    let cap_painter = painter.with_clip_rect(caption_rect);
                    cap_painter.text(
                        pos2(rect.center().x, image_rect.bottom() + title_h * 0.5),
                        egui::Align2::CENTER_CENTER,
                        name,
                        egui::FontId::proportional(12.5),
                        caption,
                    );

                    if mobile {
                        resp.context_menu(|ui| {
                            if ui.button(Text::Rename.text(self.runtime.lang)).clicked() {
                                geometry_menu = Some((name.clone(), false));
                                ui.close();
                            }
                            ui.separator();
                            if ui
                                .add_enabled(
                                    total_geoms > 1,
                                    egui::Button::new(Text::Delete.text(self.runtime.lang)),
                                )
                                .clicked()
                            {
                                geometry_menu = Some((name.clone(), true));
                                ui.close();
                            }
                        });
                    }
                    if resp.clicked() {
                        clicked = Some(name.clone());
                    }
                }
            });
        }

        if let Some((name, delete)) = geometry_menu {
            if delete {
                self.ui.geometry_delete = Some(name);
            } else {
                self.ui.geometry_rename = Some((name.clone(), name));
            }
        }
        if animating {
            ui.ctx().request_repaint();
        }
        if let Some(name) = clicked {
            // 桌面端 switch_geometry 会关闭总览全局页；竖屏端面板保持展开，
            // 只在总览中刷新当前图表高亮。命令在下一帧解算前应用。
            self.queue_switch_geometry(&name);
        }
    }

    /// 全局页：总览（桌面端滚动容器）。
    pub(crate) fn draw_overview_pane(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("overview_pane")
            .auto_shrink([false, false])
            .show(ui, |ui| self.draw_overview_content(ui));
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    fn empty_app() -> Gmk3App {
        let app = Gmk3App {
            scene: SceneFrame::new(),
            session: DocumentSession::new(crate::document::Document::new()),
            actions: ActionManager::new(),
            ui: UiState::default(),
            runtime: RuntimeState::new(crate::gmk3_app::theme::Theme::GruvboxDay, Lang::Zh),
            export: ExportState::new(None, None),
        };
        app
    }

    #[test]
    fn embed_dsl_loads_canvas_or_overview_and_validates_selection() {
        let mut app = empty_app();
        let dsl = include_str!("../../../../examples/calculate.gmk3");

        app.load_embed_dsl(dsl, EmbedDisplay::Canvas, Some("乘法"), Some(0), false)
            .unwrap();
        assert!(app.ui.global_tab.is_none());
        assert!(app.ui.mobile_active_tab.is_none());
        assert_eq!(app.session.doc.active_geometry_name(), "乘法");
        assert_eq!(app.session.doc.active_views().active, Some(0));

        // 竖屏 + overview 显示模式：打开 Pages sheet 的总览子页
        app.load_embed_dsl(dsl, EmbedDisplay::Overview, Some("加法"), None, true)
            .unwrap();
        assert!(app.ui.global_tab.is_none());
        assert!(app.ui.mobile_page_tab == MobilePageTab::Overview);
        assert!(app.ui.mobile_active_tab == Some(crate::gmk3_app::widgets::MobileTab::Pages));
        assert_eq!(app.session.doc.active_geometry_name(), "加法");

        // 错误选择不替换当前文档（原子性）
        let before = app.session.doc.active_geometry_name().to_owned();
        assert!(matches!(
            app.load_embed_dsl(dsl, EmbedDisplay::Canvas, Some("不存在"), None, false),
            Err(EmbedLoadError::UnknownGeometry(_))
        ));
        assert_eq!(app.session.doc.active_geometry_name(), before);
        assert!(matches!(
            app.load_embed_dsl(dsl, EmbedDisplay::Canvas, Some("乘法"), Some(99), false),
            Err(EmbedLoadError::ViewOutOfRange(99))
        ));
        assert_eq!(app.session.doc.active_geometry_name(), before);
    }

    #[test]
    fn opening_example_enters_overview_for_desktop_and_portrait() {
        let idx = crate::gmk3_app::app::EXAMPLES
            .iter()
            .position(|(name, _)| *name == "calculate.gmk3")
            .expect("calculate 示例存在");

        let mut desktop = empty_app();
        desktop.load_example(idx, false);
        assert!(desktop.ui.global_tab == Some(GlobalTab::Overview));
        assert_eq!(desktop.session.doc.geometries().len(), 7);
        assert!(desktop.ui.mobile_active_tab.is_none());

        let mut portrait = empty_app();
        portrait.load_example(idx, true);
        assert!(portrait.ui.global_tab.is_none());
        assert!(portrait.ui.mobile_page_tab == MobilePageTab::Overview);
        assert!(portrait.ui.mobile_active_tab == Some(crate::gmk3_app::widgets::MobileTab::Pages));
        assert!(portrait.ui.mobile_last_tab == Some(crate::gmk3_app::widgets::MobileTab::Pages));

        let mut startup = empty_app();
        startup.open_overview_on_start();
        assert!(startup.ui.start_overview);
        startup.enter_overview_for_layout(false);
        assert!(startup.ui.global_tab == Some(GlobalTab::Overview));
    }

    #[test]
    fn overview_preview_matrix_produces_textures_incrementally() {
        let Some((device, queue)) = crate::export::png::create_headless_device() else {
            eprintln!("跳过总览预览测试：无可用 wgpu 适配器");
            return;
        };
        let ctx = egui::Context::default();
        crate::canvas::fonts::install(&ctx);
        let doc = crate::document::Document::from_dsl(
            "// gmk3 0.0.5\n// 总览\n[geometry 甲]\na: d_xy_f_f 1 2\nb: d_xy_f_f 3 4\nc: l_join_d_d a b\n\n[geometry 乙]\nd: d_xy_f_f -1 1\n\n[views 乙]\nview mode=compact\n",
        )
        .unwrap();
        let mut app = Gmk3App {
            scene: SceneFrame::new(),
            session: DocumentSession::new(doc),
            actions: ActionManager::new(),
            ui: UiState::default(),
            runtime: RuntimeState::new(crate::gmk3_app::theme::Theme::GruvboxDay, Lang::Zh),
            export: ExportState::new(Some(device), Some(queue)),
        };
        app.enter_global_tab(GlobalTab::Overview);
        let n = app.session.doc.geometries().len();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut ready = false;
        while !ready {
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 700.0),
            ));
            let out = ctx.run_ui(raw, |ui| {
                app.export.poll(ui.ctx(), true);
                app.draw_overview_content(ui);
            });
            out.drop_without_applying_deltas();
            ready = (0..n).all(|i| {
                app.export
                    .overview_preview(i)
                    .is_some_and(|e| e.texture.is_some() || e.failed)
            });
            assert!(std::time::Instant::now() < deadline, "总览预览超时");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        for i in 0..n {
            let e = app.export.overview_preview(i).unwrap();
            assert!(e.texture.is_some(), "几何 {i} 应生成纹理");
        }
    }

    #[test]
    fn single_overview_card_matches_two_card_width() {
        // 宽屏：四列容量下，单卡最多占两列，与两张卡片时单卡同宽。
        assert_eq!(overview_cols(1120.0, 16.0, false, 1), 2);
        assert_eq!(overview_cols(1120.0, 16.0, false, 2), 2);
        assert_eq!(overview_cols(1120.0, 16.0, false, 3), 3);
        // 竖屏窄宽：两列容量下单卡也只占半宽。
        assert_eq!(overview_cols(320.0, 12.0, true, 1), 2);
        assert_eq!(overview_cols(320.0, 12.0, true, 2), 2);
        // 空间放不下两列时与两张卡片一样都是单列。
        assert_eq!(overview_cols(200.0, 12.0, true, 1), 1);
        assert_eq!(overview_cols(200.0, 12.0, true, 2), 1);
    }
}
