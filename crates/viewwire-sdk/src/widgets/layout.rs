//! Sizes, constraints, and placement rules for laying out widgets.

/// A width and a height in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    pub const ZERO: Size = Size::new(0.0, 0.0);

    pub const fn new(width: f32, height: f32) -> Size {
        Size { width, height }
    }
}

/// The sizes a parent allows a child: from `min` to `max`, inclusive, along
/// each axis. A maximum may be infinite, as along a scroll view; a minimum
/// never is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Constraints {
    pub min: Size,
    pub max: Size,
}

impl Constraints {
    /// Allows exactly `size`.
    pub fn tight(size: Size) -> Constraints {
        Constraints {
            min: size,
            max: size,
        }
    }

    /// Allows any size up to `max`.
    pub fn loose(max: Size) -> Constraints {
        Constraints {
            min: Size::ZERO,
            max,
        }
    }

    /// The same maximum, with no minimum.
    pub fn loosen(self) -> Constraints {
        Constraints::loose(self.max)
    }

    /// The constraints left inside `insets`, never below 0.
    pub fn deflate(self, insets: Insets) -> Constraints {
        let (horizontal, vertical) = (insets.horizontal(), insets.vertical());
        let shrink = |value: f32, by: f32| (value - by).max(0.0);
        Constraints {
            min: Size::new(
                shrink(self.min.width, horizontal),
                shrink(self.min.height, vertical),
            ),
            max: Size::new(
                shrink(self.max.width, horizontal),
                shrink(self.max.height, vertical),
            ),
        }
    }

    /// The allowed size closest to `size`. A size that is not a finite
    /// number becomes the minimum.
    pub fn constrain(self, size: Size) -> Size {
        let fit = |value: f32, min: f32, max: f32| {
            if value.is_finite() {
                value.max(min).min(max)
            } else {
                min
            }
        };
        Size::new(
            fit(size.width, self.min.width, self.max.width),
            fit(size.height, self.min.height, self.max.height),
        )
    }
}

/// How large a widget asks to be along one axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Length {
    /// As large as its content.
    #[default]
    Fit,
    /// As large as its parent allows; like `Fit` where that is unbounded.
    Fill,
    /// This many logical pixels, if the parent allows it.
    Fixed(f32),
}

impl Length {
    /// Narrows the range from `min` to `max` to what this length asks for.
    fn apply(self, min: f32, max: f32) -> (f32, f32) {
        match self {
            Length::Fit => (min, max),
            Length::Fill if max.is_finite() => (max, max),
            Length::Fill => (min, max),
            Length::Fixed(pixels) => {
                let pixels = if pixels.is_finite() { pixels } else { 0.0 };
                let pixels = pixels.max(min).min(max);
                (pixels, pixels)
            }
        }
    }
}

/// How large a widget asks to be.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sizing {
    pub width: Length,
    pub height: Length,
}

impl Sizing {
    /// As large as the content, along both axes.
    pub const FIT: Sizing = Sizing::new(Length::Fit, Length::Fit);
    /// As large as the parent allows, along both axes.
    pub const FILL: Sizing = Sizing::new(Length::Fill, Length::Fill);

    pub const fn new(width: Length, height: Length) -> Sizing {
        Sizing { width, height }
    }

    /// Exactly `width` by `height`, if the parent allows it.
    pub const fn fixed(width: f32, height: f32) -> Sizing {
        Sizing::new(Length::Fixed(width), Length::Fixed(height))
    }

    /// The constraints a widget measures itself within, given its parent's.
    pub fn apply(self, constraints: Constraints) -> Constraints {
        let (min_width, max_width) = self
            .width
            .apply(constraints.min.width, constraints.max.width);
        let (min_height, max_height) = self
            .height
            .apply(constraints.min.height, constraints.max.height);
        Constraints {
            min: Size::new(min_width, min_height),
            max: Size::new(max_width, max_height),
        }
    }
}

/// Where a child goes along one axis, within the space it has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    Start,
    #[default]
    Center,
    End,
}

impl Align {
    /// The child's offset from the start, given the space left over.
    pub fn offset(self, free: f32) -> f32 {
        let free = free.max(0.0);
        match self {
            Align::Start => 0.0,
            Align::Center => free / 2.0,
            Align::End => free,
        }
    }
}

/// Space kept free inside each edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Insets {
    pub const ZERO: Insets = Insets::all(0.0);

    /// The same space inside every edge.
    pub const fn all(space: f32) -> Insets {
        Insets::symmetric(space, space)
    }

    /// `horizontal` inside the left and right edges, `vertical` inside the
    /// top and bottom.
    pub const fn symmetric(horizontal: f32, vertical: f32) -> Insets {
        Insets {
            left: horizontal,
            top: vertical,
            right: horizontal,
            bottom: vertical,
        }
    }

    /// Left and right together.
    pub fn horizontal(self) -> f32 {
        self.left + self.right
    }

    /// Top and bottom together.
    pub fn vertical(self) -> f32 {
        self.top + self.bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARENT: Constraints = Constraints {
        min: Size::new(10.0, 0.0),
        max: Size::new(200.0, f32::INFINITY),
    };

    #[test]
    fn fit_keeps_the_parents_constraints() {
        assert_eq!(Sizing::FIT.apply(PARENT), PARENT);
    }

    #[test]
    fn fill_takes_the_maximum_where_it_is_bounded() {
        let filled = Sizing::FILL.apply(PARENT);
        assert_eq!(filled.min, Size::new(200.0, 0.0));
        assert_eq!(filled.max, Size::new(200.0, f32::INFINITY));
    }

    #[test]
    fn fixed_sizes_stay_within_the_parents_constraints() {
        let fixed = Sizing::fixed(500.0, 30.0).apply(PARENT);
        assert_eq!(fixed, Constraints::tight(Size::new(200.0, 30.0)));
        let small = Sizing::fixed(f32::NAN, 5.0).apply(PARENT);
        assert_eq!(small.min, Size::new(10.0, 5.0));
    }

    #[test]
    fn constrain_clamps_and_replaces_infinite_sizes() {
        assert_eq!(
            PARENT.constrain(Size::new(300.0, f32::INFINITY)),
            Size::new(200.0, 0.0)
        );
        assert_eq!(PARENT.constrain(Size::new(1.0, 7.0)), Size::new(10.0, 7.0));
    }

    #[test]
    fn deflate_takes_insets_off_both_bounds() {
        let inner = PARENT.deflate(Insets::symmetric(20.0, 5.0));
        assert_eq!(inner.min, Size::new(0.0, 0.0));
        assert_eq!(inner.max, Size::new(160.0, f32::INFINITY));
    }

    #[test]
    fn alignment_offsets_into_free_space() {
        assert_eq!(Align::Start.offset(10.0), 0.0);
        assert_eq!(Align::Center.offset(10.0), 5.0);
        assert_eq!(Align::End.offset(10.0), 10.0);
        assert_eq!(Align::End.offset(-4.0), 0.0);
    }
}
