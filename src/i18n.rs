// src/i18n.rs
//! 国际化文案：中英双语文本表与格式化。
//!
//! # 设计
//!
//! - [`Lang`](crate::lang::Lang) 是运行期状态，切换语言只改这个值；
//! - 所有固定文案集中在 [`Text`] 表里，宏展开成 `text(lang)` 的静态查表，
//!   漏翻一条会直接编译失败；
//! - 带参数的文案不做通用模板引擎，而是每条一个函数（[`props_title`] 等），
//!   让两种语言各自保留自然语序；
//! - 解析诊断在 [`crate::monkey::gmk`] 里保存为结构化数据，
//!   到绘制时才通过 [`diagnostic`] 渲染成当前语言的句子。

use crate::lang::Lang;
use crate::monkey::GeoKind;
use crate::monkey::gmk::{DiagKind, Diagnostic, HeaderError};
use crate::view::grid::GridMode;

macro_rules! texts {
    ($($variant:ident = ($zh:literal, $en:literal $(,)?),)+ $(,)?) => {
        /// 一条固定 UI 文案（中英两版）。
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Text {
            $($variant),+
        }

        impl Text {
            /// 全部文案（用于完整性测试）。
            pub const ALL: &'static [Text] = &[$(Text::$variant),+];

            /// 取当前语言下的文本。
            pub const fn text(self, lang: Lang) -> &'static str {
                match (self, lang) {
                    $((Text::$variant, Lang::Zh) => $zh,)+
                    $((Text::$variant, Lang::En) => $en),+
                }
            }
        }
    };
}

