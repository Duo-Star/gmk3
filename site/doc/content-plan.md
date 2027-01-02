# geomky.cloud 页面与内容规划

> 本文件只记录页面结构、信息架构、示例库计划与维护流程；不保存页面文本草稿，页面文本直接由站点 HTML 维护。
> 事实基准：GMK3 仓库文档与 `examples/` 2026-12-28；中英文主站各 26 页与中文维基（246 个条目页 + 首页/搜索页）已实现并通过本地校验。

## 1. 页面地图

```
/                               首页（总览与分发）                          index.html
├── /gmk3_doc/                  文档                                         gmk3_doc/index.html
├── /examples/                  示例库总览（现有全部 .gmk3 示例）             examples/index.html
│   └── /examples/<slug>/       22 个示例详情页（完整源码 + 语法高亮）       examples/<slug>/index.html
├── /gallery/                   历史画廊：GMK1 → GMK2 → GMK3 轨迹与展品画廊     gallery/index.html
├── /wiki/                      中文维基中心（搜索 + 条目）                   wiki/index.html
├── /en/                        以上非维基页面的英文镜像（路径一致）         en/...
├── /assets/style.css           极简响应式样式（系统亮暗色，无 JS）          assets/style.css
├── /assets/fonts/              Jost 拉丁可变字体 + OFL 许可证               assets/fonts/
├── /assets/examples/           示例主代表与全部 geometry 预览 WebP + manifest   assets/examples/
├── /assets/elaina_q.jpg        首页作者卡片头像                                assets/elaina_q.jpg
├── /robots.txt                 抓取规则 + sitemap 声明                       robots.txt
├── /sitemap.xml                299 个可索引 URL + lastmod + hreflang alternate sitemap.xml
└── /llms.txt                   机器可读事实、中英文示例索引与链接            llms.txt
```

导航：`文档`（/gmk3_doc/） · `示例库`（/examples/） · `维基`（/wiki/） · `画廊`（/gallery/） · `在线体验`（gmk3.mduo.cloud） · `GitHub`（Duo-Star/gmk3） · 右上角语言切换（`中文 / EN`，链到当前页对应语言版本；维基目前仅中文，EN 暂链英文首页）。英文页对应导航为 `Docs / Examples / Wiki / History / Try Online / GitHub`，切换回中文对应页。
内页面包屑：`首页 / 当前页` 或 `首页 / 示例库 / 示例标题`，首页可点击回 `/`。
页脚：GMK3 在线版与源码、GMK1/GMK2 归档仓库、首页 / 示例库 / GMK3 深页 / 历史页导航、最后更新日期、许可证（GMK1 Apache-2.0；GMK2、GMK3 MIT）。

## 2. 首页 `/`

**目标**：首屏建立定位；一页内完成“是什么 → 为什么不同 → 现在有什么 → 历史和入口 → 问答与英文摘要”。

**结构区块（已实现）**

1. **首屏**
   - H1：GeoMKY 3（GMK3）
   - 一句话定义
   - 明确说明“几何证明是当前版本 GMK3 的预期目标，正在使用 Lean 形式化研究”，并说明 GMK1/GMK2 为已归档历史原型
   - 主 CTA：在线体验；示例图书馆按钮（22 个）；次 CTA：GitHub 源码；内部链接：GMK3 深页
   - 维基搜索框：非 JS GET 表单提交到 `wiki/search/`（英文首页提交到 `../wiki/search/`），字段名 `q`，直接复用维基搜索页
   - 示例图书馆橱窗：CSS 无限横向流水线展示全部 22 个示例的主代表预览图（由 `gmk3-cli render` 生成的 `assets/examples/<slug>/geometry-N-{day,night}.webp`，页面用 `<picture>` 按系统主题反向切换：日间站用 Night 图、夜间站用 Day 图），链到对应示例页，悬停/聚焦暂停，减少动效偏好下静止换行
