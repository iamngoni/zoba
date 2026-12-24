/**
 * Small line
 * A line without numbers or names, as large as a word. For cards, tables and lists, beside the
 * number it belongs to.
 * @for script
 * @input values: numbers = [12, 14, 13, 17, 16, 21, 19, 24, 23, 28]  What it shows
 * @input color: color = $accent or #2F6BFF  The line
 * @input ground: color = $surface or #FFFFFF  What it stands on
 * @input thick: number = 2 [0.5, 8, 0.5]  How thick it is
 * @input curved: boolean = true  Bends instead of corners
 * @input filled: boolean = true  Colour below it
 * @input dot: boolean = true  A dot on the last value
 * @input bars: boolean = false  Small bars instead of a line
 */
const { width, height, input } = zoba;
const { values, color, thick } = input;
if (values.length < 2) return [];
const [least, most] = [Math.min(...values), Math.max(...values)];
if (input.bars) {
  const up = zoba.scale([Math.min(0, least), most], [0, height]);
  const each = width / values.length;
  const wide = each * 0.62;
  return values.map((value, at) => {
    const tall = Math.max(1, up(value));
    const isLast = at === values.length - 1;
    const fill = input.dot && !isLast ? zoba.mix(input.ground, color, 0.35) : color;
    return { type: "rect", x: each * at + (each - wide) / 2, y: height - tall, w: wide, h: tall, radius: Math.min(wide / 2, 2), fill };
  });
}
const dot = input.dot ? thick * 2.2 : thick / 2;
const x = zoba.scale([0, values.length - 1], [thick / 2, width - dot]);
const y = zoba.scale([least, most === least ? least + 1 : most], [height - dot, dot]);
const points = values.map((value, at) => [x(at), y(value)]);
const [lastX, lastY] = points[points.length - 1];
return [
  input.filled && {
    type: "path",
    d: zoba.area(points, height, input.curved),
    fill: { paint: "linear", from: [0, 0], to: [0, 1], stops: [[zoba.fade(color, 0.25), 0], [zoba.fade(color, 0), 1]] },
  },
  {
    type: "path",
    d: (input.curved ? zoba.curve : zoba.line)(points),
    stroke: { paint: color, width: thick, align: "center", cap: "round", join: "round" },
  },
  input.dot && {
    type: "ellipse",
    x: lastX - thick * 1.5,
    y: lastY - thick * 1.5,
    w: thick * 3,
    h: thick * 3,
    fill: color,
    stroke: { paint: input.ground, width: thick * 0.7, align: "outside" },
  },
];
