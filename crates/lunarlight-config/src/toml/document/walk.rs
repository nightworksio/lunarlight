//! Where a path leads in a document, what a node holds and is called,
//! and which bytes go with it when it is taken out.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use super::{Document, MOST_DEPTH, Node, Shape, Table, Walk, scalar};
use crate::toml::Value;

impl Document {
    /// The node at `index`, which every index this document hands out is.
    fn node(&self, index: usize) -> Option<&Node> {
        self.nodes.get(index)
    }

    /// The table at `index`, where it is one.
    pub(in crate::toml) fn table(&self, index: usize) -> Option<&Table> {
        self.node(index)?.shape.table()
    }

    /// What `path` names: each step a key of a table, or an index of an
    /// array or of an array of tables, in decimal digits from 0 without a
    /// leading zero.
    pub(in crate::toml) fn walk(&self, path: &[&str]) -> Walk {
        let mut at = 0;
        for (depth, step) in path.iter().enumerate() {
            let shape = self.node(at).map(|held| &held.shape);
            at = match shape {
                Some(Shape::Table(table)) => match table.keys.get(*step) {
                    Some(&child) => child,
                    None => return Walk::Missing { table: at, depth },
                },
                Some(Shape::Tables(items) | Shape::Array(items)) => match index(step) {
                    Some(index) => match items.get(index) {
                        Some(&item) => item,
                        None => {
                            return Walk::Blocked {
                                node: at,
                                mismatch: false,
                            };
                        }
                    },
                    None => {
                        return Walk::Blocked {
                            node: at,
                            mismatch: true,
                        };
                    }
                },
                _ => {
                    return Walk::Blocked {
                        node: at,
                        mismatch: true,
                    };
                }
            };
        }
        Walk::Found(at)
    }

    /// The members of the table `index`, in the order the file names them.
    pub(in crate::toml) fn members(&self, index: usize) -> Vec<usize> {
        let mut members: Vec<usize> = self
            .table(index)
            .map(|table| table.keys.values().copied().collect())
            .unwrap_or_default();
        members.sort_unstable();
        members
    }

    /// The value the node `index` of `text` holds, where it is one this
    /// crate reads: a string, a boolean, an integer within 64 bits, an
    /// array of them, or a table of them, its keys in the order the file
    /// names them; an array of tables is a list of its items. Nothing where
    /// it holds a value of another type anywhere within it, or where its
    /// tables and arrays nest more than [`MOST_DEPTH`] deep: a value is
    /// held, and dropped, as deep as it nests, and a header may name a
    /// table as many keys deep as the file has bytes.
    pub(in crate::toml) fn value_of(&self, text: &str, index: usize) -> Option<Value> {
        self.value_within(text, index, 0)
    }

    /// The value of the node `index`, as [`value_of`](Self::value_of)
    /// reads it, within `depth` tables and arrays.
    fn value_within(&self, text: &str, index: usize, depth: usize) -> Option<Value> {
        let node = self.node(index)?;
        let deeper = depth.checked_add(1).filter(|&deeper| deeper <= MOST_DEPTH);
        match &node.shape {
            Shape::Scalar(kind) => {
                let written = text.get(node.value.clone()).unwrap_or_default();
                scalar(*kind, written)
            }
            Shape::Array(items) | Shape::Tables(items) => {
                let deeper = deeper?;
                items
                    .iter()
                    .map(|&item| self.value_within(text, item, deeper))
                    .collect::<Option<Vec<Value>>>()
                    .map(Value::List)
            }
            Shape::Table(_) => {
                let deeper = deeper?;
                self.members(index)
                    .into_iter()
                    .map(|member| {
                        let key = self.node(member)?.key.clone();
                        Some((key, self.value_within(text, member, deeper)?))
                    })
                    .collect::<Option<Vec<(String, Value)>>>()
                    .map(Value::Table)
            }
        }
    }

    /// The key path of the node `index`, from the file's own table.
    pub(in crate::toml) fn path_of(&self, index: usize) -> Vec<String> {
        let mut steps = Vec::new();
        let mut at = self.node(index);
        while let Some(node) = at.filter(|node| node.parent.is_some()) {
            steps.push(node.key.clone());
            at = node.parent.and_then(|parent| self.node(parent));
        }
        steps.reverse();
        steps
    }

    /// The keys a header names the node `index` by: its key path without
    /// the index of an item of an array of tables, which a header names by
    /// where it is written.
    pub(in crate::toml) fn header_path(&self, index: usize) -> Vec<String> {
        let mut steps = Vec::new();
        let mut at = self.node(index);
        while let Some(node) = at {
            let Some(parent) = node.parent.and_then(|parent| self.node(parent)) else {
                break;
            };
            if !matches!(parent.shape, Shape::Tables(_)) {
                steps.push(node.key.clone());
            }
            at = Some(parent);
        }
        steps.reverse();
        steps
    }

    /// The keys from the table `owner` down to the table `index` within it.
    pub(in crate::toml) fn keys_from(&self, owner: usize, index: usize) -> Vec<String> {
        let mut steps = Vec::new();
        let below = |at: usize| {
            Some(at)
                .filter(|&at| at != owner)
                .and_then(|at| self.node(at))
        };
        let mut at = below(index);
        while let Some(node) = at {
            steps.push(node.key.clone());
            at = node.parent.and_then(below);
        }
        steps.reverse();
        steps
    }

    /// Whether the node `index` is within the node `ancestor`, or is it.
    fn within(&self, index: usize, ancestor: usize) -> bool {
        let mut at = Some(index);
        while let Some(node) = at {
            if node == ancestor {
                return true;
            }
            at = self.node(node).and_then(|held| held.parent);
        }
        false
    }

