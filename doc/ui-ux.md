# UI / UX 设计

## 1. 设计语言

- **Material 3 风格，但全部手写**：没有使用 egui 的默认按钮/菜单皮肤，
  颜色、状态层、圆角、阴影都由 `gmk3_app/components` 控制。
- **主题只改中性色**：界面/画布底色、网格、坐标轴随主题；
  **几何对象的色板不随主题家族变化**（只随亮暗解析），保证数学视觉稳定。
- **无图片资源**：图标、telescope 示意、菜单箭头、底栏图标全部用
  `egui::Painter` 矢量绘制，主题换色时自动跟随。
- **紧凑但有呼吸感**：桌面 ribbon 64px 大按钮，菜单 12.5px 字、24px 行高；
  移动端触控目标更大，但保持同一套色彩/圆角。

## 2. 四套主题

`gmk3_app/theme.rs` 的 `Theme` 是唯一事实源：

```rust
enum Theme { GruvboxNight, GruvboxDay, AtomNight, AtomDay }
```

| 层 | Gruvbox | Atom |
|---|---|---|
| 界面 `Visuals` | `gruvbox.rs` 暖色明暗 | egui 默认黑白 |
| 画布 `CanvasColors` | `GRUVBOX_DARK` / `GRUVBOX_LIGHT` | `DARK` / `LIGHT` |
| 几何对象色板 | 不区分家族，按 `dark` 解析 | 同左 |

- 默认：系统亮暗 → Gruvbox 对应变体；系统主题变化不自动改用户选择，
  但每帧 `theme.apply()` 会兜底重套（只比较 `panel_fill` / `dark_mode`）。
- 切换入口：**只在画布属性栏**（未选中任何对象时），主题下拉在「信息」之后；
  选中对象时属性栏不出现主题/语言。
- 画布亮色：Gruvbox 日间是暖米色（`#f6f2e7` 一带），Atom 日间是中性白；
  夜间 Gruvbox 已压暗到 `#171510` 一带。
- 网页 `theme-color` 按实际 `panel_fill` 同步；Android 切换时同步系统栏。

## 3. 字体

- **Jost**：内嵌可变字体（`assets/fonts/Jost-Variable.ttf`，SIL OFL 1.1），
  以 `FontPriority::Highest` 插入 `Proportional` 族首位。
  - 覆盖拉丁字母、数字、常用符号；英文 UI 全部走 Jost。
  - 可变字体由 epaint/ab_glyph 使用默认实例（Regular 400）；
    egui 不会合成加粗，`strong()` 只是同一字体。
- **Monospace**：代码编辑器保持 egui 默认等宽字体，不改。
- **中文**：
  - 桌面：eframe `system_fonts` 提供系统字体回退；
  - Android：`android.rs` 解析各分区 `fonts.xml`，找 `zh-Hans` 字体，
    以 `Lowest` 优先级追加；
  - wasm：依赖运行环境的字体 provider；若出现方框，需要内嵌 CJK 子集
    （已知风险，见 `workflow.md`）。
- 中文回退只追加在 `Proportional` 队尾，拉丁仍优先 Jost。

## 4. 布局

### 4.1 桌面（横屏）

```
┌ top_bar: gmk3 2026.11.27 duo   文件  帮助 ─────────────────┐
├ act_bar: ribbon（分组 / 大按钮 / Stack2）──────────────────┤
│ object list │              canvas                 │ props │ docs │
│  (440)      │                                     │(≥180) │(120) │
└─────────────┴─────────────────────────────────────┴───────┴──────┘
```

- 顶栏：版本文字 + 文件/帮助小菜单。
- 操作栏：顶部 `Panel::top("act_bar")`，横向可滚动；滚轮在 ribbon 内横向滚动。
- 左侧对象列表：`default_size(440)`，telescope 名牌流式布局；
  构造行上方/行末可显示注释块（`comments.md`）。
- 右侧属性栏：`min_size(180)`，内容纵向滚动（英文/解释较长）。
- 最右文档面板：`120` 宽，目前只有「文档」标题（占位）。
- 画布：`CentralPanel`，四周 16px 留白；边框细灰线。
- 桌面待定条：构造中出现在**画布右上角**，浮动卡片。

