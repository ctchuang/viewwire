use std::collections::HashMap;

use super::{
    Constraints, InCell, Insets, LayoutCx, OneWidget, Size, Widget, WidgetId, WidgetMut, WidgetView,
};
use crate::{Rect, rect};

/// A position in a grid, possibly spanning several rows or columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub row: u32,
    pub column: u32,
    pub row_span: u32,
    pub column_span: u32,
}

impl Cell {
    /// A cell one row high and one column wide.
    pub fn at(row: u32, column: u32) -> Cell {
        Cell {
            row,
            column,
            row_span: 1,
            column_span: 1,
        }
    }

    /// Makes the cell span `rows` rows and `columns` columns.
    ///
    /// # Panics
    ///
    /// If either is 0.
    pub fn span(mut self, rows: u32, columns: u32) -> Cell {
        assert!(
            rows > 0 && columns > 0,
            "a cell spans at least one row and column"
        );
        self.row_span = rows;
        self.column_span = columns;
        self
    }

    /// A view of the widget of `view` in this cell of a grid.
    pub fn with<V>(self, view: V) -> InCell<V> {
        InCell::new(self, view)
    }
}

/// Divides an area into equal rows and columns separated by a gap.
///
/// The layout computes frames; the caller applies them to its widgets. It
/// holds no layers, so it costs nothing on the wire.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridLayout {
    pub rows: u32,
    pub columns: u32,
    pub gap: f32,
}

impl GridLayout {
    pub fn new(rows: u32, columns: u32, gap: f32) -> Self {
        assert!(rows > 0 && columns > 0, "a grid needs rows and columns");
        GridLayout { rows, columns, gap }
    }

    /// The frame of `cell` within `area`, in the same coordinates as `area`.
    /// In an area too small for the gaps, rows and columns have no size.
    pub fn frame(&self, area: Rect, cell: Cell) -> Rect {
        let ends_within = |start: u32, span: u32, count: u32| {
            span > 0 && u64::from(start) + u64::from(span) <= u64::from(count)
        };
        assert!(
            ends_within(cell.row, cell.row_span, self.rows)
                && ends_within(cell.column, cell.column_span, self.columns),
            "cell {cell:?} is outside the grid"
        );
        let track = |extent: f32, count: u32| {
            ((extent - self.gap * (count - 1) as f32) / count as f32).max(0.0)
        };
        let column_width = track(area.width, self.columns);
        let row_height = track(area.height, self.rows);
        let span = |size: f32, count: u32| size * count as f32 + self.gap * (count - 1) as f32;
        rect(
            area.x + cell.column as f32 * (column_width + self.gap),
            area.y + cell.row as f32 * (row_height + self.gap),
            span(column_width, cell.column_span),
            span(row_height, cell.row_span),
        )
    }
}

/// The size of each of `count` tracks sharing `extent`, with `gap` between
/// them; never below 0.
fn track(extent: f32, count: u32, gap: f32) -> f32 {
    ((extent - gap * (count - 1) as f32) / count as f32).max(0.0)
}

/// The extent of `span` tracks of `size`, with the gaps between them.
fn spanned(size: f32, span: u32, gap: f32) -> f32 {
    size * span as f32 + gap * (span - 1) as f32
}

/// Places its children in the cells of equal rows and columns, each
/// centered in its cell. Children fill the cells in order, a row at a time,
/// unless given a cell with [`WidgetMut::set_cell`], which may span several.
///
/// A grid that fills its space divides it into the rows and columns; one
/// that fits its content makes every row as high, and every column as wide,
/// as the largest child needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    layout: GridLayout,
    padding: Insets,
    cells: HashMap<WidgetId, Cell>,
}

impl Grid {
    pub fn new(rows: u32, columns: u32, gap: f32) -> Grid {
        Grid {
            layout: GridLayout::new(rows, columns, gap),
            padding: Insets::ZERO,
            cells: HashMap::new(),
        }
    }

    pub fn padding(mut self, padding: Insets) -> Grid {
        self.padding = padding;
        self
    }

    /// The children with their cells.
    fn cells(&self, children: &[WidgetId]) -> Vec<(WidgetId, Cell)> {
        let columns = self.layout.columns;
        children
            .iter()
            .enumerate()
            .map(|(index, &child)| {
                let index = index as u32;
                let cell = self
                    .cells
                    .get(&child)
                    .copied()
                    .unwrap_or_else(|| Cell::at(index / columns, index % columns));
                (child, cell)
            })
            .collect()
    }
}

