//! The WebGPU renderer.
//!
//! It draws exactly what the WebGL renderer draws, with a WGSL port of the
//! same shader; keep the two in step. The differences are WebGPU's:
//! gradient stops are in a storage buffer instead of a float texture, the
//! blend modes are two pipelines, text mipmaps are made by the 2D canvas,
//! since WebGPU cannot generate them, and an offscreen image is a texture
//! with its own render pass, which needs no flip when it is sampled.
//!
//! WGSL requires derivatives and implicit-level texture sampling in uniform
//! control flow, and every fragment input counts as non-uniform, so the
//! shader samples text and takes the derivatives of the local position
//! before it branches on the kind of quad. The derivative of a distance is
//! then its change from the neighboring pixel's position.

use std::cell::Cell;
use std::rc::Rc;

use js_sys::Number;
use viewwire_viewer::{BlendMode, DrawCommand};
use wasm_bindgen::prelude::*;
use web_sys::{
    CanvasRenderingContext2d, Gpu, GpuAdapter, GpuBindGroup, GpuBindGroupDescriptor,
    GpuBindGroupEntry, GpuBindGroupLayout, GpuBindGroupLayoutDescriptor, GpuBindGroupLayoutEntry,
    GpuBlendComponent, GpuBlendFactor, GpuBlendState, GpuBuffer, GpuBufferBinding,
    GpuBufferBindingLayout, GpuBufferBindingType, GpuBufferDescriptor, GpuCanvasAlphaMode,
    GpuCanvasConfiguration, GpuCanvasContext, GpuCanvasToneMapping, GpuCanvasToneMappingMode,
    GpuColorDict, GpuColorTargetState, GpuCopyExternalImageDestInfo,
    GpuCopyExternalImageSourceInfo, GpuDevice, GpuExtent3dDict, GpuFilterMode, GpuFragmentState,
    GpuLoadOp, GpuMipmapFilterMode, GpuPipelineLayout, GpuPipelineLayoutDescriptor,
    GpuRenderPassColorAttachment, GpuRenderPassDescriptor, GpuRenderPassEncoder, GpuRenderPipeline,
    GpuRenderPipelineDescriptor, GpuSampler, GpuSamplerBindingLayout, GpuSamplerDescriptor,
    GpuShaderModuleDescriptor, GpuStoreOp, GpuTexture, GpuTextureBindingLayout,
    GpuTextureDescriptor, GpuTextureFormat, GpuUncapturedErrorEvent, GpuVertexAttribute,
    GpuVertexBufferLayout, GpuVertexFormat, GpuVertexState, HtmlCanvasElement, gpu_buffer_usage,
    gpu_shader_stage, gpu_texture_usage,
};

use super::Target;
use super::frame::{ATTRIBUTES, Batch, Frame, Pass, TextSize, VERTEX_FLOATS, VERTICES_PER_QUAD};
use super::pictures::PictureCache;
use super::text::{TextCache, canvas_2d};

const SHADER: &str = include_str!("shaders/layers.wgsl");

/// The smallest vertex or gradient buffer, in bytes.
const MIN_BUFFER_SIZE: u32 = 64 * 1024;
const TEXT_FORMAT: GpuTextureFormat = GpuTextureFormat::Rgba8unorm;

/// A text texture and the bind group that draws with it.
struct TextTexture {
    texture: GpuTexture,
    bind_group: GpuBindGroup,
}

/// An offscreen image: a texture that a pass draws into and a later pass
/// samples, with the bind group that samples it.
struct Image {
    texture: GpuTexture,
    bind_group: GpuBindGroup,
    size: (u32, u32),
}

/// A buffer that grows to fit what is written to it.
struct GrowingBuffer {
    buffer: GpuBuffer,
    size: u32,
    usage: u32,
}

