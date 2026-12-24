/**
 * Ice
 * Thick glass cast in uneven bumps, with frost in it, like a bathroom window or a block of
 * ice.
 * @for glass
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D backdrop; // @backdrop
uniform sampler2D shape;    // @sdf
uniform float size;         // @range 6, 160 @default 30 @label How large the bumps are
uniform float bend;         // @range 0, 2 @default 1 @label How strongly it bends the light
uniform float frost;        // @range 0, 1 @default 0.35 @label How much frost there is
uniform vec3 tint;          // @color @default #DDF1FA @label The colour of the glass
uniform float amount;       // @range 0, 1 @default 0.18 @label How strong its colour is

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

vec3 behind(vec2 at) {
    vec4 own = texture2D(backdrop, clamp(at / u_resolution, 0.0, 1.0));
    return own.rgb / max(own.a, 0.001);
}

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

void main() {
    vec2 at = gl_FragCoord.xy / size;
    at += (vec2(hills(at * 1.3), hills(at * 1.3 + 50.0)) - 0.5) * 0.5;
    // Every bump has a middle. The two nearest say where one ends.
    vec2 cell = floor(at);
    float near = 9.0;
    float next = 9.0;
    vec2 way = vec2(0.0);
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            vec2 other = cell + vec2(float(x), float(y));
            vec2 to = other + 0.15 + 0.7 * vec2(chance(other), chance(other + 71.0)) - at;
            float far = length(to);
            if (far < near) {
                next = near;
                near = far;
                way = to;
            } else if (far < next) {
                next = far;
            }
        }
    }
    float seam = smoothstep(0.0, 0.3, next - near);
    vec3 color = behind(gl_FragCoord.xy + way * size * bend * (1.35 - 0.55 * seam));
    color = mix(color, tint, amount);
    // Lit from above, with a bright line where two bumps meet.
    color += dot(way, vec2(0.35, -0.6)) * 0.3;
    color += (1.0 - seam) * 0.13;
    float field = inside().r;
    float rime = layers(at * 2.6 + way * 0.6) * 0.8 + layers(gl_FragCoord.xy * 0.7) * 0.45;
    float edge = 1.0 - smoothstep(0.0, size * 1.6, field);
    float cold = smoothstep(0.6, 1.05, rime + edge * 0.5 + (1.0 - seam) * 0.12) * frost * 1.5;
    color = mix(color, vec3(0.97, 0.99, 1.0), clamp(cold, 0.0, 0.92));
    gl_FragColor = vec4(clamp(color, 0.0, 1.0), 1.0);
}
