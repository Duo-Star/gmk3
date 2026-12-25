import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

// Outputs are written next to this script, so the folder can be moved as a whole.
const OUT = path.dirname(fileURLToPath(import.meta.url));
fs.mkdirSync(OUT, { recursive: true });

const A = { x: 130.37, y: 601.21 };
const B = { x: 381.81, y: 334.08 };
const CP = { x: 712.20, y: 752.93 };
const D = { x: 893.63, y: 323.07 };
const X = { x: 489.34, y: 470.40 };
const R = 44;
const SW = 32;
const TILE_R = 228;

const C = {
  paper: '#F6F1E6',
  ink: '#222226',
  rose: '#EDBECB',
  teal: '#A9CEC9',
  night: '#1D1D20',
  nightInk: '#F5F0E4',
  nightRose: '#E9A9BC',
  nightTeal: '#83BEB8',
  monoFill: '#E8E8E8',
  monoStroke: '#464648',
  monoNode: '#1C1C1E',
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

const n = (v) => Number(v.toFixed(2));
const p = (pt) => `${n(pt.x)},${n(pt.y)}`;
const esc = (s) => String(s).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');

function faces({ fillL, fillR, idp = '' }) {
  const id = (s) => (idp ? ` id="${idp}-${s}"` : '');
  return `    <path${id('face-left')} inkscape:label="左三角 ABX" d="M ${p(A)} L ${p(B)} L ${p(X)} Z" fill="${fillL}"/>
    <path${id('face-right')} inkscape:label="右三角 XCD" d="M ${p(X)} L ${p(CP)} L ${p(D)} Z" fill="${fillR}"/>`;
}

function strokes({ color, sw = SW, idp = '' }) {
  const id = (s) => (idp ? ` id="${idp}-${s}"` : '');
  const s = `fill="none" stroke="${color}" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round"`;
  return `    <path${id('edge-ab')} inkscape:label="AB · 左三角外缘" d="M ${p(A)} L ${p(B)}" ${s}/>
    <path${id('edge-cd')} inkscape:label="CD · 右三角外缘" d="M ${p(CP)} L ${p(D)}" ${s}/>
    <path${id('line-ad')} inkscape:label="AD · 主交线" d="M ${p(A)} L ${p(D)}" ${s}/>
    <path${id('line-bc')} inkscape:label="BC · 对偶交线" d="M ${p(B)} L ${p(CP)}" ${s}/>`;
}

function nodes({ fill, r = R, idp = '' }) {
  const id = (s) => (idp ? ` id="${idp}-${s}"` : '');
  return [
    ['A', '节点 A · 左', A],
    ['B', '节点 B · 上左', B],
    ['C', '节点 C · 下右', CP],
    ['D', '节点 D · 上右', D]
  ].map(([k, label, pt]) => `    <circle${id('node-' + k.toLowerCase())} inkscape:label="${label}" cx="${pt.x}" cy="${pt.y}" r="${r}" fill="${fill}"/>`).join('\n');
}

function layer({ id, label, transform, locked = false, body, extra = '' }) {
  const tr = transform ? ` transform="${transform}"` : '';
  const lock = locked ? ' sodipodi:insensitive="true"' : '';
  return `<g inkscape:groupmode="layer" id="${id}" inkscape:label="${esc(label)}"${tr}${lock}${extra ? ' ' + extra : ''}>\n${body}\n</g>`;
}

const mark = (opts) => `${faces(opts)}\n${strokes(opts)}\n${nodes(opts)}`;

/* ------------------------------------------------------------------ */
/* Shared definitions                                                  */
/* ------------------------------------------------------------------ */
const defs = `  <defs id="defs-brand">
    <pattern id="bp-grid" width="32" height="32" patternUnits="userSpaceOnUse">
      <path d="M 32,0 H 0 V 32" fill="none" stroke="${C.gridMinor}" stroke-width="1"/>
    </pattern>
  </defs>`;

/* ------------------------------------------------------------------ */
/* Page 1 — primary rectangular (rounded-square) icon                 */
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
/* Page 2 — night tile alternative                                     */
/* ------------------------------------------------------------------ */
const p2 = [
  layer({
    id: 'p2-tile',
    label: 'P2 / 底板 · 墨色圆角',
    transform: 'translate(1120,0)',
    locked: true,
    body: `  <rect id="p2-tile-bg" inkscape:label="墨色圆角底板 · R228" x="0" y="0" width="1024" height="1024" rx="${TILE_R}" ry="${TILE_R}" fill="${C.night}"/>`
  }),
  layer({
    id: 'p2-faces',
    label: 'P2 / 填充 · 双三角',
    transform: 'translate(1120,0)',
    body: faces({ fillL: C.nightRose, fillR: C.nightTeal, idp: 'p2' })
  }),
  layer({
    id: 'p2-strokes',
    label: 'P2 / 线条 · 交叉边',
    transform: 'translate(1120,0)',
    body: strokes({ color: C.nightInk, idp: 'p2' })
  }),
  layer({
    id: 'p2-nodes',
    label: 'P2 / 节点 · 四顶点',
    transform: 'translate(1120,0)',
    body: nodes({ fill: C.nightInk, idp: 'p2' })
  })
].join('\n');

/* ------------------------------------------------------------------ */
/* Page 3 — transparent monochrome master (faithful to the sketch)    */
/* ------------------------------------------------------------------ */
const p3 = [
  layer({
    id: 'p3-faces',
    label: 'P3 / 填充 · 手稿灰',
    transform: 'translate(2240,0)',
    body: faces({ fillL: C.monoFill, fillR: C.monoFill, idp: 'p3' })
  }),
  layer({
    id: 'p3-strokes',
    label: 'P3 / 线条 · 手稿灰',
    transform: 'translate(2240,0)',
    body: strokes({ color: C.monoStroke, idp: 'p3' })
  }),
  layer({
    id: 'p3-nodes',
    label: 'P3 / 节点 · 四顶点',
    transform: 'translate(2240,0)',
    body: nodes({ fill: C.monoNode, idp: 'p3' })
  })
].join('\n');

/* ------------------------------------------------------------------ */
/* Page 4 — construction sheet                                         */
/* ------------------------------------------------------------------ */
const px = { ...A, x: A.x };
const bbox = { x: 86.37, y: 279.07, w: 851.26, h: 517.86 };

const txt = ({ x, y, s, size = 15, fill = C.ink, family = 'Microsoft YaHei', weight = 400, anchor = 'start', ls = 0, halo = false, extra = '' }) =>
  `<text x="${x}" y="${y}" font-family="${family}" font-size="${size}" font-weight="${weight}" fill="${fill}" text-anchor="${anchor}"${ls ? ` letter-spacing="${ls}"` : ''}${halo ? ` paint-order="stroke" stroke="${C.sheet}" stroke-width="6" stroke-linejoin="round"` : ''}${extra ? ' ' + extra : ''}>${esc(s)}</text>`;

const card = (x, y, w, h) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="20" ry="20" fill="${C.card}" stroke="${C.cardLine}" stroke-width="1.5"/>`;

const p4bg = `  <rect id="p4-paper" x="0" y="0" width="1024" height="1024" fill="${C.sheet}"/>
  <rect id="p4-grid" x="0" y="0" width="1024" height="1024" fill="url(#bp-grid)"/>
  <path id="p4-grid-major" d="M 256,0 V 1024 M 512,0 V 1024 M 768,0 V 1024 M 0,256 H 1024 M 0,512 H 1024 M 0,768 H 1024" fill="none" stroke="${C.gridMajor}" stroke-width="1.2"/>`;

const p4annotations = `  <!-- layout guides & dimensions -->
  <g id="p4-guides" fill="none">
    <rect id="p4-bbox" x="${bbox.x}" y="${bbox.y}" width="${bbox.w}" height="${bbox.h}" stroke="${C.bbox}" stroke-width="1.3" stroke-dasharray="6 6"/>
    <path id="p4-center-lines" d="M 512,160 V 802 M 48,512 H 976" stroke="${C.guide}" stroke-width="1.2" stroke-dasharray="2 7"/>
    <circle id="p4-canvas-center" cx="512" cy="512" r="5" fill="${C.sheet}" stroke="${C.dim}" stroke-width="1.4"/>
    <path id="p4-dim-w" d="M 86.37,226 H 937.63 M 86.37,217 V 235 M 937.63,217 V 235 M 86.37,240 V 274 M 937.63,240 V 274" stroke="${C.dim}" stroke-width="1.4"/>
    <path id="p4-dim-h" d="M 966,279.07 V 796.93 M 956,279.07 H 976 M 956,796.93 H 976 M 944,279.07 H 980 M 944,796.93 H 980" stroke="${C.dim}" stroke-width="1.4"/>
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
    ${txt({ x: 512, y: 213, s: '851.3 px', size: 15, weight: 700, family: 'Consolas', anchor: 'middle', halo: true })}
    <text x="986" y="538" transform="rotate(-90 986 538)" font-family="Consolas" font-size="15" font-weight="700" fill="${C.ink}" text-anchor="middle" paint-order="stroke" stroke="${C.sheet}" stroke-width="6" stroke-linejoin="round">517.9 px</text>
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
    ${txt({ x: 74, y: 609, s: 'A', size: 22, weight: 700, family: 'Consolas', anchor: 'end', halo: true })}
    ${txt({ x: 370, y: 281, s: 'B', size: 22, weight: 700, family: 'Consolas', anchor: 'end', halo: true })}
    ${txt({ x: 770, y: 761, s: 'C', size: 22, weight: 700, family: 'Consolas', anchor: 'start', halo: true })}
    ${txt({ x: 946, y: 333, s: 'D', size: 22, weight: 700, family: 'Consolas', anchor: 'start', halo: true })}
    ${txt({ x: 463, y: 452, s: 'X 交点', size: 14.5, weight: 700, anchor: 'end', halo: true })}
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
  ['位置微调', 'Δx 0 · Δy +26'],
  ['底板圆角', 'R = 228 px']
];

