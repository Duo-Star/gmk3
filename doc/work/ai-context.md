# AI 交接单（上下文压缩后先读这里）

## 项目

**gmk3 / GeoMKY 3**：Rust 2024 + egui/eframe/egui-wgpu 0.38 + wgpu 30。
复射影平面上的交互式几何构造/可视化软件；几何证明是当前版本 GMK3 的预期目标，目前正在使用 Lean 进行形式化研究。桌面 / wasm / Android。

在线：<https://gmk3.mduo.cloud/>。仓库：<https://github.com/Duo-Star/gmk3>。

**关联网站/示例库**：本仓库 `site/` 子目录（原 geomky 仓库并入），线上 <https://geomky.cloud/>。
它是用户/搜索引擎/AI 的官方信息源：静态 HTML 中英镜像、示例库（收录全部
`examples/*.gmk3` 的完整源码与 `?ex=` 在线预览）、中文维基、`llms.txt`、`sitemap.xml`。
修改示例清单、用户可见需求/能力/方法数/边界/导出状态/URL 约定时，记得检查官网同步；
网站自己的开发文档在 `site/doc/`。

## 最高优先级不变量（不要破坏）

1. **几何全函数**：`MethodDef::eval` 没有 `Result`；零/退化/虚对象是合法结果。
2. **DSL 是事实源**：`Document` 拥有若干独立 `Geometry`（每个含一个 `Monkey`
   和一个 `ViewSet`）；选中/高亮/筛选不进 IR。
3. **单选**：`ActionManager` 持有唯一选中；`Monkey` 没有 selection；永远不做多选。
4. **操作栏手排**：布局在 `src/gmk3_app/actions/layout.rs`；
   核心不自动推导操作。新增方法必须补布局，否则 `every_method_is_reachable` 失败。
5. **视图筛选派生**：`KindMask` + `ViewState`；不要给对象加 per-object 置灰 bool。
6. **构造取消回滚**：自动生成的点在取消时逆序删除，提交时保留。
7. **中英双语**：固定文案进 `i18n.rs` 的 `texts!`；EN 列不得含汉字（测试）。
8. **不自动 commit/push**；用户经常自己提交、频繁改 examples。
9. **注释是语句 trivia**：只有组首 `Stmt.notes` 持有 above/inline；文档尾在
   `Monkey::tail_note`。不要重新引入独立注释 ID / 注释锚点 / 多注释列表。
   文件头（版本行之后、第一个分区头之前）的注释属于
   `Document.title` / `subtitle` / `content`，不挂语句；三者是有序独立槽位，
   导出时前面空槽用空 `//` 占位。
10. **Document 单一事实源**：`.gmk3` 文档必须至少有一个 `[geometry ...]`；
    每个图表可有 `[views 名字]` 分区（在其 `[geometry ...]` 之后、每图表最多一次）；
    视图行不再写 `geometry=`；`[document] active=<名>` 记录文件级当前图表，
    `action_bar` / `object_list` / `properties`（`=off`）记录桌面三栏显隐；
    活动几何由 `active_geometry` 下标决定，不要再加一份 app 级 `monkey` 工作副本。
11. **撤销/重做仅在内存**：历史不写入 `.gmk3`；新编辑入口必须明确目标图表并调用
    `record_document_edit*`；连续手势用显式 merge_key，普通操作不合并；
    恢复时保留当前导航状态、退出全局页并聚焦目标图表。
12. **全局时间驱动动画**：`T!` 由 `Monkey::solve_at(time)` 注入；任意时间点可 O(1) 定位并单遍全函数求值，无需时间轴状态机/逐帧累积；无环 SSA 依赖使 DSL 图灵不完备，求值必然停机（预期终止）。
13. **每帧一次解算**：`Gmk3App::ui` 在应用 `AppCommand` 队列与当帧输入后调用唯一一次 `solve_frame()`；画布绘制不再解算。渲染期间的几何/文档替换命令入队下一帧；样式/注释/视图导航不使 solved 失效可当帧生效；进行中的点拖拽由 `tick_active_drag` 在解算前当帧更新。

