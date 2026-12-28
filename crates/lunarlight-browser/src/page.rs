//! A page as it was shot, and what a page answered the measuring function
//! with, read within a run's bounds.

use std::fmt;

use lunarlight_encoding::decode_base64;
use lunarlight_json::{Array, Node, Value};

use crate::error::Reason;
use crate::frame::{self, Limits};
use crate::plan::{Address, MOST_COORDINATE, MOST_SIDE, Rect, is_name};
use crate::text::{PassedOver, Text};

/// The eight bytes every PNG begins with.
pub(crate) const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];

/// Why a marked element or a marked text was not shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Skipped {
    /// It is nothing wide or nothing high, as a hidden element is.
    ZeroSize,
    /// None of it is on the page that was captured: it lies left of or
    /// above the document, or past what a capture holds.
    OffPage,
    /// Nobody sees it: it is not displayed, is transparent, or is cut off by
    /// what it is in, as a line scrolled out of a list is.
    Hidden,
}

impl Skipped {
    /// Every reason, in the order of the variants.
    pub const ALL: [Self; 3] = [Self::ZeroSize, Self::OffPage, Self::Hidden];

    /// Its name, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ZeroSize => "zero_size",
            Self::OffPage => "off_page",
            Self::Hidden => "hidden",
        }
    }
}

/// One marked element of a page: its name, where it is, and its shot or
/// why it has none.
#[derive(Clone, PartialEq, Eq)]
pub struct Element {
    name: String,
    rect: Rect,
    skipped: Option<Skipped>,
    png: Vec<u8>,
}

impl Element {
    /// Its name, the value of its marker: one [`is_name`] takes, and no
    /// other element's of its page.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The rectangle that was captured, the part of the element on the
    /// page; or, for an element that was not shot, where the page said it
    /// is.
    #[must_use]
    pub const fn rect(&self) -> Rect {
        self.rect
    }

    /// Its PNG.
    ///
    /// # Errors
    ///
    /// Why it has none, where it was not shot.
    pub fn shot(&self) -> Result<&[u8], Skipped> {
        self.skipped.map_or(Ok(self.png.as_slice()), Err)
    }
}

impl fmt::Debug for Element {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Element")
            .field("name", &self.name)
            .field("rect", &self.rect)
            .field("skipped", &self.skipped)
            .field("png", &format_args!("{} bytes", self.png.len()))
            .finish()
    }
}

/// One page as it was shot: the whole of it, and each marked element.
///
/// A shot shows whatever the page showed, so `Debug` gives each PNG's
/// length and the address without its query.
#[derive(Clone, PartialEq, Eq)]
pub struct Page {
    index: usize,
    url: Address,
    width: u32,
    height: u32,
    truncated: bool,
    png: Vec<u8>,
    elements: Vec<Element>,
    texts: Vec<Text>,
    passed_over: Option<PassedOver>,
}

