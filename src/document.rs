// src/document.rs
//! 多几何、多视图文档模型：`Document` 持有文件标题/副标题/注解、若干具名
//! `Geometry`（各自一个 `Monkey` 与一个 `ViewSet`），并负责 `.gmk3` 的
//! `[document]` / `[geometry 名字]` / `[views 名字]` 分区解析与序列化。

use crate::monkey::Monkey;
use crate::monkey::gmk::{self, DiagKind, Diagnostic};
use crate::view::camera::Mat3F64;
use crate::view::complex::ComplexCamera;
use crate::view::export::CanvasSpec;
use crate::view::grid::GridMode;
use crate::view::model::{ViewData, ViewKind, ViewSet};
use crate::view::projection::CompactCamera;
use crate::view::theme::ThemeId;

/// 一个几何图表：名字 + 独立的几何 IR + 该图表的视图集合。
#[derive(Clone, Debug)]
pub struct Geometry {
    pub name: String,
    pub monkey: Monkey,
    pub views: ViewSet,
}

/// 完整几何文档：文件标题 / 副标题 / 注解 + 多个几何图表 + 当前图表下标。
///
/// 不变量：`geometries` 非空；每个图表的 `views` 至少一个视图；
/// `active_geometry` 始终是有效下标。
#[derive(Clone, Debug)]
pub struct Document {
    /// 版本行之后、第一个分区头之前的第一个注释。
    pub title: String,
    /// 第二个注释。
    pub subtitle: String,
    /// 第三个及之后的注释合并成一整段。
    pub content: String,
    geometries: Vec<Geometry>,
    active_geometry: usize,
    /// 桌面端操作栏可见性（`[document] action_bar=off`，默认显示）。
    pub show_action_bar: bool,
    /// 桌面端对象栏可见性（`[document] object_list=off`，默认显示）。
    pub show_object_list: bool,
    /// 桌面端属性栏可见性（`[document] properties=off`，默认显示）。
    pub show_properties: bool,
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
                views: ViewSet::single_default(),
            }],
            active_geometry: 0,
            show_action_bar: true,
            show_object_list: true,
            show_properties: true,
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
                views: ViewSet::single_default(),
            }],
            active_geometry: 0,
            show_action_bar: true,
            show_object_list: true,
            show_properties: true,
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

        let mut geometries = Vec::with_capacity(split.geometries.len());
        for section in &split.geometries {
            match Monkey::from_dsl(&section.text) {
                Ok(monkey) => geometries.push(Geometry {
                    name: section.name.clone(),
                    monkey,
                    views: ViewSet::single_default(),
                }),
                Err(mut parse_diags) => diags.append(&mut parse_diags),
            }
        }

        // 每个图表的视图分区（缺失 / 空块自动补默认平面视图）。
        for (index, section) in split.geometries.iter().enumerate() {
            let (views, mut view_diags) = parse_views_section(&section.views_lines);
            diags.append(&mut view_diags);
            if let Some(geometry) = geometries.get_mut(index) {
                geometry.views = views;
            }
        }

        // `[document]`：文件级当前图表与桌面端面板显隐偏好。
        let (show_action_bar, show_object_list, show_properties) =
            parse_document_panels(&split.document_lines);
        let mut active_geometry = 0usize;
        if let Some(name) = parse_document_active(&split.document_lines) {
            match geometries.iter().position(|g| g.name == name) {
                Some(index) => active_geometry = index,
                None => diags.push(Diagnostic {
                    line: 1,
                    col: 1,
                    kind: DiagKind::UnknownGeometry(name),
                }),
            }
        }

        if !diags.is_empty() {
            return Err(diags);
        }
        Ok(Self {
            title: split.title,
            subtitle: split.subtitle,
            content: split.content,
            geometries,
            active_geometry,
            show_action_bar,
            show_object_list,
            show_properties,
        })
    }

    pub fn geometries(&self) -> &[Geometry] {
        &self.geometries
    }

    pub fn geometry(&self, name: &str) -> Option<&Geometry> {
        self.geometries
            .iter()
            .find(|geometry| geometry.name == name)
    }

    pub fn geometry_mut(&mut self, name: &str) -> Option<&mut Geometry> {
        self.geometries
            .iter_mut()
            .find(|geometry| geometry.name == name)
    }

    pub fn active_geometry_index(&self) -> usize {
        self.active_geometry
    }

    pub fn set_active_geometry(&mut self, index: usize) {
        if !self.geometries.is_empty() {
            self.active_geometry = index.min(self.geometries.len() - 1);
        }
    }

    /// 按名字切换当前图表；名字不存在时返回 `false` 且不改变状态。
    pub fn set_active_geometry_by_name(&mut self, name: &str) -> bool {
        match self.geometries.iter().position(|g| g.name == name) {
            Some(index) => {
                self.active_geometry = index;
                true
            }
            None => false,
        }
    }

    pub fn active_geometry(&self) -> &Geometry {
        &self.geometries[self.active_geometry]
    }

    pub fn active_geometry_mut(&mut self) -> &mut Geometry {
        &mut self.geometries[self.active_geometry]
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

    pub fn active_views(&self) -> &ViewSet {
        &self.active_geometry().views
    }

    pub fn active_views_mut(&mut self) -> &mut ViewSet {
        &mut self.active_geometry_mut().views
    }

    /// 新建一个空几何图表（含默认平面视图），返回自动生成的名字
    /// （`geometry1` / `geometry2` …），并切换到它。
    pub fn add_empty_geometry(&mut self) -> String {
        let name = (1u64..)
            .map(|n| format!("geometry{n}"))
            .find(|name| self.geometry(name).is_none())
            .expect("编号空间无限");
        self.geometries.push(Geometry {
            name: name.clone(),
            monkey: Monkey::new(),
            views: ViewSet::single_default(),
        });
        self.active_geometry = self.geometries.len() - 1;
        name
    }

    /// 标题 / 副标题单行化，注解去首尾空白；三个槽位可独立存在。
    ///
    /// 若只有后面槽位非空，导出时会在前面写入空 `//` 占位注释，
    /// 以保留槽位位置并保证 `.gmk3` 往返解析一致。
    pub fn normalize_header(&mut self) {
        self.title = gmk::single_line(&self.title);
        self.subtitle = gmk::single_line(&self.subtitle);
        self.content = self.content.trim().to_owned();
    }

    /// 为指定几何图表新建一个视图，激活它并切换到该图表。
    pub fn add_view(&mut self, geometry: &str, kind: ViewKind) -> Result<usize, &'static str> {
        let Some(index) = self.geometries.iter().position(|g| g.name == geometry) else {
            return Err("几何图表不存在");
        };
        let view = ViewData::default_for(kind);
        let view_index = self.geometries[index].views.add(view);
        self.active_geometry = index;
        Ok(view_index)
    }

    /// 重命名几何图表（视图仍归属其中，无需改写任何引用）。
    pub fn rename_geometry(&mut self, name: &str, new_name: &str) -> Result<(), &'static str> {
        let new_name = new_name.trim();
        if !gmk::valid_ident(new_name) {
            return Err("非法几何名");
        }
        if new_name != name && self.geometry(new_name).is_some() {
            return Err("几何名已存在");
        }
        let Some(geometry) = self.geometries.iter_mut().find(|g| g.name == name) else {
            return Err("几何图表不存在");
        };
        geometry.name = new_name.to_owned();
        Ok(())
    }

    /// 删除几何图表（连带其视图）。至少保留一个图表。
    ///
    /// 删除当前图表时落到原位置的下一个（末尾则上一个）。
    pub fn remove_geometry(&mut self, name: &str) -> Result<(), &'static str> {
        if self.geometries.len() <= 1 {
            return Err("至少保留一个图表");
        }
        let Some(index) = self.geometries.iter().position(|g| g.name == name) else {
            return Err("几何图表不存在");
        };
        self.geometries.remove(index);
        if self.active_geometry >= self.geometries.len() {
            self.active_geometry = self.geometries.len() - 1;
        } else if index < self.active_geometry {
            self.active_geometry -= 1;
        }
        Ok(())
    }

    /// 判断两份文档的历史内容是否相同。
    ///
    /// 忽略活动图表 / 活动视图和相机导航状态，只比较标题、构造与视图结构
    /// （数量 / 类型 / 名称），避免纯导航操作产生无意义历史步骤。
    pub fn same_history_content(&self, other: &Self) -> bool {
        self.title == other.title
            && self.subtitle == other.subtitle
            && self.content == other.content
            && self.geometries.len() == other.geometries.len()
            && self.geometries.iter().zip(&other.geometries).all(|(a, b)| {
                a.name == b.name
                    && a.monkey.same_program(&b.monkey)
                    && same_view_structure(&a.views, &b.views)
            })
    }

    /// 保留当前文档的导航 / 显示状态，仅从历史快照恢复结构内容。
    ///
    /// 按几何名与视图下标对应；改名且图表数量未变时按下标回退匹配；
    /// 类型不一致的视图不混用相机数据。
    pub fn preserve_navigation_from(&mut self, current: &Self) {
        // 面板显隐是纯界面偏好，不随历史快照回退。
        self.show_action_bar = current.show_action_bar;
        self.show_object_list = current.show_object_list;
        self.show_properties = current.show_properties;
        let same_count = self.geometries.len() == current.geometries.len();
        for (index, geometry) in self.geometries.iter_mut().enumerate() {
            let cur = current
                .geometry(&geometry.name)
                .or_else(|| same_count.then(|| current.geometries.get(index)).flatten());
            let Some(cur) = cur else {
                continue;
            };
            if let Some(cur_active) = cur.views.active
                && let (Some(rv), Some(cv)) = (
                    geometry.views.views.get(cur_active),
                    cur.views.views.get(cur_active),
                )
                && rv.kind == cv.kind
            {
                geometry.views.active = Some(cur_active);
            }
            for (restored_view, current_view) in
                geometry.views.views.iter_mut().zip(&cur.views.views)
            {
                if restored_view.kind == current_view.kind {
                    restored_view.copy_navigation_from(current_view);
                }
            }
            geometry.views.normalize();
        }
    }

    /// 导出为 `.gmk3` 文本。
    pub fn export_dsl(&self, include_views: bool) -> String {
        let mut out = String::with_capacity(256);
        out.push_str("// ");
        out.push_str(gmk::GMK_NAME);
        out.push(' ');
        out.push_str(gmk::GMK_VERSION);
        out.push('\n');
        // 文件头三槽可独立存在；只写到最后一个非空槽，前面空槽写 `//` 占位。
        let title = self.title.trim();
        let subtitle = self.subtitle.trim();
        let content = self.content.trim();
        if !title.is_empty() || !subtitle.is_empty() || !content.is_empty() {
            if title.is_empty() {
                out.push_str("//\n");
            } else {
                gmk::write_standalone_note(&mut out, title);
            }
            if !subtitle.is_empty() || !content.is_empty() {
                if subtitle.is_empty() {
                    out.push_str("//\n");
                } else {
                    gmk::write_standalone_note(&mut out, subtitle);
                }
            }
            if !content.is_empty() {
                gmk::write_standalone_note(&mut out, content);
            }
        }
        out.push('\n');

        // `[document]`：当前图表非首个时写 active；隐藏的面板写 =off。
        // 全部默认（首个图表且三栏都显示）时省略整个分区。
        let has_panels = !self.show_action_bar || !self.show_object_list || !self.show_properties;
        if self.active_geometry != 0 || has_panels {
            out.push_str("[document]\n");
            if self.active_geometry != 0
                && let Some(name) = self
                    .geometries
                    .get(self.active_geometry)
                    .map(|g| g.name.as_str())
            {
                out.push_str("active=");
                out.push_str(name);
                out.push('\n');
            }
            if !self.show_action_bar {
                out.push_str("action_bar=off\n");
            }
            if !self.show_object_list {
                out.push_str("object_list=off\n");
            }
            if !self.show_properties {
                out.push_str("properties=off\n");
            }
            out.push('\n');
        }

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

            // 唯一且等于默认平面视图时省略 `[views]`，保持简单文件极简。
            if include_views && !is_single_default_view(&geometry.views) {
                out.push('\n');
                if geometry.name == "main" {
                    out.push_str("[views]\n");
                } else {
                    out.push_str("[views ");
                    out.push_str(&geometry.name);
                    out.push_str("]\n");
                }
                if let Some(active) = geometry.views.active {
                    if active != 0 {
                        out.push_str(&format!("active {active}\n"));
                    }
                }
                for view in &geometry.views.views {
                    out.push_str(&format_view_line(view));
                    out.push('\n');
                }
            }
        }
        out
    }
}

