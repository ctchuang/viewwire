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
// x: the standard deviation of a shadow's blur, or for a gradient, its row
// in the gradient texture. y: the radius of the corners of the frame and of
// the shadow's rectangle. z: the kind of quad, 0: fill, 1: text, 2: shadow,
// 3: linear gradient, 4: radial gradient, 5: offscreen image through a
// lens, 6: downloaded picture.
in vec3 a_shape;
in vec4 a_color;
// The highlight: the vector toward the eye (not normalized), the unit normal,
// the unit vector toward the light, the strength (0 for none), the
// shininess, and the brightness, which the highlight is multiplied by and
// colors are clamped to.
in vec3 a_toward_eye;
in vec3 a_normal;
in vec3 a_light;
in vec3 a_specular;
// The position in each clipping layer's coordinates, homogeneous x, y, and
// w, and the clip's width, height, and corner radius, all -1 for no clip.
in vec3 a_clip0;
in vec3 a_clip0_box;
in vec3 a_clip1;
in vec3 a_clip1_box;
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
out vec3 v_clip0;
flat out vec3 v_clip0_box;
out vec3 v_clip1;
flat out vec3 v_clip1_box;

void main() {
    gl_Position = vec4(a_position.xy, 0.0, a_position.z);
    v_uv = a_uv;
    v_local = a_local;
    v_box = a_box;
    v_rect = a_rect;
    v_sigma = a_shape.x;
    v_corner_radius = a_shape.y;
    v_kind = int(a_shape.z + 0.5);
    v_color = a_color;
    v_toward_eye = a_toward_eye;
    v_normal = a_normal;
    v_light = a_light;
    v_specular = a_specular;
    v_clip0 = a_clip0;
    v_clip0_box = a_clip0_box;
    v_clip1 = a_clip1;
    v_clip1_box = a_clip1_box;
}
