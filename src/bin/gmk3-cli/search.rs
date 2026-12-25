//! `gmk3-cli search`：查询与官网方法维基共享的方法目录。

use gmk3::lang::Lang;

use crate::generated_method_catalog::{CATALOG, VARIANTS};
use crate::json::Json;
use crate::util::{stdout_line, stdout_text};

pub enum CatalogInput {
    Lit,
    Ref(&'static str, &'static str),
}

pub struct RustCore {
    pub path: &'static str,
    pub line: usize,
    pub item: &'static str,
    pub signature: &'static str,
    pub source: &'static str,
}

pub struct CatalogMethod {
    pub name: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
    pub signature: &'static str,
    pub aliases_zh: &'static str,
    pub aliases_en: &'static str,
    pub explain_zh: &'static str,
    pub explain_en: &'static str,
    pub outputs: &'static [(&'static str, &'static str)],
    pub inputs: &'static [CatalogInput],
    pub tags: &'static [&'static str],
    pub related: &'static [&'static str],
    pub variants: &'static [&'static str],
    pub math: &'static str,
    pub example_dsl: &'static str,
    pub notes: &'static [&'static str],
    pub search_text: &'static str,
    pub wiki_url: &'static str,
    pub rust_eval_path: &'static str,
    pub rust_eval_line: usize,
    pub rust_eval_source: &'static str,
    pub rust_cores: &'static [RustCore],
}

#[allow(dead_code)]
pub struct CatalogVariant {
    pub name: &'static str,
    pub canonical: &'static str,
    pub aliases_zh: &'static str,
    pub aliases_en: &'static str,
    pub explain_zh: &'static str,
    pub explain_en: &'static str,
    pub signature: &'static str,
    pub outputs: &'static [(&'static str, &'static str)],
    pub inputs: &'static [CatalogInput],
}

pub struct SearchOptions {
    pub query: Option<String>,
    pub kind: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
    pub full: bool,
    pub lang: Lang,
}

struct Hit<'a> {
    method: &'a CatalogMethod,
    score: i32,
    matched_variant: Option<&'static str>,
}

