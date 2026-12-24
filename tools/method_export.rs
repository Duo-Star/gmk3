//! 开发工具：导出 Rust 方法注册表与机械源码片段（eval / geo 核心函数）。
//!
//! 仅通过 `--features dev-tools` 编译，不进入默认/发布产物：
//!   cargo run --quiet --features dev-tools --bin gmk3-method-export

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use proc_macro2::{Span, TokenStream, TokenTree};
use quote::ToTokens;
use syn::visit::{self, Visit};
use syn::{
    Block, Expr, ExprCall, ExprClosure, ExprMethodCall, ExprStruct, FnArg, ImplItem, Item,
    ReturnType, Stmt, Type, Visibility,
};

use gmk3::monkey::GeoKind;
use gmk3::monkey::method::{METHODS, ParamKind};

const MAX_CORE_DEPTH: usize = 2;
const MAX_CORES: usize = 8;

fn main() {
    if let Err(err) = run() {
        eprintln!("gmk3-method-export: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    let registry = export_registry();
    let eval_sources = index_eval_sources(&root)?;

    let mut missing_eval = Vec::new();
    for m in METHODS {
        if !eval_sources.contains_key(m.name) {
            missing_eval.push(m.name);
        }
    }
    if !missing_eval.is_empty() {
        return Err(format!("method.rs 中缺少 eval 源码：{missing_eval:?}"));
    }
    let registry_names: HashSet<&str> = METHODS.iter().map(|m| m.name).collect();
    let extra_eval: Vec<&str> = eval_sources
        .keys()
        .map(String::as_str)
        .filter(|n| !registry_names.contains(n))
        .collect();
    if !extra_eval.is_empty() {
        return Err(format!("eval 源码中存在未注册方法：{extra_eval:?}"));
    }

    let index = GeoIndex::build(&root)?;
    let mut rust_map = BTreeMap::new();
    for m in METHODS {
        let eval = eval_sources
            .get(m.name)
            .ok_or_else(|| format!("方法 {} 缺少 eval 源码", m.name))?;
        let eval_expr = parse_eval_closure(&eval.source)
            .map_err(|e| format!("{e}（name={} source={:?}）", m.name, eval.source))?;
        let direct = collect_calls_in_expr(&eval_expr.body, &HashMap::new(), &index, true);
        let cores = expand_cores(&direct, &index)?;
        rust_map.insert(
            m.name,
            RustInfo {
                eval: eval.clone(),
                cores,
            },
        );
    }

    let json = build_json(&registry, &rust_map);
    print!("{json}");
    Ok(())
}

struct RegistryIns {
    kind: &'static str,
    type_code: Option<&'static str>,
    kind_name: Option<&'static str>,
}

fn export_registry() -> Vec<(
    String,
    Vec<(String, String)>,
    Vec<RegistryIns>,
    String,
    String,
    String,
    String,
)> {
    let mut out = Vec::new();
    for m in METHODS {
        let outs = m
            .outs
            .iter()
            .map(|k| (k.code().to_owned(), format!("{k:?}")))
            .collect();
        let ins = m
            .ins
            .iter()
            .map(|p| match p {
                ParamKind::Float => RegistryIns {
                    kind: "lit",
                    type_code: None,
                    kind_name: None,
                },
                ParamKind::Ref(k) => RegistryIns {
                    kind: "ref",
                    type_code: Some(k.code()),
                    kind_name: Some(kind_name(*k)),
                },
            })
            .collect();
        out.push((
            m.name.to_owned(),
            outs,
            ins,
            m.alias_zh.to_owned(),
            m.alias_en.to_owned(),
            m.explain_zh.to_owned(),
            m.explain_en.to_owned(),
        ));
    }
    out
}

fn kind_name(k: GeoKind) -> &'static str {
    match k {
        GeoKind::Dot => "Dot",
        GeoKind::Line => "Line",
        GeoKind::Conic => "Conic",
        GeoKind::Ddot => "Ddot",
        GeoKind::Qdot => "Qdot",
        GeoKind::XLine => "XLine",
        GeoKind::DXLine => "DXLine",
        GeoKind::Tdot => "Tdot",
        GeoKind::TLine => "TLine",
        GeoKind::Tcir => "Tcir",
        GeoKind::Bool => "Bool",
        GeoKind::Float => "Float",
    }
}

#[derive(Clone)]
struct Snippet {
    path: String,
    line: usize,
    item: String,
    signature: String,
    source: String,
}

#[derive(Clone)]
struct EvalSnippet {
    path: String,
    line: usize,
    source: String,
}

struct RustInfo {
    eval: EvalSnippet,
    cores: Vec<Snippet>,
}

fn line_of(source: &str, byte: usize) -> usize {
    source[..byte.min(source.len())]
        .bytes()
        .filter(|b| *b == b'\n')
        .count()
        + 1
}

fn token_span_range(tokens: TokenStream) -> Option<(usize, usize)> {
    let mut min = usize::MAX;
    let mut max = 0usize;
    let mut visit = |span: Span| {
        let range = span.byte_range();
        if range.start < min {
            min = range.start;
        }
        if range.end > max {
            max = range.end;
        }
    };
    fn walk(ts: TokenStream, visit: &mut impl FnMut(Span)) {
        for tt in ts {
            match tt {
                TokenTree::Group(g) => {
                    visit(g.span());
                    walk(g.stream(), visit);
                }
                other => visit(other.span()),
            }
        }
    }
    walk(tokens, &mut visit);
    if min == usize::MAX || max <= min {
        None
    } else {
        Some((min, max))
    }
}

fn expr_range(expr: &Expr) -> Option<(usize, usize)> {
    token_span_range(expr.to_token_stream())
}

fn slice_range<'a>(
    source: &'a str,
    start: usize,
    end: usize,
    what: &str,
) -> Result<&'a str, String> {
    source
        .get(start..end)
        .map(str::trim)
        .ok_or_else(|| format!("{what} 源码切片越界：{start}..{end}"))
}

