import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Resvg } from '@resvg/resvg-js';

/*
 * 平台品牌图标生成器（唯一入口）。
 *
 * 输入（本目录，来自 build-icon.mjs 或 Inkscape 编辑后的母版）：
 *   - geomky-icon-primary.svg   主图标母版：1024×1024，含暖纸圆角底板层 p1-tile
 *   - geomky-icon-mark.svg      透明底单色标记母版（用于 Android 单色图标）
 *   - ../fonts/Jost-Variable.ttf 社交分享图文字字体（非图标本身）
 *
 * 输出（全部相对仓库根目录注册到下面的 outputs Map；脚本结尾统一写出或校验）：
 *   - assets/icons/            桌面 PNG / Windows ICO / Windows .res
 *   - assets/web/              Web 应用 favicon / PWA（Trunk 复制到 dist/assets/web）
 *   - android/.../res/         Android 传统 / 圆形 / 自适应前景 / 单色图标
 *   - site/                    官网 favicon 与品牌资源（含 1200×630 og-image.png）
 *   - assets/branding/         品牌母版旁的同源 og-image.png（与 site 副本逐字节相同）
 *
 * 用法：
 *   node assets/branding/build-platform-icons.mjs          重新生成全部产物并写入
 *   node assets/branding/build-platform-icons.mjs --check  只比较文件字节，不写盘；过期则退出码 1
 *
 * 注意：
 *   - 本脚本只在开发/CI 图标校验时运行，Rust 构建与运行不依赖 Node；
 *   - 生成产物必须随母版一起提交，不要手工编辑 PNG/ICO/RES/SVG 副本；
 *   - 修改母版几何结构时，需同步本脚本中的结构假设与 MARK_CENTER / MARK_RADIUS。
 */
const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '..', '..');

// 结构假设：母版是带 Inkscape 元数据的完整 SVG 文档，而不是裸 <svg> 片段。
// PRIMARY_INNER 取最后一个 <defs> 到 </svg> 之间的内容（含 defs、图层与图形），
// 这样既保留渐变/裁剪等定义，又可复用于不同尺寸与背景的重新排版。
const PRIMARY_SVG_PATH = path.join(HERE, 'geomky-icon-primary.svg');
const MARK_SVG_PATH = path.join(HERE, 'geomky-icon-mark.svg');
const PRIMARY_SVG = fs.readFileSync(PRIMARY_SVG_PATH, 'utf8');
const MARK_SVG = fs.readFileSync(MARK_SVG_PATH, 'utf8');

const PAPER = '#F6F1E6';
const SHEET = '#F7F3E9';
const INK = '#3A372E';
const MUTED = '#746A5C';

const SVG_START = PRIMARY_SVG.lastIndexOf('<defs');
const SVG_END = PRIMARY_SVG.lastIndexOf('</svg>');
if (SVG_START < 0 || SVG_END < 0) {
  throw new Error('unexpected primary SVG structure');
}
// 含底板与图形的完整内容，用于常规图标、圆形裁切和静态 SVG 复制。
const PRIMARY_INNER = PRIMARY_SVG.slice(SVG_START, SVG_END);
// 去掉 p1-tile 底板层后的透明底图形主体：供 maskable / Android adaptive 前景
// 在外部重新加背景与安全区缩放。正则只删除以 id="p1-tile" 开头的图层组。
const PRIMARY_NO_TILE = PRIMARY_INNER.replace(
  /<g[^>]*id="p1-tile"[\s\S]*?<\/g>\s*/,
  ''
);
if (PRIMARY_NO_TILE === PRIMARY_INNER) {
  throw new Error('failed to locate the p1-tile layer in primary SVG');
}

