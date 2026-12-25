# 品牌图标体系

> 维护范围：GeoMKY 3 的桌面 / 网页 / Android / 官网 / Windows / Linux 平台图标、
> 窗口图标、favicon、PWA manifest、社交分享图与 Linux `.desktop` 集成。
>
> 原则：**单一 SVG 母版 + Node 生成脚本 + 生成产物随仓库提交**；应用运行时构建
> 不依赖 Node，CI 只额外校验生成产物是否与母版一致。

## 1. 两套“图标”的边界

需要区分两类完全不同的东西：

1. **应用界面内图标（运行时）**
   - 操作栏 `ActIcon`、telescope 示意图、底栏图标、菜单箭头等；
   - 全部用 `egui::Painter` 纯矢量绘制，随主题换色，不读取任何图片文件；
   - 说明见 [ui-ux.md](ui-ux.md) 与 [action-bar.md](action-bar.md)。
2. **平台品牌图标（构建产物 / 静态资源）**
   - 桌面窗口图标、EXE 资源、Android 启动图标、Web favicon / PWA、
     官网页头 / favicon / 分享图、Linux 桌面入口；
   - 由本文档描述的 `assets/branding/` 母版与脚本生成；
   - 虽然部分是 PNG/ICO 二进制，但都是**离线生成的静态提交物**，不进入 Rust 运行时热路径。

---

## 2. 文件布局

```
assets/
├── branding/                       # 品牌源文件与生成脚本（Node，仅开发/生成时使用）
│   ├── build-icon.mjs              # 生成 SVG 母版与设计展示图
│   ├── build-platform-icons.mjs    # 从 primary SVG 生成各平台图标产物（--check 校验）
│   ├── geomky-icon-primary.svg     # 主图标母版：暖纸圆角底板 + 双三角 + 四节点
│   ├── geomky-icon-night.svg       # 夜间底板替代方案
│   ├── geomky-icon-mark.svg        # 透明底单色标记母版
│   ├── geomky-layout-construction.svg  # 构造展示 / 设计参考
│   ├── geomky-layout-size-test.svg     # 尺寸测试参考
│   ├── package.json / package-lock.json # 仅依赖 @resvg/resvg-js
│   ├── .gitignore                  # 忽略 node_modules/
│   ├── og-image.png                # 生成：1200×630 社交分享图（与 site 副本逐字节相同）
│   └── README.md                   # 简短维护说明
├── icons/                          # 桌面端生成产物（Windows / Linux / 窗口图标）
│   ├── gmk3-{16,24,32,48,64,128,256,512}.png
│   ├── gmk3.ico                    # 16/24/32/48/64/128/256，内嵌 PNG
│   └── gmk3.res                    # MSVC 资源文件（RT_ICON + RT_GROUP_ICON，无需 rc.exe）
├── web/                            # Web / PWA 生成产物（Trunk 复制到 dist/assets/web/）
│   ├── favicon.ico
│   ├── favicon.svg
│   ├── apple-touch-icon.png
│   ├── icon-192.png / icon-512.png / icon-maskable-512.png
│   └── site.webmanifest
└── linux/
    └── gmk3.desktop                # 手写: freedesktop 桌面入口
android/app/src/main/res/           # Android 图标（部分生成、部分手写）
├── mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher.png        # 生成：传统方形图标
├── mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher_round.png  # 生成：圆形裁切
├── drawable-xxxhdpi/ic_launcher_foreground.png                     # 生成：自适应图标前景（432×432）
├── drawable-xxxhdpi/ic_launcher_monochrome.png                     # 生成：Android 13 单色图标
├── mipmap-anydpi-v26/ic_launcher.xml / ic_launcher_round.xml       # 手写：adaptive-icon 描述
└── values/colors.xml                                               # 手写：ic_launcher_background=#F6F1E6
site/
├── favicon.ico                     # 生成：站点根 favicon
└── assets/branding/                # 生成：官网品牌资源
    ├── favicon.svg / apple-touch-icon.png / site.webmanifest
    ├── icon-192.png / icon-512.png / icon-maskable-512.png
    └── og-image.png                # 1200×630 社交分享图
```

