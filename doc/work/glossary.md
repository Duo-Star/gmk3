# 术语表 / 速查

## 1. 几何对象

| 中文 | 英文（UI） | 代码类型 | 说明 |
|---|---|---|---|
| 点 | Dot | `Dot` | 齐次 3 维复向量 |
| 直线 | Line | `Line` | 协变 3 维复向量 |
| 圆锥曲线 | Conic | `Conic` | 3×3 复对称矩阵 |
| 骈点 | **DuDot** | `Ddot` | 无序点对 `{p,q}` |
| 汆点 | **TriDot** | `Tdot` | 无序三点（三角形） |
| 合点（四点形） | **QuDot** | `Qdot` | 完全四点形（四个点） |
| 交叉直线 | **CrossLine** | `XLine` | 无序线对 `{l,m}` |
| 汆线 | **TriLine** | `TLine` | 无序三线（三线形） |
| 汆圆 | **TriCircle** | `Tcir` | 三个圆（三个 Conic） |
| 骈叉线 | **DuCrossLine** | `DXLine` | 一对 CrossLine |
| 布尔 | Boolean | `Bool` | 谓词方法的真假结果（非画布几何对象） |

> 英文类型名是用户指定的固定译名；不要改成 "Pair/Quad" 之类。

## 2. 常用几何词

| 中文 | 英文 | 备注 |
|---|---|---|
| 极线 | polar | `l_polar_d_c` |
| 根轴 | radical axis | `l_radaxis_c_c` |
| 根心 | radical center | `d_radcenter_c_c_c` |
| 共轭 | conjugate | 点/线/曲线 |
| 共轭直径 | conjugate diameter | `l_conjdiam_c_l` |
| 共轭确定椭圆/双曲线 | ellipse/hyperbola by conjugate diameters | 中心 + 两共轭直径端点 |
| 准线 | directrix | 实/复 |
| 渐近线 | asymptote | 交叉直线 |
| 热尔冈点 | Gergonne point | 内切点塞瓦线共点 |
| 奈格尔点 | Nagel point | 旁切点塞瓦线共点 |
| 双切圆锥曲线束 | bitangent pencil of conics | 中心+切线定曲线用 |
| 二次贝塞尔 | quadratic Bézier | 两点+切线定抛物线用 |
| 主轴 | axes | 交叉直线 |
| 反演 | inversion | 点/线/曲线 |
| 对偶 | dual | 曲线 |
| 退化 | degenerate | 退化点/线/交叉直线等 |
| 实 / 虚 | real / imaginary | 复坐标 |
| 无穷远 | infinity | `INF!`、`z=0` |
| 全函数 | total function | 构造永远有结果 |
| 注释/trivia | comment / trivia | 语句的 `above` / `inline` 源码注释 |

## 3. 文档与视图

| 中文 | 英文 | 说明 |
|---|---|---|
| 几何图表 | geometry (chart) | `[geometry]` / `[geometry 名字]`；一个独立 `Monkey` |
| 主几何图表 | main geometry | 无名 `[geometry]`，名为 `main` |
| 文件标题 | title | 版本行后、第一个分区头前的第一个注释 |
| 文件副标题 | subtitle | 第二个文件头注释 |
| 文件注解 | content | 第三个及之后的文件头注释合并 |
| 视图实例 | view | `ViewData { kind, name, ... }`；归属所在图表的 `ViewSet` |
| 视图分区 | views section | `[views]` / `[views 名字]`，紧跟其 `[geometry ...]` |
| 底部图表栏 | chart bar | 贯穿全宽，切换几何图表 + 全局标签页 |
| 全局标签页 | global tab | 总览 / 代码 / AI，与图表切换互斥单选 |
| 活动几何图表 | active geometry | 由 `Document.active_geometry` 下标决定 |
| 视图层 | `view` | 持久视图模型 + 投影/相机/网格数学；不依赖 monkey/scene/canvas |
| 场景层 | `scene` | 每帧从 IR + 视图 + 瞬时表现态派生 `SceneFrame` 与只读查询 |
| 场景帧 | `SceneFrame` | 场景图元缓冲 + `CanvasLabel`；每帧复用，不持久化 |

## 3. DSL 类型码

| 码 | 类型 |
|---|---|
| `d` | Dot |
| `l` | Line |
| `c` | Conic |
| `dd` | Ddot |
| `qd` | Qdot |
| `x` | XLine |
| `dx` | DXLine |
| `td` | Tdot |
| `tl` | TLine |
| `tc` | Tcir |
| `f` | 实数（f64）标量（实数字面量 / `T!` / 输出为 `Float` 的引用） |
| `b` | Bool（谓词结果，非画布几何对象） |

