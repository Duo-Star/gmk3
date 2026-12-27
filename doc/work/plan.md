# 暂缓方案与后续架构优化

> 状态：第 1 节自由对象尚未实施；第 2 节为 2026-12-27 分层重构后的待办架构清单（未实施）；
> 真正实施前请重新评审下面「待确认」项。

## 1. 自由直线与自由圆锥曲线

### 1.1 自由直线

建议参数化：

```gmk3
l_free_f_f  θ d
```

- `θ`：法线方向角；
- `d`：原点到直线的有符号距离；
- 直线：`cosθ · x + sinθ · y - d = 0`；
- 始终使用单位法线，避免齐次系数尺度漂移。

交互草案：

- 鼠标拖动：保持 `θ`，更新 `d`，实现平行移动；
- 旋转：保持「离光标最近的直线点」不动，更新 `θ` 与 `d`；
- 触屏双指：两个世界点确定一条线，反算 `θ,d`。

已知冲突：

- 现有 `Shift+D` 是切换可拖动，`Shift+滚轮` 是调粗细 / 旋转画布；
- 原提案的 `Shift+D+滚轮` 会与现有快捷键冲突，需要改成
  `Shift+滚轮` 调自由直线方向，或引入显式平移/旋转模式。

### 1.2 自由圆锥曲线

建议参数化：

```gmk3
c_free_f_f_f_f_f_f  a b c d e f
```

- 内部归一化六系数；
- 可表示椭圆、抛物线、双曲线和退化圆锥曲线；
- UI 可以后续派生中心、轴、离心率等展示。

拖动草案：

1. 鼠标命中曲线，求最近参数 `t0`；
2. 以 `t0` 为中心，在参数角上均分取 4 个锚点；
3. 四个锚点在本次拖动期间固定；
4. 第五个点跟随鼠标；
5. 每帧用五点重新构造圆锥曲线，归一化后写回六系数。

这样拖动是稳定的一参数变形，不会每帧重新均分造成漂移。

暂定只做「拖动一点变形」，不做整体平移/旋转。

## 2. 后续架构优化与干净清单

> 2026-12-27 `view / scene` 分层重构后的待办清单，按优先级排列；均未实施。
> 当前主链路依赖方向已收敛为：`pakoo_forest ← monkey/view ← document/scene ← canvas/actions/export ← gmk3_app`。

### P0：交互边界与场景规则

1. **`actions` 仍混合“无 UI 交互状态机”和 egui 绘制**
   - `actions/mod.rs`（状态机）、`layout.rs`（手排表）、`point.rs`（点获取）不依赖 egui；
   - `pending.rs`、`render.rs`、`icon.rs` 是 egui 绘制（`icon.rs` 1043 行，`pending.rs` 约 671 行生产代码），导致目录职责不一致。
   - 建议：把无 UI 部分收敛为 `interaction/` 或 `actions::core`，egui 部分移到 `app/gui/actions_ui/`；`ActIcon` 语义枚举与 egui 画法拆开。

2. **`scene::build` 与 `scene::query` 分别维护一份“可见性/复合展开”规则**
   - `scene/build.rs` 的 `draw_object` 按 `GeoObject` 分支展开；
   - `scene/query.rs` 的 `dist_to_object` 又写了一遍复合对象展开和可见性判断；
   - 目前行为测试通过，但以后新增对象类型或调整可见规则时容易“画得出却点不到”。
   - 建议：抽出 `scene::resolve`（如 `visible_objects` / `for_each_primitive` / `decompose`），绘制与拾取共用同一套规则。

3. **`Palette` 的暗亮颜色解析仍在 `monkey::theme`**
   - `Palette` 枚举与 token 解析属于 DSL 语义，留在 `monkey` 合理；
   - 但 `Palette::resolve/content/chip/halo` 已经是具体主题表现，却被 `scene/build.rs`、`gmk3_app/components/colors.rs`、`telescope.rs` 等调用。
   - 建议：把具体 RGBA 解析移到 `scene/style.rs`（或共享 `appearance` 模块），`monkey` 只保留可序列化语义样式。

