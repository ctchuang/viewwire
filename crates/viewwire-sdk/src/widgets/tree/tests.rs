use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use viewwire_display::{DrawCommand, Scene};

use super::*;
use crate::widgets::Length;
use crate::{easing, hex};

/// Wants to be `size`, and counts how often it is measured.
struct Leaf {
    size: Size,
    measures: Arc<AtomicU32>,
}

impl Leaf {
    fn new(width: f32, height: f32) -> Leaf {
        Leaf {
            size: Size::new(width, height),
            measures: Arc::default(),
        }
    }
}

impl Widget<()> for Leaf {
    fn measure(&mut self, _cx: &mut LayoutCx<'_, ()>, _constraints: Constraints) -> Size {
        self.measures.fetch_add(1, Ordering::Relaxed);
        self.size
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, ()>, _size: Size) {}
}

/// Lines its children up from left to right, at the top.
struct Pile;

impl Widget<()> for Pile {
    fn measure(&mut self, cx: &mut LayoutCx<'_, ()>, constraints: Constraints) -> Size {
        let mut size = Size::ZERO;
        for child in cx.children() {
            let child = cx.measure(child, constraints.loosen());
            size.width += child.width;
            size.height = size.height.max(child.height);
        }
        size
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, ()>, _size: Size) {
        let mut x = 0.0;
        for child in cx.children() {
            cx.place(child, x, 0.0);
            x += cx.size(child).width;
        }
    }
}

/// Measures a widget that is not its child.
struct Thief(WidgetId);

impl Widget<()> for Thief {
    fn measure(&mut self, cx: &mut LayoutCx<'_, ()>, constraints: Constraints) -> Size {
        cx.measure(self.0, constraints)
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, ()>, _size: Size) {}
}

struct Harness {
    ui: SceneProxy,
    scene: Scene,
    widgets: Widgets<()>,
}

impl Harness {
    fn new() -> Harness {
        Harness {
            ui: SceneProxy::new(),
            scene: Scene::new(),
            widgets: Widgets::new(),
        }
    }

    fn add<T: Widget<()>>(&mut self, widget: T) -> WidgetRef<T> {
        self.widgets.add(&mut self.ui, widget)
    }

    /// A root pile holding leaves of the given widths, 10 high.
    fn pile(&mut self, widths: &[f32]) -> (WidgetRef<Pile>, Vec<WidgetRef<Leaf>>) {
        let pile = self.add(Pile);
        let leaves: Vec<_> = widths
            .iter()
            .map(|&w| self.add(Leaf::new(w, 10.0)))
            .collect();
        let ids: Vec<WidgetId> = leaves.iter().map(|leaf| leaf.id()).collect();
        self.widgets.set_children(&mut self.ui, pile, &ids);
        self.widgets.set_root(&mut self.ui, pile);
        (pile, leaves)
    }

    /// Lays out and applies the changes to the display; returns whether
    /// there were any.
    fn sync(&mut self) -> bool {
        self.widgets.layout(&mut self.ui);
        match self.ui.take_transaction() {
            Some(transaction) => {
                self.scene
                    .apply(&transaction, 0.0)
                    .expect("display rejected");
                true
            }
            None => false,
        }
    }

    fn measures(&mut self, leaf: WidgetRef<Leaf>) -> u32 {
        let mut leaf = self.widgets.get(&mut self.ui, leaf);
        leaf.widget().measures.load(Ordering::Relaxed)
    }
}

#[test]
fn widgets_become_layers_placed_in_their_parents() {
    let mut harness = Harness::new();
    let (pile, leaves) = harness.pile(&[30.0, 50.0]);
    harness.sync();
    assert_eq!(harness.scene.layer_count(), 3);
    // The root is given exactly the viewport.
    assert_eq!(harness.widgets.frame(pile), rect(0.0, 0.0, 800.0, 600.0));
    assert_eq!(harness.widgets.frame(leaves[0]), rect(0.0, 0.0, 30.0, 10.0));
    assert_eq!(
        harness.widgets.frame(leaves[1]),
        rect(30.0, 0.0, 50.0, 10.0)
    );
    let hit = harness.scene.hit_test(40.0, 5.0, 0.0);
    assert_eq!(hit, Some(harness.widgets.layer(leaves[1]).get()));
}

