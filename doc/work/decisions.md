# 关键设计决策（ADR 风格）

按"决策 / 理由 / 代价"记录。新增重大设计时请追加。

---

## D1. 射影全函数，而不是欧氏构造 + 错误分支

- **决策**：在复射影平面上做几何；所有方法返回对象，不返回 `Result`；
  退化用零对象/退化对象表示，虚对象照常存在，只是不绘制/不拾取。
- **理由**：平行、重合、相切、复交点、无穷远都是射影几何的正常成员。
  分支会让对象"消失/跳变"，破坏下游构造与命名稳定性。
- **代价**：需要处理零/虚/退化；UI 要明确"存在但不可见"的对象。

## D2. 复生量作为一等对象

- **决策**：骈点 `DuDot`、汆点 `TriDot`、合点（四点形）`QuDot`、
  交叉直线 `CrossLine`、汆线 `TriLine`、汆圆 `TriCircle`、
  一对交叉直线 `DuCrossLine` 是独立类型；
  不把复合对象的组成拆成会消失的名字。2/3/4 元形成对偶阶梯。
- **理由**：直线∩曲线的两个交点无先后、可能复/重合；拆开会产生顺序跳变。
  对偶结构（点对 ↔ 线对）也因此自然。
- **代价**：绘制/拾取/标签需要把复合类型展开为图元。

## D3. DSL 是事实源，UI 是前端

- **决策**：`.gmk` 文本 ⇄ `Monkey` IR 是唯一事实源；画布、对象列表、
  操作栏都是 IR 的视图。选中/高亮/筛选不进 DSL。
- **理由**：可传播、可 AI 协作、可往返；UI 操作与文本编辑是同一模型。
- **代价**：UI 状态需要单独管理（由 `ActionManager` / `ViewState`）。

## D4. 操作栏手排，不做自动发现

- **决策**：每个上下文（画布/各类型）的操作、顺序、分组、大/小按钮、
  实参槽绑定都在 `actions/layout.rs` 手写；核心不推导。
- **理由**：自动推导无法做"特调的操作顺序/分组/取舍"；数学上可行不代表
  UX 上合适。
- **代价**：新增方法要手排布局；用 `every_method_is_reachable` 防漏。

## D5. 视图筛选用派生 `KindMask`，不给对象加 bool

- **决策**：等待参数时，从当前槽位派生 `KindMask`；画布/对象列表可以有
  不同 mask；拾取用 `pick_filtered`；淡化用 `Emphasis`。
- **理由**：单一事实源、无失效、O(1) 位测试；一个 bool 无法表达
  "画布上点线可生成参数点，但列表里只有点可选"。
- **代价**：渲染/拾取接口需要接收 `ViewState`/`KindMask`。

## D6. 选中归 `ActionManager`，`Monkey` 不存 selection

- **决策**：`Monkey` 删除了 `selection` 与多选 API；`ActionManager` 持有
  唯一选中；绘制通过 `ViewState` 传入。
- **理由**：选中是 UI 状态；构造中的"多对象高亮"只是视觉参数，
  不应污染几何 IR；也避免多选与构造参数混淆。
- **代价**：所有绘制/列表/属性栏改从管理器取选中。

## D7. 不做多选（永久）

- **决策**：构造前只允许一个选中对象；构造中逐个填槽；永远不做
  Ctrl/Shift 多选。
- **理由**：构造语义是"以这个对象为锚点，再选参数"；多选会引入组合上下文
  与顺序歧义。
- **代价**：连续构造多个参数需要逐次点击；由自动建点缓解。

## D8. 构造完成后清空选中，不做结果脉冲

- **决策**：commit 后回到"选中画布"，不自动选中结果，也不做高亮脉冲。
- **理由**：行为可预测；避免"刚生成的对象又触发一套操作栏"。
- **代价**：用户需要自己找新对象；对象名可见/列表可见。

## D9. 取消构造回滚自动生成的点

