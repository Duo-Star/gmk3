# 开发历史

> 记录站点工程、文档与结构的演进；页面文本与上站内容直接维护在 HTML 中，不在本文件保存草稿。

## 2027-01-02

- **竖屏 BottomSheet 提手间距收紧**：上边缘提手区域高度由 18px 压到 14px、顶部内边距 6px 降为 3px，并取消提手与内容之间的布局项间距，使提手更贴近下方内容。

- **复视图信息区对齐微调**：`rot` 矩阵每个分量固定三位小数并配合等宽字体、符号位对齐与固定宽度确保行列绝对对齐；信息标题行右对齐「复制」下划线按钮右侧保留 8px 边距。

- **复视图信息区排版整理**：`rot` 3×3 矩阵改为 9 个紧凑 `M3DragValue` 数值拖动器（编辑后自动重新正交归一并更新约束），与左侧 8 个中心/半宽拖动器保持同一行并调整间距/字号以防溢出；移除下方独立的「视角数值」文本分区，保留信息标题行右对齐下划线式复制按钮。

- **界面细节修正**：竖屏所有 BottomSheet 顶部小提手下方的紧邻分割线移除；视图列表标题行三个新建视图按钮末尾保留 8px 右边距；复视图「信息」区 8 个中心/半宽数值改为 `M3DragValue` 数值拖动器，右侧以竖分割线并列显示只读 3×3 `rot` 正交旋转矩阵，复制按钮移至「信息」标题行右对齐并采用下划线式文本按钮。

- **复视图默认视角与按钮样式**：默认视角切换为指定标准观察姿态（`rot` 远离方向约 `(-0.4840, 0.3352, 0.8083)`，保持地平线锁定）；复视图属性栏「默认」快捷视角按钮改用主题主色实心样式，其余三个面预设保持普通描边样式。

- **复视图标准面视角与墙体极限更新**：按实测 Y 复面观察角度标准化三个面预设——保护极限/贴墙位置调整为 `0.09`（硬边界 `0.04`，按相同相对缓冲比例保留增量柔和手感与回弹）；实面与 Y 复面预设采用主导面 `≈0.9919`、另两面贴墙 `0.09`（标准 Y 方向即 `(-0.99, 0.09, 0.09)` 归一化），X 复面预设令 Y 面贴墙 `0.09`、X 面保持 `0.8` 主导并取 Real 面剩余分量，使 `X_re` 屏幕方向尽量水平（约 7°）；所有预设保持地平线锁定。

- **复视图旋转手感与绘制细节修正**：正方体框架 12 条棱改到网格/坐标轴/几何线之后绘制（仅保留彩色坐标轴指示轴最后），避免网格线压住边框；墙角视角约束改为增量式柔和阻力（保留已压入深度、朝墙位移按 `f = 1 - x³` 衰减，前段更柔顺、临近硬边界才压紧，仍保证不穿墙不翻面，松手回弹约 0.26s）；复视图拖动旋转改为 Turntable orbit / 地平线锁定：以世界 Up 轴 `Y_re` 为参考，水平拖拽只做绕世界 Up 的 yaw、垂直拖拽绕当前水平屏幕右轴做 pitch，每步重建正交姿态且禁止无显式 roll 手势引入滚转（预设与复点动画同样保持地平线锁定）。

- **复视图界面名称与框外延展开关**：复仿射视图显示名改为「复视图」（English: Complex view），新建视图按钮图标改为简单正方体（移除三条延伸射线）；新增属性栏复选框「延展到正方体框架外」（默认开启，DSL `extend=1|0` 参与 `.gmk3` 序列化）；关闭后网格、坐标轴、刻度、点、实对象与拾取均限制在正方体框架三面 `[0,1]^2` 内，恢复最初有限复视图外观。

- **新增复齐次点构造方法与复仿射视图复自由点取点**：方法表新增 `d_cxyz_f_f_f_f_f_f`（复齐次点，六个实分量按 `x_re, x_im, y_re, y_im, z_re, z_im` 构造 `(x_re+i·x_im : y_re+i·y_im : z_re+i·z_im)`）。复仿射视图下点工具与等待点参数的构造支持「实面一次点击生成实点」或「X/Y 两个复面各点击一次生成复点」两种或选路径：复面首击以虚影暂存并持续显示，悬停另一复面显示合成复点在 X/Y 两虚面的预览虚影，第二击合并生成 `d_cxyz_f_f_f_f_f_f`；同面重复点击更新暂存，实面点击清除暂存；各面按该面网格吸附。同步更新方法目录、中文维基条目（新增复齐次点页与 246 个条目统计）、站点计数与开发文档。

