// src/gmk3_app/components/code_editor.rs
//! gmk3 内置代码编辑器（语法高亮）。
//!
//! 高亮与 Monkey 的「编译检查」相连：文本变化时用 `Monkey::from_dsl` 重新解析，
//! 得到 `对象名 → 颜色` 映射（对象与其 telescope / 画布同色）。解析失败时保留
//! 上一次的高亮，避免输入中途闪烁。
//!
//! 配色：
//! - 对象名（定义处与参数位置）：对象色；
//! - 方法名、`:`、`#`：中性灰；
//! - 注释：VSCode 风格绿 `#6A9955`；
//! - 实数：近白；
//! - 背景：gruvbox 夜间 `#282828`（编辑器固定夜间风格，不随应用主题变化，
//!   对象颜色也固定使用夜间色板）。

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use eframe::egui;
use egui::text::LayoutJob;
use egui::text_edit::TextEditOutput;
use egui::{Color32, FontId, Response, TextBuffer, TextFormat, Ui};

use super::colors::{method_name_color, palette_color};
use crate::monkey::Monkey;
use crate::monkey::theme::{Palette, Shape};

/// 编辑器字号（等宽）。
pub const EDITOR_FONT_SIZE: f32 = 13.0;

/// 背景：gruvbox 暗色 bg0（编辑器固定夜间风格）。
const BG_DARK: Color32 = Color32::from_rgb(0x28, 0x28, 0x28);
/// VSCode 风格注释绿。
const COMMENT_GREEN: Color32 = Color32::from_rgb(0x6A, 0x99, 0x55);
/// 普通文字（gruvbox fg）。
const TEXT_DARK: Color32 = Color32::from_rgb(0xEB, 0xDB, 0xB2);
/// 实数（近白）。
const NUMBER_DARK: Color32 = Color32::from_rgb(0xF2, 0xEF, 0xE5);
/// 行号文字（弱化暖灰，固定夜间编辑器配色）。
const LINE_NO_COLOR: Color32 = Color32::from_rgb(0x7C, 0x6F, 0x64);
/// 行号槽分隔线。
const LINE_NO_SEPARATOR: Color32 = Color32::from_rgb(0x3C, 0x38, 0x36);
/// 行号字号。
const LINE_NO_FONT_SIZE: f32 = 12.0;
/// 正文与编辑器边缘/行号槽的水平间距。
const TEXT_PAD_X: f32 = 10.0;
/// 正文上下间距。
const TEXT_PAD_Y: f32 = 8.0;
/// 行号槽左右内边距。
const GUTTER_PAD_X: f32 = 8.0;

fn text_color() -> Color32 {
    TEXT_DARK
}

fn number_color() -> Color32 {
    NUMBER_DARK
}

/// 名字 → 颜色 的高亮缓存（由 Monkey 解析结果生成）。
#[derive(Default)]
pub struct HighlightCache {
    sig: u64,
    colors: HashMap<String, Color32>,
}

impl HighlightCache {
    /// 文本变化时重新解析；解析失败保留上次结果。
    pub fn sync(&mut self, text: &str) {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut hasher);
        let sig = hasher.finish();
        if sig == self.sig {
            return;
        }
        self.sig = sig;
        if let Ok(monkey) = Monkey::from_dsl(text) {
            self.colors = name_colors(&monkey);
        }
    }

    pub fn colors(&self) -> &HashMap<String, Color32> {
        &self.colors
    }
}

/// 由解析后的程序生成 `名字 → 颜色`（含内置常量，固定夜间色板）。
fn name_colors(monkey: &Monkey) -> HashMap<String, Color32> {
    let mut map = HashMap::with_capacity(monkey.len() + crate::monkey::CONSTANTS.len());
    for (name, _) in crate::monkey::CONSTANTS {
        map.insert(name.to_owned(), palette_color(Palette::Atom, true));
    }
    for stmt in monkey.stmts() {
        map.insert(stmt.name.clone(), palette_color(stmt.style.color, true));
    }
    map
}

/// 编辑器组件。
pub struct CodeEditor<'a> {
    text: &'a mut String,
    name_colors: &'a HashMap<String, Color32>,
    id_salt: &'a str,
    desired_rows: usize,
    min_height: Option<f32>,
    line_numbers: bool,
}

impl<'a> CodeEditor<'a> {
    pub fn new(text: &'a mut String, name_colors: &'a HashMap<String, Color32>) -> Self {
        Self {
            text,
            name_colors,
            id_salt: "gmk_code_editor",
            desired_rows: 10,
            min_height: None,
            line_numbers: false,
        }
    }

    pub fn id_salt(mut self, id_salt: &'a str) -> Self {
        self.id_salt = id_salt;
        self
    }

