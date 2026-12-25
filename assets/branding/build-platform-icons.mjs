import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Resvg } from '@resvg/resvg-js';

// Build every platform icon from the single primary SVG master.
// Usage:
//   node assets/branding/build-platform-icons.mjs
//   node assets/branding/build-platform-icons.mjs --check
const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '..', '..');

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
const PRIMARY_INNER = PRIMARY_SVG.slice(SVG_START, SVG_END);
const PRIMARY_NO_TILE = PRIMARY_INNER.replace(
  /<g[^>]*id="p1-tile"[\s\S]*?<\/g>\s*/,
  ''
);
if (PRIMARY_NO_TILE === PRIMARY_INNER) {
  throw new Error('failed to locate the p1-tile layer in primary SVG');
}

const MARK_START = MARK_SVG.lastIndexOf('<defs');
const MARK_END = MARK_SVG.lastIndexOf('</svg>');
const MARK_INNER = MARK_SVG
  .slice(MARK_START, MARK_END)
  .replace(/(fill|stroke)="#[0-9A-Fa-f]{3,8}"/g, '$1="#000000"');

// Mark geometry in the 1024 master (bbox from layout-construction.svg).
const MARK_CENTER = { x: 512, y: 562 };
// Farthest visible point: node D center (893.63, 347.07) + node radius 44.
const MARK_RADIUS = Math.hypot(893.63 - MARK_CENTER.x, 347.07 - MARK_CENTER.y) + 44;

const outputs = new Map();
const primaryCache = new Map();

function pngDimensions(png) {
  if (png.length < 24 || png.toString('ascii', 1, 4) !== 'PNG') {
    throw new Error('renderer did not return a PNG');
  }
  return { width: png.readUInt32BE(16), height: png.readUInt32BE(20) };
}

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

function primaryPng(size, background) {
  const key = `${size}|${background ?? ''}`;
  if (!primaryCache.has(key)) {
    primaryCache.set(key, renderSvg(PRIMARY_SVG, size, { background }));
  }
  return primaryCache.get(key);
}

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

function roundIconSvg(size) {
  return `<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd" width="${size}" height="${size}" viewBox="0 0 1024 1024">
<defs><clipPath id="round-clip"><circle cx="512" cy="512" r="512"/></clipPath></defs>
<g clip-path="url(#round-clip)">
${PRIMARY_INNER}
</g>
</svg>`;
}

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

// Minimal Windows .res writer for an icon group, avoiding a dependency on
// rc.exe / windres (which are not always installed with the Windows SDK).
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

function add(relPath, data) {
  if (outputs.has(relPath)) {
    throw new Error(`duplicate output: ${relPath}`);
  }
  outputs.set(relPath, Buffer.isBuffer(data) ? data : Buffer.from(data, 'utf8'));
}

/* ------------------------------------------------------------------ */
/* Shared desktop icons                                                */
/* ------------------------------------------------------------------ */
const DESKTOP_SIZES = [16, 24, 32, 48, 64, 128, 256, 512];
for (const size of DESKTOP_SIZES) {
  add(`assets/icons/gmk3-${size}.png`, primaryPng(size));
}
const desktopIcoImages = [16, 24, 32, 48, 64, 128, 256].map((size) => ({
  size,
  png: primaryPng(size)
}));
add('assets/icons/gmk3.ico', encodeIco(desktopIcoImages));
add('assets/icons/gmk3.res', encodeResIconGroup(desktopIcoImages));

/* ------------------------------------------------------------------ */
/* Web app (Trunk copies assets/web/ into dist/assets/web/)            */
/* ------------------------------------------------------------------ */
const APPLE_TOUCH = primaryPng(180, PAPER);
add('assets/web/favicon.ico', icoFromSizes([16, 32, 48]));
add('assets/web/favicon.svg', PRIMARY_SVG);
add('assets/web/apple-touch-icon.png', APPLE_TOUCH);
add('assets/web/icon-192.png', primaryPng(192));
add('assets/web/icon-512.png', primaryPng(512));

const WEB_MASKABLE_SCALE = (512 * 0.4) / MARK_RADIUS;
const webMaskableSvg = markOnlySvg({
  outputPx: 512,
  viewSize: 512,
  center: MARK_CENTER,
  scale: WEB_MASKABLE_SCALE,
  background: PAPER
});
add('assets/web/icon-maskable-512.png', renderSvg(webMaskableSvg, 512));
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
/* Android launcher icons                                              */
/* ------------------------------------------------------------------ */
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

// Adaptive icon: 108dp x 108dp canvas, safe zone is a 66dp circle (radius 33dp).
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
/* Official site assets                                                */
/* ------------------------------------------------------------------ */
add('site/favicon.ico', icoFromSizes([16, 32, 48]));
add('site/assets/branding/favicon.svg', PRIMARY_SVG);
add('site/assets/branding/apple-touch-icon.png', APPLE_TOUCH);
add('site/assets/branding/icon-192.png', primaryPng(192));
add('site/assets/branding/icon-512.png', primaryPng(512));
add('site/assets/branding/icon-maskable-512.png', renderSvg(webMaskableSvg, 512));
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

// Social sharing card (1200x630) built from the primary master.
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
add(
  'site/assets/branding/og-image.png',
  renderSvg(ogSvg, 1200, {
    fontFiles: [path.join(ROOT, 'assets', 'fonts', 'Jost-Variable.ttf')]
  })
);

/* ------------------------------------------------------------------ */
/* Write or verify                                                     */
/* ------------------------------------------------------------------ */
const check = process.argv.includes('--check');
let mismatches = 0;

for (const [relPath, data] of outputs) {
  const abs = path.join(ROOT, relPath);
  if (check) {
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
