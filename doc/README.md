# gmk3 / GeoMKY 3 开发文档

> 维护中的项目参考文档。目标：无论上下文多长、是否经历模型/对话压缩，
> 人、AI 或第三方都能从这里准确恢复"这个项目是什么、为什么这样做、代码在哪、怎么改"。

最后更新：2026-12-05

## 项目一句话

**gmk3（GeoMKY 3）是一个基于复齐次坐标与射影几何的交互式几何构造 /
可视化软件。** 它不是几何定理证明器（那是后续 GMK 4 的目标），而是：

- 用一套文本 DSL 表达几何构造；
- 用射影自由视角把构造画出来；
- 所有几何构造在射影意义下是**全函数**，没有"这里会失败/消失"的错误分支；
- 把"点对、四点形、线对"等复生量作为一等对象，而不是把它们拆成会跳变的名字。

在线版本：<https://gmk3.mduo.cloud/>

## 文档阅读顺序

| 文档 | 内容 | 适合谁 |
|---|---|---|
| [architecture.md](architecture.md) | 分层、模块、数据流、不变量、扩展点 | 所有开发者 |
| [geometry.md](geometry.md) | 射影几何模型、复生量、DSL、方法表、解算/绘制/拾取 | 想改几何内核的人 |
| [ui-ux.md](ui-ux.md) | 主题、字体、桌面/手机布局、组件、交互、快捷键、i18n | 想改界面的人 |
| [action-bar.md](action-bar.md) | 操作栏架构、手排布局表、构造状态机、点获取、待定条 | 想加/调操作的人 |
| [workflow.md](workflow.md) | 构建、测试、三端、示例、发布、常见坑 | 每天开发的人 |
| [decisions.md](decisions.md) | 关键设计决策与理由（ADR 风格） | 想理解"为什么"的人 |
| [glossary.md](glossary.md) | 中英术语、DSL 类型码、文件地图 | 查词的人 |
| [ai-context.md](ai-context.md) | 上下文压缩后的高密度交接单 | AI / 新接手者 |

`doc/` 下另有历史/个人笔记，**不是维护中的规范**，只作为研究背景：

- `bubo.md`：复生对象、方法表的早期整理；
- `x.md`：中心 + 共轭直径确定圆锥曲线等讨论；
- `k.md`：与 GeoGebra 的对比、项目动机；
- `c.md`：Cinderella / 射影度量等调研。

## 技术栈

- Rust 2024，`egui` / `eframe` / `egui-wgpu` **0.38**，`wgpu` 30；
- 自定义 Material 3 风格组件 + 自绘 wgpu 画布；
- 桌面（Linux/Windows/macOS）、网页（wasm/Trunk）、Android（NativeActivity + Gradle）；
- 内嵌 Jost 字体；中文兜底在 Android 解析系统 `fonts.xml`，桌面靠系统字体；
- 无第三方 i18n / UI 框架：文案表、组件、菜单都是手写的。

## 当前能力（已完成）

- 射影画布：平移/缩放/倾斜、前视/俯视/侧视/镜像侧视、绕鼠标旋转、主网格吸附；
- DSL ⇄ 图形双向：解析、诊断、序列化、导入/导出、语法高亮编辑器；
- 67 个几何方法；点/线/圆锥曲线/骈点/四点形/交叉直线/一对交叉直线；
- 操作栏：按选中类型手排布局，支持多步构造、自动建点、取消回滚；
- 四主题（Gruvbox/Atom × 亮暗）、中英切换、Jost + CJK 兜底；
- 对象列表 telescope 名牌、颜色/线型/粗细/可见/标签/可拖动属性；
- 示例自动编译期内嵌 + 示例选择弹窗；
- 桌面文件/帮助菜单、GitHub 链接、文档占位面板。

## 快速开始

```bash
cargo run                     # 桌面调试
cargo test                    # 单元测试
trunk serve --open            # 网页调试
trunk build --release         # 网页打包
cargo build --release         # 桌面发布
```

Android 见 [workflow.md](workflow.md) 或 `android/README.md`。

## 最重要的三条不变量

1. **几何是全函数**：任何构造都产出有定义的射影对象；零对象表示退化，
   不写错误分支、不抛几何错误。
2. **DSL 与 UI 共享同一事实源**：`Monkey` 是几何 IR；UI 只是它的前端。
   画布选中、操作栏、构造中的高亮**不属于 IR**。
3. **操作栏布局是手写表**：核心不自动推导"某对象有哪些操作"；
   增删、排序、分组、大/小按钮都在 `src/gmk3_app/actions/layout.rs` 里手调。
