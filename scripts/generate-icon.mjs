// 生成 1024x1024 应用图标（磁带风格，纯色简笔），供 `tauri icon` 使用。
import { deflateSync } from "node:zlib";
import { writeFileSync } from "node:fs";

const S = 1024;
const px = Buffer.alloc(S * S * 4);

const setPx = (x, y, r, g, b, a) => {
  if (x < 0 || y < 0 || x >= S || y >= S) return;
  const i = (y * S + x) * 4;
  px[i] = r;
  px[i + 1] = g;
  px[i + 2] = b;
  px[i + 3] = a;
};

const inRoundedRect = (x, y, x0, y0, w, h, rad) => {
  if (x < x0 || y < y0 || x >= x0 + w || y >= y0 + h) return false;
  const cx = x < x0 + rad ? x0 + rad : x >= x0 + w - rad ? x0 + w - rad - 1 : -1;
  const cy = y < y0 + rad ? y0 + rad : y >= y0 + h - rad ? y0 + h - rad - 1 : -1;
  if (cx >= 0 && cy >= 0) {
    const dx = x - cx;
    const dy = y - cy;
    return dx * dx + dy * dy <= rad * rad;
  }
  return true;
};

const inCircle = (x, y, cx, cy, r) => (x - cx) ** 2 + (y - cy) ** 2 <= r * r;

const BG = [28, 35, 51]; // #1c2333
const BODY = [245, 246, 248]; // 磁带机身
const REEL = [37, 99, 235]; // #2563eb 卷盘
const HUB = [245, 246, 248];

for (let y = 0; y < S; y++) {
  for (let x = 0; x < S; x++) {
    if (!inRoundedRect(x, y, 64, 64, S - 128, S - 128, 180)) continue;
    let [r, g, b] = BG;
    // 磁带机身
    if (inRoundedRect(x, y, 152, 232, 720, 560, 72)) {
      [r, g, b] = BODY;
      // 卷盘窗口
      if (inRoundedRect(x, y, 232, 312, 560, 260, 40)) {
        [r, g, b] = [230, 233, 238];
        if (inCircle(x, y, 372, 442, 96) || inCircle(x, y, 652, 442, 96)) {
          [r, g, b] = REEL;
          if (inCircle(x, y, 372, 442, 36) || inCircle(x, y, 652, 442, 36)) {
            [r, g, b] = HUB;
          }
        }
      }
      // 标签条
      if (inRoundedRect(x, y, 232, 620, 560, 100, 20)) {
        [r, g, b] = REEL;
      }
    }
    setPx(x, y, r, g, b, 255);
  }
}

// 组装 PNG
const crcTable = [];
for (let n = 0; n < 256; n++) {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  crcTable[n] = c >>> 0;
}
const crc32 = (buf) => {
  let c = 0xffffffff;
  for (const byte of buf) c = crcTable[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
};
const chunk = (type, data) => {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([len, body, crc]);
};

// 每行前置过滤字节 0
const raw = Buffer.alloc(S * (S * 4 + 1));
for (let y = 0; y < S; y++) {
  raw[y * (S * 4 + 1)] = 0;
  px.copy(raw, y * (S * 4 + 1) + 1, y * S * 4, (y + 1) * S * 4);
}

const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(S, 0);
ihdr.writeUInt32BE(S, 4);
ihdr[8] = 8; // bit depth
ihdr[9] = 6; // RGBA

const png = Buffer.concat([
  Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
  chunk("IHDR", ihdr),
  chunk("IDAT", deflateSync(raw, { level: 9 })),
  chunk("IEND", Buffer.alloc(0)),
]);

writeFileSync(new URL("../assets/app-icon.png", import.meta.url), png);
console.log("已生成 assets/app-icon.png (1024x1024)");
