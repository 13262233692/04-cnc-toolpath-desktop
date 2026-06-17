const fs = require('fs');
const path = require('path');

const iconsDir = path.join(__dirname, 'src-tauri', 'icons');
if (!fs.existsSync(iconsDir)) {
  fs.mkdirSync(iconsDir, { recursive: true });
}

function createICO(sizes, outputPath) {
  const numImages = sizes.length;
  const headerSize = 6;
  const entrySize = 16;
  const totalHeader = headerSize + entrySize * numImages;

  const imageDatas = [];
  let dataOffset = totalHeader;

  for (const size of sizes) {
    const { pixels, mask } = generate32BPPImage(size);
    const totalSize = 40 + pixels.length + mask.length;
    imageDatas.push({
      width: size >= 256 ? 0 : size,
      height: size >= 256 ? 0 : size,
      colorCount: 0,
      planes: 1,
      bitCount: 32,
      totalSize,
      dataOffset,
      pixels,
      mask,
      size
    });
    dataOffset += totalSize;
  }

  const totalFileSize = totalHeader + imageDatas.reduce((s, d) => s + d.totalSize, 0);
  const buf = Buffer.alloc(totalFileSize);
  let pos = 0;

  buf.writeUInt16LE(0, pos); pos += 2;
  buf.writeUInt16LE(1, pos); pos += 2;
  buf.writeUInt16LE(numImages, pos); pos += 2;

  for (const img of imageDatas) {
    buf.writeUInt8(img.width, pos++);
    buf.writeUInt8(img.height, pos++);
    buf.writeUInt8(img.colorCount, pos++);
    buf.writeUInt8(0, pos++);
    buf.writeUInt16LE(img.planes, pos); pos += 2;
    buf.writeUInt16LE(img.bitCount, pos); pos += 2;
    buf.writeUInt32LE(img.totalSize, pos); pos += 4;
    buf.writeUInt32LE(img.dataOffset, pos); pos += 4;
  }

  for (const img of imageDatas) {
    pos = writeBMP(buf, pos, img);
  }

  fs.writeFileSync(outputPath, buf);
}

function generate32BPPImage(size) {
  const numPixels = size * size;
  const pixels = Buffer.alloc(numPixels * 4);

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const idx = (y * size + x) * 4;
      const cx = size / 2, cy = size / 2;
      const dx = x - cx, dy = y - cy;
      const dist = Math.sqrt(dx*dx + dy*dy);
      const radius = size * 0.45;
      const border = size * 0.06;

      let r, g, b, a = 255;
      if (dist < radius - border) {
        const t = dist / radius;
        r = Math.floor(233 * (1 - t * 0.2) + 0);
        g = Math.floor(69 * (1 - t * 0.4) + 100 * t);
        b = Math.floor(96 * (1 - t * 0.3) + 150 * t);
      } else if (dist < radius) {
        r = 255; g = 255; b = 255;
      } else {
        a = 0; r = 0; g = 0; b = 0;
      }

      const flipY = (size - 1 - y);
      const pidx = (flipY * size + x) * 4;
      pixels[pidx] = b;
      pixels[pidx + 1] = g;
      pixels[pidx + 2] = r;
      pixels[pidx + 3] = a;
    }
  }

  const bytesPerRow = ((size + 31) >> 5) << 2;
  const mask = Buffer.alloc(bytesPerRow * size, 0);

  return { pixels, mask };
}

