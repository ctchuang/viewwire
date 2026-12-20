//! The WebGL 2 renderer.
//!
//! Text is clipped to its layer in the fragment shader, which works under
//! any transform. Shadows are computed in the fragment shader too: a
//! Gaussian-blurred rectangle has a closed form, so no blur pass or
//! offscreen buffer is needed. The only offscreen buffers are the images of
//! subtrees with an effect, each a framebuffer with a texture. A light's highlight is computed per fragment
//! from the direction toward the eye, which is affine in the layer's
//! coordinates and so is interpolated exactly. Gradients are computed per
//! fragment as well, with their stops uploaded each frame as rows of a float
//! texture. Additive blending is a change of the blend function between
//! draw calls. The WebGPU renderer's shader does the same in WGSL; keep the
//! two in step.

use viewwire_viewer::{BlendMode, DrawCommand};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlFramebuffer, WebGlProgram,
    WebGlShader, WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

use super::Target;
use super::frame::{
    ATTRIBUTES, Batch, Frame, GRADIENT_FLOATS, GRADIENT_TEXELS, Pass, TextSize, VERTEX_FLOATS,
    VERTICES_PER_QUAD,
};
use super::pictures::PictureCache;
use super::text::TextCache;

const VERTEX_SHADER: &str = r#"#version 300 es
// Homogeneous clip x, y, and w. Depth is not used: layers are drawn in tree
// order.
in vec3 a_position;
in vec2 a_uv;
// Position in the layer's coordinates, in logical pixels.
in vec2 a_local;
// Size of the layer's frame, which text is clipped to and a shadow is
// hidden under.
in vec2 a_box;
// The rectangle that a shadow blurs: x, y, width, height. For a gradient,
// its geometry in fractions of the frame: start and end, or center and
// radii. For an image through a lens: its strength and radii.
in vec4 a_rect;
// Standard deviation of a shadow's blur. For a gradient, its row in the
// gradient texture.
in float a_sigma;
// Radius of the corners of the frame and of the shadow's rectangle.
in float a_corner_radius;
// 0: fill, 1: text, 2: shadow, 3: linear gradient, 4: radial gradient,
// 5: offscreen image through a lens, 6: downloaded picture.
in float a_kind;
in vec4 a_color;
// The highlight: the vector toward the eye (not normalized), the unit normal,
// the unit vector toward the light, the strength (0 for none), the
// shininess, and the brightness, which the highlight is multiplied by and
// colors are clamped to.
in vec3 a_toward_eye;
in vec3 a_normal;
in vec3 a_light;
in vec3 a_specular;
out vec2 v_uv;
out vec2 v_local;
flat out vec2 v_box;
flat out vec4 v_rect;
flat out float v_sigma;
flat out float v_corner_radius;
flat out int v_kind;
out vec4 v_color;
out vec3 v_toward_eye;
flat out vec3 v_normal;
flat out vec3 v_light;
flat out vec3 v_specular;

void main() {
    gl_Position = vec4(a_position.xy, 0.0, a_position.z);
    v_uv = a_uv;
    v_local = a_local;
    v_box = a_box;
    v_rect = a_rect;
    v_sigma = a_sigma;
    v_corner_radius = a_corner_radius;
    v_kind = int(a_kind + 0.5);
    v_color = a_color;
    v_toward_eye = a_toward_eye;
    v_normal = a_normal;
    v_light = a_light;
    v_specular = a_specular;
}
"#;

const FRAGMENT_SHADER: &str = r#"#version 300 es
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

// How much of the fragment's pixel lies inside a rounded rectangle, from the
// signed distance to its edge, so that its edge is antialiased.
float rounded_rect_coverage(vec2 p, vec2 size, float r) {
    float d = rounded_rect_distance(p, size, r);
    float pixel = max(length(vec2(dFdx(d), dFdy(d))), 1e-4);
    return clamp(0.5 - d / pixel, 0.0, 1.0);
}

