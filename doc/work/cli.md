# Headless CLI 设计（讨论稿）

> 状态：**讨论稿 / 未实施**（2026-12-19）。
> 本文整理 `gmk3` 命令行工具的设计讨论，替代 `plan.md` 中较早的“暂缓方案：Headless CLI”草稿。
> 真正实施前需要确认文末“待确认问题”。

## 1. 目标与边界

目标是给 `gmk3` 增加一个不启动 GUI 的命令行入口，覆盖四类能力：

1. **检查语法/语义错误**：`gmk3 check`；
2. **输出结构化几何解算数据**：`gmk3 solve`；
3. **按要求渲染图片**：`gmk3 render`；
4. **查询几何构造名**：`gmk3 methods`。

典型使用场景：

- AI 生成 `.gmk3` → `check` 校验 → `solve` 查看解算值 → `render` 渲染自检 → 迭代修正；
- CI 对示例 DSL 做语法/语义检查与视觉回归；
- 文档站或批处理脚本按指定几何图表、视图、尺寸、主题导出图片；
- 用户或脚本查询可用构造方法、别名、签名与说明，不需要打开应用翻方法列表。

设计边界：

- CLI 不初始化 winit / eframe / GUI 状态，不依赖 `Gmk3App`；
- CLI 与 GUI 共享同一事实源：`Document::from_dsl`、`Monkey::solve`、方法注册表、`ExportFrame` 与同一套离屏 PNG 后端；
- 不改变交互热路径：不在每帧增加布局/渲染/序列化工作；
- CLI 不实现几何证明、动画时间轴、编辑器交互或脚本控制层；
- 第一阶段只做 PNG 栅格渲染；SVG / TikZ 需要独立 CPU 矢量场景层，放到后续阶段；
- 本轮只讨论设计，不写代码。

## 2. 二进制与模块边界

当前包 lib 名为 `gmk3`，GUI/wasm 可执行文件名为 `gmk3-web`（Trunk 的 `index.html`
使用 `data-bin="gmk3-web"`），而用户期望的命令是 `gmk3`。

建议：

```toml
[[bin]]
name = "gmk3"
path = "src/bin/gmk3.rs"

default-run = "gmk3-web"
```

- 保留 `gmk3-web` 作为桌面 GUI / wasm / Android 入口；`cargo run` 因 `default-run` 仍默认启动 GUI；
- 新增 `src/bin/gmk3.rs`，调用库内桌面级 `cli` 模块；
- wasm / Android 下 CLI bin 使用空入口或测试占位，保证 workspace 三端编译不坏；
- CLI 模块不放进 GUI 必需路径；至少通过 `cfg` 隔离桌面 CLI 代码与依赖。

建议模块拆分：

```text
src/bin/gmk3.rs          CLI 入口（薄壳）
src/cli/mod.rs           子命令分发、全局参数、退出码
src/cli/check.rs         check
src/cli/solve.rs         solve（JSON 数据构建）
src/cli/render.rs        render（参数解析、导出调用、写文件）
src/cli/methods.rs       methods（方法注册表查询）
src/cli/json.rs          轻量 JSON 输出/转义（若不引入 serde）
src/export/png.rs        共享离屏 wgpu + 无头 egui 标签 PNG 后端
src/export/fonts.rs      主界面与 CLI 共用的字体初始化/快照
```

PNG 后端需要从 `src/gmk3_app/export.rs` 下沉到 `src/export/png.rs`，让 CLI 不依赖
`Gmk3App`；GUI 总览预览继续调用同一实现，避免出现两条渲染路径。具体拆分沿用
`export.md` 与 `plan.md` 中关于 `OffscreenRenderer` / `ExportGpu` /
`draw_canvas_labels` 的讨论。

### 2.1 依赖策略（建议）

- 参数解析手写，不引入 `clap`：子命令和选项面很小，手写能控制双语帮助与严格错误信息，也避免增加桌面/移动构建依赖；
- JSON 输出优先手写一个很小的 JSON writer：只需对象、数组、字符串转义、有限浮点、`NaN`/`Infinity` 特殊字符串，避免引入 `serde`/`serde_json` 及 wasm/Android 条件依赖；
- 如果后续 JSON schema 显著变复杂，再评估是否引入 `serde_json`；但目录结构和字段命名从一开始就保持稳定。

## 3. 通用命令约定

### 3.1 命令形态