// Android 13+ 单色图标使用 mark 母版的图形，并把所有 fill/stroke 强制为纯黑，
// 由系统按主题着色（alpha 形状由 resvg 保留）。
const MARK_START = MARK_SVG.lastIndexOf('<defs');
const MARK_END = MARK_SVG.lastIndexOf('</svg>');
const MARK_INNER = MARK_SVG
  .slice(MARK_START, MARK_END)
  .replace(/(fill|stroke)="#[0-9A-Fa-f]{3,8}"/g, '$1="#000000"');

// 标记在 1024 母版坐标系中的包围圆参数（由 geomky-layout-construction.svg 量出）。
// 所有“只要标记、不要底板”的输出都用它做居中与安全区缩放。
const MARK_CENTER = { x: 512, y: 562 };
// 最远可见点：节点 D 圆心 (893.63, 347.07) + 节点半径 44。
const MARK_RADIUS = Math.hypot(893.63 - MARK_CENTER.x, 347.07 - MARK_CENTER.y) + 44;

// 所有产物先注册到内存 Map（路径相对于仓库根 → 文件字节），最后统一写出/校验。
// 这样可以保证 --check 只读、重复输出立即报错，也便于统计产物数量。
const outputs = new Map();
// primary SVG 按「尺寸 + 背景」缓存光栅化结果，避免多个平台重复渲染同一张图。
const primaryCache = new Map();

// 从 PNG 头读取实际宽高，防止 resvg 输出尺寸与预期不符却静默通过。
function pngDimensions(png) {
  if (png.length < 24 || png.toString('ascii', 1, 4) !== 'PNG') {
    throw new Error('renderer did not return a PNG');
  }
  return { width: png.readUInt32BE(16), height: png.readUInt32BE(20) };
}

// 把 SVG 按目标宽度光栅化为 RGBA PNG。
// - fitTo.mode='width'：保持 SVG viewBox 比例，仅指定输出像素宽度；
// - background：整张画布底色的可选填充（如 apple-touch-icon 不透明暖纸底）；
// - fontFiles：仅社交分享图需要，显式加载仓库内 Jost 字体并关闭系统字体，
//   保证不同机器生成的文字渲染结果一致。
function renderSvg(svg, width, { background, fontFiles = [] } = {}) {
  const opts = {
    fitTo: { mode: 'width', value: width },
    ...(background ? { background } : {}),
    ...(fontFiles.length
      ? {
          font: {
            fontFiles,
            loadSystemFonts: false,
            defaultFontFamily: 'Jost'
          }
        }
      : {})
  };
  const image = new Resvg(svg, opts).render();
  const png = Buffer.from(image.asPng());
  const { width: w, height: h } = pngDimensions(png);
  if (w !== width) {
    throw new Error(`expected width ${width}, got ${w}`);
  }
  return png;
}

// 以主母版原始比例渲染指定像素尺寸；同一（尺寸, 背景）只渲染一次。
function primaryPng(size, background) {
  const key = `${size}|${background ?? ''}`;
  if (!primaryCache.has(key)) {
    primaryCache.set(key, renderSvg(PRIMARY_SVG, size, { background }));
  }
  return primaryCache.get(key);
}

// 生成“只有图形主体、没有圆角底板”的独立 SVG：
// 以 center 为图形中心、按 scale 缩放后放到 viewSize 正方形画布中央，
// 可选铺背景色、可选把颜色统一替换为 color。
// 用于 Web maskable、Android adaptive 前景与单色图标（母版坐标系 1024）。
function markOnlySvg({ outputPx, viewSize, center, scale, background, inner = PRIMARY_NO_TILE, color }) {
  const content = color
    ? inner.replace(/(fill|stroke)="#[0-9A-Fa-f]{3,8}"/g, `$1="${color}"`)
    : inner;
  const bg = background
    ? `<rect x="0" y="0" width="${viewSize}" height="${viewSize}" fill="${background}"/>`
    : '';
  const half = viewSize / 2;
  return `<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd" width="${outputPx}" height="${outputPx}" viewBox="0 0 ${viewSize} ${viewSize}">
${bg}
<g transform="translate(${half} ${half}) scale(${scale}) translate(${-center.x} ${-center.y})">
${content}
</g>
</svg>`;
}

