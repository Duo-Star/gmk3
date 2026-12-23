# 谓词方法进入方法表：现状、计数与命名草案

## 1. 结论

- 当前方法表：**145 个注册名 / 131 个独立语义**，谓词方法 **0 个**。
- `b` 类型码已在命名规范中预留（`b` = bool），但尚未落地到
  `GeoKind` / `GeoObject` / `ArgValue`。
- 计算内核 `src/pakoo_forest/geo` 现有公开 bool 谓词 **67 个**
  （按 `GeoObject` 对应几何类型的公开方法计）。
  - 若把 `ConicClass::is_real()` 这个枚举辅助方法也算入：68 个。
  - 另有 `pakoo_forest::calc` 数值层谓词 20 个（`Complex` / `Vec3C` /
    `Mat3C` / `Cov3C`），不属于几何对象方法，暂不计入。
- `Dot::is_on_line` 与 `Line::contains` 是同一关系（点在线上）的两个方向入口；
  入方法表时只保留一个规范名。因此去重后候选方法为 **66 个**。
- 另：`monkey::GeoObject::is_zero()` 是 IR 层统一包装，内核里
  `Ddot` / `Qdot` / `DXLine` 没有同名方法；若希望所有 10 种类型都提供
  `b_zero_*`，需再补 3 个方法（候选变成 69 个，或按需只补这 3 个）。

### 按类型统计（原始 67 个）

| 类型 | 类型码 | 数量 | 方法 |
|---|---|---:|---|
| Dot | `d` | 8 | is_on_line, is_collinear, is_zero, is_at_infinity, is_real, is_all_real, is_finite, approx_eq |
| Line | `l` | 9 | contains, is_pall, is_vert, is_zero, is_at_infinity, is_real, is_all_real, is_finite, approx_eq |
| Conic | `c` | 17 | contains, is_tangent_line, is_line, is_xline, is_dot, is_zero, is_symmetric, is_real, is_all_real, is_finite, is_degenerate, is_circle, approx_eq, is_generalized_circle, is_generalized_line, circle_orthogonal, conic_are_conjugate_directions |
| Ddot | `dd` | 5 | is_finite, is_real, is_all_real, contains, approx_eq |
| Qdot | `qd` | 3 | is_real, is_all_real, approx_eq |
| XLine | `x` | 5 | is_finite, is_real, is_all_real, is_zero, approx_eq |
| DXLine | `dx` | 4 | is_finite, is_real, is_all_real, approx_eq |
| Tdot | `td` | 5 | is_finite, is_real, is_all_real, is_zero, approx_eq |
| TLine | `tl` | 5 | is_finite, is_real, is_all_real, is_zero, approx_eq |
| Tcir | `tc` | 6 | is_generalized_circles, is_finite, is_real, is_all_real, is_zero, approx_eq |
| **合计** | | **67** | 去重后 66 个规范谓词方法 |

## 2. 方法名设计

### 2.1 基本格式

沿用现有方法名规范 `<输出类型码...>_<动词>_<参数类型码...>`：

```text
b_<谓词动词>_<输入类型码组成>
```

- 输出类型码固定为 `b`，所以所有谓词方法都以 `b_` 开头；
  这也满足现有测试 `method_names_match_signatures` 的
  `name.starts_with("b_")` 与参数码后缀约束。
- 参数类型码顺序 = DSL 参数槽顺序：
  - 一元性质：`b_<性质>_<类型>`，如 `b_finite_c`；
  - 二元关系：`b_<关系>_<主语类型>_<参照类型>`，如 `b_on_d_l`；
  - 三元共线：`b_col_d_d_d`；
  - 同类型对称关系重复写两次类型码，如 `b_eq_d_d`、`b_par_l_l`。
- 二元关系统一“**主语/被测对象在前，参照对象在后**”：
  - 点在线上：`b_on_d_l`（点在前、线在后）；
  - 点在曲线上：`b_on_d_c`；
  - 点在骈点中：`b_in_d_dd`；
  - 直线与曲线相切：`b_tang_l_c`（线在前、曲线在后）；
  - 两方向关于曲线共轭：`b_conjdir_c_l_l`（曲线在前）。