/// 视图结构是否相同（忽略活动视图与相机导航状态）。
fn same_view_structure(a: &ViewSet, b: &ViewSet) -> bool {
    a.views.len() == b.views.len()
        && a.views
            .iter()
            .zip(&b.views)
            .all(|(av, bv)| av.kind == bv.kind && av.name == bv.name && av.export == bv.export)
}

/// 唯一且为默认平面视图时省略 `[views]` 分区。
fn is_single_default_view(views: &ViewSet) -> bool {
    views.views.len() == 1
        && views.active == Some(0)
        && views.views[0] == ViewData::default_for(ViewKind::Projective)
}

/// 解析 `[document]` 分区里的 `active=<name>` 行（可无 `=`，兼容 `active name`）。
fn parse_document_active(lines: &[(usize, String)]) -> Option<String> {
    for (_, raw) in lines {
        let line = strip_view_line_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("active") {
            let rest = rest.trim_start();
            let value = rest.strip_prefix('=').unwrap_or(rest).trim();
            if !value.is_empty() {
                return Some(value.to_owned());
            }
        }
        // 忽略其它行（前向兼容）。
    }
    None
}

/// 解析 `[document]` 中的桌面端面板显隐偏好。
///
/// 支持 `action_bar=off` / `object_list=off` / `properties=off`；也接受
/// `on` / `true` / `1` 与 `off` / `false` / `0`。未知键与非法值忽略（前向兼容），
/// 省略时默认三栏都显示。
fn parse_document_panels(lines: &[(usize, String)]) -> (bool, bool, bool) {
    let mut show_action_bar = true;
    let mut show_object_list = true;
    let mut show_properties = true;
    for (_, raw) in lines {
        let line = strip_view_line_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let (key, value) = if let Some((key, value)) = line.split_once('=') {
            (key.trim(), value.trim())
        } else {
            let mut parts = line.split_whitespace();
            let Some(key) = parts.next() else { continue };
            (key, parts.next().unwrap_or(""))
        };
        let Some(on) = parse_document_switch(value) else {
            continue;
        };
        match key {
            "action_bar" => show_action_bar = on,
            "object_list" => show_object_list = on,
            "properties" => show_properties = on,
            _ => {}
        }
    }
    (show_action_bar, show_object_list, show_properties)
}

