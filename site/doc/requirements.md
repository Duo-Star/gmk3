# geomky.cloud 项目要求

> 本文件只记录产品、页面结构、检索、技术与验收要求；不保存页面文本草稿，页面文本直接由站点 HTML 维护。

## 1. 目标与背景

GeoMKY 系列已经历三代：

- **GMK1**（2024，Android + AndroLua/Lua + 原生 Canvas）：移动端几何工作台，含交互作图、GPL 随机模型验证、Lua 绘图与 MathForest 数学引擎；
- **GMK2**（Flutter/Dart）：以复生量 / 共生几何、文本构造语言、时间动画、几何化滑块与主题化画布为核心的原型展品，已归档；
- **GMK3**（Rust + egui/wgpu）：基于复齐次坐标与射影视角的交互式几何构造/可视化软件，面向圆锥曲线、射影几何与经典几何，是唯一持续推进的主线。

### 1.1 必须达成的目标

- 让首次访问者快速理解：**GeoMKY 3 是什么、不是什么、去哪里用**。
- 为搜索引擎与 AI 提供集中、准确、可引用、结构化、口径稳定的官方信源。
- 以可信、克制的方式说明 GMK3 对教育、科普、AI 协作与几何探索的意义，以及相对同类软件的定位差异与边界。
- 为 `gmk[1~3].mduo.cloud` 与三个 GitHub 仓库提供带状态标签的分发入口。
- 保存 GMK1 → GMK2 → GMK3 的历史轨迹，明确前两代为已归档历史原型。
- 提供 GMK3 示例库，收录仓库 `examples/` 下现有全部 `.gmk3` 示例，供用户与检索系统直接阅读源码。

### 1.2 非目标

- 不做通用课件平台、函数绘图器或 CAS 产品介绍站。
- 不做在线版功能复刻；官网只负责说明、示例展示与导流。
- 不把官网做成博客、论坛或文档全文镜像。
- 非维基页面不引入 JavaScript；维基页面仅使用本地原生 JS 实现搜索与 KaTeX 公式渲染。全站不引入前端框架、数据库、账号、评论、分析弹窗或重 CSS 动效。
- 不宣称 GMK3 已具备内置 AI 助手、已上线自动证明功能或 3D 作图，或已上线 PNG / SVG / PDF 图片文件导出、保存与下载入口；几何证明是当前版本 GMK3 的预期目标，正在使用 Lean 形式化研究。

## 2. 受众

| 受众 | 关心什么 | 站点需要提供 |
|---|---|---|
| 搜索 / AI 检索系统 | 实体是否明确、事实是否稳定、链接是否权威、页面是否可抓取 | 语义化正文、稳定 URL、日期、术语一致、结构化数据、站点地图、`llms.txt` |
| 高观点数学学习者与教师 | 和 GeoGebra 有何不同、能否讲圆锥曲线/射影几何、是否适合课堂 | 定位、能力示例、适用/不适用场景、上手入口 |
| 几何爱好者与研究者 | 数学基础、对象类型、构造方法、视角能力 | 复射影模型、对偶与复合对象、方法规模口径、架构说明 |
| AI + 数学工具从业者 | 文本 DSL 是否可执行、有无诊断、是否已接 AI | DSL 与 IR、全函数语义、结构化诊断、AI 现状与边界 |
| GMK1/GMK2 老用户与开源关注者 | 老版本还能不能用、为什么停止、GMK3 继承了什么 | 历史页、归档说明、旧仓库与旧版归档入口、演进对照 |
| 想找 GeoGebra 替代品的普通用户 | 能否直接满足日常教学/函数绘图 | 说明定位边界，必要时引导回 GeoGebra / Desmos |
| 想阅读真实构造的用户与开发者 | 有没有可复制的 `.gmk3` 示例 | 示例库总览、示例说明、完整源码与静态语法高亮 |

## 3. 信息架构与导航

