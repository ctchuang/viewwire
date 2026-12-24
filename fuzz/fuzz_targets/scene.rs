//! Feeds the display's scene arbitrary messages from an app, as a hostile
//! app could send them, then draws and hit-tests the result. Any panic,
//! hang, or excessive memory use is a bug: the display must reject what it
//! cannot draw.
//!
//! The input is a sequence of messages, each preceded by its length in two
//! bytes and by the milliseconds that pass before it arrives, in one byte.

#![no_main]

use libfuzzer_sys::fuzz_target;
use viewwire_display::{DrawCommand, Scene};
use viewwire_protocol::Message;
use viewwire_protocol::v1::{AppToDisplay, app_to_display};

fuzz_target!(|data: &[u8]| {
    let mut scene = Scene::new();
    let mut commands = Vec::new();
    let mut now = 0.0;
    let mut rest = data;
    while let [high, low, wait, tail @ ..] = rest {
        let length = usize::from(u16::from_be_bytes([*high, *low])).min(tail.len());
        let (message, tail) = tail.split_at(length);
        rest = tail;
        now += f64::from(*wait) * 16.0;
        let Ok(message) = AppToDisplay::decode(message) else {
            continue;
        };
        if let Some(app_to_display::Body::Transaction(transaction)) = message.body {
            let _ = scene.apply(&transaction, now);
        }
        commands.clear();
        scene.draw(now, &mut commands);
        let _ = DrawCommand::flatten_offscreen(&commands);
        for (x, y) in [(0.0, 0.0), (100.0, 100.0), (-1.0e9, 1.0e9)] {
            let _ = scene.hit_test(x, y, now);
        }
    }
});
