/**
 * Confetti
 * Small pieces of paper in the air. For something that was finished, won or paid off.
 * @for script
 * @input colors: string = "accent, second, #F7C948, #6CC4A1, #EF6F6C"  Their colours: variables of the design or #RRGGBB, with commas between them
 * @input count: number = 70 [1, 500]  How many pieces there are
 * @input size: number = 12 [3, 60]  How large they are
 * @input from: enum("above", "everywhere", "middle", "corners") = "above"  Where most of them are
 * @input place: number = 0 [0, 100]  Another throw
 */
const { width, height, input } = zoba;
const spare = ["#2F6BFF", "#F2994A", "#F7C948", "#6CC4A1", "#EF6F6C"];
const colors = input.colors.split(",").map((word) => word.trim().replace(/^\$/, "")).filter(Boolean)
  .map((word, at) => zoba.value(word) ?? (/^(#|rgb|hsl|oklch)/.test(word) ? word : spare[at % spare.length]));
for (let at = 0; at < input.place; at += 1) Math.random();
const places = {
  above: () => [Math.random() * width, Math.random() ** 1.9 * height],
  everywhere: () => [Math.random() * width, Math.random() * height],
  middle: () => {
    const [angle, far] = [Math.random() * 2 * Math.PI, 0.25 + Math.random() ** 0.7 * 0.75];
    return [width / 2 + (Math.cos(angle) * far * width) / 2, height / 2 + (Math.sin(angle) * far * height) / 2];
  },
  corners: () => {
    const [across, up] = [Math.random() ** 1.7 * 0.5, Math.random() ** 0.8];
    return [Math.random() < 0.5 ? across * width : (1 - across) * width, (1 - up * (1 - across)) * height];
  },
};
return Array.from({ length: input.count }, (_, at) => {
  const [x, y] = places[input.from]();
  const own = input.size * (0.55 + Math.random() * 0.75);
  const base = { x: x - own / 2, y: y - own / 2, rotate: Math.round(Math.random() * 360) };
  const fill = colors[at % Math.max(1, colors.length)] ?? spare[0];
  const kind = Math.random();
  // Paper that turns in the air is seen from the side now and then.
  const flat = 0.3 + Math.random() * 0.6;
  if (kind < 0.5) return { type: "rect", ...base, w: own, h: own * flat, radius: own * 0.08, fill };
  if (kind < 0.72) return { type: "ellipse", ...base, w: own * 0.7, h: own * 0.7 * flat, fill };
  if (kind < 0.86) return { type: "polygon", sides: 3, ...base, w: own * 0.8, h: own * 0.8 * flat, fill };
  const [w, h] = [own * 1.7, own * 0.55];
  return { type: "path", ...base, d: `M0 ${h}C${w * 0.2} ${-h * 0.6} ${w * 0.35} ${-h * 0.6} ${w * 0.5} ${h * 0.5}S${w * 0.8} ${h * 1.6} ${w} 0`, stroke: { paint: fill, width: own * 0.2, align: "center", cap: "round" } };
});
