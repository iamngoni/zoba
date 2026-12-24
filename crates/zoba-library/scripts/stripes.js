/**
 * Stripes
 * Bands of colour side by side that turn a corner together, like on a cassette, a van or a
 * tracksuit.
 * @for script
 * @input colors: string = "#F2542D, #F5A623, #F7D774, #2A9D8F"  Their colours: variables of the design or #RRGGBB, with commas between them
 * @input thick: number = 18 [1, 120]  How wide a band is
 * @input gap: number = 0 [0, 60]  How much room is between two
 * @input turn: enum("corner", "step", "loop", "wave", "straight") = "corner"  What they do
 * @input round: number = 0.6 [0, 1, 0.05]  How round the turns are
 * @input flip: boolean = false  Seen in a mirror
 */
const { width, height, input } = zoba;
const { thick, gap } = input;
const colors = input.colors.split(",").map((word) => word.trim()).filter(Boolean).map((word) => zoba.value(word.replace(/^\$/, "")) ?? word);
const count = colors.length;
const whole = count * thick + (count - 1) * gap;
const over = whole;
const half = whole / 2;
// The middle of all bands. Each keeps its distance from it.
const ways = {
  straight: [[-over, height / 2], [width + over, height / 2]],
  corner: [[-over, height - half], [width - half, height - half], [width - half, -over]],
  step: [[-over, height - half], [width * 0.5, height - half], [width * 0.5, half], [width + over, half]],
  loop: [[-over, height - half], [width - half, height - half], [width - half, half], [half + whole, half], [half + whole, height + over]],
  wave: [[-over, height * 0.75], [width * 0.3, height * 0.75], [width * 0.3, height * 0.25], [width * 0.7, height * 0.25], [width * 0.7, height * 0.75], [width + over, height * 0.75]],
};
const way = ways[input.turn];
const unit = ([x, y]) => {
  const long = Math.hypot(x, y) || 1;
  return [x / long, y / long];
};
const legs = way.slice(1).map(([x, y], at) => unit([x - way[at][0], y - way[at][1]]));
const shortest = Math.min(...way.slice(1).map(([x, y], at) => Math.hypot(x - way[at][0], y - way[at][1])));
const band = (off) => {
  // Every corner moves out along both sides.
  const corners = way.map(([x, y], at) => {
    const [before, after] = [legs[at - 1] ?? legs[at], legs[at] ?? legs[at - 1]];
    const isTurn = before[0] !== after[0] || before[1] !== after[1];
    return [x + off * (isTurn ? before[1] + after[1] : after[1]), y - off * (isTurn ? before[0] + after[0] : after[0])];
  });
  let d = `M${corners[0]}`;
  for (let at = 1; at + 1 < corners.length; at += 1) {
    const [x, y] = corners[at];
    const [before, after] = [legs[at - 1], legs[at]];
    const side = before[0] * after[1] - before[1] * after[0];
    const middle = half + input.round * Math.max(0, shortest / 2 - half);
    const radius = Math.max(0, middle + side * off);
    d += `L${x - before[0] * radius} ${y - before[1] * radius}A${radius} ${radius} 0 0 ${side > 0 ? 1 : 0} ${x + after[0] * radius} ${y + after[1] * radius}`;
  }
  return `${d}L${corners[corners.length - 1]}`;
};
return [{
  type: "frame",
  w: width,
  h: height,
  clip: true,
  ...(input.flip ? { flip: "x" } : {}),
  children: colors.map((paint, at) => ({
    type: "path",
    d: band(half - thick / 2 - at * (thick + gap)),
    stroke: { paint, width: thick + (gap === 0 ? 0.4 : 0), align: "center", join: "round" },
  })),
}];
