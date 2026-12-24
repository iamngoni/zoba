/**
 * Points
 * A cloud of points between two scales, to show whether two things go together. A third number
 * can make them larger.
 * @for script
 * @input across: numbers = [12, 18, 22, 25, 31, 34, 38, 41, 47, 52, 55, 61, 66, 72]  Where each point is from left to right
 * @input up: numbers = [18, 24, 21, 33, 30, 42, 38, 51, 47, 58, 66, 61, 74, 82]  How high it is
 * @input sizes: numbers = []  How large it is. Empty for all the same
 * @input color: color = $accent or #2F6BFF  The points
 * @input ink: color = $ink-soft or #6B7280  Names and numbers
 * @input rule: color = $line or #E5E7EB  The lines
 * @input name: string = ""  What the scale below is about
 * @input side: string = ""  What the scale at the left is about, above it
 * @input dot: number = 9 [2, 60]  How large a point is, or the largest
 * @input trend: boolean = false  A line through the middle of the cloud
 * @input font: string = $font-text or "Inter"  The font of names and numbers
 * @input size: number = 12 [8, 24]  How large names and numbers are
 */
const { width, height, input } = zoba;
const { across, up, sizes, color, rule, dot, size } = input;
const count = Math.min(across.length, up.length);
if (count === 0) return [];
const text = (words, more) => ({ type: "text", text: words, font: input.font, size, lineHeight: 1.25, fill: input.ink, ...more });
const said = (value) => (Math.abs(value) >= 10000 ? value.toLocaleString("en-US", { notation: "compact" }) : value.toLocaleString("en-US"));
const wide = (words) => zoba.measure(text(words)).w;
const round = (list, steps) => {
  const [least, most] = [Math.min(...list), Math.max(...list)];
  const [first, next = first + 1] = zoba.ticks(least, most === least ? least + 1 : most, steps);
  const step = next - first;
  const [low, high] = [Math.floor(least / step + 1e-9) * step, Math.ceil(most / step - 1e-9) * step];
  return Array.from({ length: Math.max(2, Math.round((high - low) / step) + 1) }, (_, at) => Number((low + at * step).toPrecision(12)));
};
const line = size * 1.25;
const [downTicks, acrossTicks] = [round(up.slice(0, count), Math.max(2, Math.round(height / (size * 5)))), round(across.slice(0, count), Math.max(2, Math.round(width / (size * 8))))];
const left = Math.max(...downTicks.map((tick) => wide(said(tick)))) + size;
const top = (input.side ? line + size * 0.6 : 0) + line / 2;
const bottom = height - line - size * 0.6 - (input.name ? line + size * 0.3 : 0);
const right = width - wide(said(acrossTicks[acrossTicks.length - 1])) / 2;
const x = zoba.scale([acrossTicks[0], acrossTicks[acrossTicks.length - 1]], [left, right]);
const y = zoba.scale([downTicks[0], downTicks[downTicks.length - 1]], [bottom, top]);
const biggest = Math.max(1, ...sizes);
// The line that is nearest to all points together
const mean = (list) => list.slice(0, count).reduce((sum, value) => sum + value, 0) / count;
const [mx, my] = [mean(across), mean(up)];
const spread = across.slice(0, count).reduce((sum, value) => sum + (value - mx) ** 2, 0) || 1;
const slope = across.slice(0, count).reduce((sum, value, at) => sum + (value - mx) * (up[at] - my), 0) / spread;
const [from, to] = [Math.min(...across.slice(0, count)), Math.max(...across.slice(0, count))];
return [
  input.side && text(input.side, { x: 0, y: 0 }),
  downTicks.map((tick) => [
    { type: "rect", x: left, y: Math.round(y(tick)), w: width - left, h: 1, fill: rule },
    text(said(tick), { x: 0, y: y(tick) - line / 2, w: left - size, textAlign: "right" }),
  ]),
  acrossTicks.map((tick) => text(said(tick), { x: x(tick) - wide(said(tick)) / 2, y: bottom + size * 0.6 })),
  input.name && text(input.name, { x: left + (width - left - wide(input.name)) / 2, y: height - line }),
  input.trend && {
    type: "path",
    d: zoba.line([[x(from), y(my + slope * (from - mx))], [x(to), y(my + slope * (to - mx))]]),
    stroke: { paint: color, width: 1.5, align: "center", dash: [5, 5], cap: "round" },
  },
  Array.from({ length: count }, (_, at) => {
    // The area says how much it is, not the width.
    const own = sizes.length > 0 ? Math.max(3, dot * Math.sqrt(Math.max(0, sizes[at] ?? 0) / biggest)) : dot;
    return { type: "ellipse", x: x(across[at]) - own / 2, y: y(up[at]) - own / 2, w: own, h: own, fill: zoba.fade(color, sizes.length > 0 ? 0.45 : 0.75), stroke: { paint: color, width: 1, align: "inside" } };
  }),
];
