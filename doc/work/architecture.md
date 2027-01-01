# 架构

## 1. 设计原则

1. **正确性优先**：几何内核的语义、退化情形、复数情形优先于 UI 便利。
2. **射影全函数**：构造没有"失败"分支；退化用零对象/退化对象表达。
3. **分层单一事实源**：
   `.gmk3` 文本 ⇄ `Document`（若干 `Geometry`，每个含 `Monkey` 与 `ViewSet`）
   ⇄ `Monkey` 解算结果 ⇄ `scene` 每帧派生的绘制帧/查询 ⇄ 渲染或交互。
4. **UI 是前端，不是 IR**：选中、操作栏 armed、构造高亮、置灰筛选都只在
   `scene` 的瞬时表现输入与交互层；不写回几何对象。
5. **手排优于自动**：操作栏的按钮取舍/顺序/分组由人决定，核心不推导。
6. **派生优于缓存**：场景帧、视图态（选中/高亮/筛选）每帧派生，避免
   per-object 布尔失效；`SceneFrame` 只复用缓冲，不持久化。
7. **零依赖/小运行时**：组件、菜单、文案表、图标都是手写；画布走 wgpu。
8. **单向依赖**：`monkey` / `view` 是底层纯数据与数学；`scene` 只读二者；
   `canvas` 只消费场景帧；交互层只写 IR 命令；不在底层引入 egui/wgpu。

## 2. 模块地图

