# 架构

## 1. 设计原则

1. **正确性优先**：几何内核的语义、退化情形、复数情形优先于 UI 便利。
2. **射影全函数**：构造没有"失败"分支；退化用零对象/退化对象表达。
3. **单一事实源**：`.gmk3` 文本 ⇄ `Document`（若干 `Geometry`，每个 `Geometry`
   含一个 `Monkey` 与一个 `ViewSet`）⇄ 解算结果 ⇄ 绘制/拾取。
4. **UI 是前端，不是 IR**：选中、操作栏 armed、构造高亮、置灰筛选都只在
   表现层；不写回几何对象。
5. **手排优于自动**：操作栏的按钮取舍/顺序/分组由人决定，核心不推导。
6. **派生优于缓存**：视图态（选中/高亮/筛选）每帧从状态派生，避免
   per-object 布尔失效。
7. **零依赖/小运行时**：组件、菜单、文案表、图标都是手写；画布走 wgpu。
8. **性能可预期**：热路径无分配、无哈希查找；每帧 O(对象数)。

## 2. 模块地图

```
src/
├── main.rs                 gmk3-gui：桌面 / wasm GUI 入口；启动示例
├── bin/gmk3-cli/           gmk3-cli：桌面 CLI check / solve / render / search + 生成的编译期方法目录
├── lib.rs                  库入口；导出 gmk3_app/canvas/document/monkey/export/pakoo_forest/i18n/lang
├── document.rs             Document/Geometry：多几何图表 + 标题/副标题/注解 + 每图表视图
├── export/                 纯导出帧 + 共享无头 PNG 后端（mod.rs / png.rs / labels.rs）
├── android.rs              Android 入口、JNI、系统栏、CJK 字体兜底、120fps
├── lang.rs                 Lang { Zh, En } + 系统语言检测（sys-locale）
├── i18n.rs                 Text 文案宏表、动态文案、诊断渲染、方法短标签
│
├── canvas/
│   ├── camera.rs           Mat3F64、ProjectiveCamera、视角预设、旋转
│   ├── projection.rs       ViewProjection/CompactCamera：平面/压缩视图正逆映射
│   ├── plotter.rs          CPU 侧绘制缓冲、相机动画、网格步长
│   ├── renderer.rs         wgpu 管线 / uniform / callback
│   ├── shaders.wgsl        画布着色器（网格、轴、曲线、点、灭线）
│   ├── labels.rs           画布文字标签（刻度 / 轴名 / 对象名）
│   └── styles.rs           CanvasColors（主题中性色）
│
├── monkey/
│   ├── mod.rs              Monkey IR、GeoKind/GeoObject、Stmt/StmtNotes、增删改查
│   ├── gmk.rs              .gmk 解析 / 注释扫描 / 序列化 / DiagKind 诊断
│   ├── method.rs           246 个方法注册表（232 独立语义）+ 双语别名/解释 + eval
│   ├── conic_param.rs      圆锥曲线外层角度 θ ↔ 内核射影参数 t=tanθ 转发层
│   ├── mod.rs 中的 Arg::Time / GeoKind::Float：T! 与实数（f64）变量（solve_at(time) 注入时间）
│   ├── solve.rs            单遍解算、draw_into、pick、labels
│   ├── theme.rs            Palette、Shape、StyleSpec、属性 token
│   └── view.rs             KindMask、ViewState、Emphasis（纯表现态）
│
├── gmk3_app/
│   ├── app/                egui 应用壳与界面实现
│   │   ├── mod.rs          Gmk3App、new、eframe::App::ui、顶层组合
│   │   ├── state.rs        UI 临时状态（对话框/拖拽/编辑缓冲/移动端）
│   │   ├── session.rs      DocumentSession：文档、撤销重做、构造事务（无 egui）
│   │   ├── history.rs      DocumentHistory / ConstructionHistory
│   │   ├── document.rs     图表/视图切换与增删、新建/导入/导出、菜单路由
│   │   ├── code_page.rs    代码页文本同步、应用、诊断状态
│   │   ├── editing.rs      编辑事务、注释/样式/删除、构造点击
│   │   ├── export_state.rs 导出运行时：总览预览缓存、generation、异步任务接线
│   │   ├── shortcuts.rs    键盘快捷键与删除状态机
│   │   └── gui/            egui 表现层：top/view/chart/act/properties/object_list/
│   │                       overview/code/mobile/canvas/widgets + dialogs/
│   ├── export.rs           兼容 re-export（离屏 PNG 实现位于 src/export/png.rs）
│   ├── theme.rs            Theme 四主题（映射 ThemeId）、canvas_colors、apply
│   ├── gruvbox.rs          Gruvbox 明暗 Visuals
│   ├── fonts.rs            内嵌 Jost
│   ├── widgets.rs          MobileTab、画布标签绘制、底栏图标
│   ├── telescope.rs        对象名牌（telescope）+ 图标计划
│   ├── components/comment.rs 注释块与就地编辑器
│   ├── telescope_icon.rs   名牌图标线稿
│   ├── clipboard.rs        三端剪贴板
│   ├── act_icon.rs         历史占位（空；实际操作图标在 actions/icon.rs）
│   ├── components/         Material 3 风格组件 + top_menu
│   └── actions/            操作栏：状态机、布局、点获取、渲染、图标
│
├── pakoo_forest/
│   ├── calc/               Vec3C / Mat3C / Cov3C / Complex
│   └── geo/                Dot / Line / Conic / Ddot / Tdot / Qdot / XLine / TLine / Tcir / DXLine（Bool 为 IR 值类型）
│
├── ../assets/
│   ├── branding/           品牌 SVG 母版 + Node 生成脚本（桌面/Web/Android/官网图标，离线生成；见 doc/work/branding.md）
│   ├── icons/              生成的桌面 PNG/ICO/RES（窗口图标与 Windows 资源）
│   ├── web/                生成的 Web favicon/PWA 资源（Trunk 复制到 dist/assets/web）
│   └── linux/gmk3.desktop  Linux 桌面入口
│
├── ../data/                方法共享数据
│   ├── methods/            232 个规范方法编辑内容（中立 JSON，含 24 个实数（f64）、74 个谓词与布尔运算）
│   └── methods.catalog.json 统一方法目录（生成产物，CLI 与官网共用）
├── ../tools/               方法目录工具
│   ├── method_export.rs    Rust 注册表 + syn AST 机械源码片段导出（dev-tools feature）
│   └── gen_method_catalog.py 合并/校验/生成（--check 用于 CI）
└── ../site/                官网 geomky.cloud 与中文维基源码（独立静态站点，见 site/doc/）
    ├── scripts/            build_wiki.py / gen_method_wiki.py / validate_wiki_dsl.py（读取共享 catalog）
    ├── wiki-src/entries/   维基条目内容源（概念条目手写；方法条目由 catalog 生成）
    ├── wiki/               生成的维基静态页与 search-index.json
    └── assets/             站点样式、KaTeX、gmk3-embed.js 等
```

