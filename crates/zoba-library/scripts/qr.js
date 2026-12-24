/**
 * QR code
 * A code that phones read, from any address or text of up to 200 letters. It works, so test it
 * with a phone. Keep it dark on light, at least 100 wide.
 * @for script
 * @input words: string = "https://example.com"  What the phone gets
 * @input color: color = #111111  The dark squares
 * @input ground: color = #FFFFFF  What they stand on
 * @input margin: number = 4 [0, 8]  Room around it, in squares. Phones want 4, unless what is behind it is as light
 * @input round: number = 0.3 [0, 0.5, 0.05]  How round the squares are
 * @input dots: boolean = false  Dots instead of squares that join
 */
const { width, height, input } = zoba;

// The words as bytes, the way phones expect them
const bytes = [];
for (const letter of input.words) {
  const code = letter.codePointAt(0);
  if (code < 0x80) bytes.push(code);
  else if (code < 0x800) bytes.push(0xc0 | (code >> 6), 0x80 | (code & 63));
  else if (code < 0x10000) bytes.push(0xe0 | (code >> 12), 0x80 | ((code >> 6) & 63), 0x80 | (code & 63));
  else bytes.push(0xf0 | (code >> 18), 0x80 | ((code >> 12) & 63), 0x80 | ((code >> 6) & 63), 0x80 | (code & 63));
}

// For each size: how many bytes repair it, in each block, and the blocks of
// each length. All of it for the middle grade, which stands 15% damage.
const SIZES = [
  null,
  [10, [[1, 16]]], [16, [[1, 28]]], [26, [[1, 44]]], [18, [[2, 32]]], [24, [[2, 43]]],
  [16, [[4, 27]]], [18, [[4, 31]]], [22, [[2, 38], [2, 39]]], [22, [[3, 36], [2, 37]]], [26, [[4, 43], [1, 44]]],
];
const MARKS = [[], [], [6, 18], [6, 22], [6, 26], [6, 30], [6, 34], [6, 22, 38], [6, 24, 42], [6, 26, 46], [6, 28, 50]];
const holds = (version) => SIZES[version][1].reduce((sum, [count, long]) => sum + count * long, 0);
const version = SIZES.findIndex((size, at) => size && holds(at) >= bytes.length + (at < 10 ? 2 : 3));
if (version < 0) throw new Error(`That is ${bytes.length} letters, and this code holds ${holds(10) - 3}`);
const [repair, blocks] = SIZES[version];
const side = version * 4 + 17;

// What it says, filled up to the end
const bits = [];
const put = (value, count) => { for (let at = count - 1; at >= 0; at -= 1) bits.push((value >> at) & 1); };
put(4, 4);
put(bytes.length, version < 10 ? 8 : 16);
bytes.forEach((byte) => put(byte, 8));
put(0, Math.min(4, holds(version) * 8 - bits.length));
while (bits.length % 8 > 0) bits.push(0);
const words = [];
for (let at = 0; at < bits.length; at += 8) words.push(bits.slice(at, at + 8).reduce((sum, bit) => sum * 2 + bit, 0));
for (let pad = 0xec; words.length < holds(version); pad ^= 0xec ^ 0x11) words.push(pad);

// Reed and Solomon's bytes, with which a phone repairs what it can't see
const times = (one, other) => {
  let product = 0;
  for (let at = 7; at >= 0; at -= 1) {
    product = (product << 1) ^ ((product >> 7) * 0x11d);
    product ^= ((other >> at) & 1) * one;
  }
  return product;
};
const divisor = Array(repair).fill(0);
divisor[repair - 1] = 1;
let root = 1;
for (let at = 0; at < repair; at += 1) {
  for (let next = 0; next < repair; next += 1) {
    divisor[next] = times(divisor[next], root);
    if (next + 1 < repair) divisor[next] ^= divisor[next + 1];
  }
  root = times(root, 2);
}
const repaired = (block) => {
  const rest = Array(repair).fill(0);
  for (const word of block) {
    const factor = word ^ rest.shift();
    rest.push(0);
    divisor.forEach((value, at) => { rest[at] ^= times(value, factor); });
  }
  return rest;
};
const parts = [];
let taken = 0;
for (const [count, long] of blocks) {
  for (let at = 0; at < count; at += 1) {
    const block = words.slice(taken, taken + long);
    taken += long;
    parts.push({ block, rest: repaired(block) });
  }
}
const stream = [];
const longest = Math.max(...parts.map(({ block }) => block.length));
for (let at = 0; at < longest; at += 1) parts.forEach(({ block }) => { if (at < block.length) stream.push(block[at]); });
for (let at = 0; at < repair; at += 1) parts.forEach(({ rest }) => stream.push(rest[at]));

