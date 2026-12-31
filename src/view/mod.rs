//! 视图层：可序列化的视图模型、投影/相机数学与网格计算。
//!
//! 纯数据与纯数学，不依赖 egui/wgpu/monkey/document；
//! 持久视图由 `Document` 持有，运行时投影由 [`model::ViewData::to_projection`] 派生。

pub mod camera;
pub mod complex;
pub mod export;
pub mod grid;
pub mod line_style;
pub mod model;
pub mod projection;
pub mod theme;

pub use camera::{Mat3F64, ProjectiveCamera};
pub use complex::{ComplexAffine, ComplexCamera, ComplexFace};
pub use export::{CanvasSpec, ViewExportSettings};
pub use grid::GridMode;
pub use line_style::LineStyleId;
pub use model::{ViewData, ViewKind, ViewSet};
pub use projection::ViewProjection;
pub use theme::ThemeId;
