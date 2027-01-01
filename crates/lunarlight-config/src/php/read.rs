//! The array a PHP file returns, read as PHP reads it, with where each
//! part of it is written.
//!
//! The file is PHP from its `<?php` on, and its first `return` outside any
//! bracket returns the array, written `[…]` or `array(…)`. Each element's
//! key is a string, an integer, or nothing, which PHP numbers one past the
//! highest integer key before it, as PHP 8.3 does after a negative one too.
//! A key PHP works out when it runs, a constant or a `...` spread among
//! them, names nothing, and the elements after it without a key name
//! nothing either: the number PHP gives them is not known.
//!
//! An element's value is a string that says a text, an array, or any other
//! expression, which is kept as it is written. Arrays are read on a stack
//! of their own, at most [`MOST_DEPTH`] deep.

use std::ops::Range;

use super::literal::{self, Quote};
use super::scan::{Ended, Scan, Stop, named};
use super::{MOST_DEPTH, Reason};
use crate::Error;

/// An array, `[…]` or `array(…)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Array {
    /// From its first byte to the one after its closing bracket.
    pub(super) at: Range<usize>,
    /// The byte after its opening bracket.
    pub(super) open: usize,
    /// Whether it is written `array(…)`.
    pub(super) long: bool,
    pub(super) items: Vec<Item>,
}

impl Array {
    /// Its closing bracket.
    pub(super) const fn close(&self) -> usize {
        self.at.end.saturating_sub(1)
    }

    /// The element PHP reads for `name`: the last that has it.
    pub(super) fn get(&self, name: &str) -> Option<(usize, &Item)> {
        let mut items = self.items.iter().enumerate();
        items.rfind(|(_, item)| item.name.as_deref() == Some(name))
    }
}

/// One element of an array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Item {
    /// From its key, or its value where it has none, to the end of its value.
    pub(super) at: Range<usize>,
    /// Where its key is written, if it is.
    pub(super) key: Option<Range<usize>>,
    /// Where the `=>` after its key is.
    pub(super) arrow: Option<usize>,
    /// Its key, as PHP reads it: an integer in decimal. Nothing where PHP
    /// works it out when it runs.
    pub(super) name: Option<String>,
    pub(super) value: Node,
}

/// What an element holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Node {
    /// A string that says `said`.
    Text {
        at: Range<usize>,
        quote: Quote,
        said: String,
    },
    Array(Array),
    /// Any other expression, as it is written.
    Kept(Range<usize>),
}

impl Node {
    /// Where it is written.
    pub(super) fn at(&self) -> Range<usize> {
        match self {
            Self::Text { at, .. } | Self::Kept(at) => at.clone(),
            Self::Array(array) => array.at.clone(),
        }
    }
}

/// The keys PHP gives an array's elements that have none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Numbers {
    /// The highest integer key so far.
    highest: Option<i64>,
    /// Whether a key PHP works out when it runs came before, which may be
    /// any integer.
    unknown: bool,
}

impl Numbers {
    pub(super) const NONE: Self = Self {
        highest: None,
        unknown: false,
    };

    /// The key of an element with `key`, or of one with none.
    fn next(&mut self, key: Option<&Key>) -> Option<String> {
        let name = match key {
            Some(key) => key.name.clone(),
            None => self.given(),
        };
        self.take(name.as_deref());
        name
    }

    /// The key PHP gives the next element written with none: one past the
    /// highest integer key, `0` where there is none, and nothing known
    /// after a key PHP works out when it runs.
    pub(super) fn given(&self) -> Option<String> {
        if self.unknown {
            return None;
        }
        self.highest
            .map_or(Some(0), |highest| highest.checked_add(1))
            .map(|number| number.to_string())
    }

    /// Counts an element PHP reads by `name`, nothing where it works the
    /// name out when it runs.
    pub(super) fn take(&mut self, name: Option<&str>) {
        match name.map(integer) {
            Some(Some(number)) => {
                self.highest = Some(self.highest.map_or(number, |highest| highest.max(number)));
            }
            Some(None) => {}
            None => self.unknown = true,
        }
    }
}