- **决策**：构造中自动创建的点立即入 IR；取消时按创建逆序删除；
  提交后保留。
- **理由**：用户能立即看到/使用辅助点；取消不留下垃圾。
- **代价**：需要维护 `created` 列表；依赖"自动点总在末尾"的性质。

## D10. 中英双语：编译期表 + 结构化诊断

- **决策**：`Text` 宏表生成静态双列；诊断存 `DiagKind` 数据，
  渲染时 `message(lang)`；方法别名/解释双语元数据。
- **理由**：漏翻编译失败；切语言即时生效；诊断不冻结成中文句子。
- **代价**：加文案要同时写中英；测试强制 EN 无汉字。

## D11. 主题四套：家族 × 亮暗，几何色板独立

- **决策**：Gruvbox/Atom × 亮暗；界面/画布中性色随家族与亮暗；
  几何对象色板只随亮暗解析。
- **理由**：数学视觉稳定；主题只改变"纸张/网格/坐标轴"。
- **代价**：画布配色与 UI 视觉两套表需要同步维护。

## D12. 内嵌 Jost，Monospace 不动，CJK 走系统回退

- **决策**：Jost 以 `FontPriority::Highest` 插入 Proportional；
  Monospace 保持默认；Android 显式解析 `fonts.xml` 追加 CJK；
  桌面靠 eframe 系统字体。
- **理由**：统一拉丁观感；代码编辑器保持等宽对齐；CJK 体积不内嵌。
- **代价**：wasm 的 CJK 覆盖依赖环境（已知风险）；变体字体只有 Regular 实例。

## D13. 手机 BottomSheet 用单个 Foreground Area

- **决策**：竖屏覆盖面板 = 一个 Area 内先画全屏遮罩、再画底部面板；
  点击外部不关闭。
- **理由**：两个顶层 Area 会出现点击后层级翻转、遮罩盖住面板的"锁死"。
- **代价**：sheet 会盖住画布（用户可拖动调节）；待定条放在 sheet 顶部。

## D14. 快捷键从 Alt 改为 Shift

- **决策**：Del / Shift+V,D,L / Shift+滚轮 / Shift+C,R,方向键。
- **理由**：浏览器 `Alt+D`/`Alt+L`/`Alt+←` 等是保留快捷键；
  Shift 组合冲突更少。
- **代价**：Shift+滚轮/方向键仍可能受浏览器影响；文本输入聚焦时全部让位。

## D15. 示例编译期自动内嵌（build.rs）

- **决策**：`build.rs` 扫描 `examples/*.gmk3`，生成 `include_str!` 清单；
  菜单从清单生成；加载示例用模态列表。
- **理由**：用户直接丢文件即可；运行时零 IO；菜单不会漏。
- **代价**：示例改动触发重编译；文件名即菜单项；新增文件必须能解析。

## D16. 文件/帮助菜单替代工具栏；文档面板占位

- **决策**：顶栏小菜单承载新建/导入/导出/加载示例/GitHub；
  右侧"工具栏"改为"文档"空面板。
- **理由**：主操作更像桌面应用菜单；文档区为未来 `.gmk` 内嵌 Markdown 留位。
- **代价**：示例不再是下拉而是模态选择器；文档功能尚未实现。

## D17. URL 打开用 `webbrowser`

- **决策**：桌面/Android/wasm 统一 `webbrowser::open`。
- **理由**：Android 端该 crate 通过 `ndk-context`（android-activity 初始化）
  调系统浏览器；wasm 默认 `_blank` 新标签页；桌面调默认浏览器。
- **代价**：新增一个直接依赖（桌面本就在依赖树里）。

## D18. 示例文件名使用描述性 snake_case

- **决策**：`brianchon` / `conic_directrix` / `conic_ruler` /
  `nine_point_conic` / `radical_axis` / `sample`。
- **理由**：菜单可读、按字母序稳定；避免 `blas`/`genz`/`conic5p` 这类缩写。
- **代价**：改名需要同步测试/启动路径（已处理）。

