/**
 * Eclipse
 * A dark disc in front of a light. One thing to look at, with room for words inside or
 * beside it.
 * @for ground
 */
precision highp float;

uniform vec2 u_resolution;
uniform float u_time;
uniform vec3 night;    // @color @default #07060A @label The dark
uniform vec3 light;    // @color @default #FF9A4A @label The light behind it
uniform float size;    // @range 0.05, 1 @default 0.36 @label How large the disc is
uniform float place_x; // @range 0, 1 @default 0.5 @label Where it is, from the left
uniform float place_y; // @range 0, 1 @default 0.5 @label Where it is, from below
uniform float from;    // @range 0, 360 @default 40 @label Where the light is strongest
uniform float spread;  // @range 0.2, 3 @default 1 @label How far it shines
uniform float fringe;  // @range 0, 1 @default 0.4 @label How much the colours part at the edge
uniform float grain;   // @range 0, 1 @default 0.3 @label Grain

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

vec3 grainy(vec3 color, float amount) {
    return clamp(color + (chance(floor(gl_FragCoord.xy) + 0.5) - 0.5) * 0.18 * amount, 0.0, 1.0);
}

float shine(float far) {
    return far > 0.0 ? 0.75 * exp(-far * 4.2 / spread) + 0.6 * exp(-far * 30.0) : exp(far * 70.0);
}

void main() {
    float least = min(u_resolution.x, u_resolution.y);
    vec2 at = (gl_FragCoord.xy - vec2(place_x, place_y) * u_resolution) / least;
    float far = length(at) - size;
    vec2 way = vec2(sin(radians(from)), cos(radians(from)));
    vec2 out_ = at / max(length(at), 0.0001);
    float strong = pow(0.5 + 0.5 * dot(out_, way), 1.5) + 0.06;
    strong *= 0.8 + 0.4 * hills(out_ * 2.6 + u_time * 0.05);
    float part = 0.012 * fringe;
    vec3 halo = vec3(shine(far - part), shine(far), shine(far + part));
    // Past white the light keeps getting whiter.
    vec3 color = night + mix(light, vec3(1.0), pow(halo, vec3(3.0)) * strong * 0.8) * halo * strong * 1.3;
    gl_FragColor = vec4(grainy(color, grain), 1.0);
}