```text
src/
├── main.rs                 gmk3-gui：桌面 / wasm GUI 入口；启动示例
├── bin/gmk3-cli/           gmk3-cli：桌面 CLI check / solve / render / search + 生成的编译期方法目录
├── lib.rs                  库入口；导出 gmk3_app/canvas/document/export/i18n/lang/monkey/pakoo_forest/scene/view
│
├── monkey/                 L1 几何 IR + 方法表 + 解算（纯 Rust，不依赖 canvas）
│   ├── mod.rs              Monkey IR、GeoKind/GeoObject、Stmt/StmtNotes、增删改查、solve 缓存只读查询
│   ├── gmk.rs              .gmk 解析 / 注释扫描 / 序列化 / DiagKind 诊断
│   ├── method.rs           246 个方法注册表（232 独立语义）+ 双语别名/解释 + eval
│   ├── conic_param.rs      圆锥曲线外层角度 θ ↔ 内核射影参数 t=tanθ 转发层
│   ├── solve.rs            仅单遍解算 Monkey -> Solved（无绘制/拾取/标签）
│   └── theme.rs            Palette、Shape、StyleSpec（DSL 可序列化样式语义与属性 token）
│
├── view/                   L2 视图模型 + 投影/相机/网格纯数学（不依赖 monkey/document/scene）
│   ├── model.rs            ViewKind / ViewData / ViewSet（持久视图，Document 持有）
│   ├── export.rs           ViewExportSettings / CanvasSpec（随 `.gmk3` 视图行往返）
│   ├── line_style.rs       LineStyleId（应用级 ink/normal 线条风格，不进入 DSL）
│   ├── projection.rs       ViewProjection / CompactCamera、正逆映射、解析偏导
│   ├── camera.rs           Mat3F64 / ProjectiveCamera / 视角预设 / 截断数学
│   ├── grid.rs             GridMode、nice numbers、网格步长/相位、CPU 吸附数学
│   └── theme.rs            ThemeId（纯主题标识；具体颜色由 scene::style 解析）
│
├── document.rs             L2 Document/Geometry：多几何图表 + 标题/副标题/注解 + 每图表视图
│                          依赖 monkey + view；`.gmk3` 分区解析与序列化
│
├── scene/                  L3 场景层（IR + 视图 + 瞬时表现态 → 可绘制/可拾取事实）
│   ├── mod.rs              导出 build_into / SceneFrame / SceneInput / FrameStyle / 查询
│   ├── frame.rs            SceneFrame（图元缓冲 + labels + time）与 SceneInput / FrameStyle
│   ├── state.rs            KindMask / ViewState / Emphasis（瞬时表现态，不属于 IR）
│   ├── style.rs            CanvasColors、DotStyle/LineStyle/ConicStyle/DdotStyle、主题配色解析
│   ├── build.rs            StyleSpec → 画布样式、复合展开、光晕/复合对象配对指示线、标签、幽灵预览
│   ├── labels.rs           刻度/轴名 + 对象名标签（CanvasLabel 纯数据）
│   └── query.rs            pick / snap_point / world_at_ndc / dot_to_ndc / nearest_on_line/conic / kinds_present
│
├── canvas/                 L4 渲染后端（只消费 SceneFrame + ViewData + FrameStyle）
│   ├── prepare.rs          SceneFrame + ViewData -> PreparedDrawData（投影/截断挤出/实例数据）
│   ├── renderer.rs         wgpu 管线 / uniform / callback
│   ├── gpu.rs              wgpu 顶点/实例布局、CanvasUniforms、PreparedDrawData
│   ├── fonts.rs            内嵌 Jost + IM Fell Great Primer（GUI 与无头 PNG 共用；按线型切换 Proportional 首位）
│   ├── ink.rs              内置 512×512 RG8 可平铺油墨噪声 LUT 生成（启动一次）
│   └── shaders.wgsl        画布着色器（网格、轴、曲线、点、灭线）
│
├── gmk3_app/
│   ├── app/                egui 应用壳与界面实现
│   │   ├── mod.rs          Gmk3App（scene/session/actions/ui/runtime/export）、new、eframe::App::ui、顶层组合
│   │   ├── state.rs        UI 临时状态（对话框/拖拽/编辑缓冲/移动端/命令队列）
│   │   ├── commands.rs     帧命令队列：下一帧解算前应用；唯一 solve_frame 边界与进行中拖拽续接
│   │   ├── view_motion.rs  视角矩阵/压缩视图复位动画（瞬时运行态，写回 ViewData）
│   │   ├── session.rs      DocumentSession：文档、撤销重做、构造事务（无 egui）
│   │   ├── history.rs      DocumentHistory / ConstructionHistory
│   │   ├── document.rs     图表/视图切换与增删、新建/导入/导出、菜单路由
│   │   ├── code_page.rs    代码页文本同步、应用、诊断状态
│   │   ├── editing.rs      编辑事务、注释/样式/删除、构造点击
│   │   ├── export_state.rs 导出运行时：总览/示例预览缓存、generation、渐显时间与共享 GPU 任务接线
│   │   ├── shortcuts.rs    键盘快捷键与删除状态机
│   │   └── gui/            egui 表现层：top/view/chart/act/properties/object_list/
│   │                       overview/code/mobile/canvas/widgets + dialogs/
│   ├── theme.rs            Theme 四主题（映射 ThemeId）、canvas_colors、apply
│   ├── gruvbox.rs          Gruvbox 明暗 Visuals
│   ├── widgets.rs          MobileTab、底栏图标、占位绘制辅助
│   ├── telescope.rs        对象名牌（telescope）+ 图标计划
│   ├── components/         Material 3 风格组件 + 注释块/编辑器 + top_menu
│   ├── clipboard.rs        三端剪贴板
│   └── actions/            操作栏：无 egui 的状态机/布局/点获取 + egui 待定条/ribbon 渲染与图标
│                           （后续可把 pending.rs/render.rs/icon.rs 移到 app/gui/，状态层保持无 egui）
│
├── export/                 L5 导出：Document + View -> SceneFrame -> PreparedDrawData / PNG
│   ├── mod.rs              纯导出帧 ExportFrame、ExportOverrides、两个导出入口
│   ├── png.rs              共享无头 wgpu + 无头 egui 标签后端
│   └── labels.rs           CanvasLabel 的 egui 绘制适配器（GUI 交互画布与无头 PNG 共用）
│
├── i18n.rs                 Text 文案宏表、动态文案、诊断渲染、方法短标签
├── lang.rs                 Lang { Zh, En } + 系统语言检测
└── android.rs              Android 入口、JNI、系统栏、CJK 字体兜底、120fps
```

### 依赖方向

```text
main / android ──> gmk3_app::app（egui 应用壳）
                      ├── app/gui ──> canvas::renderer + export::labels
                      ├── session / history / document / editing / code_page
                      └── canvas::prepare / scene / view / monkey / pakoo_forest

pakoo_forest（L0，无上层依赖）
   ▲            ▲
monkey (L1)    view (L2)
   ▲            ▲
   ├── document (L2) ──┐
   │                   │
   └──── scene (L3) ◄──┘
            ▲
      ┌─────┼──────────────┐
   canvas  actions(状态/点获取)  export
            ▲
       gmk3_app
```