2. **30 秒速览**
   - 5 项事实卡：定位、几何基础、核心能力（247 个注册方法（135 个构造方法 + 24 个实数（f64）方法 + 74 个谓词与布尔运算方法），注明 14 组同义/参数顺序变体）、表达方式、运行形态
   - 标注事实核对日期
3. **三个直观现象**
   - 无穷远直线进入视野与压缩视图
   - 骈点作为整体对象
   - 投掷代数计算器（点、直线与无穷远结构；射影关联与调和构造）
4. **核心能力（6 组卡片）**
   - 复射影几何内核与全函数构造
   - 对偶与复合对象
   - 以圆锥曲线为中心的方法族
   - 文本驱动的 `.gmk3` 文档（卡片链接到示例库 `/examples/`）
   - 画布、交互与多视图（区分对象列表编辑、属性栏编辑与构造解释）
   - 三端与实现（平台边界、示例内嵌、PNG 离屏仅用于总览预览）
5. **架构精神（5 条）**
   - 复射影统一；对偶是结构；DSL 是唯一事实源、UI 是前端；语法与诊断服务人与程序；克制依赖与热路径可预期；链接到 `/gmk3_doc/#architecture`
6. **开发进展与当前边界**
   - 已落地能力（含全局时间参数 `T!` 驱动的动画）；明确边界（Lean 形式化几何证明研究进展、AI 占位、无 GPL、标签与文档面板待办、构造详情占位、图片文件导出未接入、`f64` 边界）；后续方向（目标而非时间表）
7. **从 GMK1 到 GMK3**
   - 三代简要时间线，链到 `/gallery/`
8. **开始使用**
   - GMK3 在线版与 GitHub；GMK1/GMK2 归档仓库；旧版线上入口以历史页为准；许可证说明
   - 作者个人网站入口卡片：头像（`assets/elaina_q.jpg`）与 `https://www.mduo.cloud/` 链接
9. **常见问题（8 条，全部可见并标记 FAQPage）**
   - 定义、与 GeoGebra 差异、AI 功能、几何证明与 Lean 形式化、全函数构造、旧版维护状态、适用人群、`.gmk3` 文件
10. **English Quick Facts（`lang="en"`）**
    - 英文定义、核心事实、系列历史与定位
11. **页脚**
    - 维护者、站点导航、仓库链接、最后更新日期、许可证

## 3. GMK3 深页 `/gmk3_doc/`

**目标**：提供关于 GMK3 的完整官方说明，可供用户与 AI 引用。

**结构区块（已实现）**

1. **定义 + 事实表**：名称、在线版、源码、状态、技术栈、平台、方法规模（219 个注册方法：131 构造 + 74 谓词/布尔运算；含 14 组变体）、界面、图片导出边界、许可证；事实核对日期
2. **它要解决什么问题**：分支/跳变/消失、圆锥曲线构造限制、文本复现问题；复射影统一模型
3. **几何模型**
   - CP²、齐次坐标、无穷远直线、虚圆点 I/J、`f64` 复数、内置常量
   - 11 类对象（含布尔值）表：Dot / Line / Conic / Ddot / XLine / Tdot / TLine / Tcir / Qdot / DXLine（注明渐近线/切线对属 XLine，骈叉线用于准线、合点的骈叉线等）
   - 全函数、对偶、无对象消失；`f64` 数值与容差边界说明
   - 复合对象的意义
4. **几何构造能力**
   - 219 个注册方法（131 个构造方法 + 74 个谓词与布尔运算方法；14 组同义/参数顺序变体）与方法元数据
   - 圆锥曲线构造族：五点、四点+切线、三点+两切线、中心+三点、中心+切线、两点+切线/两切线定抛物线、四切线+切点、极线/极点/共轭/焦点/准线/渐近线
   - 经典几何与整体结构：四心、圆族、经典点线、对称与反演、切线/极线/极点与对偶结构
   - 示例概述与投掷代数计算器范围（仅点、直线与无穷远结构）
