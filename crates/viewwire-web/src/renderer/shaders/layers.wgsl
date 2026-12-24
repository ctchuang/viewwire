// The WebGPU renderer's shader. A WGSL port of the GLSL in layers.vert and
// layers.frag: the two must draw the same pixels, so a change to one needs
// the same change to the other.

// One row per gradient: two vectors of stop positions, then the stops'
// premultiplied colors. Unused stops repeat the last one.
@group(0) @binding(1) var<storage, read> gradients: array<vec4<f32>>;
@group(0) @binding(2) var text_sampler: sampler;
// The text of a text quad, the image of an image quad, or the picture of a
// picture quad; a placeholder for other quads.
@group(1) @binding(0) var text_texture: texture_2d<f32>;

const GRADIENT_TEXELS: u32 = 10u;
const MAX_STOPS: u32 = 8u;

struct VertexInput {
    // Homogeneous clip x, y, and w. Depth is not used: layers are drawn in
    // tree order.
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    // Position in the layer's coordinates, in logical pixels.
    @location(2) local: vec2<f32>,
    // Size of the layer's frame, which text is clipped to and a shadow is
    // hidden under.
    @location(3) frame_size: vec2<f32>,
    // The rectangle that a shadow blurs: x, y, width, height. For a
    // gradient, its geometry in fractions of the frame: start and end, or
    // center and radii. For an image through a lens: its strength and radii.
    @location(4) rect: vec4<f32>,
    // x: the standard deviation of a shadow's blur, or for a gradient, its
    // row. y: the radius of the corners of the frame and of the shadow's
    // rectangle. z: the kind of quad, 0: fill, 1: text, 2: shadow, 3: linear
    // gradient, 4: radial gradient, 5: offscreen image through a lens,
    // 6: downloaded picture.
    @location(5) shape: vec3<f32>,
    @location(6) color: vec4<f32>,
    // The highlight: the vector toward the eye (not normalized), the unit
    // normal, the unit vector toward the light, the strength (0 for none),
    // the shininess, and the brightness, which the highlight is multiplied
    // by and colors are clamped to.
    @location(7) toward_eye: vec3<f32>,
    @location(8) normal: vec3<f32>,
    @location(9) light: vec3<f32>,
    @location(10) specular: vec3<f32>,
    // The position in each clipping layer's coordinates, homogeneous x, y,
    // and w, and the clip's width, height, and corner radius, all -1 for no
    // clip.
    @location(11) clip0: vec3<f32>,
    @location(12) clip0_box: vec3<f32>,
    @location(13) clip1: vec3<f32>,
    @location(14) clip1_box: vec3<f32>,
}

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) local: vec2<f32>,
    @location(2) @interpolate(flat) frame_size: vec2<f32>,
    @location(3) @interpolate(flat) rect: vec4<f32>,
    @location(4) @interpolate(flat) sigma: f32,
    @location(5) @interpolate(flat) corner_radius: f32,
    @location(6) @interpolate(flat) kind: u32,
    @location(7) color: vec4<f32>,
    @location(8) toward_eye: vec3<f32>,
    @location(9) @interpolate(flat) normal: vec3<f32>,
    @location(10) @interpolate(flat) light: vec3<f32>,
    @location(11) @interpolate(flat) specular: vec3<f32>,
    @location(12) clip0: vec3<f32>,
    @location(13) @interpolate(flat) clip0_box: vec3<f32>,
    @location(14) clip1: vec3<f32>,
    @location(15) @interpolate(flat) clip1_box: vec3<f32>,
}

@vertex
fn vertex_main(a: VertexInput) -> Varyings {
    var v: Varyings;
    v.position = vec4<f32>(a.position.xy, 0.0, a.position.z);
    v.uv = a.uv;
    v.local = a.local;
    v.frame_size = a.frame_size;
    v.rect = a.rect;
    v.sigma = a.shape.x;
    v.corner_radius = a.shape.y;
    v.kind = u32(a.shape.z + 0.5);
    v.color = a.color;
    v.toward_eye = a.toward_eye;
    v.normal = a.normal;
    v.light = a.light;
    v.specular = a.specular;
    v.clip0 = a.clip0;
    v.clip0_box = a.clip0_box;
    v.clip1 = a.clip1;
    v.clip1_box = a.clip1_box;
    return v;
}

