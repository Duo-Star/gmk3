// src/document.rs
//! 多几何、多视图文档模型：`Document` 持有文件标题/副标题/注解、若干具名 `Geometry`
//! （各自一个 `Monkey`）与全局 `ViewSet`，并负责 `.gmk3` 的
//! `[geometry 名字]` / `[views]` 分区解析与序列化。

use crate::canvas::camera::Mat3F64;
use crate::canvas::plotter::GridMode;
use crate::canvas::projection::{CompactCamera, ViewData, ViewKind, ViewSet};
use crate::monkey::Monkey;
use crate::monkey::gmk::{self, DiagKind, Diagnostic};

/// 一个几何图表：名字 + 独立的几何 IR。
#[derive(Clone, Debug)]
pub struct Geometry {
    pub name: String,
    pub monkey: Monkey,
}

/// 完整几何文档：文件标题 / 副标题 / 注解 + 多个几何图表 + 全局视图标签页。
#[derive(Clone, Debug)]
pub struct Document {
    /// 版本行之后、第一个分区头之前的第一个注释。
    pub title: String,
    /// 第二个注释。
    pub subtitle: String,
    /// 第三个及之后的注释合并成一整段。
    pub content: String,
    geometries: Vec<Geometry>,
    pub views: ViewSet,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl From<Monkey> for Document {
    fn from(monkey: Monkey) -> Self {
        Self::from_monkey(monkey)
    }
}

impl Document {
    pub fn new() -> Self {
        Self {
            title: String::new(),
            subtitle: String::new(),
            content: String::new(),
            geometries: vec![Geometry {
                name: "main".to_owned(),
                monkey: Monkey::new(),
            }],
            views: ViewSet::single_default(),
        }
    }

    pub fn from_monkey(monkey: Monkey) -> Self {
        Self {
            title: String::new(),
            subtitle: String::new(),
            content: String::new(),
            geometries: vec![Geometry {
                name: "main".to_owned(),
                monkey,
            }],
            views: ViewSet::single_default(),
        }
    }

    /// 从 `.gmk3` 文本解析完整文档。
    ///
    /// 严格要求至少一个 `[geometry]` / `[geometry 名字]` 分区。
    pub fn from_dsl(text: &str) -> Result<Self, Vec<Diagnostic>> {
        let split = gmk::split_sections(text);
        let mut diags = split.diags;
        if !split.has_geometry_section {
            diags.push(Diagnostic {
                line: 1,
                col: 1,
                kind: DiagKind::MissingGeometrySection,
            });
            return Err(diags);
        }

        let names: Vec<String> = split
            .geometries
            .iter()
            .map(|section| section.name.clone())
            .collect();
        let mut geometries = Vec::with_capacity(split.geometries.len());
        for section in &split.geometries {
            match Monkey::from_dsl(&section.text) {
                Ok(monkey) => geometries.push(Geometry {
                    name: section.name.clone(),
                    monkey,
                }),
                Err(mut parse_diags) => diags.append(&mut parse_diags),
            }
        }

        let (views, mut view_diags) = parse_views_section(&split.views_lines, &names);
        diags.append(&mut view_diags);

        if !diags.is_empty() {
            return Err(diags);
        }
        Ok(Self {
            title: split.title,
            subtitle: split.subtitle,
            content: split.content,
            geometries,
            views,
        })
    }

    pub fn geometries(&self) -> &[Geometry] {
        &self.geometries
    }

    pub fn geometry(&self, name: &str) -> Option<&Geometry> {
        self.geometries.iter().find(|geometry| geometry.name == name)
    }

    pub fn active_geometry_index(&self) -> usize {
        self.views
            .active_view()
            .and_then(|view| {
                self.geometries
                    .iter()
                    .position(|geometry| geometry.name == view.geometry)
            })
            .unwrap_or(0)
    }

    pub fn active_geometry(&self) -> &Geometry {
        &self.geometries[self.active_geometry_index()]
    }

    pub fn active_geometry_mut(&mut self) -> &mut Geometry {
        let index = self.active_geometry_index();
        &mut self.geometries[index]
    }

    pub fn active_geometry_name(&self) -> &str {
        &self.active_geometry().name
    }

    pub fn active_monkey(&self) -> &Monkey {
        &self.active_geometry().monkey
    }

