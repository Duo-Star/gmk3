# gmk3 / GeoMKY 3 开发文档

> 维护中的项目参考文档。目标：无论上下文多长、是否经历模型/对话压缩，
> 人、AI 或第三方都能从这里准确恢复"这个项目是什么、为什么这样做、代码在哪、怎么改"。

最后更新：2027-01-01

## 项目一句话

**gmk3（GeoMKY 3）是一个基于复齐次坐标与射影几何的交互式几何构造 /
可视化软件。** 几何证明是当前版本 GMK3 的预期目标，目前正在使用 Lean 进行形式化研究。它同时：

- 用一套文本 DSL 表达几何构造；
- 用射影自由视角把构造画出来；
- 所有几何构造在射影意义下是**全函数**，没有"这里会失败/消失"的错误分支；
- 把"点对、汆点、合点、线对"等复生量作为一等对象，而不是把它们拆成会跳变的名字；
- 用全局时间参数 `T!` 驱动动画：任意时间点可 O(1) 定位并单遍求值（时间定位 O(1)，单次求值为 O(构造语句数)），无需时间轴状态机或逐帧累积；全函数、无环依赖与图灵不完备共同保证求值必然停机。

在线版本：<https://gmk3.mduo.cloud/>

## 关联网站 / 示例库（geomky.cloud）

- 本地路径：仓库内 `site/`（原 `geomky` 仓库已并入 `gmk3/site`）
- 线上：<https://geomky.cloud/>（静态站点，由 `.github/workflows/deploy-site.yml` 部署到 Vercel）
- 定位：面向用户、搜索引擎与 AI 的官方信息源与分发入口。包含 GMK3 介绍、GMK1/GMK2 历史、中文维基（本地 JS 搜索 + KaTeX 与 134 个构造方法 + 24 个实数（f64）方法 + 74 个谓词与布尔运算方法条目）、全部 `examples/` 示例库（22 个示例的完整源码、静态语法高亮、按 `https://gmk3.mduo.cloud/?ex=<slug>.gmk3` 嵌入的在线预览）、`sitemap.xml` 与 `llms.txt`。
- **同步约定**：GMK3 新增/删除/改名示例，或修改用户可见能力、方法数、对象类型、边界、图片导出状态、启动 URL 约定等事实时，需要同步 `site/` 对应页面、示例库、`site/doc/requirements.md`、`site/doc/content-plan.md`、`site/llms.txt`、`site/sitemap.xml`。网站维护说明见 `site/doc/README.md`。

## 文档阅读顺序

| 文档 | 内容 | 适合谁 |
|---|---|---|
| [architecture.md](architecture.md) | 分层、模块、数据流、不变量、扩展点 | 所有开发者 |
| [geometry.md](geometry.md) | 射影几何模型、复生量、DSL、方法表、解算/绘制/拾取 | 想改几何内核的人 |
| [ui-ux.md](ui-ux.md) | 主题、字体、桌面/手机布局、组件、交互、快捷键、i18n | 想改界面的人 |
| [export.md](export.md) | 图片导出：DSL 导出预设、纯导出帧、离屏 PNG、总览预览矩阵 | 想改导出/总览的人 |
| [cli.md](cli.md) | Headless CLI 与共享方法目录：check / solve / render PNG / search，源码片段机械捕获、CLI 与官网同源 | 想使用或改动 CLI / 方法维基的人 |
| [comments.md](comments.md) | 注释语法、trivia IR、解析/导出、对象列表编辑、右键菜单 | 想改注释/编辑器的人 |
| [action-bar.md](action-bar.md) | 操作栏架构、手排布局表、构造状态机、点获取、待定条 | 想加/调操作的人 |
| [branding.md](branding.md) | 品牌图标体系：SVG 母版、生成脚本、桌面/Web/Android/官网/Linux 产物与 CI 校验 | 改图标、打包或做站点的人 |
| [workflow.md](workflow.md) | 构建、测试、三端、示例、发布、常见坑 | 每天开发的人 |
| [github_push_and_release.md](github_push_and_release.md) | GitHub Actions：push 检查、tag 发布、Android/Linux/Windows 资产 | 发版 / 调 CI 的人 |
| [decisions.md](decisions.md) | 关键设计决策与理由（ADR 风格） | 想理解"为什么"的人 |
| [glossary.md](glossary.md) | 中英术语、DSL 类型码、文件地图 | 查词的人 |
| [ai-context.md](ai-context.md) | 上下文压缩后的高密度交接单 | AI / 新接手者 |

