//! 画布渲染后端：GPU 资源/管线与 `SceneFrame -> PreparedDrawData` 准备。
//!
//! 本层不持有视图/几何语义，不依赖 `monkey` / `scene::state`；只消费 `scene` 帧与 `view` 投影数据。

pub mod fonts;
pub mod gpu;
pub mod ink;
pub mod prepare;
pub mod renderer;
