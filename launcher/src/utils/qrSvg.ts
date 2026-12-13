/**
 * Standards-compliant ISO/IEC 18004 QR Code matrix generator (Byte mode, ECC Level L, Versions 1..10)
 * for offline LAN Phone Pairing (`sonora://pair/...`) with zero external runtime dependencies.
 */

interface VersionSpec {
  ver: number;
  totalData: number;
  ecPerBlock: number;
  blocks: number[]; // data bytes per block
  align: number[];
}

const VERSIONS_L: VersionSpec[] = [
  { ver: 1, totalData: 19, ecPerBlock: 7, blocks: [19], align: [] },
  { ver: 2, totalData: 34, ecPerBlock: 10, blocks: [34], align: [6, 18] },
  { ver: 3, totalData: 55, ecPerBlock: 15, blocks: [55], align: [6, 22] },
  { ver: 4, totalData: 80, ecPerBlock: 20, blocks: [80], align: [6, 26] },
  { ver: 5, totalData: 108, ecPerBlock: 26, blocks: [108], align: [6, 30] },
  { ver: 6, totalData: 136, ecPerBlock: 18, blocks: [68, 68], align: [6, 34] },
  { ver: 7, totalData: 156, ecPerBlock: 20, blocks: [78, 78], align: [6, 22, 38] },
  { ver: 8, totalData: 194, ecPerBlock: 24, blocks: [97, 97], align: [6, 24, 42] },
  { ver: 9, totalData: 232, ecPerBlock: 30, blocks: [116, 116], align: [6, 26, 46] },
  { ver: 10, totalData: 274, ecPerBlock: 18, blocks: [68, 68, 69, 69], align: [6, 28, 50] },
];

function gfMul(x: number, y: number): number {
  let r = 0;
  for (let i = 7; i >= 0; i--) {
    r = (r << 1) ^ ((r >> 7) * 0x11d);
    r ^= ((y >> i) & 1) * x;
  }
  return r;
}

function rsGeneratorPoly(degree: number): Uint8Array {
  let poly = new Uint8Array([1]);
  let root = 1;
  for (let i = 0; i < degree; i++) {
    const next = new Uint8Array(poly.length + 1);
    for (let j = 0; j < poly.length; j++) {
      next[j] ^= poly[j];
      next[j + 1] ^= gfMul(poly[j], root);
    }
    poly = next;
    root = gfMul(root, 0x02);
  }
  return poly.slice(1); // omit leading 1
}

function rsRemainder(data: Uint8Array, degree: number): Uint8Array {
  const gen = rsGeneratorPoly(degree);
  const rem = new Uint8Array(degree);
  for (const b of data) {
    const factor = b ^ rem[0];
    rem.copyWithin(0, 1);
    rem[degree - 1] = 0;
    for (let j = 0; j < degree; j++) {
      rem[j] ^= gfMul(gen[j], factor);
    }
  }
  return rem;
}

