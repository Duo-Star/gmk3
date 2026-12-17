// 对几何对象生成预览示意小图
pub mod telescope_icon;

// telescope 控件：对象名牌（图标 + 名字 + 类型简写）
pub mod telescope;

// 系统剪贴板读取（导入/导出对话框的“粘贴”）
pub mod clipboard;

// Material 3 风格自定义控件（chips 等）
pub mod components;

// Gruvbox 主题（仅界面 / 画布中性色）
pub mod gruvbox;

// 四套应用主题：家族 × 亮暗
pub mod theme;

// 内嵌字体（Jost，拉丁）
pub mod fonts;

// 操作栏里的图标
pub mod act_icon;
pub mod actions;

// 自定 UI 组件（移动端底栏图标、画布标签、工具栏按钮）
pub mod widgets;

//

// 离屏导出后端（wgpu + 离屏 egui 标签）
pub mod export;

// egui 应用壳与界面实现
pub mod app;