fn last_ident(path: &syn::Path) -> Option<String> {
    path.segments.last().map(|s| s.ident.to_string())
}

#[derive(Default)]
struct MethodStructVisitor<'a> {
    source: &'a str,
    out: HashMap<String, EvalSnippet>,
}

impl<'ast> Visit<'ast> for MethodStructVisitor<'_> {
    fn visit_expr_struct(&mut self, i: &'ast ExprStruct) {
        if last_ident(&i.path).as_deref() == Some("MethodDef") {
            let mut name = None;
            let mut eval_expr = None;
            for field in &i.fields {
                let Some(ident) = (match &field.member {
                    syn::Member::Named(id) => Some(id.to_string()),
                    syn::Member::Unnamed(_) => None,
                }) else {
                    continue;
                };
                match ident.as_str() {
                    "name" => {
                        if let Expr::Lit(syn::ExprLit {
                            lit: syn::Lit::Str(s),
                            ..
                        }) = &field.expr
                        {
                            name = Some(s.value());
                        }
                    }
                    "eval" => {
                        eval_expr = Some(&field.expr);
                    }
                    _ => {}
                }
            }
            if let (Some(name), Some(expr)) = (name, eval_expr) {
                if let Some((start, end)) = expr_range(expr) {
                    let source = slice_range(self.source, start, end, &name)
                        .unwrap_or("")
                        .to_owned();
                    self.out.insert(
                        name,
                        EvalSnippet {
                            path: "src/monkey/method.rs".to_owned(),
                            line: line_of(self.source, start),
                            source,
                        },
                    );
                }
            }
        }
        visit::visit_expr_struct(self, i);
    }
}

fn index_eval_sources(root: &Path) -> Result<HashMap<String, EvalSnippet>, String> {
    let path = root.join("src/monkey/method.rs");
    let source =
        fs::read_to_string(&path).map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
    let file =
        syn::parse_file(&source).map_err(|e| format!("解析 {} 失败：{e}", path.display()))?;
    let mut visitor = MethodStructVisitor {
        source: &source,
        out: HashMap::new(),
    };
    visitor.visit_file(&file);
    Ok(visitor.out)
}

fn parse_eval_closure(source: &str) -> Result<ExprClosure, String> {
    let wrapped = format!("__gmk3_eval({source})");
    let expr: Expr = syn::parse_str(&wrapped).map_err(|e| format!("解析 eval 闭包失败：{e}"))?;
    if let Expr::Call(call) = expr {
        if let Some(arg) = call.args.into_iter().next() {
            if let Expr::Closure(closure) = arg {
                return Ok(closure);
            }
        }
    }
    Err("eval 字段不是闭包".to_owned())
}

