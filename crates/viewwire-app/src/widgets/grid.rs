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
