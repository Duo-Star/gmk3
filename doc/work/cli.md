# Headless CLI 与共享方法目录

> 状态：**已实现**（2026-12-19）。替代 `plan.md` 中更早的 Headless CLI 草案。
> 设计目标：AI 生成 DSL → `check` 校验 → `solve` 查看解算数据 → `render` 出图自检 → `search` 查询方法；
> 同时让 CLI 与官网方法维基共享同一套方法数据。

## 1. 命令总览

```bash
gmk3-cli check  <file...>                 # 语法/语义检查
gmk3-cli solve  <file>                    # 结构化解算数据（JSON）
gmk3-cli render <file> -o out.png         # 无头 wgpu + 无头 egui 标签 PNG
gmk3-cli search [query]                   # 查询共享方法目录
```

- 桌面专用：`src/bin/gmk3-cli/` 用 `cfg` 排除 Android / wasm；GUI / wasm / Android 入口为 `gmk3-gui`，
  `default-run = "gmk3-gui"` 让 `cargo run` 仍启动 GUI；
- CLI 不初始化 winit / eframe / GUI 状态，不依赖 `Gmk3App` 运行时；
- 所有命令支持 `-` 作为输入表示 stdin；`check` 支持多文件；
- 全局/子命令帮助：`gmk3-cli --help`、`gmk3-cli <command> --help`；`gmk3-cli --version`；
- 参数解析和 JSON 输出均手写，不引入 `clap` / `serde_json` 运行时依赖；
  stdout 写入忽略 BrokenPipe（`gmk3-cli solve ... | head` 不会 panic）。

### 1.1 退出码

| 退出码 | 含义 |
|---|---|
| `0` | 成功 |
| `1` | `.gmk3` 内容错误：解析/语义诊断、几何或视图选择错误、导出预设无效 |
| `2` | 用法错误、未知参数、文件读取/写入/字体读取失败 |
| `3` | 渲染后端错误：无可用 GPU/软件适配器、设备/纹理限制、PNG 编码失败 |

- 内容/用法/渲染错误不写出半成品文件；`render` 先完整渲染并编码成功再写目标路径。

### 1.2 JSON 输出与诊断

- 机器读取模式（`check --json`、`solve`、`search --json`）在 stdout 输出恰好一个 JSON 文档；
- 成功文档带独立 schema 版本（`gmk3.check.v1` / `gmk3.solve.v1` / `gmk3.search.v1`）；
- 失败文档为 `gmk3.error.v1`，含 `diagnostics` 数组，退出码仍按上表（内容错误 1、IO 错误 2）；
- 诊断字段：`file`、`line`、`column`、`severity`、`code`（稳定英文机器码）、`message`（按 `--lang` 本地化纯消息）、`params`；
- `DiagKind → code/params` 映射在 `src/bin/gmk3-cli/diag.rs`；不依赖 `Debug` 字符串或本地化文本解析；
- 文本模式：`check` 成功静默，失败输出 `<file>:<line>:<col>: error: <message> [<code>]` 到 stderr；
- `--lang zh|en` 可选，默认 `en`；JSON 结构字段不随语言变化。

## 2. `gmk3-cli check`

```bash
gmk3-cli check a.gmk3 b.gmk3
gmk3-cli check a.gmk3 --json
echo '...' | gmk3-cli check -
```

- 使用 `Document::from_dsl` 校验分区结构、文件头、方法名、输出名个数、实参类型/引用、视图与导出预设；
- 多文件一次报告全部内容诊断；
- 零对象、退化、虚/实、无穷远对象不是错误（射影全函数不变量）；未知样式 token 仍按 DSL 规则静默忽略；
- `--json` 成功：`{"schema":"gmk3.check.v1","diagnostics":[]}`；
- `--json` 失败：`gmk3.error.v1` + 诊断数组，stdout，退出码 1；IO 错误退出码 2。

## 3. `gmk3-cli solve`

```bash
gmk3-cli solve a.gmk3
gmk3-cli solve a.gmk3 --geometry main
gmk3-cli solve a.gmk3 --pretty
gmk3-cli solve - -o result.json
```