    pub fn active_monkey_mut(&mut self) -> &mut Monkey {
        &mut self.active_geometry_mut().monkey
    }

    /// 新建一个空几何图表，返回自动生成的名字（`geometry1` / `geometry2` …）。
    pub fn add_empty_geometry(&mut self) -> String {
        let name = (1u64..)
            .map(|n| format!("geometry{n}"))
            .find(|name| self.geometry(name).is_none())
            .expect("编号空间无限");
        self.geometries.push(Geometry {
            name: name.clone(),
            monkey: Monkey::new(),
        });
        name
    }

    /// 标题 / 副标题单行化，并保持“标题 → 副标题 → 内容”的前缀约束。
    ///
    /// 不允许“有副标题但没有标题”或“有内容但没有副标题”：没有占位注释时
    /// 这种状态无法在 `.gmk3` 中无歧义地表达。
    pub fn normalize_header(&mut self) {
        self.title = gmk::single_line(&self.title);
        self.subtitle = gmk::single_line(&self.subtitle);
        self.content = self.content.trim().to_owned();
        if self.title.is_empty() {
            self.subtitle.clear();
            self.content.clear();
        } else if self.subtitle.is_empty() {
            self.content.clear();
        }
    }

    /// 为指定几何图表新建一个视图并激活。
    pub fn add_view(&mut self, geometry: &str, kind: ViewKind) -> Result<usize, &'static str> {
        if self.geometry(geometry).is_none() {
            return Err("几何图表不存在");
        }
        let mut view = ViewData::default_for(kind);
        view.geometry = geometry.to_owned();
        Ok(self.views.add(view))
    }

    /// 导出为 `.gmk3` 文本。
    pub fn export_dsl(&self, include_views: bool) -> String {
        let mut out = String::with_capacity(256);
        out.push_str("// ");
        out.push_str(gmk::GMK_NAME);
        out.push(' ');
        out.push_str(gmk::GMK_VERSION);
        out.push('\n');
        // 无占位注释：只写非空槽；同时保证导出前缀合法（标题 → 副标题 → 内容）。
        let title = self.title.trim();
        let subtitle = if title.is_empty() {
            ""
        } else {
            self.subtitle.trim()
        };
        let content = if subtitle.is_empty() {
            ""
        } else {
            self.content.trim()
        };
        if !title.is_empty() {
            gmk::write_standalone_note(&mut out, title);
        }
        if !subtitle.is_empty() {
            gmk::write_standalone_note(&mut out, subtitle);
        }
        if !content.is_empty() {
            gmk::write_standalone_note(&mut out, content);
        }
        out.push('\n');

        for (index, geometry) in self.geometries.iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            if geometry.name == "main" {
                out.push_str("[geometry]\n");
            } else {
                out.push_str("[geometry ");
                out.push_str(&geometry.name);
                out.push_str("]\n");
            }
            out.push_str(&geometry.monkey.export_body());
        }

        if include_views {
            out.push('\n');
            out.push_str("[views]\n");
            match self.views.active {
                Some(index) if index < self.views.views.len() => {
                    out.push_str(&format!("active {index}\n"));
                }
                _ => {
                    out.push_str("active none\n");
                }
            }
            for view in &self.views.views {
                out.push_str(&format_view_line(view));
                out.push('\n');
            }
        }
        out
    }
}

fn default_geometry(names: &[String]) -> Option<String> {
    if names.iter().any(|name| name == "main") {
        Some("main".to_owned())
    } else if names.len() == 1 {
        Some(names[0].clone())
    } else {
        None
    }
}

