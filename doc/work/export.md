# 图片导出与总览预览

## 1. 目标与边界

- 导出图片复用现有几何解算、场景构建与画布着色器：`Monkey::solve` →
  `scene::build_into` → `canvas::prepare::prepare_draw_data` → `PreparedDrawData` + `SceneFrame.labels`。
- **交互画布不经过导出帧**：屏幕仍走原内联热路径，每帧无 clone、无额外渲染 pass、
  无额外分配；导出资源第一次真正导出时才创建。
- 共享数据层无 egui/wgpu：`view::export` 保存纯设置，`export` 模块生成 `ExportFrame`；
  egui 仅在 PNG 后端内部作为文字光栅化适配器（与主界面共用
  `draw_canvas_labels` 和字体定义）。

## 2. `.gmk3` 视图导出预设

每个 `view` 行可带两个可选 token，只影响导出图片，不影响交互画布：

```text
view mode=projective ... image=1920x1080@2 export_theme=gruvbox-day
```

- `image=WxH@scale`：`W×H` 是**最终像素尺寸**；`scale` 是 `pixels_per_point`
  （逻辑点 → 像素；省略 `@scale` 时为 `1`）。逻辑画布 = `W/scale × H/scale pt`。
- `export_theme=...`：`gruvbox-night` / `gruvbox-day` / `atom-night` / `atom-day`
  （也接受下划线写法，导出统一写连字符）。
- 约束：宽高 `1..=8192`、总像素 `<= 33,554,432`、`scale ∈ (0, 8]`；
  未知主题或非法尺寸在视图行位置报 `InvalidExportSetting` 诊断，不静默回退。
- 带导出设置的视图即使其余字段等于默认平面视图，导出 `.gmk3` 时也保留
  `[views]`，保证往返不丢配置。
- 缺省：画布 `1920×1080@1`，主题默认 Gruvbox 日间。

主题在文档中只存纯枚举 `view::theme::ThemeId`；egui 界面主题
`gmk3_app::theme::Theme` 映射到同一个 `ThemeId`，不把 `Visuals` 带进文档模型。

## 3. 纯导出 API（`src/export/`）

- `ExportOverrides { canvas: Option<CanvasSpec>, theme: Option<ThemeId>,
  line_style: Option<LineStyleId> }`：显式 `Some` 完全忽略文档预设，用于总览等调用方
  按新标准导出；`line_style` 缺省为应用启动默认 `normal`（不写入 DSL）。
- 两个入口：
  - `export_geometry_view(doc, geometry_index, view_index, overrides)`：指定几何 + 指定视图；
  - `export_geometry_active_view(doc, geometry_index, overrides)`：指定几何 + 该几何
    自己的 `ViewSet.active`（即使它不是当前全局活动图表）。
- 解析优先级：显式覆写 > 视图 DSL 预设 > 默认值（线条风格无 DSL 预设，默认 `normal`）。
- 导出是纯读操作：克隆目标 `Monkey`，在同一份 `ViewData`/`FrameStyle` 下构建独立
  `SceneFrame` 并准备渲染数据；不碰交互文档/历史、不切活动图表。
- 中性演示态：`ViewState::default()`，无选中/悬停/构造预览；保留对象样式、
  主题、网格、坐标轴/刻度、灭线等视图显示设置。
- `ExportFrame { width_px, height_px, logical_size_pt, pixels_per_point,
  background, dark, line_style, draw: PreparedDrawData, labels: Vec<CanvasLabel> }`。
- 失败：`GeometryOutOfRange` / `ViewOutOfRange` / `NoActiveView` /
  `InvalidCanvas`；无视图时明确报错不 panic。
- `RenderedImage { width, height, rgba }` 负责原样像素与 `encode_png()`。

## 4. 离屏 PNG 后端（`src/export/png.rs`）

- 实现位于 `src/export/png.rs`，GUI 总览预览与桌面 CLI `gmk3-cli render` 共用；
  `src/export/labels.rs` 提供共享的 `draw_canvas_labels`，内嵌字体安装与
  ink/normal 字体切换位于 `src/canvas/fonts.rs`（CLI/无头渲染不依赖 `gmk3_app`）。
