# 几何内核与 DSL

## 1. 几何哲学

gmk3 的世界不是"欧氏平面 + 一些例外"，而是：

> **复射影平面 `CP²` 上的齐次坐标几何，加上无穷远直线与两个虚圆点。**

由此得到几个根本选择：

1. **无边界情况**：平行线在无穷远相交；圆是过虚圆点的圆锥曲线；
   切线、焦点、准线、渐近线都由统一的射影构造给出。
2. **全函数**：构造永远有结果。重合、退化、复对象、无穷远对象都是合法结果，
   只是不绘制/不拾取。几何层没有 `Result`、没有"构造失败"。
3. **对偶是结构性的**：点 ↔ 直线、圆锥曲线 ↔ 对偶圆锥曲线、
   骈点 ↔ 交叉直线、四点形 ↔ 一对交叉直线。
   不是两种算法，而是同一个线性代数的两种读法。
4. **复生量是一等公民**：直线与圆锥曲线的两个交点是一个 **骈点**（DuDot），
   不拆成两个会随视图跳变/消失的名字。虚交点照样存在，
   只是 `is_real()` 为假、默认不画。
5. **没有"对象消失"**：隐藏、退化、虚对象仍然是 IR 里的对象；
   下游构造可以继续引用它们。只有绘制/拾取会跳过。

可参考根目录 `README.md` 的"为什么选择 GMK3"和 `doc/k.md` 的动机随笔。

## 2. 射影表示

| 对象 | 表示 | 说明 |
|---|---|---|
| 点 `Dot` | 3 维复齐次向量 `p` | `(x:y:z)`；`z=0` 为无穷远点 |
| 直线 `Line` | 3 维复协变向量 `l` | `a x + b y + c = 0`；点在线上的条件 `l·p=0` |
| 圆锥曲线 `Conic` | 3×3 复对称矩阵 `Q` | 点满足 `pᵀ Q p = 0`；对偶曲线用 `Q⁻¹` |
| 骈点 `Ddot` | `{p, q}` 无序对 | 直线∩曲线、焦点对、两圆交点等 |
| 四点形 `Qdot` | 四个点（完全四点形） | 由两对骈点按约定配对 |
| 交叉直线 `XLine` | `{l, m}` 无序对 | 骈点的连线、圆锥曲线的切线对等 |
| 骈叉线 `DXLine` | `{XLine, XLine}` | 准线、渐近线等四线结构 |

- 所有坐标是 `f64` 复数（`Vec3C` / `Mat3C` / `Cov3C`）。
- 内置常量（`monkey::CONSTANTS`）：
  - `XA`：x 轴直线；
  - `YA`：y 轴直线；
  - `INF`：无穷远直线；
  - `I`、`J`：两个虚圆点。
- 零对象：所有分量为零的齐次对象（例如重合点连线）。
  它是"退化构造"的合法结果；`is_zero()` 为真，不绘制、不拾取，
  但可以被下游继续引用。

## 3. 类型与命名

`GeoKind`：

| 码 | 类型 | 中文 | 英文（UI） |
|---|---|---|---|
| `d` | Dot | 点 | Dot |
| `l` | Line | 直线 | Line |
| `c` | Conic | 圆锥曲线 | Conic |
| `dd` | Ddot | 骈点 | **DuDot** |
| `qd` | Qdot | 四点形 | **QuDot** |
| `x` | XLine | 交叉直线 | **CrossLine** |
| `dx` | DXLine | 骈叉线 | **DuCrossLine** |

操作栏自动命名前缀：`d1` / `l1` / `c1` / `dd1` / `q1` / `x1` / `dx1`
（取最小可用编号，删除后可复用）。

## 4. DSL

### 4.1 `.gmk3` 文件结构

```gmk3
// gmk3 0.0.5
// 标题（可选）
// 副标题（可选）
// 注解第一行
// 注解第二行

[geometry]
d1 : d_xy_f_f 0 0
...

[geometry sheet2]
d1 : d_xy_f_f 2 2
...

[views]
active 0
view geometry=main mode=projective name="主视图" center=0,0 ...
view geometry=sheet2 mode=compact ...
```

规则：

- 首行 `// gmk3 0.0.5` 是版本头。纯几何解析容忍缺失，但 `.gmk3` 文档按 0.0.5 处理。
- **`[geometry ...]` 严格必填**。`[geometry]` 等价于 `[geometry main]`；
  `[geometry 名字]` 定义其他几何图表。名字是标识符（Unicode 字母/下划线开头），
  同一文件内唯一。每个几何图表拥有独立的 `Monkey`，对象名可跨图表重复。