参数：`--geometry <name>` 过滤指定几何图表；`--pretty` 2 空格缩进（默认紧凑单行）；
`-o, --output <file>` 写文件；`--lang zh|en` 用于错误消息；`--json` 接受为兼容 no-op。

- 默认解析完整文档，解算并输出**全部 geometry**，用 `active` 标记文档当前 geometry；
- 解析失败/geometry 不存在：stdout 输出 `gmk3.error.v1`，退出码 1，不写输出文件；
- 顶层结构：

```json
{
  "schema": "gmk3.solve.v1",
  "generator": { "name": "gmk3", "version": "0.1.0", "dsl_version": "0.0.5" },
  "source": { "path": "a.gmk3" },
  "document": { "title": "", "subtitle": "", "content": "", "active_geometry": "main" },
  "geometries": [
    { "name": "main", "active": true, "objects": [], "views": [] }
  ]
}
```

每个对象条目：

```json
{
  "name": "P",
  "kind": "Dot",
  "type_code": "d",
  "method": "d_xy_f_f",
  "output_index": 0,
  "args": [{ "kind": "lit", "value": 1.0 }],
  "dependencies": [],
  "style": {
    "color": "atom", "width": 1.0, "shape": "solid",
    "visible": true, "label_visible": true, "draggable": true
  },
  "notes": { "above": null, "inline": null },
  "value": {
    "kind": "Dot",
    "real": true,
    "zero": false,
    "homogeneous": [[1.0, 0.0], [2.0, 0.0], [1.0, 0.0]],
    "affine": [1.0, 2.0],
    "finite": true
  }
}
```

约定：

- 对象按构造顺序；实参为 `{kind:"ref", name}`、`{kind:"lit", value}` 或 `{kind:"time"}`（`T!`）；`dependencies` 为引用对象名；
  `notes` 只有多输出组组首持有，其他为 null；`style.draggable` 不适用时为 null；
- 复数编码为 `[re, im]`；有限 `f64` 输出 JSON number，`NaN`/`Infinity`/`-Infinity` 输出字符串；
- 齐次坐标输出**原始未归一化值**，下游比较须按射影等价/容差处理；
- 谓词方法输出 `kind: "Bool"`、`type_code: "b"`，`value` 为
  `{"kind":"Bool","real":true,"zero":false,"value":true|false,"finite":true}`；
- 实数（f64）值输出 `kind: "Float"`、`type_code: "f"`，`value` 为
  `{"kind":"Float","real":...,"zero":false,"value":<number>,"finite":true|false}`；
- 值类型字段：
  - `Dot`: `homogeneous` + `affine`（实有限非无穷远点才非 null）；
  - `Line`: `coefficients`；
  - `Conic`: 3×3 `matrix`（行优先）；
  - `Ddot`: `points` 2 点；`XLine`: `lines` 2 线；
  - `Qdot`: `ddots` 2×2 点数组；`DXLine`: `xlines` 2×2 线数组；
  - `Tdot`: `points` 3 点；`TLine`: `lines` 3 线；`Tcir`: `conics` 3 矩阵；
- `views` 摘要含 `index`、`kind`（`projective|compact`）、`name`、`active`、`export`（`canvas{width_px,height_px,scale}` 或 null、`theme` 或 null）。

## 4. `gmk3-cli render`

```bash
gmk3-cli render a.gmk3 -o a.png
gmk3-cli render a.gmk3 -o a.png --geometry 甲 --view 0
gmk3-cli render a.gmk3 -o a.png --size 1600x1200@2 --theme gruvbox-night
gmk3-cli render a.gmk3 -o a.png --line-style normal
gmk3-cli render a.gmk3 --size 1600x1200@2 --font /path/font.ttf
```

参数：

