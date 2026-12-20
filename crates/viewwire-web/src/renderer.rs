//! Draws a list of draw commands with WebGL 2.
//!
//! Every layer is a quad whose corners are mapped by the layer's matrix to
//! homogeneous coordinates; the GPU does the perspective divide, so texture
//! coordinates are interpolated correctly on tilted layers. Fills are
//! colored quads. Text is rasterized by the browser into an offscreen 2D
//! canvas as a white coverage mask, uploaded as a mipmapped texture, and
//! drawn as a quad tinted with the text color, so that animating the color
//! never rasterizes again. Text is clipped to its layer in the fragment
//! shader, which works under any transform. Shadows are computed in the
//! fragment shader too: a Gaussian-blurred rectangle has a closed form, so no
//! blur pass or offscreen buffer is needed. A light's highlight is computed
//! per fragment from the direction toward the eye, which is affine in the
//! layer's coordinates and so is interpolated exactly. Gradients are
//! computed per fragment as well; their stops, too many for vertex
//! attributes, are uploaded each frame as rows of a float texture. Textures
//! are cached by content, font, and pixel density, and freed when a frame no
//! longer uses them. Additive blending is a change of the blend function
//! between draw calls.

use std::collections::HashMap;

use viewwire_viewer::{
    BlendMode, Color, DrawCommand, Font, Gradient, GradientShape, Highlight, HorizontalAlignment,
    MAX_GRADIENT_STOPS, Quad, Rect, Text, VerticalAlignment,
};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer,
    WebGlProgram, WebGlShader, WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

const VERTEX_SHADER: &str = r#"#version 300 es
// Homogeneous x, y, and w, in logical pixels before the divide by w.
in vec3 a_position;
in vec2 a_uv;
// Position in the layer's coordinates, in logical pixels.
in vec2 a_local;
// Size of the layer's frame, which text is clipped to and a shadow is
// hidden under.
in vec2 a_box;
// The rectangle that a shadow blurs: x, y, width, height. For a gradient,
// its geometry in fractions of the frame: start and end, or center and
// radii.
in vec4 a_rect;
// Standard deviation of a shadow's blur. For a gradient, its row in the
// gradient texture.
in float a_sigma;
// Radius of the corners of the frame and of the shadow's rectangle.
in float a_corner_radius;
// 0: fill, 1: text, 2: shadow, 3: linear gradient, 4: radial gradient.
in float a_kind;
in vec4 a_color;
// The highlight: the vector toward the eye (not normalized), the unit normal,
// the unit vector toward the light, the strength (0 for none), and the
// shininess.
in vec3 a_toward_eye;
in vec3 a_normal;
in vec3 a_light;
in vec2 a_specular;
// Size of the drawing area in logical pixels.
uniform vec2 u_viewport;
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
flat out vec2 v_specular;

void main() {
    float w = a_position.z;
    // The same mapping as from logical pixels to clip space, applied before
    // the divide by w. Logical y points down; clip space y points up. Depth
    // is not used: layers are drawn in tree order.
    vec2 clip = a_position.xy / u_viewport * 2.0 - w;
    gl_Position = vec4(clip.x, -clip.y, 0.0, w);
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
flat in vec2 v_specular;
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
    if (v_kind == 0 || v_kind >= 3) {
        if (v_corner_radius > 0.0) {
            coverage = frame_coverage();
        }
        if (v_kind >= 3) {
            color = gradient_color(gradient_parameter());
        }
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
        color.rgb = min(color.rgb + highlight * color.a, vec3(color.a));
    }
    o_color = color * coverage;
}
"#;

/// Floats per vertex: homogeneous x, y, w; texture u, v; local x, y; frame
/// width, height; shadow rectangle x, y, width, height; sigma; corner radius;
/// kind; premultiplied red, green, blue, alpha; then the highlight: toward
/// the eye x, y, z; normal x, y, z; light x, y, z; strength; shininess.
const VERTEX_FLOATS: usize = 31;
/// How far a fill with rounded corners extends past its frame, in logical
/// pixels, so that the fragment shader antialiases its straight edges too,
/// instead of the edges of the triangles.
const ROUNDED_FILL_MARGIN: f32 = 1.5;
/// How far a shadow's blur reaches past its rectangle, in standard
/// deviations; the rest of the Gaussian is invisible.
const SHADOW_REACH: f32 = 3.0;

