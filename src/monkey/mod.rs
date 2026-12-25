// src/monkey/mod.rs
//! Monkey：文本驱动几何构造的**主要类**，几何信息的唯一主人。
//!
//! 完整链路都在 Monkey 手中：`.gmk` 文本 ⇄ 中间表示 ⇄ 解算出的实际几何
//! （[`GeoObject`]）⇄ 交给绘图器（canvas）绘制。
//!
//! # 行语法
//!
//! ```text
//! <名字>... : <方法名> <实参>... [# <属性>...] [// 行注释]
//! ```
//!
//! - 输出名字与方法名之间以 `:` 分隔（`:` 左右空格不敏感），单输出也**必须**写 `:`；
//! - 多输出方法可写多个名字，如 `d1 d2 : d_d_ins_c_l c l`；
//! - 方法名规范见 [`method`]（`输出码..._动词_参数码...`）。
//!
//! 每条语句固定产出且只产出一个对象；实参只能引用先前语句（解析器保证），
//! 因此程序是一条无环 SSA 构造序列，单遍解算即收敛。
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
//! - `theme.rs`：主题配置（色板 / 形状 / 绘图属性 + 属性 token 解析）；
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

pub mod conic_param;
pub mod gmk;
pub mod method;
pub mod solve;
pub mod theme;
pub mod view;

use std::collections::HashMap;

use crate::lang::Lang;
use crate::monkey::method::MethodId;
#[cfg(debug_assertions)]
use crate::monkey::method::ParamKind;
use crate::monkey::solve::Solved;
use crate::pakoo_forest::geo::{
    Conic, DXLine, Ddot, Dot, Line, Qdot, TLine, Tcir, Tdot, XLine,
};

// ---------------------------------------------------------------------------
// 语句与类型系统（语言的核心词汇）
// ---------------------------------------------------------------------------

/// 对象唯一 ID（连续编号；见模块文档「ID 约定」）。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct ObjectId(pub u64);

/// 首个用户对象 ID。
pub const FIRST_USER_ID: u64 = CONSTANTS.len() as u64;

/// 名字校验失败的原因（语言无关，UI 自行翻译）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    /// 不是合法标识符。
    Illegal,
    /// 与保留字冲突。
    Reserved,
    /// 已被现有对象或同批输出占用。
    Taken,
}

/// 全局时间内置符号（只能用于 `f` 参数）。
pub const TIME_SYMBOL: &str = "T!";

/// 实参：对象引用、实数字面量或全局时间符号。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arg {
    /// 引用先前语句或内置常量。
    Id(ObjectId),
    /// 实数字面量（f64）。
    Lit(f64),
    /// 全局时间 `T!`（解算时由时间上下文注入）。
    Time,
}

/// 一条构造语句的注释（trivia）。
///
/// 只挂在源语句的组首（`out_index == 0`）上；多输出方法的其余输出为空。
/// `above` / `inline` 各最多一段，连续的多行注释在解析时合并成一段。
/// 文本可含 `\n`：导出时单行用 `//`，多行自动改用 `/* ... */`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StmtNotes {
    /// 构造行上方的一段注释。
    pub above: Option<Box<str>>,
    /// 构造行末的一段注释。
    pub inline: Option<Box<str>>,
}

impl StmtNotes {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.above.is_none() && self.inline.is_none()
    }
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
    /// 该方法第几个输出（多输出方法时 0 起；单输出恒为 0）。
    pub out_index: u16,
    /// 源码注释；只有多输出组的组首持有（见 [`StmtNotes`]）。
    ///
    /// 用 `Option<Box<_>>` 保持无注释语句只多一个空指针，热路径不触碰。
    pub notes: Option<Box<StmtNotes>>,
}

/// 注释槽位：构造行上方 / 行末。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteSlot {
    Above,
    Inline,
}

/// 规范化注释文本：统一换行、去掉首尾空白与多余空行；空注释返回 `None`。
///
/// 内部换行与缩进保留；只裁掉整体首尾空白和行尾空白，避免导出时越来越脏。
pub(crate) fn clean_note_text(text: &str) -> Option<Box<str>> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<&str> = normalized.split('\n').map(str::trim_end).collect();
    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        return None;
    }
    let joined = lines.join("\n");
    let trimmed = joined.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned().into_boxed_str())
}

/// 几何对象类型（IR 层面）。
///
/// 类型码（方法名 `输出码..._动词_参数码...` 使用）：
/// `d` 点、`c` 圆锥曲线、`l` 直线、`x` 交叉直线、
/// `dd` 骈点、`qd` 合点、`dx` 一对交叉直线、`td` 汆点、`tl` 汆线、
/// `tc` 汆圆、`f` 实数字面量（参数）、`b` 布尔。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum GeoKind {
    Dot,
    Line,
    Conic,
    Ddot,
    Qdot,
    XLine,
    DXLine,
    Tdot,
    TLine,
    Tcir,
    Bool,
    Float,
}

impl GeoKind {
    /// 类型数量（[`view::KindMask`] 的位宽）。
    pub const COUNT: usize = 12;

    /// 类型在 [`view::KindMask`] 中的位下标（0..11）。
    #[inline]
    pub const fn index(self) -> u8 {
        match self {
            GeoKind::Dot => 0,
            GeoKind::Line => 1,
            GeoKind::Conic => 2,
            GeoKind::Ddot => 3,
            GeoKind::Qdot => 4,
            GeoKind::XLine => 5,
            GeoKind::DXLine => 6,
            GeoKind::Tdot => 7,
            GeoKind::TLine => 8,
            GeoKind::Tcir => 9,
            GeoKind::Bool => 10,
            GeoKind::Float => 11,
        }
    }