- 不保留 `is_` 前缀：`b_` 已经表示谓词，直接用性质/关系动词，
  例如 `b_zero_l`、`b_real_d`、`b_circle_c`。
- 类型码沿用现有：`d` 点、`l` 线、`c` 曲线、`dd` 骈点、`qd` 合点、
  `x` 叉线、`dx` 骈叉线、`td` 汆点、`tl` 汆线、`tc` 汆圆；
  `f` 实数、`b` bool。

### 2.2 动词表（首批约定）

| 动词 | 含义 | 内核来源示例 |
|---|---|---|
| `zero` | 是否零对象 | `is_zero` |
| `inf` | 是否在无穷远 | `is_at_infinity` |
| `real` | 是否射影实（允许整体复相位） | `is_real` |
| `allreal` | 是否严格实（全部系数原样为实） | `is_all_real` |
| `finite` | 是否有限（无 NaN/∞） | `is_finite` |
| `eq` | 射影/近似相等 | `approx_eq` |
| `symm` | 二次型矩阵对称（低层性质） | `Conic::is_symmetric` |
| `on` | 点在对象上（关联） | `Dot::is_on_line` / `Line::contains` / `Conic::contains` |
| `in` | 点属于集合型对象 | `Ddot::contains` |
| `col` | 三点共线 | `Dot::is_collinear` |
| `par` | 两线平行 | `Line::is_pall` |
| `perp` | 两线垂直 | `Line::is_vert` |
| `tang` | 直线与曲线相切 | `Conic::is_tangent_line` |
| `line` | 退化曲线为二重直线（秩 1） | `Conic::is_line` |
| `xline` | 退化曲线为两条相异直线（秩 2） | `Conic::is_xline` |
| `dot` | 退化曲线为单点/点圆 | `Conic::is_dot` |
| `deg` | 曲线退化 | `Conic::is_degenerate` |
| `circle` | 非退化圆 | `Conic::is_circle` |
| `gencircle` | 广义圆空间成员 | `is_generalized_circle` |
| `genline` | 广义圆意义下的直线 | `is_generalized_line` |
| `gencircles` | 三成员都是广义圆 | `Tcir::is_generalized_circles` |
| `orth` | 两广义圆正交 | `Conic::circle_orthogonal` |
| `conjdir` | 两方向关于曲线共轭 | `Conic::conic_are_conjugate_directions` |

### 2.3 容差参数

内核谓词大多接受 `eps: f64`。首批建议：

- 方法表内置统一固定容差 `PRED_EPS = 1e-9`，方法名**不带** `_f`，
  DSL 形如 `b_on_d_l p l`，避免每个谓词都必须额外写容差参数；
- 基本状态谓词（`zero` / `inf` / `real` / `allreal` / `finite` / `symm`）
  本身没有容差参数；
- 若以后需要自定义容差，可追加带尾缀 `_f` 的显式版本，如
  `b_on_d_l_f d l eps`。仍符合“输出码_动词_参数码”的规则，
  不会与固定容差版本冲突。

## 3. 全量候选谓词与命名

> 下表按类型列出原始 67 个公开谓词；“拟用方法名”中合并了唯一重复项。
> 标注「暂缓」的是低层实现细节，是否进入 DSL 方法表可再定。

### 3.1 Dot（8）

| 内核方法 | 拟用方法名 | 说明 |
|---|---|---|
| `Dot::is_on_line(self, l)` | `b_on_d_l` | 点是否在线上；与 `Line::contains` 合并 |
| `Dot::is_collinear(self, p0, p1)` | `b_col_d_d_d` | 三点共线 |
| `Dot::is_zero()` | `b_zero_d` | 是否零对象 |
| `Dot::is_at_infinity()` | `b_inf_d` | 是否无穷远点 |
| `Dot::is_real()` | `b_real_d` | 是否射影实 |
| `Dot::is_all_real()` | `b_allreal_d` | 是否严格实 |
| `Dot::is_finite()` | `b_finite_d` | 是否有限 |
| `Dot::approx_eq(other)` | `b_eq_d_d` | 两（无序）点近似相等 |

### 3.2 Line（9）

