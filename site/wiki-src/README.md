# GeoMKY 维基内容源

`wiki-src/entries/` 下每个 HTML 文件对应一个维基条目，文件顶部使用简单 front matter：

```text
---
title: 条目标题
slug: url-slug
category: 分类
tags: 标签一, 标签二
aliases: 可选别名一, 可选别名二
summary: 摘要（用于卡片、搜索与 meta description）
updated: 2026-12-19
order: 1
related: 相关条目-slug, ...
---
<article HTML 正文，支持 LaTeX 公式 \( ... \) / \[ ... \]>
```

新增或修改条目后，在 `site/` 目录运行（或在 `gmk3` 仓库根目录运行 `python3 site/scripts/build_wiki.py`）：

```bash
cd site
python3 scripts/build_wiki.py
```

该命令会重新生成 `wiki/` 下的条目页面、首页、搜索页与 `wiki/search-index.json`。随后把 `wiki-src/` 和 `wiki/` 的改动一并提交即可；不需要手动修改生成出来的 `wiki/` 文件。

## GMK3 构造方法条目

131 个独立语义的构造方法条目（以及 `construction-methods.html` 总览页）由共享方法目录生成：

```bash
# 仓库根目录：修改 method.rs 或 data/methods/*.json 后合并生成共享目录
python3 tools/gen_method_catalog.py

# 站点目录：从共享目录渲染条目并构建
cd site
python3 scripts/gen_method_wiki.py   # 从 ../data/methods.catalog.json 生成方法条目与总览
python3 scripts/validate_wiki_dsl.py # 校验所有嵌入 DSL
python3 scripts/build_wiki.py
```

- 编辑内容源在仓库根 `data/methods/<canonical>.json`（标题、摘要、数学说明、DSL 示例、注意项、相关条目、变体关系、可选视图）；不再把数据写在 Python 代码里。
- Rust 可执行签名、别名/解释来自 `src/monkey/method.rs` 的 `METHODS`；`tools/method_export.rs`（`dev-tools` feature）用 `syn` 解析 AST 机械捕获每个方法的 eval 闭包与 `pakoo_forest/geo` 核心函数源码片段；`tools/gen_method_catalog.py` 合并校验生成 `data/methods.catalog.json` 与 CLI 编译期数据 `src/bin/gmk3-cli/generated_method_catalog.rs`（`--check` 用于 CI 漂移检查）。
- 每个方法条目包含：数学原理、规范签名与等价变体、完整可运行 `.gmk3` 示例、iframe 交互图、自动捕获的 `method.rs` 接口与 `pakoo_forest` 核心计算源码片段、退化与数值注意。
- 修改 `method.rs`、`pakoo_forest/geo` 或 `data/methods/*.json` 后，运行 `python3 tools/gen_method_catalog.py` 再重新生成站点；新增方法需新建 `data/methods/<name>.json`（文件名 == 规范方法名，demo 至少调用自身），删除/重命名方法同步删改 JSON 与相关 `related`/`variants` 引用；`gen_method_wiki.py` 会自动清理已删除的旧生成方法页并重建目录。不要直接手改生成出来的方法条目。完整检查清单见 `doc/work/workflow.md §3.2` 与 `doc/work/cli.md §6.1`。概念条目（`composite-objects`、`du-dot`、`cross-line`、`qu-dot`、`du-cross-line`、`tri-dot`、`tri-line`、`tri-circle`、基础概念等）仍直接维护在 `wiki-src/entries/` 中。
- 共享目录同时供桌面 CLI `gmk3-cli search` 使用；官网与 CLI 搜索字段同源。
- 所有嵌入的 DSL 示例可运行 `python3 scripts/validate_wiki_dsl.py` 做静态语法/类型校验。
- 交互示例风格约定：辅助对象尽量 `hidden` 或保持默认色，只有方法输出/关键结果使用 `sun` 等少数强调色，避免五颜六色；自由点使用自然非整数、非原点对称/非轴对齐的坐标，避免特殊位置。

正文中的数学公式在浏览器端由本地 KaTeX 渲染；搜索由 `assets/wiki.js` 读取 `wiki/search-index.json` 完成，不依赖外部服务。

## 嵌入 GMK3 交互图

在条目正文中使用 `<gmk3-embed>` 包裹 `.gmk3` 源码，构建时会展开为静态 iframe + 模板，由本地 `assets/gmk3-embed.js` 通过 `postMessage` 把 DSL 送入 GMK3（默认 `https://gmk3.mduo.cloud/`）：

```html
<gmk3-embed geometry="乘法" view="0" display="canvas" height="480" title="射影乘法器">
// gmk3 0.0.5
[geometry 乘法]
...
</gmk3-embed>
```

- `geometry`：可选，打开的几何图表名（省略时用 DSL 的 `[document] active` 或第一个）；
- `view`：可选，0 基视图下标（省略时用该图表的 `active`）；
- `display`：可选，`canvas`（默认，直接看交互画布）或 `overview`；
- `height`：可选，iframe 高度像素覆写（范围 320–900）；省略时使用与示例页一致的响应式高度 `clamp(420px, 75vh, 720px)`；
- `title`：可选，iframe 无障碍标题。

本地联调时，可在构建前设置 `GMK3_EMBED_URL` 指向本地 GMK3 开发服务器（允许的来源包含 localhost / 127.0.0.1 / `[::1]` / 0.0.0.0、私有局域网地址、单标签/`.local` 主机名，以及 `file://` 页面的 opaque origin）：

```bash
cd site && GMK3_EMBED_URL=http://localhost:8080/ python3 scripts/build_wiki.py
```

注意：带本地地址生成出的 `wiki/` 仅用于本地调试，不要提交；提交前请使用默认线上地址重新构建。