#[test]
fn layout_again_without_changes_sends_nothing() {
    let mut harness = Harness::new();
    let (_, leaves) = harness.pile(&[30.0, 50.0]);
    harness.sync();
    assert!(!harness.sync());
    assert_eq!(harness.measures(leaves[0]), 1);
}

#[test]
fn only_what_changed_is_measured_again() {
    let mut harness = Harness::new();
    let (_, leaves) = harness.pile(&[30.0, 50.0, 20.0]);
    harness.sync();
    let mut first = harness.widgets.get(&mut harness.ui, leaves[0]);
    first.widget().size.width = 40.0;
    first.request_layout();
    assert!(harness.sync());
    assert_eq!(harness.measures(leaves[0]), 2);
    assert_eq!(harness.measures(leaves[1]), 1);
    // The others moved, without being measured again.
    assert_eq!(
        harness.widgets.frame(leaves[2]),
        rect(90.0, 0.0, 20.0, 10.0)
    );
}

#[test]
fn the_root_follows_the_viewport() {
    let mut harness = Harness::new();
    let (pile, leaves) = harness.pile(&[30.0]);
    harness.sync();
    harness.ui.set_viewport(400.0, 300.0);
    assert!(harness.sync());
    assert_eq!(harness.widgets.frame(pile), rect(0.0, 0.0, 400.0, 300.0));
    assert_eq!(harness.widgets.frame(leaves[0]), rect(0.0, 0.0, 30.0, 10.0));
}

#[test]
fn sizing_narrows_what_a_widget_may_be() {
    let mut harness = Harness::new();
    let (_, leaves) = harness.pile(&[30.0, 50.0]);
    harness
        .widgets
        .set_sizing(leaves[0], Sizing::fixed(70.0, 5.0));
    harness
        .widgets
        .set_sizing(leaves[1], Sizing::new(Length::Fit, Length::Fill));
    harness.sync();
    assert_eq!(harness.widgets.frame(leaves[0]), rect(0.0, 0.0, 70.0, 5.0));
    assert_eq!(
        harness.widgets.frame(leaves[1]),
        rect(70.0, 0.0, 50.0, 600.0)
    );
}

#[test]
fn a_child_moves_between_parents_and_removal_takes_its_layers() {
    let mut harness = Harness::new();
    let (root, leaves) = harness.pile(&[30.0]);
    let inner = harness.add(Pile);
    harness
        .widgets
        .set_children(&mut harness.ui, inner, &[leaves[0].id()]);
    harness
        .widgets
        .set_children(&mut harness.ui, root, &[inner.id()]);
    harness.sync();
    assert_eq!(harness.widgets.parent(leaves[0]), Some(inner.id()));
    assert_eq!(harness.widgets.frame(inner), rect(0.0, 0.0, 30.0, 10.0));
    assert_eq!(harness.scene.layer_count(), 3);

    harness.widgets.remove(&mut harness.ui, inner);
    harness.sync();
    assert!(!harness.widgets.exists(leaves[0]));
    assert_eq!(harness.widgets.len(), 1);
    assert_eq!(harness.scene.layer_count(), 1);
    assert!(harness.widgets.children(root).is_empty());
}

#[test]
fn styles_reach_the_root_layer() {
    let mut harness = Harness::new();
    let (pile, _) = harness.pile(&[]);
    let red = Style::new().background_color(hex(0xff0000));
    harness.widgets.set_style(&mut harness.ui, pile, red);
    let fade = Transition::new(100, easing::LINEAR);
    harness
        .widgets
        .animate(&mut harness.ui, pile, Style::new().opacity(0.0), fade);
    harness.sync();
    let mut commands = Vec::new();
    harness.scene.draw(50.0, &mut commands);
    let color = commands
        .iter()
        .find_map(|command| match command {
            DrawCommand::Fill { color, .. } => Some(*color),
            _ => None,
        })
        .expect("a fill");
    assert_eq!((color.red, color.alpha), (1.0, 0.5));
}

#[test]
#[should_panic(expected = "lays out only its own children")]
fn a_widget_cannot_lay_out_another_widgets_child() {
    let mut harness = Harness::new();
    let pile = harness.add(Pile);
    let leaf = harness.add(Leaf::new(30.0, 10.0));
    harness
        .widgets
        .set_children(&mut harness.ui, pile, &[leaf.id()]);
    let thief = harness.add(Thief(leaf.id()));
    harness.widgets.set_root(&mut harness.ui, thief);
    harness.sync();
}