依赖方向（简化）：

```
main / android ──> gmk3_app::app（egui 应用壳）
                      ├── gui/* ──> canvas（投影/Plotter/wgpu 绘制）
                      └── document / editing / code_page
                              └── session / history ──> document ──> monkey ──> pakoo_forest
                                      └── 未来 SVG/PNG/TUI 前端可复用（不依赖 egui）
i18n / lang 被各层按需引用（几何内核不依赖 i18n）
```

**应用模块边界**：

- `Gmk3App` 顶层字段：`plotter` / `session` / `actions` / `ui` / `runtime` / `export`：
  - `session`（`DocumentSession`）持有 `doc` / `history` / `construction_history`，
    不依赖 `eframe` / `egui` / `wgpu`；`history.rs` 同样纯 Rust；
  - `ui`（`UiState`）收拢对话框、拖拽、编辑缓冲、移动端等临时界面状态；
  - `runtime`（`RuntimeState`）收拢时间、主题、语言、平台运行配置；
  - `export`（`ExportState`）懒持有离屏 GPU 任务与总览预览缓存；交互画布不经过它；
- 所有 `eframe` / `egui` / wgpu 回调局限在 `app/mod.rs` 与 `app/gui/*`；
- 图片导出：`export`（纯 CPU）构建 `ExportFrame`，`export::png` 做共享离屏 PNG
  （wgpu 画布 + 无头 egui 标签 + 异步读回），`gmk3_app/export.rs` 仅为兼容 re-export；
  `CanvasLabel` / `export::labels::draw_canvas_labels` / 主题 / 绘制缓冲共享底层函数，
  GUI 热路径不物化 `CanvasFrame`；CLI `render` 复用同一后端；
