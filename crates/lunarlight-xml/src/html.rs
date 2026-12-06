//! HTML, read as WHATWG's HTML Living Standard reads it, with the bytes of
//! every part.
//!
//! A template is edited by replacing the bytes of one part and leaving
//! every other byte as it was, so the reader keeps what a browser throws
//! away: the case a tag is written in, a second attribute of one name, the
//! spaces and the slash in a tag. Every byte of the text is in exactly one
//! event.
//!
//! The tokens are found as WHATWG's tokenizer finds them ([`lex`]). Where
//! an element ends is decided as its tree construction decides it
//! ([`rules`]), from the elements open, with the rules that end an element
//! without reordering any: those for void elements, for end tags left out,
//! and for end tags that close more than one element. What only a tree
//! could do, moving a part or making one up, is left to whoever builds
//! one; [`Reader`](crate::Reader) lists it.
//!
//! Template syntax, such as `{{ $name }}`, `{% if %}` or `@lang`, is text
//! to this reader, as it is to a browser.

mod entities;
mod lex;
mod names;
mod quirks;
mod reference;
mod rules;
mod tree;

pub(crate) use reference::{Said, reference};
pub(crate) use tree::Html;

#[cfg(test)]
mod tests;
