#version 300 es
// The WebGL 2 renderer's fragment shader; see layers.vert.
precision highp float;
in vec2 v_uv;
in vec2 v_local;
flat in vec2 v_box;
flat in vec4 v_rect;
flat in float v_sigma;
flat in float v_corner_radius;
flat in int v_kind;
in vec4 v_color;
in vec3 v_toward_eye;
flat in vec3 v_normal;
flat in vec3 v_light;
flat in vec3 v_specular;
in vec3 v_clip0;
flat in vec3 v_clip0_box;
in vec3 v_clip1;
flat in vec3 v_clip1_box;
uniform sampler2D u_texture;
// One row per gradient: two texels of stop positions, then the stops'
// premultiplied colors. Unused stops repeat the last one.
uniform highp sampler2D u_gradients;
out vec4 o_color;

const int MAX_STOPS = 8;

// The gradient's premultiplied color at parameter t: interpolated between
// the stops around t, and the first or last stop's color beyond them.
vec4 gradient_color(float t) {
    int row = int(v_sigma + 0.5);
    vec4 low = texelFetch(u_gradients, ivec2(0, row), 0);
    vec4 high = texelFetch(u_gradients, ivec2(1, row), 0);
    float positions[MAX_STOPS] =
        float[MAX_STOPS](low.x, low.y, low.z, low.w, high.x, high.y, high.z, high.w);
    vec4 color = texelFetch(u_gradients, ivec2(2, row), 0);
    for (int i = 1; i < MAX_STOPS; i++) {
        vec4 next = texelFetch(u_gradients, ivec2(2 + i, row), 0);
        float span = positions[i] - positions[i - 1];
        float f = span > 0.0
            ? clamp((t - positions[i - 1]) / span, 0.0, 1.0)
            : step(positions[i], t);
        color = mix(color, next, f);
    }
    return color;
}

// The gradient parameter at v_local, in the frame's logical pixels: along
// the line from start to end, or the distance from the center in units of
// the ellipse's radii. Degenerate geometry gives 1.
float gradient_parameter() {
    if (v_kind == 3) {
        vec2 start = v_rect.xy * v_box;
        vec2 along = v_rect.zw * v_box - start;
        float length_squared = dot(along, along);
        return length_squared > 0.0 ? dot(v_local - start, along) / length_squared : 1.0;
    }
    vec2 radius = v_rect.zw * v_box;
    if (radius.x <= 0.0 || radius.y <= 0.0) {
        return 1.0;
    }
    return length((v_local - v_rect.xy * v_box) / radius);
}

// The error function, to within about 5e-4 (Abramowitz and Stegun 7.1.27).
vec2 erf(vec2 x) {
    vec2 s = sign(x);
    vec2 a = abs(x);
    vec2 t = 1.0 + (0.278393 + (0.230389 + 0.078108 * a * a) * a) * a;
    t *= t;
    return s - s / (t * t);
}

