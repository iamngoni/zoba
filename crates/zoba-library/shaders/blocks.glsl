/**
 * Blocks
 * A photograph in large squares with few colours, as in a game or to hide a face.
 * @for photo
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content
uniform float cell;        // @range 2, 80 @default 10 @label How large the squares are
uniform float tones;       // @range 2, 16 @default 6 @label How many tones each colour has
uniform float gap;         // @range 0, 0.5 @default 0 @label How much room is between them
uniform vec3 behind;       // @color @default #14110A @label What shows between them

void main() {
    vec2 square = floor(gl_FragCoord.xy / cell);
    vec4 own = vec4(0.0);
    // The middle of four places in it, so that it doesn't flicker.
    own += texture2D(picture, (square + vec2(0.25, 0.25)) * cell / u_resolution);
    own += texture2D(picture, (square + vec2(0.75, 0.25)) * cell / u_resolution);
    own += texture2D(picture, (square + vec2(0.25, 0.75)) * cell / u_resolution);
    own += texture2D(picture, (square + vec2(0.75, 0.75)) * cell / u_resolution);
    own *= 0.25;
    vec3 color = own.rgb / max(own.a, 0.001);
    float most = max(tones - 1.0, 1.0);
    color = floor(color * most + 0.5) / most;
    vec2 from = abs(fract(gl_FragCoord.xy / cell) - 0.5);
    float edge = max(from.x, from.y) - 0.5 * (1.0 - gap);
    float on = gap > 0.0 ? 1.0 - smoothstep(-0.5 / cell, 0.5 / cell, edge) : 1.0;
    gl_FragColor = vec4(mix(behind, color, on) * own.a, own.a);
}
