use super::{Align, Constraints, Insets, LayoutCx, OneWidget, Size, Widget, WidgetMut, WidgetView};

/// Shows its children on top of each other, the last on top, each aligned
/// within the stack's padding. It fits the largest child and the padding.
///
/// With a background in its style, a stack is also a panel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stack {
    padding: Insets,
    horizontal: Align,
    vertical: Align,
}

impl Stack {
    /// A stack with no padding that centers its children.
    pub fn new() -> Stack {
        Stack::default()
    }

    pub fn padding(mut self, padding: Insets) -> Stack {
        self.padding = padding;
        self
    }

    pub fn align(mut self, horizontal: Align, vertical: Align) -> Stack {
        self.horizontal = horizontal;
        self.vertical = vertical;
        self
    }
}

impl<M: 'static> Widget<M> for Stack {
    fn measure(&mut self, cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size {
        let inner = constraints.loosen().deflate(self.padding);
        let mut content = Size::ZERO;
        for child in cx.children() {
            let size = cx.measure(child, inner);
            content.width = content.width.max(size.width);
            content.height = content.height.max(size.height);
        }
        Size::new(
            content.width + self.padding.horizontal(),
            content.height + self.padding.vertical(),
        )
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, M>, size: Size) {
        let width = size.width - self.padding.horizontal();
        let height = size.height - self.padding.vertical();
        for child in cx.children() {
            let child_size = cx.size(child);
            let x = self.padding.left + self.horizontal.offset(width - child_size.width);
            let y = self.padding.top + self.vertical.offset(height - child_size.height);
            cx.place(child, x, y);
        }
    }
}

impl OneWidget for Stack {}

impl<M: 'static> WidgetView<M> for Stack {
    type Widget = Stack;

    fn make_widget(&self) -> Stack {
        *self
    }

    fn reconcile_widget(&self, _previous: &Stack, widget: &mut WidgetMut<'_, Stack, M>) {
        widget.set_padding(self.padding);
        widget.set_align(self.horizontal, self.vertical);
    }
}

impl<M: 'static> WidgetMut<'_, Stack, M> {
    pub fn set_padding(&mut self, padding: Insets) {
        if self.widget().padding != padding {
            self.widget().padding = padding;
            self.request_layout();
        }
    }

    pub fn set_align(&mut self, horizontal: Align, vertical: Align) {
        if (self.widget().horizontal, self.widget().vertical) != (horizontal, vertical) {
            self.widget().horizontal = horizontal;
            self.widget().vertical = vertical;
            self.request_layout();
        }
    }
}