    /// 自动命名前缀（操作栏新建对象时使用）。
    pub const fn name_prefix(self) -> &'static str {
        match self {
            GeoKind::Dot => "d",
            GeoKind::Line => "l",
            GeoKind::Conic => "c",
            GeoKind::Ddot => "dd",
            GeoKind::Qdot => "q",
            GeoKind::XLine => "x",
            GeoKind::DXLine => "dx",
            GeoKind::Tdot => "td",
            GeoKind::TLine => "tl",
            GeoKind::Tcir => "tc",
            GeoKind::Bool => "b",
            GeoKind::Float => "f",
        }
    }

    /// 类型码。
    pub fn code(self) -> &'static str {
        match self {
            GeoKind::Dot => "d",
            GeoKind::Line => "l",
            GeoKind::Conic => "c",
            GeoKind::Ddot => "dd",
            GeoKind::Qdot => "qd",
            GeoKind::XLine => "x",
            GeoKind::DXLine => "dx",
            GeoKind::Tdot => "td",
            GeoKind::TLine => "tl",
            GeoKind::Tcir => "tc",
            GeoKind::Bool => "b",
            GeoKind::Float => "f",
        }
    }

    /// 由类型码解析。
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "d" => Some(GeoKind::Dot),
            "l" => Some(GeoKind::Line),
            "c" => Some(GeoKind::Conic),
            "dd" => Some(GeoKind::Ddot),
            "qd" => Some(GeoKind::Qdot),
            "x" => Some(GeoKind::XLine),
            "dx" => Some(GeoKind::DXLine),
            "td" => Some(GeoKind::Tdot),
            "tl" => Some(GeoKind::TLine),
            "tc" => Some(GeoKind::Tcir),
            "b" => Some(GeoKind::Bool),
            "f" => Some(GeoKind::Float),
            _ => None,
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
    Tdot(Tdot),
    TLine(TLine),
    Tcir(Tcir),
    /// 谓词结果（不可绘制、不可在画布拾取）。
    Bool(bool),
    /// 实数标量值（f64，可参与 f 参数，不是画布几何对象）。
    Float(f64),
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
            GeoObject::Tdot(_) => GeoKind::Tdot,
            GeoObject::TLine(_) => GeoKind::TLine,
            GeoObject::Tcir(_) => GeoKind::Tcir,
            GeoObject::Bool(_) => GeoKind::Bool,
            GeoObject::Float(_) => GeoKind::Float,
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
            GeoObject::Tdot(t) => t.is_zero(),
            GeoObject::TLine(tl) => tl.is_zero(),
            GeoObject::Tcir(tc) => tc.is_zero(),
            GeoObject::Bool(_) => false,
            GeoObject::Float(_) => false,
        }
    }

    /// 是否射影实对象：去全局复相位后为实（与绘制路径 `to_3f64`/`to_3x3f64` 同判据）。
    ///
    /// 虚（真复）对象（虚交点、虚焦点等）不绘制也不可选中。
    #[inline]
    pub fn is_real(&self) -> bool {
        match self {
            GeoObject::Dot(d) => d.is_real(),
            GeoObject::Line(l) => l.is_real(),
            GeoObject::Conic(c) => c.is_real(),
            GeoObject::Ddot(dd) => dd.is_real(),
            GeoObject::Qdot(q) => q.is_real(),
            GeoObject::XLine(xl) => xl.is_real(),
            GeoObject::DXLine(dxl) => dxl.is_real(),
            GeoObject::Tdot(t) => t.is_real(),
            GeoObject::TLine(tl) => tl.is_real(),
            GeoObject::Tcir(tc) => tc.is_real(),
            GeoObject::Bool(_) => true,
            GeoObject::Float(x) => x.is_finite(),
        }
    }
}