impl GrowingBuffer {
    fn new(device: &GpuDevice, usage: u32) -> Result<Self, JsValue> {
        let size = MIN_BUFFER_SIZE;
        let buffer = device.create_buffer(&GpuBufferDescriptor::new(size, usage))?;
        Ok(GrowingBuffer {
            buffer,
            size,
            usage,
        })
    }

    /// Writes `data` at the start of the buffer, replacing it with a larger
    /// one first if needed. Returns whether it was replaced.
    fn write(&mut self, device: &GpuDevice, data: &[f32]) -> Result<bool, JsValue> {
        let bytes = as_bytes(data);
        let needed = u32::try_from(bytes.len()).map_err(|_| "buffer too large")?;
        let grown = needed > self.size;
        if grown {
            let size = needed.next_power_of_two();
            let buffer = device.create_buffer(&GpuBufferDescriptor::new(size, self.usage))?;
            self.buffer.destroy();
            self.buffer = buffer;
            self.size = size;
        }
        device
            .queue()
            .write_buffer_with_u32_and_u8_slice(&self.buffer, 0, bytes)?;
        Ok(grown)
    }
}

/// The bytes of `data`.
fn as_bytes(data: &[f32]) -> &[u8] {
    // SAFETY: f32 has no padding and every byte pattern is a valid u8; the
    // slice covers exactly the memory of `data` and borrows it.
    unsafe { std::slice::from_raw_parts(data.as_ptr().cast::<u8>(), size_of_val(data)) }
}

pub struct WebGpu {
    device: GpuDevice,
    context: GpuCanvasContext,
    normal_pipeline: GpuRenderPipeline,
    add_pipeline: GpuRenderPipeline,
    shared_layout: GpuBindGroupLayout,
    text_layout: GpuBindGroupLayout,
    sampler: GpuSampler,
    /// The format of the canvas, which offscreen images share so that the
    /// same pipelines draw into both.
    format: GpuTextureFormat,
    vertices: GrowingBuffer,
    gradients: GrowingBuffer,
    /// Binds the gradients and the sampler; made again when the gradient
    /// buffer grows.
    shared_bind_group: GpuBindGroup,
    /// For quads without text.
    placeholder_text: TextTexture,
    texts: TextCache<TextTexture>,
    pictures: PictureCache<TextTexture>,
    /// The offscreen images, by number, kept between frames.
    images: Vec<Image>,
    /// Two canvases that text mipmaps are drawn into, each level from the
    /// one before.
    mip_canvases: [(HtmlCanvasElement, CanvasRenderingContext2d); 2],
    /// Whether colors brighter than SDR white are shown, and if not, why.
    hdr: Result<(), &'static str>,
    /// Logs the device's errors for as long as it lives.
    _on_error: Closure<dyn FnMut(GpuUncapturedErrorEvent)>,
    /// Set once the device is lost, after which it draws nothing.
    lost: Rc<Cell<bool>>,
}

/// The browser's WebGPU entry point, if it has one.
pub fn gpu() -> Option<Gpu> {
    let navigator = web_sys::window()?.navigator();
    let gpu = js_sys::Reflect::get(&navigator, &JsValue::from_str("gpu")).ok()?;
    if gpu.is_undefined() || gpu.is_null() {
        return None;
    }
    Some(gpu.unchecked_into())
}

