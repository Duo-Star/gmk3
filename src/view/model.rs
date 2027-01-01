// view/model.rs
//! 可持久化的视图模型：视图类型、单视图数据、多视图集合。

use crate::view::camera::{Mat3F64, ProjectiveCamera};
use crate::view::complex::{ComplexCamera, default_complex_rotation};
use crate::view::export::ViewExportSettings;
use crate::view::grid::GridMode;
use crate::view::projection::{CompactCamera, ViewProjection};

/// 视图类型（三种）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ViewKind {
    /// 平面视图（射影平面直接齐次变换）。
    #[default]
    Projective,
    /// 压缩视图（单位球面切于世界平面 z = -R，沿法向 n 正交投影半球到圆盘）。
    Compact,
    /// 复仿射视图（三个相邻正方体面上的复点投影）。
    Complex,
    /// 复仿射视图无限 A 版（墙角三面向 -u/+v/+w 延伸并渐隐，墙角顶点为旋转中心）。
    ComplexInfiniteA,
}

/// 可序列化的单页视图纯数据（非活动标签页仅驻留此结构，零 GPU / 缓冲开销）。
#[derive(Clone, Debug, PartialEq)]
pub struct ViewData {
    pub kind: ViewKind,
    pub name: Option<String>,
    pub center: [f64; 2],
    /// 平面视图为 `half_height`；压缩视图为球半径 `radius`。
    pub scale: f64,
    pub proj_matrix: [[f64; 3]; 3],
    pub normal: [f64; 3],
    pub e1: [f64; 3],
    /// 复仿射视图四轴中心 `[X_re, Y_re, X_im, Y_im]`。
    pub complex_center: [f64; 4],
    /// 复仿射视图四轴半宽 `[X_re, Y_re, X_im, Y_im]`。
    pub complex_half: [f64; 4],
    /// 复仿射视图旋转矩阵（行：屏幕右、屏幕上、远离观察者）。
    pub complex_rot: [[f64; 3]; 3],
    pub grid_mode: GridMode,
    pub show_axes: bool,
    pub show_tick_labels: bool,
    /// 是否显示灭线：平面视图为无穷远直线；压缩视图为旧无穷远线 `q_z = 0`。
    /// 压缩视图圆盘边界高亮始终开启，不受此开关控制。
    pub show_horizon: bool,
    /// 仅影响导出图片的预设（不改变交互画布）。
    pub export: ViewExportSettings,
}

impl Default for ViewData {
    fn default() -> Self {
        Self::default_for(ViewKind::Projective)
    }
}

impl ViewData {
    pub fn default_for(kind: ViewKind) -> Self {
        Self {
            kind,
            name: None,
            center: [0.0, 0.0],
            scale: 4.0,
            proj_matrix: Mat3F64::IDENTITY.m,
            normal: [0.0, 0.0, -1.0],
            e1: [1.0, 0.0, 0.0],
            complex_center: [0.0; 4],
            complex_half: [crate::view::complex::COMPLEX_DEFAULT_HALF; 4],
            complex_rot: default_complex_rotation(),
            // 新建平面视图默认：空白网格、不显示坐标轴/刻度文字、显示灭线；
            // 压缩视图保留原有默认（主要+次要网格、坐标轴与刻度开启）；
            // 复仿射视图默认：主要+次要网格、坐标轴与刻度开启、不显示灭线。
            grid_mode: match kind {
                ViewKind::Projective => GridMode::Off,
                ViewKind::Compact | ViewKind::Complex | ViewKind::ComplexInfiniteA => {
                    GridMode::Full
                }
            },
            show_axes: kind != ViewKind::Projective,
            show_tick_labels: kind != ViewKind::Projective,
            show_horizon: !matches!(kind, ViewKind::Complex | ViewKind::ComplexInfiniteA),
            export: Default::default(),
        }
    }

    /// 构造对应的 `ViewProjection` 运行时对象。
    pub fn to_projection(&self) -> ViewProjection {
        match self.kind {
            ViewKind::Projective => ViewProjection::Projective(ProjectiveCamera {
                center: self.center,
                half_height: self.scale.clamp(1e-6, 1e6),
                proj_matrix: Mat3F64 {
                    m: self.proj_matrix,
                },
            }),
            ViewKind::Compact => {
                let mut cam = CompactCamera {
                    center: self.center,
                    radius: self.scale.clamp(1e-6, 1e6),
                    normal: self.normal,
                    e1: self.e1,
                    e2: [0.0, 1.0, 0.0],
                };
                cam.orthonormalize();
                ViewProjection::Compact(cam)
            }
            ViewKind::Complex | ViewKind::ComplexInfiniteA => ViewProjection::Complex(
                ComplexCamera {
                    center: self.complex_center,
                    half: self.complex_half,
                    rot: self.complex_rot,
                    infinite_a: self.kind == ViewKind::ComplexInfiniteA,
                }
                .sanitized(),
            ),
        }
    }