/// What the fragment shader does with a quad, beyond its color.
#[derive(Clone, Copy)]
enum Kind {
    Fill,
    /// Text clipped to the frame.
    Text,
    /// A blurred rectangle, hidden under the frame.
    Shadow {
        rect: Rect,
        sigma: f32,
    },
    /// A gradient whose stops are in `row` of the gradient texture.
    Gradient {
        shape: GradientShape,
        row: usize,
    },
}

/// Texels per row of the gradient texture: two of stop positions, then one
/// color per stop.
const GRADIENT_TEXELS: usize = 2 + MAX_GRADIENT_STOPS;
/// Most gradients drawn in one frame: the smallest maximum texture height
/// WebGL 2 allows. Gradients beyond it are not drawn.
const MAX_GRADIENTS: usize = 2048;

const VERTICES_PER_QUAD: usize = 6;
/// Upper bound on the size of a text texture in device pixels; text beyond
/// it is cut off.
const MAX_TEXT_TEXTURE: u32 = 4096;

/// A rasterized line of text.
struct TextTexture {
    texture: WebGlTexture,
    /// Texture size in device pixels.
    width: u32,
    height: u32,
    /// Advance width of the text in device pixels.
    advance: f32,
    /// Empty space left of the text origin in device pixels, so that glyphs
    /// that overhang their advance are not cut off.
    padding: f32,
    /// The frame number in which the texture was last used.
    last_used: u64,
}

/// A range of the vertex buffer drawn with one draw call.
enum Batch {
    Fills {
        first: usize,
        count: usize,
        blend: BlendMode,
    },
    Text {
        first: usize,
        key: String,
        blend: BlendMode,
    },
}

pub struct Renderer {
    canvas: HtmlCanvasElement,
    gl: Gl,
    _program: WebGlProgram,
    _vertex_array: WebGlVertexArrayObject,
    buffer: WebGlBuffer,
    viewport_uniform: WebGlUniformLocation,
    vertices: Vec<f32>,
    batches: Vec<Batch>,
    gradient_texture: WebGlTexture,
    /// The rows of the gradient texture for this frame.
    gradient_data: Vec<f32>,
    /// Size of the drawing area in logical (CSS) pixels.
    logical_size: (f32, f32),
    device_pixel_ratio: f32,
    /// Offscreen canvas that text is rasterized into.
    text_canvas: HtmlCanvasElement,
    text_context: CanvasRenderingContext2d,
    text_textures: HashMap<String, TextTexture>,
    frame_number: u64,
}

impl Renderer {
    pub fn new(canvas: HtmlCanvasElement) -> Result<Self, JsValue> {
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
        for (name, size, offset) in [
            ("a_position", 3, 0),
            ("a_uv", 2, 3),
            ("a_local", 2, 5),
            ("a_box", 2, 7),
            ("a_rect", 4, 9),
            ("a_sigma", 1, 13),
            ("a_corner_radius", 1, 14),
            ("a_kind", 1, 15),
            ("a_color", 4, 16),
            ("a_toward_eye", 3, 20),
            ("a_normal", 3, 23),
            ("a_light", 3, 26),
            ("a_specular", 2, 29),
        ] {
            let location = attribute(&gl, &program, name)?;
            gl.enable_vertex_attrib_array(location);
            gl.vertex_attrib_pointer_with_i32(
                location,
                size,
                Gl::FLOAT,
                false,
                stride,
                (offset * size_of::<f32>()) as i32,
            );
        }

        let viewport_uniform = uniform(&gl, &program, "u_viewport")?;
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
        // Text textures are uploaded premultiplied, so that their alpha is
        // the coverage of each pixel.
        gl.pixel_storei(Gl::UNPACK_PREMULTIPLY_ALPHA_WEBGL, 1);

        let document = web_sys::window()
            .and_then(|window| window.document())
            .ok_or("no document")?;
        let text_canvas: HtmlCanvasElement = document.create_element("canvas")?.dyn_into()?;
        let text_context: CanvasRenderingContext2d = text_canvas
            .get_context("2d")?
            .ok_or("2D canvas is not available")?
            .dyn_into()?;

        Ok(Renderer {
            canvas,
            gl,
            _program: program,
            _vertex_array: vertex_array,
            buffer,
            viewport_uniform,
            vertices: Vec::new(),
            batches: Vec::new(),
            gradient_texture,
            gradient_data: Vec::new(),
            logical_size: (0.0, 0.0),
            device_pixel_ratio: 1.0,
            text_canvas,
            text_context,
            text_textures: HashMap::new(),
            frame_number: 0,
        })
    }