fn parse_document_switch(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "on" | "true" | "1" => Some(true),
        "off" | "false" | "0" => Some(false),
        _ => None,
    }
}

/// 解析单个 `[views 名字]` 分区（不含分区头）。
fn parse_views_section(lines: &[(usize, String)]) -> (ViewSet, Vec<Diagnostic>) {
    let mut views: Vec<ViewData> = Vec::new();
    let mut active: Option<usize> = None;
    let mut active_line: Option<usize> = None;
    let mut diags = Vec::new();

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
                if let Some(value) = tokens.get(1) {
                    active_line = Some(*line_no);
                    // `active none` 不再合法：每图表至少一个视图。
                    if value == "none" {
                        diags.push(Diagnostic {
                            line: *line_no,
                            col: 1,
                            kind: DiagKind::InvalidActiveView(value.clone()),
                        });
                    } else if let Ok(idx) = value.parse::<usize>() {
                        active = Some(idx);
                    } else {
                        diags.push(Diagnostic {
                            line: *line_no,
                            col: 1,
                            kind: DiagKind::InvalidActiveView(value.clone()),
                        });
                    }
                }
            }
            "view" => match parse_view_tokens(&tokens[1..]) {
                Ok(view) => views.push(view),
                Err(ViewParseError::Mode(mode)) => diags.push(Diagnostic {
                    line: *line_no,
                    col: 1,
                    kind: DiagKind::InvalidViewMode(mode),
                }),
                Err(ViewParseError::Export(token)) => diags.push(Diagnostic {
                    line: *line_no,
                    col: 1,
                    kind: DiagKind::InvalidExportSetting(token),
                }),
            },
            _ => {}
        }
    }

    if views.is_empty() {
        // 缺失 / 空块：默认平面视图。
        return (ViewSet::single_default(), diags);
    }

    if let Some(index) = active {
        if index >= views.len() {
            diags.push(Diagnostic {
                line: active_line.unwrap_or(1),
                col: 1,
                kind: DiagKind::InvalidActiveView(index.to_string()),
            });
        }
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

enum ViewParseError {
    Mode(String),
    Export(String),
}

fn parse_view_tokens(tokens: &[String]) -> Result<ViewData, ViewParseError> {
    let mut kind = ViewKind::Projective;
    for tok in tokens {
        if let Some(val) = tok.strip_prefix("mode=") {
            kind = match val {
                "projective" => ViewKind::Projective,
                "compact" | "compact_fixed" | "compact_rotating" => ViewKind::Compact,
                "complex" | "complex_affine" => ViewKind::Complex,
                "complex_infinite_a" => ViewKind::ComplexInfiniteA,
                _ => return Err(ViewParseError::Mode(val.to_owned())),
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
            "xre" | "yre" | "xim" | "yim" => {
                if let Some(v) = parse_f64_list::<2>(val) {
                    let idx = match key {
                        "xre" => crate::view::complex::AXIS_X_RE,
                        "yre" => crate::view::complex::AXIS_Y_RE,
                        "xim" => crate::view::complex::AXIS_X_IM,
                        _ => crate::view::complex::AXIS_Y_IM,
                    };
                    view.complex_center[idx] = v[0];
                    if v[1].is_finite() && v[1] > 0.0 {
                        view.complex_half[idx] = v[1].clamp(1e-6, 1e6);
                    }
                }
            }
            "rot" => {
                if let Some(r) = parse_f64_list::<9>(val) {
                    let mut rot = [[r[0], r[1], r[2]], [r[3], r[4], r[5]], [r[6], r[7], r[8]]];
                    if crate::view::complex::normalize_rotation(&mut rot).is_ok() {
                        view.complex_rot = rot;
                    }
                }
            }
            "grid" => {
                view.grid_mode = match val {
                    "off" => GridMode::Off,
                    "major" => GridMode::Major,
                    "full" => GridMode::Full,
                    "dots" => GridMode::Dots,
                    "triangle" => GridMode::Triangle,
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
            "image" => match CanvasSpec::parse_token(val) {
                Some(spec) => view.export.canvas = Some(spec),
                None => return Err(ViewParseError::Export(tok.clone())),
            },
            "export_theme" => match ThemeId::from_dsl_name(val) {
                Some(theme) => view.export.theme = Some(theme),
                None => return Err(ViewParseError::Export(tok.clone())),
            },
            // 未知字段（含历史 `geometry=`）静默忽略。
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
    } else if matches!(view.kind, ViewKind::Complex | ViewKind::ComplexInfiniteA) {
        let cam = ComplexCamera {
            center: view.complex_center,
            half: view.complex_half,
            rot: view.complex_rot,
            infinite_a: view.kind == ViewKind::ComplexInfiniteA,
        }
        .sanitized();
        view.complex_center = cam.center;
        view.complex_half = cam.half;
        view.complex_rot = cam.rot;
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
    let mut parts: Vec<String> = Vec::with_capacity(12);
    parts.push("view".to_owned());
    parts.push(match view.kind {
        ViewKind::Projective => "mode=projective".to_owned(),
        ViewKind::Compact => "mode=compact".to_owned(),
        ViewKind::Complex => "mode=complex".to_owned(),
        ViewKind::ComplexInfiniteA => "mode=complex_infinite_a".to_owned(),
    });
    if let Some(name) = view.name.as_deref().filter(|s| !s.is_empty()) {
        parts.push(format!("name=\"{}\"", escape_quoted(name)));
    }
    match view.kind {
        ViewKind::Projective => {
            parts.push(format!("center={},{}", view.center[0], view.center[1]));
            parts.push(format!("half_height={}", view.scale));
            let m = &view.proj_matrix;
            parts.push(format!(
                "proj={},{},{},{},{},{},{},{},{}",
                m[0][0], m[0][1], m[0][2], m[1][0], m[1][1], m[1][2], m[2][0], m[2][1], m[2][2]
            ));
        }
        ViewKind::Compact => {
            parts.push(format!("center={},{}", view.center[0], view.center[1]));
            parts.push(format!("radius={}", view.scale));
            parts.push(format!(
                "n={},{},{}",
                view.normal[0], view.normal[1], view.normal[2]
            ));
            parts.push(format!("e1={},{},{}", view.e1[0], view.e1[1], view.e1[2]));
        }
        ViewKind::Complex | ViewKind::ComplexInfiniteA => {
            let c = view.complex_center;
            let h = view.complex_half;
            parts.push(format!("xre={},{}", c[0], h[0]));
            parts.push(format!("yre={},{}", c[1], h[1]));
            parts.push(format!("xim={},{}", c[2], h[2]));
            parts.push(format!("yim={},{}", c[3], h[3]));
            let r = &view.complex_rot;
            parts.push(format!(
                "rot={},{},{},{},{},{},{},{},{}",
                r[0][0], r[0][1], r[0][2], r[1][0], r[1][1], r[1][2], r[2][0], r[2][1], r[2][2]
            ));
        }
    }
    parts.push(format!(
        "grid={}",
        match view.grid_mode {
            GridMode::Off => "off",
            GridMode::Major => "major",
            GridMode::Full => "full",
            GridMode::Dots => "dots",
            GridMode::Triangle => "triangle",
        }
    ));
    parts.push(format!("axes={}", u8::from(view.show_axes)));
    parts.push(format!("ticks={}", u8::from(view.show_tick_labels)));
    parts.push(format!("horizon={}", u8::from(view.show_horizon)));
    if let Some(canvas) = view.export.canvas {
        parts.push(format!("image={}", canvas.format_token()));
    }
    if let Some(theme) = view.export.theme {
        parts.push(format!("export_theme={}", theme.dsl_name()));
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
    fn default_view_display_settings_match_design() {
        let doc = Document::new();
        let plane = &doc.active_views().views[0];
        assert_eq!(plane.kind, ViewKind::Projective);
        assert_eq!(plane.grid_mode, GridMode::Off);
        assert!(!plane.show_axes);
        assert!(!plane.show_tick_labels);
        assert!(plane.show_horizon);

        let compact = ViewData::default_for(ViewKind::Compact);
        assert_eq!(compact.grid_mode, GridMode::Full);
        assert!(compact.show_axes);
        assert!(compact.show_tick_labels);
        assert!(compact.show_horizon);
    }

    #[test]
    fn no_views_creates_default_projective() {
        let doc =
            Document::from_dsl("// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 1 2\n").expect("解析成功");
        assert_eq!(doc.active_monkey().stmts().len(), 1);
        assert_eq!(doc.active_views().views.len(), 1);
        assert_eq!(doc.active_views().active, Some(0));
        assert_eq!(doc.active_views().views[0].kind, ViewKind::Projective);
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
        v1.show_horizon = false;
        doc.active_views_mut().add(v1);

        let dsl = doc.export_dsl(true);
        assert!(dsl.contains("[geometry]"));
        assert!(dsl.contains("[views]"));
        assert!(
            !dsl.contains("old_inf"),
            "紧凑视图不应再导出 old_inf：{dsl}"
        );
        assert!(dsl.contains("horizon=0"), "{dsl}");

        let parsed = Document::from_dsl(&dsl).expect("往返解析成功");
        assert_eq!(parsed.active_monkey().stmts().len(), 1);
        assert_eq!(parsed.active_views().views.len(), 2);
        assert_eq!(parsed.active_views().active, Some(1));
        assert_eq!(parsed.active_views().views[1].kind, ViewKind::Compact);
        assert_eq!(
            parsed.active_views().views[1].name.as_deref(),
            Some("球面 \"主视图\"")
        );
        assert_eq!(parsed.active_views().views[1].center, [1.5, -2.5]);
        assert!(!parsed.active_views().views[1].show_horizon);
    }

    #[test]
    fn multi_geometry_views_round_trip() {
        let src = "// gmk3 0.0.5\n// 标题\n// 副标题\n\n[document]\nactive=sheet2\n\n[geometry]\na: d_xy_f_f 0 0\n\n[views]\nactive 0\nview mode=projective name=\"主视图\"\n\n[geometry sheet2]\na: d_xy_f_f 1 1\n\n[views sheet2]\nactive 1\nview mode=compact\nview mode=projective\n";
        let doc = Document::from_dsl(src).expect("多几何解析成功");
        assert_eq!(doc.title, "标题");
        assert_eq!(doc.subtitle, "副标题");
        assert_eq!(doc.content, "");
        assert_eq!(doc.geometries().len(), 2);
        assert_eq!(doc.geometries()[0].name, "main");
        assert_eq!(doc.geometries()[1].name, "sheet2");
        assert_eq!(doc.active_geometry_name(), "sheet2");
        assert_eq!(doc.geometries()[0].views.views.len(), 1);
        assert_eq!(
            doc.geometries()[0].views.views[0].name.as_deref(),
            Some("主视图")
        );
        assert_eq!(doc.geometries()[1].views.views.len(), 2);
        assert_eq!(doc.geometries()[1].views.active, Some(1));
        assert_eq!(doc.geometries()[1].views.views[0].kind, ViewKind::Compact);

        let dsl = doc.export_dsl(true);
        assert!(dsl.contains("[geometry sheet2]"));
        assert!(dsl.contains("[views sheet2]"));
        assert!(dsl.contains("active=sheet2"));
        assert!(
            !dsl.contains("geometry="),
            "视图行不应再有 geometry=：{dsl}"
        );
        let parsed = Document::from_dsl(&dsl).expect("往返解析成功");
        assert_eq!(parsed.title, doc.title);
        assert_eq!(parsed.subtitle, doc.subtitle);
        assert_eq!(parsed.content, doc.content);
        assert_eq!(parsed.geometries().len(), 2);
        assert_eq!(parsed.active_geometry_name(), "sheet2");
        assert_eq!(parsed.geometries()[1].views.views.len(), 2);

        let geo_only = doc.export_dsl(false);
        assert!(!geo_only.contains("[views]"));
        assert!(geo_only.contains("[geometry]"));
        assert!(geo_only.contains("[geometry sheet2]"));
    }

    #[test]
    fn view_grid_modes_round_trip() {
        for (token, mode) in [
            ("off", GridMode::Off),
            ("major", GridMode::Major),
            ("full", GridMode::Full),
            ("dots", GridMode::Dots),
            ("triangle", GridMode::Triangle),
        ] {
            // ticks=1 让视图非默认，避免默认空白视图被整段省略。
            let src = format!(
                "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n\n[views]\nview mode=projective grid={token} ticks=1\n"
            );
            let doc = Document::from_dsl(&src).unwrap_or_else(|e| panic!("{token}: {e:?}"));
            assert_eq!(doc.active_views().views[0].grid_mode, mode);
            let out = doc.export_dsl(true);
            assert!(out.contains(&format!("grid={token}")), "{token}: {out}");
            let parsed = Document::from_dsl(&out).unwrap();
            assert_eq!(parsed.active_views().views[0].grid_mode, mode);
        }
    }

    #[test]
    fn complex_view_defaults_and_round_trip() {
        let default = ViewData::default_for(ViewKind::Complex);
        assert_eq!(default.kind, ViewKind::Complex);
        assert_eq!(default.grid_mode, GridMode::Full);
        assert!(default.show_axes);
        assert!(default.show_tick_labels);
        assert!(!default.show_horizon);
        assert_eq!(default.complex_center, [0.0; 4]);
        assert_eq!(default.complex_half, [4.0; 4]);
        let mut rot = default.complex_rot;
        assert!(crate::view::complex::normalize_rotation(&mut rot).is_ok());
        assert!((0..3).all(|i| (rot[i][i] - default.complex_rot[i][i]).abs() < 1e-9));

        let src = "// gmk3 0.0.5\n[geometry]\na: d_xyz_f_f_f 0 0 1\n\n[views]\nview mode=complex name=\"复面\" xre=1,5 yre=-2,3 xim=0.5,2 yim=-1,6 grid=full axes=1 ticks=1 horizon=0\n";
        let doc = Document::from_dsl(src).expect("复仿射视图解析成功");
        let v = &doc.active_views().views[0];
        assert_eq!(v.kind, ViewKind::Complex);
        assert_eq!(v.complex_center, [1.0, -2.0, 0.5, -1.0]);
        assert_eq!(v.complex_half, [5.0, 3.0, 2.0, 6.0]);
        assert_eq!(v.grid_mode, GridMode::Full);
        assert!(!v.show_horizon);

        let dsl = doc.export_dsl(true);
        assert!(dsl.contains("mode=complex"), "{dsl}");
        assert!(dsl.contains("xre=1,5"), "{dsl}");
        assert!(dsl.contains("xim=0.5,2"), "{dsl}");
        assert!(dsl.contains("rot="), "{dsl}");
        let parsed = Document::from_dsl(&dsl).expect("复仿射视图往返解析成功");
        let pv = &parsed.active_views().views[0];
        assert_eq!(pv.kind, ViewKind::Complex);
        assert_eq!(pv.name.as_deref(), Some("复面"));
        assert_eq!(pv.complex_center, v.complex_center);
        assert_eq!(pv.complex_half, v.complex_half);
        for i in 0..3 {
            for j in 0..3 {
                assert!((pv.complex_rot[i][j] - v.complex_rot[i][j]).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn complex_infinite_a_defaults_and_round_trip() {
        let default = ViewData::default_for(ViewKind::ComplexInfiniteA);
        assert_eq!(default.kind, ViewKind::ComplexInfiniteA);
        assert_eq!(default.grid_mode, GridMode::Full);
        assert!(default.show_axes);
        assert!(default.show_tick_labels);
        assert!(!default.show_horizon);

        let src = "// gmk3 0.0.5\n[geometry]\na: d_xyz_f_f_f 0 0 1\n\n[views]\nview mode=complex_infinite_a name=\"无限A\" grid=full axes=1 ticks=1 horizon=0\n";
        let doc = Document::from_dsl(src).expect("complex_infinite_a 解析成功");
        let v = &doc.active_views().views[0];
        assert_eq!(v.kind, ViewKind::ComplexInfiniteA);
        assert_eq!(v.name.as_deref(), Some("无限A"));
        assert!(matches!(
            v.to_projection(),
            crate::view::ViewProjection::Complex(cam) if cam.infinite_a
        ));
        let values = v.complex_values_text();
        assert!(values.contains("mode=complex_infinite_a"), "{values}");
        assert!(values.contains("xre="), "{values}");
        assert!(values.contains("rot="), "{values}");
        let dsl = doc.export_dsl(true);
        assert!(dsl.contains("mode=complex_infinite_a"), "{dsl}");
        let parsed = Document::from_dsl(&dsl).expect("往返解析成功");
        assert_eq!(
            parsed.active_views().views[0].kind,
            ViewKind::ComplexInfiniteA
        );
    }

    #[test]
    fn omitted_default_view_section_round_trips() {
        // 只有一个默认平面视图时导出不写 [views]；重新导入恢复默认。
        let doc = Document::from_dsl("// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n").unwrap();
        let dsl = doc.export_dsl(true);
        assert!(!dsl.contains("[views]"), "{dsl}");
        let parsed = Document::from_dsl(&dsl).unwrap();
        assert_eq!(parsed.active_views().views.len(), 1);
        assert_eq!(parsed.active_views().views[0].kind, ViewKind::Projective);
    }

    #[test]
    fn example_header_round_trips() {
        let doc = Document::from_dsl(include_str!("../tests/fixtures/sample.gmk3")).unwrap();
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
    fn document_active_geometry_persists() {
        let mut doc = Document::from_dsl(
            "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[geometry sheet2]\nb: d_xy_f_f 1 1\n",
        )
        .unwrap();
        assert_eq!(doc.active_geometry_name(), "main");
        assert!(doc.set_active_geometry_by_name("sheet2"));
        let dsl = doc.export_dsl(true);
        assert!(dsl.contains("active=sheet2"));
        let parsed = Document::from_dsl(&dsl).unwrap();
        assert_eq!(parsed.active_geometry_name(), "sheet2");
    }

    #[test]
    fn add_view_uses_requested_geometry() {
        let mut doc = Document::new();
        let idx = doc.add_view("main", ViewKind::Compact).unwrap();
        assert_eq!(doc.active_views().active, Some(idx));
        assert_eq!(doc.active_views().views[idx].kind, ViewKind::Compact);
        assert!(doc.add_view("nope", ViewKind::Projective).is_err());
    }

    #[test]
    fn add_empty_geometry_auto_names_and_switches() {
        let mut doc = Document::new();
        let first = doc.add_empty_geometry();
        let second = doc.add_empty_geometry();
        assert_eq!(first, "geometry1");
        assert_eq!(second, "geometry2");
        assert_eq!(doc.active_geometry_name(), "geometry2");
        assert!(doc.geometry(&first).is_some());
        assert!(doc.geometry(&second).is_some());
        // 每个图表都自带一个默认平面视图。
        assert_eq!(doc.geometry(&first).unwrap().views.views.len(), 1);
        assert_eq!(doc.geometry(&second).unwrap().views.views.len(), 1);
    }

    #[test]
    fn rename_geometry_keeps_views() {
        let mut doc = Document::from_dsl(
            "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[views]\nview mode=compact\n",
        )
        .unwrap();
        doc.rename_geometry("main", "chart1").unwrap();
        assert!(doc.geometry("main").is_none());
        assert_eq!(doc.geometry("chart1").unwrap().views.views.len(), 1);
        assert_eq!(
            doc.geometry("chart1").unwrap().views.views[0].kind,
            ViewKind::Compact
        );
        assert!(doc.rename_geometry("chart1", "1bad").is_err());
        assert!(
            doc.rename_geometry("chart1", "chart1").is_ok(),
            "同名重命名应无害"
        );
    }

    #[test]
    fn remove_geometry_adjusts_active() {
        let mut doc = Document::from_dsl(
            "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[geometry b]\na: d_xy_f_f 1 1\n[geometry c]\na: d_xy_f_f 2 2\n",
        )
        .unwrap();
        doc.set_active_geometry_by_name("c");
        doc.remove_geometry("c").unwrap();
        assert_eq!(
            doc.active_geometry_name(),
            "b",
            "删除末尾当前图表应落到上一个"
        );

        doc.remove_geometry("main").unwrap();
        assert_eq!(doc.active_geometry_name(), "b");
        assert_eq!(doc.geometries().len(), 1);
        assert!(doc.remove_geometry("b").is_err(), "最后一个图表不可删");
    }

    #[test]
    fn normalize_header_trims_without_clearing_slots() {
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
        assert_eq!(doc.subtitle, "副标题");
        assert_eq!(doc.content, "注解");

        doc.title = "标题".to_owned();
        doc.subtitle.clear();
        doc.normalize_header();
        assert_eq!(doc.content, "注解");
    }

    #[test]
    fn sparse_header_slots_export_placeholders_and_round_trip() {
        let cases = [
            ("", "", "注解"),
            ("", "副标题", ""),
            ("", "副标题", "注解"),
            ("标题", "", "注解"),
            ("标题", "副标题", "注解一\n注解二"),
        ];
        for (title, subtitle, content) in cases {
            let mut doc = Document::new();
            doc.title = title.to_owned();
            doc.subtitle = subtitle.to_owned();
            doc.content = content.to_owned();
            let dsl = doc.export_dsl(true);
            if !title.is_empty() && subtitle.is_empty() && !content.is_empty() {
                assert!(dsl.contains("// 标题\n//\n"), "{dsl}");
            }
            if title.is_empty() && subtitle.is_empty() && !content.is_empty() {
                assert!(dsl.contains("//\n//\n"), "{dsl}");
            }
            if title.is_empty() && !subtitle.is_empty() {
                assert!(dsl.contains("//\n// "), "{dsl}");
            }
            let parsed = Document::from_dsl(&dsl).expect("稀疏文件头应可往返解析");
            assert_eq!(parsed.title, title, "{dsl}");
            assert_eq!(parsed.subtitle, subtitle, "{dsl}");
            assert_eq!(parsed.content, content, "{dsl}");
        }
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
        let src = "// gmk3 0.0.5\n[views]\nactive 0\n[geometry]\na: d_xy_f_f 0 0\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter().any(|d| d.kind == DiagKind::ViewsBeforeGeometry),
            "{err:?}"
        );
    }

    #[test]
    fn duplicate_views_section_rejected() {
        let src = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[views]\nactive 0\nview mode=projective\n[views]\nactive 0\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter()
                .any(|d| d.kind == DiagKind::DuplicateViewsSection),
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
        let src =
            "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[views nope]\nview mode=projective\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter()
                .any(|d| matches!(d.kind, DiagKind::UnknownGeometry(ref n) if n == "nope")),
            "{err:?}"
        );
    }

    #[test]
    fn document_unknown_active_geometry_rejected() {
        let src = "// gmk3 0.0.5\n[document]\nactive=nope\n[geometry]\na: d_xy_f_f 0 0\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter()
                .any(|d| matches!(d.kind, DiagKind::UnknownGeometry(ref n) if n == "nope")),
            "{err:?}"
        );
    }

    #[test]
    fn document_after_geometry_rejected() {
        let src = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[document]\nactive=main\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter()
                .any(|d| d.kind == DiagKind::DocumentAfterGeometry),
            "{err:?}"
        );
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
            err.iter()
                .any(|d| matches!(d.kind, DiagKind::InvalidViewMode(ref m) if m == "unknown")),
            "{err:?}"
        );
    }

    #[test]
    fn unknown_view_fields_are_ignored() {
        let src = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[views]\nactive 0\nview mode=compact center=2,3 unknown_key=abc\n";
        let doc = Document::from_dsl(src).unwrap();
        assert_eq!(doc.active_monkey().stmts().len(), 1);
        assert_eq!(doc.active_views().views.len(), 1);
        assert_eq!(doc.active_views().views[0].kind, ViewKind::Compact);
        assert_eq!(doc.active_views().views[0].center, [2.0, 3.0]);
    }

    #[test]
    fn invalid_active_view_is_diagnosed() {
        let src =
            "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[views]\nactive 3\nview mode=projective\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter()
                .any(|d| matches!(d.kind, DiagKind::InvalidActiveView(ref v) if v == "3")),
            "{err:?}"
        );
    }

    #[test]
    fn history_content_ignores_navigation_but_detects_structure() {
        let a = Document::new();
        let mut b = a.clone();
        b.active_views_mut().views[0].center = [9.0, 8.0];
        b.active_views_mut().views[0].scale = 12.0;
        assert!(a.same_history_content(&b), "纯导航差异不算编辑");

        b.active_views_mut().views[0].name = Some("主视图".to_owned());
        assert!(!a.same_history_content(&b), "视图改名应算编辑");

        let mut c = a.clone();
        c.add_view("main", ViewKind::Projective).expect("新增视图");
        assert!(!a.same_history_content(&c), "视图增删应算编辑");
    }

    #[test]
    fn preserve_navigation_keeps_structure_from_history() {
        let mut restored = Document::new();
        restored.active_views_mut().views[0].name = Some("旧名".to_owned());
        restored.active_views_mut().views[0].center = [1.0, 2.0];

        let mut current = Document::new();
        current.active_views_mut().views[0].name = Some("新名".to_owned());
        current.active_views_mut().views[0].center = [9.0, 8.0];
        current.active_views_mut().views[0].scale = 10.0;

        restored.preserve_navigation_from(&current);
        let view = restored.active_views().active_view().expect("视图");
        assert_eq!(view.name.as_deref(), Some("旧名"));
        assert_eq!(view.center, [9.0, 8.0]);
        assert_eq!(view.scale, 10.0);
    }

    #[test]
    fn document_panels_round_trip_and_default_to_visible() {
        let doc = Document::new();
        assert!(doc.show_action_bar);
        assert!(doc.show_object_list);
        assert!(doc.show_properties);
        let dsl = doc.export_dsl(true);
        assert!(
            !dsl.contains("[document]"),
            "默认不应写出空 [document]：\n{dsl}"
        );

        let mut hidden = Document::new();
        hidden.show_action_bar = false;
        hidden.show_properties = false;
        let dsl = hidden.export_dsl(true);
        assert!(
            dsl.contains("[document]\naction_bar=off\nproperties=off\n"),
            "{dsl}"
        );
        assert!(!dsl.contains("object_list="), "{dsl}");
        let parsed = Document::from_dsl(&dsl).unwrap();
        assert!(!parsed.show_action_bar);
        assert!(parsed.show_object_list);
        assert!(!parsed.show_properties);

        // 与 active 共存，四键顺序稳定。
        let mut multi = Document::from_dsl(
            "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[geometry sheet2]\nb: d_xy_f_f 1 1\n",
        )
        .unwrap();
        multi.set_active_geometry_by_name("sheet2");
        multi.show_object_list = false;
        let dsl = multi.export_dsl(true);
        assert!(
            dsl.contains("[document]\nactive=sheet2\nobject_list=off\n"),
            "{dsl}"
        );
        let parsed = Document::from_dsl(&dsl).unwrap();
        assert_eq!(parsed.active_geometry_name(), "sheet2");
        assert!(parsed.show_action_bar);
        assert!(!parsed.show_object_list);
        assert!(parsed.show_properties);
    }

    #[test]
    fn document_panel_preferences_are_not_historical_content() {
        let initial = Document::new();
        let mut hidden = initial.clone();
        hidden.show_action_bar = false;
        assert!(
            initial.same_history_content(&hidden),
            "切换面板显隐不应产生撤销步骤"
        );

        // 撤销/重做恢复结构时保留当前面板显隐。
        let mut restored = Document::new();
        restored.show_action_bar = true;
        restored.show_properties = false;
        restored.preserve_navigation_from(&hidden);
        assert!(!restored.show_action_bar);
        assert!(restored.show_properties);
    }

    #[test]
    fn active_none_is_diagnosed() {
        let src = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n[views]\nactive none\n";
        let err = Document::from_dsl(src).unwrap_err();
        assert!(
            err.iter()
                .any(|d| matches!(d.kind, DiagKind::InvalidActiveView(ref v) if v == "none")),
            "{err:?}"
        );
    }
}

#[cfg(test)]
mod export_setting_tests {
    use super::*;

    #[test]
    fn view_export_settings_round_trip_and_emit_views_section() {
        let src = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 1 2\n\n[views]\nview mode=projective image=1280x720@2 export_theme=gruvbox-night\n";
        let doc = Document::from_dsl(src).unwrap();
        let export = doc.active_views().views[0].export;
        assert_eq!(
            export.canvas,
            Some(CanvasSpec {
                width_px: 1280,
                height_px: 720,
                pixels_per_point: 2.0,
            })
        );
        assert_eq!(export.theme, Some(ThemeId::GruvboxNight));
        let dsl = doc.export_dsl(true);
        assert!(dsl.contains("image=1280x720@2"), "{dsl}");
        assert!(dsl.contains("export_theme=gruvbox-night"), "{dsl}");
        assert!(
            dsl.contains("[views]"),
            "有导出设置时不能省略视图分区：{dsl}"
        );
        let back = Document::from_dsl(&dsl).unwrap();
        assert_eq!(back.active_views().views[0].export, export);
    }

    #[test]
    fn invalid_view_export_settings_are_diagnosed() {
        for (src, needle) in [
            (
                "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n\n[views]\nview mode=projective image=0x10\n",
                "image=0x10",
            ),
            (
                "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n\n[views]\nview mode=projective export_theme=neon\n",
                "export_theme=neon",
            ),
        ] {
            let diags = Document::from_dsl(src).unwrap_err();
            assert!(matches!(
                &diags[0].kind,
                DiagKind::InvalidExportSetting(v) if v == needle
            ));
        }
    }

    #[test]
    fn export_theme_does_not_change_view_equality_ignored_fields() {
        let mut doc = Document::from_dsl("// gmk3 0.0.5\n[geometry]\na: d_xy_f_f 0 0\n").unwrap();
        let before = doc.clone();
        doc.active_views_mut().views[0].export.theme = Some(ThemeId::AtomNight);
        assert!(!doc.same_history_content(&before));
    }
}