// How much of the fragment's pixel lies inside the frame.
float frame_coverage() {
    if (v_corner_radius > 0.0) {
        return rounded_rect_coverage(v_local, v_box, v_corner_radius);
    }
    vec2 pixel = max(fwidth(v_local), vec2(1e-4));
    vec2 inside = clamp(min(v_local, v_box - v_local) / pixel + 0.5, 0.0, 1.0);
    return inside.x * inside.y;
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
        return rounded_rect_coverage(p, v_rect.zw, r);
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
        // Blinn-Phong, as Highlight::at in the viewer core.
        vec3 half_vector = normalize(v_light + normalize(v_toward_eye));
        float highlight =
            v_specular.x * pow(max(dot(v_normal, half_vector), 0.0), v_specular.y);
        // Up to the brightness, or to the color itself if it is brighter.
        float brightness = v_specular.z * color.a;
        color.rgb = min(color.rgb + highlight * brightness, max(color.rgb, vec3(brightness)));
    }
    o_color = color * coverage;
}
"#;

/// Attribute names, in the order of [`ATTRIBUTES`].
const ATTRIBUTE_NAMES: [&str; 13] = [
    "a_position",
    "a_uv",
    "a_local",
    "a_box",
    "a_rect",
    "a_sigma",
    "a_corner_radius",
    "a_kind",
    "a_color",
    "a_toward_eye",
    "a_normal",
    "a_light",
    "a_specular",
];

pub struct WebGl {
    gl: Gl,
    _program: WebGlProgram,
    _vertex_array: WebGlVertexArrayObject,
    buffer: WebGlBuffer,
    gradient_texture: WebGlTexture,
    texts: TextCache<WebGlTexture>,
    pictures: PictureCache<WebGlTexture>,
    /// The offscreen images, by number, kept between frames.
    images: Vec<Image>,
    /// Size of the canvas in device pixels.
    canvas_size: (i32, i32),
}

/// An offscreen image: a texture, the framebuffer that draws into it, and its
/// size in device pixels.
struct Image {
    framebuffer: WebGlFramebuffer,
    texture: WebGlTexture,
    size: (u32, u32),
}