texts! {
    // ---- 面板 / 分区标题 ----
    ActBar = ("操作栏", "Actions"),
    PanelActionBar = ("操作栏", "Action bar"),
    PanelObjectList = ("对象栏", "Object list"),
    PanelProperties = ("属性栏", "Properties"),
    Docs = ("文档", "Docs"),
    Pages = ("页面", "Pages"),
    MenuSettings = ("设置", "Settings"),
    MenuFile = ("文件", "File"),
    MenuEdit = ("编辑", "Edit"),
    MenuHelp = ("帮助", "Help"),
    MenuVersion = ("版本", "Version"),
    MenuNew = ("新建", "New"),
    Undo = ("撤销", "Undo"),
    Redo = ("重做", "Redo"),
    MenuImport = ("导入", "Import"),
    MenuExport = ("导出", "Export"),
    MenuGitHub = ("GitHub", "GitHub"),
    ObjectList = ("对象列表", "Objects"),
    Theme = ("主题", "Theme"),
    Language = ("语言", "Language"),
    SectionDisplay = ("显示", "Display"),
    SectionInteraction = ("交互", "Interaction"),
    ViewMatrix = ("视角矩阵", "View matrix"),
    SectionInfo = ("信息", "Info"),
    PropsCanvas = ("属性 - 视图", "Properties · View"),

    // ---- 对象属性 ----
    Color = ("颜色", "Color"),
    LineStyle = ("线型", "Line style"),
    Width = ("粗细", "Width"),
    Visible = ("显示", "Visible"),
    ShowLabel = ("显示标签", "Show label"),
    Draggable = ("可拖动", "Draggable"),

    // ---- 画布属性 ----
    ShowAxes = ("显示坐标轴", "Show axes"),
    ShowTickLabels = ("显示刻度文字", "Show tick labels"),
    ShowHorizon = ("显示灭线", "Show horizon"),
    SwapButtons = ("交换左右键", "Swap mouse buttons"),
    ResetTopView = ("重置为俯视", "Reset to top view"),
    FrontView = ("前视视角", "Front view"),
    SideView = ("侧视视角", "Side view"),
    HalfHeight = ("半高：", "Half-height:"),
    ViewSection = ("视图", "View"),
    ViewProjective = ("平面视图", "Plane view"),
    ViewCompact = ("压缩视图", "Compact view"),
    ViewComplex = ("复仿射视图", "Complex affine view"),
    ViewComplexInfinite = ("无限复仿射视图", "Infinite complex affine view"),
    AddViewProjective = ("新建平面视图", "New plane view"),
    AddViewCompact = ("新建压缩视图", "New compact view"),
    AddViewComplex = ("新建复仿射视图", "New complex affine view"),
    AddViewComplexInfinite = (
        "新建无限复仿射视图（complex_infinite_a）",
        "New infinite complex affine view (complex_infinite_a)",
    ),
    ViewRadius = ("半径：", "Radius:"),
    ViewNormal = ("半球法向：", "Hemisphere normal:"),
    ViewRoll = ("视图旋转：", "View rotation:"),
    ResetOrientation = ("复位视野", "Reset view"),
    NothingHere = ("这里没东西", "Nothing here"),
    Geometry = ("几何图表", "Geometry"),
    Untitled = ("未命名", "Untitled"),
    NoSubtitle = ("无副标题", "No subtitle"),
    NoNotes = ("无注解", "No notes"),
    PreviewLoading = ("生成预览…", "Rendering preview…"),
    PreviewNoView = ("无视图", "No view"),
    PreviewUnavailable = ("预览不可用", "Preview unavailable"),
    NewGeometry = ("新建图表", "New chart"),
    NewViewHint = ("新建视图", "New view"),
    Rename = ("重命名", "Rename"),
    Clone = ("克隆标签页", "Clone tab"),
    Close = ("关闭", "Close"),
    ViewName = ("视图名称", "View name"),
    ViewNumericInfo = ("视角数值", "View values"),
    GeometryName = ("图表名称", "Chart name"),
    RenameGeometry = ("重命名图表", "Rename chart"),
    DeleteGeometry = ("删除图表？", "Delete chart?"),
    Charts = ("图表", "Charts"),
    Overview = ("总览", "Overview"),
    Code = ("代码", "Code"),
    Ai = ("AI", "AI"),
    CodeError = ("代码有误", "Parse error"),
    CodeErrorHint = ("修改后移开焦点重试", "Fix and move focus to retry"),
    AiPlaceholder = ("AI 功能即将推出", "AI coming soon"),
    ExportIncludeViews = ("包含视图标签", "Include view tabs"),
    GridType = ("网格类型", "Grid type"),
    GridOff = ("空白", "Blank"),
    GridMajor = ("主要网格", "Major grid"),
    GridFull = ("主要和次要网格", "Major + minor grid"),
    GridDots = ("点状网格", "Dot grid"),
    GridTriangle = ("正三角网格", "Triangular grid"),

    // ---- 工具栏 / 对话框 ----
    LoadExample = ("加载示例", "Load example"),
    ImportTitle = ("导入 gmk3", "Import gmk3"),
    ExportTitle = ("导出 gmk3", "Export gmk3"),
    ImportHint = (
        "粘贴或输入 .gmk3 文本，点击「确定」载入。",
        "Paste or type .gmk3 text, then click OK to load.",
    ),
    ExportHint = (
        "当前程序的 .gmk3 文本，可编辑后复制。",
        "The current program as .gmk3 text. Edit, then copy.",
    ),
    Confirm = ("确定", "OK"),
    Cancel = ("取消", "Cancel"),
    Copy = ("复制", "Copy"),
    Paste = ("粘贴", "Paste"),
    Delete = ("删除", "Delete"),
    DeleteTitle = ("删除对象？", "Delete object?"),
    DeleteNoDeps = (
        "只删除自身，没有依赖对象。",
        "Only this object is deleted; nothing depends on it.",
    ),

    // ---- 几何类型 ----
    KindDot = ("点", "Dot"),
    KindLine = ("直线", "Line"),
    KindConic = ("圆锥曲线", "Conic"),
    KindDuDot = ("骈点", "DuDot"),
    KindQuDot = ("合点", "QuDot"),
    KindCrossLine = ("交叉直线", "CrossLine"),
    KindDuCrossLine = ("骈叉线", "DuCrossLine"),
    KindTDot = ("汆点", "TriDot"),
    KindTLine = ("汆线", "TriLine"),
    KindTCir = ("汆圆", "TriCircle"),
    KindBool = ("布尔", "Boolean"),
    KindFloat = ("实数", "Real"),
    KindShortDot = ("点", "Dot"),
    KindShortLine = ("线", "Line"),
    KindShortConic = ("曲线", "Conic"),
    KindShortDuDot = ("骈点", "DuDot"),
    KindShortQuDot = ("合点", "QuDot"),
    KindShortCrossLine = ("叉线", "CrossLine"),
    KindShortDuCrossLine = ("骈叉线", "DuCrossLine"),
    KindShortTDot = ("汆点", "TriDot"),
    KindShortTLine = ("汆线", "TriLine"),
    KindShortTCir = ("汆圆", "TriCircle"),
    KindShortBool = ("布尔", "Bool"),
    KindShortFloat = ("实数", "Real"),
    ObjectFallback = ("对象", "Object"),
    Real = ("实数", "Real"),

    // ---- 操作栏 ----
    ActTabProperties = ("属性", "Properties"),
    ActTabRelations = ("关联", "Relations"),
    ActTabPredicates = ("谓词", "Predicates"),
    ActTabLogic = ("逻辑", "Logic"),
    ActTabReal = ("实数", "Real"),
    ActTabConstruct = ("构造", "Construct"),
    ActGroupPoint = ("点", "Point"),
    ActGroupLine = ("直线", "Line"),
    ActGroupCircle = ("圆", "Circle"),
    ActGroupConic = ("圆锥曲线", "Conic"),
    ActGroupConnect = ("连接", "Connect"),
    ActGroupConstruct = ("构造", "Construct"),
    ActGroupCurve = ("曲线", "Curve"),
    ActGroupConicAdvanced = ("点切确定曲线", "Pts/tangents"),
    ActGroupComposites = ("复合对象", "Composites"),
    ActGroupLogic = ("逻辑", "Logic"),
    ActGroupRealArithmetic = ("运算", "Arithmetic"),
    ActGroupRealFunctions = ("函数", "Functions"),
    ActCompositeDuDot = ("骈点", "DuDot"),
    ActCompositeTriDot = ("汆点", "TriDot"),
    ActCompositeQuDot = ("合点", "QuDot"),
    ActCompositeCrossLine = ("叉线", "CrossLine"),
    ActCompositeDuCrossLine = ("骈叉", "DuCrossLine"),
    ActCompositeTriCircle = ("汆圆", "TriCircle"),
    ActGroupElements = ("要素", "Elements"),
    ActGroupTransform = ("变换", "Transform"),
    ActGroupFoci = ("焦准确定曲线", "Focus/directrix"),
    ActGroupMetric = ("度量", "Metrics"),
    ActGroupAs = ("视作", "As"),
    ActGroupComposite = ("组合", "Combine"),
    ActGroupCenter = ("心", "Centers"),
    ActCreatePoint = ("点", "Point"),
    ActJoin = ("连线", "Join"),
    ActMidpoint = ("中点", "Midpoint"),
    ActPolar = ("极线", "Polar"),
    ActInvert = ("反演", "Invert"),
    ActConjugate = ("共轭", "Conj."),
    ActPointCircle = ("点圆", "Point circle"),
    ActCircleCP = ("圆心+点", "Center+pt"),
    ActCircle3 = ("三点圆", "3-pt circle"),
    ActCircle3Lines = ("三线内切圆", "Incircle (3 lines)"),
    ActCircleDia = ("直径圆", "Diameter"),
    ActConic5 = ("五点曲线", "5-pt conic"),
    ActConic5T = ("五切线", "5 tangents"),
    ActConicConjEllipse = ("共轭定椭圆", "Conjugate ellipse"),
    ActConicConjHyperbola = ("共轭定双曲线", "Conjugate hyperbola"),
    ActCenter = ("中心", "Center"),
    ActIntersect = ("交直线", "Line ∩ line"),
    ActConicLine = ("交直线", "Conic ∩ line"),
    ActLineConic = ("交曲线", "Line ∩ conic"),
    ActInfinity = ("无穷远点", "∞ point"),
    ActRadical = ("根轴", "Rad. axis"),
    ActLineForm = ("线二次型", "Line form"),
    ActConjLine = ("共轭线", "Conj. line"),
    ActConjDiam = ("共轭直径", "Conj. diam."),
    ActInvertLine = ("反演线", "Invert line"),
    ActDual = ("对偶", "Dual"),
    ActConjConic = ("共轭曲线", "Conj. conic"),
    ActConjHyper = ("共轭双曲", "Conj. hyp."),
    ActFoci = ("焦点", "Foci"),
    ActFociDuDot = ("焦骈点", "Foci (DuDot)"),
    ActVertices = ("顶点", "Vertices"),
    ActAsymptote = ("渐近线", "Asymptote"),
    ActAxes = ("主轴", "Axes"),
    ActDirectrix = ("准线", "Directrix"),
    ActPairLine = ("点对连线", "Pair line"),
    ActPair1 = ("第一点对", "1st DuDot"),
    ActPair2 = ("第二点对", "2nd DuDot"),
    ActDerivedLine = ("衍线", "Derived"),
    ActDerivedPair = ("衍点对", "Derived pair"),
    ActCrossPair = ("骈叉线", "DuCrossLine"),
    ActCrossForm = ("叉线二次型", "CrossLine form"),
    ActDuDotPair = ("骈点·两点", "DuDot (2 pts)"),
    ActQuDotFour = ("合点·四点", "QuDot (4 pts)"),
    ActTriDot = ("汆点", "TriDot"),
    ActTriLine = ("汆线", "TriLine"),
    ActTriCircle = ("汆圆", "TriCircle"),
    ActTriSides = ("三边", "Sides"),
    ActTriVertices = ("三顶点", "Vertices"),
    ActCentroid = ("重心", "Centroid"),
    ActCircumcenter = ("外心", "Circumcenter"),
    ActOrthocenter = ("垂心", "Orthocenter"),
    ActIncenter = ("内心", "Incenter"),
    ActCircumcircle = ("外接圆", "Circumcircle"),
    ActOrthic = ("垂足", "Orthic"),
    ActIntouch = ("内切点", "Intouch"),
    ActIncircle = ("内切圆", "Incircle"),
    ActExcircles = ("旁切圆", "Excircles"),
    ActExcenters = ("旁心", "Excenters"),
    ActExtouch = ("旁切点", "Extouch"),
    ActGergonne = ("热尔冈点", "Gergonne"),
    ActNagel = ("奈格尔点", "Nagel"),
    ActMedial = ("中点", "Medial"),
    ActNinepoint = ("九点圆", "Nine-point"),
    ActNinecenter = ("九点圆心", "Nine-pt center"),
    ActEuler = ("欧拉线", "Euler line"),
    ActTriCenters = ("三圆心", "Centers"),
    ActTriCircles = ("三圆", "Circles"),
    ActTriRadcenter = ("根心", "Rad. center"),
    ActCrossLinePair = ("叉线·两线", "CrossLine (2 lines)"),
    ActCrossLineFour = ("叉线·四点", "CrossLine (4 pts)"),
    ActCrossLineThree = ("叉线·三点", "CrossLine (3 pts)"),
    ActCrossLineCenter = ("叉线·点+骈点连线", "CrossLine (pt+DuDot)"),
    ActDuCrossLinePair = ("骈叉线·两叉", "DuCrossLine (2)"),
    ActMeetLine = ("与直线交", "Meet line"),
    ActMeetCrossLine = ("交叉线", "CrossLine ∩"),
    ActMeetDuCrossLine = ("交骈叉线", "DuCrossLine ∩"),
    ActOnConic = ("曲线上点", "On conic"),
    ActOnLine = ("直线上点", "On line"),
    ActRadicalCenter = ("三圆根心", "Rad. center"),
    ActDegeneratePoint = ("退化点", "Degen. pt"),
    ActDegenerateLine = ("退化直线", "Degen. line"),
    ActRealDirectrix = ("实准线", "Real directrix"),
    ActDegenerateCross = ("退化叉线", "Degen. cross"),
    ActPolars = ("点对极线", "Polars"),
    ActTangent = ("切线对", "Tangents"),
    ActInvertConic = ("反演曲线", "Invert conic"),
    ActCircleCircle = ("两圆交点", "Circle ∩ circle"),
    ActInfinityMeet = ("交灭线", "Conic ∩ ∞"),
    ActQuDotFromPairs = ("两点对合点", "QuDot from DuDots"),
    ActQuDotCrossConic = ("叉线与曲线交点", "CrossLine ∩ conic"),
    ActParabola = ("抛物线", "Parabola"),
    ActParabolaTangent = ("两切点抛物线", "Parabola (2 touch pts)"),
    ActParabolaTangents = ("抛物线·两切线", "Parabola (2 tangents)"),
    ActConic4DTangent = ("四点+切线", "4 dots + tangent"),
    ActConic3D2Tangent = ("三点+两切线", "3 dots + 2 tangents"),
    ActConicCenter3 = ("中心+三点", "Center + 3 pts"),
    ActConic4LineContact = ("四切线+切点", "4 tangents + touch"),
    ActEllipseFociPair = ("焦骈点", "Foci (DuDot)"),
    ActHyperFociPair = ("焦骈点", "Foci (DuDot)"),
    ActEllipse2Foci = ("椭圆·两焦点", "Ellipse (2 foci)"),
    ActHyper2Foci = ("双曲线·两焦点", "Hyperbola (2 foci)"),
    ActHyperAsymptotes = ("双曲线·渐近线", "Hyperbola (asym.)"),
    ActConicFDE = ("焦点准线离心率", "Focus+directrix+e"),
    ActCenterTangent = ("中心+两点及一点切线", "Center+2 pts+tangent"),
    ActConic6 = ("六系数曲线", "6 coefficients"),
    ActCircleRadius = ("圆心+半径", "Center+radius"),
    ActParallel = ("平行线", "Parallel"),
    ActPerpendicular = ("垂线", "Perpendicular"),
    ActConjEllipse = ("椭圆·中心+共轭点", "Ellipse (ctr+conj.)"),
    ActConjHyperbola = ("双曲线·中心+共轭点", "Hyperbola (ctr+conj.)"),
    ActDissocDuDot = ("骈点解构", "Dissociate DuDot"),
    ActDissocCrossLine = ("叉线解构", "Dissociate CrossLine"),
    ActValues = ("数值", "Values"),
    ExamplesHint = ("选择一个示例载入。", "Choose an example to load."),
    ActInputNumber = ("输入数值", "Enter values"),
    ActEmpty = ("此类型暂无操作", "No actions for this type"),
    NoteAddAbove = ("上方新增注释", "Add comment above"),
    NoteAddInline = ("行末新增注释", "Add trailing comment"),
    Notes = ("注释", "Comments"),
    NoteAbove = ("上方注释", "Comment above"),
    NoteInline = ("行末注释", "Trailing comment"),
    NoteAddAboveHint = ("点击添加上方注释", "Click to add a comment above"),
    NoteAddInlineHint = ("点击添加行末注释", "Click to add a trailing comment"),
    NoteInputHint = ("写点注释…", "Write a comment…"),
    ActBuilding = ("构造中", "Building"),
    ActNeed = ("还需要", "Needs"),
    ActClickCanvas = ("在画布上点击", "Click the canvas"),
    ActPickObject = ("点击一个对象", "Click an object"),
    ActCancelHint = ("Esc 取消", "Esc to cancel"),
    ActSelectDot = ("选择一点", "Select a dot"),
    ActSelectLine = ("选择一条直线", "Select a line"),
    ActSelectConic = ("选择一条圆锥曲线", "Select a conic"),
    ActSelectDuDot = ("选择一个骈点", "Select a DuDot"),
    ActSelectQuDot = ("选择一个合点", "Select a QuDot"),
    ActSelectCrossLine = ("选择一条叉线", "Select a CrossLine"),
    ActSelectDuCrossLine = ("选择一条骈叉线", "Select a DuCrossLine"),
    ActSelectTDot = ("选择一个汆点", "Select a TriDot"),
    ActSelectTLine = ("选择一条汆线", "Select a TriLine"),
    ActSelectTCir = ("选择一个汆圆", "Select a TriCircle"),
    ActSelectBool = ("选择一个布尔", "Select a boolean"),
    ActPickOnLine = ("在直线上取点", "Pick a point on the line"),
    ActPickOnCurve = ("在曲线上取点", "Pick a point on the conic"),
    ActReadyBuild = ("可以构造", "Ready to build"),
    ActBuild = ("构造", "Build"),
    ActNameIllegal = ("非法名字", "Invalid name"),
    ActNameReserved = ("名字与保留字冲突", "Reserved name"),
    ActNameTaken = ("名字已存在", "Name already used"),
    ActEditValue = ("点击编辑数值", "Click to edit value"),
    TimeValue = ("时间", "Time"),
    ActUseTime = ("使用 T!", "Use T!"),
    ActUseNumber = ("改为数值", "Use number"),
    ActValueInvalid = ("数值无效", "Invalid number"),
    ActRewindHint = ("点击退回此步", "Click to rewind to this step"),
    ActBoundAnchor = ("锚点：来自构造前的选中对象", "Anchor: selected before building"),
    ActStepBack = ("上一步", "Step back"),

    // ---- 移动端底栏 ----
    TabObjects = ("对象", "Objects"),
    TabAct = ("操作", "Actions"),
    TabProps = ("属性", "Props"),
    TabPages = ("页面", "Pages"),

    // ---- 主题名 ----
    ThemeGruvboxNight = ("Gruvbox 夜间", "Gruvbox Night"),
    ThemeGruvboxDay = ("Gruvbox 日间", "Gruvbox Day"),
    ThemeAtomNight = ("Atom 夜间", "Atom Night"),
    ThemeAtomDay = ("Atom 日间", "Atom Day"),
}

