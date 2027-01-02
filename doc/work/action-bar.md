# 操作栏（Action Bar）

## 1. 目标与原则

- 选中一个对象后，操作栏显示"以这个对象为参数"的可选构造；
  未选中（即选中画布）时显示"新建对象"。
- **手排、不自动推导**：核心不计算"某对象有哪些操作"。
  按钮取舍、顺序、分组、大/小、绑定哪个实参槽，全部写在
  `src/gmk3_app/actions/layout.rs` 的静态表里。
- 电脑上是 Office/WPS 式 ribbon；手机上是按标题分组的流式卡片。
- 操作栏按上下文分一级分类：对象上下文为 `关联 / 属性 / 谓词`（默认选中「关联」，无关联操作的上下文回退到「属性」），画布上下文为
  `构造 / 复合对象`（以后增加其他画布分类）；分类入口桌面在操作栏最左侧竖排，竖屏在操作页右上角下拉。
- 构造过程是"选操作 → 再点参数"；可以自动生成需要的点。
- 选中/构造中的高亮只是表现层；`Monkey` 只存几何 IR。

## 2. 模块

```
gmk3_app/actions/
├── mod.rs      ActionManager / Pending / ActionSpec / LiteralFill / Outcome
├── layout.rs   手排布局表 + 合法性与完整性测试
├── point.rs    画布点击 -> 已有点/线上参数点/曲线参数点/灭线或网格自由点
├── pending.rs  待定条（对象列表风格的未完成行）
├── render.rs   桌面 ribbon / 手机列表
└── icon.rs     操作图标（纯矢量）
```

## 3. 布局数据模型

```rust
pub struct Layout { pub groups: &'static [Group] }
pub struct Group { pub title: Text, pub cells: &'static [Cell] }
pub enum Cell { Big(Action), Stack2([Action; 2]) }

pub struct Action {
    pub spec: ActionSpec,
    pub icon: ActIcon,
    pub label: Option<Text>, // None = 用 i18n 短标签/方法别名
}

pub enum ActionSpec {
    Method {
        method: &'static str,       // 方法注册表规范名
        bind: &'static [u8],        // 当前选中对象填入哪些实参槽
        literal: LiteralFill,       // 剩余字面量槽怎么填
    },
    CreatePoint,                    // 点工具（自由点/参数点）
}

pub enum LiteralFill {
    None,
    CanvasPoint,                    // 一次点击填 x,y
    OnLine { slot: u8 },            // 点画布，对绑定的直线取最近参数
    OnCurve { slot: u8 },           // 点画布，对绑定的曲线取最近参数
    Number { defaults: &'static [f64] }, // 待定条内输入数值
}
```

布局选择与一级分类：

```rust
layout::for_selected(monkey.kind_of(selected)) // None = CANVAS
layout::tabs_for(ctx)                          // 当前上下文可用分类
layout::action_tab(ctx, action)                // 操作归属分类
layout::predicate_actions(ctx)                 // 谓词分类按钮（b_* 静态表）
```

上下文：`Canvas` + 10 种几何 `GeoKind` + `Bool`（选中 Bool 时显示「逻辑」分类的布尔运算按钮）。
对象上下文分类规则（测试中强制校验）：

- `属性`：操作使用当前对象作为唯一几何引用，且没有数值/画布字面量参数；
- `关联`：需要其他几何对象，或需要额外数值/画布参数（如 `d_onl_l_f`、
  `d_param_c_f`、`c_circle_cr_d_f` 归入关联而非属性）；
- `谓词`：几何对象的 `b_*` 谓词方法，按上下文类型把当前对象绑定到匹配槽位；
  二元/三元谓词继续走待定条选择其余参数；
- `逻辑`：仅 Bool 上下文，放置 8 个布尔运算（非 / 与 / 或 / 异或 / 蕴含 / 同或 / 与非 / 或非）；
  二元运算选中当前布尔为左操作数，再从对象列表点选另一个布尔；一元「非」直接提交；
- 画布：`复合对象` 只放输出复合类型（Ddot/Qdot/XLine/DXLine/Tdot/TLine/Tcir）的构造，
  其余一般构造放入 `构造`；`every_method_is_reachable` 覆盖含谓词与布尔运算在内的全部方法。

