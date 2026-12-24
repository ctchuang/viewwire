use crate::{BlendMode, Color, Gradient, Light, Props, Shadow, SubtreeEffect, Transform};

/// The look of a widget: the properties of its root layer that neither its
/// layout nor the widget itself owns. Layout owns the frame, the widget tree
/// owns the children, and a label owns its text.
///
/// Only the properties that are set change; the others keep their values.
/// Transform and opacity do not affect layout, so a widget can be moved,
/// turned, or faded without its neighbors moving.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style(Props);

impl Style {
    pub fn new() -> Style {
        Style::default()
    }

    pub fn opacity(self, opacity: f32) -> Style {
        Style(self.0.opacity(opacity))
    }

    pub fn background_color(self, color: Color) -> Style {
        Style(self.0.background_color(color))
    }

    /// Drawn over the background color; [`Gradient::none`] removes it.
    pub fn background_gradient(self, gradient: Gradient) -> Style {
        Style(self.0.background_gradient(gradient))
    }

    /// The path, on the server the session came from, of an image drawn over
    /// the background color; an empty path removes it. Cannot be animated.
    pub fn background_image(self, path: impl Into<String>) -> Style {
        Style(self.0.background_image(path))
    }

    pub fn corner_radius(self, radius: f32) -> Style {
        Style(self.0.corner_radius(radius))
    }

    pub fn shadow(self, shadow: Shadow) -> Style {
        Style(self.0.shadow(shadow))
    }

    pub fn transform(self, transform: Transform) -> Style {
        Style(self.0.transform(transform))
    }

    /// Cannot be animated.
    pub fn blend_mode(self, mode: BlendMode) -> Style {
        Style(self.0.blend_mode(mode))
    }

    /// Cannot be animated.
    pub fn backface_visible(self, visible: bool) -> Style {
        Style(self.0.backface_visible(visible))
    }

    /// Lets presses pass through the widget's own layer to what lies
    /// beneath it, while its children are still hit: for a container that
    /// covers what it should not block. Cannot be animated.
    pub fn pointer_transparent(self, transparent: bool) -> Style {
        Style(self.0.pointer_transparent(transparent))
    }

    /// Clips the widget's children to its frame, following its rounded
    /// corners. They are flattened into its plane. Cannot be animated.
    pub fn clips_children(self, clips: bool) -> Style {
        Style(self.0.clips_children(clips))
    }

    /// Perspective for the children.
    pub fn child_perspective(self, distance: f32) -> Style {
        Style(self.0.child_perspective(distance))
    }

    /// Light for the children; [`Light::NONE`] removes it.
    pub fn child_light(self, light: Light) -> Style {
        Style(self.0.child_light(light))
    }

    /// Draws the widget and everything in it as one image through an effect.
    pub fn subtree_effect(self, effect: SubtreeEffect) -> Style {
        Style(self.0.subtree_effect(effect))
    }
}

impl Style {
    /// A style that names every property of `props`, the frame and the
    /// text included: for comparing the properties of a layer that is not
    /// a widget's root layer.
    pub(crate) fn of(props: Props) -> Style {
        Style(props)
    }

    /// What changes from `previous` to this style, as two styles: the
    /// properties to animate, and those to set at once. A property is set
    /// at once if it cannot be animated, or animates only between values of
    /// the same kind, such as gradients and lights. A property that this
    /// style does not name keeps its value.
    pub(crate) fn changes_from(&self, previous: &Style) -> (Style, Style) {
        let (new, old) = (&self.0, &previous.0);
        let mut animated = Props::new();
        let mut set = Props::new();
        macro_rules! split {
            ($props:ident: $($field:ident),+) => {
                $(if new.$field.is_some() && new.$field != old.$field {
                    $props.$field = new.$field.clone();
                })+
            };
        }
        split!(animated: frame, opacity, background_color, text_color, transform,
            child_perspective, shadow, corner_radius);
        split!(set: text, backface_visible, child_light, background_gradient, blend_mode,
            subtree_effect, background_image, pointer_transparent, clips_children);
        (Style(animated), Style(set))
    }
}

