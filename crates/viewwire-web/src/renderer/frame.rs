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

use std::rc::Rc;

use viewwire_viewer::{
    BlendMode, Color, DrawCommand, Font, Gradient, GradientShape, Highlight, HorizontalAlignment,
    MAX_GRADIENT_STOPS, Quad, Rect, SubtreeEffect, Text, VerticalAlignment,
};

/// Floats per vertex: homogeneous clip x, y, w; texture u, v; local x, y;
/// frame width, height; shadow rectangle x, y, width, height (or a
/// gradient's geometry, or an effect's parameters); sigma (or a gradient's
/// row); corner radius; kind; premultiplied red, green, blue, alpha; then
/// the highlight: toward the eye x, y, z; normal x, y, z; light x, y, z;
/// strength; shininess; brightness.
pub const VERTEX_FLOATS: usize = 32;
pub const VERTICES_PER_QUAD: usize = 6;
/// Each vertex attribute: its offset in floats and its number of floats, in
/// shader location order.
pub const ATTRIBUTES: [(usize, usize); 13] = [
    (0, 3),  // position
    (3, 2),  // uv
    (5, 2),  // local
    (7, 2),  // box
    (9, 4),  // rect
    (13, 1), // sigma
    (14, 1), // corner radius
    (15, 1), // kind
    (16, 4), // color
    (20, 3), // toward eye
    (23, 3), // normal
    (26, 3), // light
    (29, 3), // specular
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
    fn picture(&mut self, url: &Rc<str>) -> Option<(u32, u32)>;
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
        url: Rc<str>,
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
    }
}

/// The CSS font shorthand for `font` at `scale` device pixels per logical
/// pixel. The viewer core guarantees that the family name contains only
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
mod tests {
    use viewwire_protocol::v1;
    use viewwire_viewer::Scene;

    use super::*;

    /// Text of a fixed size, recording what was asked for, and pictures, of
    /// which only those whose path contains "loaded" have loaded, at 400 by
    /// 100 pixels.
    #[derive(Default)]
    struct FixedText {
        asked: Vec<String>,
        pictures_asked: Vec<String>,
    }

    impl PictureSource for FixedText {
        fn picture(&mut self, url: &Rc<str>) -> Option<(u32, u32)> {
            self.pictures_asked.push(url.to_string());
            url.contains("loaded").then_some((400, 100))
        }
    }

    impl TextSource for FixedText {
        fn text(&mut self, key: &str, _content: &str, _css_font: &str) -> Option<TextSize> {
            self.asked.push(key.to_owned());
            Some(TextSize {
                width: 40,
                height: 20,
                advance: 38.0,
                padding: 1.0,
            })
        }
    }

    fn layer(id: u32, properties: v1::LayerProperties) -> v1::Operation {
        v1::Operation {
            kind: Some(v1::operation::Kind::SetLayer(v1::SetLayer {
                id,
                properties: Some(v1::LayerProperties {
                    frame: Some(v1::Rect {
                        x: 0.0,
                        y: 0.0,
                        width: 100.0,
                        height: 50.0,
                    }),
                    ..properties
                }),
                children: None,
            })),
        }
    }

    fn white() -> Option<v1::Color> {
        Some(v1::Color {
            red: 1.0,
            green: 1.0,
            blue: 1.0,
            alpha: 1.0,
        })
    }

    /// A frame for a root with children laid out by `children`.
    fn frame_of(children: Vec<v1::LayerProperties>) -> (Frame, FixedText) {
        frame_with(children, v1::LayerProperties::default(), false)
    }