`doc/` 下另有历史/个人笔记，**不是维护中的规范**，只作为研究背景：

- `bubo.md`：复生对象、方法表的早期整理；
- `x.md`：中心 + 共轭直径确定圆锥曲线等讨论；
- `k.md`：与 GeoGebra 的对比、项目动机；
- `c.md`：Cinderella / 射影度量等调研。

## 仓库结构与技术栈

- 顶层：`src/`（Rust 应用/几何内核、`src/bin/gmk3-cli/` 桌面 CLI、`src/export/png.rs` 共享无头 PNG）、`assets/branding/`（品牌母版 SVG 与平台图标生成脚本，详见 [branding.md](branding.md)）、`assets/{icons,web,linux}/`（生成图标与 Linux 桌面入口）、`data/`（方法编辑内容与生成的统一方法目录）、`tools/`（Rust 注册表/源码 AST 导出与 catalog 生成器）、`examples/`（内嵌 `.gmk3` 示例）、`doc/work/`（开发文档）、`site/`（官网 geomky.cloud 与中文维基源码，独立静态站点）、`.github/workflows/`（CI / 发布 / 两个 Vercel 部署）。
- Rust 2024，`egui` / `eframe` / `egui-wgpu` **0.38**，`wgpu` 30；
- 自定义 Material 3 风格组件 + 自绘 wgpu 画布；
- 桌面（Linux/Windows/macOS）、网页（wasm/Trunk）、Android（NativeActivity + Gradle）；
- 内嵌 Jost（normal 线型，默认）与 IM Fell Great Primer（ink 线型）字体；中文兜底在 Android 解析系统 `fonts.xml`，桌面靠系统字体；
- 无第三方 i18n / UI 框架：文案表、组件、菜单都是手写的；
- `site/`：纯静态 HTML/CSS + Python 构建脚本（维基生成、嵌入 DSL 校验），无前端框架/后端；网站开发与需求文档见 `site/doc/README.md`。

## 当前能力（已完成）

- 射影画布：平移/缩放/倾斜、前视/俯视/侧视/镜像侧视、绕鼠标旋转、空白/主要/主要+次要/点状/正三角网格，以及随网格模式自动生效的主网格/三角格点吸附；
- DSL ⇄ 图形双向：解析、诊断、序列化、导入/导出、语法高亮编辑器；
- 246 个注册方法（232 个独立语义：134 构造 + 24 实数（f64） + 74 谓词/布尔运算；另有 14 组同义/参数顺序变体）；点/线/圆锥曲线/骈点/汆点/合点/交叉直线/汆线/汆圆/骈叉线 + 布尔值 + 实数（f64）标量；
- 谓词与布尔运算 `b_*`：Bool 输出、谓词固定容差 `1e-9`，8 个布尔运算（非/与/或/异或/与非/或非/同或/蕴含），telescope 图标显示 T/F，属性栏仅保留信息/颜色/注释；
- 操作栏：按选中类型手排布局，支持多步构造、自动建点、取消回滚；
- 构造待定条：输出命名、参数槽 telescope、点击退回、数值拖动；
- 对象列表实数：只读 chip，点击弹框编辑，不改变几何选中；
- 全局时间参数 `T!` 驱动动画：任意时间点可 O(1) 定位并单遍求值，无需时间轴状态机或逐帧累积；全函数、无环依赖与图灵不完备保证求值必然停机；
- 四主题（Gruvbox/Atom × 亮暗）、中英切换、Jost + CJK 兜底；
- 品牌图标体系：单一 SVG 母版离线生成桌面/Web/Android/官网/Linux 图标与分享图，见 [branding.md](branding.md)；
- 对象列表 telescope 名牌、颜色/线型/粗细/可见/标签/可拖动属性；
- 源码注释（`//`、`/* */`、整行 `#`）随文档保存与导出，可在对象列表就地编辑；
- 示例自动编译期内嵌 + 示例选择弹窗；
- 桌面文件/编辑/设置/帮助菜单、GitHub 链接、版本弹窗（显示 `gmk3 2026.11.27 duo`）；
- 多标签页视图（平面视图 / 压缩视图 / 复仿射视图 / 无限复仿射视图 `complex_infinite_a`），标签独立相机并可序列化到 `.gmk3`；
- 多几何图表：`[geometry name]` + 每图表 `[views name]` 分区，各自独立 `Monkey` 与视图；
- 文件标题 / 副标题 / 注解：版本行之后、第一个分区头之前的注释槽位；
- 两级导航：底部图表栏（贯穿全宽，左侧面板显隐切换、最后一个图表旁 `+` 新建图表）+ 画布属性栏「视图」纵列（最多 3 项局部滚动，标题右侧新建平面/压缩/复仿射/无限复仿射视图按钮）；
- 全局标签页：总览（文件头三行编辑 + 几何图表预览矩阵）/ 代码（可编辑，失焦自动应用 + 错误覆盖层）/ AI（占位）；
- 文档级撤销/重做：仅内存历史（不写入 `.gmk3`），编辑菜单 + `Ctrl/Cmd+Z/Y`，撤销后聚焦发生变化的图表；
- 文件级 `[document]` 记录当前图表 `active=` 与桌面面板显隐（`action_bar` / `object_list` / `properties`）；图表重命名/删除对话框；
- 压缩视图：半球正交投影圆盘，左键平移切点、右键旋转、滚轮缩放；
- 图片导出基础：视图行 `image=WxH@scale` / `export_theme=...` 导出预设、
  纯 `ExportFrame` API（指定视图/活动视图 + 覆写）、离屏 wgpu + 无头 egui 标签渲染、
  总览预览矩阵（4:3、标题在下方、点击打开图表）；
