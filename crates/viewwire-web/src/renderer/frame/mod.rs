//! Turning draw commands into what a GPU draws: vertices, batches of
//! vertices drawn with one call, and the rows of gradient stops. Shared by
//! the WebGL and WebGPU renderers, and free of browser APIs, so it is tested
//! natively.
//!
//! Every layer is a quad whose corners are mapped by the layer's matrix to
//! homogeneous clip coordinates; the GPU does the perspective divide, so
//! texture coordinates are interpolated correctly on tilted layers. What the
//! fragment shader does with a quad (fill, text, shadow, gradient, picture,
//! or an image drawn through an effect) and everything it needs for that travel as
//! vertex attributes, except gradient stops, which are too many and go in a
//! separate table.
//!
//! A downloaded image, a layer's `background_image`, is called a picture
//! here, to tell it from the offscreen images of subtrees.
//!
//! A frame is drawn in passes: one into each offscreen image of a subtree
//! with an effect, then one onto the screen. A pass comes before every pass
//! that draws its image, so each is drawn in one go.

use std::sync::Arc;

use viewwire_display::{
    BlendMode, Color, DrawCommand, Font, Gradient, GradientShape, Highlight, HorizontalAlignment,
    MAX_CLIPS, MAX_GRADIENT_STOPS, Quad, Rect, SubtreeEffect, Text, VerticalAlignment,
};

/// Floats per vertex: homogeneous clip x, y, w; texture u, v; local x, y;
/// frame width, height; shadow rectangle x, y, width, height (or a
/// gradient's geometry, or an effect's parameters); sigma (or a gradient's
/// row); corner radius; kind; premultiplied red, green, blue, alpha; then
/// the highlight: toward the eye x, y, z; normal x, y, z; light x, y, z;
/// strength; shininess; brightness; then for each of [`MAX_CLIPS`] clips,
/// the homogeneous x, y, and w of the position in the clipping layer's
/// coordinates, and the clip's width, height, and corner radius, which are
/// all -1 for no clip.
pub const VERTEX_FLOATS: usize = 32 + 6 * MAX_CLIPS;
pub const VERTICES_PER_QUAD: usize = 6;
/// Each vertex attribute: its offset in floats and its number of floats, in
/// shader location order.
/// WebGL 2 guarantees only 16 attributes, so the sigma, corner radius, and
/// kind share one.
pub const ATTRIBUTES: [(usize, usize); 15] = [
    (0, 3),  // position
    (3, 2),  // uv
    (5, 2),  // local
    (7, 2),  // box
    (9, 4),  // rect
    (13, 3), // sigma, corner radius, kind
    (16, 4), // color
    (20, 3), // toward eye
    (23, 3), // normal
    (26, 3), // light
    (29, 3), // specular
    (32, 3), // first clip's position
    (35, 3), // first clip's size and corner radius
    (38, 3), // second clip's position
    (41, 3), // second clip's size and corner radius
];
/// How far a fill with rounded corners extends past its frame, in logical
/// pixels, so that the fragment shader antialiases its straight edges too,
/// instead of the edges of the triangles.
const ROUNDED_FILL_MARGIN: f32 = 1.5;
/// How far a shadow's blur reaches past its rectangle, in standard
/// deviations; the rest of the Gaussian is invisible.
const SHADOW_REACH: f32 = 3.0;
/// Groups of four floats per gradient row: two of stop positions, then one
/// premultiplied color per stop.
pub const GRADIENT_TEXELS: usize = 2 + MAX_GRADIENT_STOPS;
/// Floats per gradient row.
pub const GRADIENT_FLOATS: usize = 4 * GRADIENT_TEXELS;
/// Most gradients drawn in one frame: the smallest maximum texture height
/// WebGL 2 allows. Gradients beyond it are not drawn.
pub const MAX_GRADIENTS: usize = 2048;
/// The largest offscreen image, in device pixels on each side: the smallest
/// maximum texture size WebGPU guarantees is 8192, and this leaves memory for
/// several.
pub const MAX_IMAGE_SIZE: u32 = 4096;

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
    /// A gradient whose stops are in `row` of the gradient table.
    Gradient {
        shape: GradientShape,
        row: usize,
    },
    /// An offscreen image, drawn through an effect and clipped to the frame.
    Image(SubtreeEffect),
    /// A downloaded picture, tinted and clipped to the frame.
    Picture,
}

/// The size of a rasterized line of text, in device pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSize {
    pub width: u32,
    pub height: u32,
    /// Advance width of the text.
    pub advance: f32,
    /// Empty space left of the text origin, so that glyphs that overhang
    /// their advance are not cut off.
    pub padding: f32,
}

/// Where text textures come from: a renderer rasterizes and caches them.
pub trait TextSource {
    /// Makes sure the text known as `key` is rasterized, and returns its
    /// size, or `None` if it has no visible size.
    fn text(&mut self, key: &str, content: &str, css_font: &str) -> Option<TextSize>;
}