- `-o, --output <path>`：默认输入同基名 `.png`；输入为 `-` 时必须显式 `-o`；
- `--geometry <name>`：默认文档 active geometry；
- `--view <index>`：0 基下标，与 DSL `active <index>` 一致；省略用 geometry 的 `views.active`；
- `--size <WxH[@scale]>`：等价 DSL `image=WxH@scale`，提供即完全覆盖视图预设；
- `--theme <id>`：`gruvbox-night/day`、`atom-night/day`（接受下划线写法），提供即完全覆盖视图预设；
- `--line-style <normal|ink>`：应用级线条风格，默认 `normal`（不写入 DSL；`ink` 同时使用 IM Fell 标签字体）；
- `--format png`：首版仅 PNG；输出扩展名需为 `.png`（与 `--format` 冲突报用法错误）；
- `--font <path>`：可重复，显式字体加入 Proportional 最高优先级，减少跨机器字体差异；
- 优先级沿用导出 API：`显式 CLI 覆写 > 视图 DSL 预设 > 默认 1920×1080@1 + Gruvbox 日间`。

渲染流程：

1. `Document::from_dsl` → 选择 geometry/view → `export_geometry_view` / `export_geometry_active_view` 得到纯 `ExportFrame`；
2. `request_headless_device()` 创建无头 wgpu 设备（默认适配器失败自动尝试 fallback/软件适配器）；
3. 无头 egui 标签字体：`SystemFontProvider` 系统/CJK 按需发现 + 内嵌 Jost/IM Fell（按 `--line-style`）+ `--font` 显式字体；
   预热一次标签布局以发现 CJK 字形，再 `snapshot_font_definitions` 交给离屏标签上下文；
4. `ExportGpu` 走与 GUI 总览相同的离屏路径：wgpu 画布 shader + 无头 egui 标签 →
   纹理读回 → `RenderedImage::encode_png()`；
5. 完整 PNG 字节生成后才写目标文件。

共享后端位置：`src/export/png.rs`（`ExportGpu` / `OffscreenRenderer` / `snapshot_font_definitions` /
`request_headless_device`）、`src/export/labels.rs`（`draw_canvas_labels`）与
`src/canvas/fonts.rs`（内嵌 Jost + IM Fell 安装与线型字体切换）；`export`/CLI 不依赖 `gmk3_app`，GUI 总览预览与
CLI 共享同一 `scene::build_into → canvas::prepare` 路径。

### 4.1 尚未实现

- SVG / TikZ 需要独立 CPU 矢量场景层 `VectorScene`（网格/圆锥曲线/压缩视图圆盘等当前由 WGSL 解析绘制，
  不能把 `PreparedDrawData` 假装转成矢量），留待后续阶段；
- 批量一次渲染多图、`-o -` 二进制 stdout、`render --json` 摘要尚未加入。

## 5. `gmk3-cli search` 与共享方法目录

### 5.1 单一数据架构

```text
A. Rust 可执行事实源：src/monkey/method.rs 的 METHODS
   name / outs / ins / 双语别名 / 解释 / eval
        │
        │  tools/method_export.rs（dev-tools feature，syn AST 解析）
        │  输出机械元数据 + eval/core 源码片段
        ▼
B. 编辑内容事实源：data/methods/<canonical>.json
   title / summary / math / demo / notes / related / variants / view
        │
        │  tools/gen_method_catalog.py 合并 + 校验
        ▼
   data/methods.catalog.json（提交入库，schema gmk3.methods.catalog.v1）
        ├──▶ site/scripts/gen_method_wiki.py + build_wiki.py → 官网方法页 + search-index.json
        └──▶ src/bin/gmk3-cli/generated_method_catalog.rs（生成后提交）
                 └─ 编译进 gmk3-cli CLI：离线搜索，零运行时文件依赖
```

- 当前 233 个规范方法文件（135 构造 + 24 实数（f64） + 74 谓词/布尔运算）、14 个变体（共 247 个注册名）；
- 中立文件不写签名/路径/行号/源码；变体关系写在规范文件的 `variants`；
- `site/scripts/wiki_methods/`（旧 Python 数据）与 `meta.json` 快照已删除，不再维护第二份；
- `tools/gen_method_catalog.py --check` 在 CI 中校验生成产物是否过期。

### 5.2 机械 Rust 源码片段捕获

`tools/method_export.rs`（Cargo feature `dev-tools`，依赖 `syn`/`proc-macro2`/`quote` 只在生成时启用，
不进入默认/发布/wasm/Android 构建）：

