use super::label::estimate;
use super::{
    Constraints, EventCx, Insets, LayoutCx, OneWidget, Press, PressChange, Response, Size, Style,
    Widget, WidgetMut, WidgetPointer, WidgetView,
};
use crate::{
    Color, Font, HorizontalAlignment, LayerId, Look, Props, SceneProxy, Text, Transition, easing,
};

/// Colors of a button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonStyle {
    pub background: Color,
    /// Background while the button is held down.
    pub pressed_background: Color,
    pub text: Color,
}

/// Darkens quickly on press so the response feels immediate.
const PRESS: Transition = Transition::new(50, easing::EASE_OUT);
/// Fades back more slowly on release.
const RELEASE: Transition = Transition::new(250, easing::EASE_OUT);
/// Changing style, for example to show a selected state.
const RESTYLE: Transition = Transition::new(150, easing::EASE_IN_OUT);
/// Space between the text and the edges, unless set otherwise.
const PADDING: Insets = Insets::symmetric(16.0, 8.0);

/// Shows centered text, and sends a message when tapped.
///
/// The whole button is one layer, so a screen of buttons stays light. Its
/// shape comes from its style, such as a corner radius. Its pressed
/// background is a look, which the display shows as soon as the button is
/// pressed, without waiting for the app.
pub struct Button<M> {
    text: String,
    font: Font,
    style: ButtonStyle,
    padding: Insets,
    on_tap: Option<M>,
    press: Press,
}

impl<M> Button<M> {
    pub fn new(text: &str, style: ButtonStyle) -> Button<M> {
        Button {
            text: text.to_owned(),
            font: Font::default(),
            style,
            padding: PADDING,
            on_tap: None,
            press: Press::new(),
        }
    }

    pub fn font(mut self, font: Font) -> Button<M> {
        self.font = font;
        self
    }

    pub fn padding(mut self, padding: Insets) -> Button<M> {
        self.padding = padding;
        self
    }

    /// The message the button sends when tapped.
    pub fn on_tap(mut self, message: M) -> Button<M> {
        self.on_tap = Some(message);
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_pressed(&self) -> bool {
        self.press.is_pressed()
    }

    fn content(&self) -> Text {
        Text::new(&self.text)
            .font(self.font.clone())
            .align(HorizontalAlignment::Center)
    }

    fn background(&self) -> Style {
        Style::new().background_color(self.style.background)
    }

    /// Gives the layer the pressed background as a look.
    fn set_looks(&self, ui: &mut SceneProxy, layer: LayerId) {
        let pressed = Props::new().background_color(self.style.pressed_background);
        ui.set_looks(layer, None, Some(Look::new(pressed, PRESS, RELEASE)));
    }
}

impl<M: Clone + Send + 'static> Widget<M> for Button<M> {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        let props = Props::from(self.background())
            .text(self.content())
            .text_color(self.style.text);
        ui.set(layer, props);
        self.set_looks(ui, layer);
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, M>, _constraints: Constraints) -> Size {
        let text = estimate(&self.text, &self.font);
        Size::new(
            text.width + self.padding.horizontal(),
            text.height + self.padding.vertical(),
        )
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, M>, _size: Size) {}

    fn pointer(&mut self, cx: &mut EventCx<'_, M>, event: &WidgetPointer) -> Response {
        match self.press.pointer(event) {
            Some(PressChange::Pressed) => Response::Capture,
            Some(PressChange::Released { tapped }) => {
                if tapped && let Some(message) = &self.on_tap {
                    cx.send(message.clone());
                }
                Response::Handled
            }
            None if self.is_pressed() => Response::Handled,
            None => Response::Ignored,
        }
    }
}

impl<M: Clone + Send + 'static> WidgetMut<'_, Button<M>, M> {
    /// Changes the colors with a short animation.
    pub fn set_style(&mut self, style: ButtonStyle) {
        self.animate_style(style, RESTYLE);
    }

    /// Changes the colors with `transition`.
    pub fn animate_style(&mut self, style: ButtonStyle, transition: Transition) {
        if self.widget().style == style {
            return;
        }
        self.widget().style = style;
        let props = Props::from(self.widget().background()).text_color(style.text);
        let layer = self.layer();
        self.ui().animate(layer, props, transition);
        let (button, ui) = self.widget_and_ui();
        button.set_looks(ui, layer);
    }

    pub fn set_text(&mut self, text: &str) {
        if self.widget().text != text {
            self.widget().text = text.to_owned();
            self.show_text();
        }
    }

    pub fn set_font(&mut self, font: Font) {
        if self.widget().font != font {
            self.widget().font = font;
            self.show_text();
        }
    }

    pub fn set_padding(&mut self, padding: Insets) {
        if self.widget().padding != padding {
            self.widget().padding = padding;
            self.request_layout();
        }
    }

    /// The message the button sends when tapped, if any.
    pub fn set_on_tap(&mut self, message: Option<M>) {
        self.widget().on_tap = message;
    }

    /// Sends the text and lays the button out again, since its size may
    /// have changed.
    fn show_text(&mut self) {
        let content = self.widget().content();
        let layer = self.layer();
        self.ui().set(layer, Props::new().text(content));
        self.request_layout();
    }
}

impl<M: Send + 'static> OneWidget for Button<M> {}

impl<M: Clone + Send + 'static> WidgetView<M> for Button<M> {
    type Widget = Button<M>;

    fn make_widget(&self) -> Button<M> {
        Button {
            text: self.text.clone(),
            font: self.font.clone(),
            style: self.style,
            padding: self.padding,
            on_tap: self.on_tap.clone(),
            press: Press::new(),
        }
    }

    fn reconcile_widget(&self, _previous: &Button<M>, widget: &mut WidgetMut<'_, Button<M>, M>) {
        widget.set_text(&self.text);
        widget.set_font(self.font.clone());
        widget.set_padding(self.padding);
        widget.set_style(self.style);
        widget.set_on_tap(self.on_tap.clone());
    }

    /// The colors change with the view's transition, instead of the
    /// button's own short one.
    fn reconcile_widget_animated(
        &self,
        _previous: &Button<M>,
        widget: &mut WidgetMut<'_, Button<M>, M>,
        transition: Transition,
    ) {
        widget.set_text(&self.text);
        widget.set_font(self.font.clone());
        widget.set_padding(self.padding);
        widget.animate_style(self.style, transition);
        widget.set_on_tap(self.on_tap.clone());
    }
}

#[cfg(test)]
mod tests;
