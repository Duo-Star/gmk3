# 开发工作流

## 1. 环境

- Rust stable（edition 2024）；
- 网页：`trunk`；
- Android：Android SDK + NDK（本机示例 `~/Android/Sdk/ndk/30.0.16248370`）、
  Gradle Wrapper 已随 `android/`；
- 本机图形：Linux 桌面 / X11 或 Wayland；wgpu 需要可用的 Vulkan/GL。

## 2. 常用命令

| 目的 | 命令 |
|---|---|
| 桌面调试 | `cargo run` |
| 桌面发布 | `cargo build --release` |
| 全部测试 | `cargo test` |
| 警告检查 | `cargo build 2>&1 \| grep -c warning:` |
| 网页调试 | `trunk serve --open` |
| 网页发布 | `trunk build --release`（产物在 `dist/`） |
| Android 一键 | `android/dev.sh` |
| Android 只构建 | `android/dev.sh build` |
| Android 发布版 | `android/dev.sh coooool` |
| 官网/维基本地预览 | `cd site && npx serve .` |
| 方法目录生成/校验 | `python3 tools/gen_method_catalog.py`；`python3 tools/gen_method_catalog.py --check` |
| 桌面 CLI | `cargo run --bin gmk3-cli -- --help`（`check` / `solve` / `render` / `search`） |
| 开发生成/校验/构建维基 | `cd site && python3 scripts/gen_method_wiki.py && python3 scripts/validate_wiki_dsl.py && python3 scripts/build_wiki.py && python3 scripts/gen_sitemap.py` |
| 校验 sitemap/llms/robots | `cd site && python3 scripts/gen_sitemap.py --check` |
| 生成品牌图标 | `cd assets/branding && npm ci && npm run icons` |
| 校验品牌图标 | `cd assets/branding && npm run icons:check` |

wasm 检查（不启动浏览器）：

```bash
cargo check --target wasm32-unknown-unknown
```

Android 检查（不走 Gradle，只编 Rust）：

```bash
NDK=~/Android/Sdk/ndk/30.0.16248370
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang \
  cargo build --target aarch64-linux-android
```

> `android/README.md` 是 Android 壳工程的权威说明（签名、ABI、logcat、崩溃符号化）。

## 3. 示例（examples/）

- 目录：`examples/*.gmk3`；
- **自动内嵌**：`build.rs` 编译期扫描目录，按文件名排序生成
  `EXAMPLES: &[(&str, &str)]`，内容用 `include_str!` 编进二进制；
  运行时零文件 IO。
- 新增示例：直接把 `.gmk3` 放进 `examples/`，重新编译即可出现在
  「文件 → 加载示例」弹窗里。
- 网页端可通过地址栏参数直接打开示例：`https://.../?ex=calculate.gmk3`；
  参数值为完整示例文件名（内置示例表按 `EXAMPLES` 查找），未知文件名忽略并打开空文档。
  成功后与从菜单打开示例一样，默认直接进入总览（竖屏进入「页面 → 总览」sheet）。
- `cargo:rerun-if-changed=examples` 会让新增/删除/修改触发重建。
- **所有示例必须能解析**：`bundled_examples_parse` 会遍历全部。
- 当前示例命名（snake_case）：

| 文件 | 主题 |
|---|---|
| `about_ellipse.gmk3` | 探索椭圆（切线反射与辅助圆） |
| `about_hyperbola.gmk3` | 探索双曲线（4 个图表） |
| `about_parabola.gmk3` | 探索抛物线 |
| `animation.gmk3` | 动画（全局时间符号 T! 驱动） |
| `boring.gmk3` | 无聊：大规模构图压力示例 |
| `brianchon.gmk3` | 布利安桑定理（帕斯卡对偶） |
| `calculate.gmk3` | 投掷代数计算器 |
| `conic_birthday.gmk3` | 圆锥曲线构造相关 |
| `conic_ruler.gmk3` | 圆锥曲线尺（帕斯卡） |
| `construction.gmk3` | 圆锥曲线作图问题 |
| `desargues_theorem.gmk3` | 笛沙格定理 |
| `duo_tangent_bisector_theorem.gmk3` | 朵·相切平分定理 |
| `grocery.gmk3` | 杂货铺 |
| `newton.gmk3` | 牛顿三大几何定理 |
| `nine_point_conic.gmk3` | 九点圆锥曲线定理 |
| `pakoo.gmk3` | 果谷定理（椭圆 / 双曲线 / 抛物线） |
| `pascal_theorem.gmk3` | 帕斯卡定理 |
| `polarity.gmk3` | 极化与极倒曲线（包络椭圆 / 抛物线 / 双曲线） |
| `pole_polar.gmk3` | 极点极线：四个经典性质（7 个图表） |
| `radical_axis.gmk3` | 根轴演示 |
| `simson_theorem.gmk3` | 西姆松定理 |
| `triangle.gmk3` | 三角形（费尔巴哈定理等 5 图） |