站点目前包含中英文主站 50 页（中文 25 + 英文镜像 25，历史页整合三代展品画廊）+ 中文维基中心（首页、搜索页与 245 个条目页），已全部实现；任意页面可通过主导航、面包屑或正文在两次点击内到达。中文位于根路径，英文位于 `/en/` 下对应路径，维基目前仅中文位于 `/wiki/`；语言切换由右上角“中文 / EN”链接完成（维基页 EN 暂链到英文首页），不按浏览器语言自动跳转：

```
/                       首页：定位、速览、示例橱窗、核心能力、进展与边界、历史入口、分发入口、作者卡片、FAQ、English Quick Facts
/gmk3_doc/              文档：能力、架构、教育/科普/AI/几何意义、对比、边界、路线图、示例库入口
/examples/              示例库总览：GMK3 仓库 examples/ 下现有全部 .gmk3 示例（当前 21 个）
/examples/<slug>/       21 个示例详情页：说明、在线预览、结构统计、所用方法、完整高亮源码、前后导航
/gallery/                历史画廊：GMK1 → GMK2 → GMK3 三代对照、归档入口与三代展品画廊（界面、手稿、主题、配色、DSL 与几何定理）
/en/                    以上全部页面的英文镜像：/en/、/en/gmk3_doc/、/en/examples/、/en/examples/<slug>/、/en/gallery/
/wiki/                  中文维基中心：可搜索资料库首页、/wiki/search/ 搜索页与 /wiki/<slug>/ 条目
```

- **顶部导航**：`文档` / `示例库` / `维基` / `历史` / `在线体验`（外链 GMK3） / `GitHub`（外链 GMK3 仓库） / 语言切换（英文页为 `Docs / Examples / Wiki / History / Try Online / GitHub`）（中文页链到当前页 `/en/...` 对应版本，英文页链回中文对应版本；当前语言用 `aria-current` 标记）。
- **面包屑**：内页为 `首页 / 当前页` 或 `首页 / 示例库 / 示例标题`（英文页为 `Home / Examples / Title` 等），其中“首页”链接回对应语言首页；正文也包含回首页链接。
- **正文内链**：首页链接到 `/gmk3_doc/`、`/examples/` 与 `/gallery/`；GMK3 文档与首页链接到示例库；示例详情页提供返回示例库、上一个/下一个示例与 GitHub 原文件链接；英文页链接保持在同一英文子树内。
- **页脚**：维护者署名 Duo / Duo-Star、首页 / 示例库 / GMK3 文档 / 历史页导航、GMK3 在线入口、三个 GitHub 仓库、最后更新日期、许可证说明（GMK1 Apache-2.0；GMK2、GMK3 MIT，指向仓库 LICENSE）。
- 历史页承担旧版本分发，但旧版入口必须与 GMK3 主 CTA 区分并标注归档状态。

## 4. 分发入口要求

| 入口 | 当前地址 | 展示方式 | 状态 |
|---|---|---|---|
| GMK3 在线版 | <https://gmk3.mduo.cloud/> | 首屏主按钮 | 已写入页面 |
| GMK3 源码 | <https://github.com/Duo-Star/gmk3> | 首屏次按钮 / 导航 / 页脚 | 已写入页面 |
| GMK2 源码 | <https://github.com/Duo-Star/gmk2> | 历史页次要链接 / 页脚 | 已写入页面 |
| GMK1 源码 | <https://github.com/Duo-Star/gmk1> | 历史页次要链接 / 页脚 | 已写入页面 |
| GMK1 线上 | <https://gmk1.mduo.cloud/> | 历史页旧版原型入口（归档，不再维护） | 作者确认保留 |
| GMK2 线上 | <https://gmk2.mduo.cloud/> | 历史页旧版原型入口（归档，不再维护） | 作者确认保留 |

规则：