### P1：文案、组件与文档模型

4. **按钮文案有三套来源**
   - `monkey/method.rs`：`alias_zh/alias_en`、`explain_zh/explain_en`，且 `MethodDef::alias(lang)` 让领域层依赖 `Lang`；
   - `i18n.rs`：约 100 行按方法名字符串匹配的 `action_label`；
   - `actions/layout.rs` / `actions/mod.rs`：`Action.label: Option<Text>` 第三套覆盖。
   - 建议：明确“方法说明”和“按钮短标签”的单一来源；按钮标签优先放在布局表的 `Text` 字段，消除 `i18n::action_label` 的大 match；把 `Lang` 解析留在 i18n/展示层，`monkey` 只保存双语静态数据。

5. **`telescope.rs` 仍然混纯图标规划与 painter/布局**
   - `gmk3_app/telescope.rs` 约 1312 行生产代码，包含 `icon_plan` 纯函数、图元定义、painter、telescope chip 布局；
   - 与 `components/` 的小重复（如 `rgba32`、`text_width`、`smoothstep` 等）。
   - 建议：拆成 `telescope::icon_plan`（纯数据、独立测试）和 `telescope::paint`/chip 控件，放进 `components/` 体系。

6. **`Document` 仍携带桌面 UI 偏好且被 GUI 直接改写**
   - `show_action_bar/show_object_list/show_properties` 属于桌面界面偏好，却在 `Document` 中公开字段，由 `app/gui/chart_bar.rs` 直接改；
   - 历史语义里又要特殊处理“保留面板显隐”。
   - 建议：封装为 `DocumentPrefs` / 文档显示设置 API，或明确拆成“文档数据 + 会话 UI 偏好”；避免 GUI 直接改领域字段。

7. **`document.rs` 同时承担文档模型与视图 DSL 解析/序列化**
   - 约 900 行生产代码，其中 `[views]` 的 tokenizer、字段解析、`format_view_line` 以及分区诊断混在 `Document` 实现里。
   - 建议：拆 `document/view_dsl.rs`，让 `document.rs` 只负责多几何文档与视图集合组织；`view` 保持纯模型，不把诊断 DSL 反向塞进 `view`。

### P2：接口收口与超大文件

8. **`scene::query` / `scene::build` 的 `ViewProjection` 重复派生**
   - 目前 `scene::build_into`、`canvas::prepare_draw_data`、`scene::query::pick/snap/world_at_ndc`、`ViewData::with_projection` 都会各自调用 `ViewData::to_projection()`；
   - 性能影响很小，但接口上每一层都重新解释“当前视图”，压缩视图会重复 `orthonormalize()`。
   - 建议：在帧入口/一次交互事件入口派生一次 `ViewProjection`，向下传 `&ViewProjection`；仍然由 `ViewData` 做唯一事实源，不加缓存副本。

9. **每帧解算调度仍分散在 app**
   - `app/mod.rs` 帧入口 solve 一次，`app/gui/canvas.rs` 绘制前又 solve 一次；
   - 静态文档每帧仍重复 `solve_at`，且时间 `T!` 与普通静态文档没有区分。
   - 建议：引入轻量的 `DocumentSession::solve_frame(time)` / dirty 标记，`Monkey` 只在结构变更或时间依赖变化时重算；这既是性能优化也是 app 编排收敛。

10. **超大文件继续拆分**
    - `monkey/method.rs` 约 3236 行生产代码：可按对象族拆成多个方法定义文件，再由一个注册表按顺序拼接；
    - `actions/layout.rs` 约 1463 行静态表：可按上下文拆文件或由多个静态表组合；
    - `monkey/gmk.rs` 约 1286 行：解析/注释 trivia/序列化/诊断可再分层；
    - `scene/labels.rs` 约 1135 行：刻度生成与标签布局/避让可拆；
    - `canvas/prepare.rs` 约 799 行：平面/压缩视图准备与骈点波浪绘制可拆；
    - `i18n.rs` 约 873 行：可按面板/动作/诊断分表再由 `Text` 聚合。