## D19. 注释用语句 trivia，而不是独立注释对象

- **决策**：每条构造组首最多保存 `above` / `inline` 两段注释，
  文档尾单存 `tail_note`；注释随语句组删除。
- **理由**：注释需要随 `.gmk` 导出、在对象列表显示和编辑，但不需要参与
  几何 IR。独立注释 ID / 锚点会引入排序、删除迁移、索引用例和多注释列表，
  规则数量远超收益。
- **代价**：连续独立注释合并为一段；不支持注释跨语句拖动与独立重排。
  这是有意的非目标，完整设计见 `doc/comments.md`。

## D20. Document 单一事实源；每图表自带视图

- **决策**：`Document { title, subtitle, content, geometries, active_geometry }` 是
  唯一事实源；每个 `Geometry { name, monkey, views }` 拥有一个独立 `Monkey` 和
  一个独立 `ViewSet`；`ViewData` 不再含 `geometry` 字段；活动几何由
  `active_geometry` 下标显式决定，app 不再保存 `monkey`/`views` 工作副本。
- **理由**：多几何 + 多视图下，工作副本需要显式同步，容易在切换/导出时丢改动；
  显式下标让“当前画布显示哪份几何”只有一个答案，视图归属不再靠名字字符串匹配。
- **代价**：app 中约 90 处 `self.monkey` / `self.views` 访问改为 `self.doc.*`；
  切换几何时要先取消 pending 再改活动视图（自动点属于旧几何）。

## D21. `.gmk3` 严格分区、每图表 `[views 名字]` 与文件头槽位

- **决策**：`.gmk3` 必须至少有一个 `[geometry ...]`；`[views]` 等价 `[views main]`，
  `[views 名字]` 紧跟其 `[geometry 名字]` 之后、每个图表最多一次；视图行不再写
  `geometry=`。文件头（版本行后、第一个分区头前）注释按位置是
  `title` / `subtitle` / `content`；`[document] active=<几何名>` 记录文件级当前图表。
- **理由**：视图是图表的属性而非文档的平级列表，归属按分区名而非名字字符串；
  文件级当前图表（重开文件停在哪）也需要一个显式落点。
- **代价**：硬切掉旧布局——旧的全局 `[views]` + `view geometry=` 不再被接受，
  示例与文档全部重写；`active none` 不再合法（每图表至少一个视图）。

## D22. 两级导航：底部图表栏 + 顶部视图条 + 全局标签页

- **决策**：底部贯穿全宽的图表栏最左为操作栏/对象栏/属性栏显隐切换按钮（状态写入
  `[document]`），随后切换几何图表（与图表数量一一对应，仅选中/未选中两态 + 点击切换，
  最后一个图表右侧紧挨 `+` 新建图表）；顶部视图条只列当前图表的视图，`+` 弹出
  平面/压缩，最后一个视图不可关；图表栏右侧右对齐全局标签页（总览 / 代码 / AI），
  与图表切换互斥单选，激活时替换画布区并隐藏操作栏/视图条/左右栏。
- **理由**：图表与视图是两级层次，与 DSL 的 `[geometry]` → `[views 名字]` 同构；
  全局功能（代码/总览/AI）需要稳定落点，避免再开模态页。
- **代价**：垂直方向多了一条栏（顶栏/操作栏/视图条/图表栏）；图表栏横向溢出
  暂无滚动（已知待办）；竖屏 Android 横屏态不作为目标。

## D23. 撤销/重做：内存文档快照 + 显式事务 / 手势合并

- **决策**：`DocumentHistory` 只保存在内存，不写入 `.gmk3`；撤销/重做栈各存一个
  文档边界快照，当前 `Document` 是另一端。记录持久化内容的用户编辑
  （几何对象、文档头、图表与视图结构、注释、代码页），不记录纯导航与相机状态；
  恢复时用 `Document::preserve_navigation_from` 保留当前导航。连续手势用显式
  `merge_key`，指针/滚轮结束后封口；每次编辑明确记录撤销/重做聚焦的目标图表。