fn normalize(s: &str) -> String {
    s.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn term_score(term: &str, m: &CatalogMethod) -> i32 {
    let name = normalize(m.name);
    let title = normalize(m.title);
    let az = normalize(m.aliases_zh);
    let ae = normalize(m.aliases_en);
    let summary = normalize(m.summary);
    let search = normalize(m.search_text);
    let tags = m
        .tags
        .iter()
        .map(|t| normalize(t))
        .collect::<Vec<_>>()
        .join(" ");

    let mut best = 0;
    if name == term {
        best = best.max(300);
    } else if name.contains(term) {
        best = best.max(200);
    }
    for v in m.variants {
        let vn = normalize(v);
        if vn == term {
            best = best.max(180);
        } else if vn.contains(term) {
            best = best.max(120);
        }
    }
    if title == term {
        best = best.max(160);
    } else if title.contains(term) {
        best = best.max(100);
    }
    if az == term || ae == term {
        best = best.max(140);
    } else if az.contains(term) || ae.contains(term) {
        best = best.max(80);
    }
    if tags.contains(term) {
        best = best.max(50);
    }
    if summary.contains(term) {
        best = best.max(30);
    }
    if search.contains(term) {
        best = best.max(10);
    }
    for v in VARIANTS.iter().filter(|v| v.canonical == m.name) {
        let vn = normalize(v.name);
        let vaz = normalize(v.aliases_zh);
        let vae = normalize(v.aliases_en);
        if vn == term {
            best = best.max(170);
        } else if vn.contains(term) || vaz.contains(term) || vae.contains(term) {
            best = best.max(60);
        }
    }
    best
}

fn score_method(query: &str, m: &CatalogMethod) -> Option<(i32, Option<&'static str>)> {
    let q = normalize(query);
    if q.is_empty() {
        return Some((0, None));
    }
    if normalize(m.name) == q {
        return Some((2000, None));
    }
    let mut matched_variant = None;
    for v in m.variants {
        if normalize(v) == q {
            matched_variant = Some(*v);
            break;
        }
    }
    let terms: Vec<&str> = q.split(' ').filter(|t| !t.is_empty()).collect();
    let mut total = if matched_variant.is_some() { 1500 } else { 0 };
    total += if normalize(m.title) == q { 300 } else { 0 };
    total += if normalize(m.aliases_zh) == q || normalize(m.aliases_en) == q {
        250
    } else {
        0
    };
    for term in terms {
        let s = term_score(term, m);
        if s == 0 {
            return None;
        }
        total += s;
        if matched_variant.is_none() {
            for v in m.variants {
                let vn = normalize(v);
                if vn == term || vn.contains(term) {
                    matched_variant = Some(*v);
                    break;
                }
            }
            if matched_variant.is_none() {
                for v in VARIANTS.iter().filter(|v| v.canonical == m.name) {
                    let vaz = normalize(v.aliases_zh);
                    let vae = normalize(v.aliases_en);
                    if vaz.contains(term)
                        || vae.contains(term)
                        || normalize(v.signature).contains(term)
                    {
                        matched_variant = Some(v.name);
                        break;
                    }
                }
            }
        }
    }
    Some((total, matched_variant))
}

fn input_json(inp: &CatalogInput) -> Json {
    match inp {
        CatalogInput::Lit => Json::Obj(vec![("kind", Json::str("lit"))]),
        CatalogInput::Ref(code, kind) => Json::Obj(vec![
            ("kind", Json::str("ref")),
            ("type_code", Json::str(*code)),
            ("kind_name", Json::str(*kind)),
        ]),
    }
}

fn outputs_json(outputs: &[(&'static str, &'static str)]) -> Json {
    Json::Arr(
        outputs
            .iter()
            .map(|(code, kind)| {
                Json::Obj(vec![("code", Json::str(*code)), ("kind", Json::str(*kind))])
            })
            .collect(),
    )
}

fn method_json(m: &CatalogMethod, full: bool, matched_variant: Option<&'static str>) -> Json {
    let mut fields: Vec<(&'static str, Json)> = vec![
        ("name", Json::str(m.name)),
        ("title", Json::str(m.title)),
        ("category", Json::str(m.category)),
        ("summary", Json::str(m.summary)),
        ("signature", Json::str(m.signature)),
        ("outputs", outputs_json(m.outputs)),
        (
            "inputs",
            Json::Arr(m.inputs.iter().map(input_json).collect()),
        ),
        (
            "aliases",
            Json::Obj(vec![
                ("zh", Json::str(m.aliases_zh)),
                ("en", Json::str(m.aliases_en)),
            ]),
        ),
        (
            "variants",
            Json::Arr(m.variants.iter().map(|v| Json::str(*v)).collect()),
        ),
        (
            "related",
            Json::Arr(m.related.iter().map(|v| Json::str(*v)).collect()),
        ),
        (
            "tags",
            Json::Arr(m.tags.iter().map(|v| Json::str(*v)).collect()),
        ),
        ("wiki_url", Json::str(m.wiki_url)),
    ];
    if let Some(v) = matched_variant {
        fields.push(("matched_variant", Json::str(v)));
    }
    if full {
        fields.push((
            "explain",
            Json::Obj(vec![
                ("zh", Json::str(m.explain_zh)),
                ("en", Json::str(m.explain_en)),
            ]),
        ));
        fields.push(("math", Json::str(m.math)));
        fields.push(("example_dsl", Json::str(m.example_dsl)));
        fields.push((
            "notes",
            Json::Arr(m.notes.iter().map(|n| Json::str(*n)).collect()),
        ));
        fields.push((
            "rust",
            Json::Obj(vec![
                (
                    "eval",
                    Json::Obj(vec![
                        ("path", Json::str(m.rust_eval_path)),
                        ("line", Json::Num(m.rust_eval_line as f64)),
                        ("source", Json::str(m.rust_eval_source)),
                    ]),
                ),
                (
                    "cores",
                    Json::Arr(
                        m.rust_cores
                            .iter()
                            .map(|c| {
                                Json::Obj(vec![
                                    ("path", Json::str(c.path)),
                                    ("line", Json::Num(c.line as f64)),
                                    ("item", Json::str(c.item)),
                                    ("signature", Json::str(c.signature)),
                                    ("source", Json::str(c.source)),
                                ])
                            })
                            .collect(),
                    ),
                ),
            ]),
        ));
    }
    Json::Obj(fields)
}

pub fn run(opts: SearchOptions) -> i32 {
    let query = opts.query.as_deref().map(normalize).unwrap_or_default();
    let mut hits: Vec<Hit<'_>> = Vec::new();
    for m in CATALOG {
        if let Some(kind) = &opts.kind {
            if !m.outputs.iter().any(|(code, _)| *code == kind.as_str()) {
                continue;
            }
        }
        if let Some((score, matched)) = score_method(&query, m) {
            hits.push(Hit {
                method: m,
                score,
                matched_variant: matched,
            });
        }
    }
    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.method.name.cmp(b.method.name))
    });
    let total = hits.len();
    let limit = opts
        .limit
        .unwrap_or_else(|| if query.is_empty() { usize::MAX } else { 20 });
    if let Some(n) = opts.limit {
        let _ = n;
    }
    let limit = if limit == 0 { usize::MAX } else { limit };
    let shown: Vec<Hit<'_>> = if limit == usize::MAX {
        hits
    } else {
        hits.into_iter().take(limit).collect()
    };

    if opts.json {
        let mut fields = vec![
            ("schema", Json::str("gmk3.search.v1")),
            ("query", Json::str(&query)),
            ("total", Json::Num(total as f64)),
            (
                "items",
                Json::Arr(
                    shown
                        .iter()
                        .map(|h| method_json(h.method, opts.full, h.matched_variant))
                        .collect(),
                ),
            ),
        ];
        if let Some(kind) = &opts.kind {
            fields.push(("kind", Json::str(kind)));
        }
        let out = Json::Obj(fields);
        stdout_line(&out.render(false));
        return 0;
    }

    if shown.is_empty() {
        if query.is_empty() {
            stdout_line("（无匹配方法）");
        } else {
            stdout_line(&format!(
                "没有找到与“{}”相关的方法",
                opts.query.as_deref().unwrap_or("")
            ));
        }
        return 0;
    }

    let mut text = String::new();
    for h in shown {
        let m = h.method;
        let (zh, en) = (m.aliases_zh, m.aliases_en);
        let alias = match opts.lang {
            Lang::Zh => zh,
            Lang::En => en,
        };
        let variant_note = h
            .matched_variant
            .map(|v| format!("（命中变体 {v}）"))
            .unwrap_or_default();
        text.push_str(&format!(
            "{}  ·  {}  ·  {}{}\n",
            m.name, m.title, alias, variant_note
        ));
        text.push_str(&format!("  {}\n", m.summary));
        text.push_str(&format!("  {}\n", m.signature));
        if opts.full {
            use std::fmt::Write as _;
            let explain = match opts.lang {
                Lang::Zh => m.explain_zh,
                Lang::En => m.explain_en,
            };
            let _ = writeln!(text, "  解释: {explain}");
            let _ = writeln!(text, "  分类: {}", m.category);
            if !m.variants.is_empty() {
                let _ = writeln!(text, "  等价写法: {}", m.variants.join(", "));
            }
            if !m.notes.is_empty() {
                text.push_str("  注意:\n");
                for note in m.notes {
                    let _ = writeln!(text, "    - {note}");
                }
            }
            let _ = writeln!(text, "  示例 DSL:\n{}", indent_block(m.example_dsl, "    "));
            let _ = writeln!(text, "  文档: {}", m.wiki_url);
        }
        text.push('\n');
    }
    let _ = stdout_text(&text);
    0
}