const p4legend = `  <!-- cards -->
  <g id="p4-cards">
    ${card(56, 814, 328, 156)}
    ${card(400, 814, 328, 156)}
    ${card(744, 814, 224, 156)}

    ${txt({ x: 80, y: 842, s: '构造  /  GEOMETRY', size: 12.5, fill: C.overline, weight: 700, ls: 1.2 })}
    ${txt({ x: 424, y: 842, s: '主色板  /  PALETTE', size: 12.5, fill: C.overline, weight: 700, ls: 1.2 })}
    ${txt({ x: 768, y: 842, s: '参数  /  METRICS', size: 12.5, fill: C.overline, weight: 700, ls: 1.2 })}

    <!-- geometry -->
    ${specRows.map(([k, v], i) => {
      const y = 870 + i * 24;
      return `${txt({ x: 80, y, s: k, size: 14, fill: '#5F574B' })}\n    ${txt({ x: 360, y, s: v, size: 14, weight: 700, family: 'Consolas', anchor: 'end' })}`;
    }).join('\n    ')}

    <!-- palette -->
    ${swatches.map((sw) => `<circle cx="${sw.cx}" cy="871" r="15" fill="${sw.hex}"${sw.border ? ` stroke="${C.cardLine}" stroke-width="1.4"` : ''}/>\n    ${txt({ x: sw.cx, y: 899, s: sw.hex, size: 10, weight: 700, family: 'Consolas', fill: '#3C372F', anchor: 'middle' })}\n    ${txt({ x: sw.cx, y: 915, s: sw.name, size: 11.5, fill: C.muted, anchor: 'middle' })}`).join('\n    ')}
    ${txt({ x: 424, y: 943, s: '纸色 × 墨色为骨架，莓红 × 青绿区分两组三角。', size: 12, fill: C.muted })}

    <!-- metrics -->
    ${paramRows.map(([k, v], i) => {
      const y = 870 + i * 24;
      return `${txt({ x: 768, y, s: k, size: 13.5, fill: '#5F574B' })}\n    ${txt({ x: 944, y, s: v, size: 13, weight: 700, family: 'Consolas', anchor: 'end' })}`;
    }).join('\n    ')}
  </g>`;