/// The number a key is, where PHP reads it as one: `"7"` and `7` are one
/// key, and `"07"` is another.
pub(super) fn integer(name: &str) -> Option<i64> {
    let number: i64 = name.parse().ok()?;
    (number.to_string() == name).then_some(number)
}

/// An array being read: it, the keys PHP gives its elements, and whether
/// an element may come next, after its opening bracket or a comma.
struct Open {
    array: Array,
    numbers: Numbers,
    ready: bool,
}

impl Open {
    const fn new(at: usize, open: usize, long: bool) -> Self {
        Self {
            array: Array {
                at: at..at,
                open,
                long,
                items: Vec::new(),
            },
            numbers: Numbers::NONE,
            ready: true,
        }
    }

    /// Its closing bracket.
    const fn closer(&self) -> u8 {
        if self.array.long { b')' } else { b']' }
    }
}

/// An element whose value is an array that is being read: where it
/// starts, and its key, where it has one.
#[derive(Default)]
struct Pending {
    start: usize,
    key: Option<Key>,
}

/// An element's key: where it is written, where its `=>` is, and what PHP
/// reads it as, nothing where PHP works it out when it runs.
struct Key {
    at: Range<usize>,
    arrow: usize,
    name: Option<String>,
}

impl Open {
    /// Adds the element that starts at `start` with `key` and `value`,
    /// which ends as `ended` says, and gives it the key PHP does.
    fn push(&mut self, start: usize, key: Option<Key>, value: Node, end: usize) {
        let name = self.numbers.next(key.as_ref());
        self.array.items.push(Item {
            at: start..end,
            key: key.as_ref().map(|key| key.at.clone()),
            arrow: key.map(|key| key.arrow),
            name,
            value,
        });
    }
}

/// What opens the PHP of a file, in any case.
const OPENS: &[u8] = b"<?php";

/// The array `text` returns.
pub(super) fn read(text: &str) -> Result<Array, Error> {
    let scan = Scan { text, depth: 0 };
    let mut tags = text.as_bytes().windows(OPENS.len());
    let start = tags
        .position(|tag| tag.eq_ignore_ascii_case(OPENS))
        .map(|at| at.saturating_add(OPENS.len()));
    let mut at = start.ok_or_else(|| scan.refused(Reason::NoArray, 0))?;
    let mut depth = 0_usize;
    // Each turn reads a byte or more, so there are no more turns than
    // bytes.
    for _ in 0..=text.len() {
        at = scan.space(at)?;
        let Some(byte) = scan.byte(at) else {
            break;
        };
        // What is after a `?>` is no PHP until a `<?php` opens it again,
        // which a file of settings does not do before its `return`.
        if scan.starts(at, "?>") {
            return Err(scan.refused(Reason::NoArray, at));
        }
        let end = scan.token(at)?;
        // `$return` and `->return` are names of PHP's own, and no statement.
        let before = text.get(..at).unwrap_or_default();
        let named = before.ends_with(['$', '>', ':']);
        let word = text.get(at..end).unwrap_or_default();
        if depth == 0 && !named && word.eq_ignore_ascii_case("return") {
            let value = scan.space(end)?;
            let Some((open, long)) = opening(scan, value)? else {
                return Err(scan.refused(Reason::NoArray, value));
            };
            let array = array(scan, value, open, long)?;
            let after = scan.space(array.at.end)?;
            if scan.byte(after) == Some(b';') || scan.starts(after, "?>") {
                return Ok(array);
            }
            return Err(scan.refused(Reason::NoArray, value));
        }
        match byte {
            b'(' | b'[' | b'{' => depth = depth.saturating_add(1),
            // PHP refuses a bracket that closes none.
            b')' | b']' | b'}' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| scan.refused(Reason::Refused, at))?;
            }
            _ => {}
        }
        at = end;
    }
    Err(scan.refused(Reason::NoArray, at))
}

/// Where the array whose first byte is at `at` opens, after its bracket,
/// and whether it is written `array(…)`; nothing where no array starts.
fn opening(scan: Scan<'_>, at: usize) -> Result<Option<(usize, bool)>, Error> {
    if scan.byte(at) == Some(b'[') {
        return Ok(Some((at.saturating_add(1), false)));
    }
    let end = scan.name(at);
    let word = scan.text.get(at..end).unwrap_or_default();
    if !word.eq_ignore_ascii_case("array") {
        return Ok(None);
    }
    let bracket = scan.space(end)?;
    Ok((scan.byte(bracket) == Some(b'(')).then_some((bracket.saturating_add(1), true)))
}