### 4.2 手机竖屏

- 判定：`screen.height() > screen.width()`。
- 顶部栏（版本 + 文件/帮助）、画布、底部 4 个 tab：
  **对象 / 操作 / 属性 / 文档**。
- 底栏是自绘胶囊图标 + 11.5px 文字；点击展开/收起。
- 覆盖面板 BottomSheet：
  - 用**单个 Foreground Area** 画"全屏遮罩 + 底部面板"，避免两个顶层 Area
    点击后层级翻转导致"变灰锁死"；
  - 高度可拖拽（比例 0.10–0.90 夹取），默认约 0.3；
  - 点击外部不关闭（避免误丢编辑文本）。
- **操作栏**：手机忽略 Big/Stack2，直接按分组标题 + 自动换行的小卡片排列。
- **待定条**：构造中出现在 sheet 最顶部（下面内容下移），
  操作/对象/属性三个 sheet 都有；文档 tab 不显示。
- sheet 会盖住画布是预期行为，用户可上下拖手柄调节。
- 横屏手机走桌面布局（含 ribbon）。

## 5. 组件

`gmk3_app/components/`：

| 组件 | 说明 |
|---|---|
| `chips` | M3 chip（普通/tonal/filled/filter），按钮统一入口 |
| `color_palette` | 几何色板选择（色块 + 选中环） |
| `select` | `M3Select`：outline 触发器 + 自绘箭头 + 轻阴影弹层 |
| `checkbox` | M3 复选框（自绘动画） |
| `slider` | M3 滑块（基准点吸附 + 小珠） |
| `drag_value` | 紧凑数字拖拽输入 |
| `code_editor` | DSL 编辑器（高亮缓存 + 等宽） |
| `top_menu` | 顶栏文件/帮助小菜单 + 弹层样式 |
| `colors` | M3 色板（surface/outline/accent…）与状态层 |
| `actions/render` | ribbon、手机操作列表、待定条 |
| `actions/icon` | 操作图标矢量线稿 |
| `telescope` | 对象名牌（telescope）+ 示意图 |
| `telescope_icon` | 名牌内的几何线稿 |
| `components/comment` | 注释块显示与就地编辑（背景同实数 telescope） |

原则：

- 组件只接收文案/数据，不内嵌中文（文案走 `i18n`）；
- 颜色全部从当前 `Visuals`/`M3Colors` 取，天然支持四主题；
- 交互状态（悬停/按下/选中）用状态层透明度，不用硬编码颜色。

## 6. 对象名牌（telescope）

对象列表中的一条是 telescope：

```
[图标色块]  名字   类型简写
   整条底色 = Palette::chip；名字色 = on_chip
```

- 图标由纯函数 `icon_plan(object)` 生成归一化图元，
  与相机/视角无关，可单测；
- 支持实点、直线、圆/椭圆/抛物线/双曲线、骈点、四点形、交叉直线、
  骈叉线；虚/退化对象用虚线占位 + `img` 角标；
- 选中/构造参数：`ViewState` 的 `Highlighted` 给整条更强强调；
- 筛选：`Dimmed` 降低 alpha（画布与列表使用不同 `KindMask`）；
- 隐藏对象仍保持选中（便于再按 `Shift+V` 恢复）；画布上点不到时，
  从对象列表重新选中。

### 注释行

- `above` 注释在构造行上方独立成行；`inline` 注释在构造行内部强制换行。
- 注释块背景使用 `Palette::Atom.chip`，与实数 telescope 一致。
- 点击注释进入就地编辑；Enter 换行，Esc/点击别处提交，空白则删除。
- 右键/长按构造行的非 telescope 区域（`:`、方法名、行尾空白）打开菜单：
  上方新增注释 / 行末新增注释 / 构造详情。已有对应槽位时菜单项置灰。

## 7. 交互模型

### 7.1 选中

- 空闲态**只允许单选**；点击空白取消选中。
- 构造开始后，选中保持为"锚点"，参数填充只产生**视觉高亮**；
  `Monkey` 不存 selection，绘图层只认 `ViewState`。