impl WebGpu {
    /// Sets up WebGPU on `canvas`. The canvas is only claimed once a device
    /// is available, so that on failure it can still be used for WebGL.
    pub async fn new(canvas: &HtmlCanvasElement) -> Result<Self, JsValue> {
        let gpu = gpu().ok_or("WebGPU is not available")?;
        let adapter: GpuAdapter = gpu
            .request_adapter()
            .await?
            .into_option()
            .ok_or("no WebGPU adapter")?;
        let device: GpuDevice = adapter.request_device().await?;
        let context: GpuCanvasContext = canvas
            .get_context("webgpu")?
            .ok_or("cannot get a WebGPU canvas context")?
            .dyn_into()?;
        let (format, hdr) = configure(&gpu, &device, &context)?;

        let on_error =
            Closure::<dyn FnMut(GpuUncapturedErrorEvent)>::new(|event: GpuUncapturedErrorEvent| {
                let message = format!("WebGPU error: {}", event.error().message());
                web_sys::console::error_1(&message.into());
            });
        device.set_onuncapturederror(Some(on_error.as_ref().unchecked_ref()));
        let lost = Rc::new(Cell::new(false));
        watch_for_loss(&device, lost.clone());

        let shared_layout = bind_group_layout(
            &device,
            &[
                {
                    let entry = GpuBindGroupLayoutEntry::new(1, gpu_shader_stage::FRAGMENT);
                    let layout = GpuBufferBindingLayout::new();
                    layout.set_type(GpuBufferBindingType::ReadOnlyStorage);
                    entry.set_buffer(&layout);
                    entry
                },
                {
                    let entry = GpuBindGroupLayoutEntry::new(2, gpu_shader_stage::FRAGMENT);
                    entry.set_sampler(&GpuSamplerBindingLayout::new());
                    entry
                },
            ],
        )?;
        let text_layout = bind_group_layout(
            &device,
            &[{
                let entry = GpuBindGroupLayoutEntry::new(0, gpu_shader_stage::FRAGMENT);
                entry.set_texture(&GpuTextureBindingLayout::new());
                entry
            }],
        )?;
        let pipeline_layout = device.create_pipeline_layout(&GpuPipelineLayoutDescriptor::new(&[
            js_sys::JsNullable::wrap(shared_layout.clone()),
            js_sys::JsNullable::wrap(text_layout.clone()),
        ]));
        let normal_pipeline = pipeline(
            &device,
            &pipeline_layout,
            format,
            GpuBlendFactor::OneMinusSrcAlpha,
        )?;
        let add_pipeline = pipeline(&device, &pipeline_layout, format, GpuBlendFactor::One)?;

        let sampler_descriptor = GpuSamplerDescriptor::new();
        // Mipmaps keep text smooth when a layer is scaled down or tilted
        // away.
        sampler_descriptor.set_min_filter(GpuFilterMode::Linear);
        sampler_descriptor.set_mag_filter(GpuFilterMode::Linear);
        sampler_descriptor.set_mipmap_filter(GpuMipmapFilterMode::Linear);
        let sampler = device.create_sampler_with_descriptor(&sampler_descriptor);

        let vertices = GrowingBuffer::new(
            &device,
            gpu_buffer_usage::VERTEX | gpu_buffer_usage::COPY_DST,
        )?;
        let gradients = GrowingBuffer::new(
            &device,
            gpu_buffer_usage::STORAGE | gpu_buffer_usage::COPY_DST,
        )?;
        let shared_bind_group = shared_bind_group(&device, &shared_layout, &gradients, &sampler);
        let placeholder = device.create_texture(&GpuTextureDescriptor::new(
            TEXT_FORMAT,
            &[Number::from(1), Number::from(1)],
            gpu_texture_usage::TEXTURE_BINDING,
        ))?;
        let placeholder_text = text_texture(&device, &text_layout, placeholder)?;

        Ok(WebGpu {
            device,
            context,
            normal_pipeline,
            add_pipeline,
            shared_layout,
            text_layout,
            sampler,
            format,
            vertices,
            gradients,
            shared_bind_group,
            placeholder_text,
            texts: TextCache::new(),
            pictures: PictureCache::new(),
            images: Vec::new(),
            mip_canvases: [canvas_2d()?, canvas_2d()?],
            hdr,
            _on_error: on_error,
            lost,
        })
    }

    /// Whether the device was lost, for example because the GPU was reset.
    pub fn is_lost(&self) -> bool {
        self.lost.get()
    }

