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

    pub fn span(mut self, rows: u32, columns: u32) -> Cell {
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
    pub fn frame(&self, area: Rect, cell: Cell) -> Rect {
        assert!(
            cell.row + cell.row_span <= self.rows && cell.column + cell.column_span <= self.columns,
            "cell {cell:?} is outside the grid"
        );
        let track =
            |extent: f32, count: u32| (extent - self.gap * (count - 1) as f32) / count as f32;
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
    #[should_panic(expected = "outside the grid")]
    fn rejects_cells_outside_the_grid() {
        GridLayout::new(2, 2, 0.0).frame(rect(0.0, 0.0, 10.0, 10.0), Cell::at(0, 1).span(1, 2));
    }
}
