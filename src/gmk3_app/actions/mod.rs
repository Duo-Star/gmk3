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
pub mod pending;
pub mod point;
pub mod render;

use crate::i18n::Text;
use crate::lang::Lang;
use crate::monkey::method::{ArgValue, MethodId, ParamKind, method_by_name};
use crate::monkey::{Arg, GeoKind, GeoObject, Monkey, NameError, ObjectId};
use crate::scene::state::{KindMask, ViewState};
use crate::view::complex::ComplexFace;

/// 操作栏上下文：画布（无选中）或某类型的单个选中对象。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionCtx {
    Canvas,
    Kind(GeoKind),
}

/// 操作栏一级分类（桌面操作栏左侧分类列 / 竖屏操作页下拉）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionTab {
    /// 对象上下文：只以当前对象为几何输入的属性/导出操作。
    Properties,
    /// 对象上下文：需要其他对象或额外参数参与的关联操作。
    Relations,
    /// 对象上下文：返回 Bool 的几何谓词方法。
    Predicates,
    /// Bool 对象上下文：布尔运算（与 / 或 / 非 / 异或等）。
    Logic,
    /// 实数对象上下文：实数运算与函数。
    Real,
    /// 画布上下文：一般构造。
    Construct,
    /// 画布上下文：复合对象构造。
    Composites,
}

impl ActionTab {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            ActionTab::Properties => Text::ActTabProperties.text(lang),
            ActionTab::Relations => Text::ActTabRelations.text(lang),
            ActionTab::Predicates => Text::ActTabPredicates.text(lang),
            ActionTab::Logic => Text::ActTabLogic.text(lang),
            ActionTab::Real => Text::ActTabReal.text(lang),
            ActionTab::Construct => Text::ActTabConstruct.text(lang),
            ActionTab::Composites => Text::ActGroupComposites.text(lang),
        }
    }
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
    /// 画布空白处自由点（齐次坐标；有限点 z=1，灭线吸附点 z=0）。
    Free { x: f64, y: f64, z: f64 },
    /// 复仿射视图自由点：六个实分量 `[x_re, x_im, y_re, y_im, z_re, z_im]`。
    FreeComplex {
        x_re: f64,
        x_im: f64,
        y_re: f64,
        y_im: f64,
        z_re: f64,
        z_im: f64,
    },
    /// 点在直线上（参数已算好）。
    OnLine { line: ObjectId, t: f64 },
    /// 点在圆锥曲线上（外层角度参数 θ 已算好，弧度）。
    OnConic { conic: ObjectId, theta: f64 },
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
    /// 复仿射视图两面取点：第一面点击已暂存为虚影，等待另一复面点击。
    PointStaged,
    /// 构造完成，返回新生成的对象 ID（多输出可能有多个）。
    Committed(Vec<ObjectId>),
}

/// 点工具的输出类型（用于名字建议）。
const POINT_OUTS: &[GeoKind] = &[GeoKind::Dot];

/// 槽位在 UI 里的输入方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotInput {
    /// 需要点选一个指定类型的对象。
    Object(GeoKind),
    /// 可拖动 / 键入的数值。
    Number,
    /// 在画布上点击直线取参数。
    OnLine,
    /// 在画布上点击曲线取参数。
    OnCurve,
    /// 点工具：在画布上点击取位置。
    CanvasPoint,
}

/// 一个参数槽的只读快照。
#[derive(Clone, Copy, Debug)]
pub struct SlotInfo {
    /// 签名下标；点工具为 `None`。
    pub index: Option<u8>,
    pub input: SlotInput,
    pub arg: Option<Arg>,
    /// 数值槽当前值。
    pub number: Option<f64>,
    /// 该槽由按钮的 `bind` 预填（来自构造前的选中对象）。
    pub bound: bool,
    /// 下一个需要填写的槽。
    pub current: bool,
    /// 该槽对象是本次构造自动生成的。
    pub created: bool,
}

/// 一个输出名字的只读快照。
#[derive(Clone, Debug)]
pub struct OutputInfo {
    pub kind: GeoKind,
    pub name: String,
    pub error: Option<NameError>,
}

/// 待定信息的只读快照（owned；渲染层可自由持有并继续 `&mut mgr`）。
#[derive(Clone)]
pub struct PendingInfo {
    pub action: &'static Action,
    pub method: Option<MethodId>,
    pub slots: Vec<SlotInfo>,
    pub outputs: Vec<OutputInfo>,
    pub awaiting: Awaiting,
    pub can_step_back: bool,
    /// 所有槽位都已就绪（数值默认值也算就绪）。
    pub all_ready: bool,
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
    /// 本次构造自动生成的点：(实参槽, 对象)。取消 / 退回时逆序删除。
    created: Vec<(u8, ObjectId)>,
    literal: LiteralFill,
    /// 待输入数值：(实参槽, 当前值)。
    numbers: Vec<(u8, f64)>,
    /// 输出的自定义名字；`None` = 自动名（每帧按当前文档重新建议）。
    names: Vec<Option<String>>,
    /// 复仿射视图两面取点暂存：已点击的第一个复面及其面内世界坐标。
    staged_complex: Option<ComplexPointStaged>,
}

/// 复仿射视图两面复点取点的第一面暂存。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ComplexPointStaged {
    pub face: ComplexFace,
    /// 该面两条坐标轴上的世界坐标值（顺序同 `ComplexFace::axes`）。
    pub a: f64,
    pub b: f64,
}

impl Pending {
    fn next_slot(&self) -> Option<usize> {
        self.args.iter().position(Option::is_none)
    }

    fn all_filled(&self) -> bool {
        self.args.iter().all(Option::is_some)
    }

    /// 该槽是否由按钮的 `bind` 预填。
    fn is_bound(&self, slot: u8) -> bool {
        match self.action.spec {
            ActionSpec::Method { bind, .. } => bind.contains(&slot),
            ActionSpec::CreatePoint => false,
        }
    }

