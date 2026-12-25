# GitHub 推送与发布设计

最后更新：2026-12-19

## 1. 目标

- 普通 push 不构建、不发布发行版，只做快速检查。
- 正式发布由提交信息里的 `[release]` 标记驱动（在编辑器 GUI 里正常提交即可），
  一次发布同时产出 Android、Linux、Windows 并更新网页版。
- 同时保留 tag 推送和手动 `workflow_dispatch` 作为兜底。
- 每次发布资产固定对应一个 tag，可追溯、可重下，不再删除重建滚动 `latest`。

## 2. 触发矩阵

| 事件 | `release.yml` 行为 | 产物 |
|---|---|---|
| 普通 push 到 `master` | 跑 `ci.yml` 的 `cargo check`；`release.yml` 的 `gate` 判断无标记后跳过全部构建 | 无 |
| push 到 `master` 且提交信息第一行带发布标记 | `gate` 解析 tag，构建并发布 Release，同时调用 gmk3 网页部署与 geomky.cloud 站点部署 | GitHub Release（Android/Linux/Windows）+ gmk3.mduo.cloud + geomky.cloud |
| push tag `v*`（如 `v2026.12.18`） | `gate` 直接取 tag，构建并发布 Release，同时调用两个网页部署 | GitHub Release + gmk3.mduo.cloud + geomky.cloud |
| 手动 `workflow_dispatch` | 发布工作流需填 `tag`；`deploy.yml` 可手动部署 gmk3 网页；`deploy-site.yml` 可手动部署 geomky.cloud | Release 或相应网站 |

### 2.1 提交信息发布标记

只看 `push` 的最后一个提交（`head_commit`）的**第一行**，支持两种写法：

```text
修复导出问题 [release]
```

- `[release]`：按该提交时间（东八区 `Asia/Shanghai`）自动生成日期 tag `vYYYY.MM.DD`。
- `[release v2026.12.18]`：显式指定 tag，适合同一天第二次发布或需要自定义后缀，
  例如 `[release v2026.12.18-2]`。

多提交一起 push 时，标记要写在最后一个提交上。tag 命名统一用**日期版本**：
`vYYYY.MM.DD`，例如 `v2026.12.18`。用命令行发版仍可用：

```bash
git tag v2026.12.18
git push origin v2026.12.18
```

## 3. 工作流文件

`.github/workflows/` 下现在有四个文件：

| 文件 | 职责 |
|---|---|
| `ci.yml` | 普通 push 的 `cargo check` |
| `deploy.yml` | wasm 构建 + Vercel 生产部署（gmk3.mduo.cloud，`VERCEL_PROJECT_ID`） |
| `deploy-site.yml` | geomky.cloud 静态站点构建（含维基生成/校验）+ Vercel 生产部署（`VERCEL_GMK_SITE_PROJECT_ID`） |
| `release.yml` | Android、Linux、Windows 统一矩阵 + 汇总发布 + 调用两个 Vercel 部署 |

### 3.1 `ci.yml`

- 触发：push 到 `master`、手动触发。
- Runner：`ubuntu-latest`。
- 安装 Rust stable、缓存、Linux 桌面构建依赖，执行 `cargo check --locked`。
- 不产出任何构建产物，不写 Release。

### 3.2 `deploy.yml`

- 触发：`workflow_call`（由 `release.yml` 的 `web` job 调用）、`workflow_dispatch`（手动单独部署）。
- 不再监听 `push`：工作流用 `GITHUB_TOKEN` 创建的 tag 不会触发新的工作流，
  所以网页部署由 `release.yml` 直接调用同一份可复用工作流，保证同步且不重复部署。
- 构建 `trunk build --release`，用 `VERCEL_TOKEN` + `VERCEL_ORG_ID` + `VERCEL_PROJECT_ID`
  部署 `dist/` 到 Vercel production（gmk3.mduo.cloud）；secrets 来自仓库（调用方 `secrets: inherit`）。
- `concurrency` 不取消进行中的部署，避免线上站点被中途打断。

### 3.2.1 `deploy-site.yml`

- 触发：`workflow_call`（由 `release.yml` 的 `site` job 在 gate 通过后调用）、`workflow_dispatch`（可单独更新 geomky.cloud）。
- 步骤：`actions/setup-python@v5` → 在 `site/` 下运行
  `python3 scripts/gen_method_wiki.py`（读取仓库已提交的 `data/methods.catalog.json`）、
  `python3 scripts/validate_wiki_dsl.py`、`python3 scripts/build_wiki.py`、`python3 scripts/gen_sitemap.py` → 把公开站点文件复制到 `site/dist/`（不包含
  `doc/`、`wiki-src/`、`scripts/`、`.github/`）→ Vercel CLI `vercel pull` / `vercel deploy ./dist --prod`。
