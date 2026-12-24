/**
 * Dawn
 * One light that comes in from a side and fades into the dark. For openings, title slides
 * and empty screens that shouldn't be flat.
 * @for ground
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 night;  // @color @default #0C1024 @label Where no light falls
uniform vec3 glow;   // @color @default #C8371B @label The light
uniform vec3 core;   // @color @default #FFD9A0 @label Where it comes from
uniform float angle; // @range 0, 360 @default 200 @label From where, as on a clock: 0 is above, 90 right
uniform float reach; // @range 0.1, 1.5 @default 0.6 @label How far it reaches
uniform float wide;  // @range 0, 2 @default 0.8 @label How round it is
uniform float grain; // @range 0, 1 @default 0.45 @label Grain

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

// Mixes light rather than numbers, so that the middle isn't muddy.
vec3 blend(vec3 from, vec3 to, float part) {
    return sqrt(mix(from * from, to * to, clamp(part, 0.0, 1.0)));
}

vec3 grainy(vec3 color, float amount) {
    return clamp(color + (chance(floor(gl_FragCoord.xy) + 0.5) - 0.5) * 0.18 * amount, 0.0, 1.0);
}

void main() {
    vec2 way = vec2(sin(radians(angle)), cos(radians(angle)));
    vec2 at = gl_FragCoord.xy - 0.5 * u_resolution;
    float span = abs(way.x) * u_resolution.x + abs(way.y) * u_resolution.y;
    // 0 at the side the light is on, 1 at the other.
    float far = 0.5 - dot(at, way) / span;
    float beside = dot(at, vec2(-way.y, way.x)) / span;
    far += beside * beside * wide;
    far += (hills(at / span * 3.0 + 4.7) - 0.5) * 0.12;
    float light = exp(-pow(max(far, 0.0) / reach, 1.5) * 3.2);
    vec3 color = blend(night, glow, light);
    color = blend(color, core, pow(light, 5.0));
    gl_FragColor = vec4(grainy(color, grain), 1.0);
}