impl Lang {
    /// 取一条固定文案。
    #[inline]
    pub const fn t(self, text: Text) -> &'static str {
        text.text(self)
    }
}

// ---------------------------------------------------------------------------
// 词汇表
// ---------------------------------------------------------------------------

/// 几何类型的长名称。
pub const fn kind(lang: Lang, kind: GeoKind) -> &'static str {
    match kind {
        GeoKind::Dot => Text::KindDot.text(lang),
        GeoKind::Line => Text::KindLine.text(lang),
        GeoKind::Conic => Text::KindConic.text(lang),
        GeoKind::Ddot => Text::KindDuDot.text(lang),
        GeoKind::Qdot => Text::KindQuDot.text(lang),
        GeoKind::XLine => Text::KindCrossLine.text(lang),
        GeoKind::DXLine => Text::KindDuCrossLine.text(lang),
        GeoKind::Tdot => Text::KindTDot.text(lang),
        GeoKind::TLine => Text::KindTLine.text(lang),
        GeoKind::Tcir => Text::KindTCir.text(lang),
        GeoKind::Bool => Text::KindBool.text(lang),
        GeoKind::Float => Text::KindFloat.text(lang),
    }
}

/// 几何类型的短名称（名牌右上角）。
pub const fn kind_short(lang: Lang, kind: GeoKind) -> &'static str {
    match kind {
        GeoKind::Dot => Text::KindShortDot.text(lang),
        GeoKind::Line => Text::KindShortLine.text(lang),
        GeoKind::Conic => Text::KindShortConic.text(lang),
        GeoKind::Ddot => Text::KindShortDuDot.text(lang),
        GeoKind::Qdot => Text::KindShortQuDot.text(lang),
        GeoKind::XLine => Text::KindShortCrossLine.text(lang),
        GeoKind::DXLine => Text::KindShortDuCrossLine.text(lang),
        GeoKind::Tdot => Text::KindShortTDot.text(lang),
        GeoKind::TLine => Text::KindShortTLine.text(lang),
        GeoKind::Tcir => Text::KindShortTCir.text(lang),
        GeoKind::Bool => Text::KindShortBool.text(lang),
        GeoKind::Float => Text::KindShortFloat.text(lang),
    }
}

