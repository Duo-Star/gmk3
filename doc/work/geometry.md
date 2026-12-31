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
   骈点 ↔ 交叉直线、汆点 ↔ 汆线、合点 ↔ 一对交叉直线。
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
| 汆点 `Tdot` | 三个点（三角形） | 重心/外心/垂心/内心、外接圆 |
| 合点 `Qdot` | 四个点（完全四点形） | 由两对骈点按约定配对 |
| 交叉直线 `XLine` | `{l, m}` 无序对 | 骈点的连线、圆锥曲线的切线对等 |
| 汆线 `TLine` | 三条直线（三线形） | 汆点的三边、任意三线结构 |
| 汆圆 `Tcir` | 三个圆（三个 Conic） | 三旁切圆、任意三圆整体；圆心现算 |
| 骈叉线 `DXLine` | `{XLine, XLine}` | 准线、渐近线等四线结构 |

- 所有坐标是 `f64` 复数（`Vec3C` / `Mat3C` / `Cov3C`）。
- 内置常量（`monkey::CONSTANTS`，统一带 `!` 后缀，与用户标识符无歧义）：
  - `XA!`：x 轴直线；
  - `YA!`：y 轴直线；
  - `INF!`：无穷远直线；
  - `I!`、`J!`：两个虚圆点。
- 全局时间符号 `T!`（`Arg::Time`）：只能用于 `f` 参数，解算时由
  `Monkey::solve_at(time)` 注入；`solve()` 等价于 `solve_at(0.0)`。
- 动画由全局时间参数 `T!` 直接驱动：给定任意时间值都能直接代入无环 SSA 构造图求值，
  时间定位为 O(1)（单次求值仍为 O(构造语句数)），无需时间轴状态机或逐帧累积；
  全函数构造与无环依赖使 DSL 图灵不完备，求值必然停机（预期终止）。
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
| `qd` | Qdot | 合点 | **QuDot** |
| `x` | XLine | 交叉直线 | **CrossLine** |
| `dx` | DXLine | 骈叉线 | **DuCrossLine** |
| `td` | Tdot | 汆点 | **TriDot** |
| `tl` | TLine | 汆线 | **TriLine** |
| `tc` | Tcir | 汆圆 | **TriCircle** |
| `b` | Bool | 布尔 | Boolean |

其中 Bool 是谓词方法的输出值，不是画布几何对象（不绘制、不参与画布拾取）。
操作栏自动命名前缀：`d1` / `l1` / `c1` / `dd1` / `q1` / `x1` / `dx1` /
`td1` / `tl1` / `tc1` / `b1`（取最小可用编号，删除后可复用）。

## 4. DSL

### 4.1 `.gmk3` 文件结构

```gmk3
// gmk3 0.0.5
// 标题（可选）
// 副标题（可选）
// 注解第一行
// 注解第二行

[document]
active=sheet2
action_bar=off
object_list=off
properties=off

[geometry]
d1 : d_xyz_f_f_f 0 0 1
...

[views]
active 0
view mode=projective name="主视图" center=0,0 ...

[geometry sheet2]
d1 : d_xyz_f_f_f 2 2 1
...

[views sheet2]
active 1
view mode=compact ...
```

规则：

- 首行 `// gmk3 0.0.5` 是版本头。纯几何解析容忍缺失，但 `.gmk3` 文档按 0.0.5 处理。
- **`[geometry ...]` 严格必填**。`[geometry]` 等价于 `[geometry main]`；
  `[geometry 名字]` 定义其他几何图表。名字是标识符（Unicode 字母/下划线开头），
  同一文件内唯一。每个几何图表拥有独立的 `Monkey` 与独立的视图集合，对象名可跨图表重复。
- **视图分区按名字归属到几何图表**：`[views]` 等价于 `[views main]`；
  `[views 名字]` 定义该几何图表的视图列表。每个名字最多一个 `[views ...]`，
  且必须出现在对应的 `[geometry ...]` 之后。
- 版本头之后、第一个分区头之前是文件头（preamble）：
  - 第一个注释 → `Document.title`；
  - 第二个注释 → `Document.subtitle`；
  - 第三个及之后的注释 → 合并成 `Document.content`（注释之间用换行连接）；
  - 标题 / 副标题单行化：换行和连续空白折叠成一个空格；内容保留换行；
  - 空注释不计入槽位；该区域出现非注释代码行是错误。
- 文件头是**三个有序槽位**：标题 → 副标题 → 内容；三者可以独立存在，
  总览页均可分别点击编辑。