impl Page {
    /// Its number in the plan, from 0.
    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }

    /// Its address, as the plan holds it.
    #[must_use]
    pub const fn url(&self) -> &Address {
        &self.url
    }

    /// How wide the capture of the whole page is, in CSS pixels.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// How high the capture of the whole page is, in CSS pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Whether the page is larger than one capture holds, so that its
    /// capture ends at [`MOST_SIDE`] where the page goes on.
    #[must_use]
    pub const fn truncated(&self) -> bool {
        self.truncated
    }

    /// The PNG of the whole page.
    #[must_use]
    pub fn png(&self) -> &[u8] {
        &self.png
    }

    /// Its marked elements, in the order of the document.
    #[must_use]
    pub fn elements(&self) -> &[Element] {
        &self.elements
    }

    /// Its marked texts, in the order of the document, where the plan looks
    /// for them.
    #[must_use]
    pub fn texts(&self) -> &[Text] {
        &self.texts
    }

    /// What it was not looked for marked texts in, where the plan looks for
    /// them.
    #[must_use]
    pub const fn passed_over(&self) -> Option<PassedOver> {
        self.passed_over
    }

    /// The texts the page answered with kept, none of them shot.
    pub(crate) fn find(&mut self, (texts, passed_over): (Vec<Text>, PassedOver)) {
        self.texts = texts;
        self.passed_over = Some(passed_over);
    }

    /// How many closed shadow roots the browser said it has.
    pub(crate) fn seal(&mut self, closed: u64) {
        if let Some(passed_over) = &mut self.passed_over {
            passed_over.closed_roots = Some(closed);
        }
    }

    /// `png` kept as the shot of the text numbered `at`.
    pub(crate) fn shoot_text(&mut self, at: usize, png: Vec<u8>) {
        if let Some(text) = self.texts.get_mut(at) {
            text.png = png;
        }
    }

    /// The first text from `from` on that is to be shot.
    pub(crate) fn next_text(&self, from: usize) -> Option<(usize, &Text)> {
        let mut texts = self.texts.iter().enumerate().skip(from);
        texts.find(|(_, text)| text.skipped.is_none())
    }

    /// The rectangle the capture of the whole page takes.
    pub(crate) fn whole(&self) -> Rect {
        Rect {
            x: 0,
            y: 0,
            width: u64::from(self.width),
            height: u64::from(self.height),
        }
    }

    /// `png` kept as the shot of the element numbered `at`, or with none as
    /// the shot of the whole page.
    pub(crate) fn shoot(&mut self, at: Option<usize>, png: Vec<u8>) {
        let shot = match at {
            Some(at) => self.elements.get_mut(at).map(|element| &mut element.png),
            None => Some(&mut self.png),
        };
        if let Some(shot) = shot {
            *shot = png;
        }
    }

    /// The first element from `from` on that is to be shot, and its
    /// rectangle.
    pub(crate) fn next(&self, from: usize) -> Option<(usize, Rect)> {
        self.elements
            .iter()
            .enumerate()
            .skip(from)
            .find(|(_, element)| element.skipped.is_none())
            .map(|(at, element)| (at, element.rect))
    }
}

impl fmt::Debug for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Page")
            .field("index", &self.index)
            .field("url", &self.url)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("truncated", &self.truncated)
            .field("png", &format_args!("{} bytes", self.png.len()))
            .field("elements", &self.elements)
            .field("texts", &self.texts)
            .field("passed_over", &self.passed_over)
            .finish()
    }
}

/// The PNG `text` writes in base64, where it writes one: padded base64 as
/// both protocols write a capture, of bytes that begin as a PNG does.
pub(crate) fn png(text: &str) -> Option<Vec<u8>> {
    decode_base64(text).filter(|bytes| bytes.starts_with(&SIGNATURE))
}

/// A whole number as the measuring function writes one: digits, after a
/// `-` where `signed`. None where it is written any other way, and the
/// reason it is refused for where it is further out than a page reaches.
fn whole(node: Node<'_>, signed: bool) -> Option<Result<i64, Reason>> {
    let Value::Number(written) = node.value() else {
        return None;
    };
    let digits = written
        .strip_prefix('-')
        .filter(|_| signed)
        .unwrap_or(written);
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let near = written
        .parse::<i64>()
        .ok()
        .filter(|value| value.unsigned_abs() <= MOST_COORDINATE);
    Some(near.ok_or(Reason::BadRect))
}

/// The member `key` of `object` as a size: a whole number, not below
/// nothing.
pub(crate) fn size(object: &Node<'_>, key: &str) -> Result<u64, Reason> {
    let read = object.get(key.into()).and_then(|node| whole(node, false));
    read.ok_or(Reason::BadMeasure)?.map(i64::unsigned_abs)
}

/// The side of a capture of a page `side` CSS pixels long: all of it, up
/// to [`MOST_SIDE`].
fn captured(side: u64) -> u32 {
    u32::try_from(side).map_or(MOST_SIDE, |side| side.min(MOST_SIDE))
}

