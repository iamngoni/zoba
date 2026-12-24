/**
 * Strata
 * Sheets of cut paper, one in front of the other, each with its shadow. Hills, water or
 * sound, in two colours and what lies between.
 * @for ground
 */
precision highp float;

uniform vec2 u_resolution;
uniform float u_time;
uniform vec3 back;    // @color @default #F6DDC9 @label Furthest away
uniform vec3 front;   // @color @default #7A1F2B @label Closest
uniform float count;  // @range 2, 12 @default 7 @label How many sheets
uniform float height; // @range 0, 2 @default 1 @label How high the waves are
uniform float scale;  // @range 0.3, 4 @default 1 @label How long they are
uniform float shadow; // @range 0, 1 @default 0.5 @label How deep the shadows are
uniform float speed;  // @range 0, 3 @default 0 @label How fast they move

// Mixes light rather than numbers, so that the middle isn't muddy.
vec3 blend(vec3 from, vec3 to, float part) {
    return sqrt(mix(from * from, to * to, clamp(part, 0.0, 1.0)));
}

void main() {
    float x = gl_FragCoord.x / (240.0 * scale);
    vec3 color = back;
    for (int i = 0; i < 12; i++) {
        float n = float(i) + 1.0;
        float is_there = step(n, count + 0.5);
        float level = 1.0 - n / (count + 1.0);
        float time = u_time * 0.12 * speed * (0.4 + n * 0.12);
        float wave = sin(x * (0.55 + 0.11 * n) + n * 2.4 + time) + 0.45 * sin(x * (1.35 + 0.17 * n) - n * 4.1 + time * 1.6);
        float edge = (level + 0.055 * height * wave) * u_resolution.y;
        // More than nothing is on this sheet.
        float on = edge - gl_FragCoord.y;
        float covers = smoothstep(-0.6, 0.6, on) * is_there;
        float dark = exp(-max(-on, 0.0) / 16.0) * (1.0 - covers) * is_there;
        color *= 1.0 - 0.4 * shadow * dark;
        color = mix(color, blend(back, front, n / count), covers);
    }
    gl_FragColor = vec4(color, 1.0);
}
