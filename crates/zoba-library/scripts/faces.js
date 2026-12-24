/**
 * Faces
 * Friendly faces made of a few shapes, the same one for the same name every time. For people who
 * have no picture yet.
 * @for script
 * @input name: string = "Tariro"  Whose face it is. Several names with commas between them stand in a row
 * @input overlap: number = 0 [-0.5, 0.5, 0.05]  How much they cover each other. Below 0 there is room between them
 * @input square: boolean = false  On a rounded square instead of a circle
 * @input ring: color = $surface or #FFFFFF  A ring around each, seen where they cover each other
 */
const { width, height, input } = zoba;
const names = input.name.split(",").map((name) => name.trim()).filter(Boolean);
if (names.length === 0) return [];
const GROUNDS = ["#F6C177", "#9CCFD8", "#EBBCBA", "#B8E0B0", "#C4A7E7", "#F2A7A0", "#A8C7FA", "#F3D98B", "#8FD3BD", "#D7B8F3"];
const SKINS = ["#5B3A29", "#7A4B32", "#99623F", "#B97C52", "#D79B6E", "#EDB98A", "#F6D0AE"];
const HAIRS = ["#1C1514", "#2E211C", "#46302A", "#6B4632", "#A5673F", "#D9A05B", "#8C8F96"];
const step = 1 - input.overlap;
const side = Math.min(height, width / (1 + (names.length - 1) * step));
const left = (width - side * (1 + (names.length - 1) * step)) / 2;
const top = (height - side) / 2;
return names.map((name, at) => {
  let state = 2166136261;
  for (const letter of name.toLowerCase()) state = Math.imul(state ^ letter.codePointAt(0), 16777619) >>> 0;
  const pick = (list) => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return list[Math.floor(((state >>> 8) / 16777216) * list.length)];
  };
  const ground = pick(GROUNDS);
  const [skin, hair, cut, mouth, extra, shirt] = [pick(SKINS), pick(HAIRS), pick([0, 1, 2, 3, 4, 5]), pick([0, 1, 2]), pick(["", "", "", "glasses", "glasses", "earrings"]), pick(GROUNDS.filter((one) => one !== ground))];
  const line = zoba.mix(skin, "#1A0F0A", 0.72);
  const shade = zoba.mix(skin, "#1A0F0A", 0.16);
  const u = side / 100;
  const oval = (cx, cy, rx, ry, fill, more) => ({ type: "ellipse", x: (cx - rx) * u, y: (cy - ry) * u, w: rx * 2 * u, h: ry * 2 * u, fill, ...more });
  const stroke = (d, wide, paint = line) => ({ type: "path", d: d.replace(/-?[\d.]+/g, (number) => Number(number) * u), stroke: { paint, width: wide * u, align: "center", cap: "round", join: "round" } });
  const blob = (d, fill) => ({ type: "path", d: d.replace(/-?[\d.]+/g, (number) => Number(number) * u), fill });
  const behind = [
    null,
    oval(50, 45, 33, 33, hair),
    [oval(50, 44, 27, 27, hair), blob("M23 44L23 78C23 82 30 82 32 80L32 44ZM77 44L77 78C77 82 70 82 68 80L68 44Z", hair)],
    null,
    [oval(28, 24, 10, 10, hair), oval(72, 24, 10, 10, hair)],
    null,
  ][cut];
  const front = [
    blob("M27 46C26 24 38 19 50 19C62 19 74 24 73 46C70 36 64 32 50 32C36 32 30 36 27 46Z", hair),
    blob("M29 42C30 28 40 25 50 25C60 25 70 28 71 42C64 34 58 33 50 33C42 33 36 34 29 42Z", hair),
    blob("M27 48C26 26 36 21 50 21C64 21 74 26 73 48C70 38 62 36 52 27C46 36 34 38 27 48Z", hair),
    blob("M29 38C31 26 39 22 50 22C61 22 69 26 71 38C64 31 58 30 50 30C42 30 36 31 29 38Z", hair),
    blob("M27 45C27 27 38 20 50 20C62 20 73 27 73 45C69 35 62 31 50 31C38 31 31 35 27 45Z", hair),
    null,
  ][cut];
  return {
    type: "frame",
    name,
    x: left + at * side * step,
    y: top,
    w: side,
    h: side,
    clip: true,
    radius: input.square ? side * 0.24 : side / 2,
    fill: ground,
    stroke: input.overlap > 0 ? { paint: input.ring, width: Math.max(1.5, side * 0.045), align: "outside" } : undefined,
    children: [
      behind,
      blob("M14 104C14 84 30 78 50 78C70 78 86 84 86 104Z", shirt),
      blob("M42 66L58 66L58 79C58 86 42 86 42 79Z", shade),
      oval(27.5, 52, 5, 6, skin),
      oval(72.5, 52, 5, 6, skin),
      { type: "rect", x: 28 * u, y: 24 * u, w: 44 * u, h: 52 * u, radius: 22 * u, fill: skin },
      front,
      oval(41, 51, 2.4, 2.9, line),
      oval(59, 51, 2.4, 2.9, line),
      stroke("M37 44.5C39 43 43 43 45 44.2M55 44.2C57 43 61 43 63 44.5", 1.7),
      stroke("M50 53L48.4 58.5L51 58.5", 1.5, shade),
      mouth === 0 && stroke("M43 64C46 67.5 54 67.5 57 64", 2),
      mouth === 1 && blob("M42 63L58 63C57 70.5 43 70.5 42 63Z", line),
      mouth === 2 && stroke("M44 65.5C47 66.5 52 66.5 56 64", 2),
      extra === "glasses" && [
        { type: "ellipse", x: 33.5 * u, y: 44 * u, w: 14.5 * u, h: 14.5 * u, stroke: { paint: line, width: 1.7 * u, align: "inside" } },
        { type: "ellipse", x: 52 * u, y: 44 * u, w: 14.5 * u, h: 14.5 * u, stroke: { paint: line, width: 1.7 * u, align: "inside" } },
        stroke("M48 50C49 49 51 49 52 50", 1.7),
      ],
      extra === "earrings" && [oval(27, 60, 2, 2, "#F3C94B"), oval(73, 60, 2, 2, "#F3C94B")],
    ].flat().filter(Boolean),
  };
});
