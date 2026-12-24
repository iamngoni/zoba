/**
 * Key
 * A key one wants to press: a slightly hollow top, straight sides and light on the upper
 * edge.
 * @for material
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D shape; // @sdf

uniform vec3 color;      // @color @default #3A3D45 @label Its colour
uniform float side;      // @range 1, 40 @default 7 @label How high its sides are
uniform float hollow;    // @range 0, 1 @default 0.5 @label How hollow the top is
uniform float shine;     // @range 0, 1 @default 0.5 @label How much light it catches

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
    float on_top = smoothstep(side - 0.8, side + 0.8, field.r);
    float up = -field.b;
    vec2 at = gl_FragCoord.xy / u_resolution;
    vec3 top = blend(color, vec3(1.0), 0.05 + 0.1 * shine);
    top = blend(top, color * 0.72, hollow * 0.7 * smoothstep(0.1, 1.0, at.y));
    top = blend(top, vec3(1.0), hollow * 0.09 * smoothstep(0.6, 0.0, at.y));
    vec3 sides = blend(color * 0.5, blend(color, vec3(1.0), 0.32), smoothstep(-0.9, 1.0, up));
    vec3 own = mix(sides, top, on_top);
    float edge = smoothstep(side - 0.6, side + 0.4, field.r) * (1.0 - smoothstep(side + 0.6, side + 2.0, field.r));
    own += shine * edge * (0.1 + 0.34 * max(up, 0.0));
    own *= 1.0 - 0.35 * (1.0 - smoothstep(0.0, 1.4, field.r));
    gl_FragColor = vec4(grainy(own, 0.12), 1.0);
}
