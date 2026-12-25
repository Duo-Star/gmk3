#!/usr/bin/env python3
"""Generate GMK3 construction-method wiki entries from the shared method catalog.

Source of truth:
  - Rust method registry + mechanical Rust snippets (exported by
    tools/gen_method_catalog.py)
  - data/methods/<canonical>.json editorial content

Merged catalog: data/methods.catalog.json
Run: python3 tools/gen_method_catalog.py  (only when methods/source/docs changed)
Then: python3 scripts/gen_method_wiki.py
Then: python3 scripts/build_wiki.py
"""
from __future__ import annotations

import html
import json
import re
import sys
import textwrap
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
ROOT = SCRIPTS.parent
REPO = ROOT.parent
ENTRIES = ROOT / "wiki-src" / "entries"
CATALOG_PATH = REPO / "data" / "methods.catalog.json"

if not CATALOG_PATH.is_file():
    raise SystemExit(f"missing method catalog: {CATALOG_PATH} (run tools/gen_method_catalog.py)")
CATALOG = json.loads(CATALOG_PATH.read_text(encoding="utf-8"))
METHODS = {m["name"]: m for m in CATALOG["methods"]}
VARIANTS = {v["name"]: v for v in CATALOG["variants"]}
CANONICAL = list(METHODS)
META = {}
for _m in CATALOG["methods"]:
    _kinds = {o["kind"] for o in _m["outputs"]}
    META[_m["name"]] = {
        "name": _m["name"],
        "outputs": _m["outputs"],
        "inputs": _m["inputs"],
        "aliases": _m["aliases"],
        "explain": _m["explain"],
        "rust": _m["rust"],
    }

UPDATED = "2026-12-19"
GITHUB = "https://github.com/Duo-Star/gmk3/blob/master/"

LINK_CONCEPT = {
    "c": "conic-sections",
    "dd": "du-dot",
    "x": "cross-line",
    "qd": "qu-dot",
    "dx": "du-cross-line",
    "td": "tri-dot",
    "tl": "tri-line",
    "tc": "tri-circle",
}
CONCEPT_TITLES = {
    "circular-points": "虚圆点",
    "composite-objects": "复生量总览",
    "conic-sections": "圆锥曲线",
    "construction-methods": "GMK3 构造方法总览",
    "cross-line": "叉线",
    "du-cross-line": "骈叉线",
    "du-dot": "骈点",
    "line-foundation": "直线基础",
    "qu-dot": "合点",
    "tri-circle": "汆圆",
    "tri-dot": "汆点",
    "tri-line": "汆线",
}


def esc(s: str, attr: bool = False) -> str:
    return html.escape(s, quote=attr)


def clean_code(text: str) -> str:
    lines = text.rstrip("\n").splitlines()
    if len(lines) <= 1:
        return text.strip()
    tail = textwrap.dedent("\n".join(lines[1:]))
    return lines[0].rstrip() + "\n" + tail


def truncate_code(code: str, limit: int = 72) -> tuple[str, bool]:
    lines = code.splitlines()
    if len(lines) <= limit:
        return code, False
    return "\n".join(lines[:limit]) + "\n// …（完整实现见上方源码链接）", True


def call_line(entry: dict) -> str:
    name = entry["name"]
    for line in entry["demo"]:
        code = line.split("#", 1)[0].strip()
        if f": {name} " in code or code.endswith(f": {name}"):
            return code
    raise SystemExit(f"demo for {name} does not contain its own method call")