5. **交互、文档与视图**
   - `.gmk3` 分区与文件头、可选 `[views]`、构造行、属性、注释、代码页自动应用与诊断、内存撤销
   - 画布控制、压缩视图、操作栏、多步构造与回滚、单选设计
   - 对象列表与属性栏职责区分
   - 多几何、多视图、总览、代码、AI（占位）全局页
   - **示例库入口（`#example-dsl`）**：说明 22 个示例已收录于 `/examples/`；展示果谷定理、帕斯卡、投掷代数代表卡片与示例库按钮
6. **架构与工程（`#architecture`）**
   - 数据流：`.gmk3` → Document/Geometry → Monkey IR → solve → 绘制/拾取/导出帧
   - 不变量与工程原则；平台与边界；自动化测试覆盖范围说明（不写测试数量）；wasm 字体说明；PNG 离屏管线边界
7. **对教育、科普、AI 协作与几何探索的意义**
   - 教育、科普、AI 协作的可执行文本几何层、几何能力强项与边界；明确 AI 页为占位、几何证明使用 Lean 形式化研究（GMK3 预期目标）、动画由全局时间参数 `T!` 驱动
8. **与同类软件的定位差异**：GeoGebra、Desmos、Cinderella、定理证明工具（只讲定位、适用边界与选择建议）
9. **开发进展与路线图**：已落地、当前边界与待办、后续方向；事实核对日期
10. **适合谁 / 不适合谁**
11. **开始使用**：在线体验、GitHub、示例库、历史页、返回首页、`doc/work/` 与 `examples/` 入口
12. **结构化数据**：`SoftwareApplication` + `BreadcrumbList`（首页 > GeoMKY 3）

## 4. 示例库 `/examples/` 与示例详情页 `/examples/<slug>/`

**目标**：把 GMK3 仓库 `examples/` 中现有全部 `.gmk3` 示例做成可浏览、可引用、可复制源码的静态示例图书馆；当前收录 22 个示例，全部生成独立详情页。

### 4.1 示例库总览页结构

- H1 + 说明（完整收录 `examples/` 全部 22 个示例；每例独立页面、完整源码与静态语法高亮；应用内通过“文件 → 加载示例”打开）
- 来源与核对日期、分类导航
- 5 个分类卡片网格；每张卡片含主代表几何预览图（`assets/examples/<slug>/geometry-N-{day,night}.webp`）、标题链接、摘要、源文件名、图表数、构造语句数、行数
- 结构化数据：`CollectionPage` + `ItemList`（22 个示例）+ `BreadcrumbList`（首页 > 示例库）

### 4.2 分类与示例（22 个）

| 分类 | 数量 | 示例（slug） |
|---|---|---|
| 阿沫时图书馆（Amos Lib） | 3 | `calculate`（投掷代数计算器）、`pakoo`（果谷定理）、`duo_tangent_bisector_theorem`（朵·相切平分定理） |
| 经典几何定理 | 5 | `desargues_theorem`（笛沙格定理）、`simson_theorem`（西姆松定理）、`radical_axis`（根轴演示）、`newton`（牛顿三大几何定理）、`grocery`（杂货铺） |
| 阿波罗尼奥斯蜡板（Apollonius Wax Tablet） | 11 | `pascal_theorem`（帕斯卡定理）、`brianchon`（布利安桑定理）、`nine_point_conic`（九点圆锥曲线定理）、`conic_ruler`（圆锥曲线尺）、`conic_birthday`（圆锥曲线构造相关）、`construction`（圆锥曲线作图问题）、`about_ellipse`（探索椭圆）、`about_parabola`（探索抛物线）、`about_hyperbola`（探索双曲线）、`polarity`（极化与极倒曲线）、`pole_polar`（极点极线：四个经典性质） |
| 三角形与整体结构 | 1 | `triangle`（三角形，含内切圆/旁切圆、六心与欧拉线、科斯尼塔点、九点圆、费尔巴哈定理五个图表） |
| 图案实验 | 2 | `boring`（无聊：大规模构图压力示例）、`animation`（动画） |

