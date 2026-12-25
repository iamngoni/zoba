//
//  Zoba
//  lines.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The component "Bird row" as it stands in "shiri.zob": one line for each of
// its layers, as they are in the file. And what git shows when Claude moves the
// bee-eater on the poster up by 28.
import type { Layer } from "./replay";

export const LINES: readonly string[] = [
  '{"layer":"gpdqr3s1","in":"m99aew8l","type":"frame","name":"Bird row","component":true,"y":1010,"w":362,"h":68,"layout":"row","gap":14,"align":"center","props":{"name":{"layer":"9rvkdels","key":"text"},"note":{"layer":"eje86prm","key":"text"},"time":{"layer":"sbedazf9","key":"text"},"tile":{"layer":"yna7722e","key":"fill"},"bird":{"layer":"nc9xjt7e","key":"fill"}}}',
  '{"layer":"yna7722e","in":"gpdqr3s1","type":"frame","name":"Tile","w":56,"h":56,"fill":"$sand","radius":"$radius-s"}',
  '{"layer":"nc9xjt7e","in":"yna7722e","type":"rect","name":"Bird","x":-4,"y":-7,"w":64,"h":60,"fill":{"paint":"image","asset":"african-hoopoe-bird-a6fe9d","fit":"contain","crop":[0.093,0.138,0.82,0.789]}}',
  '{"layer":"rzu2gms8","in":"gpdqr3s1","type":"frame","name":"Words","w":"fill","layout":"column","gap":1}',
  '{"layer":"9rvkdels","in":"rzu2gms8","type":"text","name":"Name","text":"African hoopoe","font":"$font-label","size":17,"weight":"$weight-label","lineHeight":1.3,"fill":"$ink"}',
  '{"layer":"eje86prm","in":"rzu2gms8","type":"text","name":"Note","text":"Two, digging in the lawn","font":"$font-text","size":14,"lineHeight":1.35,"fill":"$ink-soft"}',
  '{"layer":"sbedazf9","in":"gpdqr3s1","type":"text","name":"Time","text":"06:31","font":"$font-text","size":14,"features":["tnum"],"fill":"$ink-soft"}',
];

const MOVED =
  '{"layer":"y1rn15do","in":"nqdvyplr","type":"rect","name":"Bee-eater","x":-34,"y":168,"w":735,"h":557,"rotate":-7,"fill":{"paint":"image","asset":"southern-carmine-bee-eater-68db96","fit":"contain"}}';

const [START, END] = MOVED.split('"y":168') as [string, string];

/** The line that changed, before and after: what stands on both sides of the change, and the change. */
export const DIFF = { start: START, before: '"y":196', after: '"y":168', end: END } as const;

/** Which layer a line is about. */
export function idOf(line: string): string {
  return (JSON.parse(line) as { readonly layer: string }).layer;
}

/** The innermost of some layers under a point of what they are in. */
export function layerAt(layers: readonly Layer[], x: number, y: number): Layer | null {
  return layers.findLast((own) => x >= own.x && x <= own.x + own.w && y >= own.y && y <= own.y + own.h) ?? null;
}