- 导出写到最后一个非空槽；前面为空的槽写空 `//` 占位注释，
  例如只有注解时导出 `//`、`//`、注解三行，保证往返解析槽位不错位。
- 标题/副标题/内容为空时的「未命名 / 无副标题 / 无注解」只是 UI 占位，
  不写入文件。
- `[document]` 可选、最多一次、必须在所有 `[geometry ...]` 之前，内容为：
  - `active=<几何名>`：文件打开时的当前图表，省略时默认第一个几何图表；
  - `action_bar=off` / `object_list=off` / `properties=off`：桌面端操作栏 / 对象栏 /
    属性栏的隐藏偏好（`on|off`，也兼容 `true|false`、`1|0`；省略即显示）。
    仅非默认（隐藏）项写出；三栏都显示时整个 `[document]` 可省略。
    面板显隐是纯界面偏好，不进撤销历史（历史恢复时保留当前值）。
- `[views ...]` 的每一行：

  ```text
  view mode=projective|compact|complex name="标签标题" ...
  ```

  - 不再写 `geometry=`：视图归属由所在 `[views 名字]` 分区决定。
  - `name=` 是标签页标题，不是几何名。
  - `mode` / `center` / `half_height` / `radius` / `proj` / `n` / `e1` /
    `roll` / `grid` / `axes` / `ticks` / `horizon` 是视图字段。
    复仿射视图（`mode=complex`，兼容别名 `complex_affine`）另用
    `xre=c,h` / `yre=c,h` / `xim=c,h` / `yim=c,h` 记录四轴中心与半宽，
    `rot=九个数` 记录局部坐标到屏幕的正交旋转矩阵（行优先，投影用前两行）；
    `mode=complex` 默认 `grid=off axes=1 ticks=1 horizon=0`。
    其中 `grid` 为五选一：`off`（空白，平面视图默认）、`major`（主要网格）、
    `full`（主要和次要网格，压缩视图默认）、`dots`（点状网格，每个点都是主要网格交点）、
    `triangle`（正三角网格）。`horizon=1|0` 控制「显示灭线」：平面视图为平面无穷远直线，
    压缩视图为圆盘内的旧无穷远线 `q_z = 0`（实线，与平面视图灭线一致）；压缩视图圆盘边界（新无穷远）永远高亮显示，
    不再有单独开关，旧 `old_inf=` 字段已移除。平面视图默认显示设置为
    `grid=off axes=0 ticks=0 horizon=1`；压缩视图默认保持
    `grid=full axes=1 ticks=1 horizon=1`；
    可选导出预设 `image=WxH@scale`（最终像素尺寸 @ pixels_per_point）与
    `export_theme=gruvbox-night|gruvbox-day|atom-night|atom-day` 只影响导出图，
    非法值报 `InvalidExportSetting`；详见 [export.md](export.md)。
  - `active <下标>` 是该图表内视图列表的当前下标。
- **不变量：每个几何图表至少一个视图。** 缺失 `[views ...]` 或空块时自动补
  默认平面视图；`active none` 不再合法。
- 导出时 `main` 写成 `[geometry]`，其他写成 `[geometry 名字]`；
  `active=<名>` 仅当当前图表不是第一个时写出；唯一且为默认的平面视图省略
  整个 `[views ...]` 分区。`include_views=false` 仍导出全部几何图表，只是不带
  任何 `[views ...]`。

### 4.1.1 复仿射视图（三面复点）

- 复仿射坐标 `X = x/z`, `Y = y/z`；`z=0` 的无穷远复点不绘制。
- 三个投影面是正方体相邻三个面（局部坐标 `(u,v,w) ∈ [0,1]^3`）：
  实面 `X_re-Y_re`（`w=0`）、X 复面 `X_re-X_im`（`v=0`）、Y 复面 `Y_re-Y_im`（`u=1`）。
  因此 `X_im` 与 `Y_im` 都沿纵深 `w`，彼此平行、错开一个棱长；旋转绕正方体中心。
- 实点/实对象只画在实面（实直线/圆锥曲线、实点、实骈点/合点/汆点按既有展开规则）；
  非实点类（点、骈点、合点、汆点）的每个有限复分点按 `ComplexAffine::from_dot`
  计算四分量，虚点绘制在三个面的投影；本版不把非实直线/曲线绘制到另两个面。
- 选中虚点时在对象颜色下画面内垂线：实面向共享边作垂线，再在 X/Y 复面内从共享边
  垂足连到对应投影（各面内沿坐标轴方向）。
