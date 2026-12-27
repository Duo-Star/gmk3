> 状态：已实现（2026-12-11）。实际格式与行为以 geometry.md / architecture.md / ui-ux.md / decisions.md 为准；本文保留当时的设计过程。
> 注：后续 D28（2026-12-27）已把视图模型/投影拆到 `view/`，并把场景/查询拆到 `scene/`，`canvas/plotter.rs` 与 `monkey/view.rs` 等旧路径已退役；现架构见 `architecture.md`。

# 标签页与压缩视图实施计划（修订版）

## Goal Description

在保持 gmk3 核心不变量（射影全函数、复生量一等公民、`Monkey` 纯几何 IR、单一事实源、单选与手排操作栏）的前提下，落地多标签页与压缩视图体系：

1. **两种视图类型（支持多实例标签页）**：
   - **平面视图（`Projective`）**：现有完整射影平面视图（平移、缩放、右键倾斜、`proj_matrix`）。默认打开 1 个平面视图实例。
   - **压缩视图（`Compact`）**：合并原 `CompactFixed` 与 `CompactRotating` 为统一的球面半球正交投影视图——**左键平移切点 `center`、右键旋转视角（球面 trackball 转动半球法向 `n`；双击右键复位到固定地平线 `n = (0,0,-1)`）、滚轮缩放 `radius`**。
2. **多标签页生命周期与空状态**：
   - 同类型视图可开多个实例（各自独立保存相机、显示开关与名称），全部参与序列化。
   - 标签栏右侧 `+` 按钮点击展开下拉菜单，选择新建「平面视图」或「压缩视图」。
   - 标签右键 / 长按弹出菜单：**克隆标签页**、**重命名**（及关闭）。
   - **允许关闭最后一个标签页**：此时 `active = None`，画布区显示“新建标签页”页面；对象列表、属性栏、操作栏显示「这里没东西」占位（几何数据保留，新建视图后即恢复显示）。
3. **DSL 分区与兼容性**：
   - `.gmk3` 要求至少一个 `[geometry ...]`，多个具名几何图表可共存；`[views]` 用 `geometry=` 指向图表。
   - 导出对话框提供可选开关，决定是否序列化 `[views]`（含当前空/多标签状态）。
4. **绘图器与投影架构分离**：
   - 单活动 `Plotter` + 单份 `CanvasGpuResources`；非活动标签只存纯数据 `ViewData`。
   - 抽出 `ViewProjection` 统一负责正逆投影、解析导数与像素拾取，使 `Compact` 视图下弯曲直线、圆锥曲线、点、标签、拾取、构造与拖动全部 1:1 对齐。
5. **UI 重组**：
   - 主题/语言从画布属性移至顶栏「设置」菜单；画布属性按当前视图类型显示对应信息与设置。
   - 桌面端去掉最右侧「文档」竖条，标签栏置于画布顶部（操作栏下方、左右面板之间）；移动端底栏「文档」改名「页面」，在底部 sheet 中管理标签页（含切换、新建下拉、长按/操作菜单克隆与重命名、关闭）。

---

## Open Questions（待最后确认的 3 个小细节）

1. 合并后即确认共 **2 种视图**（平面视图 `Projective` + 压缩视图 `Compact`），其中平面视图默认即为现有射影视图？
2. DSL 分区头统一输出 `[geometry]` 与 `[views]`，标签页自定义名称以带引号字符串（如 `name="俯视"`）序列化，是否可以？
3. 关闭最后一个标签页进入「这里没东西」空状态时，是否保留内存中的 `Monkey` 几何对象（新建任意视图后继续显示，不丢失已构造几何）？

---

## Proposed Changes

### 1. 文档模型与 DSL 分区（`src/document.rs` & `src/monkey/gmk.rs`）

#### [NEW] `src/document.rs`
- `ViewKind { Projective, Compact }`
- `ViewData`：
  - `kind: ViewKind`
  - `name: Option<String>`（`None` 时按类型+序号展示，重命名后写入 `Some`）
  - `center: [f64; 2]`
  - `scale: f64`（`Projective` 为 `half_height`，`Compact` 为 `radius`）
  - `proj_matrix: [[f64; 3]; 3]`（`Projective` 使用）
  - `normal: [f64; 3]`、`e1: [f64; 3]`（或 `roll: f64`，`Compact` 使用，默认 `[0.0, 0.0, -1.0]` 即固定地平线状态）
  - 独立显示属性：`grid_mode: GridMode`, `show_axes: bool`, `show_tick_labels: bool`, `show_horizon: bool`（平面视图：平面灭线；压缩视图：旧无穷远线，圆盘边界始终高亮）
- `ViewSet { views: Vec<ViewData>, active: Option<usize> }`（支持 0 个视图与 `active = None`）
- `Document { monkey: Monkey, views: ViewSet }`：
  - `Document::from_dsl(text)`：拆分 `[geometry]` 与 `[views]` 段（无段头整份作 `[geometry]` 并生成 1 个默认 `Projective` 视图），保留 `Monkey` 诊断行号对齐；未知视图字段安全忽略。
  - `Document::export_dsl(include_views: bool)`：`false` 仅输出纯几何；`true` 输出 `[geometry]` + `[views]`（含全部标签与 `active`）。

