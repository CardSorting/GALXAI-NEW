// [LAYER: UI]
//! Zero-dependency ISO/IEC 18004 Byte-mode QR Code SVG encoder (Versions 1–10, ECC-M).

interface VersionSpec {
  version: number;
  maxBytes: number;
  eccPerBlock: number;
  blocksG1: number;
  dataG1: number;
  blocksG2: number;
  dataG2: number;
  alignCenters: number[];
}

const VERSIONS_M: VersionSpec[] = [
  { version: 1, maxBytes: 14, eccPerBlock: 10, blocksG1: 1, dataG1: 16, blocksG2: 0, dataG2: 0, alignCenters: [] },
  { version: 2, maxBytes: 26, eccPerBlock: 16, blocksG1: 1, dataG1: 28, blocksG2: 0, dataG2: 0, alignCenters: [6, 18] },
  { version: 3, maxBytes: 42, eccPerBlock: 26, blocksG1: 1, dataG1: 44, blocksG2: 0, dataG2: 0, alignCenters: [6, 22] },
  { version: 4, maxBytes: 62, eccPerBlock: 18, blocksG1: 2, dataG1: 32, blocksG2: 0, dataG2: 0, alignCenters: [6, 26] },
  { version: 5, maxBytes: 84, eccPerBlock: 24, blocksG1: 2, dataG1: 43, blocksG2: 0, dataG2: 0, alignCenters: [6, 30] },
  { version: 6, maxBytes: 106, eccPerBlock: 16, blocksG1: 4, dataG1: 27, blocksG2: 0, dataG2: 0, alignCenters: [6, 34] },
  { version: 7, maxBytes: 122, eccPerBlock: 18, blocksG1: 4, dataG1: 31, blocksG2: 0, dataG2: 0, alignCenters: [6, 22, 38] },
  { version: 8, maxBytes: 152, eccPerBlock: 22, blocksG1: 2, dataG1: 38, blocksG2: 2, dataG2: 39, alignCenters: [6, 24, 42] },
  { version: 9, maxBytes: 180, eccPerBlock: 22, blocksG1: 3, dataG1: 36, blocksG2: 2, dataG2: 37, alignCenters: [6, 26, 46] },
  { version: 10, maxBytes: 213, eccPerBlock: 26, blocksG1: 4, dataG1: 43, blocksG2: 1, dataG2: 44, alignCenters: [6, 28, 50] },
  { version: 11, maxBytes: 251, eccPerBlock: 30, blocksG1: 4, dataG1: 50, blocksG2: 1, dataG2: 51, alignCenters: [6, 30, 54] },
  { version: 12, maxBytes: 287, eccPerBlock: 22, blocksG1: 6, dataG1: 36, blocksG2: 2, dataG2: 37, alignCenters: [6, 32, 58] },
  { version: 13, maxBytes: 328, eccPerBlock: 22, blocksG1: 8, dataG1: 37, blocksG2: 1, dataG2: 38, alignCenters: [6, 34, 62] },
  { version: 14, maxBytes: 361, eccPerBlock: 24, blocksG1: 4, dataG1: 40, blocksG2: 5, dataG2: 41, alignCenters: [6, 26, 46, 66] },
];

function gfMul(a: number, b: number): number {
  let res = 0;
  let x = a;
  let y = b;
  for (let i = 0; i < 8; i++) {
    if ((y & 1) !== 0) res ^= x;
    const hi = (x & 0x80) !== 0;
    x = (x << 1) & 0xff;
    if (hi) x ^= 0x1d;
    y >>= 1;
  }
  return res;
}

function rsGenerator(degree: number): number[] {
  const gen = new Array<number>(degree).fill(0);
  gen[degree - 1] = 1;
  let root = 1;
  for (let i = 0; i < degree; i++) {
    for (let j = 0; j < degree; j++) {
      gen[j] = gfMul(gen[j], root);
      if (j + 1 < degree) gen[j] ^= gen[j + 1];
    }
    root = gfMul(root, 2);
  }
  return gen;
}

function rsRemainder(data: number[], gen: number[]): number[] {
  const rem = new Array<number>(gen.length).fill(0);
  for (const b of data) {
    const factor = b ^ rem[0];
    rem.shift();
    rem.push(0);
    for (let i = 0; i < gen.length; i++) {
      rem[i] ^= gfMul(gen[i], factor);
    }
  }
  return rem;
}

