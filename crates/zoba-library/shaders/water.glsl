/**
 * Water
 * A calm surface that moves what is behind it, with light on its waves. It moves in time.
 * @for glass
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D backdrop; // @backdrop
uniform float u_time;
uniform float size;         // @range 10, 300 @default 70 @label How long the waves are
uniform float height;       // @range 0, 2 @default 1 @label How high they are
uniform float light;        // @range 0, 1 @default 0.6 @label How much light plays on them
uniform vec3 tint;          // @color @default #1E88A8 @label The colour of the water
uniform float amount;       // @range 0, 1 @default 0.25 @label How strong its colour is
uniform float speed;        // @range 0, 3 @default 1 @label How fast it moves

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

vec3 behind(vec2 at) {
    vec4 own = texture2D(backdrop, clamp(at / u_resolution, 0.0, 1.0));
    return own.rgb / max(own.a, 0.001);
}

float surface(vec2 at, float time) {
    vec2 bent = at + vec2(hills(at * 0.7 + time * 0.21), hills(at * 0.7 + 40.0 - time * 0.17)) * 1.5;
    return hills(bent + vec2(time * 0.3, time * 0.12)) * 0.6 + hills(bent * 1.9 - vec2(time * 0.24, -time * 0.33)) * 0.4;
}

void main() {
    vec2 at = gl_FragCoord.xy / size;
    float time = u_time * speed;
    float here = surface(at, time);
    vec2 slope = vec2(surface(at + vec2(0.04, 0.0), time) - here, surface(at + vec2(0.0, 0.04), time) - here) / 0.04;
    vec3 color = mix(behind(gl_FragCoord.xy + slope * height * size * 0.17), tint, amount);
    // Thin bright lines where waves gather the light.
    float line = 1.0 - smoothstep(0.0, 0.055, abs(here - 0.5));
    float second = 1.0 - smoothstep(0.0, 0.04, abs(surface(at * 1.3 + 9.0, time * 1.2) - 0.52));
    color += light * height * vec3(0.85, 1.0, 1.0) * (line * line * 0.34 + second * second * 0.2);
    color += light * 0.12 * dot(slope, vec2(-0.4, 0.8));
    gl_FragColor = vec4(clamp(color, 0.0, 1.0), 1.0);
}