```text
gmk3 check <file...>
gmk3 solve <file>
gmk3 render <file> -o <output>
gmk3 methods [name]
gmk3 --help
gmk3 <command> --help
gmk3 --version
```

- 输入文件支持 `-` 表示 stdin（`solve` / `check` / `render` 都可用，便于 AI 管道）；
- `check` 支持多个文件，一次报告全部文件诊断；其他命令首版单文件或单输出；
- 所有数据输出 UTF-8；JSON 固定字段顺序、固定换行与缩进规则；
- 不把进度/日志混入 stdout：stdout 只放数据，人读提示/诊断默认走 stderr；
- 文本输出可带终端颜色，但仅在 TTY 且未设置 `NO_COLOR` 时启用；`--json` 绝不带颜色；
- 提供 `--lang zh|en`（文本诊断、方法别名/解释默认 `en` 或按选项指定；JSON 的机器码字段不随语言变化）。

### 3.2 退出码

建议统一为：

| 退出码 | 含义 |
|---|---|
| `0` | 成功 |
| `1` | `.gmk3` 内容错误：语法/语义诊断、几何或视图选择错误、导出预设无效 |
| `2` | 用法错误、未知参数、文件读取/写入失败 |
| `3` | 渲染后端错误：无可用 GPU/软件适配器、设备/纹理限制、PNG 编码失败 |

- 解析/内容错误**不写输出文件**，不产生半成品；
- `render` 先完整渲染并编码成功，再写目标文件；失败时保持已有文件不变。

### 3.3 JSON 输出与诊断

机器读取模式建议：

- `check --json`、`solve`、`methods --json` 在 stdout 输出**恰好一个 JSON 文档**；
- 成功文档的 `schema` 标识版本（如 `gmk3.solve.v1`）；失败时输出 `gmk3.error.v1`（含 `diagnostics`），退出码仍按上表；
- JSON 中不输出本地化文本作为唯一信息：诊断同时包含稳定的英文机器 `code` 与参数 `params`，`message` 可按 `--lang` 本地化；
- 文本模式下，`check` 成功静默，失败向 stderr 输出类似：

```text
a.gmk3:12:1: error: unknown method "foo" [unknown_method]
```

- 诊断保留文件路径、1 基行/列、单条不合并；每条错误单独输出；
- 当前 `Diagnostic` 只有 `line` / `col` / `kind`，CLI 需要为 `DiagKind` 建立稳定的 snake_case `code` 与 `params` 映射，不能依赖 `Debug` 字符串或本地化文案。

## 4. `gmk3 check`

### 4.1 语义

`check` 等价于调用 `Document::from_dsl` 并报告全部解析/语义诊断，包括：

- 版本头/文件头、`[document]` / `[geometry]` / `[views]` 分区结构与重复/顺序错误；
- 方法名是否存在、输出名字个数、参数个数/类型、未知名字/前向引用、重名/保留字；
- 视图 `mode=`、`active` 下标、`image=` / `export_theme=` 等导出预设的合法性。

以下**不算错误**，`check` 不应失败：

- 零对象/退化构造（射影全函数不变量）；
- 虚对象/复对象、无穷远对象；
- 未知的样式属性 token（当前 DSL 规则是静默忽略）。

由于解算本身是全函数，首版 `check` 不执行 `Monkey::solve`；需要看解算值时用 `solve`。

### 4.2 用法与输出

```bash
gmk3 check a.gmk3 b.gmk3
gmk3 check a.gmk3 --json
echo '...' | gmk3 check -
```

文本模式诊断格式：

```text
<path>:<line>:<col>: error: <message> [<code>]
```

诊断 JSON（失败示例）：

```json
{
  "schema": "gmk3.error.v1",
  "diagnostics": [
    {
      "file": "a.gmk3",
      "line": 12,
      "column": 1,
      "severity": "error",
      "code": "unknown_method",
      "message": "unknown method \"foo\"",
      "params": { "name": "foo" }
    }
  ]
}
```

### 4.3 待定

- `check` 是否允许 `--solve` 顺便跑一次解算（首版不建议，避免职责混淆）；
- 是否需要为「未知样式 token」引入警告级别（当前解析器静默忽略，首版保持现状）。

## 5. `gmk3 solve`：结构化几何解算数据

### 5.1 用法

```bash
gmk3 solve a.gmk3
gmk3 solve a.gmk3 --geometry main
gmk3 solve a.gmk3 --pretty
gmk3 solve - -o result.json
```