/// 网格模式名称。
pub const fn grid_mode(lang: Lang, mode: GridMode) -> &'static str {
    match mode {
        GridMode::Off => Text::GridOff.text(lang),
        GridMode::Major => Text::GridMajor.text(lang),
        GridMode::Full => Text::GridFull.text(lang),
        GridMode::Dots => Text::GridDots.text(lang),
        GridMode::Triangle => Text::GridTriangle.text(lang),
    }
}

// ---------------------------------------------------------------------------
// 带参数的文案
// ---------------------------------------------------------------------------

/// 画布属性栏标题：`属性 - 画布 - 平面视图` / `Properties · Canvas · Plane view`。
pub fn props_canvas_title(lang: Lang, kind: &str) -> String {
    match lang {
        Lang::Zh => format!("属性 - 画布 - {kind}"),
        Lang::En => format!("Properties · Canvas · {kind}"),
    }
}

/// 属性栏标题：`属性 - 点 A` / `Properties · Dot A`。
pub fn props_title(lang: Lang, kind: &str, name: &str) -> String {
    match lang {
        Lang::Zh => format!("属性 - {kind} {name}"),
        Lang::En => format!("Properties · {kind} {name}"),
    }
}

/// `名字: A` / `Name: A`。
pub fn field_name(lang: Lang, name: &str) -> String {
    match lang {
        Lang::Zh => format!("名字: {name}"),
        Lang::En => format!("Name: {name}"),
    }
}

