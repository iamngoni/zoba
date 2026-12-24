/**
 * Submerge
 * The lower part stands in water: it bends, takes the water's colour, and light plays on the
 * surface.
 * @for effect
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content

uniform float u_time;
uniform vec3 water;        // @color @default #0F6E8C @label The water
uniform float level;       // @range 0, 1 @default 0.45 @label How high it stands
uniform float amount;      // @range 0, 1 @default 0.5 @label How strong its colour is
uniform float bend;        // @range 0, 2 @default 0.6 @label How much things bend in it
uniform float speed;       // @range 0, 3 @default 1 @label How fast it moves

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

vec2 turned(vec2 at, float degrees) {
    float angle = radians(degrees);
    return vec2(at.x * cos(angle) + at.y * sin(angle), at.y * cos(angle) - at.x * sin(angle));
}

void main() {
    vec2 at = gl_FragCoord.xy;
    float time = u_time * speed;
    float line = level * u_resolution.y + 3.5 * sin(at.x * 0.021 + time * 1.3) + 2.0 * sin(at.x * 0.047 - time * 1.9);
    float deep = line - at.y;
    vec4 own = texture2D(picture, at / u_resolution);
    if (deep > 0.0) {
        float wave = hills(vec2(at.x * 0.012 + time * 0.2, at.y * 0.05 - time * 0.5)) - 0.5;
        float fine = sin(at.y * 0.16 + time * 2.2 + hills(at * 0.02) * 7.0);
        vec2 shift = vec2(wave * 26.0 + fine * 2.4, wave * 8.0) * bend * min(deep / 24.0, 1.0);
        own = texture2D(picture, clamp((at + shift) / u_resolution, 0.0, 1.0));
        float far = clamp(deep / u_resolution.y, 0.0, 1.0);
        vec3 tone = mix(water * 1.25, water * 0.5, far);
        own.rgb = mix(own.rgb, tone * own.a, amount * (0.55 + 0.6 * far));
        // Light that waves gather: thin lines where two surfaces are as high.
        vec2 net = vec2(at.x * 0.026, at.y * 0.05);
        net += 1.6 * vec2(hills(net * 0.8 + time * 0.2), hills(net * 0.8 + 40.0 - time * 0.2));
        float between = abs(hills(turned(net, 31.0)) - hills(turned(net, 74.0) * 1.2 + 20.0));
        own.rgb += (1.0 - smoothstep(0.0, 0.09, between)) * 0.15 * (1.0 - far) * own.a;
    }
    float rim = 1.0 - smoothstep(0.0, 1.8, abs(deep));
    own.rgb = mix(own.rgb, vec3(0.92, 0.99, 1.0) * own.a, rim * 0.75);
    gl_FragColor = vec4(clamp(own.rgb, 0.0, own.a), own.a);
}