fn parse_views_section(
    lines: &[(usize, String)],
    names: &[String],
) -> (ViewSet, Vec<Diagnostic>) {
    let mut views: Vec<ViewData> = Vec::new();
    let mut active: Option<usize> = None;
    let mut active_line: Option<usize> = None;
    let mut active_explicit_none = false;
    let mut diags = Vec::new();
    let default_for_omitted = default_geometry(names);

    for (line_no, raw) in lines {
        let line = strip_view_line_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let tokens = tokenize_view_line(line);
        if tokens.is_empty() {
            continue;
        }
        match tokens[0].as_str() {
            "active" => {
                if let Some(val) = tokens.get(1) {
                    active_line = Some(*line_no);
                    if val == "none" {
                        active = None;
                        active_explicit_none = true;
                    } else if let Ok(idx) = val.parse::<usize>() {
                        active = Some(idx);
                        active_explicit_none = false;
                    } else {
                        diags.push(Diagnostic {
                            line: *line_no,
                            col: 1,
                            kind: DiagKind::InvalidActiveView(val.clone()),
                        });
                    }
                }
            }
            "view" => {
                let mut view = match parse_view_tokens(&tokens[1..]) {
                    Ok(view) => view,
                    Err(mode) => {
                        diags.push(Diagnostic {
                            line: *line_no,
                            col: 1,
                            kind: DiagKind::InvalidViewMode(mode),
                        });
                        continue;
                    }
                };
                let geometry_token = tokens.iter().find_map(|token| {
                    token.strip_prefix("geometry=")
                });
                if geometry_token == Some("") {
                    diags.push(Diagnostic {
                        line: *line_no,
                        col: 1,
                        kind: DiagKind::ViewGeometryMissing,
                    });
                    continue;
                }
                let explicit = geometry_token.filter(|value| !value.is_empty());
                let geometry = match explicit {
                    Some(name) => name.to_owned(),
                    None => match &default_for_omitted {
                        Some(name) => name.clone(),
                        None => {
                            diags.push(Diagnostic {
                                line: *line_no,
                                col: 1,
                                kind: DiagKind::ViewGeometryMissing,
                            });
                            continue;
                        }
                    },
                };
                if !names.contains(&geometry) {
                    diags.push(Diagnostic {
                        line: *line_no,
                        col: 1,
                        kind: DiagKind::UnknownGeometry(geometry),
                    });
                    continue;
                }
                view.geometry = geometry;
                views.push(view);
            }
            _ => {}
        }
    }

    if let Some(index) = active {
        let count = if views.is_empty() {
            if active_explicit_none { 0 } else { 1 }
        } else {
            views.len()
        };
        if index >= count {
            diags.push(Diagnostic {
                line: active_line.unwrap_or(1),
                col: 1,
                kind: DiagKind::InvalidActiveView(index.to_string()),
            });
        }
    }

    if views.is_empty() {
        if active_explicit_none {
            return (
                ViewSet {
                    views: Vec::new(),
                    active: None,
                },
                diags,
            );
        }
        let fallback = names.first().cloned().unwrap_or_else(|| "main".to_owned());
        return (ViewSet::single_default_for(&fallback), diags);
    }

    let mut set = ViewSet { views, active };
    set.normalize();
    (set, diags)
}

fn strip_view_line_comment(raw: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_quotes {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_quotes = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_quotes = true;
            i += 1;
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            return &raw[..i];
        }
        if b == b'#' && raw[..i].trim().is_empty() {
            return "";
        }
        i += 1;
    }
    raw
}

fn tokenize_view_line(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let mut tok = String::new();
        let mut in_quotes = false;
        while i < chars.len() {
            let ch = chars[i];
            if in_quotes {
                if ch == '\\' && i + 1 < chars.len() {
                    let next = chars[i + 1];
                    tok.push(next);
                    i += 2;
                    continue;
                }
                if ch == '"' {
                    in_quotes = false;
                    i += 1;
                    continue;
                }
                tok.push(ch);
                i += 1;
            } else if ch.is_whitespace() {
                break;
            } else if ch == '"' {
                in_quotes = true;
                i += 1;
            } else {
                tok.push(ch);
                i += 1;
            }
        }
        tokens.push(tok);
    }
    tokens
}

