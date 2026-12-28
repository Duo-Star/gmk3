//! 示例选择弹窗辅助。

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, Sense, Stroke, StrokeKind,
    Ui, UiBuilder, pos2, vec2,
};

use super::super::super::*;
use crate::gmk3_app::app::export_state::{
    ExamplePreviewKey, ExamplePreviewRow, preview_background, reveal_alpha,
};
use crate::gmk3_app::components::colors::M3Colors;
use crate::view::export::CanvasSpec;

/// 示例缩略图固定渲染规格（逻辑画布 160×120，4:3；不随窗口缩放重复渲染）。
const EXAMPLE_THUMB_SPEC: CanvasSpec = CanvasSpec {
    width_px: 192,
    height_px: 144,
    pixels_per_point: 1.2,
};

/// 示例缩略图统一渲染规格（供预览状态机与单元测试共用）。
pub(crate) fn example_thumb_spec() -> CanvasSpec {
    EXAMPLE_THUMB_SPEC
}
const THUMB_W: f32 = 84.0;
const THUMB_H: f32 = 63.0;
const THUMB_CAPTION_H: f32 = 16.0;
const THUMB_GAP: f32 = 8.0;
const THUMB_BLOCK_H: f32 = THUMB_H + THUMB_CAPTION_H;

/// 示例文件的简介：取第一条非版本头的 `//` 注释。
pub(crate) fn example_summary(text: &str) -> Option<&str> {
    text.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix("//")?.trim();
        (!rest.is_empty() && !rest.starts_with("gmk3 ")).then_some(rest)
    })
}

