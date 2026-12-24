#!/usr/bin/env python3
"""Generate representative + per-geometry example screenshots via the gmk3 CLI.

For every `examples/*.gmk3`:
  - run `gmk3-cli solve` to enumerate geometries and views;
  - pick one active/primary view per geometry (the geometry's `views.active`,
    falling back to view 0);
  - render each geometry twice via `gmk3-cli render` (gruvbox-day / gruvbox-night PNG)
    and optimize to `site/assets/examples/<slug>/geometry-<index>-<theme>.webp`;
  - mark the document's active geometry (or first geometry) as the example's
    main representative image;
  - write `site/assets/examples/manifest.json` for site/docs tooling.

Usage:
  cargo build --bin gmk3-cli
  python3 site/scripts/gen_example_images.py
  python3 site/scripts/gen_example_images.py --size 960x540@1
"""
from __future__ import annotations

import argparse
import io
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

try:
    from PIL import Image
except ImportError as exc:  # pragma: no cover
    raise SystemExit("需要 Pillow 将 CLI 输出的 PNG 优化为 WebP：pip install pillow") from exc

SITE = Path(__file__).resolve().parent.parent
REPO = SITE.parent
EXAMPLES_DIR = REPO / "examples"
OUT_DIR = SITE / "assets" / "examples"
DEFAULT_SIZE = "960x540@1"
THEMES = [
    ("day", "gruvbox-day"),
    ("night", "gruvbox-night"),
]
WEBP_QUALITY = 82


def resolve_bin(arg: str | None) -> Path:
    candidates = []
    if arg:
        candidates.append(Path(arg))
    env_bin = os.environ.get("GMK3_BIN")
    if env_bin:
        candidates.append(Path(env_bin))
    candidates.extend(
        [
            REPO / "target" / "debug" / "gmk3-cli",
            REPO / "target" / "release" / "gmk3-cli",
        ]
    )
    for cand in candidates:
        if cand.is_file() and os.access(cand, os.X_OK):
            return cand
    raise SystemExit(
        "找不到 gmk3-cli CLI；先运行 `cargo build --bin gmk3-cli`，或用 --bin / GMK3_BIN 指定路径"
    )


def parse_size(size: str) -> tuple[int, int, float]:
    dims = size
    scale = 1.0
    if "@" in size:
        dims, sc = size.split("@", 1)
        scale = float(sc)
    w, h = dims.lower().split("x", 1)
    return int(w), int(h), scale


