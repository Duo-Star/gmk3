// src/gmk3_app/actions/mod.rs
//! 操作栏 / 构造管理器。
//!
//! 设计要点：
//! - **布局是手写静态表**（见 [`layout`]），核心不推导"某对象有哪些操作"；
//! - 选中（空闲态）与构造中的高亮都由本管理器持有，`Monkey` 只存几何 IR；
//! - 构造中的参数可以是已有对象，也可以在画布点击时自动生成点
//!   （自由点 / 线上参数点 / 曲线上参数点）；
//! - 自动生成的点是真实语句；取消构造时按创建逆序删除（回滚）；
//! - 视觉筛选（置灰）由当前槽位派生，不写进任何对象。

pub mod icon;
pub mod layout;
pub mod point;
pub mod render;

use crate::i18n::Text;
use crate::lang::Lang;
use crate::monkey::method::{MethodId, ParamKind, method_by_name};
use crate::monkey::view::{KindMask, ViewState};
use crate::monkey::{Arg, GeoKind, Monkey, ObjectId};

/// 操作栏上下文：画布（无选中）或某类型的单个选中对象。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionCtx {
    Canvas,
    Kind(GeoKind),
}

/// 一套完整布局。
pub struct Layout {
    pub groups: &'static [Group],
}

/// 一组操作（桌面 ribbon 的一个分组；手机上的一个标题段）。
pub struct Group {
    pub title: Text,
    pub cells: &'static [Cell],
}

impl Group {
    /// 拍平为操作序列（手机忽略 Big / Stack2 的区别）。
    pub fn actions(&self) -> impl Iterator<Item = &Action> + '_ {
        self.cells.iter().flat_map(Cell::actions)
    }
}

/// 桌面布局单元：一个大按钮，或上下两个小按钮（合计高度等于一个大按钮）。
pub enum Cell {
    Big(Action),
    Stack2([Action; 2]),
}

impl Cell {
    pub fn actions(&self) -> &[Action] {
        match self {
            Cell::Big(a) => std::slice::from_ref(a),
            Cell::Stack2(pair) => pair.as_slice(),
        }
    }
}

/// 一个操作按钮。
pub struct Action {
    pub spec: ActionSpec,
    pub icon: icon::ActIcon,
    /// 自定义标签；`None` = 使用方法注册表的别名。
    pub label: Option<Text>,
}

impl Action {
    /// 当前语言下的按钮标签。
    pub fn label(&self, lang: Lang) -> &'static str {
        if let Some(text) = self.label {
            return text.text(lang);
        }
        if let Some(short) = crate::i18n::action_label(lang, self.method_name()) {
            return short;
        }
        match self.spec {
            ActionSpec::CreatePoint => Text::ActCreatePoint.text(lang),
            ActionSpec::Method { method, .. } => method_by_name(method)
                .map(|m| m.def().alias(lang))
                .unwrap_or("?"),
        }
    }

    /// 规范方法名（点工具为 `@point`，仅用于调试 / 测试）。
    pub fn method_name(&self) -> &'static str {
        match self.spec {
            ActionSpec::CreatePoint => "@point",
            ActionSpec::Method { method, .. } => method,
        }
    }
}

/// 操作语义。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ActionSpec {
    /// 普通方法：`bind` 指定当前选中对象填入哪些实参槽。
    Method {
        method: &'static str,
        bind: &'static [u8],
        literal: LiteralFill,
    },
    /// 点工具：根据点击位置自动选择自由点 / 线上参数点 / 曲线参数点。
    CreatePoint,
}

/// 字面量实参的填充方式。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LiteralFill {
    /// 没有字面量槽。
    None,
    /// 一次点击填 x、y（坐标点）。
    CanvasPoint,
    /// 点击画布，对已绑定的直线取最近参数。
    OnLine { slot: u8 },
    /// 点击画布，对已绑定的圆锥曲线取最近参数。
    OnCurve { slot: u8 },
    /// 在待定条里输入数值（按字面量槽顺序给出默认值）。
    Number { defaults: &'static [f64] },
}