// Android 圆形传统图标：直接用 r=512 圆裁剪完整主图标（含圆角底板）。
function roundIconSvg(size) {
  return `<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd" width="${size}" height="${size}" viewBox="0 0 1024 1024">
<defs><clipPath id="round-clip"><circle cx="512" cy="512" r="512"/></clipPath></defs>
<g clip-path="url(#round-clip)">
${PRIMARY_INNER}
</g>
</svg>`;
}

// 手写 ICO 封装：ICONDIR(6) + N×ICONDIRENTRY(16) + PNG 数据。
// 每个 entry 指向一段完整 PNG；256 尺寸在目录项中用 0 表示（ICO 规范）。
// 不依赖外部图像库，输出字节完全确定。
function encodeIco(images) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(images.length, 4);

  let offset = 6 + 16 * images.length;
  const entries = [];
  for (const { size, png } of images) {
    const entry = Buffer.alloc(16);
    entry[0] = size >= 256 ? 0 : size;
    entry[1] = size >= 256 ? 0 : size;
    entry[2] = 0;
    entry[3] = 0;
    entry.writeUInt16LE(1, 4);
    entry.writeUInt16LE(32, 6);
    entry.writeUInt32LE(png.length, 8);
    entry.writeUInt32LE(offset, 12);
    offset += png.length;
    entries.push(entry);
  }
  return Buffer.concat([header, ...entries, ...images.map((img) => img.png)]);
}

function icoFromSizes(sizes) {
  return encodeIco(sizes.map((size) => ({ size, png: primaryPng(size) })));
}

// 最小 Windows .res 写入器：直接把 PNG 作为 RT_ICON 资源与 RT_GROUP_ICON 组写入，
// 避免依赖 rc.exe / windres（Windows SDK 不一定安装）。build.rs 会把这个 .res
// 链接进 gmk3-gui.exe，使资源管理器和任务栏显示程序图标。
function encodeResIconGroup(images) {
  const u16 = (v) => {
    const b = Buffer.alloc(2);
    b.writeUInt16LE(v, 0);
    return b;
  };
  const u32 = (v) => {
    const b = Buffer.alloc(4);
    b.writeUInt32LE(v >>> 0, 0);
    return b;
  };
  const id = (v) => Buffer.concat([u16(0xffff), u16(v)]);

  // 单个资源条目：DataSize + HeaderSize + type/name（0xFFFF 文本 ID 形式）+ 16 字节 suffix + body，
  // body 末尾按 4 字节对齐补零。flags 0x1010 = MOVEABLE | DISCARDABLE。
  const resEntry = (type, name, body, flags = 0x1010) => {
    const prefixSize = 8 + 4 + 4;
    const suffix = Buffer.alloc(16);
    suffix.writeUInt32LE(0, 0); // DataVersion
    suffix.writeUInt16LE(flags, 4); // MemoryFlags: MOVEABLE | DISCARDABLE
    suffix.writeUInt16LE(0, 6); // LanguageInfo
    suffix.writeUInt32LE(0, 8); // VersionInfo
    suffix.writeUInt32LE(0, 12); // Characteristics
    const header = Buffer.concat([
      u32(body.length),
      u32(prefixSize + suffix.length),
      id(type),
      id(name),
      suffix
    ]);
    const pad = (4 - (body.length % 4)) % 4;
    return Buffer.concat([header, body, Buffer.alloc(pad)]);
  };

  // 先写全部 RT_ICON（type=3），资源 ID 从 1 递增。
  const entries = [];
  images.forEach(({ size, png }, index) => {
    entries.push(resEntry(3, index + 1, png)); // RT_ICON
  });

  // RT_GROUP_ICON: NEWHEADER (6 bytes) + one 14-byte entry per image.
  const group = Buffer.alloc(6 + images.length * 14);
  group.writeUInt16LE(0, 0);
  group.writeUInt16LE(1, 2);
  group.writeUInt16LE(images.length, 4);
  images.forEach(({ size, png }, index) => {
    const off = 6 + index * 14;
    group[off] = size >= 256 ? 0 : size;
    group[off + 1] = size >= 256 ? 0 : size;
    group[off + 2] = 0;
    group[off + 3] = 0;
    group.writeUInt16LE(1, off + 4); // Planes
    group.writeUInt16LE(32, off + 6); // BitCount
    group.writeUInt32LE(png.length, off + 8);
    group.writeUInt16LE(index + 1, off + 12); // Icon resource ID
  });
  entries.push(resEntry(14, 1, group)); // RT_GROUP_ICON, ID 1

  // Every .res file starts with the mandatory 32-byte empty null resource:
  // DataSize=0, HeaderSize=32, Type=0, Name=0, empty suffix.
  const nullResource = Buffer.alloc(32);
  nullResource.writeUInt32LE(32, 4);
  nullResource.writeUInt16LE(0xffff, 8);
  nullResource.writeUInt16LE(0, 10);
  nullResource.writeUInt16LE(0xffff, 12);
  nullResource.writeUInt16LE(0, 14);
  return Buffer.concat([nullResource, ...entries]);
}