- 默认：解析完整文档，对**所有 geometry 图表**解算并输出，标注哪个是文档 active geometry；
- `--geometry <name>`：只输出指定几何图表；名字不存在时输出内容错误（退出码 1）；
- `--pretty`：2 空格缩进；默认紧凑单行更利于管道。无论哪种形式 JSON 都是确定性的；
- `-o <file>`：写 JSON 到文件（成功后才写入）；默认 stdout；
- 输入解析失败：stdout 输出 `gmk3.error.v1` 诊断（若 `--json`/该命令的机器模式），退出码 1，不求解、不输出半截数据。

### 5.2 顶层结构

建议 schema：

```json
{
  "schema": "gmk3.solve.v1",
  "generator": {
    "name": "gmk3",
    "version": "0.1.0",
    "dsl_version": "0.0.5"
  },
  "source": { "path": "a.gmk3" },
  "document": {
    "title": "",
    "subtitle": "",
    "content": "",
    "active_geometry": "main"
  },
  "geometries": [
    {
      "name": "main",
      "active": true,
      "objects": [],
      "views": []
    }
  ]
}
```

设计要点：

- `schema` 独立于二进制版本；同 `v1` 只做向后兼容的**新增字段**，破坏性变更升 `v2`；
- 对象按构造顺序输出（多输出组也按 `Stmt` 顺序）；
- 每个 geometry 独立，因为不同 geometry 中对象名可重复；
- `source.path` 为输入路径（stdin 时为 `"<stdin>"`）；路径不参与几何含义；
- 是否始终包含 `views` 摘要见待确认问题；建议包含，便于 `render --view` 前核对目标。

### 5.3 对象条目

每个 `Stmt` 对应一个对象条目（多输出方法会拆成多条 `Stmt`，用 `output_index` 区分）：

```json
{
  "name": "P",
  "kind": "Dot",
  "type_code": "d",
  "method": "d_xy_f_f",
  "output_index": 0,
  "args": [
    { "kind": "lit", "value": 1.0 },
    { "kind": "lit", "value": 2.0 }
  ],
  "dependencies": [],
  "style": {
    "color": "atom",
    "width": 1.0,
    "shape": "solid",
    "visible": true,
    "label_visible": true,
    "draggable": true
  },
  "notes": {
    "above": null,
    "inline": null
  },
  "value": {
    "kind": "Dot",
    "homogeneous": [[1.0, 0.0], [2.0, 0.0], [1.0, 0.0]],
    "real": true,
    "zero": false,
    "finite": true,
    "affine": [1.0, 2.0]
  }
}
```

- `kind` 用可读类型名（`Dot`/`Line`/...），`type_code` 用 DSL 类型码（`d`/`l`/...），两者都给出便于人读和脚本筛选；
- `args` 保留实参来源：
  - `{ "kind": "ref", "name": "A" }`（引用语句或内置常量名）；
  - `{ "kind": "lit", "value": 3.5 }`；
- `dependencies` 为引用的对象名列表（与 `args` 中 ref 一致，按出现顺序）；不给内部 `ObjectId`，避免依赖内部编号；
- `notes` 缺省时写 `null` 字段，保证 schema 字段稳定；
- 是否把 `style` / `notes` 放入默认输出见待确认问题（建议默认包含完整事实源信息，后续可加 `--no-style` 精简）。

### 5.4 解算值编码

所有标量是 `f64` 复数的实虚部。JSON 没有复数与非有限数：

- 复数统一编码为 `[re, im]` 二元数组；
- 有限 `f64` 直接写 JSON number（使用 Rust 最短往返表示，不做四舍五入）；
- `NaN` / `Infinity` / `-Infinity` 用字符串 `"NaN"` / `"Infinity"` / `"-Infinity"` 表示（标准 JSON 不允许裸非有限数）；
- **齐次坐标不做归一化**：内部解算是尺度相关的原始代表元，`value` 输出原始齐次值，保留最大精度与与内核一致的结果；
- 因此下游比较齐次对象必须按射影等价/容差处理，不能逐分量比较；
- `real` / `zero` 分别对应 `GeoObject::is_real()` / `is_zero()`；`finite` 表示所有分量有限；`affine` 仅对实有限非无穷远 `Dot` 提供 `[x, y]`，其他情况为 `null` 或省略（待定，建议显式 `null` 或按类型出现）。

