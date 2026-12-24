//! Measures what scenes with many layers cost: the size of the messages,
//! and the time the app and the display core take for each step. See
//! `docs/performance.md` for what is measured and why.
//!
//! ```sh
//! cargo run --release -p viewwire-sdk --example perf
//! ```
//!
//! Times are medians of several runs, on the machine it runs on, in native
//! code: the web display runs the same display core as WebAssembly, which is
//! slower by a factor to measure in the browser.

use std::hint::black_box;
use std::time::{Duration, Instant};

use prost::Message;
use viewwire_display::Scene;
use viewwire_protocol::v1::{AppToDisplay, Transaction, app_to_display};
use viewwire_sdk::{LayerId, Props, SceneProxy, Text, Transform, Transition, easing, hex, rect};

/// Tiles in a group, which is how many layers share a parent.
const GROUP: usize = 10;
/// One tile in this many has text.
const TEXT_EVERY: usize = 2;
/// How often each step runs; the median is reported.
const RUNS: usize = 15;

fn main() {
    println!(
        "Scenes of tiles in groups of {GROUP}; one tile in {TEXT_EVERY} has text. \
         Times are medians of {RUNS} runs."
    );
    for layers in [100, 1_000, 10_000] {
        measure(layers);
    }
}

/// The app's side of a scene of `layers` tiles.
struct App {
    ui: SceneProxy,
    tiles: Vec<LayerId>,
}

impl App {
    fn build(layers: usize) -> App {
        let mut ui = SceneProxy::new();
        let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 1280.0, 800.0)));
        let mut groups = Vec::new();
        let mut tiles = Vec::new();
        for group in 0..layers.div_ceil(GROUP) {
            let frame = rect(
                (group % 10) as f32 * 128.0,
                (group / 10) as f32 * 40.0,
                120.0,
                36.0,
            );
            let parent = ui.create_layer(Props::new().frame(frame));
            let mut children = Vec::new();
            for index in 0..GROUP.min(layers - group * GROUP) {
                let mut props = Props::new()
                    .frame(rect(index as f32 * 12.0, 0.0, 10.0, 36.0))
                    .background_color(hex(0x336699 + index as u32 * 0x10))
                    .corner_radius(4.0);
                if index % TEXT_EVERY == 0 {
                    props = props.text(Text::new(&format!("{group}.{index}")));
                }
                let tile = ui.create_layer(props);
                children.push(tile);
                tiles.push(tile);
            }
            ui.set_children(parent, &children);
            groups.push(parent);
        }
        ui.set_children(root, &groups);
        ui.set_root(root);
        App { ui, tiles }
    }

    /// Takes the changes as the encoded message the display would receive.
    fn message(&mut self) -> Vec<u8> {
        let transaction = self.ui.take_transaction().expect("something changed");
        encode(transaction)
    }
}

fn encode(transaction: Transaction) -> Vec<u8> {
    AppToDisplay {
        body: Some(app_to_display::Body::Transaction(transaction)),
    }
    .encode_to_vec()
}

fn decode(bytes: &[u8]) -> Transaction {
    match AppToDisplay::decode(bytes).expect("decodes").body {
        Some(app_to_display::Body::Transaction(transaction)) => transaction,
        _ => unreachable!("only transactions are sent"),
    }
}

fn measure(layers: usize) {
    let mut app = App::build(layers);
    let created = app.message();
    let total = app.ui.layer_count();
    println!();
    println!("{layers} tiles ({total} layers)");

    // The app builds the scene and encodes it.
    let build = median(|| {
        let mut app = App::build(layers);
        black_box(app.message());
    });
    report(
        "app: build and encode the scene",
        build,
        Some(created.len()),
        total,
    );

    // The display decodes it and applies it.
    let decode_time = median(|| {
        black_box(decode(&created));
    });
    report("display: decode it", decode_time, None, total);
    let transaction = decode(&created);
    let apply = median(|| {
        let mut scene = Scene::new();
        scene.apply(&transaction, 0.0).expect("valid");
        black_box(scene);
    });
    report("display: apply it to an empty scene", apply, None, total);

    let mut scene = Scene::new();
    scene.apply(&transaction, 0.0).expect("valid");

    // Each frame: the draw walk, and a hit test for a press.
    let mut commands = Vec::new();
    let draw = median(|| {
        commands.clear();
        black_box(scene.draw(0.0, &mut commands));
    });
    report(
        &format!("display: draw walk ({} draw commands)", commands.len()),
        draw,
        None,
        total,
    );
    let hit = median(|| {
        black_box(scene.hit_test(640.0, 400.0, 0.0));
    });
    report("display: hit test", hit, None, total);

    // The app changes one tile, then moves every tile.
    app.ui
        .set(app.tiles[0], Props::new().background_color(hex(0xff0000)));
    let one = app.message();
    report(
        "one tile's color changes",
        Duration::ZERO,
        Some(one.len()),
        total,
    );
    let moved = |app: &mut App, dy: f32| {
        for (index, &tile) in app.tiles.iter().enumerate() {
            let x = (index % GROUP) as f32 * 12.0;
            app.ui
                .set(tile, Props::new().frame(rect(x, dy, 10.0, 36.0)));
        }
        app.message()
    };
    let all = moved(&mut app, 1.0);
    let encode_all = median(|| {
        black_box(moved(&mut app, 2.0));
    });
    report(
        "every tile moves: app encodes",
        encode_all,
        Some(all.len()),
        total,
    );
    let transaction = decode(&all);
    let apply_all = median(|| {
        scene.apply(&transaction, 0.0).expect("valid");
    });
    report("every tile moves: display applies", apply_all, None, total);

    // The app animates every tile; the display then draws each frame of the
    // animation without any message.
    let transition = Transition::new(1000, easing::EASE_IN_OUT);
    for &tile in &app.tiles {
        let transform = Transform::new().rotate_z(10.0);
        app.ui
            .animate(tile, Props::new().transform(transform), transition);
    }
    let animated = app.message();
    report(
        "every tile animates",
        Duration::ZERO,
        Some(animated.len()),
        total,
    );
    scene.apply(&decode(&animated), 0.0).expect("valid");
    let draw_animating = median(|| {
        commands.clear();
        black_box(scene.draw(500.0, &mut commands));
    });
    report(
        "display: draw walk mid-animation",
        draw_animating,
        None,
        total,
    );
}

/// The median time `step` takes, over [`RUNS`] runs after one to warm up.
fn median(mut step: impl FnMut()) -> Duration {
    step();
    let mut times: Vec<Duration> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            step();
            start.elapsed()
        })
        .collect();
    times.sort();
    times[RUNS / 2]
}

fn report(what: &str, time: Duration, bytes: Option<usize>, layers: usize) {
    let mut line = format!("  {what:<48}");
    if !time.is_zero() {
        let per_layer = time.as_secs_f64() * 1e9 / layers as f64;
        line += &format!(" {:>9.3} ms ({per_layer:>5.0} ns/layer)", millis(time));
    } else {
        line += &" ".repeat(30);
    }
    if let Some(bytes) = bytes {
        let per_layer = bytes as f64 / layers as f64;
        line += &format!(" {:>9} B ({per_layer:>5.1} B/layer)", bytes);
    }
    println!("{line}");
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}