约束：

- `monkey` 只依赖 `pakoo_forest`（以及轻量 `lang` 的方法双语元数据）；
- `view` 只依赖 `pakoo_forest`（投影函数需要 `Dot` 类型）；
- `document` 只依赖 `monkey + view`；
- `scene` 只依赖 `monkey + view + pakoo_forest`；
- `canvas` 只依赖 `scene + view + pakoo_forest`（以及 egui/wgpu 渲染依赖）；
- `actions` 的状态机与点获取只依赖 `monkey + view + scene`；egui 渲染文件同目录但边界清晰；
- `export` 只依赖 `document + view + scene + canvas`，不依赖 `gmk3_app`；
- `docs` / CLI / 测试可使用上述任意下层，不反向依赖。

## 3. 核心数据流

### 3.1 文本 → 几何

```text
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

### 3.2 解算 → 场景 → 绘制

每帧固定顺序（仍保持每帧完整更新，不做脏帧/跳帧）：

```text
advance_time()
apply_pending_commands()      // 应用上一帧 UI 入队的文档/几何命令
poll_web_messages()           // 嵌入加载（解算前）
tick_active_drag()            // 续接进行中的点拖拽（解算前改参；松手时提交历史）
end_gesture() / handle_shortcuts()   // 当帧输入，解算前生效
solve_frame()                 // 每帧唯一一次 Monkey::solve_at(time)
render UI                     // 面板/画布消费已解算快照
  ├─ 会改几何/替换文档的按钮/菜单/对话框 → AppCommand 入队下一帧应用
  └─ 样式/注释/标题/视图导航/相机 → 不使 solved 失效，可当帧生效
```

`Gmk3App::ui` 每帧只调用一次 `solve_frame()`；`draw_canvas` 只消费已解算快照，
不再解算。离散编辑允许一帧延迟到下一帧解算前落地；拖拽在解算前由
`tick_active_drag` 当帧更新。撤销/重做仍由命令应用时的 `record_document_edit*`
写入同一 `DocumentHistory`，快照与合并语义不变；代码页应用与其他命令同队列，
并按入队顺序先于依赖它的切换/新建命令执行。

```text
Monkey::solve_at(time)
  └─ monkey::solve::solve
       └─ 逐 Stmt 调 MethodDef::eval
            └─ ArgValue::Ref / Lit
                 └─ 写入 Solved { object: GeoObject }

scene::build_into(&mut scene_frame, &SceneInput {
    monkey, view, viewport_px, pixels_per_point, style, state, previews, time
})
  ├─ 清空并复用 SceneFrame 缓冲
  ├─ 生成坐标轴/刻度标签（scene::labels）
  ├─ 跳过零对象 / 非实对象 / 不可见对象
  ├─ ViewState::emphasis(id, kind) -> Highlighted / Normal / Dimmed
  ├─ 复合类型展开为图元（Ddot=2 点，XLine=2 线，Tdot=3 点，
  │  TLine=3 线，Tcir=3 曲线，Qdot=4 点，DXLine=4 线）
  ├─ 选中光晕/复合对象配对指示线、待定幽灵预览（previews）
  ├─ 生成对象名标签（本轮仅点；追加在刻度标签之后）
  └─ 写入 SceneFrame { dots/lines/conics/ddots/d_dot_waves, labels, time }

canvas::prepare::prepare_draw_data(&SceneFrame, &ViewData, &FrameStyle, viewport_px, ppp)
  ├─ 按 ViewProjection（平面/压缩/复仿射）投影、截断挤出、生成实例
  ├─ 网格/坐标轴/灭线 uniform 来自 ViewData + FrameStyle
  └─ PreparedDrawData → canvas::renderer（wgpu）