- 无头 CLI（桌面 `gmk3` bin）：
  - `gmk3-cli check` 语法/语义诊断（文本/JSON）；
  - `gmk3-cli solve` 输出 `gmk3.solve.v1` 结构化几何解算数据（多 geometry、style/notes/views、复齐次坐标）；
  - `gmk3-cli render` 无头 PNG（尺寸/主题/geometry/view/字体覆写，复用共享 `src/export/png.rs`）；
  - `gmk3-cli search` 查询与官网方法维基共享的 `data/methods.catalog.json`（含 `--full` 数学说明/示例/Rust 源码片段）；
- 共享方法目录：`data/methods/*.json` 编辑内容 + Rust `METHODS` 注册表 → `tools/gen_method_catalog.py` 生成统一目录与 CLI 编译期数据；Rust eval/geo 核心源码片段由 `tools/method_export.rs` 用 `syn` 机械捕获。

## 快速开始

```bash
cargo run                     # 桌面调试
cargo test                    # 单元测试
trunk serve --open            # 网页调试
trunk build --release         # 网页打包
cargo build --release         # 桌面发布

# 品牌图标（母版 -> 各平台产物 / 漂移检查）
cd assets/branding && npm ci && npm run icons && npm run icons:check
cd ../..

# 桌面 CLI（无头）
cargo run --bin gmk3-cli -- check examples/pakoo.gmk3
cargo run --bin gmk3-cli -- solve examples/pakoo.gmk3 --pretty
cargo run --bin gmk3-cli -- search 交点 --json --full
cargo run --bin gmk3-cli -- render examples/pakoo.gmk3 -o /tmp/pakoo.png

# 方法目录（修改 method.rs 或 data/methods/*.json 后）
python3 tools/gen_method_catalog.py         # 生成 data/methods.catalog.json + CLI 编译期数据
python3 tools/gen_method_catalog.py --check # CI 漂移检查

# 官网 / 维基（在 site/ 目录下；或 VS Code "Site: npx serve ." / winc "site"）
cd site
python3 scripts/gen_method_wiki.py   # 从共享 catalog 生成 232 个方法条目
python3 scripts/validate_wiki_dsl.py # 校验所有嵌入 DSL
python3 scripts/build_wiki.py        # 生成 wiki/ 静态页面与搜索索引
python3 scripts/gen_sitemap.py       # 生成 sitemap.xml 并同步 llms.txt 维基索引
npx serve .                          # 本地预览 geomky.cloud 站点
```

Android 见 [workflow.md](workflow.md) 或 `android/README.md`。

## 最重要的三条不变量

1. **几何是全函数**：任何构造都产出有定义的射影对象；零对象表示退化，
   不写错误分支、不抛几何错误。
2. **DSL 与 UI 共享同一事实源**：`Monkey` 是几何 IR；UI 只是它的前端。
   画布选中、操作栏、构造中的高亮**不属于 IR**。
3. **操作栏布局是手写表**：核心不自动推导"某对象有哪些操作"；
   增删、排序、分组、大/小按钮都在 `src/gmk3_app/actions/layout.rs` 里手调。