## 2027-01-01

- **复仿射视图合并为墙角三面无限延伸版（统一 ID `complex`）**：新版本替代原有限复仿射视图，移除 `complex_infinite_a` 独立模式与第四视图按钮，名称与 DSL 统一回旧 ID `mode=complex`。三面沿 `‑X_re/+Y_re`、`‑X_re/+X_im`、`+Y_re/+Y_im` 象限无限延伸，旋转中心为正方体体心，`[0,1]³` 与四条彩色指示轴保留为局部参照；取消边缘/世界半透明渐隐，全部实色绘制，改用 8 棱世界上限、视口反投影裁剪与网格数量上限保底。正方体框架改为独立实色中灰（与网格线区分且浅于坐标轴）；四条指示轴与棱等长、轴名位于顶点；三面 6 个坐标轴名称使用对应轴色（轴线仍为主题轴色）。新增三面墙角视角保护（法向可见余量保护极限 0.18 / 硬安全边界 0.08，拖拽非线性橡皮筋阻力、松手回弹、不翻面），复仿射属性栏新增「默认 / 实面 / X 复面 / Y 复面」四个快捷视角按钮，切换与回弹共用 `ViewAnim` 的 slerp + smoothstep 姿态动画；属性栏保留可复制的「视角数值」文本（`mode/xre/yre/xim/yim/rot`）。

## 2026-12-31

- **新增复仿射视图（三面复点）**：新增第三种视图类型 `ViewKind::Complex`（DSL `mode=complex`，兼容 `complex_affine`），通过 `view/complex.rs` 的 `ComplexCamera` 以三个相邻正方体面 `X_re-Y_re` / `X_re-X_im` / `Y_re-Y_im` 展示复仿射点 `X=x/z, Y=y/z`（`z=0` 不绘制）；`X_im`/`Y_im` 沿同一纵深方向平行错开，绕正方体中心正交旋转。实对象仍只在实面按既有规则绘制；虚点以及虚骈点/合点/汆点的复分点只在 X/Y 两个虚平面绘制投影点（不在实面绘制点），选中时显示**跨面辅助连线**（实面向共享边作垂线，虚面内从垂足连到投影；颜色为对象主色与选中光晕色之间的同名淡色，实面上的辅助连线仍然绘制）；非实骈点/合点/汆点选中时在 X/Y 两个虚平面内各绘制一条**复合对象配对指示线**（动态波浪，不跨面）；三面坐标刻度在坐标轴移出观测窗口时仍贴对应边缘标注；实面平移/缩放同步共享轴，两个虚面仅沿虚轴平移、滚轮仅缩放该虚轴；拖动立方体轮廓外旋转框架。新增复仿射视图外圈四条彩色坐标轴指示轴（`X_re` 红、`Y_re` 绿、`X_im` 黄、`Y_im` 蓝，颜色/位置按设计稿、长度统一 1.15 棱，末端标轴名）；新增复仿射视图属性、视图列表新建按钮（简单正方体图标，无中心加号；默认主要+次要网格）、DSL 字段 `xre/yre/xim/yim/rot` 与三面拾取/标签/导出/CLI 支持；本轮不做复仿射视图点拖动。

## 2026-12-30

- **自由点齐次化与灭线吸附**：界面自由点构造由 `d_xy_f_f` 改为 `d_xyz_f_f_f`（有限点 `z=1`，待定条显示三个齐次实数分量；`d_xy_f_f` 保留在方法表以兼容旧文档）；显示灭线时，平面视图与压缩视图均支持自由点吸附到灭线生成 `z=0` 的无穷远点，预览、待定条与拖拽同步支持（旧 `d_xy_f_f` 拖拽保持两参数写回）。全部 22 个内置示例从 `d_xy_f_f` 全量迁移为 `d_xyz_f_f_f` 并补齐 `z=1` 参数；同步刷新网站示例库中英文页面的源码、高亮、方法列表与源码规模，`site/sitemap.xml` 更新对应 `lastmod`；压缩视图灭线由虚线改为实线，与平面视图灭线一致。