function writeBMP(buf, pos, img) {
  const size = img.size;
  const bytesPerRow = ((size + 31) >> 5) << 2;
  const total = 40 + img.pixels.length + bytesPerRow * size;

  buf.writeUInt32LE(40, pos); pos += 4;
  buf.writeInt32LE(size, pos); pos += 4;
  buf.writeInt32LE(size * 2, pos); pos += 4;
  buf.writeUInt16LE(1, pos); pos += 2;
  buf.writeUInt16LE(32, pos); pos += 2;
  buf.writeUInt32LE(0, pos); pos += 4;
  buf.writeUInt32LE(img.pixels.length + bytesPerRow * size, pos); pos += 4;
  buf.writeInt32LE(2835, pos); pos += 4;
  buf.writeInt32LE(2835, pos); pos += 4;
  buf.writeUInt32LE(0, pos); pos += 4;
  buf.writeUInt32LE(0, pos); pos += 4;

  img.pixels.copy(buf, pos);
  pos += img.pixels.length;

  const mask = Buffer.alloc(bytesPerRow * size, 0);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const px = (y * size + x) * 4;
      if (img.pixels[px + 3] === 0) {
        const byte = (y * bytesPerRow) + (x >> 3);
        mask[byte] |= 1 << (7 - (x & 7));
      }
    }
  }
  const flipMask = Buffer.alloc(bytesPerRow * size);
  for (let y = 0; y < size; y++) {
    const src = (size - 1 - y) * bytesPerRow;
    const dst = y * bytesPerRow;
    mask.copy(flipMask, dst, src, src + bytesPerRow);
  }
  flipMask.copy(buf, pos);
  pos += flipMask.length;

  return pos;
}

function createPNG(size, outputPath) {
  function crc32(data) {
    const table = new Uint32Array(256);
    for (let n = 0; n < 256; n++) {
      let c = n;
      for (let k = 0; k < 8; k++) {
        c = (c & 1) ? (0xedb88320 ^ (c >>> 1)) : (c >>> 1);
      }
      table[n] = c >>> 0;
    }
    let crc = 0xffffffff;
    for (let i = 0; i < data.length; i++) {
      crc = table[(crc ^ data[i]) & 0xff] ^ (crc >>> 8);
    }
    return (crc ^ 0xffffffff) >>> 0;
  }

  function chunk(type, data) {
    const typeBytes = Buffer.from(type, 'ascii');
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length, 0);
    const crcData = Buffer.concat([typeBytes, data]);
    const crcBuf = Buffer.alloc(4);
    crcBuf.writeUInt32BE(crc32(crcData), 0);
    return Buffer.concat([len, typeBytes, data, crcBuf]);
  }

  const rawData = Buffer.alloc(size * (size * 4 + 1));
  let offset = 0;
  for (let y = 0; y < size; y++) {
    rawData[offset++] = 0;
    for (let x = 0; x < size; x++) {
      const cx = size / 2, cy = size / 2;
      const dx = x - cx, dy = y - cy;
      const dist = Math.sqrt(dx*dx + dy*dy);
      const radius = size * 0.45;
      const border = size * 0.06;

      let r, g, b, a = 255;
      if (dist < radius - border) {
        const t = dist / radius;
        r = Math.floor(233 * (1 - t * 0.2) + 0);
        g = Math.floor(69 * (1 - t * 0.4) + 100 * t);
        b = Math.floor(96 * (1 - t * 0.3) + 150 * t);
      } else if (dist < radius) {
        r = 255; g = 255; b = 255;
      } else {
        a = 0; r = 0; g = 0; b = 0;
      }

      rawData[offset++] = r;
      rawData[offset++] = g;
      rawData[offset++] = b;
      rawData[offset++] = a;
    }
  }

  const { deflateSync } = require('zlib');
  const compressed = deflateSync(rawData);

  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);

  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const png = Buffer.concat([
    sig,
    chunk('IHDR', ihdr),
    chunk('IDAT', compressed),
    chunk('IEND', Buffer.alloc(0))
  ]);

  fs.writeFileSync(outputPath, png);
}

createICO([32, 48, 64, 128, 256], path.join(iconsDir, 'icon.ico'));
createPNG(32, path.join(iconsDir, '32x32.png'));
createPNG(128, path.join(iconsDir, '128x128.png'));
createPNG(256, path.join(iconsDir, '128x128@2x.png'));
createPNG(512, path.join(iconsDir, 'icon.icns'));

console.log('Icons generated successfully!');
console.log('  icons/icon.ico');
console.log('  icons/32x32.png');
console.log('  icons/128x128.png');
console.log('  icons/128x128@2x.png');
console.log('  icons/icon.icns');
