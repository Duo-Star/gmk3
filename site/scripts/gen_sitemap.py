#!/usr/bin/env python3
"""Generate site/sitemap.xml and refresh the wiki section of site/llms.txt.

Scans built public HTML pages under site/:
  - excludes internal directories (doc, scripts, wiki-src, dist, .vercel, assets)
  - excludes noindex / meta-refresh redirect pages (history redirects, wiki search)
  - derives canonical URLs and zh-CN/en/x-default hreflang alternates from each page
  - uses the latest "最后更新 / Last updated / updated" date on each page as lastmod
  - includes all wiki entry pages (144) + wiki index + main zh/en pages

Also keeps the `## GeoMKY Wiki (Chinese)` section of llms.txt synchronized with
wiki-src/entries front matter, and verifies robots.txt declares the sitemap.

Usage:
  python3 scripts/gen_sitemap.py
  python3 scripts/gen_sitemap.py --check
  python3 scripts/gen_sitemap.py --date 2026-12-20
"""
from __future__ import annotations

import argparse
import datetime as _dt
import html
import re
import sys
from pathlib import Path

SITE = Path(__file__).resolve().parent.parent
SITEMAP = SITE / "sitemap.xml"
ROBOTS = SITE / "robots.txt"
LLMS = SITE / "llms.txt"
WIKI_ENTRIES = SITE / "wiki-src" / "entries"
ORIGIN = "https://geomky.cloud"
SKIP_DIRS = {"doc", "scripts", "wiki-src", "dist", ".vercel", "assets", "node_modules"}


def parse_front_matter(path: Path) -> dict[str, str]:
    raw = path.read_text(encoding="utf-8")
    m = re.match(r"^---\s*\n(.*?)\n---\s*\n", raw, re.S)
    if not m:
        raise SystemExit(f"missing front matter: {path}")
    meta: dict[str, str] = {}
    for line in m.group(1).splitlines():
        key, sep, value = line.partition(":")
        if sep:
            meta[key.strip()] = value.strip()
    return meta


def clean_text(value: str) -> str:
    value = re.sub(r"<[^>]+>", " ", value)
    value = html.unescape(value)
    return re.sub(r"\s+", " ", value).strip()


def page_rel(p: Path) -> str:
    rel = p.parent.relative_to(SITE).as_posix()
    return "" if rel == "." else rel


def page_url(rel: str) -> str:
    return f"{ORIGIN}/{rel}/" if rel else f"{ORIGIN}/"


def is_noindex(text: str) -> bool:
    if re.search(r'<meta[^>]+name="robots"[^>]+content="[^"]*noindex', text, re.I):
        return True
    if re.search(r'<meta[^>]+http-equiv="refresh"', text, re.I):
        return True
    return False


def extract_alternates(text: str) -> list[tuple[str, str]]:
    out: list[tuple[str, str]] = []
    for tag in re.findall(r"<link\b[^>]*>", text, re.I):
        if not re.search(r'rel="alternate"', tag, re.I):
            continue
        hm = re.search(r'hreflang="([^"]+)"', tag, re.I)
        hm2 = re.search(r'href="([^"]+)"', tag, re.I)
        if hm and hm2:
            item = (hm.group(1), hm2.group(1))
            if item not in out:
                out.append(item)
    order = {"zh-CN": 0, "en": 1, "x-default": 2}
    out.sort(key=lambda x: (order.get(x[0], 99), x[0], x[1]))
    return out


def extract_canonical(text: str) -> str | None:
    m = re.search(r'<link\b[^>]*rel="canonical"[^>]*>', text, re.I)
    if not m:
        return None
    hm = re.search(r'href="([^"]+)"', m.group(0), re.I)
    return hm.group(1) if hm else None


def extract_lastmod(text: str) -> str | None:
    dates = re.findall(
        r"(?:最后更新|Last updated|Last Updated|updated)\s*[：:]\s*(\d{4}-\d{2}-\d{2})",
        text,
    )
    return max(dates) if dates else None


def priority_for(rel: str) -> tuple[str, float]:
    if rel in ("", "en"):
        return "monthly", 1.0
    if rel in ("gmk3_doc", "en/gmk3_doc"):
        return "monthly", 0.9
    if rel in ("examples", "en/examples"):
        return "monthly", 0.9
    if rel.startswith("examples/") or rel.startswith("en/examples/"):
        return "monthly", 0.7
    if rel in ("gallery", "en/gallery"):
        return "monthly", 0.8
    if rel == "wiki":
        return "weekly", 0.8
    if rel.startswith("wiki/"):
        return "monthly", 0.7
    return "monthly", 0.6


def main_order_key(rel: str) -> tuple:
    is_en = rel == "en" or rel.startswith("en/")
    base = rel[3:] if is_en else rel
    if base == "":
        group = 0
    elif base == "gmk3_doc":
        group = 1
    elif base == "examples":
        group = 2
    elif base.startswith("examples/"):
        group = 3
    elif base == "gallery":
        group = 4
    else:
        group = 5
    return (group, base, 1 if is_en else 0)


