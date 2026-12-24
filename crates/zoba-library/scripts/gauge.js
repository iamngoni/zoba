/**
 * Gauge
 * How far something is, on a round scale that is open below, like on a dashboard.
 * @for script
 * @input value: number = 72 [0, 100]  Where it is
 * @input least: number = 0  Where the scale starts
 * @input most: number = 100  Where it ends
 * @input sweep: number = 270 [90, 360]  How much of the circle it takes, in degrees
 * @input thick: number = 18 [2, 80]  How thick it is
 * @input marks: number = 0 [0, 120]  How many small lines it is made of. 0 for one band
 * @input color: color = $accent or #2F6BFF  What is reached
 * @input rest: color = $line or #E5E7EB  What isn't
 * @input title: string = "72"  Large words in the middle
 * @input words: string = "of 100"  Small words below them
 * @input ink: color = $ink or #16181D  The large words
 * @input soft: color = $ink-soft or #6B7280  The small words
 * @input font: string = $font-text or "Inter"  The font of the words
 */
const { width, height, input } = zoba;
const { sweep, color, rest } = input;
const start = 90 + (360 - sweep) / 2;
// What is open below takes no room.
const below = sweep >= 360 ? 1 : Math.max(0, Math.sin((start * Math.PI) / 180));
const radius = Math.min(width / 2, height / (1 + below));
const thick = Math.min(input.thick, radius);
const [x, y] = [width / 2, (height - radius * (1 + below)) / 2 + radius];
const middle = radius - thick / 2;
const part = Math.min(1, Math.max(0, (input.value - input.least) / (input.most - input.least || 1)));
const point = (angle, from) => {
  const at = (angle * Math.PI) / 180;
  return [x + from * Math.cos(at), y + from * Math.sin(at)];
};
const band = (from, to, paint) => {
  const cap = sweep >= 360 && to - from >= 360 ? 0 : ((thick / 2 / middle) * 180) / Math.PI;
  const [first, last] = [from + cap, Math.max(from + cap + 0.01, Math.min(to - cap, from + 359.99))];
  const d = `M${point(first, middle)}A${middle} ${middle} 0 ${last - first > 180 ? 1 : 0} 1 ${point(last, middle)}`;
  return { type: "path", d, stroke: { paint, width: thick, align: "center", cap: "round" } };
};
const scale = input.marks > 1
  ? Array.from({ length: input.marks }, (_, at) => {
      const share = at / (sweep >= 360 ? input.marks : input.marks - 1);
      const angle = start + sweep * share;
      const wide = Math.max(1.5, (((sweep / 360) * 2 * Math.PI * middle) / input.marks) * 0.42);
      const d = zoba.line([point(angle, radius - thick + wide / 2), point(angle, radius - wide / 2)]);
      const isOn = part > 0 && share <= part + 1e-6;
      return { type: "path", d, stroke: { paint: isOn ? color : rest, width: wide, align: "center", cap: "round" } };
    })
  : [band(start, start + sweep, rest), part > 0 && band(start, start + sweep * part, color)];

const room = (radius - thick) * 2 * 0.78;
const text = (words, size, more) => {
  const layer = { type: "text", text: words, font: input.font, size, ...more };
  const { w } = zoba.measure(layer);
  return w > room ? { ...layer, size: (size * room) / w } : layer;
};
const lines = [
  input.title && text(input.title, radius * 0.5, { weight: 600, lineHeight: 1.05, fill: input.ink }),
  input.words && text(input.words, Math.max(9, radius * 0.15), { lineHeight: 1.3, fill: input.soft }),
].filter(Boolean).map((layer) => ({ layer, ...zoba.measure(layer) }));
const high = lines.reduce((sum, { h }) => sum + h, 0);
let top = Math.min(y - high / 2, height - high);
return [
  scale,
  lines.map(({ layer, w, h }) => {
    const placed = { ...layer, x: x - w / 2, y: top };
    top += h;
    return placed;
  }),
];