/// The array that starts at `at` and opens at `open`, and every array in
/// it. Those it is within wait on a stack, each with the element the next
/// is the value of.
fn array(scan: Scan<'_>, at: usize, open: usize, long: bool) -> Result<Array, Error> {
    let mut top = Open::new(at, open, long);
    let mut within: Vec<(Open, Pending)> = Vec::new();
    let mut next = open;
    // Each turn reads a byte or more, so there are no more turns than
    // bytes.
    for _ in 0..=scan.text.len() {
        next = scan.space(next)?;
        let byte = scan.byte(next);
        if byte == Some(top.closer()) {
            top.array.at.end = next.saturating_add(1);
            let Some((outer, pending)) = within.pop() else {
                return Ok(top.array);
            };
            let done = std::mem::replace(&mut top, outer);
            next = closed(scan, &mut top, done.array, pending)?;
            continue;
        }
        // A comma parts two elements. Anything else where one ended, a `;`
        // or a bracket that closes none, starts an element that is nothing,
        // which is refused below.
        match byte {
            None => break,
            Some(b',') if !top.ready => {
                top.ready = true;
                next = next.saturating_add(1);
                continue;
            }
            Some(_) => top.ready = false,
        }
        let start = next;
        // An array is no key, so one that starts an element is its value.
        let (key, value) = if opening(scan, start)?.is_some() {
            (None, start)
        } else {
            keyed(scan, start)?
        };
        if let Some((open, long)) = opening(scan, value)? {
            // The arrays open are those within and the one on top.
            if within.len().saturating_add(2) > MOST_DEPTH {
                return Err(scan.too_deep(value));
            }
            let outer = std::mem::replace(&mut top, Open::new(value, open, long));
            within.push((outer, Pending { start, key }));
            next = open;
            continue;
        }
        let (node, ended) = leaf(scan, value)?;
        // PHP has no element that is nothing, `[, 'a']`.
        if ended.end == value {
            return Err(scan.refused(Reason::Refused, value));
        }
        top.push(start, key, node, ended.end);
        next = ended.next;
    }
    Err(scan.refused(Reason::Refused, top.array.at.start))
}

/// The key of the element at `start`, where it has one, and where its
/// value starts. A spread, `...$more`, has no key PHP gives before it
/// runs, and neither have the elements after it that are written with none.
fn keyed(scan: Scan<'_>, start: usize) -> Result<(Option<Key>, usize), Error> {
    // The `=>` of an arrow function is the function's.
    if arrow_function(scan, start)? {
        return Ok((None, start));
    }
    let first = scan.expression(start, Stop::Arrow)?;
    if scan.starts(start, "...") {
        let spread = Key {
            at: start..start,
            arrow: start,
            name: None,
        };
        return Ok((Some(spread), start));
    }
    if !scan.starts(first.next, "=>") {
        return Ok((None, start));
    }
    if first.end == start {
        return Err(scan.refused(Reason::Refused, start));
    }
    let key = Key {
        at: start..first.end,
        arrow: first.next,
        name: key_name(scan, start..first.end),
    };
    Ok((Some(key), scan.space(first.next.saturating_add(2))?))
}

/// Whether an arrow function starts at `at`: `fn` or `static fn`, after
/// the attributes, `#[Pure]`, before it.
fn arrow_function(scan: Scan<'_>, at: usize) -> Result<bool, Error> {
    let mut at = at;
    // An attribute that is not closed is refused where the element is
    // read, as anything is.
    // Each turn reads a byte or more, so there are no more turns than
    // bytes.
    for _ in 0..=scan.text.len() {
        if !scan.starts(at, "#[") {
            break;
        }
        let mut ended = scan.expression(at.saturating_add(2), Stop::Value)?;
        for _ in 0..=scan.text.len() {
            if scan.byte(ended.next) != Some(b',') {
                break;
            }
            ended = scan.expression(ended.next.saturating_add(1), Stop::Value)?;
        }
        at = scan.space(ended.next.saturating_add(1))?;
    }
    let word = |at: usize| {
        let end = scan.name(at);
        let word = scan
            .text
            .get(at..end)
            .unwrap_or_default()
            .to_ascii_lowercase();
        (word, end)
    };
    let (first, end) = word(at);
    let named = if first == "static" {
        word(scan.space(end)?).0
    } else {
        first
    };
    // `fn` is a word of PHP's own, which names nothing else.
    Ok(named == "fn")
}