- 测试固定样例已迁到 `tests/fixtures/sample.gmk3`，由多处测试 `include_str!` 引用；`examples/` 目录是用户示例数据，不要为测试改动它。
- 启动示例在 `src/main.rs`：`conic_directrix.gmk3`。
- Android 启动示例在 `src/android.rs`：`pakoo.gmk3`。
- 示例选择弹窗会显示文件名 + 文件内第一条非版本头 `//` 注释作为简介。
- 网站示例预览图：`cargo build --bin gmk3-cli` 后运行 `python3 site/scripts/gen_example_images.py`，
  使用 CLI `solve` + `render` 为每个示例的全部 geometry 生成一个 active view 的
  Gruvbox Day / Night 两张图：`site/assets/examples/<slug>/geometry-<index>-{day,night}.webp`
  （960×540，Pillow WebP 优化）并写 v2 `manifest.json`；每个示例的文档 active geometry 作为主代表，
  `/examples/` 与首页橱窗用 `<picture>` 反向切换主题（日间站用 night 图、夜间站用 day 图）。
  需要 Pillow；输出目录由脚本维护，旧示例目录会自动清理。

## 3.0 品牌图标

- 母版与生成器在 `assets/branding/`，单一来源为 `geomky-icon-primary.svg`；
  详细结构、各平台产物（桌面/Web/Android/官网/Linux）、`og-image.png`、CI 校验与
  已知边界见 [branding.md](branding.md)。
- 修改母版或 `build-platform-icons.mjs` 后必须运行 `npm run icons`，并将生成的
  `assets/icons/*`、`assets/web/*`、Android 图标 PNG、`site/favicon.ico`、
  `site/assets/branding/*` 一起提交；不要手改生成产物。
- CI 的 `cargo-check` job 会先运行 Node 22 + `npm ci` + `npm run icons:check`，
  生成物与母版不一致会直接失败。
- 应用界面内操作/telescope 图标仍是 Rust 纯矢量绘制，与平台品牌位图无关。

## 3.1 关联官网 / 示例库（geomky.cloud）

- 本地路径：仓库内 `site/`（原 geomky 仓库已并入）
- 线上：<https://geomky.cloud/>
- 官网位于 `site/`：纯静态项目，中英文静态页面、中文维基（本地 JS + KaTeX）、
  全部示例库页面（完整 `.gmk3` 源码 + 静态高亮 + `?ex=<文件名>` iframe 预览）、
  `sitemap.xml`、`llms.txt`；自己的需求/计划/维护说明在其 `doc/`。
- 需要留意同步的变更：
  - `examples/` 新增/删除/改名/内容修改（示例数量、源码、预览链接、分类）；
  - 用户可见能力、对象类型/方法数量、平台或导出边界、路线图状态；
  - 网页启动 URL 约定（目前 `https://gmk3.mduo.cloud/?ex=<完整文件名>`）；
  - 在线入口地址、版本/发布信息等公开事实。
