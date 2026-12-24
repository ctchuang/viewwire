use viewwire_display::Scene;

use super::*;
use crate::SceneProxy;
use crate::widgets::{Align, Sizing, Stack, WidgetRef, Widgets};

/// A grid at the top left of the viewport, holding stacks of the given
/// sizes, or filling their cells for `None`.
struct Harness {
    ui: SceneProxy,
    scene: Scene,
    widgets: Widgets<()>,
    grid: WidgetRef<Grid>,
    children: Vec<WidgetId>,
}

impl Harness {
    fn new(grid: Grid, sizing: Sizing, children: &[Option<(f32, f32)>]) -> Harness {
        let mut ui = SceneProxy::new();
        let mut widgets = Widgets::new();
        let root = widgets.add(&mut ui, Stack::new().align(Align::Start, Align::Start));
        let grid = widgets.add(&mut ui, grid);
        widgets.set_sizing(grid, sizing);
        let children: Vec<WidgetId> = children
            .iter()
            .map(|size| {
                let child = widgets.add(&mut ui, Stack::new());
                let sizing = size.map_or(Sizing::FILL, |(w, h)| Sizing::fixed(w, h));
                widgets.set_sizing(child, sizing);
                child.id()
            })
            .collect();
        widgets.set_children(&mut ui, grid, &children);
        widgets.set_children(&mut ui, root, &[grid.id()]);
        widgets.set_root(&mut ui, root);
        let mut harness = Harness {
            ui,
            scene: Scene::new(),
            widgets,
            grid,
            children,
        };
        harness.sync();
        harness
    }

    fn sync(&mut self) {
        self.widgets.layout(&mut self.ui);
        if let Some(transaction) = self.ui.take_transaction() {
            self.scene
                .apply(&transaction, 0.0)
                .expect("display rejected");
        }
    }

    fn frame(&self, index: usize) -> Rect {
        self.widgets.frame(self.children[index])
    }
}

#[test]
fn a_filling_grid_divides_its_space_and_children_take_cells_in_order() {
    let harness = Harness::new(
        Grid::new(2, 2, 10.0).padding(Insets::all(5.0)),
        Sizing::fixed(220.0, 120.0),
        &[None, None, None],
    );
    // Columns 100 wide and rows 50 high, inside the padding.
    assert_eq!(harness.frame(0), rect(5.0, 5.0, 100.0, 50.0));
    assert_eq!(harness.frame(1), rect(115.0, 5.0, 100.0, 50.0));
    assert_eq!(harness.frame(2), rect(5.0, 65.0, 100.0, 50.0));
}

#[test]
fn a_child_can_span_cells() {
    let mut harness = Harness::new(
        Grid::new(2, 2, 10.0),
        Sizing::fixed(210.0, 110.0),
        &[None, None],
    );
    let mut grid = harness.widgets.get(&mut harness.ui, harness.grid);
    grid.set_cell(harness.children[0], Cell::at(0, 0).span(1, 2));
    grid.set_cell(harness.children[1], Cell::at(1, 1));
    harness.sync();
    assert_eq!(harness.frame(0), rect(0.0, 0.0, 210.0, 50.0));
    assert_eq!(harness.frame(1), rect(110.0, 60.0, 100.0, 50.0));
}

#[test]
fn a_fitting_grid_makes_tracks_as_large_as_the_largest_child() {
    let harness = Harness::new(
        Grid::new(2, 3, 5.0),
        Sizing::FIT,
        &[Some((40.0, 30.0)), Some((20.0, 20.0)), Some((30.0, 40.0))],
    );
    assert_eq!(
        harness.widgets.frame(harness.grid),
        rect(0.0, 0.0, 130.0, 85.0)
    );
    // Smaller children are centered in their cells.
    assert_eq!(harness.frame(0), rect(0.0, 5.0, 40.0, 30.0));
    assert_eq!(harness.frame(1), rect(55.0, 10.0, 20.0, 20.0));
    assert_eq!(harness.frame(2), rect(95.0, 0.0, 30.0, 40.0));
}

#[test]
#[should_panic(expected = "outside the grid")]
fn a_cell_outside_the_grid_is_refused() {
    let mut harness = Harness::new(Grid::new(2, 2, 0.0), Sizing::FILL, &[None]);
    let child = harness.children[0];
    harness
        .widgets
        .get(&mut harness.ui, harness.grid)
        .set_cell(child, Cell::at(2, 0));
}
