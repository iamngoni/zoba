/**
 * Duotone
 * A photograph in two inks. Pictures from different places look like one set with it.
 * @for photo
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content
uniform vec3 dark;         // @color @default #10243F @label Its shadows
uniform vec3 light;        // @color @default #F4E9D8 @label Its lights
uniform float contrast;    // @range 0.4, 2.5 @default 1.15 @label Contrast
uniform float middle;      // @range -0.4, 0.4 @default 0 @label Lighter or darker
uniform float grain;       // @range 0, 1 @default 0.25 @label Grain

// The same number from 0 to 1 for the same place, and no pattern in it.
float chance(vec2 at) {
    vec2 own = fract(at * vec2(0.7548777, 0.5698403));
    own += dot(own, own.yx + vec2(27.31, 41.77));
    return fract((own.x * 7.13 + 1.7) * (own.y * 5.71 + 3.3));
}

// Mixes light rather than numbers, so that the middle isn't muddy.
vec3 blend(vec3 from, vec3 to, float part) {
    return sqrt(mix(from * from, to * to, clamp(part, 0.0, 1.0)));
}

vec3 grainy(vec3 color, float amount) {
    return clamp(color + (chance(floor(gl_FragCoord.xy) + 0.5) - 0.5) * 0.18 * amount, 0.0, 1.0);
}

float brightness(vec3 color) {
    return dot(color, vec3(0.299, 0.587, 0.114));
}

void main() {
    vec4 own = texture2D(picture, gl_FragCoord.xy / u_resolution);
    float tone = brightness(own.rgb / max(own.a, 0.001));
    tone = clamp((tone - 0.5) * contrast + 0.5 + middle, 0.0, 1.0);
    vec3 color = grainy(blend(dark, light, tone * tone * 0.35 + tone * 0.65), grain);
    gl_FragColor = vec4(color * own.a, own.a);
}
