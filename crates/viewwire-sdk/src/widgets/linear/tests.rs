use viewwire_display::Scene;

use super::*;
use crate::widgets::{Sizing, Stack, WidgetRef, Widgets};
use crate::{Rect, SceneProxy, rect};

/// A root stack that puts its child at the top left.
struct Harness {
    ui: SceneProxy,
    scene: Scene,
    widgets: Widgets<()>,
    root: WidgetRef<Stack>,
}

impl Harness {
    fn new() -> Harness {
        let mut ui = SceneProxy::new();
        let mut widgets = Widgets::new();
        let root = widgets.add(&mut ui, Stack::new().align(Align::Start, Align::Start));
        widgets.set_root(&mut ui, root);
        Harness {
            ui,
            scene: Scene::new(),
            widgets,
            root,
        }
    }

    /// Puts `line` in the root, holding a box of each size, or a spacer for
    /// `None`.
    fn line<T: Widget<()>>(
        &mut self,
        line: T,
        boxes: &[Option<(f32, f32)>],
    ) -> (WidgetRef<T>, Vec<WidgetId>) {
        let line = self.widgets.add(&mut self.ui, line);
        let children: Vec<WidgetId> = boxes
            .iter()
            .map(|size| match size {
                Some((width, height)) => {
                    let child = self.widgets.add(&mut self.ui, Stack::new());
                    self.widgets
                        .set_sizing(child, Sizing::fixed(*width, *height));
                    child.id()
                }
                None => self.widgets.add(&mut self.ui, Spacer::new()).id(),
            })
            .collect();
        self.widgets.set_children(&mut self.ui, line, &children);
        self.widgets
            .set_children(&mut self.ui, self.root, &[line.id()]);
        (line, children)
    }

    fn sync(&mut self) {
        self.widgets.layout(&mut self.ui);
        if let Some(transaction) = self.ui.take_transaction() {
            self.scene
                .apply(&transaction, 0.0)
                .expect("display rejected");
        }
    }

    fn frames(&self, ids: &[WidgetId]) -> Vec<Rect> {
        ids.iter().map(|&id| self.widgets.frame(id)).collect()
    }
}

#[test]
fn a_row_lines_children_up_with_gaps_centered_across() {
    let mut harness = Harness::new();
    let (row, children) = harness.line(
        Row::new().gap(10.0),
        &[Some((30.0, 20.0)), Some((50.0, 40.0))],
    );
    harness.sync();
    assert_eq!(harness.widgets.frame(row), rect(0.0, 0.0, 90.0, 40.0));
    assert_eq!(
        harness.frames(&children),
        [rect(0.0, 10.0, 30.0, 20.0), rect(40.0, 0.0, 50.0, 40.0)]
    );
}

#[test]
fn a_column_lines_children_up_from_the_top() {
    let mut harness = Harness::new();
    let (column, children) = harness.line(
        Column::new().gap(5.0).padding(Insets::all(10.0)),
        &[Some((30.0, 20.0)), Some((50.0, 40.0))],
    );
    harness.sync();
    assert_eq!(harness.widgets.frame(column), rect(0.0, 0.0, 70.0, 85.0));
    assert_eq!(
        harness.frames(&children),
        [rect(20.0, 10.0, 30.0, 20.0), rect(10.0, 35.0, 50.0, 40.0)]
    );
}

#[test]
fn a_filling_child_takes_the_space_left_over() {
    let mut harness = Harness::new();
    let (row, children) = harness.line(
        Row::new().gap(10.0),
        &[Some((100.0, 20.0)), Some((0.0, 20.0))],
    );
    harness
        .widgets
        .set_sizing(children[1], Sizing::new(Length::Fill, Length::Fixed(20.0)));
    harness.sync();
    assert_eq!(harness.widgets.frame(row), rect(0.0, 0.0, 800.0, 20.0));
    assert_eq!(
        harness.widgets.frame(children[1]),
        rect(110.0, 0.0, 690.0, 20.0)
    );
}

#[test]
fn spacers_push_neighbors_apart_and_share_the_space() {
    let mut harness = Harness::new();
    let boxes = [Some((50.0, 30.0)), None, Some((50.0, 30.0)), None];
    let (row, children) = harness.line(Row::new(), &boxes);
    harness.sync();
    // The spacers do not make the row taller.
    assert_eq!(harness.widgets.frame(row), rect(0.0, 0.0, 800.0, 30.0));
    assert_eq!(
        harness.frames(&children),
        [
            rect(0.0, 0.0, 50.0, 30.0),
            rect(50.0, 15.0, 350.0, 0.0),
            rect(400.0, 0.0, 50.0, 30.0),
            rect(450.0, 15.0, 350.0, 0.0),
        ]
    );
}

#[test]
fn children_align_within_a_line_that_fills() {
    let mut harness = Harness::new();
    let (row, children) = harness.line(
        Row::new().align(Align::End, Align::End),
        &[Some((30.0, 20.0)), Some((50.0, 40.0))],
    );
    harness.widgets.set_sizing(row, Sizing::FILL);
    harness.sync();
    assert_eq!(
        harness.frames(&children),
        [
            rect(720.0, 580.0, 30.0, 20.0),
            rect(750.0, 560.0, 50.0, 40.0)
        ]
    );
    harness
        .widgets
        .get(&mut harness.ui, row)
        .set_align(Align::Center, Align::Start);
    harness.widgets.get(&mut harness.ui, row).set_gap(20.0);
    harness.sync();
    assert_eq!(
        harness.frames(&children),
        [rect(350.0, 0.0, 30.0, 20.0), rect(400.0, 0.0, 50.0, 40.0)]
    );
}