相关集成代码（非生成产物）：

- `src/main.rs`：桌面窗口图标（`ViewportBuilder::with_icon`）；
- `build.rs`：Windows MSVC 资源链接（`gmk3.res`）；
- `index.html`：Web 应用 favicon / manifest / Trunk `copy-dir`；
- `site/scripts/build_wiki.py`：官网维基模板的 icon / OG 元信息与页头品牌图标；
- `site/assets/style.css`：`.brand` / `.brand-icon`；
- `.github/workflows/{ci,deploy,deploy-site,release}.yml`：校验、部署与 Linux 打包；
- `assets/linux/gmk3.desktop`：Linux 桌面入口。

---

## 3. 母版与设计约定

### 3.1 图形语言

- 图形母题：**双三角 + 四个节点**的射影几何构图（左三角 `ABX`、右三角 `XCD`），
  基础色为暖纸底 `#F6F1E6` / 墨色线条 `#3A372E` / 玫瑰 `#EDBECB` / 青绿 `#A9CEC9`；
- `geomky-icon-primary.svg` 是**唯一生成来源**：1024×1024，圆角底板 `rx=228`，
  底板层 id 为 `p1-tile`；
- `geomky-icon-mark.svg` 是透明底单色标记，供 Android monochrome 等使用；
- `geomky-icon-night.svg` 是夜间底板方案（当前平台产物不直接使用，保留为设计母版/后续扩展）；
- `geomky-layout-*.svg` 是设计过程展示稿，不参与平台图标生成。

### 3.2 母版结构约束

`build-platform-icons.mjs` 直接解析 SVG 文本，依赖以下结构：

- `geomky-icon-primary.svg` 中从**最后一个 `<defs`** 到 `</svg>` 之间是完整内容；
- 必须存在 `<g ... id="p1-tile">…</g>`，脚本会移除这段得到无底板的 mark-only 内容；
- 标记几何包围参数写死在脚本中：
  - `MARK_CENTER = { x: 512, y: 562 }`；
  - `MARK_RADIUS` 为距中心最远节点 `D` 中心加节点半径（1024 坐标系下约 482.9）。

如果修改母版图形尺寸/位置，必须同步更新这两个参数，否则 Windows/Android/Web
安全区与居中会出现偏差。

### 3.3 修改母版后的流程

```bash
cd assets/branding
npm ci                 # 或 npm install；需要联网安装平台对应的原生 resvg binding
npm run icons          # 重新生成全部平台产物
npm run icons:check    # 校验生成产物与母版一致
```

- `package-lock.json` 已提交；不要删除。`node_modules/` 被 `assets/branding/.gitignore` 忽略；
- `@resvg/resvg-js` 通过 optionalDependencies 安装当前平台原生二进制，因此换平台后
  需重新 `npm ci` 才能运行生成/校验；
- **不要手改生成产物**（`assets/icons/*`、`assets/web/*`、Android PNG/drawable PNG、
  `assets/branding/og-image.png`、`site/favicon.ico`、`site/assets/branding/*`），
  改母版/脚本后重新生成并一起提交；
- 修改设计脚本本身（`build-icon.mjs`）生成 SVG 后，仍需执行 `build-platform-icons.mjs`
  更新平台产物。

---

## 4. 生成器 `build-platform-icons.mjs`

脚本使用 `@resvg/resvg-js` 将 SVG 光栅化，产出 38 个文件；`--check` 模式只比较字节，
不写文件，任何缺失或过时都会报错并退出非 0。脚本内所有产物先以“仓库相对路径 → 字节”
注册到内存，最后统一写出/校验；`og-image.png` 由同一个 Buffer 同时写到
`assets/branding/og-image.png`（母版目录内的源产物）与 `site/assets/branding/og-image.png`
（官网可访问副本），两份必须始终一致。