手机忽略 `Cell` 差异，按分组拍平；谓词在桌面使用双列小按钮、手机使用普通 84×64 卡片。

## 4. 状态机

```rust
pub struct ActionManager {
    selected: Option<ObjectId>, // 空闲态唯一选中
    pending: Option<Pending>,   // 构造中
}

struct Pending {
    action: &'static Action,
    method: Option<MethodId>,   // CreatePoint 为 None
    ins: &'static [ParamKind],
    args: Vec<Option<Arg>>,
    filled: Vec<ObjectId>,      // 视觉高亮
    created: Vec<(u8, ObjectId)>, // (槽位, 自动点)；取消 / 退回时逆序删除
    literal: LiteralFill,
    numbers: Vec<(u8, f64)>,    // Number 槽
    names: Vec<Option<String>>, // None = 每帧重新建议的自动名
}
```

`Outcome`：`Ignored / Selected / Armed / Filled / Committed(Vec<ObjectId>)`。

流程：

1. **arm**：解析方法；按 `bind` 把选中对象写入实参槽；初始化数值槽；
   所有槽已满则立即提交（一键操作）。
2. **等待**：`Awaiting` 取第一个空槽：
   - `Ref(kind)`：等待该类型对象；
   - `Literal(fill)`：等待画布点击或数值输入；
   - `Point`：点工具等待画布点击。
3. **填槽**：`pick_object`（列表/严格画布点选）或 `apply_point`
   （点槽/点工具/坐标字面量）。
4. **提交**：`Monkey::add_named` 使用待定条里的名字 + 默认样式；
   清空选中与 pending。未编辑的名字在提交时按当前文档重新建议。
5. **取消**：`cancel` 按创建逆序删除本次自动点，保留锚点选中。
6. **退回**：点击已填对象 chip 或 Backspace，清空该槽及之后的非绑定
   引用槽，并删除对应的自动点；绑定槽不可退回。

## 5. 槽位绑定（bind）

`bind` 是当前选中对象填入的实参槽。示例：