fn type_name(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(p) => {
            let seg = p.path.segments.last()?;
            let base = seg.ident.to_string();
            if let syn::PathArguments::AngleBracketed(args) = &seg.arguments {
                let mut parts = Vec::new();
                for arg in &args.args {
                    if let syn::GenericArgument::Type(t) = arg {
                        if let Some(n) = type_name(t) {
                            parts.push(n);
                        }
                    }
                }
                if !parts.is_empty() {
                    return Some(format!("{base}<{}>", parts.join(",")));
                }
            }
            Some(base)
        }
        Type::Reference(r) => type_name(&r.elem),
        Type::Paren(p) => type_name(&p.elem),
        Type::Group(g) => type_name(&g.elem),
        Type::Tuple(t) => {
            let mut parts = Vec::new();
            for elem in &t.elems {
                parts.push(type_name(elem)?);
            }
            if parts.is_empty() {
                Some("()".to_owned())
            } else {
                Some(format!("({})", parts.join(",")))
            }
        }
        _ => None,
    }
}

fn has_test_attr(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| {
        let last = a.path().segments.last().map(|s| s.ident.to_string());
        if last.as_deref() == Some("test") {
            return true;
        }
        if last.as_deref() == Some("cfg") {
            let text = a.to_token_stream().to_string();
            return text.contains("test");
        }
        false
    })
}

#[derive(Clone)]
struct FnInfo {
    snippet: Snippet,
    self_ty: Option<String>,
    params: Vec<(String, Option<String>)>,
    return_ty: Option<String>,
    body: Block,
}

struct GeoIndex {
    funcs: HashMap<String, FnInfo>,
    free_names: HashMap<String, Vec<String>>,
}

impl GeoIndex {
    fn build(root: &Path) -> Result<Self, String> {
        let geo_root = root.join("src/pakoo_forest/geo");
        let mut files = Vec::new();
        collect_rs_files(&geo_root, &mut files)?;
        files.sort();

        let mut funcs = HashMap::new();
        let mut free_names: HashMap<String, Vec<String>> = HashMap::new();

        for path in files {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| format!("路径错误：{e}"))?
                .to_string_lossy()
                .replace('\\', "/");
            if rel.ends_with("_test.rs") || rel.contains("/tests/") {
                continue;
            }
            let source = fs::read_to_string(&path)
                .map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
            let file = syn::parse_file(&source)
                .map_err(|e| format!("解析 {} 失败：{e}", path.display()))?;
            let module_stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_owned();
            collect_items(
                &file.items,
                &module_stem,
                &rel,
                &source,
                &mut funcs,
                &mut free_names,
            )?;
        }

        // 检查同一 key 重复（不同 impl 同名方法应挂在类型上，不会重复）
        Ok(Self { funcs, free_names })
    }

    fn lookup_call_path(&self, path: &syn::Path) -> Option<String> {
        let segs: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        if segs.len() >= 2 {
            let last = segs.last().unwrap();
            let prefix = &segs[segs.len() - 2];
            for candidate in [
                format!("{prefix}::{last}"),
                format!("self::{prefix}::{last}"),
            ] {
                if self.funcs.contains_key(&candidate) {
                    return Some(candidate);
                }
            }
            // 模块自由函数：symmetry::foo 等
            if let Some(owner) = self.free_names.get(last) {
                for key in owner {
                    if key.starts_with(&format!("{prefix}::")) {
                        return Some(key.clone());
                    }
                }
                if owner.len() == 1 && prefix.chars().next().is_some_and(|c| c.is_lowercase()) {
                    return Some(owner[0].clone());
                }
            }
        }
        if segs.len() == 1 {
            if let Some(owner) = self.free_names.get(&segs[0]) {
                if owner.len() == 1 {
                    return Some(owner[0].clone());
                }
            }
        }
        None
    }

    fn method_info(&self, recv_ty: &str, method: &str) -> Option<&FnInfo> {
        self.funcs.get(&format!("{recv_ty}::{method}"))
    }
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let rd = fs::read_dir(dir).map_err(|e| format!("读取目录 {} 失败：{e}", dir.display()))?;
    for entry in rd {
        let entry = entry.map_err(|e| format!("读取目录项失败：{e}"))?;
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out)?;
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    Ok(())
}