/// The page numbered `index` at `url`, as `text` measures it: what the
/// measuring function wrote, read within `limits`, with `most` elements
/// at most. Nothing is shot yet.
///
/// Nothing the page wrote is taken as it is. Its size is a whole number
/// of pixels above nothing; each element is a name and four whole
/// numbers; each name is one [`is_name`] takes and no other element's; and
/// no number is further out than [`MOST_COORDINATE`]. An element nothing
/// wide or high, or with nothing of it on the captured page, is kept and
/// not shot. Any other is cut to the part of it that is on the page.
pub(crate) fn measured(
    index: usize,
    url: &Address,
    text: &str,
    most: usize,
    limits: Limits,
) -> Result<Page, Reason> {
    let document = frame::read(text, limits).map_err(|_| Reason::BadMeasure)?;
    let root = document.root();
    let (wide, high) = (size(&root, "width")?, size(&root, "height")?);
    if wide == 0 || high == 0 {
        return Err(Reason::BadMeasure);
    }
    let listed = listed(&root, "elements", most)?;
    let (width, height) = (captured(wide), captured(high));
    let mut elements: Vec<Element> = Vec::new();
    for item in listed.items() {
        let element = element(item, width, height)?;
        if elements.iter().any(|seen| seen.name == element.name) {
            return Err(Reason::DuplicateName);
        }
        elements.push(element);
    }
    Ok(Page {
        index,
        url: url.clone(),
        width,
        height,
        truncated: wide > u64::from(MOST_SIDE) || high > u64::from(MOST_SIDE),
        png: Vec::new(),
        elements,
        texts: Vec::new(),
        passed_over: None,
    })
}

/// The list under `key` of what a page wrote, `most` items at most.
pub(crate) fn listed<'a>(root: &Node<'a>, key: &str, most: usize) -> Result<Array<'a>, Reason> {
    let Some(Value::Array(listed)) = root.get(key.into()).map(|node| node.value()) else {
        return Err(Reason::BadMeasure);
    };
    if listed.len() > most {
        return Err(Reason::TooMany);
    }
    Ok(listed)
}

/// A corner and a size, each as [`whole`] reads it.
type Parts = [Result<i64, Reason>; 4];

/// The next four of `parts` as a corner, which may be below nothing, and a
/// size, which may not.
fn parts_of<'a>(parts: &mut impl Iterator<Item = Node<'a>>) -> Result<Parts, Reason> {
    let mut number = |signed| {
        let read = parts.next().and_then(|node| whole(node, signed));
        read.ok_or(Reason::BadMeasure)
    };
    Ok([number(true)?, number(true)?, number(false)?, number(false)?])
}

/// The rectangle `parts` are.
fn placed([x, y, width, height]: Parts) -> Result<Rect, Reason> {
    Ok(Rect {
        x: x?,
        y: y?,
        width: width?.unsigned_abs(),
        height: height?.unsigned_abs(),
    })
}

/// The next four of `parts` as a rectangle.
pub(crate) fn rectangle<'a>(parts: &mut impl Iterator<Item = Node<'a>>) -> Result<Rect, Reason> {
    placed(parts_of(parts)?)
}

/// The part of `said` that is on a captured page `width` by `height`; or
/// `said` itself and why there is none.
pub(crate) fn cut(said: Rect, (width, height): (u32, u32)) -> (Rect, Option<Skipped>) {
    if said.width == 0 || said.height == 0 {
        return (said, Some(Skipped::ZeroSize));
    }
    let (right, bottom) = (
        said.x.saturating_add_unsigned(said.width),
        said.y.saturating_add_unsigned(said.height),
    );
    let (left, top) = (said.x.max(0), said.y.max(0));
    let (right, bottom) = (right.min(i64::from(width)), bottom.min(i64::from(height)));
    if right <= left || bottom <= top {
        return (said, Some(Skipped::OffPage));
    }
    let part = Rect {
        x: left,
        y: top,
        width: right.abs_diff(left),
        height: bottom.abs_diff(top),
    };
    (part, None)
}

/// One element as the measuring function wrote it, `[name, x, y, width,
/// height]`, on a captured page `width` by `height`.
fn element(item: Node<'_>, width: u32, height: u32) -> Result<Element, Reason> {
    let Value::Array(parts) = item.value() else {
        return Err(Reason::BadMeasure);
    };
    let mut parts = parts.items();
    let name = parts.next().and_then(|node| node.as_str());
    let name = name.ok_or(Reason::BadMeasure)?;
    // Each part is there before any is judged: a name after a number that is
    // none is no name.
    let said = parts_of(&mut parts)?;
    if parts.next().is_some() {
        return Err(Reason::BadMeasure);
    }
    if !is_name(name) {
        return Err(Reason::BadName);
    }
    let (rect, skipped) = cut(placed(said)?, (width, height));
    Ok(Element {
        name: name.to_owned(),
        rect,
        skipped,
        png: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