/// 当前等待的参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Awaiting {
    /// 空闲。
    None,
    /// 等待一个指定类型的对象。
    Ref(GeoKind),
    /// 等待一个字面量。
    Literal(LiteralFill),
    /// 点工具：等待画布点击。
    Point,
}

/// 画布点击解析出的点来源。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointChoice {
    /// 点到已有对象。
    Existing(ObjectId),
    /// 画布空白处（已吸附网格）。
    Free { x: f64, y: f64 },
    /// 点在直线上（参数已算好）。
    OnLine { line: ObjectId, t: f64 },
    /// 点在圆锥曲线上（参数已算好）。
    OnConic { conic: ObjectId, t: f64 },
}

/// 一次交互的结果。
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// 与当前状态无关，忽略。
    Ignored,
    /// 选中了一个对象（空闲态点击）。
    Selected,
    /// 构造已开始，等待更多参数。
    Armed,
    /// 成功填入一个参数，仍在等待。
    Filled,
    /// 构造完成，返回新生成的对象 ID（多输出可能有多个）。
    Committed(Vec<ObjectId>),
}

/// 构造中的待定状态（只在管理器内存在）。
struct Pending {
    action: &'static Action,
    /// 点工具为 `None`。
    method: Option<MethodId>,
    /// 方法签名（点工具为空）。
    ins: &'static [ParamKind],
    /// 按槽位保存实参；`None` = 未填。
    args: Vec<Option<Arg>>,
    /// 已填的真实对象（锚点 + 参数 + 自动点），用于视觉高亮。
    filled: Vec<ObjectId>,
    /// 本次构造自动生成的点（取消时逆序删除）。
    created: Vec<ObjectId>,
    literal: LiteralFill,
    /// 待输入数值：(实参槽, 当前值)。
    numbers: Vec<(u8, f64)>,
}

impl Pending {
    fn next_slot(&self) -> Option<usize> {
        self.args.iter().position(Option::is_none)
    }

    fn all_filled(&self) -> bool {
        self.args.iter().all(Option::is_some)
    }
}

/// 待定信息的只读视图（给渲染层用）。
pub struct PendingInfo<'a> {
    pub action: &'static Action,
    pub awaiting: Awaiting,
    pub filled: &'a [ObjectId],
}

/// 操作管理器：选中 + 构造状态机。
///
/// 约定：构造前最多一个选中对象；构造期间不再改变选中，参数高亮只是
/// [`ViewState`] 的一部分，不进入 `Monkey`。
#[derive(Default)]
pub struct ActionManager {
    selected: Option<ObjectId>,
    pending: Option<Pending>,
}

impl ActionManager {
    pub fn new() -> Self {
        Self::default()
    }

    // ------------------------------------------------------------------
    // 选中（空闲态）
    // ------------------------------------------------------------------

    pub fn selected(&self) -> Option<ObjectId> {
        self.selected
    }

    pub fn is_selected(&self, id: ObjectId) -> bool {
        self.selected == Some(id)
    }

    /// 空闲态选中；构造中忽略。
    pub fn select(&mut self, id: ObjectId) {
        if self.pending.is_none() {
            self.selected = Some(id);
        }
    }

    /// 清空选中；构造中忽略。
    pub fn select_none(&mut self) {
        if self.pending.is_none() {
            self.selected = None;
        }
    }

    /// 文档被整体替换 / 删除对象后重置。
    pub fn reset(&mut self) {
        self.selected = None;
        self.pending = None;
    }

    pub fn is_busy(&self) -> bool {
        self.pending.is_some()
    }

    // ------------------------------------------------------------------
    // 构造
    // ------------------------------------------------------------------