- 通过 `syn` 解析 `src/monkey/method.rs`，对每个 `MethodDef` 捕获 `eval` 闭包源码及行号；
- 用 `syn` 扫描 `src/pakoo_forest/geo/**/*.rs`，排除 `*_test.rs` 与 `#[cfg(test)]`，为公开函数/方法建立
  签名、行号、源码、参数/返回类型索引（含 `symmetry::*` 模块自由函数）；
- 对 eval 做轻量类型传播（`dot/line/conic/...` helper、`let` 局部变量、关联调用、方法链、
  `Option/Result` unwrap 等）解析直接几何调用；
- 从直接调用按 BFS 展开最多深度 2、最多 8 个核心片段；只跟随 `src/pakoo_forest/geo` 公开函数，
  `calc`/标准库/私有 helper 停止；
- 跳过纯构造/访问器/归一化等噪声片段（`new`、`from_vec3c(s)`、`from_matrix`、`normalize`、
  `p/q/x/y/z`、`a..f`、`lm/ln/xlm/xln`、`dots/lines/circles`、`ddot_1/2`、`c1/2/3` 等）；
- 如果注册表中的方法缺 eval 或 eval 有未注册方法，导出工具直接失败；不确定的类型推断不猜测调用。

产物中每个方法带：

```json
"rust": {
  "eval": { "path": "src/monkey/method.rs", "line": 245, "source": "|args| ..." },
  "cores": [
    { "path": "src/pakoo_forest/geo/line/line.rs", "line": 165,
      "item": "Line::meet", "signature": "pub fn meet(&self, other: Line) -> Dot",
      "source": "pub fn meet(...) { ... }" }
  ]
}
```

### 5.3 生成器校验（`tools/gen_method_catalog.py`）

- 调用 `cargo run --quiet --features dev-tools --bin gmk3-method-export` 获取注册表和源码片段；
- 校验：文件名 == `name`、必填字段非空、每规范方法有文档、每变体存在且唯一、覆盖集合等于
  Rust 注册表（233 canonical + 14 variants）、`related` 存在（方法或 wiki 概念 slug）、
  `demo` 至少一行调用自身方法；
- 生成派生字段：`category/order/tags/signature/example_dsl/page_aliases/search_text/wiki_url`；
- 输出：
  - `data/methods.catalog.json`（人类可读、中文不转义、2 空格缩进）；
  - `src/bin/gmk3-cli/generated_method_catalog.rs`（CLI 静态数组；只编进 `gmk3-cli` bin）；
- `--check` 模式不写文件，只比较，过期退出 1；CI 与 `site` 构建依赖此约束。

### 5.4 `gmk3-cli search`

```bash
gmk3-cli search 交点
gmk3-cli search d_meet_l_l
gmk3-cli search d_meet_l_l --json --full
gmk3-cli search l_par_l_d --json       # 命中变体，返回规范方法并附 matched_variant
gmk3-cli search --kind l --limit 20
gmk3-cli search                        # 列出全部规范方法
```

参数：`--kind <type_code>` 按输出类型码过滤；`--limit <n>`（必须 >0；有查询默认 20，无查询默认全部）；
`--full` 返回完整内容；`--json` 输出 `gmk3.search.v1`；`--lang zh|en` 影响文本显示。

匹配字段：规范名、变体名、变体别名/签名、中英文别名、标题、标签、摘要、`search_text`
（含数学说明纯文本、注意事项、示例 DSL、解释、相关词），大小写不敏感、按空白分词、所有词都须命中；
排序确定性：精确规范名 2000 / 精确变体 1500+，标题/别名精确加分，其余字段加权，平手按 `name` 升序。
不把 Rust 源码加入搜索文本。

`gmk3.search.v1` 默认条目：

```json
{
  "name": "d_meet_l_l",
  "title": "两线交点",
  "category": "构造方法 · 点",
  "summary": "...",
  "signature": "out : d_meet_l_l l l2",
  "outputs": [{ "code": "d", "kind": "Dot" }],
  "inputs": [
    { "kind": "ref", "type_code": "l", "kind_name": "Line" },
    { "kind": "ref", "type_code": "l", "kind_name": "Line" }
  ],
  "aliases": { "zh": "两线交点", "en": "Intersection of two lines" },
  "variants": [],
  "related": ["l_join_d_d", "d_inf_l"],
  "tags": ["构造方法", "点", "两线交点"],
  "wiki_url": "https://geomky.cloud/wiki/d_meet_l_l/"
}
```

