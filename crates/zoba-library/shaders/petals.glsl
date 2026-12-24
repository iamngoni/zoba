/**
 * Petals
 * Leaves that meet at their tips, two colours in turn. Reads as a pattern from far away and
 * as flowers close by. For kitchens, cafes, cloth and covers.
 * @for ground
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 ground; // @color @default #FFFBF2 @label Between them
uniform vec3 one;    // @color @default #C8371B @label Every second leaf
uniform vec3 two;    // @color @default #4E7A3A @label The others
uniform float cell;  // @range 16, 300 @default 72 @label How long a leaf is
uniform float wide;  // @range 0.1, 1 @default 0.5 @label How wide it is
uniform float vein;  // @range 0, 1 @default 0.4 @label How clear the line in its middle is

void main() {
    vec2 at = (gl_FragCoord.xy - 0.5 * u_resolution) / cell;
    vec2 place = floor(at);
    vec2 own = at - place - 0.5;
    float turn = mod(place.x + place.y, 2.0);
    // Along the leaf and across it. Leaves lie on the diagonals, by turns.
    vec2 leaf = vec2(own.x + own.y, own.x - own.y) * 0.7071068;
    if (turn > 0.5) leaf = leaf.yx;
    // Two circles that cross in the corners.
    float half_long = 0.7071068;
    float half_wide = 0.36 * wide + 0.02;
    float radius = 0.5 * (half_long * half_long / half_wide + half_wide);
    float far = length(vec2(leaf.x, abs(leaf.y) + radius - half_wide)) - radius;
    float soft = 0.7 / cell;
    vec3 color = mix(one, two, turn);
    float line = 1.0 - smoothstep(0.012, 0.012 + 2.0 * soft, abs(leaf.y));
    line *= smoothstep(0.62, 0.5, abs(leaf.x));
    color = mix(color, ground, vein * line);
    gl_FragColor = vec4(mix(color, ground, smoothstep(-soft, soft, far)), 1.0);
}
