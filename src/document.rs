// src/document.rs
//! 多视图几何文档模型：组合纯几何 IR（`Monkey`）与多页视图集合（`ViewSet`），
//! 并负责 `.gmk3` 文本的 `[geometry]` / `[views]` 分区解析与序列化。

use crate::canvas::camera::Mat3F64;
use crate::canvas::plotter::GridMode;
use crate::canvas::projection::{CompactCamera, ViewData, ViewKind, ViewSet};
use crate::monkey::Monkey;
use crate::monkey::gmk::{Diagnostic, split_sections};

/// 完整几何文档：`Monkey` 保持纯几何，`ViewSet` 保存全部标签页状态。
#[derive(Clone, Debug)]
pub struct Document {
    pub monkey: Monkey,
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
            monkey: Monkey::new(),
            views: ViewSet::single_default(),
        }
    }

    pub fn from_monkey(monkey: Monkey) -> Self {
        Self {
            monkey,
            views: ViewSet::single_default(),
        }
    }

    /// 从 `.gmk3` 文本解析完整文档（兼容无 `[geometry]` / `[views]` 分区的旧文件）。
    pub fn from_dsl(text: &str) -> Result<Self, Vec<Diagnostic>> {
        let monkey = Monkey::from_dsl(text)?;
        let split = split_sections(text);
        let views = if split.has_views_section {
            parse_views_section(&split.views_lines)
        } else {
            ViewSet::single_default()
        };
        Ok(Self { monkey, views })
    }

    /// 导出为 `.gmk3` 文本；`include_views = false` 时仅导出纯几何（与原格式完全一致）。
    pub fn export_dsl(&self, include_views: bool) -> String {
        export_dsl(&self.monkey, &self.views, include_views)
    }
}

/// 导出文档；可复用已有的 `Monkey` / `ViewSet`，避免 App 克隆整份几何。
pub fn export_dsl(monkey: &Monkey, views: &ViewSet, include_views: bool) -> String {
    let geo = monkey.export_dsl();
    if !include_views {
        return geo;
    }
    let mut out = String::with_capacity(geo.len() + views.views.len() * 128 + 64);
    if let Some((first, rest)) = geo.split_once('\n') {
        out.push_str(first);
        out.push('\n');
        out.push('\n');
        out.push_str("[geometry]\n");
        out.push_str(rest);
        if !rest.is_empty() && !rest.ends_with('\n') {
            out.push('\n');
        }
    } else {
        out.push_str("[geometry]\n");
        out.push_str(&geo);
        if !geo.is_empty() && !geo.ends_with('\n') {
            out.push('\n');
        }
    }
    out.push('\n');
    out.push_str("[views]\n");
    match views.active {
        Some(idx) if idx < views.views.len() => {
            out.push_str(&format!("active {idx}\n"));
        }
        _ => {
            out.push_str("active none\n");
        }
    }
    for view in &views.views {
        out.push_str(&format_view_line(view));
        out.push('\n');
    }
    out
}

fn parse_views_section(lines: &[(usize, String)]) -> ViewSet {
    let mut views: Vec<ViewData> = Vec::new();
    let mut active: Option<usize> = None;
    let mut active_explicit_none = false;

    for (_, raw) in lines {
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
                    if val == "none" {
                        active = None;
                        active_explicit_none = true;
                    } else if let Ok(idx) = val.parse::<usize>() {
                        active = Some(idx);
                        active_explicit_none = false;
                    }
                }
            }
            "view" => {
                if let Some(v) = parse_view_tokens(&tokens[1..]) {
                    views.push(v);
                }
            }
            _ => {}
        }
    }

    if views.is_empty() {
        if active_explicit_none {
            return ViewSet {
                views: Vec::new(),
                active: None,
            };
        }
        return ViewSet::single_default();
    }

    let mut set = ViewSet { views, active };
    set.normalize();
    set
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

fn parse_view_tokens(tokens: &[String]) -> Option<ViewData> {
    let mut kind = ViewKind::Projective;
    for tok in tokens {
        if let Some(val) = tok.strip_prefix("mode=") {
            kind = match val {
                "projective" => ViewKind::Projective,
                "compact" | "compact_fixed" | "compact_rotating" => ViewKind::Compact,
                _ => return None,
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

    Some(view)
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
    fn legacy_dsl_without_views_creates_single_projective() {
        let doc = Document::from_dsl(include_str!("../examples/sample.gmk3")).expect("解析成功");
        assert_eq!(doc.monkey.stmts().len(), 17);
        assert_eq!(doc.views.views.len(), 1);
        assert_eq!(doc.views.active, Some(0));
        assert_eq!(doc.views.views[0].kind, ViewKind::Projective);
    }

    #[test]
    fn document_round_trips_multi_views_and_names() {
        let mut doc = Document::from_dsl("a: d_xy_f_f 1 2\n").unwrap();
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
        assert_eq!(parsed.monkey.stmts().len(), 1);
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
        let mut doc = Document::from_dsl("a: d_xy_f_f 0 0\n").unwrap();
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
    fn unknown_view_mode_and_fields_safely_ignored() {
        let src = "// gmk3 0.1.0\n[geometry]\na: d_xy_f_f 0 0\n[views]\nactive 0\nview mode=unknown foo=1\nview mode=compact center=2,3 unknown_key=abc\n";
        let doc = Document::from_dsl(src).unwrap();
        assert_eq!(doc.monkey.stmts().len(), 1);
        assert_eq!(doc.views.views.len(), 1);
        assert_eq!(doc.views.views[0].kind, ViewKind::Compact);
        assert_eq!(doc.views.views[0].center, [2.0, 3.0]);
    }
}