// The gradient's premultiplied color at parameter t: interpolated between
// the stops around t, and the first or last stop's color beyond them.
fn gradient_color(row: u32, t: f32) -> vec4<f32> {
    let base = row * GRADIENT_TEXELS;
    let low = gradients[base];
    let high = gradients[base + 1u];
    var positions = array<f32, 8>(low.x, low.y, low.z, low.w, high.x, high.y, high.z, high.w);
    var color = gradients[base + 2u];
    for (var i = 1u; i < MAX_STOPS; i++) {
        let next = gradients[base + 2u + i];
        let span = positions[i] - positions[i - 1u];
        var f = step(positions[i], t);
        if (span > 0.0) {
            f = clamp((t - positions[i - 1u]) / span, 0.0, 1.0);
        }
        color = mix(color, next, f);
    }
    return color;
}

// The gradient parameter at local, in the frame's logical pixels: along the
// line from start to end, or the distance from the center in units of the
// ellipse's radii. Degenerate geometry gives 1.
fn gradient_parameter(v: Varyings) -> f32 {
    if (v.kind == 3u) {
        let start = v.rect.xy * v.frame_size;
        let along = v.rect.zw * v.frame_size - start;
        let length_squared = dot(along, along);
        if (length_squared > 0.0) {
            return dot(v.local - start, along) / length_squared;
        }
        return 1.0;
    }
    let radius = v.rect.zw * v.frame_size;
    if (radius.x <= 0.0 || radius.y <= 0.0) {
        return 1.0;
    }
    return length((v.local - v.rect.xy * v.frame_size) / radius);
}

// The error function, to within about 5e-4 (Abramowitz and Stegun 7.1.27).
fn erf2(x: vec2<f32>) -> vec2<f32> {
    let s = sign(x);
    let a = abs(x);
    var t = 1.0 + (0.278393 + (0.230389 + 0.078108 * a * a) * a) * a;
    t *= t;
    return s - s / (t * t);
}