方法名：`<输出码...>_<动词>_<参数码...>`，如 `d_meet_l_l`、`x_polar_c_dd`、
`b_on_d_l`。

## 4. 内置常量

| 名字 | 类型 | 含义 |
|---|---|---|
| `XA!` | Line | x 轴 |
| `YA!` | Line | y 轴 |
| `INF!` | Line | 无穷远直线 |
| `I!` | Dot | 虚圆点之一 |
| `J!` | Dot | 虚圆点之二 |
| `T!` | Float | 全局时间（仅 `f` 参数，动态，不属于 `CONSTANTS`） |

## 5. 属性 token

- 颜色：`atom wind breeze red sun amber ube cyan forest navy sky witch cherry wood`（`wind` / `breeze` 依次弱于 `atom`，常用于辅助线）
- 线型：`solid dashed dotted hollow`
- 粗细：正实数（如 `1.25`）
- 可见：`visual` / `hidden`
- 标签：`label_visible` / `label_hidden`
- 拖动：`draggable` / `fixed`

## 6. 自动命名

| 类型 | 前缀 | 例 |
|---|---|---|
| Dot | `d` | `d1` |
| Line | `l` | `l1` |
| Conic | `c` | `c1` |
| Ddot | `dd` | `dd1` |
| Qdot | `q` | `q1` |
| XLine | `x` | `x1` |
| DXLine | `dx` | `dx1` |
| Tdot | `td` | `td1` |
| TLine | `tl` | `tl1` |
| Tcir | `tc` | `tc1` |
| Bool | `b` | `b1` |

取最小可用编号；删除后可复用；冲突自动跳过。

## 7. 文件地图

| 想知道… | 看 |
|---|---|
| 应用入口 / 面板 / 快捷键 | `src/gmk3_app/app/`（`mod.rs` + `gui/` + `shortcuts.rs`） |
| 四主题 / 画布配色 | `src/gmk3_app/theme.rs`、`gruvbox.rs`、`src/scene/style.rs`、`src/view/theme.rs` |
| 线条风格（ink / normal） | `src/view/line_style.rs`、`src/canvas/shaders.wgsl`、`src/canvas/prepare.rs` |
| 操作栏 / 布局 / 待定条 | `src/gmk3_app/actions/` |
| 图片导出 / 总览预览 / CLI render | `doc/work/export.md`、`src/export/`（`mod.rs` / `png.rs` / `labels.rs`）、`src/bin/gmk3-cli/render.rs` |
| 组件 / 菜单 | `src/gmk3_app/components/` |
| DSL 解析 / 诊断 | `src/monkey/gmk.rs` |
| 方法注册表 | `src/monkey/method.rs` |
| IR / 解算 | `src/monkey/mod.rs`、`src/monkey/solve.rs` |
| 场景构建 / 标签 / 拾取查询 | `src/scene/`（`build.rs` / `labels.rs` / `query.rs` / `frame.rs`） |
| 视图模型 / 投影 / 网格 | `src/view/`（`model.rs` / `projection.rs` / `camera.rs` / `grid.rs` / `export.rs` / `theme.rs`） |
| 场景渲染准备 / wgpu | `src/canvas/prepare.rs`、`src/canvas/renderer.rs`、`src/canvas/gpu.rs`、`shaders.wgsl` |
| 内嵌字体（Jost / IM Fell Great Primer） | `src/canvas/fonts.rs`、`assets/fonts/` |
| 射影计算库 | `src/pakoo_forest/` |
| 中英文案 | `src/i18n.rs`、`src/lang.rs` |
| 示例内嵌 | `build.rs`、`examples/` |
| Android 壳 | `src/android.rs`、`android/` |
| 注释设计 | `doc/comments.md`、`src/monkey/gmk.rs`、`src/monkey/mod.rs` |
| 桌面 CLI / 方法搜索 | `src/bin/gmk3-cli/`、`tests/cli.rs`、`doc/work/cli.md` |
| 方法共享数据 / 目录生成 | `data/methods/`、`data/methods.catalog.json`、`tools/` |
| 官网 / 中文维基 / 嵌入示例 | `site/`、`site/doc/`、`site/wiki-src/` |
| 设计决策 | `doc/decisions.md` |

## 8. 设备 / 布局术语

| 术语 | 含义 |
|---|---|
| ribbon | 桌面顶部横向操作栏 |
| Big / Stack2 | ribbon 的大按钮 / 上下两小按钮 |
| telescope | 对象列表里的对象名牌 |
| pending bar | 构造中的待定条 |
| BottomSheet | 手机底部可拖拽覆盖面板 |
| focus / list focus | 画布/列表的可用类型集合 |
| armed | 已选中操作、等待参数的状态 |