// Everything that isn't data
const grid = Array.from({ length: side }, () => Array(side).fill(null));
const fixed = Array.from({ length: side }, () => Array(side).fill(false));
const set = (x, y, isDark) => {
  if (x < 0 || y < 0 || x >= side || y >= side) return;
  grid[y][x] = isDark;
  fixed[y][x] = true;
};
for (let at = 0; at < side; at += 1) {
  set(6, at, at % 2 === 0);
  set(at, 6, at % 2 === 0);
}
const eyes = [[3, 3], [side - 4, 3], [3, side - 4]];
for (const [cx, cy] of eyes) {
  for (let dy = -4; dy <= 4; dy += 1) {
    for (let dx = -4; dx <= 4; dx += 1) {
      const far = Math.max(Math.abs(dx), Math.abs(dy));
      set(cx + dx, cy + dy, far !== 2 && far !== 4);
    }
  }
}
const marks = MARKS[version];
marks.forEach((cy, row) => marks.forEach((cx, column) => {
  const isEye = (row === 0 && column === 0) || (row === 0 && column === marks.length - 1) || (row === marks.length - 1 && column === 0);
  if (isEye) return;
  for (let dy = -2; dy <= 2; dy += 1) for (let dx = -2; dx <= 2; dx += 1) set(cx + dx, cy + dy, Math.max(Math.abs(dx), Math.abs(dy)) !== 1);
}));
const format = (mask) => {
  // The middle grade is 0.
  let rest = mask;
  for (let at = 0; at < 10; at += 1) rest = (rest << 1) ^ ((rest >> 9) * 0x537);
  const all = ((mask << 10) | rest) ^ 0x5412;
  const bit = (at) => ((all >> at) & 1) === 1;
  for (let at = 0; at <= 5; at += 1) set(8, at, bit(at));
  set(8, 7, bit(6));
  set(8, 8, bit(7));
  set(7, 8, bit(8));
  for (let at = 9; at < 15; at += 1) set(14 - at, 8, bit(at));
  for (let at = 0; at < 8; at += 1) set(side - 1 - at, 8, bit(at));
  for (let at = 8; at < 15; at += 1) set(8, side - 15 + at, bit(at));
  set(8, side - 8, true);
};
format(0);
if (version >= 7) {
  let rest = version;
  for (let at = 0; at < 12; at += 1) rest = (rest << 1) ^ ((rest >> 11) * 0x1f25);
  const all = (version << 12) | rest;
  for (let at = 0; at < 18; at += 1) {
    const isDark = ((all >> at) & 1) === 1;
    const [far, near] = [side - 11 + (at % 3), Math.floor(at / 3)];
    set(far, near, isDark);
    set(near, far, isDark);
  }
}

// The data goes up and down in pairs of columns, from the right.
let next = 0;
for (let right = side - 1; right >= 1; right -= 2) {
  if (right === 6) right = 5;
  for (let step = 0; step < side; step += 1) {
    for (let of = 0; of < 2; of += 1) {
      const x = right - of;
      const y = ((right + 1) & 2) === 0 ? side - 1 - step : step;
      if (!fixed[y][x]) {
        grid[y][x] = next < stream.length * 8 && ((stream[next >> 3] >> (7 - (next & 7))) & 1) === 1;
        next += 1;
      }
    }
  }
}

