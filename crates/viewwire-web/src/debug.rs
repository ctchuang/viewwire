//! The debug overlay: a translucent box in the page's corner, outside the
//! scene, that says which build of the viewer runs, which renderer draws and why, whether HDR is shown and
//! why not, the drawing area, how many frames are drawn each second, and
//! how many bytes go between viewer and app each second.

use std::cell::Cell;

/// How often the overlay is updated, in milliseconds.
const UPDATE_MS: f64 = 1000.0;

/// What the overlay shows.
pub struct DebugInfo {
    /// The viewer's build, as `scripts/build-web.sh` names it.
    pub build: &'static str,
    /// The API that draws, such as "WebGPU".
    pub api: &'static str,
    /// Why WebGPU does not draw, if it does not.
    pub fallback_reason: Option<String>,
    /// Whether colors brighter than SDR white are shown, and if not, why.
    pub hdr: Result<(), &'static str>,
    /// Size of the drawing area in logical pixels.
    pub logical_size: (f32, f32),
    /// Device pixels per logical pixel.
    pub scale: f64,
    /// Device pixels per CSS pixel, which includes the browser's zoom.
    pub device_pixel_ratio: f64,
    /// Frames drawn in the last second; 0 while nothing changes.
    pub frames_per_second: u32,
    /// Bytes per second from the app.
    pub download: u64,
    /// Bytes per second to the app.
    pub upload: u64,
}

impl DebugInfo {
    pub fn text(&self) -> String {
        let mut lines = vec![
            format!("Build: {}", self.build),
            format!("Renderer: {}", self.api),
        ];
        if let Some(reason) = &self.fallback_reason {
            lines.push(format!("Not WebGPU: {reason}"));
        }
        lines.push(match self.hdr {
            Ok(()) => "HDR: on".to_owned(),
            Err(reason) => format!("HDR: off ({reason})"),
        });
        let (width, height) = self.logical_size;
        lines.push(format!(
            "Viewport: {width}x{height} at {}x (device pixel ratio {})",
            self.scale, self.device_pixel_ratio
        ));
        lines.push(format!("Drawn: {} frames/s", self.frames_per_second));
        lines.push(format!("Download: {}/s", format_bytes(self.download)));
        lines.push(format!("Upload: {}/s", format_bytes(self.upload)));
        lines.join("\n")
    }
}

/// `bytes` in B, KB, or MB (powers of 1000), with one decimal above B.
fn format_bytes(bytes: u64) -> String {
    match bytes {
        0..1_000 => format!("{bytes} B"),
        1_000..1_000_000 => format!("{:.1} KB", bytes as f64 / 1e3),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}

/// Counts the bytes of the messages between viewer and app, over every
/// connection, to report them per second. WebSocket framing is not counted.
#[derive(Default)]
pub struct Traffic {
    /// Bytes received and sent since the last report.
    received: Cell<u64>,
    sent: Cell<u64>,
    /// The time of the last report, in milliseconds.
    last_report: Cell<Option<f64>>,
}

impl Traffic {
    pub fn received(&self, bytes: usize) {
        self.received.set(self.received.get() + bytes as u64);
    }

    pub fn sent(&self, bytes: usize) {
        self.sent.set(self.sent.get() + bytes as u64);
    }

    /// At `now`, in milliseconds: the bytes received and sent per second
    /// since the last report, or over one update interval for the first
    /// report, starting a new count.
    pub fn report(&self, now: f64) -> (u64, u64) {
        let elapsed = match self.last_report.get() {
            Some(then) => now - then,
            None => UPDATE_MS,
        };
        self.last_report.set(Some(now));
        let rate = |count: &Cell<u64>| {
            let bytes = count.replace(0);
            if elapsed > 0.0 {
                (bytes as f64 * 1000.0 / elapsed).round() as u64
            } else {
                0
            }
        };
        (rate(&self.received), rate(&self.sent))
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
            build: "v0.2.0-3-g1a2b3c4+20261224T000000Z",
            api: "WebGL 2",
            fallback_reason: Some("insecure context: WebGPU needs HTTPS or localhost".into()),
            hdr: Err("WebGL cannot show HDR"),
            logical_size: (585.0, 1266.0),
            scale: 2.0,
            device_pixel_ratio: 3.0,
            frames_per_second: 60,
            download: 1_500,
            upload: 0,
        };
        assert_eq!(
            info.text(),
            "Build: v0.2.0-3-g1a2b3c4+20261224T000000Z\n\
             Renderer: WebGL 2\n\
             Not WebGPU: insecure context: WebGPU needs HTTPS or localhost\n\
             HDR: off (WebGL cannot show HDR)\n\
             Viewport: 585x1266 at 2x (device pixel ratio 3)\n\
             Drawn: 60 frames/s\n\
             Download: 1.5 KB/s\n\
             Upload: 0 B/s"
        );
    }

    #[test]
    fn webgpu_needs_no_reason() {
        let info = DebugInfo {
            build: "v0.2.0-3-g1a2b3c4+20261224T000000Z",
            api: "WebGPU",
            fallback_reason: None,
            hdr: Ok(()),
            logical_size: (1024.0, 700.0),
            scale: 2.0,
            device_pixel_ratio: 2.0,
            frames_per_second: 0,
            download: 0,
            upload: 0,
        };
        assert!(!info.text().contains("Not WebGPU"));
        assert!(info.text().contains("HDR: on"));
    }

    #[test]
    fn formats_bytes() {
        assert_eq!(format_bytes(999), "999 B");
        assert_eq!(format_bytes(1_000), "1.0 KB");
        assert_eq!(format_bytes(2_500_000), "2.5 MB");
    }

    #[test]
    fn counts_traffic_per_second() {
        let traffic = Traffic::default();
        traffic.received(4_000);
        traffic.sent(100);
        // The first report counts over one update interval.
        assert_eq!(traffic.report(1_000.0), (4_000, 100));
        traffic.received(1_000);
        traffic.sent(50);
        assert_eq!(traffic.report(1_500.0), (2_000, 100));
        // A new count starts.
        assert_eq!(traffic.report(2_500.0), (0, 0));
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