/// `序号: 3` / `Index: 3`。
pub fn field_index(lang: Lang, index: u64) -> String {
    match lang {
        Lang::Zh => format!("序号: {index}"),
        Lang::En => format!("Index: {index}"),
    }
}

/// `类型: 点` / `Type: Dot`。
pub fn field_type(lang: Lang, kind: &str) -> String {
    match lang {
        Lang::Zh => format!("类型: {kind}"),
        Lang::En => format!("Type: {kind}"),
    }
}

/// 相机中心行的左括号（中文用全角括号与逗号，英文用半角）。
pub const fn center_open(lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => "中心（",
        Lang::En => "Center (",
    }
}

/// 中心坐标之间的分隔符。
pub const fn center_comma(lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => "，",
        Lang::En => ", ",
    }
}

/// 中心行的右括号。
pub const fn center_close(lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => "）",
        Lang::En => ")",
    }
}

/// `变换可逆：true` / `Invertible: true`。
pub fn invertible(lang: Lang, yes: bool) -> String {
    match lang {
        Lang::Zh => format!("变换可逆：{yes}"),
        Lang::En => format!("Invertible: {yes}"),
    }
}

/// 操作栏按钮的短标签（方法名 → 文案）；没有覆盖时回退到方法别名。
pub fn action_label(lang: Lang, method: &str) -> Option<&'static str> {
    Some(match method {
        "l_join_d_d" => Text::ActJoin.text(lang),
        "d_mid_d_d" => Text::ActMidpoint.text(lang),
        "l_polar_d_c" | "l_polar_c_d" => Text::ActPolar.text(lang),
        "d_invert_d_c" => Text::ActInvert.text(lang),
        "d_conj_d" => Text::ActConjugate.text(lang),
        "c_asconic_d" => Text::ActPointCircle.text(lang),
        "c_circle_cp_d_d" => Text::ActCircleCP.text(lang),
        "c_circle_3d_d_d_d" => Text::ActCircle3.text(lang),
        "c_circle_3l_l_l_l" => Text::ActCircle3Lines.text(lang),
        "c_circle_dia_dd" => Text::ActCircleDia.text(lang),
        "c_conic5d_d_d_d_d_d" => Text::ActConic5.text(lang),
        "c_conic5l_l_l_l_l_l" => Text::ActConic5T.text(lang),
        "c_conic_center_tangent_d_d_d_d" => Text::ActCenterTangent.text(lang),
        "d_center_c" | "d_center_dd" | "d_center_qd" | "d_center_x" | "dd_center_dx" => {
            Text::ActCenter.text(lang)
        }
        "d_meet_l_l" => Text::ActIntersect.text(lang),
        "dd_ins_c_l" => Text::ActConicLine.text(lang),
        "dd_ins_l_c" => Text::ActLineConic.text(lang),
        "d_inf_l" => Text::ActInfinity.text(lang),
        "l_radaxis_c_c" => Text::ActRadical.text(lang),
        "c_asconic_l" => Text::ActLineForm.text(lang),
        "l_conj_l" => Text::ActConjLine.text(lang),
        "l_conjdiam_c_l" | "l_conjdiam_l_c" => Text::ActConjDiam.text(lang),
        "c_invert_l_c" => Text::ActInvertLine.text(lang),
        "c_dual_c" => Text::ActDual.text(lang),
        "c_conj_c" => Text::ActConjConic.text(lang),
        "c_conjhyper_c" => Text::ActConjHyper.text(lang),
        "dd_rfoci_c" => Text::ActFociDuDot.text(lang),
        "qd_foci_c" => Text::ActFoci.text(lang),
        "qd_vertices_c" => Text::ActVertices.text(lang),
        "x_asy_c" => Text::ActAsymptote.text(lang),
        "x_axes_c" => Text::ActAxes.text(lang),
        "dx_directrix_c" => Text::ActDirectrix.text(lang),
        "l_line_dd" => Text::ActPairLine.text(lang),
        "dd_pair1_qd" => Text::ActPair1.text(lang),
        "dd_pair2_qd" => Text::ActPair2.text(lang),
        "l_deriv_qd" => Text::ActDerivedLine.text(lang),
        "dd_deriv_qd" => Text::ActDerivedPair.text(lang),
        "dx_cross_qd" => Text::ActCrossPair.text(lang),
        "dd_pair_d_d" => Text::ActDuDotPair.text(lang),
        "qd_d4_d_d_d_d" => Text::ActQuDotFour.text(lang),
        "td_d_d_d" => Text::ActTriDot.text(lang),
        "tl_l_l_l" => Text::ActTriLine.text(lang),
        "tl_sides_td" | "l_l_l_tl" => Text::ActTriSides.text(lang),
        "td_vertices_tl" | "d_d_d_td" => Text::ActTriVertices.text(lang),
        "d_centroid_td" => Text::ActCentroid.text(lang),
        "d_circumcenter_td" => Text::ActCircumcenter.text(lang),
        "d_orthocenter_td" => Text::ActOrthocenter.text(lang),
        "d_incenter_td" => Text::ActIncenter.text(lang),
        "c_circumcircle_td" => Text::ActCircumcircle.text(lang),
        "td_orthic_td" => Text::ActOrthic.text(lang),
        "td_intouch_td" => Text::ActIntouch.text(lang),
        "c_incircle_td" => Text::ActIncircle.text(lang),
        "tc_excircles_td" => Text::ActExcircles.text(lang),
        "td_excenters_td" => Text::ActExcenters.text(lang),
        "td_extouch_td" => Text::ActExtouch.text(lang),
        "d_gergonne_td" => Text::ActGergonne.text(lang),
        "d_nagel_td" => Text::ActNagel.text(lang),
        "td_medial_td" => Text::ActMedial.text(lang),
        "c_ninepoint_td" => Text::ActNinepoint.text(lang),
        "d_ninecenter_td" => Text::ActNinecenter.text(lang),
        "l_euler_td" => Text::ActEuler.text(lang),
        "td_centers_tc" => Text::ActTriCenters.text(lang),
        "c_c_c_tc" => Text::ActTriCircles.text(lang),
        "tc_c_c_c" => Text::ActTriCircle.text(lang),
        "d_radcenter_tc" => Text::ActTriRadcenter.text(lang),
        "x_pair_l_l" => Text::ActCrossLinePair.text(lang),
        "x_d4_d_d_d_d" => Text::ActCrossLineFour.text(lang),
        "x_d3_d_d_d" => Text::ActCrossLineThree.text(lang),
        "x_join_d_dd" => Text::ActCrossLineCenter.text(lang),
        "dx_pair_x_x" | "dx_x2_x_x" => Text::ActDuCrossLinePair.text(lang),
        "dx_join_dd_dd" => Text::ActDuCrossLinePair.text(lang),
        "dd_meet_x_l" | "qd_meet_dx_l" => Text::ActMeetLine.text(lang),
        "dd_meet_l_x" => Text::ActMeetCrossLine.text(lang),
        "qd_meet_l_dx" => Text::ActMeetDuCrossLine.text(lang),
        "qd_ins_x_x" => Text::ActQuDotFromPairs.text(lang),
        "qd_ins_x_c" => Text::ActQuDotCrossConic.text(lang),
        "dx_polar_c_qd" => Text::ActPolars.text(lang),
        "qd_polar_dx_c" => Text::ActPolar.text(lang),
        "d_d_dissoc_dd" => Text::ActDissocDuDot.text(lang),
        "l_l_dissoc_x" => Text::ActDissocCrossLine.text(lang),
        "c_asconic_x" => Text::ActCrossForm.text(lang),
        "d_param_c_f" => Text::ActOnConic.text(lang),
        "d_onl_l_f" => Text::ActOnLine.text(lang),
        "d_radcenter_c_c_c" => Text::ActRadicalCenter.text(lang),
        "d_asdot_c" => Text::ActDegeneratePoint.text(lang),
        "l_asline_c" => Text::ActDegenerateLine.text(lang),
        "x_rdirectrix_c" => Text::ActRealDirectrix.text(lang),
        "x_asxline_c" => Text::ActDegenerateCross.text(lang),
        "x_polar_c_dd" | "x_polar_dd_c" => Text::ActPolars.text(lang),
        "x_tangent_d_c" | "x_tangent_c_d" => Text::ActTangent.text(lang),
        "c_invert_c_c" => Text::ActInvertConic.text(lang),
        "dd_ins_c_c" => Text::ActCircleCircle.text(lang),
        "dd_inf_c" => Text::ActInfinityMeet.text(lang),
        "qd_dd2_dd_dd" => Text::ActQuDotFromPairs.text(lang),
        "c_parab_fd_d_l" => Text::ActParabola.text(lang),
        "c_parab_tangent_d_d_d" => Text::ActParabolaTangent.text(lang),
        "c_parab_tangents_d_d_d_d" => Text::ActParabolaTangents.text(lang),
        "c_conic_4d_tangent_d_d_d_d_d" => Text::ActConic4DTangent.text(lang),
        "c_conic_3d_2tangent_d_d_d_d_d" => Text::ActConic3D2Tangent.text(lang),
        "c_conic_center3_d_d_d_d" => Text::ActConicCenter3.text(lang),
        "c_conic_4l_contact_l_l_l_l_d" => Text::ActConic4LineContact.text(lang),
        "c_ellip_fp_dd_d" | "c_ellip_fp_d_dd" => Text::ActEllipseFociPair.text(lang),
        "c_hyper_fp_dd_d" | "c_hyper_fp_d_dd" => Text::ActHyperFociPair.text(lang),
        "c_ellip_f2p_d_d_d" => Text::ActEllipse2Foci.text(lang),
        "c_hyper_f2p_d_d_d" => Text::ActHyper2Foci.text(lang),
        "c_hyper_ad_x_d" | "c_hyper_ad_d_x" => Text::ActHyperAsymptotes.text(lang),
        "c_conic_fde_d_l_f" => Text::ActConicFDE.text(lang),
        "c_quad_f_f_f_f_f_f" => Text::ActConic6.text(lang),
        "c_circle_cr_d_f" => Text::ActCircleRadius.text(lang),
        "l_par_d_l" | "l_par_l_d" => Text::ActParallel.text(lang),
        "l_perp_d_l" | "l_perp_l_d" => Text::ActPerpendicular.text(lang),
        "c_conic_cde_d_d_d" => Text::ActConjEllipse.text(lang),
        "c_conic_cdh_d_d_d" => Text::ActConjHyperbola.text(lang),
        _ => return None,
    })
}