    /// 开始一个操作。若该操作的所有参数都已由选中对象填满，会立即完成。
    pub fn arm(&mut self, monkey: &mut Monkey, action: &'static Action) -> Outcome {
        if self.pending.is_some() {
            return Outcome::Ignored;
        }
        match action.spec {
            ActionSpec::CreatePoint => {
                self.pending = Some(Pending {
                    action,
                    method: None,
                    ins: &[],
                    args: Vec::new(),
                    filled: Vec::new(),
                    created: Vec::new(),
                    literal: LiteralFill::CanvasPoint,
                    numbers: Vec::new(),
                });
                Outcome::Armed
            }
            ActionSpec::Method {
                method,
                bind,
                literal,
            } => {
                let Some(mid) = method_by_name(method) else {
                    return Outcome::Ignored;
                };
                let def = mid.def();
                let mut args: Vec<Option<Arg>> = vec![None; def.ins.len()];
                let mut filled = Vec::with_capacity(bind.len());
                for &slot in bind {
                    let Some(param) = def.ins.get(slot as usize) else {
                        return Outcome::Ignored;
                    };
                    let ParamKind::Ref(kind) = *param else {
                        return Outcome::Ignored;
                    };
                    let Some(sel) = self.selected else {
                        return Outcome::Ignored;
                    };
                    if monkey.kind_of(sel) != Some(kind) {
                        return Outcome::Ignored;
                    }
                    args[slot as usize] = Some(Arg::Id(sel));
                    filled.push(sel);
                }
                let numbers = match literal {
                    LiteralFill::Number { defaults } => def
                        .ins
                        .iter()
                        .enumerate()
                        .filter(|(i, p)| **p == ParamKind::Lit && !bind.contains(&(*i as u8)))
                        .enumerate()
                        .map(|(k, (i, _))| (i as u8, defaults.get(k).copied().unwrap_or(0.0)))
                        .collect(),
                    _ => Vec::new(),
                };
                self.pending = Some(Pending {
                    action,
                    method: Some(mid),
                    ins: def.ins,
                    args,
                    filled,
                    created: Vec::new(),
                    literal,
                    numbers,
                });
                match self.try_commit(monkey) {
                    Outcome::Committed(ids) => Outcome::Committed(ids),
                    _ => Outcome::Armed,
                }
            }
        }
    }

    /// 取消构造并回滚本次自动生成的点（保留构造前的选中）。
    pub fn cancel(&mut self, monkey: &mut Monkey) {
        let Some(p) = self.pending.take() else {
            return;
        };
        // 自动点总是追加在文档末尾，逆序删除不会移动更早的对象 ID。
        for id in p.created.into_iter().rev() {
            let _ = monkey.remove(id);
        }
    }

    /// 从对象列表 / 画布严格点选一个对象。
    pub fn pick_object(&mut self, monkey: &mut Monkey, id: ObjectId) -> Outcome {
        if self.pending.is_none() {
            self.selected = Some(id);
            return Outcome::Selected;
        }
        let Awaiting::Ref(kind) = self.awaiting() else {
            return Outcome::Ignored;
        };
        if monkey.kind_of(id) != Some(kind) {
            return Outcome::Ignored;
        }
        self.fill_current(monkey, id, None)
    }

    /// 画布点击解析出的点：用于点槽、点工具、坐标字面量。
    pub fn apply_point(&mut self, monkey: &mut Monkey, choice: PointChoice) -> Outcome {
        let Some(pending) = self.pending.as_ref() else {
            return Outcome::Ignored;
        };

        // 点工具：直接生成/选中一个点，然后结束。
        if pending.method.is_none() {
            match choice {
                PointChoice::Existing(id) => {
                    if monkey.kind_of(id) != Some(GeoKind::Dot) {
                        return Outcome::Ignored;
                    }
                    self.pending = None;
                    self.selected = Some(id);
                    return Outcome::Selected;
                }
                other => {
                    let Some(id) = create_point(monkey, other) else {
                        return Outcome::Ignored;
                    };
                    self.pending = None;
                    self.selected = None;
                    return Outcome::Committed(vec![id]);
                }
            }
        }

        let Awaiting::Ref(GeoKind::Dot) = self.awaiting() else {
            return Outcome::Ignored;
        };
        let (id, created) = match choice {
            PointChoice::Existing(id) => {
                if monkey.kind_of(id) != Some(GeoKind::Dot) {
                    return Outcome::Ignored;
                }
                (id, None)
            }
            other => {
                let Some(id) = create_point(monkey, other) else {
                    return Outcome::Ignored;
                };
                (id, Some(id))
            }
        };
        self.fill_current(monkey, id, created)
    }

