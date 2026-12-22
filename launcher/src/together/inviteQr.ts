// QR version 4-L, byte mode, for Sonora's fixed-length room invite URL.
// The complete code stays on the device, including the room secret.
const SIZE = 33;
const DATA_WORDS = 80;
const CHECK_WORDS = 20;

function multiply(a: number, b: number) {
  let result = 0;
  while (b) {
    if (b & 1) result ^= a;
    b >>>= 1;
    a = (a << 1) ^ (a & 128 ? 0x11d : 0);
  }
  return result;
}

function codewords(text: string) {
  const bytes = new TextEncoder().encode(text);
  if (bytes.length > 78) throw new Error("Room invite is too long for its QR code");
  const bits: number[] = [];
  const append = (value: number, count: number) => {
    for (let i = count - 1; i >= 0; i--) bits.push((value >>> i) & 1);
  };
  append(4, 4);
  append(bytes.length, 8);
  for (const byte of bytes) append(byte, 8);
  append(0, Math.min(4, DATA_WORDS * 8 - bits.length));
  while (bits.length % 8) bits.push(0);
  const data: number[] = [];
  for (let i = 0; i < bits.length; i += 8) data.push(bits.slice(i, i + 8).reduce((sum, bit) => (sum << 1) | bit, 0));
  for (let pad = 0; data.length < DATA_WORDS; pad++) data.push(pad % 2 ? 0x11 : 0xec);
  let generator = [1];
  let root = 1;
  for (let i = 0; i < CHECK_WORDS; i++) {
    const next = new Array<number>(generator.length + 1).fill(0);
    generator.forEach((coefficient, j) => { next[j] ^= coefficient; next[j + 1] ^= multiply(coefficient, root); });
    generator = next;
    root = multiply(root, 2);
  }
  const check = [...data, ...new Array<number>(CHECK_WORDS).fill(0)];
  for (let i = 0; i < DATA_WORDS; i++) {
    const factor = check[i];
    generator.forEach((coefficient, j) => { check[i + j] ^= multiply(coefficient, factor); });
  }
  return [...data, ...check.slice(DATA_WORDS)];
}

export function inviteQr(text: string): boolean[][] {
  const words = codewords(text);
  const modules = Array.from({length:SIZE}, () => new Array<boolean | null>(SIZE).fill(null));
  const put = (x: number, y: number, dark: boolean) => {
    if (x >= 0 && y >= 0 && x < SIZE && y < SIZE) modules[y][x] = dark;
  };
  for (let i = 0; i < SIZE; i++) { put(6, i, i % 2 === 0); put(i, 6, i % 2 === 0); }
  for (const [cx, cy] of [[3,3], [SIZE-4,3], [3,SIZE-4]]) {
    for (let dy = -4; dy <= 4; dy++) for (let dx = -4; dx <= 4; dx++) {
      const distance = Math.max(Math.abs(dx),Math.abs(dy));
      put(cx+dx,cy+dy,distance !== 2 && distance !== 4);
    }
  }
  for (let y = -2; y <= 2; y++) for (let x = -2; x <= 2; x++) put(26+x,26+y,Math.max(Math.abs(x),Math.abs(y)) !== 1);
  // Error correction L, mask 0. The fixed BCH-protected format value is 0x77c4.
  const format = (bit: number) => Boolean((0x77c4 >>> bit) & 1);
  for (let i = 0; i < 6; i++) put(8,i,format(i));
  put(8,7,format(6)); put(8,8,format(7)); put(7,8,format(8));
  for (let i = 9; i < 15; i++) put(14-i,8,format(i));
  for (let i = 0; i < 8; i++) put(SIZE-1-i,8,format(i));
  for (let i = 8; i < 15; i++) put(8,SIZE-15+i,format(i));
  put(8,SIZE-8,true);

  let bit = 0;
  for (let right = SIZE - 1; right >= 1; right -= 2) {
    if (right === 6) right = 5;
    const upward = ((right + 1) & 2) === 0;
    for (let v = 0; v < SIZE; v++) {
      const y = upward ? SIZE - 1 - v : v;
      for (let column = 0; column < 2; column++) {
        const x = right - column;
        if (modules[y][x] !== null) continue;
        const dark = bit < words.length * 8 && Boolean((words[bit >>> 3] >>> (7 - (bit & 7))) & 1);
        put(x,y,dark !== ((x + y) % 2 === 0));
        bit++;
      }
    }
  }
  return modules.map(row => row.map(Boolean));
}