const p4layers = [
  layer({ id: 'p4-bg', label: 'P4 / 底纸与网格', transform: 'translate(3360,0)', locked: true, body: p4bg }),
  layer({ id: 'p4-annot', label: 'P4 / 构造线与标注', transform: 'translate(3360,0)', body: p4annotations }),
  layer({ id: 'p4-legend', label: 'P4 / 图例与色板', transform: 'translate(3360,0)', body: p4legend })
].join('\n');

/* ------------------------------------------------------------------ */
/* Page 5 — size tests on light and night tiles                        */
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
${faces({ fillL, fillR })}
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
    ${txt({ x: 106, y: 634, s: '墨色图标', size: 21, weight: 700, fill: '#F5F0E4' })}
    ${txt({ x: 106, y: 660, s: 'NIGHT TILE', size: 11.5, fill: '#A9A295', family: 'Consolas', ls: 1.8 })}
    ${txt({ x: 106, y: 694, s: '墨色底 · 纸白线点', size: 13, fill: '#BEB7A9' })}
    ${txt({ x: 106, y: 716, s: '高亮莓红 / 青绿双填充', size: 13, fill: '#BEB7A9' })}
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
  layer({ id: 'p5-bg', label: 'P5 / 底纸与版式', transform: 'translate(4480,0)', locked: true, body: p5bg }),
  layer({ id: 'p5-icons', label: 'P5 / 尺寸序列 · 明暗', transform: 'translate(4480,0)', body: p5icons })
].join('\n');