fn collect_items(
    items: &[Item],
    module_stem: &str,
    rel: &str,
    source: &str,
    funcs: &mut HashMap<String, FnInfo>,
    free_names: &mut HashMap<String, Vec<String>>,
) -> Result<(), String> {
    for item in items {
        match item {
            Item::Impl(imp) => {
                if imp.trait_.is_some() || has_test_attr(&imp.attrs) {
                    continue;
                }
                let Some(self_ty) = type_name(&imp.self_ty) else {
                    continue;
                };
                for impl_item in &imp.items {
                    if let ImplItem::Fn(f) = impl_item {
                        if has_test_attr(&f.attrs) || !matches!(f.vis, Visibility::Public(_)) {
                            continue;
                        }
                        let name = f.sig.ident.to_string();
                        let key = format!("{self_ty}::{name}");
                        let info = make_fn_info(
                            key.clone(),
                            rel,
                            source,
                            &f.vis,
                            &f.sig,
                            &f.block,
                            Some(self_ty.clone()),
                            &f.sig.inputs,
                        )?;
                        funcs.insert(key, info);
                    }
                }
            }
            Item::Fn(f) => {
                if has_test_attr(&f.attrs) || !matches!(f.vis, Visibility::Public(_)) {
                    continue;
                }
                let name = f.sig.ident.to_string();
                let key = format!("{module_stem}::{name}");
                let info = make_fn_info(
                    key.clone(),
                    rel,
                    source,
                    &f.vis,
                    &f.sig,
                    &f.block,
                    None,
                    &f.sig.inputs,
                )?;
                funcs.insert(key.clone(), info);
                free_names.entry(name).or_default().push(key);
            }
            Item::Mod(m) => {
                if has_test_attr(&m.attrs) {
                    continue;
                }
                if let Some((_, items)) = &m.content {
                    let mod_name = m.ident.to_string();
                    collect_items(items, &mod_name, rel, source, funcs, free_names)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn make_fn_info(
    key: String,
    rel: &str,
    source: &str,
    vis: &Visibility,
    sig: &syn::Signature,
    block: &Block,
    self_ty: Option<String>,
    inputs: &syn::punctuated::Punctuated<FnArg, syn::token::Comma>,
) -> Result<FnInfo, String> {
    let tokens = TokenStream::from_iter([
        vis.to_token_stream(),
        sig.to_token_stream(),
        block.to_token_stream(),
    ]);
    let (start, end) =
        token_span_range(tokens).ok_or_else(|| format!("无法定位函数源码片段：{key}"))?;
    let full = slice_range(source, start, end, &key)?.to_owned();

    let sig_range = token_span_range(TokenStream::from_iter([
        vis.to_token_stream(),
        sig.to_token_stream(),
    ]))
    .ok_or_else(|| format!("无法定位函数签名片段：{key}"))?;
    let signature = slice_range(source, sig_range.0, sig_range.1, &key)?
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    let mut params = Vec::new();
    for arg in inputs {
        if let FnArg::Typed(pt) = arg {
            if let syn::Pat::Ident(pat_ident) = &*pt.pat {
                params.push((pat_ident.ident.to_string(), type_name(&pt.ty)));
            }
        }
    }
    let return_ty = match &sig.output {
        ReturnType::Default => None,
        ReturnType::Type(_, ty) => type_name(ty),
    };

    Ok(FnInfo {
        snippet: Snippet {
            path: rel.to_owned(),
            line: line_of(source, start),
            item: key,
            signature,
            source: full,
        },
        self_ty,
        params,
        return_ty,
        body: block.clone(),
    })
}

fn eval_helper_type(name: &str) -> Option<&'static str> {
    Some(match name {
        "dot" => "Dot",
        "line" => "Line",
        "conic" => "Conic",
        "ddot" => "Ddot",
        "qdot" => "Qdot",
        "xline" => "XLine",
        "dxline" => "DXLine",
        "tdot" => "Tdot",
        "tline" => "TLine",
        "tcir" => "Tcir",
        _ => return None,
    })
}

fn inner_generic(ty: &str) -> Option<&str> {
    let start = ty.find('<')?;
    let end = ty.rfind('>')?;
    (end > start + 1).then_some(&ty[start + 1..end])
}

fn infer_type(
    expr: &Expr,
    env: &HashMap<String, String>,
    index: &GeoIndex,
    eval_helpers: bool,
) -> Option<String> {
    match expr {
        Expr::Path(p) => {
            if p.path.segments.len() == 1 {
                let name = p.path.segments[0].ident.to_string();
                if let Some(t) = env.get(&name) {
                    return Some(t.clone());
                }
            }
            None
        }
        Expr::Reference(r) => infer_type(&r.expr, env, index, eval_helpers),
        Expr::Paren(p) => infer_type(&p.expr, env, index, eval_helpers),
        Expr::Group(g) => infer_type(&g.expr, env, index, eval_helpers),
        Expr::Unary(u) if matches!(u.op, syn::UnOp::Deref(_)) => {
            infer_type(&u.expr, env, index, eval_helpers)
        }
        Expr::Try(t) => infer_type(&t.expr, env, index, eval_helpers)
            .and_then(|t| inner_generic(&t).map(str::to_owned)),
        Expr::Cast(c) => type_name(&c.ty),
        Expr::Block(b) => {
            let tail = b.block.stmts.last().and_then(|s| match s {
                Stmt::Expr(e, _) => Some(e),
                _ => None,
            });
            tail.and_then(|e| infer_type(e, env, index, eval_helpers))
        }
        Expr::MethodCall(m) => {
            let recv = infer_type(&m.receiver, env, index, eval_helpers)?;
            let method = m.method.to_string();
            if let Some(inner) = inner_generic(&recv) {
                let base = recv.split('<').next().unwrap_or("");
                let first_inner = inner.split(',').next().unwrap_or(inner);
                match (base, method.as_str()) {
                    ("Option", "unwrap" | "expect" | "unwrap_or_default") => {
                        return Some(first_inner.to_owned());
                    }
                    ("Option", "unwrap_or" | "unwrap_or_else") => {
                        if let Some(arg) = m.args.first() {
                            if let Some(t) = infer_type(arg, env, index, eval_helpers) {
                                return Some(t);
                            }
                        }
                        return Some(first_inner.to_owned());
                    }
                    ("Result", "unwrap" | "expect" | "unwrap_or_default") => {
                        return Some(first_inner.to_owned());
                    }
                    ("Result", "unwrap_or" | "unwrap_or_else") => {
                        if let Some(arg) = m.args.first() {
                            if let Some(t) = infer_type(arg, env, index, eval_helpers) {
                                return Some(t);
                            }
                        }
                        return Some(first_inner.to_owned());
                    }
                    _ => {}
                }
            }
            if let Some(info) = index.method_info(&recv, &method) {
                return info.return_ty.clone();
            }
            None
        }
        Expr::Call(call) => {
            let Expr::Path(path) = &*call.func else {
                return None;
            };
            let segs: Vec<String> = path
                .path
                .segments
                .iter()
                .map(|s| s.ident.to_string())
                .collect();
            if segs.len() == 1 && eval_helpers {
                if let Some(t) = eval_helper_type(&segs[0]) {
                    return Some(t.to_owned());
                }
            }
            if let Some(key) = index.lookup_call_path(&path.path) {
                if let Some(info) = index.funcs.get(&key) {
                    return info.return_ty.clone();
                }
            }
            // 本地构造：`Conic::new(...)` 之类
            if segs.len() >= 2 {
                let ty = &segs[segs.len() - 2];
                let method = segs.last().unwrap();
                if eval_helpers || index.funcs.contains_key(&format!("{ty}::{method}")) {
                    if let Some(info) = index.method_info(ty, method) {
                        return info.return_ty.clone();
                    }
                }
            }
            if let Expr::Path(pp) = &*call.func {
                // 简单路径构造（如 `Dot::from_affine_f64` 已由 lookup 处理）
                if let Some(last) = pp.path.segments.last() {
                    if let Some(info) = index.funcs.get(&last.ident.to_string()) {
                        return info.return_ty.clone();
                    }
                }
            }
            None
        }
        Expr::Tuple(t) => {
            let parts: Option<Vec<String>> = t
                .elems
                .iter()
                .map(|e| infer_type(e, env, index, eval_helpers))
                .collect();
            parts.map(|p| format!("({})", p.join(",")))
        }
        Expr::Field(f) => {
            // 目前只需要处理直接字段访问不可推断为 geo 类型的情况
            let _ = f;
            None
        }
        Expr::Match(m) => {
            for arm in &m.arms {
                if let Some(t) = infer_type(&arm.body, env, index, eval_helpers) {
                    return Some(t);
                }
            }
            None
        }
        Expr::If(i) => {
            let tail = i.then_branch.stmts.last().and_then(|s| match s {
                Stmt::Expr(e, _) => Some(e),
                _ => None,
            });
            if let Some(t) = tail.and_then(|e| infer_type(e, env, index, eval_helpers)) {
                return Some(t);
            }
            i.else_branch
                .as_ref()
                .and_then(|(_, e)| infer_type(e, env, index, eval_helpers))
        }
        _ => None,
    }
}

fn build_env_from_block(
    stmts: &[Stmt],
    seed: HashMap<String, String>,
    index: &GeoIndex,
    eval_helpers: bool,
) -> HashMap<String, String> {
    let mut env = seed;
    for _ in 0..3 {
        let mut changed = false;
        for stmt in stmts {
            let Stmt::Local(local) = stmt else {
                continue;
            };
            let Some(init) = &local.init else {
                continue;
            };
            let inferred = infer_type(&init.expr, &env, index, eval_helpers);
            match &local.pat {
                syn::Pat::Ident(pi) => {
                    if let Some(t) = inferred {
                        let name = pi.ident.to_string();
                        if env.get(&name) != Some(&t) {
                            env.insert(name, t);
                            changed = true;
                        }
                    }
                }
                syn::Pat::Type(pt) => {
                    if let (syn::Pat::Ident(pi), Some(t)) = (&*pt.pat, type_name(&pt.ty)) {
                        let name = pi.ident.to_string();
                        if env.get(&name) != Some(&t) {
                            env.insert(name, t);
                            changed = true;
                        }
                    }
                }
                _ => {}
            }
        }
        if !changed {
            break;
        }
    }
    env
}

fn method_part(key: &str) -> &str {
    key.rsplit(':').next().unwrap_or(key)
}

/// 纯构造/访问器/归一化等机械包装不进入“几何核心片段”，避免文档被噪声淹没。
fn is_trivial_snippet(key: &str) -> bool {
    matches!(
        method_part(key),
        "new"
            | "from_array"
            | "from_vec3c"
            | "from_vec3cs"
            | "from_matrix"
            | "normalize"
            | "p"
            | "q"
            | "x"
            | "y"
            | "z"
            | "a"
            | "b"
            | "c"
            | "d"
            | "e"
            | "f"
            | "lm"
            | "ln"
            | "xlm"
            | "xln"
            | "ddot_1"
            | "ddot_2"
            | "dots"
            | "lines"
            | "circles"
            | "c1"
            | "c2"
            | "c3"
    )
}

struct CallCollector<'a> {
    index: &'a GeoIndex,
    env: HashMap<String, String>,
    eval_helpers: bool,
    out: Vec<String>,
}

impl<'ast> Visit<'ast> for CallCollector<'_> {
    fn visit_expr_method_call(&mut self, i: &'ast ExprMethodCall) {
        let recv = infer_type(&i.receiver, &self.env, self.index, self.eval_helpers);
        let method = i.method.to_string();
        if let Some(recv_ty) = recv {
            let key = format!("{recv_ty}::{method}");
            if self.index.funcs.contains_key(&key) && !is_trivial_snippet(&key) {
                self.out.push(key);
            }
        }
        visit::visit_expr_method_call(self, i);
    }

    fn visit_expr_call(&mut self, i: &'ast ExprCall) {
        if let Expr::Path(path) = &*i.func {
            if let Some(key) = self.index.lookup_call_path(&path.path) {
                if !is_trivial_snippet(&key) {
                    self.out.push(key);
                }
            }
        }
        visit::visit_expr_call(self, i);
    }
}

fn collect_calls_in_expr(
    expr: &Expr,
    base_env: &HashMap<String, String>,
    index: &GeoIndex,
    eval_helpers: bool,
) -> Vec<String> {
    let env = match expr {
        Expr::Block(b) => {
            build_env_from_block(&b.block.stmts, base_env.clone(), index, eval_helpers)
        }
        _ => base_env.clone(),
    };
    let mut collector = CallCollector {
        index,
        env,
        eval_helpers,
        out: Vec::new(),
    };
    collector.visit_expr(expr);
    dedupe_preserve(collector.out)
}

fn collect_calls_in_block(
    block: &Block,
    base_env: &HashMap<String, String>,
    index: &GeoIndex,
) -> Vec<String> {
    let env = build_env_from_block(&block.stmts, base_env.clone(), index, false);
    let mut collector = CallCollector {
        index,
        env,
        eval_helpers: false,
        out: Vec::new(),
    };
    collector.visit_block(block);
    dedupe_preserve(collector.out)
}

fn dedupe_preserve(items: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        if seen.insert(item.clone()) {
            out.push(item);
        }
    }
    out
}

fn expand_cores(direct: &[String], index: &GeoIndex) -> Result<Vec<Snippet>, String> {
    let mut queue: VecDeque<(String, usize)> = direct.iter().map(|k| (k.clone(), 1)).collect();
    let mut seen = HashSet::new();
    let mut snippets = Vec::new();
    while let Some((key, depth)) = queue.pop_front() {
        if !seen.insert(key.clone()) {
            continue;
        }
        let Some(info) = index.funcs.get(&key) else {
            continue;
        };
        snippets.push(info.snippet.clone());
        if snippets.len() >= MAX_CORES {
            break;
        }
        if depth < MAX_CORE_DEPTH {
            let mut env = HashMap::new();
            if let Some(self_ty) = &info.self_ty {
                env.insert("self".to_owned(), self_ty.clone());
                env.insert("Self".to_owned(), self_ty.clone());
            }
            for (name, ty) in &info.params {
                if let Some(ty) = ty {
                    env.insert(name.clone(), ty.clone());
                }
            }
            let callees = collect_calls_in_block(&info.body, &env, index);
            for child in callees {
                queue.push_back((child, depth + 1));
            }
        }
    }
    Ok(snippets)
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn build_json(
    registry: &[(
        String,
        Vec<(String, String)>,
        Vec<RegistryIns>,
        String,
        String,
        String,
        String,
    )],
    rust_map: &BTreeMap<&'static str, RustInfo>,
) -> String {
    let mut out = String::new();
    out.push_str("{\n  \"registry\": [\n");
    for (idx, (name, outs, ins, az, ae, ez, ee)) in registry.iter().enumerate() {
        out.push_str("    {\n");
        let _ = writeln!(out, "      \"name\": {},", json_escape(name));
        out.push_str("      \"outputs\": [");
        for (j, (code, kind)) in outs.iter().enumerate() {
            if j > 0 {
                out.push_str(", ");
            }
            let _ = write!(
                out,
                "{{\"code\": {}, \"kind\": {}}}",
                json_escape(code),
                json_escape(kind)
            );
        }
        out.push_str("],\n      \"inputs\": [");
        for (j, inp) in ins.iter().enumerate() {
            if j > 0 {
                out.push_str(", ");
            }
            match inp.kind {
                "lit" => out.push_str("{\"kind\": \"lit\"}"),
                _ => {
                    let _ = write!(
                        out,
                        "{{\"kind\": \"ref\", \"type_code\": {}, \"kind_name\": {}}}",
                        json_escape(inp.type_code.unwrap_or("")),
                        json_escape(inp.kind_name.unwrap_or(""))
                    );
                }
            }
        }
        out.push_str("],\n");
        let _ = writeln!(
            out,
            "      \"aliases\": {{\"zh\": {}, \"en\": {}}},",
            json_escape(az),
            json_escape(ae)
        );
        let _ = writeln!(
            out,
            "      \"explain\": {{\"zh\": {}, \"en\": {}}}",
            json_escape(ez),
            json_escape(ee)
        );
        out.push_str("    }");
        if idx + 1 != registry.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  ],\n  \"rust\": {\n");
    let total = rust_map.len();
    for (idx, (name, info)) in rust_map.iter().enumerate() {
        out.push_str("    ");
        out.push_str(&json_escape(name));
        out.push_str(": {\n");
        let _ = writeln!(
            out,
            "      \"eval\": {{\"path\": {}, \"line\": {}, \"source\": {}}},",
            json_escape(&info.eval.path),
            info.eval.line,
            json_escape(&info.eval.source)
        );
        out.push_str("      \"cores\": [");
        for (j, core) in info.cores.iter().enumerate() {
            if j > 0 {
                out.push_str(", ");
            }
            let _ = write!(
                out,
                "{{\"path\": {}, \"line\": {}, \"item\": {}, \"signature\": {}, \"source\": {}}}",
                json_escape(&core.path),
                core.line,
                json_escape(&core.item),
                json_escape(&core.signature),
                json_escape(&core.source)
            );
        }
        out.push_str("]\n    }");
        if idx + 1 != total {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  }\n}\n");
    out
}
