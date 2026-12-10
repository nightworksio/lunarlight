//! How much of a file is read.

/// How much of a CSV file is read: its bytes, its rows, one row, the cells
/// of one row and of the whole file, and one cell.
///
/// A cap on a file is a cap on the file, not on what it is read into: one
/// row of two million cells, or a hundred thousand rows of one, fits under
/// a few megabytes and is many times that in memory. So each thing that
/// grows with the file has a limit of its own, and a file past one is
/// refused with the limit named, before the rest is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    rows: usize,
    row_bytes: usize,
    cells: usize,
    file_cells: usize,
    cell_bytes: usize,
}

impl Limits {
    /// The limits a caller gets unless it sets its own, which hold every
    /// export a person downloads from a bank or a shop over several years:
    ///
    /// - 16 MiB of file, counted before it is decoded;
    /// - 100 000 rows;
    /// - 64 KiB of one row, as it is held once read: a row is held whole
    ///   as its cells, so the longest row decides how much is held at once;
    /// - 16 384 cells of one row, the most columns a spreadsheet holds: an
    ///   empty cell is a byte of the file and a string in memory, so a row
    ///   of delimiters alone is many times larger read than written;
    /// - 1 048 576 cells of the whole file, a spreadsheet's rows: an empty
    ///   cell is held as a string of a few dozen bytes, so a file of
    ///   delimiters alone is held in a few tens of megabytes at most;
    /// - 16 KiB of one cell.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 16 * 1024 * 1024,
            rows: 100_000,
            row_bytes: 64 * 1024,
            cells: 16 * 1024,
            file_cells: 1024 * 1024,
            cell_bytes: 16 * 1024,
        }
    }

    /// The same limits, reading at most `bytes` of a file, counted before
    /// they are decoded.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading at most `rows` rows.
    #[must_use]
    pub const fn rows(mut self, rows: usize) -> Self {
        self.rows = rows;
        self
    }

    /// The same limits, reading at most `bytes` of one row as it is read:
    /// each character counts its bytes of UTF-8, a line end inside a quoted
    /// cell included, a doubled quote counts as the one quote it says, and
    /// the line end that ends the row, `\n` or `\r\n`, counts nothing.
    #[must_use]
    pub const fn row_bytes(mut self, bytes: usize) -> Self {
        self.row_bytes = bytes;
        self
    }

    /// The same limits, reading at most `cells` cells of one row.
    #[must_use]
    pub const fn cells(mut self, cells: usize) -> Self {
        self.cells = cells;
        self
    }

    /// The same limits, reading at most `cells` cells of the whole file.
    #[must_use]
    pub const fn file_cells(mut self, cells: usize) -> Self {
        self.file_cells = cells;
        self
    }

    /// The same limits, reading at most `bytes` of one cell, its quotes
    /// left out.
    #[must_use]
    pub const fn cell_bytes(mut self, bytes: usize) -> Self {
        self.cell_bytes = bytes;
        self
    }

    /// The most bytes of a file that are read.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most rows that are read.
    #[must_use]
    pub const fn most_rows(self) -> usize {
        self.rows
    }

    /// The most bytes of one row that are read.
    #[must_use]
    pub const fn most_row_bytes(self) -> usize {
        self.row_bytes
    }

    /// The most cells of one row that are read.
    #[must_use]
    pub const fn most_cells(self) -> usize {
        self.cells
    }

    /// The most cells of the whole file that are read.
    #[must_use]
    pub const fn most_file_cells(self) -> usize {
        self.file_cells
    }

    /// The most bytes of one cell that are read.
    #[must_use]
    pub const fn most_cell_bytes(self) -> usize {
        self.cell_bytes
    }
}

/// [`Limits::new`].
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_limit_is_set_by_its_name_and_answered_by_most() {
        let limits = Limits::new()
            .bytes(1)
            .rows(2)
            .row_bytes(3)
            .cells(5)
            .file_cells(6)
            .cell_bytes(4);
        assert_eq!(limits.most_file_cells(), 6);
        assert_eq!(
            (
                limits.most_bytes(),
                limits.most_rows(),
                limits.most_row_bytes(),
                limits.most_cells(),
                limits.most_cell_bytes()
            ),
            (1, 2, 3, 5, 4)
        );
        let default = Limits::default();
        assert_eq!(default, Limits::new());
        assert_eq!(default.most_file_cells(), 1_048_576);
        assert_eq!(
            (
                default.most_bytes(),
                default.most_rows(),
                default.most_row_bytes(),
                default.most_cells(),
                default.most_cell_bytes()
            ),
            (16 * 1024 * 1024, 100_000, 65_536, 16_384, 16_384)
        );
    }
}