- 旧版本链接必须带“已归档 / 历史原型，不再维护”的相邻说明，不能与 GMK3 主按钮同级展示。
- 若后续旧域名下线，则删除对应旧版线上链接，仅保留 GitHub 归档仓库；不要写成“正在运行”。
- 所有外链使用 HTTPS；同一 URL 在全站保持一致，不加跟踪参数；外链加 `rel="noopener"`。
- 官网规范域名为 `https://geomky.cloud/`；各页 `rel="canonical"` 指向自身；`www` 重定向在部署时确定。

## 5. 事实口径与内容要求

### 5.1 内容原则

- **结论先行**：每页开头给出 2–4 句自包含摘要，可单独被引用。
- **先解释，再给术语**：首次出现“复射影平面”“全函数”“对偶”“DSL”等词时给出简短解释。
- **可验证**：能力、数量、日期可回溯到仓库文档、源码或 `examples/`；比较只讲定位与事实。
- **区分状态层级**：已上线 / 开发中 / 路线图与目标；站点、FAQ、结构化数据口径一致。
- **克制表述**：不贬低竞品，不使用“最完美”“完爆”“全面超越”“碾压”等表述。
- **中文为主**：简体中文正文；保留英文专名与缩写（GeoMKY 3 / GMK3 / gmk3、GeoGebra、Desmos、Cinderella 等）；首页提供经审校的简短英文 Quick Facts。
- **日期与来源可追溯**：页脚和事实块标注最后更新 / 核对日期；能力统计注明依据仓库文档的日期。
- **不硬编码测试数量**：只说明测试覆盖范围，不把具体测试数当作长期宣传数字。

### 5.2 事实基准（2026-12-18 核对）

- **GMK3**：复射影平面 CP² 上的齐次坐标几何；11 类对象（含布尔值：Dot / Line / Conic / Ddot / XLine / Tdot / TLine / Tcir / Qdot / DXLine / Bool）；219 个注册方法（131 个构造方法 + 74 个谓词与布尔运算方法；含 14 组同义/参数顺序变体）；全函数构造；4 主题（Gruvbox / Atom × 亮暗）；中英双语；Rust 2024 + egui/eframe/egui-wgpu 0.38 + wgpu 30；源码面向桌面 Linux/Windows/macOS、Web（wasm / Trunk）与 Android。
- **GMK3 边界**：几何证明是当前版本 GMK3 的预期目标，正在使用 Lean 形式化研究，尚未作为内置自动证明功能上线；AI 页为占位，无内置 AI 助手；动画由全局时间参数 `T!` 直接驱动（O(1) 时间定位，全函数无环 DAG 图灵不完备保证停机）；未继承 GPL 随机模型验证；直线/曲线标签未绘制；Markdown 文档面板未实现；右键“构造详情”弹窗为占位（属性栏构造解释可用）；PNG 离屏渲染与编码用于总览缩略图，PNG / SVG / PDF 文件导出与保存/下载入口尚未接入；SVG / PDF 导出在路线图；数值基于 `f64`，极端退化与容差仍需判断。
- **GMK1**：2024，Android + AndroLua/Lua + 原生 Canvas；实数平面解析几何；JSON 构造表；参数索引稳定交点分支（实交点按 θ/λ 排序，相切/无实交点/跨周期仍有限制）；GPL 随机模型验证（`$ @ ! ?` 统计结论成立比例，经验验证，不是形式化证明，也不输出具体反例生成器）；Lua 编程画布；MathForest；Sun 计算器；工具完整度不均；已归档历史原型。
- **GMK2**：Flutter / Dart + CustomPainter 原型；文本语言 `@标签 is 方法 of 参数`；60 个注册方法；13 个内置 demo；18 种命名色；12 套已实现主题（不是 13 套；文档中的 `sky` 未实现并落入默认 `banana`）；复生对象 DPoint / QPoint / XLine、复生数字 DNum / TNum / QNum、基础 TPoint；全局 `time`、几何化滑块、`fertileWaveLink`；C1 抛物线不完整且求交为占位；已归档。
- **许可证**：GMK1 为 Apache-2.0；GMK2、GMK3 为 MIT；具体条款以仓库 LICENSE 为准。

### 5.3 禁止性口径