    /// Whether colors brighter than SDR white are shown, and if not, why.
    pub fn hdr(&self) -> Result<(), &'static str> {
        self.hdr
    }

    /// Whether pictures have loaded since the last frame.
    pub fn pictures_need_frame(&self, now: f64) -> bool {
        self.pictures.need_frame(now)
    }

    /// Clears the canvas and draws `commands`, building them into `frame`.
    pub fn render(&mut self, commands: &[DrawCommand], target: &Target, frame: &mut Frame) {
        self.texts.begin_frame();
        {
            let (device, layout, mip_canvases) =
                (&self.device, &self.text_layout, &self.mip_canvases);
            // Pictures are uploaded like text: premultiplied, with mipmaps.
            self.pictures.begin_frame(target.now, |canvas, size| {
                upload_text(device, layout, mip_canvases, canvas, size)
                    .inspect_err(|error| warn(&format!("cannot upload a picture: {error:?}")))
                    .ok()
            });
            let mut texts = self.texts.source(target.rasterizer, |canvas, size| {
                upload_text(device, layout, mip_canvases, canvas, size)
                    .inspect_err(|error| warn(&format!("cannot upload text: {error:?}")))
                    .ok()
            });
            frame.build(
                commands,
                target.logical_size,
                target.scale,
                self.hdr.is_ok(),
                &mut texts,
                &mut self.pictures,
            );
        }
        if let Err(error) = self.submit(target, frame) {
            warn(&format!("cannot render: {error:?}"));
        }
        self.texts.free_unused(|text| text.texture.destroy());
        self.pictures
            .free_unused(|picture| picture.texture.destroy());
    }

    fn submit(&mut self, target: &Target, frame: &Frame) -> Result<(), JsValue> {
        let (width, height) = target.logical_size;
        if width <= 0.0 || height <= 0.0 {
            return Ok(());
        }
        let device = &self.device;
        if !frame.vertices.is_empty() {
            self.vertices.write(device, &frame.vertices)?;
        }
        if self.gradients.write(device, &frame.gradients)? {
            self.shared_bind_group =
                shared_bind_group(device, &self.shared_layout, &self.gradients, &self.sampler);
        }

        // Images no longer drawn are freed.
        let image_count = frame
            .passes
            .iter()
            .filter(|pass| pass.image.is_some())
            .count();
        for image in self.images.drain(image_count.min(self.images.len())..) {
            image.texture.destroy();
        }
        let encoder = self.device.create_command_encoder();
        for pass in &frame.passes {
            let view = match pass.image {
                Some((index, width, height)) => {
                    self.image(index, width, height)?.texture.create_view()?
                }
                None => self.context.get_current_texture()?.create_view()?,
            };
            let attachment = GpuRenderPassColorAttachment::new_with_gpu_texture_view(
                GpuLoadOp::Clear,
                GpuStoreOp::Store,
                &view,
            );
            attachment.set_clear_value_gpu_color_dict(&GpuColorDict::new(0.0, 0.0, 0.0, 0.0));
            let render_pass = encoder.begin_render_pass(&GpuRenderPassDescriptor::new(&[
                js_sys::JsNullable::wrap(attachment),
            ]))?;
            self.draw_pass(&render_pass, pass);
            render_pass.end();
        }
        self.device.queue().submit(&[encoder.finish()]);
        Ok(())
    }

    /// Records the draw calls of `pass` into `render_pass`.
    fn draw_pass(&self, render_pass: &GpuRenderPassEncoder, pass: &Pass) {
        render_pass.set_bind_group(0, Some(&self.shared_bind_group));
        render_pass.set_vertex_buffer(0, Some(&self.vertices.buffer));
        let mut current_blend = None;
        for batch in &pass.batches {
            let blend = batch.blend();
            if current_blend != Some(blend) {
                render_pass.set_pipeline(match blend {
                    BlendMode::Normal => &self.normal_pipeline,
                    BlendMode::Add => &self.add_pipeline,
                });
                current_blend = Some(blend);
            }
            let (first, count, bind_group) = match batch {
                Batch::Fills { first, count, .. } => {
                    (*first, *count, &self.placeholder_text.bind_group)
                }
                Batch::Text { first, key, .. } => match self.texts.texture(key) {
                    Some(text) => (*first, VERTICES_PER_QUAD, &text.bind_group),
                    None => continue,
                },
                Batch::Image { first, image, .. } => match self.images.get(*image) {
                    Some(image) => (*first, VERTICES_PER_QUAD, &image.bind_group),
                    None => continue,
                },
                Batch::Picture { first, url, .. } => match self.pictures.texture(url) {
                    Some(picture) => (*first, VERTICES_PER_QUAD, &picture.bind_group),
                    None => continue,
                },
            };
            render_pass.set_bind_group(1, Some(bind_group));
            render_pass.draw_with_instance_count_and_first_vertex(count as u32, 1, first as u32);
        }
    }

    /// Offscreen image `index`, made, or made again at a new size, to be
    /// `width` by `height` device pixels. Images are numbered in the order
    /// their passes come, so the ones before `index` exist.
    fn image(&mut self, index: usize, width: u32, height: u32) -> Result<&Image, JsValue> {
        let current = self.images.get(index).map(|image| image.size);
        if current == Some((width, height)) {
            return Ok(&self.images[index]);
        }
        if index > self.images.len() {
            return Err("offscreen images out of order".into());
        }
        let texture = self.device.create_texture(&GpuTextureDescriptor::new(
            self.format,
            &[Number::from(width), Number::from(height)],
            gpu_texture_usage::TEXTURE_BINDING | gpu_texture_usage::RENDER_ATTACHMENT,
        ))?;
        let TextTexture {
            texture,
            bind_group,
        } = text_texture(&self.device, &self.text_layout, texture)?;
        let image = Image {
            texture,
            bind_group,
            size: (width, height),
        };
        if current.is_some() {
            std::mem::replace(&mut self.images[index], image)
                .texture
                .destroy();
        } else {
            self.images.push(image);
        }
        Ok(&self.images[index])
    }
}

