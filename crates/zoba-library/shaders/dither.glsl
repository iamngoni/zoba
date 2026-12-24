/**
 * Dither
 * A photograph on an early screen: two colours, and squares that stand for what lies
 * between.
 * @for photo
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content
uniform vec3 dark;         // @color @default #1B1B32 @label Dark squares
uniform vec3 light;        // @color @default #F6F1DC @label Light squares
uniform float cell;        // @range 1, 16 @default 3 @label How large the squares are
uniform float steps;       // @range 1, 5 @default 1 @label How many tones there are above the darkest
uniform float contrast;    // @range 0.4, 3 @default 1.2 @label Contrast

float brightness(vec3 color) {
    return dot(color, vec3(0.299, 0.587, 0.114));
}

// The order in which squares of a block of 8 by 8 turn dark.
float order(vec2 at) {
    float sum = 0.0;
    float worth = 0.5;
    for (int i = 0; i < 3; i++) {
        vec2 bit = mod(at, 2.0);
        at = floor(at / 2.0);
        // 0 2 over 3 1, and the same again inside each.
        sum += worth * (bit.x + bit.y - 2.0 * bit.x * bit.y + 0.5 * bit.y);
        worth *= 0.25;
    }
    return sum;
}

void main() {
    vec2 square = floor(gl_FragCoord.xy / cell);
    vec4 own = texture2D(picture, (square + 0.5) * cell / u_resolution);
    float tone = brightness(own.rgb / max(own.a, 0.001));
    tone = clamp((tone - 0.5) * contrast + 0.5, 0.0, 1.0);
    float level = floor(tone * steps + order(square) + 0.008) / steps;
    gl_FragColor = vec4(mix(dark, light, clamp(level, 0.0, 1.0)) * own.a, own.a);
}