- 未来增加 SVG/TUI 前端时，复用 `DocumentSession`、`Document`、`Monkey::solve`、
  `ViewProjection` 与 `ViewExportSettings`，不要复用 egui 面板；
- 不引入多渲染器 trait；PNG 后端内部使用无头 egui 仅作文字光栅化适配。

- `lang` 是叶子（只有语言枚举与系统检测）；
- `i18n` 依赖 `monkey`/`canvas` 的类型做词表/诊断渲染；
- `monkey` 只依赖 `lang`（方法注册表的双语元数据）与 `pakoo_forest`；
- `canvas` 不依赖 UI 文案（网格模式名称已上提到 `i18n`）。

## 3. 核心数据流

### 3.1 文本 → 几何

```
.gmk 文本
  └─ monkey::gmk::parse
       ├─ scan_source         剥离 // / /* */ / 整行 #，记录注释与源行
       ├─ tokenize_line       名字 : 方法 实参 # 属性（注释已净化）
       ├─ 方法签名校验        个数 / 类型 / 前向引用
       ├─ 解析期符号表        有效对象 + Poisoned 错误占位（不写入 Monkey）
       ├─ 名字校验            合法 / 保留字 / 重复
       ├─ Monkey::push_output  仅完全合法的行写入 Stmt { id, name, method, args, style, out_index, notes }
       └─ attach_comments     行末 → inline；独立 → 下一条 above；末尾 → tail_note
```

`Monkey` 是 SSA 构造序列：每条语句只引用之前的语句；没有环、没有前向引用。
`ObjectId` 只在一次操作内有效：删除采用**压紧 + 重映射**，跨帧要用名字重查。

### 3.2 解算 → 绘制

```
Monkey::solve()
  └─ solve::solve
       └─ 逐 Stmt 调 MethodDef::eval
            └─ ArgValue::Ref / Lit
                 └─ 写入 Solved { object: GeoObject }
```

```
Monkey::draw_into(plotter, dark, &ViewState)
  └─ solve::draw_into
       ├─ 跳过零对象 / 非实对象 / 不可见
       ├─ ViewState::emphasis(id, kind) -> Highlighted / Normal / Dimmed
       ├─ 复合类型展开为图元（Ddot=2 点，XLine=2 线，Tdot=3 点，
       │  TLine=3 线，Tcir=3 曲线，Qdot=4 点，DXLine=4 线）
       └─ Plotter 的 Dot/Line/Conic 样式缓冲
            └─ canvas::renderer 上传 wgpu 并 GPU 绘制
```

### 3.3 Document 与多几何

```
.gmk3 文本
  └─ gmk::split_sections
       ├─ preamble           版本头之后、第一个分区头之前
       │    ├─ title         第一个注释（单行化）
       │    ├─ subtitle      第二个注释（单行化）
       │    └─ content       第三个及之后的注释合并
       ├─ document_lines    [document] 原文行（active=<几何名>）
       └─ geometries[]      [geometry] / [geometry 名字] → 等长 mask 文本
            └─ views_lines  每个几何图表各自 [views 名字] 的原文行
             ↓
Document::from_dsl
  ├─ 每个 Geometry 独立 Monkey::from_dsl(mask)
  ├─ 每个 Geometry 独立 parse_views_section(views_lines) → ViewSet
  └─ Document { title, subtitle, content, geometries, active_geometry }
```

**每个几何图表拥有自己的视图集合**：