    /// Matches the canvas's backing store to its displayed size and the
    /// device pixel ratio. Returns whether the size changed.
    pub fn resize(&mut self, device_pixel_ratio: f64) -> bool {
        let css_width = self.canvas.client_width().max(0) as f64;
        let css_height = self.canvas.client_height().max(0) as f64;
        let logical = (css_width as f32, css_height as f32);
        let width = (css_width * device_pixel_ratio).round() as u32;
        let height = (css_height * device_pixel_ratio).round() as u32;

        if logical == self.logical_size
            && width == self.canvas.width()
            && height == self.canvas.height()
        {
            return false;
        }
        self.logical_size = logical;
        self.device_pixel_ratio = device_pixel_ratio as f32;
        self.canvas.set_width(width);
        self.canvas.set_height(height);
        self.gl.viewport(0, 0, width as i32, height as i32);
        true
    }

    /// Size of the drawing area in logical pixels, as of the last resize.
    pub fn logical_size(&self) -> (f32, f32) {
        self.logical_size
    }

    pub fn render(&mut self, commands: &[DrawCommand]) {
        self.frame_number += 1;
        self.gl.clear_color(0.0, 0.0, 0.0, 0.0);
        self.gl.clear(Gl::COLOR_BUFFER_BIT);

        let (width, height) = self.logical_size;
        if !commands.is_empty() && width > 0.0 && height > 0.0 {
            self.build(commands);
            self.submit();
        }
        self.free_unused_textures();
    }

    /// Fills the vertex buffer and the list of batches.
    fn build(&mut self, commands: &[DrawCommand]) {
        self.vertices.clear();
        self.batches.clear();
        self.gradient_data.clear();
        for command in commands {
            match command {
                DrawCommand::Fill {
                    quad,
                    color,
                    highlight,
                    blend,
                } => {
                    let whole = fill_area(quad);
                    let highlight = highlight.as_ref();
                    self.push_untextured(quad, whole, Kind::Fill, *color, highlight, *blend);
                }
                DrawCommand::Gradient {
                    quad,
                    gradient,
                    highlight,
                    blend,
                } => {
                    let row = self.gradient_data.len() / (4 * GRADIENT_TEXELS);
                    if row >= MAX_GRADIENTS {
                        continue;
                    }
                    push_gradient(&mut self.gradient_data, gradient);
                    let kind = Kind::Gradient {
                        shape: gradient.shape,
                        row,
                    };
                    let whole = fill_area(quad);
                    let highlight = highlight.as_ref();
                    // The color comes from the gradient texture.
                    let color = Color::default();
                    self.push_untextured(quad, whole, kind, color, highlight, *blend);
                }
                DrawCommand::Shadow {
                    quad,
                    rect,
                    sigma,
                    color,
                    blend,
                } => {
                    let reach = SHADOW_REACH * sigma;
                    let area = [
                        rect.x - reach,
                        rect.y - reach,
                        rect.x + rect.width + reach,
                        rect.y + rect.height + reach,
                    ];
                    let kind = Kind::Shadow {
                        rect: *rect,
                        sigma: *sigma,
                    };
                    self.push_untextured(quad, area, kind, *color, None, *blend);
                }
                DrawCommand::Text {
                    quad,
                    text,
                    color,
                    highlight,
                    blend,
                } => self.build_text(quad, text, *color, highlight.as_ref(), *blend),
            }
        }
        // The texture always has a row, so that it is complete even when no
        // gradient uses it.
        if self.gradient_data.is_empty() {
            self.gradient_data.resize(4 * GRADIENT_TEXELS, 0.0);
        }
    }