// One of eight patterns goes over it: the one with the fewest confusing places
const MASKS = [
  (x, y) => (x + y) % 2, (x, y) => y % 2, (x) => x % 3, (x, y) => (x + y) % 3,
  (x, y) => (Math.floor(x / 3) + Math.floor(y / 2)) % 2, (x, y) => ((x * y) % 2) + ((x * y) % 3),
  (x, y) => (((x * y) % 2) + ((x * y) % 3)) % 2, (x, y) => (((x + y) % 2) + ((x * y) % 3)) % 2,
];
const flip = (mask) => {
  for (let y = 0; y < side; y += 1) for (let x = 0; x < side; x += 1) if (!fixed[y][x] && MASKS[mask](x, y) === 0) grid[y][x] = !grid[y][x];
};
const confusing = () => {
  let sum = 0;
  const lines = [grid, grid.map((_, x) => grid.map((row) => row[x]))];
  for (const all of lines) {
    for (const row of all) {
      let run = 1;
      for (let at = 1; at <= side; at += 1) {
        if (at < side && row[at] === row[at - 1]) run += 1;
        else {
          if (run >= 5) sum += run - 2;
          run = 1;
        }
      }
      const said = row.map((isDark) => (isDark ? 1 : 0)).join("");
      for (let at = 0; at + 11 <= side; at += 1) {
        const part = said.slice(at, at + 11);
        if (part === "10111010000" || part === "00001011101") sum += 40;
      }
    }
  }
  let dark = 0;
  for (let y = 0; y < side; y += 1) {
    for (let x = 0; x < side; x += 1) {
      if (grid[y][x]) dark += 1;
      if (x > 0 && y > 0 && grid[y][x] === grid[y - 1][x] && grid[y][x] === grid[y][x - 1] && grid[y][x] === grid[y - 1][x - 1]) sum += 3;
    }
  }
  return sum + Math.floor(Math.abs((dark * 20) / (side * side) - 10)) * 10;
};
let [best, least] = [0, Infinity];
for (let mask = 0; mask < 8; mask += 1) {
  flip(mask);
  format(mask);
  const sum = confusing();
  if (sum < least) [best, least] = [mask, sum];
  flip(mask);
}
flip(best);
format(best);

// Drawn as one path, so that nothing shows between two squares
const cell = Math.min(width, height) / (side + input.margin * 2);
const [left, top] = [(width - cell * side) / 2, (height - cell * side) / 2];
const isEye = (x, y) => eyes.some(([cx, cy]) => Math.abs(x - cx) <= 3 && Math.abs(y - cy) <= 3);
const at = (value) => Math.round(value * 1000) / 1000;
const box = (x, y, w, h, corners) => {
  const [a, b, c, d] = corners.map(at);
  const [l, t, r, u] = [x, y, x + w, y + h].map(at);
  return `M${at(l + a)} ${t}H${at(r - b)}${b ? `A${b} ${b} 0 0 1 ${r} ${at(t + b)}` : ""}V${at(u - c)}${c ? `A${c} ${c} 0 0 1 ${at(r - c)} ${u}` : ""}H${at(l + d)}${d ? `A${d} ${d} 0 0 1 ${l} ${at(u - d)}` : ""}V${at(t + a)}${a ? `A${a} ${a} 0 0 1 ${at(l + a)} ${t}` : ""}Z`;
};
const round = cell * Math.min(0.5, Math.max(0, input.round));
let squares = "";
for (let y = 0; y < side; y += 1) {
  for (let x = 0; x < side; x += 1) {
    if (!grid[y][x] || isEye(x, y)) continue;
    const [px, py] = [left + x * cell, top + y * cell];
    if (input.dots) {
      const inset = cell * 0.06;
      squares += box(px + inset, py + inset, cell - inset * 2, cell - inset * 2, Array(4).fill((cell - inset * 2) / 2));
      continue;
    }
    // A corner is round where nothing beside it goes on.
    const dark = (dx, dy) => grid[y + dy]?.[x + dx] === true && !isEye(x + dx, y + dy);
    const [up, right, down, back] = [dark(0, -1), dark(1, 0), dark(0, 1), dark(-1, 0)];
    squares += box(px, py, cell, cell, [up || back ? 0 : round, up || right ? 0 : round, down || right ? 0 : round, down || back ? 0 : round]);
  }
}
return [
  { type: "rect", x: left - cell * input.margin, y: top - cell * input.margin, w: cell * (side + input.margin * 2), h: cell * (side + input.margin * 2), fill: input.ground },
  { type: "path", name: "Squares", d: squares, fill: input.color },
  eyes.map(([cx, cy]) => {
    const [px, py] = [left + (cx - 3) * cell, top + (cy - 3) * cell];
    return [
      { type: "rect", name: "Eye", x: px, y: py, w: cell * 7, h: cell * 7, radius: round * 4, stroke: { paint: input.color, width: cell, align: "inside" } },
      { type: "rect", name: "Pupil", x: px + cell * 2, y: py + cell * 2, w: cell * 3, h: cell * 3, radius: round * 2, fill: input.color },
    ];
  }),
];
