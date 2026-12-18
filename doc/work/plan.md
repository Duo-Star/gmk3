# 暂缓方案：自由对象与动画

> 状态：**未实施**。本文保存 2026-12-08 讨论出的设计草案，避免遗忘。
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

## 2. 动画体系

推荐方案：**实数值 SSA 对象 + 全局时间 `t`**，不采用 Lua 平行控制层。

示例：

```gmk3
x: f_sin_f t
d1: d_xy_f_f x t
```

### 2.1 IR 扩展

```rust
enum GeoKind {
    // ...现有 7 种...
    Real,
}

enum GeoObject {
    // ...
    Real(f64),
}

enum Arg {
    Id(ObjectId),
    Lit(f64),
    Time, // 源码里的 t
}
```

`ParamKind::Lit` 的语义从「必须写数字」扩展为：

```text
数字 | t | Real 对象引用
```

求值时 Real 对象退化为 `f64`，几何方法不需要知道是否动画。

### 2.2 时间

- `Monkey` 增加 `solve_at(time: f64)`；
- App 每帧传入 `self.time_sec`；
- 暂停时 `time_sec` 冻结，动画自然冻结；
- `t` 是保留字，不能作为对象名。

### 2.3 方法

初期建议只加少量：

- `f_sin_f`
- `f_cos_f`
- `f_add_f_f`
- `f_sub_f_f`
- `f_mul_f_f`
- `f_neg_f`

Real 对象可以进入对象列表，但不绘制、不参与画布拾取。

### 2.4 为什么不用 Lua

- 跨平台依赖与构建成本；
- wasm / Android 运行时与沙箱问题；
- 脚本状态与 `.gmk3` 几何 IR 分离，导出/回放/撤销复杂；
- 每帧覆写参数会使 IR 与解算缓存反复失效；
- 调试与错误语义会变成两套。

如果以后确实需要复杂逻辑，可以在 Real SSA 之上再引入脚本层，但不作为动画的第一层。

## 3. 待确认

1. 自由直线参数用 `θ,d`，还是直接三系数？
2. 自由直线旋转支点用「光标最近点」是否可以？
3. `Shift+D+滚轮` 与现有快捷键冲突，是否改为 `Shift+滚轮`？
4. 触屏双指点线是否只在「自由直线已选中」时生效？
5. 自由圆锥曲线是否只做拖动一点变形，暂不做整体平移？
6. 动画是否确定走 Real SSA + `t`，放弃 Lua 平行层？

---

# 暂缓方案：Headless CLI（`gmk3 check` / `gmk3 render`）

> 状态：**未实施**，暂缓。2026-12-18 讨论整理；真正实施前重新确认文末问题。
> 背景：当前 `main.rs` 只启动 GUI；已有图片导出基础（`ExportFrame` 两个入口、
> 离屏 wgpu + 无头 egui 标签 PNG 后端、总览预览），但还没有命令行入口。
> 目标：AI 生成 DSL → headless 渲染自检 → 迭代修正；CI 视觉回归；文档站批量出图。

## 1. CLI 二进制与入口

当前 Cargo 包 lib 名 `gmk3`，GUI/wasm bin 名为 `gmk3-web`（Trunk `index.html`
`data-bin="gmk3-web"`），用户期望的命令为 `gmk3`。

建议：

- 保留 `gmk3-web` 作为 GUI / wasm / Android 入口；
- 新增桌面 CLI bin：

```toml
[[bin]]
name = "gmk3"
path = "src/bin/gmk3.rs"

default-run = "gmk3-web"
```

- `src/bin/gmk3.rs` 仅桌面平台有实际逻辑，wasm/Android 下空入口保证编译；
- CLI 调用库内 `cli` 模块，不初始化 winit / eframe / GUI 状态；
- 保留 `cargo run` 默认启动 GUI，命令行用
  `cargo run --bin gmk3 -- render a.gmk3 -o a.png`；
- 需实测 Cargo/Trunk 在同时存在 `gmk3` bin 与 `gmk3` lib 时是否产出冲突；
  若冲突再调整目标命名，但对外命令名保持 `gmk3`。

## 2. 命令设计

### 2.1 `gmk3 check <file...>`

- 使用 `Document::from_dsl` 解析；可一次检查多个文件，便于 CI；
- 输出稳定英文文本诊断（直接渲染结构化 `Diagnostic`），例如：

```text
a.gmk3:12:1: error: invalid view mode: "foo"
```

- 支持可选 `--lang zh|en`，默认英文；后续可加 `--json`（诊断已结构化）；
- 退出码：成功 0；解析/内容错误 1；文件读取/用法错误 2；
- 成功安静退出，失败输出到 stderr，不写输出文件。

### 2.2 `gmk3 render <input> -o <output>`

目标用法：

```bash
gmk3 render a.gmk3 -o a.png
gmk3 render a.gmk3 -o a.png --geometry 甲 --view 0
gmk3 render a.gmk3 -o a.png --size 1600x1200@2 --theme gruvbox-night
```

参数：

- `--geometry <name>`：默认文档 `[document] active=` 指向的几何图表；
- `--view <index>`：默认该几何图表自己的 `views.active`；0 基下标，与 DSL
  `active <下标>` 一致；指定后调用 `export_geometry_view`，否则调用
  `export_geometry_active_view`；