顶层还有 `schema`、`query`、`total`（截断前总数）、`items`（按 limit 截断），可选 `kind`。
`--full` 额外字段：`explain{zh,en}`、`math`（HTML+LaTeX 原文）、`example_dsl`、
`notes[]`、`rust{eval{path,line,source},cores[{path,line,item,signature,source}]}`；命中变体加 `matched_variant`。
文本模式：每条输出规范名 · 标题 · 当前语言别名、摘要、签名；`--full` 加解释、分类、等价写法、注意、示例 DSL、文档 URL。

## 6. 文件与测试地图

| 文件 | 职责 |
|---|---|
| `src/bin/gmk3-cli/main.rs` | CLI 入口与参数解析 |
| `src/bin/gmk3-cli/{check,solve,render,search}.rs` | 四个子命令 |
| `src/bin/gmk3-cli/{json,diag,util}.rs` | 手写 JSON writer、诊断映射/错误协议、IO/退出工具 |
| `src/bin/gmk3-cli/generated_method_catalog.rs` | 生成的编译期方法目录（勿手改） |
| `src/export/png.rs` / `labels.rs` | 共享无头 PNG 后端 / 画布标签绘制 |
| `src/export/mod.rs` | `ExportFrame` / 导出 API / PNG 编码 |
| `data/methods/*.json` | 233 个方法编辑内容源（135 构造 + 24 实数（f64） + 74 谓词/布尔运算） |
| `data/methods.catalog.json` | 统一方法目录（生成产物） |
| `tools/method_export.rs` | Rust 注册表 + AST 源码片段导出工具（`dev-tools`） |
| `tools/gen_method_catalog.py` | 合并/校验/生成器（支持 `--check`） |
| `site/scripts/gen_method_wiki.py` | 从 catalog 渲染 233 个方法条目 + 总览 |
| `site/scripts/validate_wiki_dsl.py` | 用 catalog 元数据静态校验嵌入 DSL |
| `site/scripts/build_wiki.py` | 生成官网 wiki 页面、搜索页与 `search-index.json` |
| `tests/cli.rs` | CLI 端到端测试（check/solve/search/render） |

验证：

- `cargo check --offline --bin gmk3-cli` / `cargo test --bin gmk3-cli` / `cargo test --test cli`；
- `cargo test --lib export::png` 覆盖共享离屏渲染（无适配器跳过）；
- `python3 tools/gen_method_catalog.py --check`；
- `cd site && python3 scripts/gen_method_wiki.py && python3 scripts/validate_wiki_dsl.py && python3 scripts/build_wiki.py`；
- CI `.github/workflows/ci.yml` 增加“Verify shared method catalog and site wiki”步骤并 `git diff --exit-code`；
- 交互热路径不变：GUI 总览继续调用同一 `ExportGpu`，画布未改。

## 6.1 方法 / Rust 几何代码变更工作流（重要）

以下流程适用于手动修改 `src/monkey/method.rs`、`src/pakoo_forest/geo/**` 或
`data/methods/*.json` 之后。**不要手改生成产物**（`data/methods.catalog.json`、
`src/bin/gmk3-cli/generated_method_catalog.rs`、`site/wiki-src/entries/` 下的方法页、`site/wiki/`）。

### 只改了方法实现、别名、解释或几何内核源码（方法名/签名不变）

1. 直接改 `src/monkey/method.rs` / `src/pakoo_forest/geo/**`（`eval` 闭包与核心函数源码自动提取；
   行号、函数体、签名变更无需手改文档中的源码片段）；
2. 如别名/解释/签名变化影响示例或说明，更新 `data/methods/<name>.json`（标题/摘要/数学/示例/注意/相关）；
3. 仓库根运行：

```bash
python3 tools/gen_method_catalog.py          # 更新共享目录 + CLI 编译期数据
cd site
python3 scripts/gen_method_wiki.py           # 重新渲染方法页与总览
python3 scripts/validate_wiki_dsl.py         # 用真实方法签名校验全部嵌入 DSL
python3 scripts/build_wiki.py                # 更新 site/wiki/ 与 search-index.json
```

