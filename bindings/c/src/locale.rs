//! Language tags, the ranges someone asks for, `Accept-Language`, and how
//! systems spell a language their own way, over the bridge's `locale`
//! module, whose doc writes every answer.
//!
//! A tag or a range is read from its bytes, as the engine reads bytes.
//! Where an operation takes several tags or ranges, they are a JSON list of
//! their texts, and a choice among the available tags answers with its
//! position in the list it was given.

use std::mem::MaybeUninit;

use lunarlight_bridge::locale::{self, AcceptLanguage, Range, Tag};

use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr, answered,
    answered_or_none, bytes, called, handed, handle, held, place, refused, text, told,
};

/// A well-formed language tag (RFC 5646), such as `nl-BE`.
pub struct LunarlightTag(Tag, Broken);

handle!(LunarlightTag(Tag));

/// What someone asks for: a language tag, or a pattern of one.
pub struct LunarlightRange(Range, Broken);

handle!(LunarlightRange(Range));

/// What an `Accept-Language` header asks for.
pub struct LunarlightAcceptLanguage(AcceptLanguage, Broken);

handle!(LunarlightAcceptLanguage(AcceptLanguage));

/// The tag the bytes at `text` write.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_tag_parse(
    text: *const u8,
    text_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTag>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { bytes(text, text_len) }?;
        Ok(handed(out, LunarlightTag::of(Tag::parse(text)?)))
    })
}

/// The tag, as it is written.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_tag_text(
    tag: Option<&LunarlightTag>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(tag, "the tag")?.0.text()))
    })
}

/// Its parts, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_tag_parts(
    tag: Option<&LunarlightTag>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(tag, "the tag")?.0.parts()))
    })
}

/// The one form of the tags that mean the same (RFC 5646, 4.5).
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_tag_canonical(
    tag: Option<&LunarlightTag>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTag>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let canonical = held(tag, "the tag")?.0.canonical();
        Ok(handed(out, LunarlightTag::of(canonical)))
    })
}

/// Asks the IANA registry whether each subtag exists: `DONE` where each
/// does.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_tag_validate(
    tag: Option<&LunarlightTag>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        held(tag, "the tag")?.0.validate()?;
        Ok(LunarlightStatus::Done)
    })
}

/// The tag with the script and region it leaves out, as CLDR finds them
/// likely.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_tag_maximize(
    tag: Option<&LunarlightTag>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTag>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let maximized = held(tag, "the tag")?.0.maximize()?;
        Ok(handed(out, LunarlightTag::of(maximized)))
    })
}

/// The shortest tag that `lunarlight_tag_maximize` gives the same tag for.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_tag_minimize(
    tag: Option<&LunarlightTag>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTag>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let minimized = held(tag, "the tag")?.0.minimize()?;
        Ok(handed(out, LunarlightTag::of(minimized)))
    })
}

/// What CLDR calls the language in English, or nothing.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_tag_english_name(
    tag: Option<&LunarlightTag>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered_or_none(
            out,
            held(tag, "the tag")?.0.english_name(),
        ))
    })
}

/// What CLDR calls the language in that language, or nothing.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_tag_own_name(
    tag: Option<&LunarlightTag>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered_or_none(out, held(tag, "the tag")?.0.own_name()))
    })
}

/// The language the bytes at `name` are the English or the own name of,
/// matched without case or accents, or a null handle where they name none.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_tag_named(
    name: *const u8,
    name_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTag>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `name_len` bytes at `name`.
        let name = unsafe { bytes(name, name_len) }?;
        Ok(told(
            out,
            Tag::named(name).map(|tag| Box::new(LunarlightTag::of(tag))),
        ))
    })
}

/// Which way the language is written: `ltr` or `rtl`.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_tag_direction(
    tag: Option<&LunarlightTag>,
    out: Option<&mut MaybeUninit<LunarlightStr>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let direction = held(tag, "the tag")?.0.direction();
        Ok(told(out, LunarlightStr::of(direction)))
    })
}

/// What is known of how the language addresses its reader, as JSON, with
/// the words it does so with where it has them.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_tag_addressing(
    tag: Option<&LunarlightTag>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(tag, "the tag")?.0.addressing()))
    })
}

/// The words of the text at `text` that address its reader, as JSON, each
/// with where it is in bytes of the text.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_tag_address_marks(
    tag: Option<&LunarlightTag>,
    text: *const u8,
    text_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        Ok(answered(out, held(tag, "the tag")?.0.address_marks(text)))
    })
}

/// Frees `tag`. A null `tag` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_tag_free(tag: Option<Box<LunarlightTag>>) {
    drop(tag);
}

/// Whether the bytes at `code` are a code of ISO 639-1, in any case.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_locale_is_iso_639_1(
    code: *const u8,
    code_len: usize,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `code_len` bytes at `code`.
        let code = unsafe { bytes(code, code_len) }?;
        Ok(told(out, locale::is_iso_639_1(code)))
    })
}

/// The range the bytes at `text` write.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_range_parse(
    text: *const u8,
    text_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightRange>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { bytes(text, text_len) }?;
        Ok(handed(out, LunarlightRange::of(Range::parse(text)?)))
    })
}

/// The range that asks for `tag` and what is more specific than it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_range_of(
    tag: Option<&LunarlightTag>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightRange>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let range = Range::of(&held(tag, "the tag")?.0);
        Ok(handed(out, LunarlightRange::of(range)))
    })
}

/// The range, as it is written.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_range_text(
    range: Option<&LunarlightRange>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(range, "the range")?.0.text()))
    })
}

