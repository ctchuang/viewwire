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
use wasm_bindgen::prelude::Closure;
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

const VERTEX_SHADER: &str = include_str!("shaders/layers.vert");

const FRAGMENT_SHADER: &str = include_str!("shaders/layers.frag");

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
        // A lost context draws nothing; it is restored only for a page that
        // asks for it, so the page is reloaded instead.
        let on_lost = Closure::<dyn FnMut()>::new(|| crate::gpu_lost("WebGL"));
        canvas.add_event_listener_with_callback(
            "webglcontextlost",
            on_lost.as_ref().unchecked_ref(),
        )?;
        // The listener lives as long as the page.
        on_lost.forget();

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
    pub fn pictures_need_frame(&self, now: f64) -> bool {
        self.pictures.need_frame(now)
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