// 注册一个输出路径；重复路径视为脚本错误，防止后写覆盖前写。
function add(relPath, data) {
  if (outputs.has(relPath)) {
    throw new Error(`duplicate output: ${relPath}`);
  }
  outputs.set(relPath, Buffer.isBuffer(data) ? data : Buffer.from(data, 'utf8'));
}

/* ------------------------------------------------------------------ */
/* 桌面端：Linux hicolor / 窗口图标 / Windows EXE 资源                 */
/* ------------------------------------------------------------------ */
// Linux 打包把 16–512 每个 PNG 放进 share/icons/hicolor/<size>x<size>/apps/gmk3.png；
// 桌面窗口运行期图标使用 gmk3-256.png（src/main.rs include_bytes!）。
const DESKTOP_SIZES = [16, 24, 32, 48, 64, 128, 256, 512];
for (const size of DESKTOP_SIZES) {
  add(`assets/icons/gmk3-${size}.png`, primaryPng(size));
}
// ICO 与 .res 使用同一组 16–256 多尺寸条目（不含 512，控制体积）。
const desktopIcoImages = [16, 24, 32, 48, 64, 128, 256].map((size) => ({
  size,
  png: primaryPng(size)
}));
add('assets/icons/gmk3.ico', encodeIco(desktopIcoImages));
add('assets/icons/gmk3.res', encodeResIconGroup(desktopIcoImages));

/* ------------------------------------------------------------------ */
/* Web 应用（Trunk 通过 copy-dir + data-target-path="assets/web" 复制） */
/* ------------------------------------------------------------------ */
// apple-touch-icon 需要不透明底：在 180×180 画布上铺暖纸色 PAPER。
const APPLE_TOUCH = primaryPng(180, PAPER);
add('assets/web/favicon.ico', icoFromSizes([16, 32, 48]));
add('assets/web/favicon.svg', PRIMARY_SVG);
add('assets/web/apple-touch-icon.png', APPLE_TOUCH);
add('assets/web/icon-192.png', primaryPng(192));
add('assets/web/icon-512.png', primaryPng(512));

