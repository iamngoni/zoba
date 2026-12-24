/**
 * Cloth
 * A woven or printed pattern that repeats, made of a few straight shapes. Other numbers give other
 * cloths of the same family. For borders, covers and empty places.
 * @for script
 * @input kind: number = 1 [1, 40]  Which cloth
 * @input tile: number = 72 [16, 400]  How large one repeat is
 * @input ground: color = $ink or #1B1A17  The cloth
 * @input first: color = $accent or #E2572B  The first colour
 * @input second: color = $second or #F3B33D  The second colour
 * @input third: color = $surface or #F7F1E3  The third colour
 * @input bands: boolean = true  Rows of different patterns, instead of one over all of it
 */
const { width, height, input } = zoba;
let state = Math.floor(input.kind * 104729 + 7) >>> 0;
const chance = () => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) / 16777216;
};
for (let at = 0; at < 4; at += 1) chance();
const paints = [input.first, input.second, input.third].sort(() => chance() - 0.5);
const box = (x, y, w, h) => `M${x} ${y}h${w}v${h}h${-w}Z`;
const shape = (...points) => `M${points.map((point) => point.join(" ")).join("L")}Z`;

// Each draws one tile of 12 by 12: what is in the first, second and third colour.
const PATTERNS = [
  // Arrows that point up, one in the other
  () => [shape([0, 12], [6, 2], [12, 12], [9, 12], [6, 7], [3, 12]), shape([4, 12], [6, 8.8], [8, 12]), shape([0, 0], [4, 0], [0, 6.6]) + shape([12, 0], [8, 0], [12, 6.6])],
  // Steps
  () => [box(0, 9, 12, 3) + box(2, 6, 8, 3) + box(4, 3, 4, 3), box(5, 0, 2, 3) + box(0, 0, 2, 3) + box(10, 0, 2, 3), box(5, 7, 2, 2)],
  // An eye
  () => [shape([0, 6], [6, 0], [12, 6], [6, 12]), shape([2.6, 6], [6, 2.6], [9.4, 6], [6, 9.4]), shape([4.8, 6], [6, 4.8], [7.2, 6], [6, 7.2]) + shape([0, 0], [2, 0], [0, 2]) + shape([12, 0], [10, 0], [12, 2]) + shape([0, 12], [2, 12], [0, 10]) + shape([12, 12], [10, 12], [12, 10])],
  // Checks with bars in every other one
  () => [box(0, 0, 6, 6) + box(6, 6, 6, 6), box(7, 1, 1, 4) + box(9, 1, 1, 4) + box(1, 7, 1, 4) + box(3, 7, 1, 4), box(2, 2, 2, 2) + box(8, 8, 2, 2)],
  // Triangles, tip to tip
  () => [shape([0, 0], [12, 0], [6, 6]), shape([0, 12], [12, 12], [6, 6]), shape([0, 4], [2, 6], [0, 8]) + shape([12, 4], [10, 6], [12, 8])],
  // A bent line, twice
  () => [shape([0, 5], [6, 0], [12, 5], [12, 8], [6, 3], [0, 8]), shape([0, 9.6], [6, 4.6], [12, 9.6], [12, 11.2], [6, 6.2], [0, 11.2]), box(5, 9.4, 2, 2)],
  // A comb
  () => [box(0, 0, 12, 2) + box(0, 2, 2, 6) + box(4, 2, 2, 6) + box(8, 2, 2, 6), box(0, 10, 12, 2), box(2.4, 6, 1.2, 2.8) + box(6.4, 6, 1.2, 2.8) + box(10.4, 6, 1.2, 2.8)],
  // Half circles
  () => ["M0 12A6 6 0 0 1 12 12Z", "M2.5 12A3.5 3.5 0 0 1 9.5 12Z", "M4.8 12A1.2 1.2 0 0 1 7.2 12Z" + box(0, 1, 12, 1.4)],
];
const picked = [...PATTERNS].sort(() => chance() - 0.5);
const { tile } = input;
const rows = [];
let y = 0;
for (let at = 0; y < height; at += 1) {
  const pattern = input.bands ? picked[at % 3] : picked[0];
  const tall = input.bands && at % 2 === 1 ? tile * 0.6 : tile;
  rows.push({ y, tall, parts: pattern(), turn: input.bands ? at % 3 : 0, isUpsideDown: input.bands && at % 4 === 2 });
  y += tall;
  if (input.bands) {
    rows.push({ y, line: tile * 0.07, paint: paints[at % 3] });
    y += tile * 0.16;
  }
}
const columns = Math.ceil(width / tile);
const left = (width - columns * tile) / 2;
return [{
  type: "frame",
  w: width,
  h: height,
  clip: true,
  fill: input.ground,
  children: rows.flatMap((row) => {
    if (row.line) return [{ type: "rect", x: 0, y: row.y + (tile * 0.16 - row.line) / 2, w: width, h: row.line, fill: row.paint }];
    return row.parts.map((part, at) => {
      const [sx, sy] = [tile / 12, row.tall / 12];
      let d = "";
      for (let column = 0; column < columns; column += 1) {
        // Moves every letter of the tile's path to where the tile is
        d += part.replace(/([MLA])([^MLAhvHVZ]*)|h(-?[\d.]+)|v(-?[\d.]+)/g, (_, letter, rest, across, down) => {
          if (across !== undefined) return `h${Number(across) * sx}`;
          if (down !== undefined) return `v${Number(down) * sy * (row.isUpsideDown ? -1 : 1)}`;
          const numbers = rest.trim().split(/[\s,]+/).map(Number);
          const end = numbers.slice(-2);
          const place = `${left + column * tile + end[0] * sx} ${row.y + (row.isUpsideDown ? row.tall - end[1] * sy : end[1] * sy)}`;
          if (letter !== "A") return `${letter}${place}`;
          return `A${numbers[0] * sx} ${numbers[1] * sy} 0 0 ${row.isUpsideDown ? 0 : 1} ${place}`;
        });
      }
      return { type: "path", d, fill: paints[(at + row.turn) % 3] };
    });
  }),
}];