```

导出、CLI `render` 与交互画布使用**同一条** `scene::build_into → canvas::prepare` 路径；
区别只是导出使用独立快照和 `ViewState::default()`，不经过 `Gmk3App`。

### 3.3 Document 与多几何 / 视图

```text
.gmk3 文本
  └─ gmk::split_sections
       ├─ preamble           版本头之后、第一个分区头之前
       │    ├─ title         第一个注释（单行化）
       │    ├─ subtitle      第二个注释（单行化）
       │    └─ content       第三个及之后的注释合并
       ├─ document_lines    [document] 原文行（active=<几何名> / 面板显隐）
       └─ geometries[]      [geometry] / [geometry 名字] → 等长 mask 文本
            └─ views_lines  每个几何图表各自 [views 名字] 的原文行
             ↓
Document::from_dsl
  ├─ 每个 Geometry 独立 Monkey::from_dsl(mask)
  ├─ 每个 Geometry 独立 parse_views_section(views_lines) → ViewSet（view::model）
  └─ Document { title, subtitle, content, geometries, active_geometry, 面板显隐 }
```

- `self.doc` 是 app 的唯一持久事实源；相机/显示开关也直接保存在
  `active_geometry().views.active_view()` 的 `ViewData` 中；
- 切换图表/视图只改 `Document` 的活动下标，**不再**从 `Plotter` 手工
  `save_view/load_view`；`UiState.loaded_view` 已删除；
- 相机交互直接通过 `ViewData::with_projection(...)` 写回 `ViewData`；
- 视角动画（矩阵插值/压缩复位）是 `RuntimeState.view_anim` 的瞬时状态，
  每帧写回 `ViewData`，不写入 `.gmk3`；
- 当前图表由 `active_geometry` 下标决定，写入 `[document] active=`；当前视图由
  `active_geometry().views.active` 决定；
- 底部图表栏选中图表；画布属性栏「视图」纵列最多显示 3 项、超出局部滚动。
- 全局标签页（总览 / 代码 / AI）与图表切换互斥单选；激活时隐藏画布与左右栏。

### 3.4 文档历史（撤销 / 重做）

```text
用户编辑（构造 / 删除 / 属性 / 注释 / 文档头 / 图表 / 视图 / 代码页）
  └─ 修改前克隆 Document → DocumentHistory::commit
       ├─ same_history_content：忽略活动图表/视图与相机导航，无内容变化不入栈
       ├─ merge_key 仅用于连续手势（滑块/滚轮），手势结束 end_gesture
       ├─ meta 记录 label + undo_geometry / redo_geometry
       └─ 清空 redo 栈
撤销 / 重做
  └─ DocumentHistory::undo/redo（每栈只存一个边界快照，当前 doc 为另一端）
       ├─ preserve_navigation_from：保留当前相机/显示/面板状态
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

### 3.5 场景查询（拾取 / 吸附 / 点来源）

```text
scene::query::pick(monkey, view: &ViewData, viewport_pt, pos_ndc, mask)
  ├─ 投影到 NDC（scene 共享 view::projection）
  ├─ 按像素各向异性算距离
  ├─ 命中半径：点类视觉半径×1.5（最小 8pt），线类线宽+8.5pt
  ├─ 优先级：点/骈点/合点 > 线/曲线
  └─ 跳过零 / 非实 / 不可见 / 不在 KindMask 的类型
```

`scene::query` 同时提供：

- `snap_point(view, wx, wy, aspect, viewport_px)`：复用 `view::grid` 的显示模式与
  主网格步长（空白不吸附；主要/次要按轴吸附；点状只吸附格点；正三角吸附三角格点）；
- `world_at_ndc` / `dot_to_ndc`：坐标换算；
- `nearest_on_line` / `nearest_on_conic`：拖拽与点预览的参数求解；
- `kinds_present(monkey)`：操作栏可用性过滤。

交互层（`actions/point.rs`）负责优先级策略与写回 IR（自动点、参数填槽），
场景层只做只读几何/投影查询。

### 3.6 操作栏 → 构造

```text
用户点操作按钮
  └─ ActionManager::arm(monkey, action)
       ├─ 解析方法名 -> MethodId
       ├─ 按 ActionSpec::bind 把当前选中对象填入实参槽
       ├─ 初始化数值槽 / 点工具状态
       └─ 若所有槽已满 -> Monkey::add -> 清空选中

用户点画布 / 对象列表
  └─ actions::point::handle_click
       ├─ 等待点：scene::query::pick(Dot) > nearest_on_line/conic > snap_horizon（显示灭线时）> snap_point 自由点
       ├─ 等待其他引用：scene::query::pick(..., KindMask::of(kind))
       └─ 等待字面量：CanvasPoint / OnLine / OnCurve / Number

所有槽填满
  └─ Monkey::add(method, args)
       ├─ 自动命名 d1/l1/c1/dd1/q1/x1/dx1（最小可用编号）
       ├─ StyleSpec::default_for(kind)
       └─ 清空缓存；下一帧 solve → scene → prepare
```