| 操作 | 签名 | 选中点 / 直线 `bind` | 选中曲线 `bind` |
|---|---|---|---|
| 极线 | `l_polar_d_c(Dot, Conic)` / `l_polar_c_d(Conic, Dot)` | `l_polar_d_c`：`[0]`，再点曲线 | `l_polar_c_d`：`[0]`，再点点 |
| 反演点 | `d_invert_d_c(Dot, Conic)` | `[0]`，再点圆 | 不适用（反演点只从点上下文进入） |
| 反演直线 | `c_invert_l_c(Line, Conic)` | `[0]`，再点圆 | 不适用（反演直线只从直线上下文进入） |
| 反演曲线 | `c_invert_c_c(Conic, Conic)` | 不适用 | `[0]`，再点圆 |
| 共轭直径 | `l_conjdiam_l_c(Line, Conic)` / `l_conjdiam_c_l(Conic, Line)` | `l_conjdiam_l_c`：`[0]`，再点曲线 | `l_conjdiam_c_l`：`[0]`，再点线 |
| 切线对 | `x_tangent_d_c(Dot, Conic)` / `x_tangent_c_d(Conic, Dot)` | `x_tangent_d_c`：`[0]`，再点曲线 | `x_tangent_c_d`：`[0]`，再点点 |
| 曲线与直线交点 | `dd_ins_c_l(Conic, Line)` / `dd_ins_l_c(Line, Conic)` | `dd_ins_l_c`：`[0]`，再点曲线 | `dd_ins_c_l`：`[0]`，再点线 |
| 点关于点对称 | `d_symm_d_d(Dot, Dot)` | `[0]`，再点点 | 不适用 |
| 点关于线对称 | `d_symm_d_l(Dot, Line)` | `[0]`，再点线 | 不适用 |
| 线关于点对称 | `l_symm_l_d(Line, Dot)` | `[0]`，再点点 | 不适用 |
| 线关于线对称 | `l_symm_l_l(Line, Line)` | `[0]`，再点线 | 不适用 |
| 曲线关于点对称 | `c_symm_c_d(Conic, Dot)` | 不适用 | `[0]`，再点点 |
| 曲线关于线对称 | `c_symm_c_l(Conic, Line)` | 不适用 | `[0]`，再点线 |
| 消骈 | `d_dissocExcl_dd_d(DuDot, Dot)` | 不适用（骈点上下文） | 不适用 |
| 点与骈点中点对 | `dd_mid_d_dd(Dot, DuDot)` | `[0]`，再点骈点 | 不适用 |
| 骈点各自垂线 | `x_perp_dd_l(DuDot, Line)` | 不适用 | 不适用（骈点上下文 `[0]`，再点线） |
| 骈点各自平行线 | `x_par_dd_l(DuDot, Line)` | 不适用 | 不适用（骈点上下文 `[0]`，再点线） |
| 直线的极点 | `d_polar_l_c(Line, Conic)` | `[0]`，再点曲线 | 不适用 |
| 交叉直线的极点对 | `dd_polar_x_c(XLine, Conic)` | 不适用 | 不适用（交叉直线上下文 `[0]`，再点曲线） |
| 交叉直线与曲线交合点 | `qd_ins_x_c(XLine, Conic)` | 不适用 | 不适用（交叉直线上下文 `[0]`，再点曲线；两支各交出一个骈点） |
| 三点确定交叉直线 | `x_d3_d_d_d(Dot, Dot, Dot)` | `[0]`，再点两个点 | 不适用 |
| 汆点·三点 | `td_d_d_d(Dot, Dot, Dot)` | `[0]`，再点两个点 | 不适用 |
| 汆线·三线 | `tl_l_l_l(Line, Line, Line)` | `[0]`，再点两条线 | 不适用 |
| 汆线的三边 | `tl_sides_td(TriDot)` | 不适用（汆点上下文 `[0]`） | 不适用 |
| 汆点的三顶点 | `td_vertices_tl(TriLine)` | 不适用 | 不适用（汆线上下文 `[0]`） |
| 汆点三顶点拆出 | `d_d_d_td(TriDot)` | 不适用（汆点上下文 `[0]`） | 不适用 |
| 汆线三边拆出 | `l_l_l_tl(TriLine)` | 不适用 | 不适用（汆线上下文 `[0]`） |
| 汆点四心/外接圆 | `d_centroid_td` 等 / `c_circumcircle_td` | 不适用（汆点上下文 `[0]`） | 不适用 |
| 垂足/内切/中点汆点 | `td_orthic_td` / `td_intouch_td` / `td_medial_td` | 不适用（汆点上下文 `[0]`） | 不适用 |
| 旁心/旁切点汆点 | `td_excenters_td` / `td_extouch_td` | 不适用（汆点上下文 `[0]`） | 不适用 |
| 热尔冈/奈格尔点 | `d_gergonne_td` / `d_nagel_td` | 不适用（汆点上下文 `[0]`） | 不适用 |
| 内切圆/三旁切圆 | `c_incircle_td` / `tc_excircles_td` | 不适用（汆点上下文 `[0]`） | 不适用 |
| 九点圆/九点圆心/欧拉线 | `c_ninepoint_td` / `d_ninecenter_td` / `l_euler_td` | 不适用（汆点上下文 `[0]`） | 不适用 |
| 三圆心 | `td_centers_tc(TriCircle)` | 不适用（汆圆上下文 `[0]`） | 不适用 |
| 三圆拆出 | `c_c_c_tc(TriCircle)` | 不适用（汆圆上下文 `[0]`） | 不适用 |
| 三圆根心 | `d_radcenter_tc(TriCircle)` | 不适用（汆圆上下文 `[0]`） | 不适用 |
| 汆圆·三圆 | `tc_c_c_c(Conic, Conic, Conic)` | 不适用 | 曲线上下文 `[0]`，再点两个曲线 |
| 三线内切圆 | `c_circle_3l_l_l_l(Line, Line, Line)` | 画布上下文 `[]`，依次点三条直线 | 不适用 |
| 中心+切线定曲线 | `c_conic_center_tangent_d_d_d_d(Dot, Dot, Dot, Dot)` | 画布上下文 `[]`，依次点中心、A、T、B | 不适用 |
| 两点+切线交点定抛物线 | `c_parab_tangent_d_d_d(Dot, Dot, Dot)` | 画布上下文 `[]`，依次点 A、B、P | 不适用 |

