// src/monkey/gmk.rs
//! `.gmk` 文本 ⇄ Monkey 程序：解析与序列化。
//!
//! # 行语法
//!
//! ```text
//! <名字>... : <方法名> <实参>... [# <属性>...] [// 行注释]
//! ```
//!
//! - 输出名字与方法名之间以 `:` 分隔（`:` 左右空格不敏感），单输出也**必须**写 `:`；
//! - 多输出方法可写多个名字，如 `d1 d2 : d_d_ins_c_l c l`；
//! - 文件首行 `// gmk3 <版本>` 为版本头（本身是注释，导入容忍缺失）；
//! - `#` 引导绘图属性（token 序列，顺序任意），`//` 到行尾为行注释；
//! - 整行 `#` 起头的行视为注释，空行跳过；
//! - 实参：实数（`-1.5`、`2e-3`）| 名字引用 | 内置常量（`XA! YA! INF! I! J!`）| 时间（`T!`）；
//! - 实参只能引用先前语句：禁止前向引用 → 程序天然无环。

use std::collections::HashMap;

use crate::monkey::method::{ParamKind, method_by_name};
use crate::monkey::theme::{StyleSpec, is_reserved_token};
use crate::monkey::{
    Arg, CONSTANTS, GeoKind, Monkey, NoteSlot, ObjectId, TIME_SYMBOL, clean_note_text,
};

/// `.gmk` 版本（文件首行 `// gmk3 0.0.5`）。
pub const GMK_NAME: &str = "gmk3";
pub const GMK_VERSION: &str = "0.0.5";

/// 分区头错误（语言无关，UI 自行翻译）。
#[derive(Clone, Debug, PartialEq)]
pub enum HeaderError {
    /// 缺少 `]`。
    Unclosed,
    /// `[geometry ...]` 参数过多。
    GeometryArguments,
    /// `[views ...]` 参数过多。
    ViewsArguments,
    /// `[document ...]` 不接受参数。
    DocumentArguments,
    /// 未知分区头。
    Unknown(String),
}

/// 结构化诊断：只保存"哪种错误 + 相关数据"，到显示时再按语言渲染。
///
/// 文案见 [`crate::i18n::diagnostic`]。这样切换界面语言时，
/// 已经产生的诊断也能立即用新语言重绘。
#[derive(Clone, Debug, PartialEq)]
pub enum DiagKind {
    /// 缺少 `:` 与方法名。
    MissingColon,
    /// 未知方法名。
    UnknownMethod(String),
    /// 输出名字个数与方法产出的对象个数不符。
    OutputNameCount {
        method: String,
        outs: usize,
        got: usize,
    },
    /// 非法标识符。
    IllegalName(String),
    /// 与保留字冲突。
    ReservedName(String),
    /// 与已有名字重复。
    DuplicateDef(String),
    /// 同一行输出名字内部重复。
    DuplicateName(String),
    /// 实参个数不符。
    ArgCount {
        method: String,
        need: usize,
        got: usize,
    },
    /// 需要实数字面量。
    NeedReal(String),
    /// 实参类型不符。
    TypeMismatch {
        method: String,
        need: GeoKind,
        arg: String,
        got: GeoKind,
    },
    /// 未知名字（未定义或前向引用）。
    UnknownName(String),
    /// 块注释没有闭合。
    UnterminatedBlockComment,
    /// 分区头格式错误。
    MalformedSectionHeader(HeaderError),
    /// `[document]` 出现在某个 `[geometry ...]` 之后。
    DocumentAfterGeometry,
    /// 重复的 `[document]`。
    DuplicateDocument,
    /// 重复的 `[views ...]`。
    DuplicateViewsSection,
    /// `[views ...]` 出现在任何几何分区之前。
    ViewsBeforeGeometry,
    /// 第一个分区头之前出现代码。
    CodeOutsideGeometry,
    /// 文件缺少 `[geometry]`。
    MissingGeometrySection,
    /// 非法几何名。
    IllegalGeometryName(String),
    /// 几何名重复。
    DuplicateGeometry(String),
    /// 视图分区引用了不存在的几何图表。
    UnknownGeometry(String),
    /// 视图的 `mode=` 无效。
    InvalidViewMode(String),
    /// `active` 视图下标无效。
    InvalidActiveView(String),
    /// 视图的导出设置无效（尺寸 / 主题等）。
    InvalidExportSetting(String),
}

/// 带位置的解析诊断。
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    /// 1 基行号。
    pub line: usize,
    /// 1 基列号（token 起始，按字符计）。
    pub col: usize,
    /// 结构化错误内容。
    pub kind: DiagKind,
}

/// 一个 `[geometry ...]` 分区的等长 mask 文本。
pub struct GeometrySectionText {
    /// 解析后的几何名；`[geometry]` 为 `main`。
    pub name: String,
    /// 分区头所在行 / 列（1 基）。
    pub name_line: usize,
    pub name_col: usize,
    /// 与原文件逐行对齐的几何文本（其他分区置空）。
    pub text: String,
    /// 该几何图表 `[views ...]` 分区内的行（1 基行号 + 原始行）。
    pub views_lines: Vec<(usize, String)>,
}

/// 按 `[document]` / `[geometry 名字]` / `[views 名字]` 拆分源码。
///
/// 每个几何分区的 `text` 与原文件逐行对齐，其他分区 / preamble 置空；
/// 这样 `Monkey::from_dsl` 可以独立解析且诊断行号不变。视图分区按名字
/// 归属到几何图表，因此每个几何图表携带自己的 `views_lines`。
pub struct SectionSplit {
    /// 版本行之后、第一个分区头之前的第一个注释（单行化）。
    pub title: String,
    /// 第二个注释（单行化）。
    pub subtitle: String,
    /// 第三个及之后的注释合并成一整段。
    pub content: String,
    /// `[document]` 分区内的行（1 基行号 + 原始行）。
    pub document_lines: Vec<(usize, String)>,
    pub geometries: Vec<GeometrySectionText>,
    pub has_geometry_section: bool,
    pub has_document_section: bool,
    pub diags: Vec<Diagnostic>,
}

enum Header {
    Document { col: usize },
    Geometry { name: Option<String>, col: usize },
    Views { name: Option<String>, col: usize },
    Invalid { col: usize, error: HeaderError },
}