各类型 `value` 的几何字段：

| 类型 | 字段 | 内容 |
|---|---|---|
| `Dot` | `homogeneous` | 3 个复数 `[x:y:z]` |
| `Line` | `coefficients` | 3 个复数 `[a:b:c]`，满足 `a·x+b·y+c·z=0` |
| `Conic` | `matrix` | 3×3 复数对称矩阵（行优先） |
| `Ddot` | `points` | 2 个点的 `homogeneous` 数组（存储顺序，语义无序） |
| `XLine` | `lines` | 2 条线的 `coefficients` 数组 |
| `Qdot` | `ddots` | 2×2 点数组，分组为 `[[p,q],[m,n]]`（保留 `ddot_1` / `ddot_2`） |
| `DXLine` | `xlines` | 2 组各 2 条线的数组 |
| `Tdot` | `points` | 3 个点的 `homogeneous` 数组 |
| `TLine` | `lines` | 3 条线的 `coefficients` 数组 |
| `Tcir` | `conics` | 3 个圆锥曲线的 `matrix` 数组 |

示例（两点一线）：

```json
{
  "schema": "gmk3.solve.v1",
  "generator": { "name": "gmk3", "version": "0.1.0", "dsl_version": "0.0.5" },
  "source": { "path": "a.gmk3" },
  "document": { "title": "", "subtitle": "", "content": "", "active_geometry": "main" },
  "geometries": [
    {
      "name": "main",
      "active": true,
      "objects": [
        {
          "name": "A",
          "kind": "Dot",
          "type_code": "d",
          "method": "d_xy_f_f",
          "output_index": 0,
          "args": [{ "kind": "lit", "value": 0.0 }, { "kind": "lit", "value": 0.0 }],
          "dependencies": [],
          "value": {
            "kind": "Dot",
            "homogeneous": [[0.0, 0.0], [0.0, 0.0], [1.0, 0.0]],
            "real": true,
            "zero": false,
            "finite": true,
            "affine": [0.0, 0.0]
          }
        }
      ],
      "views": [
        { "index": 0, "kind": "projective", "name": null, "active": true, "export": { "canvas": null, "theme": null } }
      ]
    }
  ]
}
```

### 5.5 待定

- 默认输出所有 geometry 还是只输出 active geometry（建议默认全部，`--geometry` 过滤）；
- `style` / `notes` / `views` 是否默认包含；
- 是否额外提供一种人类可读的 `--format text` 简表（首版可以不做，保持 `solve` 专注 JSON）；
- 是否需要 `--normalize` 输出射影归一化代表元（建议后续再加，不与原始值混用同一字段）。

## 6. `gmk3 render`

### 6.1 用法

```bash
gmk3 render a.gmk3 -o a.png
gmk3 render a.gmk3 -o a.png --geometry 甲 --view 0
gmk3 render a.gmk3 -o a.png --size 1600x1200@2 --theme gruvbox-night
gmk3 render a.gmk3 --size 1600x1200@2 --font /path/font.ttf
```

参数：

- `-o, --output <path>`：输出路径；省略时默认与输入同基名、后缀按格式（首版 `.png`）。输入为 stdin 且未给 `-o` 时用法错误；
- `--geometry <name>`：选择几何图表；默认文档 `[document] active=` 指向的 active geometry；
- `--view <index>`：0 基视图下标，与 DSL `[views] active <index>` 一致；省略时用该 geometry 自己的 `views.active`；指定后调用 `export_geometry_view`，否则调用 `export_geometry_active_view`；
- `--size <WxH[@scale]>`：覆写画布，语义与 DSL `image=WxH@scale` 一致；提供即完全忽略视图 DSL 的 `image=` 预设；
- `--theme <id>`：覆写主题（`gruvbox-night` / `gruvbox-day` / `atom-night` / `atom-day`，接受下划线写法）；提供即完全忽略视图 DSL 的 `export_theme=` 预设；
- `--format <png>`：显式格式；省略时按输出扩展名识别，目前只支持 PNG；扩展名与 `--format` 冲突时报用法错误；
- `--font <path>`：可选，可重复，固定标签字体（内嵌 Jost + 系统/CJK 回退之外的显式字体），减少 CI/文档站跨机器差异；
- `-` 作为输入读取 stdin；`-o -` 是否支持二进制 stdout 见待确认问题（建议后续支持，避免与日志混流）。