11. **公共 API 面仍偏宽**
    - `lib.rs` 把 `canvas/document/export/i18n/lang/monkey/pakoo_forest/scene/view` 全部 `pub mod`，内部大量 `pub` 函数/字段；
    - 如果库定位不是外部 SDK，建议默认 `pub(crate)`，只在 `lib.rs` 暴露 Android / CLI / 未来前端真正需要的门面；
    - `Gmk3App` 的 `scene` 已收为 `pub(crate)`，可继续把 `actions` / 内部状态模块收窄。

12. **`export/labels.rs` 的 egui 适配层位置略尴尬**
    - 纯导出数据层在 `export/mod.rs`，但 `draw_canvas_labels` 是 egui 适配器，位于 `export/labels.rs`，同时被 GUI 和 CLI 使用；
    - 建议与 `canvas::fonts` 一起归入 `canvas` 的 egui 文字适配层，或明确放在共享 `egui_adapter`，让 `export` 的“纯数据层”文档更名副其实。

### P3：工程卫生与守门

13. **CI 仍然只做 `cargo check`**
    - 目前 `.github/workflows/ci.yml` 没有 `cargo test`、`cargo clippy`、`cargo fmt --check`；
    - 建议加入库/CLI/集成测试门禁；clippy 先排除或单独处理冻结的 `pakoo_forest` 旧警告。

14. **格式与 lint 未完全统一**
    - 当前 `cargo fmt --check` 还有约 34 个文件差异，主要剩在 `src/pakoo_forest`、`actions/`、`components/`、`telescope.rs`、`i18n.rs` 等；
    - `cargo clippy --all-targets` 仍有约 128 条警告，核心外主要是过时/可简化写法（含 large enum variant、collapsible if、redundant closure 等），以及 `actions/icon.rs`、`pending.rs` 的 `too_many_arguments`；
    - 建议按模块分批清理，避免一次性格式化 `pakoo_forest` 影响内核冻结约定。

15. **仓库杂物**
    - 根目录 `temp.md` 是已跟踪、当前未被引用的 30KB 三维扩展草稿；若不再保留为设计参考，可移入 `doc/think/` 或删除；
    - `src/bin/gmk3-cli/search.rs` 有一处 `#[allow(dead_code)]`，确认是否仍有需要保留的兼容字段；
    - `gmk3_app/app/gui/code.rs` 的 AI 占位页、`widgets.rs` 的占位辅助是产品占位，不是架构问题，可保留但最好集中标注。

建议下一轮顺序：先做 P0-2（场景共享 resolve/decompose），再做 P0-1（actions 拆分 egui/状态机），随后 P0-3 + P1-4/5（配色解析、文案、telescope），然后 P1-6/7（DocumentPrefs、document/view_dsl），最后处理 P2 与 P3。

## 3. 自由对象待确认

1. 自由直线参数用 `θ,d`，还是直接三系数？
2. 自由直线旋转支点用「光标最近点」是否可以？
3. `Shift+D+滚轮` 与现有快捷键冲突，是否改为 `Shift+滚轮`？
4. 触屏双指点线是否只在「自由直线已选中」时生效？
5. 自由圆锥曲线是否只做拖动一点变形，暂不做整体平移？

---

# Headless CLI（已实施）

原 CLI 草案已整理并实现于独立文档 [cli.md](cli.md)：`check`、`solve`（结构化解算数据）、`render`（无头 PNG）、`search`（共享方法目录查询），以及 `data/methods/` + `tools/` 的源码机械捕获与目录生成；后续 SVG/TikZ 等未实施项见该文档末节。
