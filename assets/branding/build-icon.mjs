import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

/*
 * 品牌 SVG 母版生成器（纯字符串拼装，不依赖任何 npm 包，也不读取字体/图片）。
 *
 * 作用：
 *   用一组固定几何坐标与色板，生成 5 个可被 Inkscape 继续编辑的独立 SVG 文件：
 *     1. geomky-icon-primary.svg          暖纸圆角底板主图标（平台图标唯一图形来源）
 *     2. geomky-icon-night.svg            墨色底板替代方案（设计母版/预留）
 *     3. geomky-icon-mark.svg             透明底单色标记（Android 单色图标来源）
 *     4. geomky-layout-construction.svg   构造与规范展示页（量测/设计参考）
 *     5. geomky-layout-size-test.svg      16–256px 明暗尺寸检查页
 *
 * 与 build-platform-icons.mjs 的分工：
 *   - 本脚本只生成 SVG 源文件，不生成 PNG/ICO/RES/PWA/OG 图；
 *   - build-platform-icons.mjs 读取 primary / mark 母版，再离线生成全部平台产物；
 *   - 直接改母版 SVG（例如用 Inkscape 微调）后可直接跑 build-platform-icons.mjs；
 *     但若重新运行本脚本，会覆盖这 5 个 SVG。因此：
 *       改几何/配色 → 改本脚本 → node build-icon.mjs
 *                    → cd .. ../../assets/branding && npm run icons
 *   注意：平台脚本假设 primary 的最后一个 <defs> 到 </svg> 之间为完整内容，
 *   且存在 id="p1-tile" 的底板层；修改结构或标记包围范围时要同步平台脚本参数
 *   （MARK_CENTER / MARK_RADIUS）与文档 doc/work/branding.md。
 *
 * 输出固定写到本脚本所在目录，整个 branding/ 目录可以整体移动。
 */
const OUT = path.dirname(fileURLToPath(import.meta.url));
fs.mkdirSync(OUT, { recursive: true });

// 1024×1024 母版坐标系中的几何参数：
//   A/B 为左三角底边两端，C（变量名 CP，避免与色板 C 重名）/D 为右三角两端，
//   X 为 AD 与 BC 两线交点（仅用于填充三角形的公共顶点，不画成节点）。
//   四节点半径 R、描边宽度 SW、底板圆角半径 TILE_R 均为像素单位。
const A = { x: 130.37, y: 625.21 };
const B = { x: 381.81, y: 358.08 };
const CP = { x: 712.20, y: 776.93 };
const D = { x: 893.63, y: 347.07 };
const X = { x: 489.34, y: 494.40 };
const R = 44;
const SW = 32;
const TILE_R = 228;

// 品牌色板：paper/ink/rose/teal 为暖纸主图标；night* 为墨色方案；
// mono* 为透明底手稿灰标记；sheet/card/grid/bbox/guide/dim 等仅用于构造展示页。
const C = {
  paper: '#F6F1E6',
  ink: '#3A372E',
  rose: '#EDBECB',
  teal: '#A9CEC9',
  night: '#1D1D20',
  nightInk: '#DBD2BD',
  nightRose: '#E9A9BC',
  nightTeal: '#83BEB8',
  nightFillOpacity: 0.66,
  monoFill: '#E8E8E8',
  monoStroke: '#5A554A',
  monoNode: '#3A372E',
  sheet: '#F7F3E9',
  card: '#FCF9F2',
  cardLine: '#DDD4C3',
  muted: '#746A5C',
  overline: '#8A7E6C',
  gridMinor: '#E4DDCE',
  gridMajor: '#D7CEBC',
  bbox: '#A59883',
  guide: '#B8AD9B',
  dim: '#7F7463'
};
C.rosePale = '#F0C5D1';
C.tealPale = '#B4D5D0';