    /// A frame for a root with `root` properties, children laid out by
    /// `children`, drawn with or without HDR.
    fn frame_with(
        children: Vec<v1::LayerProperties>,
        root: v1::LayerProperties,
        hdr: bool,
    ) -> (Frame, FixedText) {
        let ids: Vec<u32> = (2..2 + children.len() as u32).collect();
        let mut operations: Vec<v1::Operation> = children
            .into_iter()
            .zip(&ids)
            .map(|(properties, &id)| layer(id, properties))
            .collect();
        operations.push(v1::Operation {
            kind: Some(v1::operation::Kind::SetLayer(v1::SetLayer {
                id: 1,
                properties: Some(root),
                children: Some(v1::LayerList { ids }),
            })),
        });
        operations.push(v1::Operation {
            kind: Some(v1::operation::Kind::SetRoot(v1::SetRoot { id: 1 })),
        });
        let mut scene = Scene::new();
        scene
            .apply(&v1::Transaction { operations }, 0.0)
            .expect("valid scene");
        let mut commands = Vec::new();
        scene.draw(0.0, &mut commands);
        let mut frame = Frame::default();
        let mut texts = FixedText::default();
        let mut pictures = FixedText::default();
        frame.build(
            &commands,
            (200.0, 100.0),
            2.0,
            hdr,
            &mut texts,
            &mut pictures,
        );
        texts.pictures_asked = pictures.pictures_asked;
        (frame, texts)
    }

    fn fill(blend: v1::BlendMode) -> v1::LayerProperties {
        v1::LayerProperties {
            background_color: white(),
            blend_mode: Some(blend as i32),
            ..Default::default()
        }
    }