/// 几何图表中的对象数量。
pub fn objects_count(lang: Lang, count: usize) -> String {
    match lang {
        Lang::Zh => format!("{count} 个对象"),
        Lang::En if count == 1 => "1 object".to_owned(),
        Lang::En => format!("{count} objects"),
    }
}

/// 底部图表栏面板切换按钮的提示：`隐藏操作栏` / `Show action bar`。
pub fn panel_toggle_hint(lang: Lang, name: &str, visible: bool) -> String {
    match (lang, visible) {
        (Lang::Zh, true) => format!("隐藏{name}"),
        (Lang::Zh, false) => format!("显示{name}"),
        (Lang::En, true) => format!("Hide {}", name.to_lowercase()),
        (Lang::En, false) => format!("Show {}", name.to_lowercase()),
    }
}

/// 竖屏操作页头槽的对象上下文标题：`对「直线 l1」` / `For "Line l1"`。
pub fn act_for_object(lang: Lang, kind: &str, name: &str) -> String {
    match lang {
        Lang::Zh => format!("对「{kind} {name}」"),
        Lang::En => format!("For \"{kind} {name}\""),
    }
}

/// 构造中"还需要一个点 / 直线"的提示。
pub fn act_need(lang: Lang, kind: &str) -> String {
    match lang {
        Lang::Zh => format!("还需要：{kind}"),
        Lang::En => format!("Needs: {kind}"),
    }
}

