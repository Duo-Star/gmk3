// src/monkey/mod.rs
//! Monkey：文本驱动几何构造的**主要类**，几何信息的唯一主人。
//!
//! 完整链路都在 Monkey 手中：`.gmk` 文本 ⇄ 中间表示 ⇄ 解算出的实际几何
//! （[`GeoObject`]）⇄ 交给绘图器（canvas）绘制。
//!
//! 每条语句 `名字 方法 实参… [# 属性…]` 固定产出且只产出一个对象；
//! 实参只能引用先前语句（解析器保证），因此程序是一条无环 SSA 构造序列，
//! 单遍解算即收敛。
//!
//! # 无错误约定
//!
//! 几何构造在射影意义下是**全函数**：任何构造都产出有定义的几何对象
//! （可能重合、退化或为零对象）。解算没有错误分支——零对象只是不绘制，
//! 下游构造照常进行（`gmk3` 无分支思想）。
//!
//! # 文件划分
//!
//! - `mod.rs`：Monkey 主类 + 语句与类型系统（[`ObjectId`] / [`Arg`] / [`Stmt`] /
//!   [`GeoKind`] / [`GeoObject`] / 内置常量）+ 全部查询与变更接口；
//! - `theme.rs`：主题配置（[`theme::Palette`] 色板、[`theme::Shape`] 形状、
//!   [`theme::StyleSpec`] 绘图属性 + 属性 token 解析）；
//! - `gmk.rs`：`.gmk` 文本格式的解析与序列化（含诊断）；
//! - `method.rs`：几何方法对接口（方法注册表 + 对接计算库的实现）；
//! - `solve.rs`：按顺序解算中间表示得到几何数据，并把数据与样式提交绘图器。
//!
//! # ID 约定
//!
//! 内存中对象一律以 [`ObjectId`]（`u64`，连续编号）引用：`0..5` 保留给内置常量，
//! 用户语句从 [`FIRST_USER_ID`] 起连续分配，因此「ID − 5 = 语句下标」，
//! 全部热路径查询都是 O(1) 直接下标，无哈希、无字符串比较。
//!
//! 名字只在 `.gmk` 文本与 UI 中出现，解析时即解析为 ID。删除采用
//! **压紧 + 重映射**策略（[`Monkey::remove`]）：语句数组无空洞，保留对象的 ID
//! 重新连续编号、实参引用同步重映射。因此 **ObjectId 不长期有效**：
//! 外部应把 ID 视为"本次操作内有效"的句柄，跨帧 / 跨变更后用名字重新解析。
//!
//! 依赖方向：`canvas ← monkey → pakoo_forest`；`app` / `gmk3_app` 只使用公开 API。

pub mod gmk;
pub mod method;
pub mod solve;
pub mod theme;

use std::collections::HashMap;

use crate::monkey::method::MethodId;
use crate::monkey::solve::Solved;
use crate::pakoo_forest::geo::{Conic, Ddot, Dot, DXLine, Line, Qdot, XLine};

// ---------------------------------------------------------------------------
// 语句与类型系统（语言的核心词汇）
// ---------------------------------------------------------------------------

/// 对象唯一 ID（连续编号；见模块文档「ID 约定」）。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct ObjectId(pub u64);

/// 首个用户对象 ID。
pub const FIRST_USER_ID: u64 = CONSTANTS.len() as u64;

/// 实参：对象引用或实数字面量。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arg {
    /// 引用先前语句或内置常量。
    Id(ObjectId),
    /// 实数字面量（f64）。
    Lit(f64),
}

/// 一条构造语句：`名字 = 方法(实参…)`，附绘图属性。
///
/// 固定形式、单条语句只产出一个对象；实参只允许引用先前语句（由解析器保证），
/// 因此整个程序是一条无环的 SSA 构造序列。
#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub id: ObjectId,
    pub name: String,
    pub method: MethodId,
    pub args: Vec<Arg>,
    /// 绘图属性（可序列化，进 `.gmk`）。
    pub style: theme::StyleSpec,
    /// 选中态：运行时 UI 状态，**不进 `.gmk`**（导入时复位为 `false`）。
    pub selected: bool,
}