/// Whether `range` matches `tag`, by extended filtering (RFC 4647, 3.3.2).
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_range_matches(
    range: Option<&LunarlightRange>,
    tag: Option<&LunarlightTag>,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let range = held(range, "the range")?;
        Ok(told(out, range.0.matches(&held(tag, "the tag")?.0)))
    })
}

/// Frees `range`. A null `range` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_range_free(range: Option<Box<LunarlightRange>>) {
    drop(range);
}

/// The text at `text`, and what is left of it each time a subtag is dropped
/// from its end, longest first, as a JSON list.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_locale_shortened(
    text: *const u8,
    text_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        Ok(answered(out, locale::shortened(text)))
    })
}

/// The positions of the available tags of the JSON list at `available`
/// that any range of the JSON list at `ranges` matches, as a JSON list.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_locale_filter(
    ranges: *const u8,
    ranges_len: usize,
    available: *const u8,
    available_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `ranges_len` bytes at `ranges`.
        let ranges = unsafe { text(ranges, ranges_len) }?;
        // SAFETY: the caller lends `available_len` bytes at `available`.
        let available = unsafe { text(available, available_len) }?;
        Ok(answered(out, locale::filter(ranges, available)?))
    })
}

/// The position of the one available tag that is best for someone who asks
/// for the ranges, their first choice first (RFC 4647, 3.4), or `null`, as
/// JSON.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_locale_lookup(
    ranges: *const u8,
    ranges_len: usize,
    available: *const u8,
    available_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `ranges_len` bytes at `ranges`.
        let ranges = unsafe { text(ranges, ranges_len) }?;
        // SAFETY: the caller lends `available_len` bytes at `available`.
        let available = unsafe { text(available, available_len) }?;
        Ok(answered(out, locale::lookup(ranges, available)?))
    })
}

/// The tags to look for, most specific first, for someone who asks for the
/// tags of the JSON list at `tags`, as a JSON list of texts.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_locale_fallbacks(
    tags: *const u8,
    tags_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `tags_len` bytes at `tags`.
        let tags = unsafe { text(tags, tags_len) }?;
        Ok(answered(out, locale::fallbacks(tags)?))
    })
}

/// What the `Accept-Language` header whose value is at `header` asks for.
/// It is never refused: an entry that cannot be read is passed over.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_accept_language_read(
    header: *const u8,
    header_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightAcceptLanguage>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `header_len` bytes at `header`.
        let header = unsafe { bytes(header, header_len) }?;
        Ok(handed(
            out,
            LunarlightAcceptLanguage::of(AcceptLanguage::read(header)),
        ))
    })
}

/// The ranges that are asked for, the most wanted first, as a JSON list.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_accept_language_ranges(
    accept: Option<&LunarlightAcceptLanguage>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(accept, "the header")?.0.ranges()))
    })
}

/// The ranges that are not acceptable, as a JSON list.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_accept_language_refused(
    accept: Option<&LunarlightAcceptLanguage>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(accept, "the header")?.0.refused()))
    })
}

/// The position of the one tag of the JSON list at `available` that is
/// best, among those that are not refused, or `null`, as JSON.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_accept_language_lookup(
    accept: Option<&LunarlightAcceptLanguage>,
    available: *const u8,
    available_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let accept = held(accept, "the header")?;
        // SAFETY: the caller lends `available_len` bytes at `available`.
        let available = unsafe { text(available, available_len) }?;
        Ok(answered(out, accept.0.lookup(available)?))
    })
}

/// Frees `accept`. A null `accept` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_accept_language_free(accept: Option<Box<LunarlightAcceptLanguage>>) {
    drop(accept);
}

/// The language the bytes at `text` spell in the system named at
/// `spelling`: `posix`, `android`, `underscored` or `bcp47`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_locale_read_spelled(
    spelling: *const u8,
    spelling_len: usize,
    text: *const u8,
    text_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTag>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `spelling_len` bytes at `spelling`.
        let spelling = unsafe { self::text(spelling, spelling_len) }?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { bytes(text, text_len) }?;
        Ok(handed(
            out,
            LunarlightTag::of(locale::read_spelled(spelling, text)?),
        ))
    })
}

/// The language the bytes at `text` spell in whichever system wrote them,
/// written to `out`, and the name of that system, written to `spelling`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_locale_read_any_spelled(
    text: *const u8,
    text_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTag>>>>,
    spelling: Option<&mut MaybeUninit<LunarlightStr>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let spelling = place(spelling)?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { bytes(text, text_len) }?;
        let (tag, named) = locale::read_any_spelled(text)?;
        spelling.write(LunarlightStr::of(named));
        out.write(Some(Box::new(LunarlightTag::of(tag))));
        Ok(LunarlightStatus::Done)
    })
}

/// `tag` as the system named at `spelling` spells it.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_locale_write_spelled(
    spelling: *const u8,
    spelling_len: usize,
    tag: Option<&LunarlightTag>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `spelling_len` bytes at `spelling`.
        let spelling = unsafe { text(spelling, spelling_len) }?;
        let tag = held(tag, "the tag")?;
        Ok(answered(out, locale::write_spelled(spelling, &tag.0)?))
    })
}

/// The refusal of a tag of the kind named at `kind` about what the JSON at
/// `about` describes, `{ "subtag" }`, as the engine tells it, written into
/// `refusal`, for a host that makes one itself.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_locale_refused(
    kind: *const u8,
    kind_len: usize,
    about: *const u8,
    about_len: usize,
    refusal: Option<&mut MaybeUninit<LunarlightFailure>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    // SAFETY: the caller lends `kind_len` bytes at `kind` and `about_len`
    // at `about`, as `refused` asks.
    unsafe {
        refused(
            (kind, kind_len),
            (about, about_len),
            refusal,
            failure,
            locale::refused,
        )
    }
}
