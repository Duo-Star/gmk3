//! 场景帧与表现输入：每帧从几何 IR + 视图 + 瞬时表现态派生的只读绘制数据。

use crate::monkey::{GeoObject, Monkey};
use crate::pakoo_forest::geo::{Conic, Ddot, Dot, Line};
use crate::scene::labels::CanvasLabel;
use crate::scene::state::ViewState;
use crate::scene::style::{
    CanvasColors, ConicStyle, DdotStyle, DotStyle, LineStyle, canvas_colors,
};
use crate::view::complex::ComplexAffine;
use crate::view::{LineStyleId, ThemeId, ViewData};

/// 本帧解析后的外观上下文（暗亮 + 画布中性色 + 线条渲染风格）。
#[derive(Clone, Copy, Debug)]
pub struct FrameStyle {
    pub dark: bool,
    pub colors: CanvasColors,
    pub line_style: LineStyleId,
}

impl FrameStyle {
    /// 从持久主题标识与应用级线型解析本帧外观。
    pub const fn from_theme(theme: ThemeId, line_style: LineStyleId) -> Self {
        Self {
            dark: theme.dark(),
            colors: canvas_colors(theme),
            line_style,
        }
    }
}

/// 构建场景帧的全部只读输入。
pub struct SceneInput<'a> {
    pub monkey: &'a Monkey,
    pub view: &'a ViewData,
    pub viewport_px: [f32; 2],
    pub pixels_per_point: f32,
    pub style: FrameStyle,
    pub state: &'a ViewState<'a>,
    /// 待定构造的临时预览对象：仅作为幽灵图元绘制，不入 IR、不可拾取。
    pub previews: &'a [GeoObject],
    pub time: f64,
}

/// 复合对象配对指示线（选中骈点/合点/汆点时连接配对点的动态波浪；
/// 合点可提交两条，对应其两个骈点）。
pub(crate) struct DdotWave {
    pub(crate) d_dot: Ddot,
    pub(crate) style: DdotStyle,
}

/// 复仿射视图中的复合对象配对指示线请求（非实骈点/合点/汆点选中时，
/// 分别在两个虚平面内各绘制一条，不跨面）。
pub(crate) struct ComplexWave {
    pub(crate) d_dot: Ddot,
    pub(crate) style: DdotStyle,
}

/// 复仿射视图中的单点绘制数据（基本点或骈点/合点/汆点的分点）。
#[derive(Clone, Debug)]
pub struct ComplexDotDraw {
    pub(crate) point: ComplexAffine,
    pub(crate) style: DotStyle,
    /// 选中时跨面辅助连线的颜色（对象主色与选中光晕色之间的淡色）。
    pub(crate) guide_color: [f32; 4],
}

/// 一帧场景：已展开、已过滤、已解析样式的基础图元与画布标签。
///
/// 每帧派生、不持久化；调用方复用以避免重复分配缓冲。
#[derive(Default)]
pub struct SceneFrame {
    pub(crate) dots: Vec<Dot>,
    pub(crate) dot_styles: Vec<DotStyle>,
    pub(crate) lines: Vec<Line>,
    pub(crate) line_styles: Vec<LineStyle>,
    pub(crate) conics: Vec<Conic>,
    pub(crate) conic_styles: Vec<ConicStyle>,
    pub(crate) d_dots: Vec<Ddot>,
    pub(crate) d_dot_styles: Vec<DdotStyle>,
    pub(crate) d_dot_waves: Vec<DdotWave>,
    pub(crate) complex_waves: Vec<ComplexWave>,
    pub(crate) complex_dots: Vec<ComplexDotDraw>,
    pub(crate) time_sec: f64,
    pub labels: Vec<CanvasLabel>,
}

impl SceneFrame {
    pub fn new() -> Self {
        Self {
            labels: Vec::with_capacity(48),
            ..Self::default()
        }
    }

    /// 清空本帧缓冲（保留容量）。
    pub fn clear(&mut self) {
        self.dots.clear();
        self.dot_styles.clear();
        self.lines.clear();
        self.line_styles.clear();
        self.conics.clear();
        self.conic_styles.clear();
        self.d_dots.clear();
        self.d_dot_styles.clear();
        self.d_dot_waves.clear();
        self.complex_waves.clear();
        self.complex_dots.clear();
        self.labels.clear();
        self.time_sec = 0.0;
    }

    #[inline]
    pub(crate) fn draw_dot_with(&mut self, dot: Dot, style: DotStyle) {
        self.dots.push(dot);
        self.dot_styles.push(style);
    }

    #[inline]
    pub(crate) fn draw_complex_dot(
        &mut self,
        point: ComplexAffine,
        style: DotStyle,
        guide_color: [f32; 4],
    ) {
        self.complex_dots.push(ComplexDotDraw {
            point,
            style,
            guide_color,
        });
    }

    #[inline]
    pub(crate) fn draw_complex_wave(&mut self, d_dot: Ddot, style: DdotStyle) {
        self.complex_waves.push(ComplexWave { d_dot, style });
    }

    pub fn complex_dots(&self) -> &[ComplexDotDraw] {
        &self.complex_dots
    }

    pub fn complex_wave_count(&self) -> usize {
        self.complex_waves.len()
    }

    #[inline]
    pub(crate) fn draw_d_dot_with(&mut self, d_dot: Ddot, style: DdotStyle) {
        self.d_dots.push(d_dot);
        self.d_dot_styles.push(style);
    }

    #[inline]
    pub(crate) fn draw_d_dot_wave_with(&mut self, d_dot: Ddot, style: DdotStyle) {
        self.d_dot_waves.push(DdotWave { d_dot, style });
    }

    #[inline]
    pub(crate) fn draw_line_with(&mut self, line: Line, style: LineStyle) {
        self.lines.push(line);
        self.line_styles.push(style);
    }

    #[inline]
    pub(crate) fn draw_conic_with(&mut self, conic: Conic, style: ConicStyle) {
        self.conics.push(conic);
        self.conic_styles.push(style);
    }

    pub fn dots(&self) -> (&[Dot], &[DotStyle]) {
        (&self.dots, &self.dot_styles)
    }

    pub fn d_dots(&self) -> (&[Ddot], &[DdotStyle]) {
        (&self.d_dots, &self.d_dot_styles)
    }

    pub fn lines(&self) -> (&[Line], &[LineStyle]) {
        (&self.lines, &self.line_styles)
    }

    pub fn conics(&self) -> (&[Conic], &[ConicStyle]) {
        (&self.conics, &self.conic_styles)
    }

    pub fn d_dot_wave_count(&self) -> usize {
        self.d_dot_waves.len()
    }
}
