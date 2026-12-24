/**
 * Soft
 * Something blown up or made of clay: matt, round and lit softly from above.
 * @for material
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D shape; // @sdf

uniform vec3 color;      // @color @default #FF8FA3 @label Its colour
uniform float round;     // @range 2, 120 @default 34 @label How round it is
uniform float light;     // @range 0, 1 @default 0.6 @label How strong the light is
uniform float shade;     // @range 0, 1 @default 0.6 @label How dark its shadow is
uniform float grain;     // @range 0, 1 @default 0.15 @label Grain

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

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

void main() {
    vec3 field = inside();
    float from = clamp(field.r / round, 0.0, 1.0);
    float steep = 1.0 - from;
    vec3 way = vec3(-field.gb * steep, sqrt(1.0 - steep * steep));
    float lit = dot(way, normalize(vec3(-0.35, 0.75, 0.6)));
    vec3 dark = mix(color * color, color * vec3(0.72, 0.6, 0.78), 0.5);
    vec3 own = blend(dark, color, 1.0 - shade * (1.0 - smoothstep(-0.55, 0.62, lit)));
    own = blend(own, vec3(1.0), light * 0.55 * smoothstep(0.62, 1.05, lit));
    gl_FragColor = vec4(grainy(own, grain), 1.0);
}
