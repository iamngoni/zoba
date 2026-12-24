/**
 * Burst
 * Lines or bars around a middle, even or like music. For seals, posters, players and celebrations.
 * @for script
 * @input color: color = $accent or #2F6BFF  The lines
 * @input count: number = 72 [3, 360]  How many there are
 * @input inner: number = 0.42 [0, 0.95, 0.01]  Where they start, 0 being the middle and 1 the edge
 * @input thick: number = 0.45 [0.05, 1, 0.05]  How thick they are, 1 leaving no room between them
 * @input uneven: number = 0.6 [0, 1, 0.05]  How different their lengths are
 * @input kind: enum("music", "every other", "random") = "music"  How their lengths differ
 * @input round: boolean = true  Round ends
 * @input rays: boolean = false  Rays that get wider towards the edge
 */
const { width, height, input } = zoba;
const { count, uneven } = input;
const [x, y, outer] = [width / 2, height / 2, Math.min(width, height) / 2];
const inner = outer * input.inner;
const each = (2 * Math.PI) / count;
const lengths = {
  music: (at) => {
    // Goes round a circle in the hills, so that the end meets the start
    const [cx, cy] = [Math.cos(at * each) * 1.6, Math.sin(at * each) * 1.6];
    return Math.min(1, Math.max(0, 0.5 + zoba.noise(cx, cy, 2) * 0.9 + zoba.noise(cx * 5, cy * 5, 9) * 0.55));
  },
  "every other": (at) => (at % 2 === 0 ? 1 : 0),
  random: () => Math.random(),
};
const point = (angle, far) => [x + Math.cos(angle) * far, y + Math.sin(angle) * far];
const all = Array.from({ length: count }, (_, at) => {
  const angle = at * each - Math.PI / 2;
  const far = inner + (outer - inner) * (1 - uneven * (1 - lengths[input.kind](at)));
  if (input.rays) {
    const half = (each * input.thick) / 2;
    return zoba.line([point(angle - half, inner), point(angle - half, far), point(angle + half, far), point(angle + half, inner)], true);
  }
  return [angle, far];
});
if (input.rays) return [{ type: "path", d: all.join(""), fill: input.color }];
const thick = Math.max(0.5, Math.max(inner, outer * 0.12) * each * input.thick);
const cap = input.round ? thick / 2 : 0;
const d = all.map(([angle, far]) => zoba.line([point(angle, inner + cap), point(angle, Math.max(inner + cap + 0.01, far - cap))])).join("");
return [{ type: "path", d, stroke: { paint: input.color, width: thick, align: "center", cap: input.round ? "round" : "butt" } }];