- **理由**：用户期望撤销回到发生编辑的图表；不能把每次滑块帧或每帧相机保存
  当成历史，也不能让标签相同但独立的操作误合并。快照实现简单且覆盖级联删除、
  ID 重排与整份文档替换。
- **代价**：历史内存随步数线性增长且无上限；大文档深拷贝成本较高，
  后续如需可改按图表/对象增量或设置上限。历史不跨会话恢复。
- **补充**：多步构造从 armed 到提交是一个 `ConstructionHistory` 原子事务；
  自动生成的辅助点与最终输出同属一步，取消则丢弃事务并回滚辅助点。

## D24. 应用壳拆分：`gmk3_app::app` 与无 egui 的 `DocumentSession`

- **决策**：不再保留单体 `src/app.rs`；入口迁到 `src/gmk3_app/app/mod.rs`，
  按职责拆为 `state` / `history` / `session` / `document` / `code_page` / `editing` /
  `shortcuts` 与 `gui/*`（面板、画布、弹窗、移动端）。`Gmk3App` 持有
  `session: DocumentSession`（doc + history + construction_history），
  历史与会话层不依赖 egui/wgpu；`gui/*` 才是当前 egui 前端。
- **理由**：避免 5400 行单体继续膨胀；为未来 SVG/PNG 单帧导出或 TUI 前端保留
  可复用边界——它们消费 `Document`、`DocumentSession`、`Monkey::solve` 与
  `ViewProjection` 与 `scene`，而不必经过 egui 面板或 GPU 渲染器。本轮不提前抽象渲染器 trait。
- **代价**：跨模块方法需要 `pub(crate)` 可见性；`Gmk3App` 字段为
  `scene / session / actions / ui / runtime / export`（D28 后 `plotter` 已由
  `SceneFrame` + `Document` 内 `ViewData` 取代），GUI 文件仍通过 `impl Gmk3App`
  访问这些状态，但不直接接触会话内部事务实现。

## D25. 图片导出：导出侧 CanvasFrame + 视图预设 + 离屏 PNG

- **决策**：导出侧从文档快照构建 `ExportFrame`，与交互画布共用 `scene::build_into`
  → `canvas::prepare_draw_data` → `PreparedDrawData` / `SceneFrame.labels` 路径
  （D28 后 `Plotter` 退役；`export`/CLI 不依赖 `gmk3_app`）。`.gmk3` 每个视图行新增可选 `image=WxH@scale`
  与 `export_theme=<主题id>`；导出 API 的 `ExportOverrides` 可显式覆写并忽略
  文档预设。入口分 `export_geometry_view`（指定视图）与
  `export_geometry_active_view`（该几何自己的 active 视图）。
- **理由**：屏幕渲染对每帧性能敏感，不能为统一抽象引入 clone/额外分配；
  导出是低频路径，负担得起独立场景帧、离屏纹理与读回。把导出预设写进
  视图行让 DSL 可复现图片尺寸与主题；主题 ID 保持纯 Rust，避免 Document 依赖 egui。
  PNG 后端用独立离屏 wgpu 管线 + 无头 egui 标签（共享字体配置和
  `draw_canvas_labels`），不引入新字体栈；共享层仍无 egui。
- **代价**：PNG 后端内部依赖 egui 做字形光栅化；只支持不透明背景、单任务串行；
  读回与编码需在三端真机验证。总览预览按单元格缓存，只在进入总览/主题或尺寸
  跨档位时刷新，标题由 egui 另画，不烘进图片。

## D26. 官网仓库并入 `gmk3/site/`；双 Vercel 项目由 release gate 分支部署