## 4. 关键类型

| 类型 | 位置 | 作用 |
|---|---|---|
| `Document` | `document.rs` | 标题/副标题/注解 + `Vec<Geometry>` + 当前图表下标 + 面板显隐；唯一持久事实源 |
| `Geometry` | `document.rs` | 一个具名几何图表：`name` + 独立 `Monkey` + 独立 `ViewSet` |
| `Monkey` | `monkey/mod.rs` | 几何 IR：语句、名字索引、解算缓存；只读查询 `solved_object/is_solved` |
| `Stmt` / `StmtNotes` | `monkey/mod.rs` | 构造语句与组首 above/inline 注释；`Monkey::tail_note` 存文档尾注释 |
| `ObjectId` | `monkey/mod.rs` | `u64` 连续编号；删除会重映射，不跨操作持久 |
| `GeoKind` / `GeoObject` | `monkey/mod.rs` | 11 种类型与解算后的实际几何对象 |
| `MethodDef` | `monkey/method.rs` | 规范名、签名、双语别名/解释、`eval` |
| `StyleSpec` | `monkey/theme.rs` | 可序列化绘图属性（色/粗细/线型/可见/标签/可拖动） |
| `ViewKind` / `ViewData` / `ViewSet` | `view/model.rs` | 持久视图类型、单视图数据、多视图集合；Document 持有 |
| `ViewProjection` / `ProjectiveCamera` / `CompactCamera` | `view/projection.rs`、`view/camera.rs` | 运行时投影/相机数学 |
| `GridMode` / `view::grid` | `view/grid.rs` | 网格模式与步长/相位/吸附纯数学 |
| `ViewExportSettings` / `CanvasSpec` | `view/export.rs` | 视图行导出预设，随 `.gmk3` 往返 |
| `ThemeId` | `view/theme.rs` | 纯主题标识，Document/导出与 UI 共用 |
| `LineStyleId` | `view/line_style.rs` | 应用级线条风格（ink/normal），运行时/导出使用，不进 DSL |
| `SceneFrame` / `SceneInput` / `FrameStyle` | `scene/frame.rs` | 一帧场景图元缓冲与只读输入 |
| `KindMask` / `ViewState` / `Emphasis` | `scene/state.rs` | 类型集合、瞬时表现态与强调级别（不进 IR） |
| `CanvasLabel` / `LabelAnchor` / `LabelKind` | `scene/labels.rs` | 纯数据画布标签（刻度/轴名/对象名） |
| `CanvasColors` / `DotStyle` / `LineStyle` / `ConicStyle` / `DdotStyle` | `scene/style.rs` | 场景/画布外观样式与主题配色解析 |
| `PreparedDrawData` / `CanvasUniforms` | `canvas/gpu.rs` | GPU 顶点/实例/uniform 数据 |
| `ExportFrame` / `ExportOverrides` | `export/mod.rs` | 导出快照与覆写 |
| `DocumentHistory` / `DocumentSession` | `gmk3_app/app/history.rs`、`session.rs` | 内存撤销重做与构造事务 |
| `AppCommand` | `gmk3_app/app/commands.rs` | 下一帧解算前应用的延迟命令（几何/文档替换/构造操作） |
| `ViewAnim` | `gmk3_app/app/view_motion.rs` | 相机动画瞬时状态 |
| `ActionManager` | `gmk3_app/actions/mod.rs` | 唯一选中 + 构造状态机 |
| `Layout` | `gmk3_app/actions/layout.rs` | 手排操作栏表 |
| `Lang` / `Text` | `lang.rs` / `i18n.rs` | 运行时语言 + 双语文案表 |

## 5. 必须保持的不变量