### 4.3 示例详情页结构

1. 面包屑：首页 / 示例库 / 示例标题
2. H1 + 摘要
3. 事实表：源文件与 GitHub 原文链接、几何图表数量与名称、构造语句数 / 所用注册方法数 / 视图定义数、源码行数与字节数、所属版本（链到 `/gmk3_doc/`）、许可证 MIT
4. 在线预览：原生 `<iframe>` 嵌入 GMK3 在线版 `https://gmk3.mduo.cloud/?ex=<slug>.gmk3`，延迟加载，并提供在新窗口打开的链接
5. 使用说明：GMK3“文件 → 加载示例”、复制源码保存或通过在线版查看
6. 所用构造方法：列出源码中实际出现的全部方法代码
7. 完整 `.gmk3` 源码：`figure.code-card` + `pre.dsl-highlight`，预生成静态 `<span>` 高亮，文本与仓库原文件逐字一致；附 GitHub 原文件链接
8. 上一个 / 下一个示例导航；返回示例库、GMK3 深页与 GitHub 原文链接
9. `boring.gmk3` 额外显示规模提示（7454 行、7434 条构造语句、3 个几何图表）
10. 结构化数据：`SoftwareSourceCode` + `BreadcrumbList`（首页 > 示例库 > 示例标题）

### 4.4 语法高亮方案

- 作用域参考 `editors/vscode/syntaxes/gmk3.tmLanguage.json`：注释（`//`、`/* */`、整行 `#`）、分区头（`[document]`、`[geometry 名字]`、`[views 名字]`）、方法名、属性 `#`、颜色/线型/样式 token、属性键与 `=`、`view`/`active` 关键字、内置常量（XA!/YA!/INF!/I!/J!）与时间符号 T!、数字、标点、Unicode 标识符、字符串与转义字符。
- 生成方式：离线将每个示例转换为静态 `<span class="c-*">`；CSS 位于 `assets/style.css`，配色参考 GMK3 固定的 Gruvbox Night 编辑器与暗色对象色板；无 JavaScript。
- 校验要求：每个详情页去除标签后的源码文本必须与 `examples/<slug>.gmk3` 原文件逐字一致。

## 4.5 英文镜像 `/en/`

- 英文页面与中文页面一一对应：`/en/`、`/en/gmk3_doc/`、`/en/examples/`、`/en/examples/<slug>/`、`/en/gallery/`。
- 所有英文页使用 `lang="en"`，右上角语言切换回到同一页面的中文版本；中文页对应切到 `/en/...`。
- 每个中英文页配对 `hreflang="zh-CN"`、`hreflang="en"`、`hreflang="x-default"`（指向中文页），canonical 指向当前语言自身 URL，`og:locale` 对应 `zh_CN` / `en_US` 并带 alternate。
- 英文页的 title、description、OG / Twitter、JSON-LD（BreadcrumbList 名称、FAQ 文本、SoftwareSourceCode 描述等）、正文、导航与 alt 全部为英文；示例页保留相同 `.gmk3` 源码与静态高亮 DOM；中文页保留原 English Quick Facts。
- `sitemap.xml` 由 `scripts/gen_sitemap.py` 生成，同时收录中英文 52 个 URL（每条带 `xhtml:link` alternate）、维基首页与全部 246 个条目（共 299 个可索引 URL）；`/wiki/search/` 与 `/history/` 重定向页因 `noindex` 排除；`llms.txt` 维基索引同步全部条目。

## 4.6 维基中心 `/wiki/`