- 使用与 gmk3 网页部署不同的 Vercel 项目 secret：`VERCEL_GMK_SITE_PROJECT_ID`
  （`VERCEL_TOKEN`、`VERCEL_ORG_ID` 共用）。
- `concurrency: site-deploy`，不取消进行中的部署。

### 3.3 `release.yml`

- 触发：push 到 `master`（由 `gate` 判断提交信息标记）、push tag `v*`、
  手动触发（输入 `tag`）。
- `gate` job：解析发布触发并输出 `release` / `tag`；无标记时快速退出，
  后续构建和发布 job 全部 `if` 跳过。提交信息通过 `env` 传入脚本，避免表达式注入。
- `android`、`linux`、`windows`、`publish` 均 `needs: gate` 且仅当 `release == 'true'` 运行；
  `web` 与 `site` 同样 `needs: gate`，`gate` 通过后立即与三个平台并行调用
  `deploy.yml` / `deploy-site.yml`（`uses:` reusable workflow，`secrets: inherit`），不等待 `publish`。
  因此平台构建失败时网页可能已先更新。
- `concurrency: release` 且不取消进行中任务，避免两个发布会同时操作 Release。
- `permissions: contents: write`，发布用 `GITHUB_TOKEN`。

三个构建 job 并行，全部只上传 workflow artifact，不直接写 Release：

| job | Runner | 构建命令 | Release 资产 |
|---|---|---|---|
| `android` | `ubuntu-latest` | 原有 `cargo ndk ... --profile dist --lib` + Gradle | `gmk3-android-arm64-v8a.apk`、`gmk3-android-x86_64.apk`、`gmk3-android-universal.apk` |
| `linux` | `ubuntu-22.04` | `cargo build --locked --profile dist --bin gmk3-gui --bin gmk3-cli` | `gmk3-linux-x86_64.tar.gz`（内含 `gmk3-linux-x86_64/gmk3-gui`、`gmk3-linux-x86_64/gmk3-cli`、`share/applications/gmk3.desktop` 与 `share/icons/hicolor/*/apps/gmk3.png`） |
| `windows` | `windows-latest` | `cargo build --locked --profile dist --bin gmk3-gui --bin gmk3-cli` | `gmk3-windows-x86_64.zip`（内含目录 `gmk3-windows-x86_64/gmk3-gui.exe`、`gmk3-windows-x86_64/gmk3-cli.exe`） |

说明：

- Linux 固定在 `ubuntu-22.04` 上构建，保持较老的 glibc 基线，兼容更多发行版；
  运行时依赖系统的 Vulkan/OpenGL 与 X11/Wayland 图形库，不额外打 AppImage。
  tar 包内附带 `share/applications/gmk3.desktop` 与多尺寸 hicolor 图标；桌面入口需
  `gmk3-gui` 位于 PATH 或按系统前缀安装后生效，详见 [branding.md](branding.md)。
- 两个桌面端都使用 `profile.dist`（strip、LTO、codegen-units=1、panic=abort），与 Android 发布版一致。
- Windows 版在 `src/main.rs` 加了
  `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]`，
  发布版运行时不弹黑色控制台窗口，调试构建仍保留控制台便于看日志。
- 发布包直接使用 Cargo 目标名：`gmk3-gui`（桌面 GUI）与 `gmk3-cli`（无头 CLI）；Windows 追加 `.exe`。

`publish` job 依赖三个构建 job：

1. `actions/download-artifact@v4` 合并下载全部资产到 `release-assets/`；
2. 校验 5 个资产存在；
3. 生成 Release 说明（原中文说明 + 在线版链接 + Android/Linux/Windows 分组 + 提交 SHA + 5 个文件的 SHA-256）；
4. `publish` job 创建或更新 Release：
   - Release 不存在时 `gh release create "$TAG" ... --latest`；tag 不存在时（手动触发）
     通过 `--target "$GITHUB_SHA"` 在当前提交建 tag；
   - Release 已存在时（重跑、补发）`gh release upload --clobber` + `gh release edit --latest`，
     保证重跑幂等；
   - 不再删除重建 `latest` tag。

## 4. 一次性清理

旧方案维护过滚动的 `latest` tag / Release。切换到 tag 驱动后，需要在 GitHub 上手动删除旧的
`latest` tag 和对应 Release，避免它继续被页面当成最新版或混淆。

## 5. 需要的仓库配置

- 仓库 Settings → Actions → General 的 `GITHUB_TOKEN` 权限允许 `contents: write`
  （工作流内已声明 `permissions: contents: write`）。
- Vercel 相关 secrets：`VERCEL_TOKEN`、`VERCEL_ORG_ID`、`VERCEL_PROJECT_ID`（gmk3.mduo.cloud 项目）与 `VERCEL_GMK_SITE_PROJECT_ID`（geomky.cloud 项目）；后两者共用同一 token / org。