## 2026-12-28

- **示例库刷新**：新增 `polarity.gmk3`（极化与极倒曲线，含包络椭圆、包络抛物线、包络双曲线三个图表）；重写 `about_ellipse.gmk3`（切线反射与辅助圆）、将 `about_hyperbola.gmk3` 精简为四个图表，并调整 `radical_axis.gmk3` 的构图坐标与视图；同步刷新 `pakoo.gmk3` 站点源码与主代表图。示例库更新为 22 个示例 / 64 个 geometry 预览（128 张双主题 WebP），重新生成 `manifest.json`，新增中英文 `examples/polarity/` 详情页并更新受影响详情页的统计、源码与导航；同步 `/examples/`、首页橱窗、GMK3 深页、`llms.txt`、`sitemap.xml`（298 个可索引 URL）与站点文档计数。

## 2026-12-27

- **对外口径更新：动画与几何证明**：全站与文档将旧版动画/时间轴限制表述更新为已解决——动画由全局时间参数 `T!` 直接驱动，任意时间点可 O(1) 定位并单遍求值，与全函数、无环依赖、图灵不完备（求值必然停机）融合；将旧版“后续方向/非证明器”表述更新为“几何证明是当前版本 GMK3 的预期目标，正在使用 Lean 形式化研究”；同步首页、GMK3 深页、历史画廊、`llms.txt` 与站点文档。
- **核心分层重构（view / scene）**：把持久视图模型、投影/相机与网格数学从 `canvas` 拆到 `view/`；新增只读派生的 `scene/` 层承载样式解析、复合展开、标签、场景帧与拾取/吸附查询；`monkey` 恢复纯 IR/解算，`document` 直接依赖 `view`；`canvas` 仅保留渲染准备与 GPU 后端，`Plotter` 退役，相机状态统一由 `Document` 中的 `ViewData` 持有。示例、方法目录与维基源码片段已同步再生，现有测试全部通过。

## 2026-12-26

- **新增探索椭圆/探索抛物线并更新椭圆曲线示例组**：加入 `about_ellipse.gmk3`（探索椭圆）与 `about_parabola.gmk3`（探索抛物线），扩展 `about_hyperbola.gmk3` 为五个图表（探索双曲线，新增包络抛物线）；同步更新 `conic_ruler.gmk3`、`simson_theorem.gmk3` 源码与统计。示例库更新为 21 个示例 / 62 个 geometry 预览（124 张双主题 WebP），重新生成 `manifest.json`，新增中英文 `examples/about_ellipse/`、`examples/about_parabola/` 详情页，重命名双曲线详情页为“探索双曲线”；并同步 `/examples/`、首页橱窗、GMK3 深页、`llms.txt`、`sitemap.xml`（296 个可索引 URL）与站点文档计数。
- **新增动画示例并刷新朵·相切平分定理**：加入 `animation.gmk3`（用全局时间符号 `T!` 驱动正弦、余弦实数，构造单位圆上的动点，并通过中心与三点生成随时间变化的圆锥曲线）；同步更新 `duo_tangent_bisector_theorem.gmk3` 的构图坐标与视图。示例库更新为 19 个示例 / 59 个 geometry 预览（118 张双主题 WebP），重新生成 `manifest.json`，新增中英文 `examples/animation/` 详情页；并同步 `/examples/` 分类与卡片、首页橱窗、GMK3 深页、`llms.txt`、`sitemap.xml`（292 个可索引 URL）与站点文档计数。

## 2026-12-22

- **示例预览图日夜双主题**：`gen_example_images.py` 为 19 个示例 / 58 个 geometry 各生成 Gruvbox Day 与 Gruvbox Night 两张 WebP（共 116 张，`geometry-<index>-{day,night}.webp`），`manifest.json` 升级为 v2 并记录双主题路径；示例库总览与首页橱窗改用原生 `<picture>`，日间网站主题显示 Night 图、夜间网站主题显示 Day 图，无 JavaScript。

## 2026-12-21

- **新增极点极线示例**：加入 `pole_polar.gmk3`（极点极线：四个经典性质，含自配极三角形、共线点极线共点、共点线极点共线、完全四点形调和共轭、拉伊尔定理、切线关系与虚切线七个图表）；示例库更新为 19 个示例 / 58 个 geometry 预览，重新生成 WebP 与 `manifest.json`，新增中英文 `examples/pole_polar/` 详情页，同步 `/examples/`、GMK3 深页、首页橱窗、`llms.txt`、`sitemap.xml`（257 个可索引 URL）与站点文档计数。

