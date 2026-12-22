//! The values of an edited text, those in one array or object kept in the
//! order they are written.
//!
//! The members of an object, or the elements of an array, are a treap: a
//! binary tree in the order they are written, in which none weighs more than
//! the one above it. Each weighs a number that has nothing to do with its
//! place, so however a text or its edits are laid out, the tree is about as
//! many levels deep as the logarithm of what it holds. Each knows what it and
//! those below it come to, its [`Total`], so the one at an index and the
//! bytes before one are found in as many steps.
//!
//! No step makes a call for each level, so no text overflows the stack, and
//! none takes more steps than there are values, so none goes on for ever
//! even where the links are wrong.

use std::cmp::Ordering;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use super::extent::Extent;
use super::node::{Node, What};

/// One of the two directions in an array or object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Before,
    After,
}

impl Side {
    const fn other(self) -> Self {
        match self {
            Self::Before => Self::After,
            Self::After => Self::Before,
        }
    }
}

/// Where a value is among those of its array or object.
#[derive(Debug, Clone, Copy)]
pub(super) struct Links {
    /// The array or object it is in. The document's own value has none.
    holder: Option<usize>,
    /// The one above it in the tree. The topmost has none.
    up: Option<usize>,
    /// The topmost of those below it that are before it.
    before: Option<usize>,
    /// The topmost of those below it that are after it.
    after: Option<usize>,
    /// What it and those below it come to.
    total: Total,
}

impl Links {
    /// Those of a value that is in nothing.
    pub(super) const NONE: Self = Self {
        holder: None,
        up: None,
        before: None,
        after: None,
        total: Total::NONE,
    };
}

/// What some values next to each other, and everything in them, come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Total {
    pub(super) extent: Extent,
    /// How many there are, those in them not counted.
    pub(super) count: usize,
    /// Whether one, or one in them, has a key.
    pub(super) keyed: bool,
    /// Whether one, or one in them, follows a comma with no line end
    /// between.
    pub(super) inline: bool,
}

impl Total {
    /// What no value comes to.
    const NONE: Self = Self {
        extent: Extent::NONE,
        count: 0,
        keyed: false,
        inline: false,
    };

    /// What these and `next` after them come to.
    fn then(self, next: Self) -> Self {
        Self {
            extent: self.extent.then(next.extent),
            count: self.count.saturating_add(next.count),
            keyed: self.keyed || next.keyed,
            inline: self.inline || next.inline,
        }
    }
}

/// What a value weighs in its tree, by its place in the list alone.
fn weight(at: usize) -> u64 {
    BuildHasherDefault::<DefaultHasher>::default().hash_one(at)
}

/// Every value of an edited text, each named by its place in the list. One
/// that is taken out of the text keeps its place, and nothing names it.
#[derive(Default)]
pub(super) struct Nodes {
    list: Vec<Node>,
    /// How often a value was looked at: the work the edits took.
    #[cfg(test)]
    pub(super) looked: AtomicUsize,
}

impl Nodes {
    /// How many there are.
    pub(super) fn len(&self) -> usize {
        self.list.len()
    }

    /// As many steps as there are values: no walk through the links takes
    /// more.
    fn steps(&self) -> std::ops::Range<usize> {
        0..self.list.len()
    }

    /// Puts `node` after the others.
    pub(super) fn push(&mut self, node: Node) {
        self.list.push(node);
    }

    /// The value at `at`. Every name is that of one, so a `null` in no
    /// bytes stands for none.
    pub(super) fn get(&self, at: usize) -> &Node {
        #[cfg(test)]
        self.looked.fetch_add(1, Relaxed);
        self.list.get(at).unwrap_or(Node::NONE)
    }

    /// Changes the value at `at`.
    pub(super) fn with(&mut self, at: usize, change: impl FnOnce(&mut Node)) {
        if let Some(node) = self.list.get_mut(at) {
            change(node);
        }
    }

    /// The array or object the value at `at` is in.
    pub(super) fn holder(&self, at: usize) -> Option<usize> {
        self.get(at).links.holder
    }

    /// The topmost value in the array or object at `holder`.
    fn top(&self, holder: usize) -> Option<usize> {
        match &self.get(holder).what {
            What::Holder(holder) => holder.top,
            What::Word(_) | What::String(_) => None,
        }
    }

    /// The topmost of those below `at` on `side` of it.
    fn down(&self, at: usize, side: Side) -> Option<usize> {
        let links = &self.get(at).links;
        match side {
            Side::Before => links.before,
            Side::After => links.after,
        }
    }

