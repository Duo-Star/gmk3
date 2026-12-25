# GeoMKY 品牌图标

本目录保存品牌 SVG 母版、离线生成脚本与分享图源产物。运行时 Rust 构建不需要 Node；
Node 与 `@resvg/resvg-js` 只在改图标或 CI 一致性校验时使用。

## 两个脚本

- `build-icon.mjs`：用固定坐标/色板拼装 5 个可继续在 Inkscape 编辑的 SVG 母版：
  - `geomky-icon-primary.svg`：暖纸圆角底板主图标，**平台图标唯一图形来源**
  - `geomky-icon-night.svg`：墨色底板替代方案
  - `geomky-icon-mark.svg`：透明底单色标记（Android 单色图标来源）
  - `geomky-layout-construction.svg`：构造规范展示页
  - `geomky-layout-size-test.svg`：16–256px 明暗尺寸检查页
- `build-platform-icons.mjs`：读取 `geomky-icon-primary.svg` 与 `geomky-icon-mark.svg`，
  用 `@resvg/resvg-js` 离线生成全部平台产物，并在结尾统一写出或 `--check` 校验：
  - 桌面端：`assets/icons/gmk3-*.png`、`gmk3.ico`、`gmk3.res`（Windows 可执行文件资源，不依赖 rc.exe）
  - Web 应用：`assets/web/*`（Trunk 复制到 `dist/assets/web/`）
  - Android：`android/app/src/main/res/mipmap-*/ic_launcher*.png`、
    `drawable-xxxhdpi/ic_launcher_{foreground,monochrome}.png`
  - 官网：`site/favicon.ico`、`site/assets/branding/*`
  - 分享图：`assets/branding/og-image.png` 与 `site/assets/branding/og-image.png`
    （同一 Buffer 生成的两份 1200×630 图像，内容必须一致）

## 常用命令

```bash
cd assets/branding
npm ci
npm run icons          # 重新生成全部 38 个平台/官网产物
npm run icons:check    # 只读校验，产物与母版不一致则退出码 1
node build-icon.mjs    # 仅在修改品牌图形脚本后重建 5 个 SVG 母版
```

- 直接手改 SVG 母版后只需 `npm run icons`；但若修改了几何/配色并希望长期保留，
  应改 `build-icon.mjs` 再依次运行 `node build-icon.mjs` 与 `npm run icons`，
  否则下次运行 `build-icon.mjs` 会覆盖手工修改。
- 平台脚本依赖母版结构假设（最后一个 `<defs>`、`id="p1-tile"` 底板层）与
  `MARK_CENTER` / `MARK_RADIUS`；改图形位置或范围时需同步更新，详见
  `doc/work/branding.md`。
- 生成产物必须随母版一起提交，不要手改生成出的 PNG/ICO/RES/SVG 副本。