- 交互：拖动正方体投影轮廓外旋转框架；实面拖动平移 `X_re/Y_re`（同步共享轴）、
  滚轮按平面视图方式以鼠标为中心缩放；X/Y 复面只能沿各自虚轴平移，滚轮只以鼠标
  所在虚分量为中心缩放该虚轴。本轮不复仿射视图不支持点拖拽。
- 三面网格/坐标轴/刻度/点/文字标签均由 `view::complex::ComplexCamera` 与
  `canvas::prepare` 的复仿射路径投影到现有 2D 管线；导出、总览与 CLI 共用。

### 4.1.2 行语法

```
<名字>... : <方法名> <实参>... [# <属性>...] [注释]
```

- 单输出也必须写 `:`；多输出方法写多个名字，例如：
  `d1 d2 : d_d_ins_c_l c l`
- `#` 之后是属性 token，顺序任意，未识别 token 静默忽略，同域后者覆盖。
- 支持 `//` 行注释、`/* ... */` 跨行块注释、整行 `#` 注释；
  注释可以独占构造行之间，也可以放在语句/属性之后的行末。
- 实参：实数字面量（`-1.5`、`2e-3`）、`T!`（仅 `f` 参数）、名字引用、内置常量（带 `!`）。
  `f` 参数也接受输出为实数（`GeoKind::Float`）的对象引用；`T!` 用于几何对象槽会报类型不符。
- 只能引用之前的语句（无前向引用、无环）。

几何分区内部的注释仍进入 `Monkey` 的语句 trivia（`StmtNotes`），
导出时保留，并可在对象列表展示/编辑；完整设计见 [comments.md](comments.md)。
文件头注释只属于文件，不挂到语句。

### 4.1.2 分区诊断

- 缺少 `[geometry]`；
- 非法 / 重复几何名；
- `[document]` 重复或出现在 `[geometry ...]` 之后；
- 重复 `[views 名字]`；
- `[views 名字]` 出现在对应 `[geometry ...]` 之前（或引用不存在的图表）；
- 第一个分区头之前出现代码；
- `[document] active=` 引用不存在的几何图表；
- 视图 `mode=` 无效；
- `active` 视图下标无效（含 `none`）。

### 4.2 方法名规范

```
<输出类型码...>_<动词>_<参数类型码...>
```

例：

- `d_xy_f_f`：仿射自由点（两个实数，保留在方法表中兼容旧文档）；
- `d_xyz_f_f_f`：由齐次坐标 `(x:y:z)` 直接构造点（UI 自由点默认生成此方法，有限点 `z=1`，灭线吸附点 `z=0`）；
- `l_abc_f_f_f`：由直线系数 `a·x+b·y+c·z=0` 直接构造直线；
- `c_mat_f_f_f_f_f_f_f_f_f`：由行优先 3×3 实矩阵构造圆锥曲线（自动对称化）；
- `d_meet_l_l`：两线交点；
- `x_polar_c_dd`：骈点极线（输出交叉直线）；
- `d_d_ins_c_l`：圆锥曲线与直线的两个交点（多输出两个点）。

实际方法以 `monkey/method.rs` 的 `METHODS` 为准，共 **246** 个注册名、
**232** 个独立语义：其中 **134** 个构造方法、**24** 个 `f_*` 实数（f64）方法、
**74** 个 `b_*` 谓词与布尔运算方法（输出 Bool，见 §4.5），另有 14 组同义/参数顺序变体（13 组实参顺序变体，
以及 `dx_pair_x_x`/`dx_x2_x_x` 一组完全同义名），
与原命令语义相同，只改变实参顺序或历史命名，使操作顺序与命令顺序一致。
维基为每个独立语义生成一个方法条目，变体在条目内列出。
三个反演方法统一为“对象在前、圆在后”：
`d_invert_d_c(点, 圆)`、`c_invert_l_c(直线, 圆)`、`c_invert_c_c(曲线, 圆)`。
旧的圆在前版本 `d_invert_c_d` / `c_invert_c_l` 已移除。
六个对称方法统一为“对象在前、中心/轴在后”：
`d_symm_d_d(点, 点)`、`d_symm_d_l(点, 直线)`、`l_symm_l_d(直线, 点)`、
`l_symm_l_l(直线, 直线)`、`c_symm_c_d(曲线, 点)`、`c_symm_c_l(曲线, 直线)`。
内核用齐次矩阵 `H` 变换：点 `H x`、直线 `H⁻ᵀ l`、曲线 `H⁻ᵀ Q H⁻¹`；
直线/曲线用伴随矩阵代替真逆，退化输入（中心在无穷远、轴为无穷远/零直线）
自然传播成零或退化对象，不做回退。