    /// Adds a quad without a texture, extending the current batch if it is
    /// untextured too and blends the same way.
    fn push_untextured(
        &mut self,
        quad: &Quad,
        area: [f32; 4],
        kind: Kind,
        color: Color,
        highlight: Option<&Highlight>,
        blend: BlendMode,
    ) {
        let first = self.vertices.len() / VERTEX_FLOATS;
        push_quad(
            &mut self.vertices,
            quad,
            area,
            [0.0; 4],
            kind,
            color,
            highlight,
        );
        match self.batches.last_mut() {
            Some(Batch::Fills {
                count,
                blend: batch_blend,
                ..
            }) if *batch_blend == blend => *count += VERTICES_PER_QUAD,
            _ => self.batches.push(Batch::Fills {
                first,
                count: VERTICES_PER_QUAD,
                blend,
            }),
        }
    }

    fn build_text(
        &mut self,
        quad: &Quad,
        text: &Text,
        color: Color,
        highlight: Option<&Highlight>,
        blend: BlendMode,
    ) {
        let scale = self.device_pixel_ratio;
        let css_font = css_font(&text.font, scale);
        let key = format!("{scale}\u{0}{css_font}\u{0}{}", text.content);
        if !self.text_textures.contains_key(&key) {
            match self.rasterize(&text.content, &css_font) {
                Some(texture) => {
                    self.text_textures.insert(key.clone(), texture);
                }
                None => return,
            }
        }
        let texture = self.text_textures.get_mut(&key).expect("inserted above");
        texture.last_used = self.frame_number;

        // Place the texture in the layer's coordinates, in logical pixels.
        let width = texture.width as f32 / scale;
        let height = texture.height as f32 / scale;
        let advance = texture.advance / scale;
        let padding = texture.padding / scale;
        let origin = match text.horizontal_alignment {
            HorizontalAlignment::Left => 0.0,
            HorizontalAlignment::Center => (quad.width - advance) / 2.0,
            HorizontalAlignment::Right => quad.width - advance,
        };
        let mut x = origin - padding;
        let mut y = match text.vertical_alignment {
            VerticalAlignment::Top => 0.0,
            VerticalAlignment::Middle => (quad.height - height) / 2.0,
            VerticalAlignment::Bottom => quad.height - height,
        };
        // On a layer that is only moved, snap to whole device pixels so that
        // texels map exactly onto the screen and the text stays sharp.
        if let Some((tx, ty)) = quad.transform.as_translation() {
            x = ((tx + x) * scale).round() / scale - tx;
            y = ((ty + y) * scale).round() / scale - ty;
        }

        let first = self.vertices.len() / VERTEX_FLOATS;
        push_quad(
            &mut self.vertices,
            quad,
            [x, y, x + width, y + height],
            [0.0, 0.0, 1.0, 1.0],
            Kind::Text,
            color,
            highlight,
        );
        self.batches.push(Batch::Text { first, key, blend });
    }