- 方法编辑数据位于 `data/methods/*.json`；`python3 tools/gen_method_catalog.py` 合并 Rust `METHODS` 注册表与 Rust 源码 AST 片段，生成 `data/methods.catalog.json` 与 CLI 编译期数据 `src/bin/gmk3-cli/generated_method_catalog.rs`；`site/scripts/gen_method_wiki.py` 从该目录渲染 232 个方法条目（134 构造 + 24 实数（f64） + 74 谓词/布尔运算），`site/scripts/validate_wiki_dsl.py` 校验嵌入 DSL，`site/scripts/build_wiki.py` 生成 `site/wiki/` 与 `search-index.json`。（旧 `site/scripts/wiki_methods/` / `meta.json` 已删除。）
- 站点检索索引：`site/scripts/gen_sitemap.py` 扫描实际可索引 HTML（排除 `noindex` 重定向/搜索页）生成 `site/sitemap.xml`（当前 298 URL，含全部 245 个维基条目与中英文 52 页），同步 `site/llms.txt` 的维基条目索引并校验 `robots.txt` 的 sitemap 声明；`gen_sitemap.py --check` 可用于 CI。
- 本地预览：`cd site && npx serve .`（VS Code launch 配置 `Site: npx serve .`，winc 配置 `site`）；嵌入 iframe 联调可用 `GMK3_EMBED_URL=http://localhost:8080/ python3 scripts/build_wiki.py`。
- 部署由 `.github/workflows/deploy-site.yml` 在 release gate 通过后执行（`VERCEL_GMK_SITE_PROJECT_ID`，与 gmk3 网页的 `VERCEL_PROJECT_ID` 区分）；完整说明见 `site/doc/README.md`。
- 官网文档中可能还残留旧的 Windows 路径；以本仓库 `site/` 为准。

### 网页 iframe / postMessage 嵌入

gmk3 在线版支持被允许来源的父页面嵌入，通过 `window.postMessage` 接收任意 `.gmk3` 文本（协议实现位于 `src/gmk3_app/app/web_messages.rs`，仅 wasm 启用）：

- 父 → 子：
  - `{ type: "gmk3:ping" }`：请求子页回 `gmk3:ready`；
  - `{ type: "gmk3:load-dsl", dsl, display?, geometry?, view?, requestId? }`；
    `display` 默认 `"canvas"`，可选 `"overview"`；`geometry` 为几何图表名；
    `view` 为 0 基视图下标；`requestId` 可为字符串/数字并原样回传；
- 子 → 父：
  - `{ type: "gmk3:ready" }`：子页监听就绪（也会回应 `ping`）；
  - `{ type: "gmk3:loaded", requestId? }`；
  - `{ type: "gmk3:error", requestId?, message?, diagnostics? }`，
    `diagnostics` 为 `[{line, col, message}]`；
- 允许父页面来源：`https://geomky.cloud`、`https://www.geomky.cloud`、
  `https://duo-star.github.io`，以及本地开发地址：`localhost` / `127.0.0.1` /
  `[::1]` / `0.0.0.0`（含任意端口与 `.localhost` / `.local` / 单标签主机名）、
  私有局域网 IPv4（`10.*`、`172.16–31.*`、`192.168.*`），以及 `file://`
  页面或 sandboxed iframe 的 opaque origin `"null"`；
- 子页只接受 `event.source === window.parent` 的消息；
- 顶层普通网页不安装 message 监听、不发送握手；每帧仅一次关闭状态的原子布尔检查，
  不影响普通访问与发布版首屏/交互性能；
- 应用侧走 `Gmk3App::load_embed_dsl`：DSL 解析 → 校验几何/视图 → 原子替换文档
  并清理旧 UI 状态（失败不替换当前文档）；`display=canvas` 直接显示画布，
  `display=overview` 按横竖屏进入总览。

维基/官网侧（本仓库 `site/`）：
`wiki-src/entries/*.html` 可用 `<gmk3-embed geometry="..." view="..." display="canvas|overview" height="480" title="...">DSL</gmk3-embed>`，
`scripts/build_wiki.py` 展开为 `<template>` + iframe + 错误占位，并加载本地
`assets/gmk3-embed.js` 完成握手、postMessage 与错误显示；详见其 `wiki-src/README.md`。
GMK3 的构造方法条目由 `site/scripts/gen_method_wiki.py` 从仓库共享的
`data/methods.catalog.json` 生成（232 个独立语义 + 总览页，含 24 个实数（f64）、74 个谓词与布尔运算方法；含数学原理、DSL、
iframe 交互图与由 Rust 源码机械提取的 eval/core 片段）；编辑内容在
`data/methods/*.json`，修改 `method.rs` 或内容后先运行
`python3 tools/gen_method_catalog.py`。`scripts/validate_wiki_dsl.py` 用目录元数据
做嵌入 DSL 的静态语法/类型校验；构建时可用 `GMK3_EMBED_URL` 指向本地 GMK3 联调。

