//! What each edit does, planned on a tree by path.
//!
//! A [`Document`](crate::Document) and a [`Session`](crate::Session) make
//! the same edits, one on a text as it was read and one on a text as the
//! edits before left it. So what an edit does is said once, here, over what
//! the two have in common, a [`Tree`]: the document makes [`Edits`] of the
//! [`Change`](crate::plan::Change) it is given, and the session makes the
//! change itself.
//!
//! [`Edits`]: crate::Edits

use std::borrow::Cow;

use zeroize::Zeroizing;

use crate::document::Step;
use crate::new::New;
use crate::style::{Style, line};
use crate::{Error, Kind, Limits, Options, parse};

/// Text a change adds, wiped when it is let go of: it may be a credential
/// on its way into a file.
pub(crate) type Added = Zeroizing<String>;

/// A JSON text as a tree an edit is planned on.
///
/// Each value of it is named by an `At`. A question about a value of
/// another kind, such as a member of an array, is answered with nothing.
pub(crate) trait Tree {
    /// A value of the tree.
    type At: Copy + PartialEq;

    /// The document's own value.
    fn root(&self) -> Self::At;

    /// What the value is.
    fn sort(&self, at: Self::At) -> Sort;

    /// Whether the value at `at` says what the scalar `value` says, however it
    /// is written.
    fn says(&self, at: Self::At, value: &New<'_>) -> bool;

    /// How many bytes the value is.
    fn width(&self, at: Self::At) -> usize;

    /// How many bytes the key of a member is, with its quotes.
    fn key_width(&self, at: Self::At) -> usize;

    /// How many members or elements the value has.
    fn count(&self, at: Self::At) -> usize;

    /// The member or element at `index` of the value.
    fn child(&self, at: Self::At, index: usize) -> Option<Self::At>;

    /// Every member of the object that has `key`, in the order they are
    /// written.
    fn members(&self, at: Self::At, key: &str) -> Cow<'_, [Self::At]>;

    /// Where a member of `key`, which the object does not have, goes among
    /// its members: where it belongs when there are more than one and their
    /// keys are in order, and otherwise after the last.
    fn ordered(&self, at: Self::At, key: &str) -> usize;

    /// The space before a member or element, after the bracket or the comma
    /// before it.
    fn gap(&self, at: Self::At) -> &str;

    /// The space after a member or element, before the comma after it.
    fn after(&self, at: Self::At) -> &str;

    /// How the text writes what is between its values, and its strings.
    fn style(&self) -> Style<'_>;

    /// How many bytes the text is.
    fn size(&self) -> usize;

    /// The limits the text is read and edited within.
    fn limits(&self) -> Limits;

    /// The refusal for `kind` at `spot`.
    fn refuse(&self, kind: Kind, spot: Spot<Self::At>) -> Error;
}

/// What a value is, as far as a path and an edit ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sort {
    Object,
    Array,
    String,
    /// `null`, a bool or a number.
    Word,
}

/// A place in a text, by the value it is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spot<At> {
    /// Where the space before a member or element begins.
    Gap(At),
    /// Where a member or element starts: at its key, if it has one.
    Start(At),
    /// Just after the quote that opens a member's key.
    Key(At),
    /// Where a value starts.
    Value(At),
    /// Just after the quote or bracket that opens a value.
    Inside(At),
    /// Just after a value.
    End(At),
}

/// What an edit does to a text.
pub(crate) enum Change<At> {
    /// Nothing: the text says already what it was to say.
    None,
    /// Writes `text` in place of a value.
    Value { at: At, text: Added },
    /// Writes `text` between the quotes of a string.
    String { at: At, text: Added },
    /// Writes `text`, which says `name`, between the quotes of a member's
    /// key.
    Key { at: At, text: Added, name: Added },
    /// Adds a member to an object that has none, in place of the space it
    /// has: `gap` before the member, and `after` after it.
    Fill {
        object: At,
        gap: String,
        member: Member,
        after: String,
    },
    /// Adds a member before the one at `index` of an object that has some,
    /// or after the last, with a comma between it and its neighbour. `after`
    /// goes before that comma and `gap` after it.
    Insert {
        object: At,
        index: usize,
        gap: String,
        member: Member,
        after: String,
    },
    /// Takes out members or elements of `holder`, in the order they are
    /// written, each with one comma and the space between it and its
    /// neighbour.
    Remove { holder: At, children: Vec<At> },
}

