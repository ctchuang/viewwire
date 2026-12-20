#version 300 es
// The WebGL 2 renderer's vertex shader. With layers.frag, a GLSL port of
// layers.wgsl: the two must draw the same pixels, so a change to one needs
// the same change to the other.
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