export function encodeQrMatrix(text: string): boolean[][] {
  const payload = new TextEncoder().encode(text);
  const spec = VERSIONS_L.find((v) => {
    const headerBits = 4 + (v.ver >= 10 ? 16 : 8);
    return Math.ceil((headerBits + payload.length * 8) / 8) <= v.totalData;
  });
  if (!spec) {
    throw new Error("QR payload exceeds version 10 capacity");
  }

  const bits: number[] = [];
  const pushBits = (val: number, len: number) => {
    for (let i = len - 1; i >= 0; i--) bits.push((val >>> i) & 1);
  };

  pushBits(0b0100, 4); // Byte mode
  pushBits(payload.length, spec.ver >= 10 ? 16 : 8);
  for (const b of payload) pushBits(b, 8);

  const capBits = spec.totalData * 8;
  pushBits(0, Math.min(4, capBits - bits.length));
  while (bits.length % 8 !== 0) bits.push(0);

  const dataBytes = new Uint8Array(spec.totalData);
  for (let i = 0; i < bits.length / 8; i++) {
    let v = 0;
    for (let b = 0; b < 8; b++) v = (v << 1) | bits[i * 8 + b];
    dataBytes[i] = v;
  }
  for (let i = bits.length / 8, pad = 0; i < spec.totalData; i++, pad ^= 1) {
    dataBytes[i] = pad === 0 ? 0xec : 0x11;
  }

  // Split blocks & compute RS error correction
  const dataBlocks: Uint8Array[] = [];
  const ecBlocks: Uint8Array[] = [];
  let offset = 0;
  for (const bLen of spec.blocks) {
    const slice = dataBytes.slice(offset, offset + bLen);
    offset += bLen;
    dataBlocks.push(slice);
    ecBlocks.push(rsRemainder(slice, spec.ecPerBlock));
  }

  const interleaved: number[] = [];
  const maxBlock = Math.max(...spec.blocks);
  for (let i = 0; i < maxBlock; i++) {
    for (const blk of dataBlocks) {
      if (i < blk.length) interleaved.push(blk[i]);
    }
  }
  for (let i = 0; i < spec.ecPerBlock; i++) {
    for (const ec of ecBlocks) interleaved.push(ec[i]);
  }

  const size = spec.ver * 4 + 17;
  const modules: boolean[][] = Array.from({ length: size }, () => Array(size).fill(false));
  const isFunc: boolean[][] = Array.from({ length: size }, () => Array(size).fill(false));

  const setFunc = (x: number, y: number, dark: boolean) => {
    if (x >= 0 && y >= 0 && x < size && y < size) {
      modules[y][x] = dark;
      isFunc[y][x] = true;
    }
  };

  const drawFinder = (cx: number, cy: number) => {
    for (let dy = -4; dy <= 4; dy++) {
      for (let dx = -4; dx <= 4; dx++) {
        const dist = Math.max(Math.abs(dx), Math.abs(dy));
        setFunc(cx + dx, cy + dy, dist !== 2 && dist !== 4);
      }
    }
  };

  drawFinder(3, 3);
  drawFinder(size - 4, 3);
  drawFinder(3, size - 4);

  for (let i = 0; i < size; i++) {
    if (!isFunc[6][i]) setFunc(i, 6, i % 2 === 0);
    if (!isFunc[i][6]) setFunc(6, i, i % 2 === 0);
  }

  for (const ay of spec.align) {
    for (const ax of spec.align) {
      if ((ax === 6 && ay === 6) || (ax === 6 && ay === size - 7) || (ax === size - 7 && ay === 6)) {
        continue;
      }
      for (let dy = -2; dy <= 2; dy++) {
        for (let dx = -2; dx <= 2; dx++) {
          setFunc(ax + dx, ay + dy, Math.max(Math.abs(dx), Math.abs(dy)) !== 1);
        }
      }
    }
  }

  // Reserve format info + dark module
  for (let i = 0; i <= 8; i++) {
    if (i !== 6) {
      if (!isFunc[8][i]) setFunc(i, 8, false);
      if (!isFunc[i][8]) setFunc(8, i, false);
    }
  }
  for (let i = 0; i < 8; i++) {
    setFunc(size - 1 - i, 8, false);
    setFunc(8, size - 1 - i, false);
  }
  setFunc(8, size - 8, true);

  if (spec.ver >= 7) {
    let rem = spec.ver;
    for (let i = 0; i < 12; i++) rem = (rem << 1) ^ ((rem >> 11) * 0x1f25);
    const vBits = (spec.ver << 12) | rem;
    for (let i = 0; i < 18; i++) {
      const bit = ((vBits >>> i) & 1) !== 0;
      const a = size - 11 + (i % 3);
      const b = Math.floor(i / 3);
      setFunc(b, a, bit);
      setFunc(a, b, bit);
    }
  }

  // Zigzag data placement
  let bitIdx = 0;
  const totalBits = interleaved.length * 8;
  for (let right = size - 1; right >= 1; right -= 2) {
    if (right === 6) right = 5;
    for (let vert = 0; vert < size; vert++) {
      for (let j = 0; j < 2; j++) {
        const x = right - j;
        const upward = ((right + 1) & 2) === 0;
        const y = upward ? size - 1 - vert : vert;
        if (!isFunc[y][x] && bitIdx < totalBits) {
          const dark = ((interleaved[bitIdx >>> 3] >>> (7 - (bitIdx & 7))) & 1) !== 0;
          modules[y][x] = dark;
          bitIdx++;
        }
      }
    }
  }

  // Apply mask 0: (x + y) % 2 === 0
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      if (!isFunc[y][x] && (x + y) % 2 === 0) {
        modules[y][x] = !modules[y][x];
      }
    }
  }

  // Write format bits for ECC Level L (01) + Mask 0 (000) -> data = 0b01000
  const fmtData = (0b01 << 3) | 0;
  let fmtRem = fmtData;
  for (let i = 0; i < 10; i++) fmtRem = (fmtRem << 1) ^ ((fmtRem >> 9) * 0x537);
  const fmtBits = ((fmtData << 10) | fmtRem) ^ 0x5412;
  const getFmt = (i: number) => ((fmtBits >>> i) & 1) !== 0;

  for (let i = 0; i <= 5; i++) setFunc(8, i, getFmt(i));
  setFunc(8, 7, getFmt(6));
  setFunc(8, 8, getFmt(7));
  setFunc(7, 8, getFmt(8));
  for (let i = 9; i < 15; i++) setFunc(14 - i, 8, getFmt(i));

  for (let i = 0; i < 8; i++) setFunc(size - 1 - i, 8, getFmt(i));
  for (let i = 8; i < 15; i++) setFunc(8, size - 15 + i, getFmt(i));
  setFunc(8, size - 8, true);

  return modules;
}
