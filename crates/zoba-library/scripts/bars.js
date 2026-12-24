/**
 * Bars
 * A bar chart, standing or lying, with one bar that can stand out from the rest. For comparing
 * things or months with each other.
 * @for script
 * @input values: numbers = [32, 48, 27, 64, 51, 72, 58]  What it shows
 * @input labels: string = "Mon, Tue, Wed, Thu, Fri, Sat, Sun"  Names of the bars, with commas between them
 * @input marked: number = 6 [0, 60]  Which bar stands out, counted from 1. 0 for none
 * @input color: color = $accent or #2F6BFF  The bars
 * @input ink: color = $ink-soft or #6B7280  Names and numbers
 * @input rule: color = $line or #E5E7EB  The lines across
 * @input ground: color = $surface or #FFFFFF  What it stands on
 * @input font: string = $font-text or "Inter"  The font of names and numbers
 * @input size: number = 12 [8, 24]  How large names and numbers are
 * @input before: string = ""  Stands before every number, such as $
 * @input after: string = ""  Stands after every number, such as %
 * @input lying: boolean = false  Bars from left to right, for long names
 * @input numbers: boolean = true  The value of each bar at its end, instead of lines across
 * @input gap: number = 0.35 [0, 0.9, 0.05]  How much of the room is between bars
 * @input radius: number = 6 [0, 40]  How round the ends are
 */
const { width, height, input } = zoba;
const { values, color, ink, rule, font, size, before, after, lying } = input;
const marked = input.marked <= values.length ? input.marked : 0;
if (values.length === 0) return [];

const said = (value) => {
  const size = Math.abs(value);
  const digits = size.toLocaleString("en-US", size >= 10000
    ? { notation: "compact", maximumFractionDigits: 1 }
    : { maximumFractionDigits: size >= 100 ? 0 : 2 });
  return `${value < 0 ? "−" : ""}${before}${digits}${after}`;
};
const text = (words, more) => ({ type: "text", text: words, font, size, lineHeight: 1.25, fill: ink, ...more });
const wide = (words) => (words ? zoba.measure(text(words)).w : 0);
const names = input.labels.split(",").map((name) => name.trim()).slice(0, values.length);
const line = size * 1.25;
const [least, most] = [Math.min(0, ...values), Math.max(0, ...values)];
const steps = zoba.ticks(least, most === least ? 1 : most, Math.max(2, Math.min(6, Math.round((lying ? width : height) / (size * 6)))));
const step = steps.length > 1 ? steps[1] - steps[0] : 1;
const reach = input.numbers ? [least, most === least ? 1 : most] : [Math.floor(least / step + 1e-9) * step, Math.ceil(most / step - 1e-9) * step];
const longest = Math.max(...values.map((value) => wide(said(value))));

// Along is where the bars stand, up is how far they reach.
const hasNames = names.some(Boolean);
const start = lying ? (hasNames ? Math.max(...names.map(wide)) + size : 0) : input.numbers ? 0 : longest + size;
const names_ = lying ? 0 : hasNames ? line + size * 0.7 : 0;
const over = input.numbers ? (lying ? longest + size * 0.7 : line + size * 0.4) : lying ? 0 : line / 2;
const under = least < 0 && input.numbers ? over : 0;
const up = lying
  ? zoba.scale(reach, [start + under, width - over])
  : zoba.scale(reach, [height - names_ - under, over]);
const room = lying ? height - (input.numbers ? 0 : line + size * 0.6) : width - start;
const each = room / values.length;
const thick = each * (1 - input.gap);
const pale = zoba.mix(input.ground, color, 0.32);
const zero = up(0);

return [
  !input.numbers && Array.from({ length: Math.round((reach[1] - reach[0]) / step) + 1 }, (_, at) => {
    const tick = Number((reach[0] + at * step).toPrecision(12));
    const own = wide(said(tick));
    if (lying) {
      return [
        { type: "rect", x: Math.round(up(tick)), y: 0, w: 1, h: room, fill: rule },
        text(said(tick), { x: Math.max(start, Math.min(width - own, up(tick) - own / 2)), y: height - line }),
      ];
    }
    return [
      { type: "rect", x: start, y: Math.round(up(tick)), w: width - start, h: 1, fill: rule },
      text(said(tick), { x: 0, y: up(tick) - line / 2, w: longest, textAlign: "right" }),
    ];
  }),
  values.map((value, at) => {
    const place = (lying ? 0 : start) + each * at + (each - thick) / 2;
    const [from, to] = [Math.min(zero, up(value)), Math.max(zero, up(value))];
    const isMarked = marked === 0 || at === marked - 1;
    const long = Math.max(to - from, 1);
    const round = Math.min(input.radius, thick / 2, long);
    // Only the end is round. The other side stands on something.
    const isBelow = value < 0;
    const corners = lying
      ? isBelow ? [round, 0, 0, round] : [0, round, round, 0]
      : isBelow ? [0, 0, round, round] : [round, round, 0, 0];
    const name = names[at];
    const number = said(value);
    const bar = lying ? { x: from, y: place, w: long, h: thick } : { x: place, y: from, w: thick, h: long };
    const strong = isMarked && marked > 0 ? { weight: 600, fill: color } : {};
    const middle = place + thick / 2;
    return [
      { type: "rect", ...bar, fill: isMarked ? color : pale, radius: corners },
      input.numbers && (lying
        ? text(number, { x: isBelow ? from - size * 0.5 - wide(number) : to + size * 0.5, y: middle - line / 2, ...strong })
        : text(number, { x: middle - wide(number) / 2, y: isBelow ? to + size * 0.3 : from - line - size * 0.3, ...strong })),
      name && (lying
        ? text(name, { x: 0, y: middle - line / 2, w: start - size, textAlign: "right" })
        : text(name, { x: middle - wide(name) / 2, y: height - line })),
    ];
  }),
  { type: "rect", ...(lying ? { x: Math.round(zero), y: 0, w: 1, h: room } : { x: start, y: Math.round(zero), w: width - start, h: 1 }), fill: least < 0 ? ink : rule },
];
