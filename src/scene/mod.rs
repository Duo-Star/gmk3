//! 场景层：IR + 当前视图 + 瞬时表现态 → 可绘制、可拾取的只读帧。
//!
//! - 不写回 IR、不持有工具/选中状态、不依赖 egui/wgpu；
//! - 绘制、标签与拾取共享同一套可见性/投影规则；
//! - 持久数据仍在 `Monkey` / `Document`，场景帧只是每帧派生结果。

pub mod build;
pub mod frame;
pub mod labels;
pub mod query;
pub mod state;
pub mod style;

pub use build::build_into;
pub use frame::{FrameStyle, SceneFrame, SceneInput};
pub use labels::{CanvasLabel, LabelAnchor, LabelKind};
pub use state::{Emphasis, KindMask, ViewState};