/// 内置常量：保留名与预留 `ObjectId` 一一对应（顺序即 ID，勿改动）。
///
/// DSL 内置符号统一带 `!` 后缀，与用户标识符（不含 `!`）无歧义：
/// - `XA!` / `YA!`：世界坐标轴（`y = 0` / `x = 0`）；
/// - `INF!`：无穷远直线 `(0 : 0 : 1)`；
/// - `I!` / `J!`：两个虚圆点（欧氏度量的绝对）。
pub const CONSTANTS: [(&str, GeoObject); 5] = [
    ("XA!", GeoObject::Line(Line::X_AXIS)),
    ("YA!", GeoObject::Line(Line::Y_AXIS)),
    ("INF!", GeoObject::Line(Line::INF)),
    ("I!", GeoObject::Dot(Dot::I)),
    ("J!", GeoObject::Dot(Dot::J)),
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
    /// 最后一条构造之后的注释（没有则不分配）。
    tail_note: Option<Box<str>>,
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
    /// 空程序：内置常量（`XA! YA! INF! I! J!`）占用 ID `0..5`，用户对象从 5 起。
    pub fn new() -> Self {
        let mut names = HashMap::with_capacity(16);
        for (i, (name, _)) in CONSTANTS.iter().enumerate() {
            names.insert((*name).to_string(), ObjectId(i as u64));
        }
        Self {
            stmts: Vec::new(),
            tail_note: None,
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

    /// 是否与另一程序具有相同的构造内容（忽略解算缓存）。
    pub fn same_program(&self, other: &Self) -> bool {
        self.stmts == other.stmts
            && self.tail_note == other.tail_note
            && self.next_id == other.next_id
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

    /// 只导出几何正文（不含版本头；多几何文档用）。
    pub fn export_body(&self) -> String {
        gmk::emit_body(self)
    }

    // ------------------------------------------------------------------
    // 解算与绘制
    // ------------------------------------------------------------------

    /// 解算一帧：顺序执行全部语句，结果缓存在自身。
    pub fn solve(&mut self) {
        self.solve_at(0.0);
    }

    /// 指定全局时间 `T!` 的值解算整个程序。
    ///
    /// `solve()` 等价于 `solve_at(0.0)`，保证静态导出 / 测试确定性；
    /// 画布动画每帧由 app 传入当前全局时间。
    pub fn solve_at(&mut self, time: f64) {
        solve::solve(self, time);
    }

    /// 绘制一帧：清空绘图器并提交本帧解算出的几何。
    ///
    /// 必须先调用 [`Monkey::solve`]（否则不提交任何内容）。
    pub fn draw(
        &self,
        plotter: &mut crate::canvas::plotter::Plotter,
        dark: bool,
        view: &view::ViewState<'_>,
    ) {
        plotter.clear();
        self.draw_into(plotter, dark, view);
    }

    /// 仅提交几何（不清空绘图器），供外部已清空缓冲的绘图器使用。
    pub fn draw_into(
        &self,
        plotter: &mut crate::canvas::plotter::Plotter,
        dark: bool,
        view: &view::ViewState<'_>,
    ) {
        solve::draw_into(self, plotter, dark, view);
    }

    /// 把待定构造的临时预览输出画到绘图器上（幽灵样式、无标签、不参与拾取）。
    pub fn draw_preview_objects(
        plotter: &mut crate::canvas::plotter::Plotter,
        dark: bool,
        objects: &[GeoObject],
    ) {
        solve::draw_preview_objects(plotter, dark, objects);
    }

    /// 生成对象名标签（本轮仅点），与坐标轴标签合并进同一缓冲。
    pub fn collect_labels(
        &self,
        plotter: &crate::canvas::plotter::Plotter,
        viewport_px: [f32; 2],
        dark: bool,
        view: &view::ViewState<'_>,
        out: &mut Vec<crate::canvas::labels::CanvasLabel>,
    ) {
        solve::collect_labels(self, plotter, viewport_px, dark, view, out);
    }

    /// 画布命中检测：返回距离点击位置最近的对象（全部超出阈值则 `None`）。
    ///
    /// 距离在投影后的 NDC 空间按像素各向异性精确计算，天然兼容 `Mat33` 视角变形；
    /// 跳过零对象与不可见对象，内置常量不可选，平手取文档序靠前者。
    pub fn pick(
        &self,
        plotter: &crate::canvas::plotter::Plotter,
        viewport_px: [f32; 2],
        pos_ndc: [f64; 2],
    ) -> Option<ObjectId> {
        solve::pick(self, plotter, viewport_px, pos_ndc, None)
    }

    /// 带类型筛选的命中检测：只有 `mask` 内的类型参与拾取。
    ///
    /// 构造流程用它实现"点穿"：等待点时可以忽略挡在前面的直线。
    pub fn pick_filtered(
        &self,
        plotter: &crate::canvas::plotter::Plotter,
        viewport_px: [f32; 2],
        pos_ndc: [f64; 2],
        mask: view::KindMask,
    ) -> Option<ObjectId> {
        solve::pick(self, plotter, viewport_px, pos_ndc, Some(mask))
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
            .map(|s| s.method.def().outs[s.out_index as usize])
    }

    /// 文档中已存在的类型集合（操作栏可用性判断）。
    pub fn kinds_present(&self) -> view::KindMask {
        let mut mask = view::KindMask::NONE;
        for stmt in &self.stmts {
            mask.insert(stmt.method.def().outs[stmt.out_index as usize]);
        }
        mask
    }

    /// 按类型查询所有对象（文档顺序），返回 `(名字, ID)`。
    pub fn objects_of(&self, kind: GeoKind) -> Vec<(String, ObjectId)> {
        self.stmts
            .iter()
            .filter(|s| s.method.def().outs[s.out_index as usize] == kind)
            .map(|s| (s.name.clone(), s.id))
            .collect()
    }

    /// 生成对象的构造解释：用方法注册表当前语言的解释模板，
    /// 把 `[out N]` / `[in N]` 占位符替换为实际对象名（字面量替换为数值）。
    pub fn explain(&self, id: ObjectId, lang: Lang) -> Option<String> {
        let stmt = self.stmt_of(id)?;
        let mut text = stmt.method.def().explain(lang).to_string();
        // [out N] → 该输出（多输出组内第 N 个）的名字
        for g in self.group_indices(id) {
            let out_idx = self.stmts[g].out_index as usize;
            text = text.replace(&format!("[out {out_idx}]"), &self.stmts[g].name);
        }
        // [in N] → 实参名字 / 字面量
        for (i, arg) in stmt.args.iter().enumerate() {
            let val = match arg {
                Arg::Id(rid) => self.name_of(*rid).to_string(),
                Arg::Lit(x) => format!("{x}"),
                Arg::Time => TIME_SYMBOL.to_owned(),
            };
            text = text.replace(&format!("[in {i}]"), &val);
        }
        Some(text)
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
                        Arg::Lit(_) | Arg::Time => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 与 `id` 同组（同一多输出方法）的全部语句 ID（文档顺序）；
    /// 单输出方法与内置常量恒为 `[id]`。对象列表按组渲染一行。
    pub fn group_of(&self, id: ObjectId) -> Vec<ObjectId> {
        if id.0 < FIRST_USER_ID {
            return vec![id];
        }
        self.group_indices(id)
            .into_iter()
            .map(|i| self.stmts[i].id)
            .collect()
    }

    /// 多输出组的组首 ID（注释只存在组首）；单输出 / 常量返回自身。
    pub fn group_head(&self, id: ObjectId) -> ObjectId {
        if id.0 < FIRST_USER_ID {
            return id;
        }
        let idx = (id.0 - FIRST_USER_ID) as usize;
        if idx >= self.stmts.len() {
            return id;
        }
        let start = self.group_indices(id)[0];
        self.stmts[start].id
    }

    /// 指定组的注释（组首持有）。
    pub fn notes_of(&self, id: ObjectId) -> Option<&StmtNotes> {
        let head = self.group_head(id);
        if head.0 < FIRST_USER_ID {
            return None;
        }
        self.stmts
            .get((head.0 - FIRST_USER_ID) as usize)?
            .notes
            .as_deref()
    }

    /// 读取一个注释槽位；没有注释返回 `None`。
    pub fn note(&self, id: ObjectId, slot: NoteSlot) -> Option<&str> {
        let notes = self.notes_of(id)?;
        match slot {
            NoteSlot::Above => notes.above.as_deref(),
            NoteSlot::Inline => notes.inline.as_deref(),
        }
    }

    /// 设置一个注释槽位；空文本会删除该槽位。
    pub fn set_note(&mut self, id: ObjectId, slot: NoteSlot, text: &str) {
        if id.0 < FIRST_USER_ID {
            return;
        }
        let head = self.group_head(id);
        let idx = (head.0 - FIRST_USER_ID) as usize;
        let Some(stmt) = self.stmts.get_mut(idx) else {
            return;
        };
        let clean = clean_note_text(text);
        let mut notes = stmt.notes.take().map(|b| *b).unwrap_or_default();
        match slot {
            NoteSlot::Above => notes.above = clean,
            NoteSlot::Inline => notes.inline = clean,
        }
        stmt.notes = (!notes.is_empty()).then(|| Box::new(notes));
    }

    /// 文档末尾注释。
    pub fn tail_note(&self) -> Option<&str> {
        self.tail_note.as_deref()
    }

    /// 设置文档末尾注释；空文本会删除。
    pub fn set_tail_note(&mut self, text: &str) {
        self.tail_note = clean_note_text(text);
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

    /// 操作栏入口：追加一条构造，自动命名（`d1` / `l1` / `c1` / `dd1` /
    /// `q1` / `x1` / `dx1`，取最小可用编号）并使用类型默认样式。
    ///
    /// 多输出方法返回全部输出 ID。调用方负责保证实参个数与类型正确
    /// （操作栏由方法签名驱动，不会传错）；这里只做 debug 断言。
    pub fn add(&mut self, method: MethodId, args: Vec<Arg>) -> Vec<ObjectId> {
        let names = self.suggest_names(method.def().outs);
        self.add_named(method, args, &names)
            .expect("自动生成的名字必不重复")
    }

    /// 追加一条构造，使用调用方给出的输出名字。
    ///
    /// 名字在写入前统一校验；任何一个不合法 / 保留字 / 重名都会整体失败，
    /// 不会留下半条语句。多输出方法要求名字个数与输出个数一致。
    pub fn add_named(
        &mut self,
        method: MethodId,
        args: Vec<Arg>,
        names: &[String],
    ) -> Result<Vec<ObjectId>, NameError> {
        let def = method.def();
        debug_assert_eq!(args.len(), def.ins.len(), "实参个数与方法签名不符");
        #[cfg(debug_assertions)]
        for (arg, param) in args.iter().zip(def.ins) {
            match (arg, param) {
                (Arg::Id(id), ParamKind::Ref(kind)) => {
                    debug_assert_eq!(self.kind_of(*id), Some(*kind), "实参类型与方法签名不符");
                }
                (Arg::Id(id), ParamKind::Float) => {
                    debug_assert_eq!(
                        self.kind_of(*id),
                        Some(GeoKind::Float),
                        "实数参数引用的类型不符"
                    );
                }
                (Arg::Lit(_) | Arg::Time, ParamKind::Float) => {}
                _ => debug_assert!(false, "实参种类与方法签名不符"),
            }
        }
        if names.len() != def.outs.len() {
            return Err(NameError::Illegal);
        }
        for (i, name) in names.iter().enumerate() {
            self.validate_name(name)?;
            if names[..i].contains(name) {
                return Err(NameError::Taken);
            }
        }

        let style = theme::StyleSpec::default_for(def.outs[0]);
        let mut ids = Vec::with_capacity(def.outs.len());
        for (out_index, name) in names.iter().enumerate() {
            let id = self
                .push_output(
                    name.clone(),
                    method,
                    args.clone(),
                    style,
                    out_index as u16,
                )
                .map_err(|_| NameError::Taken)?;
            ids.push(id);
        }
        self.solved.clear();
        Ok(ids)
    }

    /// 为一批输出类型建议自动名字（考虑批内不重复）。
    pub fn suggest_names(&self, kinds: &[GeoKind]) -> Vec<String> {
        let mut used: Vec<String> = self.names.keys().cloned().collect();
        kinds
            .iter()
            .map(|kind| {
                let prefix = kind.name_prefix();
                let name = (1u64..)
                    .map(|n| format!("{prefix}{n}"))
                    .find(|name| !used.contains(name) && !gmk::is_reserved_name(name))
                    .expect("编号空间无限");
                used.push(name.clone());
                name
            })
            .collect()
    }

    /// 校验一个新名字是否可以用于待创建对象。
    pub fn validate_name(&self, name: &str) -> Result<(), NameError> {
        if !gmk::valid_ident(name) {
            return Err(NameError::Illegal);
        }
        if gmk::is_reserved_name(name) {
            return Err(NameError::Reserved);
        }
        if self.names.contains_key(name) {
            return Err(NameError::Taken);
        }
        Ok(())
    }

    /// 追加一条单输出语句（构造新对象，放在序列末尾）。
    ///
    /// 名字必须唯一且合法；实参引用需已定义（解析器 / 调用方负责校验）。
    pub fn push(
        &mut self,
        name: String,
        method: MethodId,
        args: Vec<Arg>,
        style: theme::StyleSpec,
    ) -> Result<ObjectId, &'static str> {
        self.push_output(name, method, args, style, 0)
    }

    /// 追加一条语句（指定是多输出方法的第几个输出）。
    pub(crate) fn push_output(
        &mut self,
        name: String,
        method: MethodId,
        args: Vec<Arg>,
        style: theme::StyleSpec,
        out_index: u16,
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
            out_index,
            notes: None,
        });
        Ok(id)
    }

    /// 删除对象及其全部（直接/间接）依赖者。
    ///
    /// 若对象属于多输出方法（如 `d_d_ins_c_l`），则整个输出组一并删除。
    /// 采用**压紧 + 重映射**：语句数组无空洞，保留对象的 ID 重新连续编号，
    /// 所有实参引用同步重映射；名字表与 `next_id` 一并重建，解算缓存失效。
    /// 返回按原文档顺序排列的被删对象清单（含级联删除的依赖者），供 UI 展示。
    ///
    /// 注意：因此 **ObjectId 仅在本操作返回前有效**，外部应持名字而非 ID。
    pub fn remove(&mut self, id: ObjectId) -> Result<Vec<RemovedObject>, &'static str> {
        let removed = self.removal_set(id)?;
        let n = self.stmts.len();

        // 被删清单（文档序）
        let removed_list: Vec<RemovedObject> = (0..n)
            .filter(|&i| removed[i])
            .map(|i| RemovedObject {
                name: self.stmts[i].name.clone(),
                kind: self.stmts[i].method.def().outs[self.stmts[i].out_index as usize],
            })
            .collect();

        // 压紧 + 重映射（保留语句只引用保留语句，映射必命中）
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

        // 5. 重建名字表 + 解算缓存失效
        self.rebuild_names();
        self.solved.clear();
        Ok(removed_list)
    }

    /// 预览删除：返回将被删除（含级联依赖者）的对象 ID（文档序），不实际删除。
    pub fn remove_preview_ids(&self, id: ObjectId) -> Result<Vec<ObjectId>, &'static str> {
        let removed = self.removal_set(id)?;
        Ok(self
            .stmts
            .iter()
            .enumerate()
            .filter(|(i, _)| removed[*i])
            .map(|(_, s)| s.id)
            .collect())
    }

    /// 预览删除：返回将被删除（含级联依赖者）的对象名（文档序），不实际删除。
    pub fn remove_preview(&self, id: ObjectId) -> Result<Vec<String>, &'static str> {
        Ok(self
            .remove_preview_ids(id)?
            .into_iter()
            .map(|oid| self.name_of(oid).to_owned())
            .collect())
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

    /// 修改绘图属性（多输出方法作用于整组）。
    pub fn set_style(&mut self, id: ObjectId, style: theme::StyleSpec) -> Result<(), &'static str> {
        if id.0 < FIRST_USER_ID {
            return Err("内置常量无绘图属性");
        }
        if self.stmt_of(id).is_none() {
            return Err("对象不存在");
        }
        for gi in self.group_indices(id) {
            self.stmts[gi].style = style;
        }
        Ok(())
    }

    /// 修改实参（方法不变，多输出方法作用于整组）。
    /// 校验：个数与签名一致、字面量有限、引用已定义且类型相符且不构成前向引用。
    /// 成功后解算缓存失效。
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
        let first = self.group_indices(id).into_iter().min().unwrap_or(idx);
        for (slot, arg) in args.iter().enumerate() {
            match def.ins[slot] {
                method::ParamKind::Float => match arg {
                    Arg::Lit(x) if x.is_finite() => {}
                    Arg::Time => {}
                    Arg::Id(aid) => {
                        if aid.0 >= FIRST_USER_ID {
                            let ai = (aid.0 - FIRST_USER_ID) as usize;
                            if ai >= first {
                                return Err("前向引用");
                            }
                            if ai >= self.stmts.len() {
                                return Err("引用不存在");
                            }
                        }
                        if self.kind_of(*aid) != Some(GeoKind::Float) {
                            return Err("此处需要实数变量或字面量");
                        }
                    }
                    _ => return Err("此处需要实数变量、字面量或 T!"),
                },
                method::ParamKind::Ref(kind) => match arg {
                    Arg::Id(aid) => {
                        if aid.0 >= FIRST_USER_ID {
                            let ai = (aid.0 - FIRST_USER_ID) as usize;
                            if ai >= first {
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
                    Arg::Lit(_) | Arg::Time => return Err("此处需要对象引用"),
                },
            }
        }
        for gi in self.group_indices(id) {
            self.stmts[gi].args = args.clone();
        }
        self.solved.clear();
        Ok(())
    }

    // ------------------------------------------------------------------
    // crate 内部（gmk / solve 使用）
    // ------------------------------------------------------------------

    /// 与 `id` 同组（同一多输出方法）的语句下标集合；
    /// 单输出方法恒为 `[idx]`。
    fn group_indices(&self, id: ObjectId) -> Vec<usize> {
        let idx = (id.0 - FIRST_USER_ID) as usize;
        let target = &self.stmts[idx];
        let k = target.method.def().outs.len();
        if k <= 1 {
            return vec![idx];
        }
        // 往前找组首（out_index == 0）
        let mut start = idx;
        while start > 0 {
            let prev = &self.stmts[start - 1];
            if prev.method == target.method
                && prev.args == target.args
                && prev.out_index + 1 == self.stmts[start].out_index
            {
                start -= 1;
            } else {
                break;
            }
        }
        // 往后收集整组
        let mut group = vec![start];
        let mut cur = start + 1;
        while cur < self.stmts.len() {
            let s = &self.stmts[cur];
            if s.method == target.method
                && s.args == target.args
                && s.out_index == (cur - start) as u16
            {
                group.push(cur);
                cur += 1;
            } else {
                break;
            }
        }
        group
    }

    /// 计算删除 `id` 时的级联删除集合（含整组），返回布尔数组（不修改自身）。
    fn removal_set(&self, id: ObjectId) -> Result<Vec<bool>, &'static str> {
        if id.0 < FIRST_USER_ID {
            return Err("内置常量不可删除");
        }
        let idx = (id.0 - FIRST_USER_ID) as usize;
        if idx >= self.stmts.len() {
            return Err("对象不存在");
        }
        let n = self.stmts.len();
        let mut removed = vec![false; n];
        for gi in self.group_indices(id) {
            removed[gi] = true;
        }
        let mut stack: Vec<usize> = (0..n).filter(|&i| removed[i]).collect();
        while let Some(ri) = stack.pop() {
            let rid = self.stmts[ri].id;
            for (j, s) in self.stmts.iter().enumerate() {
                if !removed[j] && s.args.iter().any(|a| *a == Arg::Id(rid)) {
                    removed[j] = true;
                    stack.push(j);
                }
            }
        }
        Ok(removed)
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
    fn triangle_types_round_trip() {
        let text = "a: d_xy_f_f 0 0\nb: d_xy_f_f 4 0\nc: d_xy_f_f 0 3\
                    \nt: td_d_d_d a b c\
                    \ns: tl_sides_td t\
                    \nd1 d2 d3: d_d_d_td t\
                    \nl1 l2 l3: l_l_l_tl s\n";
        let m = program(text);
        assert_eq!(m.len(), 11, "3 点 + 汆点 + 汆线 + 3 顶点 + 3 边");
        let out = m.export_body();
        let m2 = program(&out);
        assert_eq!(m2.len(), m.len());
        assert!(m2.id_of("t").is_some());
        assert!(m2.id_of("s").is_some());
        assert!(m2.id_of("d3").is_some());
        assert!(m2.id_of("l3").is_some());
    }

    #[test]
    fn tcir_round_trip() {
        let text = "a: d_xy_f_f 0 0\nb: d_xy_f_f 4 0\nc: d_xy_f_f 0 3\
                    \nt: td_d_d_d a b c\
                    \ns: tc_excircles_td t\
                    \nc1 c2 c3: c_c_c_tc s\n";
        let m = program(text);
        assert_eq!(m.len(), 8, "3 点 + 汆点 + 汆圆 + 3 圆");
        let out = m.export_body();
        let m2 = program(&out);
        assert_eq!(m2.len(), m.len());
        assert!(m2.id_of("s").is_some());
        assert!(m2.id_of("c3").is_some());
    }

    #[test]
    fn remove_cascades_dependents() {
        let mut m =
            program("a: d_xy_f_f 1 1\nb: d_xy_f_f 2 2\nl: l_join_d_d a b\nx: d_meet_l_l l XA!\n");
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
        let mut m =
            program("a: d_xy_f_f 1 1\nb: d_xy_f_f 2 3\nc: d_xy_f_f 4 5\nl: l_join_d_d a c\n");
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
        assert_eq!(m.id_of("b"), None);
        // 导出 → 再导入 → 语句一致
        let m2 = gmk::parse(&m.export_dsl()).expect("往返解析");
        assert_eq!(m.stmts, m2.stmts);
    }

    #[test]
    fn remove_returns_doc_order_and_kinds() {
        let mut m = program("a: d_xy_f_f 1 1\nb: d_xy_f_f 2 2\nl: l_join_d_d a b\n");
        let removed = m.remove(ObjectId(5)).unwrap();
        assert_eq!(removed.len(), 2);
        assert_eq!(
            removed[0],
            RemovedObject {
                name: "a".into(),
                kind: GeoKind::Dot
            }
        );
        assert_eq!(
            removed[1],
            RemovedObject {
                name: "l".into(),
                kind: GeoKind::Line
            }
        );
    }

    #[test]
    fn remove_rejects_constants_and_unknown() {
        let mut m = program("a: d_xy_f_f 1 1\n");
        assert!(m.remove(ObjectId(0)).is_err(), "XA! 不可删除");
        assert!(m.remove(ObjectId(999)).is_err());
        assert_eq!(m.len(), 1);
    }

    #[test]
    fn remove_invalidates_solved_cache() {
        let mut m = program("a: d_xy_f_f 1 1\n");
        m.solve();
        assert!(m.value_of(ObjectId(5)).is_some());
        m.remove(ObjectId(5)).unwrap();
        assert!(m.value_of(ObjectId(5)).is_none(), "解算缓存已失效");
    }

    #[test]
    fn remove_multi_output_removes_whole_group() {
        let mut m = program(
            "o: d_xy_f_f 0 0\np: d_xy_f_f 3 0\nc: c_circle_cp_d_d o p\nf: l_join_d_d o p\nq1 q2: d_d_ins_c_l c f\n",
        );
        assert_eq!(m.len(), 6); // o p c f q1 q2
        // 删 q1 → q1 q2 整组一起删
        let removed = m.remove(m.id_of("q1").unwrap()).unwrap();
        assert_eq!(removed.len(), 2);
        assert_eq!(removed[0].name, "q1");
        assert_eq!(removed[1].name, "q2");
        assert_eq!(m.len(), 4);
        assert!(m.id_of("q1").is_none() && m.id_of("q2").is_none());
    }

    // ------------------------------------------------------------------
    // 重命名 / 改样式 / 改实参 / 按类型查询
    // ------------------------------------------------------------------

    #[test]
    fn suggest_names_avoids_batch_duplicates() {
        let m = Monkey::new();
        assert_eq!(m.suggest_names(&[GeoKind::Dot, GeoKind::Dot]), vec!["d1", "d2"]);
        let m = program("d1: d_xy_f_f 0 0\n");
        assert_eq!(m.suggest_names(&[GeoKind::Dot, GeoKind::Dot]), vec!["d2", "d3"]);
    }

    #[test]
    fn add_named_validates_and_creates() {
        let mut m = Monkey::new();
        let f = crate::monkey::method::method_by_name("d_xy_f_f").unwrap();
        let id = m
            .add_named(f, vec![Arg::Lit(1.0), Arg::Lit(2.0)], &["p".to_owned()])
            .unwrap()[0];
        assert_eq!(m.name_of(id), "p");
        assert_eq!(
            m.add_named(f, vec![Arg::Lit(0.0), Arg::Lit(0.0)], &["".to_owned()]),
            Err(NameError::Illegal)
        );
        assert_eq!(
            m.add_named(f, vec![Arg::Lit(0.0), Arg::Lit(0.0)], &["p".to_owned()]),
            Err(NameError::Taken)
        );
        assert_eq!(
            m.add_named(f, vec![Arg::Lit(0.0), Arg::Lit(0.0)], &["red".to_owned()]),
            Err(NameError::Reserved)
        );
        assert_eq!(m.len(), 1, "失败不留半条语句");
    }

    #[test]
    fn rename_updates_name_map_and_export() {
        let mut m = program("a: d_xy_f_f 1 1\nb: d_xy_f_f 2 2\nl: l_join_d_d a b\n");
        m.rename(ObjectId(7), "连线").unwrap();
        assert_eq!(m.name_of(ObjectId(7)), "连线");
        assert_eq!(m.id_of("l"), None);
        assert_eq!(m.id_of("连线"), Some(ObjectId(7)));
        assert!(m.export_dsl().contains("连线 : l_join_d_d a b"));
        assert!(m.rename(ObjectId(7), "a").is_err(), "重名");
        assert!(m.rename(ObjectId(7), "red").is_err(), "保留字");
        assert!(m.rename(ObjectId(7), "1x").is_err(), "非法标识符");
        assert!(m.rename(ObjectId(0), "zz").is_err(), "常量不可改名");
        assert!(m.rename(ObjectId(999), "zz").is_err(), "不存在");
        m.rename(ObjectId(7), "连线").unwrap();
    }

    #[test]
    fn set_style_updates_and_roundtrips() {
        let mut m = program("a: d_xy_f_f 1 1\n");
        let mut style = theme::StyleSpec::default_for(GeoKind::Dot);
        style.color = Palette::Red;
        m.set_style(ObjectId(5), style).unwrap();
        assert_eq!(m.style_of(ObjectId(5)).unwrap().color, Palette::Red);
        assert!(m.export_dsl().contains("a : d_xy_f_f 1 1 # red"));
        assert!(m.set_style(ObjectId(0), style).is_err());
        assert!(m.set_style(ObjectId(999), style).is_err());
    }

    #[test]
    fn set_args_valid_change_and_validation() {
        let mut m = program("a: d_xy_f_f 1 1\nb: d_xy_f_f 2 3\nl: l_join_d_d a b\n");
        m.set_args(ObjectId(5), vec![Arg::Lit(9.0), Arg::Lit(9.0)])
            .unwrap();
        m.solve();
        match m.value_of(ObjectId(5)).unwrap() {
            GeoObject::Dot(d) => assert_eq!(d.to_affine_f64(), Some((9.0, 9.0))),
            o => panic!("a 应为点：{o:?}"),
        }
        assert!(m.set_args(ObjectId(5), vec![Arg::Lit(1.0)]).is_err());
        assert!(
            m.set_args(ObjectId(7), vec![Arg::Lit(1.0), Arg::Lit(2.0)])
                .is_err()
        );
        assert!(
            m.set_args(
                ObjectId(7),
                vec![Arg::Id(ObjectId(0)), Arg::Id(ObjectId(6))]
            )
            .is_err()
        );
        assert!(
            m.set_args(
                ObjectId(7),
                vec![Arg::Id(ObjectId(5)), Arg::Id(ObjectId(7))]
            )
            .is_err()
        );
        assert!(
            m.set_args(
                ObjectId(7),
                vec![Arg::Id(ObjectId(5)), Arg::Id(ObjectId(999))]
            )
            .is_err()
        );
    }

    #[test]
    fn objects_of_queries_by_kind() {
        let m = program("a: d_xy_f_f 1 1\nb: d_xy_f_f 2 2\nl: l_join_d_d a b\n");
        let lines = m.objects_of(GeoKind::Line);
        assert_eq!(lines, vec![("l".to_string(), ObjectId(7))]);
        let dots = m.objects_of(GeoKind::Dot);
        assert_eq!(
            dots,
            vec![
                ("a".to_string(), ObjectId(5)),
                ("b".to_string(), ObjectId(6))
            ]
        );
        assert!(m.objects_of(GeoKind::Conic).is_empty());
    }

    // ------------------------------------------------------------------
    // 依赖查询 / 单选
    // ------------------------------------------------------------------

    #[test]
    fn dependencies_and_dependents() {
        let m =
            program("a: d_xy_f_f 1 1\nb: d_xy_f_f 2 2\nl: l_join_d_d a b\nx: d_meet_l_l l XA!\n");
        assert_eq!(
            m.dependencies_of(ObjectId(8)),
            vec![ObjectId(7), ObjectId(0)]
        );
        assert_eq!(m.dependents_of(ObjectId(7)), vec![ObjectId(8)]);
        assert!(m.dependencies_of(ObjectId(5)).is_empty());
        assert_eq!(m.dependents_of(ObjectId(5)), vec![ObjectId(7)]);
        assert!(m.dependencies_of(ObjectId(0)).is_empty(), "常量无依赖");
    }

    #[test]
    fn explain_fills_placeholders() {
        let m = program("a: d_xy_f_f 1 1\nc: c_circle_cp_d_d a a\nl: l_polar_d_c a c\n");
        let l = m.id_of("l").unwrap();
        assert_eq!(
            m.explain(l, Lang::Zh).unwrap(),
            "l 是点 a 关于曲线 c 的极线"
        );
        assert_eq!(
            m.explain(l, Lang::En).unwrap(),
            "l is the polar of point a with respect to conic c"
        );
        // 点无占位符
        let a = m.id_of("a").unwrap();
        assert_eq!(m.explain(a, Lang::Zh).unwrap(), "a 是点");
        assert_eq!(m.explain(a, Lang::En).unwrap(), "a is a point");
    }

    #[test]
    fn explain_templates_resolve_in_both_languages() {
        let m = program(include_str!("../../tests/fixtures/sample.gmk3"));
        for stmt in m.stmts() {
            for lang in Lang::ALL {
                let text = m.explain(stmt.id, lang).unwrap();
                assert!(
                    !text.contains("[in ") && !text.contains("[out "),
                    "{lang:?} 下仍有未替换的占位符：{text}"
                );
            }
        }
    }

    #[test]
    fn notes_are_set_cleared_and_round_trip() {
        let mut m = program("a: d_xy_f_f 1 1\nb: d_xy_f_f 2 2\n");
        let a = m.id_of("a").unwrap();
        m.set_note(a, NoteSlot::Above, "  above line  \nsecond  ");
        m.set_note(a, NoteSlot::Inline, "inline");
        m.set_tail_note("tail");
        assert_eq!(m.note(a, NoteSlot::Above), Some("above line\nsecond"));
        assert_eq!(m.note(a, NoteSlot::Inline), Some("inline"));
        assert_eq!(m.tail_note(), Some("tail"));
        let text = m.export_dsl();
        assert!(text.contains("/* above line\nsecond */\na : d_xy_f_f 1 1 // inline\n"));
        assert!(text.ends_with("// tail\n"));

        m.set_note(a, NoteSlot::Above, "   \n  ");
        m.set_note(a, NoteSlot::Inline, "");
        m.set_tail_note("  ");
        assert!(m.note(a, NoteSlot::Above).is_none());
        assert!(m.note(a, NoteSlot::Inline).is_none());
        assert!(m.tail_note().is_none());
        assert!(m.stmt_of(a).unwrap().notes.is_none(), "空注释不保留字段");
    }

    #[test]
    fn notes_follow_group_head_and_are_removed_with_the_group() {
        let mut m = program(
            "a: d_xy_f_f 0 0\nb: d_xy_f_f 3 0\nc: c_circle_cp_d_d a b\nf: l_join_d_d a b\nq1 q2: d_d_ins_c_l c f\n",
        );
        let q1 = m.id_of("q1").unwrap();
        let q2 = m.id_of("q2").unwrap();
        m.set_note(q2, NoteSlot::Inline, "pair");
        assert_eq!(m.note(q1, NoteSlot::Inline), Some("pair"), "写到组首");
        assert!(m.stmt_of(q1).unwrap().notes.is_some());
        assert!(m.stmt_of(q2).unwrap().notes.is_none());
        m.set_tail_note("tail");
        m.remove(q1).unwrap();
        assert!(m.tail_note().is_some(), "文档尾注释独立保留");
    }

    #[test]
    fn add_auto_names_and_reuses_numbers() {
        use crate::monkey::method::method_by_name;
        let mut m = Monkey::new();
        let d_xy = method_by_name("d_xy_f_f").unwrap();
        let a = m.add(d_xy, vec![Arg::Lit(1.0), Arg::Lit(2.0)]);
        let b = m.add(d_xy, vec![Arg::Lit(3.0), Arg::Lit(4.0)]);
        assert_eq!(m.name_of(a[0]), "d1");
        assert_eq!(m.name_of(b[0]), "d2");
        m.remove(a[0]).unwrap();
        let c = m.add(d_xy, vec![Arg::Lit(5.0), Arg::Lit(6.0)]);
        assert_eq!(m.name_of(c[0]), "d1", "删除后复用最小可用编号");
    }

    #[test]
    fn add_multi_output_and_invalidates_cache() {
        use crate::monkey::method::method_by_name;
        let mut m = Monkey::new();
        let d_xy = method_by_name("d_xy_f_f").unwrap();
        let join = method_by_name("l_join_d_d").unwrap();
        let circle = method_by_name("c_circle_cp_d_d").unwrap();
        let ins = method_by_name("d_d_ins_c_l").unwrap();

        let a = m.add(d_xy, vec![Arg::Lit(0.0), Arg::Lit(0.0)]);
        let b = m.add(d_xy, vec![Arg::Lit(2.0), Arg::Lit(0.0)]);
        let c = m.add(circle, vec![Arg::Id(a[0]), Arg::Id(b[0])]);
        let l = m.add(join, vec![Arg::Id(a[0]), Arg::Id(b[0])]);
        assert_eq!(m.name_of(c[0]), "c1");
        assert_eq!(m.name_of(l[0]), "l1");

        m.solve();
        assert!(m.value_of(c[0]).is_some());

        let d = m.add(ins, vec![Arg::Id(c[0]), Arg::Id(l[0])]);
        assert_eq!(d.len(), 2);
        assert_eq!(m.name_of(d[0]), "d3");
        assert_eq!(m.name_of(d[1]), "d4");
        assert!(m.value_of(d[0]).is_none(), "新增语句后解算缓存失效");
    }

    #[test]
    fn remove_preview_lists_cascade_without_removing() {
        let m =
            program("a: d_xy_f_f 1 1\nb: d_xy_f_f 2 2\nl: l_join_d_d a b\nx: d_meet_l_l l XA!\n");
        // 预览删 a：级联 a、l、x
        assert_eq!(m.remove_preview(ObjectId(5)).unwrap(), vec!["a", "l", "x"]);
        assert_eq!(
            m.remove_preview_ids(ObjectId(5)).unwrap(),
            vec![ObjectId(5), ObjectId(7), ObjectId(8)]
        );
        // 未实际删除
        assert_eq!(m.len(), 4);
        // 无后依赖（x 不被任何对象引用）：只删自己
        assert_eq!(m.remove_preview(ObjectId(8)).unwrap(), vec!["x"]);
    }

    #[test]
    fn is_real_detects_imaginary_objects() {
        // 虚圆点 I 是复点；实点/实线/实曲线为实
        assert!(!GeoObject::Dot(Dot::I).is_real());
        assert!(GeoObject::Dot(Dot::from_affine_f64(1.0, 2.0)).is_real());
        assert!(GeoObject::Line(Line::X_AXIS).is_real());
        assert!(GeoObject::Conic(Conic::UNIT_CIRCLE).is_real());
    }
}