    /// 当前待输入的数值（无则 `None`）。
    pub fn numbers(&self) -> Option<&[(u8, f64)]> {
        let p = self.pending.as_ref()?;
        (!p.numbers.is_empty()).then_some(p.numbers.as_slice())
    }

    /// 可编辑的数值槽（无则 `None`）。
    pub fn numbers_mut(&mut self) -> Option<&mut [(u8, f64)]> {
        let p = self.pending.as_mut()?;
        (!p.numbers.is_empty()).then_some(p.numbers.as_mut_slice())
    }

    /// 把编辑中的数值写入实参（不提交；用于"改完数值再点参数"的场景）。
    pub fn write_numbers(&mut self) {
        let Some(p) = self.pending.as_mut() else {
            return;
        };
        for &(slot, value) in &p.numbers {
            if let Some(arg) = p.args.get_mut(slot as usize) {
                *arg = Some(Arg::Lit(value));
            }
        }
    }

    /// 把当前数值写入实参并尝试完成构造（供待定条的"确定"按钮调用）。
    pub fn commit_numbers(&mut self, monkey: &mut Monkey) -> Outcome {
        if self.numbers().is_none() {
            return Outcome::Ignored;
        }
        self.write_numbers();
        self.try_commit(monkey)
    }

    /// 填充剩余的字面量槽（按顺序），随后尝试完成构造。
    pub fn fill_literals(&mut self, monkey: &mut Monkey, values: &[f64]) -> Outcome {
        let Some(p) = self.pending.as_mut() else {
            return Outcome::Ignored;
        };
        let mut used = 0;
        for (i, arg) in p.args.iter_mut().enumerate() {
            if arg.is_none() && p.ins[i] == ParamKind::Lit {
                let Some(&v) = values.get(used) else {
                    break;
                };
                *arg = Some(Arg::Lit(v));
                used += 1;
            }
        }
        if used == 0 {
            return Outcome::Ignored;
        }
        self.try_commit(monkey)
    }

    fn fill_current(
        &mut self,
        monkey: &mut Monkey,
        id: ObjectId,
        created: Option<ObjectId>,
    ) -> Outcome {
        {
            let Some(p) = self.pending.as_mut() else {
                return Outcome::Ignored;
            };
            let Some(slot) = p.next_slot() else {
                return Outcome::Ignored;
            };
            p.args[slot] = Some(Arg::Id(id));
            p.filled.push(id);
            if let Some(cid) = created {
                p.created.push(cid);
            }
        }
        self.try_commit(monkey)
    }

    fn try_commit(&mut self, monkey: &mut Monkey) -> Outcome {
        if !self.pending.as_ref().is_some_and(Pending::all_filled) {
            return Outcome::Filled;
        }
        let p = self.pending.take().expect("all_filled 蕴含存在 pending");
        let args: Vec<Arg> = p
            .args
            .into_iter()
            .map(|a| a.expect("all_filled 蕴含全部已填"))
            .collect();
        let ids = match p.method {
            Some(method) => monkey.add(method, args),
            None => Vec::new(),
        };
        // 需求：构造完成后回到"选中画布"。
        self.selected = None;
        Outcome::Committed(ids)
    }

    // ------------------------------------------------------------------
    // 状态查询（渲染 / 拾取共享同一事实源）
    // ------------------------------------------------------------------

