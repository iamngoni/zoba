/**
 * Gold
 * Beaten gold: warm bands of light, small dents, and a bright edge.
 * @for material
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D shape; // @sdf

uniform vec3 color;      // @color @default #D9A441 @label The metal
uniform float round;     // @range 1, 60 @default 10 @label How round its edge is
uniform float beaten;    // @range 0, 1 @default 0.3 @label How dented it is
uniform float shine;     // @range 0, 1 @default 0.7 @label How much it shines
uniform float scale;     // @range 0.3, 4 @default 1 @label How large the dents are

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

// Mixes light rather than numbers, so that the middle isn't muddy.
vec3 blend(vec3 from, vec3 to, float part) {
    return sqrt(mix(from * from, to * to, clamp(part, 0.0, 1.0)));
}

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

float dents(vec2 at) {
    return layers(at / (44.0 * scale)) * 0.85 + hills(at / (13.0 * scale)) * 0.15;
}

void main() {
    vec3 field = inside();
    vec2 at = gl_FragCoord.xy;
    float here = dents(at);
    vec2 slope = vec2(dents(at + vec2(1.0, 0.0)) - here, dents(at + vec2(0.0, 1.0)) - here) * 30.0 * scale * beaten;
    float steep = 1.0 - clamp(field.r / round, 0.0, 1.0);
    vec3 way = normalize(vec3(-slope - field.gb * steep * 1.6, 1.0));
    float band = dot(at / max(u_resolution.x, u_resolution.y), vec2(0.8, 0.6)) * 2.6 + dot(way.xy, vec2(-0.7, 1.0)) * 0.55;
    float light = 0.5 + 0.5 * sin(band * 6.2831853 + 0.7);
    vec3 dark = color * color * 0.6;
    vec3 bright = blend(color, vec3(1.0, 0.98, 0.94), 0.72);
    vec3 own = blend(dark, color, smoothstep(0.0, 0.42, light));
    own = blend(own, bright, smoothstep(0.45, 1.0, light) * (0.35 + 0.65 * shine));
    float glint = pow(max(dot(way, normalize(vec3(-0.5, 0.7, 0.75))), 0.0), 26.0);
    own += shine * glint * 0.42;
    own *= 1.0 - 0.3 * (1.0 - smoothstep(0.0, 1.5, field.r));
    gl_FragColor = vec4(clamp(own, 0.0, 1.0), 1.0);
}