function buildCodewords(payload: Uint8Array, spec: VersionSpec): number[] {
  const totalData = spec.blocksG1 * spec.dataG1 + spec.blocksG2 * spec.dataG2;
  const raw: number[] = [];
  let bitPos = 0;
  const pushBits = (val: number, len: number) => {
    for (let i = len - 1; i >= 0; i--) {
      const bit = (val >> i) & 1;
      const byteIdx = Math.floor(bitPos / 8);
      const shift = 7 - (bitPos % 8);
      if (byteIdx >= raw.length) raw.push(0);
      if (bit) raw[byteIdx] |= 1 << shift;
      bitPos++;
    }
  };

  pushBits(0b0100, 4);
  pushBits(payload.length, spec.version <= 9 ? 8 : 16);
  for (const b of payload) pushBits(b, 8);
  const capBits = totalData * 8;
  pushBits(0, Math.min(4, capBits - bitPos));
  pushBits(0, (8 - (bitPos % 8)) % 8);
  let padToggle = false;
  while (raw.length < totalData) {
    raw.push(padToggle ? 0x11 : 0xec);
    padToggle = !padToggle;
  }

  const gen = rsGenerator(spec.eccPerBlock);
  const dataBlocks: number[][] = [];
  const eccBlocks: number[][] = [];
  let offset = 0;
  for (let i = 0; i < spec.blocksG1; i++) {
    const slice = raw.slice(offset, offset + spec.dataG1);
    offset += spec.dataG1;
    eccBlocks.push(rsRemainder(slice, gen));
    dataBlocks.push(slice);
  }
  for (let i = 0; i < spec.blocksG2; i++) {
    const slice = raw.slice(offset, offset + spec.dataG2);
    offset += spec.dataG2;
    eccBlocks.push(rsRemainder(slice, gen));
    dataBlocks.push(slice);
  }

  const maxLen = Math.max(spec.dataG1, spec.dataG2);
  const interleaved: number[] = [];
  for (let i = 0; i < maxLen; i++) {
    for (const blk of dataBlocks) if (i < blk.length) interleaved.push(blk[i]);
  }
  for (let i = 0; i < spec.eccPerBlock; i++) {
    for (const ecc of eccBlocks) interleaved.push(ecc[i]);
  }
  return interleaved;
}