    #[test]
    fn fills_share_a_batch_until_the_blend_mode_changes() {
        let (frame, _) = frame_of(vec![
            fill(v1::BlendMode::Normal),
            fill(v1::BlendMode::Normal),
            fill(v1::BlendMode::Add),
            fill(v1::BlendMode::Normal),
        ]);
        let blends: Vec<(usize, BlendMode)> = frame
            .screen_batches()
            .iter()
            .map(|batch| match batch {
                Batch::Fills { count, blend, .. } => (count / VERTICES_PER_QUAD, *blend),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            blends,
            [
                (2, BlendMode::Normal),
                (1, BlendMode::Add),
                (1, BlendMode::Normal)
            ]
        );
        assert_eq!(frame.vertices.len(), 4 * VERTICES_PER_QUAD * VERTEX_FLOATS);
        // No gradient, but the table has a row.
        assert_eq!(frame.gradient_rows(), 1);
    }

    #[test]
    fn gradients_get_rows_with_padded_premultiplied_stops() {
        let gradient = v1::LayerProperties {
            background_gradient: Some(v1::Gradient {
                shape: Some(v1::gradient::Shape::Radial(v1::RadialGradient {
                    center_x: 0.5,
                    center_y: 0.5,
                    radius_x: 0.5,
                    radius_y: 0.5,
                })),
                stops: vec![
                    v1::GradientStop {
                        position: 0.0,
                        color: white(),
                    },
                    v1::GradientStop {
                        position: 0.6,
                        color: Some(v1::Color {
                            red: 1.0,
                            green: 0.0,
                            blue: 0.0,
                            alpha: 0.5,
                        }),
                    },
                ],
            }),
            ..Default::default()
        };
        let (frame, _) = frame_of(vec![gradient.clone(), gradient]);
        assert_eq!(frame.gradient_rows(), 2);
        let row = &frame.gradients[GRADIENT_FLOATS..];
        // Positions, the last repeated into the unused stops.
        assert_eq!(&row[..3], &[0.0, 0.6, 0.6]);
        assert_eq!(row[7], 0.6);
        // The second stop's color, premultiplied, and repeated after it.
        assert_eq!(&row[12..16], &[0.5, 0.0, 0.0, 0.5]);
        assert_eq!(&row[GRADIENT_FLOATS - 4..], &[0.5, 0.0, 0.0, 0.5]);
        // The second quad points at row 1, as a radial gradient (kind 4).
        let second = &frame.vertices[VERTICES_PER_QUAD * VERTEX_FLOATS..];
        assert_eq!(second[13], 1.0);
        assert_eq!(second[15], 4.0);
    }

    #[test]
    fn text_is_placed_in_logical_pixels_and_snapped() {
        let text = v1::LayerProperties {
            text: Some(v1::Text {
                content: "Hi".to_owned(),
                horizontal_alignment: v1::HorizontalAlignment::Center as i32,
                ..Default::default()
            }),
            ..Default::default()
        };
        let (frame, texts) = frame_of(vec![text]);
        assert_eq!(texts.asked.len(), 1);
        assert!(texts.asked[0].ends_with("Hi"));
        let [Batch::Text { first: 0, .. }] = frame.screen_batches() else {
            panic!("{:?}", frame.passes);
        };
        // At scale 2 the 40 by 20 texture is 20 by 10 logical pixels,
        // centered with its padding of half a pixel left of the advance.
        let local = |vertex: usize| {
            let v = &frame.vertices[vertex * VERTEX_FLOATS..];
            (v[5], v[6])
        };
        assert_eq!(local(0), (40.0, 20.0));
        assert_eq!(local(5), (60.0, 30.0));
    }

    /// The clip position x, y, w of a vertex.
    fn clip(frame: &Frame, vertex: usize) -> [f32; 3] {
        let v = &frame.vertices[vertex * VERTEX_FLOATS..];
        [v[0], v[1], v[2]]
    }

    #[test]
    fn positions_are_in_clip_space() {
        // The 100 by 50 fill in a 200 by 100 drawing area.
        let (frame, _) = frame_of(vec![fill(v1::BlendMode::Normal)]);
        assert_eq!(clip(&frame, 0), [-1.0, 1.0, 1.0]);
        assert_eq!(clip(&frame, 5), [0.0, 0.0, 1.0]);
    }

    #[test]
    fn nested_images_are_numbered_in_the_order_their_passes_are_drawn() {
        let lens = |strength| v1::SubtreeEffect {
            kind: Some(v1::subtree_effect::Kind::Lens(v1::LensEffect {
                strength,
                ..Default::default()
            })),
        };
        // The root has a lens, and so does its child: the child's image is
        // drawn first, into the root's.
        let child = v1::LayerProperties {
            subtree_effect: Some(lens(0.2)),
            ..fill(v1::BlendMode::Normal)
        };
        let root = v1::LayerProperties {
            frame: Some(v1::Rect {
                x: 0.0,
                y: 0.0,
                width: 200.0,
                height: 100.0,
            }),
            subtree_effect: Some(lens(0.1)),
            ..Default::default()
        };
        let (frame, _) = frame_with(vec![child], root, false);
        let images: Vec<_> = frame.passes.iter().map(|pass| pass.image).collect();
        assert_eq!(images, [Some((0, 200, 100)), Some((1, 400, 200)), None]);
        // Each pass draws only images that earlier passes drew.
        for (index, pass) in frame.passes.iter().enumerate() {
            for batch in &pass.batches {
                if let Batch::Image { image, .. } = batch {
                    assert!(*image < index, "pass {index} draws image {image}");
                }
            }
        }
    }

    #[test]
    fn a_subtree_effect_draws_an_offscreen_pass_first() {
        let lens = v1::LayerProperties {
            subtree_effect: Some(v1::SubtreeEffect {
                kind: Some(v1::subtree_effect::Kind::Lens(v1::LensEffect {
                    strength: 0.25,
                    radius_x: Some(0.4),
                    ..Default::default()
                })),
            }),
            opacity: Some(0.5),
            blend_mode: Some(v1::BlendMode::Add as i32),
            ..fill(v1::BlendMode::Normal)
        };
        let (frame, _) = frame_of(vec![lens, fill(v1::BlendMode::Normal)]);
        let [image, screen] = &frame.passes[..] else {
            panic!("{:?}", frame.passes);
        };
        // 100 by 50 logical pixels at scale 2.
        assert_eq!(image.image, Some((0, 200, 100)));
        assert_eq!(
            image.batches,
            [Batch::Fills {
                first: 0,
                count: VERTICES_PER_QUAD,
                blend: BlendMode::Normal,
            }]
        );
        // The layer fills its whole image, at full opacity.
        assert_eq!(clip(&frame, 0), [-1.0, 1.0, 1.0]);
        assert_eq!(clip(&frame, 5), [1.0, -1.0, 1.0]);
        assert_eq!(frame.vertices[19], 1.0);
        // The screen draws the image with the layer's opacity and blend
        // mode, then the next layer.
        assert_eq!(screen.image, None);
        assert_eq!(
            screen.batches[0],
            Batch::Image {
                first: VERTICES_PER_QUAD,
                image: 0,
                blend: BlendMode::Add,
            }
        );
        let vertex = &frame.vertices[VERTICES_PER_QUAD * VERTEX_FLOATS..];
        // The lens's parameters, kind 5, and premultiplied opacity.
        assert_eq!(&vertex[9..13], &[0.25, 0.4, 0.5, 0.0]);
        assert_eq!(vertex[15], 5.0);
        assert_eq!(&vertex[16..20], &[0.5; 4]);
        // Texture coordinates span the frame.
        assert_eq!(&vertex[3..5], &[0.0, 0.0]);
        assert!(matches!(screen.batches[1], Batch::Fills { .. }));
    }

    #[test]
    fn highlights_are_brighter_than_sdr_white_only_with_hdr() {
        let lit_root = v1::LayerProperties {
            child_light: Some(v1::Light {
                direction_z: 1.0,
                specular: Some(1.0),
                highlight_brightness: Some(4.0),
                ..Default::default()
            }),
            ..Default::default()
        };
        let card = v1::LayerProperties {
            background_color: white(),
            ..Default::default()
        };
        let brightness = |hdr| {
            let (frame, _) = frame_with(vec![card.clone()], lit_root.clone(), hdr);
            // Strength, shininess, and brightness are the last three floats.
            let vertex = &frame.vertices[..VERTEX_FLOATS];
            assert_eq!(vertex[29], 1.0, "a highlight is drawn");
            vertex[31]
        };
        assert_eq!(brightness(true), 4.0);
        assert_eq!(brightness(false), 1.0);
    }

    #[test]
    fn css_font_quotes_family_names() {
        let font = Font {
            family: "Inter".to_owned(),
            size: 10.0,
            weight: 700,
            italic: true,
        };
        assert_eq!(
            css_font(&font, 2.0),
            "italic 700 20px \"Inter\", sans-serif"
        );
    }

    fn picture(url: &str) -> v1::LayerProperties {
        v1::LayerProperties {
            background_image: Some(v1::Image {
                url: url.to_owned(),
            }),
            ..Default::default()
        }
    }

    #[test]
    fn a_picture_covers_its_frame_and_is_cropped_on_the_overflowing_sides() {
        let quad = |width, height| Quad {
            transform: viewwire_viewer::Mat4::IDENTITY,
            width,
            height,
            corner_radius: 0.0,
        };
        // 4:1 on 2:1: half the width shows, in the middle.
        let wide = cover_uv(&quad(100.0, 50.0), [0.0, 0.0, 100.0, 50.0], (400, 100));
        assert_eq!(wide, [0.25, 0.0, 0.75, 1.0]);
        // 1:4 on 2:1: an eighth of the height shows.
        let tall = cover_uv(&quad(100.0, 50.0), [0.0, 0.0, 100.0, 50.0], (100, 400));
        assert_eq!(tall, [0.0, 0.4375, 1.0, 0.5625]);
    }

    #[test]
    fn a_picture_is_drawn_once_it_has_loaded() {
        let (frame, texts) = frame_of(vec![picture("/loaded.jpg"), picture("/later.jpg")]);
        assert_eq!(texts.pictures_asked, ["/loaded.jpg", "/later.jpg"]);
        // Only the loaded one is drawn.
        let pictures: Vec<_> = frame
            .screen_batches()
            .iter()
            .filter_map(|batch| match batch {
                Batch::Picture { first, url, .. } => Some((*first, url.to_string())),
                _ => None,
            })
            .collect();
        assert_eq!(pictures.len(), 1);
        let (first, url) = &pictures[0];
        assert_eq!(url, "/loaded.jpg");
        let vertex = &frame.vertices[first * VERTEX_FLOATS..];
        assert_eq!(vertex[15], 6.0, "kind");
        // Opaque white, untinted.
        assert_eq!(&vertex[16..20], &[1.0; 4]);
        // 4:1 on the 2:1 frame: the middle half of its width.
        assert_eq!(&vertex[3..5], &[0.25, 0.0]);
    }
}