fn parse_view_tokens(tokens: &[String]) -> Result<ViewData, String> {
    let mut kind = ViewKind::Projective;
    for tok in tokens {
        if let Some(val) = tok.strip_prefix("mode=") {
            kind = match val {
                "projective" => ViewKind::Projective,
                "compact" | "compact_fixed" | "compact_rotating" => ViewKind::Compact,
                _ => return Err(val.to_owned()),
            };
        }
    }

    let mut view = ViewData::default_for(kind);
    let mut roll: Option<f64> = None;
    let mut has_e1 = false;

    for tok in tokens {
        let Some((key, val)) = tok.split_once('=') else {
            continue;
        };
        match key {
            "mode" => {}
            "geometry" => {}
            "name" => {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    view.name = Some(trimmed.to_owned());
                }
            }
            "center" => {
                if let Some(c) = parse_f64_list::<2>(val) {
                    view.center = c;
                }
            }
            "half_height" | "radius" => {
                if let Ok(r) = val.parse::<f64>() {
                    if r.is_finite() && r > 0.0 {
                        view.scale = r.clamp(1e-6, 1e6);
                    }
                }
            }
            "proj" => {
                if let Some(arr) = parse_f64_list::<9>(val) {
                    let m = Mat3F64 {
                        m: [
                            [arr[0], arr[1], arr[2]],
                            [arr[3], arr[4], arr[5]],
                            [arr[6], arr[7], arr[8]],
                        ],
                    };
                    if m.inverse().is_some() {
                        view.proj_matrix = m.m;
                    }
                }
            }
            "n" => {
                if let Some(n) = parse_f64_list::<3>(val) {
                    view.normal = n;
                }
            }
            "e1" => {
                if let Some(e1) = parse_f64_list::<3>(val) {
                    view.e1 = e1;
                    has_e1 = true;
                }
            }
            "roll" => {
                if let Ok(r) = val.parse::<f64>() {
                    if r.is_finite() {
                        roll = Some(r);
                    }
                }
            }
            "grid" => {
                view.grid_mode = match val {
                    "off" => GridMode::Off,
                    "major" => GridMode::Major,
                    "full" => GridMode::Full,
                    _ => view.grid_mode,
                };
            }
            "axes" => {
                if let Some(b) = parse_bool01(val) {
                    view.show_axes = b;
                }
            }
            "ticks" => {
                if let Some(b) = parse_bool01(val) {
                    view.show_tick_labels = b;
                }
            }
            "horizon" => {
                if let Some(b) = parse_bool01(val) {
                    view.show_horizon = b;
                }
            }
            "old_inf" => {
                if let Some(b) = parse_bool01(val) {
                    view.show_old_infinity = b;
                }
            }
            _ => {}
        }
    }

    if view.kind == ViewKind::Compact {
        let mut cam = CompactCamera {
            center: view.center,
            radius: view.scale,
            normal: view.normal,
            e1: view.e1,
            e2: [0.0, 1.0, 0.0],
        };
        if !has_e1 {
            if let Some(r) = roll {
                cam.set_from_normal_and_roll(view.normal, r);
            } else {
                cam.orthonormalize();
            }
        } else {
            cam.orthonormalize();
        }
        view.normal = cam.normal;
        view.e1 = cam.e1;
    }

    Ok(view)
}

fn parse_f64_list<const N: usize>(s: &str) -> Option<[f64; N]> {
    let mut out = [0.0_f64; N];
    let mut count = 0usize;
    for part in s.split(',') {
        if count >= N {
            return None;
        }
        let v = part.parse::<f64>().ok()?;
        if !v.is_finite() {
            return None;
        }
        out[count] = v;
        count += 1;
    }
    (count == N).then_some(out)
}