---

### 2. 投影数学与绘图器分离（`src/canvas/`）

#### [NEW] `src/canvas/projection.rs`
- `ViewProjection::Projective(ProjectiveCamera)` 与 `ViewProjection::Compact { center, radius, normal, e1, e2 }`。
- 统一方法：
  - `world_dot_to_ndc(&self, dot: &Dot, aspect: f64) -> Option<[f64; 2]>`
  - `ndc_to_world_hom(&self, ndc: [f64; 2], aspect: f64) -> Option<[f64; 3]>`
  - `ndc_to_world_affine(&self, ndc: [f64; 2], aspect: f64) -> Option<(f64, f64)>`
  - `ndc_to_world_hom_with_deriv(&self, ndc: [f64; 2], aspect: f64, viewport_pt: [f32; 2]) -> Option<([f64; 3], [f64; 3], [f64; 3])>`
  - `Compact` 的 trackball 旋转（rotation-minimizing frame 更新 `(normal, e1, e2)`，无万向节锁定）与复位（`normal = [0, 0, -1]`）。

#### [MODIFY] [plotter.rs](file:///home/duo/data_disk/Project/Rust/gmk3/src/canvas/plotter.rs), [renderer.rs](file:///home/duo/data_disk/Project/Rust/gmk3/src/canvas/renderer.rs), [shaders.wgsl](file:///home/duo/data_disk/Project/Rust/gmk3/src/canvas/shaders.wgsl), [labels.rs](file:///home/duo/data_disk/Project/Rust/gmk3/src/canvas/labels.rs)
- `Plotter` 持有当前活动视图的 `ViewProjection` 与显示属性，提供 `load_view(&ViewData)` / `save_view(&mut ViewData)`，保留缓冲区容量复用。
- 单份 `CanvasGpuResources` 新增 `compact_bg` 与 `compact_curve` 两条管线：
  - `fs_compact_bg`：圆盘底图、逆映射网格（跨 `q_z = 0` 解析导数 + Nyquist 混合）、旧无穷远线 `q_z = 0` 与圆盘新边界环。
  - `fs_compact_curve`：统一绘制 `Compact` 视图下弯曲的直线与圆锥曲线（含选中宽×5 光晕）。
  - `vs_point` / `fs_point` 直接复用。
- `labels.rs` 扩展 `Compact` 视图下的坐标轴刻度与轴名采样。

---

### 3. 解算、拾取与点构造（`src/monkey/solve.rs` & `src/gmk3_app/actions/point.rs`）

- `solve::pick` / `pick_filtered` 与 `solve::collect_labels` 改为经由 `ViewProjection` 运算，确保两种视图下点/线/圆锥曲线拾取、点名标签与像素渲染 1:1 一致。
- `actions::point` 经由 `plotter.ndc_to_world_affine` 与视图对应网格步长解析点击、吸附与点预览。

---

### 4. UI 重组、标签页与空状态（`src/gmk3_app/app/` & `src/i18n.rs`）

- **顶栏**（[top_menu.rs](file:///home/duo/data_disk/Project/Rust/gmk3/src/gmk3_app/components/top_menu.rs)）：增加「设置」菜单，承载 4 套主题与中/英文切换。
- **移动端**（[widgets.rs](file:///home/duo/data_disk/Project/Rust/gmk3/src/gmk3_app/widgets.rs)）：`MobileTab::Docs` → `MobileTab::Pages`（「页面」/「Pages」），更新页面图标；在「页面」sheet 中提供视图列表、切换、新建下拉（平面 / 压缩）、长按/更多菜单（克隆、重命名、关闭）。
- **桌面端**（[app/mod.rs](file:///home/duo/data_disk/Project/Rust/gmk3/src/gmk3_app/app/mod.rs)）：
  - 移除最右侧 `docs_panel`；
  - 在 `CentralPanel` 顶部（操作栏之下、画布之上）绘制标签页切换条：标签切换、× 关闭、右键菜单（克隆标签页 / 重命名）、最右侧 `+` 下拉菜单选择新建「平面视图」或「压缩视图」；
  - 支持内联或弹窗重命名标签页。
- **0 标签空状态**：画布中心显示“新建标签页”页面，按“几何图表 × 视图类型”创建；对象列表、属性栏、操作栏显示「这里没东西」占位文案。
- **属性栏画布属性**：移除主题/语言；顶部标明当前视图类型，分别展示平面视图（矩阵/预设/中心/半高/可逆性）与压缩视图（切点 `center`、半径 `radius`、法向 `n`、复位按钮、显示灭线开关等）。

---

## Verification Plan

- `cargo test`（新增 `document`、多视图序列化兼容与往返、`ViewProjection` 正逆/导数/trackball、`shaders_wgsl_validates`、双视图 `pick`/`labels`、i18n 无汉字与标签页状态机测试）
- `cargo build` & `cargo check --target wasm32-unknown-unknown`
- 手动验证桌面端与竖屏移动端：标签新建下拉、右键/长按克隆与重命名、关闭至空状态、双视图交互（构造/拖动/拾取）及导出导入往返。