    /// What those in the tree under `top` come to.
    fn total(&self, top: Option<usize>) -> Total {
        top.map_or(Total::NONE, |top| self.get(top).links.total)
    }

    /// What the values in the array or object at `holder` come to.
    pub(super) fn within(&self, holder: usize) -> Total {
        self.total(self.top(holder))
    }

    /// What the value at `at` comes to by itself, without what it has.
    fn itself(&self, at: usize) -> Total {
        let node = self.get(at);
        Total {
            extent: node.gap.extent.then(node.opening),
            count: 1,
            keyed: node.key.is_some(),
            inline: !node.first && node.gap.extent.end.is_none(),
        }
    }

    /// What the value at `at` and everything in it come to, with the space
    /// and the comma around it.
    pub(super) fn whole(&self, at: usize) -> Total {
        let (itself, within) = (self.itself(at), self.within(at));
        let node = self.get(at);
        let extent = itself.extent.then(within.extent).then(node.closing());
        Total {
            extent: extent.then(node.tail),
            count: 1,
            keyed: itself.keyed || within.keyed,
            inline: itself.inline || within.inline,
        }
    }

    /// The text before the value at `at`, and before the space it follows.
    pub(super) fn ahead(&self, at: usize) -> Extent {
        let mut at = at;
        let mut ahead = self.total(self.down(at, Side::Before)).extent;
        for _ in self.steps() {
            let links = &self.get(at).links;
            let before = if let Some(up) = links.up {
                let after = self.down(up, Side::After) == Some(at);
                at = up;
                if !after {
                    continue;
                }
                self.whole(up).extent
            } else if let Some(holder) = links.holder {
                at = holder;
                self.itself(holder).extent
            } else {
                break;
            };
            let first = self.total(self.down(at, Side::Before)).extent;
            ahead = first.then(before).then(ahead);
        }
        ahead
    }

    /// The first or last of those in the tree under `top`.
    fn outermost(&self, top: usize, side: Side) -> usize {
        std::iter::successors(Some(top), |at| self.down(*at, side))
            .take(self.list.len())
            .last()
            .unwrap_or(top)
    }

    /// The first value in the array or object at `holder`.
    pub(super) fn first(&self, holder: usize) -> Option<usize> {
        Some(self.outermost(self.top(holder)?, Side::Before))
    }

    /// The value next to the one at `at`, on `side` of it.
    pub(super) fn beside(&self, at: usize, side: Side) -> Option<usize> {
        if let Some(down) = self.down(at, side) {
            return Some(self.outermost(down, side.other()));
        }
        let ups = std::iter::successors(Some(at), |at| self.get(*at).links.up);
        let ups = ups.take(self.list.len());
        let mut below = ups.clone();
        ups.skip(1)
            .find(|up| self.down(*up, side.other()) == below.next())
    }

    /// The value at `index` of the array or object at `holder`.
    pub(super) fn nth(&self, holder: usize, index: usize) -> Option<usize> {
        let before = |at: usize| self.total(self.down(at, Side::Before)).count;
        let step = |&(at, index): &(usize, usize)| match index.cmp(&before(at)) {
            Ordering::Less => Some((self.down(at, Side::Before)?, index)),
            Ordering::Equal => None,
            Ordering::Greater => {
                let index = index.saturating_sub(before(at)).saturating_sub(1);
                Some((self.down(at, Side::After)?, index))
            }
        };
        // The walk ends where the value is, or where there is none to go to.
        let walk = std::iter::successors(Some((self.top(holder)?, index)), step);
        let (at, index) = walk.take(self.list.len()).last()?;
        (index == before(at)).then_some(at)
    }

    /// How many members of the object at `holder`, whose keys are in order,
    /// have a key before `key`, which none has.
    pub(super) fn rank(&self, holder: usize, key: &str) -> usize {
        let mut rank = 0_usize;
        let mut next = self.top(holder);
        for _ in self.steps() {
            let Some(at) = next else {
                break;
            };
            next = match self.get(at).name().cmp(&Some(key)) {
                Ordering::Less => {
                    let before = self.total(self.down(at, Side::Before)).count;
                    rank = rank.saturating_add(before).saturating_add(1);
                    self.down(at, Side::After)
                }
                Ordering::Equal | Ordering::Greater => self.down(at, Side::Before),
            };
        }
        rank
    }

