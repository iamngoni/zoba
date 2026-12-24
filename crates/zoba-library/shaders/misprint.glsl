/**
 * Misprint
 * Printed in two inks that didn't quite meet, with ink that didn't cover everywhere.
 * @for effect
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content

uniform vec3 one;          // @color @default #E8472F @label The first ink
uniform vec3 two;          // @color @default #1D3F8F @label The second ink
uniform vec3 paper;        // @color @default #F4EFE4 @label The paper
uniform float shift;       // @range 0, 20 @default 3 @label How far the second ink is off
uniform float worn;        // @range 0, 1 @default 0.4 @label How much ink is missing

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

float brightness(vec3 color) {
    return dot(color, vec3(0.299, 0.587, 0.114));
}

vec3 seen(vec2 at) {
    vec4 own = texture2D(picture, clamp(at / u_resolution, 0.0, 1.0));
    return mix(vec3(1.0), own.rgb / max(own.a, 0.001), own.a);
}

void main() {
    vec2 at = gl_FragCoord.xy;
    vec3 first = seen(at);
    vec3 second = seen(at + vec2(shift, -shift * 0.7));
    // Warm things go to the first ink, cold and dark ones to the second.
    float warm = clamp((1.0 - brightness(first)) * 0.75 + (first.r - first.b) * 0.8, 0.0, 1.0);
    float cold = clamp((1.0 - brightness(second)) * 1.05 + (second.b - second.r) * 0.45, 0.0, 1.0);
    float bare = smoothstep(0.36, 0.3, layers(at * 0.16)) * 0.7 + smoothstep(0.5, 0.2, layers(at * 0.9 + 30.0)) * 0.4;
    float other = smoothstep(0.36, 0.3, layers(at * 0.17 + 70.0)) * 0.7 + smoothstep(0.5, 0.2, layers(at * 0.95 + 90.0)) * 0.4;
    warm *= 1.0 - worn * bare;
    cold *= 1.0 - worn * other;
    vec3 color = paper * mix(vec3(1.0), one, warm) * mix(vec3(1.0), two, cold);
    float alpha = texture2D(picture, at / u_resolution).a;
    gl_FragColor = vec4(color * alpha, alpha);
}