/// A member to add, as it is to be written.
pub(crate) struct Member {
    /// What its key says.
    pub(crate) name: Added,
    /// Its key, with the quotes.
    pub(crate) key: Added,
    /// What is between the key and the value, the colon included.
    pub(crate) colon: String,
    pub(crate) value: Added,
}

impl Member {
    /// How many bytes it is.
    fn len(&self) -> usize {
        self.key
            .len()
            .saturating_add(self.colon.len())
            .saturating_add(self.value.len())
    }

    /// The member as it is written, onto `out`.
    pub(crate) fn onto(&self, out: &mut String) {
        out.push_str(&self.key);
        out.push_str(&self.colon);
        out.push_str(&self.value);
    }
}

/// What an edit of `tree` does.
pub(crate) type Planned<T> = Result<Change<<T as Tree>::At>, Error>;

/// As [`Document::set`](crate::Document::set).
pub(crate) fn set<T: Tree>(tree: &T, path: &[Step<'_>], value: &New<'_>) -> Planned<T> {
    let at = resolve(tree, path)?;
    check(tree, value, path.len(), at)?;
    if tree.says(at, value) {
        return Ok(Change::None);
    }
    let style = tree.style();
    let mut text = Added::default();
    if let (Sort::String, New::String(said)) = (tree.sort(at), value) {
        style.escape(said, &mut text);
        // What replaces the inside of a string leaves its two quotes.
        let old = tree.width(at).saturating_sub(2);
        bounded(tree, Spot::Inside(at), old, text.len())?;
        return Ok(Change::String { at, text });
    }
    // Only an array or object is laid out by the space before it.
    let lead = match value {
        New::Array(_) | New::Object(_) => lead(tree, &style, path, at),
        _ => "",
    };
    style.spell_within(value, lead, tree.limits().most_bytes(), &mut text);
    bounded(tree, Spot::Value(at), tree.width(at), text.len())?;
    Ok(Change::Value { at, text })
}

/// As [`Document::put`](crate::Document::put).
pub(crate) fn put<T: Tree>(tree: &T, path: &[Step<'_>], value: &New<'_>) -> Planned<T> {
    let mut at = tree.root();
    let mut rest = path.iter();
    let mut taken = 0_usize;
    while let Some(step) = rest.next() {
        match step_into(tree, at, *step) {
            Ok(next) => at = next,
            Err(Kind::NoPath) => {
                let missing = || tree.refuse(Kind::NoPath, Spot::Value(at));
                let Step::Key(key) = step else {
                    return Err(missing());
                };
                let keys: Option<Vec<&str>> = rest
                    .map(|step| match step {
                        Step::Key(key) => Some(*key),
                        Step::Index(_) => None,
                    })
                    .collect();
                let keys = keys.ok_or_else(missing)?;
                let around = taken.saturating_add(1).saturating_add(keys.len());
                check(tree, value, around, at)?;
                let index = tree.ordered(at, key);
                let lead = path.get(..taken).unwrap_or_default();
                let most = tree.limits().most_bytes();
                return add(tree, lead, at, index, key, |style, lead, out| {
                    style.chain(&keys, value, lead, most, out);
                });
            }
            Err(kind) => return Err(tree.refuse(kind, Spot::Value(at))),
        }
        taken = taken.saturating_add(1);
    }
    set(tree, path, value)
}

/// As [`Document::insert`](crate::Document::insert).
pub(crate) fn insert<T: Tree>(
    tree: &T,
    path: &[Step<'_>],
    key: &str,
    value: &New<'_>,
) -> Planned<T> {
    let object = object(tree, path, key)?;
    insert_into(tree, path, object, tree.ordered(object, key), key, value)
}

/// As [`Document::insert_at`](crate::Document::insert_at).
pub(crate) fn insert_at<T: Tree>(
    tree: &T,
    path: &[Step<'_>],
    index: usize,
    key: &str,
    value: &New<'_>,
) -> Planned<T> {
    let object = object(tree, path, key)?;
    if index > tree.count(object) {
        return Err(tree.refuse(Kind::NoPath, Spot::Value(object)));
    }
    insert_into(tree, path, object, index, key, value)
}

/// As [`Document::remove`](crate::Document::remove).
pub(crate) fn remove<T: Tree>(tree: &T, path: &[Step<'_>]) -> Planned<T> {
    let at = resolve(tree, path)?;
    let Some((last, around)) = path.split_last() else {
        return Err(tree.refuse(Kind::NoPath, Spot::Value(at)));
    };
    let holder = resolve(tree, around)?;
    let children = match last {
        Step::Key(key) => tree.members(holder, key).into_owned(),
        Step::Index(_) => vec![at],
    };
    Ok(Change::Remove { holder, children })
}

/// As [`Document::rename`](crate::Document::rename).
pub(crate) fn rename<T: Tree>(tree: &T, path: &[Step<'_>], key: &str) -> Planned<T> {
    let at = resolve(tree, path)?;
    let (old, around) = match path.split_last() {
        Some((Step::Key(old), around)) => (*old, around),
        Some((Step::Index(_), _)) => return Err(tree.refuse(Kind::Mismatch, Spot::Value(at))),
        None => return Err(tree.refuse(Kind::NoPath, Spot::Value(at))),
    };
    if old == key {
        return Ok(Change::None);
    }
    let object = resolve(tree, around)?;
    // A path names the last member of a key, so the first of its key is
    // another one where there are more.
    let twin = tree.members(object, old).first().copied();
    let twin = twin.filter(|twin| *twin != at);
    let taken = tree.members(object, key).first().copied();
    let refusals = [(taken, Kind::KeyExists), (twin, Kind::DuplicateKey)];
    let first = refusals
        .into_iter()
        .filter_map(|(member, kind)| Some(tree.refuse(kind, Spot::Start(member?))))
        .min_by_key(Error::at);
    if let Some(refusal) = first {
        return Err(refusal);
    }
    let mut text = Added::default();
    tree.style().escape(key, &mut text);
    let old = tree.key_width(at).saturating_sub(2);
    bounded(tree, Spot::Key(at), old, text.len())?;
    let name = Added::new(key.to_owned());
    Ok(Change::Key { at, text, name })
}

/// The value one `step` into `at`, or what is wrong with the step. Of two
/// members with one key, it is the last, as the readers that keep one do.
fn step_into<T: Tree>(tree: &T, at: T::At, step: Step<'_>) -> Result<T::At, Kind> {
    let found = match (step, tree.sort(at)) {
        (Step::Key(key), Sort::Object) => tree.members(at, key).last().copied(),
        (Step::Index(index), Sort::Array) => tree.child(at, index),
        _ => return Err(Kind::Mismatch),
    };
    found.ok_or(Kind::NoPath)
}

/// The value `path` names.
fn resolve<T: Tree>(tree: &T, path: &[Step<'_>]) -> Result<T::At, Error> {
    path.iter().try_fold(tree.root(), |at, step| {
        step_into(tree, at, *step).map_err(|kind| tree.refuse(kind, Spot::Value(at)))
    })
}

/// The object `path` names, which has no member of `key`.
fn object<T: Tree>(tree: &T, path: &[Step<'_>], key: &str) -> Result<T::At, Error> {
    let at = resolve(tree, path)?;
    if tree.sort(at) != Sort::Object {
        return Err(tree.refuse(Kind::Mismatch, Spot::Value(at)));
    }
    match tree.members(at, key).last() {
        Some(member) => Err(tree.refuse(Kind::KeyExists, Spot::Start(*member))),
        None => Ok(at),
    }
}

/// Adds a member of `key` and `value` at `index` of `object`, which `path`
/// names.
fn insert_into<T: Tree>(
    tree: &T,
    path: &[Step<'_>],
    object: T::At,
    index: usize,
    key: &str,
    value: &New<'_>,
) -> Planned<T> {
    check(tree, value, path.len().saturating_add(1), object)?;
    let most = tree.limits().most_bytes();
    add(tree, path, object, index, key, |style, lead, out| {
        style.spell_within(value, lead, most, out);
    })
}

/// Adds a member of `key` at `index` of `object`, which `path` names, whose
/// value `write` writes where the space before the member is the lead it is
/// given.
fn add<T: Tree>(
    tree: &T,
    path: &[Step<'_>],
    object: T::At,
    index: usize,
    key: &str,
    write: impl FnOnce(&Style<'_>, &str, &mut String),
) -> Planned<T> {
    let style = tree.style();
    let member = |lead: &str| {
        let mut value = Added::default();
        write(&style, lead, &mut value);
        Member {
            name: Added::new(key.to_owned()),
            key: Added::new(style.quote(key)),
            colon: style.colon.to_owned(),
            value,
        }
    };
    let count = tree.count(object);
    let last = tree.child(object, count.saturating_sub(1));
    let (Some(first), Some(last)) = (tree.child(object, 0), last) else {
        let lead = lead(tree, &style, path, object);
        let gap = style.inside(lead);
        let after = style.end(lead).into_owned();
        let member = member(&gap);
        let new = gap.len().saturating_add(member.len());
        // Of an object with no member, all but its two brackets is space.
        let old = tree.width(object).saturating_sub(2);
        bounded(
            tree,
            Spot::Inside(object),
            old,
            new.saturating_add(after.len()),
        )?;
        return Ok(Change::Fill {
            object,
            gap,
            member,
            after,
        });
    };
    let (after, gap) = separator(tree, &style, object, first, index);
    let (member, spot) = match tree.child(object, index) {
        None => (member(gap), Spot::End(last)),
        // The first member takes the space that is before the one it goes
        // before, which takes `gap`.
        Some(_) if index == 0 => (member(line(tree.gap(first))), Spot::Start(first)),
        Some(next) => (member(gap), Spot::Gap(next)),
    };
    let new = gap.len().saturating_add(member.len());
    // The last byte is the comma.
    let new = new.saturating_add(after.len()).saturating_add(1);
    bounded(tree, spot, 0, new)?;
    Ok(Change::Insert {
        object,
        index,
        gap: gap.to_owned(),
        member,
        after: after.to_owned(),
    })
}

/// The space after and before the comma nearest `index` among the members
/// of `object`, each from its last line on. Where there is no comma, there
/// is none after, and the space before is that after the opening bracket,
/// or, where that is on one line, what follows the document's first comma
/// on one line.
fn separator<'t, T: Tree>(
    tree: &'t T,
    style: &Style<'t>,
    object: T::At,
    first: T::At,
    index: usize,
) -> (&'t str, &'t str) {
    let most = tree.count(object).saturating_sub(1).max(1);
    let at = index.clamp(1, most);
    let previous = tree.child(object, at.saturating_sub(1));
    if let (Some(previous), Some(next)) = (previous, tree.child(object, at)) {
        return (line(tree.after(previous)), line(tree.gap(next)));
    }
    let gap = line(tree.gap(first));
    match style.comma {
        Some(comma) if !gap.contains('\n') => ("", comma),
        _ => ("", gap),
    }
}

/// What is before the member or element at `at`, which `path` names, from
/// its last line on. For the document's own value, which has none, the
/// document's line end, or nothing where it is one line.
fn lead<'t, T: Tree>(tree: &'t T, style: &Style<'t>, path: &[Step<'_>], at: T::At) -> &'t str {
    if path.is_empty() {
        style.lead()
    } else {
        line(tree.gap(at))
    }
}

/// Refuses `value` where a raw value in it is no JSON, or where it would
/// nest deeper than the limits allow with `around` arrays and objects
/// around it. Its numbers were read as they were made.
///
/// A raw value is read as a document of its own, with the room in depth its
/// place leaves, and must be one value with nothing around it, not even
/// space: what is added is laid out by this document, and a raw value's
/// inside is the only layout it keeps.
fn check<T: Tree>(tree: &T, value: &New<'_>, around: usize, at: T::At) -> Result<(), Error> {
    let measure = value.measure();
    let refuse = |kind| Err(tree.refuse(kind, Spot::Value(at)));
    let limit = tree.limits().most_depth();
    if around.saturating_add(measure.depth) > limit {
        return refuse(Kind::TooDeep { most: limit });
    }
    for (text, depth) in measure.raw {
        // The check above holds `around + depth` within the limit, since a
        // raw value is within `depth` of the arrays and objects the value
        // has.
        let room = limit.saturating_sub(around.saturating_add(depth));
        let limits = Limits::default()
            .bytes(tree.limits().most_bytes())
            .depth(room);
        let kind = match parse(text, &Options::new().limits(limits)) {
            Ok(read) if read.root().span() == (0..text.len()) => continue,
            Ok(_) => Kind::Spelling,
            Err(error) => match error.reason() {
                Kind::TooDeep { .. } => Kind::TooDeep { most: limit },
                Kind::TooLarge { most: limit } => Kind::TooLarge { most: limit },
                _ => Kind::Spelling,
            },
        };
        return refuse(kind);
    }
    Ok(())
}

/// Refuses a change at `spot` that writes `new` bytes in place of `old`
/// where the text would be longer than the limits allow.
fn bounded<T: Tree>(tree: &T, spot: Spot<T::At>, old: usize, new: usize) -> Result<(), Error> {
    let limit = tree.limits().most_bytes();
    if tree.size().saturating_sub(old).saturating_add(new) > limit {
        return Err(tree.refuse(Kind::TooLarge { most: limit }, spot));
    }
    Ok(())
}