优先级沿用导出 API：

```text
显式 CLI 覆写 > 视图 DSL 预设 > 默认值 1920×1080@1 + Gruvbox 日间
```

- 错误处理：
  - 解析/语义/geometry 或 view 越界/no active view：内容错误退出码 1，诊断 stderr，不创建输出文件；
  - 尺寸/主题/格式/字体/用法错误：退出码 2，提示 stderr；
  - GPU/设备/纹理上限/PNG 编码失败：退出码 3，提示 stderr，不写半成品；
- 首版一个调用渲染一张图；批量渲染由脚本循环，不急着做多输入/多图配置；
- 同一输入、参数、驱动和字体环境下尽量可复现；PNG 受 GPU 栅格化、抗锯齿和字体环境影响，跨机器视觉回归用容忍度像素比较，不要求严格文件哈希。

### 6.2 共享 Headless PNG 后端

见 `plan.md` 与 `export.md` 已有草案，迁移要点：

- `OffscreenRenderer` / `ExportGpu` 从 `src/gmk3_app/export.rs` 移入 `src/export/png.rs`；
- `draw_canvas_labels` 从 GUI 适配位置抽出共享实现；GUI 保留薄包装；
- CLI 不依赖 `Gmk3App`，只依赖 `Document`、`export`、`canvas`、无头字体/egui 标签渲染；
- 字体初始化：安装内嵌 Jost；桌面端通过系统字体读取回退 CJK；`--font` 提供固定字体路径；
- 提供阻塞同步包装 `render_frame_sync(frame) -> Result<RenderedImage, RenderError>`（内部复用 submit + `device.poll`），不复制 shader/标签逻辑；
- 允许 fallback/software adapter（如 CI 的 Mesa llvmpipe/Vulkan），无可用设备时清晰报错不 panic；
- 检查 `max_texture_dimension_2d` 与 `CanvasSpec` 限制（单边 ≤ 8192、总像素 ≤ 33,554,432、scale ≤ 8）；
- GUI 总览预览继续异步轮询同一后端，交互帧热路径不增加任何工作。

### 6.3 SVG / TikZ（后续阶段）

不能把 `PreparedDrawData` 直接转矢量：网格由 WGSL 着色器生成、曲线/点/压缩视图圆盘依赖 GPU 实例与解析距离场，线宽/抗锯齿/灭线光晕没有简单矢量对应。后续需要独立 `VectorScene`（纯 CPU 的路径/折线/贝塞尔/填充/文字）分别输出 SVG/TikZ，复用 `Monkey::solve`、`ViewProjection`、主题与标签布局，不对 PNG 路径做“假矢量”。建议在 `render --format svg|tikz` 前先完成 `VectorScene` 及其与 PNG 的一致性测试。

## 7. `gmk3 methods`：构造方法查询

### 7.1 数据源

直接查询 `src/monkey/method.rs` 的静态 `METHODS` 注册表（当前 145 个方法名，包含 131 个独立语义与 14 组同义/参数顺序变体），**不**读取网站的 `meta.json` 或硬编码另一张表，保证与解析器/求解器永远一致。

`MethodDef` 现有信息：`name`、`outs`、`ins`（`Ref(GeoKind)` / `Lit`）、`alias_zh/en`、`explain_zh/en`。CLI 直接暴露这些字段；网站 wiki 的数学说明/示例不在二进制注册表里，首版不强行引入。

### 7.2 用法

```bash
gmk3 methods                         # 列出全部注册方法
gmk3 methods --kind d --lang zh      # 按输出类型筛选，中文显示
gmk3 methods --search 交点           # 按方法名/别名/解释模糊搜索
gmk3 methods d_meet_l_l              # 查看一个方法
gmk3 methods d_meet_l_l --json       # 结构化查询
```

行为建议：

- `gmk3 methods` 输出表格/对齐文本：规范名、输出类型码、参数签名、中英文别名；
- `gmk3 methods <name>`：精确按规范名解析；找不到时内容错误退出码 1；
- 输出信息：规范名、输出类型（个数、类型码、类型名）、参数列表（引用类型或实数字面量）、中英文别名、中英文构造解释模板；
- `--kind <code>`：按主输出类型码筛选（`d`/`l`/`c`/`dd`/`qd`/`x`/`dx`/`td`/`tl`/`tc`）；
- `--search <text>`：不区分大小写的子串匹配，覆盖规范名、`alias_zh`、`alias_en`（是否也匹配解释文本见待确认）；
- `--json` 输出 schema：