- “GMK3 内置 AI 助手 / AI 自动解题 / AI 定理证明”。
- “GMK3 已全面超越 GeoGebra / Desmos”。
- “GMK3 已上线 PNG / SVG / PDF 图片文件导出或保存下载入口”。
- “GMK1 的 GPL 是形式化证明”或“GPL 输出具体反例”。
- “GMK1 是 Dart 项目”。
- “GMK2 仍在维护”、把 GMK2 的 Lua 时间轴/几何滑块说成 GMK3 已有功能，或写“GMK2 有 13 套主题”。
- 把旧版线上入口写成仍在维护或与 GMK3 主 CTA 同级。

### 5.4 示例库要求

- 示例库 `/examples/` 必须完整收录 GMK3 仓库 `examples/` 下现有全部 `.gmk3` 示例（当前 21 个）；总览按类别展示标题、摘要、文件名、图表数、构造语句数与行数。
- 每个示例拥有独立详情页 `/examples/<slug>/`，包含：摘要、源文件与 GitHub 链接、几何图表列表、构造语句 / 所用方法 / 视图定义统计、源码行数与字节数、所属版本与许可证、使用说明、完整方法清单、完整源码、前后示例导航。
- 源码必须与仓库原文件逐字一致；大文件（如 `boring.gmk3`）需给出规模提示。
- 每个示例详情页嵌入 GMK3 在线版预览窗口（`https://gmk3.mduo.cloud/?ex=<slug>.gmk3`），并提供在新窗口打开的链接；预览使用原生 `<iframe>`，不引入站点 JavaScript。
- 语法高亮作用域参考 `editors/vscode/syntaxes/gmk3.tmLanguage.json` 的 TextMate 语法，使用预生成静态 HTML `<span>` + CSS，无 JavaScript；关闭 CSS 后仍显示完整原始文本。
- 首页、GMK3 深页、主导航与页脚均需有示例库入口；首页首屏需有显著的示例图书馆按钮与 CSS 流水线截图橱窗（悬停/聚焦暂停，`prefers-reduced-motion` 下静止展示，无 JavaScript）；首页需有指向作者个人网站 `https://www.mduo.cloud/` 的头像入口卡片。

### 5.5 维基中心要求

- 维基中心位于 `/wiki/`，当前仅中文；收录射影几何、扩展欧几里得平面、虚圆点、圆锥曲线等条目，规模规划为几十到上百条。
- 条目内容源位于 `wiki-src/entries/`（front matter + HTML 正文），由 `python3 scripts/build_wiki.py` 生成 `wiki/<slug>/index.html`、`wiki/index.html`、`wiki/search/index.html` 与 `wiki/search-index.json`；不手动修改生成产物。
- 每个条目包含标题、摘要、分类、标签、别名、更新日期、相关条目与正文；正文支持 LaTeX 公式，由本地 KaTeX 在浏览器端渲染，无外部 CDN。
- 搜索为纯前端静态索引搜索，覆盖标题、别名、标签、小标题、摘要与正文，支持多关键词、结果排序、高亮、URL `?q=` 分享、空结果提示与索引加载失败提示；搜索页设置 `noindex,follow`。
- 维基条目与首页可被搜索引擎收录：独立 `title` / `description` / `canonical`、`Article` / `CollectionPage` + `ItemList` / `BreadcrumbList` JSON-LD，维基首页含 `WebSite` + `SearchAction`。
- 维基条目支持 `<gmk3-embed>` 嵌入 GMK3 交互图：构建脚本展开为 `<template>`（`.gmk3` 源码）+ 延迟加载 iframe + 错误占位，`assets/gmk3-embed.js` 用 `postMessage` 与 `https://gmk3.mduo.cloud/` 握手并发送 DSL；默认显示画布，可选 `display="overview"`、`geometry`、`view`、`height`、`title`。构建时可用环境变量 `GMK3_EMBED_URL` 指向本地 GMK3 开发服务器进行联调（生产构建保持默认线上地址）。
- GMK3 每个独立语义的构造方法（131 个构造方法 + 74 个谓词与布尔运算方法，等价/参数顺序变体合并说明）及复生量概念都有中文维基条目：条目包含数学原理/模型解释、DSL 写法、可交互 iframe 示例、对应 `method.rs` 与 `pakoo_forest` 的 Rust 计算源码片段以及退化/分支/数值注意；方法编辑内容位于 `data/methods/*.json`，与 Rust 注册表及 `syn` 机械提取的源码片段合并为共享 `data/methods.catalog.json`，`scripts/gen_method_wiki.py` 据此渲染条目，`scripts/validate_wiki_dsl.py` 校验所有嵌入 DSL 的方法名、参数个数与类型；同一目录同时供桌面 CLI `gmk3-cli search` 使用。

