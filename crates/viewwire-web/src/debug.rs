//! The debug overlay: a translucent box in the page's corner, outside the
//! scene, that says which renderer draws and why, whether HDR is shown and
//! why not, the drawing area, and how many frames are drawn each second.

/// How often the overlay is updated, in milliseconds.
const UPDATE_MS: f64 = 1000.0;

/// What the overlay shows.
pub struct DebugInfo {
    /// The API that draws, such as "WebGPU".
    pub api: &'static str,
    /// Why WebGPU does not draw, if it does not.
    pub fallback_reason: Option<String>,
    /// Whether colors brighter than SDR white are shown, and if not, why.
    pub hdr: Result<(), &'static str>,
    /// Size of the drawing area in logical pixels.
    pub logical_size: (f32, f32),
    pub device_pixel_ratio: f64,
    /// Frames drawn in the last second; 0 while nothing changes.
    pub frames_per_second: u32,
}

impl DebugInfo {
    pub fn text(&self) -> String {
        let mut lines = vec![format!("Renderer: {}", self.api)];
        if let Some(reason) = &self.fallback_reason {
            lines.push(format!("Not WebGPU: {reason}"));
        }
        lines.push(match self.hdr {
            Ok(()) => "HDR: on".to_owned(),
            Err(reason) => format!("HDR: off ({reason})"),
        });
        let (width, height) = self.logical_size;
        lines.push(format!(
            "Viewport: {width}x{height} at {}x",
            self.device_pixel_ratio
        ));
        lines.push(format!("Drawn: {} frames/s", self.frames_per_second));
        lines.join("\n")
    }
}

/// Counts drawn frames, and says when the overlay is due for an update.
#[derive(Default)]
pub struct FrameCounter {
    frames: u32,
    since: Option<f64>,
}

impl FrameCounter {
    pub fn drawn(&mut self) {
        self.frames += 1;
    }

    /// At `now`, in milliseconds: the frames drawn per second, if a second
    /// has passed since the last report, starting a new count.
    pub fn report(&mut self, now: f64) -> Option<u32> {
        let since = *self.since.get_or_insert(now);
        let elapsed = now - since;
        if elapsed < UPDATE_MS {
            return None;
        }
        let per_second = (f64::from(self.frames) * 1000.0 / elapsed).round() as u32;
        self.frames = 0;
        self.since = Some(now);
        Some(per_second)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_why_webgpu_is_not_used() {
        let info = DebugInfo {
            api: "WebGL 2",
            fallback_reason: Some("insecure context: WebGPU needs HTTPS or localhost".into()),
            hdr: Err("WebGL cannot show HDR"),
            logical_size: (390.0, 844.0),
            device_pixel_ratio: 3.0,
            frames_per_second: 60,
        };
        assert_eq!(
            info.text(),
            "Renderer: WebGL 2\n\
             Not WebGPU: insecure context: WebGPU needs HTTPS or localhost\n\
             HDR: off (WebGL cannot show HDR)\n\
             Viewport: 390x844 at 3x\n\
             Drawn: 60 frames/s"
        );
    }

    #[test]
    fn webgpu_needs_no_reason() {
        let info = DebugInfo {
            api: "WebGPU",
            fallback_reason: None,
            hdr: Ok(()),
            logical_size: (1024.0, 700.0),
            device_pixel_ratio: 2.0,
            frames_per_second: 0,
        };
        assert!(!info.text().contains("Not WebGPU"));
        assert!(info.text().contains("HDR: on"));
    }

    #[test]
    fn counts_frames_per_second() {
        let mut counter = FrameCounter::default();
        assert_eq!(counter.report(0.0), None);
        for _ in 0..30 {
            counter.drawn();
        }
        assert_eq!(counter.report(500.0), None);
        assert_eq!(counter.report(1500.0), Some(20));
        // A new count starts.
        assert_eq!(counter.report(2000.0), None);
        assert_eq!(counter.report(2500.0), Some(0));
    }
}
