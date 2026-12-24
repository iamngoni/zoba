/**
 * Linen
 * Woven cloth with uneven threads. For covers, book cloth, a warm panel, something sewn.
 * @for texture
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 color;   // @color @default #C9B79C @label The cloth
uniform float thread; // @range 1.5, 16 @default 3.5 @label How thick a thread is
uniform float depth;  // @range 0, 1 @default 0.6 @label How deep the weave is
uniform float uneven; // @range 0, 1 @default 0.6 @label How much the threads differ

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

void main() {
    vec2 at = gl_FragCoord.xy / thread;
    at += uneven * 0.7 * (vec2(hills(at * vec2(0.5, 0.04)), hills(at * vec2(0.04, 0.5) + 9.0)) - 0.5);
    vec2 cell = floor(at);
    vec2 own = at - cell - 0.5;
    // Which of the two threads lies on top here.
    bool is_up = mod(cell.x + cell.y, 2.0) < 0.5;
    float across = is_up ? own.x : own.y;
    float along = is_up ? own.y : own.x;
    float round_ = sqrt(max(0.0, 1.0 - 3.4 * across * across));
    float light = round_ * (1.0 - 1.3 * along * along);
    // A thread keeps its own shade all along the cloth.
    float tone = is_up ? chance(vec2(cell.x, 3.0)) : chance(vec2(7.0, cell.y));
    vec3 own_color = color * (1.0 + (tone - 0.5) * 0.24 * uneven);
    own_color *= mix(1.0, 0.5 + 0.62 * light, depth);
    gl_FragColor = vec4(clamp(own_color, 0.0, 1.0), 1.0);
}