- 当前仅中文，入口位于 `/wiki/`，可搜索资料库；已收录 246 个条目：射影几何、扩展欧几里得平面、虚圆点、圆锥曲线 4 个基础概念，复生量总览与 7 个复生量概念，135 个构造方法、24 个实数（f64）方法及 74 个谓词与布尔运算方法条目与总览页。
- 页面结构：`/wiki/` 首页（搜索框、分类卡片、标签与条目列表）、`/wiki/search/` 搜索页（实时搜索、关键词高亮、`?q=` 同步）、`/wiki/<slug>/` 条目页（摘要、正文、公式、标签、相关条目、面包屑与 JSON-LD）。
- 内容源：`wiki-src/entries/*.html`（front matter + HTML 正文）；生成命令 `python3 scripts/build_wiki.py`；生成产物为 `wiki/` 与 `wiki/search-index.json`。
- 公式：本地 KaTeX（`assets/katex/`，CSS / JS / WOFF2 字体 / LICENSE）在浏览器端渲染 `\(...\)` 与 `\[...\]`。
- 搜索：`assets/wiki.js` 读取 `wiki/search-index.json`，对标题、别名、标签、小标题、摘要、正文加权检索；无外部服务。
- SEO：维基首页含 `CollectionPage` + `ItemList` + `WebSite/SearchAction` + `BreadcrumbList`；条目页含 `Article` + `BreadcrumbList`；搜索页 `noindex,follow`；维基 URL 已加入 `sitemap.xml` 与 `llms.txt`。

## 5. 历史画廊 `/gallery/`

**目标**：讲清三代谱系，保存历史资产，把旧版本流量导向归档仓库与旧版归档入口，同时不稀释 GMK3 焦点。

**结构区块（已实现）**

1. H1 + 摘要：三次取舍；当前主线为 GMK3；GMK1/GMK2 已归档；链接到 GMK3 与在线体验
2. 时间线：GMK1（2024，Android/AndroLua/Lua + 原生 Canvas）→ GMK2（Flutter/Dart，原型展品，已归档）→ GMK3（Rust，持续开发）
3. 三代一览表：技术栈、几何基础、表达方式、核心抽象（注明 GMK2 另有基础 TPoint）、方法/指令规模（GMK2 60 注册方法 / 13 示例；GMK3 219 个注册方法（131 构造 + 74 谓词/布尔运算）含 14 组变体）、动态能力、验证能力、工程状态、定位
4. GMK1 介绍：`.gmk` / `.gp` / `.lua` 文件形态、Sun 与 MathForest；参数索引、GPL 随机验证（非形式化证明，不输出具体反例生成器）、移动三合一；局限；归档状态与 GitHub / 旧版线上归档入口
5. GMK2 介绍：文本语言与注释、元信息、样式指令、标准化导出；复生对象与数字；参数化圆锥曲线；`time`、几何滑块、波动连接、12 套主题与 18 命名色；局限；归档状态与 GitHub / 旧版线上归档入口
6. GMK3 当前主线摘要，链到 `/gmk3_doc/`
7. 变与不变：继承升级项（含全局时间参数 `T!` 驱动的动画）；未继承/主动取舍项（GMK2 Lua 时间轴编辑器、几何滑块、12 套主题、波动连接；GMK1 GPL 与 Lua；低门槛手机工具流）
8. 归档入口与当前主线表：GMK3 在线 + GitHub；GMK2 / GMK1 GitHub 归档仓库 + 旧版线上入口（归档，不再维护）
9. 历史 FAQ（3 条，全部可见并标记 FAQPage）
10. 结构化数据：`BreadcrumbList`（首页 > 历史）+ `FAQPage`

## 6. 分发链接矩阵