    pub fn desired_rows(mut self, rows: usize) -> Self {
        self.desired_rows = rows;
        self
    }

    /// 固定编辑器视口的最小高度；配合外层滚动区可实现固定高度 + 垂直滚动。
    pub fn min_height(mut self, height: f32) -> Self {
        self.min_height = Some(height);
        self
    }

    /// 在左侧显示逻辑行号（软换行续行不重复显示行号）。
    pub fn line_numbers(mut self, show: bool) -> Self {
        self.line_numbers = show;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let Self {
            text,
            name_colors,
            id_salt,
            desired_rows,
            min_height,
            line_numbers,
        } = self;
        let bg = BG_DARK;
        let accent = crate::gmk3_app::components::ACCENT;

        ui.scope(|ui| {
            // 选中高亮跟随主题色
            ui.visuals_mut().selection.bg_fill =
                crate::gmk3_app::components::colors::with_alpha(accent, 0.30);
            ui.visuals_mut().selection.stroke = egui::Stroke::new(1.0, accent);

            let line_font = FontId::monospace(LINE_NO_FONT_SIZE);
            let gutter_width = if line_numbers {
                let lines = source_line_count(text);
                let digits = lines.to_string().len().max(2);
                let sample = "0".repeat(digits);
                let digits_width = ui
                    .painter()
                    .layout_no_wrap(sample, line_font.clone(), LINE_NO_COLOR)
                    .size()
                    .x;
                (GUTTER_PAD_X * 2.0 + digits_width).ceil()
            } else {
                0.0
            };
            let margin = if line_numbers {
                egui::Margin {
                    left: (gutter_width + TEXT_PAD_X).round() as i8,
                    right: TEXT_PAD_X as i8,
                    top: TEXT_PAD_Y as i8,
                    bottom: TEXT_PAD_Y as i8,
                }
            } else {
                egui::Margin::symmetric(TEXT_PAD_X as i8, TEXT_PAD_Y as i8)
            };

            let mut layouter = |ui: &Ui, buf: &dyn TextBuffer, wrap_width: f32| {
                let mut job = highlight_job(buf.as_str(), name_colors);
                job.wrap.max_width = wrap_width;
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let mut text_edit = egui::TextEdit::multiline(text)
                .id_salt(id_salt)
                .code_editor()
                .desired_rows(desired_rows)
                .desired_width(f32::INFINITY)
                .background_color(bg)
                .margin(margin)
                .layouter(&mut layouter);
            if let Some(height) = min_height {
                text_edit = text_edit.min_size(egui::vec2(0.0, height));
            }
            let output = text_edit.show(ui);
            if line_numbers && gutter_width > 0.0 {
                paint_line_numbers(ui, &output, gutter_width, &line_font);
            }
            output.response.response
        })
        .inner
    }
}

/// 源码逻辑行数（包含末尾换行后的空行）。
fn source_line_count(text: &str) -> usize {
    text.split('\n').count().max(1)
}

/// 在 editors 的左侧留白槽内绘制逻辑行号与分隔线。
fn paint_line_numbers(
    ui: &Ui,
    output: &TextEditOutput,
    gutter_width: f32,
    font: &FontId,
) {
    let rect = output.response.response.rect;
    let clip = rect.intersect(ui.clip_rect());
    if clip.width() <= 0.0 || clip.height() <= 0.0 {
        return;
    }
    let gutter_right = rect.left() + gutter_width;
    let painter = ui.painter().with_clip_rect(clip);
    painter.line_segment(
        [
            egui::pos2(gutter_right, clip.top()),
            egui::pos2(gutter_right, clip.bottom()),
        ],
        egui::Stroke::new(1.0, LINE_NO_SEPARATOR),
    );

    let mut line_no = 1usize;
    let mut starts_line = true;
    for row in &output.galley.rows {
        if starts_line {
            let row_rect = row.rect().translate(output.galley_pos.to_vec2());
            if row_rect.intersects(clip) {
                painter.text(
                    egui::pos2(gutter_right - GUTTER_PAD_X, row_rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    line_no.to_string(),
                    font.clone(),
                    LINE_NO_COLOR,
                );
            }
        }
        if row.ends_with_newline {
            line_no += 1;
            starts_line = true;
        } else {
            starts_line = false;
        }
    }
}

/// 词法单元。
#[derive(Clone, Copy, PartialEq)]
enum Tok {
    Colon,
    Hash,
    Word,
}

/// 对整段文本生成高亮 `LayoutJob`。
fn highlight_job(text: &str, name_colors: &HashMap<String, Color32>) -> LayoutJob {
    let font = FontId::monospace(EDITOR_FONT_SIZE);
    let fmt = |color: Color32| TextFormat {
        font_id: font.clone(),
        color,
        ..Default::default()
    };
    let mut job = LayoutJob::default();
    let neutral = text_color();
    let mut in_block = false;

    for line in text.split_inclusive('\n') {
        let (code, newline) = match line.strip_suffix('\n') {
            Some(code) => (code, "\n"),
            None => (line, ""),
        };

        // 整行 `#` 注释（旧格式）：首个非空白字符是 `#`。
        let first = code.len() - code.trim_start().len();
        if !in_block && first < code.len() && code[first..].starts_with('#') {
            if first > 0 {
                job.append(&code[..first], 0.0, fmt(neutral));
            }
            job.append(&code[first..], 0.0, fmt(COMMENT_GREEN));
            if !newline.is_empty() {
                job.append(newline, 0.0, fmt(neutral));
            }
            continue;
        }

        let mut pos = 0;
        while pos < code.len() {
            let rest = &code[pos..];
            if in_block {
                if let Some(end) = rest.find("*/") {
                    job.append(&rest[..end + 2], 0.0, fmt(COMMENT_GREEN));
                    pos += end + 2;
                    in_block = false;
                } else {
                    job.append(rest, 0.0, fmt(COMMENT_GREEN));
                    pos = code.len();
                }
                continue;
            }

            let line_comment = rest.find("//");
            let block_comment = rest.find("/*");
            match (line_comment, block_comment) {
                (Some(l), Some(b)) if b < l => {
                    highlight_code(&rest[..b], name_colors, neutral, &fmt, &mut job);
                    job.append(&rest[b..b + 2], 0.0, fmt(COMMENT_GREEN));
                    pos += b + 2;
                    in_block = true;
                }
                (Some(l), _) => {
                    highlight_code(&rest[..l], name_colors, neutral, &fmt, &mut job);
                    job.append(&rest[l..], 0.0, fmt(COMMENT_GREEN));
                    pos = code.len();
                }
                (None, Some(b)) => {
                    highlight_code(&rest[..b], name_colors, neutral, &fmt, &mut job);
                    job.append(&rest[b..b + 2], 0.0, fmt(COMMENT_GREEN));
                    pos += b + 2;
                    in_block = true;
                }
                (None, None) => {
                    highlight_code(rest, name_colors, neutral, &fmt, &mut job);
                    pos = code.len();
                }
            }
        }

        if !newline.is_empty() {
            job.append(newline, 0.0, fmt(neutral));
        }
    }
    job
}

/// 行内代码高亮（注释已剥离）。
fn highlight_code(
    code: &str,
    name_colors: &HashMap<String, Color32>,
    neutral: Color32,
    fmt: &impl Fn(Color32) -> TextFormat,
    job: &mut LayoutJob,
) {
    let gray = method_name_color(true);
    let number = number_color();

    // 分词：空白分隔；`:` 与 `#` 作为独立符号
    let mut tokens: Vec<(usize, usize, Tok)> = Vec::new();
    let mut start: Option<usize> = None;
    for (i, ch) in code.char_indices() {
        if ch.is_whitespace() {
            if let Some(s) = start.take() {
                tokens.push((s, i, Tok::Word));
            }
        } else if ch == ':' {
            if let Some(s) = start.take() {
                tokens.push((s, i, Tok::Word));
            }
            tokens.push((i, i + 1, Tok::Colon));
        } else if ch == '#' {
            if let Some(s) = start.take() {
                tokens.push((s, i, Tok::Word));
            }
            tokens.push((i, i + 1, Tok::Hash));
        } else {
            start.get_or_insert(i);
        }
    }
    if let Some(s) = start {
        tokens.push((s, code.len(), Tok::Word));
    }

    let mut cursor = 0;
    let mut before_colon = true;
    let mut method_seen = false;
    let mut in_attrs = false;
    for (s, e, kind) in tokens {
        if s > cursor {
            job.append(&code[cursor..s], 0.0, fmt(neutral));
        }
        let word = &code[s..e];
        let color = match kind {
            Tok::Colon => {
                before_colon = false;
                gray
            }
            Tok::Hash => {
                in_attrs = true;
                gray
            }
            Tok::Word => {
                if before_colon {
                    // 对象定义名：按对象色
                    name_colors.get(word).copied().unwrap_or(neutral)
                } else if !method_seen {
                    method_seen = true;
                    gray
                } else if in_attrs {
                    attr_color(word, gray, number, neutral)
                } else if let Some(c) = name_colors.get(word) {
                    // 参数位置的对象名：同对象色
                    *c
                } else if word == crate::monkey::TIME_SYMBOL {
                    palette_color(Palette::Atom, true)
                } else if word.parse::<f64>().is_ok() {
                    number
                } else {
                    neutral
                }
            }
        };
        job.append(word, 0.0, fmt(color));
        cursor = e;
    }
    if cursor < code.len() {
        job.append(&code[cursor..], 0.0, fmt(neutral));
    }
}

/// `#` 之后的属性词：色板词用其颜色，形状 / 开关词用灰，数字用实数色。
fn attr_color(word: &str, gray: Color32, number: Color32, neutral: Color32) -> Color32 {
    if let Some(p) = Palette::from_token(word) {
        palette_color(p, true)
    } else if Shape::from_token(word).is_some()
        || matches!(
            word,
            "visual" | "hidden" | "label_visible" | "label_hidden" | "draggable" | "fixed"
        )
    {
        gray
    } else if word.parse::<f64>().is_ok() {
        number
    } else {
        neutral
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section_text<'a>(job: &'a LayoutJob, s: &egui::text::LayoutSection) -> &'a str {
        &job.text[s.byte_range.start.0..s.byte_range.end.0]
    }

    fn job_text(job: &LayoutJob) -> String {
        job.sections.iter().map(|s| section_text(job, s)).collect()
    }

    #[test]
    fn highlight_covers_full_text_and_colors_comments() {
        let text = "a: d_xy_f_f 1 2 # ube // 注释\nb: l_join_d_d a a\n";
        let mut cache = HighlightCache::default();
        cache.sync(text);
        let job = highlight_job(text, cache.colors());
        assert_eq!(job_text(&job), text, "高亮不得丢失任何字符");
        // 注释段用绿色
        let comment_color = job
            .sections
            .iter()
            .find(|s| section_text(&job, s).contains("注释"))
            .map(|s| s.format.color)
            .expect("注释段存在");
        assert_eq!(comment_color, COMMENT_GREEN);
    }

    #[test]
    fn block_and_hash_comments_are_green() {
        let text = "# 整行注释\n/* block\nstill block */\na: d_xy_f_f 1 2 // tail\n";
        let mut cache = HighlightCache::default();
        cache.sync(text);
        let job = highlight_job(text, cache.colors());
        assert_eq!(job_text(&job), text, "块注释高亮不得丢失字符");
        for needle in ["# 整行注释", "/* block", "still block */", "// tail"] {
            let color = job
                .sections
                .iter()
                .find(|s| section_text(&job, s).contains(needle))
                .map(|s| s.format.color)
                .unwrap_or_else(|| panic!("找不到注释段 {needle}"));
            assert_eq!(color, COMMENT_GREEN, "{needle} 应为注释绿");
        }
    }

    #[test]
    fn object_names_use_their_palette_color() {
        let text = "a: d_xy_f_f 1 2 # ube\nb: l_join_d_d a a\n";
        let mut cache = HighlightCache::default();
        cache.sync(text);
        let ube = palette_color(Palette::Ube, true);
        assert_eq!(cache.colors().get("a"), Some(&ube));
        let job = highlight_job(text, cache.colors());
        // 第二行的参数 a 也应染成对象色
        let a_sections: Vec<_> = job
            .sections
            .iter()
            .filter(|s| section_text(&job, s) == "a")
            .collect();
        assert!(a_sections.len() >= 2);
        assert!(a_sections.iter().all(|s| s.format.color == ube));
    }

    #[test]
    fn source_line_count_includes_trailing_empty_line() {
        assert_eq!(source_line_count(""), 1);
        assert_eq!(source_line_count("a"), 1);
        assert_eq!(source_line_count("a\n"), 2);
        assert_eq!(source_line_count("a\n\nb"), 3);
    }

    #[test]
    fn line_number_editor_renders_headless() {
        let mut text = "a: d_xy_f_f 0 0\n".to_owned();
        for i in 0..40 {
            text.push_str(&format!("# comment {i}\n"));
        }
        let mut cache = HighlightCache::default();
        cache.sync(&text);
        let ctx = egui::Context::default();
        let out = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(240.0)
                    .show(ui, |ui| {
                        CodeEditor::new(&mut text, cache.colors())
                            .line_numbers(true)
                            .desired_rows(1)
                            .min_height(200.0)
                            .show(ui);
                    });
            });
        });
        out.drop_without_applying_deltas();
    }

    #[test]
    fn number_is_not_method_gray() {
        let text = "a: d_xy_f_f 1.25 -3\n";
        let mut cache = HighlightCache::default();
        cache.sync(text);
        let job = highlight_job(text, cache.colors());
        let num = job
            .sections
            .iter()
            .find(|s| section_text(&job, s) == "1.25")
            .map(|s| s.format.color)
            .unwrap();
        assert_eq!(num, NUMBER_DARK);
        assert_ne!(num, method_name_color(true));
    }
}