消骈 `d_dissocExcl_dd_d(骈点, 点)`：从骈点中排除离已知点较近的分点，
输出较远的那个分点（等距时固定排除第一个）；内核实现见
`pakoo_forest/geo/d_dot/dissoc.rs`。

复生量构造：
`dd_mid_d_dd(点, 骈点)`（点与骈点两分点各自的中点）、
`x_perp_dd_l` / `x_par_dd_l(骈点, 直线)`（两分点分别作垂线 / 平行线，交于无穷远）、
`d_polar_l_c(直线, 曲线)`（直线的极点 `Q⁻¹l ∝ adj(Q)l`）、
`dd_polar_x_c(交叉直线, 曲线)`（两条直线的极点组成骈点）、
`qd_ins_x_c(交叉直线, 曲线)`（两条成员直线分别与曲线交于骈点，
两个骈点组成合点；每个骈点的两个单点位于交叉直线同一支上）、
`x_d3_d_d_d(点, 点, 点)`（第一点为中心，第二、三点各在一条成员直线上，
构成交叉直线）。
内核实现分别在 `d_dot/d_dot.rs`、`conic/conic.rs`、`x_line.rs`。

汆点与汆线（`t_dot/`、`t_line/`）是 2/3/4 对偶阶梯的中间层：
`td_d_d_d(点, 点, 点)` 构造汆点，`tl_l_l_l(线, 线, 线)` 构造汆线；
`tl_sides_td` / `td_vertices_tl` 在两型之间互转，
`d_d_d_td` / `l_l_l_tl` 拆出三个顶点 / 三条边。
四心全部用射影一阶构造：
- 重心：齐次仿射组合；
- 外心：两条中垂线交点（共线时自然得到法向无穷远点）；
- 垂心：两条高线交点（同上）；
- 内心：`(aA+bB+cC)/(a+b+c)`，`a=|BC|` 等（复三角形取主值分支）；
- 外接圆：过 `A,B,C,I,J` 的二次曲线，共线时退化为“直线 ∪ 无穷远直线”。
内核实现见 `pakoo_forest/geo/t_dot/t_dot.rs`、`t_line/t_line.rs`。

汆圆的古典构造（`t_cir/`）：
- `td_orthic_td` 垂足汆点 = 三顶点到对边的垂足；
- `td_intouch_td` 内切汆点 = 内心到三边的垂足（内切圆三切点）；
- `td_medial_td` 中点汆点 = 三边中点；
- `td_excenters_td` 旁心汆点 = 三个旁心（带符号边长重心坐标）；
- `td_extouch_td` 旁切汆点 = 三个旁切圆与对应边的切点；
- `d_gergonne_td` 热尔冈点、`d_nagel_td` 奈格尔点；
- `c_incircle_td` 内切圆、`tc_excircles_td` 三旁切圆；
- `c_ninepoint_td` 九点圆、`d_ninecenter_td` 九点圆心、`l_euler_td` 欧拉线。
三线内切圆 `c_circle_3l_l_l_l(l1,l2,l3)`：由三线两两交点构成三角形，
再用内心 + 垂足构造唯一内切圆；共线/平行等退化自然传播。

四种混合约束圆锥曲线（全部纯齐次铅笔）：
- `c_conic_4d_tangent_d_d_d_d_d(A,B,C,D,T_A)`：四点 + A 处切线；
- `c_conic_3d_2tangent_d_d_d_d_d(A,B,C,T_A,T_B)`：三点 + 两切线；
- `c_conic_center3_d_d_d_d(O,A,B,C)`：中心 + 曲线上三点；
- `c_conic_4l_contact_l_l_l_l_d(l1..l4,P)`：四切线 + 切点（四点+切线的对偶）。

两点+切线定抛物线：
`c_parab_tangent_d_d_d(A, B, P)` 由两点与切线交点定抛物线，
`c_parab_tangents_d_d_d_d(A, TA, B, TB)` 由两点与两切线点定抛物线。
内核 `conic_from_parabola_tangent` 用铅笔 `Q(λ)=T+λU`，其中
`T=t_A t_Bᵀ+t_B t_Aᵀ`、`U=(A×B)(A×B)ᵀ`；抛物线条件
`Q₀₀Q₁₁−Q₀₁²=0` 对 λ 线性，得到无除法解
`Q = D·T − N·U`（`N=det(T₀₀,T₀₁;T₀₁,T₁₁)`、`D` 为对应双线性配对）。
`A,B,P` 共线时返回零对象；两切线平行时退化为平行线对。

