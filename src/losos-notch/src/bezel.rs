//! The black frame over a display, in a picture of a laptop.

use std::ops::Range;

use crate::picture::Picture;

pub struct Bezel {
    /// The columns from one end of it to the other.
    columns: Range<usize>,
    /// How far down the black goes, for each column of the picture.
    depths: Vec<usize>,
    /// How tall it is over most of the display.
    height: usize,
    /// The columns of the lit display under it.
    display: Range<usize>,
}

impl Bezel {
    /// The first long black line from the top, if what is under most of it
    /// is lit at the same depth, as a display seen from the front is.
    pub fn over_display(picture: &Picture) -> Option<Self> {
        let wide = picture.wide();
        let (top, columns) = (0..picture.tall()).find_map(|row| {
            let longest = Self::runs(picture.row(row)).max_by_key(Range::len)?;
            (longest.len() * 4 > wide).then_some((row, longest))
        })?;
        let depths: Vec<_> = (0..wide).map(|column| picture.depth(top, column)).collect();
        let height = Self::common(&depths, &columns)?;
        let display = Self::display(picture, top + height + 2, &columns);
        (!display.is_empty()).then_some(Self {
            columns,
            depths,
            height,
            display,
        })
    }

    /// The stretches of black in a row.
    fn runs(row: &[bool]) -> impl DoubleEndedIterator<Item = Range<usize>> {
        let mut runs: Vec<Range<usize>> = Vec::new();
        for (column, _) in row.iter().enumerate().filter(|(_, dark)| **dark) {
            match runs.last_mut() {
                Some(run) if run.end == column => run.end += 1,
                _ => runs.push(column..column + 1),
            }
        }
        runs.into_iter()
    }

    /// The depth that at least half of the columns share, without the
    /// rounded corners.
    fn common(depths: &[usize], columns: &Range<usize>) -> Option<usize> {
        let corner = columns.len() * 6 / 100;
        let inner = &depths[columns.start + corner..columns.end - corner];
        let about = |depth: usize, off: usize| {
            let near = inner.iter().filter(|other| other.abs_diff(depth) <= off);
            near.count()
        };
        let thin = (0..columns.len() * 12 / 100).rev();
        let height = thin.max_by_key(|depth| about(*depth, 1))?;
        (about(height, 2) * 2 >= inner.len()).then_some(height)
    }

    /// The lit columns between the frame's sides, in the rows from `row`.
    fn display(picture: &Picture, row: usize, columns: &Range<usize>) -> Range<usize> {
        let (start, end, wide) = (columns.start, columns.end, columns.len());
        let part = |percent: usize| wide * percent / 100;
        let rows = row..(row + part(2).max(4)).min(picture.tall());
        let left = rows.clone().filter_map(|row| {
            let mut runs = Self::runs(picture.row(row));
            runs.find(|run| {
                run.start <= start + part(3)
                    && run.end + part(1) > start
                    && run.end < start + part(20)
            })
        });
        let right = rows.filter_map(|row| {
            let mut runs = Self::runs(picture.row(row)).rev();
            runs.find(|run| run.end + part(3) >= end && run.start + part(20) > end)
        });
        let left = left.map(|run| run.end).min().unwrap_or(start);
        let right = right.map(|run| run.start).max().unwrap_or(end);
        left..right
    }

    pub fn display_columns(&self) -> Range<usize> {
        self.display.clone()
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// How deep the black is in a column. Beyond the picture, not at all.
    pub fn depth(&self, column: usize) -> usize {
        self.depths.get(column).copied().unwrap_or_default()
    }

    /// Whether the black is clearly deeper in a column than elsewhere.
    pub fn is_deep(&self, column: usize) -> bool {
        let more = (self.columns.len() * 6 / 1000).max(3);
        self.depth(column) > self.height + more
    }
}