/// 绘制示例条目：左侧名称/简介 + 右侧（窄屏为下方）横向排列的几何预览。
#[allow(clippy::too_many_arguments)]
pub(crate) fn example_row(
    ui: &mut Ui,
    index: usize,
    row: &ExamplePreviewRow,
    summary: Option<&str>,
    lang: Lang,
    pal: &M3Colors,
    placeholder_bg: Color32,
    expected_key: &ExamplePreviewKey,
    now: f64,
    animating: &mut bool,
) -> bool {
    let width = ui.available_width().max(1.0);
    let wide = width >= 600.0;
    let row_h = if wide {
        96.0
    } else if summary.is_some() {
        134.0
    } else {
        118.0
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, row_h), Sense::click());
    let mut clicked = response.clicked();
    let hovered = response.hovered();

    let strip_rect = if wide {
        let info_w = (width * 0.27).clamp(160.0, 220.0);
        Rect::from_min_max(
            pos2(rect.left() + 10.0 + info_w + 12.0, rect.top() + 8.0),
            pos2(rect.right() - 24.0, rect.bottom() - 8.0),
        )
    } else {
        let top = rect.top() + if summary.is_some() { 46.0 } else { 30.0 };
        Rect::from_min_max(
            pos2(rect.left() + 10.0, top),
            pos2(rect.right() - 10.0, rect.bottom() - 8.0),
        )
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if hovered {
            painter.rect_filled(
                rect,
                CornerRadius::same(8),
                crate::gmk3_app::components::colors::with_alpha(pal.primary, 0.08),
            );
        }

        let info_rect = if wide {
            Rect::from_min_max(
                pos2(rect.left() + 10.0, rect.top() + 8.0),
                pos2(strip_rect.left() - 12.0, rect.bottom() - 8.0),
            )
        } else {
            Rect::from_min_max(
                pos2(rect.left() + 10.0, rect.top() + 8.0),
                pos2(rect.right() - 28.0, strip_rect.top() - 4.0),
            )
        };
        let text_painter = painter.with_clip_rect(info_rect.intersect(ui.clip_rect()));
        let name_y = if wide {
            rect.center().y - if summary.is_some() { 15.0 } else { 8.0 }
        } else {
            rect.top() + 9.0
        };
        text_painter.text(
            pos2(info_rect.left(), name_y),
            Align2::LEFT_TOP,
            &row.name,
            FontId::proportional(13.5),
            pal.on_surface,
        );
        if let Some(summary) = summary {
            let summary_y = if wide {
                rect.center().y + 2.0
            } else {
                rect.top() + 26.0
            };
            text_painter.text(
                pos2(info_rect.left(), summary_y),
                Align2::LEFT_TOP,
                summary,
                FontId::proportional(11.0),
                pal.on_surface_variant,
            );
        }
        painter.text(
            pos2(rect.right() - 10.0, rect.center().y),
            Align2::RIGHT_CENTER,
            "›",
            FontId::proportional(14.0),
            pal.on_surface_variant,
        );
    }

    if ui.is_rect_visible(rect) && strip_rect.width() > 8.0 && !row.geometries.is_empty() {
        let mut strip_ui = ui.new_child(
            UiBuilder::new()
                .id_salt(("example_strip", index))
                .max_rect(strip_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        strip_ui.set_clip_rect(strip_rect.intersect(ui.clip_rect()));
        // 浮层滚动条不占布局高度，避免缩略图下方标题被裁掉。
        strip_ui.style_mut().spacing.scroll.floating = true;
        egui::ScrollArea::horizontal()
            .id_salt(("example_strip_scroll", index))
            .auto_shrink([false, false])
            .show(&mut strip_ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = THUMB_GAP;
                    for geom in &row.geometries {
                        let (thumb_rect, thumb_resp) =
                            ui.allocate_exact_size(vec2(THUMB_W, THUMB_BLOCK_H), Sense::click());
                        let thumb_resp = thumb_resp.on_hover_text(&geom.name);
                        if thumb_resp.clicked() {
                            clicked = true;
                        }
                        if !ui.is_rect_visible(thumb_rect) {
                            continue;
                        }
                        let img_rect = Rect::from_min_size(thumb_rect.min, vec2(THUMB_W, THUMB_H));
                        let entry = &geom.entry;
                        let alpha = entry
                            .texture
                            .as_ref()
                            .map(|_| reveal_alpha(now, entry.reveal_started_at))
                            .unwrap_or(1.0);
                        if entry.texture.is_some() && alpha < 0.999 {
                            *animating = true;
                        }
                        let painter = ui.painter();
                        painter.rect_filled(img_rect, CornerRadius::same(3), placeholder_bg);
                        if let Some(texture) = entry.texture.as_ref() {
                            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                            let tint = if alpha >= 0.999 {
                                Color32::WHITE
                            } else {
                                Color32::from_white_alpha((alpha * 255.0).round() as u8)
                            };
                            painter.image(texture.id(), img_rect, uv, tint);
                        } else {
                            let failed = entry.failed && entry.matches(expected_key);
                            let hint = if failed {
                                Text::PreviewUnavailable
                            } else {
                                Text::PreviewLoading
                            };
                            painter.text(
                                img_rect.center(),
                                Align2::CENTER_CENTER,
                                hint.text(lang),
                                FontId::proportional(9.0),
                                ui.visuals().weak_text_color(),
                            );
                        }
                        let border_color = if thumb_resp.hovered() {
                            crate::gmk3_app::components::ACCENT
                        } else {
                            ui.visuals().widgets.noninteractive.bg_stroke.color
                        };
                        let border_w = if thumb_resp.hovered() { 1.5 } else { 1.0 };
                        painter.rect_stroke(
                            img_rect,
                            CornerRadius::same(3),
                            Stroke::new(border_w, border_color),
                            StrokeKind::Inside,
                        );
                        let cap_rect = Rect::from_min_max(
                            pos2(thumb_rect.left(), img_rect.bottom()),
                            thumb_rect.max,
                        );
                        painter
                            .with_clip_rect(cap_rect.intersect(ui.clip_rect()))
                            .text(
                                pos2(
                                    thumb_rect.center().x,
                                    img_rect.bottom() + THUMB_CAPTION_H * 0.5,
                                ),
                                Align2::CENTER_CENTER,
                                &geom.name,
                                FontId::proportional(9.5),
                                pal.on_surface_variant,
                            );
                    }
                });
            });
    }
    clicked
}