def signature_section(entry: dict) -> str:
    name = entry["name"]
    ins = entry["inputs"]
    outs = entry["outputs"]
    out_names = ["out"] if len(outs) == 1 else [f"out{i}" for i in range(1, len(outs) + 1)]
    placeholders = {
        "lit": "0",
        "b": "B",
        "d": "P",
        "l": "l",
        "c": "C",
        "dd": "DD",
        "qd": "QD",
        "x": "X",
        "dx": "DX",
        "td": "TD",
        "tl": "TL",
        "tc": "TC",
    }
    args = []
    seen: dict[str, int] = {}
    for inp in ins:
        base = placeholders["lit"] if inp["kind"] == "lit" else placeholders[inp["type_code"]]
        if base.isalpha():
            idx = seen.get(base, 0)
            seen[base] = idx + 1
            args.append(f"{base}{idx + 1}" if idx else base)
        else:
            args.append(base)
    sig_line = f"{' '.join(out_names)} : {name}" + (f" {' '.join(args)}" if args else "")
    out_desc = "、".join(f"<code>{esc(OUT_KIND_ZH[o['code']])}</code>" for o in outs)
    in_desc = "、".join(
        f"<code>{esc('实数（f64）' if i['kind'] == 'lit' else OUT_KIND_ZH.get(i['type_code'], i['type_code']))}</code>"
        for i in ins
    ) or "无"
    variant_html = ""
    variants = entry.get("variants", [])
    if variants:
        items = []
        for vname in variants:
            vm = VARIANTS[vname]
            vi = "、".join(
                "实数（f64）" if i["kind"] == "lit" else OUT_KIND_ZH.get(i["type_code"], i["type_code"])
                for i in vm["inputs"]
            )
            same_order = [
                (i["kind"], i.get("type_code")) for i in vm["inputs"]
            ] == [(i["kind"], i.get("type_code")) for i in ins]
            items.append(
                f"<li><code>{esc(vname)}</code>（实参类型：{esc(vi)}）与主方法等价"
                + ("，参数顺序相反" if not same_order else "，历史同义名")
                + "。</li>"
            )
        variant_html = "<p>等价写法：</p>\n<ul>\n" + "\n".join(items) + "\n</ul>\n"
    return f"""<p>规范签名：<code>{esc(name)}</code>，输出 {out_desc}；输入 {in_desc}。</p>
<pre><code class="language-gmk3">{esc(sig_line)}</code></pre>
<p>示例中的实际调用行：</p>
<pre><code class="language-gmk3">{esc(call_line(entry))}</code></pre>
{variant_html}"""


def rust_section(entry: dict) -> str:
    rust = entry["rust"]
    eval_code = clean_code(rust["eval"]["source"])
    parts = [
        '<p>接口注册（<a href="https://github.com/Duo-Star/gmk3/blob/master/src/monkey/method.rs" rel="noopener">'
        "<code>src/monkey/method.rs</code></a>）：</p>",
        f'<pre><code class="language-rust">{esc(eval_code)}</code></pre>',
    ]
    if rust["cores"]:
        parts.append("<p>几何内核计算片段：</p>")
        for core in rust["cores"]:
            code = clean_code(core["source"])
            code, truncated = truncate_code(code)
            link = GITHUB + core["path"] + f"#L{core['line']}"
            parts.append(
                f'<p><a href="{esc(link, True)}" rel="noopener"><code>{esc(core["path"])}:{core["line"]}</code></a></p>'
            )
            parts.append(f'<pre><code class="language-rust">{esc(code)}</code></pre>')
    return "\n".join(parts)


OUT_KIND_ZH = {
    "b": "布尔",
    "d": "点",
    "l": "直线",
    "c": "圆锥曲线",
    "dd": "骈点",
    "x": "叉线",
    "qd": "合点",
    "dx": "骈叉线",
    "td": "汆点",
    "tl": "汆线",
    "tc": "汆圆",
    "f": "实数（f64）",
}


