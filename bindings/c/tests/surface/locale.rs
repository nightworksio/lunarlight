//! The bridge's `locale` module, through the C ABI.

use std::fmt;

use lunarlight_c::locale::{
    LunarlightAcceptLanguage, LunarlightRange, LunarlightTag, lunarlight_accept_language_free,
    lunarlight_accept_language_lookup, lunarlight_accept_language_ranges,
    lunarlight_accept_language_read, lunarlight_accept_language_refused,
    lunarlight_locale_fallbacks, lunarlight_locale_filter, lunarlight_locale_is_iso_639_1,
    lunarlight_locale_lookup, lunarlight_locale_read_any_spelled, lunarlight_locale_read_spelled,
    lunarlight_locale_shortened, lunarlight_locale_write_spelled, lunarlight_range_free,
    lunarlight_range_parse, lunarlight_tag_address_marks, lunarlight_tag_addressing,
    lunarlight_tag_canonical, lunarlight_tag_direction, lunarlight_tag_english_name,
    lunarlight_tag_free, lunarlight_tag_maximize, lunarlight_tag_minimize, lunarlight_tag_named,
    lunarlight_tag_own_name, lunarlight_tag_parse, lunarlight_tag_parts, lunarlight_tag_text,
    lunarlight_tag_validate,
};

use super::{Failure, Out, Owned, called, checked, kept, text, text_or_none};

/// A well-formed language tag.
pub struct Tag(pub Owned<LunarlightTag>);

impl Tag {
    fn made(made: Option<Box<LunarlightTag>>) -> Self {
        Self(Owned::new(made, lunarlight_tag_free))
    }

    pub fn parse(text: &[u8]) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe { lunarlight_tag_parse(text.as_ptr(), text.len(), out, failure) }
        })
        .map(Self::made)
    }

    pub fn text(&self) -> String {
        text(called(|out, failure| lunarlight_tag_text(self.0.lent(), out, failure)).unwrap())
    }

    pub fn parts(&self) -> String {
        text(called(|out, failure| lunarlight_tag_parts(self.0.lent(), out, failure)).unwrap())
    }

    pub fn canonical(&self) -> Self {
        Self::made(
            called(|out, failure| lunarlight_tag_canonical(self.0.lent(), out, failure)).unwrap(),
        )
    }

    pub fn validate(&self) -> Result<(), Failure> {
        checked(|failure| lunarlight_tag_validate(self.0.lent(), failure))
    }

    pub fn maximize(&self) -> Result<Self, Failure> {
        called(|out, failure| lunarlight_tag_maximize(self.0.lent(), out, failure)).map(Self::made)
    }

    pub fn minimize(&self) -> Result<Self, Failure> {
        called(|out, failure| lunarlight_tag_minimize(self.0.lent(), out, failure)).map(Self::made)
    }

    pub fn english_name(&self) -> Option<String> {
        text_or_none(
            called(|out, failure| lunarlight_tag_english_name(self.0.lent(), out, failure))
                .unwrap(),
        )
    }

    pub fn own_name(&self) -> Option<String> {
        text_or_none(
            called(|out, failure| lunarlight_tag_own_name(self.0.lent(), out, failure)).unwrap(),
        )
    }

    pub fn named(name: &[u8]) -> Option<Self> {
        let named = called(|out, failure| {
            // SAFETY: the name is lent for the call.
            unsafe { lunarlight_tag_named(name.as_ptr(), name.len(), out, failure) }
        });
        named.unwrap().map(|tag| Self::made(Some(tag)))
    }

    pub fn direction(&self) -> &'static str {
        kept(called(|out, failure| lunarlight_tag_direction(self.0.lent(), out, failure)).unwrap())
    }

    pub fn addressing(&self) -> String {
        text(called(|out, failure| lunarlight_tag_addressing(self.0.lent(), out, failure)).unwrap())
    }

    pub fn address_marks(&self, given: &str) -> String {
        let marks = called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe {
                lunarlight_tag_address_marks(
                    self.0.lent(),
                    given.as_ptr(),
                    given.len(),
                    out,
                    failure,
                )
            }
        });
        text(marks.unwrap())
    }
}

impl PartialEq for Tag {
    fn eq(&self, other: &Self) -> bool {
        self.text() == other.text()
    }
}

impl fmt::Debug for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text())
    }
}