| 内核方法 | 拟用方法名 | 说明 |
|---|---|---|
| `Line::contains(self, p)` | —（同 `b_on_d_l`） | 与 `Dot::is_on_line` 重复，不单列 |
| `Line::is_pall(self, other)` | `b_par_l_l` | 两线平行 |
| `Line::is_vert(self, other)` | `b_perp_l_l` | 两线垂直 |
| `Line::is_zero()` | `b_zero_l` | 是否零直线 |
| `Line::is_at_infinity()` | `b_inf_l` | 是否无穷远直线 |
| `Line::is_real()` | `b_real_l` | 是否射影实 |
| `Line::is_all_real()` | `b_allreal_l` | 是否严格实 |
| `Line::is_finite()` | `b_finite_l` | 是否有限 |
| `Line::approx_eq(other)` | `b_eq_l_l` | 两线近似相等 |

### 3.3 Conic（17）

| 内核方法 | 拟用方法名 | 说明 |
|---|---|---|
| `Conic::contains(self, p)` | `b_on_d_c` | 点是否在曲线上 |
| `Conic::is_tangent_line(self, l)` | `b_tang_l_c` | 直线是否与曲线相切 |
| `Conic::is_line(self)` | `b_line_c` | 退化曲线是否为二重直线（秩 1） |
| `Conic::is_xline(self)` | `b_xline_c` | 退化曲线是否为两条相异直线（秩 2） |
| `Conic::is_dot(self)` | `b_dot_c` | 退化曲线是否为单点/点圆 |
| `Conic::is_zero()` | `b_zero_c` | 是否零曲线 |
| `Conic::is_symmetric()` | `b_symm_c` | 矩阵对称（低层实现性质，建议暂缓） |
| `Conic::is_real()` | `b_real_c` | 是否射影实 |
| `Conic::is_all_real()` | `b_allreal_c` | 是否严格实 |
| `Conic::is_finite()` | `b_finite_c` | 是否有限 |
| `Conic::is_degenerate(self, eps)` | `b_deg_c` | 是否退化（秩 < 3） |
| `Conic::is_circle(self, eps)` | `b_circle_c` | 是否非退化圆 |
| `Conic::approx_eq(other)` | `b_eq_c_c` | 两曲线射影近似相等 |
| `Conic::is_generalized_circle(self, eps)` | `b_gencircle_c` | 是否广义圆空间成员 |
| `Conic::is_generalized_line(self, eps)` | `b_genline_c` | 是否广义圆意义下的直线 |
| `Conic::circle_orthogonal(self, other, eps)` | `b_orth_c_c` | 两广义圆是否正交 |
| `Conic::conic_are_conjugate_directions(self, l1, l2, eps)` | `b_conjdir_c_l_l` | 两线方向关于曲线是否共轭 |

### 3.4 Ddot（5）

| 内核方法 | 拟用方法名 | 说明 |
|---|---|---|
| `Ddot::is_finite()` | `b_finite_dd` | 是否有限 |
| `Ddot::is_real()` | `b_real_dd` | 是否射影实 |
| `Ddot::is_all_real()` | `b_allreal_dd` | 是否严格实 |
| `Ddot::contains(self, d)` | `b_in_d_dd` | 点是否属于骈点（两分点之一） |
| `Ddot::approx_eq(other)` | `b_eq_dd_dd` | 两无序骈点近似相等 |

### 3.5 Qdot（3）

| 内核方法 | 拟用方法名 | 说明 |
|---|---|---|
| `Qdot::is_real()` | `b_real_qd` | 是否射影实 |
| `Qdot::is_all_real()` | `b_allreal_qd` | 是否严格实 |
| `Qdot::approx_eq(other)` | `b_eq_qd_qd` | 两合点近似相等 |

### 3.6 XLine（5）

| 内核方法 | 拟用方法名 | 说明 |
|---|---|---|
| `XLine::is_finite()` | `b_finite_x` | 是否有限 |
| `XLine::is_real()` | `b_real_x` | 是否射影实 |
| `XLine::is_all_real()` | `b_allreal_x` | 是否严格实 |
| `XLine::is_zero()` | `b_zero_x` | 是否零叉线 |
| `XLine::approx_eq(other)` | `b_eq_x_x` | 两叉线近似相等 |