```json
{
  "schema": "gmk3.methods.v1",
  "methods": [
    {
      "name": "d_meet_l_l",
      "outputs": [{ "code": "d", "kind": "Dot" }],
      "inputs": [
        { "kind": "ref", "type_code": "l", "kind_name": "Line" },
        { "kind": "ref", "type_code": "l", "kind_name": "Line" }
      ],
      "aliases": { "zh": "两线交点", "en": "Intersection of two lines" },
      "explain": {
        "zh": "[out 0] 是 [in 0] 与 [in 1] 的交点",
        "en": "[out 0] is the intersection of [in 0] and [in 1]"
      }
    }
  ]
}
```

- 列表顺序固定（按注册表顺序或按规范名字典序，需确认；建议注册表顺序保持分组），筛选/搜索不改动相对顺序；
- 14 组同义/参数顺序变体当前都在 `METHODS` 中，因此都会被列出；若以后在 `MethodDef` 增加 canonical/variant 元数据，可向后兼容地补充字段；
- 后续可考虑让 `methods --json` 成为网站 wiki 方法数据的校对来源，但首版只做只读查询，不生成文档。

## 8. 实现顺序与验证

建议分阶段：

1. **第一阶段（无 GPU）**：`src/bin/gmk3.rs` + CLI 骨架、参数解析、退出码、文本/JSON 输出、`check`、`solve`、`methods`；补单元/快照测试。
2. **第二阶段（渲染）**：抽取 `src/export/png.rs` 与共享字体/标签渲染，接 `render png`；GUI 总览回归测试；CI 尝试软件渲染。
3. **第三阶段（可选）**：`VectorScene` + `render --format svg|tikz`；批量渲染/管道输出；根据使用反馈补充 `solve`/`methods` 选项。

验证清单：

- `check`：所有 `DiagKind` 都能映射到稳定 `code` + `params`；多文件、stdin、行号列号、诊断顺序与退出码；
- `solve`：实/虚/零/无穷远/复合对象、多输出组、多 geometry、active geometry、非有限数特殊编码、确定性输出；
- `methods`：注册表每个方法都可查询；变体名可查询；`--kind`/`--search`/`--json` 与 schema 快照；
- `render`：PNG 文件头/尺寸/非空像素、尺寸/主题/几何/视图覆写优先级、无输出半成品、无 GPU 报错不 panic、字体与标签渲染；
- 平台：`cargo check` / `test` 桌面、wasm、Android 目标不因新增 bin/模块失败；GUI 启动与交互热路径无新增每帧开销；
- 文档：实现后同步 `architecture.md`、`export.md`、`glossary.md`、`README.md` 与 `site/doc/*`（如涉及用户可见能力）。

## 9. 待确认问题

1. **JSON 依赖**：是否接受第一版手写轻量 JSON writer（不引入 `serde_json`）和手写参数解析（不引入 `clap`）？
2. **`solve` 默认范围与内容**：
   - 默认输出全部 geometry（用 `--geometry` 过滤），还是只输出 active geometry？
   - 是否默认包含 `style` / `notes` / `views` 摘要？
   - 齐次坐标是否保持未归一化原始值，另加 `--normalize` 选项？
3. **JSON 失败协议**：`check --json` / `solve` 失败时是向 stdout 输出 `gmk3.error.v1`（退出码 1），还是诊断始终走 stderr？当前建议前者，方便管道消费。
4. **命令命名**：`gmk3 solve` 是否比 `gmk3 inspect` / `gmk3 dump` 更合适？方法查询用 `gmk3 methods` 还是 `gmk3 method`？
5. **`render` 范围**：
   - 第一版只做 PNG（SVG/TikZ 第三阶段）是否接受？
   - `--view <0-based index>` 是否足够，还是需要按视图名选择？
   - 是否首版支持 `-o -` 输出二进制 stdout？
6. **`methods` 搜索面**：`--search` 是否只匹配名称/别名，还是也匹配构造解释与数学说明？首版是否只暴露 Rust 注册表字段（不含网站 wiki 的示例/公式）？
7. **退出码**：1=内容错误、2=用法/IO、3=渲染后端是否合适？
8. **`--lang` 默认值**：默认英文（CI/脚本稳定）还是跟随系统 locale？JSON 中是否需要同时输出中英文 message？
