use std::fmt;

/// Why a transaction was rejected. A rejected transaction leaves the scene
/// unchanged.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// Layer ID 0 was used where a layer is required.
    ZeroLayerId,
    /// An operation refers to a layer that does not exist.
    UnknownLayer(u32),
    /// A children list names the same layer twice.
    DuplicateChild(u32),
    /// A children list would make a layer its own ancestor.
    Cycle(u32),
    /// A layer would be created while the scene holds the most it can.
    TooManyLayers,
    /// A children list is set on a layer with too many ancestors.
    TooDeep(u32),
    /// A floating-point value is NaN or infinite.
    NonFinite(&'static str),
    /// A value is outside its allowed range.
    OutOfRange(&'static str),
    /// An animation has no target properties.
    EmptyAnimation(u32),
    /// An animation of the layer includes a property that cannot be
    /// animated.
    NotAnimatable(u32, &'static str),
    /// A look of the layer sets a property that looks may not set.
    NotALookProperty(u32, &'static str),
    /// A gesture binding of the layer sets different properties at its two
    /// ends.
    MismatchedBinding(u32),
    /// An animation of a layer's light starts or ends without a light.
    AnimatedMissingLight(u32),
    /// An animation of a layer's gradient starts or ends without one, or
    /// changes its kind of shape or its number of stops.
    AnimatedGradientMismatch(u32),
    /// An animation of a layer's subtree effect starts or ends without one,
    /// or changes its kind.
    AnimatedEffectMismatch(u32),
    /// An animation of the layer has keyframes that do not set the same
    /// properties as its target, offsets that are out of order or outside 0
    /// to 1, or a number of segment easings that does not fit.
    InvalidKeyframes(u32),
    /// A font family name is too long or contains a disallowed character.
    InvalidFontFamily,
    /// An image path does not start with a single "/", is too long, or
    /// contains a disallowed character.
    InvalidImageUrl,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::ZeroLayerId => write!(f, "layer ID 0 is not valid"),
            Error::UnknownLayer(id) => write!(f, "layer {id} does not exist"),
            Error::DuplicateChild(id) => write!(f, "layer {id} is listed twice"),
            Error::Cycle(id) => write!(f, "layer {id} would become its own ancestor"),
            Error::TooManyLayers => write!(f, "too many layers"),
            Error::TooDeep(id) => write!(f, "layer {id} has too many ancestors"),
            Error::NonFinite(what) => write!(f, "{what} is not finite"),
            Error::OutOfRange(what) => write!(f, "{what} is out of range"),
            Error::EmptyAnimation(id) => write!(f, "animation of layer {id} has no target values"),
            Error::NotAnimatable(id, what) => {
                write!(
                    f,
                    "animation of layer {id} includes {what}, which cannot be animated"
                )
            }
            Error::AnimatedMissingLight(id) => {
                write!(
                    f,
                    "animation of the light of layer {id} starts or ends without one"
                )
            }
            Error::AnimatedEffectMismatch(id) => {
                write!(
                    f,
                    "animation of the subtree effect of layer {id} starts or ends \
                     without one, or changes its kind"
                )
            }
            Error::AnimatedGradientMismatch(id) => {
                write!(
                    f,
                    "animation of the gradient of layer {id} starts or ends without one, \
                     or changes its shape or number of stops"
                )
            }
            Error::InvalidKeyframes(id) => {
                write!(f, "keyframes of the animation of layer {id} are not valid")
            }
            Error::InvalidFontFamily => write!(f, "font family name is not valid"),
            Error::InvalidImageUrl => write!(f, "image path is not valid"),
            Error::MismatchedBinding(id) => {
                write!(
                    f,
                    "the binding of layer {id} sets different properties at its ends"
                )
            }
            Error::NotALookProperty(id, what) => {
                write!(f, "a look of layer {id} cannot set {what}")
            }
        }
    }
}

impl std::error::Error for Error {}