// maskable 图标：只保留标记，缩放使图形半径占画布半径约 40%，外铺暖纸底，
// 满足 PWA maskable 安全区（即使被系统裁圆/裁方也不切到主体）。
const WEB_MASKABLE_SCALE = (512 * 0.4) / MARK_RADIUS;
const webMaskableSvg = markOnlySvg({
  outputPx: 512,
  viewSize: 512,
  center: MARK_CENTER,
  scale: WEB_MASKABLE_SCALE,
  background: PAPER
});
add('assets/web/icon-maskable-512.png', renderSvg(webMaskableSvg, 512));
// Web 应用 manifest：standalone 模式，图标路径对应 dist/assets/web/*。
add(
  'assets/web/site.webmanifest',
  JSON.stringify(
    {
      name: 'GeoMKY 3',
      short_name: 'GMK3',
      description: 'Projective geometry and conic construction tool',
      start_url: '/',
      scope: '/',
      display: 'standalone',
      background_color: PAPER,
      theme_color: PAPER,
      icons: [
        {
          src: '/assets/web/icon-192.png',
          sizes: '192x192',
          type: 'image/png',
          purpose: 'any'
        },
        {
          src: '/assets/web/icon-512.png',
          sizes: '512x512',
          type: 'image/png',
          purpose: 'any'
        },
        {
          src: '/assets/web/icon-maskable-512.png',
          sizes: '512x512',
          type: 'image/png',
          purpose: 'maskable'
        }
      ]
    },
    null,
    2
  ) + '\n'
);

/* ------------------------------------------------------------------ */
/* Android 启动图标（API 26 以下传统 PNG + API 26+ adaptive/单色）     */
/* ------------------------------------------------------------------ */
// 传统图标：48/72/96/144/192 px 分别对应 mdpi/hdpi/xhdpi/xxhdpi/xxxhdpi，
// 同时生成方形与圆形两套。API 26+ 由 mipmap-anydpi-v26 XML 接管。
const ANDROID_LEGACY = [
  ['mdpi', 48],
  ['hdpi', 72],
  ['xhdpi', 96],
  ['xxhdpi', 144],
  ['xxxhdpi', 192]
];
for (const [density, size] of ANDROID_LEGACY) {
  add(
    `android/app/src/main/res/mipmap-${density}/ic_launcher.png`,
    primaryPng(size)
  );
  add(
    `android/app/src/main/res/mipmap-${density}/ic_launcher_round.png`,
    renderSvg(roundIconSvg(size), size)
  );
}

// Adaptive icon：108dp × 108dp 画布，安全区为半径 33dp 的圆（共 66dp 直径）；
// 这里 viewBox 用 108，输出 432px（xxxhdpi = 4×），图形按 33/MARK_RADIUS 缩放居中。
// 前景与单色层均透明底：背景由 XML 引用 @color/ic_launcher_background 提供。
const ANDROID_SCALE = 33 / MARK_RADIUS;
const androidForegroundSvg = markOnlySvg({
  outputPx: 432,
  viewSize: 108,
  center: MARK_CENTER,
  scale: ANDROID_SCALE
});
const androidMonochromeSvg = markOnlySvg({
  outputPx: 432,
  viewSize: 108,
  center: MARK_CENTER,
  scale: ANDROID_SCALE,
  inner: MARK_INNER
});
add(
  'android/app/src/main/res/drawable-xxxhdpi/ic_launcher_foreground.png',
  renderSvg(androidForegroundSvg, 432)
);
add(
  'android/app/src/main/res/drawable-xxxhdpi/ic_launcher_monochrome.png',
  renderSvg(androidMonochromeSvg, 432)
);

/* ------------------------------------------------------------------ */
/* 官网静态资源（site/，与 Web 应用使用不同的 manifest 路径）           */
/* ------------------------------------------------------------------ */
add('site/favicon.ico', icoFromSizes([16, 32, 48]));
add('site/assets/branding/favicon.svg', PRIMARY_SVG);
add('site/assets/branding/apple-touch-icon.png', APPLE_TOUCH);
add('site/assets/branding/icon-192.png', primaryPng(192));
add('site/assets/branding/icon-512.png', primaryPng(512));
add('site/assets/branding/icon-maskable-512.png', renderSvg(webMaskableSvg, 512));
// 官网 manifest：browser 模式，图标路径对应站点根 /assets/branding/*。
add(
  'site/assets/branding/site.webmanifest',
  JSON.stringify(
    {
      name: 'GeoMKY',
      short_name: 'GeoMKY',
      start_url: '/',
      scope: '/',
      display: 'browser',
      background_color: SHEET,
      theme_color: SHEET,
      icons: [
        {
          src: '/assets/branding/icon-192.png',
          sizes: '192x192',
          type: 'image/png',
          purpose: 'any'
        },
        {
          src: '/assets/branding/icon-512.png',
          sizes: '512x512',
          type: 'image/png',
          purpose: 'any'
        },
        {
          src: '/assets/branding/icon-maskable-512.png',
          sizes: '512x512',
          type: 'image/png',
          purpose: 'maskable'
        }
      ]
    },
    null,
    2
  ) + '\n'
);

