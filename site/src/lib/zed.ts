//
//  Zoba
//  zed.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The large Z that carries the headline: a line with four corners. Anybody can
// pull a corner away, and then the agent whose corner it is brings it back.
// Everything here is geometry in the drawing's own units, without a page.

export interface Point {
  readonly x: number;
  readonly y: number;
}

/** The corners, in the order the pen passes them. */
export const CORNERS = ["start", "turn", "back", "end"] as const;
export type Corner = (typeof CORNERS)[number];
export type Corners = Readonly<Record<Corner, Point>>;

/** Who looks after the Z. */
export const MENDERS = ["Claude", "Codex"] as const;
export type Mender = (typeof MENDERS)[number];

/** A line of the headline: its words, where they start on their bar, and how large they are. */
export interface Words {
  readonly text: string;
  readonly x: number;
  readonly y: number;
}

/** A Z for one kind of screen. */
export interface Shape {
  readonly w: number;
  readonly h: number;
  /** How thick the line is. */
  readonly pen: number;
  /** How far the curve goes on in the direction of a bar's end before it turns. */
  readonly lean: Point;
  readonly top: Words;
  readonly bottom: Words;
  /** How large the letters are, and how thick their strokes in letter units. */
  readonly size: number;
  readonly ink: number;
}

/** For everything wider than a phone. */
export const WIDE: Shape = {
  w: 1040,
  h: 380,
  pen: 132,
  lean: { x: 55, y: 250 },
  top: { text: "Draw with", x: 34, y: 37 },
  bottom: { text: "your agents", x: 340, y: 22 },
  size: 0.55,
  ink: 21,
};

/** For a phone. */
export const TALL: Shape = {
  w: 262,
  h: 226,
  pen: 80,
  lean: { x: 14, y: 148 },
  top: { text: "Draw with", x: 20, y: 14 },
  bottom: { text: "your agents", x: 24, y: 8 },
  size: 0.192,
  ink: 22,
};

/** Where the corners belong. */
export function home(shape: Shape): Corners {
  return {
    start: { x: 0, y: 0 },
    turn: { x: shape.w, y: 0 },
    back: { x: 0, y: shape.h },
    end: { x: shape.w, y: shape.h },
  };
}

/** The line through the corners, as an SVG path. */
export function line(shape: Shape, at: Corners): string {
  const { start, turn, back, end } = at;
  const { lean } = shape;
  const go = (x: number, y: number) => `${tidy(x)} ${tidy(y)}`;
  return [
    `M${go(start.x, start.y)}`,
    `L${go(turn.x, turn.y)}`,
    `C${go(turn.x - lean.x, turn.y + lean.y)} ${go(back.x + lean.x, back.y - lean.y)} ${go(back.x, back.y)}`,
    `L${go(end.x, end.y)}`,
  ].join(" ");
}

function tidy(value: number): number {
  return Math.round(value * 10) / 10;
}

/** How a bar lies between two corners, for the words on it. */
export function tilt(from: Point, to: Point): string {
  const angle = (Math.atan2(to.y - from.y, to.x - from.x) * 180) / Math.PI;
  return `translate(${tidy(from.x)} ${tidy(from.y)}) rotate(${tidy(angle)})`;
}

/** Whose corner it is: the upper bar is Claude's, the lower one Codex's. */
export function menderOf(corner: Corner): Mender {
  return corner === "start" || corner === "turn" ? "Claude" : "Codex";
}

/** The corner an agent waits at. */
export function restOf(mender: Mender): Corner {
  return mender === "Claude" ? "turn" : "back";
}

/** Where a corner goes that is pulled by so much. The further, the harder it gets, and it never leaves the picture. */
export function pull(shape: Shape, corner: Corner, by: Point): Point {
  const from = home(shape)[corner];
  return { x: from.x + soften(by.x, shape.w * 0.3), y: from.y + soften(by.y, shape.pen * 1.1) };
}

/** How far somebody has pulled a corner that is there: `pull` the other way round. */
export function pulled(shape: Shape, corner: Corner, at: Point): Point {
  const from = home(shape)[corner];
  return { x: harden(at.x - from.x, shape.w * 0.3), y: harden(at.y - from.y, shape.pen * 1.1) };
}

function soften(by: number, most: number): number {
  return most * Math.tanh(by / most);
}

function harden(by: number, most: number): number {
  return most * Math.atanh(Math.max(-0.999, Math.min(0.999, by / most)));
}

/** How long an agent takes to come, to bring a corner back, and to leave again, in milliseconds. */
export const COMING = 420;
export const BRINGING = 560;
export const LEAVING = 420;
export const MENDING = COMING + BRINGING + LEAVING;

/** Where the agent and the corner are at a time of its work. */
export interface Moment {
  readonly hand: Point;
  readonly corner: Point;
}

/** An agent's way: from its own corner to the one that was pulled, home with it, and back. */
export function mend(rest: Point, pulled: Point, target: Point, after: number): Moment {
  if (after < COMING) return { hand: between(rest, pulled, ease(after / COMING)), corner: pulled };
  if (after < COMING + BRINGING) {
    const at = between(pulled, target, ease((after - COMING) / BRINGING));
    return { hand: at, corner: at };
  }
  return { hand: between(target, rest, ease((after - COMING - BRINGING) / LEAVING)), corner: target };
}

/** How long Claude takes to pull its own corner a little and to bring it back, in milliseconds. */
export const TUGGING = 1_300;
/** How much of that the way there and the way back take. In between it holds still. */
const [THERE, BACK] = [0.38, 0.5];

/** Where Claude's corner is at a time of that. It moves into the drawing, so that nothing leaves the screen. */
export function tug(shape: Shape, after: number): Point {
  const from = home(shape)[restOf("Claude")];
  const part = after / TUGGING;
  const far = Math.min(ease(part / THERE), ease((1 - part) / BACK));
  return { x: from.x - far * shape.w * 0.055, y: from.y + far * shape.w * 0.06 };
}

/** Starts and ends softly. Anything outside of 0 to 1 counts as the nearer end. */
export function ease(part: number): number {
  const t = Math.min(1, Math.max(0, part));
  return t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2;
}

function between(from: Point, to: Point, part: number): Point {
  return { x: from.x + (to.x - from.x) * part, y: from.y + (to.y - from.y) * part };
}
