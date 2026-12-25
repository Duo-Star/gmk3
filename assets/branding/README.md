# GeoMKY 品牌图标

- `build-icon.mjs` 生成品牌 SVG 母版（`geomky-icon-primary.svg` 等）。
- `build-platform-icons.mjs` 以 `geomky-icon-primary.svg` 为唯一来源，生成各平台图标产物：
  - 桌面端：`assets/icons/gmk3-*.png`、`assets/icons/gmk3.ico`、`assets/icons/gmk3.res`（Windows 可执行文件资源，不依赖 rc.exe）
  - Web 应用：`assets/web/*`
  - Android：`android/app/src/main/res/mipmap-*/ic_launcher*.png`、`drawable-xxxhdpi/ic_launcher_{foreground,monochrome}.png`
  - 官网：`site/favicon.ico`、`site/assets/branding/*`

修改母版后重新生成并提交产物（构建/CI 不需要 Node）：

```bash
cd assets/branding
npm install
npm run icons
npm run icons:check
```

生成的图标资产需要与 SVG 母版一起提交。