/// Adds `done`, an array that was the value of the element `pending` of
/// `top`, to `top`, and says where what is after it is. An array that is
/// a part of an expression makes the element's value that expression,
/// which is kept; and one that is a part of what is before a `=>` makes
/// it a key PHP works out, whose value is read as any other but an array,
/// which is kept.
fn closed(scan: Scan<'_>, top: &mut Open, done: Array, pending: Pending) -> Result<usize, Error> {
    let Pending { start, key } = pending;
    let end = done.at.end;
    let after = scan.space(end)?;
    if ends(scan, after, top.closer()) {
        top.push(start, key, Node::Array(done), end);
        return Ok(after);
    }
    if key.is_none() {
        let first = scan.expression(start, Stop::Arrow)?;
        if scan.starts(first.next, "=>") {
            let key = Key {
                at: start..first.end,
                arrow: first.next,
                name: None,
            };
            let value = scan.space(first.next.saturating_add(2))?;
            let (node, ended) = leaf(scan, value)?;
            top.push(start, Some(key), node, ended.end);
            return Ok(ended.next);
        }
    }
    let ended = scan.expression(done.at.start, Stop::Value)?;
    top.push(start, key, Node::Kept(done.at.start..ended.end), ended.end);
    Ok(ended.next)
}

/// The value at `value` that is no array, and where it ends: a string that
/// says a text, or an expression, which is kept.
fn leaf(scan: Scan<'_>, value: usize) -> Result<(Node, Ended), Error> {
    let ended = scan.expression(value, Stop::Value)?;
    let written = scan.text.get(value..ended.end).unwrap_or_default();
    // An expression of more than one token is no string: what is between
    // two has a quote.
    let node = match literal::said(written) {
        Some((quote, said)) => Node::Text {
            at: value..ended.end,
            quote,
            said,
        },
        None => Node::Kept(value..ended.end),
    };
    Ok((node, ended))
}

/// Whether what is at `at` ends an element of an array that `closer`
/// closes: a comma, or that bracket.
fn ends(scan: Scan<'_>, at: usize, closer: u8) -> bool {
    matches!(scan.byte(at), Some(byte) if byte == b',' || byte == closer)
}

/// The key written at `at`, as PHP reads it: what a string says, an
/// integer, `-` before one among them, in decimal; nothing for anything
/// else, which PHP works out when it runs.
fn key_name(scan: Scan<'_>, at: Range<usize>) -> Option<String> {
    let written = scan.text.get(at.clone())?;
    // A string read whole is the one token of the key.
    if let Some((_, said)) = literal::said(written) {
        return Some(said);
    }
    let negative = written.starts_with('-');
    let from = if negative {
        scan.space(at.start.saturating_add(1)).ok()?
    } else {
        at.start
    };
    let digits = scan.text.get(from..at.end)?;
    if !digits.as_bytes().first().is_some_and(u8::is_ascii_digit)
        || digits.bytes().any(|byte| !named(byte))
    {
        return None;
    }
    let plain = digits.replace('_', "");
    let lower = plain.to_ascii_lowercase();
    let magnitude = if let Some(hex) = lower.strip_prefix("0x") {
        i128::from_str_radix(hex, 16)
    } else if let Some(binary) = lower.strip_prefix("0b") {
        i128::from_str_radix(binary, 2)
    } else if let Some(octal) = lower.strip_prefix("0o") {
        i128::from_str_radix(octal, 8)
    } else if lower.starts_with('0') {
        i128::from_str_radix(&lower, 8)
    } else {
        lower.parse()
    };
    let value = if negative {
        magnitude.ok()?.checked_neg()?
    } else {
        magnitude.ok()?
    };
    i64::try_from(value).ok().map(|value| value.to_string())
}
