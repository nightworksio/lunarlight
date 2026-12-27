//! How long a holder has been silent, as a waiter counts it.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::{Fence, Record};

/// What a waiter saw of the claims that stand, and for how long it saw each
/// of them unchanged.
///
/// A holder no host can be asked after is judged by its silence: it renews
/// its claim well within the lifetime it wrote, so one whose claim a waiter
/// saw unchanged for that long is gone. The waiter counts only the time it
/// slept between two looks. No clock is read, so none that is set back or
/// forward, or differs from the holder's, makes a holder that lives look
/// gone, and a waiter whose machine slept finds the claim renewed at its
/// next look.
#[derive(Debug, Clone, Default)]
pub struct Watch(BTreeMap<Fence, (Record, Duration)>);

impl Watch {
    /// A watch that has seen nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sees `standing`, the claims there are, `slept` after the look before.
    /// One that changed in between was heard, and its silence starts again.
    pub fn look(&mut self, standing: &BTreeMap<Fence, Record>, slept: Duration) {
        let seen = std::mem::take(&mut self.0);
        self.0 = standing
            .iter()
            .map(|(fence, record)| {
                let silent = seen
                    .get(fence)
                    .filter(|(before, _)| before == record)
                    .map_or(Duration::ZERO, |(_, silent)| silent.saturating_add(slept));
                (*fence, (record.clone(), silent))
            })
            .collect();
    }

    /// Whether the claim under `fence` was silent for as long as its holder
    /// may be.
    #[must_use]
    pub fn is_silent(&self, fence: Fence) -> bool {
        self.0
            .get(&fence)
            .is_some_and(|(record, silent)| *silent >= record.lifetime())
    }
}