中心+切线定圆锥曲线 `c_conic_center_tangent_d_d_d_d(O, A, T, B)`：
`O` 为中心，`A` 在曲线上且 `AT` 为切线，`B` 为曲线上另一点。
用双切圆锥曲线束：`A' = 2(l∞ᵀA)O − (l∞ᵀO)A`，
`Q = (lᵀB)²·(t t'ᵀ + t' tᵀ) − 2(tᵀB)(t'ᵀB)·(l lᵀ)`，
其中 `l=A×O`、`t=A×T`、`t'=A'×(t×l∞)`；纯叉积/外积/点积，
无除法无开根，输出做 Frobenius 归一化。`B` 可在椭圆/双曲线间连续拖动；
`B` 在直径上退化为二重直径线，`B` 在切线上退化为平行切线对。

汆圆 `Tcir` 存三个 `Conic`（广义圆），中心 / 半径在需要时由
`circle_center()` / `circle_radius()` 现算；`td_centers_tc` 得到圆心汆点，
`d_radcenter_tc` 得到三圆根心，`tc_c_c_c` / `c_c_c_tc` 构造 / 拆出三圆。
`tc_c_c_c` 不校验成员是否为圆，按广义圆使用。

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
| `atom` `wind` `breeze` `red` `sun` `amber` `ube` `cyan` `forest` `navy` `sky` `witch` `cherry` `wood` | 色板（`wind` / `breeze` 依次弱于 `atom`，常用于辅助线） |
| `solid` `dashed` `dotted` `hollow` | 线型 |
| `1.25` 等正实数 | 粗细乘子 |
| `visual` / `hidden` | 可见 / 隐藏 |
| `label_visible` / `label_hidden` | 名字标签开关 |
| `draggable` / `fixed` | 点类可拖动 / 固定 |

属性 token 是保留字，不能作对象名。

布尔对象只保留信息、颜色、注释相关设置；属性栏不显示线型、粗细、可见性、
标签和拖动等几何样式控件，DSL 中的风格 token 仍按统一规则解析/往返。

### 4.4 诊断

解析器一次返回全部独立诊断，而不是遇错即停；失败定义的输出会登记为
解析期 `Poisoned` 占位，避免下游引用产生 `UnknownName` 连锁刷屏。
占位只存在于 `parse_geometry` 的局部符号表中，不写入 `Monkey` IR：

- 方法签名已知时保留输出类型，后续仍可发现真实的独立类型错误；
- 方法未知时类型未知，仅阻断名字引用连锁，不猜测类型；
- 合法程序解析结果与运行时行为不变；任何诊断仍使整个解析返回 `Err`。

### 4.5 谓词方法（Bool）

- 命名固定为 `b_<谓词>_<参数类型码...>`，`b` 是 Bool 的输出类型码；
- 参数顺序采用“主语/被测对象在前，参照对象在后”，如
  `b_on_d_l`（点在线上）、`b_on_d_c`（点在曲线上）、`b_tang_l_c`
  （线与曲线相切）、`b_conjdir_c_l_l`（共轭方向）；
- 内核谓词保留 `eps` 参数，方法表统一使用固定容差 `PRED_EPS = 1e-9`；
  基本状态谓词（zero / inf / real / allreal / finite / symm）无容差；
- 当前共 74 个 `b_*` 方法：66 个几何谓词覆盖对象状态与近似相等、点在线上/曲线上/骈点中、
  三点共线、平行/垂直、切线、退化类型（二重直线/两线/单点/退化）、
  圆/广义圆/广义直线、两圆正交、共轭方向；8 个布尔运算为
  `b_not_b`（非）、`b_and_b_b`（与）、`b_or_b_b`（或）、`b_xor_b_b`（异或）、
  `b_nand_b_b`（与非）、`b_nor_b_b`（或非）、`b_xnor_b_b`（同或）、
  `b_implies_b_b`（蕴含）（完整列表见维基「谓词方法」分类）；