// 数字保留两位小数并去掉尾随 0；p() 输出 SVG path 用的 "x,y" 坐标；
// esc() 仅用于文本节点转义 & < >，避免标题中的特殊字符破坏 XML。
const n = (v) => Number(v.toFixed(2));
const p = (pt) => `${n(pt.x)},${n(pt.y)}`;
const esc = (s) => String(s).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');

// 两块填充三角形：左 ABX 与右 XCD；opacity 仅在墨色方案使用。
function faces({ fillL, fillR, idp = '', opacity }) {
  const id = (s) => (idp ? ` id="${idp}-${s}"` : '');
  const fo = opacity != null ? ` fill-opacity="${opacity}"` : '';
  return `    <path${id('face-left')} inkscape:label="左三角 ABX" d="M ${p(A)} L ${p(B)} L ${p(X)} Z" fill="${fillL}"${fo}/>
    <path${id('face-right')} inkscape:label="右三角 XCD" d="M ${p(X)} L ${p(CP)} L ${p(D)} Z" fill="${fillR}"${fo}/>`;
}

// 四条描边线：AB / CD 为两三角外缘，AD 与 BC 为交叉主线；统一圆头圆角。
// idp 为图层前缀（p1/p2/p3/p4 等），保证同一 SVG 内 id 唯一。
function strokes({ color, sw = SW, idp = '' }) {
  const id = (s) => (idp ? ` id="${idp}-${s}"` : '');
  const s = `fill="none" stroke="${color}" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round"`;
  return `    <path${id('edge-ab')} inkscape:label="AB · 左三角外缘" d="M ${p(A)} L ${p(B)}" ${s}/>
    <path${id('edge-cd')} inkscape:label="CD · 右三角外缘" d="M ${p(CP)} L ${p(D)}" ${s}/>
    <path${id('line-ad')} inkscape:label="AD · 主交线" d="M ${p(A)} L ${p(D)}" ${s}/>
    <path${id('line-bc')} inkscape:label="BC · 对偶交线" d="M ${p(B)} L ${p(CP)}" ${s}/>`;
}

// 四个实心节点 A/B/C/D（交点 X 不画节点）；带 Inkscape 中文图层标签。
function nodes({ fill, r = R, idp = '' }) {
  const id = (s) => (idp ? ` id="${idp}-${s}"` : '');
  return [
    ['A', '节点 A · 左', A],
    ['B', '节点 B · 上左', B],
    ['C', '节点 C · 下右', CP],
    ['D', '节点 D · 上右', D]
  ].map(([k, label, pt]) => `    <circle${id('node-' + k.toLowerCase())} inkscape:label="${label}" cx="${pt.x}" cy="${pt.y}" r="${r}" fill="${fill}"/>`).join('\n');
}

// 输出一个 Inkscape 图层组；locked=true（底板层）写入 sodipodi:insensitive，
// 在 Inkscape 中默认锁定，避免误选底板。平台脚本通过 id="p1-tile" 识别并移除底板。
function layer({ id, label, locked = false, body, extra = '' }) {
  const lock = locked ? ' sodipodi:insensitive="true"' : '';
  return `<g inkscape:groupmode="layer" id="${id}" inkscape:label="${esc(label)}"${lock}${extra ? ' ' + extra : ''}>\n${body}\n</g>`;
}

// 便捷组合（当前未参与输出，保留给后续页面复用：填充 + 线 + 节点）。
const mark = (opts) => `${faces(opts)}\n${strokes(opts)}\n${nodes(opts)}`;

/* ------------------------------------------------------------------ */
/* 共享 defs：展示页使用的 32px 网格图案                               */
/* ------------------------------------------------------------------ */
const defs = `  <defs id="defs-brand">
    <pattern id="bp-grid" width="32" height="32" patternUnits="userSpaceOnUse">
      <path d="M 32,0 H 0 V 32" fill="none" stroke="${C.gridMinor}" stroke-width="1"/>
    </pattern>
  </defs>`;

