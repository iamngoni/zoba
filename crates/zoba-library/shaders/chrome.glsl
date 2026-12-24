/**
 * Chrome
 * Polished metal that mirrors a sky and the ground below it.
 * @for material
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D shape; // @sdf

uniform vec3 sky;        // @color @default #8FC4F2 @label The sky it mirrors
uniform vec3 ground;     // @color @default #4A3B33 @label The ground it mirrors
uniform float round;     // @range 2, 80 @default 20 @label How round its edge is
uniform float contrast;  // @range 0.3, 1.5 @default 1 @label Contrast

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

// Mixes light rather than numbers, so that the middle isn't muddy.
vec3 blend(vec3 from, vec3 to, float part) {
    return sqrt(mix(from * from, to * to, clamp(part, 0.0, 1.0)));
}

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

vec3 around(float up) {
    // White at the horizon, darkest right below it.
    vec3 above = blend(vec3(1.0), sky, smoothstep(0.02, 0.75, up));
    above = blend(above, sky * sky * 0.6, smoothstep(0.7, 1.0, up));
    vec3 below = blend(ground * 0.28, blend(ground, vec3(1.0, 0.94, 0.85), 0.55), smoothstep(-0.02, -0.85, up));
    return mix(below, above, smoothstep(-0.012, 0.012, up));
}

void main() {
    vec3 field = inside();
    float from = clamp(field.r / round, 0.0, 1.0);
    float steep = pow(1.0 - from, 0.8);
    vec2 at = gl_FragCoord.xy / u_resolution;
    // The flat part mirrors as well, bent a little by dents.
    float flat_ = (at.y - 0.5) * 0.85 + (hills(vec2(at.x * 2.6, at.y * 1.2)) - 0.5) * 0.3;
    float up = mix(flat_, -field.b, smoothstep(0.0, 1.0, steep));
    vec3 own = around(clamp(up, -1.0, 1.0));
    own = clamp((own - 0.5) * contrast + 0.5, 0.0, 1.0);
    float glint = pow(max(dot(normalize(vec3(-field.gb * steep, 0.45)), normalize(vec3(-0.6, 0.75, 0.3))), 0.0), 24.0);
    own += glint * 0.7;
    own *= 1.0 - 0.45 * (1.0 - smoothstep(0.0, 1.5, field.r));
    gl_FragColor = vec4(clamp(own, 0.0, 1.0), 1.0);
}