// Signed distance from p to the edge of the rectangle from the origin to
// size with corners of radius r: negative inside.
fn rounded_rect_distance(p: vec2<f32>, size: vec2<f32>, r: f32) -> f32 {
    let half_size = size * 0.5;
    let q = abs(p - half_size) - half_size + r;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// How much of the fragment's pixel lies inside a rounded rectangle, from the
// signed distance to its edge, so that its edge is antialiased. dx and dy
// are the derivatives of p across the screen.
fn rounded_rect_coverage(p: vec2<f32>, size: vec2<f32>, r: f32, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    let d = rounded_rect_distance(p, size, r);
    let change = vec2<f32>(
        rounded_rect_distance(p + dx, size, r) - d,
        rounded_rect_distance(p + dy, size, r) - d,
    );
    let pixel = max(length(change), 1e-4);
    return clamp(0.5 - d / pixel, 0.0, 1.0);
}

// How much of the fragment's pixel lies inside the rectangle from the
// origin to size with corners of radius r.
fn rect_coverage(p: vec2<f32>, size: vec2<f32>, r: f32, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    if (r > 0.0) {
        return rounded_rect_coverage(p, size, r, dx, dy);
    }
    let pixel = max(abs(dx) + abs(dy), vec2<f32>(1e-4));
    let inside = clamp(min(p, size - p) / pixel + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    return inside.x * inside.y;
}

// How much of the fragment's pixel lies inside the frame.
fn frame_coverage(v: Varyings, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    return rect_coverage(v.local, v.frame_size, v.corner_radius, dx, dy);
}

// How much of the fragment's pixel lies inside a clip whose width, height,
// and corner radius are box, at p in its coordinates.
fn clip_coverage(p: vec2<f32>, box: vec3<f32>, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    if (box.x < 0.0) {
        return 1.0;
    }
    return rect_coverage(p, box.xy, box.z, dx, dy);
}

// Where a lens with strength and radii in v.rect shows the image at uv, in
// fractions of the frame: magnified toward the center of the ellipse,
// unchanged outside it.
fn lens_uv(v: Varyings) -> vec2<f32> {
    let radius = v.rect.yz;
    if (radius.x <= 0.0 || radius.y <= 0.0) {
        return v.uv;
    }
    let d = v.uv - 0.5;
    let r = length(d / radius);
    if (r >= 1.0) {
        return v.uv;
    }
    return 0.5 + d * (1.0 - v.rect.x * (1.0 - r * r));
}

fn gaussian(x: f32, sigma: f32) -> f32 {
    return exp(-(x * x) / (2.0 * sigma * sigma)) / (2.50662827 * sigma);
}

// The integral along x of the blurred rounded rectangle on the row y, with
// p relative to the rectangle's center: on each row the rectangle is an
// interval, whose blur is a difference of erf.
fn blurred_rounded_row(x: f32, y: f32, half_size: vec2<f32>, r: f32, sigma: f32) -> f32 {
    let delta = min(half_size.y - r - abs(y), 0.0);
    let curved = half_size.x - r + sqrt(max(0.0, r * r - delta * delta));
    let integral = 0.5 + 0.5 * erf2((x + vec2<f32>(-curved, curved)) * (0.70710678 / sigma));
    return integral.y - integral.x;
}

// Coverage at local of rect, with rounded corners, blurred by a Gaussian.
// Without corners the blur factors into one integral per axis. With corners
// it does not: the integral along x is exact per row, and the one along y is
// approximated by sampling rows within three standard deviations.
fn blurred_rect(v: Varyings, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    let p = v.local - v.rect.xy;
    let r = min(v.corner_radius, 0.5 * min(v.rect.z, v.rect.w));
    let sigma = v.sigma;
    if (sigma < 0.01) {
        return rounded_rect_coverage(p, v.rect.zw, r, dx, dy);
    }
    if (r <= 0.0) {
        let k = 0.70710678 / sigma;
        let integral = 0.5 * (erf2(p * k) - erf2((p - v.rect.zw) * k));
        return integral.x * integral.y;
    }
    let half_size = 0.5 * v.rect.zw;
    let q = p - half_size;
    let low = q.y - half_size.y;
    let high = q.y + half_size.y;
    let start = clamp(-3.0 * sigma, low, high);
    let end = clamp(3.0 * sigma, low, high);
    let samples = 6;
    let row_step = (end - start) / f32(samples);
    var y = start + row_step * 0.5;
    var value = 0.0;
    for (var i = 0; i < samples; i++) {
        value += blurred_rounded_row(q.x, q.y - y, half_size, r, sigma) * gaussian(y, sigma) * row_step;
        y += row_step;
    }
    return value;
}

@fragment
fn fragment_main(v: Varyings) -> @location(0) vec4<f32> {
    // In uniform control flow, before any branch.
    let dx = dpdx(v.local);
    let dy = dpdy(v.local);
    let clip0 = v.clip0.xy / v.clip0.z;
    let clip0_dx = dpdx(clip0);
    let clip0_dy = dpdy(clip0);
    let clip1 = v.clip1.xy / v.clip1.z;
    let clip1_dx = dpdx(clip1);
    let clip1_dy = dpdy(clip1);
    let uv = select(v.uv, lens_uv(v), v.kind == 5u);
    let texel = textureSample(text_texture, text_sampler, uv);

    var coverage = 1.0;
    var color = v.color;
    if (v.kind == 0u || v.kind == 3u || v.kind == 4u) {
        if (v.corner_radius > 0.0) {
            coverage = frame_coverage(v, dx, dy);
        }
        if (v.kind != 0u) {
            color = gradient_color(u32(v.sigma + 0.5), gradient_parameter(v));
        }
    } else if (v.kind == 5u) {
        color = texel * v.color.a;
        coverage = frame_coverage(v, dx, dy);
    } else if (v.kind == 6u) {
        // Premultiplied, tinted by the light and opacity.
        color = texel * v.color;
        coverage = frame_coverage(v, dx, dy);
    } else if (v.kind == 1u) {
        coverage = texel.a;
        if (v.corner_radius > 0.0) {
            coverage *= frame_coverage(v, dx, dy);
        } else if (any(v.local < vec2<f32>(0.0)) || any(v.local > v.frame_size)) {
            discard;
        }
    } else if (v.kind == 2u) {
        // A shadow is only drawn outside the frame, so it does not show
        // through a translucent background.
        coverage = blurred_rect(v, dx, dy) * (1.0 - frame_coverage(v, dx, dy));
    }
    if (v.specular.x > 0.0) {
        // Blinn-Phong, as Highlight::at in the display core.
        let half_vector = normalize(v.light + normalize(v.toward_eye));
        let highlight = v.specular.x * pow(max(dot(v.normal, half_vector), 0.0), v.specular.y);
        // Up to the brightness, or to the color itself if it is brighter.
        let brightness = v.specular.z * color.a;
        let limit = max(color.rgb, vec3<f32>(brightness));
        color = vec4<f32>(min(color.rgb + highlight * brightness, limit), color.a);
    }
    coverage *= clip_coverage(clip0, v.clip0_box, clip0_dx, clip0_dy)
        * clip_coverage(clip1, v.clip1_box, clip1_dx, clip1_dy);
    return color * coverage;
}