/* ------------------------------------------------------------------ */
/* 页面 1 — 主图标：暖纸圆角底板 + 莓红/青绿双三角 + 墨色线点           */
/* 平台脚本要求底板层 id 必须为 p1-tile；其余图层可自由调整。           */
/* ------------------------------------------------------------------ */
const p1 = [
  layer({
    id: 'p1-tile',
    label: 'P1 / 底板 · 暖纸圆角',
    locked: true,
    body: `  <rect id="p1-tile-bg" inkscape:label="暖纸圆角底板 · R228" x="0" y="0" width="1024" height="1024" rx="${TILE_R}" ry="${TILE_R}" fill="${C.paper}"/>`
  }),
  layer({
    id: 'p1-faces',
    label: 'P1 / 填充 · 双三角',
    body: faces({ fillL: C.rose, fillR: C.teal, idp: 'p1' })
  }),
  layer({
    id: 'p1-strokes',
    label: 'P1 / 线条 · 交叉边',
    body: strokes({ color: C.ink, idp: 'p1' })
  }),
  layer({
    id: 'p1-nodes',
    label: 'P1 / 节点 · 四顶点',
    body: nodes({ fill: C.ink, idp: 'p1' })
  })
].join('\n');

/* ------------------------------------------------------------------ */
/* 页面 2 — 墨色底板替代方案：暖砂线点 + 半透明玫红/青绿填充            */
/* 当前平台产物不直接使用，作为夜间主题母版与后续扩展保留。             */
/* ------------------------------------------------------------------ */
const p2 = [
  layer({
    id: 'p2-tile',
    label: 'P2 / 底板 · 墨色圆角',
    locked: true,
    body: `  <rect id="p2-tile-bg" inkscape:label="墨色圆角底板 · R228" x="0" y="0" width="1024" height="1024" rx="${TILE_R}" ry="${TILE_R}" fill="${C.night}"/>`
  }),
  layer({
    id: 'p2-faces',
    label: 'P2 / 填充 · 双三角',
    body: faces({ fillL: C.nightRose, fillR: C.nightTeal, idp: 'p2', opacity: C.nightFillOpacity })
  }),
  layer({
    id: 'p2-strokes',
    label: 'P2 / 线条 · 交叉边',
    body: strokes({ color: C.nightInk, idp: 'p2' })
  }),
  layer({
    id: 'p2-nodes',
    label: 'P2 / 节点 · 四顶点',
    body: nodes({ fill: C.nightInk, idp: 'p2' })
  })
].join('\n');

/* ------------------------------------------------------------------ */
/* 页面 3 — 透明底手稿灰标记：无底板，保留浅灰填充与深灰线点            */
/* 供 build-platform-icons.mjs 生成 Android 13+ 单色图标（会再强制纯黑）。 */
/* ------------------------------------------------------------------ */
const p3 = [
  layer({
    id: 'p3-faces',
    label: 'P3 / 填充 · 手稿灰',
    body: faces({ fillL: C.monoFill, fillR: C.monoFill, idp: 'p3' })
  }),
  layer({
    id: 'p3-strokes',
    label: 'P3 / 线条 · 手稿灰',
    body: strokes({ color: C.monoStroke, idp: 'p3' })
  }),
  layer({
    id: 'p3-nodes',
    label: 'P3 / 节点 · 四顶点',
    body: nodes({ fill: C.monoNode, idp: 'p3' })
  })
].join('\n');

/* ------------------------------------------------------------------ */
/* 页面 4 — 构造与规范展示页（非平台图标产物）                          */
/* 在 1024×1024 图纸上画网格、尺寸标注、点标签、色板与参数卡片；       */
/* 坐标来自母版几何，bbox 为四节点+描边的外接矩形范围（设计参考值）。   */
/* ------------------------------------------------------------------ */
const bbox = { x: 86.37, y: 303.07, w: 851.26, h: 517.86 };

