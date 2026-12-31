# geomky.cloud 官网项目文档

> 本目录只维护开发历史、需求、计划与现状；站点页面文本直接由根目录及各子目录的 HTML 维护，不在 `doc/` 保存文本草稿。
> 最后更新：2026-12-31

## 1. 项目一句话

**geomky.cloud 是 GeoMKY 系列的官方集中信息源与分发入口：以 GeoMKY 3（GMK3）为当前主线，保存 GMK1、GMK2 的历史轨迹，并为搜索引擎与 AI 提供结构化、可抓取、口径稳定的官方事实。**

## 2. 文档索引

| 文件 | 内容 |
|---|---|
| [README.md](README.md) | 项目索引、当前状态、本地路径与关联仓库 |
| [history.md](history.md) | 开发历史与里程碑记录 |
| [requirements.md](requirements.md) | 目标、信息架构、分发、内容口径、SEO/AI、技术约束与验收清单 |
| [content-plan.md](content-plan.md) | 页面地图、各页结构计划、示例库计划、维护流程与待办 |

## 3. 当前状态（2026-12-31）

- **静态站点已实现**：中英文主站 52 页（中文首页 `/`、文档 `/gmk3_doc/`、示例库 `/examples/`、22 个示例详情页、历史画廊 `/gallery/`，以及 `/en/` 对应镜像；历史画廊整合了 GMK1/GMK2/GMK3 三代展品图像与文档），中文维基 `/wiki/` 含首页、搜索页与 245 个条目页（4 个基础概念、复生量概念、总览、134 个构造方法、24 个实数（f64）方法及 74 个谓词与布尔运算方法条目）；配套 `assets/style.css`、`assets/wiki.css`、`assets/wiki.js`、本地 KaTeX、`robots.txt`、`sitemap.xml`、`llms.txt`。
- **维基中心**：当前仅中文，位于 `/wiki/`；概念条目源在 `wiki-src/entries/`（front matter + HTML 正文），方法编辑内容源在仓库根目录 `data/methods/*.json`，由 `tools/gen_method_catalog.py` 合并 Rust `METHODS` 注册表与 `syn` 机械提取的 Rust 源码片段生成共享 `data/methods.catalog.json`（CLI `gmk3-cli search` 与官网共用）；`scripts/gen_method_wiki.py` 从该目录渲染 131 个构造方法 + 74 个谓词与布尔运算方法条目（含 `construction-methods` 总览页），`scripts/validate_wiki_dsl.py` 校验嵌入 DSL，`scripts/build_wiki.py` 生成静态页面与 `wiki/search-index.json`，支持客户端全文搜索（标题、摘要、标签、小标题、正文）与本地 KaTeX 数学公式渲染；点击标签可跳转搜索。已收录射影几何、扩展欧几里得平面、虚圆点、圆锥曲线 4 个基础条目，7 个复生量概念条目（骈点、合点、叉线、骈叉线、汆点、汆线、汆圆）与复生量总览，以及 131 个构造方法 + 74 个谓词与布尔运算方法条目：每个方法条目都有数学原理、DSL 写法、完整可运行的 `.gmk3` 示例、iframe 交互图、自动捕获的 Rust 源码片段与退化注意。条目可通过 `<gmk3-embed>` 嵌入 GMK3 交互图：构建时展开为 `<template>` + 延迟加载 iframe，本地 `assets/gmk3-embed.js` 用 `postMessage` 将 DSL 传给 GMK3 并支持指定几何图表/视图与画布/总览显示；构建时可用 `GMK3_EMBED_URL` 覆盖 iframe 的 GMK3 基址（默认线上地址）以便本地联调。全站顶栏与页脚已加入「维基」/「Wiki」入口。
- **双语机制**：右上角提供无 JavaScript 的“中文 / EN”链接切换，跳转到当前页面的对应语言版本；每页设置 `lang`、成对 `hreflang`（`zh-CN` / `en` / `x-default`）、自引用 `canonical` 与 `og:locale:alternate`；英文页的 metadata、正文、FAQ、JSON-LD 与无障碍文本均为英文，`.gmk3` 源码与代码标识保持不变。
- **技术形态**：纯静态 HTML + 极少 CSS，无前端框架、无数据库、无后端；非维基页面无 JavaScript，维基页面仅使用本地原生 JS（搜索与 KaTeX 公式渲染），无外部 CDN 依赖；英文非代码字体使用本地 Jost 可变字体（`assets/fonts/`，SIL OFL 1.1，含许可证），代码保持系统等宽字体；示例预览图由 `gmk3-cli render` CLI 生成：对 22 个示例的全部 64 个 geometry（每个取 active/primary view）分别渲染 Gruvbox Day 与 Gruvbox Night，输出 `assets/examples/<slug>/geometry-<index>-{day,night}.webp` 共 128 张；`assets/examples/manifest.json`（v2）记录主代表与全部 geometry 的双主题图片，页面使用原生 `<picture>` 按系统主题反向切换（日间页面用 Night 图，夜间页面用 Day 图），`/examples/` 列表使用各示例主代表，首页滚动橱窗展示全部 22 个主代表；支持系统亮暗色与移动端流式排版；站内使用相对路径，外链使用 HTTPS。
- **功能内容**：GMK3 定位、能力、架构、边界与路线图；GMK1 → GMK2 → GMK3 历史与归档；GMK3 仓库 `examples/` 现有全部 22 个 `.gmk3` 示例的完整源码与静态语法高亮；每个示例详情页内嵌 GMK3 在线版预览窗口（`?ex=<slug>.gmk3`）；`/examples/` 总览每张示例卡片显示其主代表几何图；首页首屏设示例图书馆主按钮与 CSS 流水线截图橱窗（22 个主代表）；中英文站点内容对应。
- **视觉主题**：站点亮 / 暗色采用 Gruvbox 风格，底色、面板、边框、正文、弱化文字与强调色参考 GMK3 的 `src/gmk3_app/gruvbox.rs`、`components/colors.rs` 与 `monkey/theme.rs`。
- **语法高亮**：作用域参考 GMK3 仓库 `editors/vscode/syntaxes/gmk3.tmLanguage.json`（VS Code TextMate 语法），使用预生成静态 `<span>` + CSS（GMK3 固定 Gruvbox Night 编辑器配色），无运行时高亮库。
- **检索支持**：每页均有唯一 `title`、`description`、`canonical`、OG / Twitter 字段与 JSON-LD；包含 `WebSite`（维基含 `SearchAction`）、`SoftwareApplication`、`FAQPage`、`CollectionPage` + `ItemList`、`SoftwareSourceCode`、`Article`、`BreadcrumbList`；`sitemap.xml` 由 `scripts/gen_sitemap.py` 扫描实际公开页面生成，当前覆盖 298 个可索引 URL（中英文主站 52 页 + 维基首页与 245 个条目；`/wiki/search/`、`/history/` 重定向页因 `noindex`/refresh 排除），`llms.txt` 含中英文站点事实、22 个示例索引与全部 245 个维基条目索引；`gen_sitemap.py --check` 校验 sitemap/llms 与页面一致并检查 `robots.txt`。
- **已核对关键事实**：
  - GMK3：复射影平面 CP²、11 类对象（含布尔值）、219 个注册方法（131 个构造方法 + 74 个谓词与布尔运算方法；含 14 组同义/参数顺序变体）、4 主题、中英双语、AI 页占位、几何证明使用 Lean 形式化研究（GMK3 预期目标）、全局时间参数 T! 驱动动画（O(1) 时间定位，全函数无环 DAG 图灵不完备保证停机）、未继承 GPL；
  - 图片导出边界：PNG 离屏渲染与编码用于总览缩略图；PNG / SVG / PDF 文件导出与保存下载入口尚未接入；
  - GMK2：Flutter/Dart、60 个注册方法、13 个内置 demo、12 套已实现主题（不是 13 套）、18 种命名色、C1 不完整、已归档；
  - GMK1：2024、Android + AndroLua/Lua + 原生 Canvas、JSON 构造表、参数索引、GPL 随机模型验证（非形式化证明）、Lua 画布、MathForest、已归档；
  - 许可证：GMK1 Apache-2.0；GMK2、GMK3 MIT。