`c_parab_tangents_d_d_d_d` 保留在方法表，但画布操作栏不显示按钮。
| 四点+切线点定曲线 | `c_conic_4d_tangent_d_d_d_d_d(Dot×5)` | 画布上下文 `[]`，依次点 A、B、C、D、TA | 不适用 |
| 三点+两切线点定曲线 | `c_conic_3d_2tangent_d_d_d_d_d(Dot×5)` | 画布上下文 `[]`，依次点 A、B、C、TA、TB | 不适用 |
| 中心+三点定曲线 | `c_conic_center3_d_d_d_d(Dot×4)` | 画布上下文 `[]`，依次点 O、A、B、C | 不适用 |
| 四切线+切点定曲线 | `c_conic_4l_contact_l_l_l_l_d(Line×4, Dot)` | 画布上下文 `[]`，依次点四条切线、切点 | 不适用 |

**同一个方法可以在不同上下文出现，bind 不同**；布局校验会检查
`bind` 槽类型必须等于上下文类型。

## 6. 点获取（PointAcquirer）

`actions/point::resolve` 的优先级：

```
1. 已有点（`scene::query::pick(..., Some(KindMask::of(Dot)))`）
2. 线 / 曲线上的参数点
   - Line  -> d_onl_l_f(line, t)
   - Conic -> d_param_c_f(conic, θ)  # 外层弧度角度，求值时 tan θ 转发到内核 t
3. 显示灭线时且指针靠近灭线 -> 齐次自由点 d_xyz_f_f_f(x, y, 0)
4. 空白处 -> 网格吸附自由点 d_xyz_f_f_f(x, y, 1)
```

- 命中半径/优先级与 `scene::query::pick` 一致（逻辑 pt）。
- 灭线吸附仅在视图开启「显示灭线」时生效，阈值 10pt（优先于网格吸附）：
  - 平面视图：灭线在 NDC 为直线，取指针到直线的垂足并逆投影为世界齐次方向 `[x:y:0]`；
  - 压缩视图：灭线为球面赤道 `q.z=0` 在圆盘上的曲线，采样 + 黄金分割求最近点；
  - 吸附到的无穷远方向按最大分量归一并写入 `d_xyz_f_f_f x y 0`；拖拽自由点同样支持
    灭线吸附与从无穷远点拖回有限点（`z=1`）。
- 网格吸附与拖拽共用 `scene::query::snap_point` 与 `view::grid::major_grid_step`，显示哪种网格就
  自动吸附哪种（无独立开关）：空白不吸附；主要/主要+次要网格按轴吸附到最近主要
  网格线；点状网格只吸附到最近主要网格交点（不吸附单独横/竖线）；正三角网格吸附到
  最近的正三角格点（阈值均为主网格步长的 0.2 倍）。
- 平面/压缩视图 UI 自由点统一生成 `d_xyz_f_f_f`；复仿射视图自由点使用
  `d_cxyz_f_f_f_f_f_f`（六个实分量 `x_re,x_im,y_re,y_im,z_re,z_im`）：
  - 实面点击一次完成实点（虚部为 0，`z=(1,0)`）；
  - 或在 X/Y 两个复面各点击一次：首面点击以虚影暂存，悬停另一复面显示合成预览虚影，
    第二面点击后合并生成复点；顺序可交换，同面重复点击更新暂存，实面点击清除暂存；
  - 各面按该面网格规则吸附；点工具与构造中等待点参数共用同一套流程；
  旧文档中的 `d_xy_f_f` 仍可解析、求解与拖拽（保持两参数写回），但不再由界面创建。
- 圆锥曲线参数统一走 `monkey/conic_param.rs`：外层保存/显示弧度角 `θ`（规范到 `[0, π)`），
  求值时经 `tan θ` 转发到内核射影参数 `t`；`tan` 周期 π 是预期行为。直线仍用线性参数 `t`。