// SVG 文本辅助：可指定字体、字重、对齐、字距；halo=true 时加纸张色描边
// 让标签压在网格/图形上仍清晰；family 默认 Microsoft YaHei 仅影响展示页。
const txt = ({ x, y, s, size = 15, fill = C.ink, family = 'Microsoft YaHei', weight = 400, anchor = 'start', ls = 0, halo = false, extra = '' }) =>
  `<text x="${x}" y="${y}" font-family="${family}" font-size="${size}" font-weight="${weight}" fill="${fill}" text-anchor="${anchor}"${ls ? ` letter-spacing="${ls}"` : ''}${halo ? ` paint-order="stroke" stroke="${C.sheet}" stroke-width="6" stroke-linejoin="round"` : ''}${extra ? ' ' + extra : ''}>${esc(s)}</text>`;

// 展示页底部信息卡片的圆角矩形底板。
const card = (x, y, w, h) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="20" ry="20" fill="${C.card}" stroke="${C.cardLine}" stroke-width="1.5"/>`;

const p4bg = `  <rect id="p4-paper" x="0" y="0" width="1024" height="1024" fill="${C.sheet}"/>
  <rect id="p4-grid" x="0" y="0" width="1024" height="1024" fill="url(#bp-grid)"/>
  <path id="p4-grid-major" d="M 256,0 V 1024 M 512,0 V 1024 M 768,0 V 1024 M 0,256 H 1024 M 0,512 H 1024 M 0,768 H 1024" fill="none" stroke="${C.gridMajor}" stroke-width="1.2"/>`;

const p4annotations = `  <!-- layout guides & dimensions -->
  <g id="p4-guides" fill="none">
    <rect id="p4-bbox" x="${bbox.x}" y="${bbox.y}" width="${bbox.w}" height="${bbox.h}" stroke="${C.bbox}" stroke-width="1.3" stroke-dasharray="6 6"/>
    <path id="p4-center-lines" d="M 512,158 V 826 M 48,512 H 976" stroke="${C.guide}" stroke-width="1.2" stroke-dasharray="2 7"/>
    <circle id="p4-canvas-center" cx="512" cy="512" r="5" fill="${C.sheet}" stroke="${C.dim}" stroke-width="1.4"/>
    <path id="p4-dim-w" d="M 86.37,202 H 937.63 M 86.37,193 V 211 M 937.63,193 V 211 M 86.37,216 V 298 M 937.63,216 V 298" stroke="${C.dim}" stroke-width="1.4"/>
    <path id="p4-dim-h" d="M 966,303.07 V 820.93 M 956,303.07 H 976 M 956,820.93 H 976 M 944,303.07 H 980 M 944,820.93 H 980" stroke="${C.dim}" stroke-width="1.4"/>
  </g>

  <!-- title -->
  <g id="p4-title">
    ${txt({ x: 64, y: 64, s: 'GEOMKY / ICON CONSTRUCTION', size: 12.5, fill: C.overline, family: 'Consolas', ls: 2.2 })}
    ${txt({ x: 64, y: 108, s: '图标构造与比例', size: 38, weight: 700 })}
    ${txt({ x: 64, y: 142, s: '四节点  ·  双三角  ·  一个交点', size: 17, fill: C.muted })}
    ${txt({ x: 960, y: 68, s: 'MASTER 01 · 2026.12', size: 12.5, fill: C.overline, family: 'Consolas', anchor: 'end', ls: 2 })}
    ${txt({ x: 960, y: 104, s: '1024 × 1024 px', size: 22, weight: 700, family: 'Consolas', anchor: 'end' })}
    ${txt({ x: 960, y: 132, s: 'sRGB · 矢量母版', size: 15, fill: C.muted, anchor: 'end' })}
  </g>

  <!-- dimension labels -->
  <g id="p4-dim-labels">
    ${txt({ x: 512, y: 189, s: '851.3 px', size: 15, weight: 700, family: 'Consolas', anchor: 'middle', halo: true })}
    <text x="986" y="562" transform="rotate(-90 986 562)" font-family="Consolas" font-size="15" font-weight="700" fill="${C.ink}" text-anchor="middle" paint-order="stroke" stroke="${C.sheet}" stroke-width="6" stroke-linejoin="round">517.9 px</text>
  </g>

  <!-- the mark, slightly lighter fills so the sheet reads as a blueprint -->
  <g id="p4-mark">
    <g id="p4-fills" opacity="0.92">
      <path d="M ${p(A)} L ${p(B)} L ${p(X)} Z" fill="${C.rosePale}"/>
      <path d="M ${p(X)} L ${p(CP)} L ${p(D)} Z" fill="${C.tealPale}"/>
    </g>
    <g id="p4-lines" fill="none" stroke="${C.ink}" stroke-width="${SW}" stroke-linecap="round" stroke-linejoin="round">
      <path d="M ${p(A)} L ${p(B)}"/>
      <path d="M ${p(CP)} L ${p(D)}"/>
      <path d="M ${p(A)} L ${p(D)}"/>
      <path d="M ${p(B)} L ${p(CP)}"/>
    </g>
    <g id="p4-nodes" fill="${C.ink}">
      <circle cx="${A.x}" cy="${A.y}" r="${R}"/>
      <circle cx="${B.x}" cy="${B.y}" r="${R}"/>
      <circle cx="${CP.x}" cy="${CP.y}" r="${R}"/>
      <circle cx="${D.x}" cy="${D.y}" r="${R}"/>
    </g>
    <circle id="p4-x-marker" cx="${X.x}" cy="${X.y}" r="14.5" fill="${C.sheet}" stroke="${C.ink}" stroke-width="3"/>
  </g>

  <!-- point labels -->
  <g id="p4-labels">
    ${txt({ x: 74, y: 633, s: 'A', size: 22, weight: 700, family: 'Consolas', anchor: 'end', halo: true })}
    ${txt({ x: 324, y: 366, s: 'B', size: 22, weight: 700, family: 'Consolas', anchor: 'end', halo: true })}
    ${txt({ x: 770, y: 785, s: 'C', size: 22, weight: 700, family: 'Consolas', anchor: 'start', halo: true })}
    ${txt({ x: 946, y: 357, s: 'D', size: 22, weight: 700, family: 'Consolas', anchor: 'start', halo: true })}
    ${txt({ x: 463, y: 476, s: 'X 交点', size: 14.5, weight: 700, anchor: 'end', halo: true })}
  </g>`;

const specRows = [
  ['节点数量', '4 × Ø 88.0 px'],
  ['交点 X', '1 个 · 不加节点'],
  ['描边', '32.0 px · 圆头'],
  ['三角面积比', '左 : 右 = 0.428 : 1']
];

const swatches = [
  { cx: 448, hex: C.paper, name: '纸色', border: true },
  { cx: 504, hex: C.ink, name: '墨色' },
  { cx: 560, hex: C.rose, name: '莓红' },
  { cx: 616, hex: C.teal, name: '青绿' },
  { cx: 672, hex: C.night, name: '夜墨' }
];

const paramRows = [
  ['主交线 AD', '+20.0°'],
  ['对偶线 BC', '−51.7°'],
  ['位置微调', 'Δx 0 · Δy +50'],
  ['底板圆角', 'R = 228 px']
];

const p4legend = `  <!-- cards -->
  <g id="p4-cards">
    ${card(56, 832, 328, 150)}
    ${card(400, 832, 328, 150)}
    ${card(744, 832, 224, 150)}

    ${txt({ x: 80, y: 858, s: '构造  /  GEOMETRY', size: 12.5, fill: C.overline, weight: 700, ls: 1.2 })}
    ${txt({ x: 424, y: 858, s: '主色板  /  PALETTE', size: 12.5, fill: C.overline, weight: 700, ls: 1.2 })}
    ${txt({ x: 768, y: 858, s: '参数  /  METRICS', size: 12.5, fill: C.overline, weight: 700, ls: 1.2 })}

    <!-- geometry -->
    ${specRows.map(([k, v], i) => {
      const y = 885 + i * 23;
      return `${txt({ x: 80, y, s: k, size: 14, fill: '#5F574B' })}\n    ${txt({ x: 360, y, s: v, size: 14, weight: 700, family: 'Consolas', anchor: 'end' })}`;
    }).join('\n    ')}

    <!-- palette -->
    ${swatches.map((sw) => `<circle cx="${sw.cx}" cy="886" r="15" fill="${sw.hex}"${sw.border ? ` stroke="${C.cardLine}" stroke-width="1.4"` : ''}/>\n    ${txt({ x: sw.cx, y: 911, s: sw.hex, size: 10, weight: 700, family: 'Consolas', fill: '#3C372F', anchor: 'middle' })}\n    ${txt({ x: sw.cx, y: 927, s: sw.name, size: 11.5, fill: C.muted, anchor: 'middle' })}`).join('\n    ')}
    ${txt({ x: 424, y: 956, s: '纸色 × 墨色为骨架，莓红 × 青绿区分两组三角。', size: 12, fill: C.muted })}

    <!-- metrics -->
    ${paramRows.map(([k, v], i) => {
      const y = 885 + i * 23;
      return `${txt({ x: 768, y, s: k, size: 13.5, fill: '#5F574B' })}\n    ${txt({ x: 944, y, s: v, size: 13, weight: 700, family: 'Consolas', anchor: 'end' })}`;
    }).join('\n    ')}
  </g>`;

const p4layers = [
  layer({ id: 'p4-bg', label: 'P4 / 底纸与网格', locked: true, body: p4bg }),
  layer({ id: 'p4-annot', label: 'P4 / 构造线与标注', body: p4annotations }),
  layer({ id: 'p4-legend', label: 'P4 / 图例与色板', body: p4legend })
].join('\n');

/* ------------------------------------------------------------------ */
/* 页面 5 — 尺寸检查页（1440×920，非平台图标产物）                      */
/* 同一母版在 256/128/64/48/32/16 px 与暖纸/墨色两种底板下并排展示，    */
/* 用于评估小尺寸识别度；tileInstance() 把 1024 母版整体缩放并平移到指定中心。 */
/* ------------------------------------------------------------------ */
const P5W = 1440;
const P5H = 920;
const sizes = [256, 128, 64, 48, 32, 16];
const columns = [
  { cx: 388, size: 256 },
  { cx: 654, size: 128 },
  { cx: 822, size: 64 },
  { cx: 954, size: 48 },
  { cx: 1066, size: 32 },
  { cx: 1148, size: 16 }
];
const cyLight = 341;
const cyNight = 689;

function tileInstance({ cx, cy, size, id, light = true }) {
  const x = cx - size / 2;
  const y = cy - size / 2;
  const sc = size / 1024;
  const idAttr = id ? ` id="${id}"` : '';
  const tileFill = light ? C.paper : C.night;
  const stroke = light ? C.ink : C.nightInk;
  const fillL = light ? C.rose : C.nightRose;
  const fillR = light ? C.teal : C.nightTeal;
  return `  <g${idAttr} transform="translate(${n(x)},${n(y)}) scale(${Number(sc.toFixed(7))})">
    <rect x="0" y="0" width="1024" height="1024" rx="${TILE_R}" ry="${TILE_R}" fill="${tileFill}"/>