// Signed distance from p to the edge of the rectangle from the origin to
// size with corners of radius r: negative inside.
float rounded_rect_distance(vec2 p, vec2 size, float r) {
    vec2 half_size = size * 0.5;
    vec2 q = abs(p - half_size) - half_size + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

// The derivatives of v_local across the screen, taken at the start of main,
// in uniform control flow. Window y points up in WebGL and down in WebGPU,
// so dFdy is negated to step to the same neighbor as the WGSL shader.
vec2 local_dx;
vec2 local_dy;

// How much of the fragment's pixel lies inside a rounded rectangle, from the
// signed distance to its edge, so that its edge is antialiased. As in the
// WGSL shader, the distance is measured again one pixel over rather than
// differentiated, which differs where a corner is narrower than a pixel.
// dx and dy are the derivatives of p across the screen.
float rounded_rect_coverage(vec2 p, vec2 size, float r, vec2 dx, vec2 dy) {
    float d = rounded_rect_distance(p, size, r);
    vec2 change = vec2(
        rounded_rect_distance(p + dx, size, r) - d,
        rounded_rect_distance(p + dy, size, r) - d
    );
    float pixel = max(length(change), 1e-4);
    return clamp(0.5 - d / pixel, 0.0, 1.0);
}

// How much of the fragment's pixel lies inside the rectangle from the
// origin to size with corners of radius r.
float rect_coverage(vec2 p, vec2 size, float r, vec2 dx, vec2 dy) {
    if (r > 0.0) {
        return rounded_rect_coverage(p, size, r, dx, dy);
    }
    vec2 pixel = max(abs(dx) + abs(dy), vec2(1e-4));
    vec2 inside = clamp(min(p, size - p) / pixel + 0.5, 0.0, 1.0);
    return inside.x * inside.y;
}

// How much of the fragment's pixel lies inside the frame.
float frame_coverage() {
    return rect_coverage(v_local, v_box, v_corner_radius, local_dx, local_dy);
}

// How much of the fragment's pixel lies inside a clip whose width, height,
// and corner radius are box, at p in its coordinates.
float clip_coverage(vec2 p, vec3 box, vec2 dx, vec2 dy) {
    if (box.x < 0.0) {
        return 1.0;
    }
    return rect_coverage(p, box.xy, box.z, dx, dy);
}

// Where a lens with strength and radii in v_rect shows the image at uv, in
// fractions of the frame: magnified toward the center of the ellipse,
// unchanged outside it.
vec2 lens_uv(vec2 uv) {
    vec2 radius = v_rect.yz;
    if (radius.x <= 0.0 || radius.y <= 0.0) {
        return uv;
    }
    vec2 d = uv - 0.5;
    float r = length(d / radius);
    if (r >= 1.0) {
        return uv;
    }
    return 0.5 + d * (1.0 - v_rect.x * (1.0 - r * r));
}

float gaussian(float x, float sigma) {
    return exp(-(x * x) / (2.0 * sigma * sigma)) / (2.50662827 * sigma);
}

// The integral along x of the blurred rounded rectangle on the row y, with
// p relative to the rectangle's center: on each row the rectangle is an
// interval, whose blur is a difference of erf.
float blurred_rounded_row(float x, float y, vec2 half_size, float r) {
    float delta = min(half_size.y - r - abs(y), 0.0);
    float curved = half_size.x - r + sqrt(max(0.0, r * r - delta * delta));
    vec2 integral = 0.5 + 0.5 * erf((x + vec2(-curved, curved)) * (0.70710678 / v_sigma));
    return integral.y - integral.x;
}

// Coverage at v_local of v_rect, with rounded corners, blurred by a
// Gaussian. Without corners the blur factors into one integral per axis.
// With corners it does not: the integral along x is exact per row, and the
// one along y is approximated by sampling rows within three standard
// deviations.
float blurred_rect() {
    vec2 p = v_local - v_rect.xy;
    float r = min(v_corner_radius, 0.5 * min(v_rect.z, v_rect.w));
    if (v_sigma < 0.01) {
        return rounded_rect_coverage(p, v_rect.zw, r, local_dx, local_dy);
    }
    if (r <= 0.0) {
        float k = 0.70710678 / v_sigma;
        vec2 integral = 0.5 * (erf(p * k) - erf((p - v_rect.zw) * k));
        return integral.x * integral.y;
    }
    vec2 half_size = 0.5 * v_rect.zw;
    vec2 q = p - half_size;
    float low = q.y - half_size.y;
    float high = q.y + half_size.y;
    float start = clamp(-3.0 * v_sigma, low, high);
    float end = clamp(3.0 * v_sigma, low, high);
    const int SAMPLES = 6;
    float row_step = (end - start) / float(SAMPLES);
    float y = start + row_step * 0.5;
    float value = 0.0;
    for (int i = 0; i < SAMPLES; i++) {
        value += blurred_rounded_row(q.x, q.y - y, half_size, r) * gaussian(y, v_sigma) * row_step;
        y += row_step;
    }
    return value;
}

void main() {
    local_dx = dFdx(v_local);
    local_dy = -dFdy(v_local);
    vec2 clip0 = v_clip0.xy / v_clip0.z;
    vec2 clip0_dx = dFdx(clip0);
    vec2 clip0_dy = -dFdy(clip0);
    vec2 clip1 = v_clip1.xy / v_clip1.z;
    vec2 clip1_dx = dFdx(clip1);
    vec2 clip1_dy = -dFdy(clip1);
    float coverage = 1.0;
    vec4 color = v_color;
    if (v_kind == 0 || v_kind == 3 || v_kind == 4) {
        if (v_corner_radius > 0.0) {
            coverage = frame_coverage();
        }
        if (v_kind != 0) {
            color = gradient_color(gradient_parameter());
        }
    } else if (v_kind == 5) {
        // An image drawn into a framebuffer has its first row at the bottom,
        // so v is flipped.
        vec2 uv = lens_uv(v_uv);
        color = texture(u_texture, vec2(uv.x, 1.0 - uv.y)) * v_color.a;
        coverage = frame_coverage();
    } else if (v_kind == 6) {
        // Premultiplied, tinted by the light and opacity.
        color = texture(u_texture, v_uv) * v_color;
        coverage = frame_coverage();
    } else if (v_kind == 1) {
        coverage = texture(u_texture, v_uv).a;
        if (v_corner_radius > 0.0) {
            coverage *= frame_coverage();
        } else if (any(lessThan(v_local, vec2(0.0))) || any(greaterThan(v_local, v_box))) {
            discard;
        }
    } else if (v_kind == 2) {
        // A shadow is only drawn outside the frame, so it does not show
        // through a translucent background.
        coverage = blurred_rect() * (1.0 - frame_coverage());
    }
    if (v_specular.x > 0.0) {
        // Blinn-Phong, as Highlight::at in the display core.
        vec3 half_vector = normalize(v_light + normalize(v_toward_eye));
        float highlight =
            v_specular.x * pow(max(dot(v_normal, half_vector), 0.0), v_specular.y);
        // Up to the brightness, or to the color itself if it is brighter.
        float brightness = v_specular.z * color.a;
        color.rgb = min(color.rgb + highlight * brightness, max(color.rgb, vec3(brightness)));
    }
    coverage *= clip_coverage(clip0, v_clip0_box, clip0_dx, clip0_dy)
        * clip_coverage(clip1, v_clip1_box, clip1_dx, clip1_dy);
    o_color = color * coverage;
}