def collect_pages() -> tuple[list[dict], int]:
    pages: list[dict] = []
    skipped = 0
    all_dates: list[str] = []
    for p in sorted(SITE.rglob("index.html")):
        if any(part in SKIP_DIRS for part in p.parts):
            continue
        text = p.read_text(encoding="utf-8")
        if is_noindex(text):
            skipped += 1
            continue
        rel = page_rel(p)
        expected = page_url(rel)
        canonical = extract_canonical(text)
        if canonical != expected:
            raise SystemExit(f"{p}: canonical {canonical!r} != expected {expected!r}")
        alternates = extract_alternates(text)
        lastmod = extract_lastmod(text)
        if lastmod:
            all_dates.append(lastmod)
        pages.append(
            {
                "rel": rel,
                "loc": canonical,
                "alternates": alternates,
                "lastmod": lastmod,
                "is_wiki": rel == "wiki" or rel.startswith("wiki/"),
            }
        )
    fallback = max(all_dates) if all_dates else _dt.date.today().isoformat()
    for page in pages:
        page["lastmod"] = page["lastmod"] or fallback
    return pages, skipped


def render_sitemap(pages: list[dict], date_override: str | None) -> str:
    main_pages = [p for p in pages if not p["is_wiki"]]
    wiki_pages = [p for p in pages if p["is_wiki"]]
    main_pages.sort(key=lambda p: main_order_key(p["rel"]))
    wiki_pages.sort(key=lambda p: (0 if p["rel"] == "wiki" else 1, p["rel"]))
    ordered = main_pages + wiki_pages

    lines = [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">',
    ]
    for page in ordered:
        changefreq, priority = priority_for(page["rel"])
        lastmod = date_override or page["lastmod"]
        lines.extend(
            [
                "  <url>",
                f"    <loc>{html.escape(page['loc'], quote=False)}</loc>",
            ]
        )
        for hreflang, href in page["alternates"]:
            lines.append(
                f'    <xhtml:link rel="alternate" hreflang="{html.escape(hreflang, quote=True)}" '
                f'href="{html.escape(href, quote=True)}"/>'
            )
        lines.extend(
            [
                f"    <lastmod>{html.escape(lastmod, quote=False)}</lastmod>",
                f"    <changefreq>{changefreq}</changefreq>",
                f"    <priority>{priority:.1f}</priority>",
                "  </url>",
            ]
        )
    lines.append("</urlset>")
    return "\n".join(lines) + "\n"


def render_wiki_llms_section() -> str:
    entries = []
    for path in sorted(WIKI_ENTRIES.glob("*.html")):
        meta = parse_front_matter(path)
        slug = meta.get("slug") or path.stem
        title = meta.get("title") or slug
        summary = clean_text(meta.get("summary", ""))
        try:
            order = int(meta.get("order", "100"))
        except ValueError:
            order = 100
        entries.append((order, slug, title, summary))
    entries.sort(key=lambda e: (e[0], e[1]))
    lines = [
        "## GeoMKY Wiki (Chinese)",
        "",
        f"- [维基首页]({ORIGIN}/wiki/): 可搜索资料库，当前收录 {len(entries)} 个中文条目（4 个基础概念、复生量概念、总览与 134 个构造方法、24 个实数（f64）方法及 74 个谓词与布尔运算方法条目）。",
        f"- [搜索]({ORIGIN}/wiki/search/): 客户端全文搜索入口（标题、摘要、标签、小标题与正文）。",
    ]
    for _, slug, title, summary in entries:
        if summary:
            lines.append(f"- [{title}]({ORIGIN}/wiki/{slug}/): {summary}")
        else:
            lines.append(f"- [{title}]({ORIGIN}/wiki/{slug}/)")
    return "\n".join(lines) + "\n"


def sync_llms() -> tuple[str | None, str]:
    text = LLMS.read_text(encoding="utf-8")
    marker = "## GeoMKY Wiki (Chinese)\n"
    start = text.find(marker)
    if start < 0:
        raise SystemExit("llms.txt: missing '## GeoMKY Wiki (Chinese)' section")
    body_start = start + len(marker)
    next_header = text.find("\n## ", body_start)
    if next_header < 0:
        raise SystemExit("llms.txt: missing next section after wiki section")
    section = render_wiki_llms_section()
    new_text = text[:start] + section + text[next_header:]
    return (text if new_text == text else new_text), text


def check_robots() -> None:
    text = ROBOTS.read_text(encoding="utf-8")
    if "Sitemap: https://geomky.cloud/sitemap.xml" not in text:
        raise SystemExit("robots.txt: missing Sitemap declaration")
    if "Allow: /" not in text:
        raise SystemExit("robots.txt: missing Allow: / rule")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true", help="fail if generated files differ")
    ap.add_argument("--date", help="override lastmod (YYYY-MM-DD)")
    args = ap.parse_args()
    if args.date and not re.match(r"^\d{4}-\d{2}-\d{2}$", args.date):
        raise SystemExit(f"invalid --date: {args.date}")

    check_robots()
    pages, skipped = collect_pages()
    sitemap_text = render_sitemap(pages, args.date)
    llms_text, llms_old = sync_llms()

    changed = []
    old_sitemap = SITEMAP.read_text(encoding="utf-8") if SITEMAP.exists() else ""
    if old_sitemap != sitemap_text:
        changed.append("sitemap.xml")
    if llms_old != llms_text:
        changed.append("llms.txt")

    if args.check:
        if changed:
            print(f"out of date: {', '.join(changed)}", file=sys.stderr)
            raise SystemExit(1)
        print(
            f"discovery indexes up to date: {len(pages)} sitemap URLs, "
            f"{skipped} excluded noindex/redirect pages, robots OK"
        )
        return

    SITEMAP.write_text(sitemap_text, encoding="utf-8")
    LLMS.write_text(llms_text, encoding="utf-8")
    print(
        f"wrote sitemap.xml: {len(pages)} URLs ({skipped} excluded noindex/redirect pages); "
        f"updated llms.txt wiki section"
    )


if __name__ == "__main__":
    main()
