//! Where a person was in a list, for one that is made anew.

use super::{Changed, List, MOST_DRAWN, MOST_HEIGHT, heir};
use crate::View;

/// Where a person was in a list, to come back to in one that is made anew,
/// as after the page was left and returned to. [`List::mark`] reads it and
/// [`List::resume`] is given it.
///
/// It is small enough to keep beside an entry of a browser's history: it
/// names the rows that were in view and no other but the active one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Mark {
    /// The key of the active row, where one was. It need not have been in
    /// view.
    pub active: Option<String>,
    /// The place that row had, and nought where none was active.
    pub at: usize,
    /// The place of the first row that was in view.
    pub first: usize,
    /// How far that row was scrolled past the top of the view.
    pub into: u32,
    /// The key and the height of each row that was in view, in their order.
    /// By their heights they stand as they stood before any is measured
    /// again, and near the end of a list there is room below them for that.
    pub rows: Vec<(String, u32)>,
}

impl List {
    /// Where the person is, while `view` is what is seen of the list.
    #[must_use]
    pub fn mark(&self, view: &View) -> Mark {
        let first = self.heights.at(view.top);
        let seen = u64::from(view.height).saturating_sub(1);
        let last = self.heights.at(view.top.saturating_add(seen));
        let many = last.saturating_sub(first).saturating_add(1).min(MOST_DRAWN);
        let rows = self.keys.iter().enumerate().skip(first).take(many);
        let into = view.top.saturating_sub(self.heights.before(first));
        Mark {
            active: self.active().map(str::to_owned),
            at: self.active.unwrap_or(0),
            first,
            into: u32::try_from(into).unwrap_or(u32::MAX),
            rows: rows
                .map(|(at, key)| {
                    let height = u32::try_from(self.heights.of(at));
                    (key.clone(), height.unwrap_or(MOST_HEIGHT))
                })
                .collect(),
        }
    }

    /// Comes back to `mark` in this list, of which `height` is seen: the row
    /// that was active is so again, and where it was in view it stands where
    /// it stood in it. Where it was not, the first row that was in view does.
    /// The answer's `top` is where the list is to be scrolled to before it is
    /// drawn, and no row needs to be measured first.
    ///
    /// Where the row is gone, or filtered out, the next after it that was in
    /// view takes its place, or else the nearest before it, as in
    /// [`change`](Self::change); and where none of those is there, the row
    /// that is now where it was in the list, or the last. In a view too low
    /// for the place it stood at, the row is at the end of it.
    ///
    /// The rows are to be in the list by then: one that has none yet answers
    /// that it is `emptied`, and the mark is to be given again once it has.
    pub fn resume(&mut self, mark: &Mark, height: u32) -> Changed {
        for (key, height) in &mark.rows {
            self.measure(key, *height);
        }
        self.settle();
        self.active = None;
        let active = mark.active.as_ref();
        let Some(last) = self.keys.len().checked_sub(1) else {
            return Changed {
                top: 0,
                moved: None,
                emptied: active.is_some(),
            };
        };
        let keys: Vec<String> = mark.rows.iter().map(|(key, _)| key.clone()).collect();
        let within = active.and_then(|active| keys.iter().position(|key| key == active));
        let held = within.unwrap_or(0);
        let there = heir(&keys, held, |key| self.place(key));
        let (at, itself) = there.unwrap_or((mark.first.saturating_add(held).min(last), false));

        // How far down the view the row stood, or how far past its top.
        let above = mark.rows.iter().take(held);
        let above = above.fold(0, |sum: u64, (_, height)| {
            sum.saturating_add(u64::from(*height))
        });
        let into = u64::from(mark.into);
        let height = u64::from(height);
        let mut down = above.saturating_sub(into);
        if down >= height {
            down = height.saturating_sub(self.heights.of(at));
        }
        // Another row in its place is seen from its own top.
        let hidden = if itself {
            into.saturating_sub(above)
        } else {
            0
        };
        let top = self.heights.before(at).saturating_add(hidden);
        let most = self.height().saturating_sub(height);

        let mut moved = None;
        if let Some(key) = active {
            let (to, same) = match (within, self.place(key)) {
                (Some(_), _) => (at, itself),
                (None, Some(to)) => (to, true),
                (None, None) => (last.min(mark.at), false),
            };
            moved = self.activate(to).filter(|_| !same);
        }
        Changed {
            top: top.saturating_sub(down).min(most),
            moved,
            emptied: false,
        }
    }
}