    /// The first value in the one at `holder`, at any depth and in the order
    /// they are written, that by itself `has` what is looked for.
    pub(super) fn seek(&self, holder: usize, has: impl Fn(&Total) -> bool) -> Option<usize> {
        let below = |top: Option<usize>| top.filter(|top| has(&self.get(*top).links.total));
        let step = |&at: &usize| {
            if let Some(before) = below(self.down(at, Side::Before)) {
                Some(before)
            } else if has(&self.itself(at)) {
                None
            } else if let Some(within) = below(self.top(at)) {
                Some(within)
            } else {
                self.down(at, Side::After)
            }
        };
        // The walk goes only where what is looked for is, below or after, so
        // it ends at the value that has it.
        let walk = std::iter::successors(below(self.top(holder)), step);
        walk.take(self.list.len()).last()
    }

    /// Hangs `down` below `at` on `side` of it.
    fn hang(&mut self, at: usize, side: Side, down: Option<usize>) {
        self.with(at, |node| match side {
            Side::Before => node.links.before = down,
            Side::After => node.links.after = down,
        });
        if let Some(down) = down {
            self.with(down, |node| node.links.up = Some(at));
        }
    }

    /// Puts `new` where the value at `old` hangs in its tree.
    fn replace(&mut self, old: usize, new: Option<usize>) {
        let Links { holder, up, .. } = self.get(old).links;
        if let Some(up) = up {
            let before = self.down(up, Side::Before) == Some(old);
            let side = if before { Side::Before } else { Side::After };
            self.hang(up, side, new);
        } else {
            if let Some(holder) = holder {
                self.with(holder, |node| node.hold(|held| held.top = new));
            }
            if let Some(new) = new {
                self.with(new, |node| node.links.up = None);
            }
        }
    }

    /// Puts the value at `at` above the one it hangs below, which keeps
    /// every one in its place in the order.
    fn lift(&mut self, at: usize, up: usize) {
        let before = self.down(up, Side::Before) == Some(at);
        let side = if before { Side::Before } else { Side::After };
        self.replace(up, Some(at));
        self.hang(up, side, self.down(at, side.other()));
        self.hang(at, side.other(), Some(up));
        self.refresh(up);
    }

    /// Counts again what the value at `at` and those below it come to.
    fn refresh(&mut self, at: usize) {
        let before = self.total(self.down(at, Side::Before));
        let after = self.total(self.down(at, Side::After));
        let total = before.then(self.whole(at)).then(after);
        self.with(at, |node| node.links.total = total);
    }

    /// Counts again what holds the value at `at`, which has changed: every
    /// one above it, and every array and object it is in.
    pub(super) fn changed(&mut self, at: usize) {
        let mut next = Some(at);
        for _ in self.steps() {
            let Some(at) = next else {
                break;
            };
            self.refresh(at);
            let links = &self.get(at).links;
            next = links.up.or(links.holder);
        }
    }

    /// Puts the value at `new` in the array or object at `holder`, after the
    /// one at `previous`, or first.
    pub(super) fn insert(&mut self, holder: usize, previous: Option<usize>, new: usize) {
        self.with(new, |node| node.links.holder = Some(holder));
        let after = previous.map(|previous| (previous, self.down(previous, Side::After)));
        let place = match after {
            Some((previous, None)) => Some((previous, Side::After)),
            Some((_, Some(top))) => Some((self.outermost(top, Side::Before), Side::Before)),
            None => self.first(holder).map(|first| (first, Side::Before)),
        };
        if let Some((at, side)) = place {
            self.hang(at, side, Some(new));
        } else {
            self.with(holder, |node| node.hold(|held| held.top = Some(new)));
        }
        for _ in self.steps() {
            let up = self.get(new).links.up;
            let Some(up) = up.filter(|up| weight(new).cmp(&weight(*up)).is_gt()) else {
                break;
            };
            self.lift(new, up);
        }
        self.changed(new);
    }

    /// Takes the value at `at` out of its array or object.
    pub(super) fn remove(&mut self, at: usize) {
        for _ in self.steps() {
            let (before, after) = (self.down(at, Side::Before), self.down(at, Side::After));
            // The heavier goes above the other, which stays below this one.
            let Some(down) = before.into_iter().chain(after).max_by_key(|at| weight(*at)) else {
                break;
            };
            self.lift(down, at);
        }
        self.replace(at, None);
        let links = &self.get(at).links;
        if let Some(above) = links.up.or(links.holder) {
            self.changed(above);
        }
    }
}

#[cfg(test)]
mod tests;