def run(cmd: list[str]) -> subprocess.CompletedProcess[str]:
    proc = subprocess.run(cmd, cwd=REPO, text=True, capture_output=True)
    if proc.returncode != 0:
        detail = (proc.stderr or proc.stdout).strip()
        raise SystemExit(f"命令失败（{proc.returncode}）：{' '.join(cmd)}\n{detail}")
    return proc


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", help="gmk3-cli path (default: target/debug/gmk3-cli or release)")
    parser.add_argument("--size", default=DEFAULT_SIZE)
    args = parser.parse_args()

    bin_path = resolve_bin(args.bin)
    width, height, scale = parse_size(args.size)
    example_files = sorted(EXAMPLES_DIR.glob("*.gmk3"))
    if not example_files:
        raise SystemExit(f"没有找到示例：{EXAMPLES_DIR}")

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    manifest_examples = []
    current_slugs = {p.stem for p in example_files}

    for example_path in example_files:
        slug = example_path.stem
        solved = json.loads(run([str(bin_path), "solve", str(example_path)]).stdout)
        geometries = solved["geometries"]
        if not geometries:
            raise SystemExit(f"{example_path.name}: 没有 geometry")

        active_name = solved["document"].get("active_geometry")
        main_index = next(
            (i for i, g in enumerate(geometries) if g["name"] == active_name and g.get("views")),
            None,
        )
        if main_index is None:
            main_index = next((i for i, g in enumerate(geometries) if g.get("views")), None)
        if main_index is None:
            raise SystemExit(f"{example_path.name}: 没有任何 view")

        slug_dir = OUT_DIR / slug
        slug_dir.mkdir(parents=True, exist_ok=True)

        geo_records = []
        with tempfile.TemporaryDirectory(prefix="gmk3-example-img-") as tmp:
            for gi, geometry in enumerate(geometries):
                views = geometry.get("views") or []
                if not views:
                    raise SystemExit(f"{example_path.name} / {geometry['name']}: 没有 view")
                view = next((v for v in views if v.get("active")), views[0])
                vi = int(view["index"])
                images = {}
                for theme_key, theme_name in THEMES:
                    tmp_png = Path(tmp) / f"geometry-{gi}-{theme_key}.png"
                    run(
                        [
                            str(bin_path),
                            "render",
                            str(example_path),
                            "-o",
                            str(tmp_png),
                            "--geometry",
                            geometry["name"],
                            "--view",
                            str(vi),
                            "--size",
                            args.size,
                            "--theme",
                            theme_name,
                        ]
                    )
                    filename = f"geometry-{gi}-{theme_key}.webp"
                    out_path = slug_dir / filename
                    buf = io.BytesIO()
                    with Image.open(tmp_png) as im:
                        im.convert("RGB").save(buf, "WEBP", quality=WEBP_QUALITY, method=6)
                    # 原地覆盖：dev server（例如 `serve`）可能仍打开旧图片，
                    # 删除后重建会在 FUSE 上留下隐藏文件并导致 rmtree 失败。
                    out_path.write_bytes(buf.getvalue())
                    images[theme_key] = f"assets/examples/{slug}/{filename}"
                geo_records.append(
                    {
                        "index": gi,
                        "name": geometry["name"],
                        "view_index": vi,
                        "view_kind": view.get("kind"),
                        "view_name": view.get("name"),
                        "images": images,
                        "main": gi == main_index,
                    }
                )
                print(
                    f"[{slug}] geometry {gi}/{len(geometries) - 1}: {geometry['name']} "
                    f"(view {vi} {view.get('kind')}) -> "
                    f"assets/examples/{slug}/geometry-{gi}-{{day,night}}.webp"
                )
            # geometry 数量变少时清理多余的旧图（包括旧版单主题图）
            keep = {
                f"geometry-{i}-{theme_key}.webp"
                for i in range(len(geometries))
                for theme_key, _ in THEMES
            }
            for old in slug_dir.glob("geometry-*.webp"):
                if old.name not in keep:
                    old.unlink(missing_ok=True)

        main_geo = geo_records[main_index]
        manifest_examples.append(
            {
                "slug": slug,
                "source": f"examples/{example_path.name}",
                "main": {
                    "geometry_index": main_geo["index"],
                    "geometry": main_geo["name"],
                    "view_index": main_geo["view_index"],
                    "images": main_geo["images"],
                },
                "geometries": geo_records,
            }
        )

    # 清理已删除示例对应的生成目录（不碰脚本外的文件；FUSE 上被 dev server
    # 打开的文件可能暂时无法删除，忽略隐藏文件并尽量移除目录）。
    for child in sorted(OUT_DIR.iterdir()):
        if child.is_dir() and child.name not in current_slugs:
            for old in list(child.glob("geometry-*.webp")) + list(child.glob("geometry-*.png")):
                old.unlink(missing_ok=True)
            try:
                child.rmdir()
            except OSError:
                pass

    manifest = {
        "schema": "gmk3.example.images.v2",
        "generator": {
            "name": "gmk3-cli",
            "size": args.size,
            "width": width,
            "height": height,
            "scale": scale,
            "themes": {theme_key: theme_name for theme_key, theme_name in THEMES},
            "format": "webp",
            "webp_quality": WEBP_QUALITY,
        },
        "examples": manifest_examples,
    }
    manifest_path = OUT_DIR / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    total_geos = sum(len(e["geometries"]) for e in manifest_examples)
    total_images = total_geos * len(THEMES)
    print(
        f"done: {len(manifest_examples)} examples, {total_geos} geometries × "
        f"{len(THEMES)} themes ({total_images} images), "
        f"manifest={manifest_path.relative_to(REPO)}"
    )


if __name__ == "__main__":
    main()
