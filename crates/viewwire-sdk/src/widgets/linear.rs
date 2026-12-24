//! Rows and columns: children lined up along one axis.

use super::{
    Align, Constraints, Insets, LayoutCx, Length, OneWidget, Size, Widget, WidgetId, WidgetMut,
    WidgetView,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Horizontal,
    Vertical,
}

/// The layout shared by rows and columns, in terms of the main axis, along
/// which children line up, and the cross axis.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Linear {
    axis: Axis,
    gap: f32,
    padding: Insets,
    horizontal: Align,
    vertical: Align,
}

impl Linear {
    fn new(axis: Axis) -> Linear {
        let (horizontal, vertical) = match axis {
            Axis::Horizontal => (Align::Start, Align::Center),
            Axis::Vertical => (Align::Center, Align::Start),
        };
        Linear {
            axis,
            gap: 0.0,
            padding: Insets::ZERO,
            horizontal,
            vertical,
        }
    }

    /// `(main, cross)` of a size.
    fn split(&self, size: Size) -> (f32, f32) {
        match self.axis {
            Axis::Horizontal => (size.width, size.height),
            Axis::Vertical => (size.height, size.width),
        }
    }

    fn join(&self, main: f32, cross: f32) -> Size {
        match self.axis {
            Axis::Horizontal => Size::new(main, cross),
            Axis::Vertical => Size::new(cross, main),
        }
    }

    /// `(main, cross)` alignment.
    fn alignment(&self) -> (Align, Align) {
        match self.axis {
            Axis::Horizontal => (self.horizontal, self.vertical),
            Axis::Vertical => (self.vertical, self.horizontal),
        }
    }

    /// Whether a child takes a share of the space left over.
    fn flexible<M: 'static>(&self, cx: &LayoutCx<'_, M>, child: WidgetId) -> bool {
        let sizing = cx.sizing(child);
        let main = match self.axis {
            Axis::Horizontal => sizing.width,
            Axis::Vertical => sizing.height,
        };
        main == Length::Fill || cx.is_flexible(child)
    }

    fn measure<M: 'static>(&self, cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size {
        let (max_main, max_cross) = self.split(constraints.deflate(self.padding).max);
        let children = cx.children();
        let mut used = self.gap * children.len().saturating_sub(1) as f32;
        let mut cross: f32 = 0.0;
        let (flexible, fixed): (Vec<WidgetId>, Vec<WidgetId>) = children
            .iter()
            .partition(|&&child| self.flexible(cx, child));
        for child in fixed {
            let left = (max_main - used).max(0.0);
            let limits = Constraints::loose(self.join(left, max_cross));
            let (main, child_cross) = self.split(cx.measure(child, limits));
            used += main;
            cross = cross.max(child_cross);
        }
        if !flexible.is_empty() {
            // Unbounded, the flexible children fit their content.
            let left = (max_main - used).max(0.0);
            let share = if left.is_finite() {
                left / flexible.len() as f32
            } else {
                0.0
            };
            for child in flexible {
                let limits = Constraints {
                    min: self.join(share, 0.0),
                    max: self.join(if left.is_finite() { share } else { left }, max_cross),
                };
                let (main, child_cross) = self.split(cx.measure(child, limits));
                used += main;
                cross = cross.max(child_cross);
            }
        }
        let (padding_main, padding_cross) = self.split(Size::new(
            self.padding.horizontal(),
            self.padding.vertical(),
        ));
        self.join(used + padding_main, cross + padding_cross)
    }

    fn place<M: 'static>(&self, cx: &mut LayoutCx<'_, M>, size: Size) {
        let children = cx.children();
        let (padding_main, padding_cross) = self.split(Size::new(
            self.padding.horizontal(),
            self.padding.vertical(),
        ));
        let (start_main, start_cross) = self.split(Size::new(self.padding.left, self.padding.top));
        let (main, cross) = self.split(size);
        let (inner_main, inner_cross) = (main - padding_main, cross - padding_cross);
        let gaps = self.gap * children.len().saturating_sub(1) as f32;
        let content: f32 = children
            .iter()
            .map(|&child| self.split(cx.size(child)).0)
            .sum::<f32>()
            + gaps;
        let (main_align, cross_align) = self.alignment();
        let mut position = start_main + main_align.offset(inner_main - content);
        for child in children {
            let (child_main, child_cross) = self.split(cx.size(child));
            let across = start_cross + cross_align.offset(inner_cross - child_cross);
            let at = self.join(position, across);
            cx.place(child, at.width, at.height);
            position += child_main + self.gap;
        }
    }
}