/// 几何对象类型（IR 层面）。
///
/// 类型码（方法名 `输出类型_动词_参数类型` 使用）：
/// `d` 点、`l` 直线、`c` 圆锥曲线、`dd` 骈点、`q` 四点形、
/// `xl` 交叉直线、`dxl` 一对交叉直线、`f` 实数字面量（仅作参数类型）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum GeoKind {
    Dot,
    Line,
    Conic,
    Ddot,
    Qdot,
    XLine,
    DXLine,
}

impl GeoKind {
    /// 类型码。
    pub fn code(self) -> &'static str {
        match self {
            GeoKind::Dot => "d",
            GeoKind::Line => "l",
            GeoKind::Conic => "c",
            GeoKind::Ddot => "dd",
            GeoKind::Qdot => "q",
            GeoKind::XLine => "xl",
            GeoKind::DXLine => "dxl",
        }
    }

    /// 由类型码解析。
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "d" => Some(GeoKind::Dot),
            "l" => Some(GeoKind::Line),
            "c" => Some(GeoKind::Conic),
            "dd" => Some(GeoKind::Ddot),
            "q" => Some(GeoKind::Qdot),
            "xl" => Some(GeoKind::XLine),
            "dxl" => Some(GeoKind::DXLine),
            _ => None,
        }
    }

    /// 中文名（用于诊断信息与 UI）。
    pub fn cn(self) -> &'static str {
        match self {
            GeoKind::Dot => "点",
            GeoKind::Line => "直线",
            GeoKind::Conic => "圆锥曲线",
            GeoKind::Ddot => "骈点",
            GeoKind::Qdot => "四点形",
            GeoKind::XLine => "交叉直线",
            GeoKind::DXLine => "一对交叉直线",
        }
    }
}

/// 解算后的几何对象（可绘制，或仅参与构造）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GeoObject {
    Dot(Dot),
    Line(Line),
    Conic(Conic),
    Ddot(Ddot),
    Qdot(Qdot),
    XLine(XLine),
    DXLine(DXLine),
}

impl GeoObject {
    #[inline]
    pub fn kind(&self) -> GeoKind {
        match self {
            GeoObject::Dot(_) => GeoKind::Dot,
            GeoObject::Line(_) => GeoKind::Line,
            GeoObject::Conic(_) => GeoKind::Conic,
            GeoObject::Ddot(_) => GeoKind::Ddot,
            GeoObject::Qdot(_) => GeoKind::Qdot,
            GeoObject::XLine(_) => GeoKind::XLine,
            GeoObject::DXLine(_) => GeoKind::DXLine,
        }
    }

    /// 无效对象（全零）：重合直线的交点、重合点的连线等退化情形。
    #[inline]
    pub fn is_zero(&self) -> bool {
        match self {
            GeoObject::Dot(d) => d.is_zero(),
            GeoObject::Line(l) => l.is_zero(),
            GeoObject::Conic(c) => c.is_zero(),
            GeoObject::Ddot(dd) => dd.p().is_zero() || dd.q().is_zero(),
            GeoObject::Qdot(q) => {
                let (d1, d2) = (q.ddot_1(), q.ddot_2());
                d1.p().is_zero() || d1.q().is_zero() || d2.p().is_zero() || d2.q().is_zero()
            }
            GeoObject::XLine(xl) => xl.is_zero(),
            GeoObject::DXLine(dxl) => dxl.xlm().is_zero() || dxl.xln().is_zero(),
        }
    }
}

