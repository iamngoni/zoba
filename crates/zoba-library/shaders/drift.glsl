/**
 * Drift
 * Three colours that run slowly into each other, with a fine grain. A calm living ground
 * for a hero, a cover or a card.
 * @for ground
 */
precision highp float;

uniform vec2 u_resolution;
uniform float u_time;
uniform vec3 ground;  // @color @default #F6DDC9 @label What most of it is
uniform vec3 one;     // @color @default #D9531E @label The first colour in it
uniform vec3 two;     // @color @default #2B3F8C @label The second colour in it
uniform float amount; // @range 0, 1 @default 0.5 @label How much there is of the two
uniform float scale;  // @range 0.3, 3 @default 1 @label How large the fields are
uniform float speed;  // @range 0, 3 @default 1 @label How fast it moves
uniform float grain;  // @range 0, 1 @default 0.3 @label Grain

// The same number from 0 to 1 for the same place, and no pattern in it.
float chance(vec2 at) {
    vec2 own = fract(at * vec2(0.7548777, 0.5698403));
    own += dot(own, own.yx + vec2(27.31, 41.77));
    return fract((own.x * 7.13 + 1.7) * (own.y * 5.71 + 3.3));
}

// Mixes light rather than numbers, so that the middle isn't muddy.
vec3 blend(vec3 from, vec3 to, float part) {
    return sqrt(mix(from * from, to * to, clamp(part, 0.0, 1.0)));
}

vec3 grainy(vec3 color, float amount) {
    return clamp(color + (chance(floor(gl_FragCoord.xy) + 0.5) - 0.5) * 0.18 * amount, 0.0, 1.0);
}

void main() {
    vec2 at = (gl_FragCoord.xy - 0.5 * u_resolution) / (0.5 * length(u_resolution) * scale);
    float time = u_time * 0.06 * speed;
    // Waves that bend each other have no direction and no seams.
    vec2 bent = at + 0.5 * vec2(sin(at.y * 2.3 + time + 1.7), cos(at.x * 1.9 - time * 0.8));
    bent += 0.28 * vec2(sin(bent.y * 3.7 - time * 1.3), cos(bent.x * 3.1 + time + 4.2));
    float first = 0.5 + 0.5 * sin(bent.x * 1.9 + bent.y * 1.1 + 0.4);
    float second = 0.5 + 0.5 * sin(bent.y * 1.8 - bent.x * 1.3 + 3.6);
    float edge = 1.05 - amount;
    vec3 color = blend(ground, one, smoothstep(edge - 0.4, edge + 0.45, first));
    color = blend(color, two, smoothstep(edge - 0.25, edge + 0.5, second));
    gl_FragColor = vec4(grainy(color, grain), 1.0);
}
