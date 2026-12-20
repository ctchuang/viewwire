//! The debug overlay: a translucent box in the page's corner, outside the
//! scene, that says which renderer draws and why, whether HDR is shown and
//! why not, the drawing area, how many frames are drawn each second, and
//! how many bytes have gone between viewer and app.

use std::cell::Cell;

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
    /// Bytes from the app, and the rate in bytes per second.
    pub download: (u64, u64),
    /// Bytes to the app, and the rate in bytes per second.
    pub upload: (u64, u64),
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
        for (name, (total, rate)) in [("Download", self.download), ("Upload", self.upload)] {
            lines.push(format!(
                "{name}: {} ({}/s)",
                format_bytes(total),
                format_bytes(rate)
            ));
        }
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

/// Counts the bytes of the messages between viewer and app since the page
/// loaded, over every connection. WebSocket framing is not counted.
#[derive(Default)]
pub struct Traffic {
    received: Cell<u64>,
    sent: Cell<u64>,
    /// The totals and the time, in milliseconds, of the last report.
    last: Cell<Option<(u64, u64, f64)>>,
}

impl Traffic {
    pub fn received(&self, bytes: usize) {
        self.received.set(self.received.get() + bytes as u64);
    }

    pub fn sent(&self, bytes: usize) {
        self.sent.set(self.sent.get() + bytes as u64);
    }

    /// At `now`, in milliseconds: the bytes received and sent, each with its
    /// rate in bytes per second since the last report.
    pub fn report(&self, now: f64) -> ((u64, u64), (u64, u64)) {
        let (received, sent) = (self.received.get(), self.sent.get());
        let (rate_received, rate_sent) = match self.last.get() {
            Some((last_received, last_sent, then)) if now > then => {
                let rate = |bytes: u64| (bytes as f64 * 1000.0 / (now - then)).round() as u64;
                (rate(received - last_received), rate(sent - last_sent))
            }
            _ => (0, 0),
        };
        self.last.set(Some((received, sent, now)));
        ((received, rate_received), (sent, rate_sent))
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
            download: (12_345, 1_500),
            upload: (640, 0),
        };
        assert_eq!(
            info.text(),
            "Renderer: WebGL 2\n\
             Not WebGPU: insecure context: WebGPU needs HTTPS or localhost\n\
             HDR: off (WebGL cannot show HDR)\n\
             Viewport: 390x844 at 3x\n\
             Drawn: 60 frames/s\n\
             Download: 12.3 KB (1.5 KB/s)\n\
             Upload: 640 B (0 B/s)"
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
            download: (0, 0),
            upload: (0, 0),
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
    fn counts_traffic_and_its_rate() {
        let traffic = Traffic::default();
        traffic.received(4_000);
        traffic.sent(100);
        // The first report has no rate yet.
        assert_eq!(traffic.report(0.0), ((4_000, 0), (100, 0)));
        traffic.received(1_000);
        traffic.sent(50);
        assert_eq!(traffic.report(500.0), ((5_000, 2_000), (150, 100)));
        assert_eq!(traffic.report(1_500.0), ((5_000, 0), (150, 0)));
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
