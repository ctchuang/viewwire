//! How the canvas's pixels map to logical pixels.
//!
//! The viewer draws at the display's full resolution, but always at
//! [`SCALE`] device pixels per logical pixel, whatever the browser's zoom
//! or the system's display scaling. So zooming the page changes neither
//! the size of the drawing area that the app lays out for nor the size of
//! anything on screen.

/// Device pixels per logical pixel.
pub const SCALE: f64 = 2.0;

/// The canvas's size in device and logical pixels, and how to turn a
/// position in CSS pixels, as pointer events give it, into logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasSize {
    /// Size of the canvas's backing store, one pixel per device pixel.
    pub device: (u32, u32),
    /// Size of the drawing area in logical pixels.
    pub logical: (f32, f32),
    /// Logical pixels per CSS pixel.
    pub css_to_logical: f64,
}

impl CanvasSize {
    /// The size of a canvas displayed `css_width` by `css_height` CSS
    /// pixels, on a page with `device_pixel_ratio` device pixels per CSS
    /// pixel, which includes the browser's zoom.
    pub fn new(css_width: f64, css_height: f64, device_pixel_ratio: f64) -> Self {
        let width = (css_width * device_pixel_ratio).round().max(0.0);
        let height = (css_height * device_pixel_ratio).round().max(0.0);
        CanvasSize {
            device: (width as u32, height as u32),
            logical: ((width / SCALE) as f32, (height / SCALE) as f32),
            css_to_logical: device_pixel_ratio / SCALE,
        }
    }

    /// A position in CSS pixels, relative to the canvas, in logical pixels.
    pub fn to_logical(self, x: f64, y: f64) -> (f32, f32) {
        (
            (x * self.css_to_logical) as f32,
            (y * self.css_to_logical) as f32,
        )
    }
}

impl Default for CanvasSize {
    fn default() -> Self {
        CanvasSize::new(0.0, 0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_6k_display_is_half_as_many_logical_pixels_wide() {
        let size = CanvasSize::new(3008.0, 1692.0, 2.0);
        assert_eq!(size.device, (6016, 3384));
        assert_eq!(size.logical, (3008.0, 1692.0));
        assert_eq!(size.to_logical(100.0, 50.0), (100.0, 50.0));
    }

    #[test]
    fn zooming_the_page_changes_nothing_the_app_sees() {
        // The same window at 100% and at 150% zoom: the page has fewer CSS
        // pixels, each of more device pixels.
        let plain = CanvasSize::new(3008.0, 1692.0, 2.0);
        let zoomed = CanvasSize::new(3008.0 / 1.5, 1692.0 / 1.5, 3.0);
        assert_eq!(zoomed.device, plain.device);
        assert_eq!(zoomed.logical, plain.logical);
        // The same point of the screen is the same logical position.
        assert_eq!(zoomed.to_logical(200.0, 100.0), (300.0, 150.0));
        assert_eq!(plain.to_logical(300.0, 150.0), (300.0, 150.0));
    }

    #[test]
    fn a_low_density_display_has_logical_pixels_of_two_device_pixels() {
        let size = CanvasSize::new(1920.0, 1080.0, 1.0);
        assert_eq!(size.device, (1920, 1080));
        assert_eq!(size.logical, (960.0, 540.0));
        assert_eq!(size.to_logical(10.0, 20.0), (5.0, 10.0));
    }

    #[test]
    fn an_odd_number_of_device_pixels_gives_half_a_logical_pixel() {
        let size = CanvasSize::new(901.0, 3.0, 1.0);
        assert_eq!(size.logical, (450.5, 1.5));
    }
}