### 4.1 桌面端（`assets/icons/`）

| 文件 | 尺寸/内容 | 用途 |
|---|---|---|
| `gmk3-16.png` … `gmk3-512.png` | 16/24/32/48/64/128/256/512，RGBA，透明圆角外角 | Linux hicolor 图标、窗口图标源、文档/README 参考 |
| `gmk3.ico` | 16/24/32/48/64/128/256 多尺寸，PNG 编码 entries | Windows 资源管理器 / 快捷方式 / 程序图标 |
| `gmk3.res` | RT_ICON + RT_GROUP_ICON，带 32 字节空 null resource 头 | Windows MSVC 可执行文件资源 |

Windows 资源嵌入：

- `src/main.rs` 使用 `eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/gmk3-256.png"))`
  设置**窗口运行期图标**；解析失败时静默退化（不影响启动）；
- `build.rs` 只在 `CARGO_CFG_TARGET_OS=windows` 且 `CARGO_CFG_TARGET_ENV=msvc` 时，
  追加 `cargo:rustc-link-arg-bin=gmk3-gui=<abs assets/icons/gmk3.res>`；
  不依赖 `rc.exe` / `windres`；`rerun-if-changed=assets/icons/gmk3.res`；
- 非 MSVC Windows 目标（如 `windows-gnu`）当前不链接 `.res`；实际 Release 由
  `windows-latest`（msvc）构建。

### 4.2 Web 应用（`assets/web/`）

| 文件 | 说明 |
|---|---|
| `favicon.ico` | 16/32/48 |
| `favicon.svg` | 直接复制 primary SVG |
| `apple-touch-icon.png` | 180×180，暖纸背景 `#F6F1E6`（不透明） |
| `icon-192.png` / `icon-512.png` | primary 正方图标，`purpose: any` |
| `icon-maskable-512.png` | mark-only 居中缩放（半径约 40% 画布） + 暖纸底，`purpose: maskable` |
| `site.webmanifest` | `name: GeoMKY 3`，`short_name: GMK3`，`display: standalone`，路径 `/assets/web/*` |

`index.html` 通过 Trunk 声明：

```html
<link rel="icon" href="/assets/web/favicon.ico" sizes="any" />
<link rel="icon" type="image/svg+xml" href="/assets/web/favicon.svg" />
<link rel="apple-touch-icon" href="/assets/web/apple-touch-icon.png" />
<link rel="manifest" href="/assets/web/site.webmanifest" />
...
<link data-trunk rel="rust" data-bin="gmk3-gui" />
<link data-trunk rel="copy-dir" href="assets/web" data-target-path="assets/web" />
```

**关键坑**：Trunk 的 `copy-dir` 若省略 `data-target-path`，`href="assets/web"`
会被复制到 `dist/web/`，与 HTML 中 `/assets/web/...` 不一致；必须保留
`data-target-path="assets/web"`，构建后检查 `dist/assets/web/*` 存在。

### 4.3 Android

- 传统图标：`mipmap-mdpi` 48、`hdpi` 72、`xhdpi` 96、`xxhdpi` 144、`xxxhdpi` 192；
  同时生成 `ic_launcher_round.png`（SVG 圆形 clip 裁切 primary）；
- Adaptive icon（API 26+）：`mipmap-anydpi-v26/ic_launcher.xml` 与
  `ic_launcher_round.xml` 引用 `@color/ic_launcher_background`
  与 `@drawable/ic_launcher_foreground`；
- `drawable-xxxhdpi/ic_launcher_foreground.png`：432×432（108dp × 4），
  mark-only 居中，最远点按半径 33（66dp 安全区）缩放；
- `drawable-xxxhdpi/ic_launcher_monochrome.png`：432×432，纯黑透明底 mark，
  供 Android 13+ 主题图标；