    /// 槽位是否已经就绪（数值槽有值即就绪，不必先写入实参）。
    fn slot_ready(&self, index: usize) -> bool {
        match self.ins[index] {
            ParamKind::Ref(_) => self.args[index].is_some(),
            ParamKind::Float => match self.literal {
                LiteralFill::Number { .. } => {
                    self.numbers.iter().any(|(slot, _)| *slot == index as u8)
                }
                _ => self.args[index].is_some(),
            },
        }
    }

    /// 从实参重建画布高亮缓存。
    fn refresh_filled(&mut self) {
        self.filled = self
            .args
            .iter()
            .filter_map(|arg| match arg {
                Some(Arg::Id(id)) => Some(*id),
                _ => None,
            })
            .collect();
    }

    /// 计算当前生效的输出名字：自定义名优先，其余按当前文档重新建议。
    ///
    /// 自动名每帧重算，避免画布上刚生成的参数点占用了提前建议的名字。
    fn effective_names(&self, monkey: &Monkey) -> Vec<String> {
        let outs = self.method.map(|m| m.def().outs).unwrap_or(POINT_OUTS);
        let mut used: Vec<String> = Vec::new();
        let mut names = Vec::with_capacity(outs.len());
        for (i, kind) in outs.iter().enumerate() {
            if let Some(custom) = self.names.get(i).and_then(Option::as_ref) {
                used.push(custom.clone());
                names.push(custom.clone());
                continue;
            }
            let prefix = kind.name_prefix();
            let name = (1u64..)
                .map(|n| format!("{prefix}{n}"))
                .find(|name| monkey.validate_name(name).is_ok() && !used.contains(name))
                .expect("编号空间无限");
            used.push(name.clone());
            names.push(name);
        }
        names
    }

    /// 逐输出校验名字；同批重名时，后面的那个报 `Taken`。
    fn name_errors(&self, monkey: &Monkey) -> Vec<Option<NameError>> {
        let names = self.effective_names(monkey);
        let mut errors = Vec::with_capacity(names.len());
        for (i, name) in names.iter().enumerate() {
            let mut err = if self.names.get(i).is_some_and(Option::is_some) {
                monkey.validate_name(name).err()
            } else {
                None
            };
            if err.is_none() && names[..i].contains(name) {
                err = Some(NameError::Taken);
            }
            errors.push(err);
        }
        errors
    }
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