## 6. 搜索引擎与 AI 检索要求

### 6.1 基本原则

- **内容在初始 HTML 中**：不依赖客户端渲染、滚动加载或点击展开。
- **语义化 HTML**：每页一个 `h1`，标题层级连续；使用 `header` / `main` / `section` / `article` / `footer` / `nav`；关键信息不放在图片里。
- **每页聚焦一个主题**：首页讲定位与入口；`/gmk3_doc/` 讲能力与架构；`/examples/` 与详情页讲真实示例；`/gallery/` 讲演进与展品画廊；`/en/` 下为对应英文版本。
- **可见内容与结构化数据一致**：JSON-LD 与页面可见正文、FAQ 文本一致。
- **双语 SEO**：中文页 `lang="zh-CN"`、英文页 `lang="en"`；每个中英文页配对 `<link rel="alternate" hreflang="zh-CN|en|x-default">` 且互指，`x-default` 指向中文页；canonical 指向当前语言自身 URL；`og:locale` 为 `zh_CN` / `en_US` 并带 alternate；英文页的 title、description、OG / Twitter、JSON-LD、可见文本与 alt 均为英文，`.gmk3` 源码与标识符保持不变。

### 6.2 单页要求（已实现）

- 唯一 `<title>` 与 `<meta name="description">`（中文约 30–60 字 / 70–160 字；英文约 50–65 字符 / 120–160 字符）。
- `<link rel="canonical">`；中文页 `lang="zh-CN"`，英文页 `lang="en"`，并配置成对 `hreflang` 与语言切换链接。
- Open Graph / Twitter Card 基础字段（标题、描述、URL；首版不配分享图）。
- 清晰的 `h1` 与问题式 `h2`（FAQ 页）；FAQ 内容直接可见。
- 最后更新日期与许可证说明；示例详情页含完整源码在初始 HTML 中。

### 6.3 站点级要求（已实现）

- `robots.txt`：允许所有搜索与 AI 抓取器访问公开内容（显式允许常见 AI 抓取器并保留通配允许），不使用 `noai`；声明 sitemap 地址；`scripts/gen_sitemap.py --check` 校验该声明。
- `sitemap.xml`：由 `scripts/gen_sitemap.py` 扫描实际可索引公开页面生成，当前覆盖 296 个可索引页面（50 个中英文主站页面带 `xhtml:link` 中英文 `hreflang` alternate + 维基首页与全部 245 个条目），每页使用页面更新日期作为 `lastmod`；`noindex` 的维基搜索页与 `/history/` 重定向页排除；`llms.txt` 的维基索引同步全部 245 个条目。
- JSON-LD：
  - `WebSite`：站点名、URL、描述；
  - `SoftwareApplication`（GMK3）：名称、类别、操作系统、URL、`applicationUrl`、GitHub `sameAs`、MIT 许可证、版本；
  - `FAQPage`：仅标记页面可见问答，文本逐字一致；
  - `CollectionPage` + `ItemList`：示例库总览；
  - `SoftwareSourceCode`：每个示例详情页；
  - `BreadcrumbList`：所有内页面包屑。