- `--size WxH[@scale]`：对应 `ExportOverrides.canvas`，提供即完全忽略视图
  DSL 的 `image=` 预设；
- `--theme <id>`：对应 `ExportOverrides.theme`，提供即完全忽略视图 DSL 的
  `export_theme=` 预设；
- 优先级沿用导出 API：显式 CLI 覆写 > 视图 DSL 预设 > 默认
  `1920×1080@1` + Gruvbox 日间；
- `-o` 可省略时默认输入文件后缀改 `.png`；格式先按扩展名识别
  `.png`，后续 `.svg` / `.tikz`；可加 `--format` 显式指定；
- 解析/导出/GPU 错误输出 stderr 并返回非零退出码，不写半成品；
- 参数解析手写（不引入 clap），负责 `--help` / 子命令帮助 / 严格错误提示。

## 3. 共享 Headless PNG 后端

当前 PNG 离屏渲染在 `src/gmk3_app/export.rs`，部分逻辑挂在 App 运行时上，
CLI 不应依赖 `Gmk3App`。建议抽到独立模块：

```text
src/export/png.rs        离屏 wgpu + 无头 egui 标签 + 读回 + 同步/异步接口
src/export/fonts.rs      主界面与 CLI 共用的字体初始化/快照
```

- `OffscreenRenderer` / `ExportGpu` 移出 `gmk3_app`；GUI 总览继续调用同一实现；
- `draw_canvas_labels` 从 `gmk3_app/widgets.rs` 移到共享 egui 标签适配位置，
  GUI 保留薄包装，避免两条文字渲染路径；
- CLI 的 headless 字体初始化：
  - 安装内嵌 Jost；
  - 桌面端通过 `egui_system_font_provider` 加载系统/CJK 字体回退；
  - 可提供 `--font <path>` 固定字体，减少 CI/文档站跨机器差异；
- 提供阻塞同步包装 `render_frame_sync(frame) -> Result<RenderedImage, RenderError>`，
  内部复用 submit + `device.poll`，不复制 shader/标签逻辑；
- 创建 headless wgpu 设备时允许 fallback/software adapter（如 CI 的 Mesa
  llvmpipe/Vulkan）；无可用设备时清晰报错不 panic；
- GUI 总览继续走异步轮询路径，交互帧热路径不增加工作。

## 4. AI / CI 注意事项

- 诊断：文件路径 + 行号 + 列号、原始错误 token、不把多条错误并成一条；
- 视觉回归：PNG 是 GPU 栅格化结果，不同驱动/字体环境会有像素差异；
  同机输出尽量可复现；CI 固定软件渲染/字体环境，并用容忍度像素比较而非
  仅严格文件哈希；SVG 后更适合 diff 型回归（字体仍取决于查看端）；
- 性能：每次 CLI 启设备有固定开销，可接受；批量出图以后再考虑一次多输入或
  脚本批量导出，第一版不做；
- 不在首版实现 GUI 单帧 vs CLI 的不同渲染路径：都必须走同一 `ExportFrame` 与
  同一 PNG 后端，保证图面一致。

## 5. SVG / TikZ 单独作为第二阶段

不能把 `PreparedDrawData` 直接转 SVG/TikZ：

- 网格是 WGSL 解析着色器生成的无限射影网格；
- 圆锥曲线是 GPU 实例 + 解析距离场；
- 压缩视图圆盘边界/旧无穷远线也由着色器绘制；
- 线宽、抗锯齿、灭线光晕没有简单矢量对应。

需要新做纯 CPU 矢量场景层：

```text
Document + Monkey::solve + ViewProjection + Theme + Labels
        ↓
VectorScene {
    paths / polylines / beziers,
    points,
    fills,
    text labels,
    background,
}
        ├── SvgWriter
        └── TikzWriter
```

复用：`CanvasLabel` / `canvas/labels.rs` 刻度与标签、`Monkey::solve` 的
`GeoObject`、`ViewProjection` 平面/压缩映射、`CanvasColors`/`ThemeId`、
导出尺寸与 view 选择逻辑。

需新写：射影网格有限可见区域线段、直线裁剪、圆锥曲线采样/参数化、压缩视图
曲线与圆盘边界、点形状、中性导出态、文字 SVG/TikZ 输出。

建议节奏：

1. **第一轮**：`check` + `render png` + 共享 headless PNG 后端与 CLI bin；
2. **第二轮**：`VectorScene` + `svg` + `tikz`，接入同一套参数与主题/尺寸覆写。

不要为赶第一轮做“看起来能导出但和图面不一致”的矢量后端。

## 6. 实施前待确认

1. 二进制命名：新增桌面 `gmk3` CLI bin，保留 `gmk3-web` GUI/wasm bin，是否同意？
2. 第一轮范围：`check` + `render png`，SVG/TikZ 放第二轮，是否可以？
3. 视图选择用 `--view <0-based index>`、几何用 `--geometry <name>`，是否可以？
4. 默认与覆写优先级沿用导出 API（DSL 预设优先，CLI `--size`/`--theme` 覆写优先，
   缺省 `1920×1080@1` + Gruvbox 日间），是否可以？
5. 是否第一版就提供 `--json` 诊断，还是先文本格式？