#[test]
#[should_panic(expected = "the root cannot be a child")]
fn the_root_cannot_be_a_child() {
    let mut harness = Harness::new();
    let (pile, _) = harness.pile(&[]);
    let other = harness.add(Pile);
    harness
        .widgets
        .set_children(&mut harness.ui, other, &[pile.id()]);
}

/// Ticks every `interval` milliseconds, if any, sending a message each
/// time, and counts its ticks and unmounts in `counts`.
struct Clock {
    interval: Option<u64>,
    counts: Arc<[AtomicU32; 2]>,
}

impl Widget<u64> for Clock {
    fn measure(&mut self, _cx: &mut LayoutCx<'_, u64>, _constraints: Constraints) -> Size {
        Size::ZERO
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, u64>, _size: Size) {}

    fn tick_interval(&self) -> Option<Duration> {
        self.interval.map(Duration::from_millis)
    }

    fn tick(&mut self, cx: &mut EventCx<'_, u64>) {
        self.counts[0].fetch_add(1, Ordering::Relaxed);
        cx.send(self.interval.unwrap_or(0));
    }

    fn unmount(&mut self, _ui: &mut SceneProxy) {
        self.counts[1].fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn widgets_tick_and_hear_when_they_are_removed() {
    let mut ui = SceneProxy::new();
    let mut widgets: Widgets<u64> = Widgets::new();
    assert_eq!(widgets.tick_interval(), None);
    let counts: Arc<[AtomicU32; 2]> = Arc::default();
    let clock = |interval| Clock {
        interval,
        counts: counts.clone(),
    };
    let slow = widgets.add(&mut ui, clock(Some(500)));
    let fast = widgets.add(&mut ui, clock(Some(100)));
    let still = widgets.add(&mut ui, clock(None));
    widgets.set_children(&mut ui, slow, &[fast.id(), still.id()]);
    assert_eq!(widgets.tick_interval(), Some(Duration::from_millis(100)));
    let mut messages = widgets.tick(&mut ui);
    messages.sort();
    assert_eq!(messages, [100, 500]);
    assert_eq!(counts[0].load(Ordering::Relaxed), 2);

    // Removing a widget unmounts it and its descendants.
    widgets.remove(&mut ui, slow);
    assert_eq!(counts[1].load(Ordering::Relaxed), 3);
    assert_eq!(widgets.tick_interval(), None);
}

#[test]
fn a_widget_and_the_layers_can_be_borrowed_together() {
    let mut ui = SceneProxy::new();
    let mut widgets: Widgets<()> = Widgets::new();
    let leaf = widgets.add(&mut ui, Leaf::new(10.0, 10.0));
    let mut leaf = widgets.get(&mut ui, leaf);
    let layer = leaf.layer();
    let (widget, ui) = leaf.widget_and_ui();
    widget.size = Size::new(20.0, 20.0);
    let dot = ui.create_layer(Props::new());
    ui.set_children(layer, &[dot]);
    assert_eq!(leaf.widget().size, Size::new(20.0, 20.0));
    assert!(leaf.ui().is_within(dot, layer));
}

#[test]
fn an_id_casts_to_a_reference_of_its_widgets_type() {
    let mut harness = Harness::new();
    let leaf = harness.widgets.add(&mut harness.ui, Leaf::new(10.0, 10.0));
    assert_eq!(harness.widgets.cast::<Leaf>(leaf.id()), leaf);
}

#[test]
#[should_panic(expected = "a widget reference has its widget's type")]
fn casting_to_another_type_panics() {
    let mut harness = Harness::new();
    let leaf = harness.widgets.add(&mut harness.ui, Leaf::new(10.0, 10.0));
    harness.widgets.cast::<crate::widgets::Stack>(leaf.id());
}

const A_SECOND: Transition = Transition::new(1000, easing::LINEAR);

impl Harness {
    /// The widget whose root layer is at `x` in the top row at `now`.
    fn at(&self, x: f32, now: f64) -> Option<u32> {
        self.scene.hit_test(x, 5.0, now)
    }
}

#[test]
fn a_widget_with_a_layout_transition_slides_the_children_it_places() {
    let mut harness = Harness::new();
    let (pile, leaves) = harness.pile(&[30.0, 50.0]);
    harness.widgets.set_layout_transition(pile, Some(A_SECOND));
    harness.sync();
    let layer = |harness: &Harness, leaf: usize| Some(harness.widgets.layer(leaves[leaf]).get());
    // The first frames are set at once.
    assert_eq!(harness.at(40.0, 0.0), layer(&harness, 1));

    // The first leaf grows to 130 wide, which moves the second from 30 to
    // 130: halfway there, the first is 80 wide and the second starts at 80.
    harness
        .widgets
        .set_sizing(leaves[0], Sizing::fixed(130.0, 10.0));
    harness.sync();
    assert_eq!(harness.widgets.frame(leaves[1]).x, 130.0);
    assert_eq!(harness.at(40.0, 0.0), layer(&harness, 1));
    assert_eq!(harness.at(75.0, 500.0), layer(&harness, 0));
    assert_eq!(harness.at(85.0, 500.0), layer(&harness, 1));
    assert_eq!(harness.at(125.0, 1000.0), layer(&harness, 0));
    assert_eq!(harness.at(135.0, 1000.0), layer(&harness, 1));
}

#[test]
fn a_new_child_takes_its_first_frame_at_once() {
    let mut harness = Harness::new();
    let (pile, leaves) = harness.pile(&[30.0, 50.0]);
    harness.widgets.set_layout_transition(pile, Some(A_SECOND));
    harness.sync();

    let new = harness.add(Leaf::new(20.0, 10.0));
    let children = [leaves[0].id(), new.id(), leaves[1].id()];
    harness
        .widgets
        .set_children(&mut harness.ui, pile, &children);
    harness.sync();
    // The new leaf is in its place from the start, under the one after
    // it, which slides from 30 to 50 to make room: halfway, it is at 40.
    let new = Some(harness.widgets.layer(new).get());
    let second = Some(harness.widgets.layer(leaves[1]).get());
    assert_eq!(harness.at(31.0, 500.0), new);
    assert_eq!(harness.at(45.0, 500.0), second);
    assert_eq!(harness.at(45.0, 1000.0), new);
    assert_eq!(harness.at(55.0, 1000.0), second);
}

#[test]
fn a_widget_without_a_transition_takes_its_ancestors() {
    let mut harness = Harness::new();
    let outer = harness.add(Pile);
    let inner = harness.add(Pile);
    let leaves = [
        harness.add(Leaf::new(30.0, 10.0)),
        harness.add(Leaf::new(50.0, 10.0)),
    ];
    let ids = [leaves[0].id(), leaves[1].id()];
    harness.widgets.set_children(&mut harness.ui, inner, &ids);
    harness
        .widgets
        .set_children(&mut harness.ui, outer, &[inner.id()]);
    harness.widgets.set_root(&mut harness.ui, outer);
    harness.widgets.set_layout_transition(outer, Some(A_SECOND));
    assert_eq!(harness.widgets.layout_transition(inner), Some(A_SECOND));
    assert_eq!(harness.widgets.layout_transition(leaves[0]), Some(A_SECOND));
    harness.sync();

    harness
        .widgets
        .set_sizing(leaves[0], Sizing::fixed(130.0, 10.0));
    harness.sync();
    let second = Some(harness.widgets.layer(leaves[1]).get());
    assert_eq!(harness.at(85.0, 500.0), second);

    // Its own transition comes first, and `None` gives the ancestor's back.
    let fast = Transition::new(100, easing::LINEAR);
    harness.widgets.set_layout_transition(inner, Some(fast));
    assert_eq!(harness.widgets.layout_transition(inner), Some(fast));
    assert_eq!(harness.widgets.layout_transition(outer), Some(A_SECOND));
    harness.widgets.set_layout_transition(inner, None);
    assert_eq!(harness.widgets.layout_transition(inner), Some(A_SECOND));
}

#[test]
fn a_layout_at_once_moves_frames_without_their_transition() {
    let mut harness = Harness::new();
    let (pile, leaves) = harness.pile(&[30.0, 50.0]);
    harness.widgets.set_layout_transition(pile, Some(A_SECOND));
    harness.sync();

    harness
        .widgets
        .set_sizing(leaves[0], Sizing::fixed(130.0, 10.0));
    harness.widgets.layout_at_once(&mut harness.ui);
    harness.sync();
    let second = Some(harness.widgets.layer(leaves[1]).get());
    assert_eq!(harness.at(135.0, 0.0), second);
    assert_ne!(harness.at(85.0, 0.0), second);

    // The next pass animates again.
    harness
        .widgets
        .set_sizing(leaves[0], Sizing::fixed(30.0, 10.0));
    harness.sync();
    assert_eq!(harness.at(85.0, 500.0), second);
}

fn faded() -> Style {
    Style::new().opacity(0.0)
}

impl Harness {
    /// A root pile of blue leaves of the given widths, which slides its
    /// children, and fades them in and out.
    fn fading_pile(&mut self, widths: &[f32]) -> (WidgetRef<Pile>, Vec<WidgetRef<Leaf>>) {
        let (pile, leaves) = self.pile(widths);
        self.widgets.set_layout_transition(pile, Some(A_SECOND));
        self.widgets
            .set_item_effects(&mut self.ui, pile, Some(faded()), Some(faded()));
        for &leaf in &leaves {
            self.paint(leaf.id(), 0x0000ff);
        }
        (pile, leaves)
    }

    fn paint(&mut self, id: WidgetId, color: u32) {
        let style = Style::new().background_color(hex(color));
        self.widgets.set_style(&mut self.ui, id, style);
    }

    /// How opaque what is drawn in `color` is at `now`, if anything is.
    fn alpha(&self, color: u32, now: f64) -> Option<f32> {
        let mut commands = Vec::new();
        self.scene.draw(now, &mut commands);
        let wanted = hex(color);
        commands.iter().find_map(|command| match command {
            DrawCommand::Fill { color, .. }
                if (color.red, color.green, color.blue)
                    == (wanted.red, wanted.green, wanted.blue) =>
            {
                Some(color.alpha)
            }
            _ => None,
        })
    }
}

#[test]
fn a_child_added_later_enters_on_an_item_layer() {
    let mut harness = Harness::new();
    let (pile, leaves) = harness.fading_pile(&[30.0, 50.0]);
    harness.sync();
    // Each leaf has an item layer around it. The children the pile started
    // with do not enter, and presses still reach them.
    assert_eq!(harness.scene.layer_count(), 5);
    assert_eq!(harness.alpha(0x0000ff, 0.0), Some(1.0));
    assert_eq!(
        harness.at(40.0, 0.0),
        Some(harness.widgets.layer(leaves[1]).get())
    );
    assert_eq!(
        harness.widgets.frame(leaves[1]),
        rect(30.0, 0.0, 50.0, 10.0)
    );

    let new = harness.add(Leaf::new(20.0, 10.0));
    harness.paint(new.id(), 0xff0000);
    let children = [leaves[0].id(), leaves[1].id(), new.id()];
    harness
        .widgets
        .set_children(&mut harness.ui, pile, &children);
    harness.sync();
    assert_eq!(harness.scene.layer_count(), 7);
    // Fully faded, it is not drawn at all.
    assert_eq!(harness.alpha(0xff0000, 0.0), None);
    assert_eq!(harness.alpha(0xff0000, 500.0), Some(0.5));
    assert_eq!(harness.alpha(0xff0000, 1000.0), Some(1.0));
    // It is in its place from the start, though not hit while it cannot
    // be seen, and the other leaves are untouched.
    assert_eq!(
        harness.at(85.0, 0.0),
        Some(harness.widgets.layer(pile).get())
    );
    assert_eq!(
        harness.at(85.0, 1.0),
        Some(harness.widgets.layer(new).get())
    );
    assert_eq!(harness.alpha(0x0000ff, 500.0), Some(1.0));
}

#[test]
fn a_removed_child_leaves_before_its_layers_go() {
    let mut harness = Harness::new();
    let (_, leaves) = harness.fading_pile(&[30.0, 50.0]);
    harness.paint(leaves[0].id(), 0xff0000);
    harness.sync();
    assert_eq!(harness.widgets.tick_interval(), None);

    harness.widgets.remove(&mut harness.ui, leaves[0]);
    harness.sync();
    // The widget is gone, and its layers fade while the other leaf slides
    // into its place.
    assert_eq!(harness.widgets.len(), 2);
    assert!(!harness.widgets.exists(leaves[0]));
    assert_eq!(harness.scene.layer_count(), 5);
    assert_eq!(harness.alpha(0xff0000, 0.0), Some(1.0));
    assert_eq!(harness.alpha(0xff0000, 500.0), Some(0.5));
    assert_eq!(harness.widgets.frame(leaves[1]).x, 0.0);
    let second = Some(harness.widgets.layer(leaves[1]).get());
    assert_eq!(harness.at(20.0, 500.0), second);
    assert_ne!(harness.at(10.0, 500.0), second);

    // Until the exit has played, the tree asks to be ticked.
    assert!(harness.widgets.tick_interval().is_some());
    harness.widgets.tick(&mut harness.ui);
    assert!(!harness.sync());
    harness.widgets.expire_exits();
    harness.widgets.tick(&mut harness.ui);
    harness.sync();
    assert_eq!(harness.scene.layer_count(), 3);
    assert_eq!(harness.alpha(0xff0000, 0.0), None);
    assert_eq!(harness.widgets.tick_interval(), None);
}

/// Fills itself with a layer of its own, and is as wide as it is told.
struct Framed {
    width: f32,
    inner: Option<LayerId>,
}

impl Widget<()> for Framed {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        let inner = ui.create_layer(Props::new().background_color(hex(0xff0000)));
        ui.set_children(layer, &[inner]);
        self.inner = Some(inner);
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, ()>, _constraints: Constraints) -> Size {
        Size::new(self.width, 10.0)
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, ()>, size: Size) {
        let inner = self.inner.expect("mounted");
        cx.set_frame(inner, rect(0.0, 0.0, size.width, size.height));
    }
}

#[test]
fn a_widgets_own_layers_keep_up_with_its_frame() {
    let mut harness = Harness::new();
    let (pile, _) = harness.pile(&[]);
    harness.widgets.set_layout_transition(pile, Some(A_SECOND));
    let framed = harness.add(Framed {
        width: 100.0,
        inner: None,
    });
    harness
        .widgets
        .set_children(&mut harness.ui, pile, &[framed.id()]);
    harness.sync();
    // Its first frame is set at once, inside too.
    let inner = harness.widgets.widget(framed).inner.map(LayerId::get);
    assert_eq!(harness.at(99.0, 0.0), inner);

    let mut widget = harness.widgets.get(&mut harness.ui, framed);
    widget.widget().width = 200.0;
    widget.request_layout();
    harness.sync();
    assert_eq!(harness.at(149.0, 500.0), inner);
    assert_ne!(harness.at(151.0, 500.0), inner);
    assert_eq!(harness.at(199.0, 1000.0), inner);

    // A new viewport changes everything at once.
    let mut widget = harness.widgets.get(&mut harness.ui, framed);
    widget.widget().width = 300.0;
    widget.request_layout();
    harness.widgets.layout_at_once(&mut harness.ui);
    harness.sync();
    assert_eq!(harness.at(299.0, 0.0), inner);
}

/// The colors drawn, bottom first, as hex digits: 0xf00 is red.
fn drawn(harness: &Harness) -> Vec<u32> {
    let mut commands = Vec::new();
    harness.scene.draw(1.0, &mut commands);
    let digit = |channel: f32| (channel * 15.0).round() as u32;
    (commands.iter())
        .filter_map(|command| match command {
            DrawCommand::Fill { color, .. } => {
                Some(digit(color.red) << 8 | digit(color.green) << 4 | digit(color.blue))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_leaving_child_is_drawn_where_it_was_among_its_siblings() {
    let mut harness = Harness::new();
    let (pile, leaves) = harness.fading_pile(&[10.0, 10.0, 10.0, 10.0]);
    for (leaf, color) in leaves.iter().zip([0xff0000, 0x00ff00, 0x0000ff, 0xffff00]) {
        harness.paint(leaf.id(), color);
    }
    harness.sync();
    assert_eq!(drawn(&harness), [0xf00, 0x0f0, 0x00f, 0xff0]);

    // As a view does: the widget is removed, then the rest are set again.
    let mut left: Vec<WidgetId> = leaves.iter().map(|leaf| leaf.id()).collect();
    for gone in [1, 1, 0] {
        harness.widgets.remove(&mut harness.ui, left.remove(gone));
        harness.widgets.set_children(&mut harness.ui, pile, &left);
        harness.sync();
        assert_eq!(drawn(&harness), [0xf00, 0x0f0, 0x00f, 0xff0]);
    }

    // New children go around the last one, and the leaving layers stay
    // before it, in their order.
    let (first, last) = (
        harness.add(Leaf::new(5.0, 5.0)),
        harness.add(Leaf::new(5.0, 5.0)),
    );
    harness.paint(first.id(), 0xff00ff);
    harness.paint(last.id(), 0x00ffff);
    let children = [first.id(), left[0], last.id()];
    harness
        .widgets
        .set_children(&mut harness.ui, pile, &children);
    harness.sync();
    assert_eq!(drawn(&harness), [0xf00, 0x0f0, 0x00f, 0xf0f, 0xff0, 0x0ff]);

    // When the yellow one moves to the front, what left before it does
    // not follow it.
    let children = [left[0], first.id(), last.id()];
    harness
        .widgets
        .set_children(&mut harness.ui, pile, &children);
    harness.sync();
    assert_eq!(drawn(&harness), [0xf00, 0x0f0, 0x00f, 0xff0, 0xf0f, 0x0ff]);
}

#[test]
fn children_change_while_one_is_leaving() {
    let mut harness = Harness::new();
    let (pile, leaves) = harness.fading_pile(&[30.0, 50.0]);
    harness.sync();
    harness.widgets.remove(&mut harness.ui, leaves[0]);
    // The leaving layers stay while the children are set again.
    let new = harness.add(Leaf::new(20.0, 10.0));
    let children = [new.id(), leaves[1].id()];
    harness
        .widgets
        .set_children(&mut harness.ui, pile, &children);
    harness.sync();
    assert_eq!(harness.scene.layer_count(), 7);

    // Removing the parent takes the leaving layers with it.
    harness.widgets.remove(&mut harness.ui, pile);
    harness.widgets.expire_exits();
    harness.widgets.tick(&mut harness.ui);
    assert!(harness.widgets.is_empty());
    assert_eq!(harness.ui.layer_count(), 0);
}

#[test]
fn an_item_layer_stays_with_the_parent_that_made_it() {
    let mut harness = Harness::new();
    let (pile, leaves) = harness.fading_pile(&[30.0, 50.0]);
    harness.sync();
    assert_eq!(harness.ui.layer_count(), 5);

    // A child that moves to a parent without effects loses its item layer,
    // and one that is only taken out does too.
    let plain = harness.add(Pile);
    let children = [leaves[1].id(), plain.id()];
    harness
        .widgets
        .set_children(&mut harness.ui, pile, &children);
    harness
        .widgets
        .set_children(&mut harness.ui, plain, &[leaves[0].id()]);
    harness.sync();
    // The pile, two items, two leaves, and the plain pile.
    assert_eq!(harness.ui.layer_count(), 6);
    harness.widgets.set_children(&mut harness.ui, pile, &[]);
    harness.sync();
    assert_eq!(harness.ui.layer_count(), 4);

    // Without a transition, or with effects that name neither opacity nor
    // transform, children come and go at once.
    harness.widgets.set_layout_transition(pile, None);
    harness
        .widgets
        .set_children(&mut harness.ui, pile, &[leaves[1].id()]);
    harness.sync();
    harness.widgets.remove(&mut harness.ui, leaves[1]);
    assert_eq!(harness.widgets.tick_interval(), None);
    assert_eq!(harness.ui.layer_count(), 3);
}

#[test]
fn effects_given_later_wrap_the_children_already_there() {
    let mut harness = Harness::new();
    let (pile, leaves) = harness.pile(&[30.0, 50.0]);
    harness.sync();
    assert_eq!(harness.scene.layer_count(), 3);
    harness.widgets.set_layout_transition(pile, Some(A_SECOND));
    harness
        .widgets
        .set_item_effects(&mut harness.ui, pile, None, Some(faded()));
    harness.sync();
    assert_eq!(harness.scene.layer_count(), 5);
    // The leaves are where they were, at once.
    assert_eq!(
        harness.at(40.0, 0.0),
        Some(harness.widgets.layer(leaves[1]).get())
    );
}

#[test]
#[should_panic(expected = "twice")]
fn a_child_cannot_be_listed_twice() {
    let mut harness = Harness::new();
    let (pile, leaves) = harness.pile(&[30.0]);
    let children = [leaves[0].id(), leaves[0].id()];
    harness
        .widgets
        .set_children(&mut harness.ui, pile, &children);
}
