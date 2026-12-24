use super::{Constraints, LayoutCx, Size, Widget, WidgetMut};
use crate::{LayerId, Props, SceneProxy};

/// An image that the display downloads over HTTP from the server the session
/// came from, and stretches over the widget.
///
/// The app does not know how large the image is, so an image fills the
/// space it is given unless its sizing says otherwise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    path: String,
}

impl Image {
    /// The image at `path` on the session's server, such as
    /// `/images/photo.jpg`.
    pub fn new(path: impl Into<String>) -> Image {
        Image { path: path.into() }
    }

    pub fn path(&self) -> &str {
        &self.path
    }
}

impl<M: 'static> Widget<M> for Image {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        ui.set(layer, Props::new().background_image(self.path.clone()));
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size {
        let bounded = |max: f32| if max.is_finite() { max } else { 0.0 };
        Size::new(
            bounded(constraints.max.width),
            bounded(constraints.max.height),
        )
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, M>, _size: Size) {}
}

impl<M: 'static> WidgetMut<'_, Image, M> {
    /// Shows the image at another path.
    pub fn set_path(&mut self, path: impl Into<String>) {
        let path = path.into();
        if self.widget().path != path {
            self.widget().path = path.clone();
            let layer = self.layer();
            self.ui().set(layer, Props::new().background_image(path));
        }
    }
}

#[cfg(test)]
mod tests {
    use viewwire_display::{DrawCommand, Scene};

    use super::*;
    use crate::rect;
    use crate::widgets::{Align, Sizing, Stack, Widgets};

    fn urls(scene: &Scene) -> Vec<String> {
        let mut commands = Vec::new();
        scene.draw(0.0, &mut commands);
        commands
            .into_iter()
            .filter_map(|command| match command {
                DrawCommand::Image { url, .. } => Some(url.to_string()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn an_image_fills_its_space_unless_sized() {
        let mut ui = SceneProxy::new();
        let mut widgets: Widgets<()> = Widgets::new();
        let root = widgets.add(&mut ui, Stack::new().align(Align::Start, Align::Start));
        let photo = widgets.add(&mut ui, Image::new("/images/photo.jpg"));
        let icon = widgets.add(&mut ui, Image::new("/images/icon.png"));
        widgets.set_sizing(icon, Sizing::fixed(32.0, 32.0));
        widgets.set_children(&mut ui, root, &[photo.id(), icon.id()]);
        widgets.set_root(&mut ui, root);
        widgets.layout(&mut ui);
        let mut scene = Scene::new();
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");
        assert_eq!(widgets.frame(photo), rect(0.0, 0.0, 800.0, 600.0));
        assert_eq!(widgets.frame(icon), rect(0.0, 0.0, 32.0, 32.0));
        assert_eq!(urls(&scene), ["/images/photo.jpg", "/images/icon.png"]);

        let mut icon = widgets.get(&mut ui, icon);
        icon.set_path("/images/other.png");
        assert_eq!(icon.widget().path(), "/images/other.png");
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");
        assert_eq!(urls(&scene), ["/images/photo.jpg", "/images/other.png"]);
    }
}
