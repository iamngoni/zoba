/**
 * Engraving
 * A photograph cut in lines that swell in the dark, like on a banknote.
 * @for photo
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content
uniform vec3 paper;        // @color @default #F5F7F3 @label The paper
uniform vec3 ink;          // @color @default #14573D @label The ink
uniform float gap;         // @range 2.5, 24 @default 5 @label How far apart the lines are
uniform float angle;       // @range 0, 180 @default 20 @label How they are turned
uniform float follow;      // @range 0, 1 @default 0.5 @label How much they follow the shapes
uniform float contrast;    // @range 0.4, 3 @default 1.2 @label Contrast

vec2 turned(vec2 at, float degrees) {
    float angle = radians(degrees);
    return vec2(at.x * cos(angle) + at.y * sin(angle), at.y * cos(angle) - at.x * sin(angle));
}

float brightness(vec3 color) {
    return dot(color, vec3(0.299, 0.587, 0.114));
}

float tone_at(vec2 at) {
    vec4 own = texture2D(picture, clamp(at / u_resolution, 0.0, 1.0));
    return brightness(own.rgb / max(own.a, 0.001));
}

void main() {
    vec2 here = gl_FragCoord.xy;
    float tone = (tone_at(here) * 2.0 + tone_at(here + vec2(gap * 0.6, 0.0)) + tone_at(here - vec2(gap * 0.6, 0.0)) + tone_at(here + vec2(0.0, gap * 0.6)) + tone_at(here - vec2(0.0, gap * 0.6))) / 6.0;
    tone = clamp((tone - 0.5) * contrast + 0.5, 0.0, 1.0);
    vec2 at = turned(here, angle);
    float soft = 0.9 / gap;
    float line = abs(fract(at.y / gap + follow * tone * 3.0 + 0.12 * sin(at.x / gap * 0.35)) - 0.5) * 2.0;
    float on = 1.0 - smoothstep(-soft, soft, line - (1.0 - tone) * 1.08 + 0.06);
    // A second set of lines crosses them where it is darkest.
    vec2 other = turned(here, angle + 62.0);
    float cross_ = abs(fract(other.y / gap) - 0.5) * 2.0;
    on = max(on, 1.0 - smoothstep(-soft, soft, cross_ - (0.42 - tone) * 1.7));
    float alpha = texture2D(picture, here / u_resolution).a;
    gl_FragColor = vec4(mix(paper, ink, on) * alpha, alpha);
}