```
Document { geometries: Vec<Geometry>, active_geometry: usize }
Geometry { name, monkey, views: ViewSet }
```

- `self.doc` 是 app 的唯一事实源；app 不再持有独立的 `monkey`/`views`。
- 当前图表由 `active_geometry`（下标）显式决定，写入 `[document] active=`；
  当前视图由 `active_geometry().views.active` 决定。
- 切换图表时先取消 pending（自动点属于旧几何），再重置
  `ActionManager`/拖拽/注释编辑；同一图表内切视图只换相机。
- 底部图表栏选中图表；画布属性栏「视图」纵列（最多 3 项局部滚动）列出当前图表的视图；全局标签页
  （总览 / 代码 / AI）与图表切换互斥单选，激活时隐藏画布与左右栏。
  对象列表/属性栏/操作栏显示空状态。

### 3.4 文档历史（撤销 / 重做）

```
用户编辑（构造 / 删除 / 属性 / 注释 / 文档头 / 图表 / 视图 / 代码页）
  └─ 修改前克隆 Document → 修改 → DocumentHistory::commit
       ├─ same_history_content：忽略纯导航，无内容变化不入栈
       ├─ merge_key 仅用于连续手势（滑块/滚轮），手势结束 end_gesture
       ├─ meta 记录 label + undo_geometry / redo_geometry
       └─ 清空 redo 栈
撤销 / 重做
  └─ DocumentHistory::undo/redo（每栈只存一个边界快照，当前 doc 为另一端）
       ├─ preserve_navigation_from：保留当前相机/活动视图等导航状态
       ├─ 按 meta 聚焦目标图表，并退出全局页 / 移动 sheet
       └─ 清理选择、构造待定态、代码页缓存等临时 UI 状态
```

- 历史范围是整份 `Document`，但只覆盖持久化内容的用户编辑；
  不记录选中、构造待定、图表/视图切换、相机平移旋转缩放。
- **历史不写入 `.gmk3`**；新建、导入、加载示例会清空历史。
- 连续手势必须用显式 `merge_key`；普通操作即使标签相同也不会合并。
- 一次多步构造从工具 armed 到提交/取消是一个原子事务：自动创建的辅助点与最终输出
  只占一个撤销步骤；取消构造丢弃事务且不写历史。
- 删除图表时撤销聚焦被恢复图表、重做聚焦幸存活动图表；图表改名分别聚焦旧名/新名。

### 3.5 命中检测

```
Monkey::pick / pick_filtered
  └─ solve::pick
       ├─ 投影到 NDC，按像素各向异性算距离
       ├─ 命中半径：点类视觉半径×1.5（最小 8pt），线类线宽+8.5pt
       ├─ 优先级：点/骈点/合点 > 线/曲线
       └─ 跳过零 / 非实 / 不可见 / 不在 KindMask 的类型
```

### 3.6 操作栏 → 构造

```
用户点操作按钮
  └─ ActionManager::arm(monkey, action)
       ├─ 解析方法名 -> MethodId
       ├─ 按 ActionSpec::bind 把当前选中对象填入实参槽
       ├─ 初始化数值槽 / 点工具状态
       └─ 若所有槽已满 -> Monkey::add -> 清空选中

用户点画布 / 对象列表
  └─ actions::point::handle_click
       ├─ 等待点：已有点 > 线上参数点 > 曲线参数点 > 网格吸附自由点
       ├─ 等待其他引用：pick_filtered(该类型)
       └─ 等待字面量：CanvasPoint / OnLine / OnCurve / Number

所有槽填满
  └─ Monkey::add(method, args)
       ├─ 自动命名 d1/l1/c1/dd1/q1/x1/dx1（最小可用编号）
       ├─ StyleSpec::default_for(kind)
       └─ 清空缓存；下一帧 solve/draw
```

## 4. 关键类型