## 当前状态（2026-12-19）

- 434 测试通过，0 warning；桌面/release/wasm/aarch64-linux-android 构建通过。
- 已完成：四主题、中英切换、Jost + CJK 兜底、操作栏（对象：关联/属性/谓词，默认关联；Bool：逻辑；画布：构造/复合对象；桌面左侧竖排分类列，竖屏操作页右上角 M3 下拉）、
  布尔类型与 74 个 `b_*` 方法（66 个几何谓词进入对象谓词分类；8 个布尔运算进入 Bool 逻辑分类；telescope 显示 T/F，属性栏仅信息/颜色/注释）、
  自动建点/取消回滚、示例编译期内嵌 + 示例选择弹窗、文件/帮助菜单、
  Del/Shift 快捷键、绕鼠标旋转、镜像侧视、Stack2 1.5×、文档占位面板、
  `//` / `/* */` / 整行 `#` 注释持久化、对象列表/属性栏就地编辑、右键方法名跳转维基、点构造预览虚影、
  多标签页（平面视图 / 压缩视图 / 复仿射视图 / 无限复仿射视图）与 `.gmk3` 视图分区、
  构造待定条（输出命名 / 槽位 telescope / 退回 / 对象列表实数弹框编辑）、
  点/线/曲线关于点或直线的对称（6 个方法）、
  汆点/汆线（三点/三线、四心、外接圆、互转与拆出）、
  汆圆 TriCircle（三圆、圆心汆点、根心）、
  古典汆点（垂足/内切/旁心/旁切/中点）、内切圆/三旁切圆、九点圆/欧拉线、
   多几何图表 `[geometry name]` + 每图表 `[views 名字]`、文件标题/副标题/注解、
   两级导航（底部图表栏 + 画布属性栏「视图」纵列 + 全局标签页 总览/代码/AI）、
  代码页可编辑（失焦自动应用、失败右上角不可关闭的报错覆盖层）、
   文件级 `[document] active=`、图表重命名/删除对话框、竖屏 Pages hub、
   页面模式快捷键隔离、视图 mode/active 下标诊断、
   仅内存文档级撤销/重做（编辑菜单 + Ctrl/Cmd+Z/Y、显式手势合并、
   导航状态保留、按目标图表聚焦；不写入 `.gmk3`）、
   解析期错误占位（失败定义不再引发下游 UnknownName 连锁，占位不进 IR）、
   代码编辑器逻辑行号（左侧槽随 galley 行对齐，软换行续行留空）。
- 未做：直线/曲线标签绘制、其他上下文旧图标逐步语义化、Markdown 文档面板、
  ghost 预览、多选（设计上永久不做）。

## 常见任务 -> 改哪里