- 线上 / 曲线上自动生成的参数点继承来源对象的色板颜色（自由点用默认色）。
- **自动生成的点是真实对象**，立即入 IR；命名走 `Monkey::add`。
- 取消构造时按创建逆序删除（它们总在文档末尾，不会移动锚点 ID）。
- 提交后这些点保留，参与后续构造。
- `CreatePoint` 是点工具：点击空白/线/曲线，分别生成自由点/参数点。

## 7. 数值字面量

`LiteralFill::Number { defaults }` 用于：

- 圆心 + 半径（`c_circle_cr_d_f`）；
- 焦点 + 准线 + 离心率（`c_conic_fde_d_l_f`）；
- 六系数圆锥曲线（`c_quad_f_f_f_f_f_f`）。

数值槽在待定条里直接显示为可拖动 / 键入的实数 chip，与对象列表的实数
chip 同源。默认值在开始构造时就已就绪；所有槽就绪后底部出现「构造」，
点击后写入实参并提交。

实数显示与编辑口径：

- 对象列表 / 只读 chip：四舍五入保留最多 3 位小数，去掉尾随零
  （`2.000 -> 2`）；`|x| >= 1e5` 或 3 位小数会变成 `0` 的非零值使用科学记数法，
  尾数最多 1 位小数并去尾零（`3.1e5`、`1e5`、`4e-4`）；`-0.0` 显示为 `0`。
- 对象列表编辑弹框与待定条进入文本编辑态时显示完整 f64 最短往返文本
  （如 `1.7976931348623157e308`），不改动原值；确认后解析回完整 f64。
- 存储与 DSL 导出始终使用完整精度最短往返文本，只有 UI 显示做 3 位压缩。

## 8. 视觉筛选（置灰）

**不给对象存 bool**。每帧从 pending 槽派生 `KindMask`：

| 等待 | 画布 focus | 对象列表 focus |
|---|---|---|
| `Ref(Dot)` | `{Dot, Line, Conic}` | `{Dot}` |
| `Ref(Line)` | `{Line}` | `{Line}` |
| `Ref(Conic)` | `{Conic}` | `{Conic}` |
| 其他复合类型 | 对应类型 | 对应类型 |
| 字面量 / 点工具 | `None`（不淡化） | `KindMask::NONE`（全灰） |

- 画布：`scene::build_into(..., &ViewState)` → `Emphasis::Dimmed` 降低 alpha；
- 列表：`TelescopeSpec.dimmed`；
- 拾取：`scene::query::pick(monkey, view, ..., Some(mask))` 只命中允许类型（可点穿）。
- 锚点/已填参数永远高亮，优先于淡化。
- 等待非点对象参数时，画布把鼠标贴近的候选对象写入 `ViewState::hovered`，
  同样按 `Highlighted` 渲染；候选由 `ActionManager::hover_candidate` 用与点击
  相同的 `scene::query::pick(..., Some(mask))` 解析，列表不参与悬停高亮。
- 只剩最后一个参数（或数值槽均已默认就绪）时，`ActionManager::pending_preview`
  把唯一缺槽的实时预览值代入 `MethodDef::eval` 求值，得到临时预览 `GeoObject`，
  作为 `SceneInput.previews` 传给 `scene::build_into`，以幽灵样式（约 55% 不透明度、
  无标签、不可拾取）追加到场景帧；不进入 `Monkey` / 对象列表 / 历史。
- 好处：单一事实源、无失效、O(1) 位测试、画布/列表可有不同可用集合。

### 实数操作栏

选中实数（`GeoKind::Float`，f64）对象后，操作栏只有「实数」分类（桌面左列 /
竖屏分类 chip）。布局有两组：

- **运算**：`f_add`、`f_sub` 为大按钮；`f_mul/f_div`、`f_pow/f_neg`、
  `f_min/f_max`、`f_hypot/f_atan2` 为小按钮（Stack2）。
- **函数**：`f_sin`、`f_cos` 为大按钮；`f_tan/f_atan`、`f_asin/f_acos`、
  `f_sqrt/f_exp`、`f_ln/f_abs`、`f_sgn/f_round`、`f_floor/f_ceil` 为小按钮。

一元函数绑定当前实数一键提交；二元运算绑定当前实数到首槽，另一实数槽默认 `1`
（可改数字、`T!`，或在对象列表点选另一个实数变量）。所有按钮图标是运行时绘制的
短数学标记（`+ - * / ^ sin cos ...`），不复用几何图标。