    /// Where a header written for a table within the table `index`, a
    /// header's, an item or one only named on the way, goes: after the
    /// last line of the run of sections from its own, or from the first of
    /// its tables', on, each of them a section of a table within it. A
    /// header written there opens a table within the same item of every
    /// array of tables on its way.
    pub(in crate::toml) fn region_end(&self, index: usize) -> usize {
        let mut sections = self
            .sections
            .iter()
            .skip_while(|&&section| !self.within(section, index))
            .take_while(|&&section| self.within(section, index));
        let first = sections.next();
        sections
            .last()
            .or(first)
            .and_then(|&section| self.table(section))
            .map_or(self.start, |table| table.last)
    }

    /// The bytes of every section of a table within the table `index`, a
    /// header's or an item, its own among them: each run of them the file
    /// writes one after another, from the first header's line to the last
    /// line that writes in the last, with the comments and the blank lines
    /// between them. In the order the file writes them.
    pub(in crate::toml) fn runs(&self, index: usize) -> Vec<Range<usize>> {
        let mut runs: Vec<Range<usize>> = Vec::new();
        let mut open = false;
        for &section in &self.sections {
            let inside = self.within(section, index);
            let table = self.table(section).filter(|_| inside);
            match (table, runs.last_mut()) {
                (Some(table), Some(run)) if open => run.end = table.last,
                (Some(table), _) => {
                    runs.push(table.header.unwrap_or(table.last)..table.last);
                    open = true;
                }
                (None, _) => open = false,
            }
        }
        runs
    }

    /// Every value set in the file that is no table and no item of an
    /// array, in the order the file sets them: its key path, and its value
    /// where it is one this crate reads.
    pub(in crate::toml) fn settings<'d>(
        &'d self,
        text: &'d str,
    ) -> impl Iterator<Item = (Vec<String>, Option<Value>)> + 'd {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| {
                let leaf = matches!(node.shape, Shape::Scalar(_) | Shape::Array(_));
                let item = node
                    .parent
                    .and_then(|parent| self.node(parent))
                    .is_some_and(|parent| matches!(parent.shape, Shape::Array(_)));
                leaf && !item
            })
            .map(|(index, _)| (self.path_of(index), self.value_of(text, index)))
    }

    /// The bytes taking out the nodes `indices` takes out: a setting's lines,
    /// a member of an array or an inline table with what parts it from the
    /// next, or from the one before where it is the last, and a table's
    /// section with every line and section of what it holds. In order, and
    /// none touching another.
    ///
    /// The nodes `indices` are taken out together, so that the members of
    /// one array or inline table taken all at once leave its brackets with
    /// what was between them gone.
    pub(in crate::toml) fn removal(&self, indices: &[usize]) -> Vec<Range<usize>> {
        let mut ranges = Vec::new();
        let mut members: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        let held = |at: &usize| self.node(*at);
        let mut stack: Vec<&Node> = indices.iter().filter_map(held).collect();
        while let Some(node) = stack.pop() {
            if let Some(line) = &node.line {
                ranges.push(line.clone());
                continue;
            }
            if let Some((container, member)) = node.member {
                members.entry(container).or_default().insert(member);
                continue;
            }
            // What is left is a table or an array: a value is set on a
            // line or is a member.
            if let Some(table) = node.shape.table() {
                ranges.extend(table.header.map(|header| header..table.last));
                stack.extend(table.keys.values().filter_map(held));
            }
            if let Shape::Tables(items) | Shape::Array(items) = &node.shape {
                stack.extend(items.iter().filter_map(held));
            }
        }
        for (container, taken) in members {
            let container = self.node(container);
            ranges.extend(
                container
                    .map(|node| node.taken_members(&taken))
                    .unwrap_or_default(),
            );
        }
        merged(ranges)
    }
}

impl Node {
    /// The bytes taking out the members `taken` of this array or inline
    /// table takes out: each with what parts it from the next member that
    /// stays, or from the one before where none after stays, and all
    /// within the brackets where none stays.
    pub(super) fn taken_members(&self, taken: &BTreeSet<usize>) -> Vec<Range<usize>> {
        let mut staying: Vec<usize> = (0..self.members.len()).collect();
        let mut ranges = Vec::new();
        for &member in taken.iter().rev() {
            let Some(at) = staying.iter().position(|&held| held == member) else {
                continue;
            };
            let span = |index: usize| self.members.get(index).cloned().unwrap_or_default();
            let next = staying.get(at.saturating_add(1)).copied();
            let before = at.checked_sub(1).and_then(|at| staying.get(at)).copied();
            ranges.push(match (next, before) {
                (Some(next), _) => span(member).start..span(next).start,
                (None, Some(before)) => span(before).end..span(member).end,
                (None, None) => {
                    self.value.start.saturating_add(1)..self.value.end.saturating_sub(1)
                }
            });
            staying.remove(at);
        }
        ranges
    }
}

/// `ranges` in order, those that overlap or touch made one.
pub(super) fn merged(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| range.start);
    let mut out: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match out.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => out.push(range),
        }
    }
    out
}

/// The index a step names: decimal digits, without a leading zero.
pub(super) fn index(step: &str) -> Option<usize> {
    let digits = !step.is_empty() && step.bytes().all(|byte| byte.is_ascii_digit());
    let leading = step.len() > 1 && step.starts_with('0');
    (digits && !leading).then(|| step.parse().ok()).flatten()
}