    /// Draws `content` in white into a new texture, or returns `None` if it
    /// has no visible size.
    fn rasterize(&self, content: &str, css_font: &str) -> Option<TextTexture> {
        let context = &self.text_context;
        context.set_font(css_font);
        let metrics = context.measure_text(content).ok()?;
        let advance = metrics.width() as f32;
        let mut ascent = metrics.font_bounding_box_ascent() as f32;
        let mut descent = metrics.font_bounding_box_descent() as f32;
        // Older browsers lack font bounding boxes; NaN or 0 falls back to the
        // bounds of the glyphs themselves.
        if (ascent + descent).is_nan() || ascent + descent <= 0.0 {
            ascent = metrics.actual_bounding_box_ascent() as f32;
            descent = metrics.actual_bounding_box_descent() as f32;
        }
        // Room for glyphs that reach past their advance, such as italics.
        let overhang_left = (metrics.actual_bounding_box_left() as f32).max(0.0);
        let overhang_right = (metrics.actual_bounding_box_right() as f32 - advance).max(0.0);
        let padding = overhang_left.ceil() + 1.0;
        let width = ((padding + advance + overhang_right).ceil() + 1.0) as u32;
        let height = (ascent + descent).ceil() as u32;
        if advance <= 0.0 || height == 0 {
            return None;
        }
        let width = width.min(MAX_TEXT_TEXTURE);
        let height = height.min(MAX_TEXT_TEXTURE);

        // Resizing a canvas clears it and resets its state, including the
        // font, so the font is set again afterwards.
        self.text_canvas.set_width(width);
        self.text_canvas.set_height(height);
        context.set_font(css_font);
        context.set_fill_style_str("#fff");
        context.set_text_baseline("alphabetic");
        context.set_text_align("left");
        context
            .fill_text(content, f64::from(padding), f64::from(ascent))
            .ok()?;

        let gl = &self.gl;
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
        if gl
            .tex_image_2d_with_u32_and_u32_and_html_canvas_element(
                Gl::TEXTURE_2D,
                0,
                Gl::RGBA as i32,
                Gl::RGBA,
                Gl::UNSIGNED_BYTE,
                &self.text_canvas,
            )
            .is_err()
        {
            gl.delete_texture(Some(&texture));
            return None;
        }
        gl.generate_mipmap(Gl::TEXTURE_2D);
        Some(TextTexture {
            texture,
            width,
            height,
            advance,
            padding,
            last_used: 0,
        })
    }

    /// Uploads the vertices and issues the draw calls.
    fn submit(&self) {
        let gl = &self.gl;
        let (width, height) = self.logical_size;
        gl.uniform2f(Some(&self.viewport_uniform), width, height);
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.buffer));
        // SAFETY: the view borrows `self.vertices` without copying and is
        // consumed by `buffer_data` before any Rust allocation could move or
        // free that memory.
        unsafe {
            let view = js_sys::Float32Array::view(&self.vertices);
            gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &view, Gl::STREAM_DRAW);
        }
        self.upload_gradients();

        let mut current_blend = BlendMode::Normal;
        set_blend(gl, current_blend);
        for batch in &self.batches {
            let blend = match batch {
                Batch::Fills { blend, .. } | Batch::Text { blend, .. } => *blend,
            };
            if blend != current_blend {
                set_blend(gl, blend);
                current_blend = blend;
            }
            match batch {
                Batch::Fills { first, count, .. } => {
                    gl.draw_arrays(Gl::TRIANGLES, *first as i32, *count as i32);
                }
                Batch::Text { first, key, .. } => {
                    let Some(texture) = self.text_textures.get(key) else {
                        continue;
                    };
                    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture.texture));
                    gl.draw_arrays(Gl::TRIANGLES, *first as i32, VERTICES_PER_QUAD as i32);
                }
            }
        }
    }

    /// Uploads this frame's gradients to texture unit 1.
    fn upload_gradients(&self) {
        let rows = self.gradient_data.len() / (4 * GRADIENT_TEXELS);
        let gl = &self.gl;
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.gradient_texture));
        // SAFETY: as for the vertices, the view is consumed by the upload
        // before any Rust allocation could move or free the data.
        let result = unsafe {
            let view = js_sys::Float32Array::view(&self.gradient_data);
            gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
                Gl::TEXTURE_2D,
                0,
                Gl::RGBA32F as i32,
                GRADIENT_TEXELS as i32,
                rows as i32,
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

    fn free_unused_textures(&mut self) {
        let frame_number = self.frame_number;
        let gl = &self.gl;
        self.text_textures.retain(|_, texture| {
            let keep = texture.last_used == frame_number;
            if !keep {
                gl.delete_texture(Some(&texture.texture));
            }
            keep
        });
    }
}

/// The area a fill covers, in the quad's coordinates: its frame, extended
/// with rounded corners so that the shader antialiases the straight edges.
fn fill_area(quad: &Quad) -> [f32; 4] {
    let m = if quad.corner_radius > 0.0 {
        ROUNDED_FILL_MARGIN
    } else {
        0.0
    };
    [-m, -m, quad.width + m, quad.height + m]
}

