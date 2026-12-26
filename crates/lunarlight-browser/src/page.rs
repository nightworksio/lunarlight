//! A page as it was shot, and what a page answered the measuring function
//! with, read within a run's bounds.

use std::fmt;

use lunarlight_encoding::decode_base64;
use lunarlight_json::{Node, Value};

use crate::error::Reason;
use crate::frame::{self, Limits};
use crate::plan::{Address, MOST_COORDINATE, MOST_SIDE, Rect, is_name};

/// The eight bytes every PNG begins with.
pub(crate) const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];

/// Why a marked element was not shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Skipped {
    /// It is nothing wide or nothing high, as a hidden element is.
    ZeroSize,
    /// None of it is on the page that was captured: it lies left of or
    /// above the document, or past what a capture holds.
    OffPage,
}

impl Skipped {
    /// Both, in the order of the variants.
    pub const ALL: [Self; 2] = [Self::ZeroSize, Self::OffPage];

    /// Its name, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ZeroSize => "zero_size",
            Self::OffPage => "off_page",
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
fn size(object: &Node<'_>, key: &str) -> Result<u64, Reason> {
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
    let Some(Value::Array(listed)) = root.get("elements".into()).map(|node| node.value()) else {
        return Err(Reason::BadMeasure);
    };
    if listed.len() > most {
        return Err(Reason::TooMany);
    }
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
    })
}

/// One element as the measuring function wrote it, `[name, x, y, width,
/// height]`, on a captured page `width` by `height`.
fn element(item: Node<'_>, width: u32, height: u32) -> Result<Element, Reason> {
    let Value::Array(parts) = item.value() else {
        return Err(Reason::BadMeasure);
    };
    let mut parts = parts.items();
    let name = parts.next().and_then(|node| node.as_str());
    let mut number = |signed| parts.next().and_then(|node| whole(node, signed));
    let (x, y, wide, high) = (number(true), number(true), number(false), number(false));
    let (Some(name), Some(x), Some(y), Some(wide), Some(high), None) =
        (name, x, y, wide, high, parts.next())
    else {
        return Err(Reason::BadMeasure);
    };
    if !is_name(name) {
        return Err(Reason::BadName);
    }
    let (x, y, wide, high) = (x?, y?, wide?, high?);
    // Each is within `MOST_COORDINATE`, so no sum of two leaves an `i64`.
    let (right, bottom) = (x.saturating_add(wide), y.saturating_add(high));
    let (left, top) = (x.max(0), y.max(0));
    let (right, bottom) = (right.min(i64::from(width)), bottom.min(i64::from(height)));
    let said = Rect {
        x,
        y,
        width: wide.unsigned_abs(),
        height: high.unsigned_abs(),
    };
    let (rect, skipped) = if wide == 0 || high == 0 {
        (said, Some(Skipped::ZeroSize))
    } else if right <= left || bottom <= top {
        (said, Some(Skipped::OffPage))
    } else {
        let part = Rect {
            x: left,
            y: top,
            width: right.abs_diff(left),
            height: bottom.abs_diff(top),
        };
        (part, None)
    };
    Ok(Element {
        name: name.to_owned(),
        rect,
        skipped,
        png: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