    /// 复制纯导航/显示状态，保留本视图的结构字段（`kind` / `name`）。
    pub fn copy_navigation_from(&mut self, other: &Self) {
        self.center = other.center;
        self.scale = other.scale;
        self.proj_matrix = other.proj_matrix;
        self.normal = other.normal;
        self.e1 = other.e1;
        self.complex_center = other.complex_center;
        self.complex_half = other.complex_half;
        self.complex_rot = other.complex_rot;
        self.grid_mode = other.grid_mode;
        self.show_axes = other.show_axes;
        self.show_tick_labels = other.show_tick_labels;
        self.show_horizon = other.show_horizon;
    }

    /// 以临时运行时投影执行一次相机操作并写回本视图。
    pub fn with_projection<R>(&mut self, f: impl FnOnce(&mut ViewProjection) -> R) -> R {
        let mut proj = self.to_projection();
        let out = f(&mut proj);
        self.apply_projection(&proj);
        out
    }

    /// 把运行时投影写回纯数据视图。
    pub fn apply_projection(&mut self, proj: &ViewProjection) {
        match proj {
            ViewProjection::Projective(cam) => {
                self.kind = ViewKind::Projective;
                self.center = cam.center;
                self.scale = cam.half_height;
                self.proj_matrix = cam.proj_matrix.m;
            }
            ViewProjection::Compact(cam) => {
                self.kind = ViewKind::Compact;
                self.center = cam.center;
                self.scale = cam.radius;
                self.normal = cam.normal;
                self.e1 = cam.e1;
            }
            ViewProjection::Complex(cam) => {
                let cam = cam.sanitized();
                self.kind = if cam.infinite_a {
                    ViewKind::ComplexInfiniteA
                } else {
                    ViewKind::Complex
                };
                self.complex_center = cam.center;
                self.complex_half = cam.half;
                self.complex_rot = cam.rot;
            }
        }
    }

    /// 复位复仿射视图的框架旋转（保留四轴平移/缩放）。
    pub fn reset_complex_orientation(&mut self) {
        self.complex_rot = default_complex_rotation();
    }

    /// 当前复仿射视图的完整可复现数值（DSL 视图行字段，便于调试/保存快捷视角）。
    pub fn complex_values_text(&self) -> String {
        let mode = match self.kind {
            ViewKind::ComplexInfiniteA => "complex_infinite_a",
            ViewKind::Complex => "complex",
            ViewKind::Projective | ViewKind::Compact => "",
        };
        let c = self.complex_center;
        let h = self.complex_half;
        let r = &self.complex_rot;
        format!(
            "mode={mode}\nxre={},{}\nyre={},{}\nxim={},{}\nyim={},{}\nrot={},{},{},{},{},{},{},{},{}",
            c[0],
            h[0],
            c[1],
            h[1],
            c[2],
            h[2],
            c[3],
            h[3],
            r[0][0],
            r[0][1],
            r[0][2],
            r[1][0],
            r[1][1],
            r[1][2],
            r[2][0],
            r[2][1],
            r[2][2]
        )
    }
}

/// 文档中的多视图标签集合（支持 0 个视图，即全部关闭的空状态）。
#[derive(Clone, Debug, PartialEq)]
pub struct ViewSet {
    pub views: Vec<ViewData>,
    pub active: Option<usize>,
}

impl Default for ViewSet {
    fn default() -> Self {
        Self::single_default()
    }
}

impl ViewSet {
    /// 默认打开一个平面视图实例。
    pub fn single_default() -> Self {
        Self {
            views: vec![ViewData::default_for(ViewKind::Projective)],
            active: Some(0),
        }
    }

    /// 归一化 `active` 下标，确保越界或空列表一致。
    pub fn normalize(&mut self) {
        if self.views.is_empty() {
            self.active = None;
        } else {
            let idx = self.active.unwrap_or(0).min(self.views.len() - 1);
            self.active = Some(idx);
        }
    }

    pub fn active_view(&self) -> Option<&ViewData> {
        self.active.and_then(|i| self.views.get(i))
    }

    pub fn active_view_mut(&mut self) -> Option<&mut ViewData> {
        self.active.and_then(|i| self.views.get_mut(i))
    }

    pub fn add(&mut self, view: ViewData) -> usize {
        self.views.push(view);
        let idx = self.views.len() - 1;
        self.active = Some(idx);
        idx
    }

    pub fn clone_at(&mut self, idx: usize) -> Option<usize> {
        let mut cloned = self.views.get(idx)?.clone();
        if let Some(name) = cloned.name.as_mut() {
            name.push_str(" *");
        }
        let insert_at = idx + 1;
        self.views.insert(insert_at, cloned);
        self.active = Some(insert_at);
        Some(insert_at)
    }

    pub fn close_at(&mut self, idx: usize) -> bool {
        if idx >= self.views.len() {
            return false;
        }
        self.views.remove(idx);
        if self.views.is_empty() {
            self.active = None;
        } else if let Some(a) = self.active {
            if a > idx {
                self.active = Some(a - 1);
            } else if a >= self.views.len() {
                self.active = Some(self.views.len() - 1);
            }
        }
        true
    }
}