1. **几何全函数**：`MethodDef::eval` 不返回 `Result`；零对象是合法结果。
2. **SSA**：解析器保证实参只引用已定义对象；`Monkey::add` 由操作栏保证。
3. **IR 纯净**：`monkey` 不依赖 `view/scene/canvas/document`；不持有选中/高亮/主题解析。
4. **视图纯数据**：`view` 不依赖 `monkey/document/scene/canvas`；`ViewProjection` 从 `ViewData` 派生，不在渲染层留第二份相机状态。
5. **场景只读派生**：`scene` 不写回 IR；`SceneFrame` 每帧由 `build_into` 清空重填，不进入历史；幽灵预览永远不可拾取。
6. **绘制/查询一致性**：`scene::build_into` 与 `scene::query` 共享 `view::projection` 与可见性/复合展开规则；画布提示与点击命中一致。
7. **文档单一事实源**：`Document` 拥有全部几何图表与视图；活动 `Monkey`/`ViewData` 从 `active_geometry` 下标派生；不再有 `Plotter` 相机副本或 `loaded_view`。
8. **分区严格性**：`.gmk3` 必须至少有一个 `[geometry ...]`；几何名合法且唯一；
   `[views 名字]` 必须在其 `[geometry ...]` 之后且每个图表最多一次；每个图表至少一个视图。
9. **名字**：对象名合法、唯一、非保留字；自动命名用最小可用编号。
10. **样式**：`StyleSpec` 是唯一进 DSL 的表现属性；选中/高亮/筛选不进 DSL。
11. **选中归属**：`ActionManager` 持有唯一选中；`Monkey` 不存 selection。
12. **筛选派生**：不存 per-object 置灰 bool；用 `ViewState` + `KindMask` 每帧派生。
13. **操作栏完整性**：布局表必须覆盖方法注册表中的每个方法
    （`every_method_is_reachable` 测试；UI 自由点由点工具生成 `d_xyz_f_f_f`，`d_xy_f_f` 保留方法表）。
14. **布局合法性**：`bind` 槽类型必须等于上下文类型；字面量槽必须有填充方式
    （`layouts_are_valid` 测试）。
15. **示例**：`examples/*.gmk3` 必须都能解析（`bundled_examples_parse`）。
16. **历史边界**：历史仅在内存、不写入 `.gmk3`；事务提交必须指定目标图表；
    连续手势才允许合并；一次多步构造（含自动辅助点）是一个原子步骤；
    撤销/重做保留当前导航状态并回到目标图表画布。
17. **全局时间与停机**：`T!` 由 `solve_at(time)` 注入；任意时间点可 O(1) 定位、
    单遍全函数求值，无需时间轴状态机；无环 SSA 依赖使 DSL 图灵不完备，求值必然停机。
18. **每帧一次解算**：`solve_frame()` 是唯一解算入口，位于应用命令/当帧输入之后、
    UI 渲染之前；渲染期间的几何修改走 `AppCommand` 队列，下一帧解算前应用；禁止在
    面板或画布绘制中直接 `solve_at`。
18. **线条风格边界**：`LineStyleId` 是应用级开关（默认 normal），不写入 `.gmk3`；
    `ink` 仅由 `canvas` 片段着色器调制几何线条/圆锥曲线覆盖率，不改变几何求解、拾取与干净线型像素。

## 6. 性能模型

- 解算：每帧 O(stmts) 单遍（`solve_frame` 每帧仅一次）；解算缓存 `Monkey::solved` 在结构变更时失效。
- 场景构建：每帧 O(对象数) 收集带样式图元与标签；`SceneFrame` 复用缓冲，不引入 trait object/哈希。
- 渲染准备：每帧 O(图元数) 投影/挤出/实例化，保持 f64 射影变换 → f32 实例数据。
- 拾取/吸附：仅点击/hover 时 O(对象数)，在 NDC 空间算像素距离；网格步长与渲染共享 `view::grid`。
- 视图操作：`ViewData::with_projection` 是轻量快照写回；动画每帧只修改当前 `ViewData` 的相机字段。
- 操作栏：布局表是 `'static` 数据；按钮/分组/图标每帧直接遍历，不分配。
- 视图态：`KindMask` 是 `u16`，`ViewState` 可 `Copy`，无每帧分配。
- 字体：Jost 与 IM Fell Great Primer `include_bytes!` 编入二进制（`canvas::fonts`）；无运行时文件 IO。
- 油墨线条：仅真实几何线条/圆锥曲线的覆盖率片元做一次内置噪声 LUT 纹理采样与 `fwidth` 淡出；
  油墨半宽限制在原挤出 quad 内，不增加 quad 面积；`normal`、光晕、波浪与坐标轴跳过；无新增 pass。