| 类型 | 位置 | 作用 |
|---|---|---|
| `Document` | `document.rs` | 标题/副标题/注解 + `Vec<Geometry>` + 当前图表下标；唯一事实源 |
| `DocumentHistory` | `gmk3_app/app/history.rs` | 仅内存撤销/重做栈、显式手势合并与目标图表元数据 |
| `DocumentSession` | `gmk3_app/app/session.rs` | 文档 + 撤销重做 + 构造事务，无 egui 依赖 |
| `ViewExportSettings` | `canvas/export.rs` | 视图行导出预设（尺寸/密度/主题），随 `.gmk3` 往返 |
| `ThemeId` | `canvas/theme.rs` | 纯主题标识，Document/导出与 UI 共用 |
| `ExportFrame` / `ExportOverrides` | `export/mod.rs` | 导出快照、覆写与两个导出入口 |
| `ExportGpu` / `ExportState` | `src/export/png.rs`、`app/export_state.rs` | 离屏渲染任务与总览预览缓存 |
| `Geometry` | `document.rs` | 一个具名几何图表：`name` + 独立 `Monkey` + 独立 `ViewSet` |
| `ViewData` | `canvas/projection.rs` | 一个视图实例：相机/显示状态（不再含 `geometry`） |
| `ObjectId` | `monkey/mod.rs` | `u64` 连续编号；删除会重映射，不跨操作持久 |
| `Stmt` | `monkey/mod.rs` | 一条构造语句（方法、实参、样式、输出序号、trivia） |
| `StmtNotes` | `monkey/mod.rs` | 组首的 above/inline 注释；`Monkey::tail_note` 存文档尾注释 |
| `GeoKind` | `monkey/mod.rs` | 11 种类型：Dot/Line/Conic/Ddot/Qdot/XLine/DXLine/Tdot/TLine/Tcir/Bool |
| `GeoObject` | `monkey/mod.rs` | 解算后的实际对象（含复数坐标） |
| `MethodDef` | `monkey/method.rs` | 规范名、签名、双语别名/解释、`eval` |
| `StyleSpec` | `monkey/theme.rs` | 可序列化绘图属性（色/粗细/线型/可见/标签/可拖动） |
| `KindMask` | `monkey/view.rs` | 10 位类型集合，u16 |
| `ViewState` | `monkey/view.rs` | 选中 + 构造高亮 + 画布筛选 |
| `Emphasis` | `monkey/view.rs` | Highlighted / Normal / Dimmed |
| `Theme` | `gmk3_app/theme.rs` | 四主题唯一事实源 |
| `ActionManager` | `actions/mod.rs` | 唯一选中 + 构造状态机 |
| `Layout` | `actions/layout.rs` | 手排操作栏表 |
| `Lang` / `Text` | `lang.rs` / `i18n.rs` | 运行时语言 + 双语文案表 |

## 5. 必须保持的不变量

1. **几何全函数**：`MethodDef::eval` 不返回 `Result`；零对象是合法结果。
2. **SSA**：解析器保证实参只引用已定义对象；`Monkey::add` 由操作栏保证。
3. **文档单一事实源**：`Document` 拥有全部几何图表；活动 `Monkey` 从
   `active_geometry` 下标派生，不保存工作副本。
4. **分区严格性**：`.gmk3` 必须至少有一个 `[geometry ...]`；几何名合法且唯一；
   `[views 名字]` 必须在其 `[geometry ...]` 之后且每个图表最多一次；
   每个图表至少一个视图。
5. **名字**：对象名合法、唯一、非保留字；自动命名用最小可用编号。
6. **样式**：`StyleSpec` 是唯一进 DSL 的表现属性；选中/高亮/筛选不进 DSL。
7. **选中归属**：`ActionManager` 持有唯一选中；`Monkey` 不再存 selection。
8. **筛选派生**：不存 per-object 置灰 bool；用 `ViewState` + `KindMask` 每帧派生。
9. **操作栏完整性**：布局表必须覆盖方法注册表中的每个方法
   （`every_method_is_reachable` 测试；`d_xy_f_f` 由点工具覆盖）。
10. **布局合法性**：`bind` 槽类型必须等于上下文类型；字面量槽必须有填充方式
   （`layouts_are_valid` 测试）。