/// 去掉行注释 / 块注释后的代码（保留列宽由调用方自行处理）。
fn code_outside_comments(line: &str, in_block: &mut bool) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut out = String::new();
    while i < chars.len() {
        if *in_block {
            if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                *in_block = false;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if chars[i] == '/' && chars.get(i + 1) == Some(&'/') {
            break;
        }
        if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
            *in_block = true;
            i += 2;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn header_col(line: &str) -> usize {
    line.chars()
        .position(|c| c == '[')
        .map(|p| p + 1)
        .unwrap_or(1)
}

fn parse_header(code: &str, col: usize) -> Option<Header> {
    let trimmed = code.trim();
    if !trimmed.starts_with('[') {
        return None;
    }
    if !trimmed.ends_with(']') {
        return Some(Header::Invalid {
            col,
            error: HeaderError::Unclosed,
        });
    }
    let inner = trimmed[1..trimmed.len() - 1].trim();
    let mut parts = inner.split_whitespace();
    let head = parts.next().unwrap_or("");
    let rest: Vec<&str> = parts.collect();
    match (head, rest.as_slice()) {
        ("document", []) => Some(Header::Document { col }),
        ("document", _) => Some(Header::Invalid {
            col,
            error: HeaderError::DocumentArguments,
        }),
        ("geometry", []) => Some(Header::Geometry { name: None, col }),
        ("geometry", [name]) => Some(Header::Geometry {
            name: Some((*name).to_owned()),
            col,
        }),
        ("views", []) => Some(Header::Views { name: None, col }),
        ("views", [name]) => Some(Header::Views {
            name: Some((*name).to_owned()),
            col,
        }),
        ("geometry", _) => Some(Header::Invalid {
            col,
            error: HeaderError::GeometryArguments,
        }),
        ("views", _) => Some(Header::Invalid {
            col,
            error: HeaderError::ViewsArguments,
        }),
        _ => Some(Header::Invalid {
            col,
            error: HeaderError::Unknown(format!("[{inner}]")),
        }),
    }
}

/// 标题 / 副标题单行化：换行和连续空白折叠成一个空格。
pub(crate) fn single_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 解析版本行之后、第一个分区头之前的注释。
fn parse_preamble(
    lines: &[&str],
    end: usize,
    diags: &mut Vec<Diagnostic>,
) -> (String, String, String) {
    if end == 0 {
        return (String::new(), String::new(), String::new());
    }
    let mut masked = String::new();
    for (i, line) in lines.iter().enumerate() {
        if i < end {
            masked.push_str(line);
        }
        masked.push('\n');
    }
    let scanned = scan_source(&masked);
    diags.extend(scanned.diags);
    for i in 0..end {
        if !scanned.lines[i].trim().is_empty() {
            let col = scanned.lines[i]
                .chars()
                .position(|c| !c.is_whitespace())
                .map(|p| p + 1)
                .unwrap_or(1);
            diags.push(diag(i + 1, col, DiagKind::CodeOutsideGeometry));
        }
    }
    let mut comments: Vec<RawComment> = scanned
        .comments
        .into_iter()
        .filter(|c| c.start_line <= end)
        .collect();
    if comments
        .first()
        .is_some_and(|c| c.start_line == 1 && is_version_header(&c.text))
    {
        comments.remove(0);
    }
    let title = comments
        .first()
        .map(|c| single_line(&c.text))
        .unwrap_or_default();
    let subtitle = comments
        .get(1)
        .map(|c| single_line(&c.text))
        .unwrap_or_default();
    let content = comments
        .iter()
        .skip(2)
        .map(|c| c.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    (title, subtitle, content)
}

pub fn split_sections(text: &str) -> SectionSplit {
    let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let n = lines.len();
    let mut diags: Vec<Diagnostic> = Vec::new();
    let mut in_block = false;

    // 所有分区头按文档顺序（line 为 0 基）。
    enum Sec {
        Doc,
        Geo { name: String, col: usize },
        View { name: String },
    }
    let mut secs: Vec<(usize, Sec)> = Vec::new();
    let mut document_seen = false;
    let mut geometry_seen = false;
    let mut geometry_names: Vec<String> = Vec::new();
    let mut views_names: Vec<String> = Vec::new();

    for (i, line) in lines.iter().enumerate() {
        let code = code_outside_comments(line, &mut in_block);
        let col = header_col(line);
        let Some(header) = parse_header(&code, col) else {
            continue;
        };
        match header {
            Header::Invalid { col, error } => {
                diags.push(diag(i + 1, col, DiagKind::MalformedSectionHeader(error)));
            }
            Header::Document { col } => {
                if document_seen {
                    diags.push(diag(i + 1, col, DiagKind::DuplicateDocument));
                } else if geometry_seen {
                    diags.push(diag(i + 1, col, DiagKind::DocumentAfterGeometry));
                } else {
                    document_seen = true;
                    secs.push((i, Sec::Doc));
                }
            }
            Header::Geometry { name, col } => {
                let name = name.unwrap_or_else(|| "main".to_owned());
                if !valid_ident(&name) {
                    diags.push(diag(
                        i + 1,
                        col,
                        DiagKind::IllegalGeometryName(name.clone()),
                    ));
                }
                if geometry_names.contains(&name) {
                    diags.push(diag(i + 1, col, DiagKind::DuplicateGeometry(name.clone())));
                } else {
                    geometry_names.push(name.clone());
                }
                geometry_seen = true;
                secs.push((i, Sec::Geo { name, col }));
            }
            Header::Views { name, col } => {
                let name = name.unwrap_or_else(|| "main".to_owned());
                if !valid_ident(&name) {
                    diags.push(diag(
                        i + 1,
                        col,
                        DiagKind::IllegalGeometryName(name.clone()),
                    ));
                }
                if !geometry_names.contains(&name) {
                    if geometry_names.is_empty() {
                        diags.push(diag(i + 1, col, DiagKind::ViewsBeforeGeometry));
                    } else {
                        diags.push(diag(i + 1, col, DiagKind::UnknownGeometry(name.clone())));
                    }
                } else if views_names.contains(&name) {
                    diags.push(diag(i + 1, col, DiagKind::DuplicateViewsSection));
                } else {
                    views_names.push(name.clone());
                }
                secs.push((i, Sec::View { name }));
            }
        }
    }

    let has_geometry_section = !geometry_names.is_empty();
    let has_document_section = document_seen;

    // 视图分区按名字关联到几何图表（而非按位置），几何语句与视图行各自
    // 取自「分区头之后、下一个分区头之前」的区间。
    let mut geometries = Vec::new();
    for (header_line, name, col) in secs.iter().filter_map(|(li, s)| match s {
        Sec::Geo { name, col } => Some((*li, name.clone(), *col)),
        _ => None,
    }) {
        let views_header_line = secs.iter().find_map(|(li, s)| match s {
            Sec::View { name: vname, .. } if *vname == name => Some(*li),
            _ => None,
        });
        let stmt_end = secs
            .iter()
            .map(|(li, _)| *li)
            .filter(|li| *li > header_line)
            .min()
            .unwrap_or(n);
        let mut mask: Vec<&str> = vec![""; n];
        for i in (header_line + 1)..stmt_end {
            mask[i] = lines[i];
        }
        let views_lines = match views_header_line {
            Some(vh) => {
                let vend = secs
                    .iter()
                    .map(|(li, _)| *li)
                    .filter(|li| *li > vh)
                    .min()
                    .unwrap_or(n);
                (vh + 1..vend)
                    .map(|i| (i + 1, lines[i].to_owned()))
                    .collect()
            }
            None => Vec::new(),
        };
        geometries.push(GeometrySectionText {
            name,
            name_line: header_line + 1,
            name_col: col,
            text: mask.join("\n"),
            views_lines,
        });
    }

    let document_lines: Vec<(usize, String)> = secs
        .iter()
        .find_map(|(li, s)| match s {
            Sec::Doc => {
                let dend = secs
                    .iter()
                    .map(|(l, _)| *l)
                    .filter(|l| *l > *li)
                    .min()
                    .unwrap_or(n);
                Some(
                    (*li + 1..dend)
                        .map(|i| (i + 1, lines[i].to_owned()))
                        .collect(),
                )
            }
            _ => None,
        })
        .unwrap_or_default();

    let (title, subtitle, content) = if has_geometry_section {
        let end = secs.first().map(|(li, _)| *li).unwrap_or(n);
        parse_preamble(&lines, end, &mut diags)
    } else {
        (String::new(), String::new(), String::new())
    };

    SectionSplit {
        title,
        subtitle,
        content,
        document_lines,
        geometries,
        has_geometry_section,
        has_document_section,
        diags,
    }
}

/// 解析失败时返回全部诊断（不遇错即停，一次给出所有问题，便于 AI 生成文件修复）。
pub fn parse(text: &str) -> Result<Monkey, Vec<Diagnostic>> {
    let split = split_sections(text);
    let geometry_text = split
        .geometries
        .first()
        .map(|g| g.text.as_str())
        .unwrap_or(text);
    let (program, mut parse_diags) = parse_geometry(geometry_text);
    let mut diags = split.diags;
    diags.append(&mut parse_diags);
    if diags.is_empty() {
        Ok(program)
    } else {
        Err(diags)
    }
}

/// 解析期的对象符号：有效对象或失败定义的错误占位。
///
/// `Poisoned(Some(kind))` 的方法签名已知，后续类型检查仍可判断真实类型错误；
/// `Poisoned(None)` 的方法名未知，无法推断类型，只阻断名字引用的连锁报错。
/// 占位只存在于解析期，绝不写入 `Monkey`。
#[derive(Clone, Copy, Debug)]
enum ParseSymbol {
    Bound { id: ObjectId, kind: GeoKind },
    Poisoned { kind: Option<GeoKind> },
}

/// 解析期符号表（含内置常量 + 已解析输出 + 错误占位）。
struct ParseSymbols {
    entries: HashMap<String, ParseSymbol>,
}

impl ParseSymbols {
    fn new() -> Self {
        let mut entries = HashMap::with_capacity(32);
        for (i, (name, obj)) in CONSTANTS.iter().enumerate() {
            entries.insert(
                (*name).to_owned(),
                ParseSymbol::Bound {
                    id: ObjectId(i as u64),
                    kind: obj.kind(),
                },
            );
        }
        Self { entries }
    }

    fn get(&self, name: &str) -> Option<ParseSymbol> {
        self.entries.get(name).copied()
    }

    fn contains(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    fn bind(&mut self, name: String, id: ObjectId, kind: GeoKind) {
        self.entries.insert(name, ParseSymbol::Bound { id, kind });
    }

    /// 为失败定义的输出登记错误占位；非法 / 保留 / 已占用名字不覆盖。
    fn poison_outputs(&mut self, outputs: &[Tok], kinds: &[Option<GeoKind>]) {
        for (i, tok) in outputs.iter().enumerate() {
            if !valid_ident(&tok.text)
                || is_reserved_name(&tok.text)
                || self.entries.contains_key(&tok.text)
            {
                continue;
            }
            let kind = kinds.get(i).copied().flatten();
            self.entries
                .insert(tok.text.clone(), ParseSymbol::Poisoned { kind });
        }
    }
}

/// 解析单个几何分区的文本（不含分区头）。
fn parse_geometry(geometry_text: &str) -> (Monkey, Vec<Diagnostic>) {
    let mut program = Monkey::new();
    let mut symbols = ParseSymbols::new();
    let mut diags: Vec<Diagnostic> = Vec::new();
    let scanned = scan_source(geometry_text);
    diags.extend(scanned.diags);

    // 源行 → 构造组下标（用于把行末注释挂回对应语句组）。
    let mut line_to_group: Vec<Option<usize>> = vec![None; scanned.lines.len()];
    // 构造组：(源起始行, 组首 ID)，按文档顺序。
    let mut groups: Vec<(usize, ObjectId)> = Vec::new();

    for (idx, raw) in scanned.lines.iter().enumerate() {
        let line_no = idx + 1;
        let raw = raw.as_str();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }

        let (outputs, rest, attrs) = tokenize_line(raw);
        // 整行注释（`#` 或 `//` 起头、或纯属性行）：跳过
        if outputs.is_empty() {
            continue;
        }
        if rest.is_empty() {
            diags.push(diag(line_no, 1, DiagKind::MissingColon));
            continue;
        }

        // 1. 方法名
        let method_tok = &rest[0];
        let Some(mid) = method_by_name(&method_tok.text) else {
            diags.push(diag(
                line_no,
                method_tok.col,
                DiagKind::UnknownMethod(method_tok.text.clone()),
            ));
            // 方法未知时输出类型也未知，但仍登记名字占位，阻断后续引用连锁。
            symbols.poison_outputs(&outputs, &[]);
            continue;
        };
        let def = mid.def();

        // 2. 输出个数校验
        if outputs.len() != def.outs.len() {
            diags.push(diag(
                line_no,
                outputs[0].col,
                DiagKind::OutputNameCount {
                    method: def.name.to_owned(),
                    outs: def.outs.len(),
                    got: outputs.len(),
                },
            ));
            let kinds: Vec<Option<GeoKind>> = (0..outputs.len())
                .map(|i| def.outs.get(i).copied())
                .collect();
            symbols.poison_outputs(&outputs, &kinds);
            continue;
        }

        // 3. 名字校验（合法 / 保留字 / 与已有或组内重名）
        let mut ok = true;
        for name_tok in &outputs {
            if !valid_ident(&name_tok.text) {
                diags.push(diag(
                    line_no,
                    name_tok.col,
                    DiagKind::IllegalName(name_tok.text.clone()),
                ));
                ok = false;
            } else if is_reserved_name(&name_tok.text) {
                diags.push(diag(
                    line_no,
                    name_tok.col,
                    DiagKind::ReservedName(name_tok.text.clone()),
                ));
                ok = false;
            } else if symbols.contains(&name_tok.text) {
                diags.push(diag(
                    line_no,
                    name_tok.col,
                    DiagKind::DuplicateDef(name_tok.text.clone()),
                ));
                ok = false;
            }
        }
        for i in 0..outputs.len() {
            for j in (i + 1)..outputs.len() {
                if outputs[i].text == outputs[j].text {
                    diags.push(diag(
                        line_no,
                        outputs[j].col,
                        DiagKind::DuplicateName(outputs[j].text.clone()),
                    ));
                    ok = false;
                }
            }
        }

        // 4. 实参个数
        let arg_toks = &rest[1..];
        if arg_toks.len() != def.ins.len() {
            diags.push(diag(
                line_no,
                method_tok.col,
                DiagKind::ArgCount {
                    method: def.name.to_owned(),
                    need: def.ins.len(),
                    got: arg_toks.len(),
                },
            ));
            let kinds: Vec<Option<GeoKind>> = def.outs.iter().copied().map(Some).collect();
            symbols.poison_outputs(&outputs, &kinds);
            continue;
        }

        // 5. 实参解析与类型校验
        let mut args: Vec<Arg> = Vec::with_capacity(def.ins.len());
        let mut tainted = false;
        for (slot, tok) in arg_toks.iter().enumerate() {
            match def.ins[slot] {
                ParamKind::Float => {
                    if tok.text == TIME_SYMBOL {
                        args.push(Arg::Time);
                    } else if let Ok(x) = tok.text.parse::<f64>() {
                        if x.is_finite() {
                            args.push(Arg::Lit(x));
                        } else {
                            diags.push(diag(
                                line_no,
                                tok.col,
                                DiagKind::NeedReal(tok.text.clone()),
                            ));
                            ok = false;
                        }
                    } else {
                        match symbols.get(&tok.text) {
                            Some(ParseSymbol::Bound {
                                id,
                                kind: GeoKind::Float,
                            }) => args.push(Arg::Id(id)),
                            Some(ParseSymbol::Bound { kind: got, .. }) => {
                                diags.push(diag(
                                    line_no,
                                    tok.col,
                                    DiagKind::TypeMismatch {
                                        method: def.name.to_owned(),
                                        need: GeoKind::Float,
                                        arg: tok.text.clone(),
                                        got,
                                    },
                                ));
                                ok = false;
                            }
                            Some(ParseSymbol::Poisoned {
                                kind: Some(GeoKind::Float),
                            }) => tainted = true,
                            Some(ParseSymbol::Poisoned { kind: Some(got) }) => {
                                tainted = true;
                                diags.push(diag(
                                    line_no,
                                    tok.col,
                                    DiagKind::TypeMismatch {
                                        method: def.name.to_owned(),
                                        need: GeoKind::Float,
                                        arg: tok.text.clone(),
                                        got,
                                    },
                                ));
                            }
                            Some(ParseSymbol::Poisoned { kind: None }) => tainted = true,
                            None => {
                                diags.push(diag(
                                    line_no,
                                    tok.col,
                                    DiagKind::NeedReal(tok.text.clone()),
                                ));
                                ok = false;
                            }
                        }
                    }
                }
                ParamKind::Ref(kind) => match symbols.get(&tok.text) {
                    Some(ParseSymbol::Bound { id, kind: got }) => {
                        if got == kind {
                            args.push(Arg::Id(id));
                        } else {
                            diags.push(diag(
                                line_no,
                                tok.col,
                                DiagKind::TypeMismatch {
                                    method: def.name.to_owned(),
                                    need: kind,
                                    arg: tok.text.clone(),
                                    got,
                                },
                            ));
                            ok = false;
                        }
                    }
                    Some(ParseSymbol::Poisoned { kind: Some(got) }) => {
                        tainted = true;
                        // 已知类型的占位仍可发现真实的独立类型错误。
                        if got != kind {
                            diags.push(diag(
                                line_no,
                                tok.col,
                                DiagKind::TypeMismatch {
                                    method: def.name.to_owned(),
                                    need: kind,
                                    arg: tok.text.clone(),
                                    got,
                                },
                            ));
                        }
                    }
                    Some(ParseSymbol::Poisoned { kind: None }) => {
                        tainted = true;
                    }
                    None if tok.text == TIME_SYMBOL => {
                        diags.push(diag(
                            line_no,
                            tok.col,
                            DiagKind::TypeMismatch {
                                method: def.name.to_owned(),
                                need: kind,
                                arg: tok.text.clone(),
                                got: GeoKind::Float,
                            },
                        ));
                        ok = false;
                    }
                    None => {
                        diags.push(diag(
                            line_no,
                            tok.col,
                            DiagKind::UnknownName(tok.text.clone()),
                        ));
                        ok = false;
                    }
                },
            }
        }
        if !ok || tainted {
            let kinds: Vec<Option<GeoKind>> = def.outs.iter().copied().map(Some).collect();
            symbols.poison_outputs(&outputs, &kinds);
            continue;
        }

        // 6. 属性：默认值 + token 覆盖（组内共享同一样式）
        let mut style = StyleSpec::default_for(def.outs[0]);
        for tok in &attrs {
            style.apply_token(tok);
        }

        // 7. 入表：每个输出名字一条语句
        let mut head = None;
        for (oi, name_tok) in outputs.iter().enumerate() {
            let id = program
                .push_output(name_tok.text.clone(), mid, args.clone(), style, oi as u16)
                .expect("解析器已校验名字唯一");
            symbols.bind(name_tok.text.clone(), id, def.outs[oi]);
            head.get_or_insert(id);
        }
        if let Some(head) = head {
            line_to_group[idx] = Some(groups.len());
            groups.push((line_no, head));
        }
    }

    attach_comments(&mut program, &scanned.comments, &groups, &line_to_group);

    (program, diags)
}

/// 源文本中的一条原始注释。
struct RawComment {
    text: String,
    start_line: usize,
    end_line: usize,
    /// 注释是否从一条已有代码的行末开始。
    trailing: bool,
}

/// 注释剥离后的源码 + 原始注释。
struct ScannedSource {
    /// 与源文件行一一对应；注释字符替换为空格，保留列位置。
    lines: Vec<String>,
    comments: Vec<RawComment>,
    diags: Vec<Diagnostic>,
}

/// 剥离 `//`、`/* ... */` 与整行 `#` 注释，同时记录注释位置和归属信息。
///
/// 这是解析器唯一的注释词法入口：后续仍按“每行一条语句”的旧逻辑工作，
/// 因此行号、列号与既有诊断保持稳定。
fn scan_source(text: &str) -> ScannedSource {
    let raw_lines: Vec<&str> = text.split('\n').collect();
    let mut lines: Vec<String> = raw_lines
        .iter()
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect();
    let mut comments: Vec<RawComment> = Vec::new();
    let mut diags: Vec<Diagnostic> = Vec::new();

    let mut in_block = false;
    let mut block_trailing = false;
    let mut block_start = (1usize, 1usize);
    let mut block_text = String::new();

    for (li, raw_line) in raw_lines.iter().enumerate() {
        let chars: Vec<char> = raw_line.trim_end_matches('\r').chars().collect();
        let mut code = chars.clone();
        let mut line_has_code = false;
        let mut ci = 0;

        while ci < chars.len() {
            if in_block {
                if chars[ci] == '*' && chars.get(ci + 1) == Some(&'/') {
                    code[ci] = ' ';
                    code[ci + 1] = ' ';
                    ci += 2;
                    in_block = false;
                    push_comment(
                        &mut comments,
                        &block_text,
                        block_start.0,
                        li + 1,
                        block_trailing,
                    );
                    block_text.clear();
                } else {
                    block_text.push(chars[ci]);
                    code[ci] = ' ';
                    ci += 1;
                }
                continue;
            }

            let ch = chars[ci];
            if ch.is_whitespace() {
                ci += 1;
                continue;
            }
            if ch == '/' && chars.get(ci + 1) == Some(&'/') {
                let comment: String = chars[ci + 2..].iter().collect();
                push_comment(&mut comments, &comment, li + 1, li + 1, line_has_code);
                code[ci..].fill(' ');
                break;
            }
            if ch == '/' && chars.get(ci + 1) == Some(&'*') {
                block_trailing = line_has_code;
                block_start = (li + 1, ci + 1);
                block_text.clear();
                code[ci] = ' ';
                code[ci + 1] = ' ';
                ci += 2;
                in_block = true;
                continue;
            }
            // 整行 `#` 注释（旧格式）：仅当本行此前没有代码时成立。
            if ch == '#' && !line_has_code {
                let comment: String = chars[ci + 1..].iter().collect();
                push_comment(&mut comments, &comment, li + 1, li + 1, false);
                code[ci..].fill(' ');
                break;
            }
            line_has_code = true;
            ci += 1;
        }

        if in_block {
            block_text.push('\n');
        }
        lines[li] = code.into_iter().collect();
    }

    if in_block {
        diags.push(diag(
            block_start.0,
            block_start.1,
            DiagKind::UnterminatedBlockComment,
        ));
    }

    ScannedSource {
        lines,
        comments,
        diags,
    }
}

fn push_comment(
    comments: &mut Vec<RawComment>,
    text: &str,
    start_line: usize,
    end_line: usize,
    trailing: bool,
) {
    // 保留空独立注释：文件头导出会用空 `//` 作为槽位占位，
    // 解析 preamble 时需要据此恢复 title/subtitle/content 的位置。
    comments.push(RawComment {
        text: clean_note_text(text).unwrap_or_default().to_string(),
        start_line,
        end_line,
        trailing,
    });
}

/// 把原始注释挂到语句组：行末 → inline，独立 → 下一条语句的 above。
fn attach_comments(
    program: &mut Monkey,
    comments: &[RawComment],
    groups: &[(usize, ObjectId)],
    line_to_group: &[Option<usize>],
) {
    let mut above: Vec<Option<String>> = vec![None; groups.len()];
    let mut inline: Vec<Option<String>> = vec![None; groups.len()];
    let mut tail: Option<String> = None;
    let mut group_i = 0;

    for comment in comments {
        // 空注释不参与语句注释 / 文末注释合并。
        if comment.text.is_empty() {
            continue;
        }
        // 首行 `// gmk3 <版本>` 是文件头，不属于任何构造。
        if comment.start_line == 1 && is_version_header(&comment.text) {
            continue;
        }
        if comment.trailing {
            if let Some(gi) = line_to_group
                .get(comment.start_line.saturating_sub(1))
                .copied()
                .flatten()
            {
                append_note(&mut inline[gi], &comment.text);
            }
            continue;
        }

        // 独立注释归下一条语句组；同一组前的连续注释合并为一段。
        while group_i < groups.len() && groups[group_i].0 < comment.end_line {
            group_i += 1;
        }
        if group_i < groups.len() {
            append_note(&mut above[group_i], &comment.text);
        } else {
            append_note(&mut tail, &comment.text);
        }
    }

    for (gi, (_, head)) in groups.iter().enumerate() {
        if let Some(text) = above[gi].take() {
            program.set_note(*head, NoteSlot::Above, &text);
        }
        if let Some(text) = inline[gi].take() {
            program.set_note(*head, NoteSlot::Inline, &text);
        }
    }
    if let Some(text) = tail {
        program.set_tail_note(&text);
    }
}

fn append_note(dst: &mut Option<String>, text: &str) {
    match dst {
        Some(s) => {
            s.push('\n');
            s.push_str(text);
        }
        None => *dst = Some(text.to_owned()),
    }
}

/// 首行版本头：`gmk3 <单个非空 token>`。
fn is_version_header(text: &str) -> bool {
    text.strip_prefix("gmk3 ")
        .is_some_and(|v| !v.is_empty() && v.split_whitespace().count() == 1)
}

/// 序列化为 `.gmk` 文本（含版本头；多输出方法合成一行 `n1 n2 : ...`）。
pub fn emit(program: &Monkey) -> String {
    let mut out = String::with_capacity(program.stmts().len() * 24 + 32);
    out.push_str("// ");
    out.push_str(GMK_NAME);
    out.push(' ');
    out.push_str(GMK_VERSION);
    out.push('\n');
    out.push_str(&emit_body(program));
    out
}

/// 只序列化几何正文（不含版本头）。
pub fn emit_body(program: &Monkey) -> String {
    let mut out = String::with_capacity(program.stmts().len() * 24 + 16);
    let stmts = program.stmts();
    let mut i = 0;
    while i < stmts.len() {
        let stmt = &stmts[i];
        let k = stmt.method.def().outs.len();
        let notes = stmt.notes.as_deref();

        // 上游独立注释。
        if let Some(above) = notes.and_then(|n| n.above.as_deref()) {
            write_standalone_note(&mut out, above);
        }

        // 多输出：尝试组合成一个 `n1 n2 : ...` 行
        let mut names = vec![stmt.name.clone()];
        let mut grouped = k > 1 && stmt.out_index == 0;
        if grouped {
            for off in 1..k {
                if i + off < stmts.len()
                    && stmts[i + off].method == stmt.method
                    && stmts[i + off].args == stmt.args
                    && stmts[i + off].out_index == off as u16
                {
                    names.push(stmts[i + off].name.clone());
                } else {
                    grouped = false;
                    break;
                }
            }
        }

        out.push_str(&names.join(" "));
        out.push_str(" : ");
        out.push_str(stmt.method.def().name);
        for arg in &stmt.args {
            out.push(' ');
            match arg {
                Arg::Lit(x) => out.push_str(&fmt_f64(*x)),
                Arg::Id(id) => out.push_str(program.name_of(*id)),
                Arg::Time => out.push_str(TIME_SYMBOL),
            }
        }
        let kind = stmt.method.def().outs[stmt.out_index as usize];
        let attrs = format_attrs(&stmt.style, kind);
        if !attrs.is_empty() {
            out.push_str(" # ");
            out.push_str(&attrs);
        }
        // 行末注释与语句同行；多行用块注释，单行用行注释。
        if let Some(inline) = notes.and_then(|n| n.inline.as_deref()) {
            write_inline_note(&mut out, inline);
        } else {
            out.push('\n');
        }

        i += if grouped { k } else { 1 };
    }

    // 文档末尾注释。
    if let Some(tail) = program.tail_note() {
        write_standalone_note(&mut out, tail);
    }
    out
}

/// 写一段独立注释（构造行上方或文档末尾）。
pub(crate) fn write_standalone_note(out: &mut String, text: &str) {
    if text.contains('\n') {
        out.push_str("/* ");
        push_block_body(out, text);
        out.push_str(" */\n");
    } else {
        out.push_str("// ");
        out.push_str(text);
        out.push('\n');
    }
}

/// 把行末注释追加到当前语句行；函数负责换行。
fn write_inline_note(out: &mut String, text: &str) {
    if text.contains('\n') {
        out.push_str(" /* ");
        push_block_body(out, text);
        out.push_str(" */\n");
    } else {
        out.push_str(" // ");
        out.push_str(text);
        out.push('\n');
    }
}

/// 块注释正文：避免注释文本提前闭合当前块。
fn push_block_body(out: &mut String, text: &str) {
    for (i, part) in text.split("*/").enumerate() {
        if i > 0 {
            out.push_str("* /");
        }
        out.push_str(part);
    }
}

// ---------------------------------------------------------------------------
// 内部工具
// ---------------------------------------------------------------------------

/// 行内 token：文本 + 1 基起始列。
struct Tok {
    text: String,
    col: usize,
}

enum Stage {
    /// `:` 之前：输出名字
    Out,
    /// `:` 之后：方法名 + 实参
    Rest,
    /// `#` 之后：属性
    Attrs,
}

/// 把一行切成（输出名字，方法名+实参，属性）。
/// `:` 是输出与方法名的分隔符（左右空格不敏感）；`//` 起即行注释；`#` 起即属性区。
fn tokenize_line(line: &str) -> (Vec<Tok>, Vec<Tok>, Vec<String>) {
    let chars: Vec<char> = line.chars().collect();
    let mut outputs: Vec<Tok> = Vec::new();
    let mut rest: Vec<Tok> = Vec::new();
    let mut attrs: Vec<String> = Vec::new();
    let mut stage = Stage::Out;
    let mut i = 0;

    while i < chars.len() {
        if chars[i].is_whitespace() {
            i += 1;
            continue;
        }
        // 行注释
        if chars[i] == '/' && chars.get(i + 1) == Some(&'/') {
            break;
        }
        // 属性区
        if chars[i] == '#' {
            stage = Stage::Attrs;
            i += 1;
            continue;
        }
        // 输出/方法分隔符
        if chars[i] == ':' {
            stage = Stage::Rest;
            i += 1;
            continue;
        }
        let col = i + 1;
        let mut tok = String::new();
        while i < chars.len() && !chars[i].is_whitespace() {
            if chars[i] == '#' || chars[i] == ':' {
                break;
            }
            if chars[i] == '/' && chars.get(i + 1) == Some(&'/') {
                break;
            }
            tok.push(chars[i]);
            i += 1;
        }
        match stage {
            Stage::Out => outputs.push(Tok { text: tok, col }),
            Stage::Rest => rest.push(Tok { text: tok, col }),
            Stage::Attrs => attrs.push(tok),
        }
    }
    (outputs, rest, attrs)
}

fn diag(line: usize, col: usize, kind: DiagKind) -> Diagnostic {
    Diagnostic { line, col, kind }
}

/// Unicode 标识符：字母 / 下划线开头，其后字母数字下划线（中文等非 ASCII 字母可用）。
/// `Monkey::rename` 等变更接口同样使用该校验。
pub(crate) fn valid_ident(s: &str) -> bool {
    let mut cs = s.chars();
    match cs.next() {
        Some(c) if c.is_alphabetic() || c == '_' => {}
        _ => return false,
    }
    cs.all(|c| c.is_alphanumeric() || c == '_')
}

/// 名字是否与内置常量 / 方法名 / 属性关键字冲突。
pub(crate) fn is_reserved_name(name: &str) -> bool {
    CONSTANTS.iter().any(|(n, _)| *n == name)
        || method_by_name(name).is_some()
        || is_reserved_token(name)
}

/// 最短可往返的 f64 文本（Rust `Display` 即最短往返表示）。
fn fmt_f64(x: f64) -> String {
    format!("{x}")
}

/// 规范属性序列（只输出与默认值不同的项）：
/// 颜色 → 形状 → 粗细 → 可见性 → 标签可见性 → 拖动。
fn format_attrs(style: &StyleSpec, kind: GeoKind) -> String {
    let default = StyleSpec::default_for(kind);
    let mut parts: Vec<String> = Vec::with_capacity(6);

    if style.color != default.color {
        parts.push(style.color.token().to_string());
    }
    if style.shape != default.shape {
        parts.push(style.shape.token().to_string());
    }
    if style.width != default.width {
        parts.push(fmt_f64(style.width as f64));
    }
    if style.visible != default.visible {
        parts.push(if style.visible { "visual" } else { "hidden" }.to_string());
    }
    if style.label_visible != default.label_visible {
        parts.push(
            if style.label_visible {
                "label_visible"
            } else {
                "label_hidden"
            }
            .to_string(),
        );
    }
    match style.draggable {
        Some(false) => parts.push("fixed".to_string()),
        Some(true) if default.draggable != Some(true) => parts.push("draggable".to_string()),
        _ => {}
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::monkey::ObjectId;
    use crate::monkey::theme::Palette;

    const SAMPLE: &str = include_str!("../../tests/fixtures/sample.gmk3");

    #[test]
    fn sample_parses_all_statements() {
        let program = parse(SAMPLE).expect("样例应解析成功");
        assert!(!program.stmts().is_empty(), "样例应有语句");

        // p1 自由点
        assert_eq!(program.stmts()[0].name, "p1");
        assert_eq!(program.stmts()[0].method.def().name, "d_xy_f_f");
        assert_eq!(program.stmts()[0].args, vec![Arg::Lit(5.0), Arg::Lit(4.0)]);

        // c0 共轭双曲线：引用 p1 p2 p3（ID 5/6/7）+ 颜色 ube
        assert_eq!(program.stmts()[3].method.def().name, "c_conic_cdh_d_d_d");
        assert_eq!(
            program.stmts()[3].args,
            vec![
                Arg::Id(ObjectId(5)),
                Arg::Id(ObjectId(6)),
                Arg::Id(ObjectId(7))
            ]
        );
        assert_eq!(program.stmts()[3].style.color, Palette::Ube);

        // dp1 曲线与直线交点：c0=8, f=12
        assert_eq!(program.stmts()[9].method.def().name, "dd_ins_c_l");
        assert_eq!(
            program.stmts()[9].args,
            vec![Arg::Id(ObjectId(8)), Arg::Id(ObjectId(12))]
        );

        // xl1 骈点极线：c0=8, dp1=14
        assert_eq!(program.stmts()[11].method.def().name, "x_polar_c_dd");
        assert_eq!(
            program.stmts()[11].args,
            vec![Arg::Id(ObjectId(8)), Arg::Id(ObjectId(14))]
        );

        // qp 合点：dp1=14, dp2=15
        assert_eq!(program.stmts()[15].method.def().name, "qd_dd2_dd_dd");
        assert_eq!(
            program.stmts()[15].args,
            vec![Arg::Id(ObjectId(14)), Arg::Id(ObjectId(15))]
        );
    }

    #[test]
    fn round_trip_stable() {
        let p1 = parse(SAMPLE).expect("解析成功");
        let text1 = emit(&p1);
        let p2 = parse(&text1).expect("再解析成功");
        let text2 = emit(&p2);
        assert_eq!(text1, text2, "两次序列化应一致");
        assert_eq!(p1.stmts(), p2.stmts(), "往返后语句应一致");
    }

    #[test]
    fn emit_contains_header_and_names() {
        let text = emit(&parse(SAMPLE).unwrap());
        assert!(text.starts_with("// gmk3 0.0.5\n"));
        assert!(text.contains("p1 : d_xy_f_f 5 4\n"));
        assert!(text.contains("c0 : c_conic_cdh_d_d_d p1 p2 p3 # ube\n"));
        assert!(text.contains("xl1 : x_polar_c_dd c0 dp1 # red\n"));
        assert!(text.contains("qp : qd_dd2_dd_dd dp1 dp2\n"));
        assert!(text.contains("tl : l_deriv_qd qp # sun\n"));
    }

    #[test]
    fn colon_whitespace_insensitive() {
        let a = parse("p1: d_xy_f_f 5 4\n").expect("解析成功");
        let b = parse("p1   :d_xy_f_f 5 4\n").expect("解析成功");
        assert_eq!(a.stmts(), b.stmts(), "`:` 左右空格不敏感");
    }

    #[test]
    fn multi_output_requires_matching_name_count() {
        let err = parse("s1: d_d_ins_c_l c l\n").unwrap_err();
        assert!(
            matches!(
                err[0].kind,
                DiagKind::OutputNameCount {
                    outs: 2,
                    got: 1,
                    ..
                }
            ),
            "{err:?}"
        );
        let err2 = parse("s1 s2 s3: d_d_ins_c_l c l\n").unwrap_err();
        assert!(
            matches!(
                err2[0].kind,
                DiagKind::OutputNameCount {
                    outs: 2,
                    got: 3,
                    ..
                }
            ),
            "{err2:?}"
        );
    }

    #[test]
    fn comments_and_attributes() {
        let text = "\
// gmk3 0.0.5
# 这是整行注释
a: d_xy_f_f 1 2 // 行尾注释
b: d_xy_f_f -1.5 2e-3 # red fixed 1.5 hollow // 属性后再注释
";
        let program = parse(text).expect("解析成功");
        assert_eq!(program.stmts().len(), 2);
        assert_eq!(
            program.stmts()[1].args,
            vec![Arg::Lit(-1.5), Arg::Lit(0.002)]
        );
        assert_eq!(program.stmts()[1].style.color, Palette::Red);
    }

    #[test]
    fn comments_are_preserved_and_round_trip() {
        let text = "\
// gmk3 0.0.5
/* aaa
bbbbbb
ccc */
a: d_xy_f_f 0 0
// p0 将围绕 p 旋转
b: d_xy_f_f 1 0
c: d_xy_f_f 1 1 #navy /*  i love gmk3
yes */
d: d_meet_l_l XA! YA! #witch 1.6 // 将会落在圆锥曲线上
// tail one
// tail two
";
        let program = parse(text).expect("解析成功");
        assert_eq!(
            program.note(program.stmts()[0].id, NoteSlot::Above),
            Some("aaa\nbbbbbb\nccc")
        );
        assert_eq!(
            program.note(program.stmts()[1].id, NoteSlot::Above),
            Some("p0 将围绕 p 旋转")
        );
        assert_eq!(
            program.note(program.stmts()[2].id, NoteSlot::Inline),
            Some("i love gmk3\nyes")
        );
        assert_eq!(
            program.note(program.stmts()[3].id, NoteSlot::Inline),
            Some("将会落在圆锥曲线上")
        );
        assert_eq!(program.tail_note(), Some("tail one\ntail two"));

        let emitted = emit(&program);
        assert!(emitted.contains("/* aaa\nbbbbbb\nccc */\n"));
        assert!(emitted.contains("b : d_xy_f_f 1 0\n"));
        assert!(emitted.contains(" /* i love gmk3\nyes */\n"));
        assert!(emitted.contains(" // 将会落在圆锥曲线上\n"));
        assert!(emitted.ends_with("/* tail one\ntail two */\n"));

        let round = parse(&emitted).expect("往返解析成功");
        assert_eq!(round.stmts(), program.stmts());
        assert_eq!(round.tail_note(), program.tail_note());
    }

    #[test]
    fn whole_line_hash_comment_is_kept() {
        let program = parse("# 整行\n// 第二行\na: d_xy_f_f 1 2\n").expect("解析成功");
        assert_eq!(
            program.note(program.stmts()[0].id, NoteSlot::Above),
            Some("整行\n第二行")
        );
        assert!(emit(&program).contains("/* 整行\n第二行 */\n"));
    }

    #[test]
    fn unterminated_block_comment_is_diagnosed() {
        let err = parse("a: d_xy_f_f 0 0\n/* never closed\n").unwrap_err();
        assert!(
            err.iter()
                .any(|d| matches!(d.kind, DiagKind::UnterminatedBlockComment)),
            "{err:?}"
        );
    }

    #[test]
    fn multi_output_comment_is_stored_once() {
        let text = "\
a: d_xy_f_f 0 0
b: d_xy_f_f 3 0
c: c_circle_cp_d_d a b
f: l_join_d_d a b
q1 q2: d_d_ins_c_l c f // pair
";
        let program = parse(text).expect("解析成功");
        let q1 = program.id_of("q1").unwrap();
        let q2 = program.id_of("q2").unwrap();
        assert_eq!(program.note(q1, NoteSlot::Inline), Some("pair"));
        assert_eq!(program.note(q2, NoteSlot::Inline), Some("pair"));
        assert!(program.stmt_of(q2).unwrap().notes.is_none());
        let emitted = emit(&program);
        assert_eq!(emitted.matches("// pair").count(), 1);
    }

    #[test]
    fn missing_colon_rejected() {
        let err = parse("a d_xy_f_f 1 1\n").unwrap_err();
        assert!(matches!(err[0].kind, DiagKind::MissingColon), "{err:?}");
        assert!(err[0].message(Lang::En).contains(':'));
    }

    #[test]
    fn duplicate_name_rejected() {
        let err = parse("a: d_xy_f_f 1 1\na: d_xy_f_f 2 2\n").unwrap_err();
        assert_eq!(err.len(), 1);
        assert_eq!(err[0].line, 2);
        assert!(matches!(err[0].kind, DiagKind::DuplicateDef(ref n) if n == "a"));
    }

    #[test]
    fn unknown_method_rejected() {
        let err = parse("a: d_zzz_ff 1 1\n").unwrap_err();
        assert_eq!(err.len(), 1);
        assert!(
            matches!(err[0].kind, DiagKind::UnknownMethod(ref m) if m == "d_zzz_ff"),
            "{err:?}"
        );
    }

    #[test]
    fn unknown_method_error_does_not_cascade() {
        let err = parse(
            "\
d1: d_xjy_f_f 0 0
d2: d_xy_f_f 1 0
l1: l_join_d_d d1 d2
d3: d_xy_f_f 0 1
c1: c_circle_3d_d_d_d d1 d2 d3
l2: l_perp_d_l d3 l1
c2: c_circle_cp_d_d d1 d3
",
        )
        .unwrap_err();
        assert_eq!(err.len(), 1, "只应保留最初的未知方法：{err:?}");
        assert_eq!(err[0].line, 1);
        assert!(matches!(err[0].kind, DiagKind::UnknownMethod(ref m) if m == "d_xjy_f_f"));
    }

    #[test]
    fn failed_known_method_poisons_outputs_without_cascading() {
        let err = parse(
            "\
a: d_xy_f_f 0 0
bad: l_join_d_d a
p: d_meet_l_l bad XA!
q: d_xy_f_f 1 0
r: d_meet_l_l bad q
",
        )
        .unwrap_err();
        assert_eq!(
            err.len(),
            2,
            "应保留 ArgCount 与独立的 TypeMismatch：{err:?}"
        );
        assert_eq!(err[0].line, 2);
        assert!(matches!(
            err[0].kind,
            DiagKind::ArgCount {
                need: 2,
                got: 1,
                ..
            }
        ));
        assert_eq!(err[1].line, 5);
        assert!(matches!(
            err[1].kind,
            DiagKind::TypeMismatch {
                need: GeoKind::Line,
                got: GeoKind::Dot,
                ..
            }
        ));
    }

    #[test]
    fn failed_multi_output_poisons_all_outputs() {
        let err = parse(
            "\
p: d_xy_f_f 0 0
a b: d_d_ins_c_l XA! XA!
c: c_circle_3d_d_d_d a b p
",
        )
        .unwrap_err();
        assert_eq!(err.len(), 1, "{err:?}");
        assert_eq!(err[0].line, 2);
        assert!(matches!(err[0].kind, DiagKind::TypeMismatch { .. }));
    }

    #[test]
    fn failed_definition_reserves_name_for_duplicate() {
        let err = parse(
            "\
a: d_typo_f_f 0 0
a: d_xy_f_f 1 1
",
        )
        .unwrap_err();
        assert_eq!(err.len(), 2, "{err:?}");
        assert!(matches!(err[0].kind, DiagKind::UnknownMethod(_)));
        assert_eq!(err[1].line, 2);
        assert!(matches!(err[1].kind, DiagKind::DuplicateDef(ref n) if n == "a"));
    }

    #[test]
    fn wrong_arity_rejected() {
        let err = parse("a: d_xy_f_f 1\n").unwrap_err();
        assert!(
            matches!(
                err[0].kind,
                DiagKind::ArgCount {
                    need: 2,
                    got: 1,
                    ..
                }
            ),
            "{err:?}"
        );
    }

    #[test]
    fn forward_reference_rejected() {
        let err = parse("l: l_join_d_d a b\na: d_xy_f_f 1 1\nb: d_xy_f_f 2 2\n").unwrap_err();
        assert_eq!(err.len(), 2);
        assert!(
            err.iter()
                .all(|d| matches!(d.kind, DiagKind::UnknownName(_))),
            "{err:?}"
        );
    }

    #[test]
    fn reserved_name_rejected() {
        for name in ["red", "d_xy_f_f", "fixed"] {
            let err = parse(&format!("{name}: d_xy_f_f 1 1\n")).unwrap_err();
            assert!(
                err.iter()
                    .any(|d| matches!(d.kind, DiagKind::ReservedName(_))),
                "{name} 应触发保留字诊断：{err:?}"
            );
        }
        // `!` 不属于合法标识符：带叹号的内置符号天然不能被定义。
        let err = parse("XA!: d_xy_f_f 1 1\n").unwrap_err();
        assert!(
            err.iter()
                .any(|d| matches!(d.kind, DiagKind::IllegalName(_))),
            "{err:?}"
        );
    }

    #[test]
    fn invalid_identifier_rejected() {
        for name in ["1a", "a-b"] {
            let err = parse(&format!("{name}: d_xy_f_f 1 1\n")).unwrap_err();
            assert!(
                err.iter()
                    .any(|d| matches!(d.kind, DiagKind::IllegalName(_))),
                "{name} 应触发非法名字诊断：{err:?}"
            );
        }
    }

    #[test]
    fn chinese_names_allowed() {
        let program = parse("原点: d_xy_f_f 0 0\n点A: d_xy_f_f 1 1\n").expect("中文名应合法");
        assert_eq!(program.stmts()[0].name, "原点");
        assert_eq!(program.stmts()[1].name, "点A");
    }

    #[test]
    fn wrong_arg_type_rejected() {
        let err =
            parse("a: d_xy_f_f 1 1\nl: l_join_d_d a a\nc: c_circle_cp_d_d a l\n").unwrap_err();
        assert_eq!(err.len(), 1);
        assert!(
            matches!(
                err[0].kind,
                DiagKind::TypeMismatch {
                    need: GeoKind::Dot,
                    got: GeoKind::Line,
                    ..
                }
            ),
            "{err:?}"
        );
        assert_eq!(err[0].line, 3);
    }

    #[test]
    fn literal_where_ref_expected_rejected() {
        let err = parse("c: c_circle_cp_d_d 1 2\n").unwrap_err();
        assert!(
            err.iter()
                .any(|d| matches!(d.kind, DiagKind::UnknownName(_))),
            "{err:?}"
        );
    }

    #[test]
    fn ref_where_literal_expected_rejected() {
        let err = parse("a: d_xy_f_f 1 1\nl: l_join_d_d XA! YA!\np: d_onl_l_f l l\n").unwrap_err();
        assert!(
            err.iter().any(|d| matches!(
                d.kind,
                DiagKind::TypeMismatch {
                    need: GeoKind::Float,
                    got: GeoKind::Line,
                    ..
                }
            )),
            "{err:?}"
        );
        let err = parse("a: d_xy_f_f 1 1\np: d_xy_f_f 0 nope\n").unwrap_err();
        assert!(
            err.iter().any(|d| matches!(d.kind, DiagKind::NeedReal(_))),
            "{err:?}"
        );
        // 英文诊断同样可渲染
        assert!(!err.is_empty());
        assert!(err[0].message(Lang::En).starts_with("Line "));
    }

    #[test]
    fn time_symbol_parses_round_trips_and_evaluates_at_time() {
        let src = "// gmk3 0.0.5\n[geometry]\na: d_xy_f_f T! 2\n";
        let mut program = Monkey::from_dsl(src).expect("解析 T! 成功");
        assert_eq!(program.stmts()[0].args, vec![Arg::Time, Arg::Lit(2.0)]);
        let dsl = program.export_dsl();
        assert!(dsl.contains("d_xy_f_f T! 2"), "{dsl}");
        program.solve_at(3.5);
        let Some(crate::monkey::GeoObject::Dot(d)) = program.value_of(ObjectId(5)).copied() else {
            panic!("应解算出点");
        };
        assert_eq!(d.to_affine_f64(), Some((3.5, 2.0)));
        program.solve();
        let Some(crate::monkey::GeoObject::Dot(d)) = program.value_of(ObjectId(5)).copied() else {
            panic!("应解算出点");
        };
        assert_eq!(d.to_affine_f64(), Some((0.0, 2.0)), "默认 solve 时间为 0");

        // T! 只能用于 f 参数，不能作为几何对象引用。
        let err = parse("a: d_xy_f_f 1 1\nl: l_join_d_d T! T!\n").unwrap_err();
        assert!(
            err.iter()
                .filter(|d| matches!(
                    d.kind,
                    DiagKind::TypeMismatch {
                        need: GeoKind::Dot,
                        got: GeoKind::Float,
                        ..
                    }
                ))
                .count()
                == 2,
            "{err:?}"
        );
    }

    #[test]
    fn float_methods_and_variables_parse_solve_and_round_trip() {
        let src = "// gmk3 0.0.5\n[geometry]\na: f_sin_f T!\nb: f_add_f_f a 1\nP: d_xy_f_f b 0\n";
        let mut program = Monkey::from_dsl(src).expect("实数方法链应解析成功");
        assert_eq!(program.kind_of(ObjectId(5)), Some(GeoKind::Float));
        assert_eq!(program.kind_of(ObjectId(6)), Some(GeoKind::Float));
        assert_eq!(program.kind_of(ObjectId(7)), Some(GeoKind::Dot));
        assert_eq!(
            program.stmts()[1].args,
            vec![Arg::Id(ObjectId(5)), Arg::Lit(1.0)]
        );
        let dsl = program.export_dsl();
        assert!(dsl.contains("a : f_sin_f T!"), "{dsl}");
        assert!(dsl.contains("b : f_add_f_f a 1"), "{dsl}");
        assert!(dsl.contains("P : d_xy_f_f b 0"), "{dsl}");
        program.solve_at(0.5);
        let Some(crate::monkey::GeoObject::Float(a)) = program.value_of(ObjectId(5)).copied()
        else {
            panic!("a 应为 Float");
        };
        let Some(crate::monkey::GeoObject::Dot(p)) = program.value_of(ObjectId(7)).copied() else {
            panic!("P 应为点");
        };
        assert!((a - 0.5_f64.sin()).abs() < 1e-12);
        let (x, y) = p.to_affine_f64().expect("有限点");
        assert!((x - (0.5_f64.sin() + 1.0)).abs() < 1e-12);
        assert_eq!(y, 0.0);
        // 重新解析导出文本保持一致
        let reparsed = Monkey::from_dsl(&dsl).expect("往返解析成功");
        assert_eq!(reparsed.stmts(), program.stmts());
    }

    #[test]
    fn bang_builtin_constants_parse_and_export() {
        let src = "a: d_xy_f_f 1 1\nb: d_meet_l_l XA! YA!\n";
        let program = parse(src).expect("带叹号常量可解析");
        assert_eq!(program.id_of("XA!"), Some(ObjectId(0)));
        assert_eq!(program.id_of("YA!"), Some(ObjectId(1)));
        let dsl = program.export_dsl();
        assert!(dsl.contains("d_meet_l_l XA! YA!"), "{dsl}");
    }

    #[test]
    fn unknown_attr_tokens_silently_ignored() {
        let program = parse("a: d_xy_f_f 1 1 # foo bar 2.5 baz\n").expect("解析成功");
        assert_eq!(program.stmts()[0].style.width, 2.5);
    }

    #[test]
    fn version_header_tolerated_when_missing() {
        let program = parse("a: d_xy_f_f 1 1\n").expect("无版本头也应成功");
        assert_eq!(program.stmts().len(), 1);
    }

    #[test]
    fn label_tokens_round_trip() {
        let text = "a: d_xy_f_f 1 1 # label_hidden\nb: d_xy_f_f 2 2 # red label_visible\n";
        let p1 = parse(text).expect("解析成功");
        assert!(!p1.stmts()[0].style.label_visible);
        assert!(p1.stmts()[1].style.label_visible);
        let out = emit(&p1);
        assert!(out.contains("a : d_xy_f_f 1 1 # label_hidden\n"), "{out}");
        assert!(out.contains("b : d_xy_f_f 2 2 # red\n"), "{out}");
        let p2 = parse(&out).expect("再解析成功");
        assert_eq!(p1.stmts(), p2.stmts(), "往返后语句应一致");
    }

    #[test]
    fn default_attrs_not_emitted() {
        let text = emit(&parse("a: d_xy_f_f 1 1\nb: l_join_d_d a a\n").unwrap());
        assert!(!text.contains(" # "), "全默认属性不应输出：{text}");
    }

    #[test]
    fn split_sections_preserves_geometry_lines_and_ignores_views() {
        let src = "// gmk3 0.0.5\n\n[geometry]\na: d_xy_f_f 1 2\n/*\n[views]\n*/\nb: d_xy_f_f 3 4\n\n[views]\n// view comment\nactive 0\nview mode=projective\n";
        let split = split_sections(src);
        assert_eq!(split.geometries.len(), 1);
        // 视图行按名字归属到 main；view comment / active / view + 末尾空行共 4 行
        assert_eq!(split.geometries[0].views_lines.len(), 4);
        let m = parse(src).expect("带 [views] 分区应能解析几何");
        assert_eq!(m.stmts().len(), 2);
        assert!(m.tail_note().is_none(), "[views] 内注释不应进入 tail_note");

        // 诊断行号与原文件行号一致：视图分区出现在任何几何之前
        let bad = "// gmk3 0.0.5\n\n[views]\nactive 0\n\n[geometry]\nbad_line\n";
        let err = parse(bad).unwrap_err();
        assert!(
            err.iter()
                .any(|d| d.line == 3 && d.kind == DiagKind::ViewsBeforeGeometry),
            "views 出现在 geometry 之前应报错：{err:?}"
        );
    }
}