impl WebGl {
    pub fn new(canvas: &HtmlCanvasElement) -> Result<Self, JsValue> {
        let gl: Gl = canvas
            .get_context("webgl2")?
            .ok_or("WebGL 2 is not available")?
            .dyn_into()?;

        let program = link_program(&gl)?;
        gl.use_program(Some(&program));

        let vertex_array = gl
            .create_vertex_array()
            .ok_or("cannot create vertex array")?;
        gl.bind_vertex_array(Some(&vertex_array));
        let buffer = gl.create_buffer().ok_or("cannot create buffer")?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer));

        let stride = (VERTEX_FLOATS * size_of::<f32>()) as i32;
        for (name, (offset, size)) in ATTRIBUTE_NAMES.into_iter().zip(ATTRIBUTES) {
            let location = attribute(&gl, &program, name)?;
            gl.enable_vertex_attrib_array(location);
            gl.vertex_attrib_pointer_with_i32(
                location,
                size as i32,
                Gl::FLOAT,
                false,
                stride,
                (offset * size_of::<f32>()) as i32,
            );
        }

        // Text is on texture unit 0, the default; gradients on unit 1.
        gl.uniform1i(Some(&uniform(&gl, &program, "u_gradients")?), 1);
        let gradient_texture = gl.create_texture().ok_or("cannot create texture")?;
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&gradient_texture));
        for (parameter, value) in [
            (Gl::TEXTURE_MIN_FILTER, Gl::NEAREST),
            (Gl::TEXTURE_MAG_FILTER, Gl::NEAREST),
            (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
            (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameteri(Gl::TEXTURE_2D, parameter, value as i32);
        }
        gl.active_texture(Gl::TEXTURE0);

        gl.enable(Gl::BLEND);
        set_blend(&gl, BlendMode::Normal);

        Ok(WebGl {
            gl,
            _program: program,
            _vertex_array: vertex_array,
            buffer,
            gradient_texture,
            texts: TextCache::new(),
            pictures: PictureCache::new(),
            images: Vec::new(),
            canvas_size: (canvas.width() as i32, canvas.height() as i32),
        })
    }

    /// Called when the canvas's backing store changed size.
    pub fn resized(&mut self, width: u32, height: u32) {
        self.canvas_size = (width as i32, height as i32);
    }

    /// Whether pictures have loaded since the last frame.
    pub fn has_picture_arrivals(&self) -> bool {
        self.pictures.has_arrivals()
    }

    /// Clears the canvas and draws `commands`, building them into `frame`.
    pub fn render(&mut self, commands: &[DrawCommand], target: &Target, frame: &mut Frame) {
        self.texts.begin_frame();
        let gl = &self.gl;
        // Pictures are uploaded like text: premultiplied, with mipmaps.
        self.pictures
            .begin_frame(target.now, |canvas, size| upload_text(gl, canvas, size));
        let mut texts = self.texts.source(target.rasterizer, |canvas, size| {
            upload_text(gl, canvas, size)
        });
        // WebGL draws into an 8-bit canvas: no HDR.
        frame.build(
            commands,
            target.logical_size,
            target.scale,
            false,
            &mut texts,
            &mut self.pictures,
        );
        let (width, height) = target.logical_size;
        if width > 0.0 && height > 0.0 {
            self.submit(frame);
        } else {
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(Gl::COLOR_BUFFER_BIT);
        }
        let gl = &self.gl;
        self.texts
            .free_unused(|texture| gl.delete_texture(Some(&texture)));
        self.pictures
            .free_unused(|texture| gl.delete_texture(Some(&texture)));
    }

    /// Uploads the frame's vertices and gradients and issues its draw calls.
    fn submit(&mut self, frame: &Frame) {
        let gl = &self.gl;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.buffer));
        // SAFETY: the view borrows the vertices without copying and is
        // consumed by `buffer_data` before any Rust allocation could move or
        // free that memory.
        unsafe {
            let view = js_sys::Float32Array::view(&frame.vertices);
            gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &view, Gl::STREAM_DRAW);
        }
        self.upload_gradients(frame);

        // Images no longer drawn are freed.
        let image_count = frame
            .passes
            .iter()
            .filter(|pass| pass.image.is_some())
            .count();
        for image in self.images.drain(image_count.min(self.images.len())..) {
            gl.delete_framebuffer(Some(&image.framebuffer));
            gl.delete_texture(Some(&image.texture));
        }
        for pass in &frame.passes {
            if let Err(error) = self.draw_pass(pass) {
                web_sys::console::warn_1(&format!("cannot draw a pass: {error:?}").into());
            }
        }
    }

    /// Binds what `pass` draws into, clears it, and draws its batches.
    fn draw_pass(&mut self, pass: &Pass) -> Result<(), JsValue> {
        let (width, height) = match pass.image {
            Some((index, width, height)) => {
                let framebuffer = self.image(index, width, height)?.framebuffer.clone();
                self.gl
                    .bind_framebuffer(Gl::FRAMEBUFFER, Some(&framebuffer));
                (width as i32, height as i32)
            }
            None => {
                self.gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
                self.canvas_size
            }
        };
        let gl = &self.gl;
        // The texture of the image drawn into may still be bound, from when
        // it was made or drawn in an earlier frame; sampling it while
        // drawing into it is a feedback loop, which WebGL refuses even for
        // quads that do not sample. Each textured batch binds its own.
        gl.bind_texture(Gl::TEXTURE_2D, None);
        gl.viewport(0, 0, width, height);
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.clear(Gl::COLOR_BUFFER_BIT);
        let mut current_blend = BlendMode::Normal;
        set_blend(gl, current_blend);
        for batch in &pass.batches {
            let blend = batch.blend();
            if blend != current_blend {
                set_blend(gl, blend);
                current_blend = blend;
            }
            match batch {
                Batch::Fills { first, count, .. } => {
                    gl.draw_arrays(Gl::TRIANGLES, *first as i32, *count as i32);
                }
                Batch::Text { first, key, .. } => {
                    let Some(texture) = self.texts.texture(key) else {
                        continue;
                    };
                    gl.bind_texture(Gl::TEXTURE_2D, Some(texture));
                    gl.draw_arrays(Gl::TRIANGLES, *first as i32, VERTICES_PER_QUAD as i32);
                }
                Batch::Image { first, image, .. } => {
                    let Some(image) = self.images.get(*image) else {
                        continue;
                    };
                    gl.bind_texture(Gl::TEXTURE_2D, Some(&image.texture));
                    gl.draw_arrays(Gl::TRIANGLES, *first as i32, VERTICES_PER_QUAD as i32);
                }
                Batch::Picture { first, url, .. } => {
                    let Some(texture) = self.pictures.texture(url) else {
                        continue;
                    };
                    gl.bind_texture(Gl::TEXTURE_2D, Some(texture));
                    gl.draw_arrays(Gl::TRIANGLES, *first as i32, VERTICES_PER_QUAD as i32);
                }
            }
        }
        Ok(())
    }

    /// Offscreen image `index`, made, or made again at a new size, to be
    /// `width` by `height` device pixels. Images are numbered in the order
    /// their passes come, so the ones before `index` exist.
    fn image(&mut self, index: usize, width: u32, height: u32) -> Result<&Image, JsValue> {
        let gl = &self.gl;
        let current = self.images.get(index).map(|image| image.size);
        if current == Some((width, height)) {
            return Ok(&self.images[index]);
        }
        if index > self.images.len() {
            return Err("offscreen images out of order".into());
        }
        let texture = gl.create_texture().ok_or("cannot create texture")?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
        for (parameter, value) in [
            (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR),
            (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
            (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
            (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameteri(Gl::TEXTURE_2D, parameter, value as i32);
        }
        gl.tex_storage_2d(Gl::TEXTURE_2D, 1, Gl::RGBA8, width as i32, height as i32);
        let framebuffer = gl.create_framebuffer().ok_or("cannot create framebuffer")?;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&framebuffer));
        gl.framebuffer_texture_2d(
            Gl::FRAMEBUFFER,
            Gl::COLOR_ATTACHMENT0,
            Gl::TEXTURE_2D,
            Some(&texture),
            0,
        );
        let image = Image {
            framebuffer,
            texture,
            size: (width, height),
        };
        if current.is_some() {
            let old = std::mem::replace(&mut self.images[index], image);
            gl.delete_framebuffer(Some(&old.framebuffer));
            gl.delete_texture(Some(&old.texture));
        } else {
            self.images.push(image);
        }
        Ok(&self.images[index])
    }

    /// Uploads the frame's gradients to texture unit 1.
    fn upload_gradients(&self, frame: &Frame) {
        let gl = &self.gl;
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.gradient_texture));
        debug_assert_eq!(frame.gradients.len() % GRADIENT_FLOATS, 0);
        // SAFETY: as for the vertices, the view is consumed by the upload
        // before any Rust allocation could move or free the data.
        let result = unsafe {
            let view = js_sys::Float32Array::view(&frame.gradients);
            gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
                Gl::TEXTURE_2D,
                0,
                Gl::RGBA32F as i32,
                GRADIENT_TEXELS as i32,
                frame.gradient_rows() as i32,
                0,
                Gl::RGBA,
                Gl::FLOAT,
                Some(&view),
            )
        };
        if result.is_err() {
            web_sys::console::warn_1(&"cannot upload gradients".into());
        }
        gl.active_texture(Gl::TEXTURE0);
    }
}