- 懒创建独立 `CanvasGpuResources`（`Rgba8Unorm` 伽马空间，与 egui 主帧缓冲一致）
  和 `egui_wgpu::Renderer`，不与 GUI 回调共享动态缓冲。
- 流程：
  1. 清屏背景 → 画布 pass（调用共享的 `upload`/`draw`）；
  2. 无头 `egui::Context` 用同一份字体定义（包含已发现的系统/CJK 字体）运行
     `draw_canvas_labels`，tessellate 后 egui 渲染到同一纹理；
  3. 纹理拷贝到按 256 字节对齐行长的读回缓冲；
  4. `map_async` 回调完成 → `poll` 剥离行 padding 得 `RenderedImage`。
- 仅单个任务；`ExportGpu::start` 在已有任务时返回 `Busy`；字体定义首次创建时
  才快照。`device.poll(PollType::Poll)` 在每帧有任务时推进，原生/网页一致；
  尺寸超过 `max_texture_dimension_2d` 返回错误。
- 线程/帧安全：任务持有自己的纹理与缓冲直到读回完成；GUI 每帧只做一次
  `Option` 检查，无任务时立即返回。
- 无头设备：`request_headless_device()` 先请求默认适配器，失败再尝试 fallback/软件适配器；
  CLI 额外使用 `egui_system_font_provider` 按需发现系统/CJK 字体、预热标签后快照字体定义，
  并支持 `--font` 显式固定字体。CLI 渲染完成编码后再写目标文件，不产生半成品。

## 5. 总览预览矩阵

- 位置：桌面总览页与移动端 Pages → 总览子页的标题/副标题/注解下方。
- 每个几何图表用 `export_geometry_active_view` 生成预览：
  - **覆写** `theme = 当前应用主题` 与 `line_style = 当前应用线条风格`；
  - **覆写** `canvas = 单元格尺寸对应分辨率`（忽略视图 DSL 导出预设）；
  - 单元格统一 4:3；单张卡片最多按两列宽度排版（与两张卡片时单卡同尺寸），
    窄到放不下两列才退化为单列；宽度按屏幕 ppp 计算后量化到 32px 并限制 `128..=1024`
    像素；导出 ppp 按量化像素宽 / 单元格逻辑宽计算，保证标签/线宽相对比例与
    交互画布一致；
  - 标题由 egui 画在图片下方，不烘进图片；点击卡片切换到该几何图表并关闭总览。
- **刷新时机**：只在进入/切回总览时请求刷新（generation 递增，使在途任务作废）；
  主题/线条风格变化或窗口尺寸跨量化档位时该单元格 key 失配也会重新生成。文档页模式
  下不可编辑几何，因此不在每帧重算。
- 缓存：按几何下标保存 key + `egui::TextureHandle` + failed 标记；
  单任务串行渲染，`poll` 完成后上传纹理；离开总览时在途结果丢弃。
- 无可用视图/GPU 失败显示占位文案（无视图 / 预览不可用）；旧纹理在新任务
  完成前保留以避免缩放闪烁。

## 6. 性能与测试

- 交互热路径：`Gmk3App::ui` 仅多一次 `export.poll` 的 `Option` 判空与一个布尔；
  屏幕画布 `gui/canvas.rs` 未改。导出模块代码不会被交互帧调用。
- 单测覆盖：
  - `canvas::export`：token 往返/非法拒绝；
  - `document::export_setting_tests`：DSL 往返、`[views]` 保留、非法诊断；
  - `export::tests`：预设/覆写优先级、活动视图解析、错误分支、PNG 头；
  - `gmk3_app::export::tests`：真实 headless wgpu 离屏渲染、标签像素差异、
    `@2` ppp 生效、PNG 输出；
  - `gui::overview::tests`：无头 egui 总览矩阵逐步生成全部预览纹理。
- 注意：测试在无可用 wgpu 适配器时会打印跳过信息并返回；GPU 路径需在三端真机
  验证（尤其 wasm/Android 的 map_async 与设备纹理上限）。

## 7. 当前边界（后续可接）

- 已提供导出帧与 `RenderedImage::encode_png()`；当前 UI 消费方是总览预览矩阵。
- 尚未接文件保存/下载对话框（原生保存路径、wasm Blob 下载、Android 分享）：
  平台层只需拿 `export_geometry_view` / `export_geometry_active_view` 的结果编码 PNG 后写出。