- **决策**：原独立 `geomky` 仓库（geomky.cloud 静态官网 + 中文维基）并入本仓库 `site/`
  子目录；原 geomky 的 GitHub Actions 由根仓库 `.github/workflows/deploy-site.yml`
  取代，作为可复用工作流由 `release.yml` 的 `site` job 在 `gate` 通过后与现有
  `web` / 桌面 / Android 构建并行调用。
- **理由**：方法维基、`<gmk3-embed>` 协议、示例库与用户可见事实强关联；同仓库可
  原子提交并共享脚本/校验，减少双仓库漂移。Vercel 仍分别维护 `gmk3.mduo.cloud`
  与 `geomky.cloud` 两个项目，通过不同 secret（`VERCEL_PROJECT_ID` 与
  `VERCEL_GMK_SITE_PROJECT_ID`）隔离部署。
- **代价**：发布工作流多一个并行 job；站点构建（Python 生成/校验维基）纳入 CI；
  路径文档、部署根目录与忽略规则需要同步；旧独立仓库若保留需明确归档或停止推送。

## D27. CLI 与官网方法维基共享单一生效目录；Rust 源码片段机械生成

- **决策**：新增桌面 `gmk3` CLI bin（`check` / `solve` / `render` / `search`），不初始化 GUI；
  PNG 渲染把原 `gmk3_app/export.rs` 的无头 wgpu + 无头 egui 标签后端下沉到
  `src/export/png.rs`，GUI 总览与 CLI 共用同一实现。方法内容迁到中立
  `data/methods/*.json`，Rust `METHODS` 注册表作为可执行签名/实现事实源；
  `tools/method_export.rs`（dev-tools feature，`syn` AST）机械提取 `method.rs`
  的 eval 与 `pakoo_forest/geo` 的公开核心函数片段，`tools/gen_method_catalog.py`
  合并校验生成 `data/methods.catalog.json` 与 CLI 编译期静态数据；官网 wiki
  生成器与 CLI `search` 都消费同一目录。
- **理由**：CLI 与官网共享一套方法数据，消除 `wiki_methods` Python 数据与
  `meta.json`/变体映射的手工双源漂移；源码片段随 `method.rs`/几何内核自动更新；
  CLI 手写 JSON writer/参数解析，避免引入运行时 `serde_json`/`clap`；
  `--json` 失败也向 stdout 输出 `gmk3.error.v1`，便于 AI/CI 管道消费。
- **代价**：生成器/CI 增加 `--check` 漂移校验与 `syn` 仅开发依赖；`data/methods`
  有 197 个文件需维护；`render` 首版仅 PNG 且依赖 wgpu 适配器/字体环境；
  GUI/CLI 共享 PNG 后端需保持交互热路径不新增每帧开销。

## D28. 视图 / 场景分层：`view` 与 `scene`

- **决策**：把 `canvas` 中混放的持久视图模型、投影/相机/网格数学拆为纯 `view` 层；
  在 IR（`monkey`）与交互/渲染之间新增只读派生的 `scene` 层：
  - `monkey::solve` 只产出 `Solved`，移除 `draw_into/collect_labels/pick*` 与 canvas 依赖；
  - `view` 拥有 `ViewKind/ViewData/ViewSet/GridMode/ViewExportSettings/ThemeId`、
    `ProjectiveCamera/CompactCamera/ViewProjection` 与 `view::grid` 网格/吸附纯数学；
  - `scene` 拥有 `SceneFrame/SceneInput/FrameStyle`、`ViewState/KindMask/Emphasis`、
    `CanvasColors`/绘制样式、样式解析、复合展开、标签（`CanvasLabel`）和只读查询
    （`pick/snap_point/world_at_ndc/nearest_on_line/conic`）；
  - `canvas` 只保留渲染准备（`canvas::prepare`）、GPU 数据结构（`canvas::gpu`）与
    wgpu 管线（`canvas::renderer`）；`Plotter` 退役，相机状态唯一保存在 `Document`
    的 `ViewData`，视角动画为 `RuntimeState.view_anim` 瞬时态；内嵌字体移到 `canvas::fonts`。
  - 依赖方向变为 `pakoo_forest ← monkey/view ← document/scene ← canvas/actions/export ← gmk3_app`。
