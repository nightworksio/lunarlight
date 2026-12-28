//! The texts of a page that carry a name, as the page answered the finding
//! function with them, read within a run's bounds.

use std::fmt;

use lunarlight_json::{Node, Value};
use lunarlight_textmark as textmark;

use crate::error::Reason;
use crate::frame::{self, Limits};
use crate::page::{Skipped, cut, listed, rectangle, size};
use crate::plan::Rect;

/// Where a page has a marked text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Place {
    /// In the text of an element, or over several.
    Text,
    /// What an empty field says is wanted in it.
    Placeholder,
    /// What an element says of itself under a pointer.
    Title,
    /// What a screen reader is handed as an element's name.
    AriaLabel,
    /// What stands in for an image.
    Alt,
    /// What a button of a form says.
    Value,
}

impl Place {
    /// Every place, in the order of the variants.
    pub const ALL: [Self; 6] = [
        Self::Text,
        Self::Placeholder,
        Self::Title,
        Self::AriaLabel,
        Self::Alt,
        Self::Value,
    ];

    /// Its name, the same in every language: `text`, or the attribute's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Placeholder => "placeholder",
            Self::Title => "title",
            Self::AriaLabel => "aria-label",
            Self::Alt => "alt",
            Self::Value => "value",
        }
    }
}

/// One marked text of a page: its name, where it is, and its shot or why it
/// has none.
#[derive(Clone, PartialEq, Eq)]
pub struct Text {
    name: String,
    place: Place,
    rect: Rect,
    around: Rect,
    whole: bool,
    pub(crate) skipped: Option<Skipped>,
    pub(crate) png: Vec<u8>,
}

impl Text {
    /// The name its marker says, which is any text of 1 to 4096 bytes: more
    /// than a file may be called by. A page may have it more than once.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where it is in its element.
    #[must_use]
    pub const fn place(&self) -> Place {
        self.place
    }

    /// The rectangle of the text that is seen, over all its lines; or that of
    /// the element whose attribute it is.
    #[must_use]
    pub const fn rect(&self) -> Rect {
        self.rect
    }

    /// The rectangle its shot takes: the text and some of what is around it.
    #[must_use]
    pub const fn around(&self) -> Rect {
        self.around
    }

    /// Whether the marker after it is there. Where it is not, the page cut
    /// the text, and its rectangle goes on to the end of what is there.
    #[must_use]
    pub const fn is_whole(&self) -> bool {
        self.whole
    }

    /// Its PNG, with a box drawn around the text.
    ///
    /// # Errors
    ///
    /// Why it has none, where it was not shot.
    pub fn shot(&self) -> Result<&[u8], Skipped> {
        self.skipped.map_or(Ok(self.png.as_slice()), Err)
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Text")
            .field("name", &self.name)
            .field("place", &self.place)
            .field("rect", &self.rect)
            .field("whole", &self.whole)
            .field("skipped", &self.skipped)
            .field("png", &format_args!("{} bytes", self.png.len()))
            .finish_non_exhaustive()
    }
}

/// What a page may have marked texts in that a run did not look into, so
/// that none in it is taken for one the page does not show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct PassedOver {
    /// The frames of another origin.
    pub frames: u64,
    /// The closed shadow roots, where the browser said.
    pub closed_roots: Option<u64>,
    /// The markers that were cut or changed, so that they name nothing.
    pub unreadable: u64,
}

/// The texts a page captured `width` by `height` said it has: what the
/// finding function wrote, read within `limits`, `most` at most, each with
/// `margin` pixels of what is around it.
pub(crate) fn found(
    text: &str,
    (width, height): (u32, u32),
    most: usize,
    margin: u32,
    limits: Limits,
) -> Result<(Vec<Text>, PassedOver), Reason> {
    let document = frame::read(text, limits).map_err(|_| Reason::BadMeasure)?;
    let root = document.root();
    let frames = size(&root, "frames")?;
    let mut texts = Vec::new();
    let mut unreadable: u64 = 0;
    let items = listed(&root, "texts", most)?;
    for item in items.items() {
        match one(item, (width, height), margin)? {
            Some(text) => texts.push(text),
            None => unreadable = unreadable.saturating_add(1),
        }
    }
    let passed = PassedOver {
        frames,
        closed_roots: None,
        unreadable,
    };
    Ok((texts, passed))
}

/// One text as the finding function wrote it, `[marker, place, x, y, width,
/// height, seen, whole]`, or none where its marker names nothing.
fn one(item: Node<'_>, page: (u32, u32), margin: u32) -> Result<Option<Text>, Reason> {
    let bad = Reason::BadMeasure;
    let Value::Array(parts) = item.value() else {
        return Err(bad);
    };
    let mut parts = parts.items();
    let marker = parts.next().and_then(|node| node.as_str()).ok_or(bad)?;
    let place = parts.next().and_then(|node| node.as_str()).ok_or(bad)?;
    let places = Place::ALL.into_iter();
    let place = places.clone().find(|one| one.name() == place).ok_or(bad)?;
    let said = rectangle(&mut parts)?;
    let mut flag = || match parts.next().map(|node| node.value()) {
        Some(Value::Bool(flag)) => Ok(flag),
        _ => Err(bad),
    };
    let (seen, whole) = (flag()?, flag()?);
    if parts.next().is_some() {
        return Err(bad);
    }
    let reading = textmark::read(marker);
    let Some(mark) = reading.marks().first() else {
        return Ok(None);
    };
    let (rect, skipped) = cut(said, page);
    let skipped = if seen { skipped } else { Some(Skipped::Hidden) };
    let margin = i64::from(margin);
    let wider = u64::try_from(margin.saturating_mul(2)).unwrap_or_default();
    let around = Rect {
        x: rect.x.saturating_sub(margin),
        y: rect.y.saturating_sub(margin),
        width: rect.width.saturating_add(wider),
        height: rect.height.saturating_add(wider),
    };
    let around = skipped.map_or_else(|| cut(around, page).0, |_| rect);
    Ok(Some(Text {
        name: mark.name().to_owned(),
        place,
        rect,
        around,
        whole,
        skipped,
        png: Vec::new(),
    }))
}

#[cfg(test)]
mod tests;