- 永远不会进入"多选"状态；多参数构造由操作管理器逐个槽位驱动。

### 7.2 构造

1. 选中对象（或画布）→ 操作栏显示对应布局；
2. 点操作 → 开始构造（可能立即完成的一键操作）；
3. 再点对象/画布完成剩余参数；
4. 完成后清空选中与 armed；取消（Esc / 待定条 ✕ / 再点 armed 按钮）
   会回滚本次自动生成的点。

点参数优先级：

```
已有点 > 线/曲线上的参数点 > 网格吸附自由点
```

- 选中直线/曲线时，点画布可生成 `d_onl_l_f` / `d_param_c_f` 参数点；
- 新建点工具（画布操作栏的「点」）也走同一套分辨率。

### 7.3 键盘

| 快捷键 | 行为 |
|---|---|
| `Del` / `Backspace` | 打开删除确认；弹窗中再按确认 |
| `Enter` | 删除弹窗确认 |
| `Esc` | 构造中取消；空闲清空选中；关闭示例/删除弹窗 |
| `Shift+V` | 显示/隐藏 |
| `Shift+D` | 可拖动（点/骈点/四点形） |
| `Shift+L` | 标签显示状态 |
| `Shift+滚轮`（选中对象） | 调粗细 0.75–2.0 |
| `Shift+滚轮`（选中画布） | 绕鼠标旋转画布（改 mat33） |
| `Shift+C` | 相机 center 归零 |
| `Shift+R` | mat33 重置为恒等 |
| `Shift+↑` | 前视 |
| `Shift+↓` | 俯视 |
| `Shift+→` | 侧视 |
| `Shift+←` | 镜像侧视 |

> 早期方案用过 Alt；为避免浏览器 `Alt+D` / `Alt+←` 等冲突，**全部改为 Shift**。
> 文本输入聚焦时所有快捷键让位给输入框。

## 8. 对话框与菜单

- **导入/导出**：竖屏 BottomSheet（55% 高），横屏加宽 Modal；
  底部按钮确定/复制/粘贴/取消；编辑器带语法高亮。
- **删除确认**：Modal，级联对象清单，取消/删除。
- **加载示例**：Modal 列表，显示文件名 + 第一条注释简介，
  点击载入；Esc / 取消 / 点外部关闭。
- **文件菜单**：新建 / 导入 / 导出 / 加载示例。
- **帮助菜单**：GitHub（`webbrowser` 打开系统浏览器/新标签页）。
- 菜单和弹层：`panel_fill` 同底、细 outline、轻阴影、圆角 8–10，
  文字 12.5px，行高 24px，偏 macOS 风格。

## 9. 国际化

- `Lang { Zh, En }` 在 `lang.rs`；默认 `zh*` → 中文，其余 → English；
  不持久化，每次启动跟随系统。
- `Text` 是宏生成的静态双列表；`text(lang)` 编译期穷尽匹配。
- 动态文案用函数（属性标题、名字/序号/类型、级联删除、行列定位）。
- 解析诊断结构化（`DiagKind`），渲染时按当前语言格式化；
  DSL 对话框存 `Vec<Diagnostic>`，切语言即时刷新。
- 方法别名/解释在 `monkey/method.rs` 中以 `zh/en` 两份存在。
- 类型名英文固定为 **DuDot / QuDot / CrossLine / DuCrossLine**。
- 语言下拉只在画布属性栏（与主题相邻）；选项自称「中文 / English」。
- 控制台/log 文案不翻译（开发者向）。

## 10. 已知 UI/UX 留白

- 直线/曲线名字标签尚未绘制（只有点有标签）；`Shift+L` 对它们只改状态。
- 操作栏图标是简单线稿，待专门美化。
- 待定条还可以继续打磨（参数 chip 可移除、数值输入布局等）。
- 文档面板为空，计划未来支持 `.gmk` 内嵌 Markdown 区域。
- 不做结果脉冲、不做 ghost 预览（暂缓）。
- 不支持多选（设计决定）。
- wasm 的 `Shift+滚轮/方向键`、CJK 字体覆盖依赖浏览器环境，需实机验证。