/// 内置常量：保留名与预留 `ObjectId` 一一对应（顺序即 ID，勿改动）。
///
/// - `XA` / `YA`：世界坐标轴（`y = 0` / `x = 0`）；
/// - `INF`：无穷远直线 `(0 : 0 : 1)`；
/// - `I` / `J`：两个虚圆点（欧氏度量的绝对）。
pub const CONSTANTS: [(&str, GeoObject); 5] = [
    ("XA", GeoObject::Line(Line::X_AXIS)),
    ("YA", GeoObject::Line(Line::Y_AXIS)),
    ("INF", GeoObject::Line(Line::INF)),
    ("I", GeoObject::Dot(Dot::I)),
    ("J", GeoObject::Dot(Dot::J)),
];

// ---------------------------------------------------------------------------
// Monkey 主类
// ---------------------------------------------------------------------------

/// 被删除对象的记录（供 UI 展示删除清单）。
#[derive(Clone, Debug, PartialEq)]
pub struct RemovedObject {
    pub name: String,
    pub kind: GeoKind,
}

/// Monkey：构造语句序列 + 名字索引 + 解算缓存。几何信息的唯一主人。
#[derive(Clone, Debug)]
pub struct Monkey {
    /// 按构造顺序排列的语句（事实源）。
    stmts: Vec<Stmt>,
    /// 名字 → ID（含内置常量名）。
    names: HashMap<String, ObjectId>,
    /// 下一个可分配的用户对象 ID。
    next_id: u64,
    /// 解算缓存（`solve` 后与 `stmts` 等长；帧内查询用）。
    solved: Vec<Solved>,
}

impl Default for Monkey {
    fn default() -> Self {
        Self::new()
    }
}

impl Monkey {
    /// 空程序：内置常量（`XA YA INF I J`）占用 ID `0..5`，用户对象从 5 起。
    pub fn new() -> Self {
        let mut names = HashMap::with_capacity(16);
        for (i, (name, _)) in CONSTANTS.iter().enumerate() {
            names.insert((*name).to_string(), ObjectId(i as u64));
        }
        Self {
            stmts: Vec::new(),
            names,
            next_id: FIRST_USER_ID,
            solved: Vec::new(),
        }
    }

    // ------------------------------------------------------------------
    // 文本导入导出
    // ------------------------------------------------------------------

    /// 由 `.gmk` 文本构造。
    pub fn from_dsl(text: &str) -> Result<Self, Vec<gmk::Diagnostic>> {
        gmk::parse(text)
    }

    /// 用 `.gmk` 文本整体替换当前程序。
    pub fn import_dsl(&mut self, text: &str) -> Result<(), Vec<gmk::Diagnostic>> {
        let parsed = gmk::parse(text)?;
        *self = parsed;
        Ok(())
    }

    /// 导出为 `.gmk` 文本（含版本头）。
    pub fn export_dsl(&self) -> String {
        gmk::emit(self)
    }

    // ------------------------------------------------------------------
    // 解算与绘制
    // ------------------------------------------------------------------

    /// 解算一帧：顺序执行全部语句，结果缓存在自身。
    pub fn solve(&mut self) {
        solve::solve(self);
    }

    /// 绘制一帧：清空绘图器并提交本帧解算出的几何。
    ///
    /// 必须先调用 [`Monkey::solve`]（否则不提交任何内容）。
    pub fn draw(&self, plotter: &mut crate::canvas::plotter::Plotter, dark: bool) {
        plotter.clear();
        self.draw_into(plotter, dark);
    }

    /// 仅提交几何（不清空绘图器），供外部已清空缓冲的绘图器使用。
    pub fn draw_into(&self, plotter: &mut crate::canvas::plotter::Plotter, dark: bool) {
        solve::draw_into(self, plotter, dark);
    }

    /// 生成对象名标签（本轮仅点），与坐标轴标签合并进同一缓冲。
    pub fn collect_labels(
        &self,
        plotter: &crate::canvas::plotter::Plotter,
        viewport_px: [f32; 2],
        dark: bool,
        out: &mut Vec<crate::canvas::labels::CanvasLabel>,
    ) {
        solve::collect_labels(self, plotter, viewport_px, dark, out);
    }

