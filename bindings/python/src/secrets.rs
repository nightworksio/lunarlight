//! The secrets a package hands beside a request: Python's `Secret` is a
//! value of its own package, which no handle of this module's stands for,
//! so its value crosses as text in a list beside the request, whose JSON
//! names it by its place, and is held as the bridge's secret handle from
//! there. No credential is written into JSON.
//!
//! The list is the copy of each value this module made reading it from
//! Python, and each handle takes its text's own bytes and wipes them when
//! it is dropped: a credential is left in no memory the allocator hands
//! out again.

pub(crate) use lunarlight_bridge::secret::{held, lent};
