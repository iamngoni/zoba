/**
 * Mercury
 * Liquid metal with smooth waves in it, dark and light side by side.
 * @for material
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D shape; // @sdf

uniform float u_time;
uniform vec3 color;      // @color @default #C9CDD6 @label The metal
uniform float size;      // @range 10, 300 @default 80 @label How large the waves are
uniform float round;     // @range 2, 80 @default 18 @label How round its edge is
uniform float hue;       // @range 0, 1 @default 0.2 @label How many colours play on it
uniform float speed;     // @range 0, 3 @default 0 @label How fast it moves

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

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

float surface(vec2 at) {
    float time = u_time * speed * 0.2;
    vec2 bent = at + 1.7 * vec2(hills(at + time), hills(at + 30.0 - time));
    return hills(bent + 1.5 * vec2(hills(bent * 1.1 + 9.0), hills(bent * 1.1 + 60.0)));
}

void main() {
    vec3 field = inside();
    vec2 at = gl_FragCoord.xy / size;
    float here = surface(at);
    vec2 slope = vec2(surface(at + vec2(0.03, 0.0)) - here, surface(at + vec2(0.0, 0.03)) - here) / 0.03;
    float steep = 1.0 - clamp(field.r / round, 0.0, 1.0);
    vec2 way = -slope * 0.5 - field.gb * steep * steep * 1.1;
    float up = way.y * 0.9 - way.x * 0.35 + here * 0.9;
    // Bright and dark parts of a room it mirrors, one after the other.
    float wave = 0.5 + 0.5 * sin(up * 5.4 - 0.9);
    float light = mix(wave * wave, smoothstep(0.25, 0.85, wave), 0.55);
    vec3 own = mix(color * 0.09, mix(color, vec3(1.0), 0.45 * light), light);
    vec3 play = 0.5 + 0.5 * cos(6.2831853 * (up * 1.4 + vec3(0.0, 0.33, 0.67)));
    own = mix(own, own * (0.5 + play), hue);
    gl_FragColor = vec4(clamp(own, 0.0, 1.0), 1.0);
}