/* ------------------------------------------------------------------ */
/* Master workbook assembly                                            */
/* ------------------------------------------------------------------ */
const pages = [
  { x: 0, y: 0, w: 1024, h: 1024, id: 'page-p1', label: '01 · 矩形图标 / 暖纸' },
  { x: 1120, y: 0, w: 1024, h: 1024, id: 'page-p2', label: '02 · 矩形图标 / 墨色' },
  { x: 2240, y: 0, w: 1024, h: 1024, id: 'page-p3', label: '03 · 透明母版 / 手稿灰' },
  { x: 3360, y: 0, w: 1024, h: 1024, id: 'page-p4', label: '04 · 构造与规范' },
  { x: 4480, y: 0, w: 1440, h: 920, id: 'page-p5', label: '05 · 缩小检查' }
];

const pageXml = pages.map((pg) => `    <inkscape:page x="${pg.x}" y="${pg.y}" width="${pg.w}" height="${pg.h}" id="${pg.id}" margin="0" bleed="0" inkscape:label="${esc(pg.label)}"/>`).join('\n');

const guides = `    <sodipodi:guide position="512,0" orientation="1,0" id="guide-cx" inkscape:label="画布中心 x=512" inkscape:locked="true"/>
    <sodipodi:guide position="86.37,0" orientation="1,0" id="guide-xmin" inkscape:label="主体左边界 x=86.37" inkscape:locked="true"/>
    <sodipodi:guide position="937.63,0" orientation="1,0" id="guide-xmax" inkscape:label="主体右边界 x=937.63" inkscape:locked="true"/>
    <sodipodi:guide position="0,512" orientation="0,1" id="guide-cy" inkscape:label="画布中心 y=512" inkscape:locked="true"/>
    <sodipodi:guide position="0,744.93" orientation="0,1" id="guide-ymin" inkscape:label="主体上边界 y=279.07" inkscape:locked="true"/>
    <sodipodi:guide position="0,227.07" orientation="0,1" id="guide-ymax" inkscape:label="主体下边界 y=796.93" inkscape:locked="true"/>`;

function workbookXml() {
  return `<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<!-- GeoMKY 图标工作母版 · 由 1024×1024 矢量网格构建，可直接在 Inkscape 1.4+ 中继续编辑 -->
<svg
   xmlns="http://www.w3.org/2000/svg"
   xmlns:svg="http://www.w3.org/2000/svg"
   xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"
   xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd"
   width="1024"
   height="1024"
   viewBox="0 0 1024 1024"
   version="1.1"
   id="svg-geomky-workbench"
   inkscape:version="1.4.4 (dcaf3e7, 2026-05-05)"
   sodipodi:docname="geomky-icon-workbench.svg">
  <title id="title-geomky">GeoMKY 图标工作母版</title>
  <desc id="desc-geomky">四节点、两条交叉线与两个对顶三角填充构成的 GeoMKY 图标。包含暖纸主图标、墨色图标、透明手稿灰母版、构造规范与缩小检查五个页面。</desc>
  <sodipodi:namedview
     id="namedview-geomky"
     pagecolor="#ffffff"
     bordercolor="#666666"
     borderopacity="1.0"
     inkscape:showpageshadow="2"
     inkscape:pageopacity="0.0"
     inkscape:pagecheckerboard="0"
     inkscape:deskcolor="#c9c3b7"
     inkscape:document-units="px"
     showgrid="false"
     showguides="true"
     inkscape:zoom="0.66"
     inkscape:cx="512"
     inkscape:cy="512"
     inkscape:window-maximized="1"
     inkscape:current-layer="p1-strokes">
${pageXml}
${guides}
  </sodipodi:namedview>
${defs}
${p1}
${p2}
${p3}
${p4layers}
${p5layers}
</svg>
`;
}

fs.writeFileSync(path.join(OUT, 'geomky-icon-workbench.svg'), workbookXml(), 'utf8');