    /// 当前构造按钮（ribbon 高亮用）。
    pub fn armed_action(&self) -> Option<&'static Action> {
        self.pending.as_ref().map(|p| p.action)
    }

    /// 复仿射视图两面取点过程中已暂存的第一面点击。
    pub(crate) fn staged_complex_point(&self) -> Option<ComplexPointStaged> {
        self.pending.as_ref().and_then(|p| p.staged_complex)
    }

    /// 设置/清除复仿射两面取点的第一面暂存；无待定构造时返回 false。
    pub(crate) fn set_staged_complex_point(&mut self, staged: Option<ComplexPointStaged>) -> bool {
        let Some(p) = self.pending.as_mut() else {
            return false;
        };
        p.staged_complex = staged;
        true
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
                    names: vec![None],
                    staged_complex: None,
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
                    let need = match *param {
                        ParamKind::Ref(kind) => kind,
                        ParamKind::Float => GeoKind::Float,
                    };
                    let Some(sel) = self.selected else {
                        return Outcome::Ignored;
                    };
                    if monkey.kind_of(sel) != Some(need) {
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
                        .filter(|(i, p)| **p == ParamKind::Float && !bind.contains(&(*i as u8)))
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
                    names: vec![None; def.outs.len()],
                    staged_complex: None,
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
        for (_, id) in p.created.into_iter().rev() {
            let _ = monkey.remove(id);
        }
    }

    /// 退回至第 `slot` 个实参之前：清空该槽及之后的所有非绑定引用槽。
    ///
    /// 非绑定槽总是按下标升序填写，因此这里等价于截断最后几步；
    /// 绑定槽（来自构造前的选中对象）不会被退回。
    pub fn rewind_to(&mut self, monkey: &mut Monkey, slot: u8) -> bool {
        let Some(p) = self.pending.as_mut() else {
            return false;
        };
        let index = slot as usize;
        if index >= p.args.len() || p.is_bound(slot) || p.args[index].is_none() {
            return false;
        }
        let mut cleared = Vec::new();
        for i in index..p.args.len() {
            if matches!(p.ins[i], ParamKind::Ref(_)) && !p.is_bound(i as u8) && p.args[i].is_some()
            {
                p.args[i] = None;
                cleared.push(i as u8);
            }
        }
        // 逆创建序删除自动点：被清掉的自动点一定是较新的后缀，
        // 因此不会移动更早对象的 ID。
        for (created_slot, id) in p.created.iter().rev() {
            if cleared.contains(created_slot) {
                let _ = monkey.remove(*id);
            }
        }
        p.created.retain(|(s, _)| !cleared.contains(s));
        if !cleared.is_empty() {
            p.staged_complex = None;
        }
        p.refresh_filled();
        true
    }

    /// 撤销最后一个已填的非绑定对象槽。
    pub fn step_back(&mut self, monkey: &mut Monkey) -> bool {
        let Some(p) = self.pending.as_ref() else {
            return false;
        };
        let slot = (0..p.args.len()).rev().find(|&i| {
            matches!(p.ins[i], ParamKind::Ref(_)) && !p.is_bound(i as u8) && p.args[i].is_some()
        });
        match slot {
            Some(index) => self.rewind_to(monkey, index as u8),
            None => false,
        }
    }

    /// 从对象列表 / 画布严格点选一个对象。
    ///
    /// 等待实数（`f`）参数的槽也接受从对象列表点选的实数变量。
    pub fn pick_object(&mut self, monkey: &mut Monkey, id: ObjectId) -> Outcome {
        if self.pending.is_none() {
            self.selected = Some(id);
            return Outcome::Selected;
        }
        let kind = monkey.kind_of(id);
        match self.awaiting() {
            Awaiting::Ref(need) if kind == Some(need) => self.fill_current(monkey, id, None),
            Awaiting::Literal(_) if kind == Some(GeoKind::Float) => {
                self.fill_current(monkey, id, None)
            }
            _ => Outcome::Ignored,
        }
    }

    /// 画布点击解析出的点：用于点槽、点工具、坐标字面量。
    pub fn apply_point(&mut self, monkey: &mut Monkey, choice: PointChoice) -> Outcome {
        let Some(pending) = self.pending.as_ref() else {
            return Outcome::Ignored;
        };
        let point_tool = pending.method.is_none();
        let name = if point_tool {
            pending.effective_names(monkey).into_iter().next()
        } else {
            None
        };

        // 点工具：直接生成/选中一个点，然后结束。
        if point_tool {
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
                    let Some(id) = create_point(monkey, other, name.as_deref()) else {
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
                let Some(id) = create_point(monkey, other, None) else {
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

    /// 按实参下标取数值槽的可编辑值。
    pub fn number_mut(&mut self, slot: u8) -> Option<&mut f64> {
        let p = self.pending.as_mut()?;
        p.numbers
            .iter_mut()
            .find(|(s, _)| *s == slot)
            .map(|(_, value)| value)
    }

    /// 把当前待定的 `f` 参数槽设为全局时间 `T!`。
    pub fn set_slot_time(&mut self, slot: u8) -> bool {
        let Some(p) = self.pending.as_mut() else {
            return false;
        };
        if !matches!(p.ins.get(slot as usize), Some(ParamKind::Float)) {
            return false;
        }
        p.args[slot as usize] = Some(Arg::Time);
        true
    }

    /// 把 `T!` 槽恢复为未填（数值槽仍使用其默认数字值）。
    pub fn clear_slot_time(&mut self, slot: u8) -> bool {
        let Some(p) = self.pending.as_mut() else {
            return false;
        };
        if p.args.get(slot as usize).copied() != Some(Some(Arg::Time)) {
            return false;
        }
        p.args[slot as usize] = None;
        true
    }

    /// 清空某个实数（`f`）槽的非绑定实参（实数变量引用 / 时间 / 字面量）。
    pub fn clear_slot_arg(&mut self, slot: u8) -> bool {
        let Some(p) = self.pending.as_mut() else {
            return false;
        };
        if !matches!(p.ins.get(slot as usize), Some(ParamKind::Float)) || p.is_bound(slot) {
            return false;
        }
        if p.args.get(slot as usize).copied().flatten().is_none() {
            return false;
        }
        p.args[slot as usize] = None;
        true
    }

    /// 把编辑中的数值写入实参（不提交；用于"改完数值再点参数"的场景）。
    pub fn write_numbers(&mut self) {
        let Some(p) = self.pending.as_mut() else {
            return;
        };
        for &(slot, value) in &p.numbers {
            if let Some(arg) = p.args.get_mut(slot as usize)
                && arg.is_none()
            {
                *arg = Some(Arg::Lit(value));
            }
        }
    }

    /// 把当前数值写入实参并尝试完成构造（供待定条的「构造」按钮调用）。
    pub fn commit(&mut self, monkey: &mut Monkey) -> Outcome {
        self.write_numbers();
        self.try_commit(monkey)
    }

    /// 兼容旧调用：数值槽提交。
    pub fn commit_numbers(&mut self, monkey: &mut Monkey) -> Outcome {
        if self.numbers().is_none() {
            return Outcome::Ignored;
        }
        self.commit(monkey)
    }

    /// 设置某个输出的自定义名字。
    pub fn set_name(&mut self, index: usize, name: String) {
        if let Some(slot) = self.pending.as_mut().and_then(|p| p.names.get_mut(index)) {
            *slot = Some(name);
        }
    }

    /// 填充剩余的字面量槽（按顺序），随后尝试完成构造。
    pub fn fill_literals(&mut self, monkey: &mut Monkey, values: &[f64]) -> Outcome {
        let Some(p) = self.pending.as_mut() else {
            return Outcome::Ignored;
        };
        let mut used = 0;
        for (i, arg) in p.args.iter_mut().enumerate() {
            if arg.is_none() && p.ins[i] == ParamKind::Float {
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
            p.staged_complex = None;
            if let Some(cid) = created {
                p.created.push((slot as u8, cid));
            }
        }
        self.try_commit(monkey)
    }

    fn try_commit(&mut self, monkey: &mut Monkey) -> Outcome {
        let Some(p) = self.pending.as_ref() else {
            return Outcome::Ignored;
        };
        if !p.all_filled() || p.method.is_none() {
            return Outcome::Filled;
        }
        // 名字非法 / 重名时不提交，待定条继续显示错误。
        if p.name_errors(monkey).iter().any(Option::is_some) {
            return Outcome::Filled;
        }
        let p = self.pending.take().expect("上方已确认存在 pending");
        let args: Vec<Arg> = p
            .args
            .iter()
            .map(|a| a.expect("all_filled 蕴含全部已填"))
            .collect();
        let method = p.method.expect("点工具已提前返回");
        let names = p.effective_names(monkey);
        match monkey.add_named(method, args, &names) {
            Ok(ids) => {
                // 需求：构造完成后回到"选中画布"。
                self.selected = None;
                Outcome::Committed(ids)
            }
            Err(_) => {
                // 名字在提交瞬间失效：恢复待定状态，让用户改名。
                self.pending = Some(p);
                Outcome::Filled
            }
        }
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
            ParamKind::Float => Awaiting::Literal(p.literal),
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

    /// 等待对象参数时，鼠标贴近的候选对象。
    ///
    /// 使用与 `handle_click` 完全相同的 `scene::query::pick` + `KindMask::of(kind)`，
    /// 因此高亮的对象就是点击会选中的对象。点参数走实时点预览，不返回候选。
    pub fn hover_candidate(
        &self,
        monkey: &Monkey,
        view: &crate::view::ViewData,
        viewport_pt: [f32; 2],
        ndc: [f64; 2],
    ) -> Option<ObjectId> {
        match self.awaiting() {
            Awaiting::Ref(kind) if kind != GeoKind::Dot => {
                crate::scene::query::pick(monkey, view, viewport_pt, ndc, Some(KindMask::of(kind)))
            }
            _ => None,
        }
    }

    /// 只剩最后一个参数时，用实时预览值构造临时预览对象（不写回 Monkey）。
    ///
    /// 已填参数与数值槽按当前待定状态解析；唯一未填槽取：
    /// - `Ref(kind != Dot)`：鼠标贴近的候选对象 `hovered`；
    /// - `Ref(Dot)`：实时点预览 `live_point.dot`；
    /// - `LiteralFill::OnLine` / `OnCurve`：实时预览参数 `live_point.param`。
    ///
    /// 通过方法表的纯函数 `MethodDef::eval` 求值，返回与正式构造相同的输出几何。
    pub fn pending_preview(
        &self,
        monkey: &Monkey,
        time: f64,
        live_point: Option<crate::gmk3_app::actions::point::PointPreview>,
        hovered: Option<ObjectId>,
    ) -> Option<Vec<GeoObject>> {
        #[derive(Clone, Copy)]
        enum PreviewArg {
            Ref(GeoObject),
            Lit(f64),
        }

        let p = self.pending.as_ref()?;
        let method = p.method?;
        // 复仿射两面取点的单面暂存预览还不是完整点，不用于构造临时预览。
        if live_point.is_some_and(|lp| {
            lp.kind == crate::gmk3_app::actions::point::PointPreviewKind::ComplexPartial
        }) {
            return None;
        }
        let mut preview_args: Vec<Option<PreviewArg>> = vec![None; p.ins.len()];
        let mut missing: Vec<usize> = Vec::new();
        for i in 0..p.ins.len() {
            if let Some(arg) = p.args[i] {
                preview_args[i] = Some(match arg {
                    Arg::Id(id) => PreviewArg::Ref(*monkey.value_of(id)?),
                    Arg::Lit(x) => PreviewArg::Lit(x),
                    Arg::Time => PreviewArg::Lit(time),
                });
            } else if matches!(p.ins[i], ParamKind::Float)
                && matches!(p.literal, LiteralFill::Number { .. })
                && let Some((_, value)) = p.numbers.iter().find(|(slot, _)| *slot == i as u8)
            {
                preview_args[i] = Some(PreviewArg::Lit(*value));
            } else {
                missing.push(i);
            }
        }
        if missing.len() > 1 {
            return None;
        }
        if let Some(&slot) = missing.first() {
            let arg = match p.ins[slot] {
                ParamKind::Ref(GeoKind::Dot) => {
                    let preview = live_point?;
                    PreviewArg::Ref(GeoObject::Dot(preview.dot))
                }
                ParamKind::Ref(kind) => {
                    let id = hovered?;
                    if monkey.kind_of(id) != Some(kind) {
                        return None;
                    }
                    PreviewArg::Ref(*monkey.value_of(id)?)
                }
                ParamKind::Float => match p.literal {
                    LiteralFill::OnLine { .. } | LiteralFill::OnCurve { .. } => {
                        PreviewArg::Lit(live_point?.param?)
                    }
                    _ => return None,
                },
            };
            preview_args[slot] = Some(arg);
        }
        let values: Vec<ArgValue<'_>> = preview_args
            .iter()
            .map(|arg| {
                Some(match arg.as_ref()? {
                    PreviewArg::Ref(object) => ArgValue::Ref(object),
                    PreviewArg::Lit(x) => ArgValue::Lit(*x),
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some((method.def().eval)(&values))
    }

    pub fn view_state(&self) -> ViewState<'_> {
        self.view_state_with_hover(None)
    }

    /// 画布视图态：额外带上鼠标贴近的等待参数候选对象。
    pub fn view_state_with_hover(&self, hovered: Option<ObjectId>) -> ViewState<'_> {
        ViewState {
            selected: self.selected,
            highlighted: self
                .pending
                .as_ref()
                .map(|p| p.filled.as_slice())
                .unwrap_or(&[]),
            hovered,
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
            hovered: None,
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

    pub fn pending_info(&self, monkey: &Monkey) -> Option<PendingInfo> {
        let p = self.pending.as_ref()?;

        let mut slots = Vec::with_capacity(p.ins.len().max(1));
        if p.method.is_none() {
            slots.push(SlotInfo {
                index: None,
                input: SlotInput::CanvasPoint,
                arg: None,
                number: None,
                bound: false,
                current: true,
                created: false,
            });
        } else {
            for (i, param) in p.ins.iter().enumerate() {
                let input = match *param {
                    ParamKind::Ref(kind) => SlotInput::Object(kind),
                    ParamKind::Float => match p.literal {
                        LiteralFill::OnLine { .. } => SlotInput::OnLine,
                        LiteralFill::OnCurve { .. } => SlotInput::OnCurve,
                        LiteralFill::CanvasPoint => SlotInput::CanvasPoint,
                        LiteralFill::Number { .. } | LiteralFill::None => SlotInput::Number,
                    },
                };
                slots.push(SlotInfo {
                    index: Some(i as u8),
                    input,
                    arg: p.args[i],
                    number: p
                        .numbers
                        .iter()
                        .find(|(slot, _)| *slot == i as u8)
                        .map(|(_, value)| *value),
                    bound: p.is_bound(i as u8),
                    current: false,
                    created: p.created.iter().any(|(slot, _)| *slot == i as u8),
                });
            }

            // 第一个未就绪槽 = 当前槽。
            let ready: Vec<bool> = (0..p.ins.len()).map(|i| p.slot_ready(i)).collect();
            if let Some(current) = ready.iter().position(|r| !r) {
                slots[current].current = true;
            }
        }

        let all_ready = if p.method.is_none() {
            false
        } else {
            (0..p.ins.len()).all(|i| p.slot_ready(i))
        };
        let can_step_back = (0..p.args.len()).any(|i| {
            matches!(p.ins[i], ParamKind::Ref(_)) && !p.is_bound(i as u8) && p.args[i].is_some()
        });

        let outs = p.method.map(|m| m.def().outs).unwrap_or(POINT_OUTS);
        let names = p.effective_names(monkey);
        let errors = p.name_errors(monkey);
        let outputs = outs
            .iter()
            .enumerate()
            .map(|(i, kind)| OutputInfo {
                kind: *kind,
                name: names.get(i).cloned().unwrap_or_default(),
                error: errors.get(i).copied().flatten(),
            })
            .collect();

        Some(PendingInfo {
            action: p.action,
            method: p.method,
            slots,
            outputs,
            awaiting: self.awaiting(),
            can_step_back,
            all_ready,
        })
    }

    /// 按钮是否可用：除"点"以外的引用类型必须已存在；
    /// 带 `bind` 的操作必须有类型匹配的选中对象。
    pub fn action_enabled(&self, monkey: &Monkey, action: &'static Action) -> bool {
        self.action_enabled_with(monkey, crate::scene::query::kinds_present(monkey), action)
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
fn create_point(monkey: &mut Monkey, choice: PointChoice, name: Option<&str>) -> Option<ObjectId> {
    let (method, args, source) = match choice {
        PointChoice::Existing(_) => return None,
        PointChoice::Free { x, y, z } => (
            "d_xyz_f_f_f",
            vec![Arg::Lit(x), Arg::Lit(y), Arg::Lit(z)],
            None,
        ),
        PointChoice::FreeComplex {
            x_re,
            x_im,
            y_re,
            y_im,
            z_re,
            z_im,
        } => (
            "d_cxyz_f_f_f_f_f_f",
            vec![
                Arg::Lit(x_re),
                Arg::Lit(x_im),
                Arg::Lit(y_re),
                Arg::Lit(y_im),
                Arg::Lit(z_re),
                Arg::Lit(z_im),
            ],
            None,
        ),
        PointChoice::OnLine { line, t } => {
            ("d_onl_l_f", vec![Arg::Id(line), Arg::Lit(t)], Some(line))
        }
        PointChoice::OnConic { conic, theta } => (
            "d_param_c_f",
            vec![Arg::Id(conic), Arg::Lit(theta)],
            Some(conic),
        ),
    };
    let mid = method_by_name(method)?;
    let id = match name {
        Some(name) => {
            let names = [name.to_owned()];
            monkey
                .add_named(mid, args, &names)
                .ok()?
                .into_iter()
                .next()?
        }
        None => monkey.add(mid, args).into_iter().next()?,
    };
    // 吸附到对象生成的参数点：自动继承该对象的色板颜色。
    if let Some(source) = source {
        let color = monkey.style_of(source).map(|s| s.color).unwrap_or_default();
        if let Some(mut style) = monkey.style_of(id).copied() {
            style.color = color;
            let _ = monkey.set_style(id, style);
        }
    }
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey::method::method_by_name;
    use crate::monkey::{Arg, Monkey};
    use crate::scene::state::Emphasis;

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
        let out = mgr.apply_point(
            &mut m,
            PointChoice::Free {
                x: 1.5,
                y: 2.5,
                z: 1.0,
            },
        );
        assert!(matches!(out, Outcome::Committed(_)));
        assert_eq!(m.stmts().len(), 1);
        assert_eq!(m.name_of(ObjectId(5)), "d1");
        assert_eq!(m.stmts()[0].method.def().name, "d_xyz_f_f_f");
        assert_eq!(
            m.stmts()[0].args,
            vec![Arg::Lit(1.5), Arg::Lit(2.5), Arg::Lit(1.0)]
        );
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
            mgr.apply_point(
                &mut m,
                PointChoice::Free {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0
                }
            ),
            Outcome::Filled
        );
        assert_eq!(m.name_of(ObjectId(5)), "d1");
        let out = mgr.apply_point(
            &mut m,
            PointChoice::Free {
                x: 2.0,
                y: 0.0,
                z: 1.0,
            },
        );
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
    fn click_on_line_creates_param_helper_inherits_color() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let b = dot(&mut m, 2.0, 0.0);
        let l = m.add(
            method_by_name("l_join_d_d").unwrap(),
            vec![Arg::Id(a), Arg::Id(b)],
        )[0];
        let mut line_style = *m.style_of(l).unwrap();
        line_style.color = crate::monkey::theme::Palette::Red;
        m.set_style(l, line_style).unwrap();
        let mut mgr = ActionManager::new();
        mgr.select(a);
        mgr.arm(&mut m, action(Some(GeoKind::Dot), "d_mid_d_d"));
        let out = mgr.apply_point(&mut m, PointChoice::OnLine { line: l, t: 0.5 });
        assert!(matches!(out, Outcome::Committed(_)));
        let names: Vec<_> = m.stmts().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["d1", "d2", "l1", "d3", "d4"]);
        assert_eq!(m.stmts()[3].method.def().name, "d_onl_l_f");
        assert_eq!(m.stmts()[3].args, vec![Arg::Id(l), Arg::Lit(0.5)]);
        assert_eq!(
            m.stmts()[3].style.color,
            crate::monkey::theme::Palette::Red,
            "线上新点应继承直线颜色"
        );
        assert_eq!(
            m.stmts()[4].style.color,
            crate::monkey::theme::Palette::Atom,
            "自由点仍用默认色"
        );
    }

    #[test]
    fn bool_operations_arm_and_commit_from_selected_bool() {
        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let b = dot(&mut m, 2.0, 0.0);
        let c = dot(&mut m, 0.0, 2.0);
        let l = m.add(
            method_by_name("l_join_d_d").unwrap(),
            vec![Arg::Id(a), Arg::Id(b)],
        )[0];
        let p = m.add(
            method_by_name("b_on_d_l").unwrap(),
            vec![Arg::Id(a), Arg::Id(l)],
        )[0];
        let q = m.add(
            method_by_name("b_on_d_l").unwrap(),
            vec![Arg::Id(c), Arg::Id(l)],
        )[0];
        m.solve();
        let bool_value = |m: &Monkey, id: ObjectId| match m.value_of(id) {
            Some(crate::monkey::GeoObject::Bool(v)) => *v,
            other => panic!("应为布尔，实际 {other:?}"),
        };
        assert!(bool_value(&m, p));
        assert!(!bool_value(&m, q));

        let bool_action = |name: &'static str| {
            layout::for_selected(Some(GeoKind::Bool))
                .groups
                .iter()
                .flat_map(Group::actions)
                .find(|a| a.method_name() == name)
                .unwrap_or_else(|| panic!("Bool 布局缺少 {name}"))
        };
        let mut mgr = ActionManager::new();
        mgr.select(p);
        let not_out = mgr.arm(&mut m, bool_action("b_not_b"));
        let Outcome::Committed(not_ids) = not_out else {
            panic!("一元布尔运算应在 arm 时直接提交：{not_out:?}");
        };
        m.solve();
        assert!(!bool_value(&m, not_ids[0]));

        mgr.select(p);
        assert_eq!(mgr.arm(&mut m, bool_action("b_and_b_b")), Outcome::Armed);
        assert_eq!(mgr.awaiting(), Awaiting::Ref(GeoKind::Bool));
        let out = mgr.pick_object(&mut m, q);
        let Outcome::Committed(and_ids) = out else {
            panic!("二元布尔运算应提交：{out:?}");
        };
        m.solve();
        assert!(!bool_value(&m, and_ids[0]));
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
        let action = action(None, "c_circle_cr_d_f");
        assert_eq!(mgr.arm(&mut m, action), Outcome::Armed);
        assert_eq!(mgr.pick_object(&mut m, a), Outcome::Filled);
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
        mgr.apply_point(
            &mut m,
            PointChoice::Free {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
        );
        mgr.apply_point(
            &mut m,
            PointChoice::Free {
                x: 1.0,
                y: 0.0,
                z: 1.0,
            },
        );
        assert_eq!(m.stmts().len(), 2);
        mgr.cancel(&mut m);
        assert_eq!(m.stmts().len(), 0);
    }

    #[test]
    fn cancel_rolls_back_created_points() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        mgr.arm(&mut m, action(None, "c_circle_cp_d_d"));
        mgr.apply_point(
            &mut m,
            PointChoice::Free {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
        );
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
    fn pending_slots_follow_signature_order() {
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
        let info = mgr.pending_info(&m).expect("应在构造中");
        assert_eq!(info.slots.len(), 2);
        assert_eq!(info.slots[0].index, Some(0));
        assert!(info.slots[0].bound, "选中曲线预填 0 号槽");
        assert_eq!(info.slots[0].arg, Some(Arg::Id(c)));
        assert!(!info.slots[0].current);
        assert_eq!(info.slots[1].index, Some(1));
        assert!(info.slots[1].current, "1 号槽是当前槽");
        assert_eq!(info.outputs.len(), 1);
        assert_eq!(info.outputs[0].name, "l1");
        assert!(info.outputs[0].error.is_none());
    }

    #[test]
    fn rewind_truncates_later_slots_and_created_points() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let act = action(None, "c_circle_3d_d_d_d");
        assert_eq!(mgr.arm(&mut m, act), Outcome::Armed);
        assert_eq!(
            mgr.apply_point(
                &mut m,
                PointChoice::Free {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0
                }
            ),
            Outcome::Filled
        );
        assert_eq!(
            mgr.apply_point(
                &mut m,
                PointChoice::Free {
                    x: 1.0,
                    y: 0.0,
                    z: 1.0
                }
            ),
            Outcome::Filled
        );
        assert_eq!(m.stmts().len(), 2);
        assert!(mgr.rewind_to(&mut m, 0), "应能退回第一步");
        assert!(mgr.is_busy());
        assert!(m.stmts().is_empty(), "两个自动点都应删除");
        let info = mgr.pending_info(&m).unwrap();
        assert!(info.slots[0].current);
        assert_eq!(info.slots[0].arg, None);
        assert_eq!(info.slots[1].arg, None);
    }

    #[test]
    fn step_back_removes_last_created_point() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        mgr.arm(&mut m, action(None, "c_circle_3d_d_d_d"));
        mgr.apply_point(
            &mut m,
            PointChoice::Free {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
        );
        mgr.apply_point(
            &mut m,
            PointChoice::Free {
                x: 1.0,
                y: 0.0,
                z: 1.0,
            },
        );
        assert!(mgr.step_back(&mut m));
        assert_eq!(m.stmts().len(), 1, "只删除最后一个自动点");
        let info = mgr.pending_info(&m).unwrap();
        assert!(info.slots[0].arg.is_some());
        assert!(info.slots[1].current);
        assert!(info.can_step_back);
    }

    #[test]
    fn pending_name_blocks_commit_until_valid() {
        let mut m = Monkey::new();
        let mut mgr = ActionManager::new();
        let act = action(None, "c_quad_f_f_f_f_f_f");
        assert_eq!(mgr.arm(&mut m, act), Outcome::Armed);
        mgr.set_name(0, String::new());
        let info = mgr.pending_info(&m).unwrap();
        assert_eq!(info.outputs[0].error, Some(NameError::Illegal));
        assert_eq!(mgr.commit(&mut m), Outcome::Filled);
        assert!(mgr.is_busy(), "非法名字不能提交");
        mgr.set_name(0, "c9".to_owned());
        assert!(matches!(mgr.commit(&mut m), Outcome::Committed(_)));
        assert!(m.id_of("c9").is_some());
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
    fn hover_candidate_matches_click_pick_for_awaited_kind() {
        use crate::pakoo_forest::geo::Dot;
        use crate::view::model::ViewData;

        let mut m = Monkey::new();
        let a = dot(&mut m, 0.0, 0.0);
        let b = dot(&mut m, 4.0, 0.0);
        let c = dot(&mut m, 1.0, 3.0);
        let line = m.add(
            method_by_name("l_join_d_d").unwrap(),
            vec![Arg::Id(a), Arg::Id(b)],
        )[0];
        m.solve();

        let mut mgr = ActionManager::new();
        let view = ViewData::default();
        let viewport = [800.0, 600.0];
        let ndc_at = |x, y| {
            crate::scene::query::dot_to_ndc(&view, &Dot::from_affine_f64(x, y), 800.0 / 600.0)
                .unwrap()
        };

        // 空闲态没有候选。
        assert_eq!(
            mgr.hover_candidate(&m, &view, viewport, ndc_at(2.0, 0.0)),
            None
        );

        // 等待直线：贴近直线时高亮直线，贴近其它类型不匹配。
        mgr.select(line);
        assert_eq!(
            mgr.arm(&mut m, action(Some(GeoKind::Line), "d_meet_l_l")),
            Outcome::Armed
        );
        assert_eq!(mgr.awaiting(), Awaiting::Ref(GeoKind::Line));
        assert_eq!(
            mgr.hover_candidate(&m, &view, viewport, ndc_at(2.0, 0.0)),
            Some(line)
        );
        assert_eq!(
            mgr.hover_candidate(&m, &view, viewport, ndc_at(1.0, 3.0)),
            None
        );
        let _ = c;

        // 命中结果与点击拾取一致。
        let click = crate::scene::query::pick(
            &m,
            &view,
            viewport,
            ndc_at(2.0, 0.0),
            Some(KindMask::of(GeoKind::Line)),
        );
        assert_eq!(click, Some(line));
        let state = mgr.view_state_with_hover(Some(line));
        assert_eq!(state.emphasis(line, GeoKind::Line), Emphasis::Highlighted);

        // 点参数走实时点预览，不走通用候选高亮。
        mgr.cancel(&mut m);
        mgr.reset();
        mgr.select(a);
        assert_eq!(
            mgr.arm(&mut m, action(Some(GeoKind::Dot), "d_mid_d_d")),
            Outcome::Armed
        );
        assert_eq!(mgr.awaiting(), Awaiting::Ref(GeoKind::Dot));
        assert_eq!(
            mgr.hover_candidate(&m, &view, viewport, ndc_at(4.0, 0.0)),
            None
        );
    }

    #[test]
    fn pending_preview_evaluates_last_point_and_hovered_object() {
        use crate::gmk3_app::actions::point::{PointPreview, PointPreviewKind};
        use crate::pakoo_forest::geo::Dot;

        // 五点圆锥曲线：填完前四点后，用第五点的实时预览求值。
        let mut m = Monkey::new();
        let dot4 =
            [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)].map(|(x, y)| dot(&mut m, x, y));
        m.solve();
        let mut mgr = ActionManager::new();
        let act = action(None, "c_conic5d_d_d_d_d_d");
        assert_eq!(mgr.arm(&mut m, act), Outcome::Armed);
        assert_eq!(
            mgr.pending_preview(&m, 0.0, None, None),
            None,
            "缺多个参数不预览"
        );
        for id in dot4[..3].iter().copied() {
            assert_eq!(mgr.pick_object(&mut m, id), Outcome::Filled);
        }
        assert_eq!(
            mgr.pending_preview(&m, 0.0, None, None),
            None,
            "还缺两个参数时不预览"
        );
        assert_eq!(mgr.pick_object(&mut m, dot4[3]), Outcome::Filled);
        let fifth = Dot::from_affine_f64(0.70710678, 0.70710678);
        let preview = PointPreview {
            dot: fifth,
            kind: PointPreviewKind::Free,
            source: None,
            param: None,
            complex: None,
        };
        let objects = mgr
            .pending_preview(&m, 0.0, Some(preview), None)
            .expect("最后一点有预览时应生成临时圆锥曲线");
        assert_eq!(objects.len(), 1);
        assert!(matches!(objects[0], GeoObject::Conic(c) if !c.is_zero()));

        // 实际用同一坐标提交后，解算结果与预览一致。
        let Outcome::Committed(ids) = mgr.apply_point(
            &mut m,
            PointChoice::Free {
                x: 0.70710678,
                y: 0.70710678,
                z: 1.0,
            },
        ) else {
            panic!("应完成构造");
        };
        m.solve();
        assert_eq!(m.value_of(ids[0]).unwrap(), &objects[0]);

        // 焦点准线抛物线：焦点已填，悬停准线直线时预览抛物线。
        let mut m = Monkey::new();
        let focus = dot(&mut m, 0.0, 1.0);
        let p1 = dot(&mut m, -2.0, 0.0);
        let p2 = dot(&mut m, 2.0, 0.0);
        let directrix = m.add(
            method_by_name("l_join_d_d").unwrap(),
            vec![Arg::Id(p1), Arg::Id(p2)],
        )[0];
        m.solve();
        let mut mgr = ActionManager::new();
        let act = action(None, "c_parab_fd_d_l");
        assert_eq!(mgr.arm(&mut m, act), Outcome::Armed);
        assert_eq!(mgr.pick_object(&mut m, focus), Outcome::Filled);
        assert_eq!(mgr.awaiting(), Awaiting::Ref(GeoKind::Line));
        assert_eq!(
            mgr.pending_preview(&m, 0.0, None, None),
            None,
            "没有悬停候选不预览"
        );
        let objects = mgr
            .pending_preview(&m, 0.0, None, Some(directrix))
            .expect("悬停准线时应生成临时抛物线");
        assert_eq!(objects.len(), 1);
        assert!(matches!(objects[0], GeoObject::Conic(c) if !c.is_zero()));
        let Outcome::Committed(ids) = mgr.pick_object(&mut m, directrix) else {
            panic!("应完成构造");
        };
        m.solve();
        assert_eq!(m.value_of(ids[0]).unwrap(), &objects[0]);

        // 数值槽已由默认值就绪时也可预览（圆心 + 默认半径圆）。
        let mut m = Monkey::new();
        let center = dot(&mut m, 0.0, 0.0);
        m.solve();
        let mut mgr = ActionManager::new();
        let act = action(None, "c_circle_cr_d_f");
        assert_eq!(mgr.arm(&mut m, act), Outcome::Armed);
        assert_eq!(mgr.pick_object(&mut m, center), Outcome::Filled);
        let objects = mgr
            .pending_preview(&m, 0.0, None, None)
            .expect("数值默认值就绪时可预览");
        assert!(matches!(objects[0], GeoObject::Conic(c) if !c.is_zero()));
    }

    #[test]
    fn pending_scalar_slot_accepts_time_and_commits_round_trip() {
        // 直线参数槽设为 T! 后提交为 d_onl_l_f(line, T!)。
        let mut m = Monkey::new();
        let a = dot(&mut m, -2.0, 0.0);
        let b = dot(&mut m, 2.0, 0.0);
        let line = m.add(
            method_by_name("l_join_d_d").unwrap(),
            vec![Arg::Id(a), Arg::Id(b)],
        )[0];
        m.solve();
        let mut mgr = ActionManager::new();
        mgr.select(line);
        let act = action(Some(GeoKind::Line), "d_onl_l_f");
        assert_eq!(mgr.arm(&mut m, act), Outcome::Armed);
        assert!(matches!(
            mgr.awaiting(),
            Awaiting::Literal(LiteralFill::OnLine { .. })
        ));
        assert!(mgr.set_slot_time(1));
        assert_eq!(mgr.pending_info(&m).unwrap().slots[1].arg, Some(Arg::Time));
        // 最后参数 T! 的临时预览对象也随传入时间求值。
        let preview = mgr
            .pending_preview(&m, 2.0, None, None)
            .expect("T! 参数就绪后应有预览");
        let Some(GeoObject::Line(line_obj)) = m.value_of(line).copied() else {
            panic!("应为直线");
        };
        assert_eq!(preview, vec![GeoObject::Dot(line_obj.point_at(2.0))]);
        let Outcome::Committed(ids) = mgr.commit(&mut m) else {
            panic!("应提交 d_onl_l_f");
        };
        let stmt = m.stmt_of(ids[0]).unwrap();
        assert_eq!(stmt.args, vec![Arg::Id(line), Arg::Time]);
        m.solve_at(1.5);
        let p1 = m.value_of(ids[0]).copied().unwrap();
        m.solve_at(-0.5);
        let p2 = m.value_of(ids[0]).copied().unwrap();
        assert_ne!(p1, p2, "T! 改变应驱动点在线上移动");

        // 数值槽设为 T! 后提交为 c_circle_cr_d_f(center, T!)。
        let mut m = Monkey::new();
        let center = dot(&mut m, 0.0, 0.0);
        m.solve();
        let mut mgr = ActionManager::new();
        let act = action(None, "c_circle_cr_d_f");
        assert_eq!(mgr.arm(&mut m, act), Outcome::Armed);
        assert_eq!(mgr.pick_object(&mut m, center), Outcome::Filled);
        assert!(mgr.set_slot_time(1));
        let info = mgr.pending_info(&m).unwrap();
        assert!(info.all_ready);
        assert_eq!(info.slots[1].arg, Some(Arg::Time));
        let Outcome::Committed(ids) = mgr.commit(&mut m) else {
            panic!("应提交圆");
        };
        m.solve_at(3.0);
        let c_time = m.value_of(ids[0]).copied().unwrap();
        let mut expected = Monkey::new();
        let e_center = dot(&mut expected, 0.0, 0.0);
        let expected_id = expected.add(
            method_by_name("c_circle_cr_d_f").unwrap(),
            vec![Arg::Id(e_center), Arg::Lit(3.0)],
        )[0];
        expected.solve();
        assert_eq!(c_time, *expected.value_of(expected_id).unwrap());

        // 清除 T! 后数值槽恢复默认数字值。
        let mut m = Monkey::new();
        let center = dot(&mut m, 0.0, 0.0);
        m.solve();
        let mut mgr = ActionManager::new();
        assert_eq!(
            mgr.arm(&mut m, action(None, "c_circle_cr_d_f")),
            Outcome::Armed
        );
        assert_eq!(mgr.pick_object(&mut m, center), Outcome::Filled);
        assert!(mgr.set_slot_time(1));
        assert!(mgr.clear_slot_time(1));
        assert_eq!(mgr.pending_info(&m).unwrap().slots[1].arg, None);
        assert_eq!(mgr.pending_info(&m).unwrap().slots[1].number, Some(1.0));
    }

    #[test]
    fn float_actions_bind_selected_real_and_accept_list_variable() {
        let mut m = Monkey::from_dsl("x : f_abs_f -1.5\ny : f_sin_f 0.5\n").unwrap();
        m.solve();
        let x = m.id_of("x").unwrap();
        let y = m.id_of("y").unwrap();

        // 一元实数按钮绑定当前实数并立即提交 f_cos_f x。
        let mut mgr = ActionManager::new();
        mgr.select(x);
        let Outcome::Committed(ids) = mgr.arm(&mut m, action(Some(GeoKind::Float), "f_cos_f"))
        else {
            panic!("应一键提交实数函数");
        };
        assert_eq!(
            m.stmt_of(ids[0]).unwrap().args,
            vec![Arg::Id(x)],
            "应绑定当前选中的实数对象"
        );

        // 二元实数按钮绑定当前实数，另一槽默认 1，可在待定条改为实数变量。
        mgr.select(x);
        assert_eq!(
            mgr.arm(&mut m, action(Some(GeoKind::Float), "f_add_f_f")),
            Outcome::Armed
        );
        assert_eq!(mgr.pending_info(&m).unwrap().slots[0].arg, Some(Arg::Id(x)));
        assert_eq!(
            mgr.awaiting(),
            Awaiting::Literal(LiteralFill::Number { defaults: &[1.0] })
        );
        let Outcome::Committed(ids) = mgr.pick_object(&mut m, y) else {
            panic!("对象列表点选实数变量应填入实数槽并提交");
        };
        assert_eq!(
            m.stmt_of(ids[0]).unwrap().args,
            vec![Arg::Id(x), Arg::Id(y)]
        );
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