def entry_html(entry: dict) -> str:
    name = entry["name"]
    kind = entry["outputs"][0]["code"]
    category = entry["category"]
    out_kind = OUT_KIND_ZH[kind]
    full_title = f'{entry["title"]} · {name}'
    aliases = [a.strip().replace(",", " ") for a in entry.get("page_aliases", [name]) if a.strip()]
    tags = entry.get("tags", ["构造方法", out_kind, entry["aliases"]["zh"]])
    related = []
    concept = LINK_CONCEPT.get(kind)
    if concept:
        related.append(concept)
    related.append("construction-methods")
    for r in entry.get("related", []):
        if r in CONCEPT_TITLES or r in METHODS:
            related.append(r)
    related = list(dict.fromkeys(r for r in related if r in CONCEPT_TITLES or r in METHODS))
    dsl = entry["example_dsl"]
    notes_items = [f"<li>{note}</li>" for note in entry.get("notes", [])]
    notes_html = "<ul>\n" + "\n".join(notes_items) + "\n</ul>\n" if notes_items else ""
    if kind == "b" and any(inp["kind_name"] == "Bool" for inp in entry["inputs"]):
        standard_note = (
            '<p class="wiki-note">布尔运算约定：结果为布尔对象（telescope 图标显示 T / F），'
            "不参与画布绘制与拾取；输入与输出按经典二值逻辑真值表计算。</p>"
        )
    elif kind == "b":
        standard_note = (
            '<p class="wiki-note">谓词约定：结果为布尔对象（telescope 图标显示 T / F），'
            "不参与画布绘制与拾取；DSL 谓词使用固定容差 \\(10^{-9}\\)。"
            "零对象、退化、无穷远与复对象不会让判定报错，而是按各谓词定义返回真或假。</p>"
        )
    else:
        standard_note = (
            '<p class="wiki-note">全函数约定：退化、重合、无穷远与复系数输入不会让构造“失败”，'
            "而是产生零对象或退化对象；它们不参与绘制/拾取，但可继续作为下游实参。"
            "复合对象中只要有一个分量非实，整个对象就默认不绘制。</p>"
        )
    embed_title = f'{entry["title"]} {name} 交互示例'
    body = f"""<p><strong>{esc(entry["title"])}</strong>（<code>{esc(name)}</code>）：{esc(entry["summary"])}</p>

<h2 id="principle">数学原理与模型</h2>
{entry["math"]}

<h2 id="dsl">DSL 写法</h2>
{signature_section(entry)}

<h2 id="example">交互示例</h2>
<p>下面是一份完整可运行的 <code>.gmk3</code> 文档。下方 iframe 通过 <code>postMessage</code> 接收同一份 DSL，直接显示交互画布；可拖动带颜色的自由点观察构造变化。</p>
<pre><code class="language-gmk3">{esc(dsl)}</code></pre>
<gmk3-embed title="{esc(embed_title, True)}">
{dsl}</gmk3-embed>

<h2 id="rust">Rust 计算源码</h2>
{rust_section(entry)}

<h2 id="caveats">退化与数值注意</h2>
{notes_html}{standard_note}"""

    front = [
        "---",
        f"title: {full_title}",
        f"slug: {name}",
        f"category: {category}",
        f"aliases: {', '.join(aliases)}",
        f"tags: {', '.join(tags)}",
        f"summary: {entry['summary']}",
        f"updated: {UPDATED}",
        f"order: {entry['order']}",
        f"related: {', '.join(related)}",
        "---",
    ]
    return "\n".join(front) + "\n" + body + "\n"