/// Configures the canvas, for HDR where the display supports it, and returns
/// the format to draw in and whether HDR is on.
///
/// For HDR the canvas holds half floats, so that colors can go past 1, and
/// uses extended tone mapping, so that the browser shows values past 1
/// brighter than SDR white instead of clipping them. On an SDR display that
/// costs memory and shows nothing more, so the canvas is then 8 bits.
fn configure(
    gpu: &Gpu,
    device: &GpuDevice,
    context: &GpuCanvasContext,
) -> Result<(GpuTextureFormat, Result<(), &'static str>), JsValue> {
    let configuration = |format| {
        let configuration = GpuCanvasConfiguration::new(device, format);
        // Colors are premultiplied, matching the WebGL canvas's default
        // compositing with the page.
        configuration.set_alpha_mode(GpuCanvasAlphaMode::Premultiplied);
        configuration
    };
    if !display_is_hdr() {
        let format = gpu.get_preferred_canvas_format();
        context.configure(&configuration(format))?;
        return Ok((format, Err("the display is not HDR")));
    }
    let format = GpuTextureFormat::Rgba16float;
    let hdr_configuration = configuration(format);
    let tone_mapping = GpuCanvasToneMapping::new();
    tone_mapping.set_mode(GpuCanvasToneMappingMode::Extended);
    hdr_configuration.set_tone_mapping(&tone_mapping);
    context.configure(&hdr_configuration)?;
    // A browser without extended tone mapping ignores it, and clips.
    let extended = context
        .get_configuration()
        .and_then(|configuration| configuration.get_tone_mapping())
        .and_then(|tone_mapping| tone_mapping.get_mode())
        == Some(GpuCanvasToneMappingMode::Extended);
    let hdr = if extended {
        Ok(())
    } else {
        Err("the browser has no extended tone mapping")
    };
    Ok((format, hdr))
}

