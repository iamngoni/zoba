/**
 * Flow
 * Lines that all follow the same wind, close together but never touching. For covers and quiet
 * grounds.
 * @for script
 * @input first: color = $accent or #2F6BFF  The colour at the start
 * @input last: color = $second or #F2994A  The colour at the end
 * @input gap: number = 13 [4, 60]  How far apart the lines are
 * @input size: number = 320 [60, 1600]  How large the turns are
 * @input thick: number = 1.5 [0.25, 20, 0.25]  How thick the lines are
 * @input long: number = 420 [30, 2000]  How long a line can get
 * @input place: number = 0 [0, 100]  Another wind
 */
const { width, height, input } = zoba;
const { gap, size } = input;
const step = Math.max(3, gap * 0.45);
const cell = gap;
const taken = new Map();
const near = (x, y, own, least) => {
  const [column, row] = [Math.floor(x / cell), Math.floor(y / cell)];
  for (let dy = -1; dy <= 1; dy += 1) {
    for (let dx = -1; dx <= 1; dx += 1) {
      for (const [px, py, line] of taken.get(`${column + dx}/${row + dy}`) ?? []) {
        if (line !== own && Math.hypot(px - x, py - y) < least) return true;
      }
    }
  }
  return false;
};
const wind = (x, y) => zoba.noise(x / size + input.place * 5.7, y / size, 0.3) * Math.PI * 2.2 + 0.5;
const inside = (x, y) => x > -gap && y > -gap && x < width + gap && y < height + gap;
const lines = [];
const starts = [];
for (let y = gap / 2; y < height; y += gap) for (let x = gap / 2; x < width; x += gap) starts.push([x + (Math.random() - 0.5) * gap, y + (Math.random() - 0.5) * gap]);
starts.sort(() => Math.random() - 0.5);
for (const [sx, sy] of starts) {
  if (near(sx, sy, -1, gap * 0.95)) continue;
  const id = lines.length;
  const half = (way) => {
    const points = [];
    let [x, y] = [sx, sy];
    for (let far = 0; far < input.long / 2; far += step) {
      const angle = wind(x, y);
      [x, y] = [x + Math.cos(angle) * step * way, y + Math.sin(angle) * step * way];
      if (!inside(x, y) || near(x, y, id, gap * 0.7)) break;
      points.push([x, y]);
    }
    return points;
  };
  const points = [...half(-1).reverse(), [sx, sy], ...half(1)];
  if (points.length < 4) continue;
  for (const [x, y] of points) {
    const key = `${Math.floor(x / cell)}/${Math.floor(y / cell)}`;
    if (!taken.has(key)) taken.set(key, []);
    taken.get(key).push([x, y, id]);
  }
  lines.push(points);
}
// Lines of one tone are one layer, so that there are few.
const TONES = 12;
const tones = Array.from({ length: TONES }, () => []);
for (const points of lines) {
  const [x, y] = points[Math.floor(points.length / 2)];
  const part = Math.min(1, Math.max(0, (x / width + y / height) / 2 + zoba.noise(x / size, y / size, 7) * 0.4));
  tones[Math.min(TONES - 1, Math.floor(part * TONES))].push(zoba.curve(points.filter((_, at) => at % 2 === 0 || at === points.length - 1)));
}
return [{
  type: "frame",
  w: width,
  h: height,
  clip: true,
  children: tones.map((all, at) => all.length > 0 && {
    type: "path",
    d: all.join(""),
    stroke: { paint: zoba.mix(input.first, input.last, at / (TONES - 1)), width: input.thick, align: "center", cap: "round", join: "round" },
  }).filter(Boolean),
}];