| 任务 | 文件 |
|---|---|
| 加/调操作栏按钮、分组、顺序、bind | `src/gmk3_app/actions/layout.rs` |
| 加新几何方法 | `src/monkey/method.rs`（+ 别名/解释 + 布局） |
| 改 DSL 语法/诊断 | `src/monkey/gmk.rs`、`i18n.rs` |
| 改注释 IR / 解析 / 导出 | `doc/comments.md`、`src/monkey/mod.rs`、`src/monkey/gmk.rs` |
| 改注释显示/编辑/右键菜单 | `src/gmk3_app/app/gui/object_list.rs`、`src/gmk3_app/app/gui/widgets.rs`、`gmk3_app/components/comment.rs` |
| 改多视图/多几何/投影/网格 | `src/document.rs`、`src/view/{model,projection,camera,grid}.rs`、`src/gmk3_app/app/{document,gui/view_tabs,gui/chart_bar,view_motion}.rs` |
| 改场景绘制/标签/拾取查询 | `src/scene/{build,frame,labels,query,state,style}.rs` |
| 改渲染准备/GPU | `src/canvas/{prepare,gpu,renderer}.rs`、`src/canvas/shaders.wgsl` |
| 改 DSL 分区/文件头/诊断 | `src/monkey/gmk.rs`、`src/document.rs`、`src/i18n.rs` |
| 改解算 | `src/monkey/solve.rs` |
| 改场景构建/绘制/标签/拾取查询 | `src/scene/`、`src/canvas/prepare.rs` |
| 改相机/视角 | `src/view/camera.rs`、`src/gmk3_app/app/view_motion.rs` |
| 改主题 | `gmk3_app/theme.rs`、`gruvbox.rs`、`scene/style.rs`、`view/theme.rs` |
| 改图片导出/总览预览/导出 DSL | `doc/work/export.md`、`src/export/mod.rs`、`src/export/png.rs`、`src/export/labels.rs`、`src/view/export.rs`、`src/canvas/fonts.rs`、`src/gmk3_app/app/export_state.rs`、`src/gmk3_app/app/gui/overview.rs` |
| 改 CLI / 方法搜索 / 方法目录 | `doc/work/cli.md`、`src/bin/gmk3-cli/`、`data/methods/`、`tools/` |
| 改组件/菜单 | `gmk3_app/components/` |
| 改快捷键/面板/对话框 | `src/gmk3_app/app/shortcuts.rs`、`src/gmk3_app/app/gui/` |
| 加示例 | 丢 `.gmk3` 到 `examples/`；重新编译自动进菜单 |
| 加文案 | `src/i18n.rs` |
| 改 Android | `src/android.rs`、`android/` |
| 改品牌图标 / 各端应用图标 / 官网 favicon / 分享图 | `assets/branding/geomky-icon-primary.svg`、`assets/branding/build-platform-icons.mjs` → `npm run icons`；集成点 `src/main.rs`、`build.rs`、`index.html`、`android/app/src/main/res/`、`site/scripts/build_wiki.py`、`assets/linux/gmk3.desktop`；详见 `doc/work/branding.md` |
| 改官网/维基/嵌入 demo | `site/`（`wiki-src/entries/` 手写概念条目、`scripts/`、`site/doc/`）；方法内容改根目录 `data/methods/` 后运行 `tools/gen_method_catalog.py` |

## 命令

```bash
cargo run
cargo test
cargo build --release
cargo check --target wasm32-unknown-unknown
# CLI / 方法目录
cargo test --bin gmk3-cli && cargo test --test cli
python3 tools/gen_method_catalog.py --check
# 官网/维基
cd site && python3 scripts/gen_method_wiki.py && python3 scripts/validate_wiki_dsl.py && python3 scripts/build_wiki.py
cd site && npx serve .
# 品牌图标（生成 / 漂移检查）
cd assets/branding && npm ci && npm run icons && npm run icons:check
# Android
android/dev.sh build
# 或
NDK=~/Android/Sdk/ndk/30.0.16248370
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang \
  cargo build --target aarch64-linux-android
```

## 必须知道的坑

1. **Cargo 时间戳**：系统时钟回拨会让产物 mtime 在未来，`cargo build` 秒过但
   不重编；`stat` 确认后 `cargo clean -p gmk3`（release 加 `--release`）。
2. **三处 egui 版本**：根 `egui`/`egui-wgpu` 和 Android 段里的 `eframe` 必须同为
   0.38，否则 Android 链两套 egui。
3. **examples 是用户数据**：不要覆盖；测试固定样例位于 `tests/fixtures/sample.gmk3`。
4. **build.rs 自动内嵌**：示例新增/改名会自动进菜单，但**必须能解析**。
5. **`rustfmt src/gmk3_app/components/mod.rs` 会递归格式化整个组件树**；
   不要用它顺手改无关文件。
