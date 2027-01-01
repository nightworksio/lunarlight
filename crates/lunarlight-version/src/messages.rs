//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The text is one that should be a version, such as 1.2.3.
pub(crate) const fn version_empty() -> Message<'static> {
    Message::plain("version.version.empty", "the version is empty")
}

/// The text is one that should be a version, such as 1.2.3.
pub(crate) fn version_too_long(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        String::from("the version is longer than 1 byte")
    } else {
        format!("the version is longer than {limit} bytes")
    };
    Message::new("version.version.too_long", english)
        .public("limit", limit)
}

/// The text is one that should be a version, such as 1.2.3, and the byte where in it it stops being one, counted from 0.
pub(crate) fn version_syntax(at: impl Into<Whole>) -> Message<'static> {
    let at: Whole = at.into();
    let english = format!("the text is not a version from byte {at}");
    Message::new("version.version.syntax", english)
        .public("at", at)
}

/// The number is one of a version, such as the 02 of 1.02.3.
pub(crate) fn version_leading_zero(at: impl Into<Whole>) -> Message<'static> {
    let at: Whole = at.into();
    let english = format!("the number at byte {at} starts with a zero");
    Message::new("version.version.leading_zero", english)
        .public("at", at)
}

/// The number is one of a version.
pub(crate) fn version_too_large(at: impl Into<Whole>) -> Message<'static> {
    let at: Whole = at.into();
    let english = format!("the number at byte {at} is too large");
    Message::new("version.version.too_large", english)
        .public("at", at)
}

/// A bump pattern says how the title of a proposal to change a package to another version is written.
pub(crate) fn pattern_too_long(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("a bump pattern is longer than {limit} bytes");
    Message::new("version.pattern.too_long", english)
        .public("limit", limit)
}

/// A bump pattern says how the title of a proposal to change a package to another version is written. A placeholder is a name between braces, in the place of which something else stands.
pub(crate) const fn pattern_unclosed() -> Message<'static> {
    Message::plain("version.pattern.unclosed", "a bump pattern closes each {placeholder}")
}

/// A bump pattern says how the title of a proposal to change a package to another version is written. The names between braces stay as they are.
pub(crate) fn pattern_unknown(placeholder: &str) -> Message<'_> {
    let english = format!("a bump pattern names {{package}}, {{from}} and {{to}}, not {{{placeholder}}}");
    Message::new("version.pattern.unknown", english)
        .private("placeholder", placeholder)
}

/// A bump pattern says how the title of a proposal to change a package to another version is written. The placeholder is one of `package`, `from` and `to`.
pub(crate) fn pattern_repeated(placeholder: &str) -> Message<'_> {
    let english = format!("a bump pattern names {{{placeholder}}} once");
    Message::new("version.pattern.repeated", english)
        .public("placeholder", placeholder)
}

/// A bump pattern says how the title of a proposal to change a package to another version is written. The name between braces stays as it is.
pub(crate) const fn pattern_no_package() -> Message<'static> {
    Message::plain("version.pattern.no_package", "a bump pattern names the package as {package}")
}

/// A tag names one version of an image, such as 1.2.3-ls45, and its form says where the numbers stand in it, as {version}-ls{build}.
pub(crate) fn form_too_long(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("the form of a tag is longer than {limit} bytes");
    Message::new("version.form.too_long", english)
        .public("limit", limit)
}

/// A tag names one version of an image, such as 1.2.3-ls45, and its form says where the numbers stand in it, as {version}-ls{build}. The names between braces stay as they are.
pub(crate) const fn form_no_number() -> Message<'static> {
    Message::plain("version.form.no_number", "the form of a tag names no {version} and no {build}")
}

/// A tag names one version of an image, such as 1.2.3-ls45, and its form says where the numbers stand in it, as {version}-ls{build}. The byte is where in the form it is, counted from 0.
pub(crate) fn form_ambiguous(at: impl Into<Whole>) -> Message<'static> {
    let at: Whole = at.into();
    let english = format!("the form of a tag does not say where a number ends at byte {at}");
    Message::new("version.form.ambiguous", english)
        .public("at", at)
}

/// A tag names one version of an image, such as 1.2.3-ls45, and its form says where the numbers stand in it, as {version}-ls{build}. The byte is where in the form it is, counted from 0.
pub(crate) fn form_syntax(at: impl Into<Whole>) -> Message<'static> {
    let at: Whole = at.into();
    let english = format!("the form of a tag holds a character no tag has at byte {at}");
    Message::new("version.form.syntax", english)
        .public("at", at)
}

/// The version is one such as 1.2.3.
#[cfg(feature = "problem")]
pub(crate) const fn explained_version_what() -> Sentence<'static> {
    Sentence::plain("version.explained.version.what", "The version cannot be read.")
}