impl Gmk3App {
    /// 「加载示例」选择弹窗：每条示例横向展示其几何图表预览，并逐个渐显。
    #[allow(deprecated)] // egui::Id::new：Modal 稳定 ID
    pub(crate) fn draw_examples_picker(&mut self, ctx: &egui::Context) {
        if !self.ui.examples_picker {
            self.export.end_examples();
            return;
        }
        // 每次打开都重新解析示例并重新渲染缩略图（不跨打开缓存）。
        if !self.export.examples.is_active() {
            self.export.begin_examples(EXAMPLES);
        }
        let theme = self.runtime.theme.id();
        let line_style = self.runtime.line_style;
        let mut repaint =
            self.export
                .drive_example_previews(ctx, theme, line_style, EXAMPLE_THUMB_SPEC);
        let expected_key = ExamplePreviewKey {
            generation: self.export.examples.generation(),
            theme,
            line_style,
            canvas: example_thumb_spec(),
        };

        let lang = self.runtime.lang;
        let dark = ctx.global_style().visuals.dark_mode;
        let pal = crate::gmk3_app::components::colors::palette(dark);
        let placeholder_bg = preview_background(theme);
        let screen = ctx.content_rect();
        let modal_width = if screen.width() < 720.0 {
            (screen.width() - 56.0).clamp(240.0, 560.0)
        } else {
            (screen.width() * 0.88).clamp(560.0, 960.0)
        };
        let max_h = (screen.height() * 0.68).clamp(220.0, 640.0);
        let now = ctx.input(|i| i.time);

        let mut open = true;
        let mut chosen = None;
        let mut animating = false;
        {
            let rows = self.export.examples.rows();
            let frame = egui::Frame::new()
                .fill(pal.surface)
                .inner_margin(egui::Margin::symmetric(20, 18))
                .corner_radius(egui::CornerRadius::same(16))
                .stroke(egui::Stroke::new(
                    1.0,
                    crate::gmk3_app::components::colors::with_alpha(pal.outline_variant, 0.6),
                ))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 10],
                    blur: 30,
                    spread: 0,
                    color: Color32::from_black_alpha(80),
                });

            let modal = egui::Modal::new(egui::Id::new("examples_picker_modal"))
                .frame(frame)
                .show(ctx, |ui| {
                    ui.set_width(modal_width);
                    ui.label(
                        egui::RichText::new(Text::LoadExample.text(lang))
                            .size(20.0)
                            .strong()
                            .color(pal.on_surface),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(Text::ExamplesHint.text(lang))
                            .color(pal.on_surface_variant),
                    );
                    ui.add_space(10.0);

                    egui::ScrollArea::vertical()
                        .id_salt("examples_picker_scroll")
                        .max_height(max_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            for (i, row) in rows.iter().enumerate() {
                                let summary =
                                    EXAMPLES.get(i).and_then(|(_, text)| example_summary(text));
                                if example_row(
                                    ui,
                                    i,
                                    row,
                                    summary,
                                    lang,
                                    &pal,
                                    placeholder_bg,
                                    &expected_key,
                                    now,
                                    &mut animating,
                                ) {
                                    chosen = Some(i);
                                }
                            }
                        });

                    ui.add_space(12.0);
                    use crate::gmk3_app::components::chips::Chip;
                    if Chip::new(Text::Cancel.text(lang)).show(ui).clicked() {
                        open = false;
                    }
                });
            if modal.should_close() {
                open = false;
            }
        }

        if let Some(i) = chosen {
            let rect = ctx.content_rect();
            let is_portrait = rect.height() > rect.width();
            self.queue_command(AppCommand::LoadExample {
                index: i,
                is_portrait,
            });
            open = false;
        }
        if !open {
            self.ui.examples_picker = false;
            self.export.end_examples();
        } else if animating || repaint {
            repaint = true;
        }
        if repaint {
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_summary_uses_first_comment() {
        assert_eq!(
            super::example_summary(
                "// gmk3 0.0.5\n// 布利安桑定理 -- 帕斯卡对偶\nA: d_xy_f_f 0 0\n"
            ),
            Some("布利安桑定理 -- 帕斯卡对偶")
        );
        assert_eq!(super::example_summary("// gmk3 0.0.5\n\n"), None);
        assert_eq!(
            super::example_summary("//\n// 演示根轴\n"),
            Some("演示根轴")
        );
        assert_eq!(super::example_summary("a: d_xy_f_f 0 0\n"), None);
    }
    #[test]
    fn example_row_renders_names_and_thumbnails_headless() {
        let ctx = egui::Context::default();
        let pal = crate::gmk3_app::components::colors::palette(false);
        let row = ExamplePreviewRow {
            name: "demo.gmk3".to_owned(),
            document: None,
            geometries: vec![crate::gmk3_app::app::export_state::ExampleGeometryPreview {
                name: "甲几何".to_owned(),
                entry: Default::default(),
            }],
        };
        let key = ExamplePreviewKey {
            generation: 0,
            theme: crate::view::ThemeId::default(),
            line_style: crate::view::LineStyleId::default(),
            canvas: super::example_thumb_spec(),
        };
        let mut animating = false;
        let out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 700.0),
                )),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = super::example_row(
                        ui,
                        0,
                        &row,
                        Some("简介"),
                        Lang::Zh,
                        &pal,
                        egui::Color32::WHITE,
                        &key,
                        0.0,
                        &mut animating,
                    );
                });
            },
        );
        let debug = format!("{:?}", out.shapes);
        assert!(debug.contains("甲几何"), "几何名称应被绘制");
        assert!(debug.contains("demo.gmk3"));
        assert!(debug.contains("简介"));
        out.drop_without_applying_deltas();
    }
}