impl Style {
    /// The properties of this style that `other` names too.
    pub(crate) fn named_in(&self, other: &Style) -> Style {
        let (this, other) = (&self.0, &other.0);
        let mut named = Props::new();
        macro_rules! keep {
            ($($field:ident),+) => {
                $(if other.$field.is_some() {
                    named.$field = this.$field.clone();
                })+
            };
        }
        keep!(
            frame,
            opacity,
            background_color,
            text_color,
            transform,
            child_perspective,
            shadow,
            corner_radius,
            text,
            backface_visible,
            child_light,
            background_gradient,
            blend_mode,
            subtree_effect,
            background_image,
            pointer_transparent,
            clips_children
        );
        Style(named)
    }
}

impl Style {
    /// The effect this style has on an item layer, which draws nothing
    /// itself: its opacity and its transform, and the values that undo
    /// them. `None` if the style names neither.
    pub(crate) fn item_effect(&self) -> Option<(Props, Props)> {
        let (mut effect, mut rest) = (Props::new(), Props::new());
        if let Some(opacity) = self.0.opacity {
            effect = effect.opacity(opacity);
            rest = rest.opacity(1.0);
        }
        if let Some(transform) = self.0.transform {
            effect = effect.transform(transform);
            rest = rest.transform(Transform::new());
        }
        (effect != Props::new()).then_some((effect, rest))
    }
}

impl From<Style> for Props {
    fn from(style: Style) -> Props {
        style.0
    }
}

#[cfg(test)]
mod tests {
    use viewwire_display::Scene;

    use super::*;
    use crate::{SceneProxy, hex, rect};

    #[test]
    fn changes_split_into_what_animates_and_what_is_set() {
        let previous = Style::new()
            .opacity(0.5)
            .corner_radius(4.0)
            .backface_visible(true);
        let style = Style::new()
            .opacity(1.0)
            .corner_radius(4.0)
            .backface_visible(false)
            .transform(Transform::new().rotate_y(90.0));
        let (animated, set) = style.changes_from(&previous);
        assert_eq!(
            animated,
            Style::new()
                .opacity(1.0)
                .transform(Transform::new().rotate_y(90.0))
        );
        assert_eq!(set, Style::new().backface_visible(false));
        let (animated, set) = style.changes_from(&style);
        assert_eq!((animated, set), (Style::new(), Style::new()));
    }

    #[test]
    fn a_style_sets_only_what_it_names() {
        let style = Style::new().opacity(0.5).corner_radius(4.0);
        let props = Props::from(style);
        assert_eq!(props.opacity, Some(0.5));
        assert_eq!(props.corner_radius, Some(4.0));
        assert_eq!(props.frame, None);
        assert_eq!(props.background_color, None);
    }

    #[test]
    fn the_display_accepts_every_property_of_a_style() {
        let mut ui = SceneProxy::new();
        let layer = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 10.0, 10.0)));
        ui.set_root(layer);
        let style = Style::new()
            .opacity(0.5)
            .background_color(hex(0x336699))
            .background_gradient(Gradient::none())
            .background_image("/images/a.jpg")
            .corner_radius(2.0)
            .shadow(Shadow::new(hex(0x000000), 0.0, 2.0, 4.0))
            .transform(Transform::new().scale(2.0, 2.0))
            .blend_mode(BlendMode::Add)
            .backface_visible(false)
            .child_perspective(500.0)
            .child_light(Light::NONE)
            .subtree_effect(SubtreeEffect::None);
        ui.set(layer, style.into());
        let mut scene = Scene::new();
        scene
            .apply(&ui.take_transaction().expect("changes"), 0.0)
            .expect("valid");
    }
}