fn parse_bool01(s: &str) -> Option<bool> {
    match s {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

fn format_view_line(view: &ViewData) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(10);
    parts.push("view".to_owned());
    parts.push(match view.kind {
        ViewKind::Projective => "mode=projective".to_owned(),
        ViewKind::Compact => "mode=compact".to_owned(),
    });
    parts.push(format!("geometry={}", view.geometry));
    if let Some(name) = view.name.as_deref().filter(|s| !s.is_empty()) {
        parts.push(format!("name=\"{}\"", escape_quoted(name)));
    }
    parts.push(format!("center={},{}", view.center[0], view.center[1]));
    match view.kind {
        ViewKind::Projective => {
            parts.push(format!("half_height={}", view.scale));
            let m = &view.proj_matrix;
            parts.push(format!(
                "proj={},{},{},{},{},{},{},{},{}",
                m[0][0], m[0][1], m[0][2], m[1][0], m[1][1], m[1][2], m[2][0], m[2][1], m[2][2]
            ));
        }
        ViewKind::Compact => {
            parts.push(format!("radius={}", view.scale));
            parts.push(format!(
                "n={},{},{}",
                view.normal[0], view.normal[1], view.normal[2]
            ));
            parts.push(format!(
                "e1={},{},{}",
                view.e1[0], view.e1[1], view.e1[2]
            ));
        }
    }
    parts.push(format!(
        "grid={}",
        match view.grid_mode {
            GridMode::Off => "off",
            GridMode::Major => "major",
            GridMode::Full => "full",
        }
    ));
    parts.push(format!("axes={}", u8::from(view.show_axes)));
    parts.push(format!("ticks={}", u8::from(view.show_tick_labels)));
    parts.push(format!("horizon={}", u8::from(view.show_horizon)));
    if view.kind == ViewKind::Compact {
        parts.push(format!("old_inf={}", u8::from(view.show_old_infinity)));
    }
    parts.join(" ")
}

fn escape_quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_views_creates_default_projective() {
        let doc = Document::from_dsl("// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 1 2\n")
            .expect("解析成功");
        assert_eq!(doc.active_monkey().stmts().len(), 1);
        assert_eq!(doc.views.views.len(), 1);
        assert_eq!(doc.views.active, Some(0));
        assert_eq!(doc.views.views[0].kind, ViewKind::Projective);
    }

    #[test]
    fn document_round_trips_multi_views_and_names() {
        let mut doc = Document::from_dsl("// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 1 2\n").unwrap();
        let mut v1 = ViewData::default_for(ViewKind::Compact);
        v1.name = Some("球面 \"主视图\"".to_owned());
        v1.center = [1.5, -2.5];
        v1.scale = 7.0;
        v1.normal = [0.0, 0.6, -0.8];
        v1.e1 = [1.0, 0.0, 0.0];
        v1.show_old_infinity = false;
        doc.views.add(v1);

        let dsl = doc.export_dsl(true);
        assert!(dsl.contains("[geometry]"));
        assert!(dsl.contains("[views]"));

        let parsed = Document::from_dsl(&dsl).expect("往返解析成功");
        assert_eq!(parsed.active_monkey().stmts().len(), 1);
        assert_eq!(parsed.views.views.len(), 2);
        assert_eq!(parsed.views.active, Some(1));
        assert_eq!(parsed.views.views[1].kind, ViewKind::Compact);
        assert_eq!(
            parsed.views.views[1].name.as_deref(),
            Some("球面 \"主视图\"")
        );
        assert_eq!(parsed.views.views[1].center, [1.5, -2.5]);
        assert!(!parsed.views.views[1].show_old_infinity);
    }

    #[test]
    fn zero_views_round_trips_distinct_from_legacy() {
        let mut doc = Document::from_dsl("// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n").unwrap();
        doc.views.close_at(0);
        assert!(doc.views.views.is_empty());
        assert_eq!(doc.views.active, None);

        let dsl = doc.export_dsl(true);
        let parsed = Document::from_dsl(&dsl).unwrap();
        assert!(parsed.views.views.is_empty());
        assert_eq!(parsed.views.active, None);

        let geo_only = doc.export_dsl(false);
        assert!(!geo_only.contains("[views]"));
        let parsed_geo = Document::from_dsl(&geo_only).unwrap();
        assert_eq!(parsed_geo.views.views.len(), 1);
    }

    #[test]
    fn multi_geometry_subtitle_and_views_round_trip() {
        let src = "// gmk3 0.0.5\n// 总副标题\n// 额外注释\n\n[geometry]\na: d_xy_f_f 0 0\n\n[geometry sheet2]\na: d_xy_f_f 1 1\n\n[views]\nactive 1\nview geometry=main mode=projective name=\"主视图\"\nview geometry=sheet2 mode=compact\n";
        let doc = Document::from_dsl(src).expect("多几何解析成功");
        assert_eq!(doc.title, "总副标题");
        assert_eq!(doc.subtitle, "额外注释");
        assert_eq!(doc.content, "");
        assert_eq!(doc.geometries().len(), 2);
        assert_eq!(doc.geometries()[0].name, "main");
        assert_eq!(doc.geometries()[1].name, "sheet2");
        assert_eq!(doc.active_geometry_name(), "sheet2");
        assert_eq!(doc.views.views.len(), 2);
        assert_eq!(doc.views.views[0].geometry, "main");
        assert_eq!(doc.views.views[0].name.as_deref(), Some("主视图"));
        assert_eq!(doc.views.views[1].geometry, "sheet2");

        let dsl = doc.export_dsl(true);
        assert!(dsl.contains("[geometry sheet2]"));
        assert!(dsl.contains("geometry=sheet2"));
        let parsed = Document::from_dsl(&dsl).expect("往返解析成功");
        assert_eq!(parsed.title, doc.title);
        assert_eq!(parsed.subtitle, doc.subtitle);
        assert_eq!(parsed.content, doc.content);
        assert_eq!(parsed.geometries().len(), 2);
        assert_eq!(parsed.views.views.len(), 2);

        let geo_only = doc.export_dsl(false);
        assert!(!geo_only.contains("[views]"));
        assert!(geo_only.contains("[geometry]"));
        assert!(geo_only.contains("[geometry sheet2]"));
    }

    #[test]
    fn example_header_round_trips() {
        let doc = Document::from_dsl(include_str!("../examples/sample.gmk3")).unwrap();
        assert_eq!(doc.title, "第一个演示");
        let parsed = Document::from_dsl(&doc.export_dsl(true)).unwrap();
        assert_eq!(parsed.title, "第一个演示");

        let doc = Document::from_dsl(include_str!("../examples/brianchon.gmk3")).unwrap();
        assert!(doc.title.starts_with("布利安桑定理"));
        assert!(!doc.title.contains('\n'), "标题应单行化");
        let parsed = Document::from_dsl(&doc.export_dsl(true)).unwrap();
        assert_eq!(parsed.title, doc.title);
    }

    #[test]
    fn preamble_title_subtitle_content_round_trip() {
        let src = "// gmk3 0.0.5\n// 标题\n// 副标题\n// 注解一\n// 注解二\n\n[geometry]\na: d_xy_f_f 0 0\n";
        let doc = Document::from_dsl(src).unwrap();
        assert_eq!(doc.title, "标题");
        assert_eq!(doc.subtitle, "副标题");
        assert_eq!(doc.content, "注解一\n注解二");
        let parsed = Document::from_dsl(&doc.export_dsl(true)).unwrap();
        assert_eq!(parsed.title, doc.title);
        assert_eq!(parsed.subtitle, doc.subtitle);
        assert_eq!(parsed.content, doc.content);
    }

    #[test]
    fn active_geometry_follows_active_view() {
        let src = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[geometry sheet2]\nb: d_xy_f_f 1 1\n[views]\nactive 1\nview geometry=main mode=projective\nview geometry=sheet2 mode=compact\n";
        let mut doc = Document::from_dsl(src).unwrap();
        assert_eq!(doc.active_geometry_name(), "sheet2");
        assert_eq!(doc.active_monkey().stmts().len(), 1);
        doc.views.active = Some(0);
        assert_eq!(doc.active_geometry_name(), "main");
    }

    #[test]
    fn add_view_uses_requested_geometry() {
        let mut doc = Document::new();
        let idx = doc.add_view("main", ViewKind::Compact).unwrap();
        assert_eq!(doc.views.active, Some(idx));
        assert_eq!(doc.views.views[idx].geometry, "main");
        assert_eq!(doc.views.views[idx].kind, ViewKind::Compact);
        assert!(doc.add_view("nope", ViewKind::Projective).is_err());
    }

    #[test]
    fn add_empty_geometry_auto_names() {
        let mut doc = Document::new();
        let first = doc.add_empty_geometry();
        let second = doc.add_empty_geometry();
        assert_eq!(first, "geometry1");
        assert_eq!(second, "geometry2");
        assert!(doc.geometry(&first).is_some());
        assert!(doc.geometry(&second).is_some());
    }

    #[test]
    fn normalize_header_enforces_prefix() {
        let mut doc = Document::new();
        doc.title = "  标题  ".to_owned();
        doc.subtitle = "\n副标题\n".to_owned();
        doc.content = " 注解 ".to_owned();
        doc.normalize_header();
        assert_eq!(doc.title, "标题");
        assert_eq!(doc.subtitle, "副标题");
        assert_eq!(doc.content, "注解");

        doc.title.clear();
        doc.normalize_header();
        assert!(doc.subtitle.is_empty());
        assert!(doc.content.is_empty());

        doc.title = "标题".to_owned();
        doc.subtitle.clear();
        doc.content = "注解".to_owned();
        doc.normalize_header();
        assert!(doc.content.is_empty());
    }

    #[test]
    fn geometry_section_is_required() {
        let err = Document::from_dsl("// gmk3 0.0.5\na: d_xy_f_f 0 0\n").unwrap_err();
        assert!(
            err.iter()
                .any(|d| d.kind == DiagKind::MissingGeometrySection),
            "{err:?}"
        );
    }

    #[test]
    fn invalid_geometry_name_rejected() {
        let src = "// gmk3 0.0.5\n[geometry 1bad]\na: d_xy_f_f 0 0\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter()
                .any(|d| matches!(d.kind, DiagKind::IllegalGeometryName(ref n) if n == "1bad")),
            "{err:?}"
        );
    }

    #[test]
    fn views_before_geometry_rejected() {
        let src = "// gmk3 0.0.5\n[views]\nactive none\n[geometry]\na: d_xy_f_f 0 0\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(err.iter().any(|d| d.kind == DiagKind::ViewsBeforeGeometry), "{err:?}");
        assert!(err.iter().any(|d| d.kind == DiagKind::GeometryAfterViews), "{err:?}");
    }

    #[test]
    fn duplicate_views_section_rejected() {
        let src = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[views]\nactive 0\nview geometry=main mode=projective\n[views]\nactive none\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter().any(|d| d.kind == DiagKind::DuplicateViewsSection),
            "{err:?}"
        );
    }

    #[test]
    fn duplicate_geometry_names_rejected() {
        let src = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[geometry main]\nb: d_xy_f_f 1 1\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter()
                .any(|d| matches!(d.kind, DiagKind::DuplicateGeometry(ref n) if n == "main")),
            "{err:?}"
        );
    }

    #[test]
    fn view_unknown_geometry_rejected() {
        let src = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[views]\nview geometry=nope mode=projective\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter()
                .any(|d| matches!(d.kind, DiagKind::UnknownGeometry(ref n) if n == "nope")),
            "{err:?}"
        );
    }

    #[test]
    fn omitted_view_geometry_defaults_to_main_or_sole() {
        let main = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[geometry sheet2]\nb: d_xy_f_f 1 1\n[views]\nview mode=projective\n";
        let doc = Document::from_dsl(main).unwrap();
        assert_eq!(doc.views.views[0].geometry, "main");

        let sole = "// gmk3 0.0.5\n[geometry sheet1]\na: d_xy_f_f 0 0\n[views]\nview mode=projective\n";
        let doc = Document::from_dsl(sole).unwrap();
        assert_eq!(doc.views.views[0].geometry, "sheet1");
    }

    #[test]
    fn no_views_uses_first_geometry() {
        let src = "// gmk3 0.0.5\n[geometry sheet1]\na: d_xy_f_f 0 0\n";
        let doc = Document::from_dsl(src).unwrap();
        assert_eq!(doc.views.views.len(), 1);
        assert_eq!(doc.views.views[0].geometry, "sheet1");
    }

    #[test]
    fn code_before_geometry_is_rejected() {
        let src = "// gmk3 0.0.5\na: d_xy_f_f 0 0\n[geometry]\nb: d_xy_f_f 1 1\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter().any(|d| d.kind == DiagKind::CodeOutsideGeometry),
            "{err:?}"
        );
    }

    #[test]
    fn unknown_view_mode_is_diagnosed() {
        let src = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[views]\nactive 0\nview mode=unknown foo=1\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter().any(|d| matches!(d.kind, DiagKind::InvalidViewMode(ref m) if m == "unknown")),
            "{err:?}"
        );
    }

    #[test]
    fn unknown_view_fields_are_ignored() {
        let src = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[views]\nactive 0\nview mode=compact center=2,3 unknown_key=abc\n";
        let doc = Document::from_dsl(src).unwrap();
        assert_eq!(doc.active_monkey().stmts().len(), 1);
        assert_eq!(doc.views.views.len(), 1);
        assert_eq!(doc.views.views[0].kind, ViewKind::Compact);
        assert_eq!(doc.views.views[0].center, [2.0, 3.0]);
    }

    #[test]
    fn invalid_active_view_is_diagnosed() {
        let src = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[views]\nactive 3\nview mode=projective\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter().any(|d| matches!(d.kind, DiagKind::InvalidActiveView(ref v) if v == "3")),
            "{err:?}"
        );
    }
}