## 9. 渲染

### 桌面 ribbon

- 顶栏只放应用菜单，不放操作分类入口。
- `act_bar` 最左侧是固定宽度分类选择区：标签直角无圆角、无间隙、贴分类区外沿，
  单个标签高度固定按 3 个分类计算（画布只有 2 个分类时仍用同样单项高度，不拉伸），
  不带指示条；选中半透明主题色底 + 主题色文字，未选中淡化，悬停浅底。
  右侧竖分割线贯穿操作栏全高（上下触边），隔开操作按钮区。
- ribbon 顶部留 4px 边距；大按钮图标与文字间隙收紧 2px。
- 选中对象切换导致分类不可用时回退到该上下文首个分类；构造中固定到 armed 操作所属分类并禁用切换。
- 操作按钮区只渲染当前分类：大按钮 64×64（图标 22 + 10px 标签；标签底边与按钮底边留白对齐）。
- `Stack2` 两个小按钮 **96×29**（横向 1.5×），合计高度约 64；只命中一个分类时提升为大按钮。
- 分组横排，组间固定高度竖线；组名 10px 弱化文字在底部。
- 只启用横向滚动：指针在 ribbon 内时滚轮横向滚动。
- 不可用操作置灰；armed 操作为主色实心高亮、图标与文字改用反色（on-primary），悬停叠加轻微反色状态层；busy 时只有 armed 可点（再点取消）。

### 按钮提示

- 每个操作按钮的 tooltip 两行：第一行方法别名，第二行原始指令名
  （如「点关于点对称」/ `d_symm_d_d`）。

### 手机

- 忽略 Big/Stack2，按组标题 + `horizontal_wrapped` 84×64 卡片（图标在上，文字贴底留白对齐）；组与组之间留 14px 上下空隙。
- sheet 顶部固定高度单行头槽（32）：空闲且位于操作 tab 时，左侧显示 16px 深色上下文标题
  （画布为「构造」/ Construct，选中对象为「对「直线 l1」」/ `For "Line l1"`），
  右侧同一行水平铺开全部可用分类的紧凑 M3 filter chips（高 30、字号 13、左右内边距 12；
  选中项 `secondary_container` 底且无对勾，未选中 Outlined 描边，间距 6，右对齐保持原顺序，
  外边距 2）；无可用分类时隐藏。
- 构造中同一头槽改为待定区，标题与分类按钮隐藏（二选一、高度相同）；点击操作后
  sheet 不自动收起（用户可自己收）。

### 待定条

对象列表风格的“未完成行”：

```text
桌面：
[l1 ✎]              l_join_d_d
极线 : [● c1 圆锥曲线] [＋ 点]
                                      构造

竖屏（单行）：
[l1 ✎] 极线 : [● c1 圆锥曲线] [＋ 点]      l_join_d_d  取消
```

- 第一行：每个输出一个名字输入框，默认自动名；非法 / 重名时红色下划线，
  不能提交。多输出就是多个名字框。右上角显示小号等宽下划线方法名，
  可点击打开官网对应维基页（`https://geomky.cloud/wiki/<方法名>/`）。
  竖屏端在方法名右侧放置同样式的下划线「取消」文字按钮；桌面端无取消按钮。
  方法构造不再显示「选择一点 / 选择一条直线」等对象选择提示；仅无方法名的
  点工具显示需求提示。
- 第二行：`方法别名 : 参数槽`。已填对象槽是实心 telescope；未填对象槽是与
  telescope 同布局的 `Atom` 占位 chip（空心反色图标 = 该类型固定典型样貌，
  如圆锥曲线为倾斜椭圆；名称位置显示类型短名如「曲线」，不显示右上角
  类型简写，不可点击；当前槽加一圈淡化的 `Atom` 色外环）；数值槽是可编辑的
  实数 chip。非对象提示槽（在线上取点 / 曲线上取点）仍用虚线框；点工具的
  画布取点槽按当前鼠标预览解析实时显示最终参数：自由点/网格吸附/灭线吸附为三个
  x、y、z 齐次实数 chip（有限点 `z=1`，灭线吸附 `z=0`）；
  吸附直线/曲线为来源对象 telescope + 参数实数 chip（直线为线性参数 t，曲线为角度 θ）；
  吸附已有点为该点
  telescope；无悬停显示 `— —` 占位。点工具行首标签同步显示 `点 / 直线上点 / 曲线上点`，
  不再显示「在画布上点击」占位。