/// The version is one such as 1.2.3.
#[cfg(feature = "problem")]
pub(crate) const fn explained_version_means() -> Sentence<'static> {
    Sentence::plain("version.explained.version.means", "Nothing was compared with it.")
}

/// It is said where no version was given.
#[cfg(feature = "problem")]
pub(crate) const fn explained_version_empty() -> Sentence<'static> {
    Sentence::plain("version.explained.version.empty", "Give a version, such as 1.2.3.")
}

/// It is said of a text that was too long for a version.
#[cfg(feature = "problem")]
pub(crate) const fn explained_version_too_long() -> Sentence<'static> {
    Sentence::plain("version.explained.version.too_long", "Check that it is the version you meant.")
}

/// The number is one of a version, such as the 02 of 1.02.3.
#[cfg(feature = "problem")]
pub(crate) const fn explained_version_leading_zero() -> Sentence<'static> {
    Sentence::plain("version.explained.version.leading_zero", "Write the number without its leading zeros.")
}

/// The number is one of a version.
#[cfg(feature = "problem")]
pub(crate) const fn explained_version_too_large() -> Sentence<'static> {
    Sentence::plain("version.explained.version.too_large", "Check that the number is the one you meant.")
}

/// A scheme is a way to write versions, such as that of one language's packages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_version_syntax() -> Sentence<'static> {
    Sentence::plain("version.explained.version.syntax", "Write the version as its scheme writes one, or read it in the scheme it is written in.")
}

/// A bump pattern says how the title of a proposal to change a package to another version is written.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pattern_what() -> Sentence<'static> {
    Sentence::plain("version.explained.pattern.what", "The bump pattern cannot be read.")
}

/// The title is that of a proposal to change a package to another version.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pattern_means() -> Sentence<'static> {
    Sentence::plain("version.explained.pattern.means", "No title was read by it.")
}

/// The title is that of a proposal to change a package to another version.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pattern_too_long() -> Sentence<'static> {
    Sentence::plain("version.explained.pattern.too_long", "Write a pattern no longer than a title.")
}

/// A placeholder is a name between braces, in the place of which something else stands.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pattern_unclosed() -> Sentence<'static> {
    Sentence::plain("version.explained.pattern.unclosed", "Close the placeholder with }.")
}

/// The names between braces stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pattern_unknown() -> Sentence<'static> {
    Sentence::plain("version.explained.pattern.unknown", "Name {package}, {from} or {to} between the braces.")
}

/// A placeholder is a name between braces, in the place of which something else stands. A * matches any text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pattern_repeated() -> Sentence<'static> {
    Sentence::plain("version.explained.pattern.repeated", "Name each placeholder once, and match the other runs with *.")
}

/// The name between braces stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pattern_no_package() -> Sentence<'static> {
    Sentence::plain("version.explained.pattern.no_package", "Name the package in the pattern as {package}.")
}

/// A tag names one version of an image, such as 1.2.3-ls45, and its form says where the numbers stand in it, as {version}-ls{build}.
#[cfg(feature = "problem")]
pub(crate) const fn explained_form_what() -> Sentence<'static> {
    Sentence::plain("version.explained.form.what", "The form of the tags cannot be read.")
}

/// A tag names one version of an image, such as 1.2.3-ls45.
#[cfg(feature = "problem")]
pub(crate) const fn explained_form_means() -> Sentence<'static> {
    Sentence::plain("version.explained.form.means", "No two tags were ordered by it.")
}

/// A tag names one version of an image, such as 1.2.3-ls45, and its form says where the numbers stand in it, as {version}-ls{build}.
#[cfg(feature = "problem")]
pub(crate) const fn explained_form_too_long() -> Sentence<'static> {
    Sentence::plain("version.explained.form.too_long", "Write the form of one tag, which is no longer than the tag.")
}

/// A tag names one version of an image, such as 1.2.3-ls45, and its form says where the numbers stand in it, as {version}-ls{build}. The names between braces stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_form_no_number() -> Sentence<'static> {
    Sentence::plain("version.explained.form.no_number", "Write {version} where the version stands and {build} where a single number does, as in {version}-ls{build}.")
}

/// A tag names one version of an image, such as 1.2.3-ls45, and its form says where the numbers stand in it, as {version}-ls{build}.
#[cfg(feature = "problem")]
pub(crate) const fn explained_form_ambiguous() -> Sentence<'static> {
    Sentence::plain("version.explained.form.ambiguous", "Part each two numbers by a letter, a hyphen or an underscore.")
}

/// A tag names one version of an image, such as 1.2.3-ls45, and its form says where the numbers stand in it, as {version}-ls{build}. The names between braces stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_form_syntax() -> Sentence<'static> {
    Sentence::plain("version.explained.form.syntax", "Write the form as the tag is, in letters, digits, dots, hyphens and underscores, with {version} and {build} for its numbers.")
}