fn indent_block(text: &str, prefix: &str) -> String {
    text.lines()
        .map(|line| format!("{prefix}{line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use gmk3::document::Document;

    #[test]
    fn catalog_examples_parse_and_solve() {
        assert_eq!(CATALOG.len(), 232);
        assert_eq!(VARIANTS.len(), 14);
        for m in CATALOG {
            let doc = Document::from_dsl(m.example_dsl)
                .unwrap_or_else(|diags| panic!("{} example parse failed: {diags:?}", m.name));
            let mut doc = doc;
            doc.active_monkey_mut().solve();
            assert!(
                doc.active_monkey().len() > 0,
                "{} example has no objects",
                m.name
            );
            assert!(
                m.rust_eval_source.contains("|args|"),
                "{} missing eval snippet",
                m.name
            );
        }
    }

    #[test]
    fn search_exact_and_variant() {
        let hit = CATALOG
            .iter()
            .find(|m| m.name == "d_meet_l_l")
            .expect("d_meet_l_l in catalog");
        let (score, matched) = score_method("d_meet_l_l", hit).unwrap();
        assert!(score >= 2000);
        assert!(matched.is_none());

        let canonical = CATALOG.iter().find(|m| m.name == "l_par_d_l").unwrap();
        let (_, matched) = score_method("l_par_l_d", canonical).unwrap();
        assert_eq!(matched, Some("l_par_l_d"));
    }
}