export function encodeQrMatrix(text: string): { size: number; modules: boolean[] } | null {
  const bytes = new TextEncoder().encode(text);
  const spec = VERSIONS_M.find((v) => bytes.length <= v.maxBytes);
  if (!spec) return null;

  const size = spec.version * 4 + 17;
  const codewords = buildCodewords(bytes, spec);
  const baseModules = new Array<boolean>(size * size).fill(false);
  const isFunc = new Array<boolean>(size * size).fill(false);

  const setFunc = (x: number, y: number, dark: boolean) => {
    const idx = y * size + x;
    baseModules[idx] = dark;
    isFunc[idx] = true;
  };

  const drawFinder = (cx: number, cy: number) => {
    for (let dy = -4; dy <= 4; dy++) {
      for (let dx = -4; dx <= 4; dx++) {
        const x = cx + dx;
        const y = cy + dy;
        if (x >= 0 && y >= 0 && x < size && y < size) {
          const dist = Math.max(Math.abs(dx), Math.abs(dy));
          setFunc(x, y, dist !== 2 && dist !== 4);
        }
      }
    }
  };

  drawFinder(3, 3);
  drawFinder(size - 4, 3);
  drawFinder(3, size - 4);
  for (let i = 8; i < size - 8; i++) {
    setFunc(i, 6, i % 2 === 0);
    setFunc(6, i, i % 2 === 0);
  }

  const centers = spec.alignCenters;
  for (let i = 0; i < centers.length; i++) {
    for (let j = 0; j < centers.length; j++) {
      const corner =
        (i === 0 && j === 0) ||
        (i === 0 && j === centers.length - 1) ||
        (i === centers.length - 1 && j === 0);
      if (!corner) {
        for (let dy = -2; dy <= 2; dy++) {
          for (let dx = -2; dx <= 2; dx++) {
            const dist = Math.max(Math.abs(dx), Math.abs(dy));
            setFunc(centers[j] + dx, centers[i] + dy, dist !== 1);
          }
        }
      }
    }
  }

  for (let i = 0; i < 9; i++) {
    if (i !== 6) {
      setFunc(8, i, false);
      setFunc(i, 8, false);
    }
  }
  for (let i = 0; i < 8; i++) {
    setFunc(size - 1 - i, 8, false);
    setFunc(8, size - 1 - i, false);
  }
  setFunc(8, size - 8, true);

  if (spec.version >= 7) {
    let rem = spec.version;
    for (let i = 0; i < 12; i++) rem = (rem << 1) ^ ((rem >> 11) * 0x1f25);
    const bits = (spec.version << 12) | rem;
    for (let i = 0; i < 18; i++) {
      const dark = ((bits >> i) & 1) !== 0;
      const a = size - 11 + (i % 3);
      const b = Math.floor(i / 3);
      setFunc(a, b, dark);
      setFunc(b, a, dark);
    }
  }

  let bitIdx = 0;
  const totalBits = codewords.length * 8;
  let upward = true;
  for (let right = size - 1; right >= 1; right -= 2) {
    if (right === 6) right = 5;
    for (let step = 0; step < size; step++) {
      const y = upward ? size - 1 - step : step;
      for (let dx = 0; dx <= 1; dx++) {
        const x = right - dx;
        const idx = y * size + x;
        if (!isFunc[idx]) {
          baseModules[idx] =
            bitIdx < totalBits
              ? ((codewords[bitIdx >> 3] >> (7 - (bitIdx & 7))) & 1) !== 0
              : false;
          bitIdx++;
        }
      }
    }
    upward = !upward;
  }

  let bestScore = Infinity;
  let bestModules = baseModules;

  for (let mask = 0; mask < 8; mask++) {
    const trial = [...baseModules];
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        const idx = y * size + x;
        if (!isFunc[idx]) {
          const inv =
            mask === 0
              ? (x + y) % 2 === 0
              : mask === 1
                ? y % 2 === 0
                : mask === 2
                  ? x % 3 === 0
                  : mask === 3
                    ? (x + y) % 3 === 0
                    : mask === 4
                      ? (Math.floor(x / 3) + Math.floor(y / 2)) % 2 === 0
                      : mask === 5
                        ? ((x * y) % 2) + ((x * y) % 3) === 0
                        : mask === 6
                          ? (((x * y) % 2) + ((x * y) % 3)) % 2 === 0
                          : (((x + y) % 2) + ((x * y) % 3)) % 2 === 0;
          if (inv) trial[idx] = !trial[idx];
        }
      }
    }

    let rem = mask;
    for (let i = 0; i < 10; i++) rem = (rem << 1) ^ ((rem >> 9) * 0x537);
    const fmt = ((mask << 10) | rem) ^ 0x5412;
    const setTrial = (x: number, y: number, d: boolean) => {
      trial[y * size + x] = d;
    };
    for (let i = 0; i <= 5; i++) setTrial(8, i, ((fmt >> i) & 1) !== 0);
    setTrial(8, 7, ((fmt >> 6) & 1) !== 0);
    setTrial(8, 8, ((fmt >> 7) & 1) !== 0);
    setTrial(7, 8, ((fmt >> 8) & 1) !== 0);
    for (let i = 9; i < 15; i++) setTrial(14 - i, 8, ((fmt >> i) & 1) !== 0);
    for (let i = 0; i < 8; i++) setTrial(size - 1 - i, 8, ((fmt >> i) & 1) !== 0);
    for (let i = 8; i < 15; i++) setTrial(8, size - 15 + i, ((fmt >> i) & 1) !== 0);

    let penalty = 0;
    for (let y = 0; y < size; y++) {
      let run = 1;
      for (let x = 1; x < size; x++) {
        if (trial[y * size + x] === trial[y * size + x - 1]) {
          run++;
          if (run === 5) penalty += 3;
          else if (run > 5) penalty += 1;
        } else run = 1;
      }
    }
    for (let x = 0; x < size; x++) {
      let run = 1;
      for (let y = 1; y < size; y++) {
        if (trial[y * size + x] === trial[(y - 1) * size + x]) {
          run++;
          if (run === 5) penalty += 3;
          else if (run > 5) penalty += 1;
        } else run = 1;
      }
    }
    for (let y = 0; y < size - 1; y++) {
      for (let x = 0; x < size - 1; x++) {
        const c = trial[y * size + x];
        if (c === trial[y * size + x + 1] && c === trial[(y + 1) * size + x] && c === trial[(y + 1) * size + x + 1]) {
          penalty += 3;
        }
      }
    }
    if (penalty < bestScore) {
      bestScore = penalty;
      bestModules = trial;
    }
  }

  return { size, modules: bestModules };
}

export function renderQrSvg(text: string, pxSize = 220): string {
  const clampedPx = Math.max(64, Math.min(1024, Math.round(pxSize)));
  const encoded = encodeQrMatrix(text);
  if (!encoded) {
    return `<svg xmlns="http://www.w3.org/2000/svg" width="${clampedPx}" height="${clampedPx}" viewBox="0 0 24 24"><rect width="24" height="24" fill="#ffffff"/></svg>`;
  }
  const { size, modules } = encoded;
  const quiet = 4;
  const total = size + quiet * 2;
  let path = "";
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      if (modules[y * size + x]) {
        path += `M${x + quiet} ${y + quiet}h1v1h-1z`;
      }
    }
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${clampedPx}" height="${clampedPx}" viewBox="0 0 ${total} ${total}" shape-rendering="crispEdges" role="img" aria-label="QR code"><rect width="100%" height="100%" fill="#ffffff"/><path d="${path}" fill="#09090b"/></svg>`;
}

export function renderQrSvgDataUri(text: string, pxSize = 220): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(renderQrSvg(text, pxSize))}`;
}