/// Whether the display can show high dynamic range, as the browser reports
/// it.
fn display_is_hdr() -> bool {
    web_sys::window()
        .and_then(|window| window.match_media("(dynamic-range: high)").ok().flatten())
        .is_some_and(|query| query.matches())
}

fn warn(message: &str) {
    web_sys::console::warn_1(&message.into());
}

/// Sets `lost` when the device is lost, which happens, for example, when
/// the GPU driver restarts.
fn watch_for_loss(device: &GpuDevice, lost: Rc<Cell<bool>>) {
    let promise = device.lost();
    js_sys::futures::spawn_local(async move {
        if let Ok(info) = promise.await {
            warn(&format!("the WebGPU device was lost: {}", info.message()));
            lost.set(true);
        }
    });
}

fn bind_group_layout(
    device: &GpuDevice,
    entries: &[GpuBindGroupLayoutEntry],
) -> Result<GpuBindGroupLayout, JsValue> {
    device.create_bind_group_layout(&GpuBindGroupLayoutDescriptor::new(entries))
}

fn shared_bind_group(
    device: &GpuDevice,
    layout: &GpuBindGroupLayout,
    gradients: &GrowingBuffer,
    sampler: &GpuSampler,
) -> GpuBindGroup {
    device.create_bind_group(&GpuBindGroupDescriptor::new(
        &[
            GpuBindGroupEntry::new_with_gpu_buffer_binding(
                1,
                &GpuBufferBinding::new(&gradients.buffer),
            ),
            GpuBindGroupEntry::new(2, sampler),
        ],
        layout,
    ))
}

fn text_texture(
    device: &GpuDevice,
    layout: &GpuBindGroupLayout,
    texture: GpuTexture,
) -> Result<TextTexture, JsValue> {
    let view = texture.create_view()?;
    let bind_group = device.create_bind_group(&GpuBindGroupDescriptor::new(
        &[GpuBindGroupEntry::new_with_gpu_texture_view(0, &view)],
        layout,
    ));
    Ok(TextTexture {
        texture,
        bind_group,
    })
}

/// A pipeline that blends premultiplied colors with `destination` as the
/// factor of what is already drawn: one minus the source alpha for normal
/// blending, one for adding.
fn pipeline(
    device: &GpuDevice,
    layout: &GpuPipelineLayout,
    format: GpuTextureFormat,
    destination: GpuBlendFactor,
) -> Result<GpuRenderPipeline, JsValue> {
    let module = device.create_shader_module(&GpuShaderModuleDescriptor::new(SHADER));
    let attributes: Vec<GpuVertexAttribute> = ATTRIBUTES
        .iter()
        .enumerate()
        .map(|(location, &(offset, size))| {
            let format = match size {
                1 => GpuVertexFormat::Float32,
                2 => GpuVertexFormat::Float32x2,
                3 => GpuVertexFormat::Float32x3,
                _ => GpuVertexFormat::Float32x4,
            };
            GpuVertexAttribute::new(format, (offset * size_of::<f32>()) as u32, location as u32)
        })
        .collect();
    let buffer_layout =
        GpuVertexBufferLayout::new((VERTEX_FLOATS * size_of::<f32>()) as u32, &attributes);
    let vertex = GpuVertexState::new(&module);
    vertex.set_entry_point("vertex_main");
    vertex.set_buffers(&[js_sys::JsNullable::wrap(buffer_layout)]);

    let component = GpuBlendComponent::new();
    component.set_src_factor(GpuBlendFactor::One);
    component.set_dst_factor(destination);
    let target = GpuColorTargetState::new(format);
    target.set_blend(&GpuBlendState::new(&component, &component));
    let fragment = GpuFragmentState::new(&module, &[js_sys::JsNullable::wrap(target)]);
    fragment.set_entry_point("fragment_main");

    let descriptor = GpuRenderPipelineDescriptor::new(layout, &vertex);
    descriptor.set_fragment(&fragment);
    device.create_render_pipeline(&descriptor)
}