- **本地校验**：主站 52 页的 metadata 长度、canonical、成对 hreflang 与语言切换、站内链接与锚点、CSS / 字体 / KaTeX 引用、JSON-LD 解析、FAQ 可见文本一致性、中英文 22 个示例源码一致且与仓库原文逐字一致、22 个示例主图及 128 张双主题预览资源存在且反向主题配对正确均通过；维基 245 个条目的嵌入 DSL 静态校验可通过；`sitemap.xml` 298 URL 与 `llms.txt` 全部条目索引由 `gen_sitemap.py --check` 校验通过。
- **语言统计约定**：仓库根 `.gitattributes` 将 `site/wiki/**`、生成的方法条目页、`generated_method_catalog.rs`、`methods.catalog.json`、`assets/examples/manifest.json` 标为 `linguist-generated=true`，`assets/katex/**` 标为 `linguist-vendored=true`，`site/**/*.html` 使用 `-linguist-detectable` 仅剔除语言统计；避免站点 HTML 淹没 Rust 主项目语言占比。
- **品牌资源**：站点 favicon、PWA manifest、页头 GeoMKY 品牌图标、apple-touch-icon 与 1200×630 `og-image.png` 位于 `site/favicon.ico` 与 `site/assets/branding/`，由仓库根目录 `assets/branding/build-platform-icons.mjs` 从 SVG 母版生成；其中 `og-image.png` 同时生成一份源产物在 `assets/branding/og-image.png`，与站点副本逐字节一致。页头品牌图标与 Facebook/Twitter 分享图 meta 在 `site/scripts/build_wiki.py` 及静态页面中统一引用。完整图标体系与生成/校验流程见 `doc/work/branding.md`。
- **部署配置（并入 gmk3 后）**：站点位于 `gmk3` 仓库的 `site/`，部署工作流为仓库根目录 `.github/workflows/deploy-site.yml`（`release.yml` 的 `site` job 在 gate 通过后调用，也支持 `workflow_dispatch` 手动单独部署）。部署时在 `site/` 下自动生成/校验维基与 sitemap/llms、把公开站点文件复制到 `site/dist/`（不包含 `doc/`、`wiki-src/`、`scripts/` 等内部目录），用 Vercel CLI 部署到 production；使用共享的 `VERCEL_TOKEN` / `VERCEL_ORG_ID` 和 geomky.cloud 专用的 `VERCEL_GMK_SITE_PROJECT_ID`。`site/.vercel/` 与 `site/dist/` 已被忽略。
- **待办**：Vercel 的 `geomky.cloud` 生产部署已接到 `release.yml` 的 `site` job（首次部署前确认 `VERCEL_GMK_SITE_PROJECT_ID` 已配置）；确认自定义域名 `geomky.cloud` / `www` 重定向与 HTTPS；部署后执行 Lighthouse、抓取测试与搜索引擎 / AI 检索收录验证。历史 GitHub Pages 镜像（`duo-star.github.io/geomky`）不再由本仓库自动部署。

