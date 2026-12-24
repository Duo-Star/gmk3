// src/monkey/view.rs
//! 渲染 / 交互视图态。
//!
//! 这些类型描述的是"**怎么看**"，不是几何对象本身：
//! - [`KindMask`]：一组几何类型的位掩码（筛选、拾取）；
//! - [`ViewState`]：当前选中、构造高亮的对象，以及需要聚焦的类型；
//! - [`Emphasis`]：某个对象本帧视觉上的强调级别。
//!
//! 关键约定：这些状态**不存进 `Monkey`**，每帧由操作管理器派生后传入
//! [`crate::monkey::Monkey::draw_into`] / 拾取接口。这样几何 IR 保持纯净，
//! 视觉与命中检测永远共享同一个事实源，不会出现"看着灰但还能点"的失配。

use crate::monkey::{GeoKind, ObjectId};

/// 几何类型位掩码。11 种类型用 16 位。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct KindMask(u16);

impl KindMask {
    /// 空集。
    pub const NONE: Self = Self(0);
    /// 全部类型。
    pub const ALL: Self = Self((1u16 << GeoKind::COUNT) - 1);

    /// 单一类型。
    pub const fn of(kind: GeoKind) -> Self {
        Self(1u16 << kind.index())
    }

    /// 并集。
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// 是否包含某类型。
    pub const fn contains(self, kind: GeoKind) -> bool {
        self.0 & (1u16 << kind.index()) != 0
    }

    /// 加入一种类型。
    pub fn insert(&mut self, kind: GeoKind) {
        self.0 |= 1u16 << kind.index();
    }

    /// 是否为空集。
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// 本帧某个对象的视觉强调级别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    /// 选中 / 构造中已填参数：画选中光晕。
    Highlighted,
    /// 正常显示。
    Normal,
    /// 当前操作不需要的类型：淡化，且不参与拾取。
    Dimmed,
}

/// 一帧的渲染 / 交互视图态。
#[derive(Clone, Copy, Default)]
pub struct ViewState<'a> {
    /// 构造前唯一选中的对象（空闲态）。
    pub selected: Option<ObjectId>,
    /// 构造中已填参数（含锚点），只影响视觉，不写回几何。
    pub highlighted: &'a [ObjectId],
    /// 等待对象参数时，鼠标贴近的候选对象（与点击拾取同一规则）。
    pub hovered: Option<ObjectId>,
    /// 画布上"亮着"的类型；`None` = 全部正常。
    pub focus: Option<KindMask>,
}

impl ViewState<'_> {
    /// 是否高亮（选中、构造参数或等待参数时的鼠标候选）。
    #[inline]
    pub fn is_highlighted(&self, id: ObjectId) -> bool {
        self.selected == Some(id)
            || self.hovered == Some(id)
            || self.highlighted.contains(&id)
    }

    /// 某对象的强调级别（高亮优先于淡化）。
    #[inline]
    pub fn emphasis(&self, id: ObjectId, kind: GeoKind) -> Emphasis {
        if self.is_highlighted(id) {
            Emphasis::Highlighted
        } else if self.focus.is_some_and(|mask| !mask.contains(kind)) {
            Emphasis::Dimmed
        } else {
            Emphasis::Normal
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_mask_basics() {
        let mask = KindMask::of(GeoKind::Dot).union(KindMask::of(GeoKind::Line));
        assert!(mask.contains(GeoKind::Dot));
        assert!(mask.contains(GeoKind::Line));
        assert!(!mask.contains(GeoKind::Conic));
        assert!(!mask.is_empty());
        assert!(KindMask::ALL.contains(GeoKind::DXLine));
        assert!(KindMask::ALL.contains(GeoKind::Tdot));
        assert!(KindMask::ALL.contains(GeoKind::TLine));
        assert!(KindMask::ALL.contains(GeoKind::Tcir));
        assert!(KindMask::ALL.contains(GeoKind::Bool));
        assert!(KindMask::NONE.is_empty());
        assert!(!KindMask::NONE.contains(GeoKind::Dot));
    }

    #[test]
    fn emphasis_priority() {
        let id = ObjectId(5);
        let other = ObjectId(6);
        let mut view = ViewState::default();
        assert_eq!(view.emphasis(id, GeoKind::Dot), Emphasis::Normal);

        view.focus = Some(KindMask::of(GeoKind::Line));
        assert_eq!(view.emphasis(id, GeoKind::Dot), Emphasis::Dimmed);
        assert_eq!(view.emphasis(id, GeoKind::Line), Emphasis::Normal);

        // 高亮优先于淡化：锚点即使类型不在 focus 里也保持高亮。
        view.selected = Some(id);
        assert_eq!(view.emphasis(id, GeoKind::Dot), Emphasis::Highlighted);

        // 构造中鼠标贴近的候选对象使用同样的选中高亮。
        view.selected = None;
        view.hovered = Some(id);
        assert_eq!(view.emphasis(id, GeoKind::Dot), Emphasis::Highlighted);
        assert_eq!(view.emphasis(other, GeoKind::Dot), Emphasis::Dimmed);
        view.hovered = None;

        view.selected = None;
        let highlighted = [id];
        view.highlighted = &highlighted;
        assert_eq!(view.emphasis(id, GeoKind::Dot), Emphasis::Highlighted);
        assert_eq!(view.emphasis(other, GeoKind::Dot), Emphasis::Dimmed);
    }
}