/// What someone asks for.
pub struct Range(pub Owned<LunarlightRange>);

impl Range {
    pub fn parse(text: &[u8]) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe { lunarlight_range_parse(text.as_ptr(), text.len(), out, failure) }
        })
        .map(|made| Self(Owned::new(made, lunarlight_range_free)))
    }
}

impl fmt::Debug for Range {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Range")
    }
}

/// The JSON a call answers about two lent texts.
fn of_two(
    call: unsafe extern "C" fn(
        *const u8,
        usize,
        *const u8,
        usize,
        Option<&mut Out<lunarlight_c::LunarlightBuffer>>,
        Option<&mut Out<lunarlight_c::LunarlightFailure>>,
    ) -> lunarlight_c::LunarlightStatus,
    first: &str,
    second: &str,
) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: both texts are lent for the call.
        unsafe {
            call(
                first.as_ptr(),
                first.len(),
                second.as_ptr(),
                second.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn shortened(given: &str) -> String {
    let shortened = called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_locale_shortened(given.as_ptr(), given.len(), out, failure) }
    });
    text(shortened.unwrap())
}

pub fn filter(ranges: &str, available: &str) -> Result<String, Failure> {
    of_two(lunarlight_locale_filter, ranges, available)
}

pub fn lookup(ranges: &str, available: &str) -> Result<String, Failure> {
    of_two(lunarlight_locale_lookup, ranges, available)
}

pub fn fallbacks(tags: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the tags are lent for the call.
        unsafe { lunarlight_locale_fallbacks(tags.as_ptr(), tags.len(), out, failure) }
    })
    .map(text)
}

pub fn is_iso_639_1(code: &[u8]) -> bool {
    called(|out, failure| {
        // SAFETY: the code is lent for the call.
        unsafe { lunarlight_locale_is_iso_639_1(code.as_ptr(), code.len(), out, failure) }
    })
    .unwrap()
}

/// What an `Accept-Language` header asks for.
pub struct AcceptLanguage(pub Owned<LunarlightAcceptLanguage>);

impl AcceptLanguage {
    pub fn read(header: &[u8]) -> Self {
        let read = called(|out, failure| {
            // SAFETY: the header is lent for the call.
            unsafe { lunarlight_accept_language_read(header.as_ptr(), header.len(), out, failure) }
        });
        Self(Owned::new(read.unwrap(), lunarlight_accept_language_free))
    }

    pub fn ranges(&self) -> String {
        let ranges =
            called(|out, failure| lunarlight_accept_language_ranges(self.0.lent(), out, failure));
        text(ranges.unwrap())
    }

    pub fn refused(&self) -> String {
        let refused =
            called(|out, failure| lunarlight_accept_language_refused(self.0.lent(), out, failure));
        text(refused.unwrap())
    }

    pub fn lookup(&self, available: &str) -> Result<String, Failure> {
        called(|out, failure| {
            // SAFETY: the tags are lent for the call.
            unsafe {
                lunarlight_accept_language_lookup(
                    self.0.lent(),
                    available.as_ptr(),
                    available.len(),
                    out,
                    failure,
                )
            }
        })
        .map(text)
    }
}

pub fn read_spelled(spelling: &str, text: &[u8]) -> Result<Tag, Failure> {
    called(|out, failure| {
        // SAFETY: both are lent for the call.
        unsafe {
            lunarlight_locale_read_spelled(
                spelling.as_ptr(),
                spelling.len(),
                text.as_ptr(),
                text.len(),
                out,
                failure,
            )
        }
    })
    .map(Tag::made)
}

pub fn read_any_spelled(text: &[u8]) -> Result<(Tag, &'static str), Failure> {
    let mut spelling = Out::uninit();
    let tag = called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe {
            lunarlight_locale_read_any_spelled(
                text.as_ptr(),
                text.len(),
                out,
                Some(&mut spelling),
                failure,
            )
        }
    })?;
    // SAFETY: a call that is done wrote the spelling beside the tag.
    Ok((Tag::made(tag), kept(unsafe { spelling.assume_init() })))
}

pub fn write_spelled(spelling: &str, tag: &Tag) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the spelling is lent for the call.
        unsafe {
            lunarlight_locale_write_spelled(
                spelling.as_ptr(),
                spelling.len(),
                tag.0.lent(),
                out,
                failure,
            )
        }
    })
    .map(text)
}