/// Where downloaded pictures come from: a renderer downloads, uploads, and
/// caches them.
pub trait PictureSource {
    /// The size in pixels of the picture at `url`, if it has loaded; if it
    /// has not, starts downloading it unless that has begun or failed.
    fn picture(&mut self, url: &Arc<str>) -> Option<(u32, u32)>;
}

/// A range of the vertices drawn with one draw call.
#[derive(Clone, Debug, PartialEq)]
pub enum Batch {
    Fills {
        first: usize,
        count: usize,
        blend: BlendMode,
    },
    /// One quad of text, drawn with its texture.
    Text {
        first: usize,
        key: String,
        blend: BlendMode,
    },
    /// One quad showing offscreen image `image`, drawn by an earlier pass.
    Image {
        first: usize,
        image: usize,
        blend: BlendMode,
    },
    /// One quad showing the downloaded picture at `url`.
    Picture {
        first: usize,
        url: Arc<str>,
        blend: BlendMode,
    },
}

impl Batch {
    pub fn blend(&self) -> BlendMode {
        match self {
            Batch::Fills { blend, .. }
            | Batch::Text { blend, .. }
            | Batch::Image { blend, .. }
            | Batch::Picture { blend, .. } => *blend,
        }
    }
}

/// What one pass draws into, and its batches.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pass {
    /// The offscreen image drawn into, numbered from 0 in each frame in the
    /// order the passes are drawn, with its size in device pixels; `None`
    /// for the screen.
    pub image: Option<(usize, u32, u32)>,
    pub batches: Vec<Batch>,
}

/// A pass being built, with the space its quads are drawn in.
struct OpenPass {
    pass: Pass,
    /// Size of the drawing area, in the units of the quads drawn into it.
    size: (f32, f32),
    /// Device pixels per unit.
    scale: f32,
    /// Size of the offscreen image in device pixels; `None` for the screen.
    /// The image is numbered when its pass is finished.
    pixels: Option<(u32, u32)>,
}

/// Everything a renderer uploads and draws for one frame.
#[derive(Default)]
pub struct Frame {
    pub vertices: Vec<f32>,
    /// In the order they are drawn: the screen last.
    pub passes: Vec<Pass>,
    /// Gradient rows of [`GRADIENT_FLOATS`] floats, always at least one, so
    /// that the table is never empty.
    pub gradients: Vec<f32>,
    /// The highest highlight brightness drawn: 1 where colors brighter than
    /// SDR white cannot be shown, so that highlights keep their SDR look.
    max_highlight_brightness: f32,
    /// The passes being built, innermost last; the screen's is first.
    open: Vec<OpenPass>,
    /// The number of offscreen images so far.
    images: usize,
}

impl Frame {
    /// Fills the frame from `commands`, for a drawing area of `logical_size`
    /// at `scale` device pixels per logical pixel, getting text from
    /// `texts` and pictures from `pictures`. `hdr` says whether colors
    /// brighter than SDR white are shown.
    pub fn build(
        &mut self,
        commands: &[DrawCommand],
        logical_size: (f32, f32),
        scale: f32,
        hdr: bool,
        texts: &mut impl TextSource,
        pictures: &mut impl PictureSource,
    ) {
        self.max_highlight_brightness = if hdr { f32::INFINITY } else { 1.0 };
        self.vertices.clear();
        self.passes.clear();
        self.gradients.clear();
        self.images = 0;
        self.open.clear();
        self.open.push(OpenPass {
            pass: Pass::default(),
            size: logical_size,
            scale,
            pixels: None,
        });
        for command in commands {
            match command {
                DrawCommand::Fill {
                    quad,
                    color,
                    highlight,
                    blend,
                } => {
                    let area = fill_area(quad);
                    self.push_untextured(quad, area, Kind::Fill, *color, highlight, *blend);
                }
                DrawCommand::Gradient {
                    quad,
                    gradient,
                    highlight,
                    blend,
                } => {
                    let row = self.gradients.len() / GRADIENT_FLOATS;
                    if row >= MAX_GRADIENTS {
                        continue;
                    }
                    push_gradient(&mut self.gradients, gradient);
                    let kind = Kind::Gradient {
                        shape: gradient.shape,
                        row,
                    };
                    let area = fill_area(quad);
                    // The color comes from the gradient table.
                    let color = Color::default();
                    self.push_untextured(quad, area, kind, color, highlight, *blend);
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
                    self.push_untextured(quad, area, kind, *color, &None, *blend);
                }
                DrawCommand::Text {
                    quad,
                    text,
                    color,
                    highlight,
                    blend,
                } => self.push_text(quad, text, *color, highlight, *blend, texts),
                DrawCommand::Image {
                    quad,
                    url,
                    tint,
                    highlight,
                    blend,
                } => {
                    if let Some(size) = pictures.picture(url) {
                        let area = fill_area(quad);
                        let uv = cover_uv(quad, area, size);
                        let first =
                            self.push_vertices(quad, area, uv, Kind::Picture, *tint, highlight);
                        self.current().pass.batches.push(Batch::Picture {
                            first,
                            url: url.clone(),
                            blend: *blend,
                        });
                    }
                }
                DrawCommand::BeginOffscreen {
                    width,
                    height,
                    scale: screen_scale,
                } => {
                    let pixels = |units: f32| {
                        ((units * scale * screen_scale).ceil() as u32).clamp(1, MAX_IMAGE_SIZE)
                    };
                    let (pixel_width, pixel_height) = (pixels(*width), pixels(*height));
                    self.open.push(OpenPass {
                        pass: Pass::default(),
                        size: (*width, *height),
                        scale: (pixel_width as f32 / width).min(pixel_height as f32 / height),
                        pixels: Some((pixel_width, pixel_height)),
                    });
                }
                DrawCommand::EndOffscreen {
                    quad,
                    opacity,
                    effect,
                    blend,
                } => {
                    // The screen's pass is never closed here.
                    if self.open.len() < 2 {
                        continue;
                    }
                    let open = self.open.pop().expect("an offscreen pass");
                    if let Some(image) = self.finish(open) {
                        self.push_image(quad, image, *effect, *opacity, *blend);
                    }
                }
            }
        }
        // Passes left open by a missing EndOffscreen, then the screen.
        while let Some(open) = self.open.pop() {
            self.finish(open);
        }
        if self.gradients.is_empty() {
            self.gradients.resize(GRADIENT_FLOATS, 0.0);
        }
    }