/* ------------------------------------------------------------------ */
/* Standalone primary icon                                             */
/* ------------------------------------------------------------------ */
function standalonePrimaryXml() {
  return `<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<svg
   xmlns="http://www.w3.org/2000/svg"
   xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"
   xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd"
   width="1024"
   height="1024"
   viewBox="0 0 1024 1024"
   version="1.1"
   id="svg-geomky-icon-primary"
   inkscape:version="1.4.4 (dcaf3e7, 2026-05-05)"
   sodipodi:docname="geomky-icon-primary.svg">
  <title id="title-geomky-primary">GeoMKY 图标 · 暖纸</title>
  <desc id="desc-geomky-primary">1024×1024 圆角矩形图标：暖纸底板、四节点、两条交叉线与莓红/青绿对顶三角填充。</desc>
  <sodipodi:namedview
     id="namedview-geomky-primary"
     pagecolor="#ffffff"
     bordercolor="#666666"
     borderopacity="1.0"
     inkscape:pageopacity="0.0"
     inkscape:pagecheckerboard="0"
     inkscape:deskcolor="#c9c3b7"
     inkscape:document-units="px"
     showgrid="false"
     inkscape:zoom="0.66"
     inkscape:cx="512"
     inkscape:cy="512"
     inkscape:current-layer="p1-strokes"/>
${defs}
${p1}
</svg>
`;
}
fs.writeFileSync(path.join(OUT, 'geomky-icon-primary.svg'), standalonePrimaryXml(), 'utf8');

/* ------------------------------------------------------------------ */
/* Standalone transparent mark (sketch grey)                           */
/* ------------------------------------------------------------------ */
function standaloneMarkXml() {
  return `<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<svg
   xmlns="http://www.w3.org/2000/svg"
   xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"
   xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd"
   width="1024"
   height="1024"
   viewBox="0 0 1024 1024"
   version="1.1"
   id="svg-geomky-mark"
   inkscape:version="1.4.4 (dcaf3e7, 2026-05-05)"
   sodipodi:docname="geomky-icon-mark.svg">
  <title id="title-geomky-mark">GeoMKY 图标 · 透明手稿灰</title>
  <desc id="desc-geomky-mark">透明底的单色图标主体，保留手稿中的深灰节点与浅灰填充，可用于与 GeoMKY 字标组合。</desc>
  <sodipodi:namedview
     id="namedview-geomky-mark"
     pagecolor="#ffffff"
     bordercolor="#666666"
     borderopacity="1.0"
     inkscape:pageopacity="0.0"
     inkscape:pagecheckerboard="1"
     inkscape:deskcolor="#c9c3b7"
     inkscape:document-units="px"
     showgrid="false"
     inkscape:zoom="0.66"
     inkscape:cx="512"
     inkscape:cy="512"
     inkscape:current-layer="p3-strokes"/>
  <g inkscape:groupmode="layer" id="mark-faces" inkscape:label="填充 · 手稿灰">
    <path inkscape:label="左三角 ABX" d="M ${p(A)} L ${p(B)} L ${p(X)} Z" fill="${C.monoFill}"/>
    <path inkscape:label="右三角 XCD" d="M ${p(X)} L ${p(CP)} L ${p(D)} Z" fill="${C.monoFill}"/>
  </g>
  <g inkscape:groupmode="layer" id="mark-strokes" inkscape:label="线条 · 手稿灰">
${strokes({ color: C.monoStroke })}
  </g>
  <g inkscape:groupmode="layer" id="mark-nodes" inkscape:label="节点 · 四顶点">
${nodes({ fill: C.monoNode })}
  </g>
</svg>
`;
}
fs.writeFileSync(path.join(OUT, 'geomky-icon-mark.svg'), standaloneMarkXml(), 'utf8');

console.log('Wrote icon files to', OUT);

/* ------------------------------------------------------------------ */
/* Layout exports — rasterised with Inkscape into the same folder      */
/* ------------------------------------------------------------------ */
const LAYOUT_EXPORTS = [
  { page: 4, file: 'geomky-layout-construction.png' },
  { page: 5, file: 'geomky-layout-size-test.png' }
];

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function waitForFile(file, timeoutMs = 30000) {
  const started = Date.now();
  let lastSize = -1;
  while (Date.now() - started < timeoutMs) {
    if (fs.existsSync(file)) {
      const size = fs.statSync(file).size;
      if (size > 0 && size === lastSize) return;
      lastSize = size;
    }
    await sleep(250);
  }
  throw new Error(`Timed out waiting for Inkscape export: ${file}`);
}