/// 删除确认里的级联提示。
pub fn delete_dependents(lang: Lang, count: usize) -> String {
    match lang {
        Lang::Zh => format!("将一并删除 {count} 个对象（含依赖）："),
        Lang::En if count == 1 => "This also deletes 1 dependent object:".to_owned(),
        Lang::En => format!("This also deletes {count} dependent objects:"),
    }
}

/// 删除图表确认提示：`将删除图表「name」及其 N 个视图。`
pub fn delete_geometry_hint(lang: Lang, name: &str, view_count: usize) -> String {
    match lang {
        Lang::Zh => format!("将删除图表「{name}」及其 {view_count} 个视图。"),
        Lang::En if view_count == 1 => {
            format!("This deletes chart \"{name}\" and its 1 view.")
        }
        Lang::En => format!("This deletes chart \"{name}\" and its {view_count} views."),
    }
}

// ---------------------------------------------------------------------------
// 解析诊断
// ---------------------------------------------------------------------------

/// 诊断定位前缀：`第 3 行第 5 列：…` / `Line 3, column 5: …`。
pub fn diag_location(lang: Lang, line: usize, col: usize, message: &str) -> String {
    match lang {
        Lang::Zh => format!("第 {line} 行第 {col} 列：{message}"),
        Lang::En => format!("Line {line}, column {col}: {message}"),
    }
}

impl Diagnostic {
    /// 按当前界面语言渲染成完整句子（含行 / 列）。
    ///
    /// 方法定义在 i18n 层，保持 `monkey` 不反向依赖文案层；
    /// 调用方仍然可以 `d.message(lang)`。
    pub fn message(&self, lang: Lang) -> String {
        diagnostic(lang, self)
    }
}

/// 把一条结构化诊断渲染成当前语言的完整句子（含定位）。
pub fn diagnostic(lang: Lang, d: &Diagnostic) -> String {
    diag_location(lang, d.line, d.col, &diagnostic_message(lang, d))
}