macro_rules! linear_widget {
    ($(#[$doc:meta])* $name:ident, $axis:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct $name(Linear);

        impl Default for $name {
            fn default() -> Self {
                $name(Linear::new($axis))
            }
        }

        impl $name {
            pub fn new() -> $name {
                $name::default()
            }

            /// Space between neighboring children.
            pub fn gap(mut self, gap: f32) -> $name {
                self.0.gap = gap;
                self
            }

            pub fn padding(mut self, padding: Insets) -> $name {
                self.0.padding = padding;
                self
            }

            /// Where the children go when there is space left over, and
            /// where each goes across.
            pub fn align(mut self, horizontal: Align, vertical: Align) -> $name {
                self.0.horizontal = horizontal;
                self.0.vertical = vertical;
                self
            }
        }

        impl<M: 'static> Widget<M> for $name {
            fn measure(&mut self, cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size {
                self.0.measure(cx, constraints)
            }

            fn place(&mut self, cx: &mut LayoutCx<'_, M>, size: Size) {
                self.0.place(cx, size);
            }
        }

        impl OneWidget for $name {}

        impl<M: 'static> WidgetView<M> for $name {
            type Widget = $name;

            fn make_widget(&self) -> $name {
                *self
            }

            fn reconcile_widget(&self, _previous: &$name, widget: &mut WidgetMut<'_, $name, M>) {
                widget.set_gap(self.0.gap);
                widget.set_padding(self.0.padding);
                widget.set_align(self.0.horizontal, self.0.vertical);
            }
        }

        impl<M: 'static> WidgetMut<'_, $name, M> {
            pub fn set_gap(&mut self, gap: f32) {
                if self.widget().0.gap != gap {
                    self.widget().0.gap = gap;
                    self.request_layout();
                }
            }

            pub fn set_padding(&mut self, padding: Insets) {
                if self.widget().0.padding != padding {
                    self.widget().0.padding = padding;
                    self.request_layout();
                }
            }

            pub fn set_align(&mut self, horizontal: Align, vertical: Align) {
                let linear = &mut self.widget().0;
                if (linear.horizontal, linear.vertical) != (horizontal, vertical) {
                    linear.horizontal = horizontal;
                    linear.vertical = vertical;
                    self.request_layout();
                }
            }
        }
    };
}

linear_widget!(
    /// Lines its children up from left to right, with a gap between them,
    /// centered vertically unless aligned otherwise.
    ///
    /// A child that fills its width, or a [`Spacer`], takes an equal share
    /// of the width left over. The row fits its children, or fills its
    /// width if one of them does.
    Row,
    Axis::Horizontal
);

linear_widget!(
    /// Lines its children up from top to bottom, with a gap between them,
    /// centered horizontally unless aligned otherwise.
    ///
    /// A child that fills its height, or a [`Spacer`], takes an equal share
    /// of the height left over. The column fits its children, or fills its
    /// height if one of them does.
    Column,
    Axis::Vertical
);

/// Empty space that takes a share of what is left over in a [`Row`] or a
/// [`Column`], pushing its neighbors apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spacer;

impl Spacer {
    pub fn new() -> Spacer {
        Spacer
    }
}

impl<M: 'static> Widget<M> for Spacer {
    fn flexible(&self) -> bool {
        true
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, M>, _constraints: Constraints) -> Size {
        Size::ZERO
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, M>, _size: Size) {}
}

#[cfg(test)]
mod tests;

impl OneWidget for Spacer {}

impl<M: 'static> WidgetView<M> for Spacer {
    type Widget = Spacer;

    fn make_widget(&self) -> Spacer {
        Spacer
    }

    fn reconcile_widget(&self, _previous: &Spacer, _widget: &mut WidgetMut<'_, Spacer, M>) {}
}