/// Appends a row of the gradient texture for `gradient`: its stop positions,
/// then its premultiplied colors, with unused stops repeating the last.
fn push_gradient(data: &mut Vec<f32>, gradient: &Gradient) {
    let stops = gradient.stops();
    let last = stops[stops.len() - 1];
    let stop = |i: usize| stops.get(i).copied().unwrap_or(last);
    data.extend((0..MAX_GRADIENT_STOPS).map(|i| stop(i).position));
    for i in 0..MAX_GRADIENT_STOPS {
        let color = stop(i).color;
        let a = color.alpha;
        data.extend_from_slice(&[color.red * a, color.green * a, color.blue * a, a]);
    }
}

fn set_blend(gl: &Gl, blend: BlendMode) {
    // Colors are premultiplied, matching the canvas's default
    // premultiplied-alpha compositing with the page.
    match blend {
        BlendMode::Normal => gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA),
        BlendMode::Add => gl.blend_func(Gl::ONE, Gl::ONE),
    }
}

/// Appends two triangles covering `area` (left, top, right, bottom in the
/// layer's coordinates) of `quad`, with texture coordinates `uv` (left, top,
/// right, bottom).
fn push_quad(
    vertices: &mut Vec<f32>,
    quad: &Quad,
    area: [f32; 4],
    uv: [f32; 4],
    kind: Kind,
    color: Color,
    highlight: Option<&Highlight>,
) {
    // The box origin, the box size, sigma, and the kind as the shader sees
    // them.
    let (rect, sigma, kind) = match kind {
        Kind::Fill => ([0.0; 4], 0.0, 0.0),
        Kind::Text => ([0.0; 4], 0.0, 1.0),
        Kind::Shadow { rect, sigma } => ([rect.x, rect.y, rect.width, rect.height], sigma, 2.0),
        Kind::Gradient { shape, row } => match shape {
            GradientShape::Linear { start, end } => {
                ([start[0], start[1], end[0], end[1]], row as f32, 3.0)
            }
            GradientShape::Radial { center, radius } => (
                [center[0], center[1], radius[0], radius[1]],
                row as f32,
                4.0,
            ),
        },
    };
    let a = color.alpha;
    let rgba = [color.red * a, color.green * a, color.blue * a, a];
    let [left, top, right, bottom] = area;
    let [u0, v0, u1, v1] = uv;
    for (x, y, u, v) in [
        (left, top, u0, v0),
        (right, top, u1, v0),
        (left, bottom, u0, v1),
        (left, bottom, u0, v1),
        (right, top, u1, v0),
        (right, bottom, u1, v1),
    ] {
        let [px, py, _, pw] = quad.transform.project(x, y);
        vertices.extend_from_slice(&[px, py, pw, u, v, x, y, quad.width, quad.height]);
        vertices.extend_from_slice(&rect);
        vertices.extend_from_slice(&[sigma, quad.corner_radius, kind]);
        vertices.extend_from_slice(&rgba);
        match highlight {
            Some(highlight) => {
                vertices.extend_from_slice(&highlight.toward_eye(x, y));
                vertices.extend_from_slice(&highlight.normal);
                vertices.extend_from_slice(&highlight.light);
                vertices.extend_from_slice(&[highlight.strength, highlight.shininess]);
            }
            None => vertices.extend_from_slice(&[0.0; 11]),
        }
    }
}

/// The CSS font shorthand for `font` at `scale` device pixels per logical
/// pixel. The viewer core guarantees that the family name contains only
/// letters, digits, spaces, and hyphens, so quoting it is safe.
fn css_font(font: &Font, scale: f32) -> String {
    let style = if font.italic { "italic" } else { "normal" };
    let size = font.size * scale;
    let family = match font.family.as_str() {
        generic @ ("sans-serif" | "serif" | "monospace") => generic.to_owned(),
        name => format!("\"{name}\", sans-serif"),
    };
    format!("{style} {} {size}px {family}", font.weight)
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