- 几何谓词进入对象上下文的「谓词」分类操作栏；选中 Bool 对象时进入「逻辑」分类，
  显示上述布尔运算（二元运算绑定当前布尔为左操作数，再从对象列表点选右操作数）；
  Bool 值本身不进入画布绘制/拾取；对象列表 telescope 图标显示大号 **T** / **F**，
  类型简写为「布尔 / Bool」；
- 谓词方法的 `eval` 与内核源码片段进入共享方法目录和维基条目。

`Diagnostic` 存：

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

## 6. 场景构建与绘制

`scene::build_into(&mut SceneFrame, &SceneInput)` 把解算结果、视图与瞬时表现态
派生为可绘制/可查询的场景帧（只读 `Monkey`，不写回 IR）：

- 跳过 `is_zero()`、`!is_real()`、`!style.visible`；
- `SceneInput.state: &ViewState` 决定高亮/正常/淡化；`previews: &[GeoObject]`
  作为待定构造的幽灵预览追加在正式图元之后（无标签、不可拾取）；
- 复合类型展开：
  - `XLine` → 两条直线；
  - `DXLine` → 四条直线；
  - `Qdot` → 四个点；
  - `Ddot` → 两个点；
  - `Tdot` → 三个点 / `TLine` → 三条线 / `Tcir` → 三条曲线；
- `StyleSpec + FrameStyle.dark` 解析为 `scene::style` 的 `DotStyle/LineStyle/ConicStyle/DdotStyle`；
- 选中/高亮：直线/曲线先画一条宽×5 的光晕，再画本体；
- 选中/高亮的骈点带 GMK2 风格动态波浪：`Ddot` 一条，`Qdot`（一对骈点）两条，`Tdot`（三个点）三条边互连；
  世界仿射坐标按 `û = rot90(v)/|v|`、`env=t(1-t)` 采样，并对点距 `|v|` 做双曲饱和：
  `amp_len = 10·|v|/(|v|+10)`、`cycles = 5·|v|/(|v|+5·TAU/10)`；
  `wave(t) = p2 + t·v + û·sin(TAU·cycles·t + 2.5·time)·0.18·amp_len·env`。
  小距离保持 GMK2 的线性增长，远距离振幅（峰幅上限 0.45）与周期数（上限 5）逐渐饱和；
  投影到 NDC 后以主笔画（2.5×粗细倍率）+ 同色低透明度 4×光晕绘制；采样至少 96 段、
  按每波周期 ≥24 点自适应（上限 512），并用共享顶点的连续三角带挤出避免拐点缝隙；
  跨越灭线断开，无穷远/非有限端点跳过；仅在场景/渲染阶段生成，不进 IR；
- 标签在 `scene::labels` 中生成 `CanvasLabel`（刻度/轴名 + 对象名），追加到
  `SceneFrame.labels`；目前对象标签**只画点**（`GeoObject::Dot`），
  直线/曲线的 `label_visible` 状态可切换但尚未绘制标签（已知待办）；
- `canvas::prepare::prepare_draw_data(&SceneFrame, &ViewData, &FrameStyle, ...)`
  再按 `ViewProjection` 投影/截断挤出/生成 GPU 实例；渲染层不接触 `Monkey`/`StyleSpec`。

## 7. 拾取与场景查询

`scene::query::pick(monkey, view, viewport_pt, pos_ndc, mask)`（以及
`snap_point`、`world_at_ndc`、`nearest_on_line/conic`、`kinds_present`）：

- 全部在投影后的 NDC 空间用像素距离计算，天然兼容 `Mat33` 视角变形；
- 点类命中半径：视觉半径 ×1.5，最小 8pt；
- 线类：线宽 + 8.5pt；
- 优先级：点/骈点/合点 > 线/曲线（点在线/曲线上时优先点）；
- 跳过零/非实/不可见；
- `mask`（`Option<KindMask>`）只让允许类型参与，实现"点穿"；
- 吸附与绘制共用 `view::grid` 的网格模式/步长/三角相位，空白不吸附、
  点状只吸附交点、正三角吸附三角格点；
- `actions/point.rs` 只负责工具优先级与写回 IR，不再自己计算投影距离。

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
- `monkey/solve.rs`：纯解算、样例几何与内核一致、零/虚对象；
- `scene/build.rs` / `scene/query.rs`：复合类型绘制、选中光晕、标签、拾取优先级、
  极小齐次尺度、压缩视图；
- `monkey/mod.rs`：自动命名、删除级联、解算缓存失效、构造解释；
- `pakoo_forest/geo/*`：各几何构造的数学性质（共轭、极线、焦点、准线等）。