    // ------------------------------------------------------------------
    // 查询接口（读缓存 / 事实源）
    // ------------------------------------------------------------------

    /// 名字 → ID（含内置常量）。
    pub fn id_of(&self, name: &str) -> Option<ObjectId> {
        self.names.get(name).copied()
    }

    /// ID → 名字（内置常量名或语句名）。
    pub fn name_of(&self, id: ObjectId) -> &str {
        if (id.0 as usize) < CONSTANTS.len() {
            CONSTANTS[id.0 as usize].0
        } else {
            &self.stmts[(id.0 - FIRST_USER_ID) as usize].name
        }
    }

    /// ID → 语句（内置常量返回 `None`）。
    pub fn stmt_of(&self, id: ObjectId) -> Option<&Stmt> {
        if (id.0 as usize) < CONSTANTS.len() {
            return None;
        }
        self.stmts.get((id.0 - FIRST_USER_ID) as usize)
    }

    /// ID → 解算值（几何对象；内置常量总是有效，用户对象须已 `solve`）。
    pub fn value_of(&self, id: ObjectId) -> Option<&GeoObject> {
        if (id.0 as usize) < CONSTANTS.len() {
            return Some(&CONSTANTS[id.0 as usize].1);
        }
        self.solved
            .get((id.0 - FIRST_USER_ID) as usize)
            .map(|s| &s.object)
    }

    /// ID → 绘图属性（内置常量返回 `None`）。
    pub fn style_of(&self, id: ObjectId) -> Option<&theme::StyleSpec> {
        self.stmt_of(id).map(|s| &s.style)
    }

    /// ID → 对象类型。
    pub fn kind_of(&self, id: ObjectId) -> Option<GeoKind> {
        if (id.0 as usize) < CONSTANTS.len() {
            return Some(CONSTANTS[id.0 as usize].1.kind());
        }
        self.stmts
            .get((id.0 - FIRST_USER_ID) as usize)
            .map(|s| s.method.def().out)
    }

    /// 全部语句（对象列表等 UI 直接消费）。
    pub fn stmts(&self) -> &[Stmt] {
        &self.stmts
    }

    /// 语句数量（不含内置常量）。
    pub fn len(&self) -> usize {
        self.stmts.len()
    }

    /// 是否无语句。
    pub fn is_empty(&self) -> bool {
        self.stmts.is_empty()
    }