## 2026-12-20

- **示例分类重组**：`入门与基础` 更名为 `阿沫时图书馆`（Amos Lib），收录投掷代数计算器、果谷定理、朵·相切平分定理；`grocery`（杂货铺）移入经典几何定理；`圆锥曲线构造` 更名为 `阿波罗尼奥斯蜡板`（Apollonius Wax Tablet），纳入帕斯卡定理、布利安桑定理与九点圆锥曲线定理；原射影计算与图案实验改为图案实验。同步更新 `/examples/`、首页橱窗、各示例前后导航、`llms.txt` 与文档分类表。杂货铺示例的 active geometry 改为“四圆共线三点”，预览主图与源码页面同步刷新。
- **示例刷新为果谷定理**：移除 `sample.gmk3`、`sa.gmk3`，新增 `pakoo.gmk3`（果谷定理，含椭圆、双曲线、抛物线三个图表）；示例库更新为 18 个示例 / 51 个 geometry 预览，重新生成 WebP 与 `manifest.json`，新增中英文 `examples/pakoo/` 详情页、移除旧详情页，并同步 `/examples/`、首页橱窗、GMK3 深页、`llms.txt` 与 `sitemap.xml`（189 个可索引 URL）；`gen_example_images.py` 改为原地覆盖图片并忽略 FUSE 隐藏文件，便于本地 dev server 运行期间重新生成。
- **sitemap / llms 自动同步**：新增 `site/scripts/gen_sitemap.py`，扫描实际可索引页面生成 `site/sitemap.xml`（257 URL：中英文主站 44 页 + 维基首页与全部 210 个条目；排除 `noindex` 搜索页与历史重定向页），自动使用页面更新日期作为 `lastmod`、保留中英文 `hreflang` alternate；同步更新 `site/llms.txt` 的全部 210 个维基条目索引，并校验 `robots.txt` 的 Sitemap 声明；站点部署与 CI 已接入 `gen_sitemap.py` / `--check`。

## 2026-12-19

- **示例预览图 CLI 生成**：新增 `site/scripts/gen_example_images.py`，用 `gmk3-cli solve` 枚举每个 `.gmk3` 的 geometry 与 active view，再用 `gmk3-cli render --size 960x540@1 --theme gruvbox-day` 渲染并用 Pillow 优化为 WebP：共 19 个示例、51 个 geometry（每个 geometry 取一个 active/primary view），输出在 `site/assets/examples/<slug>/geometry-<index>.webp` 与 `manifest.json`；每个示例选文档 active geometry 为主代表，`/examples/` 中文与英文总览每张卡片显示主代表图，首页中英文滚动橱窗改为展示全部 19 个主代表，旧 6 张手选 `assets/examples/*.jpg` 已移除。
- **无头 CLI 与共享方法目录**：新增桌面 `gmk3` CLI（`check` / `solve` / `render` / `search`）。`render` 复用下沉到 `src/export/png.rs` 的共享无头 wgpu + 无头 egui 标签后端；`search` 与官网方法维基同源：方法编辑内容迁至根目录 `data/methods/*.json`，`tools/method_export.rs`（`syn` AST）机械提取 `method.rs` eval 与 `pakoo_forest` 核心源码片段，`tools/gen_method_catalog.py` 合并生成 `data/methods.catalog.json` 与 CLI 编译期数据；官网 `gen_method_wiki.py` 改为读取共享目录，旧 `scripts/wiki_methods/` 与 `meta.json` 快照删除。
- **并入 gmk3**：原独立 `geomky` 仓库并入 `gmk3/site/`；根仓库新增 `.github/workflows/deploy-site.yml`，在 release gate 通过后构建维基并部署 geomky.cloud（Vercel 项目使用 `VERCEL_GMK_SITE_PROJECT_ID`），现有 gmk3 网页部署（`VERCEL_PROJECT_ID`）保持不变；旧 `geomky` 仓库的 GitHub Pages/Vercel 独立工作流不再作为主发布路径。
- **历史画廊展品档案整合**：将 GMK1 `media/` 的界面、GPL 验证、电视机运行、纪念碑谷灵感与手稿照片，以及 GMK2 海报与演示截图转为 WebP 整合进 `/history/` 与 `/en/history/`，配展签引文、画廊网格、GMK 语言速写和 13 个内置示例标签。
- **画廊整合进历史页**：将 GMK3 画廊（`doc/gallery.md` 的手绘、Gruvbox 主题、配色系统、DSL 与几何定理）与 GMK1/GMK2 展品档案统一整合进 `/history/` 与 `/en/history/`；页面路径统一为 `/gallery/` 与 `/en/gallery/`；原 `/history/`、`/en/history/` 保留为跳转到 `/gallery/` 的 noindex 重定向页；全站顶栏与页脚仅保留“画廊 / Gallery”入口（链接到 `/gallery/`），图片使用本地 WebP 并懒加载。
- **方法维基与交互嵌入**：中文维基扩充到 210 个条目（4 基础概念 + 7 复生量概念 + 复生量总览 + 131 个构造方法 + 66 个谓词方法 + 方法总览），每个方法条目包含数学原理、DSL、iframe 交互图、Rust 源码片段与退化注意；`<gmk3-embed>` 支持本地内联 DSL 注入；演示 DSL 收敛为默认色 + `sun` 高亮并使用非特殊坐标。

