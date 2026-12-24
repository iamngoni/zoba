/**
 * Flare
 * Light that falls in from one side, with a soft haze and a few rings, as if the sun shone
 * into the camera.
 * @for glass
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D backdrop; // @backdrop
uniform vec3 color;         // @color @default #FFB765 @label The light
uniform float amount;       // @range 0, 1 @default 0.7 @label How bright it is
uniform float angle;        // @range 0, 360 @default 135 @label Where it comes from
uniform float reach;        // @range 0.1, 2 @default 0.9 @label How far it reaches
uniform float rings;        // @range 0, 1 @default 0.4 @label How clear the rings are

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

void main() {
    float long_ = max(u_resolution.x, u_resolution.y);
    vec2 from = (gl_FragCoord.xy - u_resolution * 0.5) / long_;
    vec2 way = vec2(cos(radians(angle)), sin(radians(angle)));
    vec2 room = u_resolution / long_ * 0.5;
    vec2 sun = way * min(room.x / max(abs(way.x), 0.001), room.y / max(abs(way.y), 0.001)) * 0.96;
    float far = length(from - sun);
    float turn = atan(from.y - sun.y, from.x - sun.x);
    float streaks = 0.75 + 0.5 * hills(vec2(turn * 5.0 + 20.0, 3.0));
    float haze = exp(-far * far * 3.2 / (reach * reach)) * streaks;
    float heart = exp(-far * 13.0 / reach);
    vec3 light = color * haze * 0.8 + vec3(1.0, 0.95, 0.86) * heart;
    for (int i = 0; i < 4; i++) {
        float n = float(i);
        // They lie on the line through the middle, across from the sun.
        vec2 middle = -sun * (0.25 + n * 0.32);
        float size = 0.035 + 0.04 * fract(n * 0.618 + 0.3);
        float off = length(from - middle);
        float disc = smoothstep(size, size * 0.86, off) * (0.35 + 0.65 * smoothstep(size * 0.4, size, off));
        light += mix(color, vec3(0.55, 0.85, 1.0), fract(n * 0.37)) * disc * rings * 0.6;
    }
    vec3 own = behind(gl_FragCoord.xy);
    gl_FragColor = vec4(1.0 - (1.0 - own) * (1.0 - clamp(light * amount, 0.0, 1.0)), 1.0);
}