/// Uploads the rasterized text or the picture in `canvas` as a texture with
/// a full chain of mipmaps, each drawn by the 2D canvas at half the size of the one before.
fn upload_text(
    device: &GpuDevice,
    layout: &GpuBindGroupLayout,
    mip_canvases: &[(HtmlCanvasElement, CanvasRenderingContext2d); 2],
    canvas: &HtmlCanvasElement,
    size: TextSize,
) -> Result<TextTexture, JsValue> {
    let levels = u32::BITS - size.width.max(size.height).leading_zeros();
    let descriptor = GpuTextureDescriptor::new(
        TEXT_FORMAT,
        &[Number::from(size.width), Number::from(size.height)],
        gpu_texture_usage::TEXTURE_BINDING
            | gpu_texture_usage::COPY_DST
            | gpu_texture_usage::RENDER_ATTACHMENT,
    );
    descriptor.set_mip_level_count(levels);
    let texture = device.create_texture(&descriptor)?;
    let queue = device.queue();
    let (mut width, mut height) = (size.width, size.height);
    let mut source = canvas;
    for level in 0..levels {
        if level > 0 {
            let (next_width, next_height) = ((width / 2).max(1), (height / 2).max(1));
            let (mip_canvas, context) = &mip_canvases[level as usize % 2];
            mip_canvas.set_width(next_width);
            mip_canvas.set_height(next_height);
            context.draw_image_with_html_canvas_element_and_dw_and_dh(
                source,
                0.0,
                0.0,
                f64::from(next_width),
                f64::from(next_height),
            )?;
            (width, height, source) = (next_width, next_height, mip_canvas);
        }
        let destination = GpuCopyExternalImageDestInfo::new(&texture);
        destination.set_mip_level(level);
        // Premultiplied, so that alpha is the coverage of each pixel.
        destination.set_premultiplied_alpha(true);
        let extent = GpuExtent3dDict::new(width);
        extent.set_height(height);
        queue.copy_external_image_to_texture_with_gpu_extent_3d_dict(
            &GpuCopyExternalImageSourceInfo::new_with_html_canvas_element(source),
            &destination,
            &extent,
        )?;
    }
    text_texture(device, layout, texture)
}

#[cfg(test)]
mod tests {
    use viewwire_viewer::MAX_GRADIENT_STOPS;

    use super::super::frame::GRADIENT_TEXELS;
    use super::*;

    #[test]
    fn the_shader_is_valid_wgsl() {
        let module = naga::front::wgsl::parse_str(SHADER).expect("parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("valid");
    }

    #[test]
    fn the_shader_agrees_with_the_vertex_layout() {
        assert!(SHADER.contains(&format!("const GRADIENT_TEXELS: u32 = {GRADIENT_TEXELS}u;")));
        assert!(SHADER.contains(&format!("const MAX_STOPS: u32 = {MAX_GRADIENT_STOPS}u;")));
        let module = naga::front::wgsl::parse_str(SHADER).expect("parses");
        let input = module
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_deref() == Some("VertexInput"))
            .expect("VertexInput")
            .1;
        let naga::TypeInner::Struct { members, .. } = &input.inner else {
            panic!("VertexInput is a struct");
        };
        assert_eq!(members.len(), ATTRIBUTES.len());
        for (location, (member, &(_, size))) in members.iter().zip(&ATTRIBUTES).enumerate() {
            let Some(naga::Binding::Location {
                location: bound, ..
            }) = member.binding
            else {
                panic!("{:?} has no location", member.name);
            };
            assert_eq!(bound as usize, location, "{:?}", member.name);
            let components = match module.types[member.ty].inner {
                naga::TypeInner::Scalar(_) => 1,
                naga::TypeInner::Vector { size, .. } => size as usize,
                ref other => panic!("{other:?}"),
            };
            assert_eq!(components, size, "{:?}", member.name);
        }
    }
}