// 社交分享图（1200×630，og:image / twitter:image）：
// 内嵌 380px 主图标 PNG（base64 写入 <image>）、32px 网格底纸、两行标题与双色短线。
// 文字使用仓库内 Jost 可变字体，renderSvg 关闭系统字体以确保跨平台生成字节稳定。
const ogIcon = primaryPng(380).toString('base64');
const ogSvg = `<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630">
  <defs>
    <pattern id="og-grid" width="32" height="32" patternUnits="userSpaceOnUse">
      <path d="M 32,0 H 0 V 32" fill="none" stroke="#E4DDCE" stroke-width="1"/>
    </pattern>
  </defs>
  <rect width="1200" height="630" fill="${SHEET}"/>
  <rect width="1200" height="630" fill="url(#og-grid)"/>
  <rect x="88" y="115" width="400" height="400" rx="98" fill="#E4DDCE"/>
  <image href="data:image/png;base64,${ogIcon}" x="98" y="125" width="380" height="380"/>
  <text x="552" y="300" font-family="Jost" font-weight="700" font-size="112" fill="${INK}">GeoMKY 3</text>
  <text x="556" y="356" font-family="Jost" font-weight="500" font-size="27" letter-spacing="1.5" fill="${MUTED}">PROJECTIVE GEOMETRY &amp; CONIC TOOL</text>
  <rect x="556" y="398" width="464" height="4" rx="2" fill="#EDBECB"/>
  <rect x="556" y="410" width="232" height="4" rx="2" fill="#A9CEC9"/>
</svg>`;
const ogImage = renderSvg(ogSvg, 1200, {
  fontFiles: [path.join(ROOT, 'assets', 'fonts', 'Jost-Variable.ttf')]
});
// 同一张图写两份：assets/branding/og-image.png 作为品牌母版目录内的源产物，
// site/assets/branding/og-image.png 供官网直接通过 /assets/branding/og-image.png 访问。
// 两份由同一个 Buffer 写出，--check 也会分别校验它们保持一致。
add('assets/branding/og-image.png', ogImage);
add('site/assets/branding/og-image.png', ogImage);

/* ------------------------------------------------------------------ */
/* 写出或校验（--check 只读，绝不修改磁盘）                             */
/* ------------------------------------------------------------------ */
const check = process.argv.includes('--check');
let mismatches = 0;

for (const [relPath, data] of outputs) {
  const abs = path.join(ROOT, relPath);
  if (check) {
    // 与内存中预期字节逐字节比较；缺失或内容不一致都算过期。
    if (!fs.existsSync(abs) || !fs.readFileSync(abs).equals(data)) {
      console.error(`out of date: ${relPath}`);
      mismatches += 1;
    }
  } else {
    fs.mkdirSync(path.dirname(abs), { recursive: true });
    fs.writeFileSync(abs, data);
    console.log(`wrote ${relPath} (${data.length} bytes)`);
  }
}

if (check) {
  if (mismatches > 0) {
    console.error(`${mismatches} platform icon file(s) out of date; run node assets/branding/build-platform-icons.mjs`);
    process.exit(1);
  }
  console.log(`all ${outputs.size} platform icon files are up to date`);
} else {
  console.log(`generated ${outputs.size} files`);
}
