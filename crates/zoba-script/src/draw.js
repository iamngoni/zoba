//
//  Zoba
//  draw.js
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//
//  What a script that draws layers starts with. The same script with the same
//  inputs always draws the same thing, so chance is counted out and it is
//  always the same moment.

(host) => {
  "use strict";
  const MOMENT = Date.UTC(2026, 0, 1, 12);

  // Chance

  const hashed = (text) => {
    let hash = 2166136261;
    for (let at = 0; at < text.length; at += 1) {
      hash = Math.imul(hash ^ text.charCodeAt(at), 16777619);
    }
    return hash >>> 0;
  };
  const chances = (seed) => {
    let state = seed;
    return () => {
      state = (state + 0x6d2b79f5) | 0;
      let bits = Math.imul(state ^ (state >>> 15), 1 | state);
      bits ^= bits + Math.imul(bits ^ (bits >>> 7), 61 | bits);
      return ((bits ^ (bits >>> 14)) >>> 0) / 4294967296;
    };
  };

  // Hills between -1 and 1 that run into each other without a seam.
  const hills = (seed) => {
    const ease = (part) => part ** 3 * (part * (part * 6 - 15) + 10);
    const between = (from, to, part) => from + (to - from) * part;
    const slope = (cx, cy, cz, x, y, z) => {
      let bits = seed ^ Math.imul(cx, 0x27d4eb2d) ^ Math.imul(cy, 0x165667b1) ^ Math.imul(cz, 0x1b873593);
      bits = Math.imul(bits ^ (bits >>> 15), 0x2c1b3c6d);
      bits = Math.imul(bits ^ (bits >>> 12), 0x297a2d39);
      bits ^= bits >>> 15;
      const first = bits & 8 ? y : x;
      const second = bits & 4 ? (bits & 8 ? x : y) : z;
      return (bits & 1 ? -first : first) + (bits & 2 ? -second : second);
    };
    return (x, y = 0, z = 0) => {
      const [cx, cy, cz] = [Math.floor(x), Math.floor(y), Math.floor(z)];
      const [px, py, pz] = [x - cx, y - cy, z - cz];
      const [ex, ey, ez] = [ease(px), ease(py), ease(pz)];
      const row = (dy, dz) => between(
        slope(cx, cy + dy, cz + dz, px, py - dy, pz - dz),
        slope(cx + 1, cy + dy, cz + dz, px - 1, py - dy, pz - dz),
        ex,
      );
      return between(between(row(0, 0), row(1, 0), ey), between(row(0, 1), row(1, 1), ey), ez);
    };
  };

  // Colours, mixed the way eyes see them

  const parts = (color) => {
    let hex = /^#([0-9a-f]{3,8})$/i.exec(String(color).trim())?.[1];
    if (!hex) hex = host("color", String(color)).slice(1);
    if (hex.length < 6) hex = [...hex].map((digit) => digit + digit).join("");
    const at = (from) => (from < hex.length ? parseInt(hex.slice(from, from + 2), 16) / 255 : 1);
    return [at(0), at(2), at(4), at(6)];
  };
  const written = (channels) => {
    const digits = channels.map((channel) => Math.round(Math.min(1, Math.max(0, channel)) * 255).toString(16).padStart(2, "0"));
    if (digits[3] === "ff") digits.pop();
    return `#${digits.join("").toUpperCase()}`;
  };
  const linear = (channel) => (channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4);
  const curved = (channel) => (channel <= 0.0031308 ? channel * 12.92 : 1.055 * channel ** (1 / 2.4) - 0.055);
  const toLab = ([red, green, blue]) => {
    const [r, g, b] = [linear(red), linear(green), linear(blue)];
    const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
    const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
    const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    return [
      0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
      1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
      0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    ];
  };
  const fromLab = ([light, a, b]) => {
    const l = (light + 0.3963377774 * a + 0.2158037573 * b) ** 3;
    const m = (light - 0.1055613458 * a - 0.0638541728 * b) ** 3;
    const s = (light - 0.0894841775 * a - 1.291485548 * b) ** 3;
    return [
      curved(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
      curved(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
      curved(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s),
    ];
  };
  const mix = (from, to, part = 0.5) => {
    const [first, second] = [parts(from), parts(to)];
    const amount = Math.min(1, Math.max(0, part));
    const alpha = first[3] * (1 - amount) + second[3] * amount;
    if (alpha === 0) return "#00000000";
    // A clear colour adds nothing of its own.
    const weight = (second[3] * amount) / alpha;
    const [one, other] = [toLab(first), toLab(second)];
    return written([...fromLab(one.map((value, at) => value + (other[at] - value) * weight)), alpha]);
  };
  const fade = (color, opacity) => {
    const channels = parts(color);
    channels[3] *= opacity;
    return written(channels);
  };
  const lightness = (color) => {
    const [red, green, blue] = parts(color).map(linear);
    return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
  };
  const inkOn = (ground, dark = "#000000", light = "#FFFFFF") => {
    const contrast = (ink) => {
      const [high, low] = [lightness(ground), lightness(ink)].sort((a, b) => b - a);
      return (high + 0.05) / (low + 0.05);
    };
    return contrast(dark) >= contrast(light) ? dark : light;
  };

  // Outlines

  const short = (value) => Math.round(value * 1000) / 1000 + 0;
  const place = (point) => (Array.isArray(point) ? point : [point.x, point.y]);
  const said = (x, y) => `${short(x)} ${short(y)}`;
  const line = (points, isClosed = false) => {
    const path = points.map(place).map(([x, y], at) => `${at === 0 ? "M" : "L"}${said(x, y)}`).join("");
    return path && isClosed ? `${path}Z` : path;
  };
  const curve = (points, isClosed = false) => {
    const all = points.map(place);
    const { length } = all;
    if (length < 3) return line(points, isClosed);
    const runs = !isClosed && all.every(([x], at) => at === 0 || x > all[at - 1][0]);
    let slopes;
    if (runs) {
      // Never goes above or below the points it joins, which a chart would
      // be wrong to do.
      const steps = all.slice(1).map(([x, y], at) => (y - all[at][1]) / (x - all[at][0]));
      slopes = all.map((_, at) => {
        const [before, after] = [steps[at - 1] ?? steps[0], steps[at] ?? steps[at - 1]];
        if (before * after <= 0) return 0;
        const [left, right] = [
          at === 0 ? 1 : all[at][0] - all[at - 1][0],
          at === length - 1 ? 1 : all[at + 1][0] - all[at][0],
        ];
        return (3 * (left + right)) / ((2 * right + left) / before + (right + 2 * left) / after);
      });
    }
    const around = (at) => all[isClosed ? (at + length) % length : Math.min(length - 1, Math.max(0, at))];
    let path = `M${said(...all[0])}`;
    for (let at = 0; at < (isClosed ? length : length - 1); at += 1) {
      const [from, to] = [around(at), around(at + 1)];
      let first;
      let second;
      if (runs) {
        const third = (to[0] - from[0]) / 3;
        first = [from[0] + third, from[1] + slopes[at] * third];
        second = [to[0] - third, to[1] - slopes[at + 1] * third];
      } else {
        const [before, after] = [around(at - 1), around(at + 2)];
        first = [from[0] + (to[0] - before[0]) / 6, from[1] + (to[1] - before[1]) / 6];
        second = [to[0] - (after[0] - from[0]) / 6, to[1] - (after[1] - from[1]) / 6];
      }
      path += `C${said(...first)} ${said(...second)} ${said(...to)}`;
    }
    return isClosed ? `${path}Z` : path;
  };
  const area = (points, base, isCurved = false) => {
    if (points.length === 0) return "";
    const [first, last] = [place(points[0]), place(points[points.length - 1])];
    return `${(isCurved ? curve : line)(points)}L${said(last[0], base)}L${said(first[0], base)}Z`;
  };
  const arc = (x, y, inner, outer, start, end) => {
    const sweep = Math.min(359.999, Math.max(-359.999, end - start));
    const at = (radius, degrees) => {
      const angle = (degrees * Math.PI) / 180;
      return said(x + radius * Math.cos(angle), y + radius * Math.sin(angle));
    };
    const bend = (radius, way, to) => `A${short(radius)} ${short(radius)} 0 ${Math.abs(sweep) > 180 ? 1 : 0} ${way} ${to}`;
    const way = sweep >= 0 ? 1 : 0;
    const stop = start + sweep;
    const far = `M${at(outer, start)}${bend(outer, way, at(outer, stop))}`;
    if (inner <= 0) return `${far}L${said(x, y)}Z`;
    return `${far}L${at(inner, stop)}${bend(inner, 1 - way, at(inner, start))}Z`;
  };

  // Charts

  const scale = ([from, to], [first, last]) => (value) =>
    (to === from ? first : first + ((value - from) / (to - from)) * (last - first));
  const ticks = (least, most, count = 5) => {
    if (!(most > least) || !(count > 0)) return [least];
    const rough = (most - least) / count;
    const power = 10 ** Math.floor(Math.log10(rough));
    const step = [1, 2, 2.5, 5, 10].map((by) => by * power).find((by) => by >= rough * 0.999);
    const all = [];
    for (let at = Math.ceil(least / step - 1e-9); at * step <= most + step * 1e-9; at += 1) {
      all.push(Number((at * step).toPrecision(12)));
    }
    return all;
  };

  return (given) => {
    const seed = hashed(given.seed);
    Math.random = chances(seed);
    const Real = Date;
    class Still extends Real {
      constructor(...values) {
        if (values.length === 0) super(MOMENT);
        else super(...values);
      }

      static now() {
        return MOMENT;
      }
    }
    Object.defineProperty(Still, "name", { value: "Date" });
    globalThis.Date = Still;

    const { width, height } = given;
    const input = Object.freeze(given.input);
    globalThis.pencil = Object.freeze({ width, height, input });
    globalThis.zoba = Object.freeze({
      width,
      height,
      input,
      theme: Object.freeze(given.theme),
      noise: hills(seed),
      measure: (layer) => host("measure", layer),
      value: (name) => host("value", String(name)) ?? undefined,
      mix,
      fade,
      inkOn,
      line,
      curve,
      area,
      arc,
      scale,
      ticks,
    });
  };
}