    /// `highlight` with its brightness at most what this frame shows.
    fn capped(&self, highlight: &Option<Highlight>) -> Option<Highlight> {
        highlight.map(|highlight| Highlight {
            brightness: highlight.brightness.min(self.max_highlight_brightness),
            ..highlight
        })
    }

    /// Adds `open` to the passes, numbering its image, if it has one, after
    /// those of the passes before it, so that images are numbered in the
    /// order their passes are drawn even when they nest. Returns the image's
    /// number.
    fn finish(&mut self, open: OpenPass) -> Option<usize> {
        let mut pass = open.pass;
        let image = open.pixels.map(|(width, height)| {
            let image = self.images;
            self.images += 1;
            pass.image = Some((image, width, height));
            image
        });
        self.passes.push(pass);
        image
    }

    /// The pass being built.
    fn current(&mut self) -> &mut OpenPass {
        self.open.last_mut().expect("the screen's pass is open")
    }

    /// The screen's batches, once built.
    #[cfg(test)]
    pub fn screen_batches(&self) -> &[Batch] {
        self.passes.last().map_or(&[], |pass| &pass.batches)
    }

    /// Appends a quad to the vertices, in the current pass's clip space, and
    /// returns the index of its first vertex.
    fn push_vertices(
        &mut self,
        quad: &Quad,
        area: [f32; 4],
        uv: [f32; 4],
        kind: Kind,
        color: Color,
        highlight: &Option<Highlight>,
    ) -> usize {
        let first = self.vertices.len() / VERTEX_FLOATS;
        let highlight = self.capped(highlight);
        push_quad(
            &mut self.vertices,
            quad,
            area,
            uv,
            kind,
            color,
            highlight.as_ref(),
        );
        let (width, height) = self.current().size;
        to_clip(&mut self.vertices[first * VERTEX_FLOATS..], width, height);
        first
    }

    /// Adds a quad that shows offscreen image `image` through `effect`.
    fn push_image(
        &mut self,
        quad: &Quad,
        image: usize,
        effect: SubtreeEffect,
        opacity: f32,
        blend: BlendMode,
    ) {
        let area = fill_area(quad);
        let uv = [
            area[0] / quad.width,
            area[1] / quad.height,
            area[2] / quad.width,
            area[3] / quad.height,
        ];
        let color = Color {
            red: 1.0,
            green: 1.0,
            blue: 1.0,
            alpha: opacity,
        };
        let first = self.push_vertices(quad, area, uv, Kind::Image(effect), color, &None);
        self.current().pass.batches.push(Batch::Image {
            first,
            image,
            blend,
        });
    }

    /// The number of gradient rows.
    pub fn gradient_rows(&self) -> usize {
        self.gradients.len() / GRADIENT_FLOATS
    }

