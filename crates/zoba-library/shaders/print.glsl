/**
 * Print
 * A small print that repeats, as on indigo cotton: flowers of dots, stars or arrows. For
 * borders, covers and wrapping.
 * @for ground
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 cloth; // @color @default #27348B @label The cloth
uniform vec3 dye;   // @color @default #FBF6E9 @label What is printed on it
uniform float sort; // @range 0, 2 @default 0 @label 0 flowers of dots, 1 stars, 2 arrows
uniform float cell; // @range 20, 200 @default 64 @label How often it repeats
uniform float worn; // @range 0, 1 @default 0.15 @label How uneven the print is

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

const float ROUND = 6.2831853;

// How far a place is from the closest of some dots on a ring.
float dots(vec2 at, float count, float ring, float size) {
    float step_ = ROUND / count;
    float angle = mod(atan(at.y, at.x) + step_ * 0.5, step_) - step_ * 0.5;
    return length(length(at) * vec2(cos(angle), sin(angle)) - vec2(ring, 0.0)) - size;
}

void main() {
    vec2 at = gl_FragCoord.xy / cell;
    float far = 1.0;
    if (sort < 1.5) {
        // Every second column starts half a step lower.
        at.y += 0.5 * mod(floor(at.x), 2.0);
        vec2 own = fract(at) - 0.5;
        if (sort < 0.5) {
            far = min(dots(own, 12.0, 0.36, 0.028), dots(own, 6.0, 0.2, 0.042));
            far = min(far, length(own) - 0.06);
        } else {
            float angle = atan(own.y, own.x);
            float star = length(own) - (0.24 + 0.09 * cos(angle * 8.0));
            far = max(star, 0.13 - length(own));
            far = min(far, length(own) - 0.055);
            far = min(far, dots(own, 8.0, 0.41, 0.022));
        }
        // One dot in each gap. Columns that are moved by half meet other gaps.
        vec2 side = vec2(0.5 - abs(own.x), min(abs(own.y), 0.5 - abs(own.y)));
        far = min(far, length(side) - 0.04);
    } else {
        vec2 own = vec2(abs(fract(at.x) - 0.5), at.y);
        float row = fract((own.y + own.x) * 2.0);
        far = abs(row - 0.5) * 0.5 - 0.11;
        far = min(far, max(length(vec2(fract(at.x * 6.0) - 0.5, fract((own.y + own.x) * 2.0 + 0.5) - 0.5)) / 6.0 - 0.03, -1.0));
    }
    float soft = 0.7 / cell;
    float ink = 1.0 - smoothstep(-soft, soft, far + worn * 0.03 * (hills(gl_FragCoord.xy * 0.4) - 0.5));
    ink *= 1.0 - worn * 0.5 * hills(gl_FragCoord.xy * 0.13);
    vec3 ground = cloth * (1.0 - worn * 0.25 * (hills(gl_FragCoord.xy * vec2(0.9, 0.2)) - 0.3));
    gl_FragColor = vec4(mix(ground, dye, ink), 1.0);
}
