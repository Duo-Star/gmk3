#!/usr/bin/env python3
"""Generate the shared GMK3 method catalog from Rust registry + editorial data.

Inputs:
  - Rust method registry and mechanical source snippets, exported by
    `cargo run --features dev-tools --bin gmk3-method-export`
  - data/methods/<canonical>.json (human/AI-editable documentation)

Outputs:
  - data/methods.catalog.json
  - src/bin/gmk3-cli/generated_method_catalog.rs (CLI-only compile-time data)

Usage:
  python3 tools/gen_method_catalog.py
  python3 tools/gen_method_catalog.py --check
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tempfile
import textwrap
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
METHODS_DIR = ROOT / "data" / "methods"
CATALOG_PATH = ROOT / "data" / "methods.catalog.json"
GENERATED_RS = ROOT / "src" / "bin" / "gmk3-cli" / "generated_method_catalog.rs"

CATEGORY_BY_CODE = {
    "b": "谓词方法",
    "d": "构造方法 · 点",
    "l": "构造方法 · 直线",
    "c": "构造方法 · 圆锥曲线",
    "dd": "构造方法 · 骈点与叉线",
    "x": "构造方法 · 骈点与叉线",
    "qd": "构造方法 · 合点与骈叉线",
    "dx": "构造方法 · 合点与骈叉线",
    "td": "构造方法 · 汆点、汆线与汆圆",
    "tl": "构造方法 · 汆点、汆线与汆圆",
    "tc": "构造方法 · 汆点、汆线与汆圆",
    "f": "实数方法",
}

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

GROUP_ORDER = {
    "构造方法 · 点": 2000,
    "构造方法 · 直线": 2100,
    "构造方法 · 圆锥曲线": 2200,
    "构造方法 · 骈点与叉线": 2300,
    "构造方法 · 合点与骈叉线": 2400,
    "构造方法 · 汆点、汆线与汆圆": 2500,
    "谓词方法": 2600,
    "实数方法": 2700,
}

CONCEPT_SLUGS = {
    "circular-points",
    "conic-sections",
    "cross-line",
    "du-cross-line",
    "du-dot",
    "line-foundation",
    "qu-dot",
    "tri-circle",
    "tri-dot",
    "tri-line",
    "composite-objects",
    "construction-methods",
}

COMPOSITE_CODES = {"dd", "qd", "x", "dx", "td", "tl", "tc"}
WIKI_BASE = "https://geomky.cloud/wiki/"

PLACEHOLDERS = {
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


def plain_math_text(value: str) -> str:
    value = value.replace("\\(", " ").replace("\\)", " ").replace("\\[", " ").replace("\\]", " ")
    value = re.sub(r"\\begin\{pmatrix\}(.*?)\\end\{pmatrix\}", r" \1 ", value, flags=re.S)
    for command in (
        "mathbb",
        "mathbf",
        "mathsf",
        "mathrm",
        "text",
        "operatorname",
        "mathcal",
        "boldsymbol",
    ):
        value = re.sub(r"\\" + command + r"\{([^{}]*)\}", r"\1", value)
    value = re.sub(r"\\[dt]?frac\{([^{}]*)\}\{([^{}]*)\}", r"\1/\2", value)
    replacements = {
        r"\times": "×",
        r"\neq": "≠",
        r"\approx": "≈",
        r"\cdot": "·",
        r"\le": "≤",
        r"\leq": "≤",
        r"\ge": "≥",
        r"\geq": "≥",
        r"\in": "∈",
        r"\propto": "∝",
        r"\infty": "∞",
        r"\to": "→",
        r"\ldots": "…",
        r"\dots": "…",
        r"\cap": "∩",
        r"\cup": "∪",
        r"\quad": " ",
        r"\qquad": " ",
        r"\,": " ",
        r"\;": " ",
        r"\!": "",
        r"\left": "",
        r"\right": "",
        r"\ ": " ",
        r"\\": " ",
    }
    for src, dst in replacements.items():
        value = value.replace(src, dst)
    value = re.sub(r"\\[A-Za-z]+", " ", value)
    value = value.replace("{", "").replace("}", "")
    value = re.sub(r"\^\s*", "^", value)
    value = re.sub(r"_\s*", "_", value)
    return value


def strip_tags(value: str) -> str:
    import html

    value = re.sub(r"<[^>]+>", " ", value)
    value = html.unescape(value)
    value = re.sub(r"\s+", " ", value)
    return value.strip()


def make_dsl(lines: list[str], view) -> str:
    out = "// gmk3 0.0.5\n[geometry]\n" + "\n".join(lines) + "\n"
    if view is not None:
        cx, cy, hh = view
        out += (
            "[views]\nactive 0\n"
            f"view mode=projective center={cx},{cy} half_height={hh} "
            "proj=1,0,0,0,1,0,0,0,1 grid=full axes=1 ticks=1 horizon=0\n"
        )
    return out


def parse_call_line(lines: list[str], name: str) -> str:
    for line in lines:
        code = line.split("#", 1)[0].strip()
        if f": {name} " in code or code.endswith(f": {name}"):
            return code
    raise SystemExit(f"demo for {name} does not contain its own method call")


def signature_text(name: str, inputs: list[dict], outputs: list[dict]) -> str:
    out_names = ["out"] if len(outputs) == 1 else [f"out{i}" for i in range(1, len(outputs) + 1)]
    args = []
    seen: dict[str, int] = {}
    for inp in inputs:
        base = PLACEHOLDERS["lit"] if inp["kind"] == "lit" else PLACEHOLDERS[inp["type_code"]]
        if base.isalpha():
            idx = seen.get(base, 0)
            seen[base] = idx + 1
            args.append(f"{base}{idx + 1}" if idx else base)
        else:
            args.append(base)
    return f"{' '.join(out_names)} : {name}" + (f" {' '.join(args)}" if args else "")


def load_editorial() -> dict[str, dict]:
    docs = {}
    if not METHODS_DIR.is_dir():
        raise SystemExit(f"missing methods directory: {METHODS_DIR}")
    for path in sorted(METHODS_DIR.glob("*.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        name = data.get("name")
        if name != path.stem:
            raise SystemExit(f"{path.name}: name {name!r} does not match filename")
        if name in docs:
            raise SystemExit(f"duplicate method doc: {name}")
        docs[name] = data
    return docs


def export_rust() -> dict:
    cmd = [
        "cargo",
        "run",
        "--quiet",
        "--locked",
        "--features",
        "dev-tools",
        "--bin",
        "gmk3-method-export",
    ]
    proc = subprocess.run(cmd, cwd=ROOT, text=True, capture_output=True)
    if proc.returncode != 0:
        sys.stderr.write(proc.stderr)
        raise SystemExit("gmk3-method-export failed")
    try:
        return json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        raise SystemExit(f"invalid export JSON: {exc}")


def validate_doc(name: str, doc: dict, registry_names: set[str], concept_slugs: set[str]) -> None:
    for field in ("title", "summary", "math"):
        if not isinstance(doc.get(field), str) or not doc[field].strip():
            raise SystemExit(f"{name}: missing/non-empty string field {field!r}")
    demo = doc.get("demo")
    if not isinstance(demo, list) or not demo or not all(isinstance(x, str) and x.strip() for x in demo):
        raise SystemExit(f"{name}: demo must be a non-empty string array")
    parse_call_line(demo, name)
    for field in ("notes", "related", "variants"):
        val = doc.get(field, [])
        if not isinstance(val, list) or not all(isinstance(x, str) for x in val):
            raise SystemExit(f"{name}: {field} must be a string array")
    for rel in doc.get("related", []):
        if rel not in registry_names and rel not in concept_slugs:
            raise SystemExit(f"{name}: related target {rel!r} is neither a registered method nor a concept")
    if "view" in doc:
        view = doc["view"]
        if not (isinstance(view, list) and len(view) == 3 and all(isinstance(v, (int, float)) for v in view)):
            raise SystemExit(f"{name}: view must be [center_x, center_y, half_height]")


def build_catalog(export: dict) -> dict:
    registry = {m["name"]: m for m in export["registry"]}
    if len(registry) != len(export["registry"]):
        raise SystemExit("duplicate names in Rust registry")
    editorial = load_editorial()
    rust_map = export["rust"]

    variant_to_canonical: dict[str, str] = {}
    for name, doc in editorial.items():
        for variant in doc.get("variants", []):
            if variant not in registry:
                raise SystemExit(f"{name}: variant {variant!r} is not in Rust registry")
            if variant in editorial:
                raise SystemExit(f"{name}: variant {variant!r} also has its own doc file")
            if variant in variant_to_canonical:
                raise SystemExit(f"variant {variant!r} claimed by multiple methods")
            variant_to_canonical[variant] = name

    canonical_names = set(editorial)
    expected_canonical = set(registry) - set(variant_to_canonical)
    if canonical_names != expected_canonical:
        missing = sorted(expected_canonical - canonical_names)
        extra = sorted(canonical_names - expected_canonical)
        raise SystemExit(f"canonical coverage mismatch: missing={missing} extra={extra}")
    if set(registry) - canonical_names - set(variant_to_canonical):
        raise SystemExit("uncovered Rust methods remain")
    if set(rust_map) != set(registry):
        raise SystemExit("rust export coverage mismatch")
    if "eval" not in rust_map[next(iter(registry))]:
        raise SystemExit("rust export missing eval data")

    concept_slugs = set(CONCEPT_SLUGS)
    concept_dir = ROOT / "site" / "wiki-src" / "entries"
    if concept_dir.is_dir():
        for path in concept_dir.glob("*.html"):
            if path.stem not in canonical_names:
                concept_slugs.add(path.stem)

    methods = []
    for name in sorted(editorial):
        doc = editorial[name]
        validate_doc(name, doc, set(registry), concept_slugs)
        reg = registry[name]
        outs = reg["outputs"]
        ins = reg["inputs"]
        out_code = outs[0]["code"]
        category = CATEGORY_BY_CODE[out_code]
        variants = doc.get("variants", [])
        variants = [v for v in variants if v]
        if out_code == "b":
            tags = ["谓词方法", OUT_KIND_ZH[out_code], reg["aliases"]["zh"]]
        elif out_code == "f":
            tags = ["实数方法", OUT_KIND_ZH[out_code], reg["aliases"]["zh"]]
        else:
            tags = ["构造方法", OUT_KIND_ZH[out_code], reg["aliases"]["zh"]]
            if out_code in COMPOSITE_CODES:
                tags.append("复生量")
        tags = list(dict.fromkeys(t for t in tags if t))
        demo = doc["demo"]
        example_dsl = make_dsl(demo, doc.get("view"))
        math_plain = plain_math_text(strip_tags(doc["math"]))
        notes = doc.get("notes", [])
        related = doc.get("related", [])
        variant_aliases = []
        for v in variants:
            vreg = registry[v]
            variant_aliases.extend([v, vreg["aliases"]["en"], vreg["aliases"]["zh"]])
        aliases_all = [name, reg["aliases"]["en"], reg["aliases"]["zh"]] + variants + variant_aliases
        aliases_all = list(dict.fromkeys(a for a in aliases_all if a))
        search_bits = [
            name,
            doc["title"],
            reg["aliases"]["zh"],
            reg["aliases"]["en"],
            *variants,
            *variant_aliases,
            doc["summary"],
            *notes,
            *demo,
            math_plain,
            reg["explain"]["zh"],
            reg["explain"]["en"],
            *related,
        ]
        search_text = " ".join(strip_tags(str(b)) for b in search_bits if str(b).strip())
        search_text = re.sub(r"\s+", " ", search_text).strip()

        rust = rust_map[name]
        methods.append(
            {
                "name": name,
                "title": doc["title"],
                "category": category,
                "order": GROUP_ORDER[category],
                "outputs": outs,
                "inputs": ins,
                "aliases": reg["aliases"],
                "explain": reg["explain"],
                "signature": signature_text(name, ins, outs),
                "summary": doc["summary"],
                "math": doc["math"],
                "demo": demo,
                "example_dsl": example_dsl,
                "notes": notes,
                "related": related,
                "variants": variants,
                "tags": tags,
                "page_aliases": aliases_all,
                "search_text": search_text,
                "wiki_url": f"{WIKI_BASE}{name}/",
                "rust": {
                    "eval": rust["eval"],
                    "cores": rust["cores"],
                },
            }
        )

    variants = []
    for name in sorted(variant_to_canonical):
        reg = registry[name]
        variants.append(
            {
                "name": name,
                "canonical": variant_to_canonical[name],
                "outputs": reg["outputs"],
                "inputs": reg["inputs"],
                "aliases": reg["aliases"],
                "explain": reg["explain"],
                "signature": signature_text(name, reg["inputs"], reg["outputs"]),
            }
        )

    methods.sort(key=lambda m: (m["order"], m["name"]))
    return {
        "schema": "gmk3.methods.catalog.v1",
        "generator": {"name": "gmk3-method-catalog", "version": 1},
        "canonical_count": len(methods),
        "registered_count": len(registry),
        "methods": methods,
        "variants": variants,
    }


def rust_string(s: str) -> str:
    out = ['"']
    for ch in s:
        if ch == '"':
            out.append('\\"')
        elif ch == "\\":
            out.append("\\\\")
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\r":
            out.append("\\r")
        elif ch == "\t":
            out.append("\\t")
        elif ord(ch) < 0x20:
            out.append(f"\\u{{{ord(ch):x}}}")
        else:
            out.append(ch)
    out.append('"')
    return "".join(out)


def render_rust(catalog: dict) -> str:
    lines = [
        "// 由 tools/gen_method_catalog.py 自动生成，请勿手动修改。",
        "// 输入：Rust 方法注册表 + data/methods/*.json；重新生成：",
        "//   python3 tools/gen_method_catalog.py",
        "",
        "use super::search::{CatalogInput, CatalogMethod, CatalogVariant, RustCore};",
        "",
        "#[rustfmt::skip]",
        "pub static CATALOG: &[CatalogMethod] = &[",
    ]
    for m in catalog["methods"]:
        lines.append("    CatalogMethod {")
        lines.append(f"        name: {rust_string(m['name'])},")
        lines.append(f"        title: {rust_string(m['title'])},")
        lines.append(f"        category: {rust_string(m['category'])},")
        lines.append(f"        summary: {rust_string(m['summary'])},")
        lines.append(f"        signature: {rust_string(m['signature'])},")
        lines.append(f"        aliases_zh: {rust_string(m['aliases']['zh'])},")
        lines.append(f"        aliases_en: {rust_string(m['aliases']['en'])},")
        lines.append(f"        explain_zh: {rust_string(m['explain']['zh'])},")
        lines.append(f"        explain_en: {rust_string(m['explain']['en'])},")
        lines.append("        outputs: &[")
        for out in m["outputs"]:
            lines.append(
                f"            ({rust_string(out['code'])}, {rust_string(out['kind'])}),"
            )
        lines.append("        ],")
        lines.append("        inputs: &[")
        for inp in m["inputs"]:
            if inp["kind"] == "lit":
                lines.append("            CatalogInput::Lit,")
            else:
                lines.append(
                    "            CatalogInput::Ref("
                    f"{rust_string(inp['type_code'])}, {rust_string(inp['kind_name'])}),"
                )
        lines.append("        ],")
        lines.append("        tags: &[")
        for tag in m["tags"]:
            lines.append(f"            {rust_string(tag)},")
        lines.append("        ],")
        lines.append("        related: &[")
        for rel in m["related"]:
            lines.append(f"            {rust_string(rel)},")
        lines.append("        ],")
        lines.append("        variants: &[")
        for v in m["variants"]:
            lines.append(f"            {rust_string(v)},")
        lines.append("        ],")
        lines.append(f"        math: {rust_string(m['math'])},")
        lines.append(f"        example_dsl: {rust_string(m['example_dsl'])},")
        lines.append("        notes: &[")
        for note in m["notes"]:
            lines.append(f"            {rust_string(note)},")
        lines.append("        ],")
        lines.append(f"        search_text: {rust_string(m['search_text'])},")
        lines.append(f"        wiki_url: {rust_string(m['wiki_url'])},")
        lines.append(f"        rust_eval_path: {rust_string(m['rust']['eval']['path'])},")
        lines.append(f"        rust_eval_line: {m['rust']['eval']['line']},")
        lines.append(f"        rust_eval_source: {rust_string(m['rust']['eval']['source'])},")
        lines.append("        rust_cores: &[")
        for core in m["rust"]["cores"]:
            lines.append("            RustCore {")
            lines.append(f"                path: {rust_string(core['path'])},")
            lines.append(f"                line: {core['line']},")
            lines.append(f"                item: {rust_string(core['item'])},")
            lines.append(f"                signature: {rust_string(core['signature'])},")
            lines.append(f"                source: {rust_string(core['source'])},")
            lines.append("            },")
        lines.append("        ],")
        lines.append("    },")
    lines.append("];")
    lines.append("")
    lines.append("#[rustfmt::skip]")
    lines.append("pub static VARIANTS: &[CatalogVariant] = &[")
    for v in catalog["variants"]:
        lines.append("    CatalogVariant {")
        lines.append(f"        name: {rust_string(v['name'])},")
        lines.append(f"        canonical: {rust_string(v['canonical'])},")
        lines.append(f"        aliases_zh: {rust_string(v['aliases']['zh'])},")
        lines.append(f"        aliases_en: {rust_string(v['aliases']['en'])},")
        lines.append(f"        explain_zh: {rust_string(v['explain']['zh'])},")
        lines.append(f"        explain_en: {rust_string(v['explain']['en'])},")
        lines.append(f"        signature: {rust_string(v['signature'])},")
        lines.append("        outputs: &[")
        for out in v["outputs"]:
            lines.append(
                f"            ({rust_string(out['code'])}, {rust_string(out['kind'])}),"
            )
        lines.append("        ],")
        lines.append("        inputs: &[")
        for inp in v["inputs"]:
            if inp["kind"] == "lit":
                lines.append("            CatalogInput::Lit,")
            else:
                lines.append(
                    "            CatalogInput::Ref("
                    f"{rust_string(inp['type_code'])}, {rust_string(inp['kind_name'])}),"
                )
        lines.append("        ],")
        lines.append("    },")
    lines.append("];")
    lines.append("")
    return "\n".join(lines)


def write_or_check(path: Path, content: str, check: bool) -> bool:
    old = path.read_text(encoding="utf-8") if path.exists() else None
    if old == content:
        return True
    if check:
        print(f"out of date: {path.relative_to(ROOT)}", file=sys.stderr)
        return False
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")
    print(f"wrote {path.relative_to(ROOT)}")
    return True


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true", help="check generated files are up to date")
    args = parser.parse_args()

    export = export_rust()
    catalog = build_catalog(export)
    catalog_json = json.dumps(catalog, ensure_ascii=False, indent=2) + "\n"
    rust_src = render_rust(catalog)
    ok = write_or_check(CATALOG_PATH, catalog_json, args.check)
    ok = write_or_check(GENERATED_RS, rust_src, args.check) and ok
    if args.check:
        if not ok:
            raise SystemExit(1)
        print(
            f"method catalog up to date: {catalog['canonical_count']} canonical, "
            f"{len(catalog['variants'])} variants"
        )
    else:
        print(
            f"catalog: {catalog['canonical_count']} canonical, "
            f"{len(catalog['variants'])} variants"
        )


if __name__ == "__main__":
    main()