- **理由**：消除 `monkey -> canvas` 与 `document -> canvas` 的反向依赖，让交互查询、标签、
  导出、CLI 与未来 SVG/TUI 前端共享同一套视图/场景规则；绘制、标签与拾取使用同一份
  投影与可见性事实，同时保持 SceneFrame 缓冲复用、无 trait object、每帧 O(n) 的模型。
  视图状态回到 `Document` 唯一事实源后，`loaded_view/store_active_view/load_active_view`
  手工同步也被删除。
- **代价**：新文件与模块增加；相机操作需经 `ViewData::with_projection` 写回；现有
  测试与文档中的 `Plotter`/`monkey::view`/`canvas::projection` 路径必须同步迁移；
  `actions` 中 egui 渲染文件与状态机暂仍同目录，后续可继续分离。

## D29. 动画采用全局时间参数 `T!`，而不是时间轴 / Lua 状态机

- **决策**：动画由全局时间符号 `T!`（`Arg::Time`，仅用于 `f` 参数，解算时注入）
  直接驱动；任意时间点直接把 `time` 传给 `Monkey::solve_at(time)` 即可单遍求值，
  不维护时间轴编辑器、逐帧累积状态或 Lua 脚本层。
- **理由**：时间定位为 O(1)（单次求值 O(构造语句数)）；与全函数语义、SSA 无环依赖
  自然一致，DSL 保持图灵不完备，求值必然停机（预期终止）；`.gmk3` 仍可静态复现，
  任意 `T!` 值都可独立求值/导出，不需要模拟前序帧。
- **代价**：没有传统关键帧时间轴 UI 与任意脚本循环；复杂交互式动画仍需在
  DSL 的无环构造表达力内组织，或由外部时间驱动。

## D30. 内置油墨线条风格（ink / normal），应用级开关

- **决策**：新增 `view::LineStyleId { Ink, Normal }`，默认启动 `normal`；只在顶部
  「设置」菜单切换，不进入 `.gmk3` DSL，不做可扩展主题插件。`ink` 在片元着色器中
  对真实几何直线、圆锥曲线（含压缩视图曲线）的 SDF 覆盖率叠加世界坐标锚定的内置
  噪声 LUT（启动时生成 512×512 RG8 双八度可平铺纹理，一次采样），形成不规则边缘/
  笔宽起伏；明确**不做墨晕、不做断墨**。噪声频率按当前视图尺度换算为近似恒定的
  屏幕密度，并用 `fwidth` 做亚像素淡出。半宽变化限制在原挤出 quad 的 AA 边界内
  （以向内缺刻为主，不扩大 quad）；选中光晕、骰点波浪、坐标轴与网格/灭线不启用
  油墨。`ink` 下界面与标签的 Proportional 字体切换为内嵌 IM Fell Great Primer，
  `normal` 回到 Jost。两套内嵌拉丁字体均使用 `FontTweak::scale = 1.1` 统一放大
  1.1 倍，修正当前 UI 字号下字形偏小的问题（中文回退字体与代码等宽字体不缩放）。
- **理由**：着色器阶段复用现有 SDF 管线，零三角剖分、零新增 pass/纹理；几何求解、
  拾取与命中测试完全不受影响；内置硬编码参数可控且跨 GUI/PNG 导出一致。
- **代价**：`normal`/`ink` 两条视觉结果不同，需要截图/像素测试覆盖；IM Fell 体积
  增加约 207 KiB；线条风格不随 `.gmk3` 保存，不同机器打开同一文档时取决于当前
  应用开关（导出需显式传入或沿用 CLI `--line-style`）。

## D31. 每帧只解算一次：帧命令队列 + 唯一 solve_frame