def overview_html(entries: list[dict]) -> str:
    by_cat: dict[str, list[dict]] = {}
    for entry in entries:
        by_cat.setdefault(entry["category"], []).append(entry)
    concept_links = [
        ("composite-objects", "复生量总览", "骈点、合点、叉线、骈叉线、汆点、汆线与汆圆的统一模型。"),
        ("du-dot", "骈点 DuDot", "两个无序点的整体：直线∩圆锥曲线、焦点对等。"),
        ("cross-line", "叉线 CrossLine", "两条无序直线的整体，与骈点对偶。"),
        ("qu-dot", "合点 QuDot", "两个骈点的配对；心点、衍点、衍线与配对约定。"),
        ("du-cross-line", "骈叉线 DuCrossLine", "一对叉线，与合点对偶。"),
        ("tri-dot", "汆点 TriDot", "三个点的无序集合：三角形及四心、内切圆、九点圆等。"),
        ("tri-line", "汆线 TriLine", "三条直线的无序集合，与汆点对偶。"),
        ("tri-circle", "汆圆 TriCircle", "三个（广义）圆的复合对象。"),
    ]
    concepts = "\n".join(
        f'<li><a href="../{slug}/"><strong>{esc(title)}</strong></a>：{esc(desc)}</li>'
        for slug, title, desc in concept_links
    )
    sections = []
    for cat in sorted(by_cat, key=lambda c: by_cat[c][0]["order"]):
        items = sorted(by_cat[cat], key=lambda e: e["name"])
        rows = "\n".join(
            f'<tr><td><a href="../{esc(e["name"])}/"><code>{esc(e["name"])}</code></a></td>'
            f'<td>{esc(e["title"])}</td><td>{esc(e["aliases"]["zh"])}</td>'
            f'<td>{esc(e["summary"])}</td></tr>'
            for e in items
        )
        sections.append(
            f'<h2 id="{esc(cat)}">{esc(cat)} <span class="muted">（{len(items)} 个）</span></h2>\n'
            '<div class="wiki-table-wrap"><table class="wiki-table">\n'
            "<thead><tr><th>方法</th><th>名称</th><th>界面别名</th><th>摘要</th></tr></thead>\n"
            f"<tbody>\n{rows}\n</tbody>\n</table></div>"
        )
    body = (
        "<p>本页按输出类型汇总 GMK3 的全部注册方法（构造 / 谓词 / 实数（f64））：每个独立语义对应一个条目，"
        "同义名与参数顺序变体写在对应条目中。全部 <code>.gmk3</code> 示例均可直接粘贴进"
        "代码页运行，并在条目内通过 iframe 实时显示。</p>\n"
        "<h2 id=\"concepts\">复生量与相关概念</h2>\n"
        f"<ul>\n{concepts}\n</ul>\n"
        + "\n".join(sections)
    )
    front = f"""---
title: GMK3 构造方法总览
slug: construction-methods
category: 导航
aliases: 构造方法, 方法参考, 几何构造, construction methods
tags: 导航, 构造方法, GMK3
summary: 按输出类型汇总 GMK3 的全部构造方法及其数学原理、DSL 写法、交互示例与 Rust 源码片段。
updated: {UPDATED}
order: 10
related: circular-points, composite-objects, conic-sections, du-dot, qu-dot, cross-line, du-cross-line, tri-dot, tri-line, tri-circle
---
"""
    return front + body + "\n"


def cleanup_stale_generated_entries(current_names: set[str]) -> int:
    """删除已不在共享目录中的旧生成方法条目（概念条目保留）。"""
    removed = 0
    for path in sorted(ENTRIES.glob("*.html")):
        if path.stem in current_names or path.stem == "construction-methods":
            continue
        text = path.read_text(encoding="utf-8")
        m = re.search(r"^category:\s*(.+)$", text, flags=re.M)
        category = m.group(1).strip() if m else ""
        if (
            category.startswith("构造方法")
            or category.startswith("谓词方法")
            or category.startswith("实数方法")
        ):
            path.unlink()
            removed += 1
    return removed


def main() -> None:
    entries = CATALOG["methods"]
    names = [e["name"] for e in entries]
    if len(names) != len(set(names)):
        raise SystemExit("duplicate method entries")
    if set(names) != set(CANONICAL):
        raise SystemExit("method catalog coverage mismatch")
    ENTRIES.mkdir(parents=True, exist_ok=True)
    for entry in entries:
        (ENTRIES / f'{entry["name"]}.html').write_text(entry_html(entry), encoding="utf-8")
    (ENTRIES / "construction-methods.html").write_text(overview_html(entries), encoding="utf-8")
    removed = cleanup_stale_generated_entries(set(names))
    extra = f" (removed {removed} stale)" if removed else ""
    print(f"generated {len(entries)} method entries + construction-methods.html{extra}")


if __name__ == "__main__":
    main()