## 3.2 方法表 / Rust 几何代码变更与文档同步

方法文档不是手工单独维护的：内容在 `data/methods/*.json`，Rust 可执行元数据与源码片段由
`tools/method_export.rs` 从 `src/monkey/method.rs` / `src/pakoo_forest/geo/**` 机械提取，
再由 `tools/gen_method_catalog.py` 合成统一目录。详细命令、字段与新增/删除/重命名流程见
[cli.md §6.1](cli.md#61-方法--rust-几何代码变更工作流重要)；要点：

1. **只改 `method.rs` eval/别名/解释或 `pakoo_forest/geo` 实现**：无需手改源码片段或行号；
   仓库根运行 `python3 tools/gen_method_catalog.py`，再运行站点三步
   （`gen_method_wiki.py` → `validate_wiki_dsl.py` → `build_wiki.py` → `gen_sitemap.py`）。
2. **新增规范方法**：`method.rs` 注册（+ 需要时 `actions/layout.rs` 布局）→ 新建
   `data/methods/<name>.json`（文件名 == `name`，必填 title/summary/math/demo，demo 调自身）→
   运行生成器与站点三步。等价变体写在规范 JSON 的 `variants`，不要单独建 JSON。
3. **删除/重命名方法**：同步删/改 `method.rs` 与 `data/methods/<name>.json`（含其他 JSON 的
   `related`/`variants` 引用）→ 运行生成器；`gen_method_wiki.py` 会自动清理旧的生成方法页，
   再重建站点。生成器的 coverage mismatch 会报缺失/多余的规范方法名。
4. **提交前检查**：`python3 tools/gen_method_catalog.py --check`、`cargo test --bin gmk3-cli`、
   `cargo test --test cli`、`cd site && python3 scripts/gen_method_wiki.py && python3 scripts/validate_wiki_dsl.py && python3 scripts/build_wiki.py && python3 scripts/gen_sitemap.py`、`git diff --check`。
   需要提交的产物：`data/methods/*.json`、`data/methods.catalog.json`、
   `src/bin/gmk3-cli/generated_method_catalog.rs`、`site/wiki-src/entries`（方法与总览）、`site/wiki` 及 `search-index.json`。
   不要手改生成产物；CI 会检查漂移。

## 4. 代码约定

- **Rust 2024**；注释、文档、UI 文案以中文为主，英文只用于 i18n 的 EN 列。
- 不引入不必要的依赖；组件/菜单/图标优先手写。
- 几何层不写 UI 文案、不存选中；UI 层不直接改几何对象字段。
- 热路径避免分配/哈希；每帧 O(对象数) 是预期。
- 公共 API 加文档注释；复杂算法加"为什么"注释与单测。
- 文案：固定文案进 `i18n.rs` 的 `texts!`，带参数文案用函数；
  英文列不得含汉字（测试保证）。
- 操作栏：只改 `actions/layout.rs` 的数据；核心不推导布局。
- 注释：只使用 `StmtNotes` / `tail_note`；详见 `doc/comments.md`，
  不要新增独立注释锚点或注释 ID。

### 4.1 语言统计与 .gitattributes

仓库根的 `.gitattributes` 约定：

- `site/wiki/**`、`site/wiki-src/entries/*_*.html`、`construction-methods.html`、
  `src/bin/gmk3-cli/generated_method_catalog.rs`、`data/methods.catalog.json`、
  `site/assets/examples/manifest.json`：`linguist-generated=true`（PR diff 折叠、不计语言统计）；
- `site/assets/katex/**`：`linguist-vendored=true`（第三方资源）；
- `site/**/*.html`：`-linguist-detectable`（仅从语言统计排除，手写站点页面仍正常显示 diff）。

新增自动生成目录/文件时，要同步补充 `.gitattributes`，避免 HTML/生成代码重新淹没 Rust 主项目统计。
`git check-attr linguist-generated linguist-vendored linguist-detectable -- <path>` 可核对规则。

## 5. Git / 提交

- **默认不自动 commit / push**；用户经常自己提交、频繁改 examples。
- 只有用户明确要求时才推送。
- 大改动保持单一主题；不要顺手格式化无关文件
  （注意：`rustfmt src/gmk3_app/components/mod.rs` 会递归格式化整个模块树）。
- 工作区里 `examples/*.gmk3` 经常是用户未提交的编辑；不要覆盖。

## 6. 常见坑

### 6.1 "改了没反应" / Cargo 不重建

系统时钟回拨会导致产物 mtime 在"未来"，Cargo 认为二进制比源码新而跳过编译。
排查：

```bash
date
stat -c '%y %n' src/gmk3_app/app/mod.rs target/debug/gmk3-gui
```

处理：

```bash
cargo clean -p gmk3
# release 另加：
cargo clean --release -p gmk3
rm -f target/release/gmk3-gui target/release/gmk3-cli
```

### 6.2 egui / eframe / egui-wgpu 版本必须一致

Android 的 eframe 依赖是**单独的一段** `[target.'cfg(target_os = "android")'.dependencies]`。
升级时三处都要改，否则 Android 会同时链两套 egui，
报 `PaintCallbackInfo` / `Context` 类型不匹配。

### 6.3 Android NDK 特性

`ndk = "0.9"` **不要开 `nativewindow` 特性**：NDK r30 的 API<35 sysroot
移除了 `libnativewindow.so`，会链接失败；`ANativeWindow_setFrameRate`
用运行时 `dlsym` 解析。

### 6.4 示例测试

用户改 `examples/*.gmk3` 不会影响测试；测试固定样例位于 `tests/fixtures/sample.gmk3`（改坐标会导致硬编码几何测试失败）。
`sample_geometry_matches_kernel` 已改为从样例语句读取输入；
新增示例后确保 `bundled_examples_parse` 通过。

### 6.5 wasm 中文字体

Jost 只覆盖拉丁。桌面/Android 有系统 CJK 回退；
wasm 的 CJK 覆盖取决于浏览器/字体 provider，若中文显示方框，
需要内嵌 CJK 子集（已知待办）。

### 6.6 浏览器快捷键

应用快捷键统一使用 **Shift**（不是 Alt），避免 `Alt+D` / `Alt+←` 等
浏览器保留键。`Shift+滚轮/方向键` 仍可能受浏览器影响，需实机确认。

### 6.7 手机 BottomSheet

必须保持"单个 Foreground Area + 先遮罩后面板"的结构；
两个顶层 Area 会在点击外部后层级翻转，出现"变灰锁死"。

## 7. 发布

- 网页：`trunk build --release` → `dist/`；`vercel.json` 已配置；
- 桌面：`cargo build --release`；
- Android：`android/dev.sh coooool`（`profile.dist`：无调试信息、strip、LTO、
  codegen-units=1、panic=abort）。
- `profile.release` 保留 line-tables，便于 Android 崩溃栈还原。
- GitHub 自动化（普通 push 只跑 `cargo check`；提交信息带 `[release]` 或日期 tag
  `vYYYY.MM.DD` 触发 Android/Linux/Windows Release，并并行部署 gmk3.mduo.cloud 与
  geomky.cloud 两个 Vercel 项目）见 [github_push_and_release.md](github_push_and_release.md)。

## 8. 验证清单（提交前）

```bash
cargo test
cargo build
cargo build --release
cargo check --target wasm32-unknown-unknown
# Android：cargo build --target aarch64-linux-android（或 android/dev.sh build）
# CLI / 方法目录（若修改 CLI、method.rs、Rust 源码或 data/methods）
cargo test --bin gmk3-cli
cargo test --test cli
python3 tools/gen_method_catalog.py --check
# 官网/维基（若修改 site/ 或方法元数据）
cd site && python3 scripts/gen_method_wiki.py && python3 scripts/validate_wiki_dsl.py && python3 scripts/build_wiki.py && python3 scripts/gen_sitemap.py
```

当前基线（2026-12-20）：**437 个库测试通过，0 warning**，桌面 / release /
wasm / aarch64-linux-android 均构建通过；`site/` 139 个嵌入 DSL 静态校验通过。
