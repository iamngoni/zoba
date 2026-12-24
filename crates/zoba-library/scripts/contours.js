/**
 * Contours
 * Lines of equal height, as on a map of mountains. For the ground of a cover, a card or a dark
 * section.
 * @for script
 * @input color: color = $line or #C9CDD6  The lines
 * @input lines: number = 11 [2, 40]  How many heights there are
 * @input size: number = 170 [40, 800]  How large the hills are
 * @input thick: number = 1 [0.25, 6, 0.25]  How thick the lines are
 * @input strong: number = 5 [0, 12]  Every how many lines one is thicker. 0 for none
 * @input place: number = 0 [0, 100]  Another part of the map
 */
const { width, height, input } = zoba;
const step = Math.max(6, input.size / 16);
const [columns, rows] = [Math.ceil(width / step) + 1, Math.ceil(height / step) + 1];
const height_ = (column, row) => {
  const [x, y] = [(column * step) / input.size + input.place * 7.3, (row * step) / input.size + input.place * 3.1];
  return zoba.noise(x, y, 0.5) + 0.42 * zoba.noise(x * 2.1 + 9, y * 2.1, 4.5);
};
const heights = Array.from({ length: rows }, (_, row) => Array.from({ length: columns }, (_, column) => height_(column, row)));
const all = heights.flat();
const [least, most] = [Math.min(...all), Math.max(...all)];

// Where a line crosses the sides of each square, joined into long lines
const traced = (level) => {
  const ends = new Map();
  const add = (from, to) => {
    for (const [one, other] of [[from, to], [to, from]]) {
      if (!ends.has(one.key)) ends.set(one.key, { point: one.point, next: [] });
      ends.get(one.key).next.push(other.key);
    }
  };
  for (let row = 0; row + 1 < rows; row += 1) {
    for (let column = 0; column + 1 < columns; column += 1) {
      const corners = [heights[row][column], heights[row][column + 1], heights[row + 1][column + 1], heights[row + 1][column]];
      const part = (from, to) => (level - from) / (to - from || 1e-9);
      const sides = [
        () => ({ key: `h${row}/${column}`, point: [(column + part(corners[0], corners[1])) * step, row * step] }),
        () => ({ key: `v${row}/${column + 1}`, point: [(column + 1) * step, (row + part(corners[1], corners[2])) * step] }),
        () => ({ key: `h${row + 1}/${column}`, point: [(column + part(corners[3], corners[2])) * step, (row + 1) * step] }),
        () => ({ key: `v${row}/${column}`, point: [column * step, (row + part(corners[0], corners[3])) * step] }),
      ];
      const crossed = [0, 1, 2, 3].filter((side) => (corners[side] > level) !== (corners[(side + 1) % 4] > level)).map((side) => sides[side]());
      if (crossed.length === 2) add(crossed[0], crossed[1]);
      if (crossed.length === 4) {
        // A pass between two hills: the middle says which side goes on.
        const isHigh = (corners[0] + corners[1] + corners[2] + corners[3]) / 4 > level;
        const turn = isHigh === corners[0] > level ? 1 : 3;
        add(crossed[0], crossed[turn]);
        add(crossed[2], crossed[(turn + 2) % 4]);
      }
    }
  }
  const lines = [];
  const seen = new Set();
  const follow = (start) => {
    const points = [];
    let [key, before] = [start, null];
    while (key && !seen.has(key)) {
      seen.add(key);
      const { point, next } = ends.get(key);
      points.push(point);
      const on = next.find((other) => other !== before && !seen.has(other));
      [key, before] = [on, key];
    }
    return points;
  };
  for (const [key, { next }] of ends) if (next.length === 1 && !seen.has(key)) lines.push([follow(key), false]);
  for (const key of ends.keys()) if (!seen.has(key)) lines.push([follow(key), true]);
  return lines.filter(([points]) => points.length > 3).map(([points, isClosed]) => zoba.curve(points, isClosed)).join("");
};

return [{
  type: "frame",
  w: width,
  h: height,
  clip: true,
  children: Array.from({ length: input.lines }, (_, at) => {
    const d = traced(least + ((at + 0.5) / input.lines) * (most - least));
    const isStrong = input.strong > 0 && at % input.strong === 0;
    return d && { type: "path", d, stroke: { paint: input.color, width: input.thick * (isStrong ? 1.9 : 1), align: "center", join: "round" } };
  }).filter(Boolean),
}];