- `AndroidManifest.xml` 的 `<application>` 设置
  `android:icon="@mipmap/ic_launcher"`、`android:roundIcon="@mipmap/ic_launcher_round"`；
- `minSdk=24`：API 24–25 使用传统 PNG，API 26+ 优先 `mipmap-anydpi-v26`；
- 注意：adaptive XML 与 `values/colors.xml` 是手写文件，不在 Node 生成清单内；
  改了背景色或资源名要手动同步。

### 4.4 官网（`site/`）

- `site/favicon.ico`：16/32/48；
- `site/assets/branding/`：`favicon.svg`、`apple-touch-icon.png`（180×180，暖纸底）、
  `icon-192.png`、`icon-512.png`、`icon-maskable-512.png`、`site.webmanifest`
  （`name: GeoMKY`、`display: browser`、路径 `/assets/branding/*`）；
- `og-image.png`：**1200×630 社交分享图**，由脚本内 SVG 布局生成：
  - 背景 `#F7F3E9` + 32px 网格；
  - 内嵌 380px primary 图标（base64 PNG，外垫圆角底板）；
  - 文案 `GeoMKY 3` / `PROJECTIVE GEOMETRY & CONIC TOOL`，使用
    `assets/fonts/Jost-Variable.ttf` 字体渲染；
  - 脚本用同一 PNG Buffer 同时生成 `assets/branding/og-image.png`（品牌目录内的源产物）
    和 `site/assets/branding/og-image.png`（官网页面的 `/assets/branding/og-image.png` 资源）；
    两份由 `npm run icons` / `icons:check` 一起生成与校验，不要手动只改其中一份；
  - 是生成产物，不是构建时生成；改母版或脚本后 `npm run icons` 更新；
- 所有官网静态页面（主站中英文、gmk3_doc、示例列表/详情、画廊、历史重定向、
  维基页）统一在 `<head>` 加入：
  - `favicon.ico` / `favicon.svg` / `apple-touch-icon` / `site.webmanifest`；
  - `og:image` / `twitter:image` 指向
    `https://geomky.cloud/assets/branding/og-image.png`；
  - `twitter:card` 使用 `summary_large_image`；
- 页头品牌链接 `.brand` 内嵌 `<img class="brand-icon" src="/assets/branding/favicon.svg"
  width="26" height="26" alt="">`；`site/assets/style.css` 中 `.brand` 为
  inline-flex + gap 8px，`.brand-icon` 26×26；
- 维基模板来源是 `site/scripts/build_wiki.py` 的 `page_shell`；其他静态 HTML
  由发布/生成脚本同步，新增页面不要遗漏图标/OG meta；
- 部署工作流 `deploy-site.yml` 会复制 `site/favicon.ico` 并检查
  `dist/favicon.ico`、`dist/assets/branding/{favicon.svg,apple-touch-icon.png,og-image.png}`。

### 4.5 Linux 桌面打包

- 入口文件：`assets/linux/gmk3.desktop`：

```ini
[Desktop Entry]
Type=Application
Name=GeoMKY 3
Name[zh_CN]=GeoMKY 3
Comment=Projective geometry and conic exploration tool
Comment[zh_CN]=复射影几何与圆锥曲线探索工具
Exec=gmk3-gui
Icon=gmk3
Terminal=false
Categories=Education;Math;
StartupNotify=true
StartupWMClass=gmk3-gui
```

- Linux job（`ubuntu-22.04`）打包 tar 时：
  - 放 `gmk3-linux-x86_64/gmk3-gui`、`gmk3-cli`；
  - 复制 `.desktop` 到 `share/applications/gmk3.desktop`；
  - 复制 `gmk3-{16,24,32,48,64,128,256,512}.png` 到
    `share/icons/hicolor/<size>x<size>/apps/gmk3.png`；
  - 脚本校验 desktop 文件与全部图标已打包。