/// Uploads the rasterized text or the picture in `canvas` as a mipmapped
/// texture, or returns `None` if the GPU cannot hold one that large.
fn upload_text(gl: &Gl, canvas: &HtmlCanvasElement, _size: TextSize) -> Option<WebGlTexture> {
    // A texture larger than the limit is not an exception but a GL error,
    // and the incomplete texture would be drawn as opaque black.
    let max = gl
        .get_parameter(Gl::MAX_TEXTURE_SIZE)
        .ok()
        .and_then(|value| value.as_f64())
        .unwrap_or(2048.0);
    if f64::from(canvas.width().max(canvas.height())) > max {
        return None;
    }
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    for (parameter, value) in [
        // Mipmaps keep text smooth when a layer is scaled down or tilted
        // away.
        (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR_MIPMAP_LINEAR),
        (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
        (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
        (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
    ] {
        gl.tex_parameteri(Gl::TEXTURE_2D, parameter, value as i32);
    }
    // Premultiplied, so that alpha is the coverage of each pixel. Only for
    // this upload: browsers apply the flag to array uploads too, and the
    // gradient table is premultiplied already.
    gl.pixel_storei(Gl::UNPACK_PREMULTIPLY_ALPHA_WEBGL, 1);
    let uploaded = gl.tex_image_2d_with_u32_and_u32_and_html_canvas_element(
        Gl::TEXTURE_2D,
        0,
        Gl::RGBA as i32,
        Gl::RGBA,
        Gl::UNSIGNED_BYTE,
        canvas,
    );
    gl.pixel_storei(Gl::UNPACK_PREMULTIPLY_ALPHA_WEBGL, 0);
    if uploaded.is_err() {
        gl.delete_texture(Some(&texture));
        return None;
    }
    gl.generate_mipmap(Gl::TEXTURE_2D);
    Some(texture)
}

fn set_blend(gl: &Gl, blend: BlendMode) {
    // Colors are premultiplied, matching the canvas's default
    // premultiplied-alpha compositing with the page.
    match blend {
        BlendMode::Normal => gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA),
        BlendMode::Add => gl.blend_func(Gl::ONE, Gl::ONE),
    }
}

fn attribute(gl: &Gl, program: &WebGlProgram, name: &str) -> Result<u32, JsValue> {
    let location = gl.get_attrib_location(program, name);
    u32::try_from(location).map_err(|_| JsValue::from_str(&format!("missing attribute {name}")))
}

fn uniform(gl: &Gl, program: &WebGlProgram, name: &str) -> Result<WebGlUniformLocation, JsValue> {
    gl.get_uniform_location(program, name)
        .ok_or_else(|| JsValue::from_str(&format!("missing uniform {name}")))
}

fn compile_shader(gl: &Gl, kind: u32, source: &str) -> Result<WebGlShader, JsValue> {
    let shader = gl.create_shader(kind).ok_or("cannot create shader")?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    if gl
        .get_shader_parameter(&shader, Gl::COMPILE_STATUS)
        .as_bool()
        == Some(true)
    {
        Ok(shader)
    } else {
        let log = gl.get_shader_info_log(&shader).unwrap_or_default();
        Err(JsValue::from_str(&format!(
            "shader compilation failed: {log}"
        )))
    }
}

fn link_program(gl: &Gl) -> Result<WebGlProgram, JsValue> {
    let vertex = compile_shader(gl, Gl::VERTEX_SHADER, VERTEX_SHADER)?;
    let fragment = compile_shader(gl, Gl::FRAGMENT_SHADER, FRAGMENT_SHADER)?;
    let program = gl.create_program().ok_or("cannot create program")?;
    gl.attach_shader(&program, &vertex);
    gl.attach_shader(&program, &fragment);
    gl.link_program(&program);
    if gl
        .get_program_parameter(&program, Gl::LINK_STATUS)
        .as_bool()
        == Some(true)
    {
        Ok(program)
    } else {
        let log = gl.get_program_info_log(&program).unwrap_or_default();
        Err(JsValue::from_str(&format!("program linking failed: {log}")))
    }
}