## 2026-12-18

- **规划阶段**：完成项目目标、受众、信息架构（首页 / GMK3 深页 / 历史页）、需求与内容规划，确定以 GMK3 为唯一宣发焦点、GMK1/GMK2 作为已归档历史原型。
- **本地事实核对**：对照 `E:\Project\Rust\gmk3`、`E:\Project\Dart\gmk2`、`E:\Project\Dart\gmk1` 核实几何模型、11 类对象（含布尔值）、211 个注册方法（131 个构造方法 + 66 个谓词方法）（其中 14 组同义/参数顺序变体）、GMK2 主题数（实测 12 套而非 13 套）、GPL / Lua / 时间动画能力、许可证（GMK1 Apache-2.0；GMK2、GMK3 MIT）等。
- **口径修正**：区分 PNG 离屏渲染 / 总览缩略图与 PNG/SVG/PDF 文件导出；官网不硬编码测试数量；明确对象列表与属性栏职责、投掷代数示例范围、骈叉线与交叉直线示例、内部链接与旧版归档入口。
- **静态站点实现**：完成首页、GMK3 深页、历史页与 `assets/style.css`，纯语义化 HTML + 极少 CSS，无 JavaScript；加入 `robots.txt`、`sitemap.xml`、`llms.txt`；每页提供 metadata、canonical、OG / Twitter 字段与 JSON-LD（WebSite、SoftwareApplication、FAQPage、BreadcrumbList）。
- **规划文档对齐**：需求、内容规划与站点实际实现同步，更新验收清单与检查项。
- **语法高亮**：参考 `editors/vscode/syntaxes/gmk3.tmLanguage.json` 的 TextMate 作用域，采用预生成静态 `<span>` + CSS 实现 `.gmk3` 语法高亮；配色参考 VS Code Dark+（后改为 GMK3 Gruvbox Night）；首先嵌入并验证单示例源码逐字一致。
- **示例库建设**：将站点从“单个示例”扩展为完整示例库，新增 `/examples/` 总览页与全部 19 个 `/examples/<slug>/` 详情页，覆盖 GMK3 仓库 `examples/` 下现有全部 `.gmk3` 示例（包含 7454 行的 `boring.gmk3` 压力示例）；首页、GMK3 深页、主导航与页脚加入示例库入口；`sitemap.xml` 扩展为 23 个 URL，`llms.txt` 增加 19 个示例索引；新增 CollectionPage + ItemList、SoftwareSourceCode、BreadcrumbList 结构化数据；本地校验 23 页通过（0 错误）。
- **文档目录整理**：将 `doc/` 调整为只保存开发历史、需求、计划与现状；移除页面文本草稿文件及其引用，页面文本直接由站点 HTML 维护。
- **GitHub Pages 自动部署**：新增 `.github/workflows/pages.yml` 与 `CNAME`（`geomky.cloud`）；推送 `main` 或手动触发时，仅打包公开站点文件（`index.html`、`gmk3_doc/`、`examples/`、`history/`、`assets/`、`robots.txt`、`sitemap.xml`、`llms.txt`、`CNAME`）并通过官方 Pages Actions 部署，排除 `doc/`、`.github/`、`.winc/` 等内部目录。
- **Pages 首次配置修正**：移除 `actions/configure-pages@v5` 的 `enablement: true`（`GITHUB_TOKEN` 无法自动创建 Pages 站点，会报 `Resource not accessible by integration`）；改为在 GitHub 仓库 Settings → Pages → Source 手动选择 GitHub Actions 后，由每推送工作流正常部署。
- **示例在线预览**：19 个示例详情页均加入“在线预览”区块，以原生 `<iframe>` 嵌入 `https://gmk3.mduo.cloud/?ex=<slug>.gmk3` 直接启动对应示例，并附新窗口打开链接；新增 `.example-embed` 响应式样式，保持无站点 JavaScript。
- **首页示例入口强化**：首屏操作区新增“浏览示例图书馆（19 个）”按钮，并在其下加入示例图书馆橱窗卡片；从 GMK3 `doc/res/` 选取 6 张示例截图压缩为本地 `assets/examples/*.jpg`，用纯 CSS 横向流水线循环展示并链接到对应示例详情页，支持悬停/聚焦暂停与 `prefers-reduced-motion` 降级；同步更新文档中的资源约束表述。
- **Gruvbox 视觉主题**：全站亮 / 暗色改为 Gruvbox 风格，底色、面板、边框、正文、弱化文字、强调色与链接色取自 GMK3 的 `gruvbox.rs`、`components/colors.rs`、`monkey/theme.rs`；`theme-color` 与代码高亮同步改为 Gruvbox 夜间配色（`#282828` / `#ebdbb2` 等）。
- **Vercel 部署准备**：新增 `.github/workflows/vercel.yml`、`vercel.json` 与 `.gitignore`；工作流仅在 `main` 推送或手动触发时打包公开站点到 `dist/` 并调用 Vercel CLI 部署 production，等待仓库配置 `VERCEL_TOKEN`、`VERCEL_ORG_ID`、`VERCEL_PROJECT_ID` secrets 后生效；与现有 GitHub Pages 工作流并存。
- **文档入口与个人网站卡片**：主导航入口文字由“GeoMKY 3”改为“文档”，页面目录由 `gmk3/` 迁移为 `gmk3_doc/`，同步更新全站内链、canonical、JSON-LD、`sitemap.xml`、`llms.txt`、部署工作流与文档；首页“开始使用”下方新增指向作者个人网站 `https://www.mduo.cloud/` 的头像入口卡片（`assets/elaina_q.jpg`）。
- **Jost 字体**：英文非代码字体改用 GMK3 仓库 `assets/fonts/` 中的 Jost 可变字体，复制至 `assets/fonts/Jost-Variable.ttf` 与 `OFL-Jost.txt`；`@font-face` 使用 `font-display: swap`，中文回退系统字体，代码保持系统等宽字体。
- **完整中英文双语站点**：新增 `/en/` 英文镜像目录（23 页），与中文 23 页一一对应；全站右上角加入无 JavaScript 的“中文 / EN”语言切换；每页添加成对 `hreflang`（`zh-CN` / `en` / `x-default`）、`og:locale:alternate` 与自引用 canonical；英文页完成 metadata、正文、FAQ、JSON-LD 与 alt 全量翻译，`.gmk3` 源码及高亮 DOM 保持逐字一致；`sitemap.xml` 扩展为 46 URL 并加入 `xhtml:link` alternate，`llms.txt` 增加英文入口与 19 个示例英文链接；Pages / Vercel 工作流同步复制 `en/`。
- **维基中心与搜索**：新增 `/wiki/` 中文维基中心与可搜索资料库，首批收录射影几何、扩展欧几里得平面、虚圆点、圆锥曲线 4 个条目；内容源位于 `wiki-src/entries/`，由 `scripts/build_wiki.py` 生成静态条目页、首页、搜索页与 `wiki/search-index.json`；引入本地 KaTeX 渲染 LaTeX 公式与原生 JS 客户端搜索（标题/别名/标签/小标题/摘要/正文加权、关键词高亮、`?q=` 分享）；全站顶栏与页脚加入维基入口，`sitemap.xml` 增至 51 个可索引 URL，`llms.txt` 与部署工作流同步更新。