- `llms.txt`：站点根提供 Markdown 索引，列出中英文栏目页、21 个示例的中英文链接与摘要、关键事实、边界与更新日期，与页面同步。
- 首页示例橱窗与示例库总览使用本地示例预览图（`<picture>` 按系统亮暗切换，日间站用 Gruvbox Night 图、夜间站用 Gruvbox Day 图）；不设置登录墙、验证码、noscript 空白页、自动播放媒体；非维基页面无 JavaScript，维基使用本地原生 JS 与本地 KaTeX，无外部 CDN。

### 6.4 反模式

- 不为关键词制造空壳落地页；示例详情页均有完整源码与说明，不属于薄内容页。
- 不隐藏文本、不堆砌关键词、不写与可见正文不一致的 metadata 或 JSON-LD。
- 不把旧版本写成“产品矩阵”误导用户。
- 不虚构用户量、获奖、合作机构；不自动生成未审校英文全文。

## 7. 技术与呈现约束

- 纯静态站点，规范域名为 `https://geomky.cloud/`；并入 `gmk3/site/` 后由 `.github/workflows/deploy-site.yml` 在 release gate 通过后部署到 Vercel（`VERCEL_GMK_SITE_PROJECT_ID`）；只发布公开站点文件，不依赖数据库、服务端或运行时框架。
- 语义化 HTML + 极少 CSS；非维基页面无 JavaScript，维基页面仅使用本地原生 JS（搜索 + KaTeX）并提供 `<noscript>` 搜索提示；关闭 CSS / JS 后内容仍可读、可导航、链接可用；语法高亮依赖静态 `<span>`，关闭 CSS 后仍显示完整原始 `.gmk3` 文本；亮 / 暗主题采用 Gruvbox 风格，配色参考 GMK3 内部 Gruvbox 主题与代码编辑器。
- 英文非代码字体使用本地 Jost 可变字体（`assets/fonts/Jost-Variable.ttf`，`font-display: swap`，附 `OFL-Jost.txt` 许可证）；中文回退系统字体，代码保持系统等宽字体；除首页示例橱窗与示例库总览的本地示例预览图（Day/Night 双主题 WebP）外无其他图片资源请求；响应式流式排版，宽表格可横向滚动，320–400px 宽度可读。
- 基本可访问性：颜色对比、可见焦点、跳到正文链接、语义标签、`lang`、标题层级；可横向滚动代码块支持键盘聚焦。
- 性能目标：首屏纯文本为主，本地 Jost 字体使用 `font-display: swap`，无脚本、无远程字体与大图；大示例页（`boring.gmk3`）仅在其自身页面加载。
- 站内相对路径 + 绝对外链；目录页统一尾斜杠；canonical 与 sitemap 一致。
- 不引入 Cookie 弹窗；首版不装分析工具。

## 8. 验收清单

### 内容

- [x] 22 个中文页面与 22 个英文镜像页面均有可见正文、唯一 H1、摘要段、最后更新日期。
- [x] 首屏能回答“是什么 / 不是什么 / 去哪用”。
- [x] GMK3 能力按组覆盖，包含 219 个注册方法（131 个构造方法 + 74 个谓词与布尔运算方法；含 14 组同义/参数顺序变体）、复射影模型、对偶对象、DSL、多视图、三端构建、PNG 离屏/总览预览与文件导出边界等，并注明核对日期。
- [x] AI 页占位、几何证明使用 Lean 形式化研究（GMK3 预期目标）、全局时间参数 T! 驱动动画、图片文件导出未接入等边界清晰可见。
- [x] 历史页覆盖 GMK1/GMK2/GMK3，前两代明确归档；GMK2 主题数写为 12 套。
- [x] 对比表只讲定位与边界，不贬损竞品。
- [x] 全站无禁止性口径或误导性表述。
- [x] 示例库完整收录 `examples/` 现有全部 21 个 `.gmk3` 示例（含 `boring.gmk3` 规模提示）；全部代码文本与仓库原文件逐字一致；高亮作用域与 VS Code TextMate 规则一致，配色为 GMK3 Gruvbox Night。
- [x] 全站 50 页完成中英文双语：右上角语言切换、成对 `hreflang` / canonical / OG / JSON-LD / FAQ、英文 metadata 长度、`sitemap.xml` 50 URL alternate 与 `llms.txt` 中英文索引均通过本地校验。

