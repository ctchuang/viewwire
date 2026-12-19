//! Draws a list of rectangles with WebGL 2.

use viewwire_viewer::DrawRect;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlProgram, WebGlShader,
    WebGlUniformLocation, WebGlVertexArrayObject,
};

const VERTEX_SHADER: &str = r#"#version 300 es
in vec2 a_position;
in vec4 a_color;
// Size of the drawing area in logical pixels.
uniform vec2 u_viewport;
out vec4 v_color;

void main() {
    vec2 clip = a_position / u_viewport * 2.0 - 1.0;
    // Logical coordinates have y pointing down; clip space has it up.
    gl_Position = vec4(clip.x, -clip.y, 0.0, 1.0);
    v_color = a_color;
}
"#;

const FRAGMENT_SHADER: &str = r#"#version 300 es
precision mediump float;
in vec4 v_color;
out vec4 o_color;

void main() {
    o_color = v_color;
}
"#;

/// Floats per vertex: x, y, then premultiplied red, green, blue, alpha.
const VERTEX_FLOATS: usize = 6;
const VERTICES_PER_RECT: usize = 6;

pub struct Renderer {
    canvas: HtmlCanvasElement,
    gl: Gl,
    _program: WebGlProgram,
    _vertex_array: WebGlVertexArrayObject,
    buffer: WebGlBuffer,
    viewport_uniform: WebGlUniformLocation,
    vertices: Vec<f32>,
    /// Size of the drawing area in logical (CSS) pixels.
    logical_size: (f32, f32),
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
        let position = attribute(&gl, &program, "a_position")?;
        gl.enable_vertex_attrib_array(position);
        gl.vertex_attrib_pointer_with_i32(position, 2, Gl::FLOAT, false, stride, 0);
        let color = attribute(&gl, &program, "a_color")?;
        gl.enable_vertex_attrib_array(color);
        gl.vertex_attrib_pointer_with_i32(
            color,
            4,
            Gl::FLOAT,
            false,
            stride,
            (2 * size_of::<f32>()) as i32,
        );

        let viewport_uniform = gl
            .get_uniform_location(&program, "u_viewport")
            .ok_or("missing uniform u_viewport")?;

        // Colors are premultiplied, matching the canvas's default
        // premultiplied-alpha compositing with the page.
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);

        Ok(Renderer {
            canvas,
            gl,
            _program: program,
            _vertex_array: vertex_array,
            buffer,
            viewport_uniform,
            vertices: Vec::new(),
            logical_size: (0.0, 0.0),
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
        self.canvas.set_width(width);
        self.canvas.set_height(height);
        self.gl.viewport(0, 0, width as i32, height as i32);
        true
    }

    pub fn render(&mut self, rects: &[DrawRect]) {
        let gl = &self.gl;
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.clear(Gl::COLOR_BUFFER_BIT);

        let (width, height) = self.logical_size;
        if rects.is_empty() || width <= 0.0 || height <= 0.0 {
            return;
        }

        self.vertices.clear();
        self.vertices
            .reserve(rects.len() * VERTICES_PER_RECT * VERTEX_FLOATS);
        for DrawRect { rect, color } in rects {
            let a = color.alpha;
            let rgba = [color.red * a, color.green * a, color.blue * a, a];
            let (left, top) = (rect.x, rect.y);
            let (right, bottom) = (rect.x + rect.width, rect.y + rect.height);
            for (x, y) in [
                (left, top),
                (right, top),
                (left, bottom),
                (left, bottom),
                (right, top),
                (right, bottom),
            ] {
                self.vertices.extend_from_slice(&[x, y]);
                self.vertices.extend_from_slice(&rgba);
            }
        }

        gl.uniform2f(Some(&self.viewport_uniform), width, height);
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.buffer));
        // SAFETY: the view borrows `self.vertices` without copying and is
        // consumed by `buffer_data` before any Rust allocation could move or
        // free that memory.
        unsafe {
            let view = js_sys::Float32Array::view(&self.vertices);
            gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &view, Gl::STREAM_DRAW);
        }
        gl.draw_arrays(Gl::TRIANGLES, 0, (rects.len() * VERTICES_PER_RECT) as i32);
    }
}

fn attribute(gl: &Gl, program: &WebGlProgram, name: &str) -> Result<u32, JsValue> {
    let location = gl.get_attrib_location(program, name);
    u32::try_from(location).map_err(|_| JsValue::from_str(&format!("missing attribute {name}")))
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
