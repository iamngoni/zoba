/**
 * Oil paint
 * Everything painted with a brush: small things melt together and edges stay.
 * @for effect
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content

uniform float size;        // @range 1, 12 @default 5 @label How broad the brush is
uniform float relief;      // @range 0, 1 @default 0.35 @label How thick the paint is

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

float brightness(vec3 color) {
    return dot(color, vec3(0.299, 0.587, 0.114));
}

void main() {
    // Four quarters around each place. The calmest one gives the colour.
    vec4 best = vec4(0.0);
    float calmest = 9.0;
    for (int side = 0; side < 4; side++) {
        vec2 way = vec2(side == 0 || side == 3 ? 1.0 : -1.0, side < 2 ? 1.0 : -1.0);
        vec4 sum = vec4(0.0);
        float squares = 0.0;
        float light = 0.0;
        for (int y = 0; y < 4; y++) {
            for (int x = 0; x < 4; x++) {
                vec4 own = texture2D(picture, clamp((gl_FragCoord.xy + way * vec2(float(x), float(y)) * size * 0.34) / u_resolution, 0.0, 1.0));
                float tone = brightness(own.rgb);
                sum += own;
                light += tone;
                squares += tone * tone;
            }
        }
        light /= 16.0;
        float restless = squares / 16.0 - light * light;
        if (restless < calmest) {
            calmest = restless;
            best = sum / 16.0;
        }
    }
    // Strokes run across the way colours change.
    float tone = brightness(best.rgb);
    vec2 at = gl_FragCoord.xy / size;
    float lie = tone * 5.0 + hills(at * 0.12) * 3.0;
    vec2 along = vec2(at.x * cos(lie) + at.y * sin(lie), at.y * cos(lie) - at.x * sin(lie));
    float ridge = layers(along * vec2(0.22, 1.7)) - 0.5;
    vec3 color = best.rgb * (1.0 + ridge * relief * 0.75);
    gl_FragColor = vec4(clamp(color, 0.0, best.a), best.a);
}