${faces({ fillL, fillR, opacity: light ? undefined : C.nightFillOpacity })}
${strokes({ color: stroke })}
${nodes({ fill: stroke })}
  </g>`;
}

const p5bg = `  <rect id="p5-paper" x="0" y="0" width="${P5W}" height="${P5H}" fill="#EFEADD"/>
  <g id="p5-header">
    ${txt({ x: 72, y: 62, s: 'GEOMKY / ICON SIZE TEST', size: 12.5, fill: C.overline, family: 'Consolas', ls: 2.2 })}
    ${txt({ x: 72, y: 105, s: '缩小检查', size: 36, weight: 700 })}
    ${txt({ x: 72, y: 137, s: '同一矢量母版在常用尺寸与明暗背景下的识别度', size: 16, fill: C.muted })}
    ${txt({ x: 1368, y: 102, s: '16 → 256 px', size: 22, weight: 700, family: 'Consolas', anchor: 'end' })}
    ${txt({ x: 1368, y: 130, s: '建议应用图标不小于 32 px；16 px 仅作对照。', size: 14, fill: C.muted, anchor: 'end' })}
  </g>
  <g id="p5-panels">
    <rect x="72" y="178" width="1296" height="326" rx="28" ry="28" fill="#FCF9F2" stroke="${C.cardLine}" stroke-width="1.5"/>
    <rect x="72" y="526" width="1296" height="326" rx="28" ry="28" fill="#323238" stroke="#404048" stroke-width="1.5"/>
    ${txt({ x: 106, y: 286, s: '暖纸图标', size: 21, weight: 700 })}
    ${txt({ x: 106, y: 312, s: 'LIGHT TILE', size: 11.5, fill: C.overline, family: 'Consolas', ls: 1.8 })}
    ${txt({ x: 106, y: 346, s: '暖纸底 · 墨色线点', size: 13, fill: C.muted })}
    ${txt({ x: 106, y: 368, s: '莓红 / 青绿双填充', size: 13, fill: C.muted })}
    ${txt({ x: 106, y: 634, s: '墨色图标', size: 21, weight: 700, fill: C.nightInk })}
    ${txt({ x: 106, y: 660, s: 'NIGHT TILE', size: 11.5, fill: '#A9A295', family: 'Consolas', ls: 1.8 })}
    ${txt({ x: 106, y: 694, s: '墨色底 · 暖砂线点', size: 13, fill: '#BEB7A9' })}
    ${txt({ x: 106, y: 716, s: '半透明莓红 / 青绿双填充', size: 13, fill: '#BEB7A9' })}
  </g>`;

const labelsLight = columns.map((c) => txt({ x: c.cx, y: 482, s: `${c.size} px`, size: 13, family: 'Consolas', weight: 700, fill: '#5F574B', anchor: 'middle' })).join('\n  ');
const labelsNight = columns.map((c) => txt({ x: c.cx, y: 830, s: `${c.size} px`, size: 13, family: 'Consolas', weight: 700, fill: '#BEB7A9', anchor: 'middle' })).join('\n  ');

const p5icons = [
  ...columns.map((c, i) => tileInstance({ cx: c.cx, cy: cyLight, size: c.size, id: `p5-light-${c.size}`, light: true })),
  ...columns.map((c, i) => tileInstance({ cx: c.cx, cy: cyNight, size: c.size, id: `p5-night-${c.size}`, light: false })),
  labelsLight,
  labelsNight
].join('\n');

const p5layers = [
  layer({ id: 'p5-bg', label: 'P5 / 底纸与版式', locked: true, body: p5bg }),
  layer({ id: 'p5-icons', label: 'P5 / 尺寸序列 · 明暗', body: p5icons })
].join('\n');

/* ------------------------------------------------------------------ */
/* 独立页面清单：每个条目是一个完整 SVG 文件，互不依赖                  */
/* rootId 为根 id；body 为页面图层内容；namedview 字段只是 Inkscape 打开时 */
/* 的默认视图/当前图层元数据，不影响浏览器或 resvg 渲染结果。           */
/* ------------------------------------------------------------------ */
const outputs = [
  {
    file: 'geomky-icon-primary.svg',
    rootId: 'svg-geomky-icon-primary',
    title: 'GeoMKY 图标 · 暖纸',
    desc: '1024×1024 圆角矩形图标：暖纸底板、四节点、两条交叉线与莓红/青绿对顶三角填充。',
    width: 1024,
    height: 1024,
    cx: 512,
    cy: 512,
    zoom: 0.66,
    checkerboard: 0,
    currentLayer: 'p1-strokes',
    body: p1
  },
  {
    file: 'geomky-icon-night.svg',
    rootId: 'svg-geomky-icon-night',
    title: 'GeoMKY 图标 · 墨色',
    desc: '1024×1024 圆角矩形图标：墨色底板、暖砂线点与半透明莓红/青绿对顶三角填充。',
    width: 1024,
    height: 1024,
    cx: 512,
    cy: 512,
    zoom: 0.66,
    checkerboard: 0,
    currentLayer: 'p2-strokes',
    body: p2
  },
  {
    file: 'geomky-icon-mark.svg',
    rootId: 'svg-geomky-icon-mark',
    title: 'GeoMKY 图标 · 透明手稿灰',
    desc: '透明底的单色图标主体，保留手稿中的深灰节点与浅灰填充，可用于与 GeoMKY 字标组合。',
    width: 1024,
    height: 1024,
    cx: 512,
    cy: 512,
    zoom: 0.66,
    checkerboard: 1,
    currentLayer: 'p3-strokes',
    body: p3
  },
  {
    file: 'geomky-layout-construction.svg',
    rootId: 'svg-geomky-layout-construction',
    title: 'GeoMKY 图标 · 构造与规范',
    desc: '1024×1024 构造规范版式：主体尺寸、节点、交点、三角面积比、色板与关键参数。',
    width: 1024,
    height: 1024,
    cx: 512,
    cy: 512,
    zoom: 0.66,
    checkerboard: 0,
    currentLayer: 'p4-annot',
    body: p4layers
  },
  {
    file: 'geomky-layout-size-test.svg',
    rootId: 'svg-geomky-layout-size-test',
    title: 'GeoMKY 图标 · 缩小检查',
    desc: '1440×920 缩小检查版式：同一图标母版在 256 至 16 px、暖纸与墨色底板下的显示效果。',
    width: P5W,
    height: P5H,
    cx: 720,
    cy: 460,
    zoom: 0.62,
    checkerboard: 0,
    currentLayer: 'p5-icons',
    body: p5layers
  }
];

// 把页面内容包成完整、带 Inkscape 命名空间和元数据的独立 SVG 文档。
// 输出顺序稳定（无时间戳/随机数），重复运行得到逐字节相同的 SVG。
function standaloneSvg(page) {
  const {
    file,
    rootId,
    title,
    desc,
    width,
    height,
    cx,
    cy,
    zoom,
    checkerboard,
    currentLayer,
    body
  } = page;
  return `<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<!-- ${esc(title)} · 由 build-icon.mjs 生成，可直接在 Inkscape 1.4+ 中编辑 -->