### 3.7 DXLine（4）

| 内核方法 | 拟用方法名 | 说明 |
|---|---|---|
| `DXLine::is_finite()` | `b_finite_dx` | 是否有限 |
| `DXLine::is_real()` | `b_real_dx` | 是否射影实 |
| `DXLine::is_all_real()` | `b_allreal_dx` | 是否严格实 |
| `DXLine::approx_eq(other)` | `b_eq_dx_dx` | 两骈叉线近似相等 |

### 3.8 Tdot（5）

| 内核方法 | 拟用方法名 | 说明 |
|---|---|---|
| `Tdot::is_finite()` | `b_finite_td` | 是否有限 |
| `Tdot::is_real()` | `b_real_td` | 是否射影实 |
| `Tdot::is_all_real()` | `b_allreal_td` | 是否严格实 |
| `Tdot::is_zero()` | `b_zero_td` | 是否零汆点 |
| `Tdot::approx_eq(other)` | `b_eq_td_td` | 两汆点近似相等 |

### 3.9 TLine（5）

| 内核方法 | 拟用方法名 | 说明 |
|---|---|---|
| `TLine::is_finite()` | `b_finite_tl` | 是否有限 |
| `TLine::is_real()` | `b_real_tl` | 是否射影实 |
| `TLine::is_all_real()` | `b_allreal_tl` | 是否严格实 |
| `TLine::is_zero()` | `b_zero_tl` | 是否零汆线 |
| `TLine::approx_eq(other)` | `b_eq_tl_tl` | 两汆线近似相等 |

### 3.10 Tcir（6）

| 内核方法 | 拟用方法名 | 说明 |
|---|---|---|
| `Tcir::is_generalized_circles(self, eps)` | `b_gencircles_tc` | 三成员是否都属于广义圆 |
| `Tcir::is_finite()` | `b_finite_tc` | 是否有限 |
| `Tcir::is_real()` | `b_real_tc` | 是否射影实 |
| `Tcir::is_all_real()` | `b_allreal_tc` | 是否严格实 |
| `Tcir::is_zero()` | `b_zero_tc` | 是否含零成员 |
| `Tcir::approx_eq(other)` | `b_eq_tc_tc` | 两无序三圆近似相等 |

## 4. 首批优先级建议

1. **几何关系/类型谓词（高优先，最适合 DSL）**：
   `b_on_d_l`、`b_on_d_c`、`b_in_d_dd`、`b_col_d_d_d`、
   `b_par_l_l`、`b_perp_l_l`、`b_tang_l_c`、`b_deg_c`、
   `b_circle_c`、`b_line_c`、`b_xline_c`、`b_dot_c`、
   `b_gencircle_c`、`b_genline_c`、`b_gencircles_tc`、
   `b_orth_c_c`、`b_conjdir_c_l_l`。
2. **常用对象状态**：`b_eq_*`、`b_zero_*`、`b_real_*`、`b_finite_*`、
   `b_inf_d/l`。
3. **可暂缓或按需暴露**：`b_symm_c`、`b_allreal_*`（偏内核表示细节）；
   如需统一 `b_zero_*` 覆盖 10 种类型，可额外补 `b_zero_dd`、
   `b_zero_qd`、`b_zero_dx`。

## 5. 布尔类型落地提示（后续实现时）

- 命名层：`GeoKind` 增加 `Bool`，`code() == "b"`，并同步
  `COUNT` / `index` / `from_code` / `name_prefix`（自动名可用 `b1` 等）。
- 值层：`GeoObject` / `ArgValue` / JSON 输出 / 序列化需要能携带 bool；
  当前 `Arg` 只有 `Lit(f64)`，谓词若只作为输出则先不急着加 bool 字面量。
- 绘制/拾取：bool 对象不是几何图形，画布跳过，对象列表/telescope 用
  `true/false` 文本 chip；`StyleSpec::default_for` 需为 Bool 定义默认值。
- 方法求值：每个谓词 `eval` 调用对应内核方法并返回 `GeoObject::Bool(...)`；
  容差先使用统一的 `PRED_EPS`。
