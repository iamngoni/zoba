/**
 * Radar
 * How something does in five to eight ways at once, as a shape. For comparing two of a kind.
 * @for script
 * @input values: numbers = [80, 62, 91, 54, 73, 68]  How it does in each way
 * @input second: numbers = []  Another one to compare it with
 * @input labels: string = "Speed, Range, Comfort, Price, Safety, Space"  The ways, with commas between them
 * @input most: number = 100  What the outermost ring stands for
 * @input rings: number = 4 [1, 10]  How many rings there are
 * @input color: color = $accent or #2F6BFF  The first shape
 * @input other: color = $second or #F2994A  The second shape
 * @input ink: color = $ink-soft or #6B7280  The names
 * @input rule: color = $line or #E5E7EB  The rings and spokes
 * @input font: string = $font-text or "Inter"  The font of the names
 * @input size: number = 12 [8, 24]  How large the names are
 */
const { width, height, input } = zoba;
const { values, second, color, other, rule, size } = input;
const count = Math.max(values.length, second.length);
if (count < 3) return [];
const names = input.labels.split(",").map((name) => name.trim());
const text = (words) => ({ type: "text", text: words, font: input.font, size, lineHeight: 1.25, fill: input.ink });
const wide = names.map((name) => (name ? zoba.measure(text(name)).w : 0));
const line = size * 1.25;
const angle = (at) => (at / count) * 2 * Math.PI - Math.PI / 2;
// As large as the names around it allow
const radius = Math.max(10, Math.min(
  height / 2 - (names.some(Boolean) ? line + size * 0.5 : 0),
  ...Array.from({ length: count }, (_, at) => {
    const across = Math.abs(Math.cos(angle(at)));
    return across < 0.1 ? Infinity : (width / 2 - (wide[at] ?? 0) - size * 0.6) / across;
  }),
));
const [x, y] = [width / 2, height / 2];
const point = (at, far) => [x + Math.cos(angle(at)) * far, y + Math.sin(angle(at)) * far];
const around = (far) => Array.from({ length: count }, (_, at) => point(at, far(at)));
const shape = (list, paint) => list.length > 2 && {
  type: "path",
  d: zoba.line(around((at) => radius * Math.min(1, Math.max(0, (list[at] ?? 0) / (input.most || 1)))), true),
  fill: zoba.fade(paint, 0.18),
  stroke: { paint, width: 2, align: "center", join: "round" },
};
const dots = (list, paint) => list.map((value, at) => {
  const [cx, cy] = point(at, radius * Math.min(1, Math.max(0, value / (input.most || 1))));
  return { type: "ellipse", x: cx - 3, y: cy - 3, w: 6, h: 6, fill: paint };
});
return [
  Array.from({ length: input.rings }, (_, at) => ({
    type: "path",
    d: zoba.line(around(() => (radius * (at + 1)) / input.rings), true),
    stroke: { paint: rule, width: 1, align: "center" },
  })),
  Array.from({ length: count }, (_, at) => ({ type: "path", d: zoba.line([[x, y], point(at, radius)]), stroke: { paint: rule, width: 1, align: "center" } })),
  shape(second, other),
  second.length > 2 && dots(second, other),
  shape(values, color),
  dots(values, color),
  names.slice(0, count).map((name, at) => {
    if (!name) return null;
    const [px, py] = point(at, radius + size * 0.6);
    const [across, up] = [Math.cos(angle(at)), Math.sin(angle(at))];
    return { ...text(name), x: px - wide[at] * (0.5 - across * 0.5), y: py - line * (0.5 - up * 0.5) };
  }),
];