注意：`validate_wiki_dsl.py` 会检查签名/参数类型，如果改了签名导致旧示例不合法会失败，按提示修 `data/methods/<name>.json` 的 `demo`/`math`/`notes`。

### 新增方法

1. 在 `src/monkey/method.rs` 增加 `MethodDef`（name/outs/ins/alias/explain/eval）；若需要操作栏还应补
   `src/gmk3_app/actions/layout.rs`（否则 `every_method_is_reachable` 测试失败）；
2. 新建 `data/methods/<name>.json`（文件名必须等于规范方法名；必填 `name/title/summary/math/demo`；
   可选 `notes/related/variants/view`；`demo` 至少一行调用自己，`related` 只能引用存在的方法或 wiki 概念）；
3. 若它是等价/参数顺序变体：在 `method.rs` 注册该变体名，并把变体名写入对应规范方法 JSON 的 `variants` 数组；不要为变体单独建 JSON 文件；
4. 运行 `python3 tools/gen_method_catalog.py`；生成器会校验覆盖率并报缺失/多余；
5. 重新生成站点三步（`gen_method_wiki.py` / `validate_wiki_dsl.py` / `build_wiki.py`）；
6. 如方法总数等公开事实变化，同步 `README.md`、`doc/work/*`、`site/doc/*`、`site/llms.txt` 等相关口径。

### 删除方法

1. 从 `src/monkey/method.rs` 删除对应 `MethodDef`（若是规范方法且有变体，变体也须删除或改挂）；
2. 删除 `data/methods/<name>.json`（若是规范方法）；若只是删除变体，从规范 JSON 的 `variants` 中移除；
3. 运行 `python3 tools/gen_method_catalog.py`（会报 `extra` 若旧 JSON 未删）；
4. 重新运行站点三步；`gen_method_wiki.py` 会自动删除 `wiki-src/entries/` 中已不再属于当前目录的旧生成方法页（概念页保留），`build_wiki.py` 重建首页/搜索索引/链接；
5. 检查 `site/doc/*` 等处的计数/索引；若涉及示例或站点页面链接同步修正。

### 重命名方法

视为“新增 + 删除”：
- 更新 `method.rs` 的 `name` 与需要它的 `layout.rs`/`eval`；
- `data/methods/<old>.json` 改名为 `<new>.json` 并把其中 `name` 改为新名；
- 其他 JSON 的 `related`/`variants` 中的旧名也一并替换；
- 重新生成 catalog 与站点；旧生成 wiki 条目会被自动清理。

### 每次提交 / 构建前的检查清单

```bash
# 1) 方法目录与生成产物一致
python3 tools/gen_method_catalog.py --check

# 2) CLI / 共享目录 / 渲染测试
cargo check --locked
cargo test --locked --bin gmk3-cli
cargo test --locked --test cli
cargo test --locked --lib export::png   # 无 GPU 会跳过

# 3) 站点方法页与嵌入 DSL 校验/重建
cd site
python3 scripts/gen_method_wiki.py
python3 scripts/validate_wiki_dsl.py
python3 scripts/build_wiki.py
cd ..

# 4) 空白/冲突检查
git diff --check
```

涉及全局改动时再按 `doc/work/workflow.md` 的提交前清单跑 `cargo test`、`cargo build` /
`cargo check --target wasm32-unknown-unknown`、Android 检查。CI 的
`Verify shared method catalog and site wiki` 步骤会自动做 `gen_method_catalog.py --check`
+ 站点重建 + `git diff --exit-code`，所以忘记重新生成会在 CI 直接失败。

## 7. 后续可选项

- 矢量渲染：`VectorScene` + `render --format svg|tikz`；
- 批量渲染、`-o -` 二进制 stdout、`render --json` 摘要；
- `solve --normalize` 输出归一化代表元；
- `search --rust` 让实现源码参与搜索；
- 如果未来方法目录大幅复杂化，再评估把 Python 生成步骤迁移或引入序列化依赖。