### 分发

- [x] GMK3 在线版与 GitHub 链接从首页一键可达。
- [x] 三个 GitHub 仓库全部写入页面；GMK1/GMK2 旧版线上入口按作者确认保留并标注归档。
- [x] 旧版入口不与 GMK3 主 CTA 同级；页脚导航与主导航一致，许可证信息已写入。

### 技术 / 检索

- [x] 非维基页面无 JavaScript；维基仅本地原生 JS（搜索 + KaTeX）并提供 noscript 提示；禁用 CSS / JS 后核心内容完整可读。
- [x] 每页 title / description / canonical / OG / Twitter 字段完成。
- [x] `robots.txt`、`sitemap.xml`（当前 296 URL，含全部维基条目，`gen_sitemap.py --check` 通过）、JSON-LD 本地校验通过，FAQ 文本与 JSON-LD 一致；`llms.txt` 覆盖中英文主站、示例与全部 245 个维基条目。
- [x] 初始 HTML（纯静态）包含全部核心事实与 21 个示例完整源码。
- [x] 响应式排版，宽表格与代码块可横向滚动。
- [ ] 部署后运行 Lighthouse（移动端）复测 SEO / 无障碍 / 最佳实践 / 性能。
- [ ] 上线后用 `site:geomky.cloud`、直接抓取与至少一个 AI 检索工具验证可发现、可引用。

### 维护

- [x] 维护者为 Duo / Duo-Star；更新触发器已写入 `content-plan.md`。
- [x] 同步清单已写入维护流程：页面正文、JSON-LD、FAQ、页脚日期、`sitemap.xml` `lastmod`、`llms.txt`、规划文档。
- [ ] 上线后每季度检查一次外链与“当前进展”口径。

## 9. 风险与应对

| 风险 | 后果 | 应对 |
|---|---|---|
| 把 AI-ready 写成已有 AI | 误导用户与 AI，损害可信度 | 统一口径：AI 页占位，DSL 为 AI 协作提供基础 |
| 把 PNG 离屏渲染写成文件导出已上线 | 用户找不到导出入口，官方信源失真 | 区分“离屏渲染 / 总览预览”与“PNG/SVG/PDF 文件导出尚未接入” |
| 旧版本域名变化 | 死链、体验差 | 域名由作者确认；若下线则删除旧版线上链接，只保留 GitHub 与归档说明 |
| 数字与仓库漂移 | 官方信源失真 | 事实表集中管理；不硬编码测试数量；发版前核对方法口径、主题数、日期、平台与边界 |
| 示例库与 `examples/` 漂移 | 示例缺失、源码或统计过期 | 将 `examples/` 增删改名列为维护触发条件；同步总览、详情页、`sitemap.xml`、`llms.txt` 与文档 |
| 页面太薄像导航站 | 搜索价值低、AI 无内容可引 | 栏目页写足解释、边界与比较；示例详情页均含完整源码、统计与方法表 |
| 与 GeoGebra 正面比较引战 | 可信度下降 | 只讲定位差异与选择建议，不使用贬损词 |
| 站点后续复杂化 | 偏离“简单、可抓取” | 保持无框架无 JS；新增功能需先证明不损害抓取与性能 |

## 10. 当前范围

静态站点已实现：中英文主站 50 页与中文维基中心（245 个条目页 + 首页/搜索页）、`assets/style.css`、`assets/wiki.css`、`assets/wiki.js`、本地 KaTeX、`robots.txt`、`sitemap.xml`、`llms.txt`，并通过本地一致性校验。仍不引入前端框架、数据库或服务端运行时；维基由 `site/scripts/build_wiki.py` 离线生成静态页面与搜索索引。