/// 把一条结构化诊断渲染成当前语言的纯消息（不含行/列定位）。
pub fn diagnostic_message(lang: Lang, d: &Diagnostic) -> String {
    match &d.kind {
        DiagKind::MissingColon => match lang {
            Lang::Zh => "缺少 ':' 与方法名".to_owned(),
            Lang::En => "missing ':' and method name".to_owned(),
        },
        DiagKind::UnknownMethod(name) => match lang {
            Lang::Zh => format!("未知方法「{name}」"),
            Lang::En => format!("unknown method \"{name}\""),
        },
        DiagKind::OutputNameCount { method, outs, got } => match lang {
            Lang::Zh => {
                format!("方法「{method}」产出 {outs} 个对象，需要 {outs} 个名字（得到 {got} 个）")
            }
            Lang::En => format!(
                "method \"{method}\" produces {outs} object(s) and needs {outs} name(s), got {got}"
            ),
        },
        DiagKind::IllegalName(name) => match lang {
            Lang::Zh => format!("非法名字「{name}」"),
            Lang::En => format!("invalid name \"{name}\""),
        },
        DiagKind::ReservedName(name) => match lang {
            Lang::Zh => format!("名字「{name}」与保留字冲突"),
            Lang::En => format!("name \"{name}\" conflicts with a reserved word"),
        },
        DiagKind::DuplicateDef(name) => match lang {
            Lang::Zh => format!("名字「{name}」重复定义"),
            Lang::En => format!("name \"{name}\" is already defined"),
        },
        DiagKind::DuplicateName(name) => match lang {
            Lang::Zh => format!("名字「{name}」重复"),
            Lang::En => format!("duplicate name \"{name}\""),
        },
        DiagKind::ArgCount { method, need, got } => match lang {
            Lang::Zh => format!("方法「{method}」需要 {need} 个实参，得到 {got} 个"),
            Lang::En => format!("method \"{method}\" expects {need} argument(s), got {got}"),
        },
        DiagKind::NeedReal(token) => match lang {
            Lang::Zh => format!("此处需要实数（f64）、实数变量或 T!，得到「{token}」"),
            Lang::En => {
                format!("expected a real (f64) number, real variable or T! here, got \"{token}\"")
            }
        },
        DiagKind::TypeMismatch {
            method,
            need,
            arg,
            got,
        } => match lang {
            Lang::Zh => format!(
                "类型不符：方法「{method}」此处需要{}，而「{arg}」是{}",
                kind(Lang::Zh, *need),
                kind(Lang::Zh, *got)
            ),
            Lang::En => format!(
                "type mismatch: method \"{method}\" expects {} here, but \"{arg}\" is {}",
                kind(Lang::En, *need),
                kind(Lang::En, *got)
            ),
        },
        DiagKind::UnknownName(name) => match lang {
            Lang::Zh => format!("未知名字「{name}」（未定义或前向引用）"),
            Lang::En => format!("unknown name \"{name}\" (undefined or used before definition)"),
        },
        DiagKind::UnterminatedBlockComment => match lang {
            Lang::Zh => "块注释没有闭合（缺少 `*/`）".to_owned(),
            Lang::En => "unterminated block comment (missing `*/`)".to_owned(),
        },
        DiagKind::MalformedSectionHeader(error) => match lang {
            Lang::Zh => match error {
                HeaderError::Unclosed => "分区头格式错误：缺少 ]".to_owned(),
                HeaderError::GeometryArguments => {
                    "分区头格式错误：geometry 只能有一个名字".to_owned()
                }
                HeaderError::ViewsArguments => "分区头格式错误：views 只能有一个名字".to_owned(),
                HeaderError::DocumentArguments => {
                    "分区头格式错误：[document] 不接受参数".to_owned()
                }
                HeaderError::Unknown(name) => format!("未知分区头 {name}"),
            },
            Lang::En => match error {
                HeaderError::Unclosed => "malformed section header: missing ]".to_owned(),
                HeaderError::GeometryArguments => {
                    "malformed section header: geometry takes at most one name".to_owned()
                }
                HeaderError::ViewsArguments => {
                    "malformed section header: views takes at most one name".to_owned()
                }
                HeaderError::DocumentArguments => {
                    "malformed section header: [document] takes no arguments".to_owned()
                }
                HeaderError::Unknown(name) => format!("unknown section header {name}"),
            },
        },
        DiagKind::DocumentAfterGeometry => match lang {
            Lang::Zh => "[document] 必须写在所有 [geometry ...] 之前".to_owned(),
            Lang::En => "[document] must appear before any [geometry ...]".to_owned(),
        },
        DiagKind::DuplicateDocument => match lang {
            Lang::Zh => "[document] 只能出现一次".to_owned(),
            Lang::En => "[document] may appear only once".to_owned(),
        },
        DiagKind::DuplicateViewsSection => match lang {
            Lang::Zh => "[views ...] 对同一几何图表只能出现一次".to_owned(),
            Lang::En => "[views ...] may appear only once per geometry".to_owned(),
        },
        DiagKind::ViewsBeforeGeometry => match lang {
            Lang::Zh => "[views ...] 之前必须至少有一个 [geometry ...]".to_owned(),
            Lang::En => "at least one [geometry ...] must appear before [views ...]".to_owned(),
        },
        DiagKind::CodeOutsideGeometry => match lang {
            Lang::Zh => "第一个分区头之前只能写注释".to_owned(),
            Lang::En => "only comments are allowed before the first section header".to_owned(),
        },
        DiagKind::MissingGeometrySection => match lang {
            Lang::Zh => "文件缺少 [geometry] 分区".to_owned(),
            Lang::En => "the file is missing a [geometry] section".to_owned(),
        },
        DiagKind::IllegalGeometryName(name) => match lang {
            Lang::Zh => format!("非法几何名「{name}」"),
            Lang::En => format!("invalid geometry name \"{name}\""),
        },
        DiagKind::DuplicateGeometry(name) => match lang {
            Lang::Zh => format!("几何图表「{name}」重复定义"),
            Lang::En => format!("geometry \"{name}\" is already defined"),
        },
        DiagKind::UnknownGeometry(name) => match lang {
            Lang::Zh => format!("引用了不存在的几何图表「{name}」"),
            Lang::En => format!("references unknown geometry \"{name}\""),
        },
        DiagKind::InvalidViewMode(mode) => match lang {
            Lang::Zh => format!("视图 mode 无效：「{mode}」"),
            Lang::En => format!("invalid view mode: \"{mode}\""),
        },
        DiagKind::InvalidActiveView(value) => match lang {
            Lang::Zh => format!("active 视图下标无效：「{value}」"),
            Lang::En => format!("invalid active view index: \"{value}\""),
        },
        DiagKind::InvalidExportSetting(value) => match lang {
            Lang::Zh => format!("视图导出设置无效：「{value}」"),
            Lang::En => format!("invalid view export setting: \"{value}\""),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has_cjk(s: &str) -> bool {
        s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
    }

    #[test]
    fn every_text_has_both_languages() {
        for &text in Text::ALL {
            for lang in Lang::ALL {
                assert!(!text.text(lang).is_empty(), "{text:?} / {lang:?} 为空");
            }
        }
    }

    #[test]
    fn english_text_has_no_cjk() {
        for &text in Text::ALL {
            let s = text.text(Lang::En);
            assert!(!has_cjk(s), "{text:?} 的英文文案含汉字：{s}");
        }
    }

    #[test]
    fn dynamic_texts_are_localized() {
        assert_eq!(props_title(Lang::Zh, "点", "A"), "属性 - 点 A");
        assert_eq!(props_title(Lang::En, "Dot", "A"), "Properties · Dot A");
        assert_eq!(invertible(Lang::Zh, true), "变换可逆：true");
        assert_eq!(invertible(Lang::En, true), "Invertible: true");
        assert_eq!(
            delete_dependents(Lang::Zh, 2),
            "将一并删除 2 个对象（含依赖）："
        );
        assert_eq!(
            delete_dependents(Lang::En, 1),
            "This also deletes 1 dependent object:"
        );
        assert_eq!(
            delete_dependents(Lang::En, 3),
            "This also deletes 3 dependent objects:"
        );
    }

    #[test]
    fn diagnostic_renders_both_languages() {
        let d = Diagnostic {
            line: 3,
            col: 5,
            kind: DiagKind::UnknownMethod("d_zzz".to_owned()),
        };
        assert_eq!(
            diagnostic(Lang::Zh, &d),
            "第 3 行第 5 列：未知方法「d_zzz」"
        );
        assert_eq!(
            diagnostic(Lang::En, &d),
            "Line 3, column 5: unknown method \"d_zzz\""
        );
        assert!(!has_cjk(&diagnostic(Lang::En, &d)));

        let d = Diagnostic {
            line: 1,
            col: 2,
            kind: DiagKind::TypeMismatch {
                method: "l_join_d_d".to_owned(),
                need: GeoKind::Dot,
                arg: "l".to_owned(),
                got: GeoKind::Line,
            },
        };
        assert_eq!(
            diagnostic(Lang::En, &d),
            "Line 1, column 2: type mismatch: method \"l_join_d_d\" expects Dot here, but \"l\" is Line"
        );
    }
}