- **决策**：删除 `draw_canvas` 中的第二次解算与 `ui()` 开头的旧解算，改为每帧固定顺序：
  `apply_pending_commands → tick_active_drag → handle_shortcuts → solve_frame → 渲染 UI`。
  渲染期间会改几何或替换文档的按钮/菜单/对话框操作统一入队 `AppCommand`，下一帧解算前
  按 FIFO 应用（允许一帧延迟）；样式/注释/标题/视图导航不使 solved 失效，可继续当帧生效。
  进行中的点拖拽由 `tick_active_drag` 使用上一帧画布区域在解算前当帧更新，松手时提交历史。
- **理由**：每帧仍完整更新、不跳帧/不脏帧缓存，但活动 `Monkey` 只单遍解算一次；命令在
  `apply_command` 中仍调用原有编辑入口与 `record_document_edit*`，撤销/重做、连续手势合并、
  构造事务与历史快照语义不变；`draw_canvas` 变成纯消费已解算快照的渲染函数。
- **代价**：按钮/菜单/对话框触发的几何改动有一帧延迟；代码页应用、切换/新建图表等依赖
  链需按队列顺序入队（先 `ApplyCodePage` 再导航命令）；拖拽首帧也有一帧启动延迟，
  后续帧由解算前输入阶段当帧跟随。

## D32. 油墨 LOD 改用解析像素足迹（避免 Chrome Tint 导数一致性拒绝）

- **决策**：`shaders.wgsl` 不再使用 `fwidth/dpdx/dpdy`；平面视图由
  `world_inv_col0/1` 解析求 `world_xy` 对物理像素的导数，压缩视图由已有
  `dq_du/dq_dv` 与 `du_dx_px/dv_dy_px` 解析求导，统一折算为 `fw_cells`
  传入 `ink_rough` 做亚像素淡出。
- **理由**：Chrome WebGPU 使用 Tint 校验 WGSL，要求导数函数只能位于 uniform
  control flow；此前把它放在 `in.stroke_seed >= 0` 分支（以及锥曲线 `discard` 之后）
  会导致整个 `ShaderModule` 失效、所有画布管线无效、Chrome 黑屏，而 Firefox 的
  WebGL2/Naga 路径不拦截。解析足迹既消除校验问题，也避免 normal 路径为油墨承担导数成本。
- **验证**：`normal` 输出与修改前逐像素一致；inks 仅因解析足迹与硬件 2×2 差分舍入出现
  极少量 ±1/±2 像素差；`cargo test` 增加禁止导数内置函数的回归测试，`trunk build --release`
  后在 Chrome WebGPU 实测正常渲染。

## D33. 预览图渐显与示例弹框几何缩略图

- **决策**：总览预览卡片在首次拿到纹理时记录 egui 时间，按 1.0s ease-out 做透明度渐显；
  `PreviewEntry` 增加 `reveal_started_at`，只有从无图→有图才启动渐显，resize/主题替换旧图
  直接替换。示例弹框每次打开重新解析 22 个示例并分配新 generation，不跨打开缓存纹理；
  每条示例横向展示全部几何图表的 4:3 缩略图（固定 `192×144@1.2` 渲染规格，界面显示
  1.2 倍尺寸且卡片下方不显示几何名称；文件名、简介与预览卡片以及示例条目之间保留适当
  边距），通过同一 `ExportGpu` 单任务队列串行生成，各缩略图独立渐显；弹框关闭时清空
  会话文档与纹理。
- **理由**：沿用现有单任务串行渲染即可自然形成逐张出现的节奏；渐显只在图片 shape 上做
  alpha tint，不增加 GPU pass；示例缩略图跟随当前主题/线型，无需内嵌站点 WebP 或 Node。
- **代价**：示例弹框每次打开会重新解析/渲染 64 张缩略图（`boring.gmk3` 首次解析可能造成
  短暂卡顿）；后续如需要可再加解析缓存或可见行优先队列。