    pub fn awaiting(&self) -> Awaiting {
        let Some(p) = self.pending.as_ref() else {
            return Awaiting::None;
        };
        if p.method.is_none() {
            return Awaiting::Point;
        }
        let Some(slot) = p.next_slot() else {
            return Awaiting::None;
        };
        match p.ins[slot] {
            ParamKind::Ref(kind) => Awaiting::Ref(kind),
            ParamKind::Lit => Awaiting::Literal(p.literal),
        }
    }

    /// 画布上"亮着"的类型：点槽允许点线/曲线以生成参数点。
    pub fn canvas_focus(&self) -> Option<KindMask> {
        match self.awaiting() {
            Awaiting::Ref(GeoKind::Dot) => Some(
                KindMask::of(GeoKind::Dot)
                    .union(KindMask::of(GeoKind::Line))
                    .union(KindMask::of(GeoKind::Conic)),
            ),
            Awaiting::Ref(kind) => Some(KindMask::of(kind)),
            _ => None,
        }
    }

    /// 对象列表里可点的类型：点槽只接受现成点（列表没有点击位置）。
    pub fn list_focus(&self) -> Option<KindMask> {
        match self.awaiting() {
            Awaiting::None => None,
            Awaiting::Ref(kind) => Some(KindMask::of(kind)),
            Awaiting::Point | Awaiting::Literal(_) => Some(KindMask::NONE),
        }
    }

    pub fn view_state(&self) -> ViewState<'_> {
        ViewState {
            selected: self.selected,
            highlighted: self
                .pending
                .as_ref()
                .map(|p| p.filled.as_slice())
                .unwrap_or(&[]),
            focus: self.canvas_focus(),
        }
    }

    /// 对象列表用的视图态（筛选集合与画布不同：列表不能给线生成参数点）。
    pub fn list_view_state(&self) -> ViewState<'_> {
        ViewState {
            selected: self.selected,
            highlighted: self
                .pending
                .as_ref()
                .map(|p| p.filled.as_slice())
                .unwrap_or(&[]),
            focus: self.list_focus(),
        }
    }

    /// 构造中某个槽位已绑定的对象（字面量参数换算需要）。
    pub fn bound_slot(&self, slot: u8) -> Option<ObjectId> {
        let p = self.pending.as_ref()?;
        match p.args.get(slot as usize)? {
            Some(Arg::Id(id)) => Some(*id),
            _ => None,
        }
    }

    pub fn pending_info(&self) -> Option<PendingInfo<'_>> {
        let p = self.pending.as_ref()?;
        Some(PendingInfo {
            action: p.action,
            awaiting: self.awaiting(),
            filled: &p.filled,
        })
    }

    /// 按钮是否可用：除"点"以外的引用类型必须已存在；
    /// 带 `bind` 的操作必须有类型匹配的选中对象。
    pub fn action_enabled(&self, monkey: &Monkey, action: &'static Action) -> bool {
        self.action_enabled_with(monkey, monkey.kinds_present(), action)
    }

    /// 同上，但复用调用方已算好的"文档中存在哪些类型"。
    pub fn action_enabled_with(
        &self,
        monkey: &Monkey,
        present: KindMask,
        action: &'static Action,
    ) -> bool {
        let ActionSpec::Method { method, bind, .. } = action.spec else {
            return true; // 点工具总是可用
        };
        let Some(mid) = method_by_name(method) else {
            return false;
        };
        let def = mid.def();
        for (i, param) in def.ins.iter().enumerate() {
            let ParamKind::Ref(kind) = *param else {
                continue;
            };
            if bind.contains(&(i as u8)) {
                let Some(sel) = self.selected else {
                    return false;
                };
                if monkey.kind_of(sel) != Some(kind) {
                    return false;
                }
            } else if kind != GeoKind::Dot && !present.contains(kind) {
                return false;
            }
        }
        true
    }
}

