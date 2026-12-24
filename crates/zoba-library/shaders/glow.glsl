/**
 * Glow
 * Lit from within: a pale heart, a strong colour around it, and an edge that glows on. For
 * lamps, orbs and things that are switched on.
 * @for material
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D shape; // @sdf

uniform vec3 color;      // @color @default #FF7A2F @label The light
uniform vec3 edge;       // @color @default #8E1F5C @label The colour of its edge
uniform vec3 heart;      // @color @default #FFF3D6 @label The colour of its heart
uniform float reach;     // @range 4, 200 @default 34 @label How far inside its heart is
uniform float uneven;    // @range 0, 1 @default 0.3 @label How uneven the light is
uniform float grain;     // @range 0, 1 @default 0.2 @label Grain

// The same number from 0 to 1 for the same place, and no pattern in it.
float chance(vec2 at) {
    vec2 own = fract(at * vec2(0.7548777, 0.5698403));
    own += dot(own, own.yx + vec2(27.31, 41.77));
    return fract((own.x * 7.13 + 1.7) * (own.y * 5.71 + 3.3));
}

// Smooth hills from 0 to 1, about one to a unit.
float hills(vec2 at) {
    vec2 cell = floor(at);
    vec2 part = at - cell;
    part = part * part * part * (part * (part * 6.0 - 15.0) + 10.0);
    float low = mix(chance(cell), chance(cell + vec2(1.0, 0.0)), part.x);
    float high = mix(chance(cell + vec2(0.0, 1.0)), chance(cell + vec2(1.0, 1.0)), part.x);
    return mix(low, high, part.y);
}

// Hills with smaller hills on them.
float layers(vec2 at) {
    float sum = 0.0;
    float part = 0.5;
    for (int i = 0; i < 4; i++) {
        sum += part * hills(at);
        at = vec2(at.x * 1.6 - at.y * 1.2, at.x * 1.2 + at.y * 1.6) + 17.3;
        part *= 0.5;
    }
    return sum / 0.9375;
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
    float cloud = layers(gl_FragCoord.xy / (reach * 1.6)) - 0.5;
    float from = clamp(inside().r / reach + cloud * uneven * 0.9, 0.0, 1.6);
    vec3 own = blend(edge, color, smoothstep(0.0, 0.42, from));
    own = blend(own, heart, smoothstep(0.35, 1.05, from));
    gl_FragColor = vec4(grainy(own, grain), 1.0);
}
