# GitHub 推送与发布设计

最后更新：2026-12-18

## 1. 目标

- 普通 push 不构建、不发布发行版，只做快速检查。
- 正式发布由日期版本 tag 驱动，一次发布同时产出 Android、Linux、Windows。
- 网页版与桌面/Android 正式版同步更新。
- 每次发布资产固定对应一个 tag，可追溯、可重下，不再删除重建滚动 `latest`。

## 2. 触发矩阵

| 事件 | 运行的工作流 | 产物 |
|---|---|---|
| push 到 `master` | `ci.yml` | 只跑 `cargo check` |
| push tag `v*`（如 `v2026.12.18`） | `release.yml`、`deploy.yml` | GitHub Release（Android/Linux/Windows）+ Vercel 网页 |
| 手动 `workflow_dispatch` | 对应工作流 | 发布工作流需填 `tag`；网页部署直接部署所选 ref |

tag 命名统一用**日期版本**：`vYYYY.MM.DD`，例如 `v2026.12.18`。
正式发版命令：

```bash
git tag v2026.12.18
git push origin v2026.12.18
```

## 3. 工作流文件

`.github/workflows/` 下只有三个文件：

| 文件 | 职责 |
|---|---|
| `ci.yml` | 普通 push 的 `cargo check` |
| `deploy.yml` | wasm 构建 + Vercel 生产部署（网页一个文件） |
| `release.yml` | Android、Linux、Windows 统一矩阵 + 汇总发布 |

### 3.1 `ci.yml`

- 触发：push 到 `master`、手动触发。
- Runner：`ubuntu-latest`。
- 安装 Rust stable、缓存、Linux 桌面构建依赖，执行 `cargo check --locked`。
- 不产出任何构建产物，不写 Release。

### 3.2 `deploy.yml`

- 触发：push tag `v*`、手动触发。
- 构建 `trunk build --release`，用 `VERCEL_TOKEN` + `VERCEL_ORG_ID` + `VERCEL_PROJECT_ID`
  部署 `dist/` 到 Vercel production。
- `concurrency` 不取消进行中的部署，避免线上站点被中途打断。

### 3.3 `release.yml`

- 触发：push tag `v*`；手动触发时输入 `tag`。
- 顶层 `env.RELEASE_TAG`：tag 推送取 `github.ref_name`，手动触发取 `inputs.tag`。
- `concurrency: release` 且不取消进行中任务，避免两个发布会同时操作 Release。
- `permissions: contents: write`，发布用 `GITHUB_TOKEN`。

三个构建 job 并行，全部只上传 workflow artifact，不直接写 Release：

| job | Runner | 构建命令 | Release 资产 |
|---|---|---|---|
| `android` | `ubuntu-latest` | 原有 `cargo ndk ... --profile dist --lib` + Gradle | `gmk3-android-arm64-v8a.apk`、`gmk3-android-x86_64.apk`、`gmk3-android-universal.apk` |
| `linux` | `ubuntu-22.04` | `cargo build --locked --profile dist --bin gmk3-web` | `gmk3-linux-x86_64.tar.gz`（内含目录 `gmk3-linux-x86_64/gmk3`） |
| `windows` | `windows-latest` | `cargo build --locked --profile dist --bin gmk3-web` | `gmk3-windows-x86_64.zip`（内含目录 `gmk3-windows-x86_64/gmk3.exe`） |

说明：

- Linux 固定在 `ubuntu-22.04` 上构建，保持较老的 glibc 基线，兼容更多发行版；
  运行时依赖系统的 Vulkan/OpenGL 与 X11/Wayland 图形库，不额外打 AppImage。
- 两个桌面端都使用 `profile.dist`（strip、LTO、codegen-units=1、panic=abort），与 Android 发布版一致。
- Windows 版在 `src/main.rs` 加了
  `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]`，
  发布版运行时不弹黑色控制台窗口，调试构建仍保留控制台便于看日志。
- Windows 产物里的二进制改名为 `gmk3.exe`（Cargo 目标名仍是 `gmk3-web`），Linux 同理改为 `gmk3`。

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
- Vercel 相关 secrets 保持现有：`VERCEL_TOKEN`、`VERCEL_ORG_ID`、`VERCEL_PROJECT_ID`。