| 位置 | 目标 | 形式 | 状态 |
|---|---|---|---|
| 首页首屏主 CTA | <https://gmk3.mduo.cloud/> | 主按钮 | 已实现 |
| 首页首屏次 CTA | <https://github.com/Duo-Star/gmk3> | 次按钮 | 已实现 |
| 全站导航 | `/examples/`、GMK3 在线版、GMK3 GitHub | 站内链接 + 外链 | 已实现 |
| 首页示例入口 | `/examples/` | 正文链接 | 已实现 |
| 首页入口区 | GMK3 在线版 / GitHub、GMK1/GMK2 归档仓库、历史页 | 表格链接 | 已实现 |
| GMK3 深页 | 示例库入口 + 在线体验 + GitHub + 历史页 + 首页 | 卡片与正文链接 | 已实现 |
| 示例库总览 | 22 个示例详情页 + 栏目页 + GMK3 在线版 / GitHub | 卡片与导航链接 | 已实现 |
| 示例详情页 | 返回示例库、前后示例、GMK3 深页、GitHub 原文件、在线体验 | 正文链接 | 已实现 |
| 历史页 | GMK1 / GMK2 归档仓库与旧版线上归档入口 | 次要链接 | 已实现 |
| 页脚 | 首页 / 示例库 / GMK3 深页 / 历史页、GMK3 在线版、三个 GitHub 仓库 | 文本链接 | 已实现 |

所有外链使用 HTTPS 并加 `rel="noopener"`；站内使用相对路径；目录页统一尾斜杠。

## 7. 数据项与事实维护表

| 项 | 当前值 | 来源 | 更新触发 |
|---|---|---|---|
| 产品名 | GeoMKY 3（GMK3），仓库名 `gmk3` | GMK3 README | 更名时 |
| 状态 | 当前唯一持续开发主线 | 作者说明 + README | 状态变化时 |
| 在线版 | <https://gmk3.mduo.cloud/> | GMK3 README | 地址变化时 |
| 几何模型 | CP²、齐次坐标、无穷远线、虚圆点 I/J、`f64` 复数 | `doc/work/geometry.md`、源码 | 模型变化时 |
| 对象类型 | 11 种：Dot / Line / Conic / Ddot / XLine / Tdot / TLine / Tcir / Qdot / DXLine / Bool | `geometry.md`、`monkey/mod.rs` | 类型变化时 |
| 方法数 | 219 个注册方法（131 个构造方法 + 74 个谓词与布尔运算方法），其中 14 组为同义/参数顺序变体 | `geometry.md`、`monkey/method.rs` | 方法表变化时 |
| 平台 | 源码面向桌面 Linux/Windows/macOS、Web（wasm/Trunk）、Android | 架构/工作流文档、`Cargo.toml` | 平台变化时 |
| 技术栈 | Rust 2024、egui/eframe/egui-wgpu 0.38、wgpu 30 | `Cargo.toml`、`Cargo.lock` | 版本变化时 |
| 主题 / 语言 | 4 主题（Gruvbox/Atom × 亮暗）、中/英 | 主题与 i18n 源码 | 变更时 |
| 图片导出 | PNG 离屏渲染与编码用于总览缩略图；PNG/SVG/PDF 文件导出与保存/下载入口未接入；SVG/PDF 在路线图 | `doc/work/export.md`、导出源码 | 文件导出上线时 |
| AI | AI 页占位；无内置助手；DSL 为协作基础 | GUI 源码、README | AI 上线时 |
| 证明 | 几何证明是当前版本 GMK3 的预期目标，正在使用 Lean 形式化研究 | README | 研究进展变化时 |
| GMK1 | 2024，Android + AndroLua/Lua + 原生 Canvas；参数索引/GPL 随机验证/Lua/MathForest；已归档 | GMK1 README、`doc/exhibits.md`、源码 | 状态变化时 |
| GMK2 | Flutter/Dart + CustomPainter；60 注册方法、13 demo、12 套已实现主题、18 命名色；C1 不完整；已归档 | GMK2 README、`doc/README.md`、源码 | 状态变化时 |
| 许可证 | GMK1 Apache-2.0；GMK2 / GMK3 MIT | 各仓库 LICENSE | 变更时 |
| 版本展示 | 页面正文不展示版本号；JSON-LD 中 GMK3 version 为 `0.1.0`（`Cargo.toml`） | `Cargo.toml`、版本弹窗源码 | 发版时决定是否同步 |
| 示例库 | `examples/` 现有 22 个 `.gmk3` 示例全部收录；源码逐字一致并静态高亮 | GMK3 `examples/`、`editors/vscode/syntaxes/gmk3.tmLanguage.json` | 示例增删 / 改名 / 内容变化时 |
| 测试数量 | 官网不展示具体测试数，只说明覆盖范围 | — | — |