- 所有 `[geometry ...]` 必须写在 `[views]` 之前；`[views]` 最多出现一次。
- 版本头之后、第一个分区头之前是文件头（preamble）：
  - 第一个注释 → `Document.title`；
  - 第二个注释 → `Document.subtitle`；
  - 第三个及之后的注释 → 合并成 `Document.content`（注释之间用换行连接）；
  - 标题 / 副标题单行化：换行和连续空白折叠成一个空格；内容保留换行；
  - 空注释不计入槽位；该区域出现非注释代码行是错误。
- 文件头是**前缀槽位**：标题 → 副标题 → 内容。
  没有标题时不能单独写副标题/内容；没有副标题时不能单独写内容。
  UI 编辑时同样强制这个前缀约束。
- 导出只写非空的前缀槽，不写空注释占位。
- 标题/副标题/内容为空时的「未命名 / 无副标题 / 无注解」只是 UI 占位，
  不写入文件。
- `[views]` 的每一行：

  ```text
  view geometry=<几何名> mode=projective|compact name="标签标题" ...
  ```

  - `geometry=` 指向几何图表；省略时：有 `main` 用 `main`，没有 `main` 但只有
    一个几何图表就用它，否则报错。
  - `name=` 是标签页标题，不是几何名。
  - `mode` / `center` / `half_height` / `radius` / `proj` / `n` / `e1` /
    `roll` / `grid` / `axes` / `ticks` / `horizon` / `old_inf` 与旧版一致。
  - `active <下标>` / `active none` 保持旧语义。
- 没有 `[views]` 分区时，给第一个几何图表生成一个默认平面视图。
- 导出时 `main` 写成 `[geometry]`，其他写成 `[geometry 名字]`；
  `geometry=` 总是写出。`include_views=false` 仍导出全部几何图表，只是不带 `[views]`。

### 4.1.1 行语法

```
<名字>... : <方法名> <实参>... [# <属性>...] [注释]
```

- 单输出也必须写 `:`；多输出方法写多个名字，例如：
  `d1 d2 : d_d_ins_c_l c l`
- `#` 之后是属性 token，顺序任意，未识别 token 静默忽略，同域后者覆盖。
- 支持 `//` 行注释、`/* ... */` 跨行块注释、整行 `#` 注释；
  注释可以独占构造行之间，也可以放在语句/属性之后的行末。
- 实参：实数字面量（`-1.5`、`2e-3`）、名字引用、内置常量。
- 只能引用之前的语句（无前向引用、无环）。

几何分区内部的注释仍进入 `Monkey` 的语句 trivia（`StmtNotes`），
导出时保留，并可在对象列表展示/编辑；完整设计见 [comments.md](comments.md)。
文件头注释只属于文件，不挂到语句。

### 4.1.2 分区诊断

- 缺少 `[geometry]`；
- 非法 / 重复几何名；
- `[geometry ...]` 出现在 `[views]` 之后；
- 重复 `[views]`；
- `[views]` 出现在任何几何分区之前；
- 第一个 `[geometry]` 之前出现代码；
- 视图引用不存在的几何图表；
- 视图省略 / 留空 `geometry=` 且默认几何图表不唯一；
- 视图 `mode=` 无效；
- `active` 视图下标无效。

### 4.2 方法名规范

```
<输出类型码...>_<动词>_<参数类型码...>
```

例：

- `d_xy_f_f`：自由点（两个实数）；
- `d_meet_l_l`：两线交点；
- `x_polar_c_dd`：骈点极线（输出交叉直线）；
- `d_d_ins_c_l`：圆锥曲线与直线的两个交点（多输出两个点）。

实际方法以 `monkey/method.rs` 的 `METHODS` 为准，共 **87** 个。
其中 13 个是 UI 操作顺序变体（如 `l_polar_c_d` 与 `l_polar_d_c`），
与原命令语义相同，只改变实参顺序，使操作顺序与命令顺序一致。
三个反演方法统一为“对象在前、圆在后”：
`d_invert_d_c(点, 圆)`、`c_invert_l_c(直线, 圆)`、`c_invert_c_c(曲线, 圆)`。
旧的圆在前版本 `d_invert_c_d` / `c_invert_c_l` 已移除。
`MethodDef` 同时携带：

- 规范名 `name`；
- 输出类型 `outs`、输入类型 `ins`；
- 中文/英文别名 `alias_zh` / `alias_en`；
- 中文/英文构造解释模板 `explain_zh` / `explain_en`
  （`[out N]` / `[in N]` 占位符）；