- 示例：`build.rs` 编译期 `include_str!`；无运行时文件 IO。

## 7. 扩展点

| 要加的东西 | 改哪里 | 别忘 |
|---|---|---|
| 新几何方法 | `monkey/method.rs` 追加 `MethodDef` + `eval` | 中英别名/解释、签名测试、布局覆盖测试 |
| 新操作栏按钮/分组/顺序 | `gmk3_app/actions/layout.rs` | 跑 `layouts_are_valid` / `every_method_is_reachable` |
| 新对象类型 | `GeoKind`/`GeoObject`、`pakoo_forest`、`scene/build.rs`、`scene/query.rs`、telescope 图标 | 类型码、KindMask 位、名称/解释、测试 |
| 新视图类型 | `view/model.rs`、`view/projection.rs`、`document.rs`、`scene/labels.rs`、属性栏视图列表 | 序列化、拾取/标签、投影测试 |
| 新绘制样式/主题 | `scene/style.rs`、`monkey/theme.rs`（DSL token）、`gmk3_app/theme.rs` | 中英/主题测试；几何色板独立 |
| 新组件 | `gmk3_app/components/` | 主题色走 palette；无图片资源 |
| 新文案 | `i18n.rs` 的 `texts!` 表 | 中英都要；EN 不得含汉字 |
| 新语言 | `lang.rs` + `Text::text` 分支 | 文案表是全量穷尽匹配 |
| 新示例 | 往 `examples/` 丢 `.gmk3` | 重新编译即自动进菜单；必须能解析 |
| 改注释设计 | `doc/comments.md`、`monkey/mod.rs`、`monkey/gmk.rs`、`gmk3_app/app/gui/object_list.rs` | 保持组首 trivia，不新增注释锚点 |
| 新增可编辑入口 | `gmk3_app/app/{editing,document}.rs` 中修改前快照并调用 `record_document_edit*` / `DocumentSession::record_*` | 明确图表聚焦目标；连续手势用显式 merge_key |

## 8. 测试地图

- `monkey/gmk.rs`：解析/序列化/诊断、注释扫描与往返；
- `monkey/mod.rs`：注释 API、组首归一化、删除生命周期；
- `monkey/solve.rs`：纯解算、样例几何、退化/虚对象、计算器示例；
- `monkey/method.rs`：注册表签名、别名/解释完整性；
- `view/camera.rs`：矩阵旋转/倾斜/缩放；`view/grid.rs`：nice step、网格矩阵、吸附；`view/projection.rs`：压缩视图投影/偏导；
- `scene/build.rs`：绘制图元、复合展开、光晕/波浪、标签、隐藏/虚/零对象；
- `view/complex.rs`：复仿射三面视图的 `ComplexCamera`（三面共享轴参数化、正交旋转、面命中、
  按面平移/缩放、三面投影；`infinite_a` 模式以墙角 `C=(1,0,0)` 为旋转中心并采用象限域与
  0.5→2.5 棱渐隐）；`ViewKind::{Complex, ComplexInfiniteA}` 与 `ViewProjection::Complex`
  持有该相机；
- `scene/query.rs`：拾取优先级、命中半径、极小齐次尺度、压缩视图拾取/标签、复仿射视图
  三面投影拾取（虚点任意面投影均命中同一对象）；
- `canvas/prepare.rs`：平面/压缩视图 uniform、坐标轴层顺序、灭线、复合对象配对指示线；复仿射视图
  用 CPU 把立方体框架、三面网格/坐标轴、实面实对象和复点三面投影写入现有 2D 线/点管线；
  无限 A 版按渐隐域裁剪细分并逐段乘 alpha；
  `canvas/gpu.rs`：uniform 布局；
- `gmk3_app/actions/`：状态机、点获取、布局合法性、覆盖、数值槽、渲染 smoke；
- `gmk3_app/components/`：组件 headless smoke（含注释块/编辑器）；
- `gmk3_app/app/`：历史/构造事务、对话框渲染、快捷键状态机、示例解析、画布坐标 smoke、相机动画；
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