impl<M: 'static> Widget<M> for Grid {
    fn measure(&mut self, cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size {
        let children = cx.children();
        self.cells.retain(|child, _| children.contains(child));
        let GridLayout { rows, columns, gap } = self.layout;
        let inner = constraints.deflate(self.padding);
        // An axis the grid must fill gives fixed tracks; along another the
        // tracks fit the children.
        let fixed = |min: f32, max: f32, count: u32| {
            (max.is_finite() && min >= max).then(|| track(max, count, gap))
        };
        let column_width = fixed(inner.min.width, inner.max.width, columns);
        let row_height = fixed(inner.min.height, inner.max.height, rows);
        let (mut widest, mut tallest) = (0.0_f32, 0.0_f32);
        for (child, cell) in self.cells(&children) {
            let limit = Size::new(
                column_width.map_or(inner.max.width, |w| spanned(w, cell.column_span, gap)),
                row_height.map_or(inner.max.height, |h| spanned(h, cell.row_span, gap)),
            );
            let size = cx.measure(child, Constraints::loose(limit));
            widest = widest.max(track(size.width, cell.column_span, gap));
            tallest = tallest.max(track(size.height, cell.row_span, gap));
        }
        let fit = |content: f32, max: f32, count: u32| content.min(track(max, count, gap));
        let column_width = column_width.unwrap_or_else(|| fit(widest, inner.max.width, columns));
        let row_height = row_height.unwrap_or_else(|| fit(tallest, inner.max.height, rows));
        Size::new(
            spanned(column_width, columns, gap) + self.padding.horizontal(),
            spanned(row_height, rows, gap) + self.padding.vertical(),
        )
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, M>, size: Size) {
        let area = rect(
            self.padding.left,
            self.padding.top,
            size.width - self.padding.horizontal(),
            size.height - self.padding.vertical(),
        );
        for (child, cell) in self.cells(&cx.children()) {
            let frame = self.layout.frame(area, cell);
            let child_size = cx.size(child);
            cx.place(
                child,
                frame.x + (frame.width - child_size.width) / 2.0,
                frame.y + (frame.height - child_size.height) / 2.0,
            );
        }
    }
}

impl<M: 'static> WidgetMut<'_, Grid, M> {
    /// Puts a child in `cell`, instead of the next free one in order.
    ///
    /// # Panics
    ///
    /// If the cell is outside the grid.
    pub fn set_cell(&mut self, child: impl Into<WidgetId>, cell: Cell) {
        let grid = self.widget();
        // Panics if the cell is outside.
        grid.layout.frame(Rect::default(), cell);
        grid.cells.insert(child.into(), cell);
        self.request_layout();
    }
}

impl OneWidget for Grid {}

impl<M: 'static> WidgetView<M> for Grid {
    type Widget = Grid;

    const USES_CELLS: bool = true;

    fn make_widget(&self) -> Grid {
        self.clone()
    }

    fn reconcile_widget(&self, _previous: &Grid, widget: &mut WidgetMut<'_, Grid, M>) {
        let grid = widget.widget();
        if (grid.layout, grid.padding) != (self.layout, self.padding) {
            grid.layout = self.layout;
            grid.padding = self.padding;
            widget.request_layout();
        }
    }

    fn set_cells(
        &self,
        widget: &mut WidgetMut<'_, Grid, M>,
        children: &[(WidgetId, Option<Cell>)],
    ) {
        let cells: HashMap<WidgetId, Cell> = children
            .iter()
            .filter_map(|&(child, cell)| Some((child, cell?)))
            .collect();
        for cell in cells.values() {
            // Panics if the cell is outside.
            self.layout.frame(Rect::default(), *cell);
        }
        if widget.widget().cells != cells {
            widget.widget().cells = cells;
            widget.request_layout();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_cells_with_gaps() {
        // Two columns of 45 with a gap of 10.
        let grid = GridLayout::new(1, 2, 10.0);
        let area = rect(5.0, 0.0, 100.0, 50.0);
        assert_eq!(grid.frame(area, Cell::at(0, 0)), rect(5.0, 0.0, 45.0, 50.0));
        assert_eq!(
            grid.frame(area, Cell::at(0, 1)),
            rect(60.0, 0.0, 45.0, 50.0)
        );
    }

    #[test]
    fn spans_include_the_gaps_they_cover() {
        let grid = GridLayout::new(2, 4, 10.0);
        let area = rect(0.0, 0.0, 430.0, 210.0);
        // Columns are 100 wide, rows 100 high.
        assert_eq!(
            grid.frame(area, Cell::at(1, 0).span(1, 2)),
            rect(0.0, 110.0, 210.0, 100.0)
        );
    }

    #[test]
    fn an_area_too_small_for_the_gaps_gives_no_negative_sizes() {
        let grid = GridLayout::new(1, 3, 10.0);
        let frame = grid.frame(rect(0.0, 0.0, 15.0, 5.0), Cell::at(0, 2));
        assert_eq!((frame.width, frame.height), (0.0, 5.0));
    }

    #[test]
    #[should_panic(expected = "at least one row")]
    fn rejects_empty_spans() {
        Cell::at(0, 0).span(0, 1);
    }

    #[test]
    #[should_panic(expected = "outside the grid")]
    fn rejects_cells_past_the_largest_index() {
        GridLayout::new(2, 2, 0.0).frame(rect(0.0, 0.0, 10.0, 10.0), Cell::at(u32::MAX, 0));
    }

    #[test]
    #[should_panic(expected = "outside the grid")]
    fn rejects_cells_outside_the_grid() {
        GridLayout::new(2, 2, 0.0).frame(rect(0.0, 0.0, 10.0, 10.0), Cell::at(0, 1).span(1, 2));
    }
}

#[cfg(test)]
mod widget_tests;