- `Icon=gmk3` 必须与 hicolor 下的文件名 `gmk3.png` 一致；
- `StartupWMClass=gmk3-gui` 对应 X11 下 `gmk3-gui` 可执行文件默认 `WM_CLASS`；
  Wayland 下 eframe `run_native("gmk3")` 设置 app_id=`gmk3`，与桌面文件 basename
  `gmk3.desktop` 对齐；
- 这是**绿色 tar 包**，不是 deb/rpm/AppImage：`.desktop` 要真正生效，需将
  `gmk3-gui` 放入 `PATH` 或将 `share/` 文件按标准前缀安装到 `~/.local/share` / `/usr/local/share`；
  当前 Release 说明中的直接运行路径为 `./gmk3-linux-x86_64/gmk3-gui`。

---

## 5. 各端集成点与验证

| 端 | 文件 | 验证方式 |
|---|---|---|
| 桌面窗口图标 | `src/main.rs`（256 PNG） | 启动 GUI 观察窗口/任务栏；`cargo check` |
| Windows EXE | `build.rs` + `assets/icons/gmk3.res` | Windows MSVC 构建后看资源管理器图标；本地 Linux 只可检查 `.res` 存在/格式 |
| Linux 包 | `.github/workflows/release.yml` + `assets/linux/gmk3.desktop` | `desktop-file-validate assets/linux/gmk3.desktop`；模拟 tar 后 `tar -tzf` |
| Web/PWA | `index.html`（links + `copy-dir`） | `trunk build` 后检查 `dist/assets/web/*` 与 manifest 路径 |
| Android | `AndroidManifest.xml` + `res/mipmap-*` + `res/drawable-xxxhdpi` | `./gradlew assembleRelease`；检查 APK 资源/启动器 |
| 官网 | 静态 HTML + `site/scripts/build_wiki.py` + `site/assets/style.css` | `build_wiki.py`、`gen_sitemap.py --check`、检查页面含 icon/OG meta |
| 生成产物一致性 | `assets/branding/build-platform-icons.mjs --check` | `cd assets/branding && npm ci && npm run icons:check` |

CI 中 `.github/workflows/ci.yml` 在 `cargo check` 之前增加了 Node 22 +
`npm ci --no-audit --no-fund` + `npm run icons:check`；修改母版或脚本却没有提交
重新生成的产物时，CI 会直接失败。发布/部署工作流在各自打包步骤中也会检查产物文件。

`og-image.png` 的维护特别说明：

- 它是**静态生成资源**，不是 `trunk build` / `site/scripts/build_wiki.py` 的临时产物；
- 同一张图同时保存在 `assets/branding/og-image.png` 与 `site/assets/branding/og-image.png`，
  修改母版或版式后两份一起重建；
- 用于所有页面的 `og:image` 与 `twitter:image`（`summary_large_image`）；
- 修改文案/版式请改 `build-platform-icons.mjs` 中的 `ogSvg` 模板，然后运行
  `npm run icons`；不要直接编辑 PNG。

---

## 6. 已知边界与后续

- **没有 macOS 图标产物**：当前 Release 工作流只有 Android/Linux/Windows；
  未来加 macOS 时需要在生成脚本输出 `.icns` 并在打包中引用。
- **没有 AppImage/deb**：Linux 只提供带 `.desktop` + hicolor 图标的 tar 包。
- **不把生成物纳入 Rust 构建依赖**：Cargo 编译只需要已提交的 `assets/icons/`；
  Node 只在改母版和 CI 图标检查时使用。
- `assets/branding/node_modules/` 不是版本库内容；缺平台原生 binding 时
  `npm run icons:check` 会报 `Cannot find module @resvg/resvg-js-linux-x64-gnu`
  等，重新 `npm ci` 即可。
- 应用内纯矢量操作/telescope 图标与平台品牌图标是两套体系；新增操作图标仍按
  `doc/work/action-bar.md` 在 `src/gmk3_app/actions/icon.rs` 手写矢量，
  不要复用这里的位图文件。