    /// Adds a quad without a texture, extending the current batch if it is
    /// untextured too and blends the same way.
    fn push_untextured(
        &mut self,
        quad: &Quad,
        area: [f32; 4],
        kind: Kind,
        color: Color,
        highlight: &Option<Highlight>,
        blend: BlendMode,
    ) {
        let first = self.push_vertices(quad, area, [0.0; 4], kind, color, highlight);
        match self.current().pass.batches.last_mut() {
            Some(Batch::Fills {
                count,
                blend: batch_blend,
                ..
            }) if *batch_blend == blend => *count += VERTICES_PER_QUAD,
            _ => self.current().pass.batches.push(Batch::Fills {
                first,
                count: VERTICES_PER_QUAD,
                blend,
            }),
        }
    }

    fn push_text(
        &mut self,
        quad: &Quad,
        text: &Text,
        color: Color,
        highlight: &Option<Highlight>,
        blend: BlendMode,
        texts: &mut impl TextSource,
    ) {
        let scale = self.current().scale;
        let css_font = css_font(&text.font, scale);
        let key = format!("{scale}\u{0}{css_font}\u{0}{}", text.content);
        let Some(size) = texts.text(&key, &text.content, &css_font) else {
            return;
        };

        // Place the texture in the layer's coordinates, in logical pixels.
        let width = size.width as f32 / scale;
        let height = size.height as f32 / scale;
        let advance = size.advance / scale;
        let padding = size.padding / scale;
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

        let first = self.push_vertices(
            quad,
            [x, y, x + width, y + height],
            [0.0, 0.0, 1.0, 1.0],
            Kind::Text,
            color,
            highlight,
        );
        self.current()
            .pass
            .batches
            .push(Batch::Text { first, key, blend });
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

/// Texture coordinates (left, top, right, bottom) of `area`, in the
/// coordinates of `quad`, for a picture of `size` pixels that covers the
/// quad: scaled to keep its aspect ratio, centered, and cropped on the
/// sides that overflow.
fn cover_uv(quad: &Quad, area: [f32; 4], size: (u32, u32)) -> [f32; 4] {
    let (width, height) = (quad.width.max(1e-6), quad.height.max(1e-6));
    let picture_aspect = size.0.max(1) as f32 / size.1.max(1) as f32;
    let frame_aspect = width / height;
    // The fraction of the picture's width and height that shows.
    let (shown_u, shown_v) = if picture_aspect > frame_aspect {
        (frame_aspect / picture_aspect, 1.0)
    } else {
        (1.0, picture_aspect / frame_aspect)
    };
    let u = |x: f32| (1.0 - shown_u) / 2.0 + x / width * shown_u;
    let v = |y: f32| (1.0 - shown_v) / 2.0 + y / height * shown_v;
    [u(area[0]), v(area[1]), u(area[2]), v(area[3])]
}

/// Maps the homogeneous positions of `vertices` from units of a drawing area
/// of `width` by `height`, with y down, to clip space, with y up, before the
/// divide by w.
fn to_clip(vertices: &mut [f32], width: f32, height: f32) {
    for vertex in vertices.as_chunks_mut::<VERTEX_FLOATS>().0 {
        let w = vertex[2];
        vertex[0] = vertex[0] / width * 2.0 - w;
        vertex[1] = w - vertex[1] / height * 2.0;
    }
}

/// Appends a gradient row for `gradient`: its stop positions, then its
/// premultiplied colors, with unused stops repeating the last.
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
    // The rectangle, sigma, and kind as the shader sees them.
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
        Kind::Image(SubtreeEffect::Lens(lens)) => (
            [lens.strength, lens.radius[0], lens.radius[1], 0.0],
            0.0,
            5.0,
        ),
        Kind::Picture => ([0.0; 4], 0.0, 6.0),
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
                vertices.extend_from_slice(&[
                    highlight.strength,
                    highlight.shininess,
                    highlight.brightness,
                ]);
            }
            None => vertices.extend_from_slice(&[0.0; 12]),
        }
        for clip in &quad.clips {
            match clip {
                Some(clip) => {
                    let [cx, cy, _, cw] = clip.transform.project(x, y);
                    vertices.extend_from_slice(&[
                        cx,
                        cy,
                        cw,
                        clip.width,
                        clip.height,
                        clip.corner_radius,
                    ]);
                }
                None => vertices.extend_from_slice(&[0.0, 0.0, 1.0, -1.0, -1.0, -1.0]),
            }
        }
    }
}

/// The CSS font shorthand for `font` at `scale` device pixels per logical
/// pixel. The display core guarantees that the family name contains only
/// letters, digits, spaces, and hyphens, so quoting it is safe.
pub fn css_font(font: &Font, scale: f32) -> String {
    let style = if font.italic { "italic" } else { "normal" };
    let size = font.size * scale;
    let family = match font.family.as_str() {
        generic @ ("sans-serif" | "serif" | "monospace") => generic.to_owned(),
        name => format!("\"{name}\", sans-serif"),
    };
    format!("{style} {} {size}px {family}", font.weight)
}

#[cfg(test)]
mod tests;