- 全函数实现 `eval`。

### 4.3 属性 token

| token | 含义 |
|---|---|
| `atom` `red` `sun` `amber` `ube` `cyan` `forest` `navy` `sky` `witch` `cherry` | 色板 |
| `solid` `dashed` `dotted` `hollow` | 线型 |
| `1.25` 等正实数 | 粗细乘子 |
| `visual` / `hidden` | 可见 / 隐藏 |
| `label_visible` / `label_hidden` | 名字标签开关 |
| `draggable` / `fixed` | 点类可拖动 / 固定 |

属性 token 是保留字，不能作对象名。

### 4.4 诊断

解析器一次返回全部诊断，而不是遇错即停。`Diagnostic` 存：

```rust
pub struct Diagnostic {
    pub line: usize,   // 1 基
    pub col: usize,    // 1 基，按字符
    pub kind: DiagKind // 结构化错误
}
```

`DiagKind` 覆盖：缺冒号、未知方法、输出名字数不符、非法名字、保留字冲突、
重复定义、组内重名、实参个数、需要实数、类型不符、未知名字。

**为什么结构化**：切换界面语言时，已经显示的错误也要立即变成另一种语言。
`Diagnostic::message(lang)` 在渲染时格式化，不把中文句子存进 IR。

## 5. 解算

`Monkey::solve` 是单遍 SSA 执行：

- 按语句顺序求值，写入 `solved: Vec<Solved>`；
- 零对象/虚对象不影响下游；
- 类型错误只能是内部编程错误，`eval` 用 `unreachable!` 防御性下转型；
- 构造无错误分支。

缓存失效：

- 结构变更（add/remove/set_args/import）清空 `solved`；
- 仅样式变更（set_style）不影响几何，不需要重新解算。

## 6. 绘制

`solve::draw_into(monkey, plotter, dark, &ViewState)`：

- 跳过 `is_zero()`、`!is_real()`、`!style.visible`；
- `ViewState` 决定高亮/正常/淡化；
- 复合类型展开：
  - `XLine` → 两条直线；
  - `DXLine` → 四条直线；
  - `Qdot` → 四个点；
  - `Ddot` → 两个点；
- 选中/高亮：直线/曲线先画一条宽×5 的光晕，再画本体；
- 标签目前**只画点**（`collect_labels` 只处理 `GeoObject::Dot`）；
  直线/曲线的 `label_visible` 状态可切换，但尚未绘制标签（已知待办）。

## 7. 拾取

`Monkey::pick` / `pick_filtered`：

- 全部在投影后的 NDC 空间用像素距离计算，天然兼容 `Mat33` 视角变形；
- 点类命中半径：视觉半径 ×1.5，最小 8pt；
- 线类：线宽 + 8.5pt；
- 优先级：点/骈点/四点形 > 线/曲线（点在线/曲线上时优先点）；
- 跳过零/非实/不可见；
- `pick_filtered(mask)` 只让 `KindMask` 内的类型参与，实现"点穿"。

## 8. 圆锥曲线分类

`pakoo_forest/geo/conic/conic_classify.rs` 把圆锥曲线分类为：

- 实/虚/点圆、实/虚椭圆、抛物线、双曲线、等轴双曲线；
- 两条实/复/平行/垂直/交叉直线、二重线、单点、仿射空集等。

分类用于 telescope 名牌的示意图（`gmk3_app/telescope.rs`）。
分类名有中文 `name_zh()`，目前主要用于调试/未来 UI，不在主界面显示。

## 9. 数值约定

- 坐标与矩阵全部 `f64`；基础容差常见为 `1e-12`。
- 齐次矩阵求逆失败回退 `IDENTITY`（只影响视图/退化计算，不抛错）。
- 相机 `proj_matrix` 在倾斜/旋转后会做量级归一化，保持 UI DragValue 范围健康。
- 圆锥曲线判零/判实有内部容差；极端扁椭圆等由分类器处理。
- 所有几何测试用 `approx_eq`（相对/绝对容差）而不是精确相等。

## 10. 测试要点

- `monkey/gmk.rs`：样例解析、往返序列化、错误诊断；
- `monkey/method.rs`：名字唯一、名字与签名码一致、别名/解释非空、
  英文解释无汉字、占位符一致；
- `monkey/solve.rs`：样例几何与内核一致、零/虚对象、复合类型绘制、
  选中光晕、拾取优先级；
- `monkey/mod.rs`：自动命名、删除级联、解算缓存失效、构造解释；
- `pakoo_forest/geo/*`：各几何构造的数学性质（共轭、极线、焦点、准线等）。