<svg
   xmlns="http://www.w3.org/2000/svg"
   xmlns:svg="http://www.w3.org/2000/svg"
   xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"
   xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd"
   width="${width}"
   height="${height}"
   viewBox="0 0 ${width} ${height}"
   version="1.1"
   id="${rootId}"
   inkscape:version="1.4.4 (dcaf3e7, 2026-05-05)"
   sodipodi:docname="${file}">
  <title id="${rootId}-title">${esc(title)}</title>
  <desc id="${rootId}-desc">${esc(desc)}</desc>
  <sodipodi:namedview
     id="${rootId}-namedview"
     pagecolor="#ffffff"
     bordercolor="#666666"
     borderopacity="1.0"
     inkscape:showpageshadow="2"
     inkscape:pageopacity="0.0"
     inkscape:pagecheckerboard="${checkerboard}"
     inkscape:deskcolor="#c9c3b7"
     inkscape:document-units="px"
     showgrid="false"
     inkscape:zoom="${zoom}"
     inkscape:cx="${cx}"
     inkscape:cy="${cy}"
     inkscape:window-maximized="1"
     inkscape:current-layer="${currentLayer}"/>
${defs}
${body}
</svg>
`;
}

// 覆盖写出本目录下的 5 个 SVG；随后应由 build-platform-icons.mjs 重新生成各平台产物。
for (const page of outputs) {
  fs.writeFileSync(path.join(OUT, page.file), standaloneSvg(page), 'utf8');
}

console.log(`Wrote ${outputs.length} standalone SVG files to`, OUT);
