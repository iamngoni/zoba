/**
 * Frosted
 * Milky glass with a fine grain. Text on it can be read, whatever is behind it.
 * @for glass
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D backdrop; // @backdrop
uniform sampler2D shape;    // @sdf
uniform vec3 tint;          // @color @default #FFFFFF @label The colour of the glass
uniform float amount;       // @range 0, 1 @default 0.35 @label How strong its colour is
uniform float blur;         // @range 0, 60 @default 22 @label How blurred things are behind it
uniform float grain;        // @range 0, 1 @default 0.35 @label Grain
uniform float shine;        // @range 0, 1 @default 0.6 @label How bright its edge is

// The same number from 0 to 1 for the same place, and no pattern in it.
float chance(vec2 at) {
    vec2 own = fract(at * vec2(0.7548777, 0.5698403));
    own += dot(own, own.yx + vec2(27.31, 41.77));
    return fract((own.x * 7.13 + 1.7) * (own.y * 5.71 + 3.3));
}

vec3 grainy(vec3 color, float amount) {
    return clamp(color + (chance(floor(gl_FragCoord.xy) + 0.5) - 0.5) * 0.18 * amount, 0.0, 1.0);
}

vec3 behind(vec2 at) {
    vec4 own = texture2D(backdrop, clamp(at / u_resolution, 0.0, 1.0));
    return own.rgb / max(own.a, 0.001);
}

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

void main() {
    vec3 field = inside();
    float turn = chance(gl_FragCoord.xy) * 6.2831853;
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 32; i++) {
        float n = float(i) + 0.5;
        float angle = turn + n * 2.3999632;
        vec3 there = behind(gl_FragCoord.xy + vec2(cos(angle), sin(angle)) * sqrt(n / 32.0) * blur * 1.6);
        sum += there * there;
    }
    vec3 color = mix(sqrt(sum / 32.0), tint, amount);
    float light = field.g * 0.35 - field.b * 0.65;
    float rim = 1.0 - smoothstep(0.5, 1.7, field.r);
    color += shine * rim * (0.32 + 0.5 * max(light, 0.0));
    color += shine * 0.09 * smoothstep(-0.3, 1.0, gl_FragCoord.y / u_resolution.y);
    gl_FragColor = vec4(grainy(color, grain), 1.0);
}
