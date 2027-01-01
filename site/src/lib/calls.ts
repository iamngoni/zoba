//
//  Zoba
//  calls.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// How Claude answered the comment on the poster: what it sent to Zoba and what
// came back, word for word, from the log of 25 December 2026. And the tools
// Zoba has for agents, which are listed in crates/zoba-mcp.

/** One call of a tool. */
export interface Call {
  readonly tool: string;
  /** What the call was for, as the history has it. */
  readonly what?: string;
  /** What was sent with it. */
  readonly sent: string;
  readonly answer: string;
  /** Whether a picture of the poster came back too. */
  readonly hasPicture?: boolean;
}

/** One stop of the story, with the poster as it was after it. */
export interface Stop {
  readonly version: number;
  readonly title: string;
  readonly calls: readonly Call[];
}

const PICTURE = 'frame "Poster" (nqdvyplr): 620×874 at 964,0 on the page, 1.37 pixels to a unit';

export const STOPS: readonly Stop[] = [
  {
    version: 24,
    title: "Claude reads the comment",
    calls: [
      {
        tool: "comments",
        sent: '{"file": "shiri.zob"}',
        answer:
          '617q53tr on frame "Poster" (nqdvyplr), 330 right and 520 down:\n  The user (25 Dec 14:00): Can the bird fly off the paper?',
      },
    ],
  },
  {
    version: 25,
    title: "It makes the bird larger, and looks at it",
    calls: [
      {
        tool: "edit",
        what: "Let the bee-eater leave the paper",
        sent: `const poster = find({ name: "Poster" });
update(poster, { clip: false });
update(find({ name: "Bee-eater", in: poster }), { x: -34, y: 196, w: 735, h: 557, rotate: -7 });
screenshot(poster);`,
        answer: `Changed 2. This is version 25.\n${PICTURE}`,
        hasPicture: true,
      },
    ],
  },
  {
    version: 26,
    title: "A wing touches the small words, so it moves the bird up",
    calls: [
      {
        tool: "edit",
        what: "Moved the bird clear of the small words",
        sent: 'update("Bee-eater", { y: 168 }); screenshot("Poster");',
        answer: `Changed 1. This is version 26.\n${PICTURE}`,
        hasPicture: true,
      },
      {
        tool: "comments",
        sent: '{"file": "shiri.zob", "action": "resolve", "comment": "617q53tr", "text": "Done. It is a third bigger, and its tail leaves the paper on the right."}',
        answer: "Resolved. 0 comments still open",
      },
    ],
  },
];

/** All tools, and what each does. */
export const TOOLS: readonly (readonly [name: string, does: string])[] = [
  ["guide", "What to know before drawing. There are 27 guides, from type and colour to charts and phone screens."],
  ["style", "The 30 looks, and what each is good for."],
  ["files", "Finds designs, opens them and makes new ones."],
  ["selection", "What you have selected right now, so that “this one” means something."],
  ["read", "The layers of a design, with where they are."],
  ["edit", "Makes and changes layers with JavaScript. All of it happens, or nothing."],
  ["screenshot", "A picture of any layer, as close up as needed."],
  ["check", "What looks wrong: words that are cut off, weak contrast, uneven gaps."],
  ["image", "Finds photos anybody may use, cuts things out, and has your own Codex or Antigravity make new ones."],
  ["asset", "Scripts and shaders that draw a layer."],
  ["comments", "What you wrote on the design, and the answers."],
  ["import", "Turns web pages, HTML, .pen files and SVGs into layers, and brings in pictures."],
  ["export", "PNG, JPEG, WebP, SVG, PDF, HTML, Tailwind, CSS, a whole flow as one page to click through, and variables as code."],
  ["history", "Who did what, and any version back."],
];