    /// 直接依赖（实参引用的对象 ID；含内置常量）。
    pub fn dependencies_of(&self, id: ObjectId) -> Vec<ObjectId> {
        self.stmt_of(id)
            .map(|s| {
                s.args
                    .iter()
                    .filter_map(|a| match a {
                        Arg::Id(i) => Some(*i),
                        Arg::Lit(_) => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 直接依赖者（引用该对象的语句 ID，按文档顺序）。
    pub fn dependents_of(&self, id: ObjectId) -> Vec<ObjectId> {
        self.stmts
            .iter()
            .filter(|s| s.args.iter().any(|a| *a == Arg::Id(id)))
            .map(|s| s.id)
            .collect()
    }

    // ------------------------------------------------------------------
    // 变更接口（唯一事实源的编辑入口；变更后解算缓存失效，下一帧重新 solve）
    // ------------------------------------------------------------------

    /// 追加一条语句（构造新对象，放在序列末尾）。
    ///
    /// 名字必须唯一且合法；实参引用需已定义（解析器 / 调用方负责校验）。
    pub fn push(
        &mut self,
        name: String,
        method: MethodId,
        args: Vec<Arg>,
        style: theme::StyleSpec,
    ) -> Result<ObjectId, &'static str> {
        if self.names.contains_key(&name) {
            return Err("名字已存在");
        }
        let id = ObjectId(self.next_id);
        self.next_id += 1;
        self.names.insert(name.clone(), id);
        self.stmts.push(Stmt {
            id,
            name,
            method,
            args,
            style,
            selected: false,
        });
        Ok(id)
    }

    /// 删除对象及其全部（直接/间接）依赖者。
    ///
    /// 采用**压紧 + 重映射**：语句数组无空洞，保留对象的 ID 重新连续编号，
    /// 所有实参引用同步重映射；名字表与 `next_id` 一并重建，解算缓存失效。
    /// 返回按原文档顺序排列的被删对象清单（含级联删除的依赖者），供 UI 展示。
    ///
    /// 注意：因此 **ObjectId 仅在本操作返回前有效**，外部应持名字而非 ID。
    pub fn remove(&mut self, id: ObjectId) -> Result<Vec<RemovedObject>, &'static str> {
        if id.0 < FIRST_USER_ID {
            return Err("内置常量不可删除");
        }
        let idx = (id.0 - FIRST_USER_ID) as usize;
        if idx >= self.stmts.len() {
            return Err("对象不存在");
        }

        // 1. 级联删除集合（依赖闭包，BFS）
        let n = self.stmts.len();
        let mut removed = vec![false; n];
        let mut stack = vec![idx];
        removed[idx] = true;
        while let Some(ri) = stack.pop() {
            let rid = self.stmts[ri].id;
            for (j, s) in self.stmts.iter().enumerate() {
                if !removed[j] && s.args.iter().any(|a| *a == Arg::Id(rid)) {
                    removed[j] = true;
                    stack.push(j);
                }
            }
        }

        // 2. 被删清单（文档序）
        let removed_list: Vec<RemovedObject> = (0..n)
            .filter(|&i| removed[i])
            .map(|i| RemovedObject {
                name: self.stmts[i].name.clone(),
                kind: self.stmts[i].method.def().out,
            })
            .collect();

        // 3. 压紧 + 重映射（保留语句只引用保留语句，映射必命中）
        let mut map: Vec<Option<usize>> = vec![None; n];
        let mut kept: Vec<Stmt> = Vec::with_capacity(n - removed_list.len());
        for i in 0..n {
            if removed[i] {
                continue;
            }
            map[i] = Some(kept.len());
            kept.push(self.stmts[i].clone());
        }
        for s in &mut kept {
            let old_idx = (s.id.0 - FIRST_USER_ID) as usize;
            s.id = ObjectId(FIRST_USER_ID + map[old_idx].unwrap() as u64);
            for a in &mut s.args {
                if let Arg::Id(aid) = a {
                    if aid.0 >= FIRST_USER_ID {
                        let ai = (aid.0 - FIRST_USER_ID) as usize;
                        *a = Arg::Id(ObjectId(
                            FIRST_USER_ID + map[ai].expect("保留语句只引用保留语句") as u64,
                        ));
                    }
                }
            }
        }
        self.stmts = kept;
        self.next_id = FIRST_USER_ID + self.stmts.len() as u64;

        // 4. 重建名字表 + 解算缓存失效
        self.rebuild_names();
        self.solved.clear();
        Ok(removed_list)
    }

    /// 重命名对象（名字必须是合法且未被占用的标识符，且不得是保留字）。
    pub fn rename(&mut self, id: ObjectId, new_name: &str) -> Result<(), &'static str> {
        if id.0 < FIRST_USER_ID {
            return Err("内置常量不可重命名");
        }
        let idx = (id.0 - FIRST_USER_ID) as usize;
        let Some(stmt) = self.stmts.get(idx) else {
            return Err("对象不存在");
        };
        if stmt.name == new_name {
            return Ok(());
        }
        if !gmk::valid_ident(new_name) {
            return Err("非法名字");
        }
        if gmk::is_reserved_name(new_name) {
            return Err("名字与保留字冲突");
        }
        if self.names.contains_key(new_name) {
            return Err("名字已存在");
        }
        self.names.remove(&stmt.name);
        self.names.insert(new_name.to_string(), id);
        self.stmts[idx].name = new_name.to_string();
        Ok(())
    }

    /// 修改绘图属性。
    pub fn set_style(&mut self, id: ObjectId, style: theme::StyleSpec) -> Result<(), &'static str> {
        if id.0 < FIRST_USER_ID {
            return Err("内置常量无绘图属性");
        }
        let idx = (id.0 - FIRST_USER_ID) as usize;
        let Some(stmt) = self.stmts.get_mut(idx) else {
            return Err("对象不存在");
        };
        stmt.style = style;
        Ok(())
    }

    /// 修改实参（方法不变）。校验：个数与签名一致、字面量有限、
    /// 引用已定义且类型相符且不构成前向引用。成功后解算缓存失效。
    pub fn set_args(&mut self, id: ObjectId, args: Vec<Arg>) -> Result<(), &'static str> {
        if id.0 < FIRST_USER_ID {
            return Err("内置常量不可修改");
        }
        let idx = (id.0 - FIRST_USER_ID) as usize;
        let Some(stmt) = self.stmts.get(idx) else {
            return Err("对象不存在");
        };
        let def = stmt.method.def();
        if args.len() != def.ins.len() {
            return Err("实参个数与签名不符");
        }
        for (slot, arg) in args.iter().enumerate() {
            match def.ins[slot] {
                method::ParamKind::Lit => match arg {
                    Arg::Lit(x) if x.is_finite() => {}
                    _ => return Err("此处需要实数"),
                },
                method::ParamKind::Ref(kind) => match arg {
                    Arg::Id(aid) => {
                        if aid.0 >= FIRST_USER_ID {
                            let ai = (aid.0 - FIRST_USER_ID) as usize;
                            if ai >= idx {
                                return Err("前向引用");
                            }
                            if ai >= self.stmts.len() {
                                return Err("引用不存在");
                            }
                        }
                        if self.kind_of(*aid) != Some(kind) {
                            return Err("类型不符");
                        }
                    }
                    Arg::Lit(_) => return Err("此处需要对象引用"),
                },
            }
        }
        self.stmts[idx].args = args;
        self.solved.clear();
        Ok(())
    }