11. **示例**：`examples/*.gmk3` 必须都能解析（`bundled_examples_parse`）。
12. **历史边界**：历史仅在内存、不写入 `.gmk3`；事务提交必须指定目标图表；
    连续手势才允许合并；一次多步构造（含自动辅助点）是一个原子步骤；
    撤销/重做保留当前导航状态并回到目标图表画布。

## 6. 性能模型

- 解算：每帧 O(stmts) 单遍；解算缓存 `Monkey::solved` 在结构变更时失效。
- 绘制：每帧 O(对象数) 收集图元；wgpu 实例化/线带批量提交。
- 拾取：每帧仅点击时 O(对象数)，在 NDC 空间算像素距离。
- 操作栏：布局表是 `'static` 数据；按钮/分组/图标每帧直接遍历，
  不分配（除示例名 Vec 等极小量）。
- 视图态：`KindMask` 是 `u8`，`ViewState` 可 `Copy`，无每帧分配。
- 字体：Jost `include_bytes!` 编入二进制；无运行时文件 IO。
- 示例：`build.rs` 编译期 `include_str!`；无运行时文件 IO。

## 7. 扩展点

| 要加的东西 | 改哪里 | 别忘 |
|---|---|---|
| 新几何方法 | `monkey/method.rs` 追加 `MethodDef` + `eval` | 中英别名/解释、签名测试、布局覆盖测试 |
| 新操作栏按钮/分组/顺序 | `gmk3_app/actions/layout.rs` | 跑 `layouts_are_valid` / `every_method_is_reachable` |
| 新对象类型 | `GeoKind`/`GeoObject`、`pakoo_forest`、`solve`、telescope 图标 | 类型码、KindMask 位、名称/解释、测试 |
| 新视图类型 | `canvas/projection.rs`、`document.rs`、`gmk3_app/app/gui/view_tabs.rs` 等 | 序列化、属性栏视图列表、拾取/标签、投影测试 |
| 新主题 | `gmk3_app/theme.rs` + `gruvbox.rs`/`CanvasColors` | 几何色板不动；入口在顶栏设置 |
| 新组件 | `gmk3_app/components/` | 主题色走 palette；无图片资源 |
| 新文案 | `i18n.rs` 的 `texts!` 表 | 中英都要；EN 不得含汉字 |
| 新语言 | `lang.rs` + `Text::text` 分支 | 文案表是全量穷尽匹配 |
| 新示例 | 往 `examples/` 丢 `.gmk3` | 重新编译即自动进菜单；必须能解析 |
| 改注释设计 | `doc/comments.md`、`monkey/mod.rs`、`monkey/gmk.rs`、`gmk3_app/app/gui/object_list.rs` | 保持组首 trivia，不新增注释锚点 |
| 新增可编辑入口 | `gmk3_app/app/{editing,document}.rs` 中修改前快照并调用 `record_document_edit*` / `DocumentSession::record_*` | 明确图表聚焦目标；连续手势用显式 merge_key |

## 8. 测试地图

- `monkey/gmk.rs`：解析/序列化/诊断、注释扫描与往返；
- `monkey/mod.rs`：注释 API、组首归一化、删除生命周期；
- `monkey/solve.rs`：解算、绘制、选中光晕、命中；
- `monkey/method.rs`：注册表签名、别名/解释完整性；
- `canvas/camera.rs`：uniform 布局、倾斜、**绕鼠标旋转**；
- `canvas/plotter.rs`：网格步长；
- `gmk3_app/actions/`：状态机、点获取、布局合法性、覆盖、数值槽、渲染 smoke；
- `gmk3_app/components/`：组件 headless smoke（含注释块/编辑器）；
- `gmk3_app/app/`：历史/构造事务、对话框渲染、快捷键状态机、示例解析、画布坐标 smoke；
- `i18n.rs`：文案完整性、英文无汉字、诊断双语；
- `pakoo_forest/*`：几何内核与分类、度量。

命令：

```bash
cargo test
cargo build
cargo build --release
cargo check --target wasm32-unknown-unknown
# Android 见 workflow.md
```