## 4. 本地工作路径

> 以下路径仅用于内部开发与文档维护，不写入公开页面。

| 项目 | 本地路径 | 技术栈 |
|---|---|---|
| 官网项目 | 本仓库 `site/`（原 `geomky` 仓库） | 纯静态 HTML / CSS + Python 构建脚本；维基含本地原生 JS 搜索与 KaTeX |
| GMK1（历史原型） | 归档仓库 `Duo-Star/gmk1` | Android + AndroLua/Lua（不是 Dart 项目） |
| GMK2（历史原型） | 归档仓库 `Duo-Star/gmk2` | Flutter / Dart |
| GMK3（当前主线） | 本仓库根目录（`src/`、`examples/`、`site/`） | Rust + egui / wgpu |

## 5. 关联仓库与线上入口

| 版本 | 源码 | 线上入口 | 许可证 | 说明 |
|---|---|---|---|---|
| GMK3（当前主线） | <https://github.com/Duo-Star/gmk3> | <https://gmk3.mduo.cloud/> | MIT | 唯一持续开发主线 |
| GMK2（历史原型） | <https://github.com/Duo-Star/gmk2> | <https://gmk2.mduo.cloud/> | MIT | 旧版原型入口，已归档，不再维护 |
| GMK1（历史原型） | <https://github.com/Duo-Star/gmk1> | <https://gmk1.mduo.cloud/> | Apache-2.0 | 旧版原型入口，已归档，不再维护 |

GMK3 仓库内事实来源：`README.md`、`doc/work/README.md`、`doc/work/geometry.md`、`doc/work/architecture.md`、`doc/work/decisions.md`、`doc/work/ai-context.md`、`doc/work/comments.md`、`doc/work/export.md`、`doc/work/action-bar.md`、`examples/`、`editors/vscode/syntaxes/gmk3.tmLanguage.json`。

## 6. 站点文件结构

```
/
├── index.html                 首页
├── gmk3_doc/index.html            GMK3 深页
├── examples/index.html        示例库总览（22 个示例）
├── examples/<slug>/index.html 22 个示例详情页
├── gallery/index.html         历史画廊：GMK1 → GMK2 → GMK3 历史、展品档案与图像画廊（旧 /gallery/ 重定向至此）
├── en/                        英文镜像站点（index.html、gmk3_doc/、examples/、gallery/、history/）
├── wiki/                      中文维基中心（首页、search/、基础/复生量概念与 205 个方法条目、search-index.json）
├── wiki-src/entries/          维基条目内容源（front matter + HTML 正文）
├── scripts/build_wiki.py      维基静态页面与搜索索引生成脚本
├── assets/style.css           样式与 .gmk3 语法高亮（含语言切换）
├── assets/wiki.css / wiki.js  维基样式、搜索与公式渲染脚本
├── assets/katex/              本地 KaTeX 资源（CSS / JS / WOFF2 / LICENSE）
├── robots.txt                 抓取规则 + sitemap 声明
├── sitemap.xml                298 个可索引 URL（中英文 52 + 维基首页与 245 条目） + lastmod
├── scripts/gen_sitemap.py     从公开页面生成 sitemap.xml、同步 llms.txt 维基索引、校验 robots.txt
├── llms.txt                   面向 AI 检索的站点索引
├── CNAME                      自定义域名（geomky.cloud，历史 GitHub Pages 用）
├── scripts/gen_method_wiki.py 从 ../data/methods.catalog.json 渲染方法条目
├── scripts/validate_wiki_dsl.py 嵌入 DSL 静态校验
├── scripts/gen_example_images.py 用 gmk3-cli 生成 22 示例 / 64 geometry 的 Day+Night 双主题 WebP 与 manifest
├── assets/examples/           示例预览图（<slug>/geometry-N-{day,night}.webp）与 manifest.json
└── doc/                       开发历史、需求、计划、现状（本目录，不发布到站点）
```