- 点击已填对象 chip 退回该步；绑定槽不可退回；Backspace 同上。
- 所有槽就绪后出现「构造」；数值默认值也算就绪。
- 桌面：画布右上角浮动卡片（圆角 8）；不显示取消按钮，构造中用 `Esc` 取消。
- 手机：sheet 顶部固定高度单行头槽（操作/对象/属性），总高 32；输出名称之后紧接
  「方法别名 : 参数槽」（左对齐，参数槽不换行、在剩余宽度内横向滚动），
  「构造」、方法名链接与取消均在右侧（取消为同风格下划线文字按钮）。
- 取消会回滚本次自动点。

### 对象列表实数

对象列表里的实数 chip 是只读的；点击弹出输入框，Enter / 确定写回，
Esc / 取消关闭。编辑通过 `Monkey::set_args` 生效，不改变当前几何选中。

## 10. 如何加/调操作

1. 在 `layout.rs` 的对应 `Layout` 里加行：
   ```rust
   big(m("l_join_d_d", &[0]), ActIcon::JoinLine),
   small(m("d_mid_d_d", &[0]), ActIcon::Midpoint),
   Cell::Stack2([small(...), small(...)]),
   ```
   - `m` 普通方法；`on_line`/`on_curve` 画布取参数；`num` 数值槽。
2. 需要新短标签：在 `i18n.rs` 的 `texts!` 加 `Text` 项，并在
   `action_label` 里映射方法名；否则回退到方法别名。
3. 需要新图标：在 `actions/icon.rs` 加 `ActIcon` 变体 + 画法。
   图标一律用归一化坐标 `[-1, 1]²`（`IconPen`）纯矢量绘制，随主题着色；
   含义相同的方法在不同上下文复用同一语义图标，画布操作则一操作一图标，
   从输入点/切线/焦点/渐近线等实际构造关系出发生成位置，避免机械对称或特殊点。
   改图标后可跑 `canvas_icons_are_unique` 检查画布图标无重复、无 `Generic`。
4. 跑测试：
   - `layouts_are_valid`：方法名、bind 槽、类型、字面量、分组重复；
   - `every_method_is_reachable`：注册表每个方法至少出现一次
     （UI 自由点由 CreatePoint 生成 `d_xyz_f_f_f`；`d_xy_f_f` 保留方法表并隐藏按钮）；
   - `canvas_icons_are_unique`：画布每个操作都有独立专用图标。
5. 新增方法时，记得同时补 `alias_zh/en`、`explain_zh/en`，否则测试失败。

## 11. 不变式与测试

- 构造前最多一个选中。
- 构造中不改变选中；参数高亮是 `ViewState`，不写 IR。
- 完成后清空选中与 armed。
- 自动点名 = `d1/l1/c1/dd1/q1/x1/dx1`，最小可用编号。
- 取消回滚自动点；提交保留自动点。
- 布局完整性/合法性测试是 CI 的安全网。

关键测试文件：

- `actions/mod.rs`：状态机、点槽、极线方向、一键操作、取消回滚、数值槽、筛选；
- `actions/point.rs`：点获取优先级、完整点击流程、线上参数点；
- `actions/layout.rs`：布局合法性、方法覆盖、画布图标唯一性；
- `actions/render.rs`：ribbon headless smoke + 高度；
- `actions/pending.rs`：待定条名字 / 槽位 / 退回头less smoke。

## 12. 已知留白

- 数值槽的交互还比较基础（多值只显示 DragValue，没有单位/字段名）。
- 直线/曲线标签尚未绘制。
- 图标目前是统一风格的纯矢量线稿；其他上下文的部分旧图标仍在逐步替换为语义图标。
- 待定条名字目前只能手动输入，没有“恢复自动名”按钮。
- 数值槽还没有字段名 / 单位。
- 没有结果脉冲、没有 ghost 预览、没有 undo（设计决定/暂缓）。
