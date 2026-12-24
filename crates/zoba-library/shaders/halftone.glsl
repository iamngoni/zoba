/**
 * Halftone
 * A photograph as dots of one ink, like in a newspaper or on a poster.
 * @for photo
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content
uniform vec3 paper;        // @color @default #FFF4CC @label The paper
uniform vec3 ink;          // @color @default #14110A @label The ink
uniform float cell;        // @range 2, 40 @default 7 @label How coarse the dots are
uniform float angle;       // @range 0, 90 @default 30 @label How the rows of dots are turned
uniform float contrast;    // @range 0.4, 3 @default 1.3 @label Contrast
uniform bool colors;       // @default false @label Dots in the picture's own colours

vec2 turned(vec2 at, float degrees) {
    float angle = radians(degrees);
    return vec2(at.x * cos(angle) + at.y * sin(angle), at.y * cos(angle) - at.x * sin(angle));
}

float brightness(vec3 color) {
    return dot(color, vec3(0.299, 0.587, 0.114));
}

void main() {
    vec2 at = turned(gl_FragCoord.xy, angle) / cell;
    // Each dot has the tone of the picture in its middle.
    vec2 middle = turned((floor(at) + 0.5) * cell, -angle);
    vec4 own = texture2D(picture, clamp(middle / u_resolution, 0.0, 1.0));
    vec3 there = own.a > 0.1 ? own.rgb / own.a : vec3(1.0);
    float tone = clamp((brightness(there) - 0.5) * contrast + 0.5, 0.0, 1.0);
    vec2 from = fract(at) - 0.5;
    float hill = 0.5 + 0.25 * (cos(from.x * 6.2831853) + cos(from.y * 6.2831853));
    float soft = 1.5 / cell;
    float on = smoothstep(tone - soft, tone + soft, hill) * step(tone, 0.985);
    vec3 color = mix(paper, colors ? there : ink, on);
    float alpha = texture2D(picture, gl_FragCoord.xy / u_resolution).a;
    gl_FragColor = vec4(color * alpha, alpha);
}