6. **BottomSheet** 必须保持单个 Foreground Area（先遮罩后面板）。
7. **快捷键是 Shift，不是 Alt**（浏览器冲突）。
8. **操作栏布局**的 `bind` 槽类型必须等于上下文类型；字面量槽必须有填充方式；
   `actions/layout.rs` 的两个测试是安全网。

## 关键入口

- `src/gmk3_app/app/mod.rs`：`Gmk3App::ui`（面板组合），字段
  `scene / session / actions / ui / runtime / export`；`view_motion.rs`：相机动画瞬时态；
  `gui/`：面板与弹窗；`session.rs` / `history.rs`：无 egui 的会话与历史；
  `shortcuts.rs`：快捷键；`export_state.rs`：总览预览缓存/异步导出。
- `src/view/`：视图模型（model）/投影（projection）/相机（camera）/网格（grid）/导出预设（export）/主题标识（theme）。
- `src/scene/`：`build_into` → `SceneFrame`；`labels`（刻度+对象名）；`query`（pick/snap/nearest/world_at_ndc）；
  `state`（KindMask/ViewState/Emphasis）；`style`（CanvasColors/绘制样式与配色解析）。
- `src/canvas/prepare.rs`：`SceneFrame + ViewData + FrameStyle -> PreparedDrawData`；
  `src/canvas/renderer.rs` / `gpu.rs` / `fonts.rs`。
- `src/export/mod.rs`：纯导出帧入口 `export_geometry_view` /
  `export_geometry_active_view`（复用 `scene::build_into` / `canvas::prepare`）；
  `src/export/png.rs`：共享离屏 wgpu + 无头 egui；`src/bin/gmk3-cli/`：CLI check/solve/render/search；
  `data/methods/` + `tools/`：共享方法目录与机械源码片段生成
  标签 + 读回；`src/gmk3_app/app/gui/overview.rs`：4:3 预览矩阵。
- `src/monkey/mod.rs`：`Monkey::add` / `remove` / `set_style` / `explain`；`solve.rs` 仅解算。
- `src/scene/query.rs`：`pick` / `snap_point` / `nearest_on_line/conic`；
  `src/scene/build.rs`：`build_into`。
- `src/gmk3_app/actions/mod.rs`：`ActionManager::arm` / `pick_object` /
  `apply_point` / `cancel` / `commit_numbers`。
- `src/gmk3_app/actions/point.rs`：`resolve` / `handle_click`（调用 `scene::query`）。
- `src/gmk3_app/actions/layout.rs`：手排布局表。
- `src/gmk3_app/app/gui/object_list.rs`：注释显示 / 就地编辑 / 右键菜单（方法名跳转维基）。
- `src/view/camera.rs`：`rotate_by_ndc`（改 `proj_matrix`）、视角预设；
  `src/view/grid.rs`：`snap_point`/`build_grid_inv_matrix`。

## 下一步候选

1. `interaction` 目录边界继续收口：`actions` 中无 egui 状态机/布局/点获取与 egui 渲染文件可继续拆开；
   `telescope.rs` 纯图标规划与绘制可拆为子模块。
2. 其他上下文的操作图标逐步替换为按构造语义设计的矢量图标（画布已完成）。
3. 待定条精修（参数 chip 可移除/重填、数值输入布局）。
3. 直线/曲线名字标签绘制。
4. 文档面板：`.gmk` 内嵌 Markdown 区域。
5. 可选：undo/redo、ghost 预览、更完整的 wasm CJK 字体。
6. CLI 后续可选：`VectorScene` SVG/TikZ、批量渲染、`solve --normalize`（当前 CLI 已实现，见 `cli.md`）。

## 阅读顺序

`doc/README.md` → `doc/architecture.md` → `doc/geometry.md` →
`doc/ui-ux.md` → `doc/comments.md` → `doc/action-bar.md` →
`doc/workflow.md` → `doc/decisions.md`；CLI 与方法目录见 `cli.md`。
