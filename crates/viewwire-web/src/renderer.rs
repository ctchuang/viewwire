//! Draws a list of draw commands with WebGL 2.
//!
//! Fills are colored triangles. Text is rasterized by the browser into an
//! offscreen 2D canvas as a white coverage mask, uploaded as a texture, and
//! drawn as a quad tinted with the text color, so that animating the color
//! never rasterizes again. Textures are cached by content, font, and pixel
//! density, and freed when a frame no longer uses them.

use std::collections::HashMap;

use viewwire_viewer::{
    Color, DrawCommand, Font, HorizontalAlignment, Rect, Text, VerticalAlignment,
};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer,
    WebGlProgram, WebGlShader, WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

const VERTEX_SHADER: &str = r#"#version 300 es
in vec2 a_position;
in vec2 a_uv;
in vec4 a_color;
// Size of the drawing area in logical pixels.
uniform vec2 u_viewport;
out vec2 v_uv;
out vec4 v_color;

void main() {
    vec2 clip = a_position / u_viewport * 2.0 - 1.0;
    // Logical coordinates have y pointing down; clip space has it up.
    gl_Position = vec4(clip.x, -clip.y, 0.0, 1.0);
    v_uv = a_uv;
    v_color = a_color;
}
"#;

const FRAGMENT_SHADER: &str = r#"#version 300 es
precision mediump float;
in vec2 v_uv;
in vec4 v_color;
// Whether to multiply by the coverage in u_texture.
uniform bool u_textured;
uniform sampler2D u_texture;
out vec4 o_color;

void main() {
    float coverage = u_textured ? texture(u_texture, v_uv).a : 1.0;
    o_color = v_color * coverage;
}
"#;

/// Floats per vertex: x, y, u, v, then premultiplied red, green, blue, alpha.
const VERTEX_FLOATS: usize = 8;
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
    },
    Text {
        first: usize,
        key: String,
        /// Scissor rectangle in device pixels, origin at the bottom left.
        clip: [i32; 4],
    },
}

pub struct Renderer {
    canvas: HtmlCanvasElement,
    gl: Gl,
    _program: WebGlProgram,
    _vertex_array: WebGlVertexArrayObject,
    buffer: WebGlBuffer,
    viewport_uniform: WebGlUniformLocation,
    textured_uniform: WebGlUniformLocation,
    vertices: Vec<f32>,
    batches: Vec<Batch>,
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
        for (name, size, offset) in [("a_position", 2, 0), ("a_uv", 2, 2), ("a_color", 4, 4)] {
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
        let textured_uniform = uniform(&gl, &program, "u_textured")?;
        // The sampler reads texture unit 0, its default.

        // Colors are premultiplied, matching the canvas's default
        // premultiplied-alpha compositing with the page.
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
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
            textured_uniform,
            vertices: Vec::new(),
            batches: Vec::new(),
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
        for command in commands {
            match command {
                DrawCommand::Fill { rect, color } => {
                    let first = self.vertices.len() / VERTEX_FLOATS;
                    push_quad(&mut self.vertices, *rect, [0.0; 4], *color);
                    match self.batches.last_mut() {
                        Some(Batch::Fills { count, .. }) => *count += VERTICES_PER_QUAD,
                        _ => self.batches.push(Batch::Fills {
                            first,
                            count: VERTICES_PER_QUAD,
                        }),
                    }
                }
                DrawCommand::Text { frame, text, color } => self.build_text(*frame, text, *color),
            }
        }
    }

    fn build_text(&mut self, frame: Rect, text: &Text, color: Color) {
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

        // Place the texture in device pixels, then snap it to whole pixels so
        // that texels map exactly onto the screen and the text stays sharp.
        let (texture_width, texture_height) = (texture.width as f32, texture.height as f32);
        let left = frame.x * scale;
        let top = frame.y * scale;
        let frame_width = frame.width * scale;
        let frame_height = frame.height * scale;
        let origin = match text.horizontal_alignment {
            HorizontalAlignment::Left => left,
            HorizontalAlignment::Center => left + (frame_width - texture.advance) / 2.0,
            HorizontalAlignment::Right => left + frame_width - texture.advance,
        };
        let x = (origin - texture.padding).round();
        let y = match text.vertical_alignment {
            VerticalAlignment::Top => top,
            VerticalAlignment::Middle => top + (frame_height - texture_height) / 2.0,
            VerticalAlignment::Bottom => top + frame_height - texture_height,
        }
        .round();
        let quad = Rect {
            x: x / scale,
            y: y / scale,
            width: texture_width / scale,
            height: texture_height / scale,
        };

        // Clip to the frame. The scissor box has its origin at the bottom
        // left of the canvas.
        let canvas_height = self.canvas.height() as f32;
        let clip_left = left.floor();
        let clip_right = (left + frame_width).ceil();
        let clip_top = top.floor();
        let clip_bottom = (top + frame_height).ceil();
        let clip = [
            clip_left as i32,
            (canvas_height - clip_bottom) as i32,
            (clip_right - clip_left).max(0.0) as i32,
            (clip_bottom - clip_top).max(0.0) as i32,
        ];

        let first = self.vertices.len() / VERTEX_FLOATS;
        push_quad(&mut self.vertices, quad, [0.0, 0.0, 1.0, 1.0], color);
        self.batches.push(Batch::Text { first, key, clip });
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
            (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR),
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

        for batch in &self.batches {
            match batch {
                Batch::Fills { first, count } => {
                    gl.disable(Gl::SCISSOR_TEST);
                    gl.uniform1i(Some(&self.textured_uniform), 0);
                    gl.draw_arrays(Gl::TRIANGLES, *first as i32, *count as i32);
                }
                Batch::Text { first, key, clip } => {
                    let Some(texture) = self.text_textures.get(key) else {
                        continue;
                    };
                    gl.enable(Gl::SCISSOR_TEST);
                    gl.scissor(clip[0], clip[1], clip[2], clip[3]);
                    gl.uniform1i(Some(&self.textured_uniform), 1);
                    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture.texture));
                    gl.draw_arrays(Gl::TRIANGLES, *first as i32, VERTICES_PER_QUAD as i32);
                }
            }
        }
        gl.disable(Gl::SCISSOR_TEST);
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

/// Appends two triangles covering `rect`. `uv` is left, top, right, bottom
/// texture coordinates.
fn push_quad(vertices: &mut Vec<f32>, rect: Rect, uv: [f32; 4], color: Color) {
    let a = color.alpha;
    let rgba = [color.red * a, color.green * a, color.blue * a, a];
    let (left, top) = (rect.x, rect.y);
    let (right, bottom) = (rect.x + rect.width, rect.y + rect.height);
    let [u0, v0, u1, v1] = uv;
    for (x, y, u, v) in [
        (left, top, u0, v0),
        (right, top, u1, v0),
        (left, bottom, u0, v1),
        (left, bottom, u0, v1),
        (right, top, u1, v0),
        (right, bottom, u1, v1),
    ] {
        vertices.extend_from_slice(&[x, y, u, v]);
        vertices.extend_from_slice(&rgba);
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