function probeInkscape(cmd) {
  try {
    const result = spawnSync(cmd, ['--version'], {
      encoding: 'utf8',
      windowsHide: true,
      timeout: 15000
    });
    return result.status === 0;
  } catch {
    return false;
  }
}

function findStandardInkscape() {
  const candidates = [];
  if (process.env.INKSCAPE_BIN) candidates.push(process.env.INKSCAPE_BIN);
  if (process.env.INKSCAPE) candidates.push(process.env.INKSCAPE);

  if (process.platform === 'win32') {
    if (process.env.ProgramFiles) {
      candidates.push(path.join(process.env.ProgramFiles, 'Inkscape', 'bin', 'inkscape.com'));
    }
    if (process.env['ProgramFiles(x86)']) {
      candidates.push(path.join(process.env['ProgramFiles(x86)'], 'Inkscape', 'bin', 'inkscape.com'));
    }
    if (process.env.LOCALAPPDATA) {
      candidates.push(path.join(process.env.LOCALAPPDATA, 'Programs', 'Inkscape', 'bin', 'inkscape.com'));
    }
    candidates.push('inkscape.com', 'inkscape.exe');
  } else {
    candidates.push('inkscape');
  }

  return candidates.find((cmd) => {
    if ((cmd.includes('/') || cmd.includes('\\')) && !fs.existsSync(cmd)) return false;
    return probeInkscape(cmd);
  });
}

function exportWithStandardInkscape(cmd, page, destination, source) {
  fs.rmSync(destination, { force: true });
  const result = spawnSync(
    cmd,
    [
      `--export-page=${page}`,
      '--export-type=png',
      `--export-filename=${destination}`,
      source
    ],
    { encoding: 'utf8', windowsHide: true, timeout: 60000 }
  );
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(`Inkscape exited with status ${result.status}: ${(result.stderr || '').trim()}`);
  }
}

// The Microsoft Store / MSIX build cannot be spawned directly from Node on
// Windows. Invoke it through its package identity instead, then wait for the
// PNG to appear on disk.
function exportWithPackagedInkscape(page, destination, source) {
  fs.rmSync(destination, { force: true });
  const inkscapeArgs = [
    `--export-page=${page}`,
    '--export-type=png',
    `--export-filename=${destination}`,
    source
  ]
    .map((value) => `"${value.replaceAll('"', '\\"')}"`)
    .join(' ');
  const psQuote = (value) => `'${String(value).replaceAll("'", "''")}'`;
  const script = `
$ErrorActionPreference = 'Stop'
$pkg = Get-AppxPackage | Where-Object { $_.Name -match 'Inkscape' } | Select-Object -First 1
if (-not $pkg) { throw 'Inkscape AppX package not found. Install Inkscape or set INKSCAPE_BIN.' }
$manifest = [xml](Get-Content -LiteralPath (Join-Path $pkg.InstallLocation 'AppxManifest.xml') -Raw)
$app = @($manifest.Package.Applications.Application)[0]
$exe = Join-Path $pkg.InstallLocation $app.Executable
Invoke-CommandInDesktopPackage -PackageFamilyName $pkg.PackageFamilyName -AppId $app.Id -Command $exe -Args ${psQuote(inkscapeArgs)}
`;
  const encoded = Buffer.from(script, 'utf16le').toString('base64');
  const result = spawnSync(
    'powershell.exe',
    ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', encoded],
    { encoding: 'utf8', windowsHide: true, timeout: 30000 }
  );
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(`Packaged Inkscape export failed: ${(result.stderr || result.stdout || '').trim()}`);
  }
}

async function exportLayouts() {
  const source = path.join(OUT, 'geomky-icon-workbench.svg');
  const standard = findStandardInkscape();

  for (const { page, file } of LAYOUT_EXPORTS) {
    const destination = path.join(OUT, file);
    if (standard) {
      exportWithStandardInkscape(standard, page, destination, source);
    } else if (process.platform === 'win32') {
      exportWithPackagedInkscape(page, destination, source);
    } else {
      throw new Error('Inkscape not found. Install Inkscape or set INKSCAPE_BIN to export layout PNGs.');
    }
    await waitForFile(destination);
    console.log(`Exported page ${page} ->`, destination);
  }
}

try {
  await exportLayouts();
} catch (error) {
  console.error('Layout PNG export failed:', error.message);
  process.exitCode = 1;
}
