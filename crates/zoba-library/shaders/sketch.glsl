/**
 * Sketch
 * Everything redrawn by hand: pencil lines where colours meet, and strokes in the shadows.
 * @for effect
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content

uniform vec3 paper;        // @color @default #F7F3EA @label The paper
uniform vec3 pencil;       // @color @default #2C2A33 @label The pencil
uniform float gap;         // @range 3, 24 @default 6 @label How far apart the strokes are
uniform float lines;       // @range 0, 1 @default 0.8 @label How strong the outlines are
uniform float tones;       // @range 0, 1 @default 0.6 @label How dark the shadows are
uniform float keep;        // @range 0, 1 @default 0.15 @label How much colour stays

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

vec2 turned(vec2 at, float degrees) {
    float angle = radians(degrees);
    return vec2(at.x * cos(angle) + at.y * sin(angle), at.y * cos(angle) - at.x * sin(angle));
}

float brightness(vec3 color) {
    return dot(color, vec3(0.299, 0.587, 0.114));
}

vec3 seen(vec2 at) {
    vec4 own = texture2D(picture, clamp(at / u_resolution, 0.0, 1.0));
    return mix(paper, own.rgb / max(own.a, 0.001), own.a);
}

float strokes(vec2 at, float angle, float tone) {
    vec2 own = turned(at, angle);
    own.y += (hills(own * vec2(0.02, 0.05)) - 0.5) * gap * 0.9;
    float line = abs(fract(own.y / gap) - 0.5) * 2.0;
    float pressed = 0.55 + 0.45 * hills(own * vec2(0.03, 0.7));
    return (1.0 - smoothstep(tone * 0.75, tone * 0.75 + 0.3, line)) * step(0.02, tone) * pressed;
}

void main() {
    // The hand isn't quite steady.
    vec2 at = gl_FragCoord.xy + (vec2(hills(gl_FragCoord.xy * 0.035), hills(gl_FragCoord.xy * 0.035 + 80.0)) - 0.5) * 3.0;
    vec3 here = seen(at);
    float right = length(seen(at + vec2(1.2, 0.0)) - seen(at - vec2(1.2, 0.0)));
    float up = length(seen(at + vec2(0.0, 1.2)) - seen(at - vec2(0.0, 1.2)));
    float edge = smoothstep(0.08, 0.5, length(vec2(right, up)));
    float dark = 1.0 - brightness(here);
    float on = strokes(gl_FragCoord.xy, 38.0, clamp(dark * 1.3 - 0.25, 0.0, 1.0));
    on = max(on, strokes(gl_FragCoord.xy, -28.0, clamp(dark * 1.7 - 0.85, 0.0, 1.0)));
    float tooth = 0.72 + 0.55 * layers(gl_FragCoord.xy * 0.55);
    float mark = max(edge * lines, on * tones) * tooth;
    vec3 color = mix(mix(paper, here * paper, keep), pencil, clamp(mark, 0.0, 1.0));
    float alpha = texture2D(picture, gl_FragCoord.xy / u_resolution).a;
    gl_FragColor = vec4(color * alpha, alpha);
}