## 8. 维护流程

1. 事实源：GMK3 仓库文档、源码、`examples/` 与各仓库 README / LICENSE。
2. 更新触发条件：方法数或操作顺序变体数变化；新平台 / 新功能（AI、文件导出、Lean 形式化证明等）上线；主题或语言变化；版本或状态变化；旧域名变化；架构或边界重大变化；`examples/` 示例新增 / 删除 / 改名 / 内容变化；语法高亮规则更新。
3. 更新动作：
   - 修改受影响 HTML（栏目页、示例库或示例详情页）；
   - 同步 JSON-LD、FAQ 文本（确保与可见内容一致）；
   - 更新页脚日期与事实核对日期；
   - 运行站点脚本后用 `gen_sitemap.py` 自动更新 `sitemap.xml`（含示例与维基 URL 与 `lastmod`）与 `llms.txt` 维基索引，CI 用 `--check` 校验；
   - 概念条目变化时修改 `site/wiki-src/entries/`；方法内容变化时修改仓库根 `data/methods/*.json`，在仓库根运行 `python3 tools/gen_method_catalog.py` 更新共享目录；随后在 `site/` 运行 `python3 scripts/gen_method_wiki.py`、`python3 scripts/validate_wiki_dsl.py`、`python3 scripts/build_wiki.py`、`python3 scripts/gen_sitemap.py`，并同步文档；
   - 示例 `.gmk3` 内容/geometry 变化时，先 `cargo build --bin gmk3-cli`，再在仓库根运行 `python3 site/scripts/gen_example_images.py`（生成全部 geometry 的 Day/Night 双主题 WebP 与 `site/assets/examples/manifest.json`（v2）），并同步更新 `/examples/` 与首页主代表图片引用（新增/删除示例还需更新示例页面本身）；
   - 同步 `doc/README.md`、`doc/requirements.md`、`doc/content-plan.md`、`doc/history.md` 中受影响的记录。
4. 每季度检查一次外链与“当前进展”口径；GMK3 有重大版本时立即检查。

## 9. 待办与待确认

- [x] 官网并入 `gmk3/site/`，由根仓库 `.github/workflows/deploy-site.yml` 在 release gate 通过后构建并部署 `geomky.cloud` 到 Vercel（`VERCEL_GMK_SITE_PROJECT_ID`）。
- [ ] 首次 Vercel 部署后确认自定义域名 `geomky.cloud` / `www`、HTTPS 与 DNS 生效。
- [ ] 部署后执行 Lighthouse、抓取测试、`site:` 查询与 AI 检索验证。
- [x] 将 `sitemap.xml` 与 `llms.txt` 的维基索引扩充到全部 246 个条目（`scripts/gen_sitemap.py` 自动生成与校验）。
- [ ] 当 GMK3 仓库 `examples/` 增删或改名示例时，重新生成示例库总览与详情页，并同步 `sitemap.xml`、`llms.txt`、文档中的数量与分类（当前 22 个）。
- [ ] 决定 JSON-LD 中 GMK3 版本是否继续使用 `0.1.0` 或改为日期式版本；页面正文当前不展示版本号。
- [x] 增加完整英文镜像站点（`/en/` 下 26 页，与中文页一一对应，含语言切换、hreflang、sitemap alternate 与英文 llms 入口）。
- [ ] 是否增加 `/facts/`、更新日志页等后续栏目。
- [x] 搭建维基中心 `/wiki/`：内容源 `wiki-src/`、生成脚本 `scripts/build_wiki.py`、本地 KaTeX 公式渲染、客户端搜索索引与首批 4 个条目（射影几何、扩展欧几里得平面、虚圆点、圆锥曲线）。