    // ------------------------------------------------------------------
    // 选中态（单选不变量：每时每刻最多一个选中）
    // ------------------------------------------------------------------

    /// 选中对象（清掉旧选中）。内置常量/不存在的 ID 相当于清空选中。
    pub fn select(&mut self, id: ObjectId) {
        for stmt in &mut self.stmts {
            stmt.selected = stmt.id == id;
        }
    }

    /// 清空选中。
    pub fn select_none(&mut self) {
        for stmt in &mut self.stmts {
            stmt.selected = false;
        }
    }

    /// 当前选中的对象。
    pub fn selected_id(&self) -> Option<ObjectId> {
        self.stmts.iter().find(|s| s.selected).map(|s| s.id)
    }

    // ------------------------------------------------------------------
    // crate 内部（gmk / solve 使用）
    // ------------------------------------------------------------------

    pub(crate) fn contains_name(&self, name: &str) -> bool {
        self.names.contains_key(name)
    }

    fn rebuild_names(&mut self) {
        self.names.clear();
        for (i, (name, _)) in CONSTANTS.iter().enumerate() {
            self.names.insert((*name).to_string(), ObjectId(i as u64));
        }
        for s in &self.stmts {
            self.names.insert(s.name.clone(), s.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey::theme::Palette;

    fn program(text: &str) -> Monkey {
        gmk::parse(text).expect("解析成功")
    }

    // ------------------------------------------------------------------
    // 删除
    // ------------------------------------------------------------------

    #[test]
    fn remove_cascades_dependents() {
        let mut m = program("a d_xy_ff 1 1\nb d_xy_ff 2 2\nl l_join_dd a b\nx d_meet_ll l XA\n");
        let removed = m.remove(ObjectId(5)).unwrap(); // 删 a
        assert_eq!(removed.len(), 3); // a + l + x（级联）
        assert_eq!(removed[0].name, "a");
        assert_eq!(removed[1].name, "l");
        assert_eq!(removed[2].name, "x");
        assert_eq!(m.len(), 1);
        assert_eq!(m.stmts[0].name, "b");
        assert_eq!(m.stmts[0].id, ObjectId(5), "保留对象 ID 压紧重编号");
    }

    #[test]
    fn remove_compacts_and_remaps_ids_and_args() {
        let mut m = program("a d_xy_ff 1 1\nb d_xy_ff 2 3\nc d_xy_ff 4 5\nl l_join_dd a c\n");
        m.remove(ObjectId(6)).unwrap(); // 删 b（无依赖者）
        assert_eq!(m.len(), 3);
        assert_eq!(m.stmts[0].id, ObjectId(5)); // a
        assert_eq!(m.stmts[1].id, ObjectId(6)); // c（7→6）
        assert_eq!(m.stmts[2].id, ObjectId(7)); // l（8→7）
        assert_eq!(
            m.stmts[2].args,
            vec![Arg::Id(ObjectId(5)), Arg::Id(ObjectId(6))],
            "实参引用同步重映射"
        );
        assert_eq!(m.id_of("c"), Some(ObjectId(6)));
        assert_eq!(m.id_of("l"), Some(ObjectId(7)));
        // 名字重名检查：c 改名占 b 的位置？b 已删，名字表已重建
        assert_eq!(m.id_of("b"), None);
        // 导出 → 再导入 → 语句一致
        let m2 = gmk::parse(&m.export_dsl()).expect("往返解析");
        assert_eq!(m.stmts, m2.stmts);
    }

    #[test]
    fn remove_returns_doc_order_and_kinds() {
        let mut m = program("a d_xy_ff 1 1\nb d_xy_ff 2 2\nl l_join_dd a b\n");
        let removed = m.remove(ObjectId(5)).unwrap();
        assert_eq!(removed.len(), 2);
        assert_eq!(removed[0], RemovedObject { name: "a".into(), kind: GeoKind::Dot });
        assert_eq!(removed[1], RemovedObject { name: "l".into(), kind: GeoKind::Line });
    }

    #[test]
    fn remove_rejects_constants_and_unknown() {
        let mut m = program("a d_xy_ff 1 1\n");
        assert!(m.remove(ObjectId(0)).is_err(), "XA 不可删除");
        assert!(m.remove(ObjectId(999)).is_err());
        assert_eq!(m.len(), 1);
    }

    #[test]
    fn remove_invalidates_solved_cache() {
        let mut m = program("a d_xy_ff 1 1\n");
        m.solve();
        assert!(m.value_of(ObjectId(5)).is_some());
        m.remove(ObjectId(5)).unwrap();
        assert!(m.value_of(ObjectId(5)).is_none(), "解算缓存已失效");
    }

    // ------------------------------------------------------------------
    // 重命名 / 改样式 / 改实参
    // ------------------------------------------------------------------

    #[test]
    fn rename_updates_name_map_and_export() {
        let mut m = program("a d_xy_ff 1 1\nb d_xy_ff 2 2\nl l_join_dd a b\n");
        m.rename(ObjectId(7), "连线").unwrap();
        assert_eq!(m.name_of(ObjectId(7)), "连线");
        assert_eq!(m.id_of("l"), None);
        assert_eq!(m.id_of("连线"), Some(ObjectId(7)));
        assert!(m.export_dsl().contains("连线 l_join_dd a b"));
        // 冲突与非法名
        assert!(m.rename(ObjectId(7), "a").is_err(), "重名");
        assert!(m.rename(ObjectId(7), "red").is_err(), "保留字");
        assert!(m.rename(ObjectId(7), "1x").is_err(), "非法标识符");
        assert!(m.rename(ObjectId(0), "zz").is_err(), "常量不可改名");
        assert!(m.rename(ObjectId(999), "zz").is_err(), "不存在");
        // 同名重命名为自身：无害
        m.rename(ObjectId(7), "连线").unwrap();
    }

    #[test]
    fn set_style_updates_and_roundtrips() {
        let mut m = program("a d_xy_ff 1 1\n");
        let mut style = theme::StyleSpec::default_for(GeoKind::Dot);
        style.color = Palette::Red;
        m.set_style(ObjectId(5), style).unwrap();
        assert_eq!(m.style_of(ObjectId(5)).unwrap().color, Palette::Red);
        assert!(m.export_dsl().contains("a d_xy_ff 1 1 # red"));
        assert!(m.set_style(ObjectId(0), style).is_err());
        assert!(m.set_style(ObjectId(999), style).is_err());
    }

    #[test]
    fn set_args_valid_change_and_validation() {
        let mut m = program("a d_xy_ff 1 1\nb d_xy_ff 2 3\nl l_join_dd a b\n");
        // 合法：把 a 改为 (9, 9)
        m.set_args(ObjectId(5), vec![Arg::Lit(9.0), Arg::Lit(9.0)]).unwrap();
        m.solve();
        match m.value_of(ObjectId(5)).unwrap() {
            GeoObject::Dot(d) => assert_eq!(d.to_affine_f64(), Some((9.0, 9.0))),
            o => panic!("a 应为点：{o:?}"),
        }
        // 非法：个数
        assert!(m.set_args(ObjectId(5), vec![Arg::Lit(1.0)]).is_err());
        // 非法：需要对象引用
        assert!(m
            .set_args(ObjectId(7), vec![Arg::Lit(1.0), Arg::Lit(2.0)])
            .is_err());
        // 非法：类型不符（XA 是直线）
        assert!(m
            .set_args(ObjectId(7), vec![Arg::Id(ObjectId(0)), Arg::Id(ObjectId(6))])
            .is_err());
        // 非法：前向引用（l 引用自身）
        assert!(m
            .set_args(ObjectId(7), vec![Arg::Id(ObjectId(5)), Arg::Id(ObjectId(7))])
            .is_err());
        // 非法：不存在
        assert!(m
            .set_args(ObjectId(7), vec![Arg::Id(ObjectId(5)), Arg::Id(ObjectId(999))])
            .is_err());
    }

    // ------------------------------------------------------------------
    // 依赖查询 / 单选
    // ------------------------------------------------------------------

    #[test]
    fn dependencies_and_dependents() {
        let m = program("a d_xy_ff 1 1\nb d_xy_ff 2 2\nl l_join_dd a b\nx d_meet_ll l XA\n");
        assert_eq!(m.dependencies_of(ObjectId(8)), vec![ObjectId(7), ObjectId(0)]);
        assert_eq!(m.dependents_of(ObjectId(7)), vec![ObjectId(8)]);
        assert!(m.dependencies_of(ObjectId(5)).is_empty());
        assert!(m.dependents_of(ObjectId(5)) == vec![ObjectId(7)]);
        assert!(m.dependencies_of(ObjectId(0)).is_empty(), "常量无依赖");
    }

    #[test]
    fn select_single_invariant() {
        let mut m = program("a d_xy_ff 1 1\nb d_xy_ff 2 2\n");
        m.select(ObjectId(5));
        assert_eq!(m.selected_id(), Some(ObjectId(5)));
        assert!(m.stmts()[0].selected && !m.stmts()[1].selected);
        m.select(ObjectId(6));
        assert_eq!(m.selected_id(), Some(ObjectId(6)));
        assert!(!m.stmts()[0].selected && m.stmts()[1].selected);
        m.select_none();
        assert_eq!(m.selected_id(), None);
    }
}