/// 生成一个点（自由 / 线上参数 / 曲线参数），返回新对象 ID。
fn create_point(monkey: &mut Monkey, choice: PointChoice) -> Option<ObjectId> {
    let (method, args) = match choice {
        PointChoice::Existing(_) => return None,
        PointChoice::Free { x, y } => ("d_xy_f_f", vec![Arg::Lit(x), Arg::Lit(y)]),
        PointChoice::OnLine { line, t } => ("d_onl_l_f", vec![Arg::Id(line), Arg::Lit(t)]),
        PointChoice::OnConic { conic, t } => ("d_param_c_f", vec![Arg::Id(conic), Arg::Lit(t)]),
    };
    let mid = method_by_name(method)?;
    monkey.add(mid, args).into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey::method::method_by_name;
    use crate::monkey::view::Emphasis;
    use crate::monkey::{Arg, Monkey};

    fn action(ctx: Option<GeoKind>, name: &'static str) -> &'static Action {
        // 从对应上下文的布局里找，保证测试用的就是真实按钮。
        for g in layout::for_selected(ctx).groups {
            for a in g.actions() {
                if a.method_name() == name {
                    return a;
                }
            }
        }
        panic!("布局里找不到操作 {name}");
    }

    fn dot(m: &mut Monkey, x: f64, y: f64) -> ObjectId {
        m.add(
            method_by_name("d_xy_f_f").unwrap(),
            vec![Arg::Lit(x), Arg::Lit(y)],
        )[0]
    }

    #[test]
    fn midpoint_binds_anchor_and_commits() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let b = dot(&mut m, 2.0, 2.0);
        let mut mgr = ActionManager::new();
        mgr.select(a);
        assert_eq!(
            mgr.arm(&mut m, action(Some(GeoKind::Dot), "d_mid_d_d")),
            Outcome::Armed
        );
        assert_eq!(mgr.awaiting(), Awaiting::Ref(GeoKind::Dot));
        assert_eq!(
            mgr.pick_object(&mut m, b),
            Outcome::Committed(vec![ObjectId(7)])
        );
        assert_eq!(m.name_of(ObjectId(7)), "d3");
        assert_eq!(mgr.selected(), None, "完成后回到画布");
        assert!(!mgr.is_busy());
    }

    #[test]
    fn polar_binds_conic_to_slot_zero() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let b = dot(&mut m, 2.0, 0.0);
        let c = m.add(
            method_by_name("c_circle_cp_d_d").unwrap(),
            vec![Arg::Id(a), Arg::Id(b)],
        )[0];
        let mut mgr = ActionManager::new();
        mgr.select(c);
        assert_eq!(
            mgr.arm(&mut m, action(Some(GeoKind::Conic), "l_polar_c_d")),
            Outcome::Armed
        );
        assert_eq!(mgr.awaiting(), Awaiting::Ref(GeoKind::Dot));
        mgr.pick_object(&mut m, a);
        let stmt = m.stmts().last().unwrap();
        assert_eq!(stmt.method.def().name, "l_polar_c_d");
        assert_eq!(stmt.args, vec![Arg::Id(c), Arg::Id(a)], "选中曲线填 0 号槽");
    }

    #[test]
    fn one_click_action_commits_on_arm() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let b = dot(&mut m, 2.0, 0.0);
        let c = m.add(
            method_by_name("c_circle_cp_d_d").unwrap(),
            vec![Arg::Id(a), Arg::Id(b)],
        )[0];
        let mut mgr = ActionManager::new();
        mgr.select(c);
        let out = mgr.arm(&mut m, action(Some(GeoKind::Conic), "d_center_c"));
        assert!(matches!(out, Outcome::Committed(_)));
        assert!(!mgr.is_busy());
        assert_eq!(mgr.selected(), None);
        assert_eq!(m.stmts().last().unwrap().method.def().name, "d_center_c");
    }

    #[test]
    fn point_tool_creates_free_point() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        assert_eq!(mgr.arm(&mut m, action(None, "@point")), Outcome::Armed);
        assert_eq!(mgr.awaiting(), Awaiting::Point);
        let out = mgr.apply_point(&mut m, PointChoice::Free { x: 1.5, y: 2.5 });
        assert!(matches!(out, Outcome::Committed(_)));
        assert_eq!(m.stmts().len(), 1);
        assert_eq!(m.name_of(ObjectId(5)), "d1");
        assert_eq!(m.stmts()[0].args, vec![Arg::Lit(1.5), Arg::Lit(2.5)]);
    }

    #[test]
    fn circle_auto_creates_two_points_then_circle() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        assert_eq!(
            mgr.arm(&mut m, action(None, "c_circle_cp_d_d")),
            Outcome::Armed
        );
        assert_eq!(
            mgr.apply_point(&mut m, PointChoice::Free { x: 0.0, y: 0.0 }),
            Outcome::Filled
        );
        assert_eq!(m.name_of(ObjectId(5)), "d1");
        let out = mgr.apply_point(&mut m, PointChoice::Free { x: 2.0, y: 0.0 });
        assert!(matches!(out, Outcome::Committed(_)));
        let names: Vec<_> = m.stmts().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["d1", "d2", "c1"]);
        assert_eq!(m.stmts()[2].method.def().name, "c_circle_cp_d_d");
        assert_eq!(
            m.stmts()[2].args,
            vec![Arg::Id(ObjectId(5)), Arg::Id(ObjectId(6))]
        );
    }

    #[test]
    fn polar_from_point_anchor() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let b = dot(&mut m, 2.0, 0.0);
        let c = m.add(
            method_by_name("c_circle_cp_d_d").unwrap(),
            vec![Arg::Id(a), Arg::Id(b)],
        )[0];
        let mut mgr = ActionManager::new();
        mgr.select(a);
        assert_eq!(
            mgr.arm(&mut m, action(Some(GeoKind::Dot), "l_polar_d_c")),
            Outcome::Armed
        );
        assert_eq!(mgr.awaiting(), Awaiting::Ref(GeoKind::Conic));
        assert_eq!(
            mgr.pick_object(&mut m, c),
            Outcome::Committed(vec![ObjectId(8)])
        );
        assert_eq!(
            m.stmts().last().unwrap().args,
            vec![Arg::Id(a), Arg::Id(c)],
            "选中点填 0 号槽"
        );
    }

    #[test]
    fn click_on_line_creates_param_helper() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let b = dot(&mut m, 2.0, 0.0);
        let l = m.add(
            method_by_name("l_join_d_d").unwrap(),
            vec![Arg::Id(a), Arg::Id(b)],
        )[0];
        let mut mgr = ActionManager::new();
        mgr.select(a);
        mgr.arm(&mut m, action(Some(GeoKind::Dot), "d_mid_d_d"));
        let out = mgr.apply_point(&mut m, PointChoice::OnLine { line: l, t: 0.5 });
        assert!(matches!(out, Outcome::Committed(_)));
        let names: Vec<_> = m.stmts().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["d1", "d2", "l1", "d3", "d4"]);
        assert_eq!(m.stmts()[3].method.def().name, "d_onl_l_f");
        assert_eq!(m.stmts()[3].args, vec![Arg::Id(l), Arg::Lit(0.5)]);
    }

    #[test]
    fn action_availability_follows_present_kinds() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let mut mgr = ActionManager::new();
        mgr.select(a);
        let polar = action(Some(GeoKind::Dot), "l_polar_d_c");
        assert!(!mgr.action_enabled(&m, polar), "没有曲线时极线应置灰");

        let b = dot(&mut m, 2.0, 0.0);
        m.add(
            method_by_name("c_circle_cp_d_d").unwrap(),
            vec![Arg::Id(a), Arg::Id(b)],
        );
        assert!(mgr.action_enabled(&m, polar), "有曲线后极线可用");
    }

    #[test]
    fn number_literal_circle_radius() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let mut mgr = ActionManager::new();
        mgr.select(a);
        let action = action(Some(GeoKind::Dot), "c_circle_cr_d_f");
        assert_eq!(mgr.arm(&mut m, action), Outcome::Armed);
        let numbers = mgr.numbers_mut().expect("应有半径输入");
        assert_eq!(numbers.len(), 1);
        assert_eq!(numbers[0].1, 1.0);
        numbers[0].1 = 2.5;
        assert!(matches!(mgr.commit_numbers(&mut m), Outcome::Committed(_)));
        assert_eq!(
            m.stmts().last().unwrap().args,
            vec![Arg::Id(a), Arg::Lit(2.5)]
        );
    }

    #[test]
    fn number_literal_six_coefficients() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let action = action(None, "c_quad_f_f_f_f_f_f");
        assert_eq!(mgr.arm(&mut m, action), Outcome::Armed);
        let numbers = mgr.numbers_mut().expect("应有六个系数");
        assert_eq!(numbers.len(), 6);
        for (k, (_, value)) in numbers.iter_mut().enumerate() {
            *value = k as f64 + 0.5;
        }
        assert!(matches!(mgr.commit_numbers(&mut m), Outcome::Committed(_)));
        let args = &m.stmts().last().unwrap().args;
        assert_eq!(args.len(), 6);
        assert_eq!(args[0], Arg::Lit(0.5));
        assert_eq!(args[5], Arg::Lit(5.5));
    }

    #[test]
    fn cancel_rolls_back_two_helpers() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        mgr.arm(&mut m, action(None, "c_circle_3d_d_d_d"));
        mgr.apply_point(&mut m, PointChoice::Free { x: 0.0, y: 0.0 });
        mgr.apply_point(&mut m, PointChoice::Free { x: 1.0, y: 0.0 });
        assert_eq!(m.stmts().len(), 2);
        mgr.cancel(&mut m);
        assert_eq!(m.stmts().len(), 0);
    }

    #[test]
    fn cancel_rolls_back_created_points() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        mgr.arm(&mut m, action(None, "c_circle_cp_d_d"));
        mgr.apply_point(&mut m, PointChoice::Free { x: 0.0, y: 0.0 });
        assert_eq!(m.stmts().len(), 1);
        mgr.cancel(&mut m);
        assert_eq!(m.stmts().len(), 0, "取消后自动点被回滚");
        assert!(!mgr.is_busy());
    }

    #[test]
    fn focus_masks_differ_between_canvas_and_list() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let b = dot(&mut m, 2.0, 2.0);
        let mut mgr = ActionManager::new();
        mgr.select(a);
        mgr.arm(&mut m, action(Some(GeoKind::Dot), "d_mid_d_d"));
        let canvas = mgr.canvas_focus().unwrap();
        assert!(canvas.contains(GeoKind::Line) && canvas.contains(GeoKind::Conic));
        let list = mgr.list_focus().unwrap();
        assert!(list.contains(GeoKind::Dot));
        assert!(!list.contains(GeoKind::Line), "列表不能给线生成参数点");
        let _ = b;
    }

    #[test]
    fn cancel_keeps_anchor() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let mut mgr = ActionManager::new();
        mgr.select(a);
        mgr.arm(&mut m, action(Some(GeoKind::Dot), "d_mid_d_d"));
        mgr.cancel(&mut m);
        assert_eq!(mgr.selected(), Some(a), "取消后保留构造前的选中");
        assert_eq!(m.stmts().len(), 1);
    }

    #[test]
    fn dimming_derives_from_pending_slot() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let b = dot(&mut m, 2.0, 2.0);
        let mut mgr = ActionManager::new();
        mgr.select(a);
        mgr.arm(&mut m, action(Some(GeoKind::Dot), "d_mid_d_d"));
        let view = mgr.view_state();
        assert_eq!(view.emphasis(a, GeoKind::Dot), Emphasis::Highlighted);
        assert_eq!(view.emphasis(b, GeoKind::Dot), Emphasis::Normal);
        assert_eq!(view.emphasis(ObjectId(0), GeoKind::Qdot), Emphasis::Dimmed);
    }
}
