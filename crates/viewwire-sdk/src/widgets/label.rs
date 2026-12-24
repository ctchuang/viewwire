use super::{Constraints, LayoutCx, OneWidget, Size, Widget, WidgetMut, WidgetView};
use crate::{Color, Font, HorizontalAlignment, LayerId, Props, SceneProxy, Text, Transition, hex};

/// The width of an average character, as a share of the font size. The app
/// cannot measure text, since only the display has the fonts, so a label's
/// width is estimated with it (see `docs/widgets.md`).
const AVERAGE_ADVANCE: f32 = 0.55;
/// The height of a line, as a share of the font size.
const LINE_HEIGHT: f32 = 1.25;

/// One line of text.
///
/// The display lays the text out in the label's frame with its own fonts. Its
/// height fits one line; its width, when it fits its content, is only an
/// estimate, so a label whose width matters should fill its space or have a
/// fixed width, and be aligned within it.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    text: String,
    font: Font,
    alignment: HorizontalAlignment,
    color: Color,
}

impl Label {
    /// Black text in the default font, aligned to the left.
    pub fn new(text: &str) -> Label {
        Label {
            text: text.to_owned(),
            font: Font::default(),
            alignment: HorizontalAlignment::Left,
            color: hex(0x000000),
        }
    }

    pub fn font(mut self, font: Font) -> Label {
        self.font = font;
        self
    }

    pub fn align(mut self, alignment: HorizontalAlignment) -> Label {
        self.alignment = alignment;
        self
    }

    pub fn color(mut self, color: Color) -> Label {
        self.color = color;
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    fn content(&self) -> Text {
        Text::new(&self.text)
            .font(self.font.clone())
            .align(self.alignment)
    }
}

/// The estimated size of one line of `text` in `font`.
pub(crate) fn estimate(text: &str, font: &Font) -> Size {
    let characters = text.chars().count() as f32;
    Size::new(
        (characters * font.size * AVERAGE_ADVANCE).ceil(),
        (font.size * LINE_HEIGHT).ceil(),
    )
}

impl<M: 'static> Widget<M> for Label {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        ui.set(
            layer,
            Props::new().text(self.content()).text_color(self.color),
        );
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, M>, _constraints: Constraints) -> Size {
        estimate(&self.text, &self.font)
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, M>, _size: Size) {}
}

impl OneWidget for Label {}

impl<M: 'static> WidgetView<M> for Label {
    type Widget = Label;

    fn make_widget(&self) -> Label {
        self.clone()
    }

    fn reconcile_widget(&self, previous: &Label, widget: &mut WidgetMut<'_, Label, M>) {
        widget.set_text(&self.text);
        widget.set_font(self.font.clone());
        widget.set_alignment(self.alignment);
        if self.color != previous.color {
            widget.set_color(self.color);
        }
    }

    /// The text's color changes with the transition.
    fn reconcile_widget_animated(
        &self,
        previous: &Label,
        widget: &mut WidgetMut<'_, Label, M>,
        transition: Transition,
    ) {
        widget.set_text(&self.text);
        widget.set_font(self.font.clone());
        widget.set_alignment(self.alignment);
        if self.color != previous.color {
            widget.animate_color(self.color, transition);
        }
    }
}

impl<M: 'static> WidgetMut<'_, Label, M> {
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

    pub fn set_alignment(&mut self, alignment: HorizontalAlignment) {
        if self.widget().alignment != alignment {
            self.widget().alignment = alignment;
            let content = self.widget().content();
            let layer = self.layer();
            self.ui().set(layer, Props::new().text(content));
        }
    }

    pub fn set_color(&mut self, color: Color) {
        self.widget().color = color;
        let layer = self.layer();
        self.ui().set(layer, Props::new().text_color(color));
    }

    pub fn animate_color(&mut self, color: Color, transition: Transition) {
        self.widget().color = color;
        let layer = self.layer();
        self.ui()
            .animate(layer, Props::new().text_color(color), transition);
    }

    /// Sends the text and lays the label out again, since its size may have
    /// changed.
    fn show_text(&mut self) {
        let content = self.widget().content();
        let layer = self.layer();
        self.ui().set(layer, Props::new().text(content));
        self.request_layout();
    }
}
